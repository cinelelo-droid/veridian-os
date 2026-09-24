use heapless::Vec;

use super::sdt::{SDT_HEADER_LEN, SdtDescriptor, Signature, table_bytes};
use super::{AcpiError, read_u16, read_u64};

pub const MAX_MCFG_ENTRIES: usize = 8;
const MCFG_RESERVED_LEN: usize = 8;
const MCFG_ENTRY_LEN: usize = 16;

#[derive(Debug, Clone, Copy)]
pub struct McfgEntry {
    pub base_address: u64,
    pub segment_group: u16,
    pub start_bus: u8,
    pub end_bus: u8,
}

impl McfgEntry {
    pub fn ecam_size(&self) -> Result<u64, AcpiError> {
        let bus_count = self.end_bus as u64 - self.start_bus as u64 + 1;
        bus_count
            .checked_mul(1 << 20)
            .ok_or(AcpiError::AddressOverflow)
    }

    pub fn config_base_for_bus(&self, bus: u8) -> Result<u64, AcpiError> {
        if bus < self.start_bus || bus > self.end_bus {
            return Err(AcpiError::InvalidMcfg);
        }
        self.base_address
            .checked_add(((bus - self.start_bus) as u64) << 20)
            .ok_or(AcpiError::AddressOverflow)
    }
}

#[derive(Debug, Clone)]
pub struct McfgTable {
    pub entries: Vec<McfgEntry, MAX_MCFG_ENTRIES>,
}

pub fn parse(desc: SdtDescriptor) -> Result<McfgTable, AcpiError> {
    if desc.signature != Signature::MCFG {
        return Err(AcpiError::InvalidMcfg);
    }

    let bytes = table_bytes(&desc)?;
    let entries_start = SDT_HEADER_LEN + MCFG_RESERVED_LEN;
    if bytes.len() < entries_start {
        return Err(AcpiError::InvalidMcfg);
    }
    let payload = bytes.len() - entries_start;
    if payload % MCFG_ENTRY_LEN != 0 {
        return Err(AcpiError::InvalidMcfg);
    }

    let mut entries = Vec::new();
    for idx in 0..(payload / MCFG_ENTRY_LEN) {
        let offset = entries_start + idx * MCFG_ENTRY_LEN;
        let base_address = read_u64(bytes, offset).ok_or(AcpiError::InvalidMcfg)?;
        let segment_group = read_u16(bytes, offset + 8).ok_or(AcpiError::InvalidMcfg)?;
        let start_bus = *bytes.get(offset + 10).ok_or(AcpiError::InvalidMcfg)?;
        let end_bus = *bytes.get(offset + 11).ok_or(AcpiError::InvalidMcfg)?;
        if start_bus > end_bus {
            return Err(AcpiError::InvalidMcfg);
        }

        let entry = McfgEntry {
            base_address,
            segment_group,
            start_bus,
            end_bus,
        };
        let _ = entry.ecam_size()?;
        let end = entry
            .base_address
            .checked_add(entry.ecam_size()?.saturating_sub(1))
            .ok_or(AcpiError::AddressOverflow)?;

        // F-PCI-1-3: every (segment, bus) consumer resolves first-match,
        // so a second entry covering the same segment's buses would
        // silently steer reads/door writes to the first entry's ECAM
        // window. Every other malformedness in this parser refuses the
        // table — overlap refuses too (typed `InvalidMcfg`, never an
        // inert-skip: half-coverage is worse than none).
        if entries.iter().any(|prior: &McfgEntry| {
            prior.segment_group == segment_group
                && start_bus <= prior.end_bus
                && prior.start_bus <= end_bus
        }) {
            return Err(AcpiError::InvalidMcfg);
        }

        if entries.push(entry).is_err() {
            crate::serial_println!("[ACPI] MCFG entry list full; remaining entries truncated");
            break;
        }

        crate::serial_println!(
            "[ACPI] MCFG entry segment={} base={:#x} buses={:#04x}-{:#04x} end={:#x}",
            segment_group,
            base_address,
            start_bus,
            end_bus,
            end
        );
    }

    Ok(McfgTable { entries })
}
