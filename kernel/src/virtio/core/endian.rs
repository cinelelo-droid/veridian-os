//! Explicit little-endian integer wrappers for VirtIO structures.
//!
//! VirtIO 1.2 non-legacy multi-byte fields are little-endian regardless of
//! host endianness. These types force an explicit conversion at the boundary.

/// 16-bit little-endian value stored in wire byte order.
#[derive(Clone, Copy, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct Le16([u8; 2]);

/// 32-bit little-endian value stored in wire byte order.
#[derive(Clone, Copy, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct Le32([u8; 4]);

/// 64-bit little-endian value stored in wire byte order.
#[derive(Clone, Copy, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct Le64([u8; 8]);

impl Le16 {
    /// Encode a native `u16` into little-endian wire form.
    #[inline]
    #[must_use]
    pub const fn from_native(value: u16) -> Self {
        Self(value.to_le_bytes())
    }

    /// Decode to native `u16`.
    #[inline]
    #[must_use]
    pub const fn to_native(self) -> u16 {
        u16::from_le_bytes(self.0)
    }

    /// Raw wire bytes.
    #[inline]
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 2] {
        self.0
    }

    /// Construct from raw wire bytes without host reinterpretation.
    #[inline]
    #[must_use]
    pub const fn from_le_bytes(bytes: [u8; 2]) -> Self {
        Self(bytes)
    }
}

impl Le32 {
    /// Encode a native `u32` into little-endian wire form.
    #[inline]
    #[must_use]
    pub const fn from_native(value: u32) -> Self {
        Self(value.to_le_bytes())
    }

    /// Decode to native `u32`.
    #[inline]
    #[must_use]
    pub const fn to_native(self) -> u32 {
        u32::from_le_bytes(self.0)
    }

    /// Raw wire bytes.
    #[inline]
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 4] {
        self.0
    }

    /// Construct from raw wire bytes without host reinterpretation.
    #[inline]
    #[must_use]
    pub const fn from_le_bytes(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }
}

impl Le64 {
    /// Encode a native `u64` into little-endian wire form.
    #[inline]
    #[must_use]
    pub const fn from_native(value: u64) -> Self {
        Self(value.to_le_bytes())
    }

    /// Decode to native `u64`.
    #[inline]
    #[must_use]
    pub const fn to_native(self) -> u64 {
        u64::from_le_bytes(self.0)
    }

    /// Raw wire bytes.
    #[inline]
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 8] {
        self.0
    }

    /// Construct from raw wire bytes without host reinterpretation.
    #[inline]
    #[must_use]
    pub const fn from_le_bytes(bytes: [u8; 8]) -> Self {
        Self(bytes)
    }
}

impl core::fmt::Debug for Le16 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Le16({})", self.to_native())
    }
}

impl core::fmt::Debug for Le32 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Le32({})", self.to_native())
    }
}

impl core::fmt::Debug for Le64 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Le64({})", self.to_native())
    }
}

impl From<u16> for Le16 {
    #[inline]
    fn from(value: u16) -> Self {
        Self::from_native(value)
    }
}

impl From<Le16> for u16 {
    #[inline]
    fn from(value: Le16) -> Self {
        value.to_native()
    }
}

impl From<u32> for Le32 {
    #[inline]
    fn from(value: u32) -> Self {
        Self::from_native(value)
    }
}

impl From<Le32> for u32 {
    #[inline]
    fn from(value: Le32) -> Self {
        value.to_native()
    }
}

impl From<u64> for Le64 {
    #[inline]
    fn from(value: u64) -> Self {
        Self::from_native(value)
    }
}

impl From<Le64> for u64 {
    #[inline]
    fn from(value: Le64) -> Self {
        value.to_native()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le16_roundtrip_and_byte_order() {
        let v = Le16::from_native(0x1234);
        assert_eq!(v.to_native(), 0x1234);
        assert_eq!(v.to_le_bytes(), [0x34, 0x12]);
    }

    #[test]
    fn le32_roundtrip_and_byte_order() {
        let v = Le32::from_native(0x1234_5678);
        assert_eq!(v.to_native(), 0x1234_5678);
        assert_eq!(v.to_le_bytes(), [0x78, 0x56, 0x34, 0x12]);
    }

    #[test]
    fn le64_roundtrip_and_byte_order() {
        let v = Le64::from_native(0x0123_4567_89AB_CDEF);
        assert_eq!(v.to_native(), 0x0123_4567_89AB_CDEF);
        assert_eq!(
            v.to_le_bytes(),
            [0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23, 0x01]
        );
    }

    #[test]
    fn from_le_bytes_does_not_swap_again() {
        let bytes = [0x01, 0x00];
        assert_eq!(Le16::from_le_bytes(bytes).to_native(), 1);
    }
}
