//! Negative / sensitivity regressions: every semantic field change must
//! alter the canonical snapshot. Packing collisions must not collapse.

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
    MemoryRegionNode, NumaNode, PlatformNode, TimerSourceNode,
};
use crate::platform::provenance::{FirmwareSource, Provenance};
use crate::platform::{GraphId, PlatformGraphBuilder};

fn snapshot_of_single_node(node: PlatformNode, graph_id: u32) -> CanonicalSnapshot<4, 4> {
    let mut b = PlatformGraphBuilder::<4, 4>::try_new(GraphId::new(graph_id)).unwrap();
    b.add_node(node).expect("single valid node");
    let g = b.finalize().expect("finalize single");
    CanonicalSnapshot::<4, 4>::from_graph(&g).expect("snapshot single")
}

fn base_cpu() -> CpuNode {
    CpuNode {
        logical_index: 0,
        hardware_id: 0x10,
        enabled: EnabledState::Enabled,
        is_boot_cpu: true,
        architecture: ArchitectureClass::X86_64,
        package_id: Some(0),
        core_id: Some(0),
        thread_id: Some(0),
        provenance: Provenance::synthetic(0, 0),
    }
}

#[test]
fn canonical_snapshot_distinguishes_every_cpu_semantic_field() {
    let base = snapshot_of_single_node(PlatformNode::Cpu(base_cpu()), 1);

    let mut c = base_cpu();
    c.logical_index = 1;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));

    let mut c = base_cpu();
    c.hardware_id = 0x11;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));

    let mut c = base_cpu();
    c.enabled = EnabledState::Disabled;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));

    let mut c = base_cpu();
    c.is_boot_cpu = false;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));

    let mut c = base_cpu();
    c.architecture = ArchitectureClass::Aarch64;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));

    let mut c = base_cpu();
    c.package_id = Some(1);
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));

    let mut c = base_cpu();
    c.core_id = Some(1);
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));

    let mut c = base_cpu();
    c.thread_id = Some(1);
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));

    // Provenance alone must NOT change the snapshot.
    let mut c = base_cpu();
    c.provenance = Provenance::acpi_like(9, 9);
    assert_eq!(base, snapshot_of_single_node(PlatformNode::Cpu(c), 1));
}

fn base_mem() -> MemoryRegionNode {
    MemoryRegionNode::new(
        0x1000,
        0x2000,
        MemoryKind::Usable,
        MemoryAttributes::empty(),
        Provenance::synthetic(0, 0),
    )
}

#[test]
fn canonical_snapshot_distinguishes_every_memory_semantic_field() {
    let base = snapshot_of_single_node(PlatformNode::MemoryRegion(base_mem()), 2);

    let mut m = base_mem();
    m.base = 0x2000;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::MemoryRegion(m), 2)
    );

    let mut m = base_mem();
    m.length = 0x3000;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::MemoryRegion(m), 2)
    );

    let mut m = base_mem();
    m.kind = MemoryKind::Reserved;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::MemoryRegion(m), 2)
    );

    let mut m = base_mem();
    m.attributes = MemoryAttributes::from_bits(MemoryAttributes::READABLE);
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::MemoryRegion(m), 2)
    );
}

#[test]
fn canonical_snapshot_distinguishes_every_numa_semantic_field() {
    let base_n = NumaNode {
        domain_id: 0,
        enabled: EnabledState::Enabled,
        provenance: Provenance::synthetic(0, 0),
    };
    let base = snapshot_of_single_node(PlatformNode::Numa(base_n), 3);

    let mut n = base_n;
    n.domain_id = 1;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Numa(n), 3));

    let mut n = base_n;
    n.enabled = EnabledState::Disabled;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Numa(n), 3));
}

fn base_int() -> InterruptDomainNode {
    InterruptDomainNode {
        domain_id: 0,
        class: InterruptDomainClass::Global,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: true,
        msi_capable: true,
        provenance: Provenance::synthetic(0, 0),
    }
}

#[test]
fn canonical_snapshot_distinguishes_every_interrupt_domain_field() {
    let base = snapshot_of_single_node(PlatformNode::InterruptDomain(base_int()), 4);

    let mut i = base_int();
    i.domain_id = 1;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::InterruptDomain(i), 4)
    );

    let mut i = base_int();
    i.class = InterruptDomainClass::Local;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::InterruptDomain(i), 4)
    );

    let mut i = base_int();
    i.supports_edge = false;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::InterruptDomain(i), 4)
    );

    let mut i = base_int();
    i.supports_level = false;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::InterruptDomain(i), 4)
    );

    let mut i = base_int();
    i.supports_active_high = false;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::InterruptDomain(i), 4)
    );

    let mut i = base_int();
    i.supports_active_low = false;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::InterruptDomain(i), 4)
    );

    let mut i = base_int();
    i.msi_capable = false;
    assert_ne!(
        base,
        snapshot_of_single_node(PlatformNode::InterruptDomain(i), 4)
    );
}

fn base_timer() -> TimerSourceNode {
    TimerSourceNode {
        timer_id: 0,
        scope: 0,
        frequency_hz: Some(1_000_000),
        monotonic: true,
        periodic: true,
        per_cpu: false,
        provenance: Provenance::synthetic(0, 0),
    }
}

#[test]
fn canonical_snapshot_distinguishes_every_timer_field() {
    let base = snapshot_of_single_node(PlatformNode::Timer(base_timer()), 5);

    let mut t = base_timer();
    t.timer_id = 1;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Timer(t), 5));

    let mut t = base_timer();
    t.scope = 1;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Timer(t), 5));

    let mut t = base_timer();
    t.frequency_hz = Some(2_000_000);
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Timer(t), 5));

    let mut t = base_timer();
    t.monotonic = false;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Timer(t), 5));

    let mut t = base_timer();
    t.periodic = false;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Timer(t), 5));

    let mut t = base_timer();
    t.per_cpu = true;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Timer(t), 5));
}

fn base_bus() -> BusNode {
    BusNode {
        bus_id: 0,
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance::synthetic(0, 0),
    }
}

#[test]
fn canonical_snapshot_distinguishes_every_bus_field() {
    let base = snapshot_of_single_node(PlatformNode::Bus(base_bus()), 6);

    let mut b = base_bus();
    b.bus_id = 1;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Bus(b), 6));

    let mut b = base_bus();
    b.class = BusClass::Platform;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Bus(b), 6));

    let mut b = base_bus();
    b.addressing_domain = 1;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Bus(b), 6));

    let mut b = base_bus();
    b.hotplug_capable = true;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Bus(b), 6));

    let mut b = base_bus();
    b.dma_capable = false;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Bus(b), 6));
}

fn base_device() -> DeviceNode {
    DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(0x8086),
        device_id: Some(0x1000),
        revision: Some(1),
        locator: DeviceLocator::Pci {
            segment: 0,
            bus: 0,
            device: 1,
            function: 0,
        },
        capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
        provenance: Provenance::synthetic(0, 0),
    }
}

#[test]
fn canonical_snapshot_distinguishes_every_device_field_and_locator() {
    let base = snapshot_of_single_node(PlatformNode::Device(base_device()), 7);

    let mut d = base_device();
    d.class = DeviceClass::Storage;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    let mut d = base_device();
    d.vendor_id = Some(0x10DE);
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    let mut d = base_device();
    d.device_id = Some(0x2000);
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    let mut d = base_device();
    d.revision = Some(2);
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    let mut d = base_device();
    d.capabilities = DeviceCapabilities::from_bits(DeviceCapabilities::MSI);
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    // Locator variants
    let mut d = base_device();
    d.locator = DeviceLocator::Mmio {
        base: 0xF000_0000,
        length: 0x1000,
    };
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    let mut d = base_device();
    d.locator = DeviceLocator::Platform {
        namespace: 1,
        identifier: 0,
    };
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    let mut d = base_device();
    d.locator = DeviceLocator::Virtual {
        transport: 1,
        identifier: 0,
    };
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    let mut d = base_device();
    d.locator = DeviceLocator::Unknown;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Device(d), 7));

    // Fields inside Platform locator
    let a = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            locator: DeviceLocator::Platform {
                namespace: 1,
                identifier: 0,
            },
            ..base_device()
        }),
        71,
    );
    let b = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            locator: DeviceLocator::Platform {
                namespace: 2,
                identifier: 0,
            },
            ..base_device()
        }),
        71,
    );
    assert_ne!(a, b);

    // Fields inside Virtual locator
    let a = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            locator: DeviceLocator::Virtual {
                transport: 1,
                identifier: 0,
            },
            ..base_device()
        }),
        72,
    );
    let b = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            locator: DeviceLocator::Virtual {
                transport: 1,
                identifier: 1,
            },
            ..base_device()
        }),
        72,
    );
    assert_ne!(a, b);

    // Fields inside Mmio locator
    let a = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            locator: DeviceLocator::Mmio {
                base: 0x1000,
                length: 0x1000,
            },
            ..base_device()
        }),
        73,
    );
    let b = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            locator: DeviceLocator::Mmio {
                base: 0x1000,
                length: 0x2000,
            },
            ..base_device()
        }),
        73,
    );
    assert_ne!(a, b);

    // Fields inside Pci locator
    let a = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            locator: DeviceLocator::Pci {
                segment: 0,
                bus: 0,
                device: 1,
                function: 0,
            },
            ..base_device()
        }),
        74,
    );
    let b = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            locator: DeviceLocator::Pci {
                segment: 0,
                bus: 0,
                device: 2,
                function: 0,
            },
            ..base_device()
        }),
        74,
    );
    assert_ne!(a, b);
}

#[test]
fn platform_locator_no_packing_collision() {
    // Former packing: ((namespace as u64) << 32) | identifier
    // collides (1,0) with (0, 1<<32).
    let a = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            class: DeviceClass::Platform,
            vendor_id: None,
            device_id: None,
            revision: None,
            locator: DeviceLocator::Platform {
                namespace: 1,
                identifier: 0,
            },
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance::synthetic(0, 0),
        }),
        80,
    );
    let b = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            class: DeviceClass::Platform,
            vendor_id: None,
            device_id: None,
            revision: None,
            locator: DeviceLocator::Platform {
                namespace: 0,
                identifier: 1u64 << 32,
            },
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance::synthetic(0, 0),
        }),
        80,
    );
    assert_ne!(a, b, "Platform locator packing collision must not occur");
}

#[test]
fn virtual_locator_no_packing_collision() {
    // Former packing: ((transport as u64) << 48) | identifier
    let a = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            class: DeviceClass::Virtual,
            vendor_id: None,
            device_id: None,
            revision: None,
            locator: DeviceLocator::Virtual {
                transport: 1,
                identifier: 0,
            },
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance::synthetic(0, 0),
        }),
        81,
    );
    let b = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            class: DeviceClass::Virtual,
            vendor_id: None,
            device_id: None,
            revision: None,
            locator: DeviceLocator::Virtual {
                transport: 0,
                identifier: 1u64 << 48,
            },
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance::synthetic(0, 0),
        }),
        81,
    );
    assert_ne!(a, b, "Virtual locator packing collision must not occur");
}

#[test]
fn mmio_same_locator_different_device_class_differs() {
    let loc = DeviceLocator::Mmio {
        base: 0xF000_0000,
        length: 0x1000,
    };
    let a = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: None,
            device_id: None,
            revision: None,
            locator: loc,
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance::synthetic(0, 0),
        }),
        82,
    );
    let b = snapshot_of_single_node(
        PlatformNode::Device(DeviceNode {
            class: DeviceClass::Storage,
            vendor_id: None,
            device_id: None,
            revision: None,
            locator: loc,
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance::synthetic(0, 0),
        }),
        82,
    );
    assert_ne!(a, b);
}

fn base_iommu() -> IommuUnitNode {
    IommuUnitNode {
        unit_id: 0,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: true,
        page_size_mask: 1 << 12,
        provenance: Provenance::synthetic(0, 0),
    }
}

#[test]
fn canonical_snapshot_distinguishes_every_iommu_field() {
    let base = snapshot_of_single_node(PlatformNode::Iommu(base_iommu()), 8);

    let mut i = base_iommu();
    i.unit_id = 1;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Iommu(i), 8));

    let mut i = base_iommu();
    i.input_address_width = 40;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Iommu(i), 8));

    let mut i = base_iommu();
    i.output_address_width = 40;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Iommu(i), 8));

    let mut i = base_iommu();
    i.coherency = false;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Iommu(i), 8));

    let mut i = base_iommu();
    i.interrupt_remapping = false;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Iommu(i), 8));

    let mut i = base_iommu();
    i.page_size_mask = 1 << 21;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Iommu(i), 8));
}

fn base_fw() -> FirmwareNode {
    FirmwareNode {
        source: FirmwareSource::Acpi,
        source_instance: 0,
        source_object: 1,
        object_tag: 2,
        provenance: Provenance::synthetic(0, 0),
    }
}

#[test]
fn canonical_snapshot_distinguishes_firmware_identity_not_provenance() {
    let base = snapshot_of_single_node(PlatformNode::Firmware(base_fw()), 9);

    let mut f = base_fw();
    f.source = FirmwareSource::DeviceTree;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Firmware(f), 9));

    let mut f = base_fw();
    f.source_instance = 1;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Firmware(f), 9));

    let mut f = base_fw();
    f.source_object = 99;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Firmware(f), 9));

    let mut f = base_fw();
    f.object_tag = 99;
    assert_ne!(base, snapshot_of_single_node(PlatformNode::Firmware(f), 9));

    // Provenance-only change: snapshots equal.
    let mut f = base_fw();
    f.provenance = Provenance::device_tree_like(3, 4);
    assert_eq!(base, snapshot_of_single_node(PlatformNode::Firmware(f), 9));
}
