#![allow(clippy::err_expect)]
//! Whole-host IOMMU inheritance for PCI enumeration (P2-R7).

use crate::platform::adapters::{
    AdapterError, AdapterRelationKind, FragmentId, PciBarEvidenceMode, PciCapabilityDiscovery,
    PciConfigAccess, PciConfigLayout, PciConfigRequest, PciEnumerationConfig, PciEnumerationMode,
    PciExtendedCapabilityDiscovery, PciIommuInheritance, PciLocation, SemanticSourceObjectOrigin,
    enumerate_pci_semantics, pci_host_bus_id,
};
use crate::platform::attributes::BusClass;
use crate::platform::node::{BusNode, IommuUnitNode};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
    RelationKind,
};

struct Synth {
    page: [u8; 256],
    loc: PciLocation,
}

impl PciConfigAccess for Synth {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<(), AdapterError> {
        if request.location() != self.loc {
            buffer.fill(0xFF);
            return Ok(());
        }
        let off = request.offset() as usize;
        buffer.copy_from_slice(&self.page[off..off + buffer.len()]);
        Ok(())
    }
}

fn ep_page() -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&0x8086u16.to_le_bytes());
    p[2..4].copy_from_slice(&0x1000u16.to_le_bytes());
    p[11] = 0x02;
    p
}

fn host_only() -> PlatformGraph<16, 32> {
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(1)).unwrap();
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
    b.finalize().unwrap()
}

fn host_with_iommu() -> PlatformGraph<16, 32> {
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(2)).unwrap();
    let host = b
        .add_node(PlatformNode::Bus(BusNode {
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
    b.add_relation(crate::platform::Relation {
        kind: RelationKind::ManagedByIommu,
        source: host,
        target: iommu,
        flags: 0,
    })
    .unwrap();
    b.finalize().unwrap()
}

fn cfg(mode: PciIommuInheritance) -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::Disabled,
        PciCapabilityDiscovery::Disabled,
        mode,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap()
}

fn space() -> Synth {
    Synth {
        page: ep_page(),
        loc: PciLocation::try_new(0, 0, 1, 0).unwrap(),
    }
}

fn run(
    base: &PlatformGraph<16, 32>,
    mode: PciIommuInheritance,
) -> crate::platform::adapters::SemanticAdapterOutput<
    64,
    128,
    64,
    crate::platform::adapters::PciEnumerationReport,
> {
    enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        base,
        &space(),
        cfg(mode),
    )
    .unwrap()
}

#[test]
fn inheritance_disabled() {
    let out = run(&host_with_iommu(), PciIommuInheritance::Disabled);
    assert_eq!(out.decoder_report().imported_iommu_units, 0);
    assert_eq!(out.decoder_report().device_iommu_relations, 0);
    assert!(
        !out.adapter()
            .fragment()
            .iter_nodes()
            .any(|(_, n)| matches!(n, PlatformNode::Iommu(_)))
    );
}

#[test]
fn host_without_manager() {
    let out = run(&host_only(), PciIommuInheritance::WholeHostOnly);
    assert_eq!(out.decoder_report().imported_iommu_units, 0);
    assert_eq!(out.decoder_report().device_iommu_relations, 0);
    assert_eq!(out.decoder_report().device_iommu_relations_deferred, 1);
}

#[test]
fn host_with_one_manager() {
    let out = run(&host_with_iommu(), PciIommuInheritance::WholeHostOnly);
    assert_eq!(out.decoder_report().imported_iommu_units, 1);
    assert_eq!(out.decoder_report().hosts_with_whole_iommu, 1);
    assert!(out.decoder_report().device_iommu_relations >= 1);
    assert!(out.decoder_report().bus_iommu_relations >= 1);
}

#[test]
fn imported_iommu_semantic_equality() {
    let out = run(&host_with_iommu(), PciIommuInheritance::WholeHostOnly);
    let unit = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(u) => Some(u),
            _ => None,
        })
        .unwrap();
    assert_eq!(unit.unit_id, 7);
    assert_eq!(unit.input_address_width, 48);
    assert!(unit.coherency);
    assert_eq!(unit.provenance.source, FirmwareSource::PciEnumeration);
}

#[test]
fn every_device_inherits() {
    let out = run(&host_with_iommu(), PciIommuInheritance::WholeHostOnly);
    let devices: Vec<_> = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(id, n)| match n {
            PlatformNode::Device(_) => Some(id),
            _ => None,
        })
        .collect();
    assert!(!devices.is_empty());
    for dev in devices {
        assert!(out.adapter().fragment().iter_relations().any(|r| {
            r.kind == AdapterRelationKind::IommuManager
                && matches!(r.source, crate::platform::adapters::FragmentEndpoint::Local(s) if s == dev)
        }));
    }
}

#[test]
fn imported_iommu_evidence() {
    let out = run(&host_with_iommu(), PciIommuInheritance::WholeHostOnly);
    assert!(out.source_objects().iter().any(|b| matches!(
        b.origin(),
        SemanticSourceObjectOrigin::PciImportedIommu { unit_id: 7 }
    )));
}

#[test]
fn no_partial_rid_claim_without_whole_host() {
    // Host present, IOMMU unit present, but no ManagedByIommu on host.
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(3)).unwrap();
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
    b.add_node(PlatformNode::Iommu(IommuUnitNode {
        unit_id: 99,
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
    let base = b.finalize().unwrap();
    let out = run(&base, PciIommuInheritance::WholeHostOnly);
    assert_eq!(out.decoder_report().device_iommu_relations, 0);
    assert_eq!(out.decoder_report().device_iommu_relations_deferred, 1);
    assert_eq!(out.decoder_report().imported_iommu_units, 0);
}

#[test]
fn manager_target_not_iommu_rejected() {
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(4)).unwrap();
    let host = b
        .add_node(PlatformNode::Bus(BusNode {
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
    // Invalid: ManagedByIommu to another bus — model may reject at finalize.
    // Build with two hosts and force relation if builder allows.
    let other = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: pci_host_bus_id(PciConfigLayout::Cam, 0, 0).unwrap(),
            class: BusClass::Pci,
            addressing_domain: 1,
            hotplug_capable: false,
            dma_capable: true,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 3,
            },
        }))
        .unwrap();
    // RelationKind::ManagedByIommu accepts only Iommu target — builder should reject.
    let rel = b.add_relation(crate::platform::Relation {
        kind: RelationKind::ManagedByIommu,
        source: host,
        target: other,
        flags: 0,
    });
    assert!(rel.is_err());
}
