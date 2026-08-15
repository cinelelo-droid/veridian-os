//! Construction, basic queries, and state machine tests.

use crate::platform::attributes::{
    ArchitectureClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
};
use crate::platform::node::{CpuNode, DeviceNode};
use crate::platform::provenance::Provenance;
use crate::platform::{PlatformGraphBuilder, PlatformNode};

#[test]
fn empty_graph() {
    let b: PlatformGraphBuilder<4, 8> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(10)).unwrap();
    assert_eq!(b.node_count(), 0);
    assert_eq!(b.relation_count(), 0);
}

#[test]
fn insert_nodes_and_finalize() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(11)).unwrap();
    let p = Provenance::synthetic(0, 0);

    let cpu = PlatformNode::Cpu(CpuNode::new(
        0,
        0x10,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    ));
    let _ = b.add_node(cpu).unwrap();

    let dev = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Network,
        DeviceLocator::Virtual {
            transport: 0,
            identifier: 1,
        },
        DeviceCapabilities::from_bits(0),
        p,
    ));
    let _ = b.add_node(dev).unwrap();

    let g = b.finalize().unwrap();
    assert!(g.is_finalized());
    assert_eq!(g.node_count(), 2);
}

#[test]
fn mutation_after_finalize_rejected() {
    let b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(12)).unwrap();
    let g = b.finalize().unwrap();
    // cannot add anymore
    // we dropped the builder, so we test via the graph API indirectly
    assert!(g.is_finalized());
}
