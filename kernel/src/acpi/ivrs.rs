//! AMD-Vi IVRS table parser for read-only IOMMU discovery.

use heapless::Vec;

use super::sdt::{SDT_HEADER_LEN, SdtDescriptor, Signature, table_bytes};
use super::{AcpiError, read_u16, read_u32, read_u64};
use crate::mm::address::PAGE_SIZE;

pub const MAX_IVRS_BLOCKS: usize = 32;
pub const MAX_IVHD_BLOCKS: usize = 8;
pub const MAX_IVMD_BLOCKS: usize = 8;
pub const MAX_IVHD_DEVICE_ENTRIES: usize = 32;

const IVRS_HEADER_LEN: usize = SDT_HEADER_LEN + 12;
const IVRS_BLOCK_HEADER_LEN: usize = 4;

const IVHD_10H: u8 = 0x10;
const IVHD_11H: u8 = 0x11;
const IVHD_40H: u8 = 0x40;
const IVMD_ALL: u8 = 0x20;
const IVMD_RANGE: u8 = 0x21;
const IVMD_DEVICE: u8 = 0x22;

#[derive(Debug)]
pub struct IvrsTable {
    pub iv_info: u32,
    pub blocks: Vec<IvrsBlock, MAX_IVRS_BLOCKS>,
    pub ivhds: Vec<IvhdBlock, MAX_IVHD_BLOCKS>,
    pub ivmds: Vec<IvmdBlock, MAX_IVMD_BLOCKS>,
}

#[derive(Debug, Clone, Copy)]
pub struct IvrsBlock {
    pub block_type: u8,
    pub flags: u8,
    pub offset: usize,
    pub length: usize,
}

#[derive(Debug)]
pub struct IvhdBlock {
    pub block_type: u8,
    pub flags: u8,
    pub device_id_base: u16,
    pub capability_offset: u16,
    pub iommu_base: u64,
    pub pci_segment_group: u16,
    pub iommu_info: u16,
    pub feature_info: u32,
    pub device_entries: Vec<IvhdDeviceEntry, MAX_IVHD_DEVICE_ENTRIES>,
}

#[derive(Debug, Clone, Copy)]
pub struct IvhdDeviceEntry {
    pub raw_type: u8,
    pub device_id: u16,
    pub data: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct IvmdBlock {
    pub block_type: u8,
    pub flags: u8,
    pub device_id: u16,
    pub aux_data: u16,
    pub memory_base: u64,
    pub memory_length: u64,
}

pub fn parse(desc: SdtDescriptor) -> Result<IvrsTable, AcpiError> {
    if desc.signature != Signature::IVRS {
        return Err(AcpiError::InvalidIvrs);
    }

    let bytes = table_bytes(&desc)?;
    if bytes.len() < IVRS_HEADER_LEN {
        return Err(AcpiError::InvalidIvrs);
    }

    let iv_info = read_u32(bytes, SDT_HEADER_LEN).ok_or(AcpiError::InvalidIvrs)?;
    crate::serial_println!("[IOMMU][AMD-Vi] iv_info={:#x}", iv_info);

    let mut table = IvrsTable {
        iv_info,
        blocks: Vec::new(),
        ivhds: Vec::new(),
        ivmds: Vec::new(),
    };

    let mut offset = IVRS_HEADER_LEN;
    while offset < bytes.len() {
        if bytes.len() - offset < IVRS_BLOCK_HEADER_LEN {
            return Err(AcpiError::InvalidIvrs);
        }
        let block_type = bytes[offset];
        let flags = bytes[offset + 1];
        let length = read_u16(bytes, offset + 2).ok_or(AcpiError::InvalidIvrs)? as usize;
        if length < IVRS_BLOCK_HEADER_LEN
            || offset
                .checked_add(length)
                .ok_or(AcpiError::AddressOverflow)?
                > bytes.len()
        {
            return Err(AcpiError::InvalidIvrs);
        }

        let block = IvrsBlock {
            block_type,
            flags,
            offset,
            length,
        };
        if table.blocks.push(block).is_err() {
            // F-ACPI-3: denial-carrying IVMD records may not
            // truncate; refuse the table (w25-fix-acpi-firmware).
            crate::serial_println!(
                "[IOMMU][AMD-Vi] block list full; IVRS refused (denial-record truncation)"
            );
            return Err(AcpiError::InvalidIvrs);
        }

        let slice = &bytes[offset..offset + length];
        match block_type {
            IVHD_10H | IVHD_11H | IVHD_40H => {
                let ivhd = parse_ivhd(slice)?;
                crate::serial_println!(
                    "[IOMMU][AMD-Vi] IVHD type={:#04x} base={:#x} segment={} device_base={:#06x} entries={}",
                    ivhd.block_type,
                    ivhd.iommu_base,
                    ivhd.pci_segment_group,
                    ivhd.device_id_base,
                    ivhd.device_entries.len()
                );
                if table.ivhds.push(ivhd).is_err() {
                    crate::serial_println!("[IOMMU][AMD-Vi] IVHD list full; IVHD truncated");
                }
            }
            IVMD_ALL | IVMD_RANGE | IVMD_DEVICE => {
                let ivmd = parse_ivmd(slice)?;
                crate::serial_println!(
                    "[IOMMU][AMD-Vi] IVMD type={:#04x} base={:#x} len={:#x} device={:#06x}",
                    ivmd.block_type,
                    ivmd.memory_base,
                    ivmd.memory_length,
                    ivmd.device_id
                );
                if table.ivmds.push(ivmd).is_err() {
                    // F-ACPI-3: IVMDs are deny windows; dropping one
                    // un-fences its devices -- refusal, not warn.
                    crate::serial_println!(
                        "[IOMMU][AMD-Vi] IVMD list full; IVRS refused (denial-record truncation)"
                    );
                    return Err(AcpiError::InvalidIvrs);
                }
            }
            _ => crate::serial_println!(
                "[IOMMU][AMD-Vi] unsupported block type={:#04x} length={}",
                block_type,
                length
            ),
        }

        offset += length;
    }

    Ok(table)
}

fn parse_ivhd(bytes: &[u8]) -> Result<IvhdBlock, AcpiError> {
    if bytes.len() < 24 {
        return Err(AcpiError::InvalidIvrs);
    }

    let block_type = bytes[0];
    // IVHD type 0x40 extends the header to 32 bytes (EFR image); device
    // entries begin after it. Types 0x10/0x11 keep the 24-byte header.
    let entries_start = if block_type == IVHD_40H { 32 } else { 24 };
    if bytes.len() < entries_start {
        return Err(AcpiError::InvalidIvrs);
    }
    let flags = bytes[1];
    let device_id_base = read_u16(bytes, 4).ok_or(AcpiError::InvalidIvrs)?;
    let capability_offset = read_u16(bytes, 6).ok_or(AcpiError::InvalidIvrs)?;
    let iommu_base = read_u64(bytes, 8).ok_or(AcpiError::InvalidIvrs)?;
    let pci_segment_group = read_u16(bytes, 16).ok_or(AcpiError::InvalidIvrs)?;
    let iommu_info = read_u16(bytes, 18).ok_or(AcpiError::InvalidIvrs)?;
    let feature_info = read_u32(bytes, 20).ok_or(AcpiError::InvalidIvrs)?;
    let device_entries = parse_ivhd_device_entries(bytes, entries_start)?;

    Ok(IvhdBlock {
        block_type,
        flags,
        device_id_base,
        capability_offset,
        iommu_base,
        pci_segment_group,
        iommu_info,
        feature_info,
        device_entries,
    })
}

fn parse_ivmd(bytes: &[u8]) -> Result<IvmdBlock, AcpiError> {
    if bytes.len() < 32 {
        return Err(AcpiError::InvalidIvrs);
    }

    let block_type = bytes[0];
    let flags = bytes[1];
    let device_id = read_u16(bytes, 4).ok_or(AcpiError::InvalidIvrs)?;
    let aux_data = read_u16(bytes, 6).ok_or(AcpiError::InvalidIvrs)?;
    let memory_base = read_u64(bytes, 16).ok_or(AcpiError::InvalidIvrs)?;
    let memory_length = read_u64(bytes, 24).ok_or(AcpiError::InvalidIvrs)?;
    // F-ACPI-6 (w25-fix-acpi-firmware): mirror the DMAR RMRR gates on
    // IVMD -- the consumer preserves each IVMD as a deny-list
    // candidate, so a zero-length, wrapping, or unaligned window
    // authors a wrong DMA fence. Non-zero length; base/limit derived
    // via checked_add; page alignment on both ends.
    if memory_length == 0 {
        return Err(AcpiError::InvalidIvrs);
    }
    let memory_limit = memory_base
        .checked_add(memory_length)
        .ok_or(AcpiError::InvalidIvrs)?;
    if memory_base % PAGE_SIZE != 0 || memory_limit % PAGE_SIZE != 0 {
        return Err(AcpiError::InvalidIvrs);
    }

    Ok(IvmdBlock {
        block_type,
        flags,
        device_id,
        aux_data,
        memory_base,
        memory_length,
    })
}

/// F-IOMMU-1-12 (audit-iommu-1): IVHD device entries are variable-stride
/// — a fixed +4 walk silently splits any extended record into phantom
/// entries. Length rules follow the AMD IOMMU spec / Linux
/// `ivhd_entry_length`: legacy types (<0x40) are 4 bytes, extended types
/// (0x40..0x80) are 8 bytes, and the 0xF0 special entry carries its tail
/// length in its own byte at +21 (total = 22 + that byte). Any other
/// type is malformed input for this parser — fail closed rather than
/// mis-walk the block.
fn ivhd_entry_len(bytes: &[u8], offset: usize) -> Result<usize, AcpiError> {
    let raw_type = bytes[offset];
    if raw_type < 0x40 {
        Ok(4)
    } else if raw_type < 0x80 {
        Ok(8)
    } else if raw_type == 0xf0 {
        Ok(*bytes
            .get(offset + 21)
            .ok_or(AcpiError::InvalidIvrs)? as usize
            + 22)
    } else {
        Err(AcpiError::InvalidIvrs)
    }
}

fn parse_ivhd_device_entries(
    bytes: &[u8],
    start: usize,
) -> Result<Vec<IvhdDeviceEntry, MAX_IVHD_DEVICE_ENTRIES>, AcpiError> {
    let mut entries = Vec::new();
    let mut offset = start;
    while offset + 4 <= bytes.len() {
        let entry_len = ivhd_entry_len(bytes, offset)?;
        if offset
            .checked_add(entry_len)
            .ok_or(AcpiError::AddressOverflow)?
            > bytes.len()
        {
            return Err(AcpiError::InvalidIvrs);
        }
        let raw_type = bytes[offset];
        let device_id = read_u16(bytes, offset + 1).ok_or(AcpiError::InvalidIvrs)?;
        let data = bytes[offset + 3];
        crate::serial_println!(
            "[IOMMU][AMD-Vi] device entry type={:#04x} device={:#06x} data={:#04x} len={}",
            raw_type,
            device_id,
            data,
            entry_len
        );
        if entries
            .push(IvhdDeviceEntry {
                raw_type,
                device_id,
                data,
            })
            .is_err()
        {
            crate::serial_println!("[IOMMU][AMD-Vi] device entry list full; entries truncated");
            break;
        }
        offset += entry_len;
    }

    if offset != bytes.len() {
        return Err(AcpiError::InvalidIvrs);
    }
    Ok(entries)
}
