//! Structural, local and final validation tests.

use crate::platform::attributes::{MemoryAttributes, MemoryKind};
use crate::platform::error::PlatformError;
use crate::platform::node::MemoryRegionNode;
use crate::platform::provenance::Provenance;
use crate::platform::PlatformGraphBuilder;
use crate::platform::PlatformNode;

#[test]
fn empty_memory_rejected() {
    let mut b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(20)).unwrap();
    let p = Provenance::synthetic(0, 0);
    let bad_mem = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1000,
        0,
        MemoryKind::Usable,
        MemoryAttributes::empty(),
        p,
    ));
    let res = b.add_node(bad_mem);
    assert_eq!(res, Err(PlatformError::EmptyInterval));
}

#[test]
fn overflow_memory_rejected() {
    let mut b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(20)).unwrap();
    let p = Provenance::synthetic(0, 0);
    let bad = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        u64::MAX - 100,
        200,
        MemoryKind::Usable,
        MemoryAttributes::empty(),
        p,
    ));
    assert_eq!(b.add_node(bad), Err(PlatformError::AddressOverflow));
}

#[test]
fn invalid_pci_bdf_rejected() {
    use crate::platform::attributes::{DeviceCapabilities, DeviceClass, DeviceLocator};
    let mut b: PlatformGraphBuilder<4, 4> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(20)).unwrap();
    let p = Provenance::synthetic(0, 0);
    let bad_dev = PlatformNode::Device(crate::platform::node::DeviceNode::new(
        DeviceClass::Storage,
        DeviceLocator::Pci {
            segment: 0,
            bus: 0,
            device: 32,
            function: 0,
        },
        DeviceCapabilities::from_bits(0),
        p,
    ));
    assert_eq!(b.add_node(bad_dev), Err(PlatformError::InvalidPciBdf));
}
