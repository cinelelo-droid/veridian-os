//! The BAR mirror (P32-R3 mirror leg).
//!
//! A guest BAR write is a promise: "serve this function's MMIO at GPA
//! X". The mirror binds the claim-minted IoMem window's CHUNK set to
//! that GPA — one `SYS_GMEM_MAP_IOMEM` per minted chunk, in window
//! order (38.1 / A-38-1: leaves land at the cap's own granule —
//! 4 KiB PT entries, 2 MiB PD-PS leaves, 1 GiB PDPTE-PS — never a
//! re-derived page count). The real BARs never change (there is no
//! door that could); what changes is where the guest believes the
//! device lives.
//!
//! Rules:
//! - **Rewrite unmaps first** — a programmed BAR re-written emits
//!   `GMEM_UNMAP` for every installed leaf before any new
//!   `GMEM_MAP_IOMEM` (P32-R3 verbatim).
//! - **Typed refusals, no partial commits** — a hostile GPA
//!   (unaligned to its span's leaves, outside the caller's aperture,
//!   colliding with another installed mirror) is refused before any
//!   door call; a mid-map door refusal unwinds the mapped prefix in
//!   reverse order (the `SYS_GMEM_MAP_RANGE` unwind convention).
//! - **Leaf-aligned GPAs** — each chunk's `(gpa + chunk_offset)` must
//!   divide the chunk granule: a 2 MiB chunk refuses a 4 KiB-aligned
//!   GPA, exactly the kernel's `gmem_map_iomem` leaf rule.
//! - **I/O BARs are never mirrored** (DQ-32-10 — no ring-3 port-I/O
//!   door exists). The guest's I/O BAR write still lands in the
//!   shadow; the mirror answers `IoBarUnmirrored`.
//! - The kernel's P32-R7 exclusivity gate stays the backstop: a GPA
//!   already covered by any live tracker interval (guest RAM
//!   included) surfaces as a door refusal, wrapped in
//!   [`MirrorError::MapFailed`] — the model does not try to know the
//!   tracker, it honors the typed refusal.

#![forbid(unsafe_code)]

use super::cfgshadow::{BarKind, CfgShadow, SLOT_COUNT};
use super::{ClaimedWindow, GMAP_RW, MAX_CLAIM_WINDOWS, PtDoor, for_each_chunk};

/// One page.
pub const PAGE: u64 = 0x1000;

/// Guest MMIO aperture bounds the mirror validates against — supplied
/// by the caller (the VM's memory map), not hard-coded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Aperture {
    /// First byte of mappable guest-physical space.
    pub lo: u64,
    /// One past the last byte.
    pub hi: u64,
}

/// Which run of the claim's `windows[]` records a BAR owns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct BarSpan {
    /// Index of the BAR's first window record in `windows[]`.
    start: u8,
    /// Consecutive window records bound to the BAR.
    count: u8,
}

/// One BAR's installed mirror state — the leaves are the span
/// records' enumerated chunks, flattened in record order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Installed {
    /// The guest-chosen GPA the leaves sit at (`0` = unmapped).
    gpa: u64,
    /// Whether `gpa` currently carries mapped leaves.
    mapped: bool,
    /// Still-mapped leaf count — the run's SUFFIX length. The unmap
    /// walk is forward, so after a refused mid-walk the surviving
    /// leaves are always the span's last `leaves` leaves; `program`
    /// installs the full span.
    leaves: u8,
}

impl Installed {
    const EMPTY: Self = Self {
        gpa: 0,
        mapped: false,
        leaves: 0,
    };
}

/// Mirror refusals — typed, no partial state left behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorError {
    /// The authored chunks must cover exactly the advertised BAR extent.
    ExtentMismatch {
        bar: u8,
        declared: u64,
        claimed: u64,
    },
    /// The BAR is an I/O BAR — un-mirrored by DQ-32-10.
    IoBarUnmirrored { bar: u8 },
    /// No BAR occupies the slot, or it is a reserved encoding.
    BarAbsent { bar: u8 },
    /// The BAR decoded but the record authored no windows for it.
    NoWindows { bar: u8 },
    /// `gpa` fails a leaf's granule alignment — `bits` names the
    /// first offending chunk's `size_bits`.
    Misaligned { gpa: u64, bits: u8 },
    /// `gpa + span` wraps `u64`.
    RangeOverflow { gpa: u64 },
    /// `[gpa, gpa + span)` outside the supplied aperture.
    OutsideAperture {
        gpa: u64,
        len: u64,
        aperture: Aperture,
    },
    /// The range collides with another BAR's installed leaves.
    Overlap { gpa: u64, other_bar: u8 },
    /// A `GMEM_MAP_IOMEM` refused mid-sequence — the mapped prefix was
    /// unwound (door code carried verbatim).
    MapFailed { bar: u8, leaf: u8, code: u64 },
    /// A `GMEM_UNMAP` refused during rewrite/teardown.
    UnmapFailed { bar: u8, leaf: u8, code: u64 },
}

impl core::fmt::Display for MirrorError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ExtentMismatch { .. } => write!(f, "claimed BAR extent differs from sizing mask"),
            Self::IoBarUnmirrored { .. } => write!(f, "I/O BAR is never mirrored"),
            Self::BarAbsent { .. } => write!(f, "no BAR in slot"),
            Self::NoWindows { .. } => write!(f, "no declared windows for BAR"),
            Self::Misaligned { .. } => write!(f, "BAR GPA not leaf-aligned"),
            Self::RangeOverflow { .. } => write!(f, "BAR GPA range wraps u64"),
            Self::OutsideAperture { .. } => write!(f, "BAR GPA outside guest aperture"),
            Self::Overlap { .. } => write!(f, "BAR GPA collides with installed mirror"),
            Self::MapFailed { .. } => write!(f, "GMEM_MAP_IOMEM refused; prefix unwound"),
            Self::UnmapFailed { .. } => write!(f, "GMEM_UNMAP refused"),
        }
    }
}

impl super::PtError for MirrorError {}

/// The mirror: claim-minted IoMem windows bound to guest-chosen GPAs.
#[derive(Debug)]
pub struct BarMirror {
    /// The DDENV's declared window RECORDS, in authored order
    /// (`spans` bound the live range) — chunk occupancy is derived
    /// from each record, never re-paged (38.1).
    windows: [ClaimedWindow; MAX_CLAIM_WINDOWS],
    /// Each slot's run inside `windows` (index `ROM_BAR_INDEX` is the
    /// ROM row — an authored ROM window mirrors like a BAR).
    spans: [BarSpan; SLOT_COUNT],
    /// Each slot's decoded kind, taken from the shadow at derive time.
    kinds: [BarKind; SLOT_COUNT],
    declared: [u64; SLOT_COUNT],
    /// Installed leaves per slot.
    installed: [Installed; SLOT_COUNT],
}

/// Window-record index → (bar owner, contiguous-extent) proof helper
/// (33.3 / DQ-33-3, 38.2 record shape): a BAR's span is the run of
/// window RECORDS whose `phys_base` lies inside the BAR's ADVERTISED
/// extent — `[bar_base, bar_base + declared_len)` — assigned
/// consecutively from the base. A curated BAR (`declared_len == 0`)
/// binds nothing even though its windows exist among the claim's
/// records.
fn derive_span(
    windows: &[ClaimedWindow],
    used: &mut [bool; MAX_CLAIM_WINDOWS],
    bar_base: u64,
    declared_len: u64,
) -> BarSpan {
    let mut span = BarSpan::default();
    for (i, w) in windows.iter().enumerate() {
        if used[i] {
            continue;
        }
        let in_run =
            declared_len != 0 && w.phys_base >= bar_base && w.phys_base < bar_base + declared_len;
        let next = if span.count == 0 {
            w.phys_base == bar_base
        } else {
            let prev = usize::from(span.start) + usize::from(span.count) - 1;
            w.phys_base == windows[prev].phys_base + windows[prev].len
        };
        if in_run && next {
            if span.count == 0 {
                span.start = i as u8;
            }
            span.count += 1;
            used[i] = true;
        }
    }
    span
}

/// The `(phys, cap_slot, size_bits)` triples of `windows[span]`'s
/// chunks flattened in order — a closure adapter so `program` /
/// `unmap_bar` / `installed_leaves` share one leaf walk.
fn for_span_chunks(
    windows: &[ClaimedWindow],
    span: BarSpan,
    mut f: impl FnMut(usize, u64, u64, u8),
) -> usize {
    let mut leaf = 0usize;
    let first = usize::from(span.start);
    let count = usize::from(span.count);
    for w in &windows[first..first + count] {
        for_each_chunk(w, |phys, slot, bits| {
            f(leaf, phys, slot, bits);
            leaf += 1;
        });
    }
    leaf
}

/// Total bytes a span occupies (the contiguous extent from the first
/// record's base through the last record's end — contiguous by the
/// `derive_span` contract).
fn span_len(windows: &[ClaimedWindow], span: BarSpan) -> u64 {
    if span.count == 0 {
        return 0;
    }
    let first = usize::from(span.start);
    let last = first + usize::from(span.count) - 1;
    windows[last].phys_base + windows[last].len - windows[first].phys_base
}

/// A span's flattened chunk GPA at leaf `leaf` — `gpa` the BAR's
/// programmed base; the chunk's window-relative physical offset.
fn leaf_gpa(windows: &[ClaimedWindow], span: BarSpan, gpa: u64, leaf: usize) -> u64 {
    let mut out = 0u64;
    let base = windows[usize::from(span.start)].phys_base;
    for_span_chunks(windows, span, |l, phys, _, _| {
        if l == leaf {
            out = gpa + (phys - base);
        }
    });
    out
}

impl BarMirror {
    /// Build the mirror from the claim-time shadow's decoded slots and
    /// the DDENV-published window RECORD set (38.2: one
    /// `ClaimedWindow` record per declared window; chunk caps are
    /// enumerated inside each record). Records are assigned to slots
    /// by physical address inside each slot's advertised extent.
    #[must_use]
    pub fn new(shadow: &CfgShadow, windows: &[ClaimedWindow]) -> Self {
        let mut stored = [ClaimedWindow {
            phys_base: 0,
            len: 0,
            cap_slot: 0,
            chunk_count: 0,
        }; MAX_CLAIM_WINDOWS];
        let count = windows.len().min(MAX_CLAIM_WINDOWS);
        stored[..count].copy_from_slice(&windows[..count]);

        let mut used = [false; MAX_CLAIM_WINDOWS];
        let mut spans = [BarSpan::default(); SLOT_COUNT];
        let mut kinds = [BarKind::Absent; SLOT_COUNT];
        for slot in 0..SLOT_COUNT {
            kinds[slot] = shadow.bar_kind(slot);
            match kinds[slot] {
                BarKind::Mem32 | BarKind::Mem64 | BarKind::Rom => {
                    let base = shadow.bar_base(slot) & !(PAGE - 1);
                    spans[slot] = derive_span(
                        &stored[..count],
                        &mut used,
                        base,
                        u64::from(shadow.declared_len(slot)),
                    );
                }
                _ => {}
            }
        }
        Self {
            windows: stored,
            spans,
            kinds,
            declared: core::array::from_fn(|i| u64::from(shadow.declared_len(i))),
            installed: [Installed::EMPTY; SLOT_COUNT],
        }
    }

    /// The BAR's authored window records (`windows[span]`).
    #[must_use]
    pub fn windows(&self, bar: usize) -> &[ClaimedWindow] {
        let span = self.spans[bar];
        &self.windows[usize::from(span.start)..usize::from(span.start) + usize::from(span.count)]
    }

    /// BAR `bar`'s installed GPA when mapped.
    #[must_use]
    pub fn installed_gpa(&self, bar: usize) -> Option<u64> {
        self.installed[bar]
            .mapped
            .then_some(self.installed[bar].gpa)
    }

    /// Number of leaf chunks a BAR's span would install — the claim's
    /// mint units, not pages.
    #[must_use]
    pub fn leaf_count(&self, bar: usize) -> usize {
        for_span_chunks(&self.windows, self.spans[bar], |_, _, _, _| {})
    }

    /// The span's byte extent (contiguous — `derive_span`'s contract).
    #[must_use]
    pub fn span_len(&self, bar: usize) -> u64 {
        span_len(&self.windows, self.spans[bar])
    }

    /// Every installed `(gpa)` leaf — the teardown leg's IoMem unmap
    /// set, in BAR order then leaf order. After a partial unmap only
    /// the surviving suffix is listed (the residual the journal
    /// carries).
    pub fn installed_leaves(&self, out: &mut [u64]) -> usize {
        let mut n = 0;
        for bar in 0..SLOT_COUNT {
            let inst = self.installed[bar];
            if inst.mapped {
                let live = usize::from(inst.leaves);
                let total = self.leaf_count(bar);
                let first = total - live;
                for i in 0..live {
                    if n < out.len() {
                        out[n] = leaf_gpa(&self.windows, self.spans[bar], inst.gpa, first + i);
                        n += 1;
                    }
                }
            }
        }
        n
    }

    /// Refuse-before-acting validation for `program` — pure checks,
    /// no door calls.
    fn validate(&self, bar: usize, gpa: u64, aperture: Aperture) -> Result<(), MirrorError> {
        let span = self.spans[bar];
        let len = span_len(&self.windows, span);
        // Overflow check precedes the alignment walk so leaf-GPA
        // arithmetic on hostile inputs cannot panic in debug builds.
        let end = gpa
            .checked_add(len)
            .ok_or(MirrorError::RangeOverflow { gpa })?;
        // Every chunk leaf must align — the kernel's leaf rule
        // (hpa AND gpa divide the chunk granule) evaluated before
        // any door call.
        let base = self.windows[usize::from(span.start)].phys_base;
        let mut bad = None;
        for_span_chunks(&self.windows, span, |_, phys, _, bits| {
            if bad.is_none() && (gpa + phys - base) & ((1u64 << bits) - 1) != 0 {
                bad = Some(bits);
            }
        });
        if let Some(bits) = bad {
            return Err(MirrorError::Misaligned { gpa, bits });
        }
        if gpa < aperture.lo || end > aperture.hi {
            return Err(MirrorError::OutsideAperture { gpa, len, aperture });
        }
        for other in 0..SLOT_COUNT {
            if other == bar || !self.installed[other].mapped {
                continue;
            }
            let inst = self.installed[other];
            // Only the surviving suffix occupies leaves — a partial
            // unmap shrinks the collision interval from the front;
            // the flattened leaves are contiguous, so the live run
            // is [first-live-leaf GPA, span end).
            let total = self.leaf_count(other);
            let live_first = total - usize::from(inst.leaves);
            let o_lo = leaf_gpa(&self.windows, self.spans[other], inst.gpa, live_first);
            let o_hi = inst.gpa + span_len(&self.windows, self.spans[other]);
            if gpa < o_hi && end > o_lo {
                return Err(MirrorError::Overlap {
                    gpa,
                    other_bar: other as u8,
                });
            }
        }
        Ok(())
    }

    /// Unmap `bar`'s installed leaves — reverse leaf order on unwind,
    /// forward on deliberate teardown of the BAR.
    ///
    /// A door refusal at leaf `l` means that leaf is already gone
    /// door-side (the door refuses unmap only on absent leaves): the
    /// BAR keeps the surviving SUFFIX `l+1..` installed, so a retry
    /// resumes past the dead leaf and converges instead of re-walking
    /// freed leaves. `installed_leaves` still reports the residual to
    /// the teardown orderer; the returned `UnmapFailed` names the
    /// dropped leaf (span-absolute index).
    fn unmap_bar(&mut self, door: &mut impl PtDoor, bar: usize) -> Result<(), MirrorError> {
        if !self.installed[bar].mapped {
            return Ok(());
        }
        let inst = self.installed[bar];
        let live = usize::from(inst.leaves);
        let total = self.leaf_count(bar);
        // Leaf index of the first live leaf — the killed prefix is
        // `0..first`, the live suffix `first..total`.
        let first = total - live;
        for i in 0..live {
            let l = first + i;
            let gpa = leaf_gpa(&self.windows, self.spans[bar], inst.gpa, l);
            if let Err(code) = door.gmem_unmap(gpa) {
                let remaining = (live - i - 1) as u8;
                self.installed[bar] = Installed {
                    gpa: inst.gpa,
                    mapped: remaining > 0,
                    leaves: remaining,
                };
                return Err(MirrorError::UnmapFailed {
                    bar: bar as u8,
                    leaf: l as u8,
                    code,
                });
            }
        }
        self.installed[bar] = Installed::EMPTY;
        Ok(())
    }

    /// A guest BAR write's mirror leg: validate → (rewrite unmaps
    /// first) → per-chunk `GMEM_MAP_IOMEM` in window order.
    ///
    /// `gpa == 0` is the unassign form: unmap whatever is installed
    /// and return. The mirror never touches the real BAR — the shadow
    /// already recorded the guest's belief.
    pub fn program(
        &mut self,
        door: &mut impl PtDoor,
        bar: usize,
        gpa: u64,
        aperture: Aperture,
    ) -> Result<(), MirrorError> {
        if gpa == 0 {
            // Unassign is legal on any BAR — unmaps whatever is there
            // (a no-op when nothing was installed).
            return self.unmap_bar(door, bar);
        }
        if self.windows(bar).is_empty() {
            return Err(match self.kinds[bar] {
                BarKind::Io => MirrorError::IoBarUnmirrored { bar: bar as u8 },
                BarKind::Mem32 | BarKind::Mem64 | BarKind::Rom => {
                    MirrorError::NoWindows { bar: bar as u8 }
                }
                _ => MirrorError::BarAbsent { bar: bar as u8 },
            });
        }
        self.validate(bar, gpa, aperture)?;
        let claimed = span_len(&self.windows, self.spans[bar]);
        if claimed != self.declared[bar] {
            return Err(MirrorError::ExtentMismatch {
                bar: bar as u8,
                declared: self.declared[bar],
                claimed,
            });
        }
        if self.installed[bar].mapped {
            self.unmap_bar(door, bar)?;
        }
        let span = self.spans[bar];
        let base = self.windows[usize::from(span.start)].phys_base;
        let mut failure = None;
        let mut mapped = 0usize;
        for_span_chunks(&self.windows, span, |_, phys, slot, _| {
            if failure.is_none() {
                let target = gpa + (phys - base);
                if let Err(code) = door.gmem_map_iomem(slot, target, GMAP_RW) {
                    failure = Some((mapped, code));
                } else {
                    mapped += 1;
                }
            }
        });
        if let Some((done, code)) = failure {
            // Unwind the committed prefix in reverse order.
            for back in (0..done).rev() {
                let _ = door.gmem_unmap(leaf_gpa(&self.windows, span, gpa, back));
            }
            return Err(MirrorError::MapFailed {
                bar: bar as u8,
                leaf: done as u8,
                code,
            });
        }
        self.installed[bar] = Installed {
            gpa,
            mapped: true,
            leaves: mapped as u8,
        };
        Ok(())
    }

    /// Teardown: drop every installed mirror (the orderer emits the
    /// `GMEM_UNMAP` calls via [`Self::installed_leaves`] — this clears
    /// model state after the orderer has run them).
    pub fn clear(&mut self) {
        self.installed = [Installed::EMPTY; SLOT_COUNT];
    }

    /// The decoded kind the shadow reported for `bar`.
    #[must_use]
    pub fn bar_kind(&self, bar: usize) -> BarKind {
        self.kinds[bar]
    }
}
