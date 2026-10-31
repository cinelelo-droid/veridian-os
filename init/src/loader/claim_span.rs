//! Phase 36.2 (P36-R4 / DQ-36-6(a)): the claim-span contract — the
//! resolve-time preflight that makes a spec's declared slots
//! inviolable.
//!
//! Three recorded collisions define the defect class (P33-R4):
//! per-page claim-mint growth swallowing declared slots — the e1000
//! window `40..110` over the pt spec's doorbell pair `48/49` (33.4
//! flag, commit `21ff5f8`), the grown vblk window `64..70` over the
//! sync pair `67/68` + evidence slot `69` (27.8/F-4, `d47d762`/
//! `d359217` region), and the vfs staging window's real demand
//! `600..642` overrunning its declared `600..639` (the G4 lane — an
//! init-root instance of the same class). Window-vs-window alone was
//! the proven-insufficient surface: none of the three was a claim
//! against a claim.
//!
//! The contract is two independent checks, both on bounds — never on
//! slot lists (the DQ-36-6(a) disposition):
//!
//!   * every computed claim window lands INSIDE the spec's declared
//!     `claim_span` (allocator-aware placement — a window can never
//!     sprawl past its declared territory), and
//!   * every computed claim window is DISJOINT from the spec's
//!     declared non-claim child slots — the bootstrap pair always;
//!     the sync pair when `sync` is declared; the frozen
//!     `DOMAIN_SERVICE_*` band when `service` is declared; the spec's
//!     `reserved_slot` when declared (e.g. the evidence DmaDomain at
//!     `DOMAIN_DMA_EVIDENCE_SLOT`, a self-retyped IRQ notification).
//!
//! Declared non-claim slots may sit INSIDE the claim span as interior
//! gaps — a span is a bound on where windows may land, not an
//! assertion that every covered slot is claim territory (the ptvblk
//! vmm's windows straddle its sync pair at 112/113).
//!
//! The DOMAIN_SERVICE band and a spec's `reserved_slot` are defended
//! CONDITIONALLY — only for the spec that declares them. The vmm's
//! e1000 window `40..111` legitimately covers 73 and 96..102 because
//! the vmm spec carries no service and no evidence slot; an
//! unconditional band defense would refuse a green spec.
//!
//! Pure geometry — no syscalls, no allocation. `spawn_driver_domain`
//! builds the inputs from the spec and runs `check_window` per
//! resolved request; the host harness mounts this file by `#[path]`
//! and drives the same checks against the recorded collision shapes.

use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_IRQ_NOTIF_SLOT, DOMAIN_SERVICE_REGISTRY_SLOT, SlotSpan,
};

/// Child root-CNode bound — the loader authors every driver domain's
/// root at radix 12, so claim-window slots are `< 4096`.
pub const CHILD_CNODE_SLOTS: u64 = 1 << 12;

/// Reserved-span capacity: the bootstrap pair (one span) + the sync
/// pair (two singletons) + the DOMAIN_SERVICE band (one) + the spec's
/// declared `reserved_slot` (one).
pub const RESERVED_SPAN_CAP: usize = 5;

/// The declared non-claim child-CNode slots a spec defends — P36-R4's
/// "inviolable declared slots" enumerated as spans:
///
///   * the Minimal-root bootstrap pair `0..2` — self CNode + bootstrap
///     Untyped, provisioned before any claim runs;
///   * the `sync` choreography pair `child_i2d_slot`/`child_d2i_slot`
///     when the spec declares one;
///   * the frozen `DOMAIN_SERVICE_*` band `96..=102` when the spec
///     declares a `service` (the mint surface exists only then);
///   * the spec's `reserved_slot` when declared — a further non-claim
///     slot the domain occupies (the blk evidence `DmaDomain` at
///     `DOMAIN_DMA_EVIDENCE_SLOT`; tcg_driver's self-retyped IRQ
///     notification at 40).
///
/// Anchors and stage/grant slots are init-root slots — a different
/// CNode than the child claim window, defended init-side (occupied-slot
/// mint refusals + the `stage_span` bound); they do not belong in this
/// set.
pub struct ReservedSpans {
    /// The declared reserved spans; only `spans[..len]` is live.
    pub spans: [SlotSpan; RESERVED_SPAN_CAP],
    /// Count of live spans.
    pub len: usize,
}

impl ReservedSpans {
    /// Build a spec's defended set. `sync_pair` is the spec's declared
    /// child-side notification slots `(i2d, d2i)` when it carries a
    /// choreography; `service` is `spec.service.is_some()`; `pinned`
    /// is `spec.reserved_slot`.
    pub fn build(sync_pair: Option<(u64, u64)>, service: bool, pinned: Option<u64>) -> Self {
        let mut set = Self {
            spans: [SlotSpan::EMPTY; RESERVED_SPAN_CAP],
            len: 0,
        };
        set.spans[set.len] = SlotSpan { base: 0, limit: 2 };
        set.len += 1;
        if let Some((i2d, d2i)) = sync_pair {
            set.spans[set.len] = SlotSpan {
                base: i2d,
                limit: i2d + 1,
            };
            set.len += 1;
            set.spans[set.len] = SlotSpan {
                base: d2i,
                limit: d2i + 1,
            };
            set.len += 1;
        }
        if service {
            set.spans[set.len] = SlotSpan {
                base: DOMAIN_SERVICE_REGISTRY_SLOT,
                limit: DOMAIN_SERVICE_IRQ_NOTIF_SLOT + 1,
            };
            set.len += 1;
        }
        if let Some(slot) = pinned {
            set.spans[set.len] = SlotSpan {
                base: slot,
                limit: slot + 1,
            };
            set.len += 1;
        }
        set
    }

    /// The lowest declared slot `window` covers, when it covers one —
    /// deterministic for the journal's verbatim refusal record.
    pub fn covered(&self, window: SlotSpan) -> Option<u64> {
        let mut hit = None;
        for span in &self.spans[..self.len] {
            if span.intersects(window) {
                let slot = span.base.max(window.base);
                hit = Some(hit.map_or(slot, |h: u64| h.min(slot)));
            }
        }
        hit
    }
}

/// The typed refusal a claim window earns at preflight — each variant
/// maps to its own verbatim journal line at the spawn site.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClaimSpanRefusal {
    /// Window escaped the child-root bounds (the bootstrap pair or the
    /// radix bound) — the pre-existing `out of child CNode range`
    /// refusal, kept verbatim.
    ChildBounds,
    /// Window lands at least partly outside the spec's declared
    /// `claim_span`.
    SpanEscape,
    /// Window covers a declared non-claim child slot — the P33-R4
    /// defect. Carries the lowest covered slot.
    ReservedSlot(u64),
    /// Window intersects a previously resolved window in the same
    /// spec — the pre-existing window-vs-window check, kept verbatim.
    WindowOverlap,
}

/// One computed claim window against the spec's declared contract —
/// run at resolve time, before any object is minted. `prior` is the
/// earlier requests' windows in declaration order.
pub fn check_window(
    window: SlotSpan,
    claim_span: SlotSpan,
    reserved: &ReservedSpans,
    prior: &[SlotSpan],
) -> Result<(), ClaimSpanRefusal> {
    if window.base < 2 || window.limit > CHILD_CNODE_SLOTS {
        return Err(ClaimSpanRefusal::ChildBounds);
    }
    if !claim_span.contains_span(window) {
        return Err(ClaimSpanRefusal::SpanEscape);
    }
    if let Some(slot) = reserved.covered(window) {
        return Err(ClaimSpanRefusal::ReservedSlot(slot));
    }
    if prior.iter().any(|p| p.intersects(window)) {
        return Err(ClaimSpanRefusal::WindowOverlap);
    }
    Ok(())
}

/// The staging side of the contract (the vfs `600..642`-over-`600..639`
/// collision): the spec's real staging demand — every PT_LOAD page +
/// stack + DDENV — must fit inside its declared `stage_span`. Run at
/// preflight so an overrun refuses the spawn before any object is
/// minted.
pub fn stage_demand_fits(span: SlotSpan, demand_pages: u64) -> bool {
    match span.base.checked_add(demand_pages) {
        Some(end) => end <= span.limit,
        None => false,
    }
}
