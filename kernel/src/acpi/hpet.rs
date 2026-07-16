//! ACPI HPET description table parser (R0.2B-I.3A-F.0).
//!
//! Pure discovery only: validates the firmware table and produces an immutable
//! [`HpetDescriptor`]. This module never maps MMIO and never touches hardware.

/// Minimum HPET description table length (ACPI header + fixed fields).
pub const HPET_TABLE_MIN_LEN: usize = 56;

/// Offset of Event Timer Block ID.
const OFFSET_EVENT_TIMER_BLOCK_ID: usize = 36;
/// Offset of GAS base address structure.
const OFFSET_GAS: usize = 40;
const GAS_LEN: usize = 12;
const OFFSET_SEQUENCE: usize = 52;
const OFFSET_MINIMUM_TICK: usize = 53;

/// GAS Address Space ID: System Memory.
pub const GAS_SYSTEM_MEMORY: u8 = 0;
/// GAS Address Space ID: System I/O.
pub const GAS_SYSTEM_IO: u8 = 1;
/// GAS Address Space ID: PCI Configuration Space.
pub const GAS_PCI_CONFIG: u8 = 2;
/// GAS Address Space ID: Embedded Controller.
pub const GAS_EMBEDDED_CONTROLLER: u8 = 3;
/// GAS Address Space ID: SMBus.
pub const GAS_SMBUS: u8 = 4;
/// GAS Address Space ID: Platform Communications Channel.
pub const GAS_PCC: u8 = 0x0A;

/// Access size encodings accepted for a System Memory HPET base.
const ACCESS_UNDEFINED: u8 = 0;
const ACCESS_BYTE: u8 = 1;
const ACCESS_WORD: u8 = 2;
const ACCESS_DWORD: u8 = 3;
const ACCESS_QWORD: u8 = 4;

/// Inclusive register span required by F.0 (main counter at 0xF0 + 8 bytes).
pub const HPET_REGISTER_SPAN: u64 = 0xF8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HpetTableError {
    Missing,
    BadSignature,
    Truncated,
    DeclaredLengthTooShort,
    DeclaredLengthMismatch,
    InvalidChecksum,
    UnsupportedRevision,
    ZeroAddress,
    AddressOverflow,
    UnsupportedAddressSpace { space_id: u8 },
    InvalidGasBitWidth,
    InvalidGasBitOffset,
    InvalidGasAccessSize,
    AddressNotRepresentable,
    IncompatibleFields,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpetDescriptor {
    pub physical_address: u64,
    pub minimum_tick: u16,
    pub sequence_number: u8,
    pub hardware_revision: u8,
    pub comparator_count: u8,
    pub counter_is_64_bit: bool,
    pub legacy_replacement_capable: bool,
    pub vendor_id: u16,
    /// Exclusive end of the MMIO range that F.0 may map (`physical + span`).
    pub mmio_end_exclusive: u64,
    pub table_revision: u8,
}

impl HpetDescriptor {
    /// Page-aligned physical start of the minimal mapping.
    pub fn mapping_page_start(self) -> u64 {
        self.physical_address & !0xFFF
    }

    /// Exclusive page-aligned end of the minimal mapping.
    pub fn mapping_page_end_exclusive(self) -> Result<u64, HpetTableError> {
        let end = self.mmio_end_exclusive;
        let aligned = end
            .checked_add(0xFFF)
            .ok_or(HpetTableError::AddressOverflow)?
            & !0xFFF;
        Ok(aligned)
    }

    /// Number of 4 KiB pages required for the F.0 register window.
    pub fn mapping_page_count(self) -> Result<u32, HpetTableError> {
        let start = self.mapping_page_start();
        let end = self.mapping_page_end_exclusive()?;
        let bytes = end
            .checked_sub(start)
            .ok_or(HpetTableError::AddressOverflow)?;
        let pages = bytes / 4096;
        if pages == 0 || pages > 2 {
            // F.0 only covers ≤248 bytes; more than two pages means overflow/geometry failure.
            return Err(HpetTableError::AddressOverflow);
        }
        Ok(pages as u32)
    }
}

/// Parse a raw HPET ACPI description table.
///
/// `bytes` must be the full table as declared by the SDT length field. The
/// caller is responsible for providing a length-consistent buffer; this
/// function re-validates length and checksum without retaining a reference.
pub fn parse_hpet_table(bytes: &[u8]) -> Result<HpetDescriptor, HpetTableError> {
    if bytes.len() < HPET_TABLE_MIN_LEN {
        return Err(HpetTableError::Truncated);
    }
    if &bytes[0..4] != b"HPET" {
        return Err(HpetTableError::BadSignature);
    }

    let declared = read_u32(bytes, 4).ok_or(HpetTableError::Truncated)?;
    if (declared as usize) < HPET_TABLE_MIN_LEN {
        return Err(HpetTableError::DeclaredLengthTooShort);
    }
    if declared as usize != bytes.len() {
        return Err(HpetTableError::DeclaredLengthMismatch);
    }
    if !checksum_ok(bytes) {
        return Err(HpetTableError::InvalidChecksum);
    }

    let revision = bytes[8];
    // ACPI HPET description table revision is historically 1.
    if revision == 0 {
        return Err(HpetTableError::UnsupportedRevision);
    }

    let event_timer_block_id =
        read_u32(bytes, OFFSET_EVENT_TIMER_BLOCK_ID).ok_or(HpetTableError::Truncated)?;
    let hardware_revision = (event_timer_block_id & 0xFF) as u8;
    if hardware_revision == 0 {
        return Err(HpetTableError::IncompatibleFields);
    }
    let comparator_count = ((event_timer_block_id >> 8) & 0x1F) as u8;
    let counter_is_64_bit = (event_timer_block_id & (1 << 13)) != 0;
    let legacy_replacement_capable = (event_timer_block_id & (1 << 15)) != 0;
    let vendor_id = ((event_timer_block_id >> 16) & 0xFFFF) as u16;
    if vendor_id == 0 {
        return Err(HpetTableError::IncompatibleFields);
    }

    let gas = &bytes[OFFSET_GAS..OFFSET_GAS + GAS_LEN];
    let space_id = gas[0];
    match space_id {
        GAS_SYSTEM_MEMORY => {}
        GAS_SYSTEM_IO | GAS_PCI_CONFIG | GAS_EMBEDDED_CONTROLLER | GAS_SMBUS | GAS_PCC => {
            return Err(HpetTableError::UnsupportedAddressSpace { space_id });
        }
        other => {
            return Err(HpetTableError::UnsupportedAddressSpace { space_id: other });
        }
    }

    let bit_width = gas[1];
    // Accept 0 (unspecified), 32, or 64 for System Memory HPET bases.
    if bit_width != 0 && bit_width != 32 && bit_width != 64 {
        return Err(HpetTableError::InvalidGasBitWidth);
    }
    let bit_offset = gas[2];
    if bit_offset != 0 {
        return Err(HpetTableError::InvalidGasBitOffset);
    }
    let access_size = gas[3];
    if !matches!(
        access_size,
        ACCESS_UNDEFINED | ACCESS_BYTE | ACCESS_WORD | ACCESS_DWORD | ACCESS_QWORD
    ) {
        return Err(HpetTableError::InvalidGasAccessSize);
    }

    let physical_address = read_u64(gas, 4).ok_or(HpetTableError::Truncated)?;
    if physical_address == 0 {
        return Err(HpetTableError::ZeroAddress);
    }

    // Reject addresses that cannot be represented as a usize virtual base after
    // adding DIRECT_MAP_OFFSET on the host architecture. Checked later at map
    // time as well; here we only require the physical address itself fits in
    // the architectural phys width used by the kernel (52 bits).
    if physical_address & !0x000F_FFFF_FFFF_FFFF != 0 {
        return Err(HpetTableError::AddressNotRepresentable);
    }

    let mmio_end_exclusive = physical_address
        .checked_add(HPET_REGISTER_SPAN)
        .ok_or(HpetTableError::AddressOverflow)?;

    // Alignment of the base itself is not mandated by ACPI to be page-aligned,
    // but the main counter and capabilities registers are naturally aligned
    // relative to the base (offsets 0x00 / 0x10 / 0xF0). Reject unaligned bases
    // that would break 64-bit natural alignment of those registers.
    if physical_address % 8 != 0 {
        return Err(HpetTableError::IncompatibleFields);
    }

    let sequence_number = bytes[OFFSET_SEQUENCE];
    let minimum_tick = read_u16(bytes, OFFSET_MINIMUM_TICK).ok_or(HpetTableError::Truncated)?;

    let descriptor = HpetDescriptor {
        physical_address,
        minimum_tick,
        sequence_number,
        hardware_revision,
        comparator_count,
        counter_is_64_bit,
        legacy_replacement_capable,
        vendor_id,
        mmio_end_exclusive,
        table_revision: revision,
    };
    // Geometry must be computable without overflow before publication.
    let _ = descriptor.mapping_page_count()?;
    Ok(descriptor)
}

fn checksum_ok(bytes: &[u8]) -> bool {
    bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)) == 0
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let raw = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    let raw = bytes.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
    ]))
}

// Host tests live in kernel/tests/r01a-host (path include). This module stays
// freestanding-safe with no cfg(test) std/alloc dependency.
