//! Platform node definitions — the core entities of the model.
//!
//! All nodes are `Copy + Clone + Eq + PartialEq`.
//! No heap, no trait objects, no dynamic strings.

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::provenance::{FirmwareSource, Provenance};
use core::fmt;

/// Classification of platform node types.
///
/// This is a closed, portable set used exclusively for relation compatibility
/// validation. It does not encode vendor specifics, architecture details,
/// or runtime state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    /// Central processing unit.
    Cpu,
    /// Contiguous physical memory region.
    MemoryRegion,
    /// NUMA domain / proximity node.
    Numa,
    /// Interrupt delivery domain.
    InterruptDomain,
    /// Timer source (local or global).
    Timer,
    /// Bus or interconnect (root, subordinate, fabric).
    Bus,
    /// Device attached to the platform.
    Device,
    /// IOMMU unit managing DMA address translation.
    Iommu,
    /// Firmware object (tables, nodes, etc.) used for discovery/description.
    Firmware,
}

/// A CPU in the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuNode {
    /// Logical CPU index assigned by the describing source.
    pub logical_index: u32,
    /// Hardware identity (APIC id, MPIDR, hart id, etc.) as a portable integer.
    pub hardware_id: u64,
    /// Whether the CPU is enabled for use.
    pub enabled: EnabledState,
    /// True if this is the boot / BSP CPU for the platform description.
    pub is_boot_cpu: bool,
    /// Architecture class of the CPU.
    pub architecture: ArchitectureClass,
    /// Optional package id; `None` means unknown / not applicable.
    pub package_id: Option<u16>,
    /// Optional core id within the package; `None` means unknown / not applicable.
    pub core_id: Option<u16>,
    /// Optional hardware thread id within the core; `None` means unknown / not applicable.
    pub thread_id: Option<u16>,
    /// Diagnostic origin; excluded from semantic form.
    pub provenance: Provenance,
}

/// A contiguous physical memory region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryRegionNode {
    /// Inclusive physical base address of the region.
    pub base: u64,
    /// Length in bytes; must be non-zero when validated.
    pub length: u64,
    /// Portable memory kind classification.
    pub kind: MemoryKind,
    /// Access and caching attributes (unknown bits preserved).
    pub attributes: MemoryAttributes,
    /// Diagnostic origin; excluded from semantic form.
    pub provenance: Provenance,
}

/// A NUMA proximity domain / node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumaNode {
    /// Domain identifier assigned by the describing source.
    pub domain_id: u32,
    /// Whether the domain is enabled for use.
    pub enabled: EnabledState,
    /// Diagnostic origin; excluded from semantic form.
    pub provenance: Provenance,
}

/// Interrupt delivery domain (functional abstraction).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterruptDomainNode {
    /// Domain identifier assigned by the describing source.
    pub domain_id: u32,
    /// Functional class of the domain (local, global, MSI, …).
    pub class: InterruptDomainClass,
    /// Domain supports edge-triggered signaling.
    pub supports_edge: bool,
    /// Domain supports level-triggered signaling.
    pub supports_level: bool,
    /// Domain supports active-high polarity.
    pub supports_active_high: bool,
    /// Domain supports active-low polarity.
    pub supports_active_low: bool,
    /// Domain supports message-signaled interrupts.
    pub msi_capable: bool,
    /// Diagnostic origin; excluded from semantic form.
    pub provenance: Provenance,
}

/// A timer source (local or global).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerSourceNode {
    /// Timer identifier assigned by the describing source.
    pub timer_id: u32,
    /// Logical scope: 0 = global, >0 = per-CPU logical index or affinity.
    pub scope: u32,
    /// Optional frequency in hertz when known.
    pub frequency_hz: Option<u64>,
    /// Timer advances monotonically.
    pub monotonic: bool,
    /// Timer can generate periodic events.
    pub periodic: bool,
    /// Timer is associated with a single CPU.
    pub per_cpu: bool,
    /// Diagnostic origin; excluded from semantic form.
    pub provenance: Provenance,
}

/// A bus (PCI root, platform bus, MMIO fabric, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusNode {
    /// Bus identifier within its addressing domain.
    pub bus_id: u32,
    /// Coarse bus technology class.
    pub class: BusClass,
    /// Addressing domain distinguishing parallel bus number spaces.
    pub addressing_domain: u16,
    /// Bus supports hotplug of children.
    pub hotplug_capable: bool,
    /// Bus participates in DMA.
    pub dma_capable: bool,
    /// Diagnostic origin; excluded from semantic form.
    pub provenance: Provenance,
}

/// A device attached to the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceNode {
    /// Coarse functional class of the device.
    pub class: DeviceClass,
    /// Optional PCI-style vendor id when known.
    pub vendor_id: Option<u16>,
    /// Optional PCI-style device id when known.
    pub device_id: Option<u16>,
    /// Optional revision when known.
    pub revision: Option<u8>,
    /// Portable locator (PCI BDF, MMIO window, platform id, virtual, …).
    pub locator: DeviceLocator,
    /// Capability bitmask (DMA, interrupt, hotplug, MSI/MSI-X).
    pub capabilities: DeviceCapabilities,
    /// Diagnostic origin; excluded from semantic form.
    pub provenance: Provenance,
}

/// An IOMMU unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IommuUnitNode {
    /// Unit identifier assigned by the describing source.
    pub unit_id: u32,
    /// Input (device-side) address width in bits.
    pub input_address_width: u8,
    /// Output (memory-side) address width in bits.
    pub output_address_width: u8,
    /// Unit preserves DMA coherency when true.
    pub coherency: bool,
    /// Unit supports interrupt remapping.
    pub interrupt_remapping: bool,
    /// Page size capability mask (log2 sizes, e.g. bit 12 = 4KiB).
    pub page_size_mask: u32,
    /// Diagnostic origin; excluded from semantic form.
    pub provenance: Provenance,
}

/// A firmware object that has not (yet) been fully normalized into
/// another node type. Used to preserve origin and for diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareNode {
    /// Firmware source kind that produced this object.
    pub source: crate::platform::provenance::FirmwareSource,
    /// Instance discriminator for multiple sources of the same kind.
    pub source_instance: u32,
    /// Opaque object id from the source (table index, phandle, …).
    pub source_object: u64,
    /// Compact tag for the object type inside the source (table signature, node name, etc.).
    pub object_tag: u32,
    /// Diagnostic origin; excluded from semantic form (firmware identity fields remain).
    pub provenance: Provenance,
}

/// The single sum type for all platform entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformNode {
    /// CPU entity.
    Cpu(CpuNode),
    /// Physical memory region entity.
    MemoryRegion(MemoryRegionNode),
    /// NUMA domain entity.
    Numa(NumaNode),
    /// Interrupt domain entity.
    InterruptDomain(InterruptDomainNode),
    /// Timer source entity.
    Timer(TimerSourceNode),
    /// Bus entity.
    Bus(BusNode),
    /// Device entity.
    Device(DeviceNode),
    /// IOMMU unit entity.
    Iommu(IommuUnitNode),
    /// Firmware description object.
    Firmware(FirmwareNode),
}

/// Complete provenance-free semantic representation of a platform node.
///
/// This is the single authority used for:
/// - semantic equality (`semantic_eq_ignoring_provenance`)
/// - `CanonicalSnapshot` node content (`CanonicalNode` is a type alias)
///
/// Excluded by design: `Provenance`, `GraphId`, `NodeId`, slot, generation,
/// discovery order, and Rust object addresses.
///
/// Firmware identity fields (`source`, `source_instance`, `source_object`,
/// `object_tag`) are preserved; only diagnostic provenance is stripped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SemanticNode {
    /// CPU semantic payload (all identity and topology fields).
    Cpu {
        /// Logical CPU index.
        logical_index: u32,
        /// Hardware identity integer.
        hardware_id: u64,
        /// Enablement state.
        enabled: EnabledState,
        /// Boot CPU flag.
        is_boot_cpu: bool,
        /// Architecture class.
        architecture: ArchitectureClass,
        /// Optional package id.
        package_id: Option<u16>,
        /// Optional core id.
        core_id: Option<u16>,
        /// Optional thread id.
        thread_id: Option<u16>,
    },
    /// Memory region semantic payload.
    MemoryRegion {
        /// Physical base address.
        base: u64,
        /// Length in bytes.
        length: u64,
        /// Memory kind.
        kind: MemoryKind,
        /// Attribute bitmask.
        attributes: MemoryAttributes,
    },
    /// NUMA domain semantic payload.
    Numa {
        /// Domain id.
        domain_id: u32,
        /// Enablement state.
        enabled: EnabledState,
    },
    /// Interrupt domain semantic payload.
    InterruptDomain {
        /// Domain id.
        domain_id: u32,
        /// Domain class.
        class: InterruptDomainClass,
        /// Edge-triggered support.
        supports_edge: bool,
        /// Level-triggered support.
        supports_level: bool,
        /// Active-high support.
        supports_active_high: bool,
        /// Active-low support.
        supports_active_low: bool,
        /// MSI support.
        msi_capable: bool,
    },
    /// Timer source semantic payload.
    Timer {
        /// Timer id.
        timer_id: u32,
        /// Scope (0 = global).
        scope: u32,
        /// Optional frequency in hertz.
        frequency_hz: Option<u64>,
        /// Monotonic flag.
        monotonic: bool,
        /// Periodic capability.
        periodic: bool,
        /// Per-CPU flag.
        per_cpu: bool,
    },
    /// Bus semantic payload.
    Bus {
        /// Bus id.
        bus_id: u32,
        /// Bus class.
        class: BusClass,
        /// Addressing domain.
        addressing_domain: u16,
        /// Hotplug capability.
        hotplug_capable: bool,
        /// DMA capability.
        dma_capable: bool,
    },
    /// Device semantic payload (class, IDs, locator, capabilities).
    Device {
        /// Device class.
        class: DeviceClass,
        /// Optional vendor id.
        vendor_id: Option<u16>,
        /// Optional device id.
        device_id: Option<u16>,
        /// Optional revision.
        revision: Option<u8>,
        /// Locator.
        locator: DeviceLocator,
        /// Capability bits.
        capabilities: DeviceCapabilities,
    },
    /// IOMMU unit semantic payload.
    Iommu {
        /// Unit id.
        unit_id: u32,
        /// Input address width in bits.
        input_address_width: u8,
        /// Output address width in bits.
        output_address_width: u8,
        /// Coherency flag.
        coherency: bool,
        /// Interrupt remapping support.
        interrupt_remapping: bool,
        /// Page-size capability mask.
        page_size_mask: u32,
    },
    /// Firmware object semantic payload (source identity, not diagnostic provenance).
    Firmware {
        /// Firmware source kind.
        source: FirmwareSource,
        /// Source instance discriminator.
        source_instance: u32,
        /// Opaque source object id.
        source_object: u64,
        /// Object type tag within the source.
        object_tag: u32,
    },
}

impl SemanticNode {
    /// Minimal semantic identity key used for duplicate/conflict detection.
    ///
    /// The key remains deliberately minimal; full payload lives on `SemanticNode`.
    pub fn semantic_key(&self) -> SemanticKey {
        match *self {
            SemanticNode::Cpu {
                architecture,
                hardware_id,
                ..
            } => SemanticKey::Cpu {
                architecture,
                hardware_id,
            },
            SemanticNode::MemoryRegion {
                base, length, kind, ..
            } => SemanticKey::MemoryRegion { base, length, kind },
            SemanticNode::Numa { domain_id, .. } => SemanticKey::Numa { domain_id },
            SemanticNode::InterruptDomain {
                domain_id, class, ..
            } => SemanticKey::InterruptDomain { domain_id, class },
            SemanticNode::Timer {
                timer_id, scope, ..
            } => SemanticKey::Timer { timer_id, scope },
            SemanticNode::Bus {
                class,
                addressing_domain,
                bus_id,
                ..
            } => SemanticKey::Bus {
                class,
                addressing_domain,
                bus_id,
            },
            SemanticNode::Device { class, locator, .. } => SemanticKey::Device { class, locator },
            SemanticNode::Iommu { unit_id, .. } => SemanticKey::Iommu { unit_id },
            SemanticNode::Firmware {
                source,
                source_instance,
                source_object,
                ..
            } => SemanticKey::Firmware {
                source,
                source_instance,
                source_object,
            },
        }
    }
}

impl PlatformNode {
    /// Returns the provenance for any node kind.
    pub fn provenance(&self) -> Provenance {
        match self {
            PlatformNode::Cpu(n) => n.provenance,
            PlatformNode::MemoryRegion(n) => n.provenance,
            PlatformNode::Numa(n) => n.provenance,
            PlatformNode::InterruptDomain(n) => n.provenance,
            PlatformNode::Timer(n) => n.provenance,
            PlatformNode::Bus(n) => n.provenance,
            PlatformNode::Device(n) => n.provenance,
            PlatformNode::Iommu(n) => n.provenance,
            PlatformNode::Firmware(n) => n.provenance,
        }
    }

    /// Returns the `NodeKind` classification for this node.
    ///
    /// This is the canonical typed classification used for relation
    /// compatibility checks. It is `const` and does not allocate.
    pub const fn kind(&self) -> NodeKind {
        match self {
            PlatformNode::Cpu(_) => NodeKind::Cpu,
            PlatformNode::MemoryRegion(_) => NodeKind::MemoryRegion,
            PlatformNode::Numa(_) => NodeKind::Numa,
            PlatformNode::InterruptDomain(_) => NodeKind::InterruptDomain,
            PlatformNode::Timer(_) => NodeKind::Timer,
            PlatformNode::Bus(_) => NodeKind::Bus,
            PlatformNode::Device(_) => NodeKind::Device,
            PlatformNode::Iommu(_) => NodeKind::Iommu,
            PlatformNode::Firmware(_) => NodeKind::Firmware,
        }
    }

    /// Complete semantic form with provenance stripped.
    ///
    /// Single authority for converting a live node into the representation
    /// used by equality and canonical snapshots.
    pub fn semantic_form(&self) -> SemanticNode {
        match self {
            PlatformNode::Cpu(c) => SemanticNode::Cpu {
                logical_index: c.logical_index,
                hardware_id: c.hardware_id,
                enabled: c.enabled,
                is_boot_cpu: c.is_boot_cpu,
                architecture: c.architecture,
                package_id: c.package_id,
                core_id: c.core_id,
                thread_id: c.thread_id,
            },
            PlatformNode::MemoryRegion(m) => SemanticNode::MemoryRegion {
                base: m.base,
                length: m.length,
                kind: m.kind,
                attributes: m.attributes,
            },
            PlatformNode::Numa(n) => SemanticNode::Numa {
                domain_id: n.domain_id,
                enabled: n.enabled,
            },
            PlatformNode::InterruptDomain(i) => SemanticNode::InterruptDomain {
                domain_id: i.domain_id,
                class: i.class,
                supports_edge: i.supports_edge,
                supports_level: i.supports_level,
                supports_active_high: i.supports_active_high,
                supports_active_low: i.supports_active_low,
                msi_capable: i.msi_capable,
            },
            PlatformNode::Timer(t) => SemanticNode::Timer {
                timer_id: t.timer_id,
                scope: t.scope,
                frequency_hz: t.frequency_hz,
                monotonic: t.monotonic,
                periodic: t.periodic,
                per_cpu: t.per_cpu,
            },
            PlatformNode::Bus(b) => SemanticNode::Bus {
                bus_id: b.bus_id,
                class: b.class,
                addressing_domain: b.addressing_domain,
                hotplug_capable: b.hotplug_capable,
                dma_capable: b.dma_capable,
            },
            PlatformNode::Device(d) => SemanticNode::Device {
                class: d.class,
                vendor_id: d.vendor_id,
                device_id: d.device_id,
                revision: d.revision,
                locator: d.locator,
                capabilities: d.capabilities,
            },
            PlatformNode::Iommu(i) => SemanticNode::Iommu {
                unit_id: i.unit_id,
                input_address_width: i.input_address_width,
                output_address_width: i.output_address_width,
                coherency: i.coherency,
                interrupt_remapping: i.interrupt_remapping,
                page_size_mask: i.page_size_mask,
            },
            PlatformNode::Firmware(f) => SemanticNode::Firmware {
                source: f.source,
                source_instance: f.source_instance,
                source_object: f.source_object,
                object_tag: f.object_tag,
            },
        }
    }

    /// Returns the minimal semantic identity key for duplicate detection.
    /// Per spec, provenance is never part of the key.
    pub fn semantic_key(&self) -> SemanticKey {
        self.semantic_form().semantic_key()
    }

    /// Returns true if this node is semantically identical to `other`,
    /// ignoring only the provenance (all other fields must match).
    ///
    /// Defined as equality of `semantic_form()`, so equality and
    /// canonicalization share one representation.
    pub fn semantic_eq_ignoring_provenance(&self, other: &Self) -> bool {
        self.semantic_form() == other.semantic_form()
    }
}

/// Minimal semantic identity key (per Fase.md).
/// Used only for duplicate/conflict detection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SemanticKey {
    /// CPU key: architecture class plus hardware id.
    Cpu {
        /// Architecture class.
        architecture: ArchitectureClass,
        /// Hardware identity integer.
        hardware_id: u64,
    },
    /// Memory region key: base, length, and kind.
    MemoryRegion {
        /// Physical base address.
        base: u64,
        /// Length in bytes.
        length: u64,
        /// Memory kind.
        kind: MemoryKind,
    },
    /// NUMA domain key: domain id.
    Numa {
        /// Domain id.
        domain_id: u32,
    },
    /// Interrupt domain key: domain id and class.
    InterruptDomain {
        /// Domain id.
        domain_id: u32,
        /// Domain class.
        class: InterruptDomainClass,
    },
    /// Timer key: timer id and scope.
    Timer {
        /// Timer id.
        timer_id: u32,
        /// Scope (0 = global).
        scope: u32,
    },
    /// Bus key: class, addressing domain, and bus id.
    Bus {
        /// Bus class.
        class: BusClass,
        /// Addressing domain.
        addressing_domain: u16,
        /// Bus id.
        bus_id: u32,
    },
    /// Device key: class and locator.
    Device {
        /// Device class.
        class: DeviceClass,
        /// Locator.
        locator: DeviceLocator,
    },
    /// IOMMU key: unit id.
    Iommu {
        /// Unit id.
        unit_id: u32,
    },
    /// Firmware key: source identity triple (not diagnostic provenance).
    Firmware {
        /// Firmware source kind.
        source: crate::platform::provenance::FirmwareSource,
        /// Source instance.
        source_instance: u32,
        /// Source object id.
        source_object: u64,
    },
}

impl fmt::Display for PlatformNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformNode::Cpu(c) => write!(
                f,
                "Cpu(logical={}, hw=0x{:x}, arch={:?})",
                c.logical_index, c.hardware_id, c.architecture
            ),
            PlatformNode::MemoryRegion(m) => {
                write!(f, "Memory({:x}+{:x}, {:?})", m.base, m.length, m.kind)
            }
            PlatformNode::Numa(n) => write!(f, "Numa(domain={})", n.domain_id),
            PlatformNode::InterruptDomain(i) => write!(f, "InterruptDomain({})", i.domain_id),
            PlatformNode::Timer(t) => write!(f, "Timer(id={})", t.timer_id),
            PlatformNode::Bus(b) => write!(f, "Bus({:?}, dom={})", b.class, b.addressing_domain),
            PlatformNode::Device(d) => write!(f, "Device({:?})", d.class),
            PlatformNode::Iommu(i) => write!(f, "Iommu(unit={})", i.unit_id),
            PlatformNode::Firmware(fw) => {
                write!(f, "Firmware({:?}:{})", fw.source, fw.source_object)
            }
        }
    }
}

/// Helper constructors for tests and synthetic adapters (validated at construction where possible).
impl CpuNode {
    /// Builds a CPU with topology package/core/thread left as `None`.
    ///
    /// Local property validation (when applied by the builder/validator) still
    /// applies to the resulting node; this constructor does not run the graph.
    pub fn new(
        logical_index: u32,
        hardware_id: u64,
        enabled: EnabledState,
        is_boot_cpu: bool,
        architecture: ArchitectureClass,
        provenance: Provenance,
    ) -> Self {
        CpuNode {
            logical_index,
            hardware_id,
            enabled,
            is_boot_cpu,
            architecture,
            package_id: None,
            core_id: None,
            thread_id: None,
            provenance,
        }
    }
}

impl MemoryRegionNode {
    /// Creates a memory region. The caller must ensure base + length does not overflow
    /// (validation layer will also check).
    pub fn new(
        base: u64,
        length: u64,
        kind: MemoryKind,
        attributes: MemoryAttributes,
        provenance: Provenance,
    ) -> Self {
        MemoryRegionNode {
            base,
            length,
            kind,
            attributes,
            provenance,
        }
    }
}

impl DeviceNode {
    /// Builds a device with vendor/device/revision left as `None`.
    ///
    /// Locator and capabilities are taken as provided; PCI BDF range checks
    /// are enforced by local property validation when the node is inserted.
    pub fn new(
        class: DeviceClass,
        locator: DeviceLocator,
        capabilities: DeviceCapabilities,
        provenance: Provenance,
    ) -> Self {
        DeviceNode {
            class,
            vendor_id: None,
            device_id: None,
            revision: None,
            locator,
            capabilities,
            provenance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::provenance::Provenance;

    #[test]
    fn nodes_are_copy_and_eq() {
        let p = Provenance::synthetic(0, 0);
        let c1 = CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            true,
            ArchitectureClass::Synthetic,
            p,
        );
        let c2 = c1;
        assert_eq!(c1, c2);
        let n = PlatformNode::Cpu(c1);
        assert_eq!(n, PlatformNode::Cpu(c2));
    }

    #[test]
    fn device_locator_pci_validation_is_enforced_by_callers() {
        let loc = DeviceLocator::Pci {
            segment: 0,
            bus: 0,
            device: 0,
            function: 0,
        };
        if let DeviceLocator::Pci {
            device, function, ..
        } = loc
        {
            assert!(DeviceLocator::validate_pci(0, 0, device, function));
        }
    }
}
