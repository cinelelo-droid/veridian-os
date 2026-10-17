//! New Phase 2 tests (immutability/golden/negative/broker/ownership).
pub mod manifest_immutability;
pub mod broker_negative_baseline;
pub mod golden_madt;
pub mod pmm_reservation;
// LANE-09: PMM frame-exhaustion boundary — clean refusal, drained-state
// bookkeeping consistency, alloc-after-free, bounded subset recovery,
// a descending-order drain ladder, and a LIFO free-all scaling
// diagnostic backing the live QEMU probe's order-0 drain shape
// (kernel/src/mm/exhaustion_probe.rs, feature lane09-frame-exhaustion-probe).
pub mod pmm_frame_exhaustion;
pub mod ownership;
pub mod broker_delivery;
