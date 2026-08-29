//! Cross-fragment node/relation arbitration and structural failures (P2-R2).

use crate::platform::adapters::{
    AdapterError, AdapterFragment, AdapterFragmentBuilder, AdapterRelationKind,
    CompositionConflictPolicy, FragmentCompositionInput, FragmentCompositionOutput,
    FragmentEndpoint, FragmentId, FragmentRelation, SourceOrderKey, compose_fragments,
};
use crate::platform::attributes::InterruptDomainClass;
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    MemoryAttributes, MemoryKind,
};
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, InterruptDomainNode, MemoryRegionNode,
};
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

fn cpu_enabled(hw: u64, enabled: EnabledState, object: u64) -> PlatformNode {
    PlatformNode::Cpu(CpuNode::new(
        0,
        hw,
        enabled,
        false,
        ArchitectureClass::Synthetic,
        p(object),
    ))
}

fn device(id: u64, object: u64) -> PlatformNode {
    PlatformNode::Device(DeviceNode::new(
        DeviceClass::Network,
        DeviceLocator::Virtual {
            transport: 0,
            identifier: id,
        },
        DeviceCapabilities::from_bits(0),
        p(object),
    ))
}

fn bus(id: u32, object: u64) -> PlatformNode {
    PlatformNode::Bus(BusNode {
        bus_id: id,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p(object),
    })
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

/// Two fragments, same SemanticKey, different SemanticNode (enabled vs disabled).
fn conflicting_cpu_fragments() -> (AdapterFragment<2, 0>, AdapterFragment<2, 0>) {
    let mut fa =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    fa.add_node(cpu_enabled(42, EnabledState::Enabled, 1))
        .unwrap();
    let a = fa.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(cpu_enabled(42, EnabledState::Disabled, 2))
        .unwrap();
    let b = fb.finalize().unwrap();
    (a, b)
}

#[test]
fn node_conflict_reject_reports_winner_by_order_key() {
    let base = empty_graph::<8, 8>(1);
    let (frag_a, frag_b) = conflicting_cpu_fragments();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();
    let a_before = fragment_snapshot(&frag_a);
    let b_before = fragment_snapshot(&frag_b);

    // Slice order B first, but A has earlier SourceOrderKey → winner A.
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
        FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
    ];
    match compose_fragments::<8, 8, 2, 0, 8, 8, 2>(
        &base,
        &inputs,
        GraphId::new(9),
        CompositionConflictPolicy::Reject,
    ) {
        Err(AdapterError::CrossFragmentNodeConflict {
            key,
            winner,
            challenger,
        }) => {
            assert_eq!(
                key,
                SemanticKey::Cpu {
                    architecture: ArchitectureClass::Synthetic,
                    hardware_id: 42,
                }
            );
            assert_eq!(winner, FragmentId::new(1));
            assert_eq!(challenger, FragmentId::new(2));
        }
        Err(e) => panic!("unexpected error: {e:?}"),
        Ok(_) => panic!("must reject"),
    }

    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&frag_a), a_before);
    assert_eq!(fragment_snapshot(&frag_b), b_before);
}

#[test]
fn node_conflict_prefer_earlier_suppresses_independent_of_slice() {
    let base = empty_graph::<8, 8>(1);
    let (frag_a, frag_b) = conflicting_cpu_fragments();

    for a_first in [true, false] {
        let inputs = if a_first {
            [
                FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
                FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
            ]
        } else {
            [
                FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
                FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
            ]
        };

        let out: FragmentCompositionOutput<8, 8, 2, 2> = compose_fragments(
            &base,
            &inputs,
            GraphId::new(if a_first { 30 } else { 31 }),
            CompositionConflictPolicy::PreferEarlier,
        )
        .unwrap();

        assert_eq!(out.graph().node_count(), 1);
        let live = out.graph().iter_nodes().next().unwrap().1;
        // Winner A: Enabled.
        assert_eq!(
            live.semantic_form(),
            cpu_enabled(42, EnabledState::Enabled, 1).semantic_form()
        );
        assert_eq!(live.provenance().source_object, 1);

        let entry_a = out.fragments().find(FragmentId::new(1)).unwrap();
        let entry_b = out.fragments().find(FragmentId::new(2)).unwrap();
        assert_eq!(entry_a.stats().nodes_inserted, 1);
        assert_eq!(entry_a.stats().nodes_suppressed, 0);
        assert_eq!(entry_b.stats().nodes_suppressed, 1);
        assert_eq!(entry_b.stats().nodes_inserted, 0);

        let id_a = entry_a.node_map().iter().next().unwrap().graph_node;
        let id_b = entry_b.node_map().iter().next().unwrap().graph_node;
        assert_eq!(id_a, id_b);

        assert_eq!(out.report().fragment_nodes_suppressed, 1);
        assert_eq!(out.report().fragment_nodes_inserted, 1);
    }
}

#[test]
fn base_node_conflict_always_errors_even_prefer_earlier() {
    let mut b = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(1)).unwrap();
    b.add_node(cpu_enabled(42, EnabledState::Enabled, 1))
        .unwrap();
    let base = b.finalize().unwrap();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(9), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(cpu_enabled(42, EnabledState::Disabled, 9))
        .unwrap();
    let frag = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&frag);

    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        &frag,
    )];
    match compose_fragments::<8, 8, 2, 0, 8, 8, 1>(
        &base,
        &inputs,
        GraphId::new(2),
        CompositionConflictPolicy::PreferEarlier,
    ) {
        Err(AdapterError::Model(PlatformError::ConflictingNode)) => {}
        Err(e) => panic!("unexpected: {e:?}"),
        Ok(_) => panic!("base conflict must fail"),
    }
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&frag), frag_before);
}

fn bus_parent_conflict_fragments() -> (AdapterFragment<4, 4>, AdapterFragment<4, 4>) {
    // Fragment A: Device D → BusParent → Bus A  (also emits D and Bus A)
    let mut fa =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d = fa.add_node(device(1, 1)).unwrap();
    let ba = fa.add_node(bus(1, 2)).unwrap();
    fa.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d),
        target: FragmentEndpoint::Local(ba),
    })
    .unwrap();
    let a = fa.finalize().unwrap();

    // Fragment B: same Device D (same key/form) → BusParent → Bus B
    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d2 = fb.add_node(device(1, 10)).unwrap();
    let bb = fb.add_node(bus(2, 11)).unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d2),
        target: FragmentEndpoint::Local(bb),
    })
    .unwrap();
    let b = fb.finalize().unwrap();
    (a, b)
}

#[test]
fn singular_relation_conflict_reject() {
    let base = empty_graph::<16, 16>(1);
    let (frag_a, frag_b) = bus_parent_conflict_fragments();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    // Slice B first; order keys put A earlier.
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
        FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
    ];
    match compose_fragments::<16, 16, 4, 4, 16, 16, 2>(
        &base,
        &inputs,
        GraphId::new(5),
        CompositionConflictPolicy::Reject,
    ) {
        Err(AdapterError::CrossFragmentRelationConflict {
            kind,
            winner,
            challenger,
        }) => {
            assert_eq!(kind, RelationKind::AttachedToBus);
            assert_eq!(winner, FragmentId::new(1));
            assert_eq!(challenger, FragmentId::new(2));
        }
        Err(AdapterError::Model(PlatformError::MultipleParentsForbidden)) => {
            panic!("must not surface MultipleParentsForbidden for cross-fragment arbitration")
        }
        Err(e) => panic!("unexpected: {e:?}"),
        Ok(_) => panic!("must reject"),
    }
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
}

#[test]
fn singular_relation_conflict_prefer_earlier() {
    let base = empty_graph::<16, 16>(1);
    let (frag_a, frag_b) = bus_parent_conflict_fragments();

    for a_first in [true, false] {
        let inputs = if a_first {
            [
                FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
                FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
            ]
        } else {
            [
                FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
                FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
            ]
        };

        let out: FragmentCompositionOutput<16, 16, 2, 4> = compose_fragments(
            &base,
            &inputs,
            GraphId::new(if a_first { 40 } else { 41 }),
            CompositionConflictPolicy::PreferEarlier,
        )
        .unwrap();

        // Device D + Bus A + Bus B (both buses inserted; only one parent edge).
        assert_eq!(out.graph().node_count(), 3);
        let parents: Vec<_> = out
            .graph()
            .iter_relations()
            .filter(|r| r.kind == RelationKind::AttachedToBus)
            .collect();
        assert_eq!(parents.len(), 1);

        // Authority must be Bus A (bus_id 1).
        let auth = out.graph().get_node(parents[0].target).unwrap();
        assert_eq!(
            auth.semantic_key(),
            SemanticKey::Bus {
                class: BusClass::Platform,
                addressing_domain: 0,
                bus_id: 1,
            }
        );

        let entry_b = out.fragments().find(FragmentId::new(2)).unwrap();
        assert_eq!(entry_b.stats().relations_suppressed, 1);
        assert_eq!(out.report().fragment_relations_suppressed, 1);
    }
}

#[test]
fn base_relation_conflict_prefer_earlier_still_errors() {
    let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();
    let d = b.add_node(device(1, 1)).unwrap();
    let ba = b.add_node(bus(1, 2)).unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, d, ba))
        .unwrap();
    let base = b.finalize().unwrap();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d2 = fb.add_node(device(1, 10)).unwrap();
    let bb = fb.add_node(bus(2, 11)).unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d2),
        target: FragmentEndpoint::Local(bb),
    })
    .unwrap();
    let frag = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&frag);

    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        &frag,
    )];
    match compose_fragments::<16, 16, 4, 4, 16, 16, 1>(
        &base,
        &inputs,
        GraphId::new(9),
        CompositionConflictPolicy::PreferEarlier,
    ) {
        Err(AdapterError::Model(PlatformError::MultipleParentsForbidden)) => {}
        Err(e) => panic!("unexpected: {e:?}"),
        Ok(_) => panic!("must fail against base"),
    }
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&frag), frag_before);
}

#[test]
fn suppressed_node_relations_materialize_on_winner() {
    let base = empty_graph::<16, 16>(1);

    // Earlier: Device D enabled (winner).
    let mut fa =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    fa.add_node(device(1, 1)).unwrap();
    let frag_a = fa.finalize().unwrap();

    // Challenger: Device D with different capabilities → conflict suppress.
    // Plus IRQ domain and ServedByInterruptDomain relation.
    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    // Different capabilities → different semantic form, same key.
    let d_ch = fb
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(1),
            p(20),
        )))
        .unwrap();
    let irq = fb
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: 0,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: false,
            provenance: p(21),
        }))
        .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::ServedByInterruptDomain,
        source: FragmentEndpoint::Local(d_ch),
        target: FragmentEndpoint::Local(irq),
    })
    .unwrap();
    let frag_b = fb.finalize().unwrap();

    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
        FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
    ];
    let out: FragmentCompositionOutput<16, 16, 2, 4> = compose_fragments(
        &base,
        &inputs,
        GraphId::new(70),
        CompositionConflictPolicy::PreferEarlier,
    )
    .unwrap();

    // Winner device + irq domain (challenger device suppressed).
    assert_eq!(out.graph().node_count(), 2);
    assert_eq!(out.report().fragment_nodes_suppressed, 1);
    // Relation from challenger must materialize on winner device.
    let served: Vec<_> = out
        .graph()
        .iter_relations()
        .filter(|r| r.kind == RelationKind::ServedByInterruptDomain)
        .collect();
    assert_eq!(served.len(), 1);
    let subj = out.graph().get_node(served[0].source).unwrap();
    assert_eq!(
        subj.semantic_form(),
        device(1, 1).semantic_form(),
        "relation must bind to winner device form"
    );
}

#[test]
fn composition_relation_collapsed_to_self_error_variant() {
    // Public fragment builders reject self-edges and external shadowing of the
    // same SemanticKey, so a collapsed self-edge is not constructible via
    // normal fixtures. Keep the error variant present for API stability.
    let err = AdapterError::CompositionRelationCollapsedToSelf {
        kind: RelationKind::AliasOf,
        fragment_id: FragmentId::new(2),
    };
    assert!(matches!(
        err,
        AdapterError::CompositionRelationCollapsedToSelf { .. }
    ));
}

#[test]
fn hierarchical_cycle_across_fragments() {
    let base = empty_graph::<16, 16>(1);

    // A: Bus1 BusParent Bus2  (Bus2 parent of Bus1) — wait orientation:
    // BusParent: subject → authority. Bus1 → BusParent → Bus2 means Bus2 is parent of Bus1.
    // B: Bus2 BusParent Bus1 means Bus1 is parent of Bus2 → cycle.

    let mut fa =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let a1 = fa.add_node(bus(1, 1)).unwrap();
    let a2 = fa.add_node(bus(2, 2)).unwrap();
    fa.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(a1),
        target: FragmentEndpoint::Local(a2),
    })
    .unwrap();
    let frag_a = fa.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let b1 = fb.add_node(bus(1, 10)).unwrap();
    let b2 = fb.add_node(bus(2, 11)).unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(b2),
        target: FragmentEndpoint::Local(b1),
    })
    .unwrap();
    let frag_b = fb.finalize().unwrap();

    for (policy, gid) in [
        (CompositionConflictPolicy::Reject, 80u32),
        (CompositionConflictPolicy::PreferEarlier, 81u32),
    ] {
        let inputs = [
            FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
            FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
        ];
        match compose_fragments::<16, 16, 4, 4, 16, 16, 2>(
            &base,
            &inputs,
            GraphId::new(gid),
            policy,
        ) {
            Err(AdapterError::Model(PlatformError::HierarchicalCycle)) => {}
            Err(e) => panic!("unexpected {e:?} for {policy:?}"),
            Ok(_) => panic!("cycle must fail for {policy:?}"),
        }
    }
}

#[test]
fn memory_overlap_across_fragments() {
    let base = empty_graph::<16, 16>(1);

    let mut fa =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    fa.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1000,
        0x1000,
        MemoryKind::Usable,
        MemoryAttributes::from_bits(0),
        p(1),
    )))
    .unwrap();
    let frag_a = fa.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    // Partial overlap with A's region.
    fb.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1800,
        0x1000,
        MemoryKind::Usable,
        MemoryAttributes::from_bits(0),
        p(2),
    )))
    .unwrap();
    let frag_b = fb.finalize().unwrap();

    for policy in [
        CompositionConflictPolicy::Reject,
        CompositionConflictPolicy::PreferEarlier,
    ] {
        let inputs = [
            FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &frag_a),
            FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &frag_b),
        ];
        match compose_fragments::<16, 16, 2, 0, 16, 16, 2>(&base, &inputs, GraphId::new(90), policy)
        {
            Err(AdapterError::Model(PlatformError::InvalidMemoryOverlap)) => {}
            Err(e) => panic!("unexpected {e:?}"),
            Ok(_) => panic!("overlap must fail"),
        }
    }
}

#[test]
fn duplicate_singular_cross_fragment_reuses() {
    let base = empty_graph::<16, 16>(1);

    let mut fa =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d = fa.add_node(device(1, 1)).unwrap();
    let ba = fa.add_node(bus(1, 2)).unwrap();
    fa.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d),
        target: FragmentEndpoint::Local(ba),
    })
    .unwrap();
    let frag_a = fa.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d2 = fb.add_node(device(1, 10)).unwrap();
    let ba2 = fb.add_node(bus(1, 11)).unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d2),
        target: FragmentEndpoint::Local(ba2),
    })
    .unwrap();
    let frag_b = fb.finalize().unwrap();

    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &frag_a),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &frag_b),
    ];
    let out: FragmentCompositionOutput<16, 16, 2, 4> = compose_fragments(
        &base,
        &inputs,
        GraphId::new(55),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    assert_eq!(out.report().fragment_relations_inserted, 1);
    assert_eq!(out.report().fragment_relations_reused, 1);
    assert_eq!(out.report().fragment_relations_suppressed, 0);
    assert_eq!(out.graph().relation_count(), 1);
}

#[test]
fn cross_syntax_base_contains_fragment_bus_parent_reuses() {
    let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();
    let bus_id = b.add_node(bus(1, 1)).unwrap();
    let dev_id = b.add_node(device(1, 2)).unwrap();
    // Base stores Bus Contains Device (dual of AttachedToBus).
    b.add_relation(Relation::new(RelationKind::Contains, bus_id, dev_id))
        .unwrap();
    let base = b.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d = fb.add_node(device(1, 10)).unwrap();
    let ba = fb.add_node(bus(1, 11)).unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d),
        target: FragmentEndpoint::Local(ba),
    })
    .unwrap();
    let frag = fb.finalize().unwrap();

    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        &frag,
    )];
    let out: FragmentCompositionOutput<16, 16, 1, 4> = compose_fragments(
        &base,
        &inputs,
        GraphId::new(60),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    assert_eq!(out.report().fragment_relations_reused, 1);
    assert_eq!(out.report().fragment_relations_inserted, 0);
    assert_eq!(out.graph().relation_count(), 1);
}

/// Base owns D→A. F1 reuses that decision (must not claim authority).
/// F2 challenges with D→B. Both policies must surface MultipleParentsForbidden
/// from the P1 builder — never CrossFragmentRelationConflict.
fn base_owned_parent_with_challenger_fragments() -> (
    PlatformGraph<16, 16>,
    AdapterFragment<4, 4>,
    AdapterFragment<4, 4>,
) {
    let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();
    let d = b.add_node(device(1, 1)).unwrap();
    let ba = b.add_node(bus(1, 2)).unwrap();
    let _bb = b.add_node(bus(2, 3)).unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, d, ba))
        .unwrap();
    let base = b.finalize().unwrap();

    // F1: same nodes + BusParent(D, A) — exact base duplicate.
    let mut f1 =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d1 = f1.add_node(device(1, 10)).unwrap();
    let a1 = f1.add_node(bus(1, 11)).unwrap();
    let _b1 = f1.add_node(bus(2, 12)).unwrap();
    f1.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d1),
        target: FragmentEndpoint::Local(a1),
    })
    .unwrap();
    let frag_f1 = f1.finalize().unwrap();

    // F2: BusParent(D, B) — challenges base authority.
    let mut f2 =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d2 = f2.add_node(device(1, 20)).unwrap();
    let _a2 = f2.add_node(bus(1, 21)).unwrap();
    let b2 = f2.add_node(bus(2, 22)).unwrap();
    f2.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d2),
        target: FragmentEndpoint::Local(b2),
    })
    .unwrap();
    let frag_f2 = f2.finalize().unwrap();

    (base, frag_f1, frag_f2)
}

fn assert_base_duplicate_challenger_fails(policy: CompositionConflictPolicy, gid_base: u32) {
    let (base, frag_f1, frag_f2) = base_owned_parent_with_challenger_fragments();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();
    let f1_before = fragment_snapshot(&frag_f1);
    let f2_before = fragment_snapshot(&frag_f2);

    for (f1_first, gid) in [(true, gid_base), (false, gid_base + 1)] {
        let inputs = if f1_first {
            [
                FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_f1),
                FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_f2),
            ]
        } else {
            [
                FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_f2),
                FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_f1),
            ]
        };

        match compose_fragments::<16, 16, 4, 4, 16, 16, 2>(
            &base,
            &inputs,
            GraphId::new(gid),
            policy,
        ) {
            Err(AdapterError::Model(PlatformError::MultipleParentsForbidden)) => {}
            Err(AdapterError::CrossFragmentRelationConflict { .. }) => {
                panic!(
                    "must not surface CrossFragmentRelationConflict when authority is base-owned \
                     (policy={policy:?}, f1_first={f1_first})"
                )
            }
            Err(e) => panic!("unexpected: {e:?} (policy={policy:?}, f1_first={f1_first})"),
            Ok(_) => panic!("must fail (policy={policy:?}, f1_first={f1_first})"),
        }
    }

    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&frag_f1), f1_before);
    assert_eq!(fragment_snapshot(&frag_f2), f2_before);
}

#[test]
fn base_duplicate_does_not_claim_relation_authority_reject() {
    assert_base_duplicate_challenger_fails(CompositionConflictPolicy::Reject, 100);
}

#[test]
fn base_duplicate_does_not_claim_relation_authority_prefer_earlier() {
    assert_base_duplicate_challenger_fails(CompositionConflictPolicy::PreferEarlier, 110);
}

#[test]
fn multiple_fragments_may_reuse_same_base_singular_relation() {
    let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();
    let d = b.add_node(device(1, 1)).unwrap();
    let ba = b.add_node(bus(1, 2)).unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, d, ba))
        .unwrap();
    let base = b.finalize().unwrap();
    let base_rc = base.relation_count();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut f1 =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d1 = f1.add_node(device(1, 10)).unwrap();
    let a1 = f1.add_node(bus(1, 11)).unwrap();
    f1.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d1),
        target: FragmentEndpoint::Local(a1),
    })
    .unwrap();
    let frag_f1 = f1.finalize().unwrap();

    let mut f2 =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d2 = f2.add_node(device(1, 20)).unwrap();
    let a2 = f2.add_node(bus(1, 21)).unwrap();
    f2.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d2),
        target: FragmentEndpoint::Local(a2),
    })
    .unwrap();
    let frag_f2 = f2.finalize().unwrap();

    let f1_before = fragment_snapshot(&frag_f1);
    let f2_before = fragment_snapshot(&frag_f2);

    let mut snapshots = Vec::new();

    for policy in [
        CompositionConflictPolicy::Reject,
        CompositionConflictPolicy::PreferEarlier,
    ] {
        for f1_first in [true, false] {
            let inputs = if f1_first {
                [
                    FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_f1),
                    FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_f2),
                ]
            } else {
                [
                    FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_f2),
                    FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_f1),
                ]
            };

            let out: FragmentCompositionOutput<16, 16, 2, 4> =
                compose_fragments(&base, &inputs, GraphId::new(120), policy).unwrap_or_else(|e| {
                    panic!("must succeed (policy={policy:?}, f1_first={f1_first}): {e:?}")
                });

            assert_eq!(
                out.graph().relation_count(),
                base_rc,
                "policy={policy:?} f1_first={f1_first}"
            );
            assert_eq!(out.report().fragment_relations_inserted, 0);
            assert_eq!(out.report().fragment_relations_reused, 2);
            assert_eq!(out.report().fragment_relations_suppressed, 0);

            let entry_f1 = out.fragments().find(FragmentId::new(1)).unwrap();
            let entry_f2 = out.fragments().find(FragmentId::new(2)).unwrap();
            assert_eq!(entry_f1.stats().relations_reused, 1);
            assert_eq!(entry_f1.stats().relations_suppressed, 0);
            assert_eq!(entry_f2.stats().relations_reused, 1);
            assert_eq!(entry_f2.stats().relations_suppressed, 0);

            snapshots.push(CanonicalSnapshot::from_graph(out.graph()).unwrap());
        }
    }

    // Final semantic snapshot independent of slice order (within each policy pair).
    assert!(snapshots[0].semantically_eq(&snapshots[1]));
    assert!(snapshots[2].semantically_eq(&snapshots[3]));
    // And independent of policy when both only reuse base.
    assert!(snapshots[0].semantically_eq(&snapshots[2]));

    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&frag_f1), f1_before);
    assert_eq!(fragment_snapshot(&frag_f2), f2_before);
}

#[test]
fn cross_syntax_base_contains_challenger_still_multiple_parents() {
    // Base stores Bus Contains Device (dual of AttachedToBus / BusParent).
    let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();
    let bus_a = b.add_node(bus(1, 1)).unwrap();
    let dev = b.add_node(device(1, 2)).unwrap();
    let _bus_b = b.add_node(bus(2, 3)).unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, bus_a, dev))
        .unwrap();
    let base = b.finalize().unwrap();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    // F1 reuses cross-syntax: BusParent(D, A).
    let mut f1 =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d1 = f1.add_node(device(1, 10)).unwrap();
    let a1 = f1.add_node(bus(1, 11)).unwrap();
    let _b1 = f1.add_node(bus(2, 12)).unwrap();
    f1.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d1),
        target: FragmentEndpoint::Local(a1),
    })
    .unwrap();
    let frag_f1 = f1.finalize().unwrap();

    // F2 challenges: BusParent(D, B).
    let mut f2 =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d2 = f2.add_node(device(1, 20)).unwrap();
    let _a2 = f2.add_node(bus(1, 21)).unwrap();
    let b2 = f2.add_node(bus(2, 22)).unwrap();
    f2.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d2),
        target: FragmentEndpoint::Local(b2),
    })
    .unwrap();
    let frag_f2 = f2.finalize().unwrap();

    let f1_before = fragment_snapshot(&frag_f1);
    let f2_before = fragment_snapshot(&frag_f2);

    for policy in [
        CompositionConflictPolicy::Reject,
        CompositionConflictPolicy::PreferEarlier,
    ] {
        let inputs = [
            FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_f1),
            FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_f2),
        ];
        match compose_fragments::<16, 16, 4, 4, 16, 16, 2>(
            &base,
            &inputs,
            GraphId::new(130),
            policy,
        ) {
            Err(AdapterError::Model(PlatformError::MultipleParentsForbidden)) => {}
            Err(AdapterError::CrossFragmentRelationConflict { .. }) => {
                panic!("cross-syntax base ownership must not become fragment arbitration")
            }
            Err(e) => panic!("unexpected: {e:?} for {policy:?}"),
            Ok(_) => panic!("must fail for {policy:?}"),
        }
    }

    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&frag_f1), f1_before);
    assert_eq!(fragment_snapshot(&frag_f2), f2_before);
}
