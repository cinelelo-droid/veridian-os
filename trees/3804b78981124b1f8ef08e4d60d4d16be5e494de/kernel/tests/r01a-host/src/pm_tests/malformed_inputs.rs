//! Tests for clearly invalid inputs.

use crate::platform::attributes::{MemoryAttributes, MemoryKind};
use crate::platform::error::PlatformError;
use crate::platform::node::MemoryRegionNode;
use crate::platform::provenance::Provenance;
use crate::platform::PlatformGraphBuilder;
use crate::platform::PlatformNode;

#[test]
fn zero_length_memory_is_invalid() {
    let mut b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(40)).unwrap();
    let p = Provenance::synthetic(0, 0);
    let m = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1000,
        0,
        MemoryKind::Reserved,
        MemoryAttributes::empty(),
        p,
    ));
    assert_eq!(b.add_node(m), Err(PlatformError::EmptyInterval));
}
