//! ACPI FADT (FACP) parser for the Power Management Timer (R0.2B-I.3A-F.0W).
//!
//! Pure discovery: validates the firmware table and freezes an immutable
//! [`PmTimerDescriptor`]. Never maps MMIO, never issues port I/O, never writes.

/// Architectural ACPI PM Timer frequency (Hz).
///
/// Source: ACPI Specification (Power Management Timer) — the PM Timer is fixed
/// at 3.579545 MHz, the same base as the classic ISA timer crystal
/// (3 579 545 Hz). Represented as an integer; no floating-point conversion.
pub const ACPI_PM_TIMER_FREQUENCY_HZ: u64 = 3_579_545;

/// Minimum FADT length that includes legacy `PM_TMR_BLK` (offset 76 + 4).
pub const FADT_MIN_LEN_LEGACY_PM: usize = 80;
/// Minimum length that includes `Flags` (for `TMR_VAL_EXT`).
pub const FADT_MIN_LEN_FLAGS: usize = 116;
/// Minimum length that includes `X_PM_TMR_BLK` GAS (offset 208 + 12).
pub const FADT_MIN_LEN_X_PM: usize = 220;

const OFFSET_PM_TMR_BLK: usize = 76;
const OFFSET_PM_TMR_LEN: usize = 91;
const OFFSET_FLAGS: usize = 112;
const OFFSET_X_PM_TMR_BLK: usize = 208;
const GAS_LEN: usize = 12;

/// Flags bit 8: TMR_VAL_EXT — 1 ⇒ 32-bit PM timer, 0 ⇒ 24-bit.
pub const FADT_FLAG_TMR_VAL_EXT: u32 = 1 << 8;

pub const GAS_SYSTEM_MEMORY: u8 = 0;
pub const GAS_SYSTEM_IO: u8 = 1;
pub const GAS_PCI_CONFIG: u8 = 2;
pub const GAS_EMBEDDED_CONTROLLER: u8 = 3;
pub const GAS_SMBUS: u8 = 4;
pub const GAS_PCC: u8 = 0x0A;
pub const GAS_FFH: u8 = 0x7F;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadtError {
    Missing,
    BadSignature,
    Truncated,
    DeclaredLengthTooShort,
    DeclaredLengthMismatch,
    InvalidChecksum,
    UnsupportedRevision,
    NoPmTimerBlock,
    ZeroAddress,
    AddressOverflow,
    UnsupportedAddressSpace { space_id: u8 },
    InvalidGasBitWidth,
    InvalidGasBitOffset,
    InvalidGasAccessSize,
    InvalidPmTmrLen,
    LegacyExtendedConflict,
    PortOutOfRange,
    AddressNotRepresentable,
    IncompatibleFields,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PmTimerAddressSpace {
    SystemIo,
    SystemMemory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PmTimerWidth {
    Bits24,
    Bits32,
}

impl PmTimerWidth {
    pub const fn bits(self) -> u8 {
        match self {
            Self::Bits24 => 24,
            Self::Bits32 => 32,
        }
    }

    pub const fn mask(self) -> u32 {
        match self {
            Self::Bits24 => 0x00FF_FFFF,
            Self::Bits32 => 0xFFFF_FFFF,
        }
    }

    /// Maximum modular distance that remains unambiguous under wrap comparison.
    /// Using half the modulus keeps `expired` well-defined for forward deadlines.
    pub const fn max_safe_deadline_ticks(self) -> u32 {
        match self {
            Self::Bits24 => (1u32 << 23) - 1,
            Self::Bits32 => (1u32 << 31) - 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PmTimerSourceKind {
    ExtendedGas,
    LegacyBlock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PmTimerDescriptor {
    pub address_space: PmTimerAddressSpace,
    /// For SystemIo: port number. For SystemMemory: physical base.
    pub address: u64,
    pub width: PmTimerWidth,
    pub access_size: u8,
    pub source: PmTimerSourceKind,
    pub fadt_revision: u8,
    pub pm_tmr_len: u8,
}

/// Parse a raw FADT/FACP table into an immutable PM Timer descriptor.
pub fn parse_fadt_pm_timer(bytes: &[u8]) -> Result<PmTimerDescriptor, FadtError> {
    if bytes.len() < FADT_MIN_LEN_LEGACY_PM {
        return Err(FadtError::Truncated);
    }
    if &bytes[0..4] != b"FACP" {
        return Err(FadtError::BadSignature);
    }

    let declared = read_u32(bytes, 4).ok_or(FadtError::Truncated)?;
    if (declared as usize) < FADT_MIN_LEN_LEGACY_PM {
        return Err(FadtError::DeclaredLengthTooShort);
    }
    if declared as usize != bytes.len() {
        return Err(FadtError::DeclaredLengthMismatch);
    }
    if !checksum_ok(bytes) {
        return Err(FadtError::InvalidChecksum);
    }

    let revision = bytes[8];
    if revision == 0 {
        return Err(FadtError::UnsupportedRevision);
    }

    let pm_tmr_len = if bytes.len() > OFFSET_PM_TMR_LEN {
        bytes[OFFSET_PM_TMR_LEN]
    } else {
        4
    };
    // PM_TMR_LEN is the byte length of the PM timer block; architectural is 4.
    // F-ACPI-8 (w25-fix-acpi-firmware): a 0 length is not "absent" --
    // it leaves PM_TMR_BLK present with a declared width of zero
    // bytes, an inconsistent block. Refuse it with the same
    // malformedness class as every other non-4 length.
    if pm_tmr_len != 4 {
        return Err(FadtError::InvalidPmTmrLen);
    }

    let width = if bytes.len() >= FADT_MIN_LEN_FLAGS {
        let flags = read_u32(bytes, OFFSET_FLAGS).ok_or(FadtError::Truncated)?;
        if flags & FADT_FLAG_TMR_VAL_EXT != 0 {
            PmTimerWidth::Bits32
        } else {
            PmTimerWidth::Bits24
        }
    } else {
        // Pre-Flags FADT: ACPI defines 24-bit PM timer.
        PmTimerWidth::Bits24
    };

    let legacy = parse_legacy_pm(bytes)?;
    let extended = parse_x_pm(bytes)?;

    match (extended, legacy) {
        (Some(ext), Some(leg)) => {
            if !compatible_blocks(&ext, &leg) {
                return Err(FadtError::LegacyExtendedConflict);
            }
            // Prefer extended GAS when present and valid.
            Ok(finalize(
                ext,
                width,
                revision,
                pm_tmr_len,
                PmTimerSourceKind::ExtendedGas,
            )?)
        }
        (Some(ext), None) => Ok(finalize(
            ext,
            width,
            revision,
            pm_tmr_len,
            PmTimerSourceKind::ExtendedGas,
        )?),
        (None, Some(leg)) => Ok(finalize(
            leg,
            width,
            revision,
            pm_tmr_len,
            PmTimerSourceKind::LegacyBlock,
        )?),
        (None, None) => Err(FadtError::NoPmTimerBlock),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RawBlock {
    space: PmTimerAddressSpace,
    address: u64,
    bit_width: u8,
    bit_offset: u8,
    access_size: u8,
}

fn parse_legacy_pm(bytes: &[u8]) -> Result<Option<RawBlock>, FadtError> {
    if bytes.len() < FADT_MIN_LEN_LEGACY_PM {
        return Ok(None);
    }
    let port = read_u32(bytes, OFFSET_PM_TMR_BLK).ok_or(FadtError::Truncated)?;
    if port == 0 {
        return Ok(None);
    }
    // Legacy block is I/O space, 32-bit port address (low 16 typically used).
    if port > u16::MAX as u32 {
        return Err(FadtError::PortOutOfRange);
    }
    Ok(Some(RawBlock {
        space: PmTimerAddressSpace::SystemIo,
        address: port as u64,
        // Legacy PM_TMR_BLK has no GAS bit_width; width comes from Flags only.
        bit_width: 0,
        bit_offset: 0,
        access_size: 3, // dword access size of the block
    }))
}

fn parse_x_pm(bytes: &[u8]) -> Result<Option<RawBlock>, FadtError> {
    if bytes.len() < FADT_MIN_LEN_X_PM {
        return Ok(None);
    }
    let gas = &bytes[OFFSET_X_PM_TMR_BLK..OFFSET_X_PM_TMR_BLK + GAS_LEN];
    let space_id = gas[0];
    let bit_width = gas[1];
    let bit_offset = gas[2];
    let access_size = gas[3];
    let address = read_u64(gas, 4).ok_or(FadtError::Truncated)?;

    // All-zero GAS means "not implemented" per ACPI.
    if space_id == 0 && bit_width == 0 && bit_offset == 0 && access_size == 0 && address == 0 {
        return Ok(None);
    }
    if address == 0 {
        return Err(FadtError::ZeroAddress);
    }
    if bit_offset != 0 {
        return Err(FadtError::InvalidGasBitOffset);
    }
    // Accept 0 (unspecified), 24, or 32 for bit width of the timer value.
    if bit_width != 0 && bit_width != 24 && bit_width != 32 {
        return Err(FadtError::InvalidGasBitWidth);
    }
    if !matches!(access_size, 0 | 1 | 2 | 3 | 4) {
        return Err(FadtError::InvalidGasAccessSize);
    }

    let space = match space_id {
        GAS_SYSTEM_MEMORY => PmTimerAddressSpace::SystemMemory,
        GAS_SYSTEM_IO => PmTimerAddressSpace::SystemIo,
        GAS_PCI_CONFIG | GAS_EMBEDDED_CONTROLLER | GAS_SMBUS | GAS_PCC | GAS_FFH => {
            return Err(FadtError::UnsupportedAddressSpace { space_id });
        }
        other => return Err(FadtError::UnsupportedAddressSpace { space_id: other }),
    };

    if space == PmTimerAddressSpace::SystemIo && address > u16::MAX as u64 {
        return Err(FadtError::PortOutOfRange);
    }
    if space == PmTimerAddressSpace::SystemMemory && address & !0x000F_FFFF_FFFF_FFFF != 0 {
        return Err(FadtError::AddressNotRepresentable);
    }

    Ok(Some(RawBlock {
        space,
        address,
        bit_width,
        bit_offset,
        access_size,
    }))
}

fn compatible_blocks(ext: &RawBlock, leg: &RawBlock) -> bool {
    // Significant conflict: different spaces, or I/O ports that disagree.
    if ext.space != leg.space {
        // Extended SystemMemory vs legacy I/O is a real conflict when both non-zero.
        return false;
    }
    match ext.space {
        PmTimerAddressSpace::SystemIo => {
            // Compare low 16 bits of the port.
            (ext.address as u16) == (leg.address as u16)
        }
        PmTimerAddressSpace::SystemMemory => ext.address == leg.address,
    }
}

fn finalize(
    block: RawBlock,
    table_width: PmTimerWidth,
    revision: u8,
    pm_tmr_len: u8,
    source: PmTimerSourceKind,
) -> Result<PmTimerDescriptor, FadtError> {
    // GAS Register Bit Width describes the *access* width of the register, not
    // necessarily the architectural timer value width from TMR_VAL_EXT.
    // A 32-bit I/O access with a 24-bit timer value is the common ACPI pattern.
    // Reject only the impossible case: 24-bit access with a 32-bit timer value.
    if block.bit_width == 24 && table_width == PmTimerWidth::Bits32 {
        return Err(FadtError::IncompatibleFields);
    }

    Ok(PmTimerDescriptor {
        address_space: block.space,
        address: block.address,
        width: table_width,
        access_size: block.access_size,
        source,
        fadt_revision: revision,
        pm_tmr_len,
    })
}

fn checksum_ok(bytes: &[u8]) -> bool {
    bytes.iter().fold(0u8, |sum, b| sum.wrapping_add(*b)) == 0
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
