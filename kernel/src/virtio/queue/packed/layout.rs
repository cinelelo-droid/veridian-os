//! Packed virtqueue layout validation (VirtIO 1.2 section 2.8).
//!
//! A packed queue occupies **three** regions (not the split descriptor/avail/used
//! trio):
//!
//! | region                  | alignment | length        | device access |
//! |-------------------------|-----------|---------------|---------------|
//! | Descriptor ring         | 16        | `16 * size`   | read + write  |
//! | Driver event suppression| 4         | `4`           | read          |
//! | Device event suppression| 4         | `4`           | write         |
//!
//! Layout computation is pure checked arithmetic (alignment, end-address overflow,
//! pairwise non-overlap). Adjacency is permitted. Memory permission validation and
//! memory-domain commit happen at activation (see [`super::state`]), never here.

use core::fmt;

use crate::virtio::core::{GuestAddress, GuestMemoryRange, MemoryError, QueueError, VirtioError};

use super::position::PackedQueueSize;

/// Descriptor ring alignment (bytes).
pub const PACKED_DESC_RING_ALIGN: u64 = 16;
/// Event suppression structure alignment (bytes).
pub const PACKED_EVENT_ALIGN: u64 = 4;
/// Event suppression structure length (bytes).
pub const PACKED_EVENT_LEN: u64 = 4;
/// Packed descriptor entry size (bytes).
const PACKED_DESC_ENTRY_SIZE: u64 = 16;

/// Which packed-queue region a failure refers to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PackedArea {
    /// Descriptor ring.
    DescriptorRing,
    /// Driver event suppression (driver area).
    DriverEvent,
    /// Device event suppression (device area).
    DeviceEvent,
}

impl fmt::Display for PackedArea {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DescriptorRing => write!(f, "descriptor ring"),
            Self::DriverEvent => write!(f, "driver event suppression"),
            Self::DeviceEvent => write!(f, "device event suppression"),
        }
    }
}

/// Packed queue configuration / activation errors (VIO-7A).
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum PackedConfigError {
    /// Queue size validation failed.
    Size(super::position::PackedSizeError),
    /// Region base address is misaligned.
    Misaligned {
        /// Affected region.
        area: PackedArea,
        /// Required alignment in bytes.
        align: u64,
        /// Offending address.
        address: u64,
    },
    /// `address + length` overflowed for a region.
    RangeOverflow {
        /// Affected region.
        area: PackedArea,
    },
    /// Two regions overlap.
    Overlap {
        /// First region.
        a: PackedArea,
        /// Second region.
        b: PackedArea,
    },
    /// Guest memory validation failed for a region.
    Memory {
        /// Affected region.
        area: PackedArea,
        /// Underlying memory error.
        source: MemoryError,
    },
    /// Activation attempted without a complete configuration.
    IncompleteConfig,
    /// Reconfiguration attempted while the queue is active.
    ReconfigureWhileActive,
    /// Activation attempted while already active.
    AlreadyActive,
    /// Queue is not active / not ready for an operation that requires readiness.
    NotReady,
    /// Queue owner not bound before stage/activate.
    OwnerNotBound,
    /// Attempted to rebind a different device owner.
    OwnerMismatch,
    /// Operational packed finalization is blocked until the packed lifecycle is
    /// complete (VIO-7B/7C). The VIO-7A foundation is read-side only.
    PackedRuntimeIncomplete,
}

impl fmt::Display for PackedConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size(e) => write!(f, "packed queue size: {e}"),
            Self::Misaligned { area, align, .. } => {
                write!(f, "{area} base misaligned (need {align})")
            }
            Self::RangeOverflow { area } => write!(f, "{area} range overflow"),
            Self::Overlap { a, b } => write!(f, "packed queue regions overlap: {a} and {b}"),
            Self::Memory { area, source } => write!(f, "{area} memory: {source}"),
            Self::IncompleteConfig => write!(f, "incomplete packed queue configuration"),
            Self::ReconfigureWhileActive => write!(f, "cannot reconfigure active packed queue"),
            Self::AlreadyActive => write!(f, "packed queue already active"),
            Self::NotReady => write!(f, "packed queue not ready"),
            Self::OwnerNotBound => write!(f, "packed queue owner not bound"),
            Self::OwnerMismatch => write!(f, "packed queue owner mismatch"),
            Self::PackedRuntimeIncomplete => {
                write!(
                    f,
                    "packed runtime incomplete (operational finalization blocked)"
                )
            }
        }
    }
}

impl fmt::Debug for PackedConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size(e) => f.debug_tuple("Size").field(e).finish(),
            Self::Misaligned { area, align, .. } => f
                .debug_struct("Misaligned")
                .field("area", area)
                .field("align", align)
                .finish_non_exhaustive(),
            Self::RangeOverflow { area } => {
                f.debug_struct("RangeOverflow").field("area", area).finish()
            }
            Self::Overlap { a, b } => f
                .debug_struct("Overlap")
                .field("a", a)
                .field("b", b)
                .finish(),
            Self::Memory { area, source } => f
                .debug_struct("Memory")
                .field("area", area)
                .field("source", source)
                .finish(),
            Self::IncompleteConfig => f.write_str("IncompleteConfig"),
            Self::ReconfigureWhileActive => f.write_str("ReconfigureWhileActive"),
            Self::AlreadyActive => f.write_str("AlreadyActive"),
            Self::NotReady => f.write_str("NotReady"),
            Self::OwnerNotBound => f.write_str("OwnerNotBound"),
            Self::OwnerMismatch => f.write_str("OwnerMismatch"),
            Self::PackedRuntimeIncomplete => f.write_str("PackedRuntimeIncomplete"),
        }
    }
}

impl From<PackedConfigError> for VirtioError {
    fn from(value: PackedConfigError) -> Self {
        let q = match value {
            PackedConfigError::Size(super::position::PackedSizeError::Zero) => {
                QueueError::InvalidSize { size: 0 }
            }
            PackedConfigError::Size(super::position::PackedSizeError::AbovePackedMaximum {
                size,
            })
            | PackedConfigError::Size(super::position::PackedSizeError::AboveDeviceMaximum {
                selected: size,
                ..
            }) => QueueError::InvalidSize { size },
            PackedConfigError::NotReady | PackedConfigError::IncompleteConfig => {
                QueueError::NotReady
            }
            PackedConfigError::PackedRuntimeIncomplete => QueueError::NotReady,
            PackedConfigError::Misaligned { .. }
            | PackedConfigError::RangeOverflow { .. }
            | PackedConfigError::Overlap { .. }
            | PackedConfigError::Memory { .. }
            | PackedConfigError::ReconfigureWhileActive
            | PackedConfigError::AlreadyActive
            | PackedConfigError::OwnerNotBound
            | PackedConfigError::OwnerMismatch => QueueError::Layout,
        };
        VirtioError::Queue(q)
    }
}

/// Guest base addresses of the three packed-queue regions.
///
/// VIO-7A-R2: [`Debug`] redacts raw GPAs; only shows that addresses are set.
/// This is a control-plane configuration type - raw GPAs are accessible
/// through the public fields for callers that hold the value, but never
/// through Debug formatting.
#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub struct PackedQueueAddresses {
    /// Descriptor ring base GPA.
    pub descriptor_ring: GuestAddress,
    /// Driver event suppression base GPA.
    pub driver_event: GuestAddress,
    /// Device event suppression base GPA.
    pub device_event: GuestAddress,
}

impl core::fmt::Debug for PackedQueueAddresses {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PackedQueueAddresses")
            .finish_non_exhaustive()
    }
}

/// Byte length of the descriptor ring for size `q` (`16 * q`, checked).
#[inline]
pub const fn desc_ring_bytes(q: PackedQueueSize) -> Result<u64, PackedConfigError> {
    match q.as_u64().checked_mul(PACKED_DESC_ENTRY_SIZE) {
        Some(n) if n > 0 => Ok(n),
        _ => Err(PackedConfigError::RangeOverflow {
            area: PackedArea::DescriptorRing,
        }),
    }
}

/// Fully computed half-open ranges for a packed queue (not yet memory-validated).
///
/// VIO-7A-R2: [`Debug`] redacts the raw region ranges (which contain GPAs);
/// only the queue size is shown. The ranges remain accessible through the
/// public accessor methods for internal use, but never through Debug.
#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub struct PackedQueueLayout {
    size: PackedQueueSize,
    descriptor_ring: GuestMemoryRange,
    driver_event: GuestMemoryRange,
    device_event: GuestMemoryRange,
}

impl core::fmt::Debug for PackedQueueLayout {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PackedQueueLayout")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl PackedQueueLayout {
    /// Compute layout ranges with checked arithmetic, alignment, and overlap checks.
    ///
    /// Does **not** touch guest memory (that is a later activation step).
    pub fn compute(
        size: PackedQueueSize,
        addrs: PackedQueueAddresses,
    ) -> Result<Self, PackedConfigError> {
        let desc_len = desc_ring_bytes(size)?;

        check_align(
            addrs.descriptor_ring,
            PACKED_DESC_RING_ALIGN,
            PackedArea::DescriptorRing,
        )?;
        check_align(
            addrs.driver_event,
            PACKED_EVENT_ALIGN,
            PackedArea::DriverEvent,
        )?;
        check_align(
            addrs.device_event,
            PACKED_EVENT_ALIGN,
            PackedArea::DeviceEvent,
        )?;

        let descriptor_ring =
            range_for(addrs.descriptor_ring, desc_len, PackedArea::DescriptorRing)?;
        let driver_event = range_for(
            addrs.driver_event,
            PACKED_EVENT_LEN,
            PackedArea::DriverEvent,
        )?;
        let device_event = range_for(
            addrs.device_event,
            PACKED_EVENT_LEN,
            PackedArea::DeviceEvent,
        )?;

        check_pair_overlap(
            descriptor_ring,
            driver_event,
            PackedArea::DescriptorRing,
            PackedArea::DriverEvent,
        )?;
        check_pair_overlap(
            descriptor_ring,
            device_event,
            PackedArea::DescriptorRing,
            PackedArea::DeviceEvent,
        )?;
        check_pair_overlap(
            driver_event,
            device_event,
            PackedArea::DriverEvent,
            PackedArea::DeviceEvent,
        )?;

        Ok(Self {
            size,
            descriptor_ring,
            driver_event,
            device_event,
        })
    }

    /// Selected queue size.
    #[inline]
    #[must_use]
    pub const fn size(&self) -> PackedQueueSize {
        self.size
    }

    /// Descriptor ring range.
    #[inline]
    #[must_use]
    pub const fn descriptor_ring(&self) -> GuestMemoryRange {
        self.descriptor_ring
    }

    /// Driver event suppression range.
    #[inline]
    #[must_use]
    pub const fn driver_event(&self) -> GuestMemoryRange {
        self.driver_event
    }

    /// Device event suppression range.
    #[inline]
    #[must_use]
    pub const fn device_event(&self) -> GuestMemoryRange {
        self.device_event
    }

    /// Guest base address of descriptor slot `index` (checked).
    ///
    /// `index` must be `< size`. Returns the address of the 16-byte slot.
    pub fn descriptor_slot_address(&self, index: u16) -> Result<GuestAddress, PackedConfigError> {
        if index >= self.size.get() {
            return Err(PackedConfigError::RangeOverflow {
                area: PackedArea::DescriptorRing,
            });
        }
        let off = u64::from(index).checked_mul(PACKED_DESC_ENTRY_SIZE).ok_or(
            PackedConfigError::RangeOverflow {
                area: PackedArea::DescriptorRing,
            },
        )?;
        self.descriptor_ring.start().checked_add(off).map_err(|_| {
            PackedConfigError::RangeOverflow {
                area: PackedArea::DescriptorRing,
            }
        })
    }
}

fn check_align(addr: GuestAddress, align: u64, area: PackedArea) -> Result<(), PackedConfigError> {
    match addr.require_aligned_to(align) {
        Ok(()) => Ok(()),
        Err(_) => Err(PackedConfigError::Misaligned {
            area,
            align,
            address: addr.raw(),
        }),
    }
}

fn range_for(
    start: GuestAddress,
    length: u64,
    area: PackedArea,
) -> Result<GuestMemoryRange, PackedConfigError> {
    GuestMemoryRange::new(start, length).map_err(|_| PackedConfigError::RangeOverflow { area })
}

fn check_pair_overlap(
    a: GuestMemoryRange,
    b: GuestMemoryRange,
    area_a: PackedArea,
    area_b: PackedArea,
) -> Result<(), PackedConfigError> {
    match a.overlaps(b) {
        Ok(true) => Err(PackedConfigError::Overlap {
            a: area_a,
            b: area_b,
        }),
        Ok(false) => Ok(()),
        Err(_) => Err(PackedConfigError::RangeOverflow { area: area_a }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::queue::packed::position::PACKED_MAX_QUEUE_SIZE;

    fn size(q: u16) -> PackedQueueSize {
        PackedQueueSize::new(q, PACKED_MAX_QUEUE_SIZE).unwrap()
    }

    fn addrs(desc: u64, drv: u64, dev: u64) -> PackedQueueAddresses {
        PackedQueueAddresses {
            descriptor_ring: GuestAddress::new(desc),
            driver_event: GuestAddress::new(drv),
            device_event: GuestAddress::new(dev),
        }
    }

    #[test]
    fn desc_ring_length_is_16_times_size() {
        for q in [1u16, 3, 7, 256, 32768] {
            assert_eq!(desc_ring_bytes(size(q)).unwrap(), 16 * u64::from(q));
        }
    }

    #[test]
    fn adjacency_ok_overlap_rejected() {
        // size 4: desc ring 0..64, driver 64..68, device 68..72 (adjacent)
        let ok = PackedQueueLayout::compute(size(4), addrs(0, 64, 68));
        assert!(ok.is_ok(), "{ok:?}");
        // device overlaps driver
        let bad = PackedQueueLayout::compute(size(4), addrs(0, 64, 64));
        assert!(matches!(
            bad,
            Err(PackedConfigError::Overlap {
                a: PackedArea::DriverEvent,
                b: PackedArea::DeviceEvent
            })
        ));
        // desc overlaps driver
        let bad2 = PackedQueueLayout::compute(size(4), addrs(0, 32, 68));
        assert!(matches!(
            bad2,
            Err(PackedConfigError::Overlap {
                a: PackedArea::DescriptorRing,
                b: PackedArea::DriverEvent
            })
        ));
    }

    #[test]
    fn alignments_per_region() {
        let base = addrs(16, 100, 200);
        assert!(PackedQueueLayout::compute(size(2), base).is_ok());
        // descriptor ring must be 16-aligned
        assert!(matches!(
            PackedQueueLayout::compute(size(2), addrs(8, 100, 200)),
            Err(PackedConfigError::Misaligned {
                area: PackedArea::DescriptorRing,
                ..
            })
        ));
        // event regions must be 4-aligned
        assert!(matches!(
            PackedQueueLayout::compute(size(2), addrs(16, 102, 200)),
            Err(PackedConfigError::Misaligned {
                area: PackedArea::DriverEvent,
                ..
            })
        ));
        assert!(matches!(
            PackedQueueLayout::compute(size(2), addrs(16, 100, 202)),
            Err(PackedConfigError::Misaligned {
                area: PackedArea::DeviceEvent,
                ..
            })
        ));
    }

    #[test]
    fn overflow_near_u64_max() {
        // descriptor ring near top of address space overflows for size 2 (32 bytes)
        let bad = PackedQueueLayout::compute(size(2), addrs(u64::MAX - 15, 0x1000, 0x2000));
        assert!(
            matches!(
                bad,
                Err(PackedConfigError::RangeOverflow {
                    area: PackedArea::DescriptorRing
                })
            ),
            "{bad:?}"
        );
    }

    #[test]
    fn slot_address_is_checked() {
        let layout = PackedQueueLayout::compute(size(4), addrs(0x1000, 0x2000, 0x3000)).unwrap();
        assert_eq!(layout.descriptor_slot_address(0).unwrap().raw(), 0x1000);
        assert_eq!(
            layout.descriptor_slot_address(3).unwrap().raw(),
            0x1000 + 48
        );
        assert!(layout.descriptor_slot_address(4).is_err());
    }
}
