#![allow(clippy::err_expect)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]
#![allow(clippy::bool_assert_comparison)]
//! ACPI per-device PCI IOMMU routing tests (P2-R8-A / R8D).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiPciDeviceRoutingConfig, AcpiSemanticConfig, AdapterError,
    AdapterFragmentBuilder, AdapterInput, AdapterRelationKind, CompositionConflictPolicy,
    FragmentCompositionInput, FragmentId, InterruptTimerMode, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, PciBarEvidenceMode, PciCapabilityDiscovery,
    PciConfigAccess, PciConfigLayout, PciConfigRequest, PciDeviceRoutingMode, PciDmaMode,
    PciEnumerationConfig, PciEnumerationMode, PciExtendedCapabilityDiscovery, PciIommuInheritance,
    PciLocation, PciRequesterId, Result, SourceOrderKey, compose_fragments, decode_acpi_semantics,
    discover_acpi_tables, empty_pci_enumeration_output, enumerate_pci_semantics, merge_fragment,
    pci_host_bus_id, resolve_acpi_pci_device_iommu,
};
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass,
};
use crate::platform::node::{BusNode, DeviceNode};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
    RelationKind,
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

/// id_count is N-1. full: 0xFF (256 RIDs), single: 0 (exactly RID 0).
fn iort_body(smmu_base: u64, id_count: u32, input_base: u32) -> Vec<u8> {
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
    rc[36..40].copy_from_slice(&input_base.to_le_bytes());
    rc[40..44].copy_from_slice(&id_count.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes());
    rc[48..52].copy_from_slice(&48u32.to_le_bytes());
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

fn base_with(loc: PciLocation) -> PlatformGraph<32, 64> {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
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

fn run_iort(
    id_count: u32,
    input_base: u32,
    loc: PciLocation,
) -> crate::platform::adapters::PciDeviceRoutingOutput<32> {
    let body = iort_body(0x9000_0000, id_count, input_base);
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0());
    let iort = make_table(b"IORT", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = authority();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();
    let base = base_from_r6_with_device(&r6, loc);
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
    .unwrap()
}

#[test]
fn iort_direct_rid_to_smmuv3() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let out = run_iort(0xFF, 0, loc);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert!(out.decoder_report().iommu_relations_emitted >= 1);
}

#[test]
fn iort_id_count_zero_single_rid() {
    // Only RID 0 is mapped; device at 0:0.1.0 has RID = 0x0008 → unmapped.
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let out = run_iort(0, 0, loc);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert_eq!(out.decoder_report().devices_unmapped, 1);
}

#[test]
fn iort_exact_rid_zero_mapped() {
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let out = run_iort(0, 0, loc);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn iort_last_rid_included() {
    // bus0 full: last RID is 0x00FF (bus0, dev31, fn7)
    let loc = PciLocation::try_new(0, 0, 31, 7).unwrap();
    let out = run_iort(0xFF, 0, loc);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn iort_mapping_gap_unmapped() {
    // Map only RID 0..4 (id_count=3), device at high BDF unmapped.
    let loc = PciLocation::try_new(0, 0, 5, 0).unwrap();
    let out = run_iort(3, 0, loc);
    assert_eq!(out.decoder_report().devices_unmapped, 1);
}

#[test]
fn no_iort_defers_all_devices() {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0());
    let mut rsdt_body = Vec::new();
    for addr in [0x2000u32, 0x3000, 0x4000] {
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
    let auth = authority();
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
            &base_with(loc),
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
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().devices_resolved, 0);
}

#[test]
fn riscv_defers_per_device() {
    // RISC-V path does not resolve per-device IOMMU in this block.
    let body = iort_body(0x9000_0000, 0xFF, 0);
    // Use X86/AArch64 fixture path but config RiscV64 after R6 with Disabled DMA
    // (IORT on RISC-V would architecture-mismatch under Foundational).
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0());
    let iort = make_table(b"IORT", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    // Decode as AArch64 Foundational so R6 succeeds; routing config is RiscV64.
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = authority();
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
            &base_with(loc),
            &catalogue,
            &r6,
            &r7,
            &auth,
            AcpiPciDeviceRoutingConfig::new(
                ArchitectureClass::RiscV64,
                PciDeviceRoutingMode::ResolveKnownDevices,
            ),
        )
        .unwrap();
    assert_eq!(out.decoder_report().devices_deferred, 1);
}

#[test]
fn iort_records_counted_once_for_many_devices() {
    // 1 mapping staged once; 1 device vs 16 devices must keep same routing_records_observed.
    let body = iort_body(0x9000_0000, 0xFF, 0);
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0());
    let iort = make_table(b"IORT", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = authority();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();

    let base1 = base_from_r6_with_device(&r6, PciLocation::try_new(0, 0, 1, 0).unwrap());
    let out1 =
        resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 0, 0, 0, 32, 32, 64, 16, 256>(
            FragmentId::new(2),
            &base1,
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

    // R6 composed once, then 16 device nodes merged.
    let empty = PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(20))
        .unwrap()
        .finalize()
        .unwrap();
    let r6_merged = merge_fragment::<256, 512, 256, 512, 256, 512>(
        &empty,
        r6.adapter().fragment(),
        GraphId::new(21),
    )
    .unwrap();
    let mut dev_b = AdapterFragmentBuilder::<32, 4>::try_new(
        FragmentId::new(53),
        FirmwareSource::PciEnumeration,
        1,
    )
    .unwrap();
    for d in 0..16u8 {
        dev_b
            .add_node(PlatformNode::Device(DeviceNode {
                class: DeviceClass::Network,
                vendor_id: Some(0x8086),
                device_id: Some(0x1000),
                revision: Some(0),
                locator: PciLocation::try_new(0, 0, d, 0).unwrap().locator(),
                capabilities: DeviceCapabilities::from_bits(0),
                provenance: Provenance {
                    source: FirmwareSource::PciEnumeration,
                    source_instance: 1,
                    source_object: u64::from(d) + 2,
                },
            }))
            .unwrap();
    }
    let dev_frag = dev_b.finalize().unwrap();
    let base16 =
        merge_fragment::<256, 512, 32, 4, 256, 512>(r6_merged.graph(), &dev_frag, GraphId::new(22))
            .unwrap()
            .graph()
            .clone();
    let out16 =
        resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 0, 0, 0, 32, 32, 64, 16, 256>(
            FragmentId::new(3),
            &base16,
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

    assert_eq!(
        out1.decoder_report().routing_records_observed,
        out16.decoder_report().routing_records_observed
    );
    assert_eq!(out1.decoder_report().routing_records_observed, 1);
    assert_eq!(out1.decoder_report().devices_resolved, 1);
    assert_eq!(out16.decoder_report().devices_resolved, 16);
    assert!(out16.decoder_report().device_route_evaluations >= 16);
}

#[test]
fn iort_translated_id_overflow_errors() {
    // output_base near u32::MAX with non-zero rid causes overflow.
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
    let mut rc = vec![0u8; 56];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&56u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&1u32.to_le_bytes());
    rc[12..16].copy_from_slice(&36u32.to_le_bytes());
    rc[36..40].copy_from_slice(&0u32.to_le_bytes()); // input_base
    rc[40..44].copy_from_slice(&0xFFu32.to_le_bytes()); // id_count
    rc[44..48].copy_from_slice(&0xFFFF_FFF8u32.to_le_bytes()); // output_base
    rc[48..52].copy_from_slice(&48u32.to_le_bytes()); // output ref = smmu
    body.extend_from_slice(&rc);

    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0());
    let iort = make_table(b"IORT", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = authority();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();
    // RID for 0:0.1.0 = 0x0008 ? output = 0xFFFF_FFF0 + 8 overflows.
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
        &base_with(PciLocation::try_new(0, 0, 1, 0).unwrap()),
        &catalogue,
        &r6,
        &r7,
        &auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    ) {
        Ok(_) => panic!("expected overflow error"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::UnsupportedIortDeviceRoute { .. }
    ));
}

#[test]
fn disabled_mode_zero_output() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let body = iort_body(0x9000_0000, 0xFF, 0);
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0());
    let iort = make_table(b"IORT", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = authority();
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
            &base_with(loc),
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
    assert_eq!(*out.decoder_report(), Default::default());
}

// ---------------------------------------------------------------------------
// X86 DMAR / IVRS matrix (P2-R8D)
// ---------------------------------------------------------------------------

const VTD_BASE: u64 = 0xFED9_0000;
const VTD_BASE2: u64 = 0xFEDA_0000;
const AMD_BASE: u64 = 0xF000_0000;
const AMD_BASE2: u64 = 0xF100_0000;
const ECAM_BASE: u64 = 0xE000_0000;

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

fn mcfg_x86() -> Vec<u8> {
    let mut b = vec![0u8; 8];
    let mut a = [0u8; 16];
    a[0..8].copy_from_slice(&ECAM_BASE.to_le_bytes());
    a[10] = 0;
    a[11] = 0xFF;
    b.extend_from_slice(&a);
    b
}

fn dmar_prefix(haw: u8, flags: u8) -> Vec<u8> {
    let mut b = vec![0u8; 12];
    b[0] = haw;
    b[1] = flags;
    b
}

fn drhd(flags: u8, segment: u16, base: u64, scopes: &[u8]) -> Vec<u8> {
    let len = 16 + scopes.len();
    let mut s = vec![0u8; len];
    s[0..2].copy_from_slice(&0u16.to_le_bytes());
    s[2..4].copy_from_slice(&(len as u16).to_le_bytes());
    s[4] = flags;
    s[6..8].copy_from_slice(&segment.to_le_bytes());
    s[8..16].copy_from_slice(&base.to_le_bytes());
    s[16..].copy_from_slice(scopes);
    s
}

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

fn scope_typed(stype: u8, path: &[(u8, u8)]) -> Vec<u8> {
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

fn vtd_auth2(
    seg0: u16,
    b0: u64,
    id0: u32,
    seg1: u16,
    b1: u64,
    id1: u32,
) -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    for (seg, base, id) in [(seg0, b0, id0), (seg1, b1, id1)] {
        m.try_insert(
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
    m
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

fn amd_auth2(b0: u64, id0: u32, b1: u64, id1: u32) -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    for (base, id) in [(b0, id0), (b1, id1)] {
        m.try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: base,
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
    m
}

fn ivrs_prefix() -> Vec<u8> {
    vec![0u8; 12]
}

fn ivhd10(segment: u16, base: u64, entries: &[u8]) -> Vec<u8> {
    let len = 24 + entries.len();
    let mut s = vec![0u8; len];
    s[0] = 0x10;
    s[2..4].copy_from_slice(&(len as u16).to_le_bytes());
    s[8..16].copy_from_slice(&base.to_le_bytes());
    s[16..18].copy_from_slice(&segment.to_le_bytes());
    s[24..].copy_from_slice(entries);
    s
}

fn entry4(etype: u8, device_id: u16) -> [u8; 4] {
    let mut e = [0u8; 4];
    e[0] = etype;
    e[1..3].copy_from_slice(&device_id.to_le_bytes());
    e
}

fn entry8(etype: u8, device_id: u16) -> [u8; 8] {
    let mut e = [0u8; 8];
    e[0] = etype;
    e[1..3].copy_from_slice(&device_id.to_le_bytes());
    e
}

fn entry_hid(uid: &[u8]) -> Vec<u8> {
    let mut e = vec![0u8; 22 + uid.len()];
    e[0] = 0xF0;
    e[21] = uid.len() as u8;
    e[22..].copy_from_slice(uid);
    e
}

fn rid(loc: PciLocation) -> u16 {
    PciRequesterId::from_location(loc).value()
}

type AcpiR6 = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::AcpiSemanticReport,
>;
type PciR7 = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::PciEnumerationReport,
>;
type RouteOut = crate::platform::adapters::PciDeviceRoutingOutput<32>;

struct SynthCfg {
    entries: Vec<(PciLocation, [u8; 256])>,
}
impl SynthCfg {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
    fn put(&mut self, loc: PciLocation, page: [u8; 256]) {
        self.entries.push((loc, page));
    }
}
impl PciConfigAccess for SynthCfg {
    fn read(
        &self,
        request: PciConfigRequest,
        buffer: &mut [u8],
    ) -> core::result::Result<(), AdapterError> {
        let off = request.offset() as usize;
        for (loc, page) in &self.entries {
            if *loc == request.location() {
                buffer.copy_from_slice(&page[off..off + buffer.len()]);
                return Ok(());
            }
        }
        buffer.fill(0xFF);
        Ok(())
    }
}

fn endpoint_cfg(vendor: u16, device: u16) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&vendor.to_le_bytes());
    p[2..4].copy_from_slice(&device.to_le_bytes());
    p[0x0E] = 0x00;
    p[11] = 0x02;
    p
}

fn bridge_cfg(vendor: u16, device: u16, pri: u8, sec: u8, sub: u8) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&vendor.to_le_bytes());
    p[2..4].copy_from_slice(&device.to_le_bytes());
    p[0x0E] = 0x01;
    p[10] = 0x04;
    p[11] = 0x06;
    p[0x18] = pri;
    p[0x19] = sec;
    p[0x1A] = sub;
    p
}

fn unsupported_header_cfg() -> [u8; 256] {
    let mut p = endpoint_cfg(0x8086, 0x1000);
    p[0x0E] = 0x02; // CardBus / unsupported
    p
}

/// Build X86 catalogue tables + decode R6 for DMAR or IVRS body.
fn decode_x86_r6(
    iommu_sig: &[u8; 4],
    iommu_body: &[u8],
    auth: &IommuSemanticAuthorityMap<16>,
) -> (
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    [u8; 20],
    AcpiR6,
) {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mcfg = make_table(b"MCFG", &mcfg_x86());
    let iommu = make_table(iommu_sig, iommu_body);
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
                bytes: &iommu,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x55, &rsdp),
        &space,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        AcpiSemanticConfig::try_new(
            ArchitectureClass::X86_64,
            0,
            InterruptTimerMode::Disabled,
            PciDmaMode::Foundational,
        )
        .unwrap(),
        auth,
    )
    .unwrap();
    (facp, madt, mcfg, iommu, rsdt, rsdp, r6)
}

fn merge_r6_device(r6: &AcpiR6, loc: PciLocation) -> PlatformGraph<256, 512> {
    base_from_r6_with_device(r6, loc)
}

fn merge_r6_devices(r6: &AcpiR6, locs: &[PciLocation]) -> PlatformGraph<256, 512> {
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
    let mut dev_b = AdapterFragmentBuilder::<32, 4>::try_new(
        FragmentId::new(50),
        FirmwareSource::PciEnumeration,
        1,
    )
    .unwrap();
    for (i, loc) in locs.iter().enumerate() {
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
                    source_object: 100 + i as u64,
                },
            }))
            .unwrap();
    }
    let dev_frag = dev_b.finalize().unwrap();
    merge_fragment::<256, 512, 32, 4, 256, 512>(r6_merged.graph(), &dev_frag, GraphId::new(3))
        .unwrap()
        .graph()
        .clone()
}

fn resolve_x86(
    base: &PlatformGraph<256, 512>,
    facp: &[u8],
    madt: &[u8],
    mcfg: &[u8],
    iommu: &[u8],
    rsdt: &[u8],
    rsdp: &[u8; 20],
    r6: &AcpiR6,
    r7: &crate::platform::adapters::SemanticAdapterOutput<
        0,
        0,
        0,
        crate::platform::adapters::PciEnumerationReport,
    >,
    auth: &IommuSemanticAuthorityMap<16>,
) -> core::result::Result<RouteOut, AdapterError> {
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: rsdt,
            },
            Region {
                base: 0x2000,
                bytes: facp,
            },
            Region {
                base: 0x3000,
                bytes: madt,
            },
            Region {
                base: 0x4000,
                bytes: mcfg,
            },
            Region {
                base: 0x5000,
                bytes: iommu,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x55, rsdp),
        &space,
    )?;
    resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 0, 0, 0, 8, 16, 32, 16, 256>(
        FragmentId::new(2),
        base,
        &catalogue,
        r6,
        r7,
        auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::X86_64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    )
}

fn resolve_x86_r7(
    base: &PlatformGraph<256, 512>,
    facp: &[u8],
    madt: &[u8],
    mcfg: &[u8],
    iommu: &[u8],
    rsdt: &[u8],
    rsdp: &[u8; 20],
    r6: &AcpiR6,
    r7: &PciR7,
    auth: &IommuSemanticAuthorityMap<16>,
) -> core::result::Result<RouteOut, AdapterError> {
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: rsdt,
            },
            Region {
                base: 0x2000,
                bytes: facp,
            },
            Region {
                base: 0x3000,
                bytes: madt,
            },
            Region {
                base: 0x4000,
                bytes: mcfg,
            },
            Region {
                base: 0x5000,
                bytes: iommu,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x55, rsdp),
        &space,
    )?;
    resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 256, 512, 256, 8, 16, 32, 16, 256>(
        FragmentId::new(2),
        base,
        &catalogue,
        r6,
        r7,
        auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::X86_64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    )
}

fn r6_graph(r6: &AcpiR6) -> PlatformGraph<256, 512> {
    let empty = PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(10))
        .unwrap()
        .finalize()
        .unwrap();
    merge_fragment::<256, 512, 256, 512, 256, 512>(
        &empty,
        r6.adapter().fragment(),
        GraphId::new(11),
    )
    .unwrap()
    .graph()
    .clone()
}

fn enumerate_on(base: &PlatformGraph<256, 512>, cfg: &SynthCfg) -> PciR7 {
    enumerate_pci_semantics::<256, 512, 256, 512, 256, 4, 16, 32, 32, 32, 0, _>(
        FragmentId::new(20),
        base,
        cfg,
        PciEnumerationConfig::try_new(
            1,
            PciEnumerationMode::ReadOnlyConfiguredSnapshot,
            PciBarEvidenceMode::AssignedOnly,
            PciCapabilityDiscovery::Disabled,
            PciIommuInheritance::Disabled,
            PciExtendedCapabilityDiscovery::Disabled,
        )
        .unwrap(),
    )
    .expect("pci enum")
}

fn compose_r7(base: &PlatformGraph<256, 512>, r7: &PciR7) -> PlatformGraph<256, 512> {
    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        r7.adapter().fragment(),
    )];
    compose_fragments::<256, 512, 256, 512, 256, 512, 1>(
        base,
        &inputs,
        GraphId::new(12),
        CompositionConflictPolicy::Reject,
    )
    .unwrap()
    .graph()
    .clone()
}

fn run_dmar_include(
    body: &[u8],
    auth: &IommuSemanticAuthorityMap<16>,
    locs: &[PciLocation],
) -> RouteOut {
    let (facp, madt, mcfg, dmar, rsdt, rsdp, r6) = decode_x86_r6(b"DMAR", body, auth);
    let base = merge_r6_devices(&r6, locs);
    let r7 = empty_r7();
    resolve_x86(
        &base, &facp, &madt, &mcfg, &dmar, &rsdt, &rsdp, &r6, &r7, auth,
    )
    .unwrap()
}

fn run_dmar_with_cfg(
    body: &[u8],
    auth: &IommuSemanticAuthorityMap<16>,
    cfg: &SynthCfg,
) -> RouteOut {
    let (facp, madt, mcfg, dmar, rsdt, rsdp, r6) = decode_x86_r6(b"DMAR", body, auth);
    let base_r6 = r6_graph(&r6);
    let r7 = enumerate_on(&base_r6, cfg);
    let base = compose_r7(&base_r6, &r7);
    resolve_x86_r7(
        &base, &facp, &madt, &mcfg, &dmar, &rsdt, &rsdp, &r6, &r7, auth,
    )
    .unwrap()
}

fn try_dmar_include(
    body: &[u8],
    auth: &IommuSemanticAuthorityMap<16>,
    locs: &[PciLocation],
) -> core::result::Result<RouteOut, AdapterError> {
    let (facp, madt, mcfg, dmar, rsdt, rsdp, r6) = decode_x86_r6(b"DMAR", body, auth);
    let base = merge_r6_devices(&r6, locs);
    let r7 = empty_r7();
    resolve_x86(
        &base, &facp, &madt, &mcfg, &dmar, &rsdt, &rsdp, &r6, &r7, auth,
    )
}

fn run_ivrs(body: &[u8], auth: &IommuSemanticAuthorityMap<16>, locs: &[PciLocation]) -> RouteOut {
    let (facp, madt, mcfg, ivrs, rsdt, rsdp, r6) = decode_x86_r6(b"IVRS", body, auth);
    let base = merge_r6_devices(&r6, locs);
    let r7 = empty_r7();
    resolve_x86(
        &base, &facp, &madt, &mcfg, &ivrs, &rsdt, &rsdp, &r6, &r7, auth,
    )
    .unwrap()
}

fn try_ivrs(
    body: &[u8],
    auth: &IommuSemanticAuthorityMap<16>,
    locs: &[PciLocation],
) -> core::result::Result<RouteOut, AdapterError> {
    let (facp, madt, mcfg, ivrs, rsdt, rsdp, r6) = decode_x86_r6(b"IVRS", body, auth);
    let base = merge_r6_devices(&r6, locs);
    let r7 = empty_r7();
    resolve_x86(
        &base, &facp, &madt, &mcfg, &ivrs, &rsdt, &rsdp, &r6, &r7, auth,
    )
}

// ---- DMAR tests ----

#[test]
fn dmar_endpoint_scope_accepts_endpoint() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert!(out.decoder_report().iommu_relations_emitted >= 1);
    assert!(out.decoder_report().firmware_evidence_relations_emitted >= 1);
    assert_eq!(out.adapter().fragment().node_count(), 0);
}

#[test]
fn dmar_endpoint_scope_rejects_configured_bridge() {
    let loc = PciLocation::try_new(0, 0, 2, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(2, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, bridge_cfg(0x8086, 0x1901, 0, 1, 1));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert!(out.decoder_report().routing_records_deferred >= 1);
}

#[test]
fn dmar_endpoint_scope_rejects_unconfigured_bridge() {
    let loc = PciLocation::try_new(0, 0, 3, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(3, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    // Header type 1, secondary bus still 0 (unconfigured).
    cfg.put(loc, bridge_cfg(0x8086, 0x1901, 0, 0, 0));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert!(out.decoder_report().routing_records_deferred >= 1);
}

#[test]
fn dmar_endpoint_scope_defers_unsupported_header() {
    let loc = PciLocation::try_new(0, 0, 4, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(4, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, unsupported_header_cfg());
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert!(out.decoder_report().routing_records_deferred >= 1);
}

#[test]
fn dmar_include_all() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, VTD_BASE, &[]));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let out = run_dmar_include(&body, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert!(out.decoder_report().iommu_relations_emitted >= 1);
}

#[test]
fn dmar_explicit_scope_overrides_include_all() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, VTD_BASE, &[])); // unit 1 include-all
    body.extend_from_slice(&drhd(0, 0, VTD_BASE2, &scope)); // unit 2 explicit
    let auth = vtd_auth2(0, VTD_BASE, 1, 0, VTD_BASE2, 2);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    // Unit 2 evidence: only one ManagedByIommu.
    assert_eq!(out.decoder_report().iommu_relations_emitted, 1);
    // Confirm external target is unit 2 by inspecting fragment relations.
    let unit2 = crate::platform::SemanticKey::Iommu { unit_id: 2 };
    let has_unit2 = out
        .adapter()
        .fragment()
        .iter_relations()
        .any(|r| matches!(r.target, crate::platform::adapters::FragmentEndpoint::External(k) if k == unit2));
    assert!(has_unit2, "explicit scope must route to unit 2");
}

#[test]
fn dmar_duplicate_include_all_rejected() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, VTD_BASE, &[]));
    body.extend_from_slice(&drhd(1, 0, VTD_BASE2, &[]));
    let auth = vtd_auth2(0, VTD_BASE, 1, 0, VTD_BASE2, 2);
    let err = match try_dmar_include(&body, &auth, &[loc]) {
        Ok(_) => panic!("expected MultipleDmarIncludeAllUnits"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::MultipleDmarIncludeAllUnits { segment: 0 }
    ));
}

#[test]
fn dmar_conflicting_endpoint_scopes() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    body.extend_from_slice(&drhd(0, 0, VTD_BASE2, &scope));
    let auth = vtd_auth2(0, VTD_BASE, 1, 0, VTD_BASE2, 2);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let (facp, madt, mcfg, dmar, rsdt, rsdp, r6) = decode_x86_r6(b"DMAR", &body, &auth);
    let base_r6 = r6_graph(&r6);
    let r7 = enumerate_on(&base_r6, &cfg);
    let base = compose_r7(&base_r6, &r7);
    let err = match resolve_x86_r7(
        &base, &facp, &madt, &mcfg, &dmar, &rsdt, &rsdp, &r6, &r7, &auth,
    ) {
        Ok(_) => panic!("expected ConflictingPciDeviceIommuRoute"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::ConflictingPciDeviceIommuRoute { .. }
    ));
}

#[test]
fn dmar_duplicate_identical_scope_reuses_evidence() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0)]);
    // Two identical endpoint scopes under the same DRHD (concatenated).
    let mut scopes = scope.clone();
    scopes.extend_from_slice(&scope);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scopes));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert_eq!(out.decoder_report().iommu_relations_emitted, 1);
    assert!(out.decoder_report().routing_records_supported >= 2);
}

#[test]
fn dmar_bridge_scope_deferred() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_typed(2, &[(1, 0)]); // bridge scope type
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let out = run_dmar_include(&body, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert!(out.decoder_report().routing_records_deferred >= 1);
    assert_eq!(out.decoder_report().devices_unmapped, 1);
}

#[test]
fn dmar_ioapic_scope_deferred() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_typed(3, &[(0, 0)]); // IOAPIC
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let out = run_dmar_include(&body, &auth, &[loc]);
    assert!(out.decoder_report().routing_records_deferred >= 1);
    assert_eq!(out.decoder_report().devices_resolved, 0);
}

#[test]
fn dmar_hpet_scope_deferred() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_typed(4, &[(0, 0)]); // HPET
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let out = run_dmar_include(&body, &auth, &[loc]);
    assert!(out.decoder_report().routing_records_deferred >= 1);
    assert_eq!(out.decoder_report().devices_resolved, 0);
}

#[test]
fn dmar_odd_path_rejected() {
    // Scope length 7 → path of 1 byte (odd) rejected by R6 (and R8).
    let mut body = dmar_prefix(39, 0);
    let mut scope = vec![0u8; 7];
    scope[0] = 1;
    scope[1] = 7;
    scope[5] = 0;
    scope[6] = 1;
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mcfg = make_table(b"MCFG", &mcfg_x86());
    let dmar = make_table(b"DMAR", &body);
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
                bytes: &dmar,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x55, &rsdp),
        &space,
    )
    .unwrap();
    let err = match decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        AcpiSemanticConfig::try_new(
            ArchitectureClass::X86_64,
            0,
            InterruptTimerMode::Disabled,
            PciDmaMode::Foundational,
        )
        .unwrap(),
        &auth,
    ) {
        Ok(_) => panic!("expected InvalidAcpiDmarDeviceScope"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiDmarDeviceScope { .. }
    ));
}

#[test]
fn dmar_records_counted_once() {
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, VTD_BASE, &[]));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let loc1 = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let out1 = run_dmar_include(&body, &auth, &[loc1]);
    let mut locs8 = Vec::new();
    for d in 0..8u8 {
        locs8.push(PciLocation::try_new(0, 0, d, 0).unwrap());
    }
    let out8 = run_dmar_include(&body, &auth, &locs8);
    // INCLUDE_ALL is not a device-scope record; observed structural records
    // stay independent of the number of devices resolved.
    assert_eq!(out1.decoder_report().devices_resolved, 1);
    assert_eq!(out8.decoder_report().devices_resolved, 8);
    assert_eq!(
        out1.decoder_report().routing_records_observed,
        out8.decoder_report().routing_records_observed
    );
}

#[test]
fn dmar_atomic_failure() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    body.extend_from_slice(&drhd(0, 0, VTD_BASE2, &scope));
    let auth = vtd_auth2(0, VTD_BASE, 1, 0, VTD_BASE2, 2);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let (facp, madt, mcfg, dmar, rsdt, rsdp, r6) = decode_x86_r6(b"DMAR", &body, &auth);
    let base_r6 = r6_graph(&r6);
    let r7 = enumerate_on(&base_r6, &cfg);
    let base = compose_r7(&base_r6, &r7);
    let nodes_before = base.node_count();
    let rels_before = base.relation_count();
    let err = resolve_x86_r7(
        &base, &facp, &madt, &mcfg, &dmar, &rsdt, &rsdp, &r6, &r7, &auth,
    );
    assert!(err.is_err());
    assert_eq!(base.node_count(), nodes_before);
    assert_eq!(base.relation_count(), rels_before);
    assert!(r6.adapter().fragment().node_count() > 0);
}

#[test]
fn dmar_nested_path() {
    // Bridge 00:01.0 → secondary bus 1, endpoint 01:00.0 via path [(1,0),(0,0)].
    let bridge = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let ep = PciLocation::try_new(0, 1, 0, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0), (0, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(bridge, bridge_cfg(0x8086, 0x1901, 0, 1, 1));
    cfg.put(ep, endpoint_cfg(0x10EC, 0x8168));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert!(out.decoder_report().iommu_relations_emitted >= 1);
    assert_eq!(out.adapter().fragment().node_count(), 0);
}

#[test]
fn dmar_maximum_path_length() {
    // Structural hop ceiling is (255-6)/2 — not an arbitrary depth-16 limit.
    assert_eq!(
        crate::platform::adapters::MAX_DMAR_PATH_HOPS,
        (255 - 6) / 2
    );
    let hops: Vec<(u8, u8)> = (0..crate::platform::adapters::MAX_DMAR_PATH_HOPS)
        .map(|_| (1u8, 0u8))
        .collect();
    let scope = scope_endpoint(0, 0, &hops);
    assert_eq!(scope[1] as usize, 6 + hops.len() * 2);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    // Without a full bridge chain the path defers; it must not fail for length.
    let mut cfg = SynthCfg::new();
    cfg.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        endpoint_cfg(0x8086, 0x1000),
    );
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert!(out.decoder_report().routing_records_deferred >= 1);
}

#[test]
fn dmar_path_above_sixteen_hops() {
    // Seventeen hops exceeds the historical false limit of 16 and must remain
    // structurally valid (defer when intermediate bridges are absent).
    let hops: Vec<(u8, u8)> = (0..17).map(|i| ((i as u8) % 32, 0u8)).collect();
    let scope = scope_endpoint(0, 0, &hops);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        endpoint_cfg(0x8086, 0x1000),
    );
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert!(out.decoder_report().routing_records_deferred >= 1);
    assert_eq!(out.decoder_report().devices_resolved, 0);
}

#[test]
fn dmar_missing_endpoint_deferred() {
    // Scope names BDF 00:05.0 which is absent from R7 — final hop is deferred.
    let present = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(5, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(present, endpoint_cfg(0x8086, 0x1000));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert!(out.decoder_report().routing_records_deferred >= 1);
}

#[test]
fn dmar_configured_bridge_endpoint_deferred() {
    // Endpoint-scope with final hop = configured Type-1 bridge → deferred.
    let loc = PciLocation::try_new(0, 0, 2, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(2, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, bridge_cfg(0x8086, 0x1901, 0, 1, 1));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert!(out.decoder_report().routing_records_deferred >= 1);
}

#[test]
fn dmar_unconfigured_bridge_endpoint_deferred() {
    // Header type 1 with secondary bus still 0 — still a bridge, not an endpoint.
    let loc = PciLocation::try_new(0, 0, 3, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(3, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, bridge_cfg(0x8086, 0x1901, 0, 0, 0));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert!(out.decoder_report().routing_records_deferred >= 1);
}

#[test]
fn dmar_scope_evidence_relation() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert!(out.decoder_report().firmware_evidence_relations_emitted >= 1);
    assert!(
        out.adapter()
            .fragment()
            .iter_relations()
            .any(|r| r.kind == AdapterRelationKind::DescribedByFirmware),
        "scope evidence must emit DescribedByFirmware"
    );
    assert_eq!(out.adapter().fragment().node_count(), 0);
}

// ---- IVRS tests ----

fn ivrs_body_select(device_id: u16) -> Vec<u8> {
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entry4(0x02, device_id)));
    b
}

#[test]
fn ivrs_select() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let body = ivrs_body_select(rid(loc));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&body, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert!(out.decoder_report().iommu_relations_emitted >= 1);
}

#[test]
fn ivrs_extended_select() {
    let loc = PciLocation::try_new(0, 0, 2, 0).unwrap();
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entry8(0x46, rid(loc))));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn ivrs_range() {
    let loc = PciLocation::try_new(0, 0, 5, 0).unwrap();
    let start = rid(PciLocation::try_new(0, 0, 1, 0).unwrap());
    let end = rid(PciLocation::try_new(0, 0, 8, 0).unwrap());
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(0x03, start));
    entries.extend_from_slice(&entry4(0x04, end));
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn ivrs_extended_range() {
    let loc = PciLocation::try_new(0, 0, 3, 0).unwrap();
    let start = rid(PciLocation::try_new(0, 0, 1, 0).unwrap());
    let end = rid(PciLocation::try_new(0, 0, 7, 0).unwrap());
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry8(0x47, start));
    entries.extend_from_slice(&entry4(0x04, end));
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn ivrs_first_boundary() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let start = rid(loc);
    let end = rid(PciLocation::try_new(0, 0, 4, 0).unwrap());
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(0x03, start));
    entries.extend_from_slice(&entry4(0x04, end));
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn ivrs_last_boundary() {
    let loc = PciLocation::try_new(0, 0, 4, 0).unwrap();
    let start = rid(PciLocation::try_new(0, 0, 1, 0).unwrap());
    let end = rid(loc);
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(0x03, start));
    entries.extend_from_slice(&entry4(0x04, end));
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn ivrs_range_end_without_start() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entry4(0x04, rid(loc))));
    let auth = amd_auth(0, AMD_BASE, 1);
    let err = match try_ivrs(&b, &auth, &[loc]) {
        Ok(_) => panic!("expected InvalidIvrsDeviceRange"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::InvalidIvrsDeviceRange { .. }));
}

#[test]
fn ivrs_unclosed_range() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entry4(0x03, rid(loc))));
    let auth = amd_auth(0, AMD_BASE, 1);
    let err = match try_ivrs(&b, &auth, &[loc]) {
        Ok(_) => panic!("expected InvalidIvrsDeviceRange"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::InvalidIvrsDeviceRange { .. }));
}

#[test]
fn ivrs_nested_range() {
    let loc = PciLocation::try_new(0, 0, 2, 0).unwrap();
    // Outer 1..=8, nested 2..=4 same unit → reject.
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(
        0x03,
        rid(PciLocation::try_new(0, 0, 1, 0).unwrap()),
    ));
    entries.extend_from_slice(&entry4(
        0x04,
        rid(PciLocation::try_new(0, 0, 8, 0).unwrap()),
    ));
    entries.extend_from_slice(&entry4(
        0x03,
        rid(PciLocation::try_new(0, 0, 2, 0).unwrap()),
    ));
    entries.extend_from_slice(&entry4(
        0x04,
        rid(PciLocation::try_new(0, 0, 4, 0).unwrap()),
    ));
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let err = match try_ivrs(&b, &auth, &[loc]) {
        Ok(_) => panic!("expected InvalidIvrsDeviceRange"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::InvalidIvrsDeviceRange { .. }));
}

#[test]
fn ivrs_same_unit_overlap() {
    // Identical SELECT twice for same unit: reuse (not nested).
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(0x02, rid(loc)));
    entries.extend_from_slice(&entry4(0x02, rid(loc)));
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert_eq!(out.decoder_report().iommu_relations_emitted, 1);
}

#[test]
fn ivrs_different_unit_overlap() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entry4(0x02, rid(loc))));
    b.extend_from_slice(&ivhd10(0, AMD_BASE2, &entry4(0x02, rid(loc))));
    let auth = amd_auth2(AMD_BASE, 1, AMD_BASE2, 2);
    let err = match try_ivrs(&b, &auth, &[loc]) {
        Ok(_) => panic!("expected overlap rejection"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidIvrsDeviceRange { .. }
            | AdapterError::ConflictingPciDeviceIommuRoute { .. }
    ));
}

#[test]
fn ivrs_alias_deferred() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entry8(0x43, rid(loc))));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert!(out.decoder_report().routing_records_deferred >= 1);
    assert_eq!(out.decoder_report().devices_resolved, 0);
}

#[test]
fn ivrs_special_deferred() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entry8(0x48, rid(loc))));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert!(out.decoder_report().routing_records_deferred >= 1);
    assert_eq!(out.decoder_report().devices_resolved, 0);
}

#[test]
fn ivrs_hid_deferred() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let hid = entry_hid(&[1, 2, 3, 4]);
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &hid));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    assert!(out.decoder_report().routing_records_deferred >= 1);
    assert_eq!(out.decoder_report().devices_resolved, 0);
}

#[test]
fn ivrs_entry_evidence() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let body = ivrs_body_select(rid(loc));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&body, &auth, &[loc]);
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert!(out.decoder_report().firmware_evidence_relations_emitted >= 1);
    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert!(out.adapter().fragment().relation_count() >= 2); // ManagedBy + DescribedBy
}

#[test]
fn ivrs_records_counted_once() {
    let start = rid(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let end = rid(PciLocation::try_new(0, 0, 31, 0).unwrap());
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(0x03, start));
    entries.extend_from_slice(&entry4(0x04, end));
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let loc1 = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let out1 = run_ivrs(&body, &auth, &[loc1]);
    let mut locs = Vec::new();
    for d in 0..8u8 {
        locs.push(PciLocation::try_new(0, 0, d, 0).unwrap());
    }
    let out8 = run_ivrs(&body, &auth, &locs);
    assert_eq!(
        out1.decoder_report().routing_records_observed,
        out8.decoder_report().routing_records_observed
    );
    assert_eq!(out1.decoder_report().devices_resolved, 1);
    assert_eq!(out8.decoder_report().devices_resolved, 8);
}

#[test]
fn ivrs_atomic_failure() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entry4(0x02, rid(loc))));
    b.extend_from_slice(&ivhd10(0, AMD_BASE2, &entry4(0x02, rid(loc))));
    let auth = amd_auth2(AMD_BASE, 1, AMD_BASE2, 2);
    let (facp, madt, mcfg, ivrs, rsdt, rsdp, r6) = decode_x86_r6(b"IVRS", &b, &auth);
    let base = merge_r6_device(&r6, loc);
    let nodes_before = base.node_count();
    let r7 = empty_r7();
    let err = resolve_x86(
        &base, &facp, &madt, &mcfg, &ivrs, &rsdt, &rsdp, &r6, &r7, &auth,
    );
    assert!(err.is_err());
    assert_eq!(base.node_count(), nodes_before);
    let _ = RelationKind::ManagedByIommu;
}

// ---- P2-R8E exact report-counter contracts ----

fn assert_report_contract(r: &crate::platform::adapters::PciDeviceRoutingReport) {
    assert_eq!(
        r.routing_records_observed,
        r.routing_records_supported + r.routing_records_deferred
    );
    assert!(r.routing_candidates_staged <= r.routing_records_supported);
    assert_eq!(
        r.devices_resolved + r.devices_unmapped + r.devices_deferred,
        r.pci_devices_considered
    );
    assert_eq!(
        r.device_route_evaluations,
        r.pci_devices_considered * r.routing_candidates_staged
    );
}

fn iort_body_four_disjoint_maps(smmu_base: u64) -> Vec<u8> {
    // Four non-overlapping RID windows covering devices 0..15 (RID = dev << 3).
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
    // RC node: 36-byte header + 4 × 20-byte mappings = 116 bytes.
    let mut rc = vec![0u8; 116];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&116u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&4u32.to_le_bytes()); // mapping_count
    rc[12..16].copy_from_slice(&36u32.to_le_bytes()); // mapping_offset
    for (i, base_rid) in [0u32, 32, 64, 96].into_iter().enumerate() {
        let off = 36 + i * 20;
        rc[off..off + 4].copy_from_slice(&base_rid.to_le_bytes());
        rc[off + 4..off + 8].copy_from_slice(&31u32.to_le_bytes()); // id_count → 32 RIDs
        rc[off + 8..off + 12].copy_from_slice(&0u32.to_le_bytes());
        rc[off + 12..off + 16].copy_from_slice(&48u32.to_le_bytes()); // SMMU
    }
    body.extend_from_slice(&rc);
    body
}

fn run_iort_body_with_devices(
    body: &[u8],
    locs: &[PciLocation],
) -> crate::platform::adapters::PciDeviceRoutingOutput<64> {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body_bus0());
    let iort = make_table(b"IORT", body);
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
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp),
        &space,
    )
    .unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    let auth = authority();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        config,
        &auth,
    )
    .unwrap();
    let r7 = empty_r7();
    let base = merge_r6_devices(&r6, locs);
    resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 0, 0, 0, 32, 64, 64, 16, 256>(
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
    .unwrap()
}

fn sixteen_device_locs() -> Vec<PciLocation> {
    (0..16u8)
        .map(|d| PciLocation::try_new(0, 0, d, 0).unwrap())
        .collect()
}

#[test]
fn iort_report_one_mapping_one_device() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let body = iort_body(0x9000_0000, 0xFF, 0);
    let out = run_iort_body_with_devices(&body, &[loc]);
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 1);
    assert_eq!(r.routing_records_deferred, 0);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.pci_devices_considered, 1);
    assert_eq!(r.device_route_evaluations, 1);
    assert_eq!(r.devices_resolved, 1);
    assert_report_contract(r);
}

#[test]
fn iort_report_one_mapping_sixteen_devices() {
    let body = iort_body(0x9000_0000, 0xFF, 0);
    let locs = sixteen_device_locs();
    let out = run_iort_body_with_devices(&body, &locs);
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 1);
    assert_eq!(r.routing_records_deferred, 0);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.pci_devices_considered, 16);
    assert_eq!(r.device_route_evaluations, 16);
    assert_eq!(r.devices_resolved, 16);
    assert_report_contract(r);
}

#[test]
fn iort_report_four_mappings_sixteen_devices() {
    let body = iort_body_four_disjoint_maps(0x9000_0000);
    let locs = sixteen_device_locs();
    let out = run_iort_body_with_devices(&body, &locs);
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 4);
    assert_eq!(r.routing_records_supported, 4);
    assert_eq!(r.routing_records_deferred, 0);
    assert_eq!(r.routing_candidates_staged, 4);
    assert_eq!(r.pci_devices_considered, 16);
    assert_eq!(r.device_route_evaluations, 64);
    assert_eq!(r.devices_resolved, 16);
    assert_report_contract(r);
}

#[test]
fn dmar_include_all_is_one_structural_record() {
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, VTD_BASE, &[]));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let out = run_dmar_include(&body, &auth, &[loc]);
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 1);
    assert_eq!(r.routing_records_deferred, 0);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.device_route_evaluations, 1);
    assert_eq!(r.devices_resolved, 1);
    assert_report_contract(r);
}

#[test]
fn dmar_include_all_supported_is_not_multiplied_by_devices() {
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, VTD_BASE, &[]));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut locs = Vec::new();
    for d in 0..8u8 {
        locs.push(PciLocation::try_new(0, 0, d, 0).unwrap());
    }
    let out = run_dmar_include(&body, &auth, &locs);
    let r = out.decoder_report();
    // 1 INCLUDE_ALL × 8 Devices: supported stays 1, not 8.
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 1);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.devices_resolved, 8);
    assert_report_contract(r);
}

#[test]
fn dmar_include_all_evaluations_scale_with_devices() {
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(1, 0, VTD_BASE, &[]));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut locs = Vec::new();
    for d in 0..8u8 {
        locs.push(PciLocation::try_new(0, 0, d, 0).unwrap());
    }
    let out = run_dmar_include(&body, &auth, &locs);
    let r = out.decoder_report();
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.pci_devices_considered, 8);
    assert_eq!(r.device_route_evaluations, 8);
    assert_eq!(r.devices_resolved, 8);
    assert_report_contract(r);
}

#[test]
fn dmar_endpoint_scope_record_counts() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0)]);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 1);
    assert_eq!(r.routing_records_deferred, 0);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.device_route_evaluations, 1);
    assert_eq!(r.devices_resolved, 1);
    assert_report_contract(r);
}

#[test]
fn dmar_deferred_scope_record_counts() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_typed(2, &[(1, 0)]); // bridge scope
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scope));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let out = run_dmar_include(&body, &auth, &[loc]);
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 0);
    assert_eq!(r.routing_records_deferred, 1);
    assert_eq!(r.routing_candidates_staged, 0);
    assert_eq!(r.device_route_evaluations, 0);
    assert_eq!(r.devices_resolved, 0);
    assert_eq!(r.devices_unmapped, 1);
    assert_report_contract(r);
}

#[test]
fn ivrs_select_record_counts() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let body = ivrs_body_select(rid(loc));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&body, &auth, &[loc]);
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 1);
    assert_eq!(r.routing_records_deferred, 0);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.device_route_evaluations, 1);
    assert_eq!(r.devices_resolved, 1);
    assert_report_contract(r);
}

#[test]
fn ivrs_range_pair_is_two_records_one_candidate() {
    let loc = PciLocation::try_new(0, 0, 5, 0).unwrap();
    let start = rid(PciLocation::try_new(0, 0, 1, 0).unwrap());
    let end = rid(PciLocation::try_new(0, 0, 8, 0).unwrap());
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(0x03, start));
    entries.extend_from_slice(&entry4(0x04, end));
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    let r = out.decoder_report();
    // Range Start + Range End = two supported physical records, one candidate.
    assert_eq!(r.routing_records_observed, 2);
    assert_eq!(r.routing_records_supported, 2);
    assert_eq!(r.routing_records_deferred, 0);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.device_route_evaluations, 1);
    assert_eq!(r.devices_resolved, 1);
    assert_report_contract(r);
}

#[test]
fn ivrs_evaluations_scale_with_devices() {
    let start = rid(PciLocation::try_new(0, 0, 0, 0).unwrap());
    let end = rid(PciLocation::try_new(0, 0, 31, 0).unwrap());
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(0x03, start));
    entries.extend_from_slice(&entry4(0x04, end));
    let mut body = ivrs_prefix();
    body.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let mut locs = Vec::new();
    for d in 0..8u8 {
        locs.push(PciLocation::try_new(0, 0, d, 0).unwrap());
    }
    let out = run_ivrs(&body, &auth, &locs);
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 2);
    assert_eq!(r.routing_records_supported, 2);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.pci_devices_considered, 8);
    assert_eq!(r.device_route_evaluations, 8);
    assert_eq!(r.devices_resolved, 8);
    assert_report_contract(r);
}

#[test]
fn duplicate_identical_dmar_scopes_preserve_both_evidence() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let scope = scope_endpoint(0, 0, &[(1, 0)]);
    let mut scopes = scope.clone();
    scopes.extend_from_slice(&scope);
    let mut body = dmar_prefix(39, 0);
    body.extend_from_slice(&drhd(0, 0, VTD_BASE, &scopes));
    let auth = vtd_auth(0, VTD_BASE, 1);
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let out = run_dmar_with_cfg(&body, &auth, &cfg);
    let r = out.decoder_report();
    // One ManagedByIommu, two distinct DescribedByFirmware edges.
    assert_eq!(r.devices_resolved, 1);
    assert_eq!(r.iommu_relations_emitted, 1);
    assert_eq!(r.firmware_evidence_relations_emitted, 2);
    assert_eq!(r.routing_records_observed, 2);
    assert_eq!(r.routing_records_supported, 2);
    assert_eq!(r.routing_candidates_staged, 2);
    assert_eq!(r.device_route_evaluations, 2);
    assert_report_contract(r);
    let fw = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|rel| rel.kind == AdapterRelationKind::DescribedByFirmware)
        .count();
    assert_eq!(fw, 2);
    let iommu = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|rel| rel.kind == AdapterRelationKind::IommuManager)
        .count();
    assert_eq!(iommu, 1);
}

#[test]
fn duplicate_identical_ivrs_records_preserve_both_evidence() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut entries = Vec::new();
    entries.extend_from_slice(&entry4(0x02, rid(loc)));
    entries.extend_from_slice(&entry4(0x02, rid(loc)));
    let mut b = ivrs_prefix();
    b.extend_from_slice(&ivhd10(0, AMD_BASE, &entries));
    let auth = amd_auth(0, AMD_BASE, 1);
    let out = run_ivrs(&b, &auth, &[loc]);
    let r = out.decoder_report();
    assert_eq!(r.devices_resolved, 1);
    assert_eq!(r.iommu_relations_emitted, 1);
    assert_eq!(r.firmware_evidence_relations_emitted, 2);
    assert_eq!(r.routing_records_observed, 2);
    assert_eq!(r.routing_records_supported, 2);
    assert_eq!(r.routing_candidates_staged, 2);
    assert_eq!(r.device_route_evaluations, 2);
    assert_report_contract(r);
    let fw = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|rel| rel.kind == AdapterRelationKind::DescribedByFirmware)
        .count();
    assert_eq!(fw, 2);
}
