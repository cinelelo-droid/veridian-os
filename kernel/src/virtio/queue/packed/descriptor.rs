//! Packed descriptor wire format (VirtIO 1.2 section 2.8.5).
//!
//! Wire layout (16 bytes, little-endian):
//!
//! ```text
//! offset 0:  le64 address
//! offset 8:  le32 length
//! offset 12: le16 id
//! offset 14: le16 flags
//! total:     16 bytes
//! alignment: 16 bytes for the start of the descriptor ring
//! ```
//!
//! Parsing is explicit little-endian through byte slices (no `repr(C)`, no memory
//! casts). Address helpers return `Result` so overflow is typed, never silent.

use crate::virtio::core::{AddressError, GuestAddress, GuestMemoryRange, Le16, Le32, Le64};

use super::flags::{PackedDescriptorFlags, PackedFlagsError};

/// Packed descriptor entry size in bytes.
pub const PACKED_DESC_SIZE: u64 = 16;

/// One 16-byte packed virtqueue descriptor decoded from guest bytes.
///
/// The same wire shape is used for direct ring descriptors and indirect-table
/// entries, but flag validation differs (see [`Self::decode_direct`] vs
/// [`Self::decode_indirect_entry`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct PackedDescriptor {
    address: GuestAddress,
    length: u32,
    id: u16,
    flags: PackedDescriptorFlags,
}

impl PackedDescriptor {
    /// Decode 16 LE wire bytes as an **available direct ring descriptor**.
    ///
    /// Reserved flag bits are rejected (not masked).
    pub fn decode_direct(bytes: &[u8; 16]) -> Result<Self, PackedFlagsError> {
        let address = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let length = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let id = u16::from_le_bytes([bytes[12], bytes[13]]);
        let flags_raw = u16::from_le_bytes([bytes[14], bytes[15]]);
        let flags = PackedDescriptorFlags::from_raw_direct(flags_raw)?;
        Ok(Self {
            address: GuestAddress::new(address),
            length,
            id,
            flags,
        })
    }

    /// Decode 16 LE wire bytes as a **packed indirect-table entry**.
    ///
    /// Only `WRITE` is meaningful in a table entry; `NEXT`/`INDIRECT`/`AVAIL`/`USED`
    /// and every other flag bit are reserved and rejected. The `id` field is
    /// reserved inside a table - it is decoded but carries no authority.
    pub fn decode_indirect_entry(bytes: &[u8; 16]) -> Result<Self, PackedFlagsError> {
        let address = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let length = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let id = u16::from_le_bytes([bytes[12], bytes[13]]);
        let flags_raw = u16::from_le_bytes([bytes[14], bytes[15]]);
        let flags = PackedDescriptorFlags::from_raw_indirect_entry(flags_raw)?;
        Ok(Self {
            address: GuestAddress::new(address),
            length,
            id,
            flags,
        })
    }

    /// Decode from typed little-endian fields (host builders / tests).
    pub fn from_parts_direct(
        addr: Le64,
        len: Le32,
        id: Le16,
        flags: Le16,
    ) -> Result<Self, PackedFlagsError> {
        let flags = PackedDescriptorFlags::from_raw_direct(flags.to_native())?;
        Ok(Self {
            address: GuestAddress::from_le(addr),
            length: len.to_native(),
            id: id.to_native(),
            flags,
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

    /// Buffer id. Meaningful as the chain id only on the **last** direct descriptor.
    #[inline]
    #[must_use]
    pub const fn id(self) -> u16 {
        self.id
    }

    /// Flags.
    #[inline]
    #[must_use]
    pub const fn flags(self) -> PackedDescriptorFlags {
        self.flags
    }

    /// Checked exclusive end address of the buffer (`address + length`).
    #[inline]
    pub const fn checked_end(self) -> Result<GuestAddress, AddressError> {
        self.address.checked_end(self.length as u64)
    }

    /// Checked half-open payload range `[address, address + length)`.
    #[inline]
    pub fn payload_range(self) -> Result<GuestMemoryRange, AddressError> {
        GuestMemoryRange::new(self.address, self.length as u64)
    }
}

/// Encode a packed descriptor into 16 LE bytes (test helpers / mock writers).
#[must_use]
pub fn encode_packed_descriptor(addr: u64, len: u32, id: u16, flags: u16) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[0..8].copy_from_slice(&addr.to_le_bytes());
    out[8..12].copy_from_slice(&len.to_le_bytes());
    out[12..14].copy_from_slice(&id.to_le_bytes());
    out[14..16].copy_from_slice(&flags.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::queue::packed::flags::{
        PACKED_DESC_F_AVAIL, PACKED_DESC_F_NEXT, PACKED_DESC_F_WRITE,
    };

    #[test]
    fn wire_offsets_roundtrip() {
        let bytes =
            encode_packed_descriptor(0x1_0000, 64, 7, PACKED_DESC_F_NEXT | PACKED_DESC_F_WRITE);
        let d = PackedDescriptor::decode_direct(&bytes).unwrap();
        assert_eq!(d.address().raw(), 0x1_0000);
        assert_eq!(d.length(), 64);
        assert_eq!(d.id(), 7);
        assert!(d.flags().has_next());
        assert!(d.flags().is_write());
    }

    #[test]
    fn field_layout_matches_spec() {
        // address @0, length @8, id @12, flags @14
        let mut b = [0u8; 16];
        b[0..8].copy_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
        b[8..12].copy_from_slice(&0xAABB_CCDDu32.to_le_bytes());
        b[12..14].copy_from_slice(&0x1234u16.to_le_bytes());
        b[14..16].copy_from_slice(&(PACKED_DESC_F_WRITE | PACKED_DESC_F_AVAIL).to_le_bytes());
        let d = PackedDescriptor::decode_direct(&b).unwrap();
        assert_eq!(d.address().raw(), 0x1122_3344_5566_7788);
        assert_eq!(d.length(), 0xAABB_CCDD);
        assert_eq!(d.id(), 0x1234);
        assert!(d.flags().is_write());
        assert!(d.flags().is_avail());
    }

    #[test]
    fn reserved_direct_flags_rejected() {
        let bytes = encode_packed_descriptor(0, 0, 0, 1 << 3);
        assert!(PackedDescriptor::decode_direct(&bytes).is_err());
    }

    #[test]
    fn indirect_entry_rejects_next_and_avail() {
        let next = encode_packed_descriptor(0, 16, 0, PACKED_DESC_F_NEXT);
        assert!(PackedDescriptor::decode_indirect_entry(&next).is_err());
        let avail = encode_packed_descriptor(0, 16, 0, PACKED_DESC_F_AVAIL);
        assert!(PackedDescriptor::decode_indirect_entry(&avail).is_err());
        let write = encode_packed_descriptor(0, 16, 9, PACKED_DESC_F_WRITE);
        let d = PackedDescriptor::decode_indirect_entry(&write).unwrap();
        assert!(d.flags().is_write());
        assert_eq!(d.id(), 9); // decoded but reserved (no authority)
    }

    #[test]
    fn address_helpers_are_checked() {
        let bytes = encode_packed_descriptor(u64::MAX - 3, 8, 0, PACKED_DESC_F_WRITE);
        let d = PackedDescriptor::decode_direct(&bytes).unwrap();
        assert_eq!(d.checked_end(), Err(AddressError::Overflow));
        assert!(d.payload_range().is_err());
    }
}
