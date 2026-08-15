//! Positive synthetic fixture matrix for P1 evidence.
//!
//! All builders use the public API only (`try_new`, `add_node`, `add_relation`).
//! Callers finalize, query, and snapshot as needed.

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::error::Result;
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
    MemoryRegionNode, NumaNode, TimerSourceNode,
};
use crate::platform::provenance::{FirmwareSource, Provenance};
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::PlatformNode;

/// Depth of the deep Firmware hierarchy fixture (nodes).
///
/// Chain length is `DEEP_HIERARCHY_NODES - 1` hierarchical relations,
/// so depth is 69 (> 64).
pub const DEEP_HIERARCHY_NODES: usize = 70;

/// Fan-out of the wide Bus hierarchy fixture (device children).
pub const WIDE_HIERARCHY_CHILDREN: usize = 40;

// -----------------------------------------------------------------------------
// Manifest constants (documentation / test authority — not heap-allocated)
// -----------------------------------------------------------------------------

/// `build_minimal`: 1 CPU + 1 MemoryRegion, 0 relations.
pub const MINIMAL_NODES: usize = 2;
/// Relation count for the minimal fixture (always zero).
pub const MINIMAL_RELATIONS: usize = 0;

/// `build_without_numa`: 7 nodes, 4 relations.
pub const WITHOUT_NUMA_NODES: usize = 7;
/// Relation count for the without-NUMA fixture.
pub const WITHOUT_NUMA_RELATIONS: usize = 4;

/// `build_without_iommu`: 7 nodes, 5 relations.
pub const WITHOUT_IOMMU_NODES: usize = 7;
/// Relation count for the without-IOMMU fixture.
pub const WITHOUT_IOMMU_RELATIONS: usize = 5;

/// `build_virtual_platform`: 7 nodes, 4 relations.
pub const VIRTUAL_PLATFORM_NODES: usize = 7;
/// Relation count for the virtual-platform fixture.
pub const VIRTUAL_PLATFORM_RELATIONS: usize = 4;

/// `build_deep_hierarchy`: 70 Firmware + 69 Contains.
pub const DEEP_HIERARCHY_RELATIONS: usize = DEEP_HIERARCHY_NODES - 1;

/// `build_wide_hierarchy`: 1 Bus + 40 Devices + 40 Contains.
pub const WIDE_HIERARCHY_NODES: usize = 1 + WIDE_HIERARCHY_CHILDREN;
/// Relation count for the wide-hierarchy fixture (one Contains per child).
pub const WIDE_HIERARCHY_RELATIONS: usize = WIDE_HIERARCHY_CHILDREN;

/// `build_comprehensive` node/relation totals (see module docs).
///
/// Nodes: Cpu, Memory, Numa, InterruptDomain, Timer, Bus×2, Device×2, Iommu, Firmware×2 = 12
/// Relations: one of each RelationKind (9).
pub const COMPREHENSIVE_NODES: usize = 12;
/// Relation count for the comprehensive fixture (one of each `RelationKind`).
pub const COMPREHENSIVE_RELATIONS: usize = 9;

/// ACPI-like / Device-Tree-like fixture totals (unchanged).
pub const ACPI_LIKE_NODES: usize = 10;
/// Relation count for the ACPI-like and Device-Tree-like synthetic adapters.
pub const ACPI_LIKE_RELATIONS: usize = 5;

fn synth(object: u64) -> Provenance {
    Provenance::synthetic(0, object)
}

fn mem_attrs_rw() -> MemoryAttributes {
    MemoryAttributes::from_bits(MemoryAttributes::READABLE | MemoryAttributes::WRITABLE)
}

fn mem_attrs_rwc() -> MemoryAttributes {
    MemoryAttributes::from_bits(
        MemoryAttributes::READABLE | MemoryAttributes::WRITABLE | MemoryAttributes::CACHEABLE,
    )
}

// -----------------------------------------------------------------------------
// minimal
// -----------------------------------------------------------------------------

/// Minimal valid platform: 1 CPU + 1 usable memory region, no relations.
///
/// No NUMA, bus, IOMMU, interrupt domain, timer, or firmware node.
pub fn build_minimal<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>> {
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(100))?;
    let p = synth(1);

    b.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        0x1,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    )))?;

    b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_0010_0000,
        0x0000_0000_0010_0000,
        MemoryKind::Usable,
        mem_attrs_rwc(),
        p,
    )))?;

    Ok(b)
}

// -----------------------------------------------------------------------------
// without_numa
// -----------------------------------------------------------------------------

/// Platform without any NUMA nodes or NUMA relations (NUMA is optional in P1).
///
/// Content: CPU, Memory, InterruptDomain, Timer, Bus, Device, IOMMU.
pub fn build_without_numa<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>> {
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(101))?;
    let p = synth(2);

    b.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        0x10,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    )))?;

    b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_0020_0000,
        0x0000_0000_0010_0000,
        MemoryKind::Usable,
        mem_attrs_rwc(),
        p,
    )))?;

    let id_int = b.add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
        domain_id: 0,
        class: InterruptDomainClass::Global,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: true,
        msi_capable: true,
        provenance: p,
    }))?;

    let id_timer = b.add_node(PlatformNode::Timer(TimerSourceNode {
        timer_id: 0,
        scope: 0,
        frequency_hz: Some(1_000_000),
        monotonic: true,
        periodic: true,
        per_cpu: false,
        provenance: p,
    }))?;

    let id_bus = b.add_node(PlatformNode::Bus(BusNode {
        bus_id: 0,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p,
    }))?;

    let id_dev = b.add_node(PlatformNode::Device(DeviceNode::new(
        DeviceClass::Network,
        DeviceLocator::Platform {
            namespace: 1,
            identifier: 1,
        },
        DeviceCapabilities::from_bits(DeviceCapabilities::DMA | DeviceCapabilities::INTERRUPT),
        p,
    )))?;

    let id_iommu = b.add_node(PlatformNode::Iommu(IommuUnitNode {
        unit_id: 0,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: false,
        page_size_mask: 1 << 12,
        provenance: p,
    }))?;

    b.add_relation(Relation::new(RelationKind::AttachedToBus, id_dev, id_bus))?;
    b.add_relation(Relation::new(
        RelationKind::ManagedByIommu,
        id_dev,
        id_iommu,
    ))?;
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_dev,
        id_int,
    ))?;
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_timer,
        id_int,
    ))?;

    Ok(b)
}

// -----------------------------------------------------------------------------
// without_iommu
// -----------------------------------------------------------------------------

/// Platform without any IOMMU nodes or ManagedByIommu relations (IOMMU optional).
pub fn build_without_iommu<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>> {
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(102))?;
    let p = synth(3);

    let id_cpu = b.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        0x20,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    )))?;

    let id_mem = b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_0030_0000,
        0x0000_0000_0010_0000,
        MemoryKind::Usable,
        mem_attrs_rwc(),
        p,
    )))?;

    let id_numa = b.add_node(PlatformNode::Numa(NumaNode {
        domain_id: 0,
        enabled: EnabledState::Enabled,
        provenance: p,
    }))?;

    let id_int = b.add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
        domain_id: 0,
        class: InterruptDomainClass::Platform,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: false,
        msi_capable: false,
        provenance: p,
    }))?;

    let id_timer = b.add_node(PlatformNode::Timer(TimerSourceNode {
        timer_id: 0,
        scope: 0,
        frequency_hz: Some(10_000_000),
        monotonic: true,
        periodic: false,
        per_cpu: false,
        provenance: p,
    }))?;

    let id_bus = b.add_node(PlatformNode::Bus(BusNode {
        bus_id: 0,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p,
    }))?;

    let id_dev = b.add_node(PlatformNode::Device(DeviceNode::new(
        DeviceClass::Storage,
        DeviceLocator::Platform {
            namespace: 2,
            identifier: 1,
        },
        DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
        p,
    )))?;

    b.add_relation(Relation::new(RelationKind::BelongsToNuma, id_cpu, id_numa))?;
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, id_mem, id_numa))?;
    b.add_relation(Relation::new(RelationKind::AttachedToBus, id_dev, id_bus))?;
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_dev,
        id_int,
    ))?;
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_timer,
        id_int,
    ))?;

    Ok(b)
}

// -----------------------------------------------------------------------------
// virtual_platform
// -----------------------------------------------------------------------------

/// Generic virtual platform (hypervisor provenance; vendor-neutral classes).
///
/// No VirtIO/VMX/SVM/Hyper-V/KVM/Xen-specific names.
pub fn build_virtual_platform<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>>
{
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(103))?;
    let p = Provenance {
        source: FirmwareSource::Hypervisor,
        source_instance: 0,
        source_object: 1,
    };

    b.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        0x100,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    )))?;

    b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_0100_0000,
        0x0000_0000_0100_0000,
        MemoryKind::Usable,
        mem_attrs_rwc(),
        p,
    )))?;

    let id_bus = b.add_node(PlatformNode::Bus(BusNode {
        bus_id: 0,
        class: BusClass::Virtual,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p,
    }))?;

    let id_dev0 = b.add_node(PlatformNode::Device(DeviceNode::new(
        DeviceClass::Virtual,
        DeviceLocator::Virtual {
            transport: 1,
            identifier: 10,
        },
        DeviceCapabilities::from_bits(DeviceCapabilities::DMA | DeviceCapabilities::INTERRUPT),
        p,
    )))?;

    let id_dev1 = b.add_node(PlatformNode::Device(DeviceNode::new(
        DeviceClass::Virtual,
        DeviceLocator::Virtual {
            transport: 1,
            identifier: 11,
        },
        DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
        p,
    )))?;

    let id_int = b.add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
        domain_id: 0,
        class: InterruptDomainClass::Virtual,
        supports_edge: true,
        supports_level: false,
        supports_active_high: true,
        supports_active_low: false,
        msi_capable: false,
        provenance: p,
    }))?;

    b.add_node(PlatformNode::Timer(TimerSourceNode {
        timer_id: 0,
        scope: 0,
        frequency_hz: Some(1_000_000_000),
        monotonic: true,
        periodic: true,
        per_cpu: false,
        provenance: p,
    }))?;

    b.add_relation(Relation::new(RelationKind::AttachedToBus, id_dev0, id_bus))?;
    b.add_relation(Relation::new(RelationKind::AttachedToBus, id_dev1, id_bus))?;
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_dev0,
        id_int,
    ))?;
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_dev1,
        id_int,
    ))?;

    Ok(b)
}

// -----------------------------------------------------------------------------
// deep_hierarchy
// -----------------------------------------------------------------------------

/// Deep Firmware containment chain: 70 distinct Firmware nodes, 69 Contains edges.
///
/// Proves hierarchical depth > 64 with no hidden truncation.
pub fn build_deep_hierarchy<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>>
{
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(104))?;
    let p = synth(4);

    let mut prev: Option<crate::platform::NodeId> = None;
    for i in 0..DEEP_HIERARCHY_NODES {
        let id = b.add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: i as u64,
            object_tag: i as u32,
            provenance: p,
        }))?;
        if let Some(parent) = prev {
            b.add_relation(Relation::new(RelationKind::Contains, parent, id))?;
        }
        prev = Some(id);
    }

    Ok(b)
}

// -----------------------------------------------------------------------------
// wide_hierarchy
// -----------------------------------------------------------------------------

/// Wide Bus fan-out: 1 root Bus + 40 Devices via Contains.
///
/// Proves fan-out > 32 with insertion-order `devices_on_bus` results.
pub fn build_wide_hierarchy<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>>
{
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(105))?;
    let p = synth(5);

    let id_bus = b.add_node(PlatformNode::Bus(BusNode {
        bus_id: 0,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p,
    }))?;

    for i in 0..WIDE_HIERARCHY_CHILDREN {
        let id_dev = b.add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Platform,
            DeviceLocator::Platform {
                namespace: 0,
                identifier: i as u64,
            },
            DeviceCapabilities::from_bits(0),
            p,
        )))?;
        b.add_relation(Relation::new(RelationKind::Contains, id_bus, id_dev))?;
    }

    Ok(b)
}

// -----------------------------------------------------------------------------
// comprehensive
// -----------------------------------------------------------------------------

/// Functional matrix covering all nine `NodeKind` and nine `RelationKind` values.
///
/// # Manifest
///
/// | NodeKind         | Count |
/// |------------------|------:|
/// | Cpu              |     1 |
/// | MemoryRegion     |     1 |
/// | Numa             |     1 |
/// | InterruptDomain  |     1 |
/// | Timer            |     1 |
/// | Bus              |     2 |
/// | Device           |     2 |
/// | Iommu            |     1 |
/// | Firmware         |     2 |
/// | **Total**        |  **12** |
///
/// | RelationKind              | Count |
/// |---------------------------|------:|
/// | Contains                  |     1 |
/// | ChildOf                   |     1 |
/// | AttachedToBus             |     1 |
/// | BelongsToNuma             |     1 |
/// | ServedByInterruptDomain   |     1 |
/// | ManagedByIommu            |     1 |
/// | BackedByMemory            |     1 |
/// | DescribedByFirmware       |     1 |
/// | AliasOf                   |     1 |
/// | **Total**                 |   **9** |
pub fn build_comprehensive<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>> {
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(106))?;
    let p = synth(6);

    let id_cpu = b.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        0xC0,
        EnabledState::Enabled,
        true,
        ArchitectureClass::Synthetic,
        p,
    )))?;

    let id_mem = b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_0040_0000,
        0x0000_0000_0020_0000,
        MemoryKind::Usable,
        mem_attrs_rw(),
        p,
    )))?;

    let id_numa = b.add_node(PlatformNode::Numa(NumaNode {
        domain_id: 0,
        enabled: EnabledState::Enabled,
        provenance: p,
    }))?;

    let id_int = b.add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
        domain_id: 0,
        class: InterruptDomainClass::Global,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: true,
        msi_capable: true,
        provenance: p,
    }))?;

    let _id_timer = b.add_node(PlatformNode::Timer(TimerSourceNode {
        timer_id: 0,
        scope: 0,
        frequency_hz: Some(1000),
        monotonic: true,
        periodic: true,
        per_cpu: false,
        provenance: p,
    }))?;

    let id_bus0 = b.add_node(PlatformNode::Bus(BusNode {
        bus_id: 0,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p,
    }))?;

    let id_bus1 = b.add_node(PlatformNode::Bus(BusNode {
        bus_id: 1,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p,
    }))?;

    let id_dev0 = b.add_node(PlatformNode::Device(DeviceNode::new(
        DeviceClass::Network,
        DeviceLocator::Platform {
            namespace: 10,
            identifier: 0,
        },
        DeviceCapabilities::from_bits(DeviceCapabilities::DMA | DeviceCapabilities::INTERRUPT),
        p,
    )))?;

    let id_dev1 = b.add_node(PlatformNode::Device(DeviceNode::new(
        DeviceClass::Storage,
        DeviceLocator::Platform {
            namespace: 10,
            identifier: 1,
        },
        DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
        p,
    )))?;

    let id_iommu = b.add_node(PlatformNode::Iommu(IommuUnitNode {
        unit_id: 0,
        input_address_width: 40,
        output_address_width: 40,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 1 << 12,
        provenance: p,
    }))?;

    let id_fw0 = b.add_node(PlatformNode::Firmware(FirmwareNode {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: 1,
        object_tag: 0xF0,
        provenance: p,
    }))?;

    let id_fw1 = b.add_node(PlatformNode::Firmware(FirmwareNode {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: 2,
        object_tag: 0xF1,
        provenance: p,
    }))?;

    // One of each RelationKind (matrix-compatible, singular-safe).
    b.add_relation(Relation::new(RelationKind::Contains, id_bus0, id_bus1))?;
    b.add_relation(Relation::new(RelationKind::ChildOf, id_fw1, id_fw0))?;
    b.add_relation(Relation::new(RelationKind::AttachedToBus, id_dev0, id_bus0))?;
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, id_cpu, id_numa))?;
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_dev0,
        id_int,
    ))?;
    b.add_relation(Relation::new(
        RelationKind::ManagedByIommu,
        id_dev0,
        id_iommu,
    ))?;
    b.add_relation(Relation::new(RelationKind::BackedByMemory, id_dev0, id_mem))?;
    b.add_relation(Relation::new(
        RelationKind::DescribedByFirmware,
        id_dev0,
        id_fw0,
    ))?;
    b.add_relation(Relation::new(RelationKind::AliasOf, id_dev1, id_dev0))?;

    Ok(b)
}
