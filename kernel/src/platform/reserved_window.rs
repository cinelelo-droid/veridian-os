//! # SEC-02 — one definition of the declared reserved/MMIO window
//!
//! The slot-20 reserved window is named in two places that used to be
//! derived independently, and that divergence is what let an unowned
//! retype mint a capability:
//!
//! - the `Generic(0x20)` inventory record was authored at
//!   `BootResourceHints::reserved_page` ("first non-Usable memory-map
//!   region", `main.rs`), while
//! - the slot-20 untyped was carved at the first *eligible*
//!   `Reserved`/`MMIO` region (`cap/space.rs`, F-UR-6, no fallback).
//!
//! On the integrated baseline those were different pages: the record
//! described a page nobody retypes, and the page Ring 3 *could* retype
//! (`0x800000`) was declared by nobody. The §1.3 declared-window
//! ownership gate in `retype_into_slot` only refuses a retype window
//! that overlaps an authored record, so it never covered the retypeable
//! page — an unowned caller minted an IoMem cap over real MMIO
//! (bootcheck Phase 7 Part 4 leg 3, `[init] ERROR: unowned
//! declared-window retype minted a cap!`).
//!
//! This module is the single definition both sides consume. It is a
//! pure function of plain data — no kernel globals, no `crate::`
//! references — so the host suite can drive every case, including the
//! divergence that no behavioural test of the gate itself can reach.
//!
//! ## Polarity
//!
//! The carve has all the eligibility facts (kernel-owned MMIO,
//! ACPI-programmed MMIO, bootloader reserved ranges, the framebuffer,
//! window expressibility) and therefore *defines* the window. The gate
//! consumes the published decision. A recorded base that is not itself
//! eligible is never carved: naming a page the eligibility scan rejects
//! would hand out authority over a page the kernel does not own.

/// The reserved/MMIO window: `len` bytes of physical memory starting at
/// `base`, 4 KiB-aligned by construction of its callers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ReservedWindow {
    pub base: u64,
    pub len: u64,
}

impl ReservedWindow {
    /// Does `[phys, phys + size)` intersect this window?
    #[must_use]
    pub const fn overlaps(&self, phys: u64, size: u64) -> bool {
        self.len != 0 && size != 0 && phys < self.base + self.len && self.base < phys + size
    }
}

/// Image-versioned refusal signature for the declared-window ownership
/// gate.
///
/// It must be distinguishable on the serial wire from every other
/// `SYS_RETYPE` refusal -- in particular from
/// `invalid capability pointer`, which is what an EMPTY source slot
/// produces. Those are two different defences ("the gate refused" vs
/// "there was no cap to retype") and a boot log that cannot separate
/// them does not prove the gate.
///
/// Style follows `[CONSOLE] refusal-gate F-L1-BUSY-1`: the id names the
/// lane and the counter, so a stale image is visible at a glance.
pub const GATE_REFUSAL: &str =
    "refusal-gate F-L7-SEC02-1: unowned IoMem retype over a declared device window refused";

/// What the ownership gate must do for a window a carve installed.
///
/// Every carve site must state this at the carve, so a window created by
/// a future path cannot be silently ungated: the policy is a required
/// field of [`PublishedWindow`], not an implicit default.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GatePolicy {
    /// An unowned `IoMem` retype over this window is refused
    /// (`GATE_REFUSAL`). This is the reserved-page carve.
    RequireOwnership,
    /// Deliberately ungated, with the reason recorded here. The reason
    /// is documentation-as-data: it is what a reviewer reads instead of
    /// guessing why one window has no gate.
    Exempt(&'static str),
}

/// A window a carve installed, with the device whose claim authorizes it
/// and the gate policy that applies.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PublishedWindow {
    pub window: ReservedWindow,
    /// Platform device id (namespace `DECLARED_DEVICE_NAMESPACE`) whose
    /// live claim is the authority for this window.
    pub device_id: u64,
    pub policy: GatePolicy,
}

/// Capacity of the published set. One slot per MMIO carve in
/// `create_root_cspace`; a push beyond this is refused rather than
/// silently dropping a window (a dropped window would be an ungated one).
pub const MAX_PUBLISHED_WINDOWS: usize = 4;

/// The windows the carves installed. `None` slots are unused; order is
/// carve order.
pub type PublishedWindows = [Option<PublishedWindow>; MAX_PUBLISHED_WINDOWS];

/// Publish `entry` into the first free slot.
///
/// Returns `false` when the set is full -- the caller must treat that as
/// a carve failure, never as "publish nothing and carry on".
pub fn publish(set: &mut PublishedWindows, entry: PublishedWindow) -> bool {
    // Idempotent by value: EVERY cspace root creation re-runs the same
    // carves (init's SystemManager root and then each spawned domain's
    // Minimal root), and they all resolve to the same physical pages.
    // Without this dedupe the set would fill after a handful of roots and
    // the next `publish` would fail -- turning a bookkeeping array into a
    // cspace-creation failure for the fifth domain.
    for slot in set.iter() {
        if *slot == Some(entry) {
            return true;
        }
    }
    for slot in set.iter_mut() {
        if slot.is_none() {
            *slot = Some(entry);
            return true;
        }
    }
    false
}

/// Is any published window overlapping `[phys, phys + size)` gated?
///
/// Returns the first `RequireOwnership` entry that overlaps, or `None`.
/// `Exempt` entries are skipped *by policy*, and the reason stays
/// attached to the entry for the reviewer.
#[must_use]
pub fn gated_overlap(set: &PublishedWindows, phys: u64, size: u64) -> Option<PublishedWindow> {
    set.iter().flatten().copied().find(|entry| {
        entry.policy == GatePolicy::RequireOwnership && entry.window.overlaps(phys, size)
    })
}

/// Device id of the `Generic(0x20)` reserved-page record in the
/// platform namespace (mirrors
/// `platform::wiring::DECLARED_RESERVED_PAGE_DEVICE_ID`, which is
/// feature-gated; this module is not, because the ownership gate must
/// consult it on every profile).
pub const RESERVED_PAGE_DEVICE_ID: u64 = 2;

/// Device id of the `Display` framebuffer record (mirrors
/// `platform::wiring::DECLARED_FRAMEBUFFER_DEVICE_ID`; same reason as
/// above -- this module is unconditional).
pub const FRAMEBUFFER_DEVICE_ID: u64 = 1;

/// Page size used by the framebuffer derivation. Duplicated numerically
/// rather than imported so this module stays free of `crate::` (the host
/// suite compiles it standalone); pinned against the real constant by
/// `framebuffer_derivation_is_page_aligned` and the `const _` assert in
/// `cap/space.rs`.
pub const FRAMEBUFFER_PAGE_SIZE: u64 = 4096;

/// The framebuffer window, derived once from bootinfo's `(base, size)`.
///
/// This exists because the framebuffer was named by **three** independent
/// derivations that disagreed:
///
/// - the carve (`cap/space.rs`) used the *raw* `fb.address` with
///   `checked_ilog2(fb.size)` — unaligned base, floor length;
/// - the inventory hint (`main.rs`) used an aligned-down base with
///   `next_power_of_two()` — a length that can exceed the buffer;
/// - the `Display` record (`platform/wiring.rs:252`) bound the hint's
///   length as `_len` and **discarded it**, declaring a hardcoded
///   `0x1000` instead.
///
/// So the record described 4 KiB of a ~4 MiB buffer, and the carve
/// published a window with a different base. Both are now products of
/// this one function.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FramebufferDerivation {
    /// The window both the carve and the record must name.
    pub window: ReservedWindow,
    /// `log2(window.len)` — the `size_bits` of the slot-21 Untyped.
    pub size_bits: u8,
}

/// Derive the framebuffer window from bootinfo's `(base, size)`.
///
/// `None` when the buffer cannot be expressed as at least one whole page
/// (zero-sized, or an overflow) — the carve then mints nothing, matching
/// the previous `checked_ilog2` drop for a zero-sized framebuffer.
///
/// Shape rules, each deliberate:
///
/// - **Base aligned down.** `MmioWindow::new` rejects a base that is not
///   page-aligned and firmware GOP bases are not guaranteed to be, so the
///   window is the page-aligned span *covering* the buffer (base down,
///   end up). This is what `main.rs` already did, and aligning the carve
///   the same way is what makes the two agree.
/// - **Floor length (F-CNODE-1-4).** The window must never cover more
///   than the real framebuffer: ceil would claim up to 2x past the
///   device. Floor of the aligned span is therefore the largest
///   expressible object that stays inside it.
#[must_use]
pub fn derive_framebuffer_window(fb_base: u64, fb_size: u64) -> Option<FramebufferDerivation> {
    if fb_size == 0 {
        return None;
    }
    let mask = FRAMEBUFFER_PAGE_SIZE - 1;
    let base = fb_base & !mask;
    let end = fb_base.checked_add(fb_size)?.checked_add(mask)? & !mask;
    let span = end.checked_sub(base)?;
    let size_bits = span.checked_ilog2()?;
    // A window smaller than one page is not expressible as a retypeable
    // object at all: fail closed rather than round up into a neighbour.
    if size_bits < 12 {
        return None;
    }
    Some(FramebufferDerivation {
        window: ReservedWindow {
            base,
            len: 1u64 << size_bits,
        },
        size_bits: size_bits as u8,
    })
}

/// One memory-map region, with the caller's eligibility verdict already
/// folded in (`blocked` = kernel-owned MMIO, ACPI-programmed MMIO,
/// bootloader-reserved range, framebuffer, or an inexpressible window).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Candidate {
    /// Region base, page-aligned.
    pub base: u64,
    /// Region length in bytes.
    pub len: u64,
    /// `true` when any exclusion applies — the region may never be
    /// carved or declared.
    pub blocked: bool,
}

/// Why nothing was carved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NothingReason {
    /// No declared base, and no region passed eligibility.
    NoEligibleRegion,
    /// A declared base was supplied but no eligible region starts there —
    /// the SEC-02 divergence. Carving the first eligible region instead
    /// would expose a page the declaration does not name.
    DeclaredBaseNotEligible,
}

/// The carve decision.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CarveDecision {
    /// Carve exactly this window as the slot-20 untyped.
    Carve(ReservedWindow),
    /// Carve nothing, for the stated reason.
    Nothing(NothingReason),
}

impl CarveDecision {
    /// The carved window, if any.
    #[must_use]
    pub const fn window(self) -> Option<ReservedWindow> {
        match self {
            CarveDecision::Carve(window) => Some(window),
            CarveDecision::Nothing(_) => None,
        }
    }
}

/// Decide the reserved/MMIO window.
///
/// - `declared` — the window an inventory record already names, when one
///   is authored. `None` when nothing is declared (no inventory
///   profile), in which case the first eligible region wins.
/// - `candidates` — memory-map regions in map order.
/// - `object_size` — the minimum extent the carve can express
///   (`1 << size_bits`).
///
/// With a declaration, only that exact base is admissible: an eligible
/// region elsewhere is **not** a substitute, because the ownership gate
/// keys off the declared window and would not cover it. Without one, the
/// first eligible region is carved, which keeps the default kernel
/// profile's behaviour unchanged.
pub fn decide_reserved_window(
    declared: Option<ReservedWindow>,
    candidates: impl Iterator<Item = Candidate>,
    object_size: u64,
) -> CarveDecision {
    let mut first_eligible: Option<ReservedWindow> = None;
    for candidate in candidates {
        if candidate.blocked || candidate.len < object_size {
            continue;
        }
        match declared {
            Some(declared) => {
                if candidate.base == declared.base {
                    return CarveDecision::Carve(declared);
                }
            }
            None => {
                if first_eligible.is_none() {
                    first_eligible = Some(ReservedWindow {
                        base: candidate.base,
                        len: candidate.len,
                    });
                }
            }
        }
    }
    match (declared, first_eligible) {
        // A declaration that cannot be honoured is a wiring defect, not a
        // licence to pick a different page.
        (Some(_), _) => CarveDecision::Nothing(NothingReason::DeclaredBaseNotEligible),
        (None, Some(window)) => CarveDecision::Carve(window),
        (None, None) => CarveDecision::Nothing(NothingReason::NoEligibleRegion),
    }
}
