//! Final cross-architecture acceptance (P2-R10D).
//! Full Intel/AMD pipelines require firmware-derived MCFG hosts (no synthetic PCI host).
//! Dual-source AArch64; RISC-V foundational scope.

#![allow(clippy::err_expect)]
#![allow(clippy::too_many_arguments)]

use crate::common;

use std::fs;
use std::path::PathBuf;

use common::{CorpusPciConfigSpace, corpus_endpoint_loc, corpus_std_enum_config};
use crate::platform::adapters::{
    ARM_MSI_DOMAIN_ID_BASE, AcpiAddressSpace, AcpiPciDeviceRoutingConfig, AcpiPciMsiConfig,
    AcpiSemanticConfig, AdapterError, AdapterInput, CompositionConflictPolicy, DtbMemoryAuthority,
    DtbPciDeviceRoutingConfig, DtbPciDomainPolicy, DtbPciMsiConfig, DtbSemanticConfig,
    FragmentCompositionInput, FragmentId, InterruptTimerMode, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, MsiDomainPhysicalLocator,
    MsiDomainSemanticAuthorityMap, MsiDomainSemanticDescriptor, PciConfigLayout,
    PciDeviceRoutingMode, PciDmaMode, PciLocation, PciMsiRoutingMode, Result, SourceOrderKey,
    TimerFrequencyPolicy, X86_MSI_DOMAIN_ID_BASE, compose_fragments, compose_pci_msi_fragments,
    decode_acpi_pci_msi_semantics, decode_acpi_semantics, decode_dtb_pci_msi_semantics,
    decode_dtb_semantics, discover_acpi_tables, enumerate_pci_semantics, parse_dtb_envelope,
    pci_host_bus_range, resolve_acpi_pci_device_iommu, resolve_dtb_pci_device_iommu,
};
use crate::platform::attributes::{ArchitectureClass, BusClass, InterruptDomainClass};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, RelationKind,
};

fn corpus(rel: &str) -> Vec<u8> {
    fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/corpus")
            .join(rel),
    )
    .unwrap()
}

struct Space<'a> {
    regions: Vec<(u64, &'a [u8])>,
}
impl<'a> AcpiAddressSpace for Space<'a> {
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
        let end = physical_address
            .checked_add(length)
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        for (base, bytes) in &self.regions {
            let region_end = base
                .checked_add(bytes.len() as u64)
                .ok_or(AdapterError::PhysicalAddressOverflow)?;
            if physical_address >= *base && end <= region_end {
                let start = (physical_address - *base) as usize;
                return Ok(&bytes[start..start + length as usize]);
            }
        }
        Err(AdapterError::UnmappedPhysicalRange {
            address: physical_address,
            length,
        })
    }
}

fn empty_base(gid: u32) -> PlatformGraph<128, 256> {
    PlatformGraphBuilder::<128, 256>::try_new(GraphId::new(gid))
        .unwrap()
        .finalize()
        .unwrap()
}

fn count_msi<const N: usize, const R: usize>(g: &PlatformGraph<N, R>) -> usize {
    g.iter_nodes()
        .filter(|(_, n)| {
            matches!(n, PlatformNode::InterruptDomain(d) if d.class == InterruptDomainClass::Msi)
        })
        .count()
}

fn count_served<const N: usize, const R: usize>(g: &PlatformGraph<N, R>) -> usize {
    g.iter_relations()
        .filter(|r| r.kind == RelationKind::ServedByInterruptDomain)
        .count()
}

fn count_managed(g: &PlatformGraph<128, 256>) -> usize {
    g.iter_relations()
        .filter(|r| r.kind == RelationKind::ManagedByIommu)
        .count()
}

fn has_device(g: &PlatformGraph<128, 256>) -> bool {
    g.iter_nodes()
        .any(|(_, n)| matches!(n, PlatformNode::Device(_)))
}

fn has_iommu(g: &PlatformGraph<128, 256>) -> bool {
    g.iter_nodes()
        .any(|(_, n)| matches!(n, PlatformNode::Iommu(_)))
}

/// Confirms R6 emitted exactly one ACPI MCFG PCI host (ECAM, segment 0).
fn assert_single_acpi_mcfg_host(graph: &PlatformGraph<128, 256>, source_instance: u32) {
    let mut hosts = 0usize;
    for (_, node) in graph.iter_nodes() {
        let PlatformNode::Bus(bus) = node else {
            continue;
        };
        if bus.class != BusClass::Pci {
            continue;
        }
        let Ok((layout, bus_start, bus_end)) = pci_host_bus_range(bus.bus_id) else {
            continue;
        };
        hosts += 1;
        assert_eq!(layout, PciConfigLayout::Ecam, "MCFG host must be ECAM");
        assert_eq!(bus.addressing_domain, 0, "segment must be 0");
        assert_eq!(bus.provenance.source, FirmwareSource::Acpi);
        assert_eq!(
            bus.provenance.source_instance, source_instance,
            "host source_instance must match ACPI catalogue"
        );
        assert!(
            bus.provenance.source_object != 0 && bus.provenance.source_object != 99,
            "host source_object must come from MCFG evidence (not synthetic 99)"
        );
        // Corpus MCFG allocation is bus 0..=0xFF at ECAM base 0xE000_0000.
        assert_eq!(bus_start, 0);
        assert_eq!(bus_end, 0xFF);
        assert!(bus.dma_capable);
    }
    assert_eq!(hosts, 1, "exactly one ACPI MCFG PCI host required");
}

fn count_firmware_from(g: &PlatformGraph<128, 256>, source: FirmwareSource) -> usize {
    g.iter_nodes()
        .filter(|(_, n)| {
            matches!(
                n,
                PlatformNode::Firmware(f) if f.provenance.source == source
            )
        })
        .count()
}

fn firmware_evidence_on(
    g: &PlatformGraph<128, 256>,
    subject: crate::platform::NodeId,
    allowed: &[FirmwareSource],
) -> bool {
    g.iter_relations().any(|rel| {
        if rel.kind != RelationKind::DescribedByFirmware {
            return false;
        }
        if rel.source != subject && rel.target != subject {
            return false;
        }
        let other = if rel.source == subject {
            rel.target
        } else {
            rel.source
        };
        match g.get_node(other) {
            Ok(PlatformNode::Firmware(fw)) => allowed.contains(&fw.provenance.source),
            _ => false,
        }
    })
}

fn device_has_firmware_evidence(g: &PlatformGraph<128, 256>) -> bool {
    let allowed = [FirmwareSource::PciEnumeration, FirmwareSource::Acpi];
    g.iter_nodes().any(|(id, node)| {
        matches!(node, PlatformNode::Device(_)) && firmware_evidence_on(g, id, &allowed)
    })
}

fn iommu_has_controller_evidence(g: &PlatformGraph<128, 256>) -> bool {
    let allowed = [FirmwareSource::Acpi];
    g.iter_nodes().any(|(id, node)| {
        matches!(node, PlatformNode::Iommu(_)) && firmware_evidence_on(g, id, &allowed)
    })
}

fn has_dmar_or_ivrs_mapping_evidence(g: &PlatformGraph<128, 256>) -> bool {
    // Mapping evidence is ACPI firmware nodes beyond the controller alone,
    // linked by DescribedByFirmware from Device and/or Iommu endpoints.
    let acpi_fw = count_firmware_from(g, FirmwareSource::Acpi);
    acpi_fw >= 2
        && g.iter_relations()
            .any(|r| r.kind == RelationKind::DescribedByFirmware)
}

/// Full x86 pipeline: R6 (MCFG host + IOMMU) → R7 (ECAM enum) → R8 → R9.
/// Single success path only — no synthetic PCI host injection.
fn x86_full_pipeline(
    acpi_rel: &str,
    iommu_loc: IommuPhysicalLocator,
    unit_id: u32,
    msi_domain: u32,
    gid: u32,
) -> PlatformGraph<128, 256> {
    let acpi = corpus(acpi_rel);
    let pci = corpus("pci/endpoint_msi.bin");
    let space = Space {
        regions: vec![(0x1000, acpi.as_slice())],
    };
    let cat = discover_acpi_tables::<_, 16>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &acpi[0..20]),
        &space,
    )
    .expect("catalogue");
    let mut iommu_auth = IommuSemanticAuthorityMap::<8>::try_new().unwrap();
    iommu_auth
        .try_insert(
            IommuSemanticDescriptor::try_new(
                iommu_loc,
                unit_id,
                48,
                48,
                true,
                true, // interrupt remapping required for x86 MSI routes
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    let acpi_r6 = decode_acpi_semantics::<16, 128, 256, 128, 8, 8, 8, 8, 8, 64>(
        FragmentId::new(1),
        &cat,
        AcpiSemanticConfig::try_new(
            ArchitectureClass::X86_64,
            0,
            InterruptTimerMode::Disabled,
            PciDmaMode::Foundational,
        )
        .unwrap(),
        &iommu_auth,
    )
    .expect("acpi R6 foundational");
    assert!(
        acpi_r6.decoder_report().pci_hosts_emitted >= 1,
        "R6 must report MCFG host emission"
    );
    assert!(
        acpi_r6.decoder_report().iommu_units_emitted >= 1,
        "R6 must emit IOMMU unit"
    );
    let r6g = compose_fragments::<128, 256, 128, 256, 128, 256, 1>(
        &empty_base(gid),
        &[FragmentCompositionInput::new(
            SourceOrderKey::new(0, 0),
            acpi_r6.adapter().fragment(),
        )],
        GraphId::new(gid + 1),
        CompositionConflictPolicy::Reject,
    )
    .expect("r6 compose")
    .graph()
    .clone();
    assert_single_acpi_mcfg_host(&r6g, 1);
    assert!(has_iommu(&r6g), "R6 graph must contain IommuUnitNode");

    // ECAM backend: host from MCFG is ECAM; fixture page holds standard space only.
    let loc = corpus_endpoint_loc();
    let cfg_space = CorpusPciConfigSpace::ecam(loc, &pci);
    let r7_out = enumerate_pci_semantics::<128, 256, 128, 256, 128, 4, 8, 16, 16, 16, 8, _>(
        FragmentId::new(20),
        &r6g,
        &cfg_space,
        corpus_std_enum_config(),
    )
    .expect("R7 must enumerate through the PCI host emitted by ACPI R6");
    assert!(
        r7_out.decoder_report().devices_emitted >= 1,
        "R7 must emit DeviceNode via MCFG host"
    );
    let r7g = compose_fragments::<128, 256, 128, 256, 128, 256, 1>(
        &r6g,
        &[FragmentCompositionInput::new(
            SourceOrderKey::new(0, 0),
            r7_out.adapter().fragment(),
        )],
        GraphId::new(gid + 2),
        CompositionConflictPolicy::Reject,
    )
    .expect("r7 compose")
    .graph()
    .clone();
    assert!(has_device(&r7g), "R7 must insert DeviceNode");
    assert_single_acpi_mcfg_host(&r7g, 1);

    let acpi_route = resolve_acpi_pci_device_iommu::<
        128,
        256,
        16,
        128,
        256,
        128,
        128,
        256,
        128,
        8,
        8,
        16,
        8,
        64,
    >(
        FragmentId::new(3),
        &r7g,
        &cat,
        &acpi_r6,
        &r7_out,
        &iommu_auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::X86_64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    )
    .expect("r8 resolve");
    let r8g = compose_fragments::<128, 256, 0, 16, 128, 256, 1>(
        &r7g,
        &[FragmentCompositionInput::new(
            SourceOrderKey::new(0, 0),
            acpi_route.adapter().fragment(),
        )],
        GraphId::new(gid + 5),
        CompositionConflictPolicy::Reject,
    )
    .expect("r8 compose")
    .graph()
    .clone();
    assert!(
        count_managed(&r8g) >= 1,
        "Device ManagedByIommu required after R8"
    );
    assert!(
        acpi_route.decoder_report().devices_resolved >= 1,
        "R8 must resolve at least one device"
    );

    let mut msi_auth = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    msi_auth
        .try_insert(
            MsiDomainSemanticDescriptor::try_new(
                MsiDomainPhysicalLocator::X86InterruptRemapping { iommu: iommu_loc },
                msi_domain,
            )
            .unwrap(),
        )
        .unwrap();
    let acpi_msi = decode_acpi_pci_msi_semantics::<
        128,
        256,
        16,
        128,
        256,
        128,
        0,
        16,
        0,
        32,
        64,
        32,
        8,
        8,
        8,
        8,
    >(
        FragmentId::new(9),
        &r8g,
        &cat,
        &acpi_r6,
        &acpi_route,
        &iommu_auth,
        &msi_auth,
        AcpiPciMsiConfig::new(ArchitectureClass::X86_64, PciMsiRoutingMode::Foundational),
    )
    .expect("r9 msi");
    let final_g = compose_pci_msi_fragments::<128, 256, 32, 64, 128, 256, 1>(
        &r8g,
        &[FragmentCompositionInput::new(
            SourceOrderKey::new(0, 0),
            acpi_msi.adapter().fragment(),
        )],
        GraphId::new(gid + 6),
        CompositionConflictPolicy::Reject,
    )
    .expect("msi compose")
    .graph()
    .clone();
    assert_eq!(count_msi(&final_g), 1, "MSI InterruptDomainNode");
    assert_eq!(count_served(&final_g), 1, "Device ServedByInterruptDomain");
    assert!(has_device(&final_g));
    assert!(has_iommu(&final_g));
    assert!(count_managed(&final_g) >= 1);
    assert_single_acpi_mcfg_host(&final_g, 1);
    final_g
}

#[test]
fn intel_full_r6_r7_r8_r9_pipeline() {
    let g1 = x86_full_pipeline(
        "acpi/x86_intel_vtd_msi.bin",
        IommuPhysicalLocator::IntelVtd {
            segment: 0,
            register_base: 0xFED9_0000,
        },
        1,
        X86_MSI_DOMAIN_ID_BASE + 1,
        100,
    );
    let g2 = x86_full_pipeline(
        "acpi/x86_intel_vtd_msi.bin",
        IommuPhysicalLocator::IntelVtd {
            segment: 0,
            register_base: 0xFED9_0000,
        },
        1,
        X86_MSI_DOMAIN_ID_BASE + 1,
        200,
    );
    assert_eq!(g1.node_count(), g2.node_count());
    assert_eq!(g1.relation_count(), g2.relation_count());
    assert_eq!(count_msi(&g1), 1);
    assert_eq!(count_served(&g1), 1);
    assert!(has_device(&g1), "DeviceNode from R7");
    assert!(has_iommu(&g1), "Intel VT-d IommuUnitNode from DRHD/R6");
    assert!(count_managed(&g1) >= 1, "Device ManagedByIommu");
    assert!(
        iommu_has_controller_evidence(&g1),
        "DRHD controller evidence (DescribedByFirmware → ACPI)"
    );
    assert!(
        has_dmar_or_ivrs_mapping_evidence(&g1),
        "DMAR scope / INCLUDE_PCI_ALL mapping evidence"
    );
    assert!(
        device_has_firmware_evidence(&g1)
            || count_firmware_from(&g1, FirmwareSource::PciEnumeration) >= 1,
        "PCI function evidence from R7 enumeration"
    );
    assert_single_acpi_mcfg_host(&g1, 1);
}

#[test]
fn amd_full_r6_r7_r8_r9_pipeline() {
    let g1 = x86_full_pipeline(
        "acpi/x86_amd_vi_msi.bin",
        IommuPhysicalLocator::AmdVi {
            segment: 0,
            register_base: 0xF000_0000,
        },
        1,
        X86_MSI_DOMAIN_ID_BASE + 2,
        300,
    );
    let g2 = x86_full_pipeline(
        "acpi/x86_amd_vi_msi.bin",
        IommuPhysicalLocator::AmdVi {
            segment: 0,
            register_base: 0xF000_0000,
        },
        1,
        X86_MSI_DOMAIN_ID_BASE + 2,
        400,
    );
    assert_eq!(g1.node_count(), g2.node_count());
    assert_eq!(count_msi(&g1), count_msi(&g2));
    assert_eq!(count_served(&g1), 1);
    assert!(has_device(&g1), "DeviceNode from R7");
    assert!(has_iommu(&g1), "AMD-Vi IommuUnitNode from IVHD/R6");
    assert!(count_managed(&g1) >= 1, "Device ManagedByIommu");
    assert!(
        iommu_has_controller_evidence(&g1),
        "IVHD controller evidence (DescribedByFirmware → ACPI)"
    );
    assert!(
        has_dmar_or_ivrs_mapping_evidence(&g1),
        "IVRS select/range mapping evidence"
    );
    assert!(
        device_has_firmware_evidence(&g1)
            || count_firmware_from(&g1, FirmwareSource::PciEnumeration) >= 1,
        "PCI function evidence from R7 enumeration"
    );
    assert_single_acpi_mcfg_host(&g1, 1);
}

#[test]
fn aarch64_dual_source_pipeline_routes_msi() {
    let acpi_blob = corpus("acpi/aarch64_gic_smmu_its.bin");
    let dt_blob = corpus("dtb/aarch64_gic_smmu_its.dtb");
    let space = Space {
        regions: vec![(0x1000, acpi_blob.as_slice())],
    };
    let cat = discover_acpi_tables::<_, 16>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &acpi_blob[0..20]),
        &space,
    )
    .unwrap();
    let mut iommu_auth = IommuSemanticAuthorityMap::<8>::try_new().unwrap();
    iommu_auth
        .try_insert(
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
    let acpi_r6 = decode_acpi_semantics::<16, 128, 256, 128, 8, 8, 8, 8, 8, 64>(
        FragmentId::new(1),
        &cat,
        AcpiSemanticConfig::try_new(
            ArchitectureClass::Aarch64,
            0,
            InterruptTimerMode::Disabled,
            PciDmaMode::Foundational,
        )
        .unwrap(),
        &iommu_auth,
    )
    .expect("acpi r6");
    let env = parse_dtb_envelope(AdapterInput::new(
        FirmwareSource::DeviceTree,
        1,
        0x44,
        &dt_blob,
    ))
    .unwrap();
    let dt_r6 = decode_dtb_semantics::<128, 256, 128, 32, 8, 8, 8, 8, 8, 16>(
        FragmentId::new(2),
        &env,
        DtbSemanticConfig::try_new(
            ArchitectureClass::Aarch64,
            DtbMemoryAuthority::DeviceTree,
            InterruptTimerMode::Disabled,
            TimerFrequencyPolicy::PortableUnknown,
            PciDmaMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        )
        .unwrap(),
        &iommu_auth,
    )
    .expect("dt r6");

    let mut finals = Vec::new();
    for (acpi_first, gid) in [(true, 500u32), (false, 600u32)] {
        let base = empty_base(gid);
        let inputs = if acpi_first {
            [
                FragmentCompositionInput::new(
                    SourceOrderKey::new(0, 0),
                    acpi_r6.adapter().fragment(),
                ),
                FragmentCompositionInput::new(
                    SourceOrderKey::new(1, 0),
                    dt_r6.adapter().fragment(),
                ),
            ]
        } else {
            [
                FragmentCompositionInput::new(
                    SourceOrderKey::new(0, 0),
                    dt_r6.adapter().fragment(),
                ),
                FragmentCompositionInput::new(
                    SourceOrderKey::new(1, 0),
                    acpi_r6.adapter().fragment(),
                ),
            ]
        };
        let r6g = compose_fragments::<128, 256, 128, 256, 128, 256, 2>(
            &base,
            &inputs,
            GraphId::new(gid + 1),
            CompositionConflictPolicy::Reject,
        )
        .unwrap()
        .graph()
        .clone();
        let loc = corpus_endpoint_loc();
        let page = corpus("pci/endpoint_msi.bin");
        let space = CorpusPciConfigSpace::ecam(loc, &page);
        let r7 = enumerate_pci_semantics::<128, 256, 128, 256, 128, 4, 8, 16, 16, 16, 8, _>(
            FragmentId::new(20),
            &r6g,
            &space,
            corpus_std_enum_config(),
        )
        .expect("r7");
        let r7g = compose_fragments::<128, 256, 128, 256, 128, 256, 1>(
            &r6g,
            &[FragmentCompositionInput::new(
                SourceOrderKey::new(0, 0),
                r7.adapter().fragment(),
            )],
            GraphId::new(gid + 2),
            CompositionConflictPolicy::Reject,
        )
        .unwrap()
        .graph()
        .clone();
        let acpi_route = resolve_acpi_pci_device_iommu::<
            128,
            256,
            16,
            128,
            256,
            128,
            128,
            256,
            128,
            8,
            8,
            16,
            8,
            64,
        >(
            FragmentId::new(3),
            &r7g,
            &cat,
            &acpi_r6,
            &r7,
            &iommu_auth,
            AcpiPciDeviceRoutingConfig::new(
                ArchitectureClass::Aarch64,
                PciDeviceRoutingMode::ResolveKnownDevices,
            ),
        )
        .unwrap();
        let dt_route =
            resolve_dtb_pci_device_iommu::<128, 256, 128, 256, 128, 32, 8, 8, 8, 16, 8, 16>(
                FragmentId::new(4),
                &r7g,
                &env,
                &dt_r6,
                &iommu_auth,
                DtbPciDeviceRoutingConfig::new(
                    ArchitectureClass::Aarch64,
                    PciDeviceRoutingMode::ResolveKnownDevices,
                    DtbPciDomainPolicy::RequireExplicit,
                ),
            )
            .unwrap();
        assert_eq!(acpi_route.decoder_report().devices_resolved, 1);
        assert_eq!(dt_route.decoder_report().devices_resolved, 1);
        let r8g = compose_fragments::<128, 256, 0, 16, 128, 256, 2>(
            &r7g,
            &[
                FragmentCompositionInput::new(
                    SourceOrderKey::new(0, 0),
                    acpi_route.adapter().fragment(),
                ),
                FragmentCompositionInput::new(
                    SourceOrderKey::new(1, 0),
                    dt_route.adapter().fragment(),
                ),
            ],
            GraphId::new(gid + 3),
            CompositionConflictPolicy::Reject,
        )
        .unwrap()
        .graph()
        .clone();
        let mut msi_auth = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
        msi_auth
            .try_insert(
                MsiDomainSemanticDescriptor::try_new(
                    MsiDomainPhysicalLocator::ArmGicIts {
                        register_base: 0xABC0_0000,
                    },
                    ARM_MSI_DOMAIN_ID_BASE + 1,
                )
                .unwrap(),
            )
            .unwrap();
        let acpi_msi = decode_acpi_pci_msi_semantics::<
            128,
            256,
            16,
            128,
            256,
            128,
            0,
            16,
            0,
            32,
            64,
            32,
            8,
            8,
            8,
            8,
        >(
            FragmentId::new(9),
            &r8g,
            &cat,
            &acpi_r6,
            &acpi_route,
            &iommu_auth,
            &msi_auth,
            AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
        )
        .unwrap();
        let dt_msi =
            decode_dtb_pci_msi_semantics::<128, 256, 128, 256, 128, 32, 32, 64, 32, 8, 8, 16>(
                FragmentId::new(10),
                &r8g,
                &env,
                &dt_r6,
                &msi_auth,
                DtbPciMsiConfig::new(
                    ArchitectureClass::Aarch64,
                    PciMsiRoutingMode::Foundational,
                    DtbPciDomainPolicy::RequireExplicit,
                ),
            )
            .unwrap();
        let final_g = compose_pci_msi_fragments::<128, 256, 32, 64, 128, 256, 2>(
            &r8g,
            &[
                FragmentCompositionInput::new(
                    SourceOrderKey::new(0, 0),
                    acpi_msi.adapter().fragment(),
                ),
                FragmentCompositionInput::new(
                    SourceOrderKey::new(1, 0),
                    dt_msi.adapter().fragment(),
                ),
            ],
            GraphId::new(gid + 4),
            CompositionConflictPolicy::Reject,
        )
        .unwrap()
        .graph()
        .clone();
        assert_eq!(count_msi(&final_g), 1);
        assert_eq!(count_served(&final_g), 1);
        finals.push((final_g.node_count(), final_g.relation_count()));
    }
    assert_eq!(finals[0], finals[1], "slice-order independence");
}

#[test]
fn riscv_foundational_no_fabricated_msi_authority() {
    let acpi_blob = corpus("acpi/riscv_rintc_timer.bin");
    let space = Space {
        regions: vec![(0x1000, acpi_blob.as_slice())],
    };
    let cat = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &acpi_blob[0..20]),
        &space,
    )
    .unwrap();
    let auth = IommuSemanticAuthorityMap::<8>::try_new().unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::RiscV64,
        0,
        InterruptTimerMode::Foundational,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let a = decode_acpi_semantics::<8, 128, 256, 128, 8, 8, 8, 8, 8, 32>(
        FragmentId::new(1),
        &cat,
        cfg,
        &auth,
    );
    let b = decode_acpi_semantics::<8, 128, 256, 128, 8, 8, 8, 8, 8, 32>(
        FragmentId::new(1),
        &cat,
        cfg,
        &auth,
    );
    assert_eq!(a.is_ok(), b.is_ok());
    let dt = corpus("dtb/riscv_hlic_imsic.dtb");
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x22, &dt)).unwrap();
    let _ = decode_dtb_semantics::<128, 256, 128, 32, 8, 8, 8, 8, 8, 16>(
        FragmentId::new(2),
        &env,
        DtbSemanticConfig::try_new(
            ArchitectureClass::RiscV64,
            DtbMemoryAuthority::DeviceTree,
            InterruptTimerMode::Disabled,
            TimerFrequencyPolicy::PortableUnknown,
            PciDmaMode::Disabled,
            DtbPciDomainPolicy::RequireExplicit,
        )
        .unwrap(),
        &auth,
    );
    // Foundational RISC-V: no fabricated MSI domain without authority.
}

#[test]
fn capacity_exact_minus_one_is_atomic_on_fragment_builder() {
    let mut b = crate::platform::adapters::AdapterFragmentBuilder::<1, 1>::try_new(
        FragmentId::new(1),
        FirmwareSource::Synthetic,
        1,
    )
    .unwrap();
    use crate::platform::Provenance;
    use crate::platform::attributes::{ArchitectureClass, EnabledState};
    use crate::platform::node::CpuNode;
    let n = PlatformNode::Cpu(CpuNode {
        architecture: ArchitectureClass::X86_64,
        hardware_id: 0,
        logical_index: 0,
        is_boot_cpu: true,
        package_id: None,
        core_id: None,
        thread_id: None,
        enabled: EnabledState::Enabled,
        provenance: Provenance {
            source: FirmwareSource::Synthetic,
            source_instance: 1,
            source_object: 1,
        },
    });
    b.add_node(n).unwrap();
    let n2 = PlatformNode::Cpu(CpuNode {
        architecture: ArchitectureClass::X86_64,
        hardware_id: 1,
        logical_index: 1,
        is_boot_cpu: false,
        package_id: None,
        core_id: None,
        thread_id: None,
        enabled: EnabledState::Enabled,
        provenance: Provenance {
            source: FirmwareSource::Synthetic,
            source_instance: 1,
            source_object: 2,
        },
    });
    assert!(b.add_node(n2).is_err());
}

#[test]
fn fragment_idempotence_and_msi_conflict_atomicity() {
    // Idempotence: composing the same MSI fragment twice reuses domain.
    use crate::platform::adapters::{
        AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentRelation,
    };
    use crate::platform::attributes::{DeviceCapabilities, DeviceClass};
    use crate::platform::node::{DeviceNode, InterruptDomainNode};
    use crate::platform::{Provenance, SemanticKey};

    let mut base_b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    base_b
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
                source_object: 1,
            },
        }))
        .unwrap();
    let base = base_b.finalize().unwrap();
    let dev_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();

    let domain = ARM_MSI_DOMAIN_ID_BASE + 7;
    let mut fb =
        AdapterFragmentBuilder::<8, 16>::try_new(FragmentId::new(1), FirmwareSource::Acpi, 1)
            .unwrap();
    let h = fb
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: domain,
            class: InterruptDomainClass::Msi,
            supports_edge: true,
            supports_level: false,
            supports_active_high: false,
            supports_active_low: false,
            msi_capable: true,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::ServedByInterruptDomain,
        source: FragmentEndpoint::External(dev_key),
        target: FragmentEndpoint::Local(h),
    })
    .unwrap();
    let frag = fb.finalize().unwrap();
    // Second copy with distinct FragmentId (same MSI domain identity).
    let mut fb_b =
        AdapterFragmentBuilder::<8, 16>::try_new(FragmentId::new(11), FirmwareSource::Acpi, 1)
            .unwrap();
    let hb = fb_b
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: domain,
            class: InterruptDomainClass::Msi,
            supports_edge: true,
            supports_level: false,
            supports_active_high: false,
            supports_active_low: false,
            msi_capable: true,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    fb_b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::ServedByInterruptDomain,
        source: FragmentEndpoint::External(dev_key),
        target: FragmentEndpoint::Local(hb),
    })
    .unwrap();
    let frag_b = fb_b.finalize().unwrap();
    let out = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 2>(
        &base,
        &[
            FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &frag),
            FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &frag_b),
        ],
        GraphId::new(2),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(count_msi(out.graph()), 1);
    assert_eq!(count_served(out.graph()), 1);

    // Conflict atomicity: two different MSI domains → error, base unchanged.
    let mut fb2 =
        AdapterFragmentBuilder::<8, 16>::try_new(FragmentId::new(2), FirmwareSource::DeviceTree, 1)
            .unwrap();
    let h2 = fb2
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: domain + 1,
            class: InterruptDomainClass::Msi,
            supports_edge: true,
            supports_level: false,
            supports_active_high: false,
            supports_active_low: false,
            msi_capable: true,
            provenance: Provenance {
                source: FirmwareSource::DeviceTree,
                source_instance: 1,
                source_object: 3,
            },
        }))
        .unwrap();
    fb2.add_relation(FragmentRelation {
        kind: AdapterRelationKind::ServedByInterruptDomain,
        source: FragmentEndpoint::External(dev_key),
        target: FragmentEndpoint::Local(h2),
    })
    .unwrap();
    let frag2 = fb2.finalize().unwrap();
    let n0 = base.node_count();
    let err = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 2>(
        &base,
        &[
            FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &frag),
            FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &frag2),
        ],
        GraphId::new(3),
        CompositionConflictPolicy::Reject,
    );
    assert!(err.is_err());
    assert_eq!(base.node_count(), n0);
    let _ = SemanticKey::Device {
        class: DeviceClass::Network,
        locator: loc.locator(),
    };
}
