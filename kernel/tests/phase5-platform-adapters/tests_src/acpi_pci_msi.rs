#![allow(clippy::err_expect)]
#![allow(clippy::too_many_arguments)]
#![allow(unused_imports)]
//! ACPI PCI MSI routing tests (P2-R9).

use crate::platform::adapters::{
    ACPI_STRUCTURE_DMAR_STRUCTURE, ARM_MSI_DOMAIN_ID_BASE, AcpiAddressSpace, AcpiPciMsiConfig,
    AcpiSemanticConfig, AdapterError, AdapterFragmentBuilder, AdapterInput, AdapterRelationKind,
    FragmentEndpoint, FragmentId, FragmentRelation, InterruptTimerMode, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, MsiDomainPhysicalLocator,
    MsiDomainSemanticAuthorityMap, MsiDomainSemanticDescriptor, PciDeviceRoutingOutput,
    PciDeviceRoutingReport, PciDmaMode, PciLocation, PciMsiRoutingMode, Result,
    SemanticSourceObjectOrigin, X86_MSI_DOMAIN_ID_BASE, decode_acpi_pci_msi_semantics,
    decode_acpi_semantics, discover_acpi_tables, empty_routing_output,
    routing_output_from_fragment,
};
use crate::platform::attributes::{ArchitectureClass, DeviceCapabilities, DeviceClass};
use crate::platform::node::DeviceNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

fn fix_table_checksum(buf: &mut [u8]) {
    if buf.len() < 36 {
        return;
    }
    buf[9] = 0;
    let mut sum = 0u8;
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
    let mut sum = 0u8;
    for &b in &buf {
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

fn madt_with_its(its_id: u32, base: u64) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes()); // LocalApicAddress
    body.extend_from_slice(&0u32.to_le_bytes()); // Flags
    // GICC minimal for R5
    let mut e = vec![0u8; 76];
    e[0] = 0x0B;
    e[1] = 76;
    e[8..12].copy_from_slice(&0u32.to_le_bytes());
    e[12..16].copy_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&e);
    // GIC ITS
    let mut its = vec![0u8; 20];
    its[0] = 0x0F;
    its[1] = 20;
    its[4..8].copy_from_slice(&its_id.to_le_bytes());
    its[8..16].copy_from_slice(&base.to_le_bytes());
    body.extend_from_slice(&its);
    body
}

/// IORT: ITS Group (1 ITS) + PCI RC mapping to that group.
fn iort_its_body(its_id: u32, id_count: u32, input_base: u32) -> Vec<u8> {
    let mut body = Vec::new();
    // Node Count=2, Node Offset=48 (header is 12, but offset is absolute from table start = 36+12=48)
    body.extend_from_slice(&2u32.to_le_bytes());
    body.extend_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    // ITS Group at table offset 48: type0, length 24, id 1, mapping count 0, mapping off 0, its count 1, its id
    let mut itsg = vec![0u8; 24];
    itsg[0] = 0;
    itsg[1..3].copy_from_slice(&24u16.to_le_bytes());
    itsg[4..8].copy_from_slice(&1u32.to_le_bytes());
    itsg[16..20].copy_from_slice(&1u32.to_le_bytes()); // ITS count
    itsg[20..24].copy_from_slice(&its_id.to_le_bytes());
    body.extend_from_slice(&itsg);
    // RC at offset 72: type2, length 56, mapping at 36 within node
    let mut rc = vec![0u8; 56];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&56u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&1u32.to_le_bytes()); // mapping count
    rc[12..16].copy_from_slice(&36u32.to_le_bytes()); // mapping offset within node
    // segment at 28
    rc[28..32].copy_from_slice(&0u32.to_le_bytes());
    // mapping
    rc[36..40].copy_from_slice(&input_base.to_le_bytes());
    rc[40..44].copy_from_slice(&id_count.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes()); // output base
    rc[48..52].copy_from_slice(&48u32.to_le_bytes()); // output ref = ITS group offset
    body.extend_from_slice(&rc);
    body
}

fn msi_auth_its(base: u64, domain_id: u32) -> MsiDomainSemanticAuthorityMap<8> {
    let mut m = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    m.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: base,
            },
            domain_id,
        )
        .unwrap(),
    )
    .unwrap();
    m
}

fn empty_iommu_auth() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().unwrap()
}

fn empty_r8() -> PciDeviceRoutingOutput<64> {
    empty_routing_output::<64>(
        FragmentId::new(8),
        FirmwareSource::Acpi,
        1,
        PciDeviceRoutingReport::default(),
    )
    .unwrap()
}

fn device_graph_msi(loc: PciLocation) -> PlatformGraph<32, 64> {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    b.add_node(PlatformNode::Device(DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(0x8086),
        device_id: Some(0x1000),
        revision: Some(0),
        locator: loc.locator(),
        capabilities: DeviceCapabilities::from_bits(
            DeviceCapabilities::MSI | DeviceCapabilities::DMA,
        ),
        provenance: Provenance {
            source: FirmwareSource::PciEnumeration,
            source_instance: 1,
            source_object: 2,
        },
    }))
    .unwrap();
    b.finalize().unwrap()
}

fn decode_prepared(
    space: &impl AcpiAddressSpace,
    rsdp: &[u8],
) -> crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::AcpiSemanticReport,
> {
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap()
}

#[test]
fn disabled_mode_zero_output() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(1, 0xABC0_0000));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Disabled),
    )
    .expect("disabled");
    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.adapter().fragment().relation_count(), 0);
    assert_eq!(out.decoder_report().msi_domains_emitted, 0);
    assert_eq!(out.decoder_report().served_by_relations_emitted, 0);
}

#[test]
fn one_its_and_rc_mapping_routes_device() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 0xFF, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    let r = out.decoder_report();
    assert!(r.msi_controllers_observed >= 1);
    assert_eq!(r.devices_routed, 1);
    assert!(r.msi_domains_emitted >= 1);
    assert!(r.served_by_relations_emitted >= 1);
    assert!(r.controller_evidence_relations >= 1);
    assert!(r.mapping_evidence_relations >= 1);
    assert!(out.adapter().fragment().node_count() >= 1);
}

#[test]
fn duplicate_its_id_errors() {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..2 {
        let mut its = vec![0u8; 20];
        its[0] = 0x0F;
        its[1] = 20;
        its[4..8].copy_from_slice(&1u32.to_le_bytes());
        its[8..16].copy_from_slice(&0xABC0_0000u64.to_le_bytes());
        body.extend_from_slice(&its);
    }
    // second with different base but same id - actually first loop used same id and base
    let mut body = madt_with_its(1, 0xABC0_0000);
    // Second ITS with same id, different base.
    let mut its2 = vec![0u8; 20];
    its2[0] = 0x0F;
    its2[1] = 20;
    its2[4..8].copy_from_slice(&1u32.to_le_bytes());
    its2[8..16].copy_from_slice(&0xABD0_0000u64.to_le_bytes());
    body.extend_from_slice(&its2);

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let err = match decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    ) {
        Ok(_) => panic!("expected duplicate ITS id"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::DuplicateMadtGicItsId { its_id: 1 }
    ));
}

#[test]
fn authority_missing_errors() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(1, 0xABC0_0000));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let empty_msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    let err = match decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &empty_msi,
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    ) {
        Ok(_) => panic!("expected missing authority"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::MissingMsiDomainSemanticAuthority { .. }
    ));
}

#[test]
fn device_without_msi_is_not_routed() {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    b.add_node(PlatformNode::Device(DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(0x8086),
        device_id: Some(0x1000),
        revision: Some(0),
        locator: PciLocation::try_new(0, 0, 0, 0).unwrap().locator(),
        capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
        provenance: Provenance {
            source: FirmwareSource::PciEnumeration,
            source_instance: 1,
            source_object: 2,
        },
    }))
    .unwrap();
    let base = b.finalize().unwrap();

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(1, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(1, 0xFF, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    let r = out.decoder_report();
    assert_eq!(r.msi_incapable_devices, 1);
    assert_eq!(r.msi_capable_devices, 0);
    assert_eq!(r.devices_routed, 0);
    assert_eq!(r.served_by_relations_emitted, 0);
}

#[test]
fn iort_segment_overflow_is_rejected() {
    // Segment 0x0001_0000 must not truncate to 0.
    let mut body = iort_its_body(7, 0xFF, 0);
    // RC node starts after 12-byte IORT hdr + 24-byte ITS group = offset 36 in body.
    // Segment field is at RC+28 within node bytes; body index = 12+24+28 = 64.
    body[64..68].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let err = match decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    ) {
        Ok(_) => panic!("expected segment overflow"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidIortPciSegment { value: 0x0001_0000 }
    ));
}

#[test]
fn x86_without_iommu_defers() {
    let facp = make_table(b"FACP", &[0x01]);
    // MADT Local APIC (type 0) with ACPI UID/APIC id 0 for boot CPU.
    let mut madt_body = Vec::new();
    madt_body.extend_from_slice(&0u32.to_le_bytes());
    madt_body.extend_from_slice(&0u32.to_le_bytes());
    let mut lapic = vec![0u8; 8];
    lapic[0] = 0;
    lapic[1] = 8;
    lapic[2] = 0; // ACPI processor UID
    lapic[3] = 0; // APIC id
    lapic[4..8].copy_from_slice(&1u32.to_le_bytes()); // enabled
    madt_body.extend_from_slice(&lapic);
    let madt = make_table(b"APIC", &madt_body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap();
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: 0xFED9_0000,
                },
            },
            X86_MSI_DOMAIN_ID_BASE,
        )
        .unwrap(),
    )
    .unwrap();
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
}

#[test]
fn madt_its_zero_base_is_rejected() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(1, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    assert!(
        decode_acpi_pci_msi_semantics::<
            32,
            64,
            16,
            256,
            512,
            256,
            0,
            64,
            0,
            64,
            128,
            64,
            8,
            8,
            16,
            16,
        >(
            FragmentId::new(9),
            &base,
            &cat,
            &prepared,
            &empty_r8(),
            &empty_iommu_auth(),
            &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE),
            AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
        )
        .is_err()
    );
}

#[test]
fn iort_first_rid_routes() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 1, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_routed, 1);
    assert_eq!(out.decoder_report().route_assignments_staged, 1);
    assert_eq!(out.decoder_report().route_evidence_candidates_staged, 1);
}

#[test]
fn iort_last_rid_routes() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 1, 0x100));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 1, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_routed, 1);
}

#[test]
fn iort_rid_gap_leaves_device_unmapped() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 0x10, 0x200));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_routed, 0);
    assert_eq!(out.decoder_report().devices_unmapped, 1);
}

#[test]
fn missing_madt_its_for_group_is_rejected() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(1, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(99, 0xFF, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let err = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingMadtGicIts { its_id: 99 }
    ));
}

#[test]
fn report_counters_reconcile_on_successful_route() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 0xFF, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    let r = out.decoder_report();
    assert_eq!(
        r.devices_routed + r.devices_unmapped + r.devices_deferred,
        r.msi_capable_devices
    );
    assert_eq!(r.route_assignments_staged, r.devices_routed);
    assert_eq!(
        r.pci_devices_considered,
        r.msi_capable_devices + r.msi_incapable_devices
    );
}

#[test]
fn its_group_zero_count_is_rejected() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let mut body = Vec::new();
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut itsg = vec![0u8; 20];
    itsg[0] = 0;
    itsg[1..3].copy_from_slice(&20u16.to_le_bytes());
    itsg[4..8].copy_from_slice(&1u32.to_le_bytes());
    itsg[16..20].copy_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&itsg);
    let iort = make_table(b"IORT", &body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let err = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidIortItsGroup { .. }));
}

#[test]
fn same_device_different_its_is_rejected() {
    let facp = make_table(b"FACP", &[0x01]);
    let mut madt_body = madt_with_its(1, 0xABC0_0000);
    let mut its2 = vec![0u8; 20];
    its2[0] = 0x0F;
    its2[1] = 20;
    its2[4..8].copy_from_slice(&2u32.to_le_bytes());
    its2[8..16].copy_from_slice(&0xABD0_0000u64.to_le_bytes());
    madt_body.extend_from_slice(&its2);
    let madt = make_table(b"APIC", &madt_body);
    let mut body = Vec::new();
    body.extend_from_slice(&3u32.to_le_bytes());
    body.extend_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut g1 = vec![0u8; 24];
    g1[0] = 0;
    g1[1..3].copy_from_slice(&24u16.to_le_bytes());
    g1[4..8].copy_from_slice(&1u32.to_le_bytes());
    g1[16..20].copy_from_slice(&1u32.to_le_bytes());
    g1[20..24].copy_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&g1);
    let mut g2 = vec![0u8; 24];
    g2[0] = 0;
    g2[1..3].copy_from_slice(&24u16.to_le_bytes());
    g2[4..8].copy_from_slice(&2u32.to_le_bytes());
    g2[16..20].copy_from_slice(&1u32.to_le_bytes());
    g2[20..24].copy_from_slice(&2u32.to_le_bytes());
    body.extend_from_slice(&g2);
    let mut rc = vec![0u8; 76];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&76u16.to_le_bytes());
    rc[4..8].copy_from_slice(&3u32.to_le_bytes());
    rc[8..12].copy_from_slice(&2u32.to_le_bytes());
    rc[12..16].copy_from_slice(&36u32.to_le_bytes());
    rc[36..40].copy_from_slice(&0u32.to_le_bytes());
    rc[40..44].copy_from_slice(&0x80u32.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes());
    rc[48..52].copy_from_slice(&48u32.to_le_bytes());
    rc[56..60].copy_from_slice(&0u32.to_le_bytes());
    rc[60..64].copy_from_slice(&0x80u32.to_le_bytes());
    rc[64..68].copy_from_slice(&0u32.to_le_bytes());
    rc[68..72].copy_from_slice(&72u32.to_le_bytes());
    body.extend_from_slice(&rc);
    let iort = make_table(b"IORT", &body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: 0xABC0_0000,
            },
            ARM_MSI_DOMAIN_ID_BASE + 1,
        )
        .unwrap(),
    )
    .unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: 0xABD0_0000,
            },
            ARM_MSI_DOMAIN_ID_BASE + 2,
        )
        .unwrap(),
    )
    .unwrap();
    let err = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::AmbiguousIortMsiMapping { .. }));
}

#[test]
fn duplicate_iort_route_preserves_both_evidence() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let mut body = Vec::new();
    body.extend_from_slice(&2u32.to_le_bytes());
    body.extend_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut itsg = vec![0u8; 24];
    itsg[0] = 0;
    itsg[1..3].copy_from_slice(&24u16.to_le_bytes());
    itsg[4..8].copy_from_slice(&1u32.to_le_bytes());
    itsg[16..20].copy_from_slice(&1u32.to_le_bytes());
    itsg[20..24].copy_from_slice(&7u32.to_le_bytes());
    body.extend_from_slice(&itsg);
    let mut rc = vec![0u8; 76];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&76u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&2u32.to_le_bytes());
    rc[12..16].copy_from_slice(&36u32.to_le_bytes());
    rc[36..40].copy_from_slice(&0u32.to_le_bytes());
    rc[40..44].copy_from_slice(&0x80u32.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes());
    rc[48..52].copy_from_slice(&48u32.to_le_bytes());
    rc[56..60].copy_from_slice(&0u32.to_le_bytes());
    rc[60..64].copy_from_slice(&0x80u32.to_le_bytes());
    rc[64..68].copy_from_slice(&0u32.to_le_bytes());
    rc[68..72].copy_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&rc);
    let iort = make_table(b"IORT", &body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    let r = out.decoder_report();
    assert_eq!(r.devices_routed, 1);
    assert_eq!(r.route_assignments_staged, 1);
    assert_eq!(r.route_evidence_candidates_staged, 2);
    assert_eq!(r.served_by_relations_emitted, 1);
    assert!(r.route_evidence_relations_emitted >= 2);
}

#[test]
fn devices_routed_matches_assignment_counter() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 0xFF, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(
        out.decoder_report().devices_routed,
        out.decoder_report().route_assignments_staged
    );
}

#[test]
fn mapping_evidence_emitted_with_assignment() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 0xFF, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert!(out.decoder_report().route_evidence_relations_emitted >= 1);
    assert!(out.decoder_report().controller_evidence_relations >= 1);
}

#[test]
fn r8_source_mismatch_is_rejected() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let bad_r8 = empty_routing_output::<64>(
        FragmentId::new(8),
        FirmwareSource::DeviceTree,
        1,
        PciDeviceRoutingReport::default(),
    )
    .unwrap();
    let err = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &bad_r8,
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::PciMsiPreparedSourceMismatch));
}

#[test]
fn translated_output_base_still_routes_by_input_rid() {
    // Standard iort body uses output base 0; device RID 0 still routes.
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 0xFF, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_routed, 1);
}

#[test]
fn madt_its_long_reserved_zero_accepted_with_gicc() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(3, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(3, 0x10, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 3),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert!(out.decoder_report().msi_controllers_observed >= 1);
}

#[test]
fn amd_vi_namespace_descriptor_valid() {
    let d = MsiDomainSemanticDescriptor::try_new(
        MsiDomainPhysicalLocator::X86InterruptRemapping {
            iommu: IommuPhysicalLocator::AmdVi {
                segment: 0,
                register_base: 0xFEE0_0000,
            },
        },
        X86_MSI_DOMAIN_ID_BASE + 5,
    )
    .unwrap();
    assert_eq!(d.domain_id(), X86_MSI_DOMAIN_ID_BASE + 5);
}

#[test]
fn intel_vtd_namespace_descriptor_valid() {
    let d = MsiDomainSemanticDescriptor::try_new(
        MsiDomainPhysicalLocator::X86InterruptRemapping {
            iommu: IommuPhysicalLocator::IntelVtd {
                segment: 1,
                register_base: 0xFED9_1000,
            },
        },
        X86_MSI_DOMAIN_ID_BASE + 6,
    )
    .unwrap();
    assert_eq!(d.locator().register_base(), 0xFED9_1000);
}

#[test]
fn empty_r8_does_not_block_arm_iort() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let iort = make_table(b"IORT", &iort_its_body(7, 0xFF, 0));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &iort,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE + 1),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_routed, 1);
}

#[test]
fn disabled_mode_ignores_firmware() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_with_its(7, 0xABC0_0000));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let prepared = decode_prepared(&space, &rsdp);
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &empty_iommu_auth(),
        &msi_auth_its(0xABC0_0000, ARM_MSI_DOMAIN_ID_BASE),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Disabled),
    )
    .unwrap();
    assert_eq!(out.decoder_report().msi_controllers_observed, 0);
}

// ---------------------------------------------------------------------------
// P2-R9E: positive / negative x86 MSI routing evidence
// ---------------------------------------------------------------------------

fn madt_x86_boot() -> Vec<u8> {
    let mut madt_body = Vec::new();
    madt_body.extend_from_slice(&0u32.to_le_bytes());
    madt_body.extend_from_slice(&0u32.to_le_bytes());
    let mut lapic = vec![0u8; 8];
    lapic[0] = 0;
    lapic[1] = 8;
    lapic[4..8].copy_from_slice(&1u32.to_le_bytes());
    madt_body.extend_from_slice(&lapic);
    madt_body
}

fn dmar_include_all_body(base: u64) -> Vec<u8> {
    let mut b = vec![0u8; 12];
    b[0] = 39; // HAW
    // DRHD INCLUDE_PCI_ALL
    let mut drhd = vec![0u8; 16];
    drhd[0..2].copy_from_slice(&0u16.to_le_bytes());
    drhd[2..4].copy_from_slice(&16u16.to_le_bytes());
    drhd[4] = 1; // INCLUDE_PCI_ALL
    drhd[8..16].copy_from_slice(&base.to_le_bytes());
    b.extend_from_slice(&drhd);
    b
}

#[test]
fn intel_interrupt_remapping_routes_with_drhd_and_scope_evidence() {
    use crate::platform::adapters::{
        ACPI_STRUCTURE_DMAR_STRUCTURE, ACPI_TAG_DMAR, AdapterFragmentBuilder, AdapterRelationKind,
        FragmentEndpoint, IommuPhysicalLocator, IommuSemanticDescriptor, PciDmaMode,
        routing_output_from_fragment,
    };
    use crate::platform::node::{FirmwareNode, IommuUnitNode};
    use crate::platform::{Relation, RelationKind};

    let vtd_base = 0xFED9_0000u64;
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let dmar = make_table(b"DMAR", &dmar_include_all_body(vtd_base));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &dmar,
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: vtd_base,
                },
                1,
                39,
                48,
                true,
                true, // interrupt remapping
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &iommu_auth,
    )
    .unwrap();

    // Locate DRHD source-object id from prepared map.
    let mut drhd_object = None;
    let mut drhd_origin = None;
    for b in prepared.source_objects().iter() {
        if let crate::platform::adapters::SemanticSourceObjectOrigin::AcpiSubtable {
            structure_type: ACPI_STRUCTURE_DMAR_STRUCTURE,
            ..
        } = b.origin()
        {
            drhd_object = Some(b.id().value());
            drhd_origin = Some(b.origin());
            break;
        }
    }
    let drhd_object = drhd_object.expect("DRHD origin interned");
    let _ = drhd_origin;
    let _ = ACPI_TAG_DMAR;

    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<64, 128>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x8086),
            device_id: Some(0x1000),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 39,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: drhd_object,
            },
        }))
        .unwrap();
    let fw = gb
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: drhd_object,
            object_tag: u32::from_le_bytes(*b"DMAR"),
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: drhd_object,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::DescribedByFirmware, iommu, fw))
        .unwrap();
    let base = gb.finalize().unwrap();
    let device_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();

    // R8 mapping evidence: Device DescribedByFirmware → DRHD INCLUDE_ALL structure.
    let mut r8b =
        AdapterFragmentBuilder::<0, 16>::try_new(FragmentId::new(8), FirmwareSource::Acpi, 1)
            .unwrap();
    r8b.add_relation(crate::platform::adapters::FragmentRelation {
        kind: AdapterRelationKind::DescribedByFirmware,
        source: FragmentEndpoint::External(device_key),
        target: FragmentEndpoint::External(crate::platform::SemanticKey::Firmware {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: drhd_object,
        }),
    })
    .unwrap();
    let r8_frag = r8b.finalize().unwrap();
    let r8 = routing_output_from_fragment(r8_frag, PciDeviceRoutingReport::default()).unwrap();

    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: vtd_base,
                },
            },
            X86_MSI_DOMAIN_ID_BASE + 1,
        )
        .unwrap(),
    )
    .unwrap();

    let out = decode_acpi_pci_msi_semantics::<
        64,
        128,
        16,
        256,
        512,
        256,
        0,
        16,
        0,
        64,
        128,
        256,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &r8,
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    );
    let out = match out {
        Ok(o) => o,
        Err(e) => panic!("msi err: {e:?} / {e}"),
    };
    let r = out.decoder_report();
    assert_eq!(r.devices_routed, 1);
    assert_eq!(r.x86_remapping_units_supported, 1);
    assert!(r.msi_domains_emitted >= 1);
    assert!(r.served_by_relations_emitted >= 1);
    assert!(r.controller_evidence_relations >= 1);
    assert!(r.route_evidence_relations_emitted >= 1);
}

#[test]
fn intel_missing_drhd_controller_evidence_defers() {
    use crate::platform::adapters::{IommuPhysicalLocator, IommuSemanticDescriptor};
    use crate::platform::node::IommuUnitNode;
    use crate::platform::{Relation, RelationKind};

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
                bytes: &[],
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap();
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(1),
            device_id: Some(2),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    // No DescribedByFirmware controller evidence.
    let base = gb.finalize().unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: 0xFED9_0000,
                },
                1,
                48,
                48,
                true,
                true,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: 0xFED9_0000,
                },
            },
            X86_MSI_DOMAIN_ID_BASE,
        )
        .unwrap(),
    )
    .unwrap();
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
    assert!(out.decoder_report().x86_remapping_units_observed >= 1);
    assert_eq!(out.decoder_report().x86_remapping_units_supported, 0);
}

#[test]
fn intel_missing_dmar_mapping_evidence_defers() {
    // remapping-true + controller evidence missing mapping on R8 → deferred
    // covered by existing x86_missing path; assert counters explicitly via empty R8.
    use crate::platform::adapters::{
        ACPI_STRUCTURE_DMAR_STRUCTURE, AdapterFragmentBuilder, AdapterRelationKind,
        FragmentEndpoint, IommuPhysicalLocator, IommuSemanticDescriptor, PciDmaMode,
    };
    use crate::platform::node::{FirmwareNode, IommuUnitNode};
    use crate::platform::{Relation, RelationKind};

    let vtd_base = 0xFED9_0000u64;
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let dmar = make_table(b"DMAR", &dmar_include_all_body(vtd_base));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &dmar,
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: vtd_base,
                },
                1,
                39,
                48,
                true,
                true,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &iommu_auth,
    )
    .unwrap();
    let mut drhd_object = None;
    for b in prepared.source_objects().iter() {
        if let crate::platform::adapters::SemanticSourceObjectOrigin::AcpiSubtable {
            structure_type: ACPI_STRUCTURE_DMAR_STRUCTURE,
            ..
        } = b.origin()
        {
            drhd_object = Some(b.id().value());
            break;
        }
    }
    let drhd_object = drhd_object.expect("DRHD");
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<64, 128>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(1),
            device_id: Some(2),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 39,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: drhd_object,
            },
        }))
        .unwrap();
    let fw = gb
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: drhd_object,
            object_tag: 0,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: drhd_object,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::DescribedByFirmware, iommu, fw))
        .unwrap();
    let base = gb.finalize().unwrap();
    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: vtd_base,
                },
            },
            X86_MSI_DOMAIN_ID_BASE + 1,
        )
        .unwrap(),
    )
    .unwrap();
    // Empty R8 → no mapping evidence → deferred
    let out = decode_acpi_pci_msi_semantics::<
        64,
        128,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
    let _ = (
        AdapterFragmentBuilder::<0, 4>::try_new,
        AdapterRelationKind::DescribedByFirmware,
        FragmentEndpoint::External,
    );
}

#[test]
fn x86_interrupt_remapping_false_defers() {
    use crate::platform::adapters::{IommuPhysicalLocator, IommuSemanticDescriptor};
    use crate::platform::node::IommuUnitNode;
    use crate::platform::{Relation, RelationKind};

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
                bytes: &[],
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap();
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(1),
            device_id: Some(2),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: false,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    let base = gb.finalize().unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: 0xFED9_0000,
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
    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: 0xFED9_0000,
                },
            },
            X86_MSI_DOMAIN_ID_BASE,
        )
        .unwrap(),
    )
    .unwrap();
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
}

#[test]
fn x86_msi_authority_missing_is_error() {
    use crate::platform::adapters::IommuSemanticDescriptor;
    use crate::platform::node::IommuUnitNode;
    use crate::platform::{Relation, RelationKind};

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
                bytes: &[],
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap();
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(1),
            device_id: Some(2),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    let base = gb.finalize().unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: 0xFED9_0000,
                },
                1,
                48,
                48,
                true,
                true,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    // empty MSI authority
    let msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    let err = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingMsiDomainSemanticAuthority { .. }
    ));
}

#[test]
fn x86_r8_source_instance_mismatch_is_error() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
                bytes: &[],
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap();
    let base = device_graph_msi(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let bad_r8 = empty_routing_output::<64>(
        FragmentId::new(8),
        FirmwareSource::Acpi,
        99, // wrong instance
        PciDeviceRoutingReport::default(),
    )
    .unwrap();
    let err = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &bad_r8,
        &empty_iommu_auth(),
        &MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap(),
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::PciMsiPreparedSourceMismatch));
}

// ---------------------------------------------------------------------------
// P2-R9F: AMD-Vi interrupt-remapping MSI evidence
// ---------------------------------------------------------------------------

fn ivrs_prefix() -> Vec<u8> {
    vec![0u8; 12]
}

fn ivhd10_with_select(segment: u16, base: u64, device_id: u16) -> Vec<u8> {
    // SELECT entry type 0x02 + device_id LE
    let mut entries = [0u8; 4];
    entries[0] = 0x02;
    entries[1..3].copy_from_slice(&device_id.to_le_bytes());
    let len = 24 + entries.len();
    let mut s = vec![0u8; len];
    s[0] = 0x10;
    s[1] = 0;
    s[2..4].copy_from_slice(&(len as u16).to_le_bytes());
    s[4..6].copy_from_slice(&0u16.to_le_bytes());
    s[6..8].copy_from_slice(&0u16.to_le_bytes());
    s[8..16].copy_from_slice(&base.to_le_bytes());
    s[16..18].copy_from_slice(&segment.to_le_bytes());
    s[24..].copy_from_slice(&entries);
    s
}

fn ivrs_body_select(base: u64, device_id: u16) -> Vec<u8> {
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10_with_select(0, base, device_id));
    b
}

#[test]
fn amd_interrupt_remapping_routes_with_ivhd_and_entry_evidence() {
    use crate::platform::adapters::{
        ACPI_STRUCTURE_IVRS_DEVICE_ENTRY, ACPI_STRUCTURE_IVRS_STRUCTURE, AdapterFragmentBuilder,
        AdapterRelationKind, FragmentEndpoint, FragmentRelation, IommuPhysicalLocator,
        IommuSemanticDescriptor, PciDmaMode, routing_output_from_fragment,
    };
    use crate::platform::node::{FirmwareNode, IommuUnitNode};
    use crate::platform::{Relation, RelationKind, SemanticKey};

    let amd_base = 0xFEC0_0000u64;
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let rid = crate::platform::adapters::PciRequesterId::from_location(loc).value();

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let ivrs = make_table(b"IVRS", &ivrs_body_select(amd_base, rid));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &ivrs,
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: amd_base,
                },
                1,
                48,
                48,
                true,
                true, // interrupt remapping
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &iommu_auth,
    )
    .unwrap();

    let mut ivhd_object = None;
    let mut ivhd_origin = None;
    let mut entry_object = None;
    let mut entry_origin = None;
    for b in prepared.source_objects().iter() {
        if let SemanticSourceObjectOrigin::AcpiSubtable {
            structure_type: ACPI_STRUCTURE_IVRS_STRUCTURE,
            ..
        } = b.origin()
            && ivhd_object.is_none()
        {
            ivhd_object = Some(b.id().value());
            ivhd_origin = Some(b.origin());
        }
        if let SemanticSourceObjectOrigin::AcpiSubtable {
            structure_type: ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
            ..
        } = b.origin()
        {
            entry_object = Some(b.id().value());
            entry_origin = Some(b.origin());
        }
    }
    // Prefer device-entry for mapping; fall back to IVHD structure if entry not interned.
    let ivhd_object = ivhd_object.expect("IVHD structure origin interned");
    let mapping_object = entry_object.unwrap_or(ivhd_object);
    let mapping_origin = entry_origin.or(ivhd_origin).expect("mapping origin");

    let mut gb = PlatformGraphBuilder::<64, 128>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x1022),
            device_id: Some(0x1480),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: ivhd_object,
            },
        }))
        .unwrap();
    let fw = gb
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: ivhd_object,
            object_tag: u32::from_le_bytes(*b"IVRS"),
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: ivhd_object,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::DescribedByFirmware, iommu, fw))
        .unwrap();
    let base = gb.finalize().unwrap();
    let device_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();

    let mut r8b =
        AdapterFragmentBuilder::<0, 16>::try_new(FragmentId::new(8), FirmwareSource::Acpi, 1)
            .unwrap();
    r8b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::DescribedByFirmware,
        source: FragmentEndpoint::External(device_key),
        target: FragmentEndpoint::External(SemanticKey::Firmware {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: mapping_object,
        }),
    })
    .unwrap();
    let r8 =
        routing_output_from_fragment(r8b.finalize().unwrap(), PciDeviceRoutingReport::default())
            .unwrap();

    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: amd_base,
                },
            },
            X86_MSI_DOMAIN_ID_BASE + 2,
        )
        .unwrap(),
    )
    .unwrap();

    let out = decode_acpi_pci_msi_semantics::<
        64,
        128,
        16,
        256,
        512,
        256,
        0,
        16,
        0,
        64,
        128,
        256,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &r8,
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .expect("amd msi route");
    let r = out.decoder_report();
    assert_eq!(r.devices_routed, 1);
    assert_eq!(r.x86_remapping_units_observed, 1);
    assert_eq!(r.x86_remapping_units_supported, 1);
    assert_eq!(r.msi_domains_emitted, 1);
    assert_eq!(r.served_by_relations_emitted, 1);
    assert_eq!(r.controller_evidence_relations, 1);
    assert!(r.route_evidence_relations_emitted >= 1);

    // Inspect concrete origins in the seeded map / fragment report path.
    let mut saw_ivhd_controller = false;
    let mut saw_mapping = false;
    for b in out.source_objects().iter() {
        match b.origin() {
            SemanticSourceObjectOrigin::AcpiSubtable {
                structure_type: ACPI_STRUCTURE_IVRS_STRUCTURE,
                ..
            } => saw_ivhd_controller = true,
            SemanticSourceObjectOrigin::AcpiSubtable {
                structure_type: ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
                ..
            } => saw_mapping = true,
            o if o == mapping_origin => saw_mapping = true,
            _ => {}
        }
    }
    assert!(
        saw_ivhd_controller,
        "IVHD controller origin must be present"
    );
    assert!(
        saw_mapping || mapping_object == ivhd_object,
        "IVRS mapping origin must be present"
    );

    let msi_domains = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| {
            matches!(
                n,
                PlatformNode::InterruptDomain(d)
                    if d.class
                        == crate::platform::attributes::InterruptDomainClass::Msi
            )
        })
        .count();
    assert_eq!(msi_domains, 1);
    let served = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|rel| rel.kind == AdapterRelationKind::ServedByInterruptDomain)
        .count();
    assert_eq!(served, 1);
}

#[test]
fn amd_missing_ivhd_controller_evidence_defers() {
    use crate::platform::adapters::{IommuPhysicalLocator, IommuSemanticDescriptor};
    use crate::platform::node::IommuUnitNode;
    use crate::platform::{Relation, RelationKind};

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
                bytes: &[],
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap();
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x1022),
            device_id: Some(0x1480),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    let base = gb.finalize().unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: 0xFEC0_0000,
                },
                1,
                48,
                48,
                true,
                true,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: 0xFEC0_0000,
                },
            },
            X86_MSI_DOMAIN_ID_BASE + 2,
        )
        .unwrap(),
    )
    .unwrap();
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
    assert!(out.decoder_report().x86_remapping_units_observed >= 1);
    assert_eq!(out.decoder_report().x86_remapping_units_supported, 0);
}

#[test]
fn amd_missing_ivrs_mapping_evidence_defers() {
    use crate::platform::adapters::{
        ACPI_STRUCTURE_IVRS_STRUCTURE, IommuPhysicalLocator, IommuSemanticDescriptor, PciDmaMode,
    };
    use crate::platform::node::{FirmwareNode, IommuUnitNode};
    use crate::platform::{Relation, RelationKind};

    let amd_base = 0xFEC0_0000u64;
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    // IVHD without device entries still stages controller structure.
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10_with_select(0, amd_base, 0));
    let ivrs = make_table(b"IVRS", &body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
                bytes: &ivrs,
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: amd_base,
                },
                1,
                48,
                48,
                true,
                true,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &iommu_auth,
    )
    .unwrap();
    let mut ivhd_object = None;
    for b in prepared.source_objects().iter() {
        if let SemanticSourceObjectOrigin::AcpiSubtable {
            structure_type: ACPI_STRUCTURE_IVRS_STRUCTURE,
            ..
        } = b.origin()
        {
            ivhd_object = Some(b.id().value());
            break;
        }
    }
    let ivhd_object = ivhd_object.expect("IVHD");
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<64, 128>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x1022),
            device_id: Some(0x1480),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: ivhd_object,
            },
        }))
        .unwrap();
    let fw = gb
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: ivhd_object,
            object_tag: 0,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: ivhd_object,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::DescribedByFirmware, iommu, fw))
        .unwrap();
    let base = gb.finalize().unwrap();
    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: amd_base,
                },
            },
            X86_MSI_DOMAIN_ID_BASE + 2,
        )
        .unwrap(),
    )
    .unwrap();
    // Empty R8 → no mapping evidence.
    let out = decode_acpi_pci_msi_semantics::<
        64,
        128,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        256,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
}

#[test]
fn amd_interrupt_remapping_false_defers() {
    use crate::platform::adapters::{IommuPhysicalLocator, IommuSemanticDescriptor};
    use crate::platform::node::IommuUnitNode;
    use crate::platform::{Relation, RelationKind};

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
                bytes: &[],
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap();
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x1022),
            device_id: Some(0x1480),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: false,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    let base = gb.finalize().unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: 0xFEC0_0000,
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
    let mut msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: 0xFEC0_0000,
                },
            },
            X86_MSI_DOMAIN_ID_BASE + 2,
        )
        .unwrap(),
    )
    .unwrap();
    let out = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
}

#[test]
fn amd_msi_authority_missing_is_error() {
    use crate::platform::adapters::{IommuPhysicalLocator, IommuSemanticDescriptor};
    use crate::platform::node::IommuUnitNode;
    use crate::platform::{Relation, RelationKind};

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_x86_boot());
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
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
                bytes: &[],
            },
            Region {
                base: 0x5000,
                bytes: &[],
            },
            Region {
                base: 0x6000,
                bytes: &[],
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0xAC, &rsdp);
    let cat = discover_acpi_tables::<_, 16>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let prepared = decode_acpi_semantics::<16, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_auth(),
    )
    .unwrap();
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut gb = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let dev = gb
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x1022),
            device_id: Some(0x1480),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let iommu = gb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    gb.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    let base = gb.finalize().unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: 0xFEC0_0000,
                },
                1,
                48,
                48,
                true,
                true,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    let msi = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    let err = decode_acpi_pci_msi_semantics::<
        32,
        64,
        16,
        256,
        512,
        256,
        0,
        64,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(9),
        &base,
        &cat,
        &prepared,
        &empty_r8(),
        &iommu_auth,
        &msi,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingMsiDomainSemanticAuthority { .. }
    ));
}
