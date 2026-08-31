//! ACPI PCI MSI routing topology decoding (P2-R9).
//!
//! Discovers MSI InterruptDomainNodes and resolves Device ServedByInterruptDomain
//! routes. Does not enable MSI/MSI-X or program ITS/remapping hardware.

use crate::platform::attributes::ArchitectureClass;
use crate::platform::node::IommuUnitNode;
use crate::platform::{
    FirmwareSource, PlatformError, PlatformGraph, PlatformNode, RelationKind, SemanticKey,
};

use crate::platform::adapters::acpi::{
    ACPI_DESCRIPTION_HEADER_LENGTH, AcpiObjectId, AcpiSignature, AcpiTableCatalogue,
};
use crate::platform::adapters::acpi_pci_dma::{AcpiIortNode, AcpiIortNodeIter, iort_input_range, parse_iort_mappings};
use crate::platform::adapters::acpi_semantic::{AcpiSemanticReport, AcpiSubtableIter};
use crate::platform::adapters::contract::{AdapterOutput, AdapterReport};
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{
    AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId, FragmentNodeId,
    FragmentRelation,
};
use crate::platform::adapters::pci_device_routing::{
    PciDeviceRoutingReport, PciRequesterId, validate_r6_source_identity,
};
use crate::platform::adapters::pci_dma::{
    ACPI_STRUCTURE_DMAR_DEVICE_SCOPE, ACPI_STRUCTURE_DMAR_STRUCTURE,
    ACPI_STRUCTURE_IORT_ID_MAPPING, ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
    ACPI_STRUCTURE_IVRS_STRUCTURE, IommuSemanticAuthorityMap,
};
use crate::platform::adapters::pci_msi::{
    MsiCapablePciDevice, MsiDomainPhysicalLocator, MsiDomainSemanticAuthorityMap,
    MsiDomainSemanticDescriptor, MsiRouteAssignmentCandidate, MsiRouteEvidenceCandidate,
    PciMsiRoutingMode, PciMsiSemanticOutput, PciMsiSemanticReport, collect_msi_capable_pci_devices,
    empty_msi_output, msi_interrupt_domain_node, push_msi_route, sort_msi_evidence_order,
    try_seed_source_object_map,
};
use crate::platform::adapters::semantic::{
    SemanticAdapterOutput, SemanticSourceObjectOrigin, emit_described_by_firmware,
    emit_firmware_node, emit_interrupt_domain, provenance_for, validate_semantic_output,
};

const MADT_GIC_ITS: u8 = 0x0F;
const MADT_GIC_ITS_LENGTH: u8 = 20;
const IORT_TYPE_ITS_GROUP: u8 = 0;
const IORT_TYPE_PCI_ROOT_COMPLEX: u8 = 2;

/// Explicit configuration for ACPI PCI MSI routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcpiPciMsiConfig {
    architecture: ArchitectureClass,
    mode: PciMsiRoutingMode,
}

impl AcpiPciMsiConfig {
    /// Constructs an explicit MSI routing configuration.
    pub const fn new(architecture: ArchitectureClass, mode: PciMsiRoutingMode) -> Self {
        AcpiPciMsiConfig { architecture, mode }
    }
    /// Target architecture class.
    pub const fn architecture(self) -> ArchitectureClass {
        self.architecture
    }
    /// MSI routing operating mode.
    pub const fn mode(self) -> PciMsiRoutingMode {
        self.mode
    }
}

#[derive(Clone, Copy)]
struct MadtItsEntry {
    its_id: u32,
    register_base: u64,
    byte_offset: u32,
    table_object: AcpiObjectId,
}

#[derive(Clone, Copy)]
struct StagedDomain {
    descriptor: MsiDomainSemanticDescriptor,
    controller_origin: SemanticSourceObjectOrigin,
}

/// Decodes ACPI PCI MSI routing into an atomic semantic fragment.
#[allow(clippy::too_many_arguments)] // R5–R9 capacity params + authority maps + R8
#[allow(clippy::needless_range_loop)] // fixed Option[] MADT/IORT staging buffers
pub fn decode_acpi_pci_msi_semantics<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_TABLES: usize,
    const PREPARED_MAX_NODES: usize,
    const PREPARED_MAX_RELATIONS: usize,
    const PREPARED_MAX_OBJECTS: usize,
    const R8_MAX_NODES: usize,
    const R8_MAX_RELATIONS: usize,
    const R8_MAX_OBJECTS: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_DEVICES: usize,
    const MAX_DOMAINS: usize,
    const MAX_MAPPINGS: usize,
    const MAX_IOMMUS: usize,
>(
    fragment_id: FragmentId,
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    prepared: &SemanticAdapterOutput<
        PREPARED_MAX_NODES,
        PREPARED_MAX_RELATIONS,
        PREPARED_MAX_OBJECTS,
        AcpiSemanticReport,
    >,
    r8_routing: &SemanticAdapterOutput<
        R8_MAX_NODES,
        R8_MAX_RELATIONS,
        R8_MAX_OBJECTS,
        PciDeviceRoutingReport,
    >,
    iommu_authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    msi_authority: &MsiDomainSemanticAuthorityMap<MAX_DOMAINS>,
    config: AcpiPciMsiConfig,
) -> Result<PciMsiSemanticOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS>> {
    validate_r6_source_identity(prepared, FirmwareSource::Acpi, catalogue.source_instance())?;
    if prepared.source_objects().source() != FirmwareSource::Acpi
        || prepared.source_objects().source_instance() != catalogue.source_instance()
    {
        return Err(AdapterError::PciMsiPreparedSourceMismatch);
    }
    // R8 output must share the same ACPI source identity (even when empty).
    if r8_routing.adapter().fragment().source() != FirmwareSource::Acpi
        || r8_routing.adapter().fragment().source_instance() != catalogue.source_instance()
    {
        return Err(AdapterError::PciMsiPreparedSourceMismatch);
    }

    if matches!(config.mode(), PciMsiRoutingMode::Disabled) {
        return empty_msi_output(
            fragment_id,
            FirmwareSource::Acpi,
            catalogue.source_instance(),
            PciMsiSemanticReport::default(),
        );
    }

    let mut report = PciMsiSemanticReport::default();
    let mut considered = 0u32;
    let mut capable = 0u32;
    let mut incapable = 0u32;
    let (devices, device_count) = collect_msi_capable_pci_devices::<
        BASE_MAX_NODES,
        BASE_MAX_RELATIONS,
        MAX_DEVICES,
    >(base, &mut considered, &mut capable, &mut incapable)?;
    report.pci_devices_considered = considered;
    report.msi_capable_devices = capable;
    report.msi_incapable_devices = incapable;

    let mut domains: [Option<StagedDomain>; MAX_DOMAINS] = [None; MAX_DOMAINS];
    let mut domain_count = 0usize;
    let mut assignments: [Option<MsiRouteAssignmentCandidate>; MAX_MAPPINGS] = [None; MAX_MAPPINGS];
    let mut assignment_count = 0usize;
    let mut evidence: [Option<MsiRouteEvidenceCandidate>; MAX_MAPPINGS] = [None; MAX_MAPPINGS];
    let mut evidence_count = 0usize;
    let mut deferred: [bool; MAX_DEVICES] = [false; MAX_DEVICES];

    match config.architecture() {
        ArchitectureClass::Aarch64 => {
            let mut its: [Option<MadtItsEntry>; MAX_DOMAINS] = [None; MAX_DOMAINS];
            let mut its_count = 0usize;
            scan_madt_its(catalogue, &mut its, &mut its_count, &mut report)?;
            for i in 0..its_count {
                let e = its[i].ok_or(AdapterError::InvalidEncoding)?;
                PciMsiSemanticReport::bump(&mut report.msi_controllers_observed)?;
                let locator = MsiDomainPhysicalLocator::ArmGicIts {
                    register_base: e.register_base,
                };
                let desc = *msi_authority
                    .find_by_locator(locator)
                    .ok_or(AdapterError::MissingMsiDomainSemanticAuthority { locator })?;
                stage_domain(
                    &mut domains,
                    &mut domain_count,
                    StagedDomain {
                        descriptor: desc,
                        controller_origin: SemanticSourceObjectOrigin::AcpiSubtable {
                            table: e.table_object,
                            byte_offset: e.byte_offset,
                            structure_type: MADT_GIC_ITS,
                        },
                    },
                )?;
            }
            resolve_iort(
                catalogue,
                &its,
                its_count,
                msi_authority,
                &devices,
                device_count,
                &mut domains,
                &mut domain_count,
                &mut assignments,
                &mut assignment_count,
                &mut evidence,
                &mut evidence_count,
                &mut report,
            )?;
        }
        ArchitectureClass::X86_64 => {
            resolve_x86(
                base,
                prepared,
                r8_routing,
                iommu_authority,
                msi_authority,
                &devices,
                device_count,
                &mut domains,
                &mut domain_count,
                &mut assignments,
                &mut assignment_count,
                &mut evidence,
                &mut evidence_count,
                &mut deferred,
                &mut report,
            )?;
        }
        ArchitectureClass::RiscV64 => {
            for _ in catalogue.tables_with_signature(AcpiSignature::MADT) {
                PciMsiSemanticReport::bump(&mut report.routing_records_observed)?;
                PciMsiSemanticReport::bump(&mut report.routing_records_deferred)?;
            }
            for _ in 0..device_count {
                PciMsiSemanticReport::bump(&mut report.devices_deferred)?;
            }
            return empty_msi_output(
                fragment_id,
                FirmwareSource::Acpi,
                catalogue.source_instance(),
                report,
            );
        }
        _ => {
            for _ in 0..device_count {
                PciMsiSemanticReport::bump(&mut report.devices_deferred)?;
            }
            return empty_msi_output(
                fragment_id,
                FirmwareSource::Acpi,
                catalogue.source_instance(),
                report,
            );
        }
    }

    classify_outcomes(
        &devices,
        device_count,
        &assignments,
        assignment_count,
        &deferred,
        &mut report,
    )?;

    emit_fragment(
        fragment_id,
        prepared,
        catalogue.source_instance(),
        &domains,
        domain_count,
        &assignments,
        assignment_count,
        &evidence,
        evidence_count,
        report,
    )
}

#[allow(clippy::needless_range_loop)] // fixed Option[] ITS entry slots
fn scan_madt_its<const MAX_TABLES: usize, const MAX_DOMAINS: usize>(
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    out: &mut [Option<MadtItsEntry>; MAX_DOMAINS],
    count: &mut usize,
    report: &mut PciMsiSemanticReport,
) -> Result<()> {
    for table in catalogue.tables_with_signature(AcpiSignature::MADT) {
        let body = table.body();
        if body.len() < 8 {
            return Err(AdapterError::InvalidLength);
        }
        let sub = &body[8..];
        let body_off = ACPI_DESCRIPTION_HEADER_LENGTH
            .checked_add(8)
            .ok_or(AdapterError::OffsetOverflow)?;
        for entry in AcpiSubtableIter::new(table.object_id(), sub, body_off) {
            let st = entry?;
            if st.structure_type() != MADT_GIC_ITS {
                continue;
            }
            PciMsiSemanticReport::bump(&mut report.routing_records_observed)?;
            if st.length() != MADT_GIC_ITS_LENGTH || st.bytes().len() != 20 {
                return Err(AdapterError::InvalidLength);
            }
            let b = st.bytes();
            if u16::from_le_bytes([b[2], b[3]]) != 0 {
                return Err(AdapterError::InvalidEncoding);
            }
            if u32::from_le_bytes([b[16], b[17], b[18], b[19]]) != 0 {
                return Err(AdapterError::InvalidEncoding);
            }
            let its_id = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
            let register_base =
                u64::from_le_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]);
            if register_base == 0 {
                return Err(AdapterError::InvalidEncoding);
            }
            for i in 0..*count {
                let p = out[i].ok_or(AdapterError::InvalidEncoding)?;
                if p.its_id == its_id {
                    return Err(AdapterError::DuplicateMadtGicItsId { its_id });
                }
                if p.register_base == register_base {
                    return Err(AdapterError::DuplicateMadtGicItsBase { register_base });
                }
            }
            if *count >= MAX_DOMAINS {
                return Err(AdapterError::MsiControllerCandidateCapacityExceeded);
            }
            out[*count] = Some(MadtItsEntry {
                its_id,
                register_base,
                byte_offset: st.byte_offset(),
                table_object: table.object_id(),
            });
            *count = count.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
            PciMsiSemanticReport::bump(&mut report.routing_records_supported)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)] // multi-buffer IORT node/mapping resolution
#[allow(clippy::needless_range_loop)] // fixed Option[] ITS/device/route tables
fn resolve_iort<
    const MAX_TABLES: usize,
    const MAX_DEVICES: usize,
    const MAX_DOMAINS: usize,
    const MAX_MAPPINGS: usize,
>(
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    its: &[Option<MadtItsEntry>; MAX_DOMAINS],
    its_count: usize,
    msi_authority: &MsiDomainSemanticAuthorityMap<MAX_DOMAINS>,
    devices: &[Option<MsiCapablePciDevice>; MAX_DEVICES],
    device_count: usize,
    domains: &mut [Option<StagedDomain>; MAX_DOMAINS],
    domain_count: &mut usize,
    assignments: &mut [Option<MsiRouteAssignmentCandidate>; MAX_MAPPINGS],
    assignment_count: &mut usize,
    evidence: &mut [Option<MsiRouteEvidenceCandidate>; MAX_MAPPINGS],
    evidence_count: &mut usize,
    report: &mut PciMsiSemanticReport,
) -> Result<()> {
    let mut seen_iort = 0u32;
    for table in catalogue.tables_with_signature(AcpiSignature::IORT) {
        seen_iort = seen_iort
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        if seen_iort > 1 {
            return Err(AdapterError::DuplicateAcpiIort);
        }
        let body = table.body();
        if body.len() < 12 {
            return Err(AdapterError::InvalidAcpiIortEnvelope);
        }
        let node_count = read_u32(body, 0)?;
        let node_offset = read_u32(body, 4)?;
        if read_u32(body, 8)? != 0 {
            return Err(AdapterError::InvalidAcpiIortEnvelope);
        }
        let iter = AcpiIortNodeIter::try_new(
            table.bytes(),
            body,
            ACPI_DESCRIPTION_HEADER_LENGTH,
            node_count,
            node_offset,
        )?;
        let mut nodes: [Option<AcpiIortNode<'_>>; MAX_MAPPINGS] = [None; MAX_MAPPINGS];
        let mut ncount = 0usize;
        for e in iter {
            let n = e?;
            if ncount >= MAX_MAPPINGS {
                return Err(AdapterError::IortNodeCapacityExceeded);
            }
            nodes[ncount] = Some(n);
            ncount += 1;
        }

        for i in 0..ncount {
            let n = nodes[i].ok_or(AdapterError::InvalidEncoding)?;
            if n.node_type() != IORT_TYPE_ITS_GROUP {
                continue;
            }
            PciMsiSemanticReport::bump(&mut report.routing_records_observed)?;
            let (first, count) = parse_its_ids(&n)?;
            if count == 0 {
                return Err(AdapterError::InvalidIortItsGroup {
                    node_offset: n.byte_offset(),
                });
            }
            if count > 1 {
                PciMsiSemanticReport::bump(&mut report.routing_records_deferred)?;
                PciMsiSemanticReport::bump(&mut report.multi_controller_groups_deferred)?;
                continue;
            }
            let madt = find_its(its, its_count, first)
                .ok_or(AdapterError::MissingMadtGicIts { its_id: first })?;
            let locator = MsiDomainPhysicalLocator::ArmGicIts {
                register_base: madt.register_base,
            };
            let desc = *msi_authority
                .find_by_locator(locator)
                .ok_or(AdapterError::MissingMsiDomainSemanticAuthority { locator })?;
            stage_domain(
                domains,
                domain_count,
                StagedDomain {
                    descriptor: desc,
                    controller_origin: SemanticSourceObjectOrigin::AcpiSubtable {
                        table: madt.table_object,
                        byte_offset: madt.byte_offset,
                        structure_type: MADT_GIC_ITS,
                    },
                },
            )?;
            PciMsiSemanticReport::bump(&mut report.routing_records_supported)?;
        }

        for i in 0..ncount {
            let rc = nodes[i].ok_or(AdapterError::InvalidEncoding)?;
            if rc.node_type() != IORT_TYPE_PCI_ROOT_COMPLEX {
                continue;
            }
            if rc.bytes().len() < 36 {
                return Err(AdapterError::InvalidAcpiIortNode {
                    byte_offset: rc.byte_offset(),
                });
            }
            let raw_segment = read_u32(rc.bytes(), 28)?;
            let segment = u16::try_from(raw_segment)
                .map_err(|_| AdapterError::InvalidIortPciSegment { value: raw_segment })?;
            let (maps, mcount) = parse_iort_mappings::<MAX_MAPPINGS>(&rc)?;
            for mi in 0..mcount {
                let m = maps[mi].ok_or(AdapterError::InvalidEncoding)?;
                PciMsiSemanticReport::bump(&mut report.routing_records_observed)?;
                let target = find_node(&nodes, ncount, m.output_reference).ok_or(
                    AdapterError::InvalidAcpiIortOutputReference {
                        byte_offset: m.byte_offset,
                        output_reference: m.output_reference,
                    },
                )?;
                if target.node_type() != IORT_TYPE_ITS_GROUP {
                    PciMsiSemanticReport::bump(&mut report.routing_records_deferred)?;
                    continue;
                }
                let (first, count) = parse_its_ids(&target)?;
                if count != 1 {
                    PciMsiSemanticReport::bump(&mut report.routing_records_deferred)?;
                    if count > 1 {
                        PciMsiSemanticReport::bump(&mut report.multi_controller_groups_deferred)?;
                    }
                    continue;
                }
                let madt = find_its(its, its_count, first)
                    .ok_or(AdapterError::MissingMadtGicIts { its_id: first })?;
                let locator = MsiDomainPhysicalLocator::ArmGicIts {
                    register_base: madt.register_base,
                };
                let desc = *msi_authority
                    .find_by_locator(locator)
                    .ok_or(AdapterError::MissingMsiDomainSemanticAuthority { locator })?;
                PciMsiSemanticReport::bump(&mut report.routing_records_supported)?;
                let (start, end) = iort_input_range(m)?;
                for di in 0..device_count {
                    let dev = devices[di].ok_or(AdapterError::InvalidEncoding)?;
                    if dev.location.segment() != segment {
                        continue;
                    }
                    let rid = u32::from(PciRequesterId::from_location(dev.location).value());
                    if rid < start || rid >= end {
                        continue;
                    }
                    // Conflict between different domains uses AmbiguousIortMsiMapping.
                    for ai in 0..*assignment_count {
                        if let Some(ex) = assignments[ai]
                            && ex.location == dev.location
                            && ex.domain_id != desc.domain_id()
                        {
                            PciMsiSemanticReport::bump(&mut report.conflicting_routes)?;
                            return Err(AdapterError::AmbiguousIortMsiMapping {
                                segment: dev.location.segment(),
                                requester_id: PciRequesterId::from_location(dev.location).value(),
                            });
                        }
                    }
                    push_msi_route(
                        assignments,
                        assignment_count,
                        evidence,
                        evidence_count,
                        dev.location,
                        dev.semantic_key,
                        desc.domain_id(),
                        SemanticSourceObjectOrigin::AcpiSubtable {
                            table: table.object_id(),
                            byte_offset: m.byte_offset,
                            structure_type: ACPI_STRUCTURE_IORT_ID_MAPPING,
                        },
                        report,
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)] // multi-buffer x86 remapping resolution
#[allow(clippy::needless_range_loop)] // fixed Option[] device/domain tables
fn resolve_x86<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const PREPARED_MAX_NODES: usize,
    const PREPARED_MAX_RELATIONS: usize,
    const PREPARED_MAX_OBJECTS: usize,
    const R8_MAX_NODES: usize,
    const R8_MAX_RELATIONS: usize,
    const R8_MAX_OBJECTS: usize,
    const MAX_DEVICES: usize,
    const MAX_DOMAINS: usize,
    const MAX_MAPPINGS: usize,
    const MAX_IOMMUS: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    prepared: &SemanticAdapterOutput<
        PREPARED_MAX_NODES,
        PREPARED_MAX_RELATIONS,
        PREPARED_MAX_OBJECTS,
        AcpiSemanticReport,
    >,
    r8_routing: &SemanticAdapterOutput<
        R8_MAX_NODES,
        R8_MAX_RELATIONS,
        R8_MAX_OBJECTS,
        PciDeviceRoutingReport,
    >,
    iommu_authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    msi_authority: &MsiDomainSemanticAuthorityMap<MAX_DOMAINS>,
    devices: &[Option<MsiCapablePciDevice>; MAX_DEVICES],
    device_count: usize,
    domains: &mut [Option<StagedDomain>; MAX_DOMAINS],
    domain_count: &mut usize,
    assignments: &mut [Option<MsiRouteAssignmentCandidate>; MAX_MAPPINGS],
    assignment_count: &mut usize,
    evidence: &mut [Option<MsiRouteEvidenceCandidate>; MAX_MAPPINGS],
    evidence_count: &mut usize,
    deferred: &mut [bool; MAX_DEVICES],
    report: &mut PciMsiSemanticReport,
) -> Result<()> {
    for di in 0..device_count {
        let dev = devices[di].ok_or(AdapterError::InvalidEncoding)?;
        match device_iommu(base, dev.semantic_key)? {
            IommuHit::None => {
                deferred[di] = true;
            }
            IommuHit::Multiple => {
                return Err(AdapterError::Model(PlatformError::MultipleParentsForbidden));
            }
            IommuHit::NotIommu => {
                return Err(AdapterError::Model(PlatformError::InconsistentModel));
            }
            IommuHit::One(unit) => {
                PciMsiSemanticReport::bump(&mut report.x86_remapping_units_observed)?;
                if !unit.interrupt_remapping {
                    deferred[di] = true;
                    continue;
                }
                let iommu_desc = iommu_authority
                    .find_by_unit_id(unit.unit_id)
                    .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
                let locator = MsiDomainPhysicalLocator::X86InterruptRemapping {
                    iommu: iommu_desc.locator(),
                };
                let msi_desc = *msi_authority
                    .find_by_locator(locator)
                    .ok_or(AdapterError::MissingMsiDomainSemanticAuthority { locator })?;

                // Controller evidence: Iommu DescribedByFirmware DRHD/IVHD on prepared R6.
                let Some(controller_origin) =
                    find_x86_controller_evidence(base, prepared, unit.unit_id)?
                else {
                    deferred[di] = true;
                    continue;
                };
                // Mapping evidence: all distinct R8 Device→firmware mapping origins.
                let (mapping_origins, mapping_count) =
                    collect_x86_mapping_evidence::<
                        MAX_MAPPINGS,
                        PREPARED_MAX_NODES,
                        PREPARED_MAX_RELATIONS,
                        PREPARED_MAX_OBJECTS,
                        R8_MAX_NODES,
                        R8_MAX_RELATIONS,
                        R8_MAX_OBJECTS,
                    >(prepared, r8_routing, dev.semantic_key)?;
                if mapping_count == 0 {
                    deferred[di] = true;
                    continue;
                }

                stage_domain(
                    domains,
                    domain_count,
                    StagedDomain {
                        descriptor: msi_desc,
                        controller_origin,
                    },
                )?;
                for mi in 0..mapping_count {
                    let mapping_origin =
                        mapping_origins[mi].ok_or(AdapterError::InvalidEncoding)?;
                    push_msi_route(
                        assignments,
                        assignment_count,
                        evidence,
                        evidence_count,
                        dev.location,
                        dev.semantic_key,
                        msi_desc.domain_id(),
                        mapping_origin,
                        report,
                    )?;
                }
                PciMsiSemanticReport::bump(&mut report.x86_remapping_units_supported)?;
            }
        }
    }
    Ok(())
}

/// Locates DRHD/IVHD controller origin for an IOMMU unit via base-graph evidence.
fn find_x86_controller_evidence<
    const N: usize,
    const R: usize,
    const PN: usize,
    const PR: usize,
    const PO: usize,
>(
    base: &PlatformGraph<N, R>,
    prepared: &SemanticAdapterOutput<PN, PR, PO, AcpiSemanticReport>,
    unit_id: u32,
) -> Result<Option<SemanticSourceObjectOrigin>> {
    let mut iommu_id = None;
    for (id, node) in base.iter_nodes() {
        if let PlatformNode::Iommu(unit) = node
            && unit.unit_id == unit_id
        {
            iommu_id = Some(id);
            break;
        }
    }
    let Some(iommu_id) = iommu_id else {
        return Ok(None);
    };
    let mut found: Option<SemanticSourceObjectOrigin> = None;
    for rel in base.iter_relations() {
        if rel.kind != RelationKind::DescribedByFirmware || rel.source != iommu_id {
            continue;
        }
        let target = base.get_node(rel.target).map_err(AdapterError::Model)?;
        let PlatformNode::Firmware(fw) = target else {
            continue;
        };
        if fw.source != FirmwareSource::Acpi {
            continue;
        }
        let mut origin = None;
        for binding in prepared.source_objects().iter() {
            if binding.id().value() == fw.source_object {
                origin = Some(binding.origin());
                break;
            }
        }
        let Some(origin) = origin else {
            continue;
        };
        if let SemanticSourceObjectOrigin::AcpiSubtable {
            structure_type: ACPI_STRUCTURE_DMAR_STRUCTURE | ACPI_STRUCTURE_IVRS_STRUCTURE,
            ..
        } = origin
        {
            if found.is_some() && found != Some(origin) {
                // Ambiguous controller evidence → defer caller.
                return Ok(None);
            }
            found = Some(origin);
        }
    }
    Ok(found)
}

/// Collects all distinct DMAR/IVRS mapping origins for a Device from R8 output.
#[allow(clippy::needless_range_loop)] // fixed Option[] evidence slots
fn collect_x86_mapping_evidence<
    const MAX_EVIDENCE: usize,
    const PN: usize,
    const PR: usize,
    const PO: usize,
    const R8N: usize,
    const R8R: usize,
    const R8O: usize,
>(
    prepared: &SemanticAdapterOutput<PN, PR, PO, AcpiSemanticReport>,
    r8_routing: &SemanticAdapterOutput<R8N, R8R, R8O, PciDeviceRoutingReport>,
    device_key: SemanticKey,
) -> Result<([Option<SemanticSourceObjectOrigin>; MAX_EVIDENCE], usize)> {
    let mut out: [Option<SemanticSourceObjectOrigin>; MAX_EVIDENCE] = [None; MAX_EVIDENCE];
    let mut count = 0usize;
    for rel in r8_routing.adapter().fragment().iter_relations() {
        if rel.kind != AdapterRelationKind::DescribedByFirmware {
            continue;
        }
        let FragmentEndpoint::External(src) = rel.source else {
            continue;
        };
        if src != device_key {
            continue;
        }
        let FragmentEndpoint::External(tgt) = rel.target else {
            continue;
        };
        let SemanticKey::Firmware {
            source: FirmwareSource::Acpi,
            source_object,
            ..
        } = tgt
        else {
            continue;
        };
        let mut origin = None;
        for binding in prepared.source_objects().iter() {
            if binding.id().value() == source_object {
                origin = Some(binding.origin());
                break;
            }
        }
        let Some(origin) = origin else {
            continue;
        };
        if let SemanticSourceObjectOrigin::AcpiSubtable {
            structure_type:
                ACPI_STRUCTURE_DMAR_DEVICE_SCOPE
                | ACPI_STRUCTURE_DMAR_STRUCTURE
                | ACPI_STRUCTURE_IVRS_DEVICE_ENTRY
                | ACPI_STRUCTURE_IVRS_STRUCTURE,
            ..
        } = origin
        {
            let mut already = false;
            for i in 0..count {
                if out[i] == Some(origin) {
                    already = true;
                    break;
                }
            }
            if already {
                continue;
            }
            if count >= MAX_EVIDENCE {
                return Err(AdapterError::MsiRoutingCandidateCapacityExceeded);
            }
            out[count] = Some(origin);
            count = count.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
        }
    }
    Ok((out, count))
}

enum IommuHit {
    None,
    Multiple,
    NotIommu,
    One(IommuUnitNode),
}

fn device_iommu<const N: usize, const R: usize>(
    base: &PlatformGraph<N, R>,
    device_key: SemanticKey,
) -> Result<IommuHit> {
    let mut device_id = None;
    for (id, node) in base.iter_nodes() {
        if node.semantic_key() == device_key {
            device_id = Some(id);
            break;
        }
    }
    let Some(device_id) = device_id else {
        return Ok(IommuHit::None);
    };
    let mut found: Option<IommuUnitNode> = None;
    for rel in base.iter_relations() {
        if rel.kind != RelationKind::ManagedByIommu {
            continue;
        }
        if rel.source != device_id {
            continue;
        }
        let target = base.get_node(rel.target).map_err(AdapterError::Model)?;
        match target {
            PlatformNode::Iommu(unit) => {
                if found.is_some() {
                    return Ok(IommuHit::Multiple);
                }
                found = Some(*unit);
            }
            _ => return Ok(IommuHit::NotIommu),
        }
    }
    Ok(found.map(IommuHit::One).unwrap_or(IommuHit::None))
}

#[allow(clippy::needless_range_loop)] // fixed Option[] route outcome classification
fn classify_outcomes<const MAX_DEVICES: usize, const MAX_MAPPINGS: usize>(
    devices: &[Option<MsiCapablePciDevice>; MAX_DEVICES],
    device_count: usize,
    assignments: &[Option<MsiRouteAssignmentCandidate>; MAX_MAPPINGS],
    assignment_count: usize,
    deferred: &[bool; MAX_DEVICES],
    report: &mut PciMsiSemanticReport,
) -> Result<()> {
    report.devices_routed = 0;
    report.devices_unmapped = 0;
    report.devices_deferred = 0;
    for di in 0..device_count {
        let dev = devices[di].ok_or(AdapterError::InvalidEncoding)?;
        if deferred[di] {
            PciMsiSemanticReport::bump(&mut report.devices_deferred)?;
            continue;
        }
        let mut hit = false;
        for ri in 0..assignment_count {
            if let Some(r) = assignments[ri]
                && r.location == dev.location
            {
                hit = true;
                break;
            }
        }
        if hit {
            PciMsiSemanticReport::bump(&mut report.devices_routed)?;
        } else {
            PciMsiSemanticReport::bump(&mut report.devices_unmapped)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)] // fragment emission over multi-capacity buffers
#[allow(clippy::needless_range_loop)] // fixed Option[] domain handle lookup tables
fn emit_fragment<
    const PREPARED_MAX_NODES: usize,
    const PREPARED_MAX_RELATIONS: usize,
    const PREPARED_MAX_OBJECTS: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_DOMAINS: usize,
    const MAX_MAPPINGS: usize,
>(
    fragment_id: FragmentId,
    prepared: &SemanticAdapterOutput<
        PREPARED_MAX_NODES,
        PREPARED_MAX_RELATIONS,
        PREPARED_MAX_OBJECTS,
        AcpiSemanticReport,
    >,
    source_instance: u32,
    domains: &[Option<StagedDomain>; MAX_DOMAINS],
    domain_count: usize,
    assignments: &[Option<MsiRouteAssignmentCandidate>; MAX_MAPPINGS],
    assignment_count: usize,
    evidence: &[Option<MsiRouteEvidenceCandidate>; MAX_MAPPINGS],
    evidence_count: usize,
    mut report: PciMsiSemanticReport,
) -> Result<PciMsiSemanticOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS>> {
    let mut objects =
        try_seed_source_object_map::<PREPARED_MAX_OBJECTS, MAX_OBJECTS>(prepared.source_objects())?;
    let mut builder = AdapterFragmentBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(
        fragment_id,
        FirmwareSource::Acpi,
        source_instance,
    )?;
    let mut adapter_report = AdapterReport::default();

    let mut domain_handles: [Option<(u32, FragmentNodeId)>; MAX_DOMAINS] = [None; MAX_DOMAINS];
    let mut handle_count = 0usize;
    // Origin → firmware handle cache so controller + mapping evidence share nodes.
    let mut fw_origins: [Option<SemanticSourceObjectOrigin>; MAX_MAPPINGS] = [None; MAX_MAPPINGS];
    let mut fw_handles: [Option<FragmentNodeId>; MAX_MAPPINGS] = [None; MAX_MAPPINGS];
    let mut fw_count = 0usize;

    // Deterministic domain order by domain_id.
    let mut order: [usize; MAX_DOMAINS] = [0; MAX_DOMAINS];
    for i in 0..domain_count {
        order[i] = i;
    }
    for i in 1..domain_count {
        let mut j = i;
        while j > 0 {
            let a = domains[order[j - 1]].ok_or(AdapterError::InvalidEncoding)?;
            let b = domains[order[j]].ok_or(AdapterError::InvalidEncoding)?;
            if (b.descriptor.domain_id(), b.descriptor.locator())
                < (a.descriptor.domain_id(), a.descriptor.locator())
            {
                order.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }

    for oi in 0..domain_count {
        let d = domains[order[oi]].ok_or(AdapterError::InvalidEncoding)?;
        let mut exists = false;
        for h in 0..handle_count {
            if let Some((id, _)) = domain_handles[h]
                && id == d.descriptor.domain_id()
            {
                exists = true;
                PciMsiSemanticReport::bump(&mut report.msi_domains_reused)?;
                break;
            }
        }
        if exists {
            continue;
        }
        let (fw, obj) = emit_or_reuse_firmware(
            &mut builder,
            &mut objects,
            d.controller_origin,
            &mut fw_origins,
            &mut fw_handles,
            &mut fw_count,
            &mut adapter_report,
        )?;
        let prov = provenance_for(FirmwareSource::Acpi, source_instance, obj);
        let node = msi_interrupt_domain_node(&d.descriptor, prov);
        let before = builder.node_count();
        let handle = emit_interrupt_domain(&mut builder, node, &mut adapter_report)?;
        if builder.node_count() > before {
            PciMsiSemanticReport::bump(&mut report.msi_domains_emitted)?;
        } else {
            PciMsiSemanticReport::bump(&mut report.msi_domains_reused)?;
        }
        emit_described_by_firmware(&mut builder, handle, fw, &mut adapter_report)?;
        PciMsiSemanticReport::bump(&mut report.controller_evidence_relations)?;
        if handle_count >= MAX_DOMAINS {
            return Err(AdapterError::MsiDomainNodeCapacityExceeded);
        }
        domain_handles[handle_count] = Some((d.descriptor.domain_id(), handle));
        handle_count += 1;
    }

    // One ServedByInterruptDomain per assignment.
    let mut aorder: [usize; MAX_MAPPINGS] = [0; MAX_MAPPINGS];
    for i in 0..assignment_count {
        aorder[i] = i;
    }
    for i in 1..assignment_count {
        let mut j = i;
        while j > 0 {
            let a = assignments[aorder[j - 1]].ok_or(AdapterError::InvalidEncoding)?;
            let b = assignments[aorder[j]].ok_or(AdapterError::InvalidEncoding)?;
            let ka = (
                a.location.segment(),
                a.location.bus(),
                a.location.device(),
                a.location.function(),
                a.domain_id,
            );
            let kb = (
                b.location.segment(),
                b.location.bus(),
                b.location.device(),
                b.location.function(),
                b.domain_id,
            );
            if kb < ka {
                aorder.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }

    for oi in 0..assignment_count {
        let r = assignments[aorder[oi]].ok_or(AdapterError::InvalidEncoding)?;
        let mut domain_handle = None;
        for h in 0..handle_count {
            if let Some((id, handle)) = domain_handles[h]
                && id == r.domain_id
            {
                domain_handle = Some(handle);
                break;
            }
        }
        let domain_handle = domain_handle.ok_or(AdapterError::InvalidEncoding)?;
        match builder.add_relation(FragmentRelation {
            kind: AdapterRelationKind::ServedByInterruptDomain,
            source: FragmentEndpoint::External(r.device_key),
            target: FragmentEndpoint::Local(domain_handle),
        }) {
            Ok(()) => {
                adapter_report.record_relation_emitted()?;
                PciMsiSemanticReport::bump(&mut report.served_by_relations_emitted)?;
            }
            Err(AdapterError::DuplicateFragmentRelation) => {
                PciMsiSemanticReport::bump(&mut report.served_by_relations_reused)?;
            }
            Err(e) => return Err(e),
        }
    }

    // N DescribedByFirmware mapping evidence relations, ordered by BDF/domain/origin.
    let mut eorder: [usize; MAX_MAPPINGS] = [0; MAX_MAPPINGS];
    sort_msi_evidence_order(evidence, evidence_count, &mut eorder)?;
    for oi in 0..evidence_count {
        let e = evidence[eorder[oi]].ok_or(AdapterError::InvalidEncoding)?;
        // Resolve device key from matching assignment.
        let mut device_key = None;
        for ai in 0..assignment_count {
            if let Some(a) = assignments[ai]
                && a.location == e.location
                && a.domain_id == e.domain_id
            {
                device_key = Some(a.device_key);
                break;
            }
        }
        let device_key = device_key.ok_or(AdapterError::InvalidEncoding)?;
        let (map_fw, _) = emit_or_reuse_firmware(
            &mut builder,
            &mut objects,
            e.origin,
            &mut fw_origins,
            &mut fw_handles,
            &mut fw_count,
            &mut adapter_report,
        )?;
        match builder.add_relation(FragmentRelation {
            kind: AdapterRelationKind::DescribedByFirmware,
            source: FragmentEndpoint::External(device_key),
            target: FragmentEndpoint::Local(map_fw),
        }) {
            Ok(()) => {
                adapter_report.record_relation_emitted()?;
                PciMsiSemanticReport::bump(&mut report.mapping_evidence_relations)?;
                PciMsiSemanticReport::bump(&mut report.route_evidence_relations_emitted)?;
            }
            Err(AdapterError::DuplicateFragmentRelation) => {
                PciMsiSemanticReport::bump(&mut report.route_evidence_relations_reused)?;
            }
            Err(err) => return Err(err),
        }
    }

    let fragment = builder.finalize()?;
    validate_semantic_output(&fragment, &adapter_report, &objects)?;
    Ok(SemanticAdapterOutput::new(
        AdapterOutput::new(fragment, adapter_report),
        objects,
        report,
    ))
}

/// Emit a firmware evidence node once per origin; reuse the handle thereafter.
#[allow(clippy::needless_range_loop)] // fixed Option[] origin cache
/// Firmware object_tag for MSI evidence, aligned with R6 emission tags.
fn firmware_tag_for_msi_origin(origin: SemanticSourceObjectOrigin) -> u32 {
    use crate::platform::adapters::semantic::ACPI_TAG_SUBTABLE_BASE;
    match origin {
        SemanticSourceObjectOrigin::AcpiSubtable { structure_type, .. } => {
            // MADT ITS uses SUBTABLE_BASE|type; IORT nodes/mappings use the same
            // 0xA100_0000 base (ACPI_TAG_SUBTABLE_LIKE == ACPI_TAG_SUBTABLE_BASE).
            ACPI_TAG_SUBTABLE_BASE | u32::from(structure_type)
        }
        SemanticSourceObjectOrigin::AcpiTable(_) => u32::from_le_bytes(*b"MSIC"),
        _ => u32::from_le_bytes(*b"MSIC"),
    }
}

fn emit_or_reuse_firmware<const N: usize, const R: usize, const O: usize, const MAX: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    objects: &mut crate::platform::adapters::semantic::SemanticSourceObjectMap<O>,
    origin: SemanticSourceObjectOrigin,
    fw_origins: &mut [Option<SemanticSourceObjectOrigin>; MAX],
    fw_handles: &mut [Option<FragmentNodeId>; MAX],
    fw_count: &mut usize,
    report: &mut AdapterReport,
) -> Result<(FragmentNodeId, crate::platform::adapters::semantic::SemanticSourceObjectId)> {
    for i in 0..*fw_count {
        if fw_origins[i] == Some(origin) {
            let handle = fw_handles[i].ok_or(AdapterError::InvalidEncoding)?;
            let obj = objects.intern(origin)?;
            return Ok((handle, obj));
        }
    }
    // Match R6 classification tags for the same origin so composing an MSI
    // fragment onto an R6→R8 base reuses FirmwareNodes instead of conflicting
    // on (source, instance, source_object) with a different object_tag.
    let tag = firmware_tag_for_msi_origin(origin);
    let (fw, obj) = emit_firmware_node(builder, objects, origin, tag, report)?;
    if *fw_count >= MAX {
        return Err(AdapterError::MsiEvidenceObjectCapacityExceeded);
    }
    fw_origins[*fw_count] = Some(origin);
    fw_handles[*fw_count] = Some(fw);
    *fw_count = fw_count
        .checked_add(1)
        .ok_or(AdapterError::OffsetOverflow)?;
    Ok((fw, obj))
}

#[allow(clippy::needless_range_loop)] // fixed Option[] domain staging slots
fn stage_domain<const MAX: usize>(
    slots: &mut [Option<StagedDomain>; MAX],
    count: &mut usize,
    domain: StagedDomain,
) -> Result<()> {
    for i in 0..*count {
        if let Some(ex) = slots[i] {
            if ex.descriptor.locator() == domain.descriptor.locator() {
                return Ok(());
            }
            if ex.descriptor.domain_id() == domain.descriptor.domain_id()
                && ex.descriptor.locator() != domain.descriptor.locator()
            {
                return Err(AdapterError::DuplicateMsiDomainAuthorityId {
                    domain_id: domain.descriptor.domain_id(),
                });
            }
        }
    }
    if *count >= MAX {
        return Err(AdapterError::MsiControllerCandidateCapacityExceeded);
    }
    slots[*count] = Some(domain);
    *count = count.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
    Ok(())
}

fn parse_its_ids(node: &AcpiIortNode<'_>) -> Result<(u32, usize)> {
    let b = node.bytes();
    if b.len() < 20 {
        return Err(AdapterError::InvalidIortItsGroup {
            node_offset: node.byte_offset(),
        });
    }
    let its_count = read_u32(b, 16)?;
    if its_count == 0 {
        return Err(AdapterError::InvalidIortItsGroup {
            node_offset: node.byte_offset(),
        });
    }
    let count = usize::try_from(its_count).map_err(|_| AdapterError::OffsetOverflow)?;
    let need = 20usize
        .checked_add(count.checked_mul(4).ok_or(AdapterError::OffsetOverflow)?)
        .ok_or(AdapterError::OffsetOverflow)?;
    // Exact length: no silent trailing bytes (R9C).
    if b.len() != need {
        return Err(AdapterError::InvalidIortItsGroup {
            node_offset: node.byte_offset(),
        });
    }
    let first = read_u32(b, 20)?;
    for i in 1..count {
        let id = read_u32(b, 20 + i * 4)?;
        for j in 0..i {
            if read_u32(b, 20 + j * 4)? == id {
                return Err(AdapterError::InvalidIortItsGroup {
                    node_offset: node.byte_offset(),
                });
            }
        }
    }
    Ok((first, count))
}

#[allow(clippy::needless_range_loop)] // fixed Option[] ITS entry scan
fn find_its(entries: &[Option<MadtItsEntry>], count: usize, its_id: u32) -> Option<MadtItsEntry> {
    for i in 0..count {
        if let Some(e) = entries[i]
            && e.its_id == its_id
        {
            return Some(e);
        }
    }
    None
}

#[allow(clippy::needless_range_loop)] // fixed Option[] IORT node scan
fn find_node<'a>(
    nodes: &[Option<AcpiIortNode<'a>>],
    count: usize,
    offset: u32,
) -> Option<AcpiIortNode<'a>> {
    for i in 0..count {
        if let Some(n) = nodes[i]
            && n.byte_offset() == offset
        {
            return Some(n);
        }
    }
    None
}

fn read_u32(bytes: &[u8], off: usize) -> Result<u32> {
    let end = off.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: off as u64,
            needed: 4,
            remaining: bytes.len().saturating_sub(off) as u64,
        });
    }
    Ok(u32::from_le_bytes([
        bytes[off],
        bytes[off + 1],
        bytes[off + 2],
        bytes[off + 3],
    ]))
}
