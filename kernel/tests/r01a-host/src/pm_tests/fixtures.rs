//! Positive and malformed synthetic fixture matrix (P1-R5).

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    MemoryAttributes, MemoryKind,
};
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, MemoryRegionNode, NodeKind, PlatformNode,
};
use crate::platform::provenance::{FirmwareSource, Provenance};
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::synthetic::acpi_like;
use crate::platform::synthetic::device_tree_like;
use crate::platform::synthetic::fixtures::{
    self, ACPI_LIKE_NODES, ACPI_LIKE_RELATIONS, COMPREHENSIVE_NODES, COMPREHENSIVE_RELATIONS,
    DEEP_HIERARCHY_NODES, DEEP_HIERARCHY_RELATIONS, MINIMAL_NODES, MINIMAL_RELATIONS,
    VIRTUAL_PLATFORM_NODES, VIRTUAL_PLATFORM_RELATIONS, WIDE_HIERARCHY_CHILDREN,
    WIDE_HIERARCHY_NODES, WIDE_HIERARCHY_RELATIONS, WITHOUT_IOMMU_NODES, WITHOUT_IOMMU_RELATIONS,
    WITHOUT_NUMA_NODES, WITHOUT_NUMA_RELATIONS,
};
use crate::platform::{GraphId, PlatformError, PlatformGraphBuilder};

fn p() -> Provenance {
    Provenance::synthetic(0, 0)
}

/// Shared positive path: build → counts → structural → finalize → query → snapshot.
fn assert_positive_fixture<const N: usize, const R: usize>(
    builder: PlatformGraphBuilder<N, R>,
    expect_nodes: usize,
    expect_relations: usize,
) {
    assert_eq!(builder.node_count(), expect_nodes);
    assert_eq!(builder.relation_count(), expect_relations);
    builder.validate_structural().expect("structural");
    let graph = builder.finalize().expect("finalize");
    assert_eq!(graph.node_count(), expect_nodes);
    assert_eq!(graph.relation_count(), expect_relations);
    assert!(graph.is_finalized());

    let view = graph.query_view().expect("query_view");
    assert_eq!(view.node_count(), expect_nodes);
    assert_eq!(view.relation_count(), expect_relations);
    assert_eq!(view.iter_nodes().count(), expect_nodes);
    assert_eq!(view.iter_relations().count(), expect_relations);

    let snap = CanonicalSnapshot::<N, R>::from_graph(&graph).expect("snapshot");
    assert_eq!(snap.node_count(), expect_nodes);
    assert_eq!(snap.relation_count(), expect_relations);
}

// -----------------------------------------------------------------------------
// Positive fixtures
// -----------------------------------------------------------------------------

#[test]
fn fixture_minimal() {
    let b: PlatformGraphBuilder<8, 8> = fixtures::build_minimal().unwrap();
    assert_positive_fixture(b, MINIMAL_NODES, MINIMAL_RELATIONS);
}

#[test]
fn fixture_without_numa() {
    let b: PlatformGraphBuilder<16, 16> = fixtures::build_without_numa().unwrap();
    // Characteristic: no Numa nodes.
    let g = {
        let graph = b.finalize().unwrap();
        assert_eq!(graph.node_count(), WITHOUT_NUMA_NODES);
        assert_eq!(graph.relation_count(), WITHOUT_NUMA_RELATIONS);
        assert_eq!(
            graph
                .iter_nodes()
                .filter(|(_, n)| n.kind() == NodeKind::Numa)
                .count(),
            0
        );
        graph
    };
    let view = g.query_view().unwrap();
    let snap = CanonicalSnapshot::<16, 16>::from_graph(&g).unwrap();
    assert_eq!(view.node_count(), WITHOUT_NUMA_NODES);
    assert_eq!(snap.node_count(), WITHOUT_NUMA_NODES);
    assert_eq!(snap.relation_count(), WITHOUT_NUMA_RELATIONS);
}

#[test]
fn fixture_without_iommu() {
    let b: PlatformGraphBuilder<16, 16> = fixtures::build_without_iommu().unwrap();
    let graph = b.finalize().unwrap();
    assert_eq!(graph.node_count(), WITHOUT_IOMMU_NODES);
    assert_eq!(graph.relation_count(), WITHOUT_IOMMU_RELATIONS);
    assert_eq!(
        graph
            .iter_nodes()
            .filter(|(_, n)| n.kind() == NodeKind::Iommu)
            .count(),
        0
    );
    assert!(!graph
        .iter_relations()
        .any(|r| r.kind == RelationKind::ManagedByIommu));
    let _ = graph.query_view().unwrap();
    let snap = CanonicalSnapshot::<16, 16>::from_graph(&graph).unwrap();
    assert_eq!(snap.node_count(), WITHOUT_IOMMU_NODES);
    assert_eq!(snap.relation_count(), WITHOUT_IOMMU_RELATIONS);
}

#[test]
fn fixture_virtual_platform() {
    let b: PlatformGraphBuilder<16, 16> = fixtures::build_virtual_platform().unwrap();
    let graph = b.finalize().unwrap();
    assert_eq!(graph.node_count(), VIRTUAL_PLATFORM_NODES);
    assert_eq!(graph.relation_count(), VIRTUAL_PLATFORM_RELATIONS);

    // Hypervisor provenance is diagnostic only; present on nodes.
    assert!(graph
        .iter_nodes()
        .all(|(_, n)| n.provenance().source == FirmwareSource::Hypervisor));

    let view = graph.query_view().unwrap();
    let bus = graph
        .iter_nodes()
        .find(|(_, n)| n.kind() == NodeKind::Bus)
        .map(|(id, _)| id)
        .expect("virtual bus");
    let mut devices = 0usize;
    for item in view.devices_on_bus(bus).unwrap() {
        let (_id, d) = item.unwrap();
        assert_eq!(d.class, DeviceClass::Virtual);
        devices += 1;
    }
    assert_eq!(devices, 2);

    let snap = CanonicalSnapshot::<16, 16>::from_graph(&graph).unwrap();
    assert_eq!(snap.node_count(), VIRTUAL_PLATFORM_NODES);
    assert_eq!(snap.relation_count(), VIRTUAL_PLATFORM_RELATIONS);
}

#[test]
fn fixture_deep_hierarchy() {
    let b: PlatformGraphBuilder<80, 80> = fixtures::build_deep_hierarchy().unwrap();
    assert_eq!(b.node_count(), DEEP_HIERARCHY_NODES);
    assert_eq!(b.relation_count(), DEEP_HIERARCHY_RELATIONS);
    // depth = relations along chain = 69 > 64
    const _: () = assert!(DEEP_HIERARCHY_RELATIONS > 64);
    assert_positive_fixture(b, DEEP_HIERARCHY_NODES, DEEP_HIERARCHY_RELATIONS);
}

#[test]
fn fixture_wide_hierarchy() {
    let b: PlatformGraphBuilder<64, 64> = fixtures::build_wide_hierarchy().unwrap();
    const _: () = assert!(WIDE_HIERARCHY_CHILDREN > 32);
    let graph = b.finalize().unwrap();
    assert_eq!(graph.node_count(), WIDE_HIERARCHY_NODES);
    assert_eq!(graph.relation_count(), WIDE_HIERARCHY_RELATIONS);

    let view = graph.query_view().unwrap();
    let bus = graph
        .iter_nodes()
        .find(|(_, n)| n.kind() == NodeKind::Bus)
        .map(|(id, _)| id)
        .expect("root bus");

    let mut count = 0usize;
    for item in view.devices_on_bus(bus).unwrap() {
        let _ = item.unwrap();
        count += 1;
    }
    assert_eq!(count, WIDE_HIERARCHY_CHILDREN);

    let snap = CanonicalSnapshot::<64, 64>::from_graph(&graph).unwrap();
    assert_eq!(snap.node_count(), WIDE_HIERARCHY_NODES);
    assert_eq!(snap.relation_count(), WIDE_HIERARCHY_RELATIONS);
}

#[test]
fn fixture_comprehensive() {
    let b: PlatformGraphBuilder<32, 32> = fixtures::build_comprehensive().unwrap();
    assert_eq!(b.node_count(), COMPREHENSIVE_NODES);
    assert_eq!(b.relation_count(), COMPREHENSIVE_RELATIONS);
    b.validate_structural().unwrap();
    let graph = b.finalize().unwrap();

    // All nine NodeKind present.
    let kinds = [
        NodeKind::Cpu,
        NodeKind::MemoryRegion,
        NodeKind::Numa,
        NodeKind::InterruptDomain,
        NodeKind::Timer,
        NodeKind::Bus,
        NodeKind::Device,
        NodeKind::Iommu,
        NodeKind::Firmware,
    ];
    for kind in kinds {
        assert!(
            graph.iter_nodes().any(|(_, n)| n.kind() == kind),
            "missing kind {kind:?}"
        );
    }

    // All nine RelationKind present at least once.
    let rkinds = [
        RelationKind::Contains,
        RelationKind::ChildOf,
        RelationKind::AttachedToBus,
        RelationKind::BelongsToNuma,
        RelationKind::ServedByInterruptDomain,
        RelationKind::ManagedByIommu,
        RelationKind::BackedByMemory,
        RelationKind::DescribedByFirmware,
        RelationKind::AliasOf,
    ];
    for kind in rkinds {
        assert!(
            graph.iter_relations().any(|r| r.kind == kind),
            "missing relation {kind:?}"
        );
    }

    // Bus×2, Device×2, Firmware×2
    assert_eq!(
        graph
            .iter_nodes()
            .filter(|(_, n)| n.kind() == NodeKind::Bus)
            .count(),
        2
    );
    assert_eq!(
        graph
            .iter_nodes()
            .filter(|(_, n)| n.kind() == NodeKind::Device)
            .count(),
        2
    );
    assert_eq!(
        graph
            .iter_nodes()
            .filter(|(_, n)| n.kind() == NodeKind::Firmware)
            .count(),
        2
    );

    let view = graph.query_view().unwrap();
    assert_eq!(view.node_count(), COMPREHENSIVE_NODES);
    let snap = CanonicalSnapshot::<32, 32>::from_graph(&graph).unwrap();
    assert_eq!(snap.node_count(), COMPREHENSIVE_NODES);
    assert_eq!(snap.relation_count(), COMPREHENSIVE_RELATIONS);
}

#[test]
fn fixture_acpi_like_and_device_tree_like() {
    let acpi: PlatformGraphBuilder<32, 64> = acpi_like::build_acpi_like().unwrap();
    let dt: PlatformGraphBuilder<32, 64> = device_tree_like::build_device_tree_like().unwrap();
    assert_eq!(acpi.node_count(), ACPI_LIKE_NODES);
    assert_eq!(acpi.relation_count(), ACPI_LIKE_RELATIONS);
    assert_eq!(dt.node_count(), ACPI_LIKE_NODES);
    assert_eq!(dt.relation_count(), ACPI_LIKE_RELATIONS);

    let g_acpi = acpi.finalize().unwrap();
    let g_dt = dt.finalize().unwrap();
    let s_acpi = CanonicalSnapshot::<32, 64>::from_graph(&g_acpi).unwrap();
    let s_dt = CanonicalSnapshot::<32, 64>::from_graph(&g_dt).unwrap();
    assert_eq!(s_acpi, s_dt);
    let _ = g_acpi.query_view().unwrap();
    let _ = g_dt.query_view().unwrap();
}

// -----------------------------------------------------------------------------
// Architecture classes (no architecture-specific validation)
// -----------------------------------------------------------------------------

#[test]
fn architecture_classes_build_without_architecture_specific_assumptions() {
    let classes = [
        ArchitectureClass::X86_64,
        ArchitectureClass::Aarch64,
        ArchitectureClass::RiscV64,
        ArchitectureClass::Synthetic,
        ArchitectureClass::Unknown(7),
    ];

    let mut snapshots = [None, None, None, None, None];

    for (i, arch) in classes.iter().enumerate() {
        let mut b: PlatformGraphBuilder<4, 4> =
            PlatformGraphBuilder::try_new(GraphId::new(700 + i as u32)).unwrap();
        b.add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            0xA000 + i as u64,
            EnabledState::Enabled,
            true,
            *arch,
            p(),
        )))
        .unwrap();
        let g = b.finalize().unwrap();
        let _ = g.query_view().unwrap();
        let snap = CanonicalSnapshot::<4, 4>::from_graph(&g).unwrap();
        snapshots[i] = Some(snap);
    }

    // Different architectures produce different snapshots (architecture is semantic).
    for i in 0..classes.len() {
        for j in (i + 1)..classes.len() {
            assert_ne!(
                snapshots[i].as_ref().unwrap(),
                snapshots[j].as_ref().unwrap(),
                "arch {i} vs {j}"
            );
        }
    }
}

// -----------------------------------------------------------------------------
// Empty graph
// -----------------------------------------------------------------------------

#[test]
fn empty_graph_can_finalize_query_and_snapshot() {
    let b = PlatformGraphBuilder::<0, 0>::try_new(GraphId::new(0)).unwrap();
    let g = b.finalize().unwrap();
    assert_eq!(g.node_count(), 0);
    assert_eq!(g.relation_count(), 0);

    let view = g.query_view().unwrap();
    assert_eq!(view.node_count(), 0);
    assert_eq!(view.relation_count(), 0);

    let mut nodes = view.iter_nodes();
    assert!(nodes.next().is_none());
    assert!(nodes.next().is_none());
    let mut rels = view.iter_relations();
    assert!(rels.next().is_none());
    assert!(rels.next().is_none());

    let snap = CanonicalSnapshot::<0, 0>::from_graph(&g).unwrap();
    assert_eq!(snap.node_count(), 0);
    assert_eq!(snap.relation_count(), 0);

    // Debug must not panic.
    let _ = format!("{:?}", g);
    let _ = format!("{:?}", view.graph_id());
}

// -----------------------------------------------------------------------------
// Malformed scenarios (public API rejections — no finalized invalid graph)
// -----------------------------------------------------------------------------

#[test]
fn malformed_cycle_rejected_on_finalize() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(900)).unwrap();
    let a = b
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: 1,
            object_tag: 1,
            provenance: p(),
        }))
        .unwrap();
    let c = b
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: 2,
            object_tag: 2,
            provenance: p(),
        }))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, a, c))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, c, a))
        .unwrap();
    assert_eq!(b.finalize().err(), Some(PlatformError::HierarchicalCycle));
}

#[test]
fn malformed_memory_overflow_on_add_node() {
    let mut b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(GraphId::new(901)).unwrap();
    let err = b
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            u64::MAX,
            1,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            p(),
        )))
        .unwrap_err();
    assert_eq!(err, PlatformError::AddressOverflow);
    assert_eq!(b.node_count(), 0);
}

#[test]
fn malformed_memory_overlap_atomic() {
    let mut b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(GraphId::new(902)).unwrap();
    b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1000,
        0x1000,
        MemoryKind::Usable,
        MemoryAttributes::empty(),
        p(),
    )))
    .unwrap();
    let err = b
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1800,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            p(),
        )))
        .unwrap_err();
    assert_eq!(err, PlatformError::InvalidMemoryOverlap);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn malformed_invalid_pci_bdf() {
    let mut b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(GraphId::new(903)).unwrap();
    let err = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Pci {
                segment: 0,
                bus: 0,
                device: 32,
                function: 0,
            },
            DeviceCapabilities::from_bits(0),
            p(),
        )))
        .unwrap_err();
    assert_eq!(err, PlatformError::InvalidPciBdf);

    let err2 = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Pci {
                segment: 0,
                bus: 0,
                device: 1,
                function: 8,
            },
            DeviceCapabilities::from_bits(0),
            p(),
        )))
        .unwrap_err();
    assert_eq!(err2, PlatformError::InvalidPciBdf);
    assert_eq!(b.node_count(), 0);
}

#[test]
fn malformed_incompatible_relation() {
    let mut b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(GraphId::new(904)).unwrap();
    let cpu = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            true,
            ArchitectureClass::Synthetic,
            p(),
        )))
        .unwrap();
    let bus = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(),
        }))
        .unwrap();
    // CPU AttachedToBus Bus is matrix-incompatible.
    let err = b
        .add_relation(Relation::new(RelationKind::AttachedToBus, cpu, bus))
        .unwrap_err();
    assert_eq!(err, PlatformError::IncompatibleRelation);
    assert_eq!(b.relation_count(), 0);
    // Builder remains usable.
    let mem = b
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x2000,
            0x100,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            p(),
        )))
        .unwrap();
    assert_eq!(b.node_count(), 3);
    let _ = mem;
}

#[test]
fn malformed_node_capacity_exceeded() {
    let mut b: PlatformGraphBuilder<1, 4> =
        PlatformGraphBuilder::try_new(GraphId::new(905)).unwrap();
    b.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        1,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p(),
    )))
    .unwrap();
    let err = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            2,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            p(),
        )))
        .unwrap_err();
    assert_eq!(err, PlatformError::NodeCapacityExceeded);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn malformed_relation_capacity_exceeded() {
    let mut b: PlatformGraphBuilder<4, 1> =
        PlatformGraphBuilder::try_new(GraphId::new(906)).unwrap();
    let d0 = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Platform {
                namespace: 0,
                identifier: 0,
            },
            DeviceCapabilities::from_bits(0),
            p(),
        )))
        .unwrap();
    let d1 = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Storage,
            DeviceLocator::Platform {
                namespace: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(),
        )))
        .unwrap();
    let d2 = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Input,
            DeviceLocator::Platform {
                namespace: 0,
                identifier: 2,
            },
            DeviceCapabilities::from_bits(0),
            p(),
        )))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AliasOf, d0, d1))
        .unwrap();
    let err = b
        .add_relation(Relation::new(RelationKind::AliasOf, d1, d2))
        .unwrap_err();
    assert_eq!(err, PlatformError::RelationCapacityExceeded);
    assert_eq!(b.relation_count(), 1);
    assert_eq!(b.node_count(), 3);
}
