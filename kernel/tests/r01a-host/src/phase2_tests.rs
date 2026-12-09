//! New Phase 2 tests (immutability/golden/negative/broker/ownership).
pub mod manifest_immutability;
pub mod broker_negative_baseline;
pub mod golden_madt;
pub mod pmm_reservation;
pub mod ownership;
pub mod broker_delivery;
#[cfg(test)]
pub mod pte_audit_boot;
