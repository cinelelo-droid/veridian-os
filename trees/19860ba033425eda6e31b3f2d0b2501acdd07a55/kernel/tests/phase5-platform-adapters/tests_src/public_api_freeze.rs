//! Compile-time public API freeze suite (P2-R10).
//!
//! Names every supported public surface item so renames/removals fail to
//! compile. Does not exercise large pipelines.

#![allow(dead_code)]
#![allow(clippy::type_complexity)]
#![allow(clippy::unused_unit)]

use core::marker::PhantomData;

use crate::platform::adapters::demo;
use crate::platform::adapters::{
    ACPI_DESCRIPTION_HEADER_LENGTH, ACPI_RSDP_V1_LENGTH, ACPI_RSDP_V2_MIN_LENGTH,
    ACPI_STRUCTURE_DMAR_DEVICE_SCOPE, ACPI_STRUCTURE_DMAR_STRUCTURE,
    ACPI_STRUCTURE_IORT_ID_MAPPING, ACPI_STRUCTURE_IORT_NODE, ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
    ACPI_STRUCTURE_IVRS_STRUCTURE, ACPI_STRUCTURE_MCFG_ALLOCATION, ACPI_TAG_DMAR, ACPI_TAG_GTDT,
    ACPI_TAG_HPET, ACPI_TAG_IORT, ACPI_TAG_IVRS, ACPI_TAG_MADT, ACPI_TAG_MCFG, ACPI_TAG_SRAT,
    ACPI_TAG_SUBTABLE_BASE, ARM_MSI_DOMAIN_ID_BASE, AcpiAddressSpace, AcpiDescriptionHeader,
    AcpiObjectId, AcpiPciDeviceRoutingConfig, AcpiPciMsiConfig, AcpiRootKind, AcpiSemanticConfig,
    AcpiSemanticReport, AcpiSignature, AdapterError, AdapterFragment, AdapterFragmentBuilder,
    AdapterInput, AdapterOutput, AdapterRelationKind, AdapterReport, ByteCursor,
    CompositionConflictPolicy, CompositionReport, DT_TAG_ANCESTOR, DT_TAG_CPU, DT_TAG_CPUS,
    DT_TAG_INTERRUPT_CONTROLLER, DT_TAG_MEMORY, DT_TAG_ROOT, DT_TAG_TIMER, DTB_HEADER_LENGTH,
    DTB_MAGIC, DtbDecodedStatus, DtbDiscoveryReport, DtbHeader, DtbInterruptEncodingKind,
    DtbMemoryAuthority, DtbMemoryReservation, DtbObjectId, DtbObjectKind,
    DtbPciDeviceRoutingConfig, DtbPciDomainPolicy, DtbPciMsiConfig, DtbSemanticConfig,
    DtbSemanticPropertyKind, DtbSemanticReport, FDT_BEGIN_NODE, FDT_END, FDT_END_NODE, FDT_NOP,
    FDT_PROP, FragmentCompositionEntry, FragmentCompositionIndex, FragmentCompositionOutput,
    FragmentCompositionStats, FragmentEndpoint, FragmentId, FragmentMergeOutput,
    FragmentNodeBinding, FragmentNodeId, FragmentNodeMap, FragmentRelation,
    INTERRUPT_DOMAIN_ARM_GIC_GLOBAL, INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
    INTERRUPT_DOMAIN_RISCV_LOCAL_BASE, INTERRUPT_DOMAIN_X86_IOAPIC_BASE,
    INTERRUPT_DOMAIN_X86_LOCAL_BASE, InterruptTimerMode, IommuAuthorityField, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, LOCAL_INTERRUPT_DOMAIN_INDEX_MAX,
    MAX_DMAR_PATH_HOPS, MAX_FRAGMENT_NODE_SLOTS, MergeReport, MsiDomainPhysicalLocator,
    MsiDomainSemanticAuthorityMap, MsiDomainSemanticDescriptor, PCI_FABRIC_BUS_ID_BASE,
    PCI_HOST_BUS_ID_BASE, PCI_TAG_BAR_BASE, PCI_TAG_BUS, PCI_TAG_CAPABILITY_BASE,
    PCI_TAG_EXTENDED_CAPABILITY_BASE, PCI_TAG_FUNCTION, PCI_TAG_HOST, PCI_TAG_IMPORTED_IOMMU,
    PCI_TAG_RESIZABLE_BAR_ENTRY_BASE, PciBarEvidenceMode, PciBarKind, PciCapabilityDiscovery,
    PciClassCode, PciConfigAccess, PciConfigLayout, PciConfigRequest, PciDeviceRoutingMode,
    PciDeviceRoutingOutput, PciDeviceRoutingReport, PciDmaMode, PciEnumerationConfig,
    PciEnumerationMode, PciEnumerationReport, PciExtendedCapabilityDiscovery,
    PciExtendedCapabilityHeader, PciExtendedCapabilitySnapshot,
    PciExtendedCapabilityVersionDisposition, PciFunctionKind, PciIommuInheritance, PciLocation,
    PciMsiRoutingMode, PciMsiSemanticOutput, PciMsiSemanticReport, PciPathHop, PciRequesterId,
    PciResizableBarEntrySnapshot, PciRoutingEndpointKind, PciRoutingEvidenceRef,
    PlatformDescriptionAdapter, RISCV_MSI_DOMAIN_ID_BASE, Result, SemanticAdapterOutput,
    SemanticSourceObjectBinding, SemanticSourceObjectId, SemanticSourceObjectMap,
    SemanticSourceObjectOrigin, SourceOrderKey, TIMER_ID_ARM_HYP_PHYSICAL,
    TIMER_ID_ARM_HYP_VIRTUAL, TIMER_ID_ARM_NONSECURE_PHYSICAL, TIMER_ID_ARM_SECURE_PHYSICAL,
    TIMER_ID_ARM_VIRTUAL, TIMER_ID_HPET_BASE, TIMER_ID_RISCV_SUPERVISOR, TimerFrequencyPolicy,
    X86_MSI_DOMAIN_ID_BASE, classify_extended_capability_version, classify_pci_function_from_r7,
    compose_fragments, compose_pci_msi_fragments, decode_acpi_pci_msi_semantics,
    decode_acpi_semantics, decode_dtb_pci_msi_semantics, decode_dtb_semantics,
    discover_acpi_tables, empty_pci_enumeration_output, empty_routing_output,
    enumerate_pci_semantics, fragment_capacity_is_representable, iort_input_range, merge_fragment,
    parse_acpi_description_header, parse_acpi_rsdp, parse_dtb_envelope, pci_fabric_bus_id,
    pci_fabric_bus_number, pci_host_bus_id, pci_host_bus_range, resolve_acpi_pci_device_iommu,
    resolve_dtb_pci_device_iommu, routing_output_from_fragment, try_seed_source_object_map,
    validate_route_external_endpoint,
};
use crate::platform::FirmwareSource;
use crate::platform::attributes::ArchitectureClass;

fn assert_pci_access_trait<A: PciConfigAccess>() {
    let _ = PhantomData::<A>;
}

fn assert_address_space_trait<A: AcpiAddressSpace>() {
    let _ = PhantomData::<A>;
}

fn assert_platform_adapter_trait<'a, A: PlatformDescriptionAdapter<AdapterInput<'a>>>() {
    let _ = PhantomData::<A>;
}

fn assert_function_refs() {
    let _ = decode_acpi_semantics::<8, 64, 128, 64, 8, 8, 8, 8, 8, 32>;
    let _ = decode_dtb_semantics::<64, 128, 64, 32, 8, 8, 8, 8, 8, 16>;
    // Keep monomorphized names without needing a concrete access type here:
    let _: fn(
        FragmentId,
        &crate::platform::PlatformGraph<64, 128>,
        &DummyCfg,
        crate::platform::adapters::PciEnumerationConfig,
    ) -> Result<
        crate::platform::adapters::SemanticAdapterOutput<
            64,
            128,
            64,
            crate::platform::adapters::PciEnumerationReport,
        >,
    > = enumerate_pci_semantics::<64, 128, 64, 128, 64, 4, 8, 16, 16, 16, 0, DummyCfg>;
    let _ = resolve_acpi_pci_device_iommu::<64, 128, 8, 64, 128, 64, 64, 128, 64, 8, 8, 16, 8, 32>;
    let _ = resolve_dtb_pci_device_iommu::<64, 128, 64, 128, 64, 32, 8, 8, 8, 16, 8, 16>;
    let _ =
        decode_acpi_pci_msi_semantics::<64, 128, 8, 64, 128, 64, 0, 32, 0, 32, 64, 32, 8, 8, 8, 8>;
    let _ = decode_dtb_pci_msi_semantics::<64, 128, 64, 128, 64, 32, 32, 64, 32, 8, 8, 16>;
    let _ = compose_fragments::<64, 128, 32, 64, 64, 128, 4>;
    let _ = compose_pci_msi_fragments::<64, 128, 32, 64, 64, 128, 4>;
    let _ = merge_fragment::<64, 128, 32, 64, 64, 128>;
    let _ = discover_acpi_tables::<DummySpace, 8>;
    let _ = parse_dtb_envelope;
    let _ = parse_acpi_rsdp;
    let _ = parse_acpi_description_header;
    let _ = classify_extended_capability_version;
    let _ = classify_pci_function_from_r7::<8, 16, 8>;
    let _ = iort_input_range;
    let _ = routing_output_from_fragment::<8>;
    let _ = validate_route_external_endpoint::<8, 16>;
}

struct DummyCfg;
impl PciConfigAccess for DummyCfg {
    fn read(
        &self,
        _request: PciConfigRequest,
        buffer: &mut [u8],
    ) -> core::result::Result<(), AdapterError> {
        buffer.fill(0xFF);
        Ok(())
    }
}

struct DummySpace;
impl AcpiAddressSpace for DummySpace {
    fn map(&self, _physical_address: u64, _length: u64) -> Result<&[u8]> {
        Err(AdapterError::UnmappedPhysicalRange {
            address: 0,
            length: 0,
        })
    }
}

#[test]
fn public_constants_constructors_and_signatures() {
    assert!(fragment_capacity_is_representable(1));
    let _ = (
        MAX_FRAGMENT_NODE_SLOTS,
        MAX_DMAR_PATH_HOPS,
        ACPI_DESCRIPTION_HEADER_LENGTH,
        ACPI_RSDP_V1_LENGTH,
        ACPI_RSDP_V2_MIN_LENGTH,
        DTB_HEADER_LENGTH,
        DTB_MAGIC,
        FDT_BEGIN_NODE,
        FDT_END_NODE,
        FDT_PROP,
        FDT_NOP,
        FDT_END,
        ACPI_TAG_MADT,
        ACPI_TAG_SRAT,
        ACPI_TAG_GTDT,
        ACPI_TAG_HPET,
        ACPI_TAG_SUBTABLE_BASE,
        ACPI_TAG_MCFG,
        ACPI_TAG_IORT,
        ACPI_TAG_DMAR,
        ACPI_TAG_IVRS,
        ACPI_STRUCTURE_MCFG_ALLOCATION,
        ACPI_STRUCTURE_IORT_NODE,
        ACPI_STRUCTURE_IORT_ID_MAPPING,
        ACPI_STRUCTURE_DMAR_STRUCTURE,
        ACPI_STRUCTURE_DMAR_DEVICE_SCOPE,
        ACPI_STRUCTURE_IVRS_STRUCTURE,
        ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
        DT_TAG_ROOT,
        DT_TAG_CPUS,
        DT_TAG_CPU,
        DT_TAG_MEMORY,
        DT_TAG_INTERRUPT_CONTROLLER,
        DT_TAG_TIMER,
        DT_TAG_ANCESTOR,
        PCI_HOST_BUS_ID_BASE,
        PCI_FABRIC_BUS_ID_BASE,
        PCI_TAG_HOST,
        PCI_TAG_BUS,
        PCI_TAG_FUNCTION,
        PCI_TAG_BAR_BASE,
        PCI_TAG_CAPABILITY_BASE,
        PCI_TAG_IMPORTED_IOMMU,
        PCI_TAG_EXTENDED_CAPABILITY_BASE,
        PCI_TAG_RESIZABLE_BAR_ENTRY_BASE,
        ARM_MSI_DOMAIN_ID_BASE,
        RISCV_MSI_DOMAIN_ID_BASE,
        X86_MSI_DOMAIN_ID_BASE,
        INTERRUPT_DOMAIN_ARM_GIC_GLOBAL,
        INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
        INTERRUPT_DOMAIN_RISCV_LOCAL_BASE,
        INTERRUPT_DOMAIN_X86_IOAPIC_BASE,
        INTERRUPT_DOMAIN_X86_LOCAL_BASE,
        LOCAL_INTERRUPT_DOMAIN_INDEX_MAX,
        TIMER_ID_ARM_SECURE_PHYSICAL,
        TIMER_ID_ARM_NONSECURE_PHYSICAL,
        TIMER_ID_ARM_VIRTUAL,
        TIMER_ID_ARM_HYP_PHYSICAL,
        TIMER_ID_ARM_HYP_VIRTUAL,
        TIMER_ID_HPET_BASE,
        TIMER_ID_RISCV_SUPERVISOR,
        demo::VPA0_MAGIC,
        demo::VPA0_VERSION,
    );

    let fid = FragmentId::new(1);
    assert!(!fid.is_invalid());
    let _ = SourceOrderKey::new(0, 1);

    let _ = InterruptTimerMode::Disabled;
    let _ = InterruptTimerMode::Foundational;
    let _ = TimerFrequencyPolicy::PortableUnknown;
    let _ = PciDmaMode::Disabled;
    let _ = PciDmaMode::Foundational;
    let _ = PciEnumerationMode::ReadOnlyConfiguredSnapshot;
    let _ = PciBarEvidenceMode::Disabled;
    let _ = PciCapabilityDiscovery::Disabled;
    let _ = PciIommuInheritance::Disabled;
    let _ = PciExtendedCapabilityDiscovery::Disabled;
    let _ = PciDeviceRoutingMode::Disabled;
    let _ = PciDeviceRoutingMode::ResolveKnownDevices;
    let _ = PciMsiRoutingMode::Disabled;
    let _ = PciMsiRoutingMode::Foundational;
    let _ = CompositionConflictPolicy::Reject;
    let _ = CompositionConflictPolicy::PreferEarlier;
    let _ = DtbMemoryAuthority::DeviceTree;
    let _ = DtbPciDomainPolicy::RequireExplicit;
    let _ = PciConfigLayout::Ecam;
    let _ = PciConfigLayout::Cam;
    let _ = AdapterRelationKind::DescribedByFirmware;
    let _ = AcpiRootKind::Rsdt;
    let _ = DtbObjectKind::Node;
    let _ = DtbDecodedStatus::Okay;
    let _ = DtbInterruptEncodingKind::InterruptsExtended;
    let _ = DtbSemanticPropertyKind::Reg;
    let _ = PciBarKind::Memory32;
    let _ = PciFunctionKind::Endpoint;
    let _ = PciRoutingEndpointKind::Device;
    let _ = PciExtendedCapabilityVersionDisposition::GenericEvidenceOnly;
    let _ = PciExtendedCapabilityVersionDisposition::TypedSupported;
    let _ = AcpiSignature::MADT;
    let _ = AcpiSignature::IORT;
    let _ = AcpiSignature::MCFG;
    let _ = AcpiSignature::DMAR;
    let _ = AcpiSignature::IVRS;
    let _ = IommuAuthorityField::UnitId;

    // PciClassCode is a value type constructed by fields in production; keep the type name.
    let _ = PhantomData::<PciClassCode>;

    let _ = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let _ = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let _ = PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::Disabled,
        PciCapabilityDiscovery::Disabled,
        PciIommuInheritance::Disabled,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap();
    let _ =
        AcpiPciDeviceRoutingConfig::new(ArchitectureClass::Aarch64, PciDeviceRoutingMode::Disabled);
    let _ = DtbPciDeviceRoutingConfig::new(
        ArchitectureClass::Aarch64,
        PciDeviceRoutingMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    );
    let _ = AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Disabled);
    let _ = DtbPciMsiConfig::new(
        ArchitectureClass::Aarch64,
        PciMsiRoutingMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    );

    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let _ = PciRequesterId::from_location(loc);
    let host = pci_host_bus_id(PciConfigLayout::Ecam, 0, 255).unwrap();
    let (layout, s, e) = pci_host_bus_range(host).unwrap();
    assert_eq!(layout, PciConfigLayout::Ecam);
    assert_eq!((s, e), (0, 255));
    let fabric = pci_fabric_bus_id(1);
    let _ = pci_fabric_bus_number(fabric).unwrap();

    let mut iommu = IommuSemanticAuthorityMap::<4>::try_new().unwrap();
    let desc = IommuSemanticDescriptor::try_new(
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
    .unwrap();
    iommu.try_insert(desc).unwrap();
    assert!(iommu.find_by_locator(desc.locator()).is_some());
    assert_eq!(iommu.iter().count(), 1);

    let mut msi = MsiDomainSemanticAuthorityMap::<4>::try_new().unwrap();
    let md = MsiDomainSemanticDescriptor::try_new(
        MsiDomainPhysicalLocator::ArmGicIts {
            register_base: 0xABC0_0000,
        },
        ARM_MSI_DOMAIN_ID_BASE + 1,
    )
    .unwrap();
    msi.try_insert(md).unwrap();
    assert!(msi.find_by_domain_id(md.domain_id()).is_some());
    assert_eq!(msi.iter().count(), 1);

    let bytes = [0u8, 1, 2, 3];
    let cur = ByteCursor::new(&bytes);
    let _ = cur.remaining();
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &bytes);
    assert_eq!(input.source_instance(), 1);

    let _ = AdapterReport::default();
    let _ = PciDeviceRoutingReport::default();
    let _ = PciMsiSemanticReport::default();
    let _ = empty_routing_output::<8>(
        FragmentId::new(8),
        FirmwareSource::Acpi,
        1,
        PciDeviceRoutingReport::default(),
    )
    .unwrap();
    let _ = empty_pci_enumeration_output(FragmentId::new(7), 1).unwrap();

    let src = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 1).unwrap();
    let _ = try_seed_source_object_map::<4, 8>(&src).unwrap();

    let builder =
        AdapterFragmentBuilder::<4, 8>::try_new(FragmentId::new(1), FirmwareSource::Acpi, 1)
            .unwrap();
    let _ = builder.node_count();
    let frag = builder.finalize().unwrap();
    let _ = frag.fragment_id();

    let demo_adapter = demo::BoundaryFixtureAdapter::new();
    let _ = demo_adapter.source_kind();
    assert_platform_adapter_trait::<demo::BoundaryFixtureAdapter>();
    assert_pci_access_trait::<DummyCfg>();
    assert_address_space_trait::<DummySpace>();

    // Type-name freeze anchors (no value construction needed)
    let _ = PhantomData::<PciDeviceRoutingOutput<8>>;
    let _ = PhantomData::<PciMsiSemanticOutput<8, 16, 8>>;
    let _ = PhantomData::<SemanticAdapterOutput<8, 16, 8, AcpiSemanticReport>>;
    let _ = PhantomData::<AdapterOutput<8, 16>>;
    let _ = PhantomData::<AdapterFragment<8, 16>>;
    let _ = PhantomData::<FragmentMergeOutput<8, 16, 4>>;
    let _ = PhantomData::<FragmentCompositionOutput<8, 16, 2, 4>>;
    let _ = PhantomData::<FragmentCompositionEntry<4>>;
    let _ = PhantomData::<FragmentCompositionIndex<2, 4>>;
    let _ = PhantomData::<FragmentCompositionStats>;
    let _ = PhantomData::<CompositionReport>;
    let _ = PhantomData::<MergeReport>;
    let _ = PhantomData::<FragmentNodeBinding>;
    let _ = PhantomData::<FragmentNodeMap<4>>;
    let _ = PhantomData::<FragmentNodeId>;
    let _ = PhantomData::<FragmentEndpoint>;
    let _ = PhantomData::<FragmentRelation>;
    let _ = PhantomData::<PciPathHop>;
    let _ = PhantomData::<PciExtendedCapabilityHeader>;
    let _ = PhantomData::<PciExtendedCapabilitySnapshot>;
    let _ = PhantomData::<PciResizableBarEntrySnapshot>;
    let _ = PhantomData::<PciConfigRequest>;
    let _ = PhantomData::<PciRoutingEvidenceRef>;
    let _ = PhantomData::<crate::platform::adapters::AcpiIortIdMapping>;
    let _ = PhantomData::<DtbSemanticReport>;
    let _ = PhantomData::<AcpiSemanticReport>;
    let _ = PhantomData::<PciEnumerationReport>;
    let _ = PhantomData::<SemanticSourceObjectId>;
    let _ = PhantomData::<SemanticSourceObjectBinding>;
    let _ = PhantomData::<AcpiObjectId>;
    let _ = PhantomData::<DtbObjectId>;
    let _ = PhantomData::<AcpiDescriptionHeader>;
    let _ = PhantomData::<DtbHeader>;
    let _ = PhantomData::<DtbDiscoveryReport>;
    let _ = PhantomData::<DtbMemoryReservation>;
    let _ = PhantomData::<SemanticSourceObjectOrigin>;

    let _ok: Result<()> = Ok(());
    let _err: AdapterError = AdapterError::InvalidEncoding;
    let _ = (_ok, _err);

    assert_function_refs();
}

#[test]
fn authority_maps_and_source_objects_are_public() {
    let mut msi = MsiDomainSemanticAuthorityMap::<2>::try_new().unwrap();
    msi.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: IommuPhysicalLocator::AmdVi {
                    segment: 0,
                    register_base: 0xF000_0000,
                },
            },
            X86_MSI_DOMAIN_ID_BASE + 1,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        msi.find_by_locator(MsiDomainPhysicalLocator::X86InterruptRemapping {
            iommu: IommuPhysicalLocator::AmdVi {
                segment: 0,
                register_base: 0xF000_0000,
            },
        })
        .is_some()
    );

    let objects = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::DeviceTree, 2).unwrap();
    assert_eq!(objects.len(), 0);
    assert_eq!(objects.source(), FirmwareSource::DeviceTree);
    assert_eq!(objects.source_instance(), 2);
}
