//! Cross-fragment external reference resolution (P2-R2).

use crate::platform::adapters::{
    AdapterError, AdapterFragmentBuilder, AdapterRelationKind, CompositionConflictPolicy,
    FragmentCompositionInput, FragmentCompositionOutput, FragmentEndpoint, FragmentId,
    FragmentRelation, SourceOrderKey, compose_fragments, merge_fragment,
};
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
};
use crate::platform::node::{BusNode, CpuNode, DeviceNode};
use crate::platform::{
    CanonicalSnapshot, FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode,
    Provenance, SemanticKey,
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

#[test]
fn forward_external_reference_resolved() {
    // Fragment A (earlier) has a relation with External(key of node from B).
    // Fragment B (later) emits that node.
    // All nodes are applied before any relation → forward refs succeed.

    let base = empty_graph::<16, 16>(1);

    let mut fa =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d = fa.add_node(device(1, 1)).unwrap();
    // External key of Bus 7, which only B will emit.
    fa.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d),
        target: FragmentEndpoint::External(SemanticKey::Bus {
            class: BusClass::Platform,
            addressing_domain: 0,
            bus_id: 7,
        }),
    })
    .unwrap();
    let frag_a = fa.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(bus(7, 2)).unwrap();
    let frag_b = fb.finalize().unwrap();

    for a_first in [true, false] {
        let inputs = if a_first {
            [
                FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
                FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
            ]
        } else {
            // Slice order inverted; SourceOrderKey still A then B.
            [
                FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
                FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
            ]
        };

        let out: FragmentCompositionOutput<16, 16, 2, 4> = compose_fragments(
            &base,
            &inputs,
            GraphId::new(if a_first { 10 } else { 11 }),
            CompositionConflictPolicy::Reject,
        )
        .unwrap();

        assert_eq!(out.report().external_from_fragments, 1);
        assert_eq!(out.report().external_from_base, 0);
        assert_eq!(out.graph().relation_count(), 1);
        let entry_a = out.fragments().find(FragmentId::new(1)).unwrap();
        assert_eq!(entry_a.stats().external_from_fragments, 1);
    }
}

#[test]
fn backward_external_and_base_external() {
    let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();
    b.add_node(bus(1, 1)).unwrap();
    let base = b.finalize().unwrap();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    // A earlier: emits device D.
    let mut fa =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    fa.add_node(device(1, 10)).unwrap();
    let frag_a = fa.finalize().unwrap();

    // B later: attach local device to base bus + alias to device from A.
    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    // Need a local subject for BusParent — emit a second device and attach to base bus,
    // and also attach external device from A to a local bus for fragment-external count.
    let d2 = fb.add_node(device(2, 20)).unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d2),
        target: FragmentEndpoint::External(SemanticKey::Bus {
            class: BusClass::Platform,
            addressing_domain: 0,
            bus_id: 1,
        }),
    })
    .unwrap();
    // Backward: external device from earlier fragment A as AliasOf with local device?
    // AliasOf needs same kind. Local d2 AliasOf External(device 1).
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::AliasOf,
        source: FragmentEndpoint::Local(d2),
        target: FragmentEndpoint::External(SemanticKey::Device {
            class: DeviceClass::Network,
            locator: DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
        }),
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
        GraphId::new(20),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    // One external to base (bus), one external to fragment A (device).
    assert_eq!(out.report().external_from_base, 1);
    assert_eq!(out.report().external_from_fragments, 1);
    let entry_b = out.fragments().find(FragmentId::new(2)).unwrap();
    assert_eq!(entry_b.stats().external_from_base, 1);
    assert_eq!(entry_b.stats().external_from_fragments, 1);

    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
}

#[test]
fn missing_external_after_global_nodes() {
    let base = empty_graph::<8, 8>(1);
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fa =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d = fa.add_node(device(1, 1)).unwrap();
    let missing = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 99,
    };
    fa.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d),
        target: FragmentEndpoint::External(missing),
    })
    .unwrap();
    let frag = fa.finalize().unwrap();
    let frag_nodes: Vec<_> = frag.iter_nodes().map(|(_, n)| *n).collect();

    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        &frag,
    )];
    match compose_fragments::<8, 8, 4, 4, 8, 8, 1>(
        &base,
        &inputs,
        GraphId::new(3),
        CompositionConflictPolicy::Reject,
    ) {
        Err(AdapterError::UnresolvedExternalReference { key }) => {
            assert_eq!(key, missing);
        }
        Err(e) => panic!("unexpected: {e:?}"),
        Ok(_) => panic!("must fail"),
    }

    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(frag.node_count(), frag_nodes.len());
    assert_eq!(frag.fragment_id(), FragmentId::new(1));
}

#[test]
fn single_fragment_compose_matches_merge_on_external() {
    let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();
    b.add_node(bus(5, 1)).unwrap();
    let base = b.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    let d = fb.add_node(device(1, 2)).unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(d),
        target: FragmentEndpoint::External(SemanticKey::Bus {
            class: BusClass::Platform,
            addressing_domain: 0,
            bus_id: 5,
        }),
    })
    .unwrap();
    let frag = fb.finalize().unwrap();

    let merged = merge_fragment::<16, 16, 4, 4, 16, 16>(&base, &frag, GraphId::new(40)).unwrap();
    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        &frag,
    )];
    let composed: FragmentCompositionOutput<16, 16, 1, 4> = compose_fragments(
        &base,
        &inputs,
        GraphId::new(40),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    let ms = CanonicalSnapshot::from_graph(merged.graph()).unwrap();
    let cs = CanonicalSnapshot::from_graph(composed.graph()).unwrap();
    assert!(ms.semantically_eq(&cs));
    assert_eq!(merged.report().external_references_resolved, 1);
    assert_eq!(composed.report().external_from_base, 1);
    assert_eq!(composed.report().external_from_fragments, 0);
}

#[test]
fn index_find_and_resolve_errors() {
    let base = empty_graph::<8, 8>(1);
    let mut fa =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    let local = fa.add_node(cpu(1, 1)).unwrap();
    let frag = fa.finalize().unwrap();
    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        &frag,
    )];
    let out: FragmentCompositionOutput<8, 8, 1, 2> = compose_fragments(
        &base,
        &inputs,
        GraphId::new(7),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    assert!(out.fragments().find(FragmentId::new(1)).is_ok());
    match out.fragments().find(FragmentId::invalid()) {
        Err(AdapterError::InvalidFragmentId) => {}
        Err(e) => panic!("expected InvalidFragmentId, got {e:?}"),
        Ok(_) => panic!("expected InvalidFragmentId"),
    }
    match out.fragments().find(FragmentId::new(99)) {
        Err(AdapterError::InvalidFragmentId) => {}
        Err(e) => panic!("expected InvalidFragmentId, got {e:?}"),
        Ok(_) => panic!("expected InvalidFragmentId"),
    }

    assert!(out.fragments().resolve(local).is_ok());

    let mut fb =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(99), FirmwareSource::Synthetic, 0)
            .unwrap();
    let foreign = fb.add_node(cpu(9, 9)).unwrap();
    match out.fragments().resolve(foreign) {
        Err(AdapterError::ForeignFragmentNodeId) => {}
        Err(e) => panic!("expected ForeignFragmentNodeId, got {e:?}"),
        Ok(_) => panic!("expected ForeignFragmentNodeId"),
    }
}

#[test]
fn output_order_base_then_source_order_keys() {
    let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();
    b.add_node(cpu(100, 1)).unwrap();
    let base = b.finalize().unwrap();

    let mut fa =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    fa.add_node(cpu(10, 10)).unwrap();
    let frag_a = fa.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(cpu(20, 20)).unwrap();
    let frag_b = fb.finalize().unwrap();

    // Slice B then A.
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
        FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
    ];
    let out: FragmentCompositionOutput<16, 16, 2, 2> = compose_fragments(
        &base,
        &inputs,
        GraphId::new(50),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    let forms: Vec<_> = out
        .graph()
        .iter_nodes()
        .map(|(_, n)| n.semantic_form())
        .collect();
    assert_eq!(forms.len(), 3);
    assert_eq!(forms[0], cpu(100, 1).semantic_form());
    assert_eq!(forms[1], cpu(10, 10).semantic_form());
    assert_eq!(forms[2], cpu(20, 20).semantic_form());
}

#[test]
fn reapplication_batch_with_relations_ok() {
    let base0 = empty_graph::<16, 16>(1);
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
    let frag = fa.finalize().unwrap();

    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        &frag,
    )];
    let out1: FragmentCompositionOutput<16, 16, 1, 4> = compose_fragments(
        &base0,
        &inputs,
        GraphId::new(10),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(out1.report().fragment_nodes_inserted, 2);
    assert_eq!(out1.report().fragment_relations_inserted, 1);

    let out2: FragmentCompositionOutput<16, 16, 1, 4> = compose_fragments(
        out1.graph(),
        &inputs,
        GraphId::new(11),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(out2.report().fragment_nodes_inserted, 0);
    assert_eq!(out2.report().fragment_nodes_reused, 2);
    assert_eq!(out2.report().fragment_relations_inserted, 0);
    assert_eq!(out2.report().fragment_relations_reused, 1);

    let s1 = CanonicalSnapshot::from_graph(out1.graph()).unwrap();
    let s2 = CanonicalSnapshot::from_graph(out2.graph()).unwrap();
    assert!(s1.semantically_eq(&s2));
}
