//! Descriptor wire format and flags (VirtIO 1.2 split virtqueue).

use crate::virtio::core::{GuestAddress, Le16, Le32, Le64};

/// Descriptor table entry size in bytes.
pub const DESC_SIZE: u64 = 16;

/// Continues via `next`.
pub const VIRTQ_DESC_F_NEXT: u16 = 1;
/// Device-writable (otherwise device-readable).
pub const VIRTQ_DESC_F_WRITE: u16 = 2;
/// Buffer contains a list of buffer descriptors (indirect).
pub const VIRTQ_DESC_F_INDIRECT: u16 = 4;

/// Known flag mask; any other bits are rejected.
pub const VIRTQ_DESC_F_KNOWN: u16 = VIRTQ_DESC_F_NEXT | VIRTQ_DESC_F_WRITE | VIRTQ_DESC_F_INDIRECT;

/// Parsed descriptor flags.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct DescriptorFlags(u16);

impl DescriptorFlags {
    /// Decode flags; rejects unknown bits.
    pub const fn from_raw(raw: u16) -> core::result::Result<Self, ()> {
        if raw & !VIRTQ_DESC_F_KNOWN != 0 {
            return Err(());
        }
        Ok(Self(raw))
    }

    /// Raw bits.
    #[inline]
    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// Continues via `next`.
    #[inline]
    #[must_use]
    pub const fn has_next(self) -> bool {
        self.0 & VIRTQ_DESC_F_NEXT != 0
    }

    /// Device-writable buffer.
    #[inline]
    #[must_use]
    pub const fn is_write(self) -> bool {
        self.0 & VIRTQ_DESC_F_WRITE != 0
    }

    /// Indirect table pointer.
    #[inline]
    #[must_use]
    pub const fn is_indirect(self) -> bool {
        self.0 & VIRTQ_DESC_F_INDIRECT != 0
    }
}

/// One 16-byte virtqueue descriptor decoded from guest bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct RawDescriptor {
    address: GuestAddress,
    length: u32,
    flags: DescriptorFlags,
    next: u16,
}

impl RawDescriptor {
    /// Decode 16 LE wire bytes.
    pub fn decode(bytes: &[u8; 16]) -> core::result::Result<Self, ()> {
        let addr = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let flags_raw = u16::from_le_bytes([bytes[12], bytes[13]]);
        let next = u16::from_le_bytes([bytes[14], bytes[15]]);
        let flags = DescriptorFlags::from_raw(flags_raw)?;
        Ok(Self {
            address: GuestAddress::new(addr),
            length: len,
            flags,
            next,
        })
    }

    /// Also accept LE typed fields (tests / host builders).
    pub fn from_parts(
        addr: Le64,
        len: Le32,
        flags: Le16,
        next: Le16,
    ) -> core::result::Result<Self, ()> {
        let flags = DescriptorFlags::from_raw(flags.to_native())?;
        Ok(Self {
            address: GuestAddress::from_le(addr),
            length: len.to_native(),
            flags,
            next: next.to_native(),
        })
    }

    /// Buffer GPA.
    #[inline]
    #[must_use]
    pub const fn address(self) -> GuestAddress {
        self.address
    }

    /// Buffer length in bytes.
    #[inline]
    #[must_use]
    pub const fn length(self) -> u32 {
        self.length
    }

    /// Flags.
    #[inline]
    #[must_use]
    pub const fn flags(self) -> DescriptorFlags {
        self.flags
    }

    /// Next index (meaningful when `has_next`).
    #[inline]
    #[must_use]
    pub const fn next(self) -> u16 {
        self.next
    }
}

/// Encode a descriptor into 16 LE bytes (test helpers / mock writers).
pub fn encode_descriptor(addr: u64, len: u32, flags: u16, next: u16) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[0..8].copy_from_slice(&addr.to_le_bytes());
    out[8..12].copy_from_slice(&len.to_le_bytes());
    out[12..14].copy_from_slice(&flags.to_le_bytes());
    out[14..16].copy_from_slice(&next.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_flags_and_bytes() {
        let bytes = encode_descriptor(0x1000, 64, VIRTQ_DESC_F_NEXT | VIRTQ_DESC_F_WRITE, 3);
        let d = RawDescriptor::decode(&bytes).unwrap();
        assert_eq!(d.address().raw(), 0x1000);
        assert_eq!(d.length(), 64);
        assert!(d.flags().has_next());
        assert!(d.flags().is_write());
        assert_eq!(d.next(), 3);
    }

    #[test]
    fn unknown_flags_rejected() {
        let bytes = encode_descriptor(0, 0, 0x8, 0);
        assert!(RawDescriptor::decode(&bytes).is_err());
    }
}
