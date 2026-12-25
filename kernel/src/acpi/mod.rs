//! Minimal ACPI table discovery for read-only hardware probing.

// R0.7 25.6b: the DMAR parser also compiles under
// `r02b-i1-logical-topology`, where the boot lane feeds parsed DRHD/RMRR
// structures into `platform::wiring::install_from_madt` (the
// DMAR→inventory join). `acpi` itself is the parent gate.
#[cfg(any(feature = "iommu", feature = "r02b-i1-logical-topology"))]
pub mod dmar;
pub mod fadt;
pub mod hpet;
#[cfg(feature = "iommu")]
pub mod ivrs;
pub mod madt;
pub mod mcfg;
pub mod rsdp;
pub mod sdt;

use heapless::Vec;
use veridian_shared::BootInfo;

use self::fadt::PmTimerDescriptor;
use self::hpet::HpetDescriptor;
use self::mcfg::McfgTable;
use self::rsdp::RsdpInfo;
use self::sdt::{SdtDescriptor, Signature};

pub const MAX_SDT_TABLES: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpiError {
    MissingRsdp,
    InvalidRsdp,
    InvalidChecksum,
    InvalidSdt,
    InvalidMcfg,
    InvalidDmar,
    InvalidIvrs,
    InvalidHpet,
    InvalidFadt,
    MissingMcfg,
    Unsupported,
    AddressOverflow,
    TableListFull,
}

#[derive(Debug)]
pub struct AcpiTables {
    pub rsdp: RsdpInfo,
    pub root: SdtDescriptor,
    pub tables: Vec<SdtDescriptor, MAX_SDT_TABLES>,
    pub mcfg: Option<McfgTable>,
    pub madt: Option<SdtDescriptor>,
    pub dmar: Option<SdtDescriptor>,
    pub ivrs: Option<SdtDescriptor>,
    /// Immutable HPET descriptor when the table is present and valid.
    /// `None` means absent or invalid; distinguished via probe logs.
    pub hpet: Option<HpetDescriptor>,
    /// Immutable ACPI PM Timer descriptor from FADT when valid.
    pub pm_timer: Option<PmTimerDescriptor>,
}

pub fn probe(boot_info: &'static BootInfo) -> Result<AcpiTables, AcpiError> {
    let rsdp = rsdp::find(boot_info)?;
    crate::serial_println!(
        "[ACPI] RSDP found phys={:#x} revision={} rsdt={:#x} xsdt={:#x}",
        rsdp.phys,
        rsdp.revision,
        rsdp.rsdt_address,
        rsdp.xsdt_address.unwrap_or(0)
    );

    let (root, entries) = sdt::discover_tables(&rsdp)?;
    crate::serial_println!(
        "[ACPI] {} found phys={:#x} tables={}",
        root.signature,
        root.phys,
        entries.len()
    );

    let mcfg_desc = find_table(&entries, Signature::MCFG)?;
    let madt = find_table(&entries, Signature::APIC)?;
    let dmar = find_table(&entries, Signature::DMAR)?;
    let ivrs = find_table(&entries, Signature::IVRS)?;
    let hpet_desc = find_table(&entries, Signature::HPET)?;
    let fadt_desc = find_table(&entries, Signature::FACP)?;

    let mcfg = match mcfg_desc {
        Some(desc) => {
            crate::serial_println!("[ACPI] table MCFG found phys={:#x}", desc.phys);
            parse_mcfg_for_probe(desc)?
        }
        None => {
            crate::serial_println!("[ACPI] table MCFG missing");
            None
        }
    };

    log_table_presence("DMAR", dmar);
    log_table_presence("IVRS", ivrs);
    log_table_presence("APIC", madt);
    log_table_presence("HPET", hpet_desc);
    log_table_presence("FACP", fadt_desc);

    // Parse HPET into an immutable descriptor. The parser never maps MMIO.
    // Invalid tables yield None plus a diagnostic; they do not abort ACPI probe.
    let hpet = match hpet_desc {
        Some(desc) => match parse_hpet_descriptor(desc) {
            Ok(descriptor) => {
                crate::serial_println!(
                    "[ACPI] HPET descriptor frozen phys={:#x} vendor={:#x} rev={}",
                    descriptor.physical_address,
                    descriptor.vendor_id,
                    descriptor.hardware_revision
                );
                Some(descriptor)
            }
            Err(err) => {
                crate::serial_println!("[ACPI] HPET table invalid: {:?}", err);
                None
            }
        },
        None => None,
    };

    // Parse FADT PM Timer block (read-only descriptor). No I/O / MMIO here.
    let pm_timer = match fadt_desc {
        Some(desc) => match parse_pm_timer_descriptor(desc) {
            Ok(descriptor) => {
                crate::serial_println!(
                    "[ACPI] PM timer descriptor frozen space={:?} addr={:#x} width={}",
                    descriptor.address_space,
                    descriptor.address,
                    descriptor.width.bits()
                );
                Some(descriptor)
            }
            Err(err) => {
                crate::serial_println!("[ACPI] FADT/PM timer invalid: {:?}", err);
                None
            }
        },
        None => None,
    };

    Ok(AcpiTables {
        rsdp,
        root,
        tables: entries,
        mcfg,
        madt,
        dmar,
        ivrs,
        hpet,
        pm_timer,
    })
}

fn parse_hpet_descriptor(desc: SdtDescriptor) -> Result<HpetDescriptor, AcpiError> {
    if desc.signature != Signature::HPET {
        return Err(AcpiError::InvalidHpet);
    }
    let bytes = sdt::table_bytes(&desc).map_err(|_| AcpiError::InvalidHpet)?;
    hpet::parse_hpet_table(bytes).map_err(|_| AcpiError::InvalidHpet)
}

fn parse_pm_timer_descriptor(desc: SdtDescriptor) -> Result<PmTimerDescriptor, AcpiError> {
    if desc.signature != Signature::FACP {
        return Err(AcpiError::InvalidFadt);
    }
    let bytes = sdt::table_bytes(&desc).map_err(|_| AcpiError::InvalidFadt)?;
    // FADT Century (offset 108): CMOS index of the RTC century register,
    // consumed by the one-shot wall-clock read (0 = not supported).
    if bytes.len() > 108 {
        crate::syscall::FADT_CENTURY_REG
            .store(bytes[108], core::sync::atomic::Ordering::Relaxed);
    }
    fadt::parse_fadt_pm_timer(bytes).map_err(|err| {
        crate::serial_println!("[ACPI] FADT PM timer parse error: {:?}", err);
        AcpiError::InvalidFadt
    })
}

#[cfg(feature = "pci")]
fn parse_mcfg_for_probe(desc: SdtDescriptor) -> Result<Option<McfgTable>, AcpiError> {
    Ok(Some(mcfg::parse(desc)?))
}

#[cfg(not(feature = "pci"))]
fn parse_mcfg_for_probe(_desc: SdtDescriptor) -> Result<Option<McfgTable>, AcpiError> {
    Ok(None)
}

pub fn require_mcfg(tables: &AcpiTables) -> Result<&McfgTable, AcpiError> {
    tables.mcfg.as_ref().ok_or(AcpiError::MissingMcfg)
}

fn find_table(
    entries: &Vec<SdtDescriptor, MAX_SDT_TABLES>,
    signature: Signature,
) -> Result<Option<SdtDescriptor>, AcpiError> {
    // F-ACPI-4 (w25-fix-acpi-firmware): a duplicate signature is a
    // firmware defect -- warn with every phys so the shadowed
    // duplicate is never invisible.
    //
    // F-ACFIX-REV-4 (corr-w25-acfix-rev): first-match precedence on
    // firmware-controlled order is gameable for a signature that
    // carries deny windows -- a shadow DMAR/IVRS placed first in the
    // XSDT wins the enumeration while the real table's RMRR/IVMD
    // fences never register. A duplicate of a fence-carrying
    // signature refuses the whole probe (fail closed); for the
    // descriptive signatures first-match keeps precedence.
    let fence_carrying = signature == Signature::DMAR || signature == Signature::IVRS;
    let mut seen = 0usize;
    for entry in entries.iter() {
        if entry.signature == signature {
            seen += 1;
            if seen > 1 {
                if fence_carrying {
                    crate::serial_println!(
                        "[ACPI] duplicate of fence-carrying signature {} phys={:#x}; probe refused",
                        signature,
                        entry.phys
                    );
                    return Err(AcpiError::InvalidSdt);
                }
                crate::serial_println!(
                    "[ACPI] duplicate signature {} phys={:#x} shadowed by first match",
                    signature,
                    entry.phys
                );
            }
        }
    }
    Ok(entries
        .iter()
        .copied()
        .find(|entry| entry.signature == signature))
}

fn log_table_presence(name: &str, table: Option<SdtDescriptor>) {
    match table {
        Some(desc) => crate::serial_println!(
            "[ACPI] table {} found phys={:#x} length={}",
            name,
            desc.phys,
            desc.length
        ),
        None => crate::serial_println!("[ACPI] table {} missing", name),
    }
}

pub(crate) fn phys_to_virt(phys: u64) -> Result<usize, AcpiError> {
    phys.checked_add(crate::mm::address::DIRECT_MAP_OFFSET)
        .map(|addr| addr as usize)
        .ok_or(AcpiError::AddressOverflow)
}

/// F-BOOT-1-11: firmware phys args are bounded to the rounded
/// direct-map extent — `phys_to_virt`'s checked_add alone stops u64
/// wrap, not unmapped spans. Out-of-extent requests refuse.
// SAFETY: contract -- `phys`+`len` span a firmware-resident region inside the direct map.
pub(crate) unsafe fn phys_slice<'a>(phys: u64, len: usize) -> Result<&'a [u8], AcpiError> {
    let extent = crate::mm::vmm::direct_map_phys_extent();
    let end = phys
        .checked_add(len as u64)
        .ok_or(AcpiError::AddressOverflow)?;
    if end > extent {
        return Err(AcpiError::AddressOverflow);
    }
    let virt = phys_to_virt(phys)?;
    // SAFETY: base+len span the region sized or checked directly above.
    Ok(unsafe { core::slice::from_raw_parts(virt as *const u8, len) })
}

pub(crate) fn checksum_ok(bytes: &[u8]) -> bool {
    bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)) == 0
}

pub(crate) fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let raw = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([raw[0], raw[1]]))
}

pub(crate) fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let raw = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

pub(crate) fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    let raw = bytes.get(offset..offset + 8)?;
    Some(u64::from_le_bytes([
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
    ]))
}
