//! Synthetic "ACPI-like" fixture.
//!
//! Produces a platform description using typical ACPI discovery order
//! (tables, MADT, SRAT, etc.).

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

/// Build a synthetic platform that resembles a typical ACPI-described machine.
pub fn build_acpi_like<const N: usize, const R: usize>() -> Result<PlatformGraphBuilder<N, R>> {
    let mut b = PlatformGraphBuilder::<N, R>::try_new(crate::platform::GraphId::new(1))?;

    let p_acpi = Provenance::acpi_like(0, 0);

    // CPUs (typical MADT order)
    let cpu0 = PlatformNode::Cpu(CpuNode::new(
        0,
        0x0000_0001,
        EnabledState::Enabled,
        true,
        ArchitectureClass::X86_64,
        p_acpi,
    ));
    let cpu1 = PlatformNode::Cpu(CpuNode::new(
        1,
        0x0000_0002,
        EnabledState::Enabled,
        false,
        ArchitectureClass::X86_64,
        p_acpi,
    ));
    let _id_cpu0 = b.add_node(cpu0)?;
    let _id_cpu1 = b.add_node(cpu1)?;

    // NUMA (SRAT)
    let numa0 = PlatformNode::Numa(NumaNode {
        domain_id: 0,
        enabled: EnabledState::Enabled,
        provenance: p_acpi,
    });
    let _id_numa = b.add_node(numa0)?;

    // Memory (typical E820 + ACPI)
    let mem_usable = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_0010_0000,
        0x0000_0000_3FF0_0000,
        MemoryKind::Usable,
        MemoryAttributes::from_bits(
            MemoryAttributes::READABLE | MemoryAttributes::WRITABLE | MemoryAttributes::CACHEABLE,
        ),
        p_acpi,
    ));
    let mem_mmio = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x0000_0000_FEC0_0000,
        0x0000_0000_0010_0000,
        MemoryKind::Mmio,
        MemoryAttributes::from_bits(MemoryAttributes::READABLE | MemoryAttributes::WRITABLE),
        p_acpi,
    ));
    let _ = b.add_node(mem_usable)?;
    let _ = b.add_node(mem_mmio)?;

    // Interrupt domain (IOAPIC-like)
    let intdom = PlatformNode::InterruptDomain(InterruptDomainNode {
        domain_id: 0,
        class: InterruptDomainClass::Global,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: true,
        msi_capable: true,
        provenance: p_acpi,
    });
    let _id_int = b.add_node(intdom)?;

    // Timer (HPET-like)
    let timer = PlatformNode::Timer(TimerSourceNode {
        timer_id: 0,
        scope: 0,
        frequency_hz: Some(14_318_180),
        monotonic: true,
        periodic: true,
        per_cpu: false,
        provenance: p_acpi,
    });
    let _ = b.add_node(timer)?;

    // Bus (PCI)
    let pci_bus = PlatformNode::Bus(BusNode {
        bus_id: 0,
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: p_acpi,
    });
    let id_bus = b.add_node(pci_bus)?;

    // Device (fake NIC)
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
        p_acpi,
    ));
    let id_nic = b.add_node(nic)?;

    // IOMMU
    let iommu = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 0,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: true,
        page_size_mask: (1 << 12) | (1 << 21),
        provenance: p_acpi,
    });
    let id_iommu = b.add_node(iommu)?;

    // Relations (ACPI-like discovery order)
    // CPU -> NUMA
    b.add_relation(Relation::new(
        RelationKind::BelongsToNuma,
        _id_cpu0,
        _id_numa,
    ))?;
    b.add_relation(Relation::new(
        RelationKind::BelongsToNuma,
        _id_cpu1,
        _id_numa,
    ))?;

    // Device -> Bus
    b.add_relation(Relation::new(RelationKind::AttachedToBus, id_nic, id_bus))?;

    // Device -> IOMMU
    b.add_relation(Relation::new(
        RelationKind::ManagedByIommu,
        id_nic,
        id_iommu,
    ))?;

    // Device -> Interrupt
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        id_nic,
        _id_int,
    ))?;

    Ok(b)
}
