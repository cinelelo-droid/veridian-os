//! Tests for GraphId ownership, foreign NodeId detection and basic duplicate semantics.
//!
//! These tests ensure that NodeIds are bound to their originating graph and that
//! cross-graph references are rejected with ForeignNodeId.

use crate::platform::attributes::{
    ArchitectureClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    MemoryAttributes, MemoryKind,
};
use crate::platform::node::{
    CpuNode, DeviceNode, FirmwareNode, IommuUnitNode, MemoryRegionNode, NumaNode,
};
use crate::platform::provenance::{FirmwareSource, Provenance};
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::{GraphId, PlatformError, PlatformGraphBuilder, PlatformNode};

fn synthetic_p(instance: u32, object: u64) -> Provenance {
    Provenance::synthetic(instance, object)
}

#[test]
fn nodes_from_different_graphs_have_equivalent_slots_but_different_graph_ids() {
    let p = synthetic_p(0, 0);

    let cpu = PlatformNode::Cpu(CpuNode::new(
        0,
        0xdead,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ));

    let mut builder_a: PlatformGraphBuilder<16, 32> =
        PlatformGraphBuilder::try_new(GraphId::new(1)).unwrap();
    let mut builder_b: PlatformGraphBuilder<16, 32> =
        PlatformGraphBuilder::try_new(GraphId::new(2)).unwrap();

    let node_a = builder_a.add_node(cpu).expect("add to a");
    let node_b = builder_b.add_node(cpu).expect("add to b");

    // Public contract: same internal position is possible across graphs, but
    // distinct GraphId makes the NodeId distinct. No reliance on Debug format.
    assert_ne!(node_a, node_b);
    assert_ne!(node_a.graph_id(), node_b.graph_id());

    let g_a = builder_a.finalize().expect("finalize a");
    let g_b = builder_b.finalize().expect("finalize b");

    // Cross-graph lookup must be rejected
    assert_eq!(g_b.get_node(node_a), Err(PlatformError::ForeignNodeId));
    // Same graph still works
    assert!(g_a.get_node(node_a).is_ok());
}

#[test]
fn add_relation_with_foreign_target_rejects_and_does_not_change_counts() {
    let p = synthetic_p(0, 0);

    let cpu_a = PlatformNode::Cpu(CpuNode::new(
        0,
        0xaaa,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    ));
    let cpu_b = PlatformNode::Cpu(CpuNode::new(
        1,
        0xbbb,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ));

    let mut builder_a: PlatformGraphBuilder<16, 32> =
        PlatformGraphBuilder::try_new(GraphId::new(10)).unwrap();
    let mut builder_b: PlatformGraphBuilder<16, 32> =
        PlatformGraphBuilder::try_new(GraphId::new(20)).unwrap();

    let id_a = builder_a.add_node(cpu_a).expect("add cpu a");
    let id_b = builder_b.add_node(cpu_b).expect("add cpu b");

    // Relation in B: source = b (local), target = a (foreign)
    let rel = Relation::new(RelationKind::Contains, id_b, id_a);

    let before = builder_b.relation_count();
    let res = builder_b.add_relation(rel);
    assert_eq!(res, Err(PlatformError::ForeignNodeId));
    assert_eq!(
        builder_b.relation_count(),
        before,
        "relation count must be unchanged on error"
    );

    // Finalize should succeed (no relations added)
    let _g_b = builder_b.finalize().expect("finalize b ok");
    let _g_a = builder_a.finalize().expect("finalize a ok");
}

// ============================================================
// Duplicate identity matrix tests (identical vs conflicting)
// ============================================================

#[test]
fn duplicate_cpu_identical_reuses_id() {
    let p1 = synthetic_p(1, 10);
    let p2 = synthetic_p(2, 99); // different provenance

    let cpu1 = PlatformNode::Cpu(CpuNode::new(
        5,
        0x1000,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p1,
    ));
    let cpu2 = PlatformNode::Cpu(CpuNode::new(
        5,
        0x1000,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p2,
    ));

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(100)).unwrap();
    let id1 = b.add_node(cpu1).expect("first cpu");
    let id2 = b.add_node(cpu2).expect("identical should reuse");

    assert_eq!(id1, id2);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn duplicate_cpu_conflict_on_enabled() {
    let p = synthetic_p(0, 0);
    let cpu1 = PlatformNode::Cpu(CpuNode::new(
        3,
        0x2000,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ));
    let cpu2 = PlatformNode::Cpu(CpuNode::new(
        3,
        0x2000,
        EnabledState::Disabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ));

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(101)).unwrap();
    let id1 = b.add_node(cpu1).expect("first");
    let before = b.node_count();
    let res = b.add_node(cpu2);
    assert_eq!(res, Err(PlatformError::ConflictingNode));
    assert_eq!(b.node_count(), before);
    // original unchanged
    let g = b.finalize().expect("finalize");
    let n = g.get_node(id1).expect("original live");
    if let PlatformNode::Cpu(c) = n {
        assert_eq!(c.enabled, EnabledState::Enabled);
    } else {
        panic!("wrong kind");
    }
}

#[test]
fn duplicate_memoryregion_identical_reuses() {
    let p1 = synthetic_p(0, 1);
    let p2 = synthetic_p(5, 42);
    let m1 = PlatformNode::MemoryRegion(MemoryRegionNode {
        base: 0x1000_0000,
        length: 0x1000,
        kind: MemoryKind::Usable,
        attributes: MemoryAttributes::from_bits(
            MemoryAttributes::READABLE | MemoryAttributes::WRITABLE,
        ),
        provenance: p1,
    });
    let m2 = PlatformNode::MemoryRegion(MemoryRegionNode {
        base: 0x1000_0000,
        length: 0x1000,
        kind: MemoryKind::Usable,
        attributes: MemoryAttributes::from_bits(
            MemoryAttributes::READABLE | MemoryAttributes::WRITABLE,
        ),
        provenance: p2,
    });

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(200)).unwrap();
    let id1 = b.add_node(m1).expect("first mem");
    let id2 = b.add_node(m2).expect("identical mem reuses");
    assert_eq!(id1, id2);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn duplicate_memoryregion_conflict_on_attributes() {
    let p = synthetic_p(0, 0);
    let m1 = PlatformNode::MemoryRegion(MemoryRegionNode {
        base: 0x2000_0000,
        length: 0x2000,
        kind: MemoryKind::Usable,
        attributes: MemoryAttributes::empty(),
        provenance: p,
    });
    let m2 = PlatformNode::MemoryRegion(MemoryRegionNode {
        base: 0x2000_0000,
        length: 0x2000,
        kind: MemoryKind::Usable,
        attributes: MemoryAttributes::from_bits(MemoryAttributes::READABLE),
        provenance: p,
    });

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(201)).unwrap();
    let id1 = b.add_node(m1).expect("first");
    let before_count = b.node_count();
    let res = b.add_node(m2);
    assert_eq!(res, Err(PlatformError::ConflictingNode));
    assert_eq!(b.node_count(), before_count);
    let g = b.finalize().expect("fin");
    let orig = g.get_node(id1).unwrap();
    if let PlatformNode::MemoryRegion(m) = orig {
        assert_eq!(m.attributes, MemoryAttributes::empty());
    }
}

#[test]
fn duplicate_numa_identical_reuses() {
    let p1 = synthetic_p(0, 7);
    let p2 = synthetic_p(9, 1);
    let n1 = PlatformNode::Numa(NumaNode {
        domain_id: 7,
        enabled: EnabledState::Enabled,
        provenance: p1,
    });
    let n2 = PlatformNode::Numa(NumaNode {
        domain_id: 7,
        enabled: EnabledState::Enabled,
        provenance: p2,
    });

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(300)).unwrap();
    let id1 = b.add_node(n1).expect("first numa");
    let id2 = b.add_node(n2).expect("reuse");
    assert_eq!(id1, id2);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn duplicate_numa_conflict_on_enabled() {
    let p = synthetic_p(0, 0);
    let n1 = PlatformNode::Numa(NumaNode {
        domain_id: 3,
        enabled: EnabledState::Enabled,
        provenance: p,
    });
    let n2 = PlatformNode::Numa(NumaNode {
        domain_id: 3,
        enabled: EnabledState::Disabled,
        provenance: p,
    });

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(301)).unwrap();
    let id1 = b.add_node(n1).expect("first");
    let before = b.node_count();
    assert_eq!(b.add_node(n2), Err(PlatformError::ConflictingNode));
    assert_eq!(b.node_count(), before);
    let g = b.finalize().expect("f");
    if let PlatformNode::Numa(n) = g.get_node(id1).unwrap() {
        assert_eq!(n.enabled, EnabledState::Enabled);
    }
}

#[test]
fn duplicate_device_identical_reuses() {
    let p1 = synthetic_p(1, 1);
    let p2 = synthetic_p(2, 2);
    let d1 = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Storage,
        DeviceLocator::Virtual {
            transport: 1,
            identifier: 99,
        },
        DeviceCapabilities::from_bits(0x3),
        p1,
    ));
    let d2 = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Storage,
        DeviceLocator::Virtual {
            transport: 1,
            identifier: 99,
        },
        DeviceCapabilities::from_bits(0x3),
        p2,
    ));

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(400)).unwrap();
    let id1 = b.add_node(d1).expect("d1");
    let id2 = b.add_node(d2).expect("reuse d");
    assert_eq!(id1, id2);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn duplicate_device_conflict_on_capabilities() {
    let p = synthetic_p(0, 0);
    let d1 = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Storage,
        DeviceLocator::Virtual {
            transport: 0,
            identifier: 10,
        },
        DeviceCapabilities::from_bits(0),
        p,
    ));
    let d2 = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Storage,
        DeviceLocator::Virtual {
            transport: 0,
            identifier: 10,
        },
        DeviceCapabilities::from_bits(1),
        p,
    ));

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(401)).unwrap();
    let _id1 = b.add_node(d1).expect("first");
    let before = b.node_count();
    assert_eq!(b.add_node(d2), Err(PlatformError::ConflictingNode));
    assert_eq!(b.node_count(), before);
}

#[test]
fn duplicate_iommu_identical_reuses() {
    let p1 = synthetic_p(0, 11);
    let p2 = synthetic_p(3, 22);
    let i1 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 1,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: true,
        page_size_mask: 0x1000,
        provenance: p1,
    });
    let i2 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 1,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: true,
        page_size_mask: 0x1000,
        provenance: p2,
    });

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(500)).unwrap();
    let id1 = b.add_node(i1).expect("i1");
    let id2 = b.add_node(i2).expect("reuse iommu");
    assert_eq!(id1, id2);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn duplicate_iommu_conflict_on_page_size_mask() {
    let p = synthetic_p(0, 0);
    let i1 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 5,
        input_address_width: 39,
        output_address_width: 39,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 0xFFF,
        provenance: p,
    });
    let i2 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 5,
        input_address_width: 39,
        output_address_width: 39,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 0x1000,
        provenance: p,
    });

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(501)).unwrap();
    let _id1 = b.add_node(i1).expect("first iommu");
    let before = b.node_count();
    assert_eq!(b.add_node(i2), Err(PlatformError::ConflictingNode));
    assert_eq!(b.node_count(), before);
}

#[test]
fn duplicate_firmware_identical_reuses() {
    let p1 = synthetic_p(0, 1);
    let p2 = synthetic_p(1, 9);
    let f1 = PlatformNode::Firmware(FirmwareNode {
        source: FirmwareSource::Acpi,
        source_instance: 0,
        source_object: 0x55,
        object_tag: 0x41435049, // 'ACPI'
        provenance: p1,
    });
    let f2 = PlatformNode::Firmware(FirmwareNode {
        source: FirmwareSource::Acpi,
        source_instance: 0,
        source_object: 0x55,
        object_tag: 0x41435049,
        provenance: p2,
    });

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(600)).unwrap();
    let id1 = b.add_node(f1).expect("f1");
    let id2 = b.add_node(f2).expect("f reuse");
    assert_eq!(id1, id2);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn duplicate_firmware_conflict_on_object_tag() {
    let p = synthetic_p(0, 0);
    let f1 = PlatformNode::Firmware(FirmwareNode {
        source: FirmwareSource::Acpi,
        source_instance: 1,
        source_object: 0x100,
        object_tag: 0xdead,
        provenance: p,
    });
    let f2 = PlatformNode::Firmware(FirmwareNode {
        source: FirmwareSource::Acpi,
        source_instance: 1,
        source_object: 0x100,
        object_tag: 0xbeef,
        provenance: p,
    });

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(601)).unwrap();
    let id1 = b.add_node(f1).expect("first fw");
    let before = b.node_count();
    assert_eq!(b.add_node(f2), Err(PlatformError::ConflictingNode));
    assert_eq!(b.node_count(), before);
    let g = b.finalize().expect("fw fin");
    if let PlatformNode::Firmware(f) = g.get_node(id1).unwrap() {
        assert_eq!(f.object_tag, 0xdead);
    }
}

#[test]
fn conflicting_node_leaves_graph_unchanged_rollback_snapshot() {
    // Full snapshot + rollback verification for one representative (CPU)
    let p = synthetic_p(7, 7);
    let cpu_good = PlatformNode::Cpu(CpuNode::new(
        0,
        0xcafe,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    ));
    let cpu_bad = PlatformNode::Cpu(CpuNode::new(
        0,
        0xcafe,
        EnabledState::Disabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    ));

    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(999)).unwrap();
    let id_good = b.add_node(cpu_good).expect("good");

    let nodes_before = b.node_count();
    let rels_before = b.relation_count();

    let err = b.add_node(cpu_bad);
    assert_eq!(err, Err(PlatformError::ConflictingNode));
    assert_eq!(b.node_count(), nodes_before);
    assert_eq!(b.relation_count(), rels_before);

    // Original node still there and unchanged
    let g = b.finalize().expect("finalize after conflict");
    let n = g.get_node(id_good).expect("still present");
    if let PlatformNode::Cpu(c) = n {
        assert_eq!(c.enabled, EnabledState::Enabled);
        assert_eq!(c.hardware_id, 0xcafe);
    } else {
        panic!("expected cpu");
    }
    assert_eq!(g.node_count(), 1);
}
