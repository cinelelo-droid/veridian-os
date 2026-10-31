//! Canonical relation normalization and endpoint-identity regressions.
//!
//! Cross-syntax singular relations must collapse. AliasOf preserves direction.
//! Endpoint identity uses the full semantic form, not incomplete keys.

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::canonical::{CanonicalRelationKind, CanonicalSnapshot};
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, MemoryRegionNode, NumaNode,
    PlatformNode,
};
use crate::platform::provenance::{FirmwareSource, Provenance};
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::{GraphId, PlatformGraphBuilder};

fn cpu(hw: u64) -> PlatformNode {
    PlatformNode::Cpu(CpuNode::new(
        0,
        hw,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        Provenance::synthetic(0, 0),
    ))
}

fn numa(domain: u32) -> PlatformNode {
    PlatformNode::Numa(NumaNode {
        domain_id: domain,
        enabled: EnabledState::Enabled,
        provenance: Provenance::synthetic(0, 0),
    })
}

fn bus(id: u32) -> PlatformNode {
    PlatformNode::Bus(BusNode {
        bus_id: id,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance::synthetic(0, 0),
    })
}

fn device(ident: u64) -> PlatformNode {
    PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Platform {
            namespace: 0,
            identifier: ident,
        },
        DeviceCapabilities::from_bits(0),
        Provenance::synthetic(0, 0),
    ))
}

fn firmware(obj: u64) -> PlatformNode {
    PlatformNode::Firmware(FirmwareNode {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: obj,
        object_tag: 0,
        provenance: Provenance::synthetic(0, 0),
    })
}

fn intdom(id: u32) -> PlatformNode {
    PlatformNode::InterruptDomain(InterruptDomainNode {
        domain_id: id,
        class: InterruptDomainClass::Global,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: true,
        msi_capable: false,
        provenance: Provenance::synthetic(0, 0),
    })
}

#[test]
fn numa_cross_syntax_produces_identical_snapshots() {
    // Cpu BelongsToNuma Numa
    let mut b1 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(1)).unwrap();
    let c1 = b1.add_node(cpu(1)).unwrap();
    let n1 = b1.add_node(numa(0)).unwrap();
    b1.add_relation(Relation::new(RelationKind::BelongsToNuma, c1, n1))
        .unwrap();
    let s1 = CanonicalSnapshot::<8, 8>::from_graph(&b1.finalize().unwrap()).unwrap();

    // Numa Contains Cpu
    let mut b2 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(1)).unwrap();
    let c2 = b2.add_node(cpu(1)).unwrap();
    let n2 = b2.add_node(numa(0)).unwrap();
    b2.add_relation(Relation::new(RelationKind::Contains, n2, c2))
        .unwrap();
    let s2 = CanonicalSnapshot::<8, 8>::from_graph(&b2.finalize().unwrap()).unwrap();

    // Cpu ChildOf Numa
    let mut b3 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(1)).unwrap();
    let c3 = b3.add_node(cpu(1)).unwrap();
    let n3 = b3.add_node(numa(0)).unwrap();
    b3.add_relation(Relation::new(RelationKind::ChildOf, c3, n3))
        .unwrap();
    let s3 = CanonicalSnapshot::<8, 8>::from_graph(&b3.finalize().unwrap()).unwrap();

    assert_eq!(s1, s2);
    assert_eq!(s2, s3);
    assert_eq!(s1.relation_count(), 1);
    let r = s1.relation_at(0).unwrap();
    assert_eq!(r.kind, CanonicalRelationKind::NumaParent);
}

#[test]
fn bus_cross_syntax_produces_identical_snapshots() {
    // Device AttachedToBus Bus
    let mut b1 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(2)).unwrap();
    let d1 = b1.add_node(device(1)).unwrap();
    let u1 = b1.add_node(bus(0)).unwrap();
    b1.add_relation(Relation::new(RelationKind::AttachedToBus, d1, u1))
        .unwrap();
    let s1 = CanonicalSnapshot::<8, 8>::from_graph(&b1.finalize().unwrap()).unwrap();

    // Bus Contains Device
    let mut b2 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(2)).unwrap();
    let d2 = b2.add_node(device(1)).unwrap();
    let u2 = b2.add_node(bus(0)).unwrap();
    b2.add_relation(Relation::new(RelationKind::Contains, u2, d2))
        .unwrap();
    let s2 = CanonicalSnapshot::<8, 8>::from_graph(&b2.finalize().unwrap()).unwrap();

    // Device ChildOf Bus
    let mut b3 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(2)).unwrap();
    let d3 = b3.add_node(device(1)).unwrap();
    let u3 = b3.add_node(bus(0)).unwrap();
    b3.add_relation(Relation::new(RelationKind::ChildOf, d3, u3))
        .unwrap();
    let s3 = CanonicalSnapshot::<8, 8>::from_graph(&b3.finalize().unwrap()).unwrap();

    assert_eq!(s1, s2);
    assert_eq!(s2, s3);
    assert_eq!(
        s1.relation_at(0).unwrap().kind,
        CanonicalRelationKind::BusParent
    );
}

#[test]
fn bus_cross_syntax_with_subordinate_bus() {
    // ChildBus AttachedToBus ParentBus
    let mut b1 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(21)).unwrap();
    let parent1 = b1.add_node(bus(0)).unwrap();
    let child1 = b1.add_node(bus(1)).unwrap();
    b1.add_relation(Relation::new(RelationKind::AttachedToBus, child1, parent1))
        .unwrap();
    let s1 = CanonicalSnapshot::<8, 8>::from_graph(&b1.finalize().unwrap()).unwrap();

    // ParentBus Contains ChildBus
    let mut b2 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(21)).unwrap();
    let parent2 = b2.add_node(bus(0)).unwrap();
    let child2 = b2.add_node(bus(1)).unwrap();
    b2.add_relation(Relation::new(RelationKind::Contains, parent2, child2))
        .unwrap();
    let s2 = CanonicalSnapshot::<8, 8>::from_graph(&b2.finalize().unwrap()).unwrap();

    // ChildBus ChildOf ParentBus
    let mut b3 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(21)).unwrap();
    let parent3 = b3.add_node(bus(0)).unwrap();
    let child3 = b3.add_node(bus(1)).unwrap();
    b3.add_relation(Relation::new(RelationKind::ChildOf, child3, parent3))
        .unwrap();
    let s3 = CanonicalSnapshot::<8, 8>::from_graph(&b3.finalize().unwrap()).unwrap();

    assert_eq!(s1, s2);
    assert_eq!(s2, s3);
}

#[test]
fn firmware_cross_syntax_produces_identical_snapshots() {
    // Parent Contains Child
    let mut b1 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(3)).unwrap();
    let p1 = b1.add_node(firmware(1)).unwrap();
    let c1 = b1.add_node(firmware(2)).unwrap();
    b1.add_relation(Relation::new(RelationKind::Contains, p1, c1))
        .unwrap();
    let s1 = CanonicalSnapshot::<8, 8>::from_graph(&b1.finalize().unwrap()).unwrap();

    // Child ChildOf Parent
    let mut b2 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(3)).unwrap();
    let p2 = b2.add_node(firmware(1)).unwrap();
    let c2 = b2.add_node(firmware(2)).unwrap();
    b2.add_relation(Relation::new(RelationKind::ChildOf, c2, p2))
        .unwrap();
    let s2 = CanonicalSnapshot::<8, 8>::from_graph(&b2.finalize().unwrap()).unwrap();

    assert_eq!(s1, s2);
    assert_eq!(
        s1.relation_at(0).unwrap().kind,
        CanonicalRelationKind::FirmwareParent
    );
}

#[test]
fn different_relation_kinds_with_same_endpoints_differ() {
    // ChildBus AttachedToBus ParentBus  vs  ChildBus AliasOf ParentBus
    let mut b1 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(4)).unwrap();
    let parent1 = b1.add_node(bus(0)).unwrap();
    let child1 = b1.add_node(bus(1)).unwrap();
    b1.add_relation(Relation::new(RelationKind::AttachedToBus, child1, parent1))
        .unwrap();
    let s1 = CanonicalSnapshot::<8, 8>::from_graph(&b1.finalize().unwrap()).unwrap();

    let mut b2 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(4)).unwrap();
    let parent2 = b2.add_node(bus(0)).unwrap();
    let child2 = b2.add_node(bus(1)).unwrap();
    b2.add_relation(Relation::new(RelationKind::AliasOf, child2, parent2))
        .unwrap();
    let s2 = CanonicalSnapshot::<8, 8>::from_graph(&b2.finalize().unwrap()).unwrap();

    // Node sequences equal; relations differ.
    assert_eq!(
        s1.iter_nodes().collect::<Vec<_>>(),
        s2.iter_nodes().collect::<Vec<_>>()
    );
    assert_ne!(s1, s2);
}

#[test]
fn alias_of_preserves_direction() {
    // P1 decision: AliasOf is NOT symmetric in the snapshot.
    let mut b1 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(5)).unwrap();
    let a1 = b1.add_node(bus(0)).unwrap();
    let b_id1 = b1.add_node(bus(1)).unwrap();
    b1.add_relation(Relation::new(RelationKind::AliasOf, a1, b_id1))
        .unwrap();
    let s1 = CanonicalSnapshot::<8, 8>::from_graph(&b1.finalize().unwrap()).unwrap();

    let mut b2 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(5)).unwrap();
    let a2 = b2.add_node(bus(0)).unwrap();
    let b_id2 = b2.add_node(bus(1)).unwrap();
    b2.add_relation(Relation::new(RelationKind::AliasOf, b_id2, a2))
        .unwrap();
    let s2 = CanonicalSnapshot::<8, 8>::from_graph(&b2.finalize().unwrap()).unwrap();

    assert_ne!(s1, s2);
    assert_eq!(
        s1.relation_at(0).unwrap().kind,
        CanonicalRelationKind::AliasOf
    );
    assert_eq!(
        s2.relation_at(0).unwrap().kind,
        CanonicalRelationKind::AliasOf
    );
}

#[test]
fn relation_endpoint_full_identity_distinguishes_targets() {
    // Same nodes set; relation targets different interrupt domains.
    let mut b1 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(6)).unwrap();
    let d1 = b1.add_node(device(1)).unwrap();
    let ia1 = b1.add_node(intdom(0)).unwrap();
    let _ib1 = b1.add_node(intdom(1)).unwrap();
    b1.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        d1,
        ia1,
    ))
    .unwrap();
    let s1 = CanonicalSnapshot::<8, 8>::from_graph(&b1.finalize().unwrap()).unwrap();

    let mut b2 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(6)).unwrap();
    let d2 = b2.add_node(device(1)).unwrap();
    let _ia2 = b2.add_node(intdom(0)).unwrap();
    let ib2 = b2.add_node(intdom(1)).unwrap();
    b2.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        d2,
        ib2,
    ))
    .unwrap();
    let s2 = CanonicalSnapshot::<8, 8>::from_graph(&b2.finalize().unwrap()).unwrap();

    assert_eq!(
        s1.iter_nodes().collect::<Vec<_>>(),
        s2.iter_nodes().collect::<Vec<_>>()
    );
    assert_ne!(s1, s2);
    assert_eq!(s1.relation_count(), 1);
    assert_eq!(s2.relation_count(), 1);
}

#[test]
fn relation_insertion_order_does_not_affect_snapshot() {
    let mut b1 = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(7)).unwrap();
    let c = b1.add_node(cpu(1)).unwrap();
    let n = b1.add_node(numa(0)).unwrap();
    let d = b1.add_node(device(1)).unwrap();
    let u = b1.add_node(bus(0)).unwrap();
    let m = b1
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            Provenance::synthetic(0, 0),
        )))
        .unwrap();
    b1.add_relation(Relation::new(RelationKind::BelongsToNuma, c, n))
        .unwrap();
    b1.add_relation(Relation::new(RelationKind::AttachedToBus, d, u))
        .unwrap();
    b1.add_relation(Relation::new(RelationKind::BackedByMemory, d, m))
        .unwrap();
    let s1 = CanonicalSnapshot::<16, 16>::from_graph(&b1.finalize().unwrap()).unwrap();

    let mut b2 = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(7)).unwrap();
    let c = b2.add_node(cpu(1)).unwrap();
    let n = b2.add_node(numa(0)).unwrap();
    let d = b2.add_node(device(1)).unwrap();
    let u = b2.add_node(bus(0)).unwrap();
    let m = b2
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            Provenance::synthetic(0, 0),
        )))
        .unwrap();
    // Reverse relation insertion order
    b2.add_relation(Relation::new(RelationKind::BackedByMemory, d, m))
        .unwrap();
    b2.add_relation(Relation::new(RelationKind::AttachedToBus, d, u))
        .unwrap();
    b2.add_relation(Relation::new(RelationKind::BelongsToNuma, c, n))
        .unwrap();
    let s2 = CanonicalSnapshot::<16, 16>::from_graph(&b2.finalize().unwrap()).unwrap();

    assert_eq!(s1.relation_count(), 3);
    assert_eq!(s2.relation_count(), 3);
    assert_eq!(s1, s2);
}
