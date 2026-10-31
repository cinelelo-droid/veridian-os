//! virtio-queue integration tests @ 11b09fe3 (crates/virtio-queue/tests/).
//! `support/` is pulled in via each test's `#[path = "support/mod.rs"]`.
pub mod vio2_acceptance;
pub mod vio3_chains;
pub mod vio3_r0_regressions;
pub mod vio3_r1_authority;
pub mod vio4_ring;
pub mod vio4r4_memory_domain;
pub mod vio7a_packed_acceptance;
pub mod vio7a_r1_authority;
pub mod vio7a_r2_format_event_debug;
pub mod vio7b_packed_completion;
pub mod vio7b_packed_notification;
pub mod vio8_api_surface;
