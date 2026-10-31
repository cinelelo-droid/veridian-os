#![allow(clippy::err_expect)]
//! ACPI IORT SMMUv3 / whole-host DMA topology tests (P2-R6).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, FragmentId,
    InterruptTimerMode, IommuPhysicalLocator, IommuSemanticAuthorityMap, IommuSemanticDescriptor,
    PciDmaMode, Result, decode_acpi_semantics, discover_acpi_tables,
};
use crate::platform::attributes::ArchitectureClass;
use crate::platform::{FirmwareSource, PlatformNode, RelationKind};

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

fn madt_gicc() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut e = vec![0u8; 76];
    e[0] = 0x0B;
    e[1] = 76;
    e[8..12].copy_from_slice(&0u32.to_le_bytes());
    e[12..16].copy_from_slice(&1u32.to_le_bytes());
    e[68..76].copy_from_slice(&0u64.to_le_bytes());
    body.extend_from_slice(&e);
    body
}

fn mcfg_body_bus0() -> Vec<u8> {
    let mut b = vec![0u8; 8];
    let mut a = [0u8; 16];
    a[0..8].copy_from_slice(&0xE000_0000u64.to_le_bytes());
    a[10] = 0;
    a[11] = 0; // bus 0 only → 256 RIDs
    b.extend_from_slice(&a);
    b
}

/// Build minimal IORT: SMMUv3 + PCI RC with one mapping covering RIDs 0..0x100
/// (full) or a gap (partial).
///
/// Normative generic header is 16 bytes:
/// Type@0, Length@1, Revision@3, Identifier@4, MappingCount@8, MappingOffset@12.
/// SMMUv3 Base Address is at offset 16. PCI RC segment remains at offset 28.
/// ACPI `id_count` is one less than the number of IDs (`0xFF` → 256 RIDs).
fn iort_smmu_and_rc(smmu_base: u64, full: bool) -> Vec<u8> {
    // Body: NodeCount=2, NodeOffset=48 (36 header + 12 body prefix = 48 absolute)
    let mut body = Vec::new();
    body.extend_from_slice(&2u32.to_le_bytes()); // node count
    body.extend_from_slice(&48u32.to_le_bytes()); // node offset absolute
    body.extend_from_slice(&0u32.to_le_bytes()); // reserved

    // Node 0: SMMUv3 at absolute offset 48
    let mut smmu = vec![0u8; 68];
    smmu[0] = 4; // SMMUv3
    smmu[1..3].copy_from_slice(&68u16.to_le_bytes());
    smmu[3] = 0; // revision
    smmu[4..8].copy_from_slice(&1u32.to_le_bytes()); // identifier
    smmu[8..12].copy_from_slice(&0u32.to_le_bytes()); // mapping count
    smmu[12..16].copy_from_slice(&0u32.to_le_bytes()); // mapping offset
    smmu[16..24].copy_from_slice(&smmu_base.to_le_bytes()); // base @16
    // Distinct sentinels so wrong offsets cannot accidentally pass.
    smmu[24..28].copy_from_slice(&0xA5A5_A5A5u32.to_le_bytes()); // flags
    smmu[28..32].copy_from_slice(&0x5A5A_5A5Au32.to_le_bytes()); // reserved
    body.extend_from_slice(&smmu);

    // Node 1: PCI RC at absolute 48+68=116
    // Memory Access Props @16 (8), ATS @24 (4), Segment @28 (4), mapping @36
    let mut rc = vec![0u8; 56];
    rc[0] = 2; // PCI RC
    rc[1..3].copy_from_slice(&56u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes()); // identifier
    rc[8..12].copy_from_slice(&1u32.to_le_bytes()); // mapping count
    rc[12..16].copy_from_slice(&36u32.to_le_bytes()); // mapping offset within node
    rc[16..24].copy_from_slice(&0x1111_2222_3333_4444u64.to_le_bytes()); // mem props sentinel
    rc[24..28].copy_from_slice(&0x5555_6666u32.to_le_bytes()); // ATS sentinel
    rc[28..32].copy_from_slice(&0u32.to_le_bytes()); // segment 0
    // mapping at 36: input_base, id_count, output_base, output_ref, flags
    let input_base = 0u32;
    // id_count is N-1: full bus0 = 256 IDs → 0xFF; partial 128 IDs → 0x7F
    let id_count = if full { 0xFFu32 } else { 0x7Fu32 };
    let output_base = 0u32;
    let output_ref = 48u32; // SMMUv3 node absolute offset
    let flags = 0u32;
    rc[36..40].copy_from_slice(&input_base.to_le_bytes());
    rc[40..44].copy_from_slice(&id_count.to_le_bytes());
    rc[44..48].copy_from_slice(&output_base.to_le_bytes());
    rc[48..52].copy_from_slice(&output_ref.to_le_bytes());
    rc[52..56].copy_from_slice(&flags.to_le_bytes());
    body.extend_from_slice(&rc);

    body
}

fn authority_for(base: u64) -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    m.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::ArmSmmuV3 {
                register_base: base,
            },
            1,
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

fn decode_iort(
    iort_body: &[u8],
    with_auth: bool,
    full_map: bool,
) -> core::result::Result<
    crate::platform::adapters::SemanticAdapterOutput<
        256,
        512,
        256,
        crate::platform::adapters::AcpiSemanticReport,
    >,
    AdapterError,
> {
    let _ = full_map;
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0());
    let iort = make_table(b"IORT", iort_body);
    let mut rsdt_body = Vec::new();
    for addr in [0x2000u32, 0x3000, 0x4000, 0x5000] {
        rsdt_body.extend_from_slice(&addr.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    // Space only supports N=4 in our struct - need 5 regions. Expand.
    // Rebuild with const 5 - already 5. Good.
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space)?;
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = if with_auth {
        authority_for(0x9000_0000)
    } else {
        IommuSemanticAuthorityMap::<16>::try_new().unwrap()
    };
    decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
}

// Fix Space to 5 regions - already is.

#[test]
fn smmuv3_unit_emission() {
    let body = iort_smmu_and_rc(0x9000_0000, true);
    let out = decode_iort(&body, true, true).unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
    assert_eq!(out.decoder_report().pci_hosts_emitted, 1);
    let iommus = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Iommu(_)))
        .count();
    assert_eq!(iommus, 1);
}

#[test]
fn authority_missing() {
    let body = iort_smmu_and_rc(0x9000_0000, true);
    let err = decode_iort(&body, false, true).map(|_| ()).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingIommuSemanticAuthority { .. }
    ));
}

#[test]
fn full_rid_coverage_emits_managed_by_iommu() {
    let body = iort_smmu_and_rc(0x9000_0000, true);
    let out = decode_iort(&body, true, true).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 1);
    use crate::platform::adapters::AdapterRelationKind;
    let managed = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::IommuManager)
        .count();
    assert_eq!(managed, 1);
    let _ = RelationKind::ManagedByIommu;
}

#[test]
fn gap_defers_relation() {
    let body = iort_smmu_and_rc(0x9000_0000, false);
    let out = decode_iort(&body, true, false).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn no_device_nodes_from_iort() {
    let body = iort_smmu_and_rc(0x9000_0000, true);
    let out = decode_iort(&body, true, true).unwrap();
    let devices = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .count();
    assert_eq!(devices, 0);
}

// --- IORT id_count semantics (N-1) regressions ---

use crate::platform::adapters::{AcpiIortIdMapping, iort_input_range};

#[test]
fn iort_id_count_zero_maps_one_id() {
    let m = AcpiIortIdMapping {
        input_base: 10,
        id_count: 0,
        output_base: 0,
        output_reference: 0,
        flags: 0,
        byte_offset: 0,
    };
    assert_eq!(iort_input_range(m).unwrap(), (10, 11));
}

#[test]
fn iort_id_count_one_maps_two_ids() {
    let m = AcpiIortIdMapping {
        input_base: 0,
        id_count: 1,
        output_base: 0,
        output_reference: 0,
        flags: 0,
        byte_offset: 0,
    };
    assert_eq!(iort_input_range(m).unwrap(), (0, 2));
}

#[test]
fn iort_last_id_is_included() {
    let m = AcpiIortIdMapping {
        input_base: 0x100,
        id_count: 0xFF,
        output_base: 0,
        output_reference: 0,
        flags: 0,
        byte_offset: 0,
    };
    let (start, end) = iort_input_range(m).unwrap();
    assert_eq!(start, 0x100);
    assert_eq!(end, 0x200); // IDs 0x100..=0x1FF inclusive
    assert!(0x1FF >= start && 0x1FF < end);
    assert!(!(0x200 >= start && 0x200 < end));
}

#[test]
fn iort_id_count_overflow_is_rejected() {
    let m = AcpiIortIdMapping {
        input_base: u32::MAX,
        id_count: 0,
        output_base: 0,
        output_reference: 0,
        flags: 0,
        byte_offset: 42,
    };
    assert!(matches!(
        iort_input_range(m),
        Err(AdapterError::InvalidAcpiIortIdMapping { byte_offset: 42 })
    ));
    let m2 = AcpiIortIdMapping {
        input_base: 1,
        id_count: u32::MAX,
        output_base: 0,
        output_reference: 0,
        flags: 0,
        byte_offset: 7,
    };
    assert!(matches!(
        iort_input_range(m2),
        Err(AdapterError::InvalidAcpiIortIdMapping { byte_offset: 7 })
    ));
}

#[test]
fn adjacent_iort_ranges_do_not_create_a_gap() {
    let a = AcpiIortIdMapping {
        input_base: 0,
        id_count: 0x7F, // 128 IDs → [0, 0x80)
        output_base: 0,
        output_reference: 0,
        flags: 0,
        byte_offset: 0,
    };
    let b = AcpiIortIdMapping {
        input_base: 0x80,
        id_count: 0x7F, // 128 IDs → [0x80, 0x100)
        output_base: 0x80,
        output_reference: 0,
        flags: 0,
        byte_offset: 20,
    };
    let (a0, a1) = iort_input_range(a).unwrap();
    let (b0, b1) = iort_input_range(b).unwrap();
    assert_eq!(a1, b0);
    assert_eq!(a0, 0);
    assert_eq!(b1, 0x100);
}

#[test]
fn overlapping_iort_ranges_are_rejected() {
    // Two overlapping mappings on the same RC must fail whole-host proof.
    let mut body = Vec::new();
    body.extend_from_slice(&2u32.to_le_bytes());
    body.extend_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());

    let mut smmu = vec![0u8; 68];
    smmu[0] = 4;
    smmu[1..3].copy_from_slice(&68u16.to_le_bytes());
    smmu[4..8].copy_from_slice(&1u32.to_le_bytes());
    smmu[16..24].copy_from_slice(&0x9000_0000u64.to_le_bytes());
    body.extend_from_slice(&smmu);

    // RC with two overlapping mappings (length 76 = 36 + 2*20)
    let mut rc = vec![0u8; 76];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&76u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&2u32.to_le_bytes()); // two mappings
    rc[12..16].copy_from_slice(&36u32.to_le_bytes());
    rc[28..32].copy_from_slice(&0u32.to_le_bytes()); // segment 0
    // mapping 0: [0, 0x100)
    rc[36..40].copy_from_slice(&0u32.to_le_bytes());
    rc[40..44].copy_from_slice(&0xFFu32.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes());
    rc[48..52].copy_from_slice(&48u32.to_le_bytes());
    rc[52..56].copy_from_slice(&0u32.to_le_bytes());
    // mapping 1: overlaps [0x80, 0x180)
    rc[56..60].copy_from_slice(&0x80u32.to_le_bytes());
    rc[60..64].copy_from_slice(&0xFFu32.to_le_bytes());
    rc[64..68].copy_from_slice(&0u32.to_le_bytes());
    rc[68..72].copy_from_slice(&48u32.to_le_bytes());
    rc[72..76].copy_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&rc);

    let err = decode_iort(&body, true, true).map(|_| ()).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::AmbiguousAcpiIortRidMapping { .. }
    ));
}
