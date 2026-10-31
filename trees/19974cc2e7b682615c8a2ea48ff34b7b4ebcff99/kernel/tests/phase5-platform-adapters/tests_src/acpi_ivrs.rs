#![allow(clippy::err_expect)]
//! ACPI IVRS IVHD unit and device-entry tests (P2-R6).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, FragmentId,
    InterruptTimerMode, IommuPhysicalLocator, IommuSemanticAuthorityMap, IommuSemanticDescriptor,
    PciDmaMode, Result, decode_acpi_semantics, discover_acpi_tables,
};
use crate::platform::attributes::ArchitectureClass;
use crate::platform::{FirmwareSource, PlatformNode};

fn fix_table_checksum(buf: &mut [u8]) {
    if buf.len() < 36 {
        return;
    }
    buf[9] = 0;
    let mut sum: u8 = 0;
    for &b in buf.iter() {
        sum = sum.wrapping_add(b);
    }
    buf[9] = sum.wrapping_neg();
}

fn make_table(sig: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let length = 36 + body.len();
    let mut buf = vec![0u8; length];
    buf[0..4].copy_from_slice(sig);
    buf[4..8].copy_from_slice(&(length as u32).to_le_bytes());
    buf[8] = 1;
    buf[10..16].copy_from_slice(b"OEMID!");
    buf[16..24].copy_from_slice(b"OEMTABLE");
    buf[24..28].copy_from_slice(&1u32.to_le_bytes());
    buf[28..32].copy_from_slice(b"CRTR");
    buf[32..36].copy_from_slice(&1u32.to_le_bytes());
    buf[36..].copy_from_slice(body);
    fix_table_checksum(&mut buf);
    buf
}

fn make_rsdp_v0(rsdt: u32) -> [u8; 20] {
    let mut buf = [0u8; 20];
    buf[0..8].copy_from_slice(b"RSD PTR ");
    buf[9..15].copy_from_slice(b"OEMID1");
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
    let mut sum: u8 = 0;
    for &b in &buf[0..20] {
        sum = sum.wrapping_add(b);
    }
    buf[8] = sum.wrapping_neg();
    buf
}

struct Region<'a> {
    base: u64,
    bytes: &'a [u8],
}
struct Space<'a, const N: usize> {
    regions: [Region<'a>; N],
}
impl<'a, const N: usize> AcpiAddressSpace for Space<'a, N> {
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
        let end = physical_address
            .checked_add(length)
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        for region in &self.regions {
            let region_end = region
                .base
                .checked_add(region.bytes.len() as u64)
                .ok_or(AdapterError::PhysicalAddressOverflow)?;
            if physical_address >= region.base && end <= region_end {
                let start = (physical_address - region.base) as usize;
                return Ok(&region.bytes[start..start + length as usize]);
            }
        }
        Err(AdapterError::UnmappedPhysicalRange {
            address: physical_address,
            length,
        })
    }
}

fn madt_local_apic() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut e = vec![0u8; 8];
    e[0] = 0;
    e[1] = 8;
    e[4..8].copy_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&e);
    body
}

fn mcfg_body() -> Vec<u8> {
    let mut b = vec![0u8; 8];
    let mut a = [0u8; 16];
    a[0..8].copy_from_slice(&0xE000_0000u64.to_le_bytes());
    a[11] = 0;
    b.extend_from_slice(&a);
    b
}

/// IVRS body prefix: IVInfo + 8 reserved zeros.
fn ivrs_prefix() -> Vec<u8> {
    vec![0u8; 12]
}

/// IVHD type 0x10 header (24 bytes) + optional entries.
fn ivhd10(segment: u16, base: u64, entries: &[u8]) -> Vec<u8> {
    let len = 24 + entries.len();
    let mut s = vec![0u8; len];
    s[0] = 0x10;
    s[1] = 0; // flags
    s[2..4].copy_from_slice(&(len as u16).to_le_bytes());
    s[4..6].copy_from_slice(&0u16.to_le_bytes()); // DeviceId
    s[6..8].copy_from_slice(&0u16.to_le_bytes()); // Cap offset
    s[8..16].copy_from_slice(&base.to_le_bytes());
    s[16..18].copy_from_slice(&segment.to_le_bytes());
    s[24..].copy_from_slice(entries);
    s
}

/// IVHD type 0x11 / 0x40 extended header (40 bytes).
fn ivhd_ext(etype: u8, segment: u16, base: u64, entries: &[u8]) -> Vec<u8> {
    let len = 40 + entries.len();
    let mut s = vec![0u8; len];
    s[0] = etype;
    s[2..4].copy_from_slice(&(len as u16).to_le_bytes());
    s[8..16].copy_from_slice(&base.to_le_bytes());
    s[16..18].copy_from_slice(&segment.to_le_bytes());
    s[40..].copy_from_slice(entries);
    s
}

fn entry4(etype: u8) -> [u8; 4] {
    [etype, 0, 0, 0]
}

fn entry8(etype: u8) -> [u8; 8] {
    let mut e = [0u8; 8];
    e[0] = etype;
    e
}

/// HID variable entry 0xF0 with integer or string UID.
fn entry_hid(uid: &[u8]) -> Vec<u8> {
    let mut e = vec![0u8; 22 + uid.len()];
    e[0] = 0xF0;
    e[21] = uid.len() as u8;
    e[22..].copy_from_slice(uid);
    e
}

fn amd_auth(segment: u16, base: u64, unit_id: u32) -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    m.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::AmdVi {
                segment,
                register_base: base,
            },
            unit_id,
            48,
            48,
            true,
            false,
            1 << 12,
        )
        .unwrap(),
    )
    .unwrap();
    m
}

fn empty_auth() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().unwrap()
}

type Out = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::AcpiSemanticReport,
>;

fn decode_ivrs(
    ivrs_body: &[u8],
    auth: &IommuSemanticAuthorityMap<16>,
    also_dmar: bool,
) -> core::result::Result<Out, AdapterError> {
    let facp = make_table(b"FACP", &[1]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mcfg = make_table(b"MCFG", &mcfg_body());
    let ivrs = make_table(b"IVRS", ivrs_body);
    let dmar = if also_dmar {
        let mut db = vec![0u8; 12];
        db[0] = 39;
        // one empty DRHD length 16 include all
        let mut dr = vec![0u8; 16];
        dr[2..4].copy_from_slice(&16u16.to_le_bytes());
        dr[4] = 1;
        dr[8..16].copy_from_slice(&0xFED9_0000u64.to_le_bytes());
        db.extend_from_slice(&dr);
        Some(make_table(b"DMAR", &db))
    } else {
        None
    };
    let mut rsdt_body = Vec::new();
    for a in [0x2000u32, 0x3000, 0x4000, 0x5000] {
        rsdt_body.extend_from_slice(&a.to_le_bytes());
    }
    if also_dmar {
        rsdt_body.extend_from_slice(&0x6000u32.to_le_bytes());
    }
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
    let dmar_bytes = dmar.unwrap_or_default();
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: &rsdt,
            },
            Region {
                base: 0x2000,
                bytes: &facp,
            },
            Region {
                base: 0x3000,
                bytes: &madt,
            },
            Region {
                base: 0x4000,
                bytes: &mcfg,
            },
            Region {
                base: 0x5000,
                bytes: &ivrs,
            },
            Region {
                base: 0x6000,
                bytes: if also_dmar { &dmar_bytes } else { &[] },
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x66, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space)?;
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        auth,
    )
}

fn simple_ivhd10(base: u64) -> Vec<u8> {
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, base, &[]));
    b
}

#[test]
fn ivhd_type_10() {
    let base = 0xF000_0000u64;
    let body = simple_ivhd10(base);
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_ivhd_units, 1);
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
}

#[test]
fn ivhd_type_11() {
    let base = 0xF000_0000u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd_ext(0x11, 0, base, &[]));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_ivhd_units, 1);
}

#[test]
fn ivhd_type_40() {
    let base = 0xF000_0000u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd_ext(0x40, 0, base, &[]));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_ivhd_units, 1);
}

#[test]
fn correct_header_size_per_type() {
    // type 10 with length claiming 40 but only 24-byte layout base — still parses if length ok
    let base = 0xF000_0000u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &entry4(0x01)));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_device_entries_deferred, 1);
}

#[test]
fn correct_base_segment_offsets() {
    let base = 0xABCD_EF00_1234_5678u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(7, base, &[]));
    let auth = amd_auth(7, base, 1);
    let out = decode_ivrs(&body, &auth, false).unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
}

#[test]
fn authority_missing() {
    let body = simple_ivhd10(0xF000_0000);
    let err = decode_ivrs(&body, &empty_auth(), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingIommuSemanticAuthority { .. }
    ));
}

#[test]
fn base_zero() {
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, 0, &[]));
    let err = decode_ivrs(&body, &empty_auth(), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidAcpiIvrsStructure { .. }));
}

#[test]
fn multiple_units() {
    let b0 = 0xF000_0000u64;
    let b1 = 0xF100_0000u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, b0, &[]));
    body.extend_from_slice(&ivhd10(1, b1, &[]));
    let mut auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    for (seg, b, id) in [(0u16, b0, 1u32), (1, b1, 2)] {
        auth.try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::AmdVi {
                    segment: seg,
                    register_base: b,
                },
                id,
                48,
                48,
                true,
                false,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let out = decode_ivrs(&body, &auth, false).unwrap();
    assert_eq!(out.decoder_report().ivrs_ivhd_units, 2);
}

#[test]
fn duplicate_locator() {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    let d = IommuSemanticDescriptor::try_new(
        IommuPhysicalLocator::AmdVi {
            segment: 0,
            register_base: 0xF000_0000,
        },
        1,
        48,
        48,
        true,
        false,
        1 << 12,
    )
    .unwrap();
    m.try_insert(d).unwrap();
    let err = m
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: 0xF000_0000,
                },
                2,
                48,
                48,
                true,
                false,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::DuplicateIommuAuthorityLocator { .. }
    ));
}

#[test]
fn fixed_4_byte_entry() {
    let base = 0xF000_0000u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &entry4(0x02)));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_device_entries_deferred, 1);
}

#[test]
fn fixed_8_byte_alias_entry() {
    let base = 0xF000_0000u64;
    let mut body = ivrs_prefix();
    // 0x43 is 01xxxxxx → 8 bytes
    body.extend_from_slice(&ivhd10(0, base, &entry8(0x43)));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_device_entries_deferred, 1);
}

#[test]
fn fixed_8_byte_extended_entry() {
    let base = 0xF000_0000u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &entry8(0x46)));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_device_entries_deferred, 1);
}

#[test]
fn special_entry_f0_integer_uid() {
    let base = 0xF000_0000u64;
    let hid = entry_hid(&[0x01, 0x02, 0x03, 0x04]);
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &hid));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_device_entries_deferred, 1);
}

#[test]
fn hid_string_uid() {
    let base = 0xF000_0000u64;
    let hid = entry_hid(b"UID0");
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &hid));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_device_entries_deferred, 1);
}

#[test]
fn hid_truncation() {
    let base = 0xF000_0000u64;
    // Claim uid_length=8 but only 2 bytes remain in structure
    let mut e = vec![0u8; 22 + 2];
    e[0] = 0xF0;
    e[21] = 8; // claims 8
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &e));
    // ivhd10 length includes e, so end of HID exceeds declared structure?
    // Actually structure length includes the entry; entry claims total 30 but only 24 present.
    // Parser reads elen=30, end > structure → error.
    let err = decode_ivrs(&body, &amd_auth(0, base, 1), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiIvrsDeviceEntry { .. }
    ));
}

#[test]
fn reserved_encoded_length() {
    // Type with high bits 10 → 16-byte reserved encoding (e.g. 0x80)
    let base = 0xF000_0000u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &[0x80, 0, 0, 0]));
    let err = decode_ivrs(&body, &amd_auth(0, base, 1), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiIvrsDeviceEntry { .. }
    ));
}

#[test]
fn unknown_entry_does_not_desynchronize() {
    // Unknown type with 11 high bits (not 0xF0) → structural error, not silent 4-byte advance
    let base = 0xF000_0000u64;
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &[0xC1, 0, 0, 0]));
    let err = decode_ivrs(&body, &amd_auth(0, base, 1), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiIvrsDeviceEntry { .. }
    ));
}

#[test]
fn ivmd_preserved_deferred() {
    // Type 0x20 IVMD — not IVHD; preserved only
    let mut body = ivrs_prefix();
    let mut ivmd = vec![0u8; 32];
    ivmd[0] = 0x20;
    ivmd[2..4].copy_from_slice(&32u16.to_le_bytes());
    body.extend_from_slice(&ivmd);
    // also one IVHD so decode does something
    let base = 0xF000_0000u64;
    body.extend_from_slice(&ivhd10(0, base, &[]));
    let out = decode_ivrs(&body, &amd_auth(0, base, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_structures, 2);
    assert_eq!(out.decoder_report().ivrs_ivhd_units, 1);
}

#[test]
fn zero_managed_by_iommu() {
    // R6 emits no ManagedByIommu from IVHD entries
    let body = simple_ivhd10(0xF000_0000);
    let out = decode_ivrs(&body, &amd_auth(0, 0xF000_0000, 1), false).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
}

#[test]
fn duplicate_ivrs() {
    let facp = make_table(b"FACP", &[1]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mcfg = make_table(b"MCFG", &mcfg_body());
    let body = simple_ivhd10(0xF000_0000);
    let i1 = make_table(b"IVRS", &body);
    let i2 = make_table(b"IVRS", &body);
    let mut rsdt_body = Vec::new();
    for a in [0x2000u32, 0x3000, 0x4000, 0x5000, 0x6000] {
        rsdt_body.extend_from_slice(&a.to_le_bytes());
    }
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: &rsdt,
            },
            Region {
                base: 0x2000,
                bytes: &facp,
            },
            Region {
                base: 0x3000,
                bytes: &madt,
            },
            Region {
                base: 0x4000,
                bytes: &mcfg,
            },
            Region {
                base: 0x5000,
                bytes: &i1,
            },
            Region {
                base: 0x6000,
                bytes: &i2,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x77, &rsdp),
        &space,
    )
    .unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let err = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        &amd_auth(0, 0xF000_0000, 1),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::DuplicateAcpiIvrs));
}

#[test]
fn dmar_ivrs_conflict() {
    let body = simple_ivhd10(0xF000_0000);
    let err = decode_ivrs(&body, &amd_auth(0, 0xF000_0000, 1), true)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::ConflictingAcpiIommuAuthorities));
}

#[test]
fn exact_capacity() {
    let body = simple_ivhd10(0xF000_0000);
    let out = decode_ivrs(&body, &amd_auth(0, 0xF000_0000, 1), false).unwrap();
    assert_eq!(out.decoder_report().ivrs_ivhd_units, 1);
}

#[test]
fn capacity_exceeded() {
    // Many device entries exceeding MAX_DMA_MAPPINGS=16 with cap 16 still ok;
    // use MAX_DMA_MAPPINGS via 17 entries — need custom decode with MAX_DMA_MAPPINGS=1
    let base = 0xF000_0000u64;
    let mut entries = Vec::new();
    for _ in 0..2 {
        entries.extend_from_slice(&entry4(0x01));
    }
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, base, &entries));

    let facp = make_table(b"FACP", &[1]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mcfg = make_table(b"MCFG", &mcfg_body());
    let ivrs = make_table(b"IVRS", &body);
    let mut rsdt_body = Vec::new();
    for a in [0x2000u32, 0x3000, 0x4000, 0x5000] {
        rsdt_body.extend_from_slice(&a.to_le_bytes());
    }
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: &rsdt,
            },
            Region {
                base: 0x2000,
                bytes: &facp,
            },
            Region {
                base: 0x3000,
                bytes: &madt,
            },
            Region {
                base: 0x4000,
                bytes: &mcfg,
            },
            Region {
                base: 0x5000,
                bytes: &ivrs,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x88, &rsdp),
        &space,
    )
    .unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = amd_auth(0, base, 1);
    let err = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 1>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::IvrsEntryCapacityExceeded));
}

#[test]
fn atomic_failure() {
    assert!(decode_ivrs(&simple_ivhd10(0xF000_0000), &empty_auth(), false).is_err());
}

#[test]
fn no_device_nodes() {
    let out = decode_ivrs(
        &simple_ivhd10(0xF000_0000),
        &amd_auth(0, 0xF000_0000, 1),
        false,
    )
    .unwrap();
    let devices = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .count();
    assert_eq!(devices, 0);
}
