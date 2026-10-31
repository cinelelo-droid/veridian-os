//! Per-device PCI IOMMU routing contracts (P2-R8-A).
//!
//! Resolvers emit **relation-only** fragments: zero local nodes, zero source
//! objects, and only external `SemanticKey` relations between DeviceNodes and
//! IOMMU/Firmware evidence already present in R6/R7 graphs.
//!
//! Does **not** configure IOMMU hardware, create page tables, or enable ATS/PRI/PASID.

use crate::platform::attributes::BusClass;
use crate::platform::node::DeviceNode;
use crate::platform::{
    FirmwareSource, PlatformError, PlatformGraph, PlatformNode, RelationKind, SemanticKey,
};

use crate::platform::adapters::contract::{AdapterOutput, AdapterReport};
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{
    AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId, FragmentRelation,
};
use crate::platform::adapters::pci_config::PciLocation;
use crate::platform::adapters::pci_dma::pci_host_bus_range;
use crate::platform::adapters::semantic::{
    SemanticAdapterOutput, SemanticSourceObjectMap, SemanticSourceObjectOrigin, checked_inc,
    validate_semantic_output,
};

// ---------------------------------------------------------------------------
// Output type alias
// ---------------------------------------------------------------------------

/// Relation-only PCI device routing output (`MAX_NODES = 0`, `MAX_OBJECTS = 0`).
pub type PciDeviceRoutingOutput<const MAX_RELATIONS: usize> =
    SemanticAdapterOutput<0, MAX_RELATIONS, 0, PciDeviceRoutingReport>;

// ---------------------------------------------------------------------------
// Mode
// ---------------------------------------------------------------------------

/// Selects whether per-device PCI IOMMU routes are resolved.
///
/// There is intentionally no [`Default`] implementation: callers must choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciDeviceRoutingMode {
    /// Return an empty valid relation-only fragment without consulting topology.
    Disabled,
    /// Resolve routes only for DeviceNodes already present on the base graph.
    ResolveKnownDevices,
}

// ---------------------------------------------------------------------------
// Requester ID
// ---------------------------------------------------------------------------

/// PCI Requester ID (`Bus:Device.Function` packed into 16 bits).
///
/// Encoding:
/// - bits 15..8 = bus
/// - bits 7..3  = device
/// - bits 2..0  = function
///
/// Segment is **not** part of the 16-bit value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PciRequesterId(u16);

impl PciRequesterId {
    /// Constructs a requester ID from a validated [`PciLocation`].
    pub const fn from_location(location: PciLocation) -> Self {
        let bus = location.bus() as u16;
        let device = location.device() as u16;
        let function = location.function() as u16;
        PciRequesterId((bus << 8) | (device << 3) | function)
    }

    /// Raw 16-bit requester ID.
    pub const fn value(self) -> u16 {
        self.0
    }

    /// Bus number (bits 15..8).
    pub const fn bus(self) -> u8 {
        (self.0 >> 8) as u8
    }

    /// Device number (bits 7..3).
    pub const fn device(self) -> u8 {
        ((self.0 >> 3) & 0x1F) as u8
    }

    /// Function number (bits 2..0).
    pub const fn function(self) -> u8 {
        (self.0 & 0x7) as u8
    }
}

// ---------------------------------------------------------------------------
// Evidence reference
// ---------------------------------------------------------------------------

/// External reference to a firmware evidence node already present in an R6 graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PciRoutingEvidenceRef {
    source: FirmwareSource,
    source_instance: u32,
    source_object: u64,
}

impl PciRoutingEvidenceRef {
    /// Constructs an evidence reference.
    ///
    /// Rejects `source_object = 0` (reserved invalid identity).
    pub const fn try_new(
        source: FirmwareSource,
        source_instance: u32,
        source_object: u64,
    ) -> core::result::Result<Self, AdapterError> {
        if source_object == 0 {
            return Err(AdapterError::InvalidSemanticSourceObjectId);
        }
        Ok(PciRoutingEvidenceRef {
            source,
            source_instance,
            source_object,
        })
    }

    /// Firmware source kind.
    pub const fn source(self) -> FirmwareSource {
        self.source
    }

    /// Source instance.
    pub const fn source_instance(self) -> u32 {
        self.source_instance
    }

    /// Dense semantic source-object identity.
    pub const fn source_object(self) -> u64 {
        self.source_object
    }

    /// Semantic key of the referenced firmware evidence node.
    pub const fn semantic_key(self) -> SemanticKey {
        SemanticKey::Firmware {
            source: self.source,
            source_instance: self.source_instance,
            source_object: self.source_object,
        }
    }
}

// ---------------------------------------------------------------------------
// Internal candidate
// ---------------------------------------------------------------------------

/// One resolved Device → IOMMU route before emission.
#[derive(Clone, Copy)]
pub(crate) struct PciDeviceRouteCandidate {
    pub location: PciLocation,
    pub device_key: SemanticKey,
    pub iommu_unit_id: u32,
    pub iommu_key: SemanticKey,
    pub evidence: PciRoutingEvidenceRef,
}

impl PciDeviceRouteCandidate {
    /// Deterministic total order for candidate staging (not NodeId / table ordinal).
    pub(crate) fn sort_key(self) -> (u16, u8, u8, u8, u32, u8, u32, u64) {
        (
            self.location.segment(),
            self.location.bus(),
            self.location.device(),
            self.location.function(),
            self.iommu_unit_id,
            firmware_source_ord(self.evidence.source()),
            self.evidence.source_instance(),
            self.evidence.source_object(),
        )
    }
}

const fn firmware_source_ord(source: FirmwareSource) -> u8 {
    match source {
        FirmwareSource::Acpi => 0,
        FirmwareSource::DeviceTree => 1,
        FirmwareSource::Uefi => 2,
        FirmwareSource::Sbi => 3,
        FirmwareSource::CpuDiscovery => 4,
        FirmwareSource::PciEnumeration => 5,
        FirmwareSource::Hypervisor => 6,
        FirmwareSource::Synthetic => 7,
        FirmwareSource::Unknown(_) => 8,
    }
}

// ---------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------

/// Decoder report for a successful per-device PCI IOMMU routing run.
///
/// Counter semantics (must stay independent of emission order and lookup
/// short-circuit):
/// - `routing_records_observed` — physical/structural records in the source
/// - `routing_records_supported` — structural records whose syntax/semantics
///   are supported
/// - `routing_records_deferred` — structural records preserved but not
///   promoted semantically
/// - `routing_candidates_staged` — normalized mappings comparable with Devices
/// - `device_route_evaluations` — `device_count × routing_candidates_staged`
///   (checked arithmetic; not incremented inside resolution loops)
/// - `devices_resolved` / `devices_unmapped` / `devices_deferred` — final
///   per-Device outcomes
///
/// On a successful decode:
/// `observed == supported + deferred` and
/// `routing_candidates_staged <= supported` and
/// `resolved + unmapped + deferred == pci_devices_considered`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PciDeviceRoutingReport {
    /// PCI DeviceNodes considered from the base graph.
    pub pci_devices_considered: u32,

    /// Physical/structural firmware routing records observed (staged once).
    pub routing_records_observed: u32,
    /// Structural records with supported ownership semantics.
    pub routing_records_supported: u32,
    /// Structural records deferred (unsupported / incomplete).
    pub routing_records_deferred: u32,

    /// Normalized mappings that can be compared with Devices.
    pub routing_candidates_staged: u32,

    /// Deterministic Device × candidate evaluation count
    /// (`device_count × routing_candidates_staged`).
    pub device_route_evaluations: u32,

    /// Devices that obtained a unique IOMMU unit.
    pub devices_resolved: u32,
    /// Devices with no applicable mapping.
    pub devices_unmapped: u32,
    /// Devices deferred (partial topology / unsupported path).
    pub devices_deferred: u32,

    /// `ManagedByIommu` relations newly inserted into the fragment.
    pub iommu_relations_emitted: u32,
    /// `ManagedByIommu` relations already established on the base graph.
    pub iommu_relations_reused: u32,

    /// `DescribedByFirmware` evidence relations newly inserted.
    pub firmware_evidence_relations_emitted: u32,
    /// `DescribedByFirmware` evidence relations that reused a fragment slot.
    pub firmware_evidence_relations_reused: u32,

    /// Devices that received conflicting unit assignments before emission.
    pub conflicting_device_routes: u32,
}

impl PciDeviceRoutingReport {
    pub(crate) fn bump(counter: &mut u32) -> Result<()> {
        checked_inc(counter)
    }
}

/// Sets `device_route_evaluations = device_count × routing_candidates_staged`
/// with checked arithmetic.
///
/// Call after all candidates are staged and before (or independent of) the
/// Device resolution loop. Do not increment evaluations inside scattered loops.
pub(crate) fn finalize_route_evaluation_count(
    report: &mut PciDeviceRoutingReport,
    device_count: usize,
) -> Result<()> {
    let devices = u32::try_from(device_count).map_err(|_| AdapterError::CounterOverflow)?;
    report.device_route_evaluations = devices
        .checked_mul(report.routing_candidates_staged)
        .ok_or(AdapterError::CounterOverflow)?;
    Ok(())
}

/// Validates the deterministic routing-report contract before emission.
///
/// Inconsistencies surface as [`AdapterError::Model`] with
/// [`PlatformError::InconsistentModel`].
pub(crate) fn reconcile_routing_report(report: &PciDeviceRoutingReport) -> Result<()> {
    let supported_plus_deferred = report
        .routing_records_supported
        .checked_add(report.routing_records_deferred)
        .ok_or(AdapterError::CounterOverflow)?;
    if report.routing_records_observed != supported_plus_deferred {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }
    if report.routing_candidates_staged > report.routing_records_supported {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }
    let device_outcomes = report
        .devices_resolved
        .checked_add(report.devices_unmapped)
        .and_then(|s| s.checked_add(report.devices_deferred))
        .ok_or(AdapterError::CounterOverflow)?;
    if device_outcomes != report.pci_devices_considered {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Device collection
// ---------------------------------------------------------------------------

/// One PCI DeviceNode reference collected from the base graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PciDeviceRef {
    pub location: PciLocation,
    pub semantic_key: SemanticKey,
}

/// Collects PCI DeviceNodes from `base`, sorted by BDF.
///
/// Rejects duplicate BDF with a different semantic key payload.
#[allow(clippy::needless_range_loop)]
pub(crate) fn collect_pci_devices<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_DEVICES: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
) -> Result<([Option<PciDeviceRef>; MAX_DEVICES], usize)> {
    let mut devices: [Option<PciDeviceRef>; MAX_DEVICES] = [None; MAX_DEVICES];
    let mut count = 0usize;

    for (_id, node) in base.iter_nodes() {
        let PlatformNode::Device(dev) = node else {
            continue;
        };
        let Some(location) = location_from_device(dev) else {
            continue;
        };
        let entry = PciDeviceRef {
            location,
            semantic_key: node.semantic_key(),
        };

        // Detect BDF collision with different semantic key.
        for i in 0..count {
            if let Some(existing) = devices[i]
                && existing.location == location
            {
                if existing.semantic_key != entry.semantic_key {
                    return Err(AdapterError::Model(PlatformError::InconsistentModel));
                }
                // Identical: skip re-insert.
                continue;
            }
        }

        // Skip if already present identically.
        let mut already = false;
        for i in 0..count {
            if let Some(existing) = devices[i]
                && existing.location == location
                && existing.semantic_key == entry.semantic_key
            {
                already = true;
                break;
            }
        }
        if already {
            continue;
        }

        if count >= MAX_DEVICES {
            return Err(AdapterError::PciDeviceRoutingCapacityExceeded);
        }
        devices[count] = Some(entry);
        count = count.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
    }

    // Insertion-sort by BDF.
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let (a, b) = match (devices[j - 1], devices[j]) {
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
                devices.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }

    Ok((devices, count))
}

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
// Owning PCI host
// ---------------------------------------------------------------------------

/// Locates the unique PCI host bus covering `location` in the base graph.
///
/// Returns `Ok(None)` when no host matches (device deferred by the caller).
pub(crate) fn find_owning_pci_host<const BASE_MAX_NODES: usize, const BASE_MAX_RELATIONS: usize>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    location: PciLocation,
) -> Result<Option<SemanticKey>> {
    let mut found: Option<SemanticKey> = None;
    for (_id, node) in base.iter_nodes() {
        let PlatformNode::Bus(bus) = node else {
            continue;
        };
        if bus.class != BusClass::Pci {
            continue;
        }
        if bus.addressing_domain != location.segment() {
            continue;
        }
        // Only R6 host bus ids carry the host namespace marker.
        let Ok((_layout, bus_start, bus_end)) = pci_host_bus_range(bus.bus_id) else {
            continue;
        };
        if location.bus() < bus_start || location.bus() > bus_end {
            continue;
        }
        let key = node.semantic_key();
        if found.is_some() {
            return Err(AdapterError::AmbiguousPciHostForDevice { location });
        }
        found = Some(key);
    }
    Ok(found)
}

// ---------------------------------------------------------------------------
// Existing ManagedByIommu on base
// ---------------------------------------------------------------------------

/// Result of inspecting existing Device → IOMMU relations on the base graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExistingIommuRoute {
    /// No ManagedByIommu edge from the device.
    None,
    /// Exactly one edge to `unit_id`.
    Same {
        /// Existing unit identity.
        unit_id: u32,
    },
    /// Exactly one edge to a different unit than the resolved one.
    Conflict {
        /// Existing unit identity.
        unit_id: u32,
    },
}

/// Looks up existing `ManagedByIommu` parents for `device_key` on the base graph.
pub(crate) fn existing_device_iommu_route<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    device_key: SemanticKey,
    resolved_unit_id: u32,
) -> Result<ExistingIommuRoute> {
    let mut device_id = None;
    for (id, node) in base.iter_nodes() {
        if node.semantic_key() == device_key {
            device_id = Some(id);
            break;
        }
    }
    let Some(device_id) = device_id else {
        // Device is external to the base; treat as no existing relation.
        return Ok(ExistingIommuRoute::None);
    };

    let mut found_unit: Option<u32> = None;
    for rel in base.iter_relations() {
        if rel.kind != RelationKind::ManagedByIommu {
            continue;
        }
        if rel.source != device_id {
            continue;
        }
        let target = base.get_node(rel.target).map_err(AdapterError::Model)?;
        let PlatformNode::Iommu(unit) = target else {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        };
        if found_unit.is_some() {
            return Err(AdapterError::Model(PlatformError::MultipleParentsForbidden));
        }
        found_unit = Some(unit.unit_id);
    }

    match found_unit {
        None => Ok(ExistingIommuRoute::None),
        Some(unit_id) if unit_id == resolved_unit_id => Ok(ExistingIommuRoute::Same { unit_id }),
        Some(unit_id) => Ok(ExistingIommuRoute::Conflict { unit_id }),
    }
}

// ---------------------------------------------------------------------------
// Evidence lookup against R6 output
// ---------------------------------------------------------------------------

/// Resolves a typed origin to a [`PciRoutingEvidenceRef`] via the R6 source map
/// and confirms the fragment contains the corresponding FirmwareNode.
pub(crate) fn evidence_for_origin<const N: usize, const R: usize, const O: usize, Report>(
    output: &SemanticAdapterOutput<N, R, O, Report>,
    origin: SemanticSourceObjectOrigin,
) -> Result<PciRoutingEvidenceRef> {
    let binding = output
        .source_objects()
        .find_by_origin(origin)
        .ok_or(AdapterError::MissingPciRoutingEvidence { origin })?;
    let source_object = binding.id().value();
    if source_object == 0 {
        return Err(AdapterError::InvalidSemanticSourceObjectId);
    }

    let mut found = false;
    for (_id, node) in output.adapter().fragment().iter_nodes() {
        if let PlatformNode::Firmware(fw) = node
            && fw.source == output.source_objects().source()
            && fw.source_instance == output.source_objects().source_instance()
            && fw.source_object == source_object
        {
            found = true;
            break;
        }
    }
    if !found {
        return Err(AdapterError::PciRoutingEvidenceNodeMissing { source_object });
    }

    PciRoutingEvidenceRef::try_new(
        output.source_objects().source(),
        output.source_objects().source_instance(),
        source_object,
    )
}

// ---------------------------------------------------------------------------
// Source identity validation against R6
// ---------------------------------------------------------------------------

/// Validates that an R6 semantic output is bound to the expected firmware source.
pub(crate) fn validate_r6_source_identity<
    const N: usize,
    const R: usize,
    const O: usize,
    Report,
>(
    r6_output: &SemanticAdapterOutput<N, R, O, Report>,
    expected_source: FirmwareSource,
    expected_instance: u32,
) -> Result<()> {
    let frag = r6_output.adapter().fragment();
    let map = r6_output.source_objects();
    if frag.source() != expected_source
        || frag.source_instance() != expected_instance
        || map.source() != expected_source
        || map.source_instance() != expected_instance
    {
        return Err(AdapterError::PciRoutingSourceMismatch);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Candidate staging helpers
// ---------------------------------------------------------------------------

/// Inserts a candidate, detecting multi-unit conflicts for the same device BDF.
#[allow(clippy::needless_range_loop)]
pub(crate) fn push_route_candidate<const MAX_ROUTES: usize>(
    routes: &mut [Option<PciDeviceRouteCandidate>; MAX_ROUTES],
    route_count: &mut usize,
    candidate: PciDeviceRouteCandidate,
    report: &mut PciDeviceRoutingReport,
) -> Result<()> {
    for i in 0..*route_count {
        if let Some(existing) = routes[i]
            && existing.location == candidate.location
        {
            if existing.iommu_unit_id != candidate.iommu_unit_id {
                PciDeviceRoutingReport::bump(&mut report.conflicting_device_routes)?;
                return Err(AdapterError::ConflictingPciDeviceIommuRoute {
                    location: candidate.location,
                    existing_unit_id: existing.iommu_unit_id,
                    resolved_unit_id: candidate.iommu_unit_id,
                });
            }
            // Same unit: keep first evidence; additional evidence is staged as
            // a separate candidate only when evidence differs (for multi-evidence).
            if existing.evidence == candidate.evidence {
                return Ok(());
            }
            // Fall through to insert additional evidence for the same unit.
        }
    }
    if *route_count >= MAX_ROUTES {
        return Err(AdapterError::PciDeviceRoutingCapacityExceeded);
    }
    routes[*route_count] = Some(candidate);
    *route_count = route_count
        .checked_add(1)
        .ok_or(AdapterError::OffsetOverflow)?;
    Ok(())
}

/// Sorts candidates by the deterministic total order.
#[allow(clippy::needless_range_loop)]
pub(crate) fn sort_route_candidates<const MAX_ROUTES: usize>(
    routes: &mut [Option<PciDeviceRouteCandidate>; MAX_ROUTES],
    count: usize,
) {
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let (a, b) = match (routes[j - 1], routes[j]) {
                (Some(x), Some(y)) => (x, y),
                _ => break,
            };
            if b.sort_key() < a.sort_key() {
                routes.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// External endpoint integrity
// ---------------------------------------------------------------------------

/// Expected base-graph node kind for a relation-only routing endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciRoutingEndpointKind {
    /// Exactly one [`PlatformNode::Device`].
    Device,
    /// Exactly one [`PlatformNode::Iommu`].
    Iommu,
    /// Exactly one [`PlatformNode::Firmware`].
    Firmware,
}

/// Validates that `key` names exactly one base-graph node of the expected kind.
///
/// Relation-only routing outputs never insert local nodes, so every external
/// endpoint must already exist on the composed R6 (+ R7) base graph.
pub fn validate_route_external_endpoint<const N: usize, const R: usize>(
    base: &PlatformGraph<N, R>,
    key: SemanticKey,
    expected: PciRoutingEndpointKind,
) -> Result<()> {
    let mut matches = 0u32;
    for (_id, node) in base.iter_nodes() {
        if node.semantic_key() != key {
            continue;
        }
        let kind_ok = matches!(
            (expected, node),
            (PciRoutingEndpointKind::Device, PlatformNode::Device(_))
                | (PciRoutingEndpointKind::Iommu, PlatformNode::Iommu(_))
                | (PciRoutingEndpointKind::Firmware, PlatformNode::Firmware(_))
        );
        if !kind_ok {
            // Same semantic key with an unexpected node kind is model corruption.
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        matches = matches.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
        if matches > 1 {
            return Err(AdapterError::PciRoutingExternalEndpointAmbiguous { key });
        }
    }
    if matches == 1 {
        return Ok(());
    }
    match expected {
        PciRoutingEndpointKind::Device => {
            let location = match key {
                SemanticKey::Device { .. } => location_from_device_key(key),
                _ => None,
            };
            match location {
                Some(location) => Err(AdapterError::PciRoutingExternalDeviceMissing { location }),
                None => Err(AdapterError::Model(PlatformError::InconsistentModel)),
            }
        }
        PciRoutingEndpointKind::Iommu => {
            let unit_id = match key {
                SemanticKey::Iommu { unit_id } => unit_id,
                _ => return Err(AdapterError::Model(PlatformError::InconsistentModel)),
            };
            Err(AdapterError::PciRoutingExternalIommuMissing { unit_id })
        }
        PciRoutingEndpointKind::Firmware => {
            let (source, source_instance, source_object) = match key {
                SemanticKey::Firmware {
                    source,
                    source_instance,
                    source_object,
                } => (source, source_instance, source_object),
                _ => return Err(AdapterError::Model(PlatformError::InconsistentModel)),
            };
            Err(AdapterError::PciRoutingEvidenceNotPresentInBase {
                source,
                source_instance,
                source_object,
            })
        }
    }
}

fn location_from_device_key(key: SemanticKey) -> Option<PciLocation> {
    match key {
        SemanticKey::Device {
            locator:
                crate::platform::attributes::DeviceLocator::Pci {
                    segment,
                    bus,
                    device,
                    function,
                },
            ..
        } => PciLocation::try_new(segment, bus, device, function).ok(),
        _ => None,
    }
}

/// Validates every external endpoint of a staged route candidate against `base`.
pub(crate) fn validate_route_candidate_endpoints<const N: usize, const R: usize>(
    base: &PlatformGraph<N, R>,
    candidate: PciDeviceRouteCandidate,
) -> Result<()> {
    validate_route_external_endpoint(base, candidate.device_key, PciRoutingEndpointKind::Device)?;
    validate_route_external_endpoint(base, candidate.iommu_key, PciRoutingEndpointKind::Iommu)?;
    validate_route_external_endpoint(
        base,
        candidate.evidence.semantic_key(),
        PciRoutingEndpointKind::Firmware,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Emission
// ---------------------------------------------------------------------------

/// Emits relation-only ManagedByIommu + DescribedByFirmware edges for candidates.
#[allow(clippy::needless_range_loop)]
pub(crate) fn emit_device_routes<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_ROUTES: usize,
    const MAX_RELATIONS: usize,
>(
    fragment_id: FragmentId,
    source: FirmwareSource,
    source_instance: u32,
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    routes: &[Option<PciDeviceRouteCandidate>; MAX_ROUTES],
    route_count: usize,
    report: &mut PciDeviceRoutingReport,
) -> Result<PciDeviceRoutingOutput<MAX_RELATIONS>> {
    // Endpoint integrity first: relation-only success requires every external
    // key to already exist on the base graph.
    for i in 0..route_count {
        let candidate = routes[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        validate_route_candidate_endpoints(base, candidate)?;
    }

    let mut builder =
        AdapterFragmentBuilder::<0, MAX_RELATIONS>::try_new(fragment_id, source, source_instance)?;
    let objects = SemanticSourceObjectMap::<0>::try_new(source, source_instance)?;
    let mut adapter_report = AdapterReport::default();

    // Track which device BDFs already received ManagedByIommu in this fragment.
    let mut iommu_emitted_for: [Option<PciLocation>; MAX_ROUTES] = [None; MAX_ROUTES];
    let mut iommu_emitted_count = 0usize;

    for i in 0..route_count {
        let candidate = routes[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;

        // ManagedByIommu: one per device/unit; respect base-graph reuse/conflict.
        let mut already_emitted = false;
        for j in 0..iommu_emitted_count {
            if iommu_emitted_for[j] == Some(candidate.location) {
                already_emitted = true;
                break;
            }
        }

        if !already_emitted {
            match existing_device_iommu_route(base, candidate.device_key, candidate.iommu_unit_id)?
            {
                ExistingIommuRoute::None => {
                    add_external_relation(
                        &mut builder,
                        FragmentRelation {
                            kind: AdapterRelationKind::IommuManager,
                            source: FragmentEndpoint::External(candidate.device_key),
                            target: FragmentEndpoint::External(candidate.iommu_key),
                        },
                        &mut adapter_report,
                        &mut report.iommu_relations_emitted,
                        &mut report.iommu_relations_reused,
                    )?;
                }
                ExistingIommuRoute::Same { .. } => {
                    PciDeviceRoutingReport::bump(&mut report.iommu_relations_reused)?;
                }
                ExistingIommuRoute::Conflict { unit_id } => {
                    return Err(AdapterError::ConflictingPciDeviceIommuRoute {
                        location: candidate.location,
                        existing_unit_id: unit_id,
                        resolved_unit_id: candidate.iommu_unit_id,
                    });
                }
            }
            if iommu_emitted_count >= MAX_ROUTES {
                return Err(AdapterError::PciDeviceRoutingCapacityExceeded);
            }
            iommu_emitted_for[iommu_emitted_count] = Some(candidate.location);
            iommu_emitted_count = iommu_emitted_count
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
        }

        // DescribedByFirmware: every distinct evidence ref.
        add_external_relation(
            &mut builder,
            FragmentRelation {
                kind: AdapterRelationKind::DescribedByFirmware,
                source: FragmentEndpoint::External(candidate.device_key),
                target: FragmentEndpoint::External(candidate.evidence.semantic_key()),
            },
            &mut adapter_report,
            &mut report.firmware_evidence_relations_emitted,
            &mut report.firmware_evidence_relations_reused,
        )?;
    }

    let fragment = builder.finalize()?;
    validate_semantic_output(&fragment, &adapter_report, &objects)?;
    Ok(SemanticAdapterOutput::new(
        AdapterOutput::new(fragment, adapter_report),
        objects,
        *report,
    ))
}

/// Adds an external relation; exact duplicates count as reuse (no insert).
fn add_external_relation<const MAX_RELATIONS: usize>(
    builder: &mut AdapterFragmentBuilder<0, MAX_RELATIONS>,
    relation: FragmentRelation,
    adapter_report: &mut AdapterReport,
    emitted: &mut u32,
    reused: &mut u32,
) -> Result<()> {
    match builder.add_relation(relation) {
        Ok(()) => {
            adapter_report.record_relation_emitted()?;
            checked_inc(emitted)?;
            Ok(())
        }
        Err(AdapterError::DuplicateFragmentRelation) => {
            checked_inc(reused)?;
            Ok(())
        }
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------
// Empty / disabled output
// ---------------------------------------------------------------------------

/// Builds an empty relation-only routing output (Disabled mode or no devices).
///
/// Also used by P2-R9 ACPI MSI decode when an R8 fragment is required but empty.
pub fn empty_routing_output<const MAX_RELATIONS: usize>(
    fragment_id: FragmentId,
    source: FirmwareSource,
    source_instance: u32,
    report: PciDeviceRoutingReport,
) -> Result<PciDeviceRoutingOutput<MAX_RELATIONS>> {
    let builder =
        AdapterFragmentBuilder::<0, MAX_RELATIONS>::try_new(fragment_id, source, source_instance)?;
    let objects = SemanticSourceObjectMap::<0>::try_new(source, source_instance)?;
    let adapter_report = AdapterReport::default();
    let fragment = builder.finalize()?;
    validate_semantic_output(&fragment, &adapter_report, &objects)?;
    Ok(SemanticAdapterOutput::new(
        AdapterOutput::new(fragment, adapter_report),
        objects,
        report,
    ))
}

/// Wraps a finalized relation-only routing fragment as R8 semantic output.
///
/// Used by P2-R9 when mapping evidence relations are staged outside the R8
/// decoder (for example exact DRHD/IVHD evidence synthesis under test).
pub fn routing_output_from_fragment<const MAX_RELATIONS: usize>(
    fragment: crate::platform::adapters::fragment::AdapterFragment<0, MAX_RELATIONS>,
    report: PciDeviceRoutingReport,
) -> Result<PciDeviceRoutingOutput<MAX_RELATIONS>> {
    let source = fragment.source();
    let source_instance = fragment.source_instance();
    let objects = SemanticSourceObjectMap::<0>::try_new(source, source_instance)?;
    let mut adapter_report = AdapterReport::default();
    // Relation-only fragments: account every finalized relation as emitted.
    for _ in fragment.iter_relations() {
        adapter_report.record_relation_emitted()?;
    }
    validate_semantic_output(&fragment, &adapter_report, &objects)?;
    Ok(SemanticAdapterOutput::new(
        AdapterOutput::new(fragment, adapter_report),
        objects,
        report,
    ))
}

// ---------------------------------------------------------------------------
// Public unit-id key helper
// ---------------------------------------------------------------------------

/// Builds an IOMMU semantic key from a unit id.
pub(crate) const fn iommu_key(unit_id: u32) -> SemanticKey {
    SemanticKey::Iommu { unit_id }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requester_id_encoding() {
        let loc = PciLocation::try_new(0xAB, 0x12, 0x05, 0x3).unwrap();
        let rid = PciRequesterId::from_location(loc);
        assert_eq!(rid.bus(), 0x12);
        assert_eq!(rid.device(), 0x05);
        assert_eq!(rid.function(), 0x3);
        assert_eq!(rid.value(), 0x12_2B); // 0x12 << 8 | 0x05 << 3 | 0x3
        // Segment is not packed.
        let loc2 = PciLocation::try_new(0xCD, 0x12, 0x05, 0x3).unwrap();
        assert_eq!(
            PciRequesterId::from_location(loc).value(),
            PciRequesterId::from_location(loc2).value()
        );
    }
}
