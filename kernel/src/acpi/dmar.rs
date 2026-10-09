//! Intel VT-d DMAR table parser for read-only IOMMU discovery.

use heapless::Vec;

use super::sdt::{SDT_HEADER_LEN, SdtDescriptor, Signature, table_bytes};
use super::{AcpiError, read_u16, read_u32, read_u64};

pub const MAX_DMAR_STRUCTURES: usize = 32;
pub const MAX_DMAR_DRHDS: usize = 8;
pub const MAX_DMAR_RMRRS: usize = 8;
pub const MAX_DEVICE_SCOPES: usize = 16;
/// PCI-path hops retained per device-scope record. A DMAR path lists
/// the {device,function} pairs from the record's start bus down to the
/// covered function/bridge; deeper-than-this hierarchies truncate and
/// can only ever under-claim (fail closed).
pub const MAX_SCOPE_PATH: usize = 8;

const DMAR_HEADER_LEN: usize = SDT_HEADER_LEN + 12;
const REMAP_HEADER_LEN: usize = 4;

const DMAR_STRUCT_DRHD: u16 = 0;
const DMAR_STRUCT_RMRR: u16 = 1;
const DMAR_STRUCT_ATSR: u16 = 2;
const DMAR_STRUCT_RHSA: u16 = 3;

/// DMAR device-scope `scope_type`: a single PCI endpoint.
pub const DMAR_SCOPE_TYPE_ENDPOINT: u8 = 1;
/// DMAR device-scope `scope_type`: a PCI sub-hierarchy rooted at a bridge.
/// The record's `bus` is the bridge's *parent* bus (where the first path
/// hop sits); the covered range is the sub-hierarchy BEHIND the bridge —
/// its secondary..=subordinate bus numbers — never `bus` itself.
pub const DMAR_SCOPE_TYPE_BRIDGE: u8 = 2;

#[derive(Debug)]
pub struct DmarTable {
    pub host_address_width: u8,
    pub flags: u8,
    pub structures: Vec<DmarStructure, MAX_DMAR_STRUCTURES>,
    pub drhds: Vec<Drhd, MAX_DMAR_DRHDS>,
    pub rmrrs: Vec<Rmrr, MAX_DMAR_RMRRS>,
}

#[derive(Debug, Clone, Copy)]
pub struct DmarStructure {
    pub kind: u16,
    pub offset: usize,
    pub length: usize,
}

#[derive(Debug)]
pub struct Drhd {
    pub flags: u8,
    pub segment: u16,
    pub register_base: u64,
    pub include_all: bool,
    pub scopes: Vec<DeviceScope, MAX_DEVICE_SCOPES>,
}

#[derive(Debug)]
pub struct Rmrr {
    pub segment: u16,
    pub base: u64,
    pub limit: u64,
    pub scopes: Vec<DeviceScope, MAX_DEVICE_SCOPES>,
}

/// One {device,function} hop in a DMAR device-scope PCI path: the
/// function reached by reading config space at `device.function` on the
/// bus the previous hop's secondary-bus register names (the record's
/// `bus` for path[0]).
#[derive(Debug, Clone, Copy)]
pub struct DeviceScopePath {
    pub device: u8,
    pub function: u8,
}

#[derive(Debug, Clone)]
pub struct DeviceScope {
    pub scope_type: u8,
    pub enumeration_id: u8,
    /// The record's START BUS. For a type-1 (endpoint) scope this is the
    /// endpoint's own bus; for a type-2 (sub-hierarchy) scope it is the
    /// covered bridge's PARENT bus — a reachability coordinate, never
    /// coverage itself.
    pub bus: u8,
    /// path[0] split out — the scope's {device,function} on `bus`.
    pub device: u8,
    pub function: u8,
    /// The declared PCI path, entry 0 = path[0] (the {device,function}
    /// pair duplicated above). Truncated at `MAX_SCOPE_PATH`.
    pub path: Vec<DeviceScopePath, MAX_SCOPE_PATH>,
    /// The declared path exceeded `MAX_SCOPE_PATH` — a truncated path
    /// cannot resolve a sub-hierarchy's covered bridge, so consumers
    /// must refuse rather than walk a partial chain.
    pub path_truncated: bool,
}

pub fn parse(desc: SdtDescriptor) -> Result<DmarTable, AcpiError> {
    if desc.signature != Signature::DMAR {
        return Err(AcpiError::InvalidDmar);
    }

    let bytes = table_bytes(&desc)?;
    if bytes.len() < DMAR_HEADER_LEN {
        return Err(AcpiError::InvalidDmar);
    }

    let host_address_width = bytes[SDT_HEADER_LEN];
    let flags = bytes[SDT_HEADER_LEN + 1];
    // F-ACPI-7 (w25-fix-acpi-firmware): the DMAR fixed header's own
    // reserved field -- the 10 bytes after host_address_width/flags --
    // is examined with the same strictness this parser already
    // applies to scope reserved bytes: nonzero refuses.
    if bytes[SDT_HEADER_LEN + 2..DMAR_HEADER_LEN]
        .iter()
        .any(|reserved_byte| *reserved_byte != 0)
    {
        crate::serial_println!("[IOMMU][VT-d] DMAR header reserved bytes nonzero; table refused");
        return Err(AcpiError::InvalidDmar);
    }
    crate::serial_println!(
        "[IOMMU][VT-d] haw={} flags={:#04x}",
        host_address_width as u16 + 1,
        flags
    );

    let mut table = DmarTable {
        host_address_width,
        flags,
        structures: Vec::new(),
        drhds: Vec::new(),
        rmrrs: Vec::new(),
    };

    let mut offset = DMAR_HEADER_LEN;
    while offset < bytes.len() {
        if bytes.len() - offset < REMAP_HEADER_LEN {
            return Err(AcpiError::InvalidDmar);
        }

        let kind = read_u16(bytes, offset).ok_or(AcpiError::InvalidDmar)?;
        let length = read_u16(bytes, offset + 2).ok_or(AcpiError::InvalidDmar)? as usize;
        if length < REMAP_HEADER_LEN
            || offset
                .checked_add(length)
                .ok_or(AcpiError::AddressOverflow)?
                > bytes.len()
        {
            return Err(AcpiError::InvalidDmar);
        }

        let structure = DmarStructure {
            kind,
            offset,
            length,
        };
        if table.structures.push(structure).is_err() {
            // F-ACPI-3: denial-carrying RMRR records may not
            // truncate; refuse the table (w25-fix-acpi-firmware).
            crate::serial_println!(
                "[IOMMU][VT-d] structure list full; DMAR refused (denial-record truncation)"
            );
            return Err(AcpiError::InvalidDmar);
        }

        let slice = &bytes[offset..offset + length];
        match kind {
            DMAR_STRUCT_DRHD => {
                let drhd = parse_drhd(slice)?;
                crate::serial_println!(
                    "[IOMMU][VT-d] DRHD segment={} base={:#x} include_all={} scopes={}",
                    drhd.segment,
                    drhd.register_base,
                    drhd.include_all,
                    drhd.scopes.len()
                );
                if table.drhds.push(drhd).is_err() {
                    crate::serial_println!("[IOMMU][VT-d] DRHD list full; DRHD truncated");
                }
            }
            DMAR_STRUCT_RMRR => {
                let rmrr = parse_rmrr(slice)?;
                crate::serial_println!(
                    "[IOMMU][VT-d] RMRR segment={} base={:#x} limit={:#x} scopes={}",
                    rmrr.segment,
                    rmrr.base,
                    rmrr.limit,
                    rmrr.scopes.len()
                );
                if table.rmrrs.push(rmrr).is_err() {
                    // F-ACPI-3: RMRRs are deny windows; dropping one
                    // un-fences its devices -- refusal, not warn.
                    crate::serial_println!(
                        "[IOMMU][VT-d] RMRR list full; DMAR refused (denial-record truncation)"
                    );
                    return Err(AcpiError::InvalidDmar);
                }
            }
            DMAR_STRUCT_ATSR | DMAR_STRUCT_RHSA => {
                crate::serial_println!(
                    "[IOMMU][VT-d] unsupported structure type={} length={}",
                    kind,
                    length
                );
                if kind == DMAR_STRUCT_RHSA && length >= 20 {
                    let base = read_u64(slice, 8).unwrap_or(0);
                    let proximity = read_u32(slice, 16).unwrap_or(0);
                    crate::serial_println!(
                        "[IOMMU][VT-d] RHSA base={:#x} proximity_domain={}",
                        base,
                        proximity
                    );
                }
            }
            _ => crate::serial_println!(
                "[IOMMU][VT-d] unsupported structure type={} length={}",
                kind,
                length
            ),
        }

        offset += length;
    }

    Ok(table)
}

fn parse_drhd(bytes: &[u8]) -> Result<Drhd, AcpiError> {
    if bytes.len() < 16 {
        return Err(AcpiError::InvalidDmar);
    }
    let flags = *bytes.get(4).ok_or(AcpiError::InvalidDmar)?;
    // Fail closed on reserved DRHD flag bits (spec: only bit 0 INCLUDE_ALL).
    if flags & 0xFE != 0 {
        return Err(AcpiError::InvalidDmar);
    }
    let segment = read_u16(bytes, 6).ok_or(AcpiError::InvalidDmar)?;
    let register_base = read_u64(bytes, 8).ok_or(AcpiError::InvalidDmar)?;
    let scopes = parse_device_scopes(bytes, 16)?;

    Ok(Drhd {
        flags,
        segment,
        register_base,
        include_all: flags & 1 != 0,
        scopes,
    })
}

fn parse_rmrr(bytes: &[u8]) -> Result<Rmrr, AcpiError> {
    if bytes.len() < 24 {
        return Err(AcpiError::InvalidDmar);
    }
    // F-IOMMU-1-14 (audit-iommu-1): read the RMRR reserved field the
    // same way the rest of this parser reads them — nonzero reserved
    // bytes are malformed input, not a flag to mask. Refusing is
    // stricter than the audit's `&0xFE` candidate and matches
    // `read_u16`'s own documented RMRR-reserved check (QEMU emits 0).
    if read_u16(bytes, 4).ok_or(AcpiError::InvalidDmar)? != 0 {
        return Err(AcpiError::InvalidDmar);
    }
    let segment = read_u16(bytes, 6).ok_or(AcpiError::InvalidDmar)?;
    let base = read_u64(bytes, 8).ok_or(AcpiError::InvalidDmar)?;
    let limit = read_u64(bytes, 16).ok_or(AcpiError::InvalidDmar)?;
    if base > limit {
        return Err(AcpiError::InvalidDmar);
    }
    let scopes = parse_device_scopes(bytes, 24)?;
    crate::serial_println!(
        "[IOMMU][VT-d] reserved DMA memory base={:#x} limit={:#x}",
        base,
        limit
    );

    Ok(Rmrr {
        segment,
        base,
        limit,
        scopes,
    })
}

fn parse_device_scopes(
    bytes: &[u8],
    start: usize,
) -> Result<Vec<DeviceScope, MAX_DEVICE_SCOPES>, AcpiError> {
    let mut scopes = Vec::new();
    let mut offset = start;
    while offset < bytes.len() {
        if bytes.len() - offset < 8 {
            return Err(AcpiError::InvalidDmar);
        }
        let scope_type = bytes[offset];
        let length = bytes[offset + 1] as usize;
        if length < 8
            || offset
                .checked_add(length)
                .ok_or(AcpiError::AddressOverflow)?
                > bytes.len()
        {
            return Err(AcpiError::InvalidDmar);
        }
        // F-PCI-1-5: bytes 2..4 are spec-reserved — nonzero refuses,
        // the same strictness `parse_rmrr`/`parse_drhd` enforce on
        // their reserved fields one structure up. A scope's PCI path
        // is {dev,fn} PAIRS: an odd `length` would truncate a dangling
        // byte — refuse it rather than silently misread the record.
        if bytes[offset + 2] != 0 || bytes[offset + 3] != 0 || length % 2 != 0 {
            return Err(AcpiError::InvalidDmar);
        }
        let enumeration_id = bytes[offset + 4];
        let bus = bytes[offset + 5];
        let device = bytes[offset + 6];
        let function = bytes[offset + 7];

        // Path pairs start at +6: each {dev,fn} hop sits on the bus the
        // previous hop's secondary-bus register names (`bus` for path[0]).
        let declared_path_len = (length - 6) / 2;
        let mut path = Vec::new();
        let mut path_truncated = false;
        // F-PCI-REV-1-1: the hop-domain gate lives inside the PCI
        // scope-type arm, matching both richer adapters — only
        // ENDPOINT/BRIDGE records declare a {dev,fn} PCI path to
        // interpret. Unknown/future scope types keep the record but
        // skip path interpretation ("do not interpret path"): their
        // encoding is open, so gating it could refuse a valid scope —
        // and the whole DMAR with it.
        if matches!(
            scope_type,
            DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE
        ) {
            for hop in 0..declared_path_len {
                let device = bytes[offset + 6 + 2 * hop];
                let function = bytes[offset + 6 + 2 * hop + 1];
                // F-PCI-1-5: every hop names a real PCI coordinate —
                // device <= 31, function <= 7, `PciBdf::new`'s domain.
                // Refusing out-of-range hops at the envelope unifies
                // the downstream postures on the strictest semantic:
                // neither the join's whole-install abort nor the
                // collectors' skip can fire on a parsed table.
                if device > 31 || function > 7 {
                    return Err(AcpiError::InvalidDmar);
                }
                let entry = DeviceScopePath { device, function };
                if path.push(entry).is_err() {
                    path_truncated = true;
                    break;
                }
            }
        }

        crate::serial_println!(
            "[IOMMU][VT-d] device scope type={} bus={:#04x} dev={:#04x} fn={} enum_id={} path_len={}",
            scope_type,
            bus,
            device,
            function,
            enumeration_id,
            declared_path_len
        );

        if scopes
            .push(DeviceScope {
                scope_type,
                enumeration_id,
                bus,
                device,
                function,
                path,
                path_truncated,
            })
            .is_err()
        {
            crate::serial_println!("[IOMMU][VT-d] device scope list full; scopes truncated");
            break;
        }
        offset += length;
    }
    Ok(scopes)
}
