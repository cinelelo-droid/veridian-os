//! Stable PCI host and IOMMU semantic identity for P2-R6.
//!
//! Provides source-independent:
//! - PCI config layout and host bus-id encoding;
//! - IOMMU physical locators and semantic authority descriptors;
//! - fixed-capacity authority maps shared by ACPI and Device Tree decoders.
//!
//! Does **not** emit fragments by itself. Emission is coordinated by
//! [`crate::platform::adapters::acpi_semantic`] and [`crate::platform::adapters::dtb_semantic`].

use core::iter::FusedIterator;

use crate::platform::attributes::BusClass;
use crate::platform::node::{BusNode, IommuUnitNode};
use crate::platform::{PlatformNode, Provenance};

use crate::platform::adapters::contract::AdapterReport;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{
    AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentNodeId, FragmentRelation,
};
use crate::platform::adapters::semantic::{
    SemanticSourceObjectId, SemanticSourceObjectMap, SemanticSourceObjectOrigin,
    add_relation_checked, emit_described_by_firmware, provenance_for, record_node_delta,
};

// ---------------------------------------------------------------------------
// Structure-type tags (evidence classification only — not identity)
// ---------------------------------------------------------------------------

/// MCFG allocation structure classification tag for ACPI subtable origins.
pub const ACPI_STRUCTURE_MCFG_ALLOCATION: u8 = 0xE0;

/// IORT node classification tag for ACPI subtable origins.
pub const ACPI_STRUCTURE_IORT_NODE: u8 = 0xE1;

/// IORT ID mapping classification tag for ACPI subtable origins.
pub const ACPI_STRUCTURE_IORT_ID_MAPPING: u8 = 0xE2;

/// DMAR remapping structure classification tag for ACPI subtable origins.
pub const ACPI_STRUCTURE_DMAR_STRUCTURE: u8 = 0xE3;

/// DMAR device-scope classification tag for ACPI subtable origins.
pub const ACPI_STRUCTURE_DMAR_DEVICE_SCOPE: u8 = 0xE4;

/// IVRS structure classification tag for ACPI subtable origins.
pub const ACPI_STRUCTURE_IVRS_STRUCTURE: u8 = 0xE5;

/// IVRS device-entry classification tag for ACPI subtable origins.
pub const ACPI_STRUCTURE_IVRS_DEVICE_ENTRY: u8 = 0xE6;

// ---------------------------------------------------------------------------
// ACPI object tags (classification only)
// ---------------------------------------------------------------------------

/// Compact classification tag for an ACPI MCFG table firmware node.
pub const ACPI_TAG_MCFG: u32 = u32::from_le_bytes(*b"MCFG");

/// Compact classification tag for an ACPI IORT table firmware node.
pub const ACPI_TAG_IORT: u32 = u32::from_le_bytes(*b"IORT");

/// Compact classification tag for an ACPI DMAR table firmware node.
pub const ACPI_TAG_DMAR: u32 = u32::from_le_bytes(*b"DMAR");

/// Compact classification tag for an ACPI IVRS table firmware node.
pub const ACPI_TAG_IVRS: u32 = u32::from_le_bytes(*b"IVRS");

// ---------------------------------------------------------------------------
// Explicit PCI/DMA mode
// ---------------------------------------------------------------------------

/// Selects whether foundational PCI host / IOMMU / DMA topology is decoded.
///
/// There is intentionally no [`Default`] implementation: callers must choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciDmaMode {
    /// Preserve P2-R5 behaviour: no PCI bus, IOMMU, or ManagedByIommu emission.
    Disabled,
    /// Emit foundational PCI hosts, IOMMU units, and proven whole-host DMA links.
    Foundational,
}

// ---------------------------------------------------------------------------
// PCI config layout
// ---------------------------------------------------------------------------

/// PCI configuration space access layout for a host bridge.
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PciConfigLayout {
    /// Enhanced Configuration Access Mechanism (ECAM / MMCONFIG).
    Ecam,
    /// Legacy Configuration Access Mechanism (CAM).
    Cam,
}

impl PciConfigLayout {
    /// Layout tag packed into PCI host bus ids (bits 16..19).
    pub const fn tag(self) -> u32 {
        match self {
            PciConfigLayout::Ecam => 0,
            PciConfigLayout::Cam => 1,
        }
    }

    /// Restores a layout from a packed tag, if known.
    pub const fn from_tag(tag: u32) -> Option<Self> {
        match tag {
            0 => Some(PciConfigLayout::Ecam),
            1 => Some(PciConfigLayout::Cam),
            _ => None,
        }
    }

    /// Minimum config aperture size in bytes for `bus_count` buses.
    pub const fn min_config_size(self, bus_count: u32) -> Option<u64> {
        let per_bus: u64 = match self {
            PciConfigLayout::Ecam => 1_048_576, // 1 MiB
            PciConfigLayout::Cam => 65_536,     // 64 KiB
        };
        per_bus.checked_mul(bus_count as u64)
    }

    /// Required base alignment for the config aperture.
    pub const fn base_alignment(self) -> u64 {
        match self {
            PciConfigLayout::Ecam => 1_048_576,
            PciConfigLayout::Cam => 65_536,
        }
    }
}

// ---------------------------------------------------------------------------
// PCI host bus identity
// ---------------------------------------------------------------------------

/// Namespace marker for PCI host semantic bus ids (bit 31 set).
pub const PCI_HOST_BUS_ID_BASE: u32 = 0x8000_0000;

const PCI_HOST_LAYOUT_SHIFT: u32 = 16;
const PCI_HOST_LAYOUT_MASK: u32 = 0xF;
const PCI_HOST_BUS_END_SHIFT: u32 = 8;

/// Encodes a reversible PCI host `bus_id`.
///
/// Layout:
/// - bits 0..7   = `bus_start`
/// - bits 8..15  = `bus_end`
/// - bits 16..19 = layout tag
/// - bit 31      = PCI host marker
/// - remaining   = zero
///
/// Rejects `bus_start > bus_end`.
pub fn pci_host_bus_id(layout: PciConfigLayout, bus_start: u8, bus_end: u8) -> Result<u32> {
    if bus_start > bus_end {
        return Err(AdapterError::InvalidPciBusRange {
            segment: 0,
            start: bus_start,
            end: bus_end,
        });
    }
    let layout_bits = layout.tag() << PCI_HOST_LAYOUT_SHIFT;
    let end_bits = u32::from(bus_end) << PCI_HOST_BUS_END_SHIFT;
    let start_bits = u32::from(bus_start);
    Ok(PCI_HOST_BUS_ID_BASE | layout_bits | end_bits | start_bits)
}

/// Decodes a PCI host `bus_id` into layout and bus range.
///
/// Rejects ids that are not in the PCI host namespace or that carry unknown tags.
pub fn pci_host_bus_range(bus_id: u32) -> Result<(PciConfigLayout, u8, u8)> {
    if bus_id & PCI_HOST_BUS_ID_BASE == 0 {
        return Err(AdapterError::InvalidEncoding);
    }
    // Bits outside the defined fields must be zero (except the marker).
    let allowed =
        PCI_HOST_BUS_ID_BASE | (PCI_HOST_LAYOUT_MASK << PCI_HOST_LAYOUT_SHIFT) | 0x0000_FFFF;
    if bus_id & !allowed != 0 {
        return Err(AdapterError::InvalidEncoding);
    }
    let layout_tag = (bus_id >> PCI_HOST_LAYOUT_SHIFT) & PCI_HOST_LAYOUT_MASK;
    let layout = PciConfigLayout::from_tag(layout_tag).ok_or(AdapterError::InvalidEncoding)?;
    let bus_end = ((bus_id >> PCI_HOST_BUS_END_SHIFT) & 0xFF) as u8;
    let bus_start = (bus_id & 0xFF) as u8;
    if bus_start > bus_end {
        return Err(AdapterError::InvalidPciBusRange {
            segment: 0,
            start: bus_start,
            end: bus_end,
        });
    }
    Ok((layout, bus_start, bus_end))
}

/// Builds a foundational PCI host [`BusNode`] payload.
pub(crate) fn pci_host_bus_node(
    segment: u16,
    layout: PciConfigLayout,
    bus_start: u8,
    bus_end: u8,
    provenance: Provenance,
) -> Result<BusNode> {
    Ok(BusNode {
        bus_id: pci_host_bus_id(layout, bus_start, bus_end)?,
        class: BusClass::Pci,
        addressing_domain: segment,
        hotplug_capable: false,
        dma_capable: true,
        provenance,
    })
}

// ---------------------------------------------------------------------------
// IOMMU physical locator (source-independent)
// ---------------------------------------------------------------------------

/// Physical locator that uniquely identifies an IOMMU unit across sources.
///
/// Does **not** include source kind, table ordinal, DT phandle, or insertion order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IommuPhysicalLocator {
    /// Arm SMMUv3 register base.
    ArmSmmuV3 {
        /// Physical base of the SMMUv3 register page.
        register_base: u64,
    },
    /// Intel VT-d (DMAR DRHD) register base on a PCI segment.
    IntelVtd {
        /// PCI segment group.
        segment: u16,
        /// Physical base of the VT-d register page.
        register_base: u64,
    },
    /// AMD-Vi (IVRS IVHD) register base on a PCI segment.
    AmdVi {
        /// PCI segment group.
        segment: u16,
        /// Physical base of the AMD-Vi register page.
        register_base: u64,
    },
}

impl IommuPhysicalLocator {
    /// Register base address carried by this locator.
    pub const fn register_base(self) -> u64 {
        match self {
            IommuPhysicalLocator::ArmSmmuV3 { register_base }
            | IommuPhysicalLocator::IntelVtd { register_base, .. }
            | IommuPhysicalLocator::AmdVi { register_base, .. } => register_base,
        }
    }
}

// ---------------------------------------------------------------------------
// IOMMU authority field (mismatch diagnostics)
// ---------------------------------------------------------------------------

/// Field of an IOMMU semantic descriptor used for authority mismatch reporting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IommuAuthorityField {
    /// DMA coherency flag.
    Coherency,
    /// Interrupt remapping capability.
    InterruptRemapping,
    /// Input address width.
    InputAddressWidth,
    /// Output address width.
    OutputAddressWidth,
    /// Page-size capability mask.
    PageSizeMask,
    /// Stable unit identity.
    UnitId,
}

// ---------------------------------------------------------------------------
// IOMMU semantic descriptor
// ---------------------------------------------------------------------------

/// Source-independent semantic payload for one IOMMU unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IommuSemanticDescriptor {
    locator: IommuPhysicalLocator,
    unit_id: u32,
    input_address_width: u8,
    output_address_width: u8,
    coherency: bool,
    interrupt_remapping: bool,
    page_size_mask: u32,
}

impl IommuSemanticDescriptor {
    /// Validates and constructs a descriptor.
    ///
    /// Rules:
    /// - `register_base != 0`
    /// - input/output widths in `1..=64`
    /// - `page_size_mask != 0`
    ///
    /// Input and output widths need not be equal.
    pub fn try_new(
        locator: IommuPhysicalLocator,
        unit_id: u32,
        input_address_width: u8,
        output_address_width: u8,
        coherency: bool,
        interrupt_remapping: bool,
        page_size_mask: u32,
    ) -> Result<Self> {
        if locator.register_base() == 0 {
            return Err(AdapterError::InvalidIommuSemanticDescriptor);
        }
        if input_address_width == 0 || input_address_width > 64 {
            return Err(AdapterError::InvalidIommuSemanticDescriptor);
        }
        if output_address_width == 0 || output_address_width > 64 {
            return Err(AdapterError::InvalidIommuSemanticDescriptor);
        }
        if page_size_mask == 0 {
            return Err(AdapterError::InvalidIommuSemanticDescriptor);
        }
        Ok(IommuSemanticDescriptor {
            locator,
            unit_id,
            input_address_width,
            output_address_width,
            coherency,
            interrupt_remapping,
            page_size_mask,
        })
    }

    /// Physical locator of this unit.
    pub const fn locator(&self) -> IommuPhysicalLocator {
        self.locator
    }

    /// Stable unit identity assigned by the authority map caller.
    pub const fn unit_id(&self) -> u32 {
        self.unit_id
    }

    /// Input (device-side) address width in bits.
    pub const fn input_address_width(&self) -> u8 {
        self.input_address_width
    }

    /// Output (memory-side) address width in bits.
    pub const fn output_address_width(&self) -> u8 {
        self.output_address_width
    }

    /// Whether the unit is declared DMA-coherent by the authority.
    pub const fn coherency(&self) -> bool {
        self.coherency
    }

    /// Whether the unit supports interrupt remapping.
    pub const fn interrupt_remapping(&self) -> bool {
        self.interrupt_remapping
    }

    /// Page-size capability mask.
    pub const fn page_size_mask(&self) -> u32 {
        self.page_size_mask
    }
}

// ---------------------------------------------------------------------------
// Fixed-capacity authority map
// ---------------------------------------------------------------------------

/// Fixed-capacity, heap-free map from IOMMU locators / unit ids to descriptors.
///
/// Insertion is transactional: capacity and uniqueness are checked before any
/// mutation. There is intentionally no [`Default`] implementation.
pub struct IommuSemanticAuthorityMap<const MAX_IOMMUS: usize> {
    descriptors: [Option<IommuSemanticDescriptor>; MAX_IOMMUS],
    descriptor_count: usize,
}

impl<const MAX_IOMMUS: usize> IommuSemanticAuthorityMap<MAX_IOMMUS> {
    /// Creates an empty authority map.
    pub fn try_new() -> Result<Self> {
        Ok(IommuSemanticAuthorityMap {
            descriptors: [None; MAX_IOMMUS],
            descriptor_count: 0,
        })
    }

    /// Number of live descriptors.
    pub const fn len(&self) -> usize {
        self.descriptor_count
    }

    /// True when no descriptors have been inserted.
    pub const fn is_empty(&self) -> bool {
        self.descriptor_count == 0
    }

    /// Inserts a descriptor after uniqueness and capacity checks.
    ///
    /// Rejects:
    /// - duplicate locator
    /// - duplicate unit id
    /// - capacity exceeded
    pub fn try_insert(&mut self, descriptor: IommuSemanticDescriptor) -> Result<()> {
        for i in 0..self.descriptor_count {
            if let Some(existing) = self.descriptors[i] {
                if existing.locator() == descriptor.locator() {
                    return Err(AdapterError::DuplicateIommuAuthorityLocator {
                        locator: descriptor.locator(),
                    });
                }
                if existing.unit_id() == descriptor.unit_id() {
                    return Err(AdapterError::DuplicateIommuAuthorityUnitId {
                        unit_id: descriptor.unit_id(),
                    });
                }
            }
        }
        if self.descriptor_count >= MAX_IOMMUS {
            return Err(AdapterError::IommuAuthorityCapacityExceeded);
        }
        self.descriptors[self.descriptor_count] = Some(descriptor);
        self.descriptor_count = self
            .descriptor_count
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    /// Looks up a descriptor by physical locator.
    pub fn find_by_locator(
        &self,
        locator: IommuPhysicalLocator,
    ) -> Option<&IommuSemanticDescriptor> {
        for i in 0..self.descriptor_count {
            if let Some(ref d) = self.descriptors[i]
                && d.locator() == locator
            {
                return Some(d);
            }
        }
        None
    }

    /// Looks up a descriptor by stable unit id.
    pub fn find_by_unit_id(&self, unit_id: u32) -> Option<&IommuSemanticDescriptor> {
        for i in 0..self.descriptor_count {
            if let Some(ref d) = self.descriptors[i]
                && d.unit_id() == unit_id
            {
                return Some(d);
            }
        }
        None
    }

    /// Iterates live descriptors in insertion order.
    pub fn iter(&self) -> impl Clone + FusedIterator<Item = &IommuSemanticDescriptor> {
        self.descriptors[..self.descriptor_count]
            .iter()
            .filter_map(|slot| slot.as_ref())
    }
}

// ---------------------------------------------------------------------------
// Emission helpers
// ---------------------------------------------------------------------------

/// Builds an [`IommuUnitNode`] by copying payload fields from an authority descriptor.
pub(crate) fn iommu_node_from_authority(
    descriptor: &IommuSemanticDescriptor,
    provenance: Provenance,
) -> IommuUnitNode {
    IommuUnitNode {
        unit_id: descriptor.unit_id(),
        input_address_width: descriptor.input_address_width(),
        output_address_width: descriptor.output_address_width(),
        coherency: descriptor.coherency(),
        interrupt_remapping: descriptor.interrupt_remapping(),
        page_size_mask: descriptor.page_size_mask(),
        provenance,
    }
}

/// Emits an IOMMU unit from an authority descriptor with firmware evidence.
///
/// Steps:
/// 1. obtain authority (caller-supplied descriptor)
/// 2. build node payload
/// 3. add to fragment builder
/// 4. record node delta
/// 5. emit `DescribedByFirmware`
pub(crate) fn emit_iommu_unit<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
>(
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    descriptor: &IommuSemanticDescriptor,
    firmware_origin: SemanticSourceObjectOrigin,
    firmware_tag: u32,
    adapter_report: &mut AdapterReport,
) -> Result<(FragmentNodeId, FragmentNodeId, SemanticSourceObjectId)> {
    let (fw_handle, fw_obj) = crate::platform::adapters::semantic::emit_firmware_node(
        builder,
        objects,
        firmware_origin,
        firmware_tag,
        adapter_report,
    )?;
    let provenance = provenance_for(objects.source(), objects.source_instance(), fw_obj);
    let node = iommu_node_from_authority(descriptor, provenance);
    let platform = PlatformNode::Iommu(node);
    let before = builder.node_count();
    let handle = builder.add_node(platform)?;
    let after = builder.node_count();
    record_node_delta(before, after, adapter_report)?;
    emit_described_by_firmware(builder, handle, fw_handle, adapter_report)?;
    Ok((handle, fw_handle, fw_obj))
}

/// Emits a PCI host bus node with firmware evidence.
/// Argument count reflects coordinated multi-buffer emission without heap.
#[allow(clippy::too_many_arguments)] // coordinated multi-buffer emission path
pub(crate) fn emit_pci_host_bus<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
>(
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    segment: u16,
    layout: PciConfigLayout,
    bus_start: u8,
    bus_end: u8,
    firmware_handle: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    adapter_report: &mut AdapterReport,
) -> Result<FragmentNodeId> {
    let provenance = provenance_for(objects.source(), objects.source_instance(), source_object);
    let bus = pci_host_bus_node(segment, layout, bus_start, bus_end, provenance)?;
    let platform = PlatformNode::Bus(bus);
    let before = builder.node_count();
    let handle = builder.add_node(platform)?;
    let after = builder.node_count();
    record_node_delta(before, after, adapter_report)?;
    emit_described_by_firmware(builder, handle, firmware_handle, adapter_report)?;
    Ok(handle)
}

/// Emits `subject ManagedByIommu iommu` (singular; exact duplicates reuse).
pub(crate) fn emit_managed_by_iommu<const MAX_NODES: usize, const MAX_RELATIONS: usize>(
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    subject: FragmentNodeId,
    iommu: FragmentNodeId,
    report: &mut AdapterReport,
) -> Result<()> {
    add_relation_checked(
        builder,
        FragmentRelation {
            kind: AdapterRelationKind::IommuManager,
            source: FragmentEndpoint::Local(subject),
            target: FragmentEndpoint::Local(iommu),
        },
        report,
    )
}

/// Inclusive bus count for a closed `[start, end]` range.
pub(crate) fn pci_bus_count(bus_start: u8, bus_end: u8) -> Result<u32> {
    if bus_start > bus_end {
        return Err(AdapterError::InvalidPciBusRange {
            segment: 0,
            start: bus_start,
            end: bus_end,
        });
    }
    u32::from(bus_end)
        .checked_sub(u32::from(bus_start))
        .and_then(|d| d.checked_add(1))
        .ok_or(AdapterError::OffsetOverflow)
}

/// ECAM size for a closed bus range: `bus_count × 1 MiB`.
pub(crate) fn ecam_size(bus_start: u8, bus_end: u8) -> Result<u64> {
    let count = pci_bus_count(bus_start, bus_end)?;
    PciConfigLayout::Ecam
        .min_config_size(count)
        .ok_or(AdapterError::PciConfigRangeOverflow)
}

/// First RID (inclusive) for a PCI host bus range: `bus_start << 8`.
pub(crate) fn pci_host_first_rid(bus_start: u8) -> u32 {
    u32::from(bus_start) << 8
}

/// Exclusive end RID for a PCI host bus range: `(bus_end + 1) << 8`.
///
/// When `bus_end == 255`, the exclusive end is `0x1_0000`.
pub(crate) fn pci_host_end_rid_exclusive(bus_end: u8) -> Result<u32> {
    let next_bus = u32::from(bus_end)
        .checked_add(1)
        .ok_or(AdapterError::OffsetOverflow)?;
    next_bus.checked_shl(8).ok_or(AdapterError::OffsetOverflow)
}

/// Two half-open ranges `[a0, a1)` and `[b0, b1)` overlap.
pub(crate) fn ranges_overlap(a0: u64, a1: u64, b0: u64, b1: u64) -> bool {
    a0 < b1 && b0 < a1
}

/// Two closed bus ranges overlap on the same segment.
pub(crate) fn bus_ranges_overlap(a_start: u8, a_end: u8, b_start: u8, b_end: u8) -> bool {
    a_start <= b_end && b_start <= a_end
}
