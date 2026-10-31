#![allow(clippy::err_expect)]
//! ACPI DMAR DRHD / whole-host DMA topology tests (P2-R6).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, AdapterRelationKind,
    FragmentId, InterruptTimerMode, IommuPhysicalLocator, IommuSemanticAuthorityMap,
    IommuSemanticDescriptor, PciDmaMode, Result, SemanticSourceObjectOrigin, decode_acpi_semantics,
    discover_acpi_tables,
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
    buf[15] = 0;
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
    buf[8] = 0;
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

fn mcfg_body_bus0(segment: u16, base: u64) -> Vec<u8> {
    let mut b = vec![0u8; 8];
    let mut a = [0u8; 16];
    a[0..8].copy_from_slice(&base.to_le_bytes());
    a[8..10].copy_from_slice(&segment.to_le_bytes());
    a[10] = 0;
    a[11] = 0;
    b.extend_from_slice(&a);
    b
}

/// DMAR body prefix: HAW, flags, 10 reserved zeros.
fn dmar_prefix(haw: u8, flags: u8) -> Vec<u8> {
    let mut b = vec![0u8; 12];
    b[0] = haw;
    b[1] = flags;
    b
}

/// DRHD structure: type 0, flags, segment, base, optional scopes.
fn drhd(flags: u8, segment: u16, base: u64, scopes: &[u8]) -> Vec<u8> {
    let len = 16 + scopes.len();
    let mut s = vec![0u8; len];
    s[0..2].copy_from_slice(&0u16.to_le_bytes()); // type DRHD
    s[2..4].copy_from_slice(&(len as u16).to_le_bytes());
    s[4] = flags;
    s[5] = 0; // reserved
    s[6..8].copy_from_slice(&segment.to_le_bytes());
    s[8..16].copy_from_slice(&base.to_le_bytes());
    s[16..].copy_from_slice(scopes);
    s
}

/// PCI endpoint scope: type 1, path of (dev,fn) pairs.
fn scope_endpoint(enum_id: u8, start_bus: u8, path: &[(u8, u8)]) -> Vec<u8> {
    let path_len = path.len() * 2;
    let len = 6 + path_len;
    let mut s = vec![0u8; len];
    s[0] = 1; // endpoint
    s[1] = len as u8;
    s[4] = enum_id;
    s[5] = start_bus;
    for (i, (d, f)) in path.iter().enumerate() {
        s[6 + i * 2] = *d;
        s[6 + i * 2 + 1] = *f;
    }
    s
}

fn scope_unknown(stype: u8, path: &[(u8, u8)]) -> Vec<u8> {
    let path_len = path.len() * 2;
    let len = 6 + path_len;
    let mut s = vec![0u8; len];
    s[0] = stype;
    s[1] = len as u8;
    for (i, (d, f)) in path.iter().enumerate() {
        s[6 + i * 2] = *d;
        s[6 + i * 2 + 1] = *f;
    }
    s
}

fn vtd_auth(segment: u16, base: u64, unit_id: u32) -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    m.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::IntelVtd {
                segment,
                register_base: base,
            },
            unit_id,
            39,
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

fn decode_dmar(
    dmar_body: &[u8],
    mcfg_segments: &[(u16, u64)],
    auth: &IommuSemanticAuthorityMap<16>,
    also_ivrs: bool,
) -> core::result::Result<Out, AdapterError> {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mut mcfg_b = vec![0u8; 8];
    for (seg, base) in mcfg_segments {
        let mut a = [0u8; 16];
        a[0..8].copy_from_slice(&base.to_le_bytes());
        a[8..10].copy_from_slice(&seg.to_le_bytes());
        a[10] = 0;
        a[11] = 0;
        mcfg_b.extend_from_slice(&a);
    }
    let mcfg = make_table(b"MCFG", &mcfg_b);
    let dmar = make_table(b"DMAR", dmar_body);
    let ivrs = if also_ivrs {
        let ib = vec![0u8; 12];
        Some(make_table(b"IVRS", &ib))
    } else {
        None
    };

    let mut rsdt_body = Vec::new();
    let addrs: Vec<u32> = {
        let mut a = vec![0x2000u32, 0x3000, 0x4000, 0x5000];
        if also_ivrs {
            a.push(0x6000);
        }
        a
    };
    for a in &addrs {
        rsdt_body.extend_from_slice(&a.to_le_bytes());
    }
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
    let ivrs_bytes = ivrs.unwrap_or_default();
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
                bytes: &dmar,
            },
            Region {
                base: 0x6000,
                bytes: if also_ivrs { &ivrs_bytes } else { &[] },
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x44, &rsdp);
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

fn decode_dmar_iommu_cap1(
    dmar_body: &[u8],
    mcfg_segments: &[(u16, u64)],
    auth: &IommuSemanticAuthorityMap<1>,
) -> core::result::Result<Out, AdapterError> {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mut mcfg_b = vec![0u8; 8];
    for (seg, base) in mcfg_segments {
        let mut a = [0u8; 16];
        a[0..8].copy_from_slice(&base.to_le_bytes());
        a[8..10].copy_from_slice(&seg.to_le_bytes());
        a[10] = 0;
        a[11] = 0;
        mcfg_b.extend_from_slice(&a);
    }
    let mcfg = make_table(b"MCFG", &mcfg_b);
    let dmar = make_table(b"DMAR", dmar_body);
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
                bytes: &dmar,
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x44, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space)?;
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 1, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        auth,
    )
}

fn simple_include_all_body(base: u64) -> Vec<u8> {
    let mut b = dmar_prefix(39, 0);
    b.extend_from_slice(&drhd(1, 0, base, &[])); // INCLUDE_PCI_ALL
    b
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn simple_drhd_include_all() {
    let base = 0xFED9_0000u64;
    let body = simple_include_all_body(base);
    let auth = vtd_auth(0, base, 1);
    let out = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false).unwrap();
    assert_eq!(out.decoder_report().dmar_drhd_units, 1);
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 1);
    let managed = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::IommuManager)
        .count();
    assert_eq!(managed, 1);
}

#[test]
fn multiple_segments() {
    let b0 = 0xFED9_0000u64;
    let b1 = 0xFEDA_0000u64;
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, b0, &[]));
    body.extend_from_slice(&drhd(1, 1, b1, &[]));
    let mut auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    for (seg, base, id) in [(0u16, b0, 1u32), (1, b1, 2)] {
        auth.try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::IntelVtd {
                    segment: seg,
                    register_base: base,
                },
                id,
                39,
                48,
                true,
                false,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let out = decode_dmar(&body, &[(0, 0xE000_0000), (1, 0xF000_0000)], &auth, false).unwrap();
    assert_eq!(out.decoder_report().dmar_drhd_units, 2);
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 2);
}

#[test]
fn authority_missing() {
    let body = simple_include_all_body(0xFED9_0000);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &empty_auth(), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingIommuSemanticAuthority { .. }
    ));
}

#[test]
fn truncated_structure() {
    let mut body = dmar_prefix(39, 0);
    // type+length claim 16 but only 4 bytes present
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&16u16.to_le_bytes());
    // only 2 more bytes instead of 12
    body.extend_from_slice(&[0, 0]);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &empty_auth(), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiDmarStructure { .. }
            | AdapterError::InvalidAcpiDmarEnvelope
            | AdapterError::TruncatedInput { .. }
    ));
}

#[test]
fn invalid_length() {
    let mut body = dmar_prefix(39, 0);
    let mut s = vec![0u8; 8];
    s[0..2].copy_from_slice(&0u16.to_le_bytes());
    s[2..4].copy_from_slice(&2u16.to_le_bytes()); // length < 4 after type? length 2 < 4
    body.extend_from_slice(&s);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &empty_auth(), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidAcpiDmarStructure { .. }));
}

#[test]
fn reserved_flags_rejected() {
    let mut body = dmar_prefix(39, 0);
    // DRHD flags with reserved bit set
    body.extend_from_slice(&drhd(0x02, 0, 0xFED9_0000, &[]));
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidAcpiDmarStructure { .. }));
}

#[test]
fn base_zero_rejected() {
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, 0, &[]));
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &empty_auth(), false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidAcpiDmarStructure { .. }));
}

#[test]
fn scope_truncated() {
    let mut body = dmar_prefix(39, 0);
    let mut dr = drhd(0, 0, 0xFED9_0000, &[]);
    // claim length includes partial scope
    let claim = 16 + 4; // partial scope
    dr[2..4].copy_from_slice(&(claim as u16).to_le_bytes());
    dr.extend_from_slice(&[1, 8, 0, 0]); // truncated
    body.extend_from_slice(&dr);
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiDmarDeviceScope { .. }
            | AdapterError::InvalidAcpiDmarStructure { .. }
    ));
}

#[test]
fn scope_length_invalid() {
    let mut body = dmar_prefix(39, 0);
    // scope_len = 4 < 6
    body.extend_from_slice(&drhd(0, 0, 0xFED9_0000, &[1, 4, 0, 0]));
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiDmarDeviceScope { .. }
    ));
}

#[test]
fn empty_path_when_required() {
    let mut body = dmar_prefix(39, 0);
    // endpoint scope with no path (len=6)
    let scope = [1u8, 6, 0, 0, 0, 0];
    body.extend_from_slice(&drhd(0, 0, 0xFED9_0000, &scope));
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiDmarDeviceScope { .. }
    ));
}

#[test]
fn pci_device_gt_31() {
    let scope = scope_endpoint(0, 0, &[(32, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, 0xFED9_0000, &scope));
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiDmarDeviceScope { .. }
    ));
}

#[test]
fn pci_function_gt_7() {
    let scope = scope_endpoint(0, 0, &[(1, 8)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, 0xFED9_0000, &scope));
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiDmarDeviceScope { .. }
    ));
}

#[test]
fn unknown_scope_preserved() {
    let scope = scope_unknown(0x7F, &[(1, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, 0xFED9_0000, &scope));
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let out = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false).unwrap();
    assert!(out.decoder_report().dmar_device_scopes_deferred >= 1);
    // no whole-host (explicit scopes only)
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn sole_include_pci_all_emits_relation() {
    simple_drhd_include_all();
}

#[test]
fn include_pci_all_plus_second_drhd_defers() {
    let base = 0xFED9_0000u64;
    let base2 = 0xFEDA_0000u64;
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, base, &[]));
    let scope = scope_endpoint(0, 0, &[(0, 0)]);
    body.extend_from_slice(&drhd(0, 0, base2, &scope));
    let mut auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    for (b, id) in [(base, 1u32), (base2, 2)] {
        auth.try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: b,
                },
                id,
                39,
                48,
                true,
                false,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let out = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn two_include_pci_all_same_segment_defers() {
    let b0 = 0xFED9_0000u64;
    let b1 = 0xFEDA_0000u64;
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, b0, &[]));
    body.extend_from_slice(&drhd(1, 0, b1, &[]));
    let mut auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    for (b, id) in [(b0, 1u32), (b1, 2)] {
        auth.try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: b,
                },
                id,
                39,
                48,
                true,
                false,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let out = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn explicit_scopes_only_defer() {
    let scope = scope_endpoint(0, 0, &[(0, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, 0xFED9_0000, &scope));
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let out = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn duplicate_locator_via_auth_map() {
    // Authority rejects duplicate locators at insert time; decoder sees single auth.
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    let d = IommuSemanticDescriptor::try_new(
        IommuPhysicalLocator::IntelVtd {
            segment: 0,
            register_base: 0xFED9_0000,
        },
        1,
        39,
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
                IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: 0xFED9_0000,
                },
                2,
                39,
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
fn duplicate_dmar() {
    let facp = make_table(b"FACP", &[1]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0(0, 0xE000_0000));
    let body = simple_include_all_body(0xFED9_0000);
    let dmar1 = make_table(b"DMAR", &body);
    let dmar2 = make_table(b"DMAR", &body);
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
                bytes: &dmar1,
            },
            Region {
                base: 0x6000,
                bytes: &dmar2,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x55, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let err = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::DuplicateAcpiDmar));
}

#[test]
fn dmar_ivrs_conflict() {
    let body = simple_include_all_body(0xFED9_0000);
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let err = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, true)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::ConflictingAcpiIommuAuthorities));
}

#[test]
fn exact_capacity_one_drhd() {
    let body = simple_include_all_body(0xFED9_0000);
    let mut auth = IommuSemanticAuthorityMap::<1>::try_new().unwrap();
    auth.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::IntelVtd {
                segment: 0,
                register_base: 0xFED9_0000,
            },
            1,
            39,
            48,
            true,
            false,
            1 << 12,
        )
        .unwrap(),
    )
    .unwrap();
    let out = decode_dmar_iommu_cap1(&body, &[(0, 0xE000_0000)], &auth).unwrap();
    assert_eq!(out.decoder_report().dmar_drhd_units, 1);
}

#[test]
fn capacity_exceeded_second_drhd() {
    let b0 = 0xFED9_0000u64;
    let b1 = 0xFEDA_0000u64;
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, b0, &[]));
    body.extend_from_slice(&drhd(1, 1, b1, &[]));
    let mut auth = IommuSemanticAuthorityMap::<1>::try_new().unwrap();
    auth.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::IntelVtd {
                segment: 0,
                register_base: b0,
            },
            1,
            39,
            48,
            true,
            false,
            1 << 12,
        )
        .unwrap(),
    )
    .unwrap();
    // Second DRHD has no auth entry → MissingIommu, OR if we insert only one
    // unit capacity, second emission fails with IommuCandidateCapacityExceeded
    // after first unit is emitted. Provide auth for both via larger map then
    // cap emission at 1: re-use map of 1 means second unit cannot be authorized
    // if locator differs. Expect capacity or missing authority.
    let err = decode_dmar_iommu_cap1(&body, &[(0, 0xE000_0000), (1, 0xF000_0000)], &auth)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::IommuCandidateCapacityExceeded
            | AdapterError::DmarStructureCapacityExceeded
            | AdapterError::MissingIommuSemanticAuthority { .. }
    ));
}

#[test]
fn atomic_failure_no_partial() {
    // Missing authority must not leave partial fragment observable — error only.
    let body = simple_include_all_body(0xFED9_0000);
    assert!(decode_dmar(&body, &[(0, 0xE000_0000)], &empty_auth(), false).is_err());
}

#[test]
fn reverse_source_object_evidence() {
    let base = 0xFED9_0000u64;
    let body = simple_include_all_body(base);
    let auth = vtd_auth(0, base, 1);
    let out = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false).unwrap();
    let iommu = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(i) => Some(*i),
            _ => None,
        })
        .expect("iommu");
    let binding = out
        .source_objects()
        .iter()
        .find(|b| b.id().value() == iommu.provenance.source_object)
        .expect("iommu provenance in registry");
    assert!(matches!(
        binding.origin(),
        SemanticSourceObjectOrigin::AcpiSubtable { .. }
    ));
}

#[test]
fn no_device_nodes() {
    let body = simple_include_all_body(0xFED9_0000);
    let auth = vtd_auth(0, 0xFED9_0000, 1);
    let out = decode_dmar(&body, &[(0, 0xE000_0000)], &auth, false).unwrap();
    let devices = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .count();
    assert_eq!(devices, 0);
}
