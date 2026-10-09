use core::fmt;
use heapless::Vec;

use super::rsdp::RsdpInfo;
use super::{AcpiError, MAX_SDT_TABLES, checksum_ok, phys_slice, read_u32, read_u64};

pub const SDT_HEADER_LEN: usize = 36;
const MAX_SDT_LEN: usize = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Signature(pub [u8; 4]);

impl Signature {
    pub const XSDT: Self = Self(*b"XSDT");
    pub const RSDT: Self = Self(*b"RSDT");
    pub const MCFG: Self = Self(*b"MCFG");
    pub const APIC: Self = Self(*b"APIC");
    pub const DMAR: Self = Self(*b"DMAR");
    pub const IVRS: Self = Self(*b"IVRS");
    pub const HPET: Self = Self(*b"HPET");
    pub const FACP: Self = Self(*b"FACP");

    fn from_slice(bytes: &[u8]) -> Option<Self> {
        Some(Self([
            *bytes.first()?,
            *bytes.get(1)?,
            *bytes.get(2)?,
            *bytes.get(3)?,
        ]))
    }
}

impl fmt::Display for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(f, "{}", byte as char)?;
        }
        Ok(())
    }
}

impl fmt::Debug for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SdtDescriptor {
    pub signature: Signature,
    pub phys: u64,
    pub length: u32,
    pub revision: u8,
}

pub fn discover_tables(
    rsdp: &RsdpInfo,
) -> Result<(SdtDescriptor, Vec<SdtDescriptor, MAX_SDT_TABLES>), AcpiError> {
    if let Some(xsdt) = rsdp.xsdt_address {
        match enumerate_root(xsdt, Signature::XSDT) {
            Ok(result) => return Ok(result),
            Err(err) => {
                crate::serial_println!(
                    "[ACPI] XSDT invalid at {:#x}: {:?}; trying RSDT",
                    xsdt,
                    err
                );
            }
        }
    }

    if rsdp.rsdt_address != 0 {
        return enumerate_root(rsdp.rsdt_address as u64, Signature::RSDT);
    }

    Err(AcpiError::Unsupported)
}

pub fn read_descriptor(phys: u64) -> Result<SdtDescriptor, AcpiError> {
    // SAFETY: callee contract -- `phys`+`len` span a firmware region in the direct map.
    let header = unsafe { phys_slice(phys, SDT_HEADER_LEN)? };
    let signature = Signature::from_slice(&header[0..4]).ok_or(AcpiError::InvalidSdt)?;
    let length = read_u32(header, 4).ok_or(AcpiError::InvalidSdt)?;
    if length as usize > MAX_SDT_LEN || (length as usize) < SDT_HEADER_LEN {
        return Err(AcpiError::InvalidSdt);
    }
    // SAFETY: callee contract -- `phys`+`len` span a firmware region in the direct map.
    let full = unsafe { phys_slice(phys, length as usize)? };
    if !checksum_ok(full) {
        return Err(AcpiError::InvalidChecksum);
    }

    Ok(SdtDescriptor {
        signature,
        phys,
        length,
        revision: header[8],
    })
}

pub fn table_bytes(desc: &SdtDescriptor) -> Result<&'static [u8], AcpiError> {
    // SAFETY: callee contract -- `phys`+`len` span a firmware region in the direct map.
    unsafe { phys_slice(desc.phys, desc.length as usize) }
}

fn enumerate_root(
    phys: u64,
    expected: Signature,
) -> Result<(SdtDescriptor, Vec<SdtDescriptor, MAX_SDT_TABLES>), AcpiError> {
    let root = read_descriptor(phys)?;
    if root.signature != expected {
        return Err(AcpiError::InvalidSdt);
    }
    let bytes = table_bytes(&root)?;
    let entry_size = if expected == Signature::XSDT { 8 } else { 4 };
    let payload_len = root.length as usize - SDT_HEADER_LEN;
    if payload_len % entry_size != 0 {
        return Err(AcpiError::InvalidSdt);
    }

    let mut tables = Vec::new();
    for idx in 0..(payload_len / entry_size) {
        let offset = SDT_HEADER_LEN + idx * entry_size;
        let table_phys = if entry_size == 8 {
            read_u64(bytes, offset).ok_or(AcpiError::InvalidSdt)?
        } else {
            read_u32(bytes, offset).ok_or(AcpiError::InvalidSdt)? as u64
        };
        if table_phys == 0 {
            continue;
        }
        // F-ACPI-2 (w25-fix-acpi-firmware): an SDT entry's phys must
        // name ACPI data -- the memory_map region covering the
        // descriptor window is AcpiReclaimable/AcpiNvs/Reserved,
        // never Usable RAM (a hostile XSDT parks checksum-valid fake
        // tables there) and never a device aperture (an SDT phys in
        // the MMIO hole reads real device registers while
        // header-hunting). A refused phys skips the entry -- one
        // bogus pointer must not sink the rest of the walk.
        let acpi_data = unsafe { crate::BOOT_INFO }
            .map(|info| {
                crate::mm::phys_window_is_acpi_data(
                    &info.memory_map,
                    table_phys,
                    SDT_HEADER_LEN as u64,
                )
            })
            .unwrap_or(false);
        if !acpi_data {
            crate::serial_println!(
                "[ACPI] SDT entry phys {:#x} is not ACPI data; skipped",
                table_phys
            );
            continue;
        }
        match read_descriptor(table_phys) {
            Ok(desc) => {
                if tables.push(desc).is_err() {
                    crate::serial_println!("[ACPI] table list full; remaining SDTs truncated");
                    return Err(AcpiError::TableListFull);
                }
                crate::serial_println!(
                    "[ACPI] table {} found phys={:#x} length={}",
                    desc.signature,
                    desc.phys,
                    desc.length
                );
            }
            Err(err) => {
                crate::serial_println!("[ACPI] table at {:#x} skipped: {:?}", table_phys, err)
            }
        }
    }

    Ok((root, tables))
}
