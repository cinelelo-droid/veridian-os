//! C2 priority inheritance — pure donation bookkeeping.
//!
//! PLAN-PHASE11 11.1 / docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md
//! (RATIFIED-AMENDED 2026-09-07). This module is deliberately free of
//! `crate::` imports so the r01a-host test crate can include it by
//! `#[path]` and exercise the pure recompute/record rules directly.
//!
//! Contract anchors:
//! - D1: `effective = max(base, donated)`; the base priority is never
//!   mutated by PI.
//! - D2: a bounded, single-donor record `(donor_idx, donor_effective)`;
//!   propagation is depth-bounded and silent on overflow — never a panic.
//! - D6: donation is priority-only; `SchedContext` remains the sole
//!   CPU-time authority (this module touches no scheduling-budget state).

/// A donation record held on the recipient: `(donor_idx, donor_effective)`.
pub type DonationRecord = Option<(usize, u8)>;

/// D2: hard bound on transitive donation propagation. Chains longer than
/// this stop propagation — silently bounded, no panic.
pub const MAX_DONATION_DEPTH: usize = 4;

/// D1: the effective priority is `max(base, donated)`. The base priority is
/// never mutated by PI.
pub const fn recompute_effective(base: u8, record: DonationRecord) -> u8 {
    match record {
        Some((_, donated)) if donated > base => donated,
        _ => base,
    }
}

/// Apply a donation offer `(donor, donor_effective)` to a recipient record.
///
/// Single-donor rule (D2): at most one active donor per thread — the
/// highest-effective one. A strictly higher offer displaces the incumbent;
/// an equal offer keeps the incumbent (FIFO among equals). An offer that
/// names the incumbent donor refreshes the recorded effective in BOTH
/// directions — the release cascade must be able to lower as well as raise,
/// or an unwind could never propagate.
pub const fn apply_offer(
    current: DonationRecord,
    donor: usize,
    donor_effective: u8,
) -> DonationRecord {
    match current {
        Some((d, _)) if d == donor => Some((donor, donor_effective)),
        Some((_, cur_eff)) if cur_eff >= donor_effective => current,
        _ => Some((donor, donor_effective)),
    }
}

/// Release `donor`'s record: clears it only when the record names `donor`
/// (D3 release events). A record naming another donor is untouched, so a
/// stale or misdirected release can never strip a live donation.
pub const fn apply_release(current: DonationRecord, donor: usize) -> DonationRecord {
    match current {
        Some((d, _)) if d == donor => None,
        other => other,
    }
}

/// D2: `hops` donation hops have already propagated; another hop is allowed
/// only while strictly below the bound. Overflow stops the chain silently.
pub const fn depth_open(hops: usize) -> bool {
    hops < MAX_DONATION_DEPTH
}
