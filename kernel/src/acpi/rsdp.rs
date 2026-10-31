use veridian_shared::BootInfo;

use super::{AcpiError, checksum_ok, phys_slice, read_u16, read_u32, read_u64};

const RSDP_SIGNATURE: &[u8; 8] = b"RSD PTR ";
const RSDP_V1_LEN: usize = 20;
const RSDP_V2_MIN_LEN: usize = 36;
const MAX_RSDP_LEN: usize = 4096;

#[derive(Debug, Clone, Copy)]
pub struct RsdpInfo {
    pub phys: u64,
    pub revision: u8,
    pub rsdt_address: u32,
    pub xsdt_address: Option<u64>,
}

pub fn find(boot_info: &'static BootInfo) -> Result<RsdpInfo, AcpiError> {
    if let Some(phys) = boot_info.rsdp_address {
        return parse_at(phys);
    }

    scan_fallback().ok_or(AcpiError::MissingRsdp)?
}

fn parse_at(phys: u64) -> Result<RsdpInfo, AcpiError> {
    // SAFETY: callee contract -- `phys`+`len` span a firmware region in the direct map.
    let base = unsafe { phys_slice(phys, RSDP_V2_MIN_LEN)? };
    if base.get(0..8) != Some(RSDP_SIGNATURE.as_slice()) {
        return Err(AcpiError::InvalidRsdp);
    }
    if !checksum_ok(&base[..RSDP_V1_LEN]) {
        return Err(AcpiError::InvalidChecksum);
    }

    let revision = base[15];
    let rsdt_address = read_u32(base, 16).ok_or(AcpiError::InvalidRsdp)?;
    let xsdt_address = if revision >= 2 {
        let length = read_u32(base, 20).ok_or(AcpiError::InvalidRsdp)? as usize;
        if !(RSDP_V2_MIN_LEN..=MAX_RSDP_LEN).contains(&length) {
            return Err(AcpiError::InvalidRsdp);
        }
        // SAFETY: callee contract -- `phys`+`len` span a firmware region in the direct map.
        let full = unsafe { phys_slice(phys, length)? };
        if !checksum_ok(full) {
            return Err(AcpiError::InvalidChecksum);
        }
        let xsdt = read_u64(full, 24).ok_or(AcpiError::InvalidRsdp)?;
        if xsdt == 0 { None } else { Some(xsdt) }
    } else {
        None
    };

    Ok(RsdpInfo {
        phys,
        revision,
        rsdt_address,
        xsdt_address,
    })
}

fn scan_fallback() -> Option<Result<RsdpInfo, AcpiError>> {
    // SAFETY: callee contract -- `phys`+`len` span a firmware region in the direct map.
    let ebda_segment = unsafe {
        let bytes = phys_slice(0x40e, 2).ok()?;
        read_u16(bytes, 0)?
    };
    let ebda_phys = (ebda_segment as u64) << 4;
    if ebda_phys != 0 {
        if let Some(found) = scan_range(ebda_phys, ebda_phys.saturating_add(1024)) {
            return Some(found);
        }
    }
    scan_range(0xE0000, 0x100000)
}

fn scan_range(start: u64, end: u64) -> Option<Result<RsdpInfo, AcpiError>> {
    let mut phys = start;
    while phys + RSDP_V1_LEN as u64 <= end {
        // SAFETY: callee contract -- `phys`+`len` span a firmware region in the direct map.
        if let Ok(bytes) = unsafe { phys_slice(phys, RSDP_V1_LEN) } {
            if bytes.get(0..8) == Some(RSDP_SIGNATURE.as_slice()) {
                return Some(parse_at(phys));
            }
        }
        phys = phys.saturating_add(16);
    }
    None
}
