#![allow(clippy::err_expect)]
//! PCI host bus-id encoding contracts (P2-R6).

use crate::platform::adapters::{
    AdapterError, PCI_HOST_BUS_ID_BASE, PciConfigLayout, pci_host_bus_id, pci_host_bus_range,
};

#[test]
fn ecam_encoding() {
    let id = pci_host_bus_id(PciConfigLayout::Ecam, 0, 255).unwrap();
    assert_eq!(id & PCI_HOST_BUS_ID_BASE, PCI_HOST_BUS_ID_BASE);
    let (layout, start, end) = pci_host_bus_range(id).unwrap();
    assert_eq!(layout, PciConfigLayout::Ecam);
    assert_eq!(start, 0);
    assert_eq!(end, 255);
}

#[test]
fn cam_encoding() {
    let id = pci_host_bus_id(PciConfigLayout::Cam, 0, 0).unwrap();
    let (layout, start, end) = pci_host_bus_range(id).unwrap();
    assert_eq!(layout, PciConfigLayout::Cam);
    assert_eq!(start, 0);
    assert_eq!(end, 0);
}

#[test]
fn start_end_round_trip() {
    for start in [0u8, 1, 16, 128] {
        for end in [start, 200, 255] {
            if start > end {
                continue;
            }
            let id = pci_host_bus_id(PciConfigLayout::Ecam, start, end).unwrap();
            let (_, s, e) = pci_host_bus_range(id).unwrap();
            assert_eq!((s, e), (start, end));
        }
    }
}

#[test]
fn layout_round_trip() {
    for layout in [PciConfigLayout::Ecam, PciConfigLayout::Cam] {
        let id = pci_host_bus_id(layout, 0, 7).unwrap();
        let (l, _, _) = pci_host_bus_range(id).unwrap();
        assert_eq!(l, layout);
    }
}

#[test]
fn invalid_range() {
    let err = pci_host_bus_id(PciConfigLayout::Ecam, 5, 4).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidPciBusRange {
            start: 5,
            end: 4,
            ..
        }
    ));
}

#[test]
fn namespace_isolation() {
    let id = pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap();
    assert_ne!(id & !PCI_HOST_BUS_ID_BASE, id); // marker is set
    assert!(pci_host_bus_range(0).is_err());
    assert!(pci_host_bus_range(1).is_err());
}

#[test]
fn same_range_layout_same_id() {
    let a = pci_host_bus_id(PciConfigLayout::Ecam, 0, 255).unwrap();
    let b = pci_host_bus_id(PciConfigLayout::Ecam, 0, 255).unwrap();
    assert_eq!(a, b);
}

#[test]
fn different_end_different_id() {
    let a = pci_host_bus_id(PciConfigLayout::Ecam, 0, 127).unwrap();
    let b = pci_host_bus_id(PciConfigLayout::Ecam, 0, 255).unwrap();
    assert_ne!(a, b);
}

#[test]
fn different_layout_different_id() {
    let a = pci_host_bus_id(PciConfigLayout::Ecam, 0, 255).unwrap();
    let b = pci_host_bus_id(PciConfigLayout::Cam, 0, 255).unwrap();
    assert_ne!(a, b);
}

#[test]
fn addressing_domain_remains_outside_bus_id() {
    // segment/domain is not packed into bus_id; only layout+range.
    let id0 = pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap();
    // bus_id identical regardless of segment — segment is BusNode.addressing_domain.
    let id1 = pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap();
    assert_eq!(id0, id1);
    assert_eq!(id0 & 0x0FFF_0000, 0); // no stray high bits besides marker/layout nibble
}
