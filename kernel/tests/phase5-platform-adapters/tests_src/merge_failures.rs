//! Failure matrix for transactional fragment merge (P2-R1).

use crate::platform::adapters::{
    AdapterError, AdapterFragment, AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint,
    FragmentId, FragmentMergeOutput, FragmentRelation, merge_fragment,
};
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    MemoryAttributes, MemoryKind,
};
use crate::platform::node::{BusNode, CpuNode, DeviceNode, MemoryRegionNode};
use crate::platform::{
    CanonicalSnapshot, FirmwareSource, GraphId, PlatformError, PlatformGraph, PlatformGraphBuilder,
    PlatformNode, Provenance, Relation, RelationKind, SemanticKey,
};

fn p(object: u64) -> Provenance {
    Provenance {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: object,
    }
}

fn cpu(hw: u64, object: u64) -> PlatformNode {
    PlatformNode::Cpu(CpuNode::new(
        0,
        hw,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p(object),
    ))
}

fn empty_graph<const N: usize, const R: usize>(gid: u32) -> PlatformGraph<N, R> {
    PlatformGraphBuilder::<N, R>::try_new(GraphId::new(gid))
        .unwrap()
        .finalize()
        .unwrap()
}

fn fragment_snapshot<const N: usize, const R: usize>(
    f: &AdapterFragment<N, R>,
) -> (
    FragmentId,
    usize,
    usize,
    Vec<PlatformNode>,
    Vec<FragmentRelation>,
) {
    (
        f.fragment_id(),
        f.node_count(),
        f.relation_count(),
        f.iter_nodes().map(|(_, n)| *n).collect(),
        f.iter_relations().copied().collect(),
    )
}

fn assert_base_intact<const N: usize, const R: usize>(
    base: &PlatformGraph<N, R>,
    before: &CanonicalSnapshot<N, R>,
    gid: GraphId,
    nc: usize,
    rc: usize,
) {
    assert_eq!(CanonicalSnapshot::from_graph(base).unwrap(), *before);
    assert_eq!(base.graph_id(), gid);
    assert_eq!(base.node_count(), nc);
    assert_eq!(base.relation_count(), rc);
}

#[test]
fn invalid_destination_graph_id() {
    let base = empty_graph::<4, 4>(1);
    let fragment =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();

    match merge_fragment::<4, 4, 0, 0, 4, 4>(&base, &fragment, GraphId::invalid()) {
        Err(AdapterError::InvalidDestinationGraphId) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("invalid GraphId must fail"),
    }
}

#[test]
fn destination_graph_id_collision() {
    let base = empty_graph::<4, 4>(42);
    let fragment =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();

    match merge_fragment::<4, 4, 0, 0, 4, 4>(&base, &fragment, GraphId::new(42)) {
        Err(AdapterError::DestinationGraphIdCollision) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("colliding GraphId must fail"),
    }
}

#[test]
fn base_not_finalized() {
    let base: PlatformGraph<4, 4> = PlatformGraph::try_new(GraphId::new(1)).unwrap();
    let fragment =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();

    match merge_fragment::<4, 4, 1, 0, 4, 4>(&base, &fragment, GraphId::new(2)) {
        Err(AdapterError::Model(PlatformError::NotFinalized)) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("non-finalized base must fail"),
    }
}

#[test]
fn unresolved_external_reference() {
    let base = empty_graph::<8, 8>(10);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 2>::try_new(FragmentId::new(11), FirmwareSource::Synthetic, 0)
            .unwrap();
    let dev = fb
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(1),
        )))
        .unwrap();
    let missing = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 99,
    };
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::External(missing),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&fragment);

    match merge_fragment::<8, 8, 2, 2, 8, 8>(&base, &fragment, GraphId::new(12)) {
        Err(AdapterError::UnresolvedExternalReference { key }) => {
            assert_eq!(key, missing);
        }
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("missing external must fail"),
    }

    assert_base_intact(&base, &base_before, GraphId::new(10), 0, 0);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn node_capacity_exceeded() {
    let mut b: PlatformGraphBuilder<2, 4> =
        PlatformGraphBuilder::try_new(GraphId::new(20)).unwrap();
    b.add_node(cpu(1, 1)).unwrap();
    b.add_node(cpu(2, 2)).unwrap();
    let base = b.finalize().unwrap();
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fb =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(21), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(cpu(3, 3)).unwrap();
    let fragment = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&fragment);

    // Output capacity equals base node count; new fragment node cannot fit.
    match merge_fragment::<2, 4, 1, 0, 2, 4>(&base, &fragment, GraphId::new(22)) {
        Err(AdapterError::Model(PlatformError::NodeCapacityExceeded)) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("node capacity must fail"),
    }

    assert_base_intact(&base, &base_before, GraphId::new(20), 2, 0);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn relation_capacity_exceeded() {
    let mut b: PlatformGraphBuilder<8, 1> =
        PlatformGraphBuilder::try_new(GraphId::new(30)).unwrap();
    let bus = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(1),
        }))
        .unwrap();
    let dev = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(2),
        )))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus))
        .unwrap();
    let base = b.finalize().unwrap();
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 2>::try_new(FragmentId::new(31), FirmwareSource::Synthetic, 0)
            .unwrap();
    let bus2 = fb
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 1,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(3),
        }))
        .unwrap();
    let dev2 = fb
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Storage,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 2,
            },
            DeviceCapabilities::from_bits(0),
            p(4),
        )))
        .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(dev2),
        target: FragmentEndpoint::Local(bus2),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&fragment);

    // Output relation capacity is 1 (base only).
    match merge_fragment::<8, 1, 2, 2, 8, 1>(&base, &fragment, GraphId::new(32)) {
        Err(AdapterError::Model(PlatformError::RelationCapacityExceeded)) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("relation capacity must fail"),
    }

    assert_base_intact(&base, &base_before, GraphId::new(30), 2, 1);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn conflicting_node() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(40)).unwrap();
    // CPU with hardware_id 1, acpi_id 0
    b.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        1,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p(1),
    )))
    .unwrap();
    let base = b.finalize().unwrap();
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fb =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(41), FirmwareSource::Synthetic, 0)
            .unwrap();
    // Same SemanticKey (acpi_id + hardware_id) but different enabled state → conflict.
    fb.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        1,
        EnabledState::Disabled,
        false,
        ArchitectureClass::Synthetic,
        p(2),
    )))
    .unwrap();
    let fragment = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&fragment);

    match merge_fragment::<8, 8, 1, 0, 8, 8>(&base, &fragment, GraphId::new(42)) {
        Err(AdapterError::Model(PlatformError::ConflictingNode)) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("conflicting node must fail"),
    }

    assert_base_intact(&base, &base_before, GraphId::new(40), 1, 0);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn memory_overlap_cross_boundary() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(50)).unwrap();
    b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1000,
        0x1000,
        MemoryKind::Usable,
        MemoryAttributes::from_bits(0),
        p(1),
    )))
    .unwrap();
    let base = b.finalize().unwrap();
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fb =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(51), FirmwareSource::Synthetic, 0)
            .unwrap();
    // Partial overlap: [0x1800, 0x2800) overlaps [0x1000, 0x2000)
    fb.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1800,
        0x1000,
        MemoryKind::Usable,
        MemoryAttributes::from_bits(0),
        p(2),
    )))
    .unwrap();
    let fragment = fb.finalize().unwrap();
    // Fragment alone is valid.
    assert_eq!(fragment.node_count(), 1);
    let frag_before = fragment_snapshot(&fragment);

    match merge_fragment::<8, 8, 1, 0, 8, 8>(&base, &fragment, GraphId::new(52)) {
        Err(AdapterError::Model(PlatformError::InvalidMemoryOverlap)) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("memory overlap must fail"),
    }

    assert_base_intact(&base, &base_before, GraphId::new(50), 1, 0);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn multiple_parent_cross_boundary() {
    let mut b: PlatformGraphBuilder<16, 16> =
        PlatformGraphBuilder::try_new(GraphId::new(60)).unwrap();
    let bus_a = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 1,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(1),
        }))
        .unwrap();
    let bus_b = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 2,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(2),
        }))
        .unwrap();
    let dev = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(3),
        )))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus_a))
        .unwrap();
    let _ = bus_b;
    let base = b.finalize().unwrap();
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();

    let dev_key = SemanticKey::Device {
        class: DeviceClass::Network,
        locator: DeviceLocator::Virtual {
            transport: 0,
            identifier: 1,
        },
    };
    let bus_b_key = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 2,
    };

    let mut fb =
        AdapterFragmentBuilder::<0, 2>::try_new(FragmentId::new(61), FirmwareSource::Synthetic, 0)
            .unwrap();
    // Fragment only knows one relation — valid in isolation.
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::External(dev_key),
        target: FragmentEndpoint::External(bus_b_key),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&fragment);

    match merge_fragment::<16, 16, 0, 2, 16, 16>(&base, &fragment, GraphId::new(62)) {
        Err(AdapterError::Model(PlatformError::MultipleParentsForbidden)) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("multiple parents must fail"),
    }

    assert_base_intact(&base, &base_before, GraphId::new(60), 3, 1);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn hierarchical_cycle_cross_boundary() {
    let mut b: PlatformGraphBuilder<16, 16> =
        PlatformGraphBuilder::try_new(GraphId::new(70)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: 1,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p(1),
    }))
    .unwrap();
    let base = b.finalize().unwrap();
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();

    let bus_a_key = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 1,
    };

    let mut fb =
        AdapterFragmentBuilder::<2, 4>::try_new(FragmentId::new(71), FirmwareSource::Synthetic, 0)
            .unwrap();
    let bus_b = fb
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 2,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(2),
        }))
        .unwrap();
    // B BusParent External(A)  => B attached to A
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(bus_b),
        target: FragmentEndpoint::External(bus_a_key),
    })
    .unwrap();
    // External(A) BusParent B  => A attached to B  (cycle when merged)
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::External(bus_a_key),
        target: FragmentEndpoint::Local(bus_b),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();
    // Fragment alone is valid (external edges cannot prove a local cycle).
    assert_eq!(fragment.relation_count(), 2);
    let frag_before = fragment_snapshot(&fragment);

    match merge_fragment::<16, 16, 2, 4, 16, 16>(&base, &fragment, GraphId::new(72)) {
        Err(AdapterError::Model(PlatformError::HierarchicalCycle)) => {}
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("cross-boundary cycle must fail"),
    }

    assert_base_intact(&base, &base_before, GraphId::new(70), 1, 0);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn base_and_fragment_intact_after_success_and_conflict() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(80)).unwrap();
    let old = b.add_node(cpu(5, 1)).unwrap();
    let base = b.finalize().unwrap();
    let before = CanonicalSnapshot::from_graph(&base).unwrap();
    let gid = base.graph_id();
    let nc = base.node_count();
    let rc = base.relation_count();

    let mut fb =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(81), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(cpu(6, 2)).unwrap();
    let fragment = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&fragment);

    // Success
    let _ok: FragmentMergeOutput<8, 8, 1> =
        merge_fragment(&base, &fragment, GraphId::new(82)).unwrap();
    assert_base_intact(&base, &before, gid, nc, rc);
    assert!(base.get_node(old).is_ok());
    assert_eq!(fragment_snapshot(&fragment), frag_before);

    // Conflict
    let mut fb2 =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(83), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb2.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        5,
        EnabledState::Disabled,
        false,
        ArchitectureClass::Synthetic,
        p(9),
    )))
    .unwrap();
    let frag2 = fb2.finalize().unwrap();
    let frag2_before = fragment_snapshot(&frag2);
    match merge_fragment::<8, 8, 1, 0, 8, 8>(&base, &frag2, GraphId::new(84)) {
        Err(AdapterError::Model(PlatformError::ConflictingNode)) => {}
        Err(other) => panic!("expected conflict, got {other:?}"),
        Ok(_) => panic!("expected conflict"),
    }
    assert_base_intact(&base, &before, gid, nc, rc);
    assert!(base.get_node(old).is_ok());
    assert_eq!(fragment_snapshot(&frag2), frag2_before);
}
