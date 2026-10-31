//! Positive canonicalization evidence: order-, GraphId-, capacity- and
//! provenance-independent complete snapshots.

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
    MemoryRegionNode, NumaNode, PlatformNode, TimerSourceNode,
};
use crate::platform::provenance::{FirmwareSource, Provenance};
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::synthetic::{acpi_like, device_tree_like};
use crate::platform::{GraphId, PlatformGraphBuilder};

#[test]
fn acpi_like_and_dt_like_produce_identical_canonical_snapshot() {
    let acpi_b: PlatformGraphBuilder<32, 64> = acpi_like::build_acpi_like().expect("acpi fixture");
    let acpi_graph = acpi_b.finalize().expect("acpi finalize");

    let dt_b: PlatformGraphBuilder<32, 64> =
        device_tree_like::build_device_tree_like().expect("dt fixture");
    let dt_graph = dt_b.finalize().expect("dt finalize");

    assert_eq!(acpi_graph.node_count(), 10);
    assert_eq!(acpi_graph.relation_count(), 5);
    assert_eq!(dt_graph.node_count(), 10);
    assert_eq!(dt_graph.relation_count(), 5);

    let snap_acpi = CanonicalSnapshot::<32, 64>::from_graph(&acpi_graph).expect("acpi snapshot");
    let snap_dt = CanonicalSnapshot::<32, 64>::from_graph(&dt_graph).expect("dt snapshot");

    assert_eq!(snap_acpi.node_count(), 10);
    assert_eq!(snap_acpi.relation_count(), 5);
    assert_eq!(snap_dt.node_count(), 10);
    assert_eq!(snap_dt.relation_count(), 5);
    assert_eq!(snap_acpi, snap_dt, "Canonical snapshots must be equal");
}

#[test]
fn canonicalization_is_idempotent_on_snapshots() {
    let b: PlatformGraphBuilder<32, 64> = acpi_like::build_acpi_like().unwrap();
    let g = b.finalize().unwrap();
    let s1 = CanonicalSnapshot::<32, 64>::from_graph(&g).unwrap();
    let s2 = CanonicalSnapshot::<32, 64>::from_graph(&g).unwrap();
    assert_eq!(s1, s2);
}

fn build_mini_with_order(
    graph_id: u32,
    node_order: &str,
    rel_order: &str,
) -> crate::platform::PlatformGraph<16, 32> {
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(graph_id)).unwrap();
    let p = Provenance::synthetic(1, graph_id as u64);

    let cpu_n = PlatformNode::Cpu(CpuNode::new(
        0,
        0x100,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    ));
    let numa_n = PlatformNode::Numa(NumaNode {
        domain_id: 0,
        enabled: EnabledState::Enabled,
        provenance: p,
    });
    let bus_n = PlatformNode::Bus(BusNode {
        bus_id: 0,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p,
    });
    let dev_n = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Platform {
            namespace: 1,
            identifier: 2,
        },
        DeviceCapabilities::from_bits(0),
        p,
    ));
    let mem_n = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1000,
        0x2000,
        MemoryKind::Usable,
        MemoryAttributes::empty(),
        p,
    ));

    let sequence: &[(&str, PlatformNode)] = match node_order {
        "original" => &[
            ("cpu", cpu_n),
            ("numa", numa_n),
            ("mem", mem_n),
            ("bus", bus_n),
            ("dev", dev_n),
        ],
        "reverse" => &[
            ("dev", dev_n),
            ("bus", bus_n),
            ("mem", mem_n),
            ("numa", numa_n),
            ("cpu", cpu_n),
        ],
        "interleaved" => &[
            ("mem", mem_n),
            ("cpu", cpu_n),
            ("bus", bus_n),
            ("numa", numa_n),
            ("dev", dev_n),
        ],
        _ => panic!("unknown node order"),
    };

    let mut cpu = None;
    let mut numa = None;
    let mut bus = None;
    let mut dev = None;
    let mut mem = None;

    for (name, node) in sequence {
        let id = b.add_node(*node).unwrap();
        match *name {
            "cpu" => cpu = Some(id),
            "numa" => numa = Some(id),
            "bus" => bus = Some(id),
            "dev" => dev = Some(id),
            "mem" => mem = Some(id),
            _ => unreachable!(),
        }
    }

    let cpu = cpu.unwrap();
    let numa = numa.unwrap();
    let bus = bus.unwrap();
    let dev = dev.unwrap();
    let mem = mem.unwrap();

    let r_cpu_numa = Relation::new(RelationKind::BelongsToNuma, cpu, numa);
    let r_dev_bus = Relation::new(RelationKind::AttachedToBus, dev, bus);
    let r_dev_mem = Relation::new(RelationKind::BackedByMemory, dev, mem);

    let rels: &[Relation] = match rel_order {
        "original" => &[r_cpu_numa, r_dev_bus, r_dev_mem],
        "reverse" => &[r_dev_mem, r_dev_bus, r_cpu_numa],
        "interleaved" => &[r_dev_bus, r_cpu_numa, r_dev_mem],
        _ => panic!("unknown rel order"),
    };

    for r in rels {
        b.add_relation(*r).unwrap();
    }

    b.finalize().unwrap()
}

#[test]
fn insertion_order_of_nodes_and_relations_does_not_affect_snapshot() {
    let g1 = build_mini_with_order(100, "original", "original");
    let g2 = build_mini_with_order(100, "reverse", "reverse");
    let g3 = build_mini_with_order(100, "interleaved", "interleaved");

    let s1 = CanonicalSnapshot::<16, 32>::from_graph(&g1).unwrap();
    let s2 = CanonicalSnapshot::<16, 32>::from_graph(&g2).unwrap();
    let s3 = CanonicalSnapshot::<16, 32>::from_graph(&g3).unwrap();

    assert_eq!(s1.node_count(), 5);
    assert_eq!(s1.relation_count(), 3);
    assert_eq!(s1, s2);
    assert_eq!(s2, s3);
}

#[test]
fn different_graph_ids_produce_identical_snapshots() {
    let g1 = build_mini_with_order(1, "original", "original");
    let g2 = build_mini_with_order(9999, "original", "original");
    let s1 = CanonicalSnapshot::<16, 32>::from_graph(&g1).unwrap();
    let s2 = CanonicalSnapshot::<16, 32>::from_graph(&g2).unwrap();
    assert_eq!(s1, s2);
}

#[test]
fn capacity_independent_semantic_equality() {
    // Same logical content in two different capacity builders.
    let mut small = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(7)).unwrap();
    let mut large = PlatformGraphBuilder::<64, 128>::try_new(GraphId::new(7)).unwrap();
    let p = Provenance::synthetic(0, 0);

    let cpu = PlatformNode::Cpu(CpuNode::new(
        0,
        42,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Aarch64,
        p,
    ));
    let numa = PlatformNode::Numa(NumaNode {
        domain_id: 3,
        enabled: EnabledState::Enabled,
        provenance: p,
    });

    let sc = small.add_node(cpu).unwrap();
    let sn = small.add_node(numa).unwrap();
    small
        .add_relation(Relation::new(RelationKind::BelongsToNuma, sc, sn))
        .unwrap();

    let lc = large.add_node(cpu).unwrap();
    let ln = large.add_node(numa).unwrap();
    large
        .add_relation(Relation::new(RelationKind::BelongsToNuma, lc, ln))
        .unwrap();

    let gs = small.finalize().unwrap();
    let gl = large.finalize().unwrap();
    let ss = CanonicalSnapshot::<16, 32>::from_graph(&gs).unwrap();
    let sl = CanonicalSnapshot::<64, 128>::from_graph(&gl).unwrap();

    assert!(ss.semantically_eq(&sl));
    assert!(sl.semantically_eq(&ss));
}

#[test]
fn canonical_snapshot_ignores_provenance_for_every_node_kind() {
    fn snap_with_prov(p: Provenance) -> CanonicalSnapshot<16, 16> {
        let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(55)).unwrap();
        b.add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            true,
            ArchitectureClass::X86_64,
            p,
        )))
        .unwrap();
        b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            p,
        )))
        .unwrap();
        b.add_node(PlatformNode::Numa(NumaNode {
            domain_id: 0,
            enabled: EnabledState::Enabled,
            provenance: p,
        }))
        .unwrap();
        b.add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: 0,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: false,
            provenance: p,
        }))
        .unwrap();
        b.add_node(PlatformNode::Timer(TimerSourceNode {
            timer_id: 0,
            scope: 0,
            frequency_hz: Some(1000),
            monotonic: true,
            periodic: false,
            per_cpu: false,
            provenance: p,
        }))
        .unwrap();
        b.add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Pci,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p,
        }))
        .unwrap();
        b.add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 1,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p,
        )))
        .unwrap();
        b.add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 0,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: p,
        }))
        .unwrap();
        b.add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: 1,
            object_tag: 2,
            provenance: p,
        }))
        .unwrap();
        let g = b.finalize().unwrap();
        CanonicalSnapshot::<16, 16>::from_graph(&g).unwrap()
    }

    let s1 = snap_with_prov(Provenance::synthetic(0, 0));
    let s2 = snap_with_prov(Provenance::acpi_like(99, 0xDEAD));
    let s3 = snap_with_prov(Provenance::device_tree_like(7, 0xBEEF));
    assert_eq!(s1.node_count(), 9);
    assert_eq!(s1, s2);
    assert_eq!(s2, s3);
}
