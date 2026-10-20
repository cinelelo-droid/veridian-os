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

// The boot self-test is reachable only from the pci-program surface (the
// main-boot call requires pci-program+iommu-program; the syscall epilogue
// reads TRANSLATION_LOGGED under virtio+pci-program). Gating the module to
// that surface keeps its generic instantiations out of the default binary
// (identity gate: default .bin byte-stable).
#[cfg(feature = "pci-program")]
pub mod boot_selftest;
pub mod core;
pub mod device;
pub mod handoff;
// LANE-08 IRQ stage-1: pure MSI-X capability decode + table-entry
// encoding/placement policy (the MMIO/ECAM program sequence lives in
// `boot_selftest` behind pci-program).
pub mod msix;
// LANE-08 virtio-net MVP: pure policy (device-id classification, feature
// negotiation mask, DMA-window layout, ARP probe build/parse) —
// unconditionally compiled like `msix` so the r01a host suite mounts it.
// The hardware bring-up lives in `net_boot`, compiled only for the
// `virtio-net` feature so storage/default kernels carry zero net code.
pub mod net;
#[cfg(feature = "virtio-net")]
pub mod net_boot;
// LANE-08 virtio-rng (round-5): pure policy (device-id classification,
// feature mask, DMA-window layout) — unconditionally compiled like
// `net`/`msix` so the r01a host suite mounts it. The hardware bring-up
// lives in `rng_boot`, compiled only for the `virtio-rng` feature so
// storage/default kernels carry zero rng code.
pub mod rng;
#[cfg(feature = "virtio-rng")]
pub mod rng_boot;
pub mod queue;
// LANE-08: pure fail-closed gate for SYS_VIRTIO_SETUP_QUEUE / SYS_VIRTIO_NOTIFY
// inputs (index/size/ring-GPA vs device facts and the DMA authority).
pub mod queue_gate;
pub mod transport;
