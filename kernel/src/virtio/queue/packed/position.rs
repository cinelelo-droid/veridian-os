//! Packed queue size, wrap counters and ring positions (VirtIO 1.2 section 2.8).
//!
//! # Queue size
//!
//! Unlike split queues, a packed queue size is **not** required to be a power of
//! two. It must be non-zero, at most 32768, and at most the device-announced
//! maximum. No truncated casts are used.
//!
//! # Wrap counter and position
//!
//! A packed ring position is a `(offset, wrap)` pair. The device-side consumer
//! starts at offset `0` with wrap counter `1` (VirtIO 1.2 section 2.8: the device
//! initializes its wrap counter to 1). Advancing past the end of the ring wraps
//! the offset to `0` and **toggles** the wrap counter once per full lap.
//!
//! The pair `(offset, wrap)` has a period of `2 * queue_size`: `(0, wrap=1)` and
//! `(0, wrap=0)` are distinct states and must never be collapsed.

use core::fmt;

/// Global maximum packed queue size (VirtIO 1.2). Packed sizes are not power-of-two constrained.
pub const PACKED_MAX_QUEUE_SIZE: u16 = 32768;

/// Packed queue size validation failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedSizeError {
    /// Selected size is zero.
    Zero,
    /// Selected size exceeds the packed global maximum (32768).
    AbovePackedMaximum {
        /// Offending size.
        size: u16,
    },
    /// Selected size exceeds the device-announced maximum for this queue.
    ///
    /// A `device_max` of `0` surfaces here for any non-zero selected size.
    AboveDeviceMaximum {
        /// Selected size.
        selected: u16,
        /// Device maximum.
        device_max: u16,
    },
}

impl fmt::Display for PackedSizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zero => write!(f, "packed queue size is zero"),
            Self::AbovePackedMaximum { size } => {
                write!(
                    f,
                    "packed queue size {size} exceeds packed maximum {PACKED_MAX_QUEUE_SIZE}"
                )
            }
            Self::AboveDeviceMaximum {
                selected,
                device_max,
            } => write!(
                f,
                "packed queue size {selected} exceeds device max {device_max}"
            ),
        }
    }
}

/// A validated packed queue size: `1..=32768` and `<= device_max`.
///
/// Not power-of-two constrained (unlike split). There is no unchecked public
/// constructor.
///
/// ```compile_fail
/// use virtio_queue::packed::PackedQueueSize;
/// // No public arbitrary/unchecked constructor exists.
/// let _ = PackedQueueSize(256u16);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct PackedQueueSize(u16);

impl PackedQueueSize {
    /// Validate a selected packed size against a device maximum.
    ///
    /// Rules: non-zero, `<= 32768`, `<= device_max`. Power-of-two is **not**
    /// required. `device_max == 0` is reported as [`PackedSizeError::AboveDeviceMaximum`]
    /// for any non-zero selected size.
    pub const fn new(selected: u16, device_max: u16) -> Result<Self, PackedSizeError> {
        if selected == 0 {
            return Err(PackedSizeError::Zero);
        }
        if selected > PACKED_MAX_QUEUE_SIZE {
            return Err(PackedSizeError::AbovePackedMaximum { size: selected });
        }
        if selected > device_max {
            return Err(PackedSizeError::AboveDeviceMaximum {
                selected,
                device_max,
            });
        }
        Ok(Self(selected))
    }

    /// Raw validated size (`>= 1`).
    #[inline]
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Size as `u64` for checked layout arithmetic.
    #[inline]
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0 as u64
    }

    /// Size as `u32` for checked position arithmetic.
    #[inline]
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0 as u32
    }
}

/// Packed ring wrap counter (VirtIO 1.2 section 2.8).
///
/// The device initializes its consumer wrap counter to [`Self::One`]. The counter
/// toggles each time the ring index wraps from the last descriptor back to `0`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PackedWrapCounter {
    /// Wrap counter value `0`.
    Zero,
    /// Wrap counter value `1` (the device-side initial value).
    One,
}

impl PackedWrapCounter {
    /// Device-side initial wrap counter (VirtIO 1.2 section 2.8: initialized to 1).
    #[inline]
    #[must_use]
    pub const fn initial() -> Self {
        Self::One
    }

    /// Numeric bit value (`0` or `1`).
    #[inline]
    #[must_use]
    pub const fn bit(self) -> u8 {
        match self {
            Self::Zero => 0,
            Self::One => 1,
        }
    }

    /// The opposite wrap counter.
    #[inline]
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Zero => Self::One,
            Self::One => Self::Zero,
        }
    }

    /// Decode from the least-significant bit of a wire flag/field.
    #[inline]
    #[must_use]
    pub const fn from_lsb(value: u16) -> Self {
        if value & 1 != 0 {
            Self::One
        } else {
            Self::Zero
        }
    }
}

/// Position arithmetic failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedPositionError {
    /// Checked addition of offset and count overflowed the internal width.
    ///
    /// Unreachable for valid `u16` inputs against a `>= 1` queue size, but the
    /// checked path returns this rather than ever panicking.
    Overflow,
}

impl fmt::Display for PackedPositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow => write!(f, "packed ring position arithmetic overflow"),
        }
    }
}

/// A packed ring position: `(offset, wrap)`.
///
/// Fields are private; there is **no** public arbitrary constructor. Positions
/// are obtained from [`Self::initial`] (the canonical device-side start) or by
/// [`Self::advance`]. This guarantees `offset < queue_size` for every position.
///
/// ```compile_fail
/// use virtio_queue::packed::{PackedRingPosition, PackedWrapCounter};
/// // No public arbitrary constructor exists.
/// let _ = PackedRingPosition::new(3, PackedWrapCounter::One);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct PackedRingPosition {
    offset: u16,
    wrap: PackedWrapCounter,
}

impl PackedRingPosition {
    /// Canonical device-side start position: offset `0`, wrap counter `1`.
    #[inline]
    #[must_use]
    pub const fn initial() -> Self {
        Self {
            offset: 0,
            wrap: PackedWrapCounter::One,
        }
    }

    /// Crate-internal constructor (positions stay invariant-checked via `advance`).
    #[inline]
    #[must_use]
    pub(crate) const fn from_offset_wrap(offset: u16, wrap: PackedWrapCounter) -> Self {
        Self { offset, wrap }
    }

    /// Ring offset (`< queue_size` for any reachable position).
    #[inline]
    #[must_use]
    pub const fn offset(self) -> u16 {
        self.offset
    }

    /// Wrap counter at this position.
    #[inline]
    #[must_use]
    pub const fn wrap(self) -> PackedWrapCounter {
        self.wrap
    }

    /// Advance `count` descriptors forward through a ring of `queue_size`.
    ///
    /// - Checked arithmetic; never panics; no saturating arithmetic; never a
    ///   modulo by zero (a [`PackedQueueSize`] is always `>= 1`).
    /// - `count == 0` leaves the position unchanged.
    /// - The wrap counter toggles once per full lap; multiple laps are supported
    ///   (only lap parity affects the wrap counter).
    /// - The resulting offset is always `< queue_size`.
    pub const fn advance(
        self,
        queue_size: PackedQueueSize,
        count: u16,
    ) -> Result<Self, PackedPositionError> {
        let size = queue_size.get() as u32; // >= 1, so no division/modulo by zero.
        let start = self.offset as u32;
        let total = match start.checked_add(count as u32) {
            Some(t) => t,
            None => return Err(PackedPositionError::Overflow),
        };
        let laps = total / size;
        let new_offset = (total % size) as u16;
        let new_wrap = if laps % 2 == 0 {
            self.wrap
        } else {
            self.wrap.toggled()
        };
        Ok(Self {
            offset: new_offset,
            wrap: new_wrap,
        })
    }

    /// Linear index of this position within one full `(offset, wrap)` period of
    /// `2 * queue_size`, with [`PackedWrapCounter::One`] occupying `[0, size)` and
    /// [`PackedWrapCounter::Zero`] occupying `[size, 2*size)`.
    ///
    /// This distinguishes `(0, wrap=1)` from `(0, wrap=0)` - they never collapse.
    #[inline]
    #[must_use]
    pub const fn linear_index(self, queue_size: PackedQueueSize) -> u32 {
        let size = queue_size.get() as u32;
        match self.wrap {
            PackedWrapCounter::One => self.offset as u32,
            PackedWrapCounter::Zero => size + self.offset as u32,
        }
    }

    /// Forward distance from `self` to `other`, bounded to `[0, 2 * queue_size)`.
    ///
    /// Well-defined and unambiguous because `(offset, wrap)` uniquely identifies a
    /// point in the `2 * queue_size` cycle. Equal positions yield `0`.
    #[inline]
    #[must_use]
    pub const fn forward_distance(self, other: Self, queue_size: PackedQueueSize) -> u32 {
        let period = 2 * queue_size.get() as u32; // >= 2, never zero.
        let a = self.linear_index(queue_size);
        let b = other.linear_index(queue_size);
        (b + period - a) % period
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(q: u16) -> PackedQueueSize {
        PackedQueueSize::new(q, PACKED_MAX_QUEUE_SIZE).unwrap()
    }

    #[test]
    fn size_boundaries() {
        assert!(matches!(
            PackedQueueSize::new(0, 32768),
            Err(PackedSizeError::Zero)
        ));
        for ok in [1u16, 2, 3, 7, 8, 32767, 32768] {
            assert!(PackedQueueSize::new(ok, 32768).is_ok(), "size {ok}");
        }
        // non power-of-two is valid for packed
        assert_eq!(PackedQueueSize::new(3, 32768).unwrap().get(), 3);
        assert_eq!(PackedQueueSize::new(7, 32768).unwrap().get(), 7);
        assert!(matches!(
            PackedQueueSize::new(32769, 65535),
            Err(PackedSizeError::AbovePackedMaximum { size: 32769 })
        ));
        assert!(matches!(
            PackedQueueSize::new(u16::MAX, u16::MAX),
            Err(PackedSizeError::AbovePackedMaximum { .. })
        ));
        // device_max = 0 -> any nonzero selected exceeds it
        assert!(matches!(
            PackedQueueSize::new(1, 0),
            Err(PackedSizeError::AboveDeviceMaximum {
                selected: 1,
                device_max: 0
            })
        ));
        assert!(matches!(
            PackedQueueSize::new(512, 256),
            Err(PackedSizeError::AboveDeviceMaximum {
                selected: 512,
                device_max: 256
            })
        ));
    }

    #[test]
    fn initial_position_is_offset_zero_wrap_one() {
        let p = PackedRingPosition::initial();
        assert_eq!(p.offset(), 0);
        assert_eq!(p.wrap(), PackedWrapCounter::One);
    }

    #[test]
    fn advance_zero_count_is_identity() {
        let s = size(8);
        let p = PackedRingPosition::initial().advance(s, 0).unwrap();
        assert_eq!(p, PackedRingPosition::initial());
    }

    #[test]
    fn advance_wraps_and_toggles_at_end() {
        let s = size(4);
        // 0/w1 -> +4 -> 0/w0 (one full lap toggles)
        let p = PackedRingPosition::initial().advance(s, 4).unwrap();
        assert_eq!(p.offset(), 0);
        assert_eq!(p.wrap(), PackedWrapCounter::Zero);
        // +3 -> 3/w1 still
        let p = PackedRingPosition::initial().advance(s, 3).unwrap();
        assert_eq!(p.offset(), 3);
        assert_eq!(p.wrap(), PackedWrapCounter::One);
        // +5 -> 1/w0 (one lap + 1)
        let p = PackedRingPosition::initial().advance(s, 5).unwrap();
        assert_eq!(p.offset(), 1);
        assert_eq!(p.wrap(), PackedWrapCounter::Zero);
    }

    #[test]
    fn advance_two_laps_restores_wrap() {
        let s = size(4);
        // +8 = two laps -> back to 0/w1
        let p = PackedRingPosition::initial().advance(s, 8).unwrap();
        assert_eq!(p, PackedRingPosition::initial());
    }

    #[test]
    fn offset_always_below_size() {
        let s = size(7); // non power-of-two
        let mut p = PackedRingPosition::initial();
        for c in 0..40u16 {
            p = p.advance(s, c).unwrap();
            assert!(p.offset() < 7);
        }
    }

    #[test]
    fn distance_distinguishes_wrap() {
        let s = size(4);
        let a = PackedRingPosition::initial(); // (0, w1), L=0
        let b = a.advance(s, 4).unwrap(); // (0, w0), L=4
        assert_eq!(a.forward_distance(b, s), 4);
        assert_eq!(a.forward_distance(a, s), 0);
        assert_eq!(b.forward_distance(a, s), 4); // full period is 8
        // (0,w1) and (0,w0) are NOT collapsed
        assert_ne!(a.linear_index(s), b.linear_index(s));
    }
}
