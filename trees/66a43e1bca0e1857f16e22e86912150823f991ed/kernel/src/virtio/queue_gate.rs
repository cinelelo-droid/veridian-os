//! # VirtIO Queue-Setup Gate (LANE-08)
//!
//! Fail-closed input validation for `SYS_VIRTIO_SETUP_QUEUE` and the
//! `SYS_VIRTIO_NOTIFY` doorbell index. The gate sits between the syscall
//! register-decode layer and the `pci-program`-gated MMIO surface: every
//! caller-supplied quantity (queue index, ring size, and the three ring
//! GPAs) is proven against device-reported facts and the broker-issued
//! DMA authority BEFORE any MMIO write programs the hardware queue.
//!
//! The module is pure — no MMIO, no `unsafe`, no allocation — so the host
//! suite (`r01a-host`, `virtio_queue_gate` module) exercises the exact
//! functions the syscall path calls.

use crate::platform::broker::authority::{DmaDomainAuthority, DmaPermissions, IntegrationError};

/// Per-device tracked-queue table capacity. Devices may legally report a
/// larger `num_queues`; an index at or above this bound is rejected
/// fail-closed (the kernel cannot record its armed state — an unbounded
/// index would silently alias queue 0's doorbell).
pub const MAX_TRACKED_QUEUES: usize = 16;

/// Split-ring descriptor-table alignment (VirtIO 1.1 §2.8.1 / PCI §4.1.5.1.4).
pub const DESC_ALIGN: u64 = 16;
/// Available-ring alignment.
pub const AVAIL_ALIGN: u64 = 2;
/// Used-ring alignment.
pub const USED_ALIGN: u64 = 4;

/// Byte extent of the modern common-config register file the kernel
/// touches (queue_used ends at 0x38). Cap-supplied `common.offset` is
/// untrusted input — accesses past the granted BAR would read/write a
/// different register file (or unmapped space).
pub const COMMON_CFG_EXTENT: u64 = 0x38;

/// Width of the queue doorbell write (a single `le16`).
pub const NOTIFY_REG_WIDTH: u64 = 2;
/// Width of the ISR status byte read.
pub const ISR_REG_WIDTH: u64 = 1;

/// One armed queue's recorded programming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmedQueue {
    /// Absolute byte offset of this queue's doorbell register inside the
    /// granted BAR (notify cap offset + queue_notify_off * multiplier),
    /// proven inside `bar_len` at setup time.
    pub notify_offset: u64,
    /// Programmed ring size (nonzero power of two, ≤ device max).
    pub size: u16,
}

/// Which ring region a diagnostic names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingRegion {
    /// Descriptor table (device-read).
    Desc,
    /// Available ring (device-read).
    Avail,
    /// Used ring (device-written).
    Used,
}

/// Typed rejections for the setup/notify gates. The syscall layer maps
/// every variant to `u64::MAX`; the variants exist so host tests can pin
/// exactly which check fired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueGateError {
    /// `queue_idx` did not fit in `u16` (no silent `as u16` truncation).
    IndexTruncated,
    /// `queue_idx` is at or beyond the device-reported `num_queues`.
    IndexOutOfRange {
        /// Rejected index.
        index: u16,
        /// Device-reported queue count.
        num_queues: u16,
    },
    /// `queue_idx` is inside `num_queues` but beyond the tracked table —
    /// the kernel could not record its armed state.
    IndexNotTracked {
        /// Rejected index.
        index: u16,
    },
    /// The device reports a maximum size of 0 for this index (queue
    /// absent per spec §4.1.4.2).
    QueueAbsent {
        /// Rejected index.
        index: u16,
    },
    /// `queue_size` did not fit in `u16`.
    SizeTruncated,
    /// `queue_size` is zero, not a power of two, or above the
    /// device-reported maximum for this queue.
    SizeInvalid {
        /// Rejected size.
        size: u16,
        /// Device-reported maximum ring size.
        device_max: u16,
    },
    /// A ring base GPA failed its mandated alignment.
    Misaligned {
        /// Offending region.
        region: RingRegion,
        /// Supplied GPA.
        addr: u64,
        /// Required alignment in bytes.
        align: u64,
    },
    /// A ring's byte extent is not fully inside a DMA-authorized window
    /// granting the access the device actually performs on that region.
    NotAuthorized {
        /// Offending region.
        region: RingRegion,
        /// Authority-layer rejection (`RangeNotAuthorized`,
        /// `PermissionDenied`, `RangeOverflow`, `EmptyDescriptor`).
        err: IntegrationError,
    },
    /// Ring byte-length arithmetic overflowed (unreachable for a `u16`
    /// size, kept as a fail-closed guard).
    GeometryOverflow,
    /// The queue is already configured — re-programming a live queue
    /// would silently retarget an armed DMA surface.
    AlreadyConfigured {
        /// Rejected index.
        index: u16,
    },
    /// Notify rejected: the index did not fit `u16`, or names a queue
    /// that was never armed.
    NotifyRejected {
        /// Raw supplied index.
        index: u64,
    },
}

/// Raw syscall arguments for one `SYS_VIRTIO_SETUP_QUEUE` request.
#[derive(Debug, Clone, Copy)]
pub struct QueueSetupArgs {
    /// RDI+1: queue index (must fit `u16`, < `num_queues`).
    pub queue_index: u64,
    /// Ring size (must fit `u16`, nonzero power of two ≤ device max).
    pub queue_size: u64,
    /// Descriptor-table base IOVA.
    pub desc_iova: u64,
    /// Available-ring base IOVA.
    pub avail_iova: u64,
    /// Used-ring base IOVA.
    pub used_iova: u64,
}

/// Setup quantities after the gate has proven them — the only shape the
/// MMIO programming layer ever sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidatedQueueSetup {
    /// Proven queue index.
    pub index: u16,
    /// Proven ring size.
    pub size: u16,
    /// Descriptor-table base IOVA.
    pub desc_iova: u64,
    /// Available-ring base IOVA.
    pub avail_iova: u64,
    /// Used-ring base IOVA.
    pub used_iova: u64,
}

/// Split-ring byte extents (event-idx-inclusive layout, VirtIO §2.8):
/// `desc = 16·size`, `avail = 6 + 2·size`, `used = 6 + 8·size`.
/// The containment proof covers the maximum extent the device may touch;
/// a caller that sized for the no-EVENT_IDX layout at the window edge is
/// rejected (fail-closed), not silently granted a shorter probe.
pub fn ring_extents(size: u16) -> Result<(u64, u64, u64), QueueGateError> {
    let s = u64::from(size);
    let desc = s.checked_mul(16).ok_or(QueueGateError::GeometryOverflow)?;
    let avail = s
        .checked_mul(2)
        .and_then(|v| v.checked_add(6))
        .ok_or(QueueGateError::GeometryOverflow)?;
    let used = s
        .checked_mul(8)
        .and_then(|v| v.checked_add(6))
        .ok_or(QueueGateError::GeometryOverflow)?;
    Ok((desc, avail, used))
}

/// MMIO window bound: `[offset, offset + width)` must lie inside the
/// granted BAR extent. Cap/device-supplied offsets are untrusted input in
/// the single-grant model — a wild offset would volatile-access space
/// outside the mapped grant. Overflow is a failure, never a wrap.
pub fn mmio_within_grant(offset: u64, width: u64, grant_len: u64) -> bool {
    match offset.checked_add(width) {
        Some(end) => end <= grant_len,
        None => false,
    }
}

/// Whether `raw_index` fits `u16` and is below `num_queues` — the cheap
/// pre-check the syscall uses to decide whether selecting the queue to
/// read its device max is meaningful (out-of-range selects are
/// spec-harmless but pointless).
pub fn index_selectable(raw_index: u64, num_queues: u16) -> bool {
    matches!(u16::try_from(raw_index), Ok(i) if i < num_queues)
        && raw_index < MAX_TRACKED_QUEUES as u64
}

/// Full setup validation. `authority` is the entry's broker-issued DMA
/// authority; `num_queues` and `device_max_size` are device-reported
/// facts read from common config by the caller (0 max when the queue was
/// not selectable); `queues` is the entry's tracked armed table.
///
/// Check order is fail-closed: decode → device bounds → tracked bounds →
/// absent → size → double-setup → alignment → DMA authorization.
pub fn validate_queue_setup<const R: usize, const Q: usize>(
    authority: &DmaDomainAuthority<R>,
    num_queues: u16,
    device_max_size: u16,
    queues: &[Option<ArmedQueue>; Q],
    args: &QueueSetupArgs,
) -> Result<ValidatedQueueSetup, QueueGateError> {
    let index =
        u16::try_from(args.queue_index).map_err(|_| QueueGateError::IndexTruncated)?;
    if index >= num_queues {
        return Err(QueueGateError::IndexOutOfRange { index, num_queues });
    }
    if usize::from(index) >= queues.len() {
        return Err(QueueGateError::IndexNotTracked { index });
    }
    if device_max_size == 0 {
        return Err(QueueGateError::QueueAbsent { index });
    }
    let size =
        u16::try_from(args.queue_size).map_err(|_| QueueGateError::SizeTruncated)?;
    if size == 0 || !size.is_power_of_two() || size > device_max_size {
        return Err(QueueGateError::SizeInvalid {
            size,
            device_max: device_max_size,
        });
    }
    if queues[usize::from(index)].is_some() {
        return Err(QueueGateError::AlreadyConfigured { index });
    }
    if args.desc_iova % DESC_ALIGN != 0 {
        return Err(QueueGateError::Misaligned {
            region: RingRegion::Desc,
            addr: args.desc_iova,
            align: DESC_ALIGN,
        });
    }
    if args.avail_iova % AVAIL_ALIGN != 0 {
        return Err(QueueGateError::Misaligned {
            region: RingRegion::Avail,
            addr: args.avail_iova,
            align: AVAIL_ALIGN,
        });
    }
    if args.used_iova % USED_ALIGN != 0 {
        return Err(QueueGateError::Misaligned {
            region: RingRegion::Used,
            addr: args.used_iova,
            align: USED_ALIGN,
        });
    }

    let (desc_len, avail_len, used_len) = ring_extents(size)?;

    // Per-region access matches what the device performs on it
    // (§2.8 split rings): the descriptor table and available ring are
    // device-READ; the used ring is device-WRITTEN. Containment inside a
    // DMA-authorized window with those permissions is required for each.
    for (region, iova, len, perms) in [
        (
            RingRegion::Desc,
            args.desc_iova,
            desc_len,
            DmaPermissions::DEVICE_READ,
        ),
        (
            RingRegion::Avail,
            args.avail_iova,
            avail_len,
            DmaPermissions::DEVICE_READ,
        ),
        (
            RingRegion::Used,
            args.used_iova,
            used_len,
            DmaPermissions::DEVICE_WRITE,
        ),
    ] {
        authority
            .authorize(iova, len, perms)
            .map_err(|err| QueueGateError::NotAuthorized { region, err })?;
    }

    Ok(ValidatedQueueSetup {
        index,
        size,
        desc_iova: args.desc_iova,
        avail_iova: args.avail_iova,
        used_iova: args.used_iova,
    })
}

/// Notify-doorbell validation: the index must decode to `u16` and name
/// a queue the device actually armed — an unarmed index would write the
/// doorbell of a queue whose ring was never proven inside the DMA window
/// (or, under the former single-offset bookkeeping, silently hit queue
/// 0's doorbell for ANY supplied index).
///
/// Returns `(queue_index, notify_offset)` for the proven target.
pub fn notify_target<const Q: usize>(
    queues: &[Option<ArmedQueue>; Q],
    raw_index: u64,
) -> Result<(u16, u64), QueueGateError> {
    let index = u16::try_from(raw_index)
        .map_err(|_| QueueGateError::NotifyRejected { index: raw_index })?;
    match queues.get(usize::from(index)).copied().flatten() {
        Some(q) => Ok((index, q.notify_offset)),
        None => Err(QueueGateError::NotifyRejected { index: raw_index }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_extents_layout() {
        // size=8: desc=128, avail=22, used=70 (event-idx-inclusive).
        assert_eq!(ring_extents(8), Ok((128, 22, 70)));
        assert_eq!(ring_extents(1), Ok((16, 8, 14)));
    }

    #[test]
    fn mmio_within_grant_bounds() {
        assert!(mmio_within_grant(0x1000, 2, 0x1_0000));
        assert!(mmio_within_grant(0xFFFE, 2, 0x1_0000));
        assert!(!mmio_within_grant(0xFFFF, 2, 0x1_0000));
        assert!(!mmio_within_grant(u64::MAX, 1, u64::MAX));
    }
}
