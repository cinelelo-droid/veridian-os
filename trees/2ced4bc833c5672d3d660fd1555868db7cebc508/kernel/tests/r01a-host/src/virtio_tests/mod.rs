//! Phase 4 S1: VirtIO Core sandbox test suite (virtio-core + virtio-queue)
//! mounted as host-test modules. Imports rewritten from the sandbox crate
//! names (`virtio_core::`, `virtio_queue::`, `virtio_test_support::`) to the
//! mounted kernel paths. Bodies unchanged (adapt-not-rewrite; per-file diffs
//! in `kernel/logs/phase4/adaptation-diffs/`).

pub mod core;
pub mod driver_simulation;
pub mod handoff;
pub mod iommu_integration;
pub mod queue;
pub mod transport;
