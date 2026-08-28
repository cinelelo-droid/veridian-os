//! # VirtIO (Phase 4 port)
//!
//! Transport-neutral VirtIO core, queue (split + packed), and device-model
//! types, ported by adaptation (Path A) from the sealed
//! `veridian-virtio-core-sandbox` @ `11b09fe335bf0b47ebd00b7849f95c634feb2f74`
//! (PHASE2-SANDBOX-BASELINE §1.3; merge map `kernel/docs/phase4/MERGE-MAP-PHASE4.md`).
//!
//! ## C-13 (authority-parametric core)
//!
//! The core, queue, and device subtrees are `no_std`, allocation-free, and `#![forbid(unsafe_code)]`.
//! The C-11 gated PCI transport (`transport.rs`) contains hardware MMIO accessors
//! compiled strictly behind `#[cfg(feature = "pci-program")]`.

#![allow(dead_code)]
#![allow(unused_imports)]

/// One-shot latch ensuring only a single round-trip verdict is ever accepted.
pub static ROUNDTRIP_LATCHED: ::core::sync::atomic::AtomicBool =
    ::core::sync::atomic::AtomicBool::new(false);

pub mod boot_selftest;
pub mod core;
pub mod device;
pub mod handoff;
pub mod queue;
pub mod transport;
