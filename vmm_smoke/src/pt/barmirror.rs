//! The BAR mirror (P32-R3 mirror leg).
//!
//! A guest BAR write is a promise: "serve this function's MMIO at GPA
//! X". The mirror binds the claim-minted IoMem window run to that GPA
//! — one `SYS_GMEM_MAP_IOMEM` per declared page, in window order. The
//! real BARs never change (there is no door that could); what changes
//! is where the guest believes the device lives.
//!
//! Rules:
//! - **Rewrite unmaps first** — a programmed BAR re-written emits
//!   `GMEM_UNMAP` for every installed page before any new
//!   `GMEM_MAP_IOMEM` (P32-R3 verbatim).
//! - **Typed refusals, no partial commits** — a hostile GPA
//!   (unaligned, outside the caller's aperture, colliding with another
//!   installed mirror) is refused before any door call; a mid-map
//!   door refusal unwinds the mapped prefix in reverse order (the
//!   `SYS_GMEM_MAP_RANGE` unwind convention).
//! - **I/O BARs are never mirrored** (DQ-32-10 — no ring-3 port-I/O
//!   door exists). The guest's I/O BAR write still lands in the
//!   shadow; the mirror answers `IoBarUnmirrored`.
//! - The kernel's P32-R7 exclusivity gate stays the backstop: a GPA
//!   already covered by any live tracker interval (guest RAM
//!   included) surfaces as a door refusal, wrapped in
//!   [`MirrorError::MapFailed`] — the model does not try to know the
//!   tracker, it honors the typed refusal.

#![forbid(unsafe_code)]

use super::cfgshadow::{BarKind, CfgShadow, BAR_COUNT};
use super::{ClaimedWindow, PtDoor, GMAP_RW, MAX_CLAIM_WINDOWS};

/// One page.
pub const PAGE: u64 = 0x1000;

/// Guest MMIO aperture bounds the mirror validates against — supplied
/// by the caller (the VM's memory map), not hard-coded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aperture {
    /// First byte of mappable guest-physical space.
    pub lo: u64,
    /// One past the last byte.
    pub hi: u64,
}

/// Which run of the claim's `windows[]` a BAR owns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct BarSpan {
    /// Index of the BAR's first window in `windows[]`.
    start: u8,
    /// Consecutive authored pages.
    count: u8,
}

/// One BAR's installed mirror state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Installed {
    /// The guest-chosen GPA the pages sit at (`None` = unmapped).
    gpa: u64,
    /// Whether `gpa` currently carries mapped leaves.
    mapped: bool,
    /// Still-mapped page count — the run's SUFFIX length. The unmap
    /// walk is forward, so after a refused mid-walk the surviving
    /// leaves are always the span's last `pages` pages; `program`
    /// installs the full span.
    pages: u8,
}

impl Installed {
    const EMPTY: Self = Self {
        gpa: 0,
        mapped: false,
        pages: 0,
    };
}

/// Mirror refusals — typed, no partial state left behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorError {
    /// The BAR is an I/O BAR — un-mirrored by DQ-32-10.
    IoBarUnmirrored { bar: u8 },
    /// No BAR occupies the slot, or it is a reserved encoding.
    BarAbsent { bar: u8 },
    /// The BAR decoded but the record authored no windows for it.
    NoWindows { bar: u8 },
    /// `gpa` is not page-aligned.
    Misaligned { gpa: u64 },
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
    MapFailed { bar: u8, page: u8, code: u64 },
    /// A `GMEM_UNMAP` refused during rewrite/teardown.
    UnmapFailed { bar: u8, page: u8, code: u64 },
}

impl core::fmt::Display for MirrorError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::IoBarUnmirrored { .. } => write!(f, "I/O BAR is never mirrored"),
            Self::BarAbsent { .. } => write!(f, "no BAR in slot"),
            Self::NoWindows { .. } => write!(f, "no declared windows for BAR"),
            Self::Misaligned { .. } => write!(f, "BAR GPA not page-aligned"),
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
pub struct BarMirror {
    /// The DDENV's declared windows, in authored order (`spans` bound
    /// the live range).
    windows: [ClaimedWindow; MAX_CLAIM_WINDOWS],
    /// Each BAR's run inside `windows`.
    spans: [BarSpan; BAR_COUNT],
    /// Each BAR's decoded kind, taken from the shadow at derive time.
    kinds: [BarKind; BAR_COUNT],
    /// Installed leaves per BAR.
    installed: [Installed; BAR_COUNT],
}

/// Window index → (bar owner, page offset) proof helper (33.3 /
/// DQ-33-3): a BAR's span is its declared page run — the window's
/// `phys_base` inside `[bar_base, bar_base + span_pages*PAGE)` —
/// assigned consecutively from the base. `span_pages` is the BAR's
/// ADVERTISED extent (`declared_len / PAGE`); a curated BAR
/// (`declared_len == 0`) binds nothing even though its pages exist
/// among the claim's windows.
fn derive_span(
    windows: &[ClaimedWindow],
    used: &mut [bool; MAX_CLAIM_WINDOWS],
    bar_base: u64,
    span_pages: u8,
) -> BarSpan {
    let mut span = BarSpan::default();
    let extent = u64::from(span_pages) * PAGE;
    for (i, w) in windows.iter().enumerate() {
        if used[i] {
            continue;
        }
        let in_run = w.phys_base >= bar_base && w.phys_base < bar_base + extent;
        let next_page = if span.count == 0 {
            w.phys_base == bar_base
        } else {
            w.phys_base == bar_base + u64::from(span.count) * PAGE
        };
        if in_run && next_page && span.count < span_pages {
            if span.count == 0 {
                span.start = i as u8;
            }
            span.count += 1;
            used[i] = true;
        }
    }
    span
}

impl BarMirror {
    /// Build the mirror from the claim-time shadow's decoded BARs and
    /// the DDENV-published per-page window set (33.3: one
    /// `ClaimedWindow` per IoMem cap). Windows are assigned to BARs by
    /// physical address inside each BAR's advertised extent.
    #[must_use]
    pub fn new(shadow: &CfgShadow, windows: &[ClaimedWindow]) -> Self {
        let mut stored = [ClaimedWindow {
            phys_base: 0,
            cap_slot: 0,
        }; MAX_CLAIM_WINDOWS];
        let count = windows.len().min(MAX_CLAIM_WINDOWS);
        stored[..count].copy_from_slice(&windows[..count]);

        let mut used = [false; MAX_CLAIM_WINDOWS];
        let mut spans = [BarSpan::default(); BAR_COUNT];
        let mut kinds = [BarKind::Absent; BAR_COUNT];
        for bar in 0..BAR_COUNT {
            kinds[bar] = shadow.bar_kind(bar);
            match kinds[bar] {
                BarKind::Mem32 | BarKind::Mem64 => {
                    let base = shadow.bar_base(bar) & !(PAGE - 1);
                    let pages = (shadow.declared_len(bar) / PAGE as u32)
                        .min(MAX_CLAIM_WINDOWS as u32) as u8;
                    spans[bar] = derive_span(&stored[..count], &mut used, base, pages);
                }
                _ => {}
            }
        }
        Self {
            windows: stored,
            spans,
            kinds,
            installed: [Installed::EMPTY; BAR_COUNT],
        }
    }

    /// The BAR's authored windows (`windows[span]`).
    #[must_use]
    pub fn windows(&self, bar: usize) -> &[ClaimedWindow] {
        let span = self.spans[bar];
        &self.windows[usize::from(span.start)..usize::from(span.start) + usize::from(span.count)]
    }

    /// BAR `bar`'s installed GPA when mapped.
    #[must_use]
    pub fn installed_gpa(&self, bar: usize) -> Option<u64> {
        self.installed[bar].mapped.then_some(self.installed[bar].gpa)
    }

    /// Number of pages a BAR would occupy.
    #[must_use]
    pub fn page_count(&self, bar: usize) -> usize {
        usize::from(self.spans[bar].count)
    }

    /// Every installed `(gpa, pages)` pair — the teardown leg's IoMem
    /// unmap set, in BAR order. After a partial unmap only the
    /// surviving suffix is listed (the residual the journal carries).
    pub fn installed_leaves(&self, out: &mut [u64]) -> usize {
        let mut n = 0;
        for bar in 0..BAR_COUNT {
            let inst = self.installed[bar];
            if inst.mapped {
                let live = usize::from(inst.pages);
                let first = usize::from(self.spans[bar].count) - live;
                for i in 0..live {
                    if n < out.len() {
                        out[n] = inst.gpa + (first + i) as u64 * PAGE;
                        n += 1;
                    }
                }
            }
        }
        n
    }

    /// Refuse-before-acting validation for `program` — pure checks,
    /// no door calls.
    fn validate(
        &self,
        bar: usize,
        gpa: u64,
        aperture: Aperture,
    ) -> Result<(), MirrorError> {
        let span = self.spans[bar];
        let len = u64::from(span.count) * PAGE;
        if gpa % PAGE != 0 {
            return Err(MirrorError::Misaligned { gpa });
        }
        let end = gpa
            .checked_add(len)
            .ok_or(MirrorError::RangeOverflow { gpa })?;
        if gpa < aperture.lo || end > aperture.hi {
            return Err(MirrorError::OutsideAperture {
                gpa,
                len,
                aperture,
            });
        }
        for other in 0..BAR_COUNT {
            if other == bar || !self.installed[other].mapped {
                continue;
            }
            let inst = self.installed[other];
            // Only the surviving suffix occupies leaves — a partial
            // unmap shrinks the collision interval from the front.
            let live = u64::from(inst.pages);
            let o_lo = inst.gpa + (u64::from(self.spans[other].count) - live) * PAGE;
            let o_hi = o_lo + live * PAGE;
            if gpa < o_hi && end > o_lo {
                return Err(MirrorError::Overlap {
                    gpa,
                    other_bar: other as u8,
                });
            }
        }
        Ok(())
    }

    /// Unmap `bar`'s installed pages — reverse page order on unwind,
    /// forward on deliberate teardown of the BAR.
    ///
    /// A door refusal at page `p` means that leaf is already gone
    /// door-side (the door refuses unmap only on absent leaves): the
    /// BAR keeps the surviving SUFFIX `p+1..` installed, so a retry
    /// resumes past the dead leaf and converges instead of re-walking
    /// freed leaves. `installed_leaves` still reports the residual to
    /// the teardown orderer; the returned `UnmapFailed` names the
    /// dropped page (span-absolute index).
    fn unmap_bar(&mut self, door: &mut impl PtDoor, bar: usize) -> Result<(), MirrorError> {
        if !self.installed[bar].mapped {
            return Ok(());
        }
        let inst = self.installed[bar];
        let live = usize::from(inst.pages);
        // Span index of the first live page — the killed prefix is
        // `0..first`, the live suffix `first..count`.
        let first = usize::from(self.spans[bar].count) - live;
        for i in 0..live {
            let p = first + i;
            if let Err(code) = door.gmem_unmap(inst.gpa + p as u64 * PAGE) {
                let remaining = (live - i - 1) as u8;
                self.installed[bar] = Installed {
                    gpa: inst.gpa,
                    mapped: remaining > 0,
                    pages: remaining,
                };
                return Err(MirrorError::UnmapFailed {
                    bar: bar as u8,
                    page: p as u8,
                    code,
                });
            }
        }
        self.installed[bar] = Installed::EMPTY;
        Ok(())
    }

    /// A guest BAR write's mirror leg: validate → (rewrite unmaps
    /// first) → per-page `GMEM_MAP_IOMEM` in window order.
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
                BarKind::Mem32 | BarKind::Mem64 => MirrorError::NoWindows { bar: bar as u8 },
                _ => MirrorError::BarAbsent { bar: bar as u8 },
            });
        }
        self.validate(bar, gpa, aperture)?;
        if self.installed[bar].mapped {
            self.unmap_bar(door, bar)?;
        }
        for (p, window) in self.windows(bar).iter().enumerate() {
            let target = gpa + p as u64 * PAGE;
            if let Err(code) = door.gmem_map_iomem(window.cap_slot, target, GMAP_RW) {
                // Unwind the committed prefix in reverse order.
                for back in (0..p).rev() {
                    let _ = door.gmem_unmap(gpa + back as u64 * PAGE);
                }
                return Err(MirrorError::MapFailed {
                    bar: bar as u8,
                    page: p as u8,
                    code,
                });
            }
        }
        self.installed[bar] = Installed {
            gpa,
            mapped: true,
            pages: self.spans[bar].count,
        };
        Ok(())
    }

    /// Teardown: drop every installed mirror (the orderer emits the
    /// `GMEM_UNMAP` calls via [`Self::installed_leaves`] — this clears
    /// model state after the orderer has run them).
    pub fn clear(&mut self) {
        self.installed = [Installed::EMPTY; BAR_COUNT];
    }

    /// The decoded kind the shadow reported for `bar`.
    #[must_use]
    pub fn bar_kind(&self, bar: usize) -> BarKind {
        self.kinds[bar]
    }
}
