//! New Phase 2 tests (immutability/golden/negative/broker/ownership).
pub mod manifest_immutability;
pub mod broker_negative_baseline;
pub mod golden_madt;
pub mod pmm_reservation;
pub mod ownership;
pub mod broker_delivery;

/// F-BH2-5: BootloaderReclaimable release (production PMM mount).
pub mod pmm_bootloader_reclaim;
