//! PM-3 static device-tree and IOMMU-scope contract tests.

use crate::platform::attributes::DeviceCapabilities;
use crate::platform::{
    DeviceId, DeviceScope, DeviceTree, DeviceType, InterruptSource, IommuUnit, IommuUnitId, PciBdf,
    PlatformDevice, PlatformError,
};

fn bdf(bus: u8, device: u8) -> PciBdf {
    PciBdf::new(0, bus, device, 0).expect("valid BDF")
}

fn pci_device(bus: u8, device: u8, line: u16) -> PlatformDevice {
    PlatformDevice::new(
        DeviceId::pci(bdf(bus, device)),
        DeviceType::Network,
        DeviceCapabilities::from_bits(0),
        InterruptSource::LegacyIsaLine { line },
    )
}

fn platform_device(namespace: u32, identifier: u64, line: u16) -> PlatformDevice {
    PlatformDevice::new(
        DeviceId::platform(namespace, identifier),
        DeviceType::Generic(7),
        DeviceCapabilities::from_bits(0),
        InterruptSource::LegacyIsaLine { line },
    )
}

#[test]
fn device_identity_and_pm2_interrupt_link_are_preserved() {
    let device = pci_device(2, 3, 19);
    let mut tree: DeviceTree<4> = DeviceTree::new();
    tree.register_device(device).expect("device registration");

    assert_eq!(tree.device(&device.id()), Some(device));
    assert_eq!(
        tree.resolve_interrupt_source(&device.id())
            .map(|declared| declared.source()),
        Some(device.interrupt_source())
    );
    assert_eq!(tree.device_count(), 1);
}

#[test]
fn duplicate_device_identity_is_rejected_transactionally() {
    let device = pci_device(1, 1, 5);
    let mut tree: DeviceTree<2> = DeviceTree::new();
    tree.register_device(device).expect("first registration");
    assert_eq!(
        tree.register_device(device),
        Err(PlatformError::DuplicateDevice)
    );
    assert_eq!(tree.device_count(), 1);
}

#[test]
fn device_capacity_is_compile_time_bounded() {
    let mut tree: DeviceTree<1> = DeviceTree::new();
    tree.register_device(pci_device(1, 1, 1))
        .expect("first device");
    assert_eq!(
        tree.register_device(pci_device(1, 2, 2)),
        Err(PlatformError::DeviceCapacityExceeded)
    );
    assert_eq!(tree.device_count(), 1);
}

#[test]
fn disjoint_iommu_scopes_resolve_exactly_one_unit() {
    let first = pci_device(1, 2, 1);
    let second = pci_device(2, 3, 2);
    let platform = platform_device(9, 1, 3);
    let mut tree: DeviceTree<8> = DeviceTree::new();
    for device in [first, second, platform] {
        tree.register_device(device).expect("device registration");
    }
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(10),
        DeviceScope::pci_bus(0, 1),
    ))
    .expect("first IOMMU");
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(11),
        DeviceScope::pci_bus(0, 2),
    ))
    .expect("second IOMMU");
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(12),
        DeviceScope::platform_namespace(9),
    ))
    .expect("platform IOMMU");

    assert_eq!(
        tree.resolve_device_iommu(&first.id()),
        Some(IommuUnitId::new(10))
    );
    assert_eq!(tree.resolve_iommu(&second.id()), Some(IommuUnitId::new(11)));
    assert_eq!(
        tree.resolve_device_iommu(&platform.id()),
        Some(IommuUnitId::new(12))
    );
}

#[test]
fn unknown_devices_have_no_iommu_resolution() {
    let registered = pci_device(1, 1, 1);
    let unknown = DeviceId::pci(bdf(1, 2));
    let mut tree: DeviceTree<2> = DeviceTree::new();
    tree.register_device(registered).expect("registered device");
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(1),
        DeviceScope::pci_segment(0),
    ))
    .expect("segment IOMMU");
    assert_eq!(tree.resolve_iommu(&unknown), None);
}

/// 25.13c / F-7: cross-specificity overlap is precedence, not collision —
/// a segment-wide unit may coexist with bus/exact units inside it, and the
/// more specific scope owns the shared devices. Only same-specificity
/// overlap remains a fail-closed collision.
#[test]
fn cross_specificity_overlap_is_precedence_not_collision() {
    let mut tree: DeviceTree<8> = DeviceTree::new();
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(1),
        DeviceScope::pci_segment(0),
    ))
    .expect("segment IOMMU");
    // Deeper scopes inside the segment are legal (each joins as its own
    // unit) — the DMAR canonical shape.
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(2),
        DeviceScope::pci_bus(0, 3),
    ))
    .expect("bus scope inside the segment joins");
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(3),
        DeviceScope::exact(DeviceId::pci(bdf(3, 4))),
    ))
    .expect("exact scope inside the bus joins");
    assert_eq!(tree.iommu_count(), 3);

    // Resolution: the most specific covering scope owns each device.
    let on_bus = pci_device(3, 4, 1);
    let on_bus_id = on_bus.id();
    tree.register_device(on_bus).expect("bus device");
    assert_eq!(
        tree.resolve_device_iommu(&on_bus_id),
        Some(IommuUnitId::new(3)),
        "Exact outranks PciBus and PciSegment"
    );
    let off_bus_dev = pci_device(5, 1, 2);
    let off_bus_id = off_bus_dev.id();
    tree.register_device(off_bus_dev).expect("segment device");
    assert_eq!(
        tree.resolve_device_iommu(&off_bus_id),
        Some(IommuUnitId::new(1)),
        "unclaimed devices fall to the segment unit"
    );
}

/// Same-specificity overlap between two units is still genuine ambiguity:
/// identical coverage under two authorities rejects before publication.
#[test]
fn same_specificity_iommu_scopes_are_rejected_before_publication() {
    let mut tree: DeviceTree<8> = DeviceTree::new();
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(1),
        DeviceScope::pci_segment(0),
    ))
    .expect("segment IOMMU");
    assert_eq!(
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(2),
            DeviceScope::pci_segment(0),
        )),
        Err(PlatformError::IommuScopeCollision),
        "a second segment-wide claim on segment 0 collides"
    );
    assert_eq!(tree.iommu_count(), 1);
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(3),
        DeviceScope::pci_bus(0, 3),
    ))
    .expect("bus IOMMU");
    assert_eq!(
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(4),
            DeviceScope::pci_bus(0, 3),
        )),
        Err(PlatformError::IommuScopeCollision),
        "a second claim on bus 3 collides"
    );
}

/// 25.13c / F-7: an exact platform scope inside a namespace scope is
/// precedence (the namespace unit covers the namespace except the named
/// device, which the exact unit owns). Namespace-vs-namespace remains a
/// deterministic same-rank collision.
#[test]
fn namespace_scope_collisions_are_deterministic() {
    let mut tree: DeviceTree<8> = DeviceTree::new();
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(1),
        DeviceScope::exact(DeviceId::platform(4, 9)),
    ))
    .expect("exact platform IOMMU");
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(2),
        DeviceScope::platform_namespace(4),
    ))
    .expect("namespace scope containing the exact claim joins");
    // Same-rank overlap is still a deterministic collision, both orders.
    assert_eq!(
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(3),
            DeviceScope::platform_namespace(4),
        )),
        Err(PlatformError::IommuScopeCollision)
    );
    assert_eq!(
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(4),
            DeviceScope::exact(DeviceId::platform(4, 9)),
        )),
        Err(PlatformError::IommuScopeCollision)
    );
}

#[test]
fn duplicate_iommu_id_and_iommu_capacity_are_typed() {
    let mut tree: DeviceTree<1> = DeviceTree::new();
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(1),
        DeviceScope::pci_bus(0, 1),
    ))
    .expect("first IOMMU");
    assert_eq!(
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(1),
            DeviceScope::pci_bus(0, 2),
        )),
        Err(PlatformError::DuplicateIommuUnit)
    );
    assert_eq!(
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(2),
            DeviceScope::pci_bus(0, 2),
        )),
        Err(PlatformError::IommuCapacityExceeded)
    );
    assert_eq!(tree.iommu_count(), 1);
}
