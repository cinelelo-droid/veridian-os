//! Synthetic "Device Tree-like" fixture.
//!
//! Same logical platform as acpi_like, but discovered in a different order,
//! with different source identifiers and hierarchical structure.

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::error::Result;
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, InterruptDomainNode, IommuUnitNode, MemoryRegionNode, NumaNode,
    TimerSourceNode,
};
use crate::platform::provenance::Provenance;
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::PlatformNode;

/// Build the identical platform using Device-Tree-like discovery order.
pub fn build_device_tree_like<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>>
{
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(2))?;

    let p_dt = Provenance::device_tree_like(0, 99);

    // DT often describes the bus and devices first, then CPUs, memory, etc.

    // Bus first
    let pci_bus = PlatformNode::Bus(BusNode {
        bus_id: 0,
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p_dt,
    });
    let id_bus = b.add_node(pci_bus)?;

    // Device (same NIC)
    let nic = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Network,
        DeviceLocator::Pci {
            segment: 0,
            bus: 0,
            device: 1,
            function: 0,
        },
        DeviceCapabilities::from_bits(
            DeviceCapabilities::DMA | DeviceCapabilities::INTERRUPT | DeviceCapabilities::MSI,
        ),
        p_dt,
    ));
    let id_nic = b.add_node(nic)?;

    // IOMMU (described near the bus in many DTs)
    let iommu = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 0,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: true,
        page_size_mask: (1 << 12) | (1 << 21),
        provenance: p_dt,
    });
    let id_iommu = b.add_node(iommu)?;

    // Interrupt controller
    let intdom = PlatformNode::InterruptDomain(InterruptDomainNode {
        domain_id: 0,
        class: InterruptDomainClass::Global,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: true,
        msi_capable: true,
        provenance: p_dt,
    });
    let id_int = b.add_node(intdom)?;

    // Timer
    let timer = PlatformNode::Timer(TimerSourceNode {
        timer_id: 0,
        scope: 0,
        frequency_hz: Some(14_318_180),
        monotonic: true,
        periodic: true,
        per_cpu: false,
        provenance: p_dt,
    });
    let _ = b.add_node(timer)?;

    // Memory regions (DT often has memory nodes early)
    let mem_usable = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_0010_0000,
        0x0000_0000_3FF0_0000,
        MemoryKind::Usable,
        MemoryAttributes::from_bits(
            MemoryAttributes::READABLE | MemoryAttributes::WRITABLE | MemoryAttributes::CACHEABLE,
        ),
        p_dt,
    ));
    let mem_mmio = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_FEC0_0000,
        0x0000_0000_0010_0000,
        MemoryKind::Mmio,
        MemoryAttributes::from_bits(MemoryAttributes::READABLE | MemoryAttributes::WRITABLE),
        p_dt,
    ));
    let _ = b.add_node(mem_usable)?;
    let _ = b.add_node(mem_mmio)?;

    // NUMA
    let numa0 = PlatformNode::Numa(NumaNode {
        domain_id: 0,
        enabled: EnabledState::Enabled,
        provenance: p_dt,
    });
    let id_numa = b.add_node(numa0)?;

    // CPUs (described later in this synthetic DT)
    let cpu0 = PlatformNode::Cpu(CpuNode::new(
        0,
        0x0000_0001,
        EnabledState::Enabled,
        true,
        ArchitectureClass::X86_64,
        p_dt,
    ));
    let cpu1 = PlatformNode::Cpu(CpuNode::new(
        1,
        0x0000_0002,
        EnabledState::Enabled,
        false,
        ArchitectureClass::X86_64,
        p_dt,
    ));
    let id_cpu0 = b.add_node(cpu0)?;
    let id_cpu1 = b.add_node(cpu1)?;

    // Relations — different discovery, same meaning
    b.add_relation(Relation::new(RelationKind::AttachedToBus, id_nic, id_bus))?;
    b.add_relation(Relation::new(
        RelationKind::ManagedByIommu,
        id_nic,
        id_iommu,
    ))?;
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_nic,
        id_int,
    ))?;

    b.add_relation(Relation::new(RelationKind::BelongsToNuma, id_cpu0, id_numa))?;
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, id_cpu1, id_numa))?;

    // Note: we intentionally match the exact relations produced by acpi_like
    // for the central equivalence test. Extra relations can be added in richer fixtures.

    Ok(b)
}
