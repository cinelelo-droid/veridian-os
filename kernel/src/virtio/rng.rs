//! # VirtIO-RNG policy (lane-08)
//!
//! Pure, host-testable half of the virtio-rng bring-up: device-id
//! classification, the feature-negotiation mask, and the kernel
//! DMA-window layout the single request queue is programmed against.
//!
//! The MMIO/IOMMU sequence that drives a real device lives in
//! [`crate::virtio::rng_boot`] behind `virtio-rng`; this module carries
//! zero `unsafe` and zero hardware access so the r01a host suite
//! executes the same arithmetic the boot path asserts.
//!
//! ## Deliberate scope cuts (fail-closed)
//!
//! * Exactly one queue — VirtIO §5.5.2 defines a single requestq
//!   (index 0); there is no tx/rx pair and no control queue.
//! * No device feature bits exist to negotiate (§5.5.3 lists none);
//!   the driver mask is VERSION_1 + IOMMU_PLATFORM only.
//! * No MSI-X arm — the completion proof is the used-ring poll (the
//!   device fills a posted descriptor synchronously on QEMU's backend;
//!   an IRQ would observe what the poll already proves). The queue is
//!   programmed with the 0xFFFF no-vector sentinel.
//! * No handoff-table registration — the device never enters
//!   `VIRTIO_DEVICES`, so no cap-bearing syscall can reach it. The
//!   consumer surface is `SYS_GET_RANDOM` over the kernel entropy pool
//!   (`crate::entropy`), refilled through the saved queue state.

use crate::virtio::transport::{VirtioPciDevice, VIRTIO_PCI_VENDOR_ID};

/// Modern non-transitional VirtIO Entropy device ID (0x1040 + 4).
pub const VIRTIO_PCI_DEVICE_ID_RNG: u16 = 0x1044;

/// Transitional VirtIO Entropy device ID (legacy/transitional).
pub const VIRTIO_PCI_DEVICE_ID_RNG_TRANSITIONAL: u16 = 0x1005;

/// `true` when `device` is a VirtIO entropy function (modern or
/// transitional). The probe accepts both IDs; capability parsing +
/// feature negotiation are identical on the modern transport.
pub const fn is_virtio_rng(device: &VirtioPciDevice) -> bool {
    device.vendor_id == VIRTIO_PCI_VENDOR_ID
        && (device.device_id == VIRTIO_PCI_DEVICE_ID_RNG
            || device.device_id == VIRTIO_PCI_DEVICE_ID_RNG_TRANSITIONAL)
}

// ── Feature negotiation ─────────────────────────────────────────────────────
//
// VirtIO §5.5.3 defines NO device-specific feature bits for the entropy
// device — the only acceptable bits are the reserved transport ones:
// VERSION_1 (mandatory on the modern transport) and IOMMU_PLATFORM
// (DMA addresses are IOVAs — required on the VT-d translated path the
// `iommu_platform=on` QEMU property advertises).

/// bit 32 — VIRTIO_F_VERSION_1: mandatory on the modern transport.
pub const VIRTIO_F_VERSION_1: u64 = 1 << 32;
/// bit 33 — VIRTIO_F_IOMMU_PLATFORM: DMA addresses are IOVAs.
pub const VIRTIO_F_IOMMU_PLATFORM: u64 = 1 << 33;

/// Every feature bit the rng driver is willing to accept. ANDing the
/// device-offered mask with this yields the driver-accepted mask; any
/// other bit (RING_EVENT_IDX bit 29, RING_PACKED bit 34, …) is ignored
/// even when the device offers it.
pub const RNG_DRIVER_FEATURE_MASK: u64 = VIRTIO_F_VERSION_1 | VIRTIO_F_IOMMU_PLATFORM;

/// Why negotiation cannot proceed — maps to a fail-closed
/// `[RNG] FAIL reason=…` marker at the boot site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RngFeatureError {
    /// The device did not offer VIRTIO_F_VERSION_1 — not a modern
    /// device; the transitional-legacy path is out of scope.
    NotModern,
}

/// Compute the driver-accepted feature dword: the intersection of
/// `offered` with [`RNG_DRIVER_FEATURE_MASK`]. Refuses when VERSION_1 is
/// missing — a legacy-only rng is out of scope.
pub fn negotiate_rng_features(offered: u64) -> Result<u64, RngFeatureError> {
    let accepted = offered & RNG_DRIVER_FEATURE_MASK;
    if accepted & VIRTIO_F_VERSION_1 == 0 {
        return Err(RngFeatureError::NotModern);
    }
    Ok(accepted)
}

// ── Kernel DMA-window layout ────────────────────────────────────────────────
//
// One PMM page (order `RNG_DMA_ORDER` = 4 KiB) holds the split ring and
// the single entropy buffer. The page is mapped 1:1 IOVA→HPA in the rng
// device's authorized DMA domain at `RNG_DMA_IOVA_BASE` — distinct from
// the blk (`G3_DMA_VADDR_BASE`) and net (`NET_DMA_IOVA_BASE`) windows so
// no two domains ever alias an IOVA.

/// Buddy order for the DMA block: 1 page = 4 KiB.
pub const RNG_DMA_ORDER: usize = 0;
/// IOVA base of the rng DMA window (also the authority range base).
pub const RNG_DMA_IOVA_BASE: u64 = 0x7000_0000;
/// Window length: 4 KiB.
pub const RNG_DMA_WINDOW_LEN: u64 = 0x1000;

/// Split-ring size programmed on the request queue.
pub const RNG_QUEUE_SIZE: u16 = 8;

/// Request queue index (VirtIO §5.5.2: requestq = 0 — the only queue).
pub const RNG_REQUEST_QUEUE: u16 = 0;

// Ring offsets inside the window (desc table 16B-aligned, avail 2B,
// used 4B — the `queue_gate::ring_extents` geometry; each region is
// padded generously so nothing abuts).
pub const RNG_DESC_OFF: u64 = 0x000; // 8×16 = 128 B used
pub const RNG_AVAIL_OFF: u64 = 0x100; // 22 B used
pub const RNG_USED_OFF: u64 = 0x140; // 70 B used
/// Entropy buffer offset: the device writes RNG_BUF_LEN bytes here.
pub const RNG_BUF_OFF: u64 = 0x200;
/// Bytes requested per posted descriptor — exactly the kernel entropy
/// pool's capacity, so one completion tops the pool up in a single
/// `fill` call.
pub const RNG_BUF_LEN: u64 = crate::entropy::ENTROPY_POOL_SIZE as u64;

/// `true` when the layout is internally consistent — every region inside
/// the window, spec alignments, the buffer clear of the used ring.
/// Checked at compile time below and re-asserted in the host suite.
pub const fn layout_valid() -> bool {
    RNG_USED_OFF + 4 + (RNG_QUEUE_SIZE as u64) * 8 <= RNG_BUF_OFF
        && RNG_BUF_OFF + RNG_BUF_LEN <= RNG_DMA_WINDOW_LEN
        && RNG_DESC_OFF % 16 == 0
        && RNG_AVAIL_OFF % 2 == 0
        && RNG_USED_OFF % 4 == 0
}

const _: () = assert!(layout_valid());
