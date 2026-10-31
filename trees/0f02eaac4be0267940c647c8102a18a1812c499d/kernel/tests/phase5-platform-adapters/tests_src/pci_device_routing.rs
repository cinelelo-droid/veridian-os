#![allow(clippy::err_expect)]
//! Common per-device PCI IOMMU routing contracts (P2-R8-A).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiPciDeviceRoutingConfig, AcpiSemanticConfig, AdapterError,
    AdapterFragmentBuilder, AdapterInput, FragmentId, InterruptTimerMode, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, PciConfigLayout, PciDeviceRoutingMode,
    PciDmaMode, PciLocation, PciRequesterId, PciRoutingEvidenceRef, Result, decode_acpi_semantics,
    discover_acpi_tables, empty_pci_enumeration_output, merge_fragment, pci_host_bus_id,
    resolve_acpi_pci_device_iommu,
};
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass,
};
use crate::platform::node::{BusNode, DeviceNode, IommuUnitNode};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
    Relation, RelationKind, SemanticKey,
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
    a[11] = 0;
    b.extend_from_slice(&a);
    b
}

fn iort_smmu_and_rc(smmu_base: u64) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&2u32.to_le_bytes());
    body.extend_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());

    let mut smmu = vec![0u8; 68];
    smmu[0] = 4;
    smmu[1..3].copy_from_slice(&68u16.to_le_bytes());
    smmu[4..8].copy_from_slice(&1u32.to_le_bytes());
    smmu[16..24].copy_from_slice(&smmu_base.to_le_bytes());
    body.extend_from_slice(&smmu);

    let mut rc = vec![0u8; 56];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&56u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&1u32.to_le_bytes());
    rc[12..16].copy_from_slice(&36u32.to_le_bytes());
    rc[28..32].copy_from_slice(&0u32.to_le_bytes());
    rc[36..40].copy_from_slice(&0u32.to_le_bytes());
    rc[40..44].copy_from_slice(&0xFFu32.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes());
    rc[48..52].copy_from_slice(&48u32.to_le_bytes());
    rc[52..56].copy_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&rc);
    body
}

fn authority() -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    m.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::ArmSmmuV3 {
                register_base: 0x9000_0000,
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

#[allow(clippy::type_complexity)]
fn decode_r6(
    iort_body: &[u8],
) -> (
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    [u8; 20],
    IommuSemanticAuthorityMap<16>,
) {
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
    let auth = authority();
    (facp, madt, mcfg, iort, rsdt, rsdp, auth)
}

fn empty_base() -> PlatformGraph<32, 64> {
    PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1))
        .unwrap()
        .finalize()
        .unwrap()
}

fn base_with_device(loc: PciLocation) -> PlatformGraph<32, 64> {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(2)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap(),
        class: BusClass::Pci,
        addressing_domain: loc.segment(),
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    b.add_node(PlatformNode::Device(DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(0x8086),
        device_id: Some(0x1000),
        revision: Some(0),
        locator: loc.locator(),
        capabilities: DeviceCapabilities::from_bits(0),
        provenance: Provenance {
            source: FirmwareSource::PciEnumeration,
            source_instance: 1,
            source_object: 2,
        },
    }))
    .unwrap();
    b.finalize().unwrap()
}

fn empty_r7() -> crate::platform::adapters::SemanticAdapterOutput<
    0,
    0,
    0,
    crate::platform::adapters::PciEnumerationReport,
> {
    empty_pci_enumeration_output(FragmentId::new(90), 1).unwrap()
}

/// Compose R6 fragment into an empty base, then merge a DeviceNode fragment.
fn base_from_r6_with_device(
    r6: &crate::platform::adapters::SemanticAdapterOutput<
        256,
        512,
        256,
        crate::platform::adapters::AcpiSemanticReport,
    >,
    loc: PciLocation,
) -> PlatformGraph<256, 512> {
    let empty = PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(1))
        .unwrap()
        .finalize()
        .unwrap();
    let r6_merged = merge_fragment::<256, 512, 256, 512, 256, 512>(
        &empty,
        r6.adapter().fragment(),
        GraphId::new(2),
    )
    .unwrap();
    let mut dev_b = AdapterFragmentBuilder::<4, 4>::try_new(
        FragmentId::new(50),
        FirmwareSource::PciEnumeration,
        1,
    )
    .unwrap();
    dev_b
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x8086),
            device_id: Some(0x1000),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 100,
            },
        }))
        .unwrap();
    let dev_frag = dev_b.finalize().unwrap();
    merge_fragment::<256, 512, 4, 4, 256, 512>(r6_merged.graph(), &dev_frag, GraphId::new(3))
        .unwrap()
        .graph()
        .clone()
}

/// Compose R6 + Device with an existing ManagedByIommu edge to `unit_id`.
fn base_from_r6_with_device_managed_by(
    r6: &crate::platform::adapters::SemanticAdapterOutput<
        256,
        512,
        256,
        crate::platform::adapters::AcpiSemanticReport,
    >,
    loc: PciLocation,
    unit_id: u32,
) -> PlatformGraph<256, 512> {
    use crate::platform::adapters::{AdapterRelationKind, FragmentEndpoint, FragmentRelation};

    let empty = PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(10))
        .unwrap()
        .finalize()
        .unwrap();
    let r6_merged = merge_fragment::<256, 512, 256, 512, 256, 512>(
        &empty,
        r6.adapter().fragment(),
        GraphId::new(11),
    )
    .unwrap();
    let mut dev_b = AdapterFragmentBuilder::<4, 8>::try_new(
        FragmentId::new(51),
        FirmwareSource::PciEnumeration,
        1,
    )
    .unwrap();
    let dev_h = dev_b
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x8086),
            device_id: Some(0x1000),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 100,
            },
        }))
        .unwrap();
    dev_b
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::IommuManager,
            source: FragmentEndpoint::Local(dev_h),
            target: FragmentEndpoint::External(SemanticKey::Iommu { unit_id }),
        })
        .unwrap();
    let dev_frag = dev_b.finalize().unwrap();
    merge_fragment::<256, 512, 4, 8, 256, 512>(r6_merged.graph(), &dev_frag, GraphId::new(12))
        .unwrap()
        .graph()
        .clone()
}

#[test]
fn requester_id_encoding() {
    let loc = PciLocation::try_new(0, 0x1A, 0x0B, 0x5).unwrap();
    let rid = PciRequesterId::from_location(loc);
    assert_eq!(rid.bus(), 0x1A);
    assert_eq!(rid.device(), 0x0B);
    assert_eq!(rid.function(), 0x5);
    assert_eq!(rid.value(), (0x1Au16 << 8) | (0x0Bu16 << 3) | 0x5);
}

#[test]
fn requester_id_segment_not_packed() {
    let a = PciLocation::try_new(0x11, 1, 2, 3).unwrap();
    let b = PciLocation::try_new(0x22, 1, 2, 3).unwrap();
    assert_eq!(
        PciRequesterId::from_location(a).value(),
        PciRequesterId::from_location(b).value()
    );
}

#[test]
fn evidence_ref_rejects_zero_source_object() {
    let err = PciRoutingEvidenceRef::try_new(FirmwareSource::Acpi, 1, 0).unwrap_err();
    assert_eq!(err, AdapterError::InvalidSemanticSourceObjectId);
}

#[test]
fn evidence_ref_semantic_key() {
    let r = PciRoutingEvidenceRef::try_new(FirmwareSource::Acpi, 3, 9).unwrap();
    assert_eq!(
        r.semantic_key(),
        SemanticKey::Firmware {
            source: FirmwareSource::Acpi,
            source_instance: 3,
            source_object: 9,
        }
    );
}

#[test]
fn disabled_mode_zero_relations_and_nodes() {
    let body = iort_smmu_and_rc(0x9000_0000);
    let (facp, madt, mcfg, iort, rsdt, rsdp, auth) = decode_r6(&body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let out =
        resolve_acpi_pci_device_iommu::<32, 64, 8, 256, 512, 256, 0, 0, 0, 8, 16, 32, 16, 256>(
            FragmentId::new(2),
            &base_with_device(loc),
            &catalogue,
            &r6,
            &r7,
            &auth,
            AcpiPciDeviceRoutingConfig::new(
                ArchitectureClass::Aarch64,
                PciDeviceRoutingMode::Disabled,
            ),
        )
        .unwrap();

    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.adapter().fragment().relation_count(), 0);
    assert_eq!(out.source_objects().len(), 0);
    assert_eq!(*out.decoder_report(), Default::default());
}

#[test]
fn zero_device_graph() {
    let body = iort_smmu_and_rc(0x9000_0000);
    let (facp, madt, mcfg, iort, rsdt, rsdp, auth) = decode_r6(&body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    let out =
        resolve_acpi_pci_device_iommu::<32, 64, 8, 256, 512, 256, 0, 0, 0, 8, 16, 32, 16, 256>(
            FragmentId::new(2),
            &empty_base(),
            &catalogue,
            &r6,
            &r7,
            &auth,
            AcpiPciDeviceRoutingConfig::new(
                ArchitectureClass::Aarch64,
                PciDeviceRoutingMode::ResolveKnownDevices,
            ),
        )
        .unwrap();

    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.adapter().fragment().relation_count(), 0);
    assert_eq!(out.source_objects().len(), 0);
    assert_eq!(out.decoder_report().pci_devices_considered, 0);
}

#[test]
fn relation_only_output_and_iort_resolve() {
    let body = iort_smmu_and_rc(0x9000_0000);
    let (facp, madt, mcfg, iort, rsdt, rsdp, auth) = decode_r6(&body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let base = base_from_r6_with_device(&r6, loc);
    let out =
        resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 0, 0, 0, 8, 16, 32, 16, 256>(
            FragmentId::new(2),
            &base,
            &catalogue,
            &r6,
            &r7,
            &auth,
            AcpiPciDeviceRoutingConfig::new(
                ArchitectureClass::Aarch64,
                PciDeviceRoutingMode::ResolveKnownDevices,
            ),
        )
        .unwrap();

    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.source_objects().len(), 0);
    assert_eq!(out.decoder_report().pci_devices_considered, 1);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert!(out.adapter().fragment().relation_count() >= 1);
    // ManagedByIommu + DescribedByFirmware
    assert!(out.decoder_report().iommu_relations_emitted >= 1);
    assert!(out.decoder_report().firmware_evidence_relations_emitted >= 1);
}

#[test]
fn incomplete_base_without_r6_firmware_is_rejected() {
    let body = iort_smmu_and_rc(0x9000_0000);
    let (facp, madt, mcfg, iort, rsdt, rsdp, auth) = decode_r6(&body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    // Host + device only — no R6 FirmwareNodes / IOMMU on the base graph.
    let err = match resolve_acpi_pci_device_iommu::<
        32,
        64,
        8,
        256,
        512,
        256,
        0,
        0,
        0,
        8,
        16,
        32,
        16,
        256,
    >(
        FragmentId::new(2),
        &base_with_device(loc),
        &catalogue,
        &r6,
        &r7,
        &auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    ) {
        Ok(_) => panic!("expected incomplete-base rejection"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::PciRoutingEvidenceNotPresentInBase { .. }
            | AdapterError::PciRoutingExternalIommuMissing { .. }
    ));
}

#[test]
fn same_existing_iommu_relation_reused() {
    let body = iort_smmu_and_rc(0x9000_0000);
    let (facp, madt, mcfg, iort, rsdt, rsdp, auth) = decode_r6(&body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let base = base_from_r6_with_device_managed_by(&r6, loc, 1);
    let out =
        resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 0, 0, 0, 8, 16, 32, 16, 256>(
            FragmentId::new(2),
            &base,
            &catalogue,
            &r6,
            &r7,
            &auth,
            AcpiPciDeviceRoutingConfig::new(
                ArchitectureClass::Aarch64,
                PciDeviceRoutingMode::ResolveKnownDevices,
            ),
        )
        .unwrap();

    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert_eq!(out.decoder_report().iommu_relations_reused, 1);
    assert_eq!(out.decoder_report().iommu_relations_emitted, 0);
    // Evidence still emitted.
    assert!(out.decoder_report().firmware_evidence_relations_emitted >= 1);
}

#[test]
fn conflicting_existing_iommu_relation() {
    let body = iort_smmu_and_rc(0x9000_0000);
    let (facp, madt, mcfg, iort, rsdt, rsdp, auth) = decode_r6(&body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    // R6 base + device managed by foreign unit 99 (conflicts with IORT unit 1).
    let base = {
        use crate::platform::adapters::{AdapterRelationKind, FragmentEndpoint, FragmentRelation};
        let empty = PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(40))
            .unwrap()
            .finalize()
            .unwrap();
        let r6_merged = merge_fragment::<256, 512, 256, 512, 256, 512>(
            &empty,
            r6.adapter().fragment(),
            GraphId::new(41),
        )
        .unwrap();
        let mut extra = AdapterFragmentBuilder::<8, 8>::try_new(
            FragmentId::new(52),
            FirmwareSource::PciEnumeration,
            1,
        )
        .unwrap();
        let iommu_h = extra
            .add_node(PlatformNode::Iommu(IommuUnitNode {
                unit_id: 99,
                input_address_width: 48,
                output_address_width: 48,
                coherency: true,
                interrupt_remapping: false,
                page_size_mask: 1 << 12,
                provenance: Provenance {
                    source: FirmwareSource::PciEnumeration,
                    source_instance: 1,
                    source_object: 200,
                },
            }))
            .unwrap();
        let dev_h = extra
            .add_node(PlatformNode::Device(DeviceNode {
                class: DeviceClass::Network,
                vendor_id: Some(0x8086),
                device_id: Some(0x1000),
                revision: Some(0),
                locator: loc.locator(),
                capabilities: DeviceCapabilities::from_bits(0),
                provenance: Provenance {
                    source: FirmwareSource::PciEnumeration,
                    source_instance: 1,
                    source_object: 100,
                },
            }))
            .unwrap();
        extra
            .add_relation(FragmentRelation {
                kind: AdapterRelationKind::IommuManager,
                source: FragmentEndpoint::Local(dev_h),
                target: FragmentEndpoint::Local(iommu_h),
            })
            .unwrap();
        let extra_frag = extra.finalize().unwrap();
        merge_fragment::<256, 512, 8, 8, 256, 512>(r6_merged.graph(), &extra_frag, GraphId::new(42))
            .unwrap()
            .graph()
            .clone()
    };

    let err = match resolve_acpi_pci_device_iommu::<
        256,
        512,
        8,
        256,
        512,
        256,
        0,
        0,
        0,
        8,
        16,
        32,
        16,
        256,
    >(
        FragmentId::new(2),
        &base,
        &catalogue,
        &r6,
        &r7,
        &auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    ) {
        Ok(_) => panic!("expected conflict error"),
        Err(e) => e,
    };

    match err {
        AdapterError::ConflictingPciDeviceIommuRoute {
            existing_unit_id,
            resolved_unit_id,
            ..
        } => {
            assert_eq!(existing_unit_id, 99);
            assert_eq!(resolved_unit_id, 1);
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn capacity_exceeded() {
    let body = iort_smmu_and_rc(0x9000_0000);
    let (facp, madt, mcfg, iort, rsdt, rsdp, auth) = decode_r6(&body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    // Two devices, MAX_DEVICES=1
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(5)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap(),
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    for (dev, so) in [(1u8, 2u64), (2u8, 3u64)] {
        b.add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x8086),
            device_id: Some(0x1000),
            revision: Some(0),
            locator: PciLocation::try_new(0, 0, dev, 0).unwrap().locator(),
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: so,
            },
        }))
        .unwrap();
    }
    let base = b.finalize().unwrap();

    let err = match resolve_acpi_pci_device_iommu::<
        32,
        64,
        8,
        256,
        512,
        256,
        0,
        0,
        0,
        1,
        16,
        32,
        16,
        256,
    >(
        FragmentId::new(2),
        &base,
        &catalogue,
        &r6,
        &r7,
        &auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    ) {
        Ok(_) => panic!("expected capacity error"),
        Err(e) => e,
    };
    assert_eq!(err, AdapterError::PciDeviceRoutingCapacityExceeded);
}

#[test]
fn atomic_failure_does_not_partial_emit() {
    // Conflicting base route fails atomically.
    let body = iort_smmu_and_rc(0x9000_0000);
    let (facp, madt, mcfg, iort, rsdt, rsdp, auth) = decode_r6(&body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(6)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap(),
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    let iommu = b
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 7,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: false,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 2,
            },
        }))
        .unwrap();
    let device = b
        .add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x8086),
            device_id: Some(0x1000),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: 3,
            },
        }))
        .unwrap();
    b.add_relation(Relation {
        kind: RelationKind::ManagedByIommu,
        source: device,
        target: iommu,
        flags: 0,
    })
    .unwrap();
    let base = b.finalize().unwrap();

    let err = resolve_acpi_pci_device_iommu::<32, 64, 8, 256, 512, 256, 0, 0, 0, 8, 16, 32, 16, 256>(
        FragmentId::new(2),
        &base,
        &catalogue,
        &r6,
        &r7,
        &auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    );
    assert!(err.is_err());
    // Base graph remains unchanged (immutability by ownership).
    assert_eq!(base.node_count(), 3);
}
