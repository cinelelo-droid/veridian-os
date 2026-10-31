//! Capacity exhaustion and transactional failure tests.

use crate::platform::attributes::{ArchitectureClass, EnabledState};
use crate::platform::error::PlatformError;
use crate::platform::node::CpuNode;
use crate::platform::provenance::Provenance;
use crate::platform::PlatformGraphBuilder;
use crate::platform::PlatformNode;

#[test]
fn node_capacity_exceeded_is_reported_and_state_unchanged() {
    let mut b: PlatformGraphBuilder<2, 4> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(30)).unwrap();
    let p = Provenance::synthetic(0, 0);

    let cpu0 = PlatformNode::Cpu(CpuNode::new(
        0,
        1,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    ));
    let cpu1 = PlatformNode::Cpu(CpuNode::new(
        1,
        2,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ));
    let cpu2 = PlatformNode::Cpu(CpuNode::new(
        2,
        3,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ));

    assert!(b.add_node(cpu0).is_ok());
    assert!(b.add_node(cpu1).is_ok());
    let before = b.node_count();

    let res = b.add_node(cpu2);
    assert_eq!(res, Err(PlatformError::NodeCapacityExceeded));
    assert_eq!(b.node_count(), before, "state must be unchanged on failure");
}

#[test]
fn relation_capacity_is_enforced() {
    // More relations than capacity
    let mut b: PlatformGraphBuilder<4, 1> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(30)).unwrap();
    let p = Provenance::synthetic(0, 0);
    let cpu = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            true,
            ArchitectureClass::Synthetic,
            p,
        )))
        .unwrap();
    // Need another node to make valid relation, but we will hit relation capacity first
    let cpu2 = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            1,
            2,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            p,
        )))
        .unwrap();

    use crate::platform::relation::{Relation, RelationKind};
    let r1 = Relation::new(RelationKind::AliasOf, cpu, cpu2);
    assert!(b.add_relation(r1).is_ok());
    let r2 = Relation::new(RelationKind::AliasOf, cpu2, cpu);
    assert_eq!(
        b.add_relation(r2),
        Err(PlatformError::RelationCapacityExceeded)
    );
}
