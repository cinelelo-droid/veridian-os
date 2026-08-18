//! Packed virtqueue descriptor flags (VirtIO 1.2 section 2.8).
//!
//! Packed descriptors carry their publication state in the descriptor itself:
//!
//! | bit | name     | meaning                                             |
//! |-----|----------|-----------------------------------------------------|
//! | 0   | `NEXT`   | chain continues at the next physical ring position  |
//! | 1   | `WRITE`  | buffer is device-writable                           |
//! | 2   | `INDIRECT` | buffer is an indirect descriptor table            |
//! | 7   | `AVAIL`  | driver-available flag (vs the device wrap counter)  |
//! | 15  | `USED`   | device-used flag (vs the device wrap counter)       |
//!
//! Every other bit is reserved. Reserved bits are **rejected**, never masked:
//! hostile input must not be silently normalized.
//!
//! Inside a packed **indirect table entry** the semantics shrink dramatically:
//! only `WRITE` is meaningful. `NEXT`, `INDIRECT`, `AVAIL`, `USED` and the `id`
//! field are all reserved there (the table is a flat, fully-owned list). The
//! split rule "NEXT selects the next index" does **not** apply to packed tables.

use core::fmt;

/// `NEXT` (bit 0): the chain continues at the next physical ring position.
pub const PACKED_DESC_F_NEXT: u16 = 1 << 0;
/// `WRITE` (bit 1): the buffer is device-writable (otherwise device-readable).
pub const PACKED_DESC_F_WRITE: u16 = 1 << 1;
/// `INDIRECT` (bit 2): the buffer holds an indirect descriptor table.
pub const PACKED_DESC_F_INDIRECT: u16 = 1 << 2;
/// `AVAIL` (bit 7): driver publication flag, compared against the device wrap counter.
pub const PACKED_DESC_F_AVAIL: u16 = 1 << 7;
/// `USED` (bit 15): device consumption flag, compared against the device wrap counter.
pub const PACKED_DESC_F_USED: u16 = 1 << 15;

/// All flag bits with defined meaning on an available **direct** ring descriptor.
pub const PACKED_DESC_F_KNOWN: u16 = PACKED_DESC_F_NEXT
    | PACKED_DESC_F_WRITE
    | PACKED_DESC_F_INDIRECT
    | PACKED_DESC_F_AVAIL
    | PACKED_DESC_F_USED;

/// The only flag bit with meaning inside a packed **indirect-table entry**.
///
/// `NEXT`, `INDIRECT`, `AVAIL`, `USED` are reserved within the table; publication
/// is a ring-level concept and never appears inside the table.
pub const PACKED_INDIRECT_ENTRY_F_KNOWN: u16 = PACKED_DESC_F_WRITE;

/// Packed descriptor flag validation failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedFlagsError {
    /// A reserved bit was set on an available direct ring descriptor.
    ReservedDirect {
        /// The offending reserved bit mask (known bits removed).
        bits: u16,
    },
    /// A reserved bit was set on an indirect-table entry.
    ReservedIndirectEntry {
        /// The offending reserved bit mask (only `WRITE` is permitted).
        bits: u16,
    },
}

impl fmt::Display for PackedFlagsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReservedDirect { bits } => {
                write!(
                    f,
                    "reserved packed direct descriptor flag bits 0x{bits:04x}"
                )
            }
            Self::ReservedIndirectEntry { bits } => {
                write!(f, "reserved packed indirect-table flag bits 0x{bits:04x}")
            }
        }
    }
}

/// Parsed packed descriptor flags.
///
/// There is **no** public unchecked constructor: flags only enter through the
/// checked decoders ([`Self::from_raw_direct`], [`Self::from_raw_indirect_entry`])
/// or the checked builder ([`Self::from_parts`]), all of which reject reserved bits.
///
/// ```compile_fail
/// use virtio_queue::packed::PackedDescriptorFlags;
/// // No public arbitrary/unchecked constructor exists.
/// let _ = PackedDescriptorFlags(0u16);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct PackedDescriptorFlags(u16);

impl PackedDescriptorFlags {
    /// Decode flags for an **available direct ring descriptor**; reject reserved bits.
    ///
    /// Known bits (`NEXT`/`WRITE`/`INDIRECT`/`AVAIL`/`USED`) are preserved exactly.
    #[inline]
    pub const fn from_raw_direct(raw: u16) -> Result<Self, PackedFlagsError> {
        let reserved = raw & !PACKED_DESC_F_KNOWN;
        if reserved != 0 {
            return Err(PackedFlagsError::ReservedDirect { bits: reserved });
        }
        Ok(Self(raw))
    }

    /// Decode flags for a **packed indirect-table entry**; only `WRITE` is meaningful.
    ///
    /// `NEXT`, `INDIRECT`, `AVAIL`, `USED` (and every other bit) are reserved here
    /// and rejected - publication bits never appear inside an indirect table.
    #[inline]
    pub const fn from_raw_indirect_entry(raw: u16) -> Result<Self, PackedFlagsError> {
        let reserved = raw & !PACKED_INDIRECT_ENTRY_F_KNOWN;
        if reserved != 0 {
            return Err(PackedFlagsError::ReservedIndirectEntry { bits: reserved });
        }
        Ok(Self(raw))
    }

    /// Assemble flags from individual known bits (host/test builder).
    ///
    /// Cannot produce reserved bits: only the five defined bits are addressable.
    #[inline]
    #[must_use]
    pub const fn from_parts(
        next: bool,
        write: bool,
        indirect: bool,
        avail: bool,
        used: bool,
    ) -> Self {
        let mut v = 0u16;
        if next {
            v |= PACKED_DESC_F_NEXT;
        }
        if write {
            v |= PACKED_DESC_F_WRITE;
        }
        if indirect {
            v |= PACKED_DESC_F_INDIRECT;
        }
        if avail {
            v |= PACKED_DESC_F_AVAIL;
        }
        if used {
            v |= PACKED_DESC_F_USED;
        }
        Self(v)
    }

    /// Raw bit pattern (diagnostics / wire encoding).
    #[inline]
    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// `NEXT`: the chain continues at the next physical ring position.
    #[inline]
    #[must_use]
    pub const fn has_next(self) -> bool {
        self.0 & PACKED_DESC_F_NEXT != 0
    }

    /// `WRITE`: the buffer is device-writable.
    #[inline]
    #[must_use]
    pub const fn is_write(self) -> bool {
        self.0 & PACKED_DESC_F_WRITE != 0
    }

    /// `INDIRECT`: the buffer holds an indirect descriptor table.
    #[inline]
    #[must_use]
    pub const fn is_indirect(self) -> bool {
        self.0 & PACKED_DESC_F_INDIRECT != 0
    }

    /// `AVAIL`: driver publication flag.
    #[inline]
    #[must_use]
    pub const fn is_avail(self) -> bool {
        self.0 & PACKED_DESC_F_AVAIL != 0
    }

    /// `USED`: device consumption flag.
    #[inline]
    #[must_use]
    pub const fn is_used(self) -> bool {
        self.0 & PACKED_DESC_F_USED != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_direct_bits_accepted_exactly() {
        let all = PACKED_DESC_F_KNOWN;
        let f = PackedDescriptorFlags::from_raw_direct(all).unwrap();
        assert_eq!(f.raw(), all);
        assert!(f.has_next());
        assert!(f.is_write());
        assert!(f.is_indirect());
        assert!(f.is_avail());
        assert!(f.is_used());
    }

    #[test]
    fn reserved_direct_bits_rejected_not_masked() {
        // bit 3 is reserved on a direct descriptor.
        let raw = PACKED_DESC_F_WRITE | (1 << 3);
        let err = PackedDescriptorFlags::from_raw_direct(raw).unwrap_err();
        assert_eq!(err, PackedFlagsError::ReservedDirect { bits: 1 << 3 });
    }

    #[test]
    fn indirect_entry_only_write_meaningful() {
        assert!(PackedDescriptorFlags::from_raw_indirect_entry(0).is_ok());
        assert!(PackedDescriptorFlags::from_raw_indirect_entry(PACKED_DESC_F_WRITE).is_ok());
        // NEXT inside a table is reserved.
        assert_eq!(
            PackedDescriptorFlags::from_raw_indirect_entry(PACKED_DESC_F_NEXT).unwrap_err(),
            PackedFlagsError::ReservedIndirectEntry {
                bits: PACKED_DESC_F_NEXT
            }
        );
        // AVAIL/USED inside a table are reserved (no publication inside tables).
        assert!(PackedDescriptorFlags::from_raw_indirect_entry(PACKED_DESC_F_AVAIL).is_err());
        assert!(PackedDescriptorFlags::from_raw_indirect_entry(PACKED_DESC_F_USED).is_err());
        assert!(PackedDescriptorFlags::from_raw_indirect_entry(PACKED_DESC_F_INDIRECT).is_err());
    }

    #[test]
    fn from_parts_builds_known_bits_only() {
        let f = PackedDescriptorFlags::from_parts(true, false, false, true, false);
        assert_eq!(f.raw(), PACKED_DESC_F_NEXT | PACKED_DESC_F_AVAIL);
        assert!(f.has_next());
        assert!(f.is_avail());
        assert!(!f.is_write());
    }
}
