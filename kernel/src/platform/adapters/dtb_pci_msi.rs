//! Device Tree PCI MSI routing topology decoding (P2-R9).
//!
//! Recognizes GICv3 ITS / IMSIC controllers, `msi-map` / `msi-parent`, and
//! emits MSI InterruptDomainNodes plus Device ServedByInterruptDomain routes.
//!
//! Does **not** enable MSI/MSI-X or program ITS/IMSIC hardware.

use crate::platform::attributes::ArchitectureClass;
use crate::platform::{FirmwareSource, PlatformGraph};

use crate::platform::adapters::contract::{AdapterOutput, AdapterReport};
use crate::platform::adapters::dtb::DtbEnvelope;
use crate::platform::adapters::dtb_pci_dma::{DtbPciDomainPolicy, DtbPciNodeView, scan_dtb_pci_node_views};
use crate::platform::adapters::dtb_semantic::DtbSemanticReport;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{
    AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId, FragmentNodeId,
    FragmentRelation,
};
use crate::platform::adapters::pci_device_routing::validate_r6_source_identity;
use crate::platform::adapters::pci_dma::PciConfigLayout;
use crate::platform::adapters::pci_msi::{
    MsiDomainPhysicalLocator, MsiDomainSemanticAuthorityMap, MsiDomainSemanticDescriptor,
    MsiRouteAssignmentCandidate, MsiRouteEvidenceCandidate, PciMsiRoutingMode,
    PciMsiSemanticOutput, PciMsiSemanticReport, collect_msi_capable_pci_devices, empty_msi_output,
    msi_interrupt_domain_node, push_msi_route, sort_msi_evidence_order, try_seed_source_object_map,
};
use crate::platform::adapters::semantic::{
    SemanticAdapterOutput, SemanticSourceObjectOrigin, emit_described_by_firmware,
    emit_firmware_node, emit_interrupt_domain, provenance_for, validate_semantic_output,
};

/// Explicit configuration for Device Tree PCI MSI routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DtbPciMsiConfig {
    architecture: ArchitectureClass,
    mode: PciMsiRoutingMode,
    pci_domain_policy: DtbPciDomainPolicy,
}

impl DtbPciMsiConfig {
    /// Constructs an explicit MSI routing configuration.
    pub const fn new(
        architecture: ArchitectureClass,
        mode: PciMsiRoutingMode,
        pci_domain_policy: DtbPciDomainPolicy,
    ) -> Self {
        DtbPciMsiConfig {
            architecture,
            mode,
            pci_domain_policy,
        }
    }

    /// Target architecture class.
    pub const fn architecture(self) -> ArchitectureClass {
        self.architecture
    }

    /// MSI routing operating mode.
    pub const fn mode(self) -> PciMsiRoutingMode {
        self.mode
    }

    /// PCI domain policy for host recognition.
    pub const fn pci_domain_policy(self) -> DtbPciDomainPolicy {
        self.pci_domain_policy
    }
}

/// Kind of Device Tree MSI controller staged into a domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DtbMsiControllerKind {
    ArmGicIts,
    RiscVImsic,
}

#[derive(Clone, Copy)]
struct StagedDomain {
    descriptor: MsiDomainSemanticDescriptor,
    controller_origin: SemanticSourceObjectOrigin,
    /// Absolute structure-block offset of the controller DtbNode (source identity).
    controller_object_id: u64,
    /// Effective phandle of the controller node, when present.
    controller_phandle: Option<u32>,
    controller_kind: DtbMsiControllerKind,
}

/// Decodes Device Tree PCI MSI routing into an atomic semantic fragment.
#[allow(clippy::too_many_arguments)] // R5–R9 capacity params + authority maps
#[allow(clippy::needless_range_loop)] // fixed Option[] domain/route staging buffers
pub fn decode_dtb_pci_msi_semantics<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const PREPARED_MAX_NODES: usize,
    const PREPARED_MAX_RELATIONS: usize,
    const PREPARED_MAX_OBJECTS: usize,
    const MAX_DT_NODES: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_DEVICES: usize,
    const MAX_DOMAINS: usize,
    const MAX_MAPPINGS: usize,
>(
    fragment_id: FragmentId,
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    envelope: &DtbEnvelope<'_>,
    prepared: &SemanticAdapterOutput<
        PREPARED_MAX_NODES,
        PREPARED_MAX_RELATIONS,
        PREPARED_MAX_OBJECTS,
        DtbSemanticReport,
    >,
    msi_authority: &MsiDomainSemanticAuthorityMap<MAX_DOMAINS>,
    config: DtbPciMsiConfig,
) -> Result<PciMsiSemanticOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS>> {
    validate_r6_source_identity(
        prepared,
        FirmwareSource::DeviceTree,
        envelope.source_instance(),
    )?;
    if prepared.source_objects().source() != FirmwareSource::DeviceTree
        || prepared.source_objects().source_instance() != envelope.source_instance()
    {
        return Err(AdapterError::PciMsiPreparedSourceMismatch);
    }

    if matches!(config.mode(), PciMsiRoutingMode::Disabled) {
        return empty_msi_output(
            fragment_id,
            FirmwareSource::DeviceTree,
            envelope.source_instance(),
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

    let view_set = scan_dtb_pci_node_views::<MAX_DT_NODES>(envelope)?;
    let views = view_set.as_slice();
    let view_count = view_set.count;

    let mut domains: [Option<StagedDomain>; MAX_DOMAINS] = [None; MAX_DOMAINS];
    let mut domain_count = 0usize;
    let mut assignments: [Option<MsiRouteAssignmentCandidate>; MAX_MAPPINGS] = [None; MAX_MAPPINGS];
    let mut assignment_count = 0usize;
    let mut evidence: [Option<MsiRouteEvidenceCandidate>; MAX_MAPPINGS] = [None; MAX_MAPPINGS];
    let mut evidence_count = 0usize;

    // Stage ITS / IMSIC controllers from DT views.
    for i in 0..view_count {
        let node = views[i];
        if !node.status_okay {
            continue;
        }
        let Some(compat) = node.compatible else {
            continue;
        };
        let is_its = compatible_contains(compat, b"arm,gic-v3-its");
        let is_imsic = compatible_contains(compat, b"riscv,imsics");
        if !is_its && !is_imsic {
            continue;
        }
        PciMsiSemanticReport::bump(&mut report.msi_controllers_observed)?;
        PciMsiSemanticReport::bump(&mut report.routing_records_observed)?;

        if is_its {
            if !matches!(config.architecture(), ArchitectureClass::Aarch64) {
                PciMsiSemanticReport::bump(&mut report.routing_records_deferred)?;
                continue;
            }
            if !node.msi_controller {
                return Err(AdapterError::MissingDtbMsiController {
                    node_offset: node.node_offset,
                });
            }
            let cells = node.msi_cells.ok_or(AdapterError::MissingDtbMsiCells {
                node_offset: node.node_offset,
            })?;
            if cells != 1 {
                return Err(AdapterError::InvalidDtbMsiCells {
                    node_offset: node.node_offset,
                    value: cells,
                });
            }
            let base_addr = single_reg_base(node)?;
            let locator = MsiDomainPhysicalLocator::ArmGicIts {
                register_base: base_addr,
            };
            let desc = *msi_authority
                .find_by_locator(locator)
                .ok_or(AdapterError::MissingMsiDomainSemanticAuthority { locator })?;
            stage_domain(
                &mut domains,
                &mut domain_count,
                StagedDomain {
                    descriptor: desc,
                    controller_origin: SemanticSourceObjectOrigin::DtbNode(node.object_id),
                    controller_object_id: node.node_offset,
                    controller_phandle: node.phandle,
                    controller_kind: DtbMsiControllerKind::ArmGicIts,
                },
            )?;
            PciMsiSemanticReport::bump(&mut report.routing_records_supported)?;
        } else if is_imsic {
            match config.architecture() {
                ArchitectureClass::RiscV64 => {
                    if !node.msi_controller {
                        return Err(AdapterError::MissingDtbMsiController {
                            node_offset: node.node_offset,
                        });
                    }
                    let cells = node.msi_cells.ok_or(AdapterError::MissingDtbMsiCells {
                        node_offset: node.node_offset,
                    })?;
                    if cells != 0 {
                        return Err(AdapterError::InvalidDtbMsiCells {
                            node_offset: node.node_offset,
                            value: cells,
                        });
                    }
                    if node.interrupts_extended.is_none() {
                        return Err(AdapterError::InvalidEncoding);
                    }
                    let ac = if node.parent_address_cells == 0 {
                        2
                    } else {
                        node.parent_address_cells
                    };
                    let sc = if node.parent_size_cells == 0 {
                        1
                    } else {
                        node.parent_size_cells
                    };
                    let Some(reg) = node.reg else {
                        return Err(AdapterError::InvalidDtbMsiControllerReg {
                            node_offset: node.node_offset,
                        });
                    };
                    if reg_entry_count(reg, ac, sc)? > 1 {
                        // Multi-group IMSIC: preserve observation, defer domain.
                        PciMsiSemanticReport::bump(&mut report.routing_records_deferred)?;
                        continue;
                    }
                    let base_addr = parse_reg_base(reg, ac)?;
                    if base_addr == 0 {
                        return Err(AdapterError::InvalidDtbMsiControllerReg {
                            node_offset: node.node_offset,
                        });
                    }
                    let locator = MsiDomainPhysicalLocator::RiscVImsic {
                        register_base: base_addr,
                    };
                    let desc = *msi_authority
                        .find_by_locator(locator)
                        .ok_or(AdapterError::MissingMsiDomainSemanticAuthority { locator })?;
                    stage_domain(
                        &mut domains,
                        &mut domain_count,
                        StagedDomain {
                            descriptor: desc,
                            controller_origin: SemanticSourceObjectOrigin::DtbNode(node.object_id),
                            controller_object_id: node.node_offset,
                            controller_phandle: node.phandle,
                            controller_kind: DtbMsiControllerKind::RiscVImsic,
                        },
                    )?;
                    PciMsiSemanticReport::bump(&mut report.routing_records_supported)?;
                }
                _ => {
                    PciMsiSemanticReport::bump(&mut report.routing_records_deferred)?;
                }
            }
        }
    }

    // R9C/D/E: only explicit msi-map / msi-parent; host must match exact R6 BusNode.
    let mut deferred_dev = [false; MAX_DEVICES];
    route_from_hosts::<BASE_MAX_NODES, BASE_MAX_RELATIONS, MAX_DEVICES, MAX_DOMAINS, MAX_MAPPINGS>(
        base,
        views,
        view_count,
        config.pci_domain_policy(),
        config.architecture(),
        envelope.source_instance(),
        &devices,
        device_count,
        &domains,
        domain_count,
        &mut assignments,
        &mut assignment_count,
        &mut evidence,
        &mut evidence_count,
        &mut deferred_dev,
        &mut report,
    )?;

    report.devices_routed = 0;
    report.devices_unmapped = 0;
    report.devices_deferred = 0;
    for di in 0..device_count {
        let dev = devices[di].ok_or(AdapterError::InvalidEncoding)?;
        if deferred_dev[di] {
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

    emit_fragment(
        fragment_id,
        prepared,
        envelope.source_instance(),
        &domains,
        domain_count,
        &assignments,
        assignment_count,
        &evidence,
        evidence_count,
        report,
    )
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
        DtbSemanticReport,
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
        FirmwareSource::DeviceTree,
        source_instance,
    )?;
    let mut adapter_report = AdapterReport::default();
    let mut domain_handles: [Option<(u32, FragmentNodeId)>; MAX_DOMAINS] = [None; MAX_DOMAINS];
    let mut handle_count = 0usize;

    for i in 0..domain_count {
        let d = domains[i].ok_or(AdapterError::InvalidEncoding)?;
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
        // ITS/IMSIC controllers are not emitted by R6 Foundational; MSIC is a
        // fresh classification. Host mapping evidence below must use PCIH.
        let (fw, obj) = emit_firmware_node(
            &mut builder,
            &mut objects,
            d.controller_origin,
            u32::from_le_bytes(*b"MSIC"),
            &mut adapter_report,
        )?;
        let prov = provenance_for(FirmwareSource::DeviceTree, source_instance, obj);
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
        domain_handles[handle_count] = Some((d.descriptor.domain_id(), handle));
        handle_count += 1;
    }

    for i in 0..assignment_count {
        let r = assignments[i].ok_or(AdapterError::InvalidEncoding)?;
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

    let mut eorder: [usize; MAX_MAPPINGS] = [0; MAX_MAPPINGS];
    sort_msi_evidence_order(evidence, evidence_count, &mut eorder)?;
    for oi in 0..evidence_count {
        let e = evidence[eorder[oi]].ok_or(AdapterError::InvalidEncoding)?;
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
        // Mapping evidence origin is the PCI host DtbNode already emitted by R6
        // with DT_TAG_PCI_HOST ("PCIH"). Reuse that tag so compose onto an R6→R8
        // base reuses the host firmware node instead of ConflictingNode.
        let (map_fw, _) = emit_firmware_node(
            &mut builder,
            &mut objects,
            e.origin,
            crate::platform::adapters::dtb_pci_dma::DT_TAG_PCI_HOST,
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

#[allow(clippy::needless_range_loop)] // fixed Option[] domain staging slots
fn stage_domain<const MAX: usize>(
    slots: &mut [Option<StagedDomain>; MAX],
    count: &mut usize,
    domain: StagedDomain,
) -> Result<()> {
    for i in 0..*count {
        if let Some(ex) = slots[i] {
            if ex.controller_object_id == domain.controller_object_id {
                return Ok(());
            }
            // Same physical locator from two distinct DT controller nodes is an error.
            if ex.descriptor.locator() == domain.descriptor.locator() {
                return Err(AdapterError::DuplicateDtbMsiControllerLocator {
                    register_base: domain.descriptor.locator().register_base(),
                    first_node_offset: ex.controller_object_id,
                    second_node_offset: domain.controller_object_id,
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

fn compatible_contains(list: &[u8], entry: &[u8]) -> bool {
    let mut i = 0usize;
    while i < list.len() {
        let start = i;
        while i < list.len() && list[i] != 0 {
            i += 1;
        }
        if &list[start..i] == entry {
            return true;
        }
        if i < list.len() {
            i += 1;
        }
    }
    false
}

fn single_reg_base(node: DtbPciNodeView<'_>) -> Result<u64> {
    let ac = if node.parent_address_cells == 0 {
        2
    } else {
        node.parent_address_cells
    };
    let sc = if node.parent_size_cells == 0 {
        1
    } else {
        node.parent_size_cells
    };
    let Some(reg) = node.reg else {
        return Err(AdapterError::InvalidDtbMsiControllerReg {
            node_offset: node.node_offset,
        });
    };
    if reg_entry_count(reg, ac, sc)? != 1 {
        return Err(AdapterError::InvalidDtbMsiControllerReg {
            node_offset: node.node_offset,
        });
    }
    let base = parse_reg_base(reg, ac)?;
    if base == 0 {
        return Err(AdapterError::InvalidDtbMsiControllerReg {
            node_offset: node.node_offset,
        });
    }
    Ok(base)
}

/// Explicit host routing via `msi-map` and/or `msi-parent` only.
#[allow(clippy::too_many_arguments)] // coordinated multi-buffer DT MSI host routing
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
fn route_from_hosts<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const MAX_DEVICES: usize,
    const MAX_DOMAINS: usize,
    const MAX_MAPPINGS: usize,
>(
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    views: &[DtbPciNodeView<'_>],
    view_count: usize,
    policy: DtbPciDomainPolicy,
    architecture: ArchitectureClass,
    prepared_source_instance: u32,
    devices: &[Option<crate::platform::adapters::pci_msi::MsiCapablePciDevice>; MAX_DEVICES],
    device_count: usize,
    domains: &[Option<StagedDomain>; MAX_DOMAINS],
    domain_count: usize,
    assignments: &mut [Option<MsiRouteAssignmentCandidate>; MAX_MAPPINGS],
    assignment_count: &mut usize,
    evidence: &mut [Option<MsiRouteEvidenceCandidate>; MAX_MAPPINGS],
    evidence_count: &mut usize,
    deferred_dev: &mut [bool; MAX_DEVICES],
    report: &mut PciMsiSemanticReport,
) -> Result<()> {
    for vi in 0..view_count {
        let host = views[vi];
        if !host.status_okay {
            continue;
        }
        let Some(compat) = host.compatible else {
            continue;
        };
        let is_host = (compatible_contains(compat, b"pci-host-ecam-generic")
            || compatible_contains(compat, b"pci-host-cam-generic"))
            && host.device_type == Some(b"pci");
        if !is_host {
            continue;
        }
        let has_map = host.msi_map.is_some();
        let has_parent = host.msi_parent.is_some();
        if !has_map && !has_parent {
            // Controllers may exist; without map/parent no Device is routed.
            continue;
        }

        let parent_resolution = if let Some(bytes) = host.msi_parent {
            Some(resolve_msi_parent_domain(
                bytes,
                host.node_offset,
                architecture,
                views,
                view_count,
                domains,
                domain_count,
            )?)
        } else {
            None
        };

        let mut map_tuples: [Option<DtbMsiMapTuple>; MAX_MAPPINGS] = [None; MAX_MAPPINGS];
        let mut map_count = 0usize;
        let mut mask = 0x0000_FFFFu32;
        if let Some(map_bytes) = host.msi_map {
            let (slots, count) =
                parse_msi_map::<MAX_MAPPINGS>(map_bytes, host.node_offset, views, view_count)?;
            map_tuples = slots;
            map_count = count;
            if let Some(mb) = host.msi_map_mask {
                mask = parse_msi_map_mask(mb, host.node_offset)?;
            }
            validate_msi_map_overlaps(&map_tuples, map_count, host.node_offset)?;
        }

        let (bus_start, bus_end) = require_bus_range(host)?;
        let host_domain = match host_pci_domain(host, policy, views, view_count)? {
            Some(d) => d,
            None => continue,
        };
        let segment = u16::try_from(host_domain).map_err(|_| AdapterError::InvalidEncoding)?;
        let expected_layout = raw_host_config_layout(host)?;
        // R9E: exact R6 PCI BusNode bind (layout + range + DT source instance).
        require_r6_pci_host(
            base,
            host,
            segment,
            bus_start,
            bus_end,
            expected_layout,
            prepared_source_instance,
        )?;

        for di in 0..device_count {
            let dev = devices[di].ok_or(AdapterError::InvalidEncoding)?;
            if u32::from(dev.location.segment()) != host_domain {
                continue;
            }
            if dev.location.bus() < bus_start || dev.location.bus() > bus_end {
                continue;
            }
            let rid = u32::from(
                crate::platform::adapters::pci_device_routing::PciRequesterId::from_location(dev.location).value(),
            );
            let masked = rid & mask;

            let resolved = if has_map {
                let mut hits = 0u32;
                let mut hit: Option<DtbMsiTargetResolution> = None;
                for mi in 0..map_count {
                    let t = map_tuples[mi].ok_or(AdapterError::InvalidEncoding)?;
                    let end = t
                        .rid_base
                        .checked_add(t.length)
                        .ok_or(AdapterError::InvalidEncoding)?;
                    if masked >= t.rid_base && masked < end {
                        hits = hits.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
                        hit = Some(resolve_msi_map_target(
                            t.controller_phandle,
                            architecture,
                            views,
                            view_count,
                            domains,
                            domain_count,
                        )?);
                    }
                }
                if hits > 1 {
                    return Err(AdapterError::ConflictingDtbMsiAuthorities {
                        node_offset: host.node_offset,
                    });
                }
                match hit {
                    Some(DtbMsiTargetResolution::Supported { domain_id }) => {
                        if let Some(DtbMsiTargetResolution::Supported {
                            domain_id: parent_id,
                        }) = parent_resolution
                            && parent_id != domain_id
                        {
                            return Err(AdapterError::ConflictingDtbMsiAuthorities {
                                node_offset: host.node_offset,
                            });
                        }
                        // Parent deferred/unsupported does not override a map hit.
                        Some(DtbMsiTargetResolution::Supported { domain_id })
                    }
                    Some(other) => Some(other),
                    None => None, // gap
                }
            } else {
                parent_resolution
            };

            match resolved {
                Some(DtbMsiTargetResolution::Supported { domain_id }) => {
                    push_msi_route(
                        assignments,
                        assignment_count,
                        evidence,
                        evidence_count,
                        dev.location,
                        dev.semantic_key,
                        domain_id,
                        SemanticSourceObjectOrigin::DtbNode(host.object_id),
                        report,
                    )?;
                }
                Some(DtbMsiTargetResolution::DeferredZeroCellController)
                | Some(DtbMsiTargetResolution::DeferredUnsupportedController) => {
                    PciMsiSemanticReport::bump(&mut report.routing_records_deferred)?;
                    deferred_dev[di] = true;
                }
                None => {}
            }
        }
    }
    Ok(())
}

/// Derives the PCI config layout implied by a raw DT host compatible string.
fn raw_host_config_layout(host: DtbPciNodeView<'_>) -> Result<PciConfigLayout> {
    let compat = host.compatible.ok_or(AdapterError::InvalidEncoding)?;
    if compatible_contains(compat, b"pci-host-ecam-generic") {
        Ok(PciConfigLayout::Ecam)
    } else if compatible_contains(compat, b"pci-host-cam-generic") {
        Ok(PciConfigLayout::Cam)
    } else {
        Err(AdapterError::InvalidEncoding)
    }
}

/// Binds a raw DT PCI host to exactly one R6 `BusNode` on the base graph.
///
/// Requires complete PCI host payload (reversible `bus_id`), matching layout,
/// and matching bus range so R9 never routes through a host identity R6 did not
/// establish. After multi-source composition the surviving host may carry ACPI
/// (or other) provenance when an identical DT host was reused — identity bind
/// therefore does **not** require `FirmwareSource::DeviceTree` on the base node.
/// The prepared DT fragment still proves the host was observed by Device Tree.
fn require_r6_pci_host<const N: usize, const R: usize>(
    base: &PlatformGraph<N, R>,
    host: DtbPciNodeView<'_>,
    segment: u16,
    bus_start: u8,
    bus_end: u8,
    expected_layout: PciConfigLayout,
    prepared_source_instance: u32,
) -> Result<()> {
    use crate::platform::adapters::pci_dma::pci_host_bus_range;
    use crate::platform::PlatformNode;
    use crate::platform::attributes::BusClass;

    let mut matches = 0u32;
    let mut layout_mismatch: Option<PciConfigLayout> = None;
    let mut source_mismatch: Option<u32> = None;
    for (_id, node) in base.iter_nodes() {
        let PlatformNode::Bus(bus) = node else {
            continue;
        };
        if bus.class != BusClass::Pci {
            continue;
        }
        if bus.addressing_domain != segment {
            continue;
        }
        // Complete payload: only reversible R6 PCI host bus_ids decode.
        let Ok((layout, start, end)) = pci_host_bus_range(bus.bus_id) else {
            continue;
        };
        if start != bus_start || end != bus_end {
            continue;
        }
        // Identity bind: layout + range + segment. After multi-source R6
        // composition the surviving host may carry non-DT provenance when the
        // DT host was reused — still a valid R6 identity.
        // When the base host is DT-sourced, also require source_instance match
        // so a DT-only graph cannot route through a different DT instance.
        if bus.provenance.source == FirmwareSource::DeviceTree
            && bus.provenance.source_instance != prepared_source_instance
        {
            source_mismatch = Some(bus.provenance.source_instance);
            continue;
        }
        if layout != expected_layout {
            layout_mismatch = Some(layout);
            continue;
        }
        matches = matches
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
    }
    match matches {
        0 => {
            if let Some(observed) = layout_mismatch {
                return Err(AdapterError::PciMsiPreparedHostLayoutMismatch {
                    node_offset: host.node_offset,
                    expected: expected_layout,
                    observed,
                });
            }
            if let Some(observed_source_instance) = source_mismatch {
                return Err(AdapterError::PciMsiPreparedHostSourceMismatch {
                    node_offset: host.node_offset,
                    expected_source_instance: prepared_source_instance,
                    observed_source_instance,
                });
            }
            Err(AdapterError::PciMsiPreparedHostMissing {
                node_offset: host.node_offset,
            })
        }
        1 => Ok(()),
        _ => Err(AdapterError::AmbiguousPciMsiPreparedHost {
            segment,
            bus_start,
            bus_end,
        }),
    }
}

/// Classify a controller view for the active architecture.
fn classify_controller_kind(
    target: DtbPciNodeView<'_>,
    architecture: ArchitectureClass,
) -> Option<DtbMsiControllerKind> {
    let compat = target.compatible?;
    match architecture {
        ArchitectureClass::Aarch64 if compatible_contains(compat, b"arm,gic-v3-its") => {
            Some(DtbMsiControllerKind::ArmGicIts)
        }
        ArchitectureClass::RiscV64 if compatible_contains(compat, b"riscv,imsics") => {
            Some(DtbMsiControllerKind::RiscVImsic)
        }
        _ => None,
    }
}

/// Locate the staged domain for an exact controller node identity.
#[allow(clippy::needless_range_loop)] // fixed Option[] domain lookup
fn staged_domain_for_controller(
    target: DtbPciNodeView<'_>,
    kind: DtbMsiControllerKind,
    domains: &[Option<StagedDomain>],
    domain_count: usize,
) -> Result<Option<u32>> {
    for i in 0..domain_count {
        let d = domains[i].ok_or(AdapterError::InvalidEncoding)?;
        if d.controller_object_id == target.node_offset
            && d.controller_kind == kind
            && d.controller_phandle == target.phandle
        {
            return Ok(Some(d.descriptor.domain_id()));
        }
    }
    Ok(None)
}

#[allow(clippy::needless_range_loop)] // fixed Option[] view/domain lookup tables
fn resolve_msi_map_target(
    ph: u32,
    architecture: ArchitectureClass,
    views: &[DtbPciNodeView<'_>],
    view_count: usize,
    domains: &[Option<StagedDomain>],
    domain_count: usize,
) -> Result<DtbMsiTargetResolution> {
    let mut target: Option<DtbPciNodeView<'_>> = None;
    for i in 0..view_count {
        if views[i].phandle == Some(ph) {
            target = Some(views[i]);
            break;
        }
    }
    let target = target.ok_or(AdapterError::UnresolvedDtbPhandle { phandle: ph })?;
    if !target.msi_controller {
        return Err(AdapterError::MissingDtbMsiController {
            node_offset: target.node_offset,
        });
    }
    let cells = target.msi_cells.ok_or(AdapterError::MissingDtbMsiCells {
        node_offset: target.node_offset,
    })?;
    if cells == 0 {
        // Zero-cell map (IMSIC): structural accept, foundational route deferred.
        return Ok(DtbMsiTargetResolution::DeferredZeroCellController);
    }
    if cells != 1 {
        return Err(AdapterError::UnsupportedDtbMsiSpecifierCells {
            node_offset: target.node_offset,
            cells,
        });
    }
    // One-cell map: only exact ITS (AArch64) is foundationally supported.
    let Some(kind) = classify_controller_kind(target, architecture) else {
        return Ok(DtbMsiTargetResolution::DeferredUnsupportedController);
    };
    if kind != DtbMsiControllerKind::ArmGicIts {
        return Ok(DtbMsiTargetResolution::DeferredUnsupportedController);
    }
    match staged_domain_for_controller(target, kind, domains, domain_count)? {
        Some(domain_id) => Ok(DtbMsiTargetResolution::Supported { domain_id }),
        None => {
            let base = single_reg_base(target)?;
            Err(AdapterError::MissingMsiDomainSemanticAuthority {
                locator: MsiDomainPhysicalLocator::ArmGicIts {
                    register_base: base,
                },
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DtbMsiSpecifier {
    ZeroCells,
    OneCell(u32),
}

#[derive(Clone, Copy)]
struct DtbMsiMapTuple {
    rid_base: u32,
    controller_phandle: u32,
    #[allow(dead_code)] // retained for evidence / future message-ID use
    msi_specifier: DtbMsiSpecifier,
    length: u32,
}

/// Resolution of an MSI controller phandle for map/parent routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DtbMsiTargetResolution {
    Supported { domain_id: u32 },
    DeferredZeroCellController,
    DeferredUnsupportedController,
}

/// Variable-cell `msi-map` parser: each tuple is
/// `rid-base | phandle | #msi-cells specifier cells | length`.
fn parse_msi_map<const MAX_MAPPINGS: usize>(
    value: &[u8],
    node_offset: u64,
    views: &[DtbPciNodeView<'_>],
    view_count: usize,
) -> Result<([Option<DtbMsiMapTuple>; MAX_MAPPINGS], usize)> {
    let mut out = [None; MAX_MAPPINGS];
    if value.is_empty() {
        return Err(AdapterError::InvalidEncoding);
    }
    let mut offset = 0usize;
    let mut count = 0usize;
    while offset < value.len() {
        if count >= MAX_MAPPINGS {
            return Err(AdapterError::MsiRoutingCandidateCapacityExceeded);
        }
        // rid-base + phandle require 8 bytes.
        if value.len().saturating_sub(offset) < 8 {
            return Err(AdapterError::InvalidEncoding);
        }
        let rid_base = be_u32(value, offset)?;
        offset = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
        let controller_phandle = be_u32(value, offset)?;
        offset = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
        if controller_phandle == 0 {
            return Err(AdapterError::InvalidEncoding);
        }
        let cells = msi_cells_for_phandle(controller_phandle, views, view_count)?;
        let specifier = match cells {
            0 => DtbMsiSpecifier::ZeroCells,
            1 => {
                if value.len().saturating_sub(offset) < 4 {
                    return Err(AdapterError::InvalidEncoding);
                }
                let cell = be_u32(value, offset)?;
                offset = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
                DtbMsiSpecifier::OneCell(cell)
            }
            other => {
                return Err(AdapterError::UnsupportedDtbMsiSpecifierCells {
                    node_offset,
                    cells: other,
                });
            }
        };
        if value.len().saturating_sub(offset) < 4 {
            return Err(AdapterError::InvalidEncoding);
        }
        let length = be_u32(value, offset)?;
        offset = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
        if length == 0 {
            return Err(AdapterError::InvalidEncoding);
        }
        let _ = rid_base
            .checked_add(length)
            .ok_or(AdapterError::InvalidEncoding)?;
        if let DtbMsiSpecifier::OneCell(msi_base) = specifier {
            let _ = msi_base
                .checked_add(length)
                .ok_or(AdapterError::InvalidEncoding)?;
        }
        out[count] = Some(DtbMsiMapTuple {
            rid_base,
            controller_phandle,
            msi_specifier: specifier,
            length,
        });
        count = count.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
    }
    // Exact end: no trailing bytes (offset == len after last tuple).
    if offset != value.len() {
        return Err(AdapterError::InvalidEncoding);
    }
    Ok((out, count))
}

#[allow(clippy::needless_range_loop)] // fixed view array phandle scan
fn msi_cells_for_phandle(ph: u32, views: &[DtbPciNodeView<'_>], view_count: usize) -> Result<u32> {
    for i in 0..view_count {
        if views[i].phandle == Some(ph) {
            return views[i].msi_cells.ok_or(AdapterError::MissingDtbMsiCells {
                node_offset: views[i].node_offset,
            });
        }
    }
    Err(AdapterError::UnresolvedDtbPhandle { phandle: ph })
}

fn parse_msi_map_mask(value: &[u8], node_offset: u64) -> Result<u32> {
    if value.len() != 4 {
        return Err(AdapterError::InvalidDtbMsiMapMask { node_offset });
    }
    let mask = be_u32(value, 0)?;
    if mask & !0xFFFF != 0 {
        return Err(AdapterError::InvalidDtbMsiMapMask { node_offset });
    }
    Ok(mask)
}

#[allow(clippy::needless_range_loop)] // fixed Option[] pairwise map overlap scan
fn validate_msi_map_overlaps(
    maps: &[Option<DtbMsiMapTuple>],
    count: usize,
    node_offset: u64,
) -> Result<()> {
    for i in 0..count {
        let a = maps[i].ok_or(AdapterError::InvalidEncoding)?;
        let a_end = a
            .rid_base
            .checked_add(a.length)
            .ok_or(AdapterError::InvalidEncoding)?;
        for j in (i + 1)..count {
            let b = maps[j].ok_or(AdapterError::InvalidEncoding)?;
            let b_end = b
                .rid_base
                .checked_add(b.length)
                .ok_or(AdapterError::InvalidEncoding)?;
            if a.rid_base < b_end && b.rid_base < a_end {
                return Err(AdapterError::ConflictingDtbMsiAuthorities { node_offset });
            }
        }
    }
    Ok(())
}

#[allow(clippy::needless_range_loop)] // fixed view array phandle scan
fn resolve_msi_parent_domain(
    value: &[u8],
    node_offset: u64,
    architecture: ArchitectureClass,
    views: &[DtbPciNodeView<'_>],
    view_count: usize,
    domains: &[Option<StagedDomain>],
    domain_count: usize,
) -> Result<DtbMsiTargetResolution> {
    if value.len() < 4 {
        return Err(AdapterError::InvalidDtbMsiParentEncoding { node_offset });
    }
    let ph = be_u32(value, 0)?;
    if ph == 0 {
        return Err(AdapterError::InvalidDtbMsiParentEncoding { node_offset });
    }
    // Locate controller view by effective phandle.
    let mut cells = None;
    for i in 0..view_count {
        if views[i].phandle == Some(ph) {
            cells = views[i].msi_cells;
            break;
        }
    }
    let cells = cells.ok_or(AdapterError::UnresolvedDtbPhandle { phandle: ph })?;
    let expected = if cells == 0 {
        4usize
    } else if cells == 1 {
        8usize
    } else {
        return Err(AdapterError::InvalidDtbMsiParentEncoding { node_offset });
    };
    if value.len() != expected {
        return Err(AdapterError::InvalidDtbMsiParentEncoding { node_offset });
    }
    domain_for_phandle(ph, architecture, views, view_count, domains, domain_count)
}

#[allow(clippy::needless_range_loop)] // fixed Option[] view/domain lookup tables
fn domain_for_phandle(
    ph: u32,
    architecture: ArchitectureClass,
    views: &[DtbPciNodeView<'_>],
    view_count: usize,
    domains: &[Option<StagedDomain>],
    domain_count: usize,
) -> Result<DtbMsiTargetResolution> {
    // msi-parent path: ITS (1 cell, AArch64) and IMSIC (0 cell, RiscV64).
    let mut target: Option<DtbPciNodeView<'_>> = None;
    for i in 0..view_count {
        if views[i].phandle == Some(ph) {
            target = Some(views[i]);
            break;
        }
    }
    let target = target.ok_or(AdapterError::UnresolvedDtbPhandle { phandle: ph })?;
    if !target.msi_controller {
        return Err(AdapterError::MissingDtbMsiController {
            node_offset: target.node_offset,
        });
    }
    let cells = target.msi_cells.ok_or(AdapterError::MissingDtbMsiCells {
        node_offset: target.node_offset,
    })?;
    let Some(kind) = classify_controller_kind(target, architecture) else {
        return Ok(DtbMsiTargetResolution::DeferredUnsupportedController);
    };
    match (kind, cells) {
        (DtbMsiControllerKind::ArmGicIts, 1) | (DtbMsiControllerKind::RiscVImsic, 0) => {}
        _ => return Ok(DtbMsiTargetResolution::DeferredUnsupportedController),
    }
    match staged_domain_for_controller(target, kind, domains, domain_count)? {
        Some(domain_id) => Ok(DtbMsiTargetResolution::Supported { domain_id }),
        None => {
            let base = single_reg_base(target)?;
            Err(AdapterError::MissingMsiDomainSemanticAuthority {
                locator: match kind {
                    DtbMsiControllerKind::RiscVImsic => MsiDomainPhysicalLocator::RiscVImsic {
                        register_base: base,
                    },
                    DtbMsiControllerKind::ArmGicIts => MsiDomainPhysicalLocator::ArmGicIts {
                        register_base: base,
                    },
                },
            })
        }
    }
}

#[allow(clippy::needless_range_loop)] // fixed view array host enumeration
fn host_pci_domain(
    host: DtbPciNodeView<'_>,
    policy: DtbPciDomainPolicy,
    views: &[DtbPciNodeView<'_>],
    view_count: usize,
) -> Result<Option<u32>> {
    if let Some(raw) = host.linux_pci_domain {
        return Ok(Some(u32::from(crate::platform::adapters::dtb_pci_dma::parse_pci_domain(
            raw,
            host.node_offset,
        )?)));
    }
    match policy {
        DtbPciDomainPolicy::RequireExplicit => Ok(None),
        DtbPciDomainPolicy::SingleHostDefaultsToZero => {
            let mut n = 0u32;
            for i in 0..view_count {
                let v = views[i];
                if !v.status_okay {
                    continue;
                }
                let Some(c) = v.compatible else {
                    continue;
                };
                if (compatible_contains(c, b"pci-host-ecam-generic")
                    || compatible_contains(c, b"pci-host-cam-generic"))
                    && v.device_type == Some(b"pci")
                {
                    n = n.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
                }
            }
            Ok(if n == 1 { Some(0) } else { None })
        }
    }
}

fn require_bus_range(host: DtbPciNodeView<'_>) -> Result<(u8, u8)> {
    let Some(br) = host.bus_range else {
        return Err(AdapterError::MissingDtbPciBusRange {
            node_offset: host.node_offset,
        });
    };
    if br.len() != 8 {
        return Err(AdapterError::InvalidEncoding);
    }
    let s = be_u32(br, 0)?;
    let e = be_u32(br, 4)?;
    if s > e || s > 0xFF || e > 0xFF {
        return Err(AdapterError::InvalidEncoding);
    }
    Ok((s as u8, e as u8))
}

fn be_u32(bytes: &[u8], off: usize) -> Result<u32> {
    let end = off.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: off as u64,
            needed: 4,
            remaining: bytes.len().saturating_sub(off) as u64,
        });
    }
    Ok(u32::from_be_bytes([
        bytes[off],
        bytes[off + 1],
        bytes[off + 2],
        bytes[off + 3],
    ]))
}

fn parse_reg_base(reg: &[u8], address_cells: u32) -> Result<u64> {
    let ac = usize::try_from(address_cells).map_err(|_| AdapterError::OffsetOverflow)?;
    let need = ac.checked_mul(4).ok_or(AdapterError::OffsetOverflow)?;
    if reg.len() < need {
        return Err(AdapterError::InvalidEncoding);
    }
    let mut base = 0u64;
    for i in 0..ac {
        let off = i * 4;
        let cell = u32::from_be_bytes([reg[off], reg[off + 1], reg[off + 2], reg[off + 3]]);
        base = base
            .checked_shl(32)
            .ok_or(AdapterError::OffsetOverflow)?
            .checked_add(u64::from(cell))
            .ok_or(AdapterError::OffsetOverflow)?;
    }
    Ok(base)
}

fn reg_entry_count(reg: &[u8], address_cells: u32, size_cells: u32) -> Result<usize> {
    let ac = usize::try_from(address_cells).map_err(|_| AdapterError::OffsetOverflow)?;
    let sc = usize::try_from(size_cells).map_err(|_| AdapterError::OffsetOverflow)?;
    let entry = ac
        .checked_add(sc)
        .ok_or(AdapterError::OffsetOverflow)?
        .checked_mul(4)
        .ok_or(AdapterError::OffsetOverflow)?;
    if entry == 0 || !reg.len().is_multiple_of(entry) {
        return Err(AdapterError::InvalidEncoding);
    }
    Ok(reg.len() / entry)
}
