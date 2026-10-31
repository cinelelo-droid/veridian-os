//! Integration tests for the finalized graph query API and iterator contracts.

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::error::PlatformError;
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
    MemoryRegionNode, NodeKind, NumaNode, PlatformNode, SemanticKey,
};
use crate::platform::provenance::{FirmwareSource, Provenance};
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::{
    FinalizedGraphView, GraphId, NodeId, NodeIter, PlatformGraphBuilder, RelationIter,
};

const N: usize = 64;
const R: usize = 128;

// -----------------------------------------------------------------------------
// Main query fixture (§25)
// -----------------------------------------------------------------------------

struct QueryFixture {
    graph: crate::platform::PlatformGraph<N, R>,
    cpu0: NodeId,
    cpu1: NodeId,
    numa: NodeId,
    bus0: NodeId,
    bus1: NodeId,
    dev0: NodeId,
    dev1: NodeId,
    dev2: NodeId,
    iommu: NodeId,
    int0: NodeId,
    int1: NodeId,
    mem: NodeId,
    fw0: NodeId,
    fw1: NodeId,
}

fn p_acpi(obj: u64) -> Provenance {
    Provenance::acpi_like(0, obj)
}

fn p_dt(obj: u64) -> Provenance {
    Provenance::device_tree_like(0, obj)
}

fn build_query_fixture() -> QueryFixture {
    let mut b: PlatformGraphBuilder<N, R> =
        PlatformGraphBuilder::try_new(GraphId::new(100)).unwrap();

    // 2 CPUs (ACPI provenance)
    let cpu0 = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            0x100,
            EnabledState::Enabled,
            true,
            ArchitectureClass::X86_64,
            p_acpi(1),
        )))
        .unwrap();
    let cpu1 = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            1,
            0x101,
            EnabledState::Enabled,
            false,
            ArchitectureClass::X86_64,
            p_acpi(2),
        )))
        .unwrap();

    // 1 NUMA
    let numa = b
        .add_node(PlatformNode::Numa(NumaNode {
            domain_id: 0,
            enabled: EnabledState::Enabled,
            provenance: p_acpi(3),
        }))
        .unwrap();

    // 2 buses
    let bus0 = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Pci,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p_acpi(4),
        }))
        .unwrap();
    let bus1 = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 1,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p_dt(5),
        }))
        .unwrap();

    // 3 devices
    let dev0 = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Pci {
                segment: 0,
                bus: 0,
                device: 1,
                function: 0,
            },
            DeviceCapabilities::from_bits(DeviceCapabilities::DMA | DeviceCapabilities::INTERRUPT),
            p_acpi(6),
        )))
        .unwrap();
    let dev1 = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Storage,
            DeviceLocator::Pci {
                segment: 0,
                bus: 0,
                device: 2,
                function: 0,
            },
            DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
            p_acpi(7),
        )))
        .unwrap();
    let dev2 = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Input,
            DeviceLocator::Platform {
                namespace: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p_dt(8),
        )))
        .unwrap();

    // 1 IOMMU
    let iommu = b
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 0,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: (1 << 12) | (1 << 21),
            provenance: p_acpi(9),
        }))
        .unwrap();

    // 2 interrupt domains
    let int0 = b
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: 0,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: true,
            provenance: p_acpi(10),
        }))
        .unwrap();
    let int1 = b
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: 1,
            class: InterruptDomainClass::Local,
            supports_edge: true,
            supports_level: false,
            supports_active_high: true,
            supports_active_low: false,
            msi_capable: false,
            provenance: p_dt(11),
        }))
        .unwrap();

    // 1 memory region
    let mem = b
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1000_0000,
            0x1000_0000,
            MemoryKind::Usable,
            MemoryAttributes::from_bits(
                MemoryAttributes::READABLE
                    | MemoryAttributes::WRITABLE
                    | MemoryAttributes::CACHEABLE,
            ),
            p_acpi(12),
        )))
        .unwrap();

    // 2 firmware nodes
    let fw0 = b
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Acpi,
            source_instance: 0,
            source_object: 100,
            object_tag: 1,
            provenance: p_acpi(13),
        }))
        .unwrap();
    let fw1 = b
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::DeviceTree,
            source_instance: 0,
            source_object: 200,
            object_tag: 2,
            provenance: p_dt(14),
        }))
        .unwrap();

    // Relations: 2 CPUs in NUMA
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu0, numa))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu1, numa))
        .unwrap();

    // 2 devices on bus0, 1 device on bus1
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev0, bus0))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev1, bus0))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev2, bus1))
        .unwrap();

    // Subordinate bus bus1 child of bus0 (BusParent, not a device)
    b.add_relation(Relation::new(RelationKind::ChildOf, bus1, bus0))
        .unwrap();

    // 2 devices + 1 bus managed by IOMMU
    b.add_relation(Relation::new(RelationKind::ManagedByIommu, dev0, iommu))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::ManagedByIommu, dev1, iommu))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::ManagedByIommu, bus0, iommu))
        .unwrap();

    // Device served by two interrupt domains
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        dev0,
        int0,
    ))
    .unwrap();
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        dev0,
        int1,
    ))
    .unwrap();

    // Memory belongs to NUMA
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, mem, numa))
        .unwrap();

    let graph = b.finalize().unwrap();
    QueryFixture {
        graph,
        cpu0,
        cpu1,
        numa,
        bus0,
        bus1,
        dev0,
        dev1,
        dev2,
        iommu,
        int0,
        int1,
        mem,
        fw0,
        fw1,
    }
}

// -----------------------------------------------------------------------------
// View basics (§26)
// -----------------------------------------------------------------------------

#[test]
fn query_view_not_finalized_and_success() {
    let b: PlatformGraphBuilder<4, 4> = PlatformGraphBuilder::try_new(GraphId::new(1)).unwrap();
    // Cannot call query_view on builder graph without finalize.
    // Build empty-ish then finalize.
    let mut b = b;
    let _ = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            Provenance::synthetic(0, 0),
        )))
        .unwrap();
    // Not finalized path: use raw graph via incomplete finalize
    let g_open: crate::platform::PlatformGraph<4, 4> =
        crate::platform::PlatformGraph::try_new(GraphId::new(2)).unwrap();
    assert_eq!(g_open.query_view().err(), Some(PlatformError::NotFinalized));

    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();
    assert_eq!(view.graph_id(), fx.graph.graph_id());
    assert_eq!(view.node_count(), fx.graph.node_count());
    assert_eq!(view.relation_count(), fx.graph.relation_count());
    assert_eq!(
        view.get_node(fx.cpu0).unwrap().semantic_key(),
        fx.graph.get_node(fx.cpu0).unwrap().semantic_key()
    );
}

// -----------------------------------------------------------------------------
// nodes_of_kind (§27)
// -----------------------------------------------------------------------------

#[test]
fn nodes_of_kind_filters_and_order_and_clone_fuse() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();

    let cpus: Vec<_> = view
        .nodes_of_kind(NodeKind::Cpu)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(cpus, vec![fx.cpu0, fx.cpu1]);

    let buses: Vec<_> = view
        .nodes_of_kind(NodeKind::Bus)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(buses, vec![fx.bus0, fx.bus1]);

    let devices: Vec<_> = view
        .nodes_of_kind(NodeKind::Device)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(devices, vec![fx.dev0, fx.dev1, fx.dev2]);

    // Empty kinds (no Timer in fixture)
    assert_eq!(view.nodes_of_kind(NodeKind::Timer).count(), 0);

    // All nine kinds only return requested kind
    for kind in [
        NodeKind::Cpu,
        NodeKind::MemoryRegion,
        NodeKind::Numa,
        NodeKind::InterruptDomain,
        NodeKind::Timer,
        NodeKind::Bus,
        NodeKind::Device,
        NodeKind::Iommu,
        NodeKind::Firmware,
    ] {
        for (_, node) in view.nodes_of_kind(kind) {
            assert_eq!(node.kind(), kind);
        }
    }

    // Clone independence + fused
    let mut it = view.nodes_of_kind(NodeKind::Cpu);
    let mut cloned = it.clone();
    assert_eq!(it.next().unwrap().0, fx.cpu0);
    assert_eq!(cloned.next().unwrap().0, fx.cpu0);
    assert_eq!(it.next().unwrap().0, fx.cpu1);
    assert!(it.next().is_none());
    assert!(it.next().is_none()); // fused
    assert_eq!(cloned.next().unwrap().0, fx.cpu1);
}

// -----------------------------------------------------------------------------
// find_by_semantic_key (§28)
// -----------------------------------------------------------------------------

#[test]
fn find_by_semantic_key_present_absent_all_kinds() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();

    let key = view.get_node(fx.dev0).unwrap().semantic_key();
    let found = view.find_by_semantic_key(&key).unwrap().unwrap();
    assert_eq!(found.0, fx.dev0);

    assert!(view
        .find_by_semantic_key(&SemanticKey::Numa { domain_id: 999 })
        .unwrap()
        .is_none());

    for id in [
        fx.cpu0, fx.mem, fx.numa, fx.int0, fx.bus0, fx.dev0, fx.iommu, fx.fw0,
    ] {
        let key = view.get_node(id).unwrap().semantic_key();
        let found = view.find_by_semantic_key(&key).unwrap().unwrap();
        assert_eq!(found.0, id);
    }
}

// -----------------------------------------------------------------------------
// provenance source vs FirmwareNode.source (§29)
// -----------------------------------------------------------------------------

#[test]
fn provenance_source_not_firmware_node_source() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(200)).unwrap();
    // Firmware object whose semantic identity source is DeviceTree,
    // but diagnostic provenance is ACPI.
    let fw = b
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::DeviceTree,
            source_instance: 0,
            source_object: 1,
            object_tag: 0,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 0,
                source_object: 99,
            },
        }))
        .unwrap();
    let g = b.finalize().unwrap();
    let view = g.query_view().unwrap();

    let acpi_nodes: Vec<_> = view
        .nodes_from_provenance_source(FirmwareSource::Acpi)
        .map(|(id, _)| id)
        .collect();
    assert!(acpi_nodes.contains(&fw));

    let dt_nodes: Vec<_> = view
        .nodes_from_provenance_source(FirmwareSource::DeviceTree)
        .map(|(id, _)| id)
        .collect();
    assert!(!dt_nodes.contains(&fw));

    // Confirm FirmwareNode.source remains DeviceTree
    match view.get_node(fw).unwrap() {
        PlatformNode::Firmware(f) => assert_eq!(f.source, FirmwareSource::DeviceTree),
        _ => panic!("expected firmware"),
    }
    assert_eq!(
        view.get_node(fw).unwrap().provenance().source,
        FirmwareSource::Acpi
    );
}

#[test]
fn nodes_from_provenance_on_main_fixture() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();
    let acpi: Vec<_> = view
        .nodes_from_provenance_source(FirmwareSource::Acpi)
        .map(|(id, _)| id)
        .collect();
    assert!(acpi.contains(&fx.cpu0));
    assert!(acpi.contains(&fx.fw0));
    assert!(!acpi.contains(&fx.fw1));
    assert!(!acpi.contains(&fx.dev2));

    let dt: Vec<_> = view
        .nodes_from_provenance_source(FirmwareSource::DeviceTree)
        .map(|(id, _)| id)
        .collect();
    assert!(dt.contains(&fx.dev2));
    assert!(dt.contains(&fx.fw1));
}

// -----------------------------------------------------------------------------
// Syntactic relation queries (§30)
// -----------------------------------------------------------------------------

#[test]
fn relations_of_kind_and_from_to() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();

    let attached: Vec<_> = view
        .relations_of_kind(RelationKind::AttachedToBus)
        .map(|r| (r.source, r.target))
        .collect();
    assert_eq!(
        attached,
        vec![(fx.dev0, fx.bus0), (fx.dev1, fx.bus0), (fx.dev2, fx.bus1)]
    );
    assert_eq!(view.relations_of_kind(RelationKind::AliasOf).count(), 0);

    let from_dev0: Vec<_> = view
        .relations_from(fx.dev0)
        .unwrap()
        .map(|r| r.kind)
        .collect();
    assert!(from_dev0.contains(&RelationKind::AttachedToBus));
    assert!(from_dev0.contains(&RelationKind::ManagedByIommu));
    // from only includes source==dev0; ServedBy is also source==dev0
    assert_eq!(
        from_dev0
            .iter()
            .filter(|&&k| k == RelationKind::ServedByInterruptDomain)
            .count(),
        2
    );

    // relations_to bus0 includes attachments and ManagedBy is not target bus
    let to_bus0: Vec<_> = view
        .relations_to(fx.bus0)
        .unwrap()
        .map(|r| (r.kind, r.source))
        .collect();
    assert!(to_bus0.contains(&(RelationKind::AttachedToBus, fx.dev0)));
    assert!(to_bus0.contains(&(RelationKind::AttachedToBus, fx.dev1)));
    assert!(to_bus0.contains(&(RelationKind::ChildOf, fx.bus1)));
    // dev0 is never target of AttachedToBus from bus0
    assert!(!to_bus0
        .iter()
        .any(|(k, s)| *k == RelationKind::AttachedToBus && *s == fx.bus0));
}

// -----------------------------------------------------------------------------
// Precise NodeId errors (§31)
// -----------------------------------------------------------------------------

#[test]
fn relations_from_to_precise_node_id_errors() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();

    assert_eq!(
        view.relations_from(NodeId::INVALID).err(),
        Some(PlatformError::InvalidNodeId)
    );
    assert_eq!(
        view.relations_to(NodeId::INVALID).err(),
        Some(PlatformError::InvalidNodeId)
    );

    let mut other: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(GraphId::new(9999)).unwrap();
    let foreign = other
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            99,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            Provenance::synthetic(0, 0),
        )))
        .unwrap();
    assert_eq!(
        view.relations_from(foreign).err(),
        Some(PlatformError::ForeignNodeId)
    );

    // Live node with no outgoing relations → empty iterator
    let mut empty_from = view.relations_from(fx.int1).unwrap();
    assert!(empty_from.next().is_none());
    assert!(empty_from.next().is_none());
}

// -----------------------------------------------------------------------------
// devices_on_bus cross-syntax (§32)
// -----------------------------------------------------------------------------

fn device_on_bus_graph(
    kind: RelationKind,
) -> (
    crate::platform::PlatformGraph<8, 8>,
    NodeId,
    PlatformNode,
) {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(match kind {
            RelationKind::AttachedToBus => 301,
            RelationKind::Contains => 302,
            RelationKind::ChildOf => 303,
            _ => 300,
        }))
        .unwrap();
    let p = Provenance::synthetic(0, 0);
    let bus = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 7,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p,
        }))
        .unwrap();
    let dev_node = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Network,
        DeviceLocator::Platform {
            namespace: 0,
            identifier: 42,
        },
        DeviceCapabilities::from_bits(0),
        p,
    ));
    let dev = b.add_node(dev_node).unwrap();
    match kind {
        RelationKind::AttachedToBus => {
            b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus))
                .unwrap();
        }
        RelationKind::Contains => {
            b.add_relation(Relation::new(RelationKind::Contains, bus, dev))
                .unwrap();
        }
        RelationKind::ChildOf => {
            b.add_relation(Relation::new(RelationKind::ChildOf, dev, bus))
                .unwrap();
        }
        _ => panic!("unsupported"),
    }
    let g = b.finalize().unwrap();
    let semantic = *g.get_node(dev).unwrap();
    (g, bus, semantic)
}

#[test]
fn devices_on_bus_cross_syntax_equivalent() {
    let (g1, bus1, d1) = device_on_bus_graph(RelationKind::AttachedToBus);
    let (g2, bus2, d2) = device_on_bus_graph(RelationKind::Contains);
    let (g3, bus3, d3) = device_on_bus_graph(RelationKind::ChildOf);

    let s1 = g1
        .query_view()
        .unwrap()
        .devices_on_bus(bus1)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .1;
    let s2 = g2
        .query_view()
        .unwrap()
        .devices_on_bus(bus2)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .1;
    let s3 = g3
        .query_view()
        .unwrap()
        .devices_on_bus(bus3)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .1;

    assert_eq!(
        d1.semantic_form(),
        PlatformNode::Device(*s1).semantic_form()
    );
    assert_eq!(
        d2.semantic_form(),
        PlatformNode::Device(*s2).semantic_form()
    );
    assert_eq!(
        d3.semantic_form(),
        PlatformNode::Device(*s3).semantic_form()
    );
    assert_eq!(s1.locator, s2.locator);
    assert_eq!(s2.locator, s3.locator);
}

#[test]
fn devices_on_bus_main_fixture_filters_and_order() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();

    let on0: Vec<_> = view
        .devices_on_bus(fx.bus0)
        .unwrap()
        .map(|r| r.unwrap().0)
        .collect();
    assert_eq!(on0, vec![fx.dev0, fx.dev1]);
    assert!(!on0.contains(&fx.dev2));
    assert!(!on0.contains(&fx.bus1)); // subordinate bus not returned

    let on1: Vec<_> = view
        .devices_on_bus(fx.bus1)
        .unwrap()
        .map(|r| r.unwrap().0)
        .collect();
    assert_eq!(on1, vec![fx.dev2]);

    assert_eq!(
        view.devices_on_bus(fx.cpu0).err(),
        Some(PlatformError::UnexpectedNodeKind)
    );
}

// -----------------------------------------------------------------------------
// cpus_in_numa cross-syntax (§33)
// -----------------------------------------------------------------------------

fn cpu_in_numa_graph(kind: RelationKind) -> (crate::platform::PlatformGraph<8, 8>, NodeId) {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(match kind {
            RelationKind::BelongsToNuma => 401,
            RelationKind::Contains => 402,
            RelationKind::ChildOf => 403,
            _ => 400,
        }))
        .unwrap();
    let p = Provenance::synthetic(0, 0);
    let numa = b
        .add_node(PlatformNode::Numa(NumaNode {
            domain_id: 3,
            enabled: EnabledState::Enabled,
            provenance: p,
        }))
        .unwrap();
    let cpu = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            0xABC,
            EnabledState::Enabled,
            true,
            ArchitectureClass::Synthetic,
            p,
        )))
        .unwrap();
    // Also attach memory to same NUMA via BelongsToNuma when using specialized form,
    // or Contains/ChildOf for non-CPU subjects — only when primary relation is set.
    let mem = b
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x2000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            p,
        )))
        .unwrap();
    match kind {
        RelationKind::BelongsToNuma => {
            b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, numa))
                .unwrap();
            b.add_relation(Relation::new(RelationKind::BelongsToNuma, mem, numa))
                .unwrap();
        }
        RelationKind::Contains => {
            b.add_relation(Relation::new(RelationKind::Contains, numa, cpu))
                .unwrap();
            b.add_relation(Relation::new(RelationKind::Contains, numa, mem))
                .unwrap();
        }
        RelationKind::ChildOf => {
            b.add_relation(Relation::new(RelationKind::ChildOf, cpu, numa))
                .unwrap();
            b.add_relation(Relation::new(RelationKind::ChildOf, mem, numa))
                .unwrap();
        }
        _ => panic!("unsupported"),
    }
    (b.finalize().unwrap(), numa)
}

#[test]
fn cpus_in_numa_cross_syntax_and_filters() {
    for kind in [
        RelationKind::BelongsToNuma,
        RelationKind::Contains,
        RelationKind::ChildOf,
    ] {
        let (g, numa) = cpu_in_numa_graph(kind);
        let view = g.query_view().unwrap();
        let cpus: Vec<_> = view
            .cpus_in_numa(numa)
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(cpus.len(), 1, "kind={kind:?}");
        assert_eq!(cpus[0].1.hardware_id, 0xABC);
    }

    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();
    let cpus: Vec<_> = view
        .cpus_in_numa(fx.numa)
        .unwrap()
        .map(|r| r.unwrap().0)
        .collect();
    assert_eq!(cpus, vec![fx.cpu0, fx.cpu1]);
    // Memory on same NUMA not returned
    assert!(!cpus.contains(&fx.mem));

    assert_eq!(
        view.cpus_in_numa(fx.bus0).err(),
        Some(PlatformError::UnexpectedNodeKind)
    );
}

// -----------------------------------------------------------------------------
// devices_managed_by_iommu (§34)
// -----------------------------------------------------------------------------

#[test]
fn devices_managed_by_iommu_filters() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();

    let managed: Vec<_> = view
        .devices_managed_by_iommu(fx.iommu)
        .unwrap()
        .map(|r| r.unwrap().0)
        .collect();
    assert_eq!(managed, vec![fx.dev0, fx.dev1]);
    assert!(!managed.contains(&fx.bus0));
    assert!(!managed.contains(&fx.dev2));

    // Other IOMMU empty
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(500)).unwrap();
    let p = Provenance::synthetic(0, 0);
    let iommu2 = b
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 9,
            input_address_width: 40,
            output_address_width: 40,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: 1 << 12,
            provenance: p,
        }))
        .unwrap();
    let g2 = b.finalize().unwrap();
    let v2 = g2.query_view().unwrap();
    assert_eq!(v2.devices_managed_by_iommu(iommu2).unwrap().count(), 0);

    assert_eq!(
        view.devices_managed_by_iommu(fx.cpu0).err(),
        Some(PlatformError::UnexpectedNodeKind)
    );
}

// -----------------------------------------------------------------------------
// Fallible iterators + size_hint (§35–36)
// -----------------------------------------------------------------------------

#[test]
fn fallible_iterators_ok_clone_fuse() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();

    let mut it = view.devices_on_bus(fx.bus0).unwrap();
    let mut c = it.clone();
    assert!(it.next().unwrap().is_ok());
    assert!(c.next().unwrap().is_ok());
    assert!(it.next().unwrap().is_ok());
    assert!(it.next().is_none());
    assert!(it.next().is_none());

    let mut cpus = view.cpus_in_numa(fx.numa).unwrap();
    for item in cpus.by_ref() {
        assert!(item.is_ok());
    }
    assert!(cpus.next().is_none());

    let mut m = view.devices_managed_by_iommu(fx.iommu).unwrap();
    for item in m.by_ref() {
        assert!(item.is_ok());
    }
    assert!(m.next().is_none());
}

#[test]
fn size_hint_contracts() {
    let fx = build_query_fixture();
    let view = fx.graph.query_view().unwrap();

    let mut nodes = view.iter_nodes();
    let (lo, hi) = nodes.size_hint();
    assert_eq!(lo, 0);
    let prev_hi = hi.unwrap();
    assert!(prev_hi <= N);
    let _ = nodes.next();
    let (lo2, hi2) = nodes.size_hint();
    assert_eq!(lo2, 0);
    assert!(hi2.unwrap() <= prev_hi);
    assert!(hi2.unwrap() < prev_hi || prev_hi == 0);

    let filtered = view.nodes_of_kind(NodeKind::Cpu);
    let (lo, hi) = filtered.size_hint();
    assert_eq!(lo, 0);
    assert!(hi.is_some());

    let rels = view.relations_of_kind(RelationKind::BelongsToNuma);
    let (lo, hi) = rels.size_hint();
    assert_eq!(lo, 0);
    assert!(hi.is_some());
}

// -----------------------------------------------------------------------------
// Public API surface (§38)
// -----------------------------------------------------------------------------

#[test]
fn public_query_types_and_methods_compile() {
    let _ = core::any::type_name::<FinalizedGraphView<'_, 4, 4>>();
    let _ = core::any::type_name::<NodeIter<'_, 4, 4>>();
    let _ = core::any::type_name::<RelationIter<'_, 4, 4>>();
    let _ = PlatformError::UnexpectedNodeKind;

    let fx = build_query_fixture();
    let view: FinalizedGraphView<'_, N, R> = fx.graph.query_view().unwrap();
    let _n: NodeIter<'_, N, R> = fx.graph.iter_nodes();
    let _r: RelationIter<'_, N, R> = fx.graph.iter_relations();

    let _ = view.nodes_of_kind(NodeKind::Cpu);
    let _ = view.find_by_semantic_key(&SemanticKey::Numa { domain_id: 0 });
    let _ = view.nodes_from_provenance_source(FirmwareSource::Acpi);
    let _ = view.relations_of_kind(RelationKind::Contains);
    let _ = view.relations_from(fx.cpu0);
    let _ = view.relations_to(fx.numa);
    let _ = view.devices_on_bus(fx.bus0);
    let _ = view.cpus_in_numa(fx.numa);
    let _ = view.devices_managed_by_iommu(fx.iommu);
}

// Silence unused field warnings on fixture when not all fields used in every test.
#[test]
fn fixture_has_expected_minimum_counts() {
    let fx = build_query_fixture();
    assert_eq!(fx.graph.nodes_of_kind_count_via_iter(NodeKind::Cpu), 2);
    let view = fx.graph.query_view().unwrap();
    assert_eq!(view.nodes_of_kind(NodeKind::Cpu).count(), 2);
    assert_eq!(view.nodes_of_kind(NodeKind::Bus).count(), 2);
    assert_eq!(view.nodes_of_kind(NodeKind::Device).count(), 3);
    assert_eq!(view.nodes_of_kind(NodeKind::Iommu).count(), 1);
    assert_eq!(view.nodes_of_kind(NodeKind::InterruptDomain).count(), 2);
    assert_eq!(view.nodes_of_kind(NodeKind::MemoryRegion).count(), 1);
    assert_eq!(view.nodes_of_kind(NodeKind::Firmware).count(), 2);
    assert_eq!(view.nodes_of_kind(NodeKind::Numa).count(), 1);
    let _ = (fx.int0, fx.int1, fx.fw0, fx.fw1, fx.dev2);
}

// Helper extension used only above — implement inline without extending PlatformGraph.
trait CountKind {
    fn nodes_of_kind_count_via_iter(&self, kind: NodeKind) -> usize;
}

impl CountKind for crate::platform::PlatformGraph<N, R> {
    fn nodes_of_kind_count_via_iter(&self, kind: NodeKind) -> usize {
        self.iter_nodes().filter(|(_, n)| n.kind() == kind).count()
    }
}
