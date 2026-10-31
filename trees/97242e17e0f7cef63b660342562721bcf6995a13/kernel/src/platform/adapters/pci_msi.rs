//! Stable PCI MSI/MSI-X routing authority contracts (P2-R9).
//!
//! Provides source-independent:
//! - MSI domain physical locators and semantic authority maps;
//! - MSI interrupt-domain node payload helpers;
//! - source-object map seeding for prepared R5–R8 outputs;
//! - shared reports and device-selection helpers.
//!
//! Does **not** enable MSI/MSI-X, program Message Address/Data, configure ITS,
//! IMSIC, or x86 interrupt-remapping tables, choose vectors, or write PCI config.

use core::iter::FusedIterator;

use crate::platform::attributes::{DeviceCapabilities, InterruptDomainClass};
use crate::platform::node::{DeviceNode, InterruptDomainNode};
use crate::platform::{
    FirmwareSource, PlatformError, PlatformGraph, PlatformNode, Provenance, SemanticKey,
};

use crate::platform::adapters::contract::{AdapterOutput, AdapterReport};
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::FragmentId;
use crate::platform::adapters::pci_config::PciLocation;
use crate::platform::adapters::pci_dma::IommuPhysicalLocator;
use crate::platform::adapters::semantic::{
    SemanticAdapterOutput, SemanticSourceObjectMap, checked_inc, validate_semantic_output,
};

// ---------------------------------------------------------------------------
// Domain ID namespaces (caller-assigned; not derived from firmware ordinals)
// ---------------------------------------------------------------------------

/// Base of the x86 MSI domain-id namespace (`0x1200_0000..=0x12FF_FFFF`).
pub const X86_MSI_DOMAIN_ID_BASE: u32 = 0x1200_0000;

/// Base of the Arm MSI domain-id namespace (`0x2200_0000..=0x22FF_FFFF`).
pub const ARM_MSI_DOMAIN_ID_BASE: u32 = 0x2200_0000;

/// Base of the RISC-V MSI domain-id namespace (`0x3200_0000..=0x32FF_FFFF`).
pub const RISCV_MSI_DOMAIN_ID_BASE: u32 = 0x3200_0000;

const X86_MSI_DOMAIN_ID_END: u32 = 0x12FF_FFFF;
const ARM_MSI_DOMAIN_ID_END: u32 = 0x22FF_FFFF;
const RISCV_MSI_DOMAIN_ID_END: u32 = 0x32FF_FFFF;

// ---------------------------------------------------------------------------
// Mode
// ---------------------------------------------------------------------------

/// Selects whether foundational PCI MSI routing is decoded.
///
/// There is intentionally no [`Default`] implementation: callers must choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciMsiRoutingMode {
    /// Empty valid output; no MADT ITS / IORT / msi-map / remapping consultation.
    Disabled,
    /// Foundational MSI domain discovery and Device route resolution.
    Foundational,
}

// ---------------------------------------------------------------------------
// Physical locator (source-independent)
// ---------------------------------------------------------------------------

/// Physical locator that uniquely identifies an MSI routing domain across sources.
///
/// Does **not** include ACPI ordinals, DT offsets/phandles, ITS IDs, IOMMU
/// ordinals, source-object IDs, or insertion order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MsiDomainPhysicalLocator {
    /// Arm GICv3 ITS register base.
    ArmGicIts {
        /// Physical base of the ITS register page.
        register_base: u64,
    },
    /// RISC-V IMSIC register base (supervisor delivery group).
    RiscVImsic {
        /// Physical base of the IMSIC register group.
        register_base: u64,
    },
    /// x86 interrupt remapping unit keyed by the owning IOMMU physical locator.
    X86InterruptRemapping {
        /// Physical locator of the VT-d / AMD-Vi unit providing remapping.
        iommu: IommuPhysicalLocator,
    },
}

impl MsiDomainPhysicalLocator {
    /// Register base carried by Arm/RISC-V variants, or the IOMMU register base for x86.
    pub const fn register_base(self) -> u64 {
        match self {
            MsiDomainPhysicalLocator::ArmGicIts { register_base }
            | MsiDomainPhysicalLocator::RiscVImsic { register_base } => register_base,
            MsiDomainPhysicalLocator::X86InterruptRemapping { iommu } => iommu.register_base(),
        }
    }
}

// ---------------------------------------------------------------------------
// Semantic descriptor
// ---------------------------------------------------------------------------

/// Source-independent semantic payload for one MSI routing domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MsiDomainSemanticDescriptor {
    locator: MsiDomainPhysicalLocator,
    domain_id: u32,
}

impl MsiDomainSemanticDescriptor {
    /// Validates and constructs a descriptor.
    ///
    /// Rules:
    /// - `register_base != 0` (including x86 IOMMU base)
    /// - domain id in the architecture namespace matching the locator
    pub fn try_new(locator: MsiDomainPhysicalLocator, domain_id: u32) -> Result<Self> {
        if locator.register_base() == 0 {
            return Err(AdapterError::InvalidMsiDomainSemanticDescriptor);
        }
        let ok = match locator {
            MsiDomainPhysicalLocator::ArmGicIts { .. } => {
                (ARM_MSI_DOMAIN_ID_BASE..=ARM_MSI_DOMAIN_ID_END).contains(&domain_id)
            }
            MsiDomainPhysicalLocator::RiscVImsic { .. } => {
                (RISCV_MSI_DOMAIN_ID_BASE..=RISCV_MSI_DOMAIN_ID_END).contains(&domain_id)
            }
            MsiDomainPhysicalLocator::X86InterruptRemapping { .. } => {
                (X86_MSI_DOMAIN_ID_BASE..=X86_MSI_DOMAIN_ID_END).contains(&domain_id)
            }
        };
        if !ok {
            return Err(AdapterError::InvalidMsiDomainSemanticDescriptor);
        }
        Ok(MsiDomainSemanticDescriptor { locator, domain_id })
    }

    /// Physical locator of this MSI domain.
    pub const fn locator(&self) -> MsiDomainPhysicalLocator {
        self.locator
    }

    /// Stable domain identity assigned by the authority map caller.
    pub const fn domain_id(&self) -> u32 {
        self.domain_id
    }
}

// ---------------------------------------------------------------------------
// Authority map
// ---------------------------------------------------------------------------

/// Fixed-capacity, heap-free map from MSI locators / domain ids to descriptors.
///
/// Insertion is transactional. There is intentionally no [`Default`].
pub struct MsiDomainSemanticAuthorityMap<const MAX_DOMAINS: usize> {
    descriptors: [Option<MsiDomainSemanticDescriptor>; MAX_DOMAINS],
    descriptor_count: usize,
}

impl<const MAX_DOMAINS: usize> MsiDomainSemanticAuthorityMap<MAX_DOMAINS> {
    /// Creates an empty authority map.
    pub fn try_new() -> Result<Self> {
        Ok(MsiDomainSemanticAuthorityMap {
            descriptors: [None; MAX_DOMAINS],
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
    pub fn try_insert(&mut self, descriptor: MsiDomainSemanticDescriptor) -> Result<()> {
        for i in 0..self.descriptor_count {
            if let Some(existing) = self.descriptors[i] {
                if existing.locator() == descriptor.locator() {
                    return Err(AdapterError::DuplicateMsiDomainAuthorityLocator {
                        locator: descriptor.locator(),
                    });
                }
                if existing.domain_id() == descriptor.domain_id() {
                    return Err(AdapterError::DuplicateMsiDomainAuthorityId {
                        domain_id: descriptor.domain_id(),
                    });
                }
            }
        }
        if self.descriptor_count >= MAX_DOMAINS {
            return Err(AdapterError::MsiDomainAuthorityCapacityExceeded);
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
        locator: MsiDomainPhysicalLocator,
    ) -> Option<&MsiDomainSemanticDescriptor> {
        for i in 0..self.descriptor_count {
            if let Some(ref d) = self.descriptors[i]
                && d.locator() == locator
            {
                return Some(d);
            }
        }
        None
    }

    /// Looks up a descriptor by stable domain id.
    pub fn find_by_domain_id(&self, domain_id: u32) -> Option<&MsiDomainSemanticDescriptor> {
        for i in 0..self.descriptor_count {
            if let Some(ref d) = self.descriptors[i]
                && d.domain_id() == domain_id
            {
                return Some(d);
            }
        }
        None
    }

    /// Iterates live descriptors in insertion order.
    pub fn iter(&self) -> impl Clone + FusedIterator<Item = &MsiDomainSemanticDescriptor> {
        self.descriptors[..self.descriptor_count]
            .iter()
            .filter_map(|slot| slot.as_ref())
    }
}

// ---------------------------------------------------------------------------
// InterruptDomainNode helper
// ---------------------------------------------------------------------------

/// Builds a foundational MSI [`InterruptDomainNode`] from an authority descriptor.
///
/// Fixed payload: edge-only, no level/polarity claims, `msi_capable = true`.
///
/// Consumed by ACPI/DT MSI decoders (P2-R9).
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) fn msi_interrupt_domain_node(
    descriptor: &MsiDomainSemanticDescriptor,
    provenance: Provenance,
) -> InterruptDomainNode {
    InterruptDomainNode {
        domain_id: descriptor.domain_id(),
        class: InterruptDomainClass::Msi,
        supports_edge: true,
        supports_level: false,
        supports_active_high: false,
        supports_active_low: false,
        msi_capable: true,
        provenance,
    }
}

// ---------------------------------------------------------------------------
// Source-object map seeding
// ---------------------------------------------------------------------------

/// Seeds a destination source-object map from a prepared R5–R8 map.
///
/// Contract:
/// 1. copy source + source instance
/// 2. preserve each id and origin in assignment order
/// 3. maintain density (no renumbering)
/// 4. `DEST_MAX >= source.len()`
/// 5. failure is transactional (no partial map exposed)
pub fn try_seed_source_object_map<const SOURCE_MAX: usize, const DEST_MAX: usize>(
    source: &SemanticSourceObjectMap<SOURCE_MAX>,
) -> Result<SemanticSourceObjectMap<DEST_MAX>> {
    if source.len() > DEST_MAX {
        return Err(AdapterError::SemanticSourceObjectSeedCapacityExceeded);
    }
    let mut dest =
        SemanticSourceObjectMap::<DEST_MAX>::try_new(source.source(), source.source_instance())?;
    for binding in source.iter() {
        let assigned = dest.intern(binding.origin())?;
        if assigned.value() != binding.id().value() {
            // Dense sequential assignment must preserve prepared ids.
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
    }
    Ok(dest)
}

// ---------------------------------------------------------------------------
// Output + report
// ---------------------------------------------------------------------------

/// Semantic adapter output for a PCI MSI routing decode.
pub type PciMsiSemanticOutput<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
> = SemanticAdapterOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, PciMsiSemanticReport>;

/// Decoder report for a successful PCI MSI routing run.
///
/// All increments use checked arithmetic (overflow-checked counter bumps).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PciMsiSemanticReport {
    /// PCI DeviceNodes considered from the base graph.
    pub pci_devices_considered: u32,
    /// Devices with MSI and/or MSI-X capability bits.
    pub msi_capable_devices: u32,
    /// Devices without MSI/MSI-X (not errors).
    pub msi_incapable_devices: u32,

    /// MSI controllers observed in firmware topology.
    pub msi_controllers_observed: u32,
    /// MSI InterruptDomainNodes newly emitted.
    pub msi_domains_emitted: u32,
    /// MSI domains that reused an existing graph node / fragment slot.
    pub msi_domains_reused: u32,

    /// Structural routing records observed.
    pub routing_records_observed: u32,
    /// Structural records with supported routing semantics.
    pub routing_records_supported: u32,
    /// Structural records deferred.
    pub routing_records_deferred: u32,

    /// MSI-capable devices that obtained a unique MSI domain route.
    pub devices_routed: u32,
    /// MSI-capable devices with no applicable mapping.
    pub devices_unmapped: u32,
    /// MSI-capable devices deferred (unsupported / incomplete path).
    pub devices_deferred: u32,

    /// `ServedByInterruptDomain` relations newly inserted.
    pub served_by_relations_emitted: u32,
    /// `ServedByInterruptDomain` relations reused.
    pub served_by_relations_reused: u32,

    /// Domain → controller firmware evidence relations.
    pub controller_evidence_relations: u32,
    /// Device → mapping firmware evidence relations.
    pub mapping_evidence_relations: u32,

    /// Multi-ITS / multi-controller groups deferred without selection.
    pub multi_controller_groups_deferred: u32,

    /// x86 remapping units observed (DRHD/IVHD with device coverage).
    pub x86_remapping_units_observed: u32,
    /// x86 remapping units accepted as MSI domains.
    pub x86_remapping_units_supported: u32,

    /// Conflicting route assignments detected before emission.
    pub conflicting_routes: u32,

    /// Unique Device→domain assignments staged before emission.
    pub route_assignments_staged: u32,
    /// Distinct mapping evidence candidates staged before emission.
    pub route_evidence_candidates_staged: u32,
    /// Device→Firmware mapping evidence relations newly inserted.
    pub route_evidence_relations_emitted: u32,
    /// Device→Firmware mapping evidence relations reused.
    pub route_evidence_relations_reused: u32,
}

impl PciMsiSemanticReport {
    /// Increments a report counter with overflow checking.
    #[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
    pub(crate) fn bump(counter: &mut u32) -> Result<()> {
        checked_inc(counter)
    }
}

// ---------------------------------------------------------------------------
// Assignment / evidence candidates (R9D)
// ---------------------------------------------------------------------------

/// One unique Device → MSI domain assignment staged before emission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) struct MsiRouteAssignmentCandidate {
    pub location: PciLocation,
    pub device_key: SemanticKey,
    pub domain_id: u32,
}

/// One Device → mapping-firmware evidence candidate staged before emission.
///
/// Multiple distinct origins for the same Device+domain produce one assignment
/// and N evidence relations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) struct MsiRouteEvidenceCandidate {
    pub location: PciLocation,
    pub domain_id: u32,
    pub origin: crate::platform::adapters::semantic::SemanticSourceObjectOrigin,
}

/// Stages a unique Device→domain assignment; conflicting domains are rejected.
#[allow(clippy::needless_range_loop)] // fixed Option[] assignment slots
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) fn push_msi_assignment<const MAX: usize>(
    slots: &mut [Option<MsiRouteAssignmentCandidate>; MAX],
    count: &mut usize,
    candidate: MsiRouteAssignmentCandidate,
    report: &mut PciMsiSemanticReport,
) -> Result<()> {
    for i in 0..*count {
        if let Some(ex) = slots[i]
            && ex.location == candidate.location
        {
            if ex.domain_id == candidate.domain_id {
                return Ok(());
            }
            PciMsiSemanticReport::bump(&mut report.conflicting_routes)?;
            return Err(AdapterError::ConflictingPciMsiRoute {
                location: candidate.location,
                first_domain_id: ex.domain_id,
                second_domain_id: candidate.domain_id,
            });
        }
    }
    if *count >= MAX {
        return Err(AdapterError::MsiRoutingCandidateCapacityExceeded);
    }
    slots[*count] = Some(candidate);
    *count = count.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
    PciMsiSemanticReport::bump(&mut report.route_assignments_staged)?;
    Ok(())
}

/// Stages a distinct mapping evidence origin for a Device→domain assignment.
#[allow(clippy::needless_range_loop)] // fixed Option[] evidence slots
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) fn push_msi_evidence<const MAX: usize>(
    slots: &mut [Option<MsiRouteEvidenceCandidate>; MAX],
    count: &mut usize,
    candidate: MsiRouteEvidenceCandidate,
    report: &mut PciMsiSemanticReport,
) -> Result<()> {
    for i in 0..*count {
        if let Some(ex) = slots[i]
            && ex.location == candidate.location
            && ex.domain_id == candidate.domain_id
            && ex.origin == candidate.origin
        {
            return Ok(());
        }
    }
    if *count >= MAX {
        return Err(AdapterError::MsiRoutingCandidateCapacityExceeded);
    }
    slots[*count] = Some(candidate);
    *count = count.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
    PciMsiSemanticReport::bump(&mut report.route_evidence_candidates_staged)?;
    Ok(())
}

/// Stages assignment + evidence for one resolved Device→domain route.
#[allow(clippy::too_many_arguments)] // dual assignment/evidence buffers + origin fields
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) fn push_msi_route<const MAX_A: usize, const MAX_E: usize>(
    assignments: &mut [Option<MsiRouteAssignmentCandidate>; MAX_A],
    assignment_count: &mut usize,
    evidence: &mut [Option<MsiRouteEvidenceCandidate>; MAX_E],
    evidence_count: &mut usize,
    location: PciLocation,
    device_key: SemanticKey,
    domain_id: u32,
    origin: crate::platform::adapters::semantic::SemanticSourceObjectOrigin,
    report: &mut PciMsiSemanticReport,
) -> Result<()> {
    push_msi_assignment(
        assignments,
        assignment_count,
        MsiRouteAssignmentCandidate {
            location,
            device_key,
            domain_id,
        },
        report,
    )?;
    push_msi_evidence(
        evidence,
        evidence_count,
        MsiRouteEvidenceCandidate {
            location,
            domain_id,
            origin,
        },
        report,
    )
}

/// Sorts evidence candidates by BDF, domain ID, then origin for deterministic emission.
#[allow(clippy::needless_range_loop)] // fixed Option[] evidence sort indices
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) fn sort_msi_evidence_order<const MAX: usize>(
    evidence: &[Option<MsiRouteEvidenceCandidate>; MAX],
    evidence_count: usize,
    order: &mut [usize; MAX],
) -> Result<()> {
    for i in 0..evidence_count {
        order[i] = i;
    }
    for i in 1..evidence_count {
        let mut j = i;
        while j > 0 {
            let a = evidence[order[j - 1]].ok_or(AdapterError::InvalidEncoding)?;
            let b = evidence[order[j]].ok_or(AdapterError::InvalidEncoding)?;
            let ka = (
                a.location.segment(),
                a.location.bus(),
                a.location.device(),
                a.location.function(),
                a.domain_id,
                a.origin,
            );
            let kb = (
                b.location.segment(),
                b.location.bus(),
                b.location.device(),
                b.location.function(),
                b.domain_id,
                b.origin,
            );
            if kb < ka {
                order.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Device selection
// ---------------------------------------------------------------------------

/// One MSI-capable PCI device collected from the base graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) struct MsiCapablePciDevice {
    pub location: PciLocation,
    pub semantic_key: SemanticKey,
    pub has_msi: bool,
    pub has_msix: bool,
}

/// Collects PCI devices that carry MSI and/or MSI-X, sorted by BDF.
///
/// Devices without MSI/MSI-X are counted in `incapable` but not returned.
/// Capacity errors use [`AdapterError::PciMsiDeviceCapacityExceeded`].
#[allow(clippy::needless_range_loop)]
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) fn collect_msi_capable_pci_devices<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_DEVICES: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    considered: &mut u32,
    capable: &mut u32,
    incapable: &mut u32,
) -> Result<([Option<MsiCapablePciDevice>; MAX_DEVICES], usize)> {
    let mut out: [Option<MsiCapablePciDevice>; MAX_DEVICES] = [None; MAX_DEVICES];
    let mut count = 0usize;

    for (_id, node) in base.iter_nodes() {
        let PlatformNode::Device(dev) = node else {
            continue;
        };
        let Some(location) = location_from_device(dev) else {
            continue;
        };
        PciMsiSemanticReport::bump(considered)?;
        let has_msi = dev.capabilities.contains(DeviceCapabilities::MSI);
        let has_msix = dev.capabilities.contains(DeviceCapabilities::MSIX);
        if !has_msi && !has_msix {
            PciMsiSemanticReport::bump(incapable)?;
            continue;
        }
        PciMsiSemanticReport::bump(capable)?;
        let entry = MsiCapablePciDevice {
            location,
            semantic_key: node.semantic_key(),
            has_msi,
            has_msix,
        };
        // Dedup by BDF.
        let mut already = false;
        for i in 0..count {
            if let Some(existing) = out[i]
                && existing.location == location
            {
                if existing.semantic_key != entry.semantic_key {
                    return Err(AdapterError::Model(PlatformError::InconsistentModel));
                }
                already = true;
                break;
            }
        }
        if already {
            continue;
        }
        if count >= MAX_DEVICES {
            return Err(AdapterError::PciMsiDeviceCapacityExceeded);
        }
        out[count] = Some(entry);
        count = count.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
    }

    // Insertion-sort by BDF.
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let (a, b) = match (out[j - 1], out[j]) {
                (Some(x), Some(y)) => (x, y),
                _ => break,
            };
            let ka = (
                a.location.segment(),
                a.location.bus(),
                a.location.device(),
                a.location.function(),
            );
            let kb = (
                b.location.segment(),
                b.location.bus(),
                b.location.device(),
                b.location.function(),
            );
            if kb < ka {
                out.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }

    Ok((out, count))
}

#[allow(dead_code)] // used with collect_msi_capable_pci_devices
fn location_from_device(dev: &DeviceNode) -> Option<PciLocation> {
    match dev.locator {
        crate::platform::attributes::DeviceLocator::Pci {
            segment,
            bus,
            device,
            function,
        } => PciLocation::try_new(segment, bus, device, function).ok(),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Empty / disabled output
// ---------------------------------------------------------------------------

/// Builds an empty successful MSI semantic output (Disabled / zero work).
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) fn empty_msi_output<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
>(
    fragment_id: FragmentId,
    source: FirmwareSource,
    source_instance: u32,
    report: PciMsiSemanticReport,
) -> Result<PciMsiSemanticOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS>> {
    let builder = crate::platform::adapters::fragment::AdapterFragmentBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(
        fragment_id,
        source,
        source_instance,
    )?;
    let objects = SemanticSourceObjectMap::<MAX_OBJECTS>::try_new(source, source_instance)?;
    let adapter_report = AdapterReport::default();
    let fragment = builder.finalize()?;
    validate_semantic_output(&fragment, &adapter_report, &objects)?;
    Ok(SemanticAdapterOutput::new(
        AdapterOutput::new(fragment, adapter_report),
        objects,
        report,
    ))
}

/// True when a device capability mask includes MSI and/or MSI-X.
#[allow(dead_code)] // used by acpi_pci_msi / dtb_pci_msi
pub(crate) fn device_is_msi_capable(caps: DeviceCapabilities) -> bool {
    caps.contains(DeviceCapabilities::MSI) || caps.contains(DeviceCapabilities::MSIX)
}

// ---------------------------------------------------------------------------
// Specialized MSI composition wrapper
// ---------------------------------------------------------------------------

use crate::platform::adapters::composition::{
    CompositionConflictPolicy, FragmentCompositionInput, FragmentCompositionOutput,
    compose_fragments,
};
use crate::platform::GraphId;

/// Compose MSI fragments then reject incompatible multi-MSI-domain assignments.
///
/// Non-MSI interrupt domains remain allowed. Two distinct MSI domains for the
/// same PCI Device yield [AdapterError::CrossSourcePciMsiRouteConflict].
#[allow(clippy::too_many_arguments)]
pub fn compose_pci_msi_fragments<
    const BASE_NODES: usize,
    const BASE_RELATIONS: usize,
    const FRAGMENT_NODES: usize,
    const FRAGMENT_RELATIONS: usize,
    const OUTPUT_NODES: usize,
    const OUTPUT_RELATIONS: usize,
    const MAX_FRAGMENTS: usize,
>(
    base: &PlatformGraph<BASE_NODES, BASE_RELATIONS>,
    inputs: &[FragmentCompositionInput<'_, FRAGMENT_NODES, FRAGMENT_RELATIONS>],
    destination_graph_id: GraphId,
    policy: CompositionConflictPolicy,
) -> Result<FragmentCompositionOutput<OUTPUT_NODES, OUTPUT_RELATIONS, MAX_FRAGMENTS, FRAGMENT_NODES>>
{
    let composed = compose_fragments::<
        BASE_NODES,
        BASE_RELATIONS,
        FRAGMENT_NODES,
        FRAGMENT_RELATIONS,
        OUTPUT_NODES,
        OUTPUT_RELATIONS,
        MAX_FRAGMENTS,
    >(base, inputs, destination_graph_id, policy)?;
    validate_single_msi_domain_per_device(composed.graph())?;
    Ok(composed)
}

fn validate_single_msi_domain_per_device<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
) -> Result<()> {
    use crate::platform::{PlatformNode, RelationKind};
    // Collect PCI devices
    for (dev_id, node) in graph.iter_nodes() {
        let PlatformNode::Device(dev) = node else {
            continue;
        };
        let crate::platform::attributes::DeviceLocator::Pci {
            segment,
            bus,
            device,
            function,
        } = dev.locator
        else {
            continue;
        };
        let location = crate::platform::adapters::pci_config::PciLocation::try_new(segment, bus, device, function)
            .map_err(|_| AdapterError::InvalidEncoding)?;
        let mut first_msi: Option<u32> = None;
        for rel in graph.iter_relations() {
            if rel.kind != RelationKind::ServedByInterruptDomain {
                continue;
            }
            if rel.source != dev_id {
                continue;
            }
            let target = graph.get_node(rel.target).map_err(AdapterError::Model)?;
            let PlatformNode::InterruptDomain(dom) = target else {
                continue;
            };
            if dom.class != InterruptDomainClass::Msi {
                continue;
            }
            match first_msi {
                None => first_msi = Some(dom.domain_id),
                Some(prev) if prev == dom.domain_id => {}
                Some(prev) => {
                    return Err(AdapterError::CrossSourcePciMsiRouteConflict {
                        location,
                        first_domain_id: prev,
                        second_domain_id: dom.domain_id,
                    });
                }
            }
        }
    }
    Ok(())
}
