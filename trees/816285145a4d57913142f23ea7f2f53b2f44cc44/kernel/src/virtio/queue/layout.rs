//! Split virtqueue layout formulas and range construction (VirtIO 1.2 section 2.7).

use crate::virtio::core::{GuestAddress, GuestMemoryRange};

use crate::virtio::queue::error::{QueueArea, QueueConfigError, Result};
use crate::virtio::queue::size::QueueSize;

/// Descriptor table alignment (bytes).
pub const DESC_ALIGN: u64 = 16;
/// Available ring alignment (bytes).
pub const AVAIL_ALIGN: u64 = 2;
/// Used ring alignment (bytes).
pub const USED_ALIGN: u64 = 4;

/// Descriptor entry size (bytes).
pub const DESC_ENTRY_SIZE: u64 = 16;
/// Available ring header + event idx trailer overhead beyond `2 * q` ring entries.
/// Layout: flags(2) + idx(2) + ring(2*q) + used_event(2) = 6 + 2*q.
pub const AVAIL_FIXED: u64 = 6;
/// Used ring: flags(2) + idx(2) + ring(8*q) + avail_event(2) = 6 + 8*q.
pub const USED_FIXED: u64 = 6;

/// Byte length of the descriptor table for size `q`.
#[inline]
pub const fn desc_table_bytes(q: QueueSize) -> Result<u64> {
    match (q.as_u64()).checked_mul(DESC_ENTRY_SIZE) {
        Some(n) if n > 0 => Ok(n),
        Some(_) => Err(QueueConfigError::RangeOverflow {
            area: QueueArea::Descriptor,
        }),
        None => Err(QueueConfigError::RangeOverflow {
            area: QueueArea::Descriptor,
        }),
    }
}

/// Byte length of the available ring for size `q` (includes event field).
#[inline]
pub const fn avail_ring_bytes(q: QueueSize) -> Result<u64> {
    // 6 + 2*q
    match q.as_u64().checked_mul(2) {
        Some(ring) => match AVAIL_FIXED.checked_add(ring) {
            Some(n) if n > 0 => Ok(n),
            _ => Err(QueueConfigError::RangeOverflow {
                area: QueueArea::Available,
            }),
        },
        None => Err(QueueConfigError::RangeOverflow {
            area: QueueArea::Available,
        }),
    }
}

/// Byte length of the used ring for size `q` (includes event field).
#[inline]
pub const fn used_ring_bytes(q: QueueSize) -> Result<u64> {
    // 6 + 8*q
    match q.as_u64().checked_mul(8) {
        Some(ring) => match USED_FIXED.checked_add(ring) {
            Some(n) if n > 0 => Ok(n),
            _ => Err(QueueConfigError::RangeOverflow {
                area: QueueArea::Used,
            }),
        },
        None => Err(QueueConfigError::RangeOverflow {
            area: QueueArea::Used,
        }),
    }
}

/// Guest base addresses of the three split-queue areas.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SplitQueueAddresses {
    /// Descriptor table base GPA.
    pub desc: GuestAddress,
    /// Available ring base GPA.
    pub avail: GuestAddress,
    /// Used ring base GPA.
    pub used: GuestAddress,
}

/// Fully computed half-open ranges for a split queue (not yet memory-validated).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SplitQueueLayout {
    size: QueueSize,
    desc: GuestMemoryRange,
    avail: GuestMemoryRange,
    used: GuestMemoryRange,
}

impl SplitQueueLayout {
    /// Compute layout ranges with checked arithmetic, alignment, and overlap checks.
    ///
    /// Does **not** touch guest memory (that is a later activation step).
    pub fn compute(size: QueueSize, addrs: SplitQueueAddresses) -> Result<Self> {
        let desc_len = desc_table_bytes(size)?;
        let avail_len = avail_ring_bytes(size)?;
        let used_len = used_ring_bytes(size)?;

        check_align(addrs.desc, DESC_ALIGN, QueueArea::Descriptor)?;
        check_align(addrs.avail, AVAIL_ALIGN, QueueArea::Available)?;
        check_align(addrs.used, USED_ALIGN, QueueArea::Used)?;

        let desc = range_for(addrs.desc, desc_len, QueueArea::Descriptor)?;
        let avail = range_for(addrs.avail, avail_len, QueueArea::Available)?;
        let used = range_for(addrs.used, used_len, QueueArea::Used)?;

        // Empty ranges cannot occur for valid q >= 1.
        debug_assert!(!desc.is_empty() && !avail.is_empty() && !used.is_empty());

        check_pair_overlap(desc, avail, QueueArea::Descriptor, QueueArea::Available)?;
        check_pair_overlap(desc, used, QueueArea::Descriptor, QueueArea::Used)?;
        check_pair_overlap(avail, used, QueueArea::Available, QueueArea::Used)?;

        Ok(Self {
            size,
            desc,
            avail,
            used,
        })
    }

    /// Selected queue size.
    #[inline]
    #[must_use]
    pub const fn size(&self) -> QueueSize {
        self.size
    }

    /// Descriptor table range.
    #[inline]
    #[must_use]
    pub const fn desc(&self) -> GuestMemoryRange {
        self.desc
    }

    /// Available ring range.
    #[inline]
    #[must_use]
    pub const fn avail(&self) -> GuestMemoryRange {
        self.avail
    }

    /// Used ring range.
    #[inline]
    #[must_use]
    pub const fn used(&self) -> GuestMemoryRange {
        self.used
    }
}

fn check_align(addr: GuestAddress, align: u64, area: QueueArea) -> Result<()> {
    match addr.require_aligned_to(align) {
        Ok(()) => Ok(()),
        Err(_) => Err(QueueConfigError::Misaligned {
            area,
            align,
            address: addr.raw(),
        }),
    }
}

fn range_for(start: GuestAddress, length: u64, area: QueueArea) -> Result<GuestMemoryRange> {
    GuestMemoryRange::new(start, length).map_err(|_| QueueConfigError::RangeOverflow { area })
}

fn check_pair_overlap(
    a: GuestMemoryRange,
    b: GuestMemoryRange,
    area_a: QueueArea,
    area_b: QueueArea,
) -> Result<()> {
    match a.overlaps(b) {
        Ok(true) => Err(QueueConfigError::Overlap {
            a: area_a,
            b: area_b,
        }),
        Ok(false) => Ok(()),
        Err(_) => Err(QueueConfigError::RangeOverflow { area: area_a }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::core::GuestAddress;
    use crate::virtio::queue::size::{QueueMaxSize, QueueSize};

    fn size(q: u16) -> QueueSize {
        QueueSize::new(q, QueueMaxSize::new(32768).unwrap()).unwrap()
    }

    #[test]
    fn area_lengths_for_common_sizes() {
        for q in [1u16, 2, 256, 1024, 32768] {
            let s = size(q);
            assert_eq!(desc_table_bytes(s).unwrap(), 16 * u64::from(q));
            assert_eq!(avail_ring_bytes(s).unwrap(), 6 + 2 * u64::from(q));
            assert_eq!(used_ring_bytes(s).unwrap(), 6 + 8 * u64::from(q));
        }
    }

    #[test]
    fn adjacent_ranges_ok_overlap_rejected() {
        let s = size(4);
        // desc: 0..64, avail: 64..78, used: 78..116 -- adjacent
        let ok = SplitQueueLayout::compute(
            s,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(64),
                used: GuestAddress::new(80), // align 4
            },
        );
        assert!(ok.is_ok(), "{ok:?}");

        // used overlaps avail
        let bad = SplitQueueLayout::compute(
            s,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(64),
                used: GuestAddress::new(64),
            },
        );
        assert!(matches!(
            bad,
            Err(QueueConfigError::Overlap {
                a: QueueArea::Available,
                b: QueueArea::Used
            })
        ));
    }

    #[test]
    fn alignment_per_area() {
        let s = size(2);
        let base = SplitQueueAddresses {
            desc: GuestAddress::new(16),
            avail: GuestAddress::new(100),
            used: GuestAddress::new(200),
        };
        assert!(SplitQueueLayout::compute(s, base).is_ok());

        let mut bad = base;
        bad.desc = GuestAddress::new(17);
        assert!(matches!(
            SplitQueueLayout::compute(s, bad),
            Err(QueueConfigError::Misaligned {
                area: QueueArea::Descriptor,
                ..
            })
        ));
    }

    #[test]
    fn overflow_near_u64_max() {
        let s = size(2);
        // Align desc to 16 near the top of the address space; length 32 overflows.
        let desc_base = u64::MAX - 15;
        let bad = SplitQueueLayout::compute(
            s,
            SplitQueueAddresses {
                desc: GuestAddress::new(desc_base),
                avail: GuestAddress::new(0),
                used: GuestAddress::new(64),
            },
        );
        assert!(
            matches!(
                bad,
                Err(QueueConfigError::RangeOverflow {
                    area: QueueArea::Descriptor
                })
            ),
            "{bad:?}"
        );
    }

    #[test]
    fn physical_order_independent() {
        let s = size(2);
        // inverted order: used lowest, then avail, then desc
        let layout = SplitQueueLayout::compute(
            s,
            SplitQueueAddresses {
                desc: GuestAddress::new(0x1000),
                avail: GuestAddress::new(0x800),
                used: GuestAddress::new(0x400),
            },
        )
        .unwrap();
        assert_eq!(layout.desc().start().raw(), 0x1000);
        assert_eq!(layout.used().start().raw(), 0x400);
    }
}
