//! Guest physical addressing helpers with checked arithmetic.

use crate::virtio::core::endian::Le64;
use crate::virtio::core::error::{AddressError, VirtioError};

/// Guest-physical address (GPA) as a 64-bit quantity.
///
/// This is an opaque address space identifier from the core's point of view.
/// Translation to host pointers is the memory adapter's responsibility.
#[derive(Clone, Copy, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GuestAddress(u64);

impl GuestAddress {
    /// Create a guest address from a raw GPA value.
    #[inline]
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Raw GPA bits.
    #[inline]
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Decode from a little-endian wire field.
    #[inline]
    #[must_use]
    pub const fn from_le(value: Le64) -> Self {
        Self(value.to_native())
    }

    /// Encode as a little-endian wire field.
    #[inline]
    #[must_use]
    pub const fn to_le(self) -> Le64 {
        Le64::from_native(self.0)
    }

    /// Checked addition of a byte offset.
    #[inline]
    pub const fn checked_add(self, offset: u64) -> Result<Self, AddressError> {
        match self.0.checked_add(offset) {
            Some(sum) => Ok(Self(sum)),
            None => Err(AddressError::Overflow),
        }
    }

    /// Checked end address for a range `[self, self+length)`.
    ///
    /// Empty ranges (`length == 0`) are permitted and return `self`.
    #[inline]
    pub const fn checked_end(self, length: u64) -> Result<Self, AddressError> {
        if length == 0 {
            return Ok(self);
        }
        // end = start + length; for half-open ranges the last valid byte is end-1.
        match self.0.checked_add(length) {
            Some(end) => Ok(Self(end)),
            None => Err(AddressError::Overflow),
        }
    }

    /// Whether `self` is aligned to `align` (must be non-zero power of two).
    #[inline]
    pub const fn is_aligned_to(self, align: u64) -> Result<bool, AddressError> {
        if align == 0 || !align.is_power_of_two() {
            return Err(AddressError::InvalidAlignment);
        }
        Ok(self.0 & (align - 1) == 0)
    }

    /// Require alignment or return an error.
    #[inline]
    pub const fn require_aligned_to(self, align: u64) -> Result<(), AddressError> {
        match self.is_aligned_to(align) {
            Ok(true) => Ok(()),
            Ok(false) => Err(AddressError::Misaligned {
                address: self.0,
                align,
            }),
            Err(e) => Err(e),
        }
    }
}

impl core::fmt::Debug for GuestAddress {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "GuestAddress(0x{:x})", self.0)
    }
}

impl From<u64> for GuestAddress {
    #[inline]
    fn from(value: u64) -> Self {
        Self::new(value)
    }
}

impl From<GuestAddress> for u64 {
    #[inline]
    fn from(value: GuestAddress) -> Self {
        value.raw()
    }
}

/// Half-open guest address range `[start, start+length)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct GuestMemoryRange {
    start: GuestAddress,
    length: u64,
}

impl GuestMemoryRange {
    /// Construct a range after validating that `start+length` does not overflow.
    pub const fn new(start: GuestAddress, length: u64) -> Result<Self, AddressError> {
        match start.checked_end(length) {
            Ok(_) => Ok(Self { start, length }),
            Err(e) => Err(e),
        }
    }

    /// Start GPA.
    #[inline]
    #[must_use]
    pub const fn start(self) -> GuestAddress {
        self.start
    }

    /// Length in bytes.
    #[inline]
    #[must_use]
    pub const fn length(self) -> u64 {
        self.length
    }

    /// Exclusive end GPA (`start + length`).
    #[inline]
    pub const fn end(self) -> Result<GuestAddress, AddressError> {
        self.start.checked_end(self.length)
    }

    /// Whether this range is empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.length == 0
    }

    /// Whether `other` is fully contained in `self`.
    pub const fn contains_range(self, other: GuestMemoryRange) -> Result<bool, AddressError> {
        if other.length == 0 {
            // Empty range is contained if its start is in [start, end].
            let end = match self.end() {
                Ok(e) => e,
                Err(e) => return Err(e),
            };
            return Ok(other.start.raw() >= self.start.raw() && other.start.raw() <= end.raw());
        }
        let self_end = match self.end() {
            Ok(e) => e,
            Err(e) => return Err(e),
        };
        let other_end = match other.end() {
            Ok(e) => e,
            Err(e) => return Err(e),
        };
        Ok(other.start.raw() >= self.start.raw() && other_end.raw() <= self_end.raw())
    }

    /// Whether two ranges overlap (empty ranges never overlap).
    pub const fn overlaps(self, other: GuestMemoryRange) -> Result<bool, AddressError> {
        if self.length == 0 || other.length == 0 {
            return Ok(false);
        }
        let a_end = match self.end() {
            Ok(e) => e,
            Err(e) => return Err(e),
        };
        let b_end = match other.end() {
            Ok(e) => e,
            Err(e) => return Err(e),
        };
        Ok(self.start.raw() < b_end.raw() && other.start.raw() < a_end.raw())
    }
}

/// Convert address errors into the shared [`VirtioError`] taxonomy.
#[inline]
pub const fn map_address_error(err: AddressError) -> VirtioError {
    VirtioError::Address(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_add_detects_overflow() {
        let a = GuestAddress::new(u64::MAX);
        assert_eq!(a.checked_add(1), Err(AddressError::Overflow));
    }

    #[test]
    fn range_rejects_overflow() {
        let start = GuestAddress::new(u64::MAX - 3);
        assert_eq!(GuestMemoryRange::new(start, 5), Err(AddressError::Overflow));
    }

    #[test]
    fn alignment_requires_power_of_two() {
        let a = GuestAddress::new(8);
        assert_eq!(a.is_aligned_to(0), Err(AddressError::InvalidAlignment));
        assert_eq!(a.is_aligned_to(3), Err(AddressError::InvalidAlignment));
        assert_eq!(a.is_aligned_to(8), Ok(true));
        assert_eq!(a.is_aligned_to(16), Ok(false));
    }

    #[test]
    fn overlap_detection() {
        let a = GuestMemoryRange::new(GuestAddress::new(100), 50).unwrap();
        let b = GuestMemoryRange::new(GuestAddress::new(140), 20).unwrap();
        let c = GuestMemoryRange::new(GuestAddress::new(150), 10).unwrap();
        assert_eq!(a.overlaps(b), Ok(true));
        assert_eq!(a.overlaps(c), Ok(false));
    }

    #[test]
    fn contains_range() {
        let outer = GuestMemoryRange::new(GuestAddress::new(0), 100).unwrap();
        let inner = GuestMemoryRange::new(GuestAddress::new(10), 20).unwrap();
        let outside = GuestMemoryRange::new(GuestAddress::new(90), 20).unwrap();
        assert_eq!(outer.contains_range(inner), Ok(true));
        assert_eq!(outer.contains_range(outside), Ok(false));
    }
}
