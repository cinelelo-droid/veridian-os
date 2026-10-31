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
        tree.resolve_interrupt_source(&device.id()),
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

#[test]
fn overlapping_iommu_scopes_are_rejected_before_publication() {
    let mut tree: DeviceTree<4> = DeviceTree::new();
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(1),
        DeviceScope::pci_segment(0),
    ))
    .expect("segment IOMMU");
    for scope in [
        DeviceScope::pci_bus(0, 3),
        DeviceScope::exact(DeviceId::pci(bdf(3, 4))),
    ] {
        assert_eq!(
            tree.register_iommu(IommuUnit::new(IommuUnitId::new(2), scope)),
            Err(PlatformError::IommuScopeCollision)
        );
        assert_eq!(tree.iommu_count(), 1);
    }
}

#[test]
fn exact_and_namespace_scope_collisions_are_deterministic() {
    let mut tree: DeviceTree<4> = DeviceTree::new();
    tree.register_iommu(IommuUnit::new(
        IommuUnitId::new(1),
        DeviceScope::exact(DeviceId::platform(4, 9)),
    ))
    .expect("exact platform IOMMU");
    assert_eq!(
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(2),
            DeviceScope::platform_namespace(4),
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
