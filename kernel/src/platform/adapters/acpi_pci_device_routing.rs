//! ACPI per-device PCI IOMMU route resolution (P2-R8-A).
//!
//! Consumes raw IORT / DMAR / IVRS tables plus the original R6 semantic output
//! for evidence reverse-lookup. Emits relation-only fragments.

use crate::platform::attributes::{ArchitectureClass, BusClass, DeviceLocator};
use crate::platform::{
    FirmwareSource, PlatformError, PlatformGraph, PlatformNode, RelationKind, SemanticKey,
};

use crate::platform::adapters::acpi::{
    ACPI_DESCRIPTION_HEADER_LENGTH, AcpiSignature, AcpiTableCatalogue, AcpiTableEnvelope,
};
use crate::platform::adapters::acpi_pci_dma::{
    AcpiDmarStructureIter, AcpiIortIdMapping, AcpiIortNode, AcpiIortNodeIter,
    AcpiIvrsStructureIter, iort_input_range, ivhd_entry_span, parse_iort_mappings,
};
use crate::platform::adapters::acpi_semantic::AcpiSemanticReport;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::FragmentId;
use crate::platform::adapters::pci_config::PciLocation;
use crate::platform::adapters::pci_device_routing::{
    PciDeviceRef, PciDeviceRouteCandidate, PciDeviceRoutingMode, PciDeviceRoutingOutput,
    PciDeviceRoutingReport, PciRequesterId, PciRoutingEvidenceRef, collect_pci_devices,
    emit_device_routes, empty_routing_output, evidence_for_origin, finalize_route_evaluation_count,
    find_owning_pci_host, iommu_key, push_route_candidate, reconcile_routing_report,
    sort_route_candidates, validate_r6_source_identity,
};
use crate::platform::adapters::pci_device_routing::{PciRoutingEndpointKind, validate_route_external_endpoint};
use crate::platform::adapters::pci_dma::{
    ACPI_STRUCTURE_DMAR_DEVICE_SCOPE, ACPI_STRUCTURE_IORT_ID_MAPPING,
    ACPI_STRUCTURE_IVRS_DEVICE_ENTRY, IommuPhysicalLocator, IommuSemanticAuthorityMap,
};
use crate::platform::adapters::pci_enumeration::{PciEnumerationReport, pci_fabric_bus_number};
use crate::platform::adapters::semantic::{SemanticAdapterOutput, SemanticSourceObjectOrigin, checked_inc};

// IORT node types
const IORT_TYPE_PCI_ROOT_COMPLEX: u8 = 2;
const IORT_TYPE_SMMUV3: u8 = 4;

// DMAR
const DMAR_TYPE_DRHD: u16 = 0;
const DMAR_DRHD_INCLUDE_PCI_ALL: u8 = 1;
const DMAR_SCOPE_TYPE_ENDPOINT: u8 = 1;
const DMAR_SCOPE_TYPE_BRIDGE: u8 = 2;

// IVHD
const IVHD_TYPE_10: u8 = 0x10;
const IVHD_TYPE_11: u8 = 0x11;
const IVHD_TYPE_40: u8 = 0x40;
const IVHD_ENTRY_SELECT: u8 = 0x02;
const IVHD_ENTRY_RANGE_START: u8 = 0x03;
const IVHD_ENTRY_RANGE_END: u8 = 0x04;
const IVHD_ENTRY_EXT_SELECT: u8 = 0x46;
const IVHD_ENTRY_EXT_RANGE_START: u8 = 0x47;
/// Special device entry (not a range end).
const IVHD_ENTRY_SPECIAL: u8 = 0x48;
const IVHD_ENTRY_HID: u8 = 0xF0;

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

/// Explicit configuration for ACPI per-device PCI IOMMU routing.
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcpiPciDeviceRoutingConfig {
    architecture: ArchitectureClass,
    mode: PciDeviceRoutingMode,
}

impl AcpiPciDeviceRoutingConfig {
    /// Constructs an explicit routing configuration.
    pub const fn new(architecture: ArchitectureClass, mode: PciDeviceRoutingMode) -> Self {
        AcpiPciDeviceRoutingConfig { architecture, mode }
    }

    /// Target architecture class.
    pub const fn architecture(self) -> ArchitectureClass {
        self.architecture
    }

    /// Routing operating mode.
    pub const fn mode(self) -> PciDeviceRoutingMode {
        self.mode
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Resolves per-device PCI IOMMU routes from ACPI topology evidence.
///
/// `base` must be the composed R6 graph (plus R7 PCI enumeration when devices
/// and bridge classification evidence are required). `r7_output` supplies
/// header-type authority for DMAR endpoint-scope classification.
///
/// Does **not** mutate `decode_acpi_semantics`. On any error the entire output
/// is discarded (atomicity).
#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_range_loop)]
pub fn resolve_acpi_pci_device_iommu<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_TABLES: usize,
    const R6_MAX_NODES: usize,
    const R6_MAX_RELATIONS: usize,
    const R6_MAX_OBJECTS: usize,
    const R7_MAX_NODES: usize,
    const R7_MAX_RELATIONS: usize,
    const R7_MAX_OBJECTS: usize,
    const MAX_DEVICES: usize,
    const MAX_ROUTES: usize,
    const MAX_RELATIONS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    fragment_id: FragmentId,
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    r6_output: &SemanticAdapterOutput<
        R6_MAX_NODES,
        R6_MAX_RELATIONS,
        R6_MAX_OBJECTS,
        AcpiSemanticReport,
    >,
    r7_output: &SemanticAdapterOutput<
        R7_MAX_NODES,
        R7_MAX_RELATIONS,
        R7_MAX_OBJECTS,
        PciEnumerationReport,
    >,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    config: AcpiPciDeviceRoutingConfig,
) -> Result<PciDeviceRoutingOutput<MAX_RELATIONS>> {
    validate_r6_source_identity(r6_output, FirmwareSource::Acpi, catalogue.source_instance())?;
    validate_r7_routing_input(base, r7_output)?;

    if matches!(config.mode(), PciDeviceRoutingMode::Disabled) {
        return empty_routing_output(
            fragment_id,
            FirmwareSource::Acpi,
            catalogue.source_instance(),
            PciDeviceRoutingReport::default(),
        );
    }

    let (devices, device_count) =
        collect_pci_devices::<BASE_MAX_NODES, BASE_MAX_RELATIONS, MAX_DEVICES>(base)?;

    let mut report = PciDeviceRoutingReport::default();
    for _ in 0..device_count {
        PciDeviceRoutingReport::bump(&mut report.pci_devices_considered)?;
    }

    if device_count == 0 {
        return empty_routing_output(
            fragment_id,
            FirmwareSource::Acpi,
            catalogue.source_instance(),
            report,
        );
    }

    let mut routes: [Option<PciDeviceRouteCandidate>; MAX_ROUTES] = [None; MAX_ROUTES];
    let mut route_count = 0usize;
    let mut resolved = [false; MAX_DEVICES];
    let mut deferred = [false; MAX_DEVICES];

    match config.architecture() {
        ArchitectureClass::Aarch64 => {
            resolve_iort::<
                BASE_MAX_NODES,
                BASE_MAX_RELATIONS,
                MAX_TABLES,
                R6_MAX_NODES,
                R6_MAX_RELATIONS,
                R6_MAX_OBJECTS,
                MAX_DEVICES,
                MAX_ROUTES,
                MAX_IOMMUS,
                MAX_DMA_MAPPINGS,
            >(
                base,
                catalogue,
                r6_output,
                authority,
                &devices,
                device_count,
                &mut routes,
                &mut route_count,
                &mut resolved,
                &mut deferred,
                &mut report,
            )?;
        }
        ArchitectureClass::X86_64 => {
            let has_dmar = catalogue
                .tables_with_signature(AcpiSignature::DMAR)
                .next()
                .is_some();
            let has_ivrs = catalogue
                .tables_with_signature(AcpiSignature::IVRS)
                .next()
                .is_some();
            match (has_dmar, has_ivrs) {
                (true, true) => return Err(AdapterError::ConflictingAcpiIommuAuthorities),
                (true, false) => {
                    resolve_dmar::<
                        BASE_MAX_NODES,
                        BASE_MAX_RELATIONS,
                        MAX_TABLES,
                        R6_MAX_NODES,
                        R6_MAX_RELATIONS,
                        R6_MAX_OBJECTS,
                        R7_MAX_NODES,
                        R7_MAX_RELATIONS,
                        R7_MAX_OBJECTS,
                        MAX_DEVICES,
                        MAX_ROUTES,
                        MAX_IOMMUS,
                        MAX_DMA_MAPPINGS,
                    >(
                        base,
                        catalogue,
                        r6_output,
                        r7_output,
                        authority,
                        &devices,
                        device_count,
                        &mut routes,
                        &mut route_count,
                        &mut resolved,
                        &mut deferred,
                        &mut report,
                    )?;
                }
                (false, true) => {
                    resolve_ivrs::<
                        BASE_MAX_NODES,
                        BASE_MAX_RELATIONS,
                        MAX_TABLES,
                        R6_MAX_NODES,
                        R6_MAX_RELATIONS,
                        R6_MAX_OBJECTS,
                        MAX_DEVICES,
                        MAX_ROUTES,
                        MAX_IOMMUS,
                        MAX_DMA_MAPPINGS,
                    >(
                        base,
                        catalogue,
                        r6_output,
                        authority,
                        &devices,
                        device_count,
                        &mut routes,
                        &mut route_count,
                        &mut resolved,
                        &mut deferred,
                        &mut report,
                    )?;
                }
                (false, false) => {
                    for i in 0..device_count {
                        deferred[i] = true;
                    }
                }
            }
        }
        ArchitectureClass::RiscV64
        | ArchitectureClass::Synthetic
        | ArchitectureClass::Unknown(_) => {
            for i in 0..device_count {
                deferred[i] = true;
            }
        }
    }

    for i in 0..device_count {
        if resolved[i] {
            PciDeviceRoutingReport::bump(&mut report.devices_resolved)?;
        } else if deferred[i] {
            PciDeviceRoutingReport::bump(&mut report.devices_deferred)?;
        } else {
            PciDeviceRoutingReport::bump(&mut report.devices_unmapped)?;
        }
    }

    finalize_route_evaluation_count(&mut report, device_count)?;
    reconcile_routing_report(&report)?;

    sort_route_candidates(&mut routes, route_count);
    emit_device_routes::<BASE_MAX_NODES, BASE_MAX_RELATIONS, MAX_ROUTES, MAX_RELATIONS>(
        fragment_id,
        FirmwareSource::Acpi,
        catalogue.source_instance(),
        base,
        &routes,
        route_count,
        &mut report,
    )
}

// ---------------------------------------------------------------------------
// IORT
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_range_loop)]
fn resolve_iort<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_TABLES: usize,
    const R6_MAX_NODES: usize,
    const R6_MAX_RELATIONS: usize,
    const R6_MAX_OBJECTS: usize,
    const MAX_DEVICES: usize,
    const MAX_ROUTES: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    r6_output: &SemanticAdapterOutput<
        R6_MAX_NODES,
        R6_MAX_RELATIONS,
        R6_MAX_OBJECTS,
        AcpiSemanticReport,
    >,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    devices: &[Option<PciDeviceRef>; MAX_DEVICES],
    device_count: usize,
    routes: &mut [Option<PciDeviceRouteCandidate>; MAX_ROUTES],
    route_count: &mut usize,
    resolved: &mut [bool; MAX_DEVICES],
    deferred: &mut [bool; MAX_DEVICES],
    report: &mut PciDeviceRoutingReport,
) -> Result<()> {
    let mut iort_table: Option<&AcpiTableEnvelope<'_>> = None;
    for table in catalogue.tables_with_signature(AcpiSignature::IORT) {
        if iort_table.is_some() {
            return Err(AdapterError::DuplicateAcpiIort);
        }
        iort_table = Some(table);
    }
    let Some(table) = iort_table else {
        for i in 0..device_count {
            deferred[i] = true;
        }
        return Ok(());
    };

    let body = table.body();
    if body.len() < 12 {
        return Err(AdapterError::InvalidAcpiIortEnvelope);
    }
    let node_count_field = read_u32_le(body, 0)?;
    let node_offset = read_u32_le(body, 4)?;
    let table_body_offset = ACPI_DESCRIPTION_HEADER_LENGTH;

    let mut nodes: [Option<AcpiIortNode<'_>>; MAX_DMA_MAPPINGS] = [None; MAX_DMA_MAPPINGS];
    let mut node_count = 0usize;
    let iter = AcpiIortNodeIter::try_new(
        table.bytes(),
        body,
        table_body_offset,
        node_count_field,
        node_offset,
    )?;
    for entry in iter {
        let node = entry?;
        if node_count >= MAX_DMA_MAPPINGS {
            return Err(AdapterError::IortNodeCapacityExceeded);
        }
        nodes[node_count] = Some(node);
        node_count = node_count
            .checked_add(1)
            .ok_or(AdapterError::OffsetOverflow)?;
    }

    // Stage RC mapping records once (flat list) so routing_records_observed is
    // independent of device_count and stack use stays O(MAX_DMA_MAPPINGS).
    let mut staged_rc_node: [usize; MAX_DMA_MAPPINGS] = [0; MAX_DMA_MAPPINGS];
    let mut staged_mapping: [Option<AcpiIortIdMapping>; MAX_DMA_MAPPINGS] =
        [None; MAX_DMA_MAPPINGS];
    let mut staged_map_count = 0usize;
    // Distinct RC nodes that contribute at least one staged mapping (or zero).
    let mut rc_nodes: [Option<(usize, u16)>; MAX_DMA_MAPPINGS] = [None; MAX_DMA_MAPPINGS];
    let mut rc_node_count = 0usize;

    for ni in 0..node_count {
        let node = nodes[ni].ok_or(AdapterError::InvalidEncoding)?;
        if node.node_type() != IORT_TYPE_PCI_ROOT_COMPLEX {
            continue;
        }
        if node.bytes().len() < 32 {
            return Err(AdapterError::InvalidAcpiIortNode {
                byte_offset: node.byte_offset(),
            });
        }
        let segment = u16::from_le_bytes([node.bytes()[28], node.bytes()[29]]);
        if rc_node_count >= MAX_DMA_MAPPINGS {
            return Err(AdapterError::IortNodeCapacityExceeded);
        }
        rc_nodes[rc_node_count] = Some((ni, segment));
        rc_node_count = rc_node_count
            .checked_add(1)
            .ok_or(AdapterError::OffsetOverflow)?;

        let (mappings, mapping_count) = parse_iort_mappings::<MAX_DMA_MAPPINGS>(&node)?;
        for mi in 0..mapping_count {
            let m = mappings[mi].ok_or(AdapterError::InvalidEncoding)?;
            checked_inc(&mut report.routing_records_observed)?;

            let mut target: Option<AcpiIortNode<'_>> = None;
            for ti in 0..node_count {
                if let Some(n) = nodes[ti]
                    && n.byte_offset() == m.output_reference
                {
                    target = Some(n);
                    break;
                }
            }
            match target {
                None => {
                    return Err(AdapterError::InvalidAcpiIortOutputReference {
                        byte_offset: m.byte_offset,
                        output_reference: m.output_reference,
                    });
                }
                Some(t) if t.node_type() == IORT_TYPE_SMMUV3 => {
                    checked_inc(&mut report.routing_records_supported)?;
                    checked_inc(&mut report.routing_candidates_staged)?;
                }
                Some(_) => {
                    checked_inc(&mut report.routing_records_deferred)?;
                }
            }

            if staged_map_count >= MAX_DMA_MAPPINGS {
                return Err(AdapterError::IortNodeCapacityExceeded);
            }
            staged_rc_node[staged_map_count] = ni;
            staged_mapping[staged_map_count] = Some(m);
            staged_map_count = staged_map_count
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
        }
    }

    for di in 0..device_count {
        let dev = devices[di].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        if find_owning_pci_host(base, dev.location)?.is_none() {
            deferred[di] = true;
            continue;
        }

        let rid = u32::from(PciRequesterId::from_location(dev.location).value());
        let rid_u16 = PciRequesterId::from_location(dev.location).value();
        let segment = dev.location.segment();

        let mut rc_found = false;
        for ri in 0..rc_node_count {
            let (_, seg) = rc_nodes[ri].ok_or(AdapterError::InvalidEncoding)?;
            if seg == segment {
                rc_found = true;
                break;
            }
        }

        let mut device_resolved = false;
        let mut device_deferred = false;
        let mut chosen_unit: Option<u32> = None;

        // Group staged mappings by RC node for this segment.
        for ri in 0..rc_node_count {
            let (ni, seg) = rc_nodes[ri].ok_or(AdapterError::InvalidEncoding)?;
            if seg != segment {
                continue;
            }
            let node = nodes[ni].ok_or(AdapterError::InvalidEncoding)?;

            // Count only SMMUv3-targeted mappings for DMA route selection.
            // Co-located ITS / other MSI-purpose mappings on the same RID must
            // not produce AmbiguousIortDeviceMapping (DEN0049 dual-purpose RC).
            let mut hits = 0u32;
            let mut hit: Option<AcpiIortIdMapping> = None;
            let mut non_smmu_cover = false;
            for mi in 0..staged_map_count {
                if staged_rc_node[mi] != ni {
                    continue;
                }
                let m = staged_mapping[mi].ok_or(AdapterError::InvalidEncoding)?;
                let (start, end_excl) = iort_input_range(m)?;
                if rid < start || rid >= end_excl {
                    continue;
                }
                if m.output_reference == node.byte_offset() {
                    return Err(AdapterError::IortDeviceRouteCycle {
                        segment,
                        requester_id: rid_u16,
                    });
                }
                let mut target: Option<AcpiIortNode<'_>> = None;
                for ti in 0..node_count {
                    if let Some(n) = nodes[ti]
                        && n.byte_offset() == m.output_reference
                    {
                        target = Some(n);
                        break;
                    }
                }
                let Some(target) = target else {
                    return Err(AdapterError::InvalidAcpiIortOutputReference {
                        byte_offset: m.byte_offset,
                        output_reference: m.output_reference,
                    });
                };
                if target.node_type() == IORT_TYPE_SMMUV3 {
                    hits = hits.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
                    hit = Some(m);
                } else {
                    non_smmu_cover = true;
                }
            }
            if hits > 1 {
                return Err(AdapterError::AmbiguousIortDeviceMapping {
                    segment,
                    requester_id: rid_u16,
                });
            }
            if hits == 0 {
                if non_smmu_cover {
                    device_deferred = true;
                }
                continue;
            }
            let m = hit.ok_or(AdapterError::InvalidEncoding)?;

            let delta = rid
                .checked_sub(m.input_base)
                .ok_or(AdapterError::OffsetOverflow)?;
            let _output_id = match m.output_base.checked_add(delta) {
                Some(v) => v,
                None => {
                    return Err(AdapterError::UnsupportedIortDeviceRoute {
                        segment,
                        requester_id: rid_u16,
                    });
                }
            };

            let mut target: Option<AcpiIortNode<'_>> = None;
            for ti in 0..node_count {
                if let Some(n) = nodes[ti]
                    && n.byte_offset() == m.output_reference
                {
                    target = Some(n);
                    break;
                }
            }
            let Some(target) = target else {
                return Err(AdapterError::InvalidAcpiIortOutputReference {
                    byte_offset: m.byte_offset,
                    output_reference: m.output_reference,
                });
            };

            if target.node_type() != IORT_TYPE_SMMUV3 {
                device_deferred = true;
                continue;
            }
            if target.bytes().len() < 24 {
                return Err(AdapterError::InvalidAcpiIortNode {
                    byte_offset: target.byte_offset(),
                });
            }
            let reg_base = read_u64_le(target.bytes(), 16)?;
            let locator = IommuPhysicalLocator::ArmSmmuV3 {
                register_base: reg_base,
            };
            let desc = authority
                .find_by_locator(locator)
                .ok_or(AdapterError::MissingIommuSemanticAuthority { locator })?;

            if let Some(prev) = chosen_unit
                && prev != desc.unit_id()
            {
                return Err(AdapterError::AmbiguousIortDeviceMapping {
                    segment,
                    requester_id: rid_u16,
                });
            }
            chosen_unit = Some(desc.unit_id());

            let origin = SemanticSourceObjectOrigin::AcpiSubtable {
                table: table.object_id(),
                byte_offset: m.byte_offset,
                structure_type: ACPI_STRUCTURE_IORT_ID_MAPPING,
            };
            let evidence = evidence_for_origin(r6_output, origin)?;

            let candidate = PciDeviceRouteCandidate {
                location: dev.location,
                device_key: dev.semantic_key,
                iommu_unit_id: desc.unit_id(),
                iommu_key: iommu_key(desc.unit_id()),
                evidence,
            };
            push_route_candidate(routes, route_count, candidate, report)?;
            device_resolved = true;
        }

        if device_resolved {
            resolved[di] = true;
        } else if device_deferred || !rc_found {
            deferred[di] = true;
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// DMAR
// ---------------------------------------------------------------------------

/// One hop in a DMAR PCI path (device:function).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PciPathHop {
    /// Device number (0..=31).
    pub device: u8,
    /// Function number (0..=7).
    pub function: u8,
}

/// Maximum PCI path hops representable in a DMAR Device Scope.
///
/// Device Scope length is `u8`; the fixed header is 6 bytes; each hop is 2
/// bytes → `(255 - 6) / 2 = 124`. Paths are never rejected solely for exceeding
/// an arbitrary hop count below this structural maximum.
pub const MAX_DMAR_PATH_HOPS: usize = (255 - 6) / 2;

/// Classification of a PCI function from R7 enumeration evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PciFunctionKind {
    /// Type-0 header endpoint.
    Endpoint,
    /// Type-1 PCI-to-PCI bridge header.
    PciBridge,
    /// Present function with an unsupported header layout.
    UnsupportedHeader,
}

/// Classifies a BDF using R7 `SemanticSourceObjectOrigin::PciFunction` evidence.
///
/// Returns `Ok(None)` when the BDF is absent from the R7 source map (caller
/// treats this as deferred for DMAR endpoint scopes).
pub fn classify_pci_function_from_r7<
    const R7_MAX_NODES: usize,
    const R7_MAX_RELATIONS: usize,
    const R7_MAX_OBJECTS: usize,
>(
    r7_output: &SemanticAdapterOutput<
        R7_MAX_NODES,
        R7_MAX_RELATIONS,
        R7_MAX_OBJECTS,
        PciEnumerationReport,
    >,
    location: PciLocation,
) -> Result<Option<PciFunctionKind>> {
    let mut found: Option<PciFunctionKind> = None;
    for binding in r7_output.source_objects().iter() {
        let SemanticSourceObjectOrigin::PciFunction {
            location: loc,
            header_layout,
            base_class: _,
            subclass: _,
            programming_interface: _,
        } = binding.origin()
        else {
            continue;
        };
        if loc != location {
            continue;
        }
        let kind = match header_layout {
            0x00 => PciFunctionKind::Endpoint,
            0x01 => PciFunctionKind::PciBridge,
            _ => PciFunctionKind::UnsupportedHeader,
        };
        if let Some(existing) = found
            && existing != kind
        {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        found = Some(kind);
    }
    Ok(found)
}

/// Validates R7 source identity and that every R7 FirmwareNode exists on `base`.
fn validate_r7_routing_input<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const R7_MAX_NODES: usize,
    const R7_MAX_RELATIONS: usize,
    const R7_MAX_OBJECTS: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    r7_output: &SemanticAdapterOutput<
        R7_MAX_NODES,
        R7_MAX_RELATIONS,
        R7_MAX_OBJECTS,
        PciEnumerationReport,
    >,
) -> Result<()> {
    let frag = r7_output.adapter().fragment();
    let map = r7_output.source_objects();
    if frag.source() != FirmwareSource::PciEnumeration
        || map.source() != FirmwareSource::PciEnumeration
        || frag.source_instance() != map.source_instance()
    {
        return Err(AdapterError::PciRoutingSourceMismatch);
    }
    for (_id, node) in frag.iter_nodes() {
        let PlatformNode::Firmware(fw) = node else {
            continue;
        };
        let key = SemanticKey::Firmware {
            source: fw.source,
            source_instance: fw.source_instance,
            source_object: fw.source_object,
        };
        validate_route_external_endpoint(base, key, PciRoutingEndpointKind::Firmware)?;
    }
    Ok(())
}

/// Resolves a DMAR PCI path against enumerated bridge/bus evidence in `base`
/// and R7 header-type classification for the final hop.
///
/// Intermediate hops require exactly one PCI Enumeration firmware evidence for
/// the bridge function and exactly one secondary fabric bus described by it.
/// The final hop is classified from R7 header layout (not secondary-bus alone):
/// - Endpoint → candidate
/// - PciBridge / UnsupportedHeader / missing BDF → deferred
pub(crate) fn resolve_dmar_pci_path<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const R7_MAX_NODES: usize,
    const R7_MAX_RELATIONS: usize,
    const R7_MAX_OBJECTS: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    r7_output: &SemanticAdapterOutput<
        R7_MAX_NODES,
        R7_MAX_RELATIONS,
        R7_MAX_OBJECTS,
        PciEnumerationReport,
    >,
    segment: u16,
    start_bus: u8,
    path: &[PciPathHop],
) -> Result<Option<PciLocation>> {
    if path.is_empty() {
        return Err(AdapterError::InvalidDmarPciPath { segment, start_bus });
    }
    if path.len() > MAX_DMAR_PATH_HOPS {
        return Err(AdapterError::InvalidDmarPciPath { segment, start_bus });
    }
    let mut bus = start_bus;
    for (hop_index, hop) in path.iter().enumerate() {
        if hop.device > 31 || hop.function > 7 {
            return Err(AdapterError::InvalidDmarPciPath { segment, start_bus });
        }
        let location = PciLocation::try_new(segment, bus, hop.device, hop.function)?;
        let is_last = hop_index + 1 == path.len();
        if is_last {
            return match classify_dmar_endpoint(r7_output, location)? {
                DmarEndpointClass::Endpoint => Ok(Some(location)),
                DmarEndpointClass::Bridge
                | DmarEndpointClass::Unsupported
                | DmarEndpointClass::Missing => Ok(None),
            };
        }
        // Intermediate hop: resolve secondary bus via PCI Enumeration bridge evidence.
        match secondary_bus_for_bridge(base, location)? {
            Some(next) => bus = next,
            None => return Ok(None), // path deferred (missing / incomplete bridge evidence)
        }
    }
    Err(AdapterError::InvalidDmarPciPath { segment, start_bus })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DmarEndpointClass {
    Endpoint,
    Bridge,
    Unsupported,
    Missing,
}

/// Classifies the final DMAR path hop from R7 header-type evidence.
///
/// Bridge identity comes from `header_layout == 0x01`, not merely from the
/// presence of a secondary fabric bus (configured or unconfigured bridges).
fn classify_dmar_endpoint<
    const R7_MAX_NODES: usize,
    const R7_MAX_RELATIONS: usize,
    const R7_MAX_OBJECTS: usize,
>(
    r7_output: &SemanticAdapterOutput<
        R7_MAX_NODES,
        R7_MAX_RELATIONS,
        R7_MAX_OBJECTS,
        PciEnumerationReport,
    >,
    location: PciLocation,
) -> Result<DmarEndpointClass> {
    match classify_pci_function_from_r7(r7_output, location)? {
        Some(PciFunctionKind::Endpoint) => Ok(DmarEndpointClass::Endpoint),
        Some(PciFunctionKind::PciBridge) => Ok(DmarEndpointClass::Bridge),
        Some(PciFunctionKind::UnsupportedHeader) => Ok(DmarEndpointClass::Unsupported),
        None => Ok(DmarEndpointClass::Missing),
    }
}

/// Resolves the secondary fabric bus of a PCI bridge from PCI Enumeration evidence only.
///
/// Returns:
/// - `Ok(Some(bus))` when exactly one PCI Enumeration function FirmwareNode and
///   exactly one secondary fabric Bus described by it are present;
/// - `Ok(None)` when evidence is absent (path deferred);
/// - `Err(InconsistentModel)` when duplicate PCI Enumeration function evidence
///   or duplicate secondary buses are observed.
///
/// ACPI / DT firmware evidence on the bridge is ignored for path traversal.
fn secondary_bus_for_bridge<const N: usize, const R: usize>(
    base: &PlatformGraph<N, R>,
    bridge_location: PciLocation,
) -> Result<Option<u8>> {
    // 1. DeviceNode at bridge BDF
    let mut bridge_node_id = None;
    for (id, node) in base.iter_nodes() {
        let PlatformNode::Device(dev) = node else {
            continue;
        };
        match dev.locator {
            DeviceLocator::Pci {
                segment,
                bus,
                device,
                function,
            } if segment == bridge_location.segment()
                && bus == bridge_location.bus()
                && device == bridge_location.device()
                && function == bridge_location.function() =>
            {
                if bridge_node_id.is_some() {
                    return Err(AdapterError::Model(PlatformError::InconsistentModel));
                }
                bridge_node_id = Some(id);
            }
            _ => {}
        }
    }
    let Some(bridge_id) = bridge_node_id else {
        return Ok(None);
    };

    // 2. Exactly one FirmwareNode with FirmwareSource::PciEnumeration that describes
    //    the bridge function. Ignore ACPI/DT routing evidence for bridge traversal.
    let mut bridge_fw_object: Option<(FirmwareSource, u32, u64)> = None;
    for rel in base.iter_relations() {
        if rel.kind != RelationKind::DescribedByFirmware || rel.source != bridge_id {
            continue;
        }
        let target = base.get_node(rel.target).map_err(AdapterError::Model)?;
        if let PlatformNode::Firmware(fw) = target {
            if fw.source != FirmwareSource::PciEnumeration {
                continue;
            }
            if bridge_fw_object.is_some() {
                return Err(AdapterError::Model(PlatformError::InconsistentModel));
            }
            bridge_fw_object = Some((fw.source, fw.source_instance, fw.source_object));
        }
    }
    let Some((fw_source, fw_inst, fw_obj)) = bridge_fw_object else {
        return Ok(None);
    };

    // 3. Exactly one fabric Bus described by the same PCI Enumeration FirmwareNode.
    let mut found_bus: Option<u8> = None;
    for (bus_id, node) in base.iter_nodes() {
        let PlatformNode::Bus(bus) = node else {
            continue;
        };
        if bus.class != BusClass::Pci {
            continue;
        }
        // Fabric buses only (not R6 hosts).
        let Ok(bus_num) = pci_fabric_bus_number(bus.bus_id) else {
            continue;
        };
        if bus.addressing_domain != bridge_location.segment() {
            continue;
        }
        for rel in base.iter_relations() {
            if rel.kind != RelationKind::DescribedByFirmware || rel.source != bus_id {
                continue;
            }
            let target = base.get_node(rel.target).map_err(AdapterError::Model)?;
            if let PlatformNode::Firmware(fw) = target
                && fw.source == fw_source
                && fw.source_instance == fw_inst
                && fw.source_object == fw_obj
            {
                if found_bus.is_some() {
                    return Err(AdapterError::Model(PlatformError::InconsistentModel));
                }
                found_bus = Some(bus_num);
            }
        }
    }
    Ok(found_bus)
}

#[derive(Clone, Copy)]
struct DmarEndpointAssign {
    location: PciLocation,
    unit_id: u32,
    iommu_key: SemanticKey,
    evidence: PciRoutingEvidenceRef,
    include_all: bool,
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_range_loop)]
fn resolve_dmar<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_TABLES: usize,
    const R6_MAX_NODES: usize,
    const R6_MAX_RELATIONS: usize,
    const R6_MAX_OBJECTS: usize,
    const R7_MAX_NODES: usize,
    const R7_MAX_RELATIONS: usize,
    const R7_MAX_OBJECTS: usize,
    const MAX_DEVICES: usize,
    const MAX_ROUTES: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    r6_output: &SemanticAdapterOutput<
        R6_MAX_NODES,
        R6_MAX_RELATIONS,
        R6_MAX_OBJECTS,
        AcpiSemanticReport,
    >,
    r7_output: &SemanticAdapterOutput<
        R7_MAX_NODES,
        R7_MAX_RELATIONS,
        R7_MAX_OBJECTS,
        PciEnumerationReport,
    >,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    devices: &[Option<PciDeviceRef>; MAX_DEVICES],
    device_count: usize,
    routes: &mut [Option<PciDeviceRouteCandidate>; MAX_ROUTES],
    route_count: &mut usize,
    resolved: &mut [bool; MAX_DEVICES],
    deferred: &mut [bool; MAX_DEVICES],
    report: &mut PciDeviceRoutingReport,
) -> Result<()> {
    let mut dmar_table: Option<&AcpiTableEnvelope<'_>> = None;
    for table in catalogue.tables_with_signature(AcpiSignature::DMAR) {
        if dmar_table.is_some() {
            return Err(AdapterError::DuplicateAcpiDmar);
        }
        dmar_table = Some(table);
    }
    let Some(table) = dmar_table else {
        for i in 0..device_count {
            deferred[i] = true;
        }
        return Ok(());
    };

    let body = table.body();
    if body.len() < 12 {
        return Err(AdapterError::InvalidAcpiDmarEnvelope);
    }
    let struct_body = &body[12..];
    let struct_abs = ACPI_DESCRIPTION_HEADER_LENGTH
        .checked_add(12)
        .ok_or(AdapterError::OffsetOverflow)?;

    // Explicit endpoint assignments + INCLUDE_ALL units per segment.
    let mut explicit: [Option<DmarEndpointAssign>; MAX_DMA_MAPPINGS] = [None; MAX_DMA_MAPPINGS];
    let mut explicit_count = 0usize;
    let mut include_all: [Option<(u16, u32, SemanticKey, PciRoutingEvidenceRef)>; MAX_IOMMUS] =
        [None; MAX_IOMMUS];
    let mut include_all_count = 0usize;

    let iter = AcpiDmarStructureIter::new(struct_body, struct_abs);
    for entry in iter {
        let st = entry?;
        if st.structure_type() != DMAR_TYPE_DRHD {
            continue;
        }
        if st.bytes().len() < 16 {
            return Err(AdapterError::InvalidAcpiDmarStructure {
                byte_offset: st.byte_offset(),
            });
        }
        let flags = st.bytes()[4];
        if st.bytes()[5] != 0 || flags & !DMAR_DRHD_INCLUDE_PCI_ALL != 0 {
            return Err(AdapterError::InvalidAcpiDmarStructure {
                byte_offset: st.byte_offset(),
            });
        }
        let segment = u16::from_le_bytes([st.bytes()[6], st.bytes()[7]]);
        let reg_base = read_u64_le(st.bytes(), 8)?;
        if reg_base == 0 {
            return Err(AdapterError::InvalidAcpiDmarStructure {
                byte_offset: st.byte_offset(),
            });
        }
        let include = (flags & DMAR_DRHD_INCLUDE_PCI_ALL) != 0;
        let locator = IommuPhysicalLocator::IntelVtd {
            segment,
            register_base: reg_base,
        };
        let desc = authority
            .find_by_locator(locator)
            .ok_or(AdapterError::MissingIommuSemanticAuthority { locator })?;
        let unit_id = desc.unit_id();
        let unit_key = iommu_key(unit_id);

        // DRHD structure evidence (for INCLUDE_ALL); scopes have their own.
        let drhd_origin = SemanticSourceObjectOrigin::AcpiSubtable {
            table: table.object_id(),
            byte_offset: st.byte_offset(),
            structure_type: crate::platform::adapters::pci_dma::ACPI_STRUCTURE_DMAR_STRUCTURE,
        };
        let drhd_evidence = evidence_for_origin(r6_output, drhd_origin)?;

        if include {
            // INCLUDE_PCI_ALL is itself one structural routing record (not
            // multiplied by the number of Devices it may cover).
            checked_inc(&mut report.routing_records_observed)?;
            checked_inc(&mut report.routing_records_supported)?;
            checked_inc(&mut report.routing_candidates_staged)?;
            if include_all_count >= MAX_IOMMUS {
                return Err(AdapterError::IommuCandidateCapacityExceeded);
            }
            include_all[include_all_count] = Some((segment, unit_id, unit_key, drhd_evidence));
            include_all_count = include_all_count
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
        }

        // Walk scopes.
        let mut pos = 16usize;
        while pos < st.bytes().len() {
            let abs = st
                .byte_offset()
                .checked_add(u32::try_from(pos).map_err(|_| AdapterError::OffsetOverflow)?)
                .ok_or(AdapterError::OffsetOverflow)?;
            if pos + 6 > st.bytes().len() {
                return Err(AdapterError::InvalidAcpiDmarDeviceScope { byte_offset: abs });
            }
            let scope_type = st.bytes()[pos];
            let scope_len = st.bytes()[pos + 1];
            if scope_len < 6 {
                return Err(AdapterError::InvalidAcpiDmarDeviceScope { byte_offset: abs });
            }
            let sl = usize::from(scope_len);
            let send = pos.checked_add(sl).ok_or(AdapterError::OffsetOverflow)?;
            if send > st.bytes().len() {
                return Err(AdapterError::InvalidAcpiDmarDeviceScope { byte_offset: abs });
            }
            let start_bus = st.bytes()[pos + 5];
            let path_bytes = &st.bytes()[pos + 6..send];
            checked_inc(&mut report.routing_records_observed)?;

            let scope_origin = SemanticSourceObjectOrigin::AcpiSubtable {
                table: table.object_id(),
                byte_offset: abs,
                structure_type: ACPI_STRUCTURE_DMAR_DEVICE_SCOPE,
            };

            match scope_type {
                DMAR_SCOPE_TYPE_ENDPOINT => {
                    if path_bytes.is_empty() || path_bytes.len() % 2 != 0 {
                        return Err(AdapterError::InvalidAcpiDmarDeviceScope { byte_offset: abs });
                    }
                    let hop_count = path_bytes.len() / 2;
                    // Capacity is the structural maximum from scope length (u8).
                    if hop_count > MAX_DMAR_PATH_HOPS {
                        return Err(AdapterError::InvalidAcpiDmarDeviceScope { byte_offset: abs });
                    }
                    let mut hops = [PciPathHop {
                        device: 0,
                        function: 0,
                    }; MAX_DMAR_PATH_HOPS];
                    for h in 0..hop_count {
                        let dev = path_bytes[h * 2];
                        let func = path_bytes[h * 2 + 1];
                        if dev > 31 || func > 7 {
                            return Err(AdapterError::InvalidAcpiDmarDeviceScope {
                                byte_offset: abs,
                            });
                        }
                        hops[h] = PciPathHop {
                            device: dev,
                            function: func,
                        };
                    }
                    let location = match resolve_dmar_pci_path(
                        base,
                        r7_output,
                        segment,
                        start_bus,
                        &hops[..hop_count],
                    )? {
                        Some(loc) => loc,
                        None => {
                            // Path deferred: missing intermediate bridge evidence,
                            // missing endpoint, or endpoint scope ending on a bridge.
                            checked_inc(&mut report.routing_records_deferred)?;
                            pos = send;
                            continue;
                        }
                    };

                    let evidence = evidence_for_origin(r6_output, scope_origin)?;
                    // Detect unit conflicts; preserve distinct source-object
                    // evidence even when the unit assignment is identical.
                    let mut evidence_already_staged = false;
                    for ei in 0..explicit_count {
                        if let Some(ex) = explicit[ei]
                            && ex.location == location
                            && !ex.include_all
                        {
                            if ex.unit_id != unit_id {
                                return Err(AdapterError::ConflictingPciDeviceIommuRoute {
                                    location,
                                    existing_unit_id: ex.unit_id,
                                    resolved_unit_id: unit_id,
                                });
                            }
                            if ex.evidence == evidence {
                                evidence_already_staged = true;
                            }
                        }
                    }
                    checked_inc(&mut report.routing_records_supported)?;
                    checked_inc(&mut report.routing_candidates_staged)?;
                    if !evidence_already_staged {
                        if explicit_count >= MAX_DMA_MAPPINGS {
                            return Err(AdapterError::DmarStructureCapacityExceeded);
                        }
                        explicit[explicit_count] = Some(DmarEndpointAssign {
                            location,
                            unit_id,
                            iommu_key: unit_key,
                            evidence,
                            include_all: false,
                        });
                        explicit_count = explicit_count
                            .checked_add(1)
                            .ok_or(AdapterError::OffsetOverflow)?;
                    }
                }
                DMAR_SCOPE_TYPE_BRIDGE => {
                    // Do not elevate sub-hierarchy to all devices.
                    checked_inc(&mut report.routing_records_deferred)?;
                }
                _ => {
                    // IOAPIC / HPET / ACPI namespace / unknown
                    checked_inc(&mut report.routing_records_deferred)?;
                }
            }
            pos = send;
        }
        if pos != st.bytes().len() {
            return Err(AdapterError::InvalidAcpiDmarStructure {
                byte_offset: st.byte_offset(),
            });
        }
    }

    // Validate INCLUDE_ALL: at most one per segment.
    for i in 0..include_all_count {
        let (seg_i, _, _, _) = include_all[i].ok_or(AdapterError::InvalidEncoding)?;
        let mut count = 0u32;
        for j in 0..include_all_count {
            let (seg_j, _, _, _) = include_all[j].ok_or(AdapterError::InvalidEncoding)?;
            if seg_j == seg_i {
                count = count.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
            }
        }
        if count > 1 {
            return Err(AdapterError::MultipleDmarIncludeAllUnits { segment: seg_i });
        }
    }

    // Apply explicit scopes first (one candidate push per staged evidence).
    let mut device_has_explicit = [false; MAX_DEVICES];
    for ei in 0..explicit_count {
        let Some(ex) = explicit[ei] else {
            continue;
        };
        for di in 0..device_count {
            let dev = devices[di].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            if dev.location == ex.location {
                device_has_explicit[di] = true;
                let candidate = PciDeviceRouteCandidate {
                    location: dev.location,
                    device_key: dev.semantic_key,
                    iommu_unit_id: ex.unit_id,
                    iommu_key: ex.iommu_key,
                    evidence: ex.evidence,
                };
                push_route_candidate(routes, route_count, candidate, report)?;
                resolved[di] = true;
            }
        }
        // Endpoint scopes for Devices not present in the enumeration remain
        // supported structural records / candidates; they simply resolve no Device.
    }

    // INCLUDE_PCI_ALL for remaining devices on the segment.
    // Do not re-increment supported/candidates — the INCLUDE_ALL record was
    // counted once when the DRHD was staged.
    for di in 0..device_count {
        if device_has_explicit[di] || resolved[di] {
            continue;
        }
        let dev = devices[di].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let mut match_unit: Option<(u32, SemanticKey, PciRoutingEvidenceRef)> = None;
        for ii in 0..include_all_count {
            let (seg, unit_id, key, evidence) =
                include_all[ii].ok_or(AdapterError::InvalidEncoding)?;
            if seg == dev.location.segment() {
                match_unit = Some((unit_id, key, evidence));
                break;
            }
        }
        if let Some((unit_id, key, evidence)) = match_unit {
            let candidate = PciDeviceRouteCandidate {
                location: dev.location,
                device_key: dev.semantic_key,
                iommu_unit_id: unit_id,
                iommu_key: key,
                evidence,
            };
            push_route_candidate(routes, route_count, candidate, report)?;
            resolved[di] = true;
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// IVRS
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct IvrsRange {
    start: u16,
    end_exclusive: u16,
    unit_id: u32,
    iommu_key: SemanticKey,
    evidence: PciRoutingEvidenceRef,
    segment: u16,
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_range_loop)]
fn resolve_ivrs<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_TABLES: usize,
    const R6_MAX_NODES: usize,
    const R6_MAX_RELATIONS: usize,
    const R6_MAX_OBJECTS: usize,
    const MAX_DEVICES: usize,
    const MAX_ROUTES: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    _base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    r6_output: &SemanticAdapterOutput<
        R6_MAX_NODES,
        R6_MAX_RELATIONS,
        R6_MAX_OBJECTS,
        AcpiSemanticReport,
    >,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    devices: &[Option<PciDeviceRef>; MAX_DEVICES],
    device_count: usize,
    routes: &mut [Option<PciDeviceRouteCandidate>; MAX_ROUTES],
    route_count: &mut usize,
    resolved: &mut [bool; MAX_DEVICES],
    deferred: &mut [bool; MAX_DEVICES],
    report: &mut PciDeviceRoutingReport,
) -> Result<()> {
    let mut ivrs_table: Option<&AcpiTableEnvelope<'_>> = None;
    for table in catalogue.tables_with_signature(AcpiSignature::IVRS) {
        if ivrs_table.is_some() {
            return Err(AdapterError::DuplicateAcpiIvrs);
        }
        ivrs_table = Some(table);
    }
    let Some(table) = ivrs_table else {
        for i in 0..device_count {
            deferred[i] = true;
        }
        return Ok(());
    };

    let body = table.body();
    if body.len() < 12 {
        return Err(AdapterError::InvalidAcpiIvrsEnvelope);
    }
    let struct_body = &body[12..];
    let struct_abs = ACPI_DESCRIPTION_HEADER_LENGTH
        .checked_add(12)
        .ok_or(AdapterError::OffsetOverflow)?;

    let mut ranges: [Option<IvrsRange>; MAX_DMA_MAPPINGS] = [None; MAX_DMA_MAPPINGS];
    let mut range_count = 0usize;

    let iter = AcpiIvrsStructureIter::new(struct_body, struct_abs);
    for entry in iter {
        let st = entry?;
        match st.structure_type() {
            IVHD_TYPE_10 | IVHD_TYPE_11 | IVHD_TYPE_40 => {
                let header_len = match st.structure_type() {
                    IVHD_TYPE_10 => 24usize,
                    _ => 40usize,
                };
                if st.bytes().len() < header_len {
                    return Err(AdapterError::InvalidAcpiIvrsStructure {
                        byte_offset: st.byte_offset(),
                    });
                }
                let reg_base = read_u64_le(st.bytes(), 8)?;
                let segment = u16::from_le_bytes([st.bytes()[16], st.bytes()[17]]);
                if reg_base == 0 {
                    return Err(AdapterError::InvalidAcpiIvrsStructure {
                        byte_offset: st.byte_offset(),
                    });
                }
                let locator = IommuPhysicalLocator::AmdVi {
                    segment,
                    register_base: reg_base,
                };
                let desc = authority
                    .find_by_locator(locator)
                    .ok_or(AdapterError::MissingIommuSemanticAuthority { locator })?;
                let unit_id = desc.unit_id();
                let unit_key = iommu_key(unit_id);

                let mut pos = header_len;
                let mut pending_range_start: Option<(u16, u32)> = None;

                while pos < st.bytes().len() {
                    let abs = st
                        .byte_offset()
                        .checked_add(u32::try_from(pos).map_err(|_| AdapterError::OffsetOverflow)?)
                        .ok_or(AdapterError::OffsetOverflow)?;
                    let elen = ivhd_entry_span(st.bytes(), pos)?;
                    let end = pos.checked_add(elen).ok_or(AdapterError::OffsetOverflow)?;
                    if end > st.bytes().len() {
                        return Err(AdapterError::InvalidAcpiIvrsDeviceEntry { byte_offset: abs });
                    }
                    let etype = st.bytes()[pos];
                    checked_inc(&mut report.routing_records_observed)?;

                    let device_id = if elen >= 3 {
                        u16::from_le_bytes([st.bytes()[pos + 1], st.bytes()[pos + 2]])
                    } else {
                        return Err(AdapterError::InvalidAcpiIvrsDeviceEntry { byte_offset: abs });
                    };

                    let origin = SemanticSourceObjectOrigin::AcpiSubtable {
                        table: table.object_id(),
                        byte_offset: abs,
                        structure_type: ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
                    };

                    match etype {
                        IVHD_ENTRY_SELECT | IVHD_ENTRY_EXT_SELECT => {
                            pending_range_start = None;
                            let evidence = evidence_for_origin(r6_output, origin)?;
                            // One physical Select = one supported record + one candidate.
                            checked_inc(&mut report.routing_records_supported)?;
                            checked_inc(&mut report.routing_candidates_staged)?;
                            push_ivrs_range(
                                &mut ranges,
                                &mut range_count,
                                IvrsRange {
                                    start: device_id,
                                    end_exclusive: device_id.checked_add(1).ok_or(
                                        AdapterError::InvalidIvrsDeviceRange {
                                            segment,
                                            start_requester_id: device_id,
                                        },
                                    )?,
                                    unit_id,
                                    iommu_key: unit_key,
                                    evidence,
                                    segment,
                                },
                            )?;
                        }
                        IVHD_ENTRY_RANGE_START | IVHD_ENTRY_EXT_RANGE_START => {
                            // Range Start is a physical supported record; the
                            // normalized candidate is emitted when Range End closes it.
                            pending_range_start = Some((device_id, abs));
                            checked_inc(&mut report.routing_records_supported)?;
                        }
                        IVHD_ENTRY_RANGE_END => {
                            let Some((start, start_abs)) = pending_range_start else {
                                return Err(AdapterError::InvalidIvrsDeviceRange {
                                    segment,
                                    start_requester_id: device_id,
                                });
                            };
                            pending_range_start = None;
                            if device_id < start {
                                return Err(AdapterError::InvalidIvrsDeviceRange {
                                    segment,
                                    start_requester_id: start,
                                });
                            }
                            let end_exclusive = device_id.checked_add(1).ok_or(
                                AdapterError::InvalidIvrsDeviceRange {
                                    segment,
                                    start_requester_id: start,
                                },
                            )?;
                            // Two physical records (start + end) → one candidate.
                            // Evidence is the start entry origin; end is still a
                            // distinct supported structural record.
                            checked_inc(&mut report.routing_records_supported)?;
                            checked_inc(&mut report.routing_candidates_staged)?;
                            let start_origin = SemanticSourceObjectOrigin::AcpiSubtable {
                                table: table.object_id(),
                                byte_offset: start_abs,
                                structure_type: ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
                            };
                            let evidence = evidence_for_origin(r6_output, start_origin)?;
                            push_ivrs_range(
                                &mut ranges,
                                &mut range_count,
                                IvrsRange {
                                    start,
                                    end_exclusive,
                                    unit_id,
                                    iommu_key: unit_key,
                                    evidence,
                                    segment,
                                },
                            )?;
                            let _ = origin;
                        }
                        IVHD_ENTRY_HID | IVHD_ENTRY_SPECIAL => {
                            pending_range_start = None;
                            checked_inc(&mut report.routing_records_deferred)?;
                        }
                        _ => {
                            // alias / unknown
                            pending_range_start = None;
                            checked_inc(&mut report.routing_records_deferred)?;
                        }
                    }
                    pos = end;
                }
                if let Some((start_rid, _)) = pending_range_start {
                    return Err(AdapterError::InvalidIvrsDeviceRange {
                        segment,
                        start_requester_id: start_rid,
                    });
                }
                if pos != st.bytes().len() {
                    return Err(AdapterError::InvalidAcpiIvrsStructure {
                        byte_offset: st.byte_offset(),
                    });
                }
            }
            _ => {}
        }
    }

    // Apply ranges to devices. Multiple staged ranges with the same unit but
    // distinct source-object evidence each produce a DescribedByFirmware edge.
    for di in 0..device_count {
        let dev = devices[di].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let rid = PciRequesterId::from_location(dev.location).value();
        let mut chosen_unit: Option<u32> = None;
        for ri in 0..range_count {
            let Some(r) = ranges[ri] else {
                continue;
            };
            if r.segment != dev.location.segment() {
                continue;
            }
            if rid >= r.start && rid < r.end_exclusive {
                if let Some(prev_unit) = chosen_unit
                    && prev_unit != r.unit_id
                {
                    return Err(AdapterError::ConflictingPciDeviceIommuRoute {
                        location: dev.location,
                        existing_unit_id: prev_unit,
                        resolved_unit_id: r.unit_id,
                    });
                }
                chosen_unit = Some(r.unit_id);
                let candidate = PciDeviceRouteCandidate {
                    location: dev.location,
                    device_key: dev.semantic_key,
                    iommu_unit_id: r.unit_id,
                    iommu_key: r.iommu_key,
                    evidence: r.evidence,
                };
                push_route_candidate(routes, route_count, candidate, report)?;
                resolved[di] = true;
            }
        }
    }

    Ok(())
}

#[allow(clippy::needless_range_loop)]
fn push_ivrs_range<const MAX_DMA_MAPPINGS: usize>(
    ranges: &mut [Option<IvrsRange>; MAX_DMA_MAPPINGS],
    range_count: &mut usize,
    new: IvrsRange,
) -> Result<()> {
    // Reject overlapping ownership by different units on the same segment.
    for i in 0..*range_count {
        if let Some(existing) = ranges[i]
            && existing.segment == new.segment
            && existing.start < new.end_exclusive
            && new.start < existing.end_exclusive
        {
            if existing.unit_id != new.unit_id {
                return Err(AdapterError::InvalidIvrsDeviceRange {
                    segment: new.segment,
                    start_requester_id: new.start,
                });
            }
            // Identical span + same unit:
            // - same evidence → reuse the mapping (do not stage twice)
            // - different evidence → keep an additional candidate so both
            //   source-object origins survive as DescribedByFirmware edges
            if existing.start == new.start && existing.end_exclusive == new.end_exclusive {
                if existing.evidence == new.evidence {
                    return Ok(());
                }
                // Fall through to insert the additional evidence candidate.
                continue;
            }
            // Nested / partial overlap same unit: reject nested ranges.
            return Err(AdapterError::InvalidIvrsDeviceRange {
                segment: new.segment,
                start_requester_id: new.start,
            });
        }
    }
    if *range_count >= MAX_DMA_MAPPINGS {
        return Err(AdapterError::IvrsEntryCapacityExceeded);
    }
    ranges[*range_count] = Some(new);
    *range_count = range_count
        .checked_add(1)
        .ok_or(AdapterError::OffsetOverflow)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// LE readers
// ---------------------------------------------------------------------------

fn checked_remaining(length: usize, offset: usize) -> Result<u64> {
    let rem = length
        .checked_sub(offset)
        .ok_or(AdapterError::OffsetOverflow)?;
    crate::platform::adapters::semantic::usize_to_u64(rem)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32> {
    let end = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: crate::platform::adapters::semantic::usize_to_u64(offset)?,
            needed: 4,
            remaining: checked_remaining(bytes.len(), offset)?,
        });
    }
    Ok(u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64> {
    let end = offset.checked_add(8).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: crate::platform::adapters::semantic::usize_to_u64(offset)?,
            needed: 8,
            remaining: checked_remaining(bytes.len(), offset)?,
        });
    }
    Ok(u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]))
}
