//! Deterministic multi-fragment composition order and identity (P2-R2).

use crate::platform::adapters::{
    AdapterError, AdapterFragment, AdapterFragmentBuilder, CompositionConflictPolicy,
    CompositionReport, FragmentCompositionInput, FragmentCompositionOutput, FragmentId,
    FragmentRelation, SourceOrderKey, compose_fragments, merge_fragment,
};
use crate::platform::attributes::{ArchitectureClass, EnabledState};
use crate::platform::node::CpuNode;
use crate::platform::{
    CanonicalSnapshot, FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode,
    Provenance, SemanticNode,
};

fn p(object: u64) -> Provenance {
    Provenance {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: object,
    }
}

fn p_src(source: FirmwareSource, instance: u32, object: u64) -> Provenance {
    Provenance {
        source,
        source_instance: instance,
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

fn cpu_with_prov(hw: u64, prov: Provenance) -> PlatformNode {
    PlatformNode::Cpu(CpuNode::new(
        0,
        hw,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        prov,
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

fn semantic_forms<const N: usize, const R: usize>(g: &PlatformGraph<N, R>) -> Vec<SemanticNode> {
    g.iter_nodes().map(|(_, n)| n.semantic_form()).collect()
}

#[test]
fn empty_batch_max_fragments_zero() {
    let mut b: PlatformGraphBuilder<8, 8> = PlatformGraphBuilder::try_new(GraphId::new(1)).unwrap();
    b.add_node(cpu(7, 1)).unwrap();
    let base = b.finalize().unwrap();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();
    let base_before = base_snap.clone();

    let inputs: [FragmentCompositionInput<'_, 0, 0>; 0] = [];
    let out: FragmentCompositionOutput<8, 8, 0, 0> = compose_fragments(
        &base,
        &inputs,
        GraphId::new(99),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    assert_eq!(out.graph().graph_id(), GraphId::new(99));
    assert_ne!(out.graph().graph_id(), base.graph_id());
    assert!(out.graph().is_finalized());
    assert!(out.fragments().is_empty());
    assert_eq!(out.fragments().len(), 0);
    assert_eq!(out.report().fragments_processed, 0);
    assert_eq!(out.report().fragment_nodes_inserted, 0);
    assert_eq!(out.report().fragment_nodes_reused, 0);
    assert_eq!(out.report().fragment_nodes_suppressed, 0);
    assert_eq!(out.report().fragment_relations_inserted, 0);
    assert_eq!(out.report().fragment_relations_reused, 0);
    assert_eq!(out.report().fragment_relations_suppressed, 0);
    assert_eq!(out.report().external_from_base, 0);
    assert_eq!(out.report().external_from_fragments, 0);
    assert_eq!(out.report().base_nodes_copied, 1);

    let out_snap = CanonicalSnapshot::from_graph(out.graph()).unwrap();
    assert!(base_snap.semantically_eq(&out_snap));
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(base.node_count(), 1);
}

#[test]
fn batch_capacity_exact_ok_and_exceeded() {
    let base = empty_graph::<4, 4>(1);
    let f0 =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(10), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();
    let f1 =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(11), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();

    let ok_inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f0),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &f1),
    ];
    let ok: FragmentCompositionOutput<4, 4, 2, 0> = compose_fragments(
        &base,
        &ok_inputs,
        GraphId::new(2),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(ok.report().fragments_processed, 2);

    // Exceeds MAX_FRAGMENTS=1 → error before any successful composition path.
    match compose_fragments::<4, 4, 0, 0, 4, 4, 1>(
        &base,
        &ok_inputs,
        GraphId::new(3),
        CompositionConflictPolicy::Reject,
    ) {
        Err(AdapterError::FragmentBatchCapacityExceeded) => {}
        Err(e) => panic!("unexpected error: {e:?}"),
        Ok(_) => panic!("capacity must fail"),
    }
}

#[test]
fn duplicate_fragment_id_before_duplicate_order_key() {
    let base = empty_graph::<4, 4>(1);
    let f0 =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(7), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();
    let f1 =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(7), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();

    // Same FragmentId and same order key — FragmentId wins.
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f0),
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f1),
    ];
    match compose_fragments::<4, 4, 0, 0, 4, 4, 2>(
        &base,
        &inputs,
        GraphId::new(9),
        CompositionConflictPolicy::Reject,
    ) {
        Err(AdapterError::DuplicateCompositionFragmentId { fragment_id }) => {
            assert_eq!(fragment_id, FragmentId::new(7));
        }
        Err(e) => panic!("expected DuplicateCompositionFragmentId, got {e:?}"),
        Ok(_) => panic!("must fail"),
    }

    // Distinct FragmentIds, same order key.
    let g0 =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();
    let g1 =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();
    let inputs2 = [
        FragmentCompositionInput::new(SourceOrderKey::new(5, 5), &g0),
        FragmentCompositionInput::new(SourceOrderKey::new(5, 5), &g1),
    ];
    match compose_fragments::<4, 4, 0, 0, 4, 4, 2>(
        &base,
        &inputs2,
        GraphId::new(10),
        CompositionConflictPolicy::Reject,
    ) {
        Err(AdapterError::DuplicateSourceOrderKey { order }) => {
            assert_eq!(order, SourceOrderKey::new(5, 5));
        }
        Err(e) => panic!("expected DuplicateSourceOrderKey, got {e:?}"),
        Ok(_) => panic!("must fail"),
    }
}

#[test]
fn all_six_permutations_identical_output() {
    let base = empty_graph::<16, 16>(1);

    let mut fa =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    fa.add_node(cpu(10, 1)).unwrap();
    let frag_a = fa.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(cpu(20, 2)).unwrap();
    let frag_b = fb.finalize().unwrap();

    let mut fc =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(3), FirmwareSource::Synthetic, 0)
            .unwrap();
    fc.add_node(cpu(30, 3)).unwrap();
    let frag_c = fc.finalize().unwrap();

    let a = FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a);
    let b = FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b);
    let c = FragmentCompositionInput::new(SourceOrderKey::new(30, 0), &frag_c);

    let perms: [[FragmentCompositionInput<'_, 2, 0>; 3]; 6] = [
        [a, b, c],
        [a, c, b],
        [b, a, c],
        [b, c, a],
        [c, a, b],
        [c, b, a],
    ];

    let mut reference_snap: Option<CanonicalSnapshot<16, 16>> = None;
    let mut reference_forms: Option<Vec<SemanticNode>> = None;
    let mut reference_report: Option<CompositionReport> = None;
    let mut reference_entry_ids: Option<Vec<FragmentId>> = None;

    for (i, inputs) in perms.iter().enumerate() {
        let out: FragmentCompositionOutput<16, 16, 3, 2> = compose_fragments(
            &base,
            inputs,
            GraphId::new(100 + i as u32),
            CompositionConflictPolicy::Reject,
        )
        .unwrap();

        let snap = CanonicalSnapshot::from_graph(out.graph()).unwrap();
        let forms = semantic_forms(out.graph());
        let entry_ids: Vec<_> = out.fragments().iter().map(|e| e.fragment_id()).collect();
        let report = *out.report();

        assert_eq!(
            entry_ids,
            vec![FragmentId::new(1), FragmentId::new(2), FragmentId::new(3)]
        );
        assert_eq!(forms.len(), 3);
        assert_eq!(forms[0], cpu(10, 1).semantic_form());
        assert_eq!(forms[1], cpu(20, 2).semantic_form());
        assert_eq!(forms[2], cpu(30, 3).semantic_form());
        assert_eq!(report.fragment_nodes_inserted, 3);
        assert_eq!(report.fragments_processed, 3);

        // Maps resolve all three handles.
        for entry in out.fragments().iter() {
            assert_eq!(entry.node_map().len(), 1);
            let local = entry.node_map().iter().next().unwrap().fragment_node;
            assert!(entry.node_map().resolve(local).is_ok());
            assert_eq!(
                out.fragments().resolve(local).unwrap().graph_id(),
                out.graph().graph_id()
            );
        }

        if let Some(ref r) = reference_snap {
            assert!(r.semantically_eq(&snap));
            assert_eq!(reference_forms.as_ref().unwrap(), &forms);
            assert_eq!(reference_report.unwrap(), report);
            assert_eq!(reference_entry_ids.as_ref().unwrap(), &entry_ids);
        } else {
            reference_snap = Some(snap);
            reference_forms = Some(forms);
            reference_report = Some(report);
            reference_entry_ids = Some(entry_ids);
        }
    }
}

#[test]
fn provenance_deterministic_independent_of_slice_order() {
    let base = empty_graph::<8, 8>(1);

    // Same semantic CPU (hw=42), different provenances.
    let mut fa =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(1), FirmwareSource::Acpi, 1)
            .unwrap();
    let ha = fa
        .add_node(cpu_with_prov(42, p_src(FirmwareSource::Acpi, 1, 100)))
        .unwrap();
    let frag_a = fa.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(2), FirmwareSource::DeviceTree, 2)
            .unwrap();
    let hb = fb
        .add_node(cpu_with_prov(42, p_src(FirmwareSource::DeviceTree, 2, 200)))
        .unwrap();
    let frag_b = fb.finalize().unwrap();

    for slice_order_a_first in [true, false] {
        let inputs = if slice_order_a_first {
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
            GraphId::new(if slice_order_a_first { 50 } else { 51 }),
            CompositionConflictPolicy::Reject,
        )
        .unwrap();

        assert_eq!(out.graph().node_count(), 1);
        // Earlier order key (A) supplies provenance.
        let live = out.graph().iter_nodes().next().unwrap().1;
        assert_eq!(live.provenance().source, FirmwareSource::Acpi);
        assert_eq!(live.provenance().source_instance, 1);
        assert_eq!(live.provenance().source_object, 100);

        let entry_a = out.fragments().find(FragmentId::new(1)).unwrap();
        let entry_b = out.fragments().find(FragmentId::new(2)).unwrap();
        assert_eq!(entry_a.stats().nodes_inserted, 1);
        assert_eq!(entry_a.stats().nodes_reused, 0);
        assert_eq!(entry_b.stats().nodes_inserted, 0);
        assert_eq!(entry_b.stats().nodes_reused, 1);

        let id_a = entry_a.node_map().resolve(ha).unwrap();
        let id_b = entry_b.node_map().resolve(hb).unwrap();
        assert_eq!(id_a, id_b);
    }
}

#[test]
fn reapplication_of_same_batch_reuses_everything() {
    let base0 = empty_graph::<16, 16>(1);
    let mut fa =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap();
    fa.add_node(cpu(1, 1)).unwrap();
    let frag_a = fa.finalize().unwrap();
    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(cpu(2, 2)).unwrap();
    let frag_b = fb.finalize().unwrap();

    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &frag_a),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &frag_b),
    ];

    let out1: FragmentCompositionOutput<16, 16, 2, 2> = compose_fragments(
        &base0,
        &inputs,
        GraphId::new(10),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(out1.report().fragment_nodes_inserted, 2);

    let out2: FragmentCompositionOutput<16, 16, 2, 2> = compose_fragments(
        out1.graph(),
        &inputs,
        GraphId::new(11),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    assert_eq!(out2.report().fragment_nodes_inserted, 0);
    assert_eq!(out2.report().fragment_nodes_reused, 2);
    assert_eq!(out2.report().fragment_relations_inserted, 0);
    assert_eq!(out2.report().fragment_nodes_suppressed, 0);

    let s1 = CanonicalSnapshot::from_graph(out1.graph()).unwrap();
    let s2 = CanonicalSnapshot::from_graph(out2.graph()).unwrap();
    assert!(s1.semantically_eq(&s2));
}

#[test]
fn merge_fragment_equivalence_with_compose_single() {
    let scenarios: Vec<(PlatformGraph<16, 16>, AdapterFragment<4, 4>, GraphId)> = {
        let mut out = Vec::new();

        // empty fragment
        {
            let base = empty_graph::<16, 16>(1);
            let frag = AdapterFragmentBuilder::<4, 4>::try_new(
                FragmentId::new(1),
                FirmwareSource::Synthetic,
                0,
            )
            .unwrap()
            .finalize()
            .unwrap();
            out.push((base, frag, GraphId::new(100)));
        }

        // insert nodes
        {
            let base = empty_graph::<16, 16>(2);
            let mut fb = AdapterFragmentBuilder::<4, 4>::try_new(
                FragmentId::new(2),
                FirmwareSource::Synthetic,
                0,
            )
            .unwrap();
            fb.add_node(cpu(1, 1)).unwrap();
            fb.add_node(cpu(2, 2)).unwrap();
            out.push((base, fb.finalize().unwrap(), GraphId::new(101)));
        }

        // reuse node
        {
            let mut b = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(3)).unwrap();
            b.add_node(cpu(42, 1)).unwrap();
            let base = b.finalize().unwrap();
            let mut fb = AdapterFragmentBuilder::<4, 4>::try_new(
                FragmentId::new(3),
                FirmwareSource::Acpi,
                1,
            )
            .unwrap();
            fb.add_node(cpu_with_prov(42, p_src(FirmwareSource::Acpi, 1, 99)))
                .unwrap();
            out.push((base, fb.finalize().unwrap(), GraphId::new(102)));
        }

        out
    };

    for (base, frag, gid) in scenarios {
        let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();
        let frag_before = fragment_snapshot(&frag);

        let merged = merge_fragment::<16, 16, 4, 4, 16, 16>(&base, &frag, gid).unwrap();
        let inputs = [FragmentCompositionInput::new(
            SourceOrderKey::new(0, 0),
            &frag,
        )];
        let composed: FragmentCompositionOutput<16, 16, 1, 4> =
            compose_fragments(&base, &inputs, gid, CompositionConflictPolicy::Reject).unwrap();

        let ms = CanonicalSnapshot::from_graph(merged.graph()).unwrap();
        let cs = CanonicalSnapshot::from_graph(composed.graph()).unwrap();
        assert!(ms.semantically_eq(&cs));

        let entry = composed.fragments().iter().next().unwrap();
        assert_eq!(
            merged.report().fragment_nodes_inserted,
            entry.stats().nodes_inserted
        );
        assert_eq!(
            merged.report().fragment_nodes_reused,
            entry.stats().nodes_reused
        );
        assert_eq!(
            merged.report().fragment_relations_inserted,
            entry.stats().relations_inserted
        );
        assert_eq!(
            merged.report().fragment_relations_reused,
            entry.stats().relations_reused
        );
        assert_eq!(
            merged.report().base_nodes_copied,
            composed.report().base_nodes_copied
        );
        assert_eq!(
            merged.report().external_references_resolved,
            composed.report().external_from_base + composed.report().external_from_fragments
        );
        assert_eq!(composed.report().external_from_fragments, 0);

        assert_eq!(merged.node_map().len(), entry.node_map().len());
        for b in merged.node_map().iter() {
            assert_eq!(
                entry.node_map().resolve(b.fragment_node).unwrap(),
                // NodeIds differ across graphs with same GraphId value but
                // different composition runs — compare via semantic lookup.
                // Both maps resolve the same local handle; graph node ids may
                // match because destination GraphId is identical and order is
                // deterministic.
                b.graph_node
            );
        }

        assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
        assert_eq!(fragment_snapshot(&frag), frag_before);
    }
}

#[test]
fn immutability_on_success_and_capacity_error() {
    let mut b = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(1)).unwrap();
    b.add_node(cpu(1, 1)).unwrap();
    let base = b.finalize().unwrap();
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(5), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_node(cpu(2, 2)).unwrap();
    let frag = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&frag);

    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        &frag,
    )];
    let _ok: FragmentCompositionOutput<8, 8, 1, 2> = compose_fragments(
        &base,
        &inputs,
        GraphId::new(20),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&frag), frag_before);

    // Capacity error path.
    let f0 =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();
    let f1 =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();
    let f0s = fragment_snapshot(&f0);
    let f1s = fragment_snapshot(&f1);
    let bad = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f0),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &f1),
    ];
    let _ = compose_fragments::<8, 8, 0, 0, 8, 8, 1>(
        &base,
        &bad,
        GraphId::new(21),
        CompositionConflictPolicy::Reject,
    );
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&f0), f0s);
    assert_eq!(fragment_snapshot(&f1), f1s);
}
