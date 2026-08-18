//! # VirtIO (Phase 4 port)
//!
//! Transport-neutral VirtIO core, queue (split + packed), and device-model
//! types, ported by adaptation (Path A) from the sealed
//! `veridian-virtio-core-sandbox` @ `11b09fe335bf0b47ebd00b7849f95c634feb2f74`
//! (PHASE2-SANDBOX-BASELINE §1.3; merge map `kernel/docs/phase4/MERGE-MAP-PHASE4.md`).
//!
//! ## C-13 (authority-parametric core)
//!
//! All modules here are `no_std`, allocation-free, and `#![forbid(unsafe_code)]`.
//! No PCI/MMIO/host-DMA knowledge lives in this tree: the port accepts a
//! domain/authority handle and never programs concrete DMA or physical
//! addresses itself. Concrete DMA binding (IOVA allocation, IOMMU mapping,
//! BAR/config MMIO) lives only in the C-11 gated layers (pci-program transport
//! and broker→CSpace handoff), added in later steps.

#![forbid(unsafe_code)]
// S1: the port is not yet wired into the boot path (S2 transport / S3 handoff),
// so the library `pub use` re-exports and items are not yet consumed from a
// bin-crate caller. Suppress the resulting dead-code / unused-import lints
// until the consumers land.
#![allow(dead_code)]
#![allow(unused_imports)]

pub mod core;
pub mod device;
pub mod queue;
