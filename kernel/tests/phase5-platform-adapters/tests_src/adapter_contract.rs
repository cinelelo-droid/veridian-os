//! PlatformDescriptionAdapter contract via the VPA0 demonstration fixture.

use crate::platform::adapters::demo::{BoundaryFixtureAdapter, VPA0_MAGIC, encode_vpa0};
use crate::platform::adapters::{
    AdapterError, AdapterInput, FragmentId, PlatformDescriptionAdapter,
};
use crate::platform::{FirmwareSource, NodeKind, PlatformGraphBuilder};

#[test]
fn valid_vpa0_emits_cpus() {
    let bytes = encode_vpa0(3);
    let adapter = BoundaryFixtureAdapter::new();
    let input = AdapterInput::new(FirmwareSource::Synthetic, 0, 0, &bytes);
    let output = adapter.adapt::<8, 0>(FragmentId::new(1), input).unwrap();
    let report = *output.report();
    assert_eq!(report.nodes_emitted, 3);
    assert_eq!(report.nodes_reused, 0);
    assert_eq!(report.relations_emitted, 0);
    let fragment = output.fragment();
    assert_eq!(fragment.node_count(), 3);
    assert_eq!(fragment.fragment_id(), FragmentId::new(1));
    assert!(
        fragment
            .iter_nodes()
            .all(|(_, n)| n.kind() == NodeKind::Cpu)
    );
    for (_, n) in fragment.iter_nodes() {
        assert_eq!(n.provenance().source, FirmwareSource::Synthetic);
        assert_eq!(n.provenance().source_instance, 0);
        assert_eq!(n.provenance().source_object, 0);
    }
}

fn adapt_err<const N: usize, const R: usize>(
    adapter: &BoundaryFixtureAdapter,
    fragment_id: FragmentId,
    input: AdapterInput<'_>,
) -> AdapterError {
    match adapter.adapt::<N, R>(fragment_id, input) {
        Ok(_) => panic!("expected adaptation error"),
        Err(e) => e,
    }
}

#[test]
fn invalid_magic() {
    let mut bytes = encode_vpa0(1);
    bytes[0] = b'X';
    let adapter = BoundaryFixtureAdapter::new();
    let input = AdapterInput::new(FirmwareSource::Synthetic, 0, 0, &bytes);
    let err = adapt_err::<8, 0>(&adapter, FragmentId::new(1), input);
    assert_eq!(err, AdapterError::InvalidHeader);
    // Error path exposes no fragment / builder / partial output.
}

#[test]
fn unsupported_version() {
    let mut bytes = encode_vpa0(1);
    bytes[4..6].copy_from_slice(&2u16.to_le_bytes());
    let adapter = BoundaryFixtureAdapter::new();
    let input = AdapterInput::new(FirmwareSource::Synthetic, 0, 0, &bytes);
    let err = adapt_err::<8, 0>(&adapter, FragmentId::new(1), input);
    assert_eq!(err, AdapterError::UnsupportedVersion { version: 2 });
}

#[test]
fn truncation() {
    let bytes = &VPA0_MAGIC[..]; // only magic, no version/count
    let adapter = BoundaryFixtureAdapter::new();
    let input = AdapterInput::new(FirmwareSource::Synthetic, 0, 0, bytes);
    let err = adapt_err::<8, 0>(&adapter, FragmentId::new(1), input);
    assert!(matches!(err, AdapterError::TruncatedInput { .. }));
}

#[test]
fn insufficient_capacity_is_atomic() {
    let bytes = encode_vpa0(3);
    let adapter = BoundaryFixtureAdapter::new();
    let input = AdapterInput::new(FirmwareSource::Synthetic, 0, 0, &bytes);
    let err = adapt_err::<2, 0>(&adapter, FragmentId::new(1), input);
    assert_eq!(err, AdapterError::FragmentNodeCapacityExceeded);
    // Type system: Err is AdapterError only — no fragment, no builder, no partial CPUs.
    // There is no finalize() available after this error.
}

#[test]
fn adapter_input_boundary_and_source_object_preserved() {
    let bytes = encode_vpa0(1);
    let input = AdapterInput::new(FirmwareSource::Synthetic, 7, 42, &bytes);
    assert_eq!(input.source(), FirmwareSource::Synthetic);
    assert_eq!(input.source_instance(), 7);
    assert_eq!(input.source_object(), 42);
    assert_eq!(input.len().unwrap(), 8);
    assert!(!input.is_empty());

    let adapter = BoundaryFixtureAdapter::new();
    let output = adapter.adapt::<4, 0>(FragmentId::new(10), input).unwrap();
    assert_eq!(output.report().nodes_emitted, 1);
    let f = output.fragment();
    assert_eq!(f.source_instance(), 7);
    assert_eq!(f.fragment_id(), FragmentId::new(10));
    let (_, node) = f.iter_nodes().next().unwrap();
    assert_eq!(node.provenance().source_object, 42);
}

#[test]
fn large_source_object_preserved_exactly() {
    let bytes = encode_vpa0(2);
    let source_object = 0x1_0000_0000u64;
    let input = AdapterInput::new(FirmwareSource::Synthetic, 3, source_object, &bytes);
    let adapter = BoundaryFixtureAdapter::new();
    let output = adapter.adapt::<4, 0>(FragmentId::new(5), input).unwrap();
    assert_eq!(output.report().nodes_emitted, 2);
    for (_, n) in output.fragment().iter_nodes() {
        assert_eq!(n.provenance().source, FirmwareSource::Synthetic);
        assert_eq!(n.provenance().source_instance, 3);
        assert_eq!(n.provenance().source_object, source_object);
    }
}

#[test]
fn wrong_input_source_errors_without_output() {
    let bytes = encode_vpa0(1);
    let adapter = BoundaryFixtureAdapter::new();
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes);
    let err = adapt_err::<4, 0>(&adapter, FragmentId::new(1), input);
    assert_eq!(err, AdapterError::ProvenanceMismatch);
}

#[test]
fn no_platform_graph_builder_mutation() {
    // P2-R0 adapters never touch PlatformGraphBuilder.
    let bytes = encode_vpa0(2);
    let adapter = BoundaryFixtureAdapter::new();
    let input = AdapterInput::new(FirmwareSource::Synthetic, 0, 0, &bytes);
    let output = adapter.adapt::<8, 0>(FragmentId::new(1), input).unwrap();
    let fragment = output.fragment();

    // A separate graph builder remains empty — adapters do not merge.
    let graph_builder: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(1)).unwrap();
    assert_eq!(graph_builder.node_count(), 0);
    assert_eq!(graph_builder.relation_count(), 0);
    assert_eq!(fragment.node_count(), 2);
}

#[test]
fn into_parts_yields_fragment_and_report() {
    let bytes = encode_vpa0(1);
    let adapter = BoundaryFixtureAdapter::new();
    let input = AdapterInput::new(FirmwareSource::Synthetic, 0, 99, &bytes);
    let output = adapter.adapt::<4, 0>(FragmentId::new(2), input).unwrap();
    let (fragment, report) = output.into_parts();
    assert_eq!(report.nodes_emitted, 1);
    assert_eq!(fragment.node_count(), 1);
    assert_eq!(fragment.fragment_id(), FragmentId::new(2));
}
