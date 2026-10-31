//! The teardown orderer (P32-R5 + roadmap step 32.6's verbatim order).
//!
//! `QUIESCE → DETACH → DMA_UNMAP(all) → GMEM_UNMAP (IoMem leaves
//! first, then RAM) → Frame free → claim-anchor revoke.`
//!
//! Two structures, one contract: [`TearPlan`] is a value — the step
//! sequence computed from the live state, inspectable before anything
//! runs (the pin asserts on the plan itself, not just the journal);
//! [`run`] executes it against the door surface, optionally recording
//! every step into a [`PtBook`] order witness so the *observed* order
//! is proven, not just the intended one.
//!
//! Skip-on-absent is structural: no domain → no quiesce/detach/DMA
//! unmaps; no installed mirrors → no IoMem unmaps; no anchor → no
//! revoke. A leg that is absent leaves no gap in the phase ordering —
//! the later phases simply start the sequence.
//!
//! A leg that *fails* halts the sequence ([`TearError`] carries the
//! step index + verbatim door code): teardown is an unwind contract —
//! continuing past a refusal would reorder dependent frees the plan
//! promised to sequence.

#![forbid(unsafe_code)]

use super::bookkeep::{PageSet, Phase, PtBook, PAGE_SET_CAP};
use super::{PtDoor, GMAP_RW};

/// One page — DMA unmaps are page-granular (the map's `len`).
pub const PAGE: u64 = 0x1000;

/// Max steps a plan can carry: quiesce + detach + every page set +
/// frames + revoke.
pub const MAX_STEPS: usize = 2 + PAGE_SET_CAP * 3 + 64 + 1;

/// Which gmem leaf an unmap drops — determines the witness phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GmemLeaf {
    /// An installed IoMem mirror page (unmap first).
    IoMem,
    /// A guest-RAM page (unmap second).
    Ram,
}

/// One ordered teardown leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// `SYS_DMA_DOMAIN_QUIESCE`.
    Quiesce { domain: u64 },
    /// `SYS_DMA_DETACH_DEVICE`.
    Detach { domain: u64, device: u64 },
    /// `SYS_DMA_UNMAP` of one page.
    DmaUnmap { domain: u64, iova: u64 },
    /// `SYS_GMEM_UNMAP` of one leaf by GPA.
    GmemUnmap { gpa: u64, leaf: GmemLeaf },
    /// Frame cap free.
    FrameFree { frame: u64 },
    /// Claim-anchor `CNODE_REVOKE` — always last.
    AnchorRevoke { anchor: u64 },
}

impl Step {
    /// The witness phase this step belongs to — `None` for the
    /// control legs (quiesce/detach precede the unmap order entirely).
    #[must_use]
    pub fn phase(&self) -> Option<Phase> {
        match self {
            Self::DmaUnmap { .. } => Some(Phase::DmaUnmap),
            Self::GmemUnmap {
                leaf: GmemLeaf::IoMem,
                ..
            } => Some(Phase::GmemUnmapIoMem),
            Self::GmemUnmap {
                leaf: GmemLeaf::Ram, ..
            } => Some(Phase::GmemUnmapRam),
            Self::FrameFree { .. } => Some(Phase::FrameFree),
            Self::AnchorRevoke { .. } => Some(Phase::AnchorRevoke),
            Self::Quiesce { .. } | Self::Detach { .. } => None,
        }
    }
}

/// The computed teardown sequence — a fixed-capacity value.
#[derive(Clone, Debug)]
pub struct TearPlan {
    steps: [Step; MAX_STEPS],
    len: usize,
}

impl TearPlan {
    /// The step list, in emission order.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps[..self.len]
    }
}

/// Everything the orderer reads — the live state snapshot.
pub struct TearInput<'a> {
    /// The DMA domain cptr, if the bring-up leg created one.
    pub domain: Option<u64>,
    /// Whether `DMA_ATTACH_DEVICE` committed for `device`.
    pub attached: bool,
    /// The device handle cptr (detach target).
    pub device: u64,
    /// DMA-mapped IOVA pages (page numbers).
    pub dma: &'a PageSet,
    /// Installed IoMem mirror leaves (page numbers).
    pub iomem: &'a PageSet,
    /// Guest-RAM gmem leaves (page numbers).
    pub ram: &'a PageSet,
    /// Frame caps to free.
    pub frames: &'a [u64],
    /// Claim anchor cptr.
    pub anchor: Option<u64>,
}

/// Teardown refusals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TearError {
    /// Input sets exceeded [`MAX_STEPS`].
    PlanOverflow,
    /// The order witness refused an emitted step — the model's own
    /// ordering bug, surfaced loudly.
    Witness {
        index: usize,
        step: Step,
        book: super::bookkeep::BookError,
    },
    /// A door leg refused — the plan halts at `index`.
    Door {
        index: usize,
        step: Step,
        code: u64,
    },
}

impl core::fmt::Display for TearError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::PlanOverflow => write!(f, "teardown plan exceeds step capacity"),
            Self::Witness { .. } => write!(f, "teardown violated its own order witness"),
            Self::Door { .. } => write!(f, "teardown door leg refused"),
        }
    }
}

impl super::PtError for TearError {}

/// Compute the ordered plan into `out` — pure, no doors touched,
/// safe to assert on before running. In-place so the ~6 KiB plan
/// never stages through the caller's stack (38.2: the shared
/// per-device teardown leg runs on a four-page domain stack).
pub fn plan_into(input: &TearInput<'_>, out: &mut TearPlan) -> Result<(), TearError> {
    // Reset `len` only — `steps[..len]` is rewritten before any read
    // (`steps()` slices to len); materializing the 6 KiB array
    // literal would stage it through the caller's stack.
    out.len = 0;
    let mut push = |step| -> Result<(), TearError> {
        if out.len >= MAX_STEPS {
            return Err(TearError::PlanOverflow);
        }
        out.steps[out.len] = step;
        out.len += 1;
        Ok(())
    };

    if let Some(domain) = input.domain {
        push(Step::Quiesce { domain })?;
        if input.attached {
            push(Step::Detach {
                domain,
                device: input.device,
            })?;
        }
        for &page in input.dma.pages() {
            push(Step::DmaUnmap {
                domain,
                iova: page << 12,
            })?;
        }
    }
    for &page in input.iomem.pages() {
        push(Step::GmemUnmap {
            gpa: page << 12,
            leaf: GmemLeaf::IoMem,
        })?;
    }
    for &page in input.ram.pages() {
        push(Step::GmemUnmap {
            gpa: page << 12,
            leaf: GmemLeaf::Ram,
        })?;
    }
    for &frame in input.frames {
        push(Step::FrameFree { frame })?;
    }
    if let Some(anchor) = input.anchor {
        push(Step::AnchorRevoke { anchor })?;
    }
    Ok(())
}

/// Compute the ordered plan. Pure — no doors touched, safe to assert
/// on before running.
#[allow(dead_code)]
pub fn plan(input: &TearInput<'_>) -> Result<TearPlan, TearError> {
    let mut out = TearPlan {
        steps: [Step::Quiesce { domain: 0 }; MAX_STEPS],
        len: 0,
    };
    plan_into(input, &mut out)?;
    Ok(out)
}

/// Execute a plan against the door surface. `witness`, when given,
/// records each step into the book's order log *before* its door call
/// — a witnessed violation halts before the door sees anything.
pub fn run(
    door: &mut impl PtDoor,
    plan: &TearPlan,
    mut witness: Option<&mut PtBook>,
) -> Result<(), TearError> {
    for (index, step) in plan.steps().iter().enumerate() {
        if let (Some(book), Some(phase)) = (witness.as_deref_mut(), step.phase()) {
            let addr = match step {
                Step::DmaUnmap { iova, .. } => *iova,
                Step::GmemUnmap { gpa, .. } => *gpa,
                Step::FrameFree { frame } => *frame,
                Step::AnchorRevoke { anchor } => *anchor,
                Step::Quiesce { .. } | Step::Detach { .. } => 0,
            };
            book.note(phase, addr)
                .map_err(|book| TearError::Witness {
                    index,
                    step: *step,
                    book,
                })?;
        }
        let result = match step {
            Step::Quiesce { domain } => door.dma_quiesce(*domain),
            Step::Detach { domain, device } => door.dma_detach(*domain, *device),
            Step::DmaUnmap { domain, iova } => door.dma_unmap(*domain, *iova, PAGE),
            Step::GmemUnmap { gpa, .. } => door.gmem_unmap(*gpa),
            Step::FrameFree { frame } => door.frame_free(*frame),
            Step::AnchorRevoke { anchor } => door.anchor_revoke(*anchor),
        };
        result.map_err(|code| TearError::Door {
            index,
            step: *step,
            code,
        })?;
    }
    Ok(())
}

/// The perms a passthrough device's DMA maps carry — the device may
/// read and write guest RAM; EXEC is never granted.
pub const DMA_PERMS_RW: u64 = GMAP_RW;
