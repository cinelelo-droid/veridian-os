//! Device Tree per-device PCI IOMMU route resolution (P2-R8-A).
//!
//! Resolves Device → SMMUv3 routes from `iommu-map` using the same validated
//! DT node-view representation as R6 (status, compatible, domain, reg
//! aperture, phandle authority, `#iommu-cells`). Emits relation-only fragments.

use crate::platform::attributes::ArchitectureClass;
use crate::platform::{FirmwareSource, PlatformError, PlatformGraph};

use crate::platform::adapters::dtb::{DtbEnvelope, DtbObjectId};
use crate::platform::adapters::dtb_pci_dma::{
    DtbIommuTargetResolution, DtbPciDomainPolicy, DtbPciNodeView, IommuMapTuple,
    compatible_list_contains, parent_cells_for_reg, parse_bus_range, parse_iommu_map,
    parse_iommu_map_mask, parse_pci_domain, parse_single_reg_aperture, resolve_iommu_phandle,
    scan_dtb_pci_node_views,
};
use crate::platform::adapters::dtb_semantic::DtbSemanticReport;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::FragmentId;
use crate::platform::adapters::pci_device_routing::{
    PciDeviceRouteCandidate, PciDeviceRoutingMode, PciDeviceRoutingOutput, PciDeviceRoutingReport,
    PciRequesterId, collect_pci_devices, emit_device_routes, empty_routing_output,
    evidence_for_origin, finalize_route_evaluation_count, find_owning_pci_host, iommu_key,
    push_route_candidate, reconcile_routing_report, sort_route_candidates,
    validate_r6_source_identity,
};
use crate::platform::adapters::pci_dma::{IommuAuthorityField, IommuPhysicalLocator, IommuSemanticAuthorityMap};
use crate::platform::adapters::semantic::{SemanticAdapterOutput, SemanticSourceObjectOrigin, checked_inc};

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

/// Explicit configuration for Device Tree per-device PCI IOMMU routing.
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DtbPciDeviceRoutingConfig {
    architecture: ArchitectureClass,
    mode: PciDeviceRoutingMode,
    pci_domain_policy: DtbPciDomainPolicy,
}

impl DtbPciDeviceRoutingConfig {
    /// Constructs an explicit routing configuration.
    pub const fn new(
        architecture: ArchitectureClass,
        mode: PciDeviceRoutingMode,
        pci_domain_policy: DtbPciDomainPolicy,
    ) -> Self {
        DtbPciDeviceRoutingConfig {
            architecture,
            mode,
            pci_domain_policy,
        }
    }

    /// Target architecture class (SMMUv3 requires AArch64).
    pub const fn architecture(self) -> ArchitectureClass {
        self.architecture
    }

    /// Routing operating mode.
    pub const fn mode(self) -> PciDeviceRoutingMode {
        self.mode
    }

    /// PCI domain resolution policy (must match the R6 decode policy).
    pub const fn pci_domain_policy(self) -> DtbPciDomainPolicy {
        self.pci_domain_policy
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Resolves per-device PCI IOMMU routes from Device Tree `iommu-map` evidence.
///
/// Does **not** mutate `decode_dtb_semantics`. On any error the entire output
/// is discarded (atomicity).
///
/// Capacities:
/// - `MAX_DT_NODES` — structural DT node records / nesting depth
/// - `MAX_PCI_HOSTS` — recognized PCI host bridges
/// - `MAX_IOMMUS` — recognized SMMUv3 units
/// - `MAX_DMA_MAPPINGS` — `iommu-map` tuples across staged topology
#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_range_loop)]
pub fn resolve_dtb_pci_device_iommu<
    const BASE_MAX_NODES: usize,
    const BASE_MAX_RELATIONS: usize,
    const R6_MAX_NODES: usize,
    const R6_MAX_RELATIONS: usize,
    const R6_MAX_OBJECTS: usize,
    const MAX_DT_NODES: usize,
    const MAX_PCI_HOSTS: usize,
    const MAX_DEVICES: usize,
    const MAX_ROUTES: usize,
    const MAX_RELATIONS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    fragment_id: FragmentId,
    base: &PlatformGraph<BASE_MAX_NODES, BASE_MAX_RELATIONS>,
    envelope: &DtbEnvelope<'_>,
    r6_output: &SemanticAdapterOutput<
        R6_MAX_NODES,
        R6_MAX_RELATIONS,
        R6_MAX_OBJECTS,
        DtbSemanticReport,
    >,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    config: DtbPciDeviceRoutingConfig,
) -> Result<PciDeviceRoutingOutput<MAX_RELATIONS>> {
    validate_r6_source_identity(
        r6_output,
        FirmwareSource::DeviceTree,
        envelope.source_instance(),
    )?;

    if matches!(config.mode(), PciDeviceRoutingMode::Disabled) {
        return empty_routing_output(
            fragment_id,
            FirmwareSource::DeviceTree,
            envelope.source_instance(),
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
            FirmwareSource::DeviceTree,
            envelope.source_instance(),
            report,
        );
    }

    // Shared validated DT topology (same scanner as R6).
    let view_set = scan_dtb_pci_node_views::<MAX_DT_NODES>(envelope)?;
    let views = view_set.as_slice();
    let view_count = view_set.count;

    let (hosts, host_count, smmus, smmu_offsets, smmu_count) =
        stage_dt_topology::<MAX_PCI_HOSTS, MAX_IOMMUS>(
            views,
            view_count,
            config.architecture(),
            config.pci_domain_policy(),
            authority,
        )?;

    // Stage iommu-map records once as a flat list (O(MAX_DMA_MAPPINGS) stack).
    let mut staged_host_index: [usize; MAX_DMA_MAPPINGS] = [0; MAX_DMA_MAPPINGS];
    let mut staged_tuple: [Option<IommuMapTuple>; MAX_DMA_MAPPINGS] = [None; MAX_DMA_MAPPINGS];
    let mut staged_tuple_count = 0usize;
    let mut host_masks: [u16; MAX_PCI_HOSTS] = [0; MAX_PCI_HOSTS];
    let mut host_has_map: [bool; MAX_PCI_HOSTS] = [false; MAX_PCI_HOSTS];

    for hi in 0..host_count {
        let host = hosts[hi].ok_or(AdapterError::InvalidEncoding)?;
        let Some(map_bytes) = host.iommu_map else {
            continue;
        };
        let (mappings, mapping_count) =
            parse_iommu_map::<MAX_DMA_MAPPINGS>(map_bytes, host.node_offset)?;
        let mask = parse_iommu_map_mask(host.iommu_map_mask, host.node_offset)?;
        host_masks[hi] = mask;
        host_has_map[hi] = true;

        for mi in 0..mapping_count {
            let tuple = mappings[mi].ok_or(AdapterError::InvalidEncoding)?;
            checked_inc(&mut report.routing_records_observed)?;
            match resolve_iommu_phandle(
                tuple.phandle,
                &views[..view_count],
                &smmu_offsets,
                smmu_count,
            )? {
                DtbIommuTargetResolution::SupportedSmmuV3 { .. } => {
                    checked_inc(&mut report.routing_records_supported)?;
                    checked_inc(&mut report.routing_candidates_staged)?;
                }
                DtbIommuTargetResolution::UnsupportedTarget => {
                    checked_inc(&mut report.routing_records_deferred)?;
                }
                DtbIommuTargetResolution::Missing => {
                    return Err(AdapterError::UnresolvedDtbPhandle {
                        phandle: tuple.phandle,
                    });
                }
            }
            if staged_tuple_count >= MAX_DMA_MAPPINGS {
                return Err(AdapterError::DmaMappingCandidateCapacityExceeded);
            }
            staged_host_index[staged_tuple_count] = hi;
            staged_tuple[staged_tuple_count] = Some(tuple);
            staged_tuple_count = staged_tuple_count
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
        }
    }

    let mut routes: [Option<PciDeviceRouteCandidate>; MAX_ROUTES] = [None; MAX_ROUTES];
    let mut route_count = 0usize;
    let mut resolved = [false; MAX_DEVICES];
    let mut deferred = [false; MAX_DEVICES];

    for di in 0..device_count {
        let dev = devices[di].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;

        if find_owning_pci_host(base, dev.location)?.is_none() {
            deferred[di] = true;
            continue;
        }

        let mut host_view: Option<DtHost<'_>> = None;
        let mut host_index: Option<usize> = None;
        let mut host_matches = 0u32;
        for hi in 0..host_count {
            let h = hosts[hi].ok_or(AdapterError::InvalidEncoding)?;
            if h.domain == dev.location.segment()
                && dev.location.bus() >= h.bus_start
                && dev.location.bus() <= h.bus_end
            {
                host_matches = host_matches
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
                host_view = Some(h);
                host_index = Some(hi);
            }
        }
        if host_matches > 1 {
            return Err(AdapterError::AmbiguousPciHostForDevice {
                location: dev.location,
            });
        }
        let Some(host) = host_view else {
            deferred[di] = true;
            continue;
        };
        let Some(hi) = host_index else {
            deferred[di] = true;
            continue;
        };

        if !host_has_map[hi] {
            // Host without iommu-map → deferred device.
            deferred[di] = true;
            continue;
        }

        let rid = PciRequesterId::from_location(dev.location).value();
        let masked = u32::from(rid & host_masks[hi]);

        let mut hits = 0u32;
        let mut hit: Option<IommuMapTuple> = None;
        for mi in 0..staged_tuple_count {
            if staged_host_index[mi] != hi {
                continue;
            }
            let slot = staged_tuple[mi].ok_or(AdapterError::InvalidEncoding)?;
            let end = slot
                .rid_base
                .checked_add(slot.length)
                .ok_or(AdapterError::OffsetOverflow)?;
            if masked >= slot.rid_base && masked < end {
                hits = hits.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
                hit = Some(slot);
            }
        }
        if hits > 1 {
            return Err(AdapterError::AmbiguousDtbIommuMap {
                node_offset: host.node_offset,
                rid,
            });
        }
        if hits == 0 {
            // No covering tuple → unmapped (not deferred).
            continue;
        }
        let tuple = hit.ok_or(AdapterError::InvalidEncoding)?;

        match resolve_iommu_phandle(
            tuple.phandle,
            &views[..view_count],
            &smmu_offsets,
            smmu_count,
        )? {
            DtbIommuTargetResolution::SupportedSmmuV3 { index } => {
                let smmu = smmus[index].ok_or(AdapterError::InvalidEncoding)?;
                let evidence = evidence_for_origin(
                    r6_output,
                    SemanticSourceObjectOrigin::DtbNode(host.object_id),
                )?;
                let candidate = PciDeviceRouteCandidate {
                    location: dev.location,
                    device_key: dev.semantic_key,
                    iommu_unit_id: smmu.unit_id,
                    iommu_key: iommu_key(smmu.unit_id),
                    evidence,
                };
                push_route_candidate(&mut routes, &mut route_count, candidate, &mut report)?;
                resolved[di] = true;
            }
            DtbIommuTargetResolution::UnsupportedTarget => {
                deferred[di] = true;
            }
            DtbIommuTargetResolution::Missing => {
                return Err(AdapterError::UnresolvedDtbPhandle {
                    phandle: tuple.phandle,
                });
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
        FirmwareSource::DeviceTree,
        envelope.source_instance(),
        base,
        &routes,
        route_count,
        &mut report,
    )
}

// ---------------------------------------------------------------------------
// Staged topology
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct DtHost<'a> {
    node_offset: u64,
    object_id: DtbObjectId,
    domain: u16,
    bus_start: u8,
    bus_end: u8,
    iommu_map: Option<&'a [u8]>,
    iommu_map_mask: Option<&'a [u8]>,
}

#[derive(Clone, Copy)]
struct DtSmmu {
    unit_id: u32,
}

// ---------------------------------------------------------------------------
// Host / SMMU staging with independent capacities
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
#[allow(clippy::needless_range_loop)]
#[allow(clippy::type_complexity)]
fn stage_dt_topology<'a, const MAX_PCI_HOSTS: usize, const MAX_IOMMUS: usize>(
    views: &[DtbPciNodeView<'a>],
    view_count: usize,
    architecture: ArchitectureClass,
    policy: DtbPciDomainPolicy,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
) -> Result<(
    [Option<DtHost<'a>>; MAX_PCI_HOSTS],
    usize,
    [Option<DtSmmu>; MAX_IOMMUS],
    [Option<u64>; MAX_IOMMUS],
    usize,
)> {
    let mut hosts: [Option<DtHost<'a>>; MAX_PCI_HOSTS] = [None; MAX_PCI_HOSTS];
    let mut host_count = 0usize;
    let mut smmus: [Option<DtSmmu>; MAX_IOMMUS] = [None; MAX_IOMMUS];
    let mut smmu_offsets: [Option<u64>; MAX_IOMMUS] = [None; MAX_IOMMUS];
    let mut smmu_count = 0usize;

    // Count recognized hosts for domain policy.
    let mut total_hosts = 0usize;
    for i in 0..view_count {
        let node = views[i];
        if !node.status_okay {
            continue;
        }
        let Some(compat) = node.compatible else {
            continue;
        };
        let is_host = (compatible_list_contains(compat, b"pci-host-ecam-generic")
            || compatible_list_contains(compat, b"pci-host-cam-generic"))
            && node.device_type == Some(b"pci");
        if is_host {
            total_hosts = total_hosts
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
        }
    }

    for i in 0..view_count {
        let node = views[i];
        if !node.status_okay {
            continue;
        }
        let Some(compat) = node.compatible else {
            continue;
        };

        if (compatible_list_contains(compat, b"pci-host-ecam-generic")
            || compatible_list_contains(compat, b"pci-host-cam-generic"))
            && node.device_type == Some(b"pci")
        {
            let domain = match (node.linux_pci_domain, policy, total_hosts) {
                (Some(bytes), _, _) => parse_pci_domain(bytes, node.node_offset)?,
                (None, DtbPciDomainPolicy::RequireExplicit, _) => {
                    return Err(AdapterError::MissingDtbPciDomain {
                        node_offset: node.node_offset,
                    });
                }
                (None, DtbPciDomainPolicy::SingleHostDefaultsToZero, 1) => 0,
                (None, DtbPciDomainPolicy::SingleHostDefaultsToZero, _) => {
                    return Err(AdapterError::MissingDtbPciDomain {
                        node_offset: node.node_offset,
                    });
                }
            };
            let bus_range = node.bus_range.ok_or(AdapterError::MissingDtbPciBusRange {
                node_offset: node.node_offset,
            })?;
            let (bus_start, bus_end) = parse_bus_range(bus_range, node.node_offset)?;
            if host_count >= MAX_PCI_HOSTS {
                return Err(AdapterError::PciHostCandidateCapacityExceeded);
            }
            hosts[host_count] = Some(DtHost {
                node_offset: node.node_offset,
                object_id: node.object_id,
                domain,
                bus_start,
                bus_end,
                iommu_map: node.iommu_map,
                iommu_map_mask: node.iommu_map_mask,
            });
            host_count = host_count
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
        }

        if compatible_list_contains(compat, b"arm,smmu-v3") {
            if !matches!(architecture, ArchitectureClass::Aarch64) {
                return Err(AdapterError::DtbIommuArchitectureMismatch {
                    expected: architecture,
                });
            }
            match node.iommu_cells {
                None => {
                    return Err(AdapterError::MissingDtbIommuCells {
                        node_offset: node.node_offset,
                    });
                }
                Some(1) => {}
                Some(value) => {
                    return Err(AdapterError::InvalidDtbIommuCells {
                        node_offset: node.node_offset,
                        value,
                    });
                }
            }
            let reg = node.reg.ok_or(AdapterError::InvalidDtbIommuReg {
                node_offset: node.node_offset,
            })?;
            let (addr_cells, size_cells) = parent_cells_for_reg(&node)?;
            let (base, _) =
                parse_single_reg_aperture(reg, addr_cells, size_cells, node.node_offset)?;
            if base == 0 {
                return Err(AdapterError::InvalidDtbIommuReg {
                    node_offset: node.node_offset,
                });
            }
            let locator = IommuPhysicalLocator::ArmSmmuV3 {
                register_base: base,
            };
            let desc = authority
                .find_by_locator(locator)
                .ok_or(AdapterError::MissingIommuSemanticAuthority { locator })?;
            if desc.coherency() != node.dma_coherent {
                return Err(AdapterError::IommuAuthorityMismatch {
                    locator,
                    field: IommuAuthorityField::Coherency,
                });
            }
            if smmu_count >= MAX_IOMMUS {
                return Err(AdapterError::IommuCandidateCapacityExceeded);
            }
            smmus[smmu_count] = Some(DtSmmu {
                unit_id: desc.unit_id(),
            });
            smmu_offsets[smmu_count] = Some(node.node_offset);
            smmu_count = smmu_count
                .checked_add(1)
                .ok_or(AdapterError::OffsetOverflow)?;
        }
    }

    Ok((hosts, host_count, smmus, smmu_offsets, smmu_count))
}
