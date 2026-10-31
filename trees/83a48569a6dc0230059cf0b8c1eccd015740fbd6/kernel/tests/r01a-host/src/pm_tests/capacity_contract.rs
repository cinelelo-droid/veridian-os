//! Representable NodeId capacity contract.
//!
//! `NodeId` encodes the storage slot as `u16`, so `MAX_NODES` must not exceed
//! 65_536. This suite verifies the pure numeric authority without materializing
//! a multi-tens-of-thousands-node graph on the host stack (which would risk
//! stack overflow and is not required to prove the contract).

use crate::platform::{
    node_capacity_is_representable, GraphId, PlatformError, PlatformGraph, PlatformGraphBuilder,
    MAX_REPRESENTABLE_NODE_SLOTS,
};

#[test]
fn representable_bounds_are_exact() {
    assert_eq!(MAX_REPRESENTABLE_NODE_SLOTS, 65_536);
    assert!(node_capacity_is_representable(0));
    assert!(node_capacity_is_representable(1));
    assert!(node_capacity_is_representable(512));
    assert!(node_capacity_is_representable(65_535));
    assert!(node_capacity_is_representable(65_536));
    assert!(!node_capacity_is_representable(65_537));
    assert!(!node_capacity_is_representable(usize::MAX));
}

#[test]
fn try_new_succeeds_for_small_representable_capacities() {
    let g0 = PlatformGraph::<0, 0>::try_new(GraphId::new(1)).unwrap();
    assert_eq!(g0.node_count(), 0);
    assert_eq!(g0.relation_count(), 0);

    let g1 = PlatformGraph::<1, 0>::try_new(GraphId::new(2)).unwrap();
    assert_eq!(g1.node_count(), 0);

    let b0 = PlatformGraphBuilder::<0, 0>::try_new(GraphId::new(3)).unwrap();
    assert_eq!(b0.node_count(), 0);
    assert_eq!(b0.relation_count(), 0);

    let b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(4)).unwrap();
    assert_eq!(b.node_count(), 0);
    assert_eq!(b.relation_count(), 0);
}

#[test]
fn zero_capacity_builder_finalizes_and_queries() {
    let b = PlatformGraphBuilder::<0, 0>::try_new(GraphId::new(42)).unwrap();
    let g = b.finalize().unwrap();
    assert!(g.is_finalized());
    assert_eq!(g.node_count(), 0);
    assert_eq!(g.relation_count(), 0);

    let view = g.query_view().unwrap();
    assert_eq!(view.node_count(), 0);
    assert_eq!(view.relation_count(), 0);
    assert_eq!(view.iter_nodes().count(), 0);
    assert_eq!(view.iter_relations().count(), 0);

    let snap = crate::platform::CanonicalSnapshot::from_graph(&g).unwrap();
    assert_eq!(snap.node_count(), 0);
    assert_eq!(snap.relation_count(), 0);
}

#[test]
fn zero_capacity_rejects_add_node() {
    use crate::platform::attributes::{ArchitectureClass, EnabledState};
    use crate::platform::node::CpuNode;
    use crate::platform::provenance::Provenance;
    use crate::platform::PlatformNode;

    let mut b = PlatformGraphBuilder::<0, 0>::try_new(GraphId::new(43)).unwrap();
    let err = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            Provenance::synthetic(0, 0),
        )))
        .unwrap_err();
    assert_eq!(err, PlatformError::NodeCapacityExceeded);
    assert_eq!(b.node_count(), 0);
}

/// Directly exercises `PlatformGraph::try_new` and `PlatformGraphBuilder::try_new`
/// for a capacity that cannot be represented by `NodeId` (slot is `u16`).
///
/// The monomorphized `Result<PlatformGraph<65_537, _>, _>` return type is large
/// even though the constructor rejects before initializing storage: the caller
/// still reserves stack for the `Ok` payload. 32 MiB was insufficient on this
/// host (Windows MSVC debug); 256 MiB is reserved for the dedicated test thread
/// only. No nodes are inserted.
#[test]
fn oversized_capacity_constructors_return_unsupported_node_capacity() {
    // 256 MiB: oversized Result layout for MAX_NODES=65_537 exceeds 32 MiB stack
    // in debug builds on Windows MSVC (STATUS_STACK_OVERFLOW observed at 32 MiB).
    const TEST_STACK: usize = 256 * 1024 * 1024;

    let handle = std::thread::Builder::new()
        .name("oversized-capacity-contract".into())
        .stack_size(TEST_STACK)
        .spawn(|| {
            match PlatformGraph::<65_537, 0>::try_new(GraphId::new(700)) {
                Err(PlatformError::UnsupportedNodeCapacity) => {}
                Err(other) => panic!("unexpected error: {other:?}"),
                Ok(_) => panic!("oversized graph capacity was accepted"),
            }

            match PlatformGraphBuilder::<65_537, 0>::try_new(GraphId::new(701)) {
                Err(PlatformError::UnsupportedNodeCapacity) => {}
                Err(other) => panic!("unexpected error: {other:?}"),
                Ok(_) => panic!("oversized builder capacity was accepted"),
            }
        })
        .expect("test thread creation must succeed");

    handle
        .join()
        .expect("oversized capacity test thread must not panic");
}
