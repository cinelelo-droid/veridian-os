//! Device Tree PCI host, SMMUv3, and iommu-map topology decoding (P2-R6).
//!
//! Coordinated by [`crate::platform::adapters::dtb_semantic::decode_dtb_semantics`]. Provides types,
//! validators, and internal emission helpers — not a second public decoder.
//!
//! Capacity note: host emission uses `MAX_PCI_HOSTS`, IOMMU units use
//! `MAX_IOMMUS`, and `iommu-map` tuples use `MAX_DMA_MAPPINGS` (maximum topology
//! records/mappings decoded in R6). No hidden module-local caps. Phandle
//! resolution reuses the effective `phandle` / `linux,phandle` values already
//! consolidated into each `DtbPciNodeView`.

use crate::platform::PlatformError;
use crate::platform::attributes::ArchitectureClass;

use crate::platform::adapters::contract::AdapterReport;
use crate::platform::adapters::dtb::{DtbEnvelope, DtbEvent, DtbObjectId};
use crate::platform::adapters::dtb_semantic::{
    DtbDecodedStatus, DtbSemanticPropertyKind, decode_nul_string, decode_single_be_u32,
    decode_status, string_list_contains_at,
};
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{AdapterFragmentBuilder, FragmentNodeId};
use crate::platform::adapters::pci_dma::{
    IommuAuthorityField, IommuPhysicalLocator, IommuSemanticAuthorityMap, PciConfigLayout,
    PciDmaMode, bus_ranges_overlap, emit_iommu_unit, emit_managed_by_iommu, emit_pci_host_bus,
    pci_bus_count, pci_host_bus_id, pci_host_end_rid_exclusive, pci_host_first_rid, ranges_overlap,
};
use crate::platform::adapters::semantic::{
    SemanticSourceObjectId, SemanticSourceObjectMap, SemanticSourceObjectOrigin, checked_inc,
    usize_to_u64,
};

/// Compact classification tag for a Device Tree PCI host firmware node.
pub const DT_TAG_PCI_HOST: u32 = u32::from_le_bytes(*b"PCIH");

/// Compact classification tag for a Device Tree IOMMU firmware node.
pub const DT_TAG_IOMMU: u32 = u32::from_le_bytes(*b"IOMU");

// ---------------------------------------------------------------------------
// PCI domain policy
// ---------------------------------------------------------------------------

/// Policy for resolving Device Tree PCI domain / segment identity.
///
/// There is intentionally no [`Default`] implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DtbPciDomainPolicy {
    /// Every PCI host must carry an explicit `linux,pci-domain`.
    RequireExplicit,
    /// A single host without domain defaults to domain 0; multiple hosts require explicit domains.
    SingleHostDefaultsToZero,
}

// ---------------------------------------------------------------------------
// Counters
// ---------------------------------------------------------------------------

/// Mutable PCI/DMA counters for DT R6 emission.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DtbPciDmaCounters {
    pub pci_hosts_recognized: u32,
    pub pci_hosts_emitted: u32,
    pub unsupported_pci_hosts: u32,
    pub iommu_nodes_recognized: u32,
    pub iommu_units_emitted: u32,
    pub pci_ranges_observed: u32,
    pub pci_ranges_deferred: u32,
    pub dma_windows_observed: u32,
    pub dma_windows_deferred: u32,
    pub iommu_map_tuples: u32,
    pub pci_rids_evaluated: u32,
    pub pci_rids_mapped: u32,
    pub pci_rids_unmapped: u32,
    pub whole_host_dma_relations_emitted: u32,
    pub whole_host_dma_relations_deferred: u32,
}

// ---------------------------------------------------------------------------
// Compatible helpers
// ---------------------------------------------------------------------------

/// Returns true when `compatible` string-list contains `needle` as a full entry.
pub(crate) fn compatible_list_contains(compatible: &[u8], needle: &[u8]) -> bool {
    let mut start = 0usize;
    while start < compatible.len() {
        let mut end = start;
        while end < compatible.len() && compatible[end] != 0 {
            end += 1;
        }
        if &compatible[start..end] == needle {
            return true;
        }
        if end >= compatible.len() {
            break;
        }
        start = end + 1;
    }
    false
}

// ---------------------------------------------------------------------------
// Property parsers
// ---------------------------------------------------------------------------

pub(crate) fn parse_bus_range(value: &[u8], node_offset: u64) -> Result<(u8, u8)> {
    if value.len() != 8 {
        return Err(AdapterError::InvalidDtbPciBusRange {
            node_offset,
            start: 0,
            end: 0,
        });
    }
    let start = read_be_u32(value, 0)?;
    let end = read_be_u32(value, 4)?;
    if start > 255 || end > 255 || start > end {
        return Err(AdapterError::InvalidDtbPciBusRange {
            node_offset,
            start,
            end,
        });
    }
    Ok((start as u8, end as u8))
}

pub(crate) fn parse_pci_domain(value: &[u8], node_offset: u64) -> Result<u16> {
    if value.len() != 4 {
        return Err(AdapterError::InvalidDtbPciDomain {
            node_offset,
            domain: 0,
        });
    }
    let domain = read_be_u32(value, 0)?;
    if domain > u32::from(u16::MAX) {
        return Err(AdapterError::InvalidDtbPciDomain {
            node_offset,
            domain,
        });
    }
    Ok(domain as u16)
}

pub(crate) fn parse_iommu_map_mask(value: Option<&[u8]>, node_offset: u64) -> Result<u16> {
    match value {
        None => Ok(0xFFFF),
        Some(bytes) => {
            if bytes.len() != 4 {
                return Err(AdapterError::InvalidDtbIommuMapMask {
                    node_offset,
                    mask: 0,
                });
            }
            let mask = read_be_u32(bytes, 0)?;
            if mask & !0xFFFF != 0 {
                return Err(AdapterError::InvalidDtbIommuMapMask { node_offset, mask });
            }
            Ok(mask as u16)
        }
    }
}

/// One `iommu-map` tuple under `#iommu-cells = 1` (4 cells / 16 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IommuMapTuple {
    pub rid_base: u32,
    pub phandle: u32,
    pub iommu_base: u32,
    pub length: u32,
}

/// Parse an `iommu-map` property into a capacity-bounded slot array.
///
/// Rules:
/// - empty property → error
/// - length must be divisible by 16 (no trailing bytes)
/// - `count <= MAX_DMA_MAPPINGS`
/// - zero length rejected
/// - input/output range overflow rejected
/// - phandle zero rejected
/// - returns `(slots, count)` with trailing slots `None`
///
/// Fills fixed Option[] slots by absolute index (capacity-bounded).
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
pub(crate) fn parse_iommu_map<const MAX_DMA_MAPPINGS: usize>(
    value: &[u8],
    node_offset: u64,
) -> Result<([Option<IommuMapTuple>; MAX_DMA_MAPPINGS], usize)> {
    let mut out: [Option<IommuMapTuple>; MAX_DMA_MAPPINGS] = [None; MAX_DMA_MAPPINGS];
    if value.is_empty() {
        return Err(AdapterError::InvalidDtbIommuMap { node_offset });
    }
    if !value.len().is_multiple_of(16) {
        return Err(AdapterError::InvalidDtbIommuMap { node_offset });
    }
    let count = value.len() / 16;
    if count > MAX_DMA_MAPPINGS {
        return Err(AdapterError::DmaMappingCandidateCapacityExceeded);
    }
    for i in 0..count {
        let off = i * 16;
        let rid_base = read_be_u32(value, off)?;
        let phandle = read_be_u32(value, off + 4)?;
        let iommu_base = read_be_u32(value, off + 8)?;
        let length = read_be_u32(value, off + 12)?;
        if length == 0 {
            return Err(AdapterError::InvalidDtbIommuMap { node_offset });
        }
        if phandle == 0 {
            return Err(AdapterError::InvalidDtbIommuMap { node_offset });
        }
        let _ = rid_base
            .checked_add(length)
            .ok_or(AdapterError::InvalidDtbIommuMap { node_offset })?;
        let _ = iommu_base
            .checked_add(length)
            .ok_or(AdapterError::InvalidDtbIommuMap { node_offset })?;
        out[i] = Some(IommuMapTuple {
            rid_base,
            phandle,
            iommu_base,
            length,
        });
    }
    Ok((out, count))
}

/// Result of resolving a single PCI RID through `iommu-map`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PciRidResolution {
    /// No mapping tuple covered the masked RID.
    Unmapped,
    /// Exactly one supported SMMUv3 target.
    Supported {
        /// Index into the emitted IOMMU table.
        iommu_index: usize,
        /// Translated IOMMU stream/device id.
        translated_id: u32,
    },
    /// Target exists but is not a supported SMMUv3.
    UnsupportedTarget,
    /// More than one tuple matched.
    Ambiguous,
}

/// Resolve a PCI RID through `iommu-map` using a monomorphized phandle resolver.
///
/// Prefer passing concrete IOMMU emission tables rather than trait objects.
pub(crate) fn resolve_pci_rid_mapping<F>(
    rid: u16,
    mask: u16,
    mappings: &[Option<IommuMapTuple>],
    mapping_count: usize,
    resolve_phandle: &F,
) -> Result<PciRidResolution>
where
    F: Fn(u32) -> Result<Option<usize>>,
{
    let masked = u32::from(rid & mask);
    let mut hits = 0u32;
    let mut supported: Option<(usize, u32)> = None;
    let mut unsupported = false;

    for slot in mappings.iter().take(mapping_count) {
        let Some(t) = *slot else {
            continue;
        };
        let end = t
            .rid_base
            .checked_add(t.length)
            .ok_or(AdapterError::OffsetOverflow)?;
        if masked >= t.rid_base && masked < end {
            hits = hits.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
            match resolve_phandle(t.phandle)? {
                None => unsupported = true,
                Some(idx) => {
                    let translated = masked
                        .checked_sub(t.rid_base)
                        .and_then(|d| d.checked_add(t.iommu_base))
                        .ok_or(AdapterError::OffsetOverflow)?;
                    supported = Some((idx, translated));
                }
            }
        }
    }

    if hits > 1 {
        return Ok(PciRidResolution::Ambiguous);
    }
    if hits == 0 {
        return Ok(PciRidResolution::Unmapped);
    }
    if unsupported {
        return Ok(PciRidResolution::UnsupportedTarget);
    }
    if let Some((idx, tid)) = supported {
        return Ok(PciRidResolution::Supported {
            iommu_index: idx,
            translated_id: tid,
        });
    }
    Ok(PciRidResolution::UnsupportedTarget)
}

/// Result of resolving an `iommu-map` phandle against validated DT node views.
///
/// Distinguishes missing targets from present-but-unsupported targets so
/// callers never collapse both into a single deferred path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DtbIommuTargetResolution {
    /// Phandle resolves to a supported SMMUv3 unit already staged by index.
    SupportedSmmuV3 {
        /// Index into the caller's emitted / staged SMMU table.
        index: usize,
    },
    /// Phandle resolves to a node that is not a supported SMMUv3 target.
    UnsupportedTarget,
    /// No node carries this effective phandle.
    Missing,
}

/// Resolve an `iommu-map` phandle via the same effective phandle values already
/// consolidated on node views (R5C rules: `phandle` / `linux,phandle`,
/// conflicts, duplicates, zero invalid).
pub(crate) fn resolve_iommu_phandle(
    phandle: u32,
    nodes: &[DtbPciNodeView<'_>],
    iommu_node_offsets: &[Option<u64>],
    iommu_count: usize,
) -> Result<DtbIommuTargetResolution> {
    if phandle == 0 {
        return Err(AdapterError::UnresolvedDtbPhandle { phandle });
    }
    let mut target_offset: Option<u64> = None;
    for n in nodes {
        if n.phandle == Some(phandle) {
            if target_offset.is_some() {
                // Should not happen: R5C index rejects duplicates before views.
                // The first offset must already exist when we detect the second.
                let first_node_offset = target_offset.ok_or(AdapterError::Model(
                    crate::platform::PlatformError::InconsistentModel,
                ))?;
                return Err(AdapterError::DuplicateDtbPhandle {
                    phandle,
                    first_node_offset,
                    second_node_offset: n.node_offset,
                });
            }
            target_offset = Some(n.node_offset);
        }
    }
    let Some(off) = target_offset else {
        return Ok(DtbIommuTargetResolution::Missing);
    };
    for i in 0..iommu_count {
        if iommu_node_offsets.get(i).and_then(|s| *s) == Some(off) {
            return Ok(DtbIommuTargetResolution::SupportedSmmuV3 { index: i });
        }
    }
    // Phandle resolves to a non-IOMMU / non-emitted node → unsupported target.
    Ok(DtbIommuTargetResolution::UnsupportedTarget)
}

/// Compatibility wrapper used by whole-host RID evaluation (index or unsupported).
fn resolve_iommu_phandle_index(
    phandle: u32,
    nodes: &[DtbPciNodeView<'_>],
    iommu_node_offsets: &[Option<u64>],
    iommu_count: usize,
) -> Result<Option<usize>> {
    match resolve_iommu_phandle(phandle, nodes, iommu_node_offsets, iommu_count)? {
        DtbIommuTargetResolution::SupportedSmmuV3 { index } => Ok(Some(index)),
        DtbIommuTargetResolution::UnsupportedTarget => Ok(None),
        DtbIommuTargetResolution::Missing => Err(AdapterError::UnresolvedDtbPhandle { phandle }),
    }
}

// ---------------------------------------------------------------------------
// Config aperture / ranges
// ---------------------------------------------------------------------------

pub(crate) fn parse_single_reg_aperture(
    reg: &[u8],
    address_cells: u32,
    size_cells: u32,
    node_offset: u64,
) -> Result<(u64, u64)> {
    let addr_w = match address_cells {
        1 => 4usize,
        2 => 8usize,
        _ => {
            return Err(AdapterError::UnsupportedDtbCellCount {
                count: address_cells,
            });
        }
    };
    let size_w = match size_cells {
        1 => 4usize,
        2 => 8usize,
        _ => {
            return Err(AdapterError::UnsupportedDtbCellCount { count: size_cells });
        }
    };
    let entry = addr_w
        .checked_add(size_w)
        .ok_or(AdapterError::OffsetOverflow)?;
    if reg.len() != entry {
        return Err(AdapterError::InvalidDtbPciConfigReg { node_offset });
    }
    let base = read_cells_be(reg, 0, address_cells)?;
    let size = read_cells_be(reg, addr_w, size_cells)?;
    if size == 0 {
        return Err(AdapterError::InvalidDtbPciConfigReg { node_offset });
    }
    let _ = base
        .checked_add(size)
        .ok_or(AdapterError::PciConfigRangeOverflow)?;
    Ok((base, size))
}

fn read_cells_be(bytes: &[u8], offset: usize, cells: u32) -> Result<u64> {
    match cells {
        1 => Ok(u64::from(read_be_u32(bytes, offset)?)),
        2 => {
            let hi = u64::from(read_be_u32(bytes, offset)?);
            let lo = u64::from(read_be_u32(bytes, offset + 4)?);
            Ok((hi << 32) | lo)
        }
        _ => Err(AdapterError::UnsupportedDtbCellCount { count: cells }),
    }
}

pub(crate) fn validate_pci_config_aperture(
    layout: PciConfigLayout,
    base: u64,
    size: u64,
    bus_start: u8,
    bus_end: u8,
    node_offset: u64,
) -> Result<()> {
    let count = pci_bus_count(bus_start, bus_end)?;
    let min = layout
        .min_config_size(count)
        .ok_or(AdapterError::PciConfigRangeOverflow)?;
    if size < min {
        return Err(AdapterError::InvalidDtbPciConfigReg { node_offset });
    }
    let align = layout.base_alignment();
    if !base.is_multiple_of(align) {
        return Err(AdapterError::InvalidDtbPciConfigReg { node_offset });
    }
    let _ = base
        .checked_add(size)
        .ok_or(AdapterError::PciConfigRangeOverflow)?;
    Ok(())
}

/// Validates `ranges` structurally for a PCI host (`#address-cells=3`, `#size-cells=2`).
pub(crate) fn validate_pci_ranges(
    ranges: &[u8],
    parent_address_cells: u32,
    node_offset: u64,
) -> Result<u32> {
    let parent_w = match parent_address_cells {
        1 => 4usize,
        2 => 8usize,
        _ => {
            return Err(AdapterError::UnsupportedDtbCellCount {
                count: parent_address_cells,
            });
        }
    };
    let tuple = 12usize
        .checked_add(parent_w)
        .and_then(|v| v.checked_add(8))
        .ok_or(AdapterError::OffsetOverflow)?;
    if ranges.is_empty() || !ranges.len().is_multiple_of(tuple) {
        return Err(AdapterError::InvalidDtbPciRanges { node_offset });
    }
    u32::try_from(ranges.len() / tuple).map_err(|_| AdapterError::OffsetOverflow)
}

/// Validates `dma-ranges` with the same cell geometry as `ranges`.
pub(crate) fn validate_dma_ranges(
    dma_ranges: &[u8],
    parent_address_cells: u32,
    node_offset: u64,
) -> Result<u32> {
    validate_pci_ranges(dma_ranges, parent_address_cells, node_offset)
        .map_err(|_| AdapterError::InvalidDtbDmaRanges { node_offset })
}

// ---------------------------------------------------------------------------
// Whole-host proof
// ---------------------------------------------------------------------------

enum WholeHostProof {
    SameIommu(usize),
    Deferred,
    Absent,
}

/// Whole-host DT proof over multi-arg mapping + phandle resolve path.
#[allow(clippy::too_many_arguments)] // coordinated multi-buffer emission path
fn prove_dt_whole_host<F>(
    bus_start: u8,
    bus_end: u8,
    mask: u16,
    mappings: &[Option<IommuMapTuple>],
    mapping_count: usize,
    node_offset: u64,
    resolve_phandle: &F,
    counters: &mut DtbPciDmaCounters,
) -> Result<WholeHostProof>
where
    F: Fn(u32) -> Result<Option<usize>>,
{
    let first = pci_host_first_rid(bus_start);
    let end = pci_host_end_rid_exclusive(bus_end)?;
    let mut common: Option<usize> = None;
    let mut any_mapped = false;
    let mut any_unmapped = false;
    let mut multi_or_unsupported = false;

    let mut rid = first;
    while rid < end {
        let rid_u16 = u16::try_from(rid).map_err(|_| AdapterError::OffsetOverflow)?;
        checked_inc(&mut counters.pci_rids_evaluated)?;
        match resolve_pci_rid_mapping(rid_u16, mask, mappings, mapping_count, resolve_phandle)? {
            PciRidResolution::Unmapped => {
                any_unmapped = true;
                checked_inc(&mut counters.pci_rids_unmapped)?;
            }
            PciRidResolution::Supported { iommu_index, .. } => {
                any_mapped = true;
                checked_inc(&mut counters.pci_rids_mapped)?;
                match common {
                    None => common = Some(iommu_index),
                    Some(c) if c == iommu_index => {}
                    Some(_) => multi_or_unsupported = true,
                }
            }
            PciRidResolution::UnsupportedTarget => {
                multi_or_unsupported = true;
            }
            PciRidResolution::Ambiguous => {
                return Err(AdapterError::AmbiguousDtbIommuMap {
                    node_offset,
                    rid: rid_u16,
                });
            }
        }
        rid = rid.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
    }

    if !any_mapped && any_unmapped && !multi_or_unsupported {
        return Ok(WholeHostProof::Absent);
    }
    if any_unmapped || multi_or_unsupported {
        return Ok(WholeHostProof::Deferred);
    }
    if let Some(idx) = common
        && any_mapped
    {
        return Ok(WholeHostProof::SameIommu(idx));
    }
    Ok(WholeHostProof::Absent)
}

// ---------------------------------------------------------------------------
// Node view + orchestration
// ---------------------------------------------------------------------------

/// Borrowed view of DT node fields needed for PCI/IOMMU decoding.
#[derive(Clone, Copy)]
pub(crate) struct DtbPciNodeView<'a> {
    #[allow(dead_code)]
    pub index: usize,
    pub object_id: DtbObjectId,
    pub node_offset: u64,
    /// Structural parent view index (`None` for the root).
    pub parent_index: Option<usize>,
    /// Parent `#address-cells` captured at `BeginNode` (0 when absent / root).
    pub parent_address_cells: u32,
    /// Parent `#size-cells` captured at `BeginNode` (0 when absent / root).
    pub parent_size_cells: u32,
    pub status_okay: bool,
    pub device_type: Option<&'a [u8]>,
    pub compatible: Option<&'a [u8]>,
    pub reg: Option<&'a [u8]>,
    pub bus_range: Option<&'a [u8]>,
    pub linux_pci_domain: Option<&'a [u8]>,
    pub ranges: Option<&'a [u8]>,
    pub dma_ranges: Option<&'a [u8]>,
    pub iommu_map: Option<&'a [u8]>,
    pub iommu_map_mask: Option<&'a [u8]>,
    pub iommu_cells: Option<u32>,
    pub dma_coherent: bool,
    pub iommus: Option<&'a [u8]>,
    pub address_cells: Option<u32>,
    pub size_cells: Option<u32>,
    pub phandle: Option<u32>,
    /// `msi-controller` boolean (empty property).
    pub msi_controller: bool,
    /// `#msi-cells` when present.
    pub msi_cells: Option<u32>,
    /// Zero-copy `msi-map` property bytes.
    pub msi_map: Option<&'a [u8]>,
    /// Zero-copy `msi-map-mask` property bytes.
    pub msi_map_mask: Option<&'a [u8]>,
    /// Zero-copy `msi-parent` property bytes.
    pub msi_parent: Option<&'a [u8]>,
    /// Zero-copy `interrupts-extended` property bytes (IMSIC foundational).
    pub interrupts_extended: Option<&'a [u8]>,
}

/// Dense result of [`scan_dtb_pci_node_views`].
pub(crate) struct DtbPciNodeViewSet<'a, const MAX_DT_NODES: usize> {
    /// Dense views in BeginNode document order (`views[0]` is root).
    pub views: [DtbPciNodeView<'a>; MAX_DT_NODES],
    /// Live view count.
    pub count: usize,
    /// Root `#address-cells`.
    pub root_address_cells: u32,
    /// Root `#size-cells`.
    pub root_size_cells: u32,
}

impl<'a, const MAX_DT_NODES: usize> DtbPciNodeViewSet<'a, MAX_DT_NODES> {
    /// Live view slice.
    pub fn as_slice(&self) -> &[DtbPciNodeView<'a>] {
        &self.views[..self.count]
    }
}

/// Empty placeholder view used when initialising fixed arrays.
pub(crate) fn empty_dtb_pci_node_view<'a>(placeholder_id: DtbObjectId) -> DtbPciNodeView<'a> {
    DtbPciNodeView {
        index: 0,
        object_id: placeholder_id,
        node_offset: 0,
        parent_index: None,
        parent_address_cells: 0,
        parent_size_cells: 0,
        status_okay: false,
        device_type: None,
        compatible: None,
        reg: None,
        bus_range: None,
        linux_pci_domain: None,
        ranges: None,
        dma_ranges: None,
        iommu_map: None,
        iommu_map_mask: None,
        iommu_cells: None,
        dma_coherent: false,
        iommus: None,
        address_cells: None,
        size_cells: None,
        phandle: None,
        msi_controller: false,
        msi_cells: None,
        msi_map: None,
        msi_map_mask: None,
        msi_parent: None,
        interrupts_extended: None,
    }
}

// ---------------------------------------------------------------------------
// Common DT PCI node-view scanner (shared by R6 decode and R8 routing)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct OpenPciNode<'a> {
    view_index: usize,
    object_id: Option<DtbObjectId>,
    node_offset: u64,
    parent_index: Option<usize>,
    parent_address_cells: u32,
    parent_size_cells: u32,
    device_type: Option<&'a [u8]>,
    compatible: Option<&'a [u8]>,
    bus_range: Option<&'a [u8]>,
    linux_pci_domain: Option<&'a [u8]>,
    reg: Option<&'a [u8]>,
    ranges: Option<&'a [u8]>,
    dma_ranges: Option<&'a [u8]>,
    iommu_map: Option<&'a [u8]>,
    iommu_map_mask: Option<&'a [u8]>,
    iommu_cells: Option<u32>,
    dma_coherent: bool,
    iommus: Option<&'a [u8]>,
    address_cells: Option<u32>,
    size_cells: Option<u32>,
    phandle: Option<u32>,
    linux_phandle: Option<u32>,
    status: Option<&'a [u8]>,
    msi_controller: bool,
    msi_cells: Option<u32>,
    msi_map: Option<&'a [u8]>,
    msi_map_mask: Option<&'a [u8]>,
    msi_parent: Option<&'a [u8]>,
    interrupts_extended: Option<&'a [u8]>,
}

/// Scans a DTB envelope into dense [`DtbPciNodeView`] records with R5C string
/// validation, duplicate-property rejection, and parent cell-count capture.
///
/// Used by both `decode_dtb_semantics` (R6) and `resolve_dtb_pci_device_iommu`
/// (R8). There is intentionally only one scanner implementation.
#[allow(clippy::needless_range_loop)]
pub(crate) fn scan_dtb_pci_node_views<'a, const MAX_DT_NODES: usize>(
    envelope: &'a DtbEnvelope<'a>,
) -> Result<DtbPciNodeViewSet<'a, MAX_DT_NODES>> {
    let mut views: [Option<DtbPciNodeView<'a>>; MAX_DT_NODES] = [None; MAX_DT_NODES];
    let mut view_count = 0usize;
    let mut stack: [OpenPciNode<'a>; MAX_DT_NODES] = [OpenPciNode::default(); MAX_DT_NODES];
    let mut depth = 0usize;

    for event in envelope.events() {
        let event = event?;
        match event {
            DtbEvent::BeginNode(node) => {
                if view_count >= MAX_DT_NODES || depth >= MAX_DT_NODES {
                    return Err(AdapterError::DtbSemanticNodeCapacityExceeded);
                }
                let idx = view_count;
                let (parent_index, parent_address_cells, parent_size_cells) = if depth == 0 {
                    (None, 0u32, 0u32)
                } else {
                    let parent = stack[depth - 1];
                    (
                        Some(parent.view_index),
                        parent.address_cells.unwrap_or_default(),
                        parent.size_cells.unwrap_or_default(),
                    )
                };
                stack[depth] = OpenPciNode {
                    view_index: idx,
                    object_id: Some(node.object_id()),
                    node_offset: node.object_id().byte_offset(),
                    parent_index,
                    parent_address_cells,
                    parent_size_cells,
                    ..OpenPciNode::default()
                };
                view_count = view_count
                    .checked_add(1)
                    .ok_or(AdapterError::OffsetOverflow)?;
                depth = depth.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
            }
            DtbEvent::Property(prop) => {
                if depth == 0 {
                    continue;
                }
                let cur = &mut stack[depth - 1];
                let node_offset = cur.node_offset;
                let name = prop.name();
                let value = prop.value();
                match name {
                    b"compatible" => {
                        if cur.compatible.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::Compatible,
                            });
                        }
                        validate_compatible_list(value, node_offset)?;
                        cur.compatible = Some(value);
                    }
                    b"device_type" => {
                        if cur.device_type.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::DeviceType,
                            });
                        }
                        cur.device_type = Some(decode_nul_string(
                            value,
                            node_offset,
                            DtbSemanticPropertyKind::DeviceType,
                        )?);
                    }
                    b"status" => {
                        if cur.status.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::Status,
                            });
                        }
                        cur.status = Some(decode_nul_string(
                            value,
                            node_offset,
                            DtbSemanticPropertyKind::Status,
                        )?);
                    }
                    b"bus-range" => {
                        if cur.bus_range.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::BusRange,
                            });
                        }
                        cur.bus_range = Some(value);
                    }
                    b"linux,pci-domain" => {
                        if cur.linux_pci_domain.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::LinuxPciDomain,
                            });
                        }
                        cur.linux_pci_domain = Some(value);
                    }
                    b"reg" => {
                        if cur.reg.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::Reg,
                            });
                        }
                        cur.reg = Some(value);
                    }
                    b"ranges" => {
                        if cur.ranges.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::Ranges,
                            });
                        }
                        cur.ranges = Some(value);
                    }
                    b"dma-ranges" => {
                        if cur.dma_ranges.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::DmaRanges,
                            });
                        }
                        cur.dma_ranges = Some(value);
                    }
                    b"iommu-map" => {
                        if cur.iommu_map.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::IommuMap,
                            });
                        }
                        cur.iommu_map = Some(value);
                    }
                    b"iommu-map-mask" => {
                        if cur.iommu_map_mask.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::IommuMapMask,
                            });
                        }
                        cur.iommu_map_mask = Some(value);
                    }
                    b"iommus" => {
                        if cur.iommus.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::Iommus,
                            });
                        }
                        cur.iommus = Some(value);
                    }
                    b"dma-coherent" => {
                        if cur.dma_coherent {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::DmaCoherent,
                            });
                        }
                        if !value.is_empty() {
                            return Err(AdapterError::InvalidEncoding);
                        }
                        cur.dma_coherent = true;
                    }
                    b"#iommu-cells" => {
                        if cur.iommu_cells.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::IommuCells,
                            });
                        }
                        cur.iommu_cells = Some(decode_single_be_u32(value)?);
                    }
                    b"#address-cells" => {
                        if cur.address_cells.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::AddressCells,
                            });
                        }
                        cur.address_cells = Some(decode_single_be_u32(value)?);
                    }
                    b"#size-cells" => {
                        if cur.size_cells.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::SizeCells,
                            });
                        }
                        cur.size_cells = Some(decode_single_be_u32(value)?);
                    }
                    b"phandle" => {
                        if cur.phandle.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::Phandle,
                            });
                        }
                        cur.phandle = Some(decode_single_be_u32(value)?);
                    }
                    b"linux,phandle" => {
                        if cur.linux_phandle.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::LinuxPhandle,
                            });
                        }
                        cur.linux_phandle = Some(decode_single_be_u32(value)?);
                    }
                    b"msi-controller" => {
                        if cur.msi_controller {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::MsiController,
                            });
                        }
                        if !value.is_empty() {
                            return Err(AdapterError::InvalidDtbMsiControllerProperty {
                                node_offset,
                            });
                        }
                        cur.msi_controller = true;
                    }
                    b"#msi-cells" => {
                        if cur.msi_cells.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::MsiCells,
                            });
                        }
                        cur.msi_cells = Some(decode_single_be_u32(value)?);
                    }
                    b"msi-map" => {
                        if cur.msi_map.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::MsiMap,
                            });
                        }
                        cur.msi_map = Some(value);
                    }
                    b"msi-map-mask" => {
                        if cur.msi_map_mask.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::MsiMapMask,
                            });
                        }
                        cur.msi_map_mask = Some(value);
                    }
                    b"msi-parent" => {
                        if cur.msi_parent.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::MsiParent,
                            });
                        }
                        cur.msi_parent = Some(value);
                    }
                    b"interrupts-extended" => {
                        if cur.interrupts_extended.is_some() {
                            return Err(AdapterError::DuplicateDtbSemanticProperty {
                                node_offset,
                                property: DtbSemanticPropertyKind::InterruptsExtended,
                            });
                        }
                        cur.interrupts_extended = Some(value);
                    }
                    _ => {}
                }
            }
            DtbEvent::EndNode { .. } => {
                if depth == 0 {
                    return Err(AdapterError::InvalidEncoding);
                }
                depth = depth.checked_sub(1).ok_or(AdapterError::OffsetOverflow)?;
                let n = stack[depth];
                let object_id = n.object_id.ok_or(AdapterError::InvalidEncoding)?;
                let node_offset = n.node_offset;
                let idx = n.view_index;
                if idx >= view_count {
                    return Err(AdapterError::InvalidEncoding);
                }

                let status = decode_status(n.status, node_offset)?;
                let status_okay = matches!(status, DtbDecodedStatus::Okay);

                // Fixed precedence, independent of DTB property lexical order:
                // 1) phandle present and zero
                // 2) linux,phandle present and zero
                // 3) both present and different
                // 4) effective phandle (phandle preferred, else linux,phandle)
                let phandle = match (n.phandle, n.linux_phandle) {
                    (Some(0), _) => {
                        return Err(AdapterError::InvalidDtbPhandleValue {
                            node_offset,
                            property: DtbSemanticPropertyKind::Phandle,
                            value: 0,
                        });
                    }
                    (_, Some(0)) => {
                        return Err(AdapterError::InvalidDtbPhandleValue {
                            node_offset,
                            property: DtbSemanticPropertyKind::LinuxPhandle,
                            value: 0,
                        });
                    }
                    (Some(a), Some(b)) if a != b => {
                        return Err(AdapterError::ConflictingDtbNodePhandles {
                            node_offset,
                            phandle: a,
                            linux_phandle: b,
                        });
                    }
                    (Some(a), _) => Some(a),
                    (None, Some(b)) => Some(b),
                    (None, None) => None,
                };

                views[idx] = Some(DtbPciNodeView {
                    index: idx,
                    object_id,
                    node_offset,
                    parent_index: n.parent_index,
                    parent_address_cells: n.parent_address_cells,
                    parent_size_cells: n.parent_size_cells,
                    status_okay,
                    device_type: n.device_type,
                    compatible: n.compatible,
                    reg: n.reg,
                    bus_range: n.bus_range,
                    linux_pci_domain: n.linux_pci_domain,
                    ranges: n.ranges,
                    dma_ranges: n.dma_ranges,
                    iommu_map: n.iommu_map,
                    iommu_map_mask: n.iommu_map_mask,
                    iommu_cells: n.iommu_cells,
                    dma_coherent: n.dma_coherent,
                    iommus: n.iommus,
                    address_cells: n.address_cells,
                    size_cells: n.size_cells,
                    phandle,
                    msi_controller: n.msi_controller,
                    msi_cells: n.msi_cells,
                    msi_map: n.msi_map,
                    msi_map_mask: n.msi_map_mask,
                    msi_parent: n.msi_parent,
                    interrupts_extended: n.interrupts_extended,
                });
            }
            _ => {}
        }
    }

    if view_count == 0 {
        return Err(AdapterError::InvalidDtbRootName);
    }
    if depth != 0 {
        return Err(AdapterError::InvalidEncoding);
    }

    // Global effective-phandle uniqueness: reject zero (already handled per
    // node), conflicting phandle/linux,phandle (already handled per node), and
    // the same effective value claimed by two different nodes — whether or not
    // the phandle is referenced by iommu-map / interrupt-parent.
    for i in 0..view_count {
        let vi = views[i].ok_or(AdapterError::InvalidEncoding)?;
        let Some(ph_i) = vi.phandle else {
            continue;
        };
        for j in 0..i {
            let vj = views[j].ok_or(AdapterError::InvalidEncoding)?;
            if vj.phandle == Some(ph_i) {
                return Err(AdapterError::DuplicateDtbPhandle {
                    phandle: ph_i,
                    first_node_offset: vj.node_offset,
                    second_node_offset: vi.node_offset,
                });
            }
        }
    }

    let root = views[0].ok_or(AdapterError::InvalidEncoding)?;
    let root_address_cells = root
        .address_cells
        .ok_or(AdapterError::MissingDtbRootAddressCells)?;
    let root_size_cells = root
        .size_cells
        .ok_or(AdapterError::MissingDtbRootSizeCells)?;
    if root_address_cells == 0 || root_address_cells > 2 {
        return Err(AdapterError::UnsupportedDtbCellCount {
            count: root_address_cells,
        });
    }
    if root_size_cells == 0 || root_size_cells > 2 {
        return Err(AdapterError::UnsupportedDtbCellCount {
            count: root_size_cells,
        });
    }

    let mut dense = [empty_dtb_pci_node_view(root.object_id); MAX_DT_NODES];
    for i in 0..view_count {
        dense[i] = views[i].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
    }

    Ok(DtbPciNodeViewSet {
        views: dense,
        count: view_count,
        root_address_cells,
        root_size_cells,
    })
}

fn validate_compatible_list(value: &[u8], node_offset: u64) -> Result<()> {
    // Reuse the R5C string-list shape check via a never-matching entry.
    match string_list_contains_at(value, b"__never_match_compat__", node_offset) {
        Ok(_) => Ok(()),
        Err(AdapterError::InvalidDtbCompatibleList { .. }) => {
            Err(AdapterError::InvalidDtbCompatibleList { node_offset })
        }
        Err(e) => Err(e),
    }
}

/// Resolves parent cell counts required to decode a child `reg` property.
pub(crate) fn parent_cells_for_reg(view: &DtbPciNodeView<'_>) -> Result<(u32, u32)> {
    if view.parent_index.is_none() {
        return Err(AdapterError::MissingDtbPciAddressCells {
            node_offset: view.node_offset,
        });
    }
    if view.parent_address_cells == 0 {
        return Err(AdapterError::MissingDtbPciAddressCells {
            node_offset: view.node_offset,
        });
    }
    if view.parent_size_cells == 0 {
        return Err(AdapterError::MissingDtbPciSizeCells {
            node_offset: view.node_offset,
        });
    }
    if view.parent_address_cells > 2 {
        return Err(AdapterError::UnsupportedDtbCellCount {
            count: view.parent_address_cells,
        });
    }
    if view.parent_size_cells > 2 {
        return Err(AdapterError::UnsupportedDtbCellCount {
            count: view.parent_size_cells,
        });
    }
    Ok((view.parent_address_cells, view.parent_size_cells))
}

#[derive(Clone, Copy)]
struct EmittedIommu {
    handle: FragmentNodeId,
    #[allow(dead_code)]
    unit_id: u32,
    #[allow(dead_code)]
    locator: IommuPhysicalLocator,
}

/// Orchestrates foundational DT PCI/IOMMU decoding over fixed Option[] buffers.
#[allow(clippy::too_many_arguments)] // coordinated multi-buffer emission path
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
pub(crate) fn decode_dtb_pci_dma<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_PCI_HOSTS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    architecture: ArchitectureClass,
    mode: PciDmaMode,
    domain_policy: DtbPciDomainPolicy,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    nodes: &[DtbPciNodeView<'_>],
    root_address_cells: u32,
    root_size_cells: u32,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    adapter_report: &mut AdapterReport,
    mut emit_fw: impl FnMut(
        DtbObjectId,
        u32,
        &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
        &mut SemanticSourceObjectMap<MAX_OBJECTS>,
        &mut AdapterReport,
    ) -> Result<(FragmentNodeId, SemanticSourceObjectId)>,
) -> Result<DtbPciDmaCounters> {
    // MAX_DMA_MAPPINGS bounds iommu-map tuples on the Foundational path via
    // monomorphisation; the Disabled branch needs no artificial reference.
    let mut counters = DtbPciDmaCounters::default();
    if !matches!(mode, PciDmaMode::Foundational) {
        return Ok(counters);
    }

    struct HostCand<'a> {
        segment: u16,
        layout: PciConfigLayout,
        bus_start: u8,
        bus_end: u8,
        config_base: u64,
        config_size: u64,
        node_offset: u64,
        object_id: DtbObjectId,
        iommu_map: Option<&'a [u8]>,
        iommu_map_mask: Option<&'a [u8]>,
    }

    // Host capacity is exactly MAX_PCI_HOSTS — no hidden local cap.
    let mut hosts: [Option<HostCand<'_>>; MAX_PCI_HOSTS] = [const { None }; MAX_PCI_HOSTS];
    let mut host_count = 0usize;

    // First pass: recognize hosts (domain deferred)
    for node in nodes.iter() {
        if !node.status_okay {
            continue;
        }
        let Some(compat) = node.compatible else {
            continue;
        };
        let is_ecam = compatible_list_contains(compat, b"pci-host-ecam-generic");
        let is_cam = compatible_list_contains(compat, b"pci-host-cam-generic");
        if !is_ecam && !is_cam {
            if node.device_type == Some(b"pci") {
                checked_inc(&mut counters.unsupported_pci_hosts)?;
            }
            continue;
        }
        checked_inc(&mut counters.pci_hosts_recognized)?;

        if node.device_type != Some(b"pci") {
            return Err(AdapterError::InvalidDtbPciConfigReg {
                node_offset: node.node_offset,
            });
        }
        // Absent → Missing*; present but wrong → Unsupported*. Never use 0 for absence.
        match node.address_cells {
            None => {
                return Err(AdapterError::MissingDtbPciAddressCells {
                    node_offset: node.node_offset,
                });
            }
            Some(3) => {}
            Some(count) => {
                return Err(AdapterError::UnsupportedDtbCellCount { count });
            }
        }
        match node.size_cells {
            None => {
                return Err(AdapterError::MissingDtbPciSizeCells {
                    node_offset: node.node_offset,
                });
            }
            Some(2) => {}
            Some(count) => {
                return Err(AdapterError::UnsupportedDtbCellCount { count });
            }
        }
        let bus_range = node.bus_range.ok_or(AdapterError::MissingDtbPciBusRange {
            node_offset: node.node_offset,
        })?;
        let (bus_start, bus_end) = parse_bus_range(bus_range, node.node_offset)?;
        let reg = node.reg.ok_or(AdapterError::InvalidDtbPciConfigReg {
            node_offset: node.node_offset,
        })?;
        let (addr_cells, size_cells) = parent_cells_for_reg(node)?;
        let (config_base, config_size) =
            parse_single_reg_aperture(reg, addr_cells, size_cells, node.node_offset)?;
        let layout = if is_ecam {
            PciConfigLayout::Ecam
        } else {
            PciConfigLayout::Cam
        };
        validate_pci_config_aperture(
            layout,
            config_base,
            config_size,
            bus_start,
            bus_end,
            node.node_offset,
        )?;
        let ranges = node.ranges.ok_or(AdapterError::MissingDtbPciRanges {
            node_offset: node.node_offset,
        })?;
        let range_count = validate_pci_ranges(ranges, root_address_cells, node.node_offset)?;
        for _ in 0..range_count {
            checked_inc(&mut counters.pci_ranges_observed)?;
            checked_inc(&mut counters.pci_ranges_deferred)?;
        }
        if let Some(dr) = node.dma_ranges {
            let n = validate_dma_ranges(dr, root_address_cells, node.node_offset)?;
            for _ in 0..n {
                checked_inc(&mut counters.dma_windows_observed)?;
                checked_inc(&mut counters.dma_windows_deferred)?;
            }
        }
        if node.iommus.is_some() {
            return Err(AdapterError::UnsupportedDtbPciIommusProperty {
                node_offset: node.node_offset,
            });
        }
        if host_count >= MAX_PCI_HOSTS {
            return Err(AdapterError::PciHostCandidateCapacityExceeded);
        }
        hosts[host_count] = Some(HostCand {
            segment: 0,
            layout,
            bus_start,
            bus_end,
            config_base,
            config_size,
            node_offset: node.node_offset,
            object_id: node.object_id,
            iommu_map: node.iommu_map,
            iommu_map_mask: node.iommu_map_mask,
        });
        host_count += 1;
    }

    // Domain policy second pass
    for i in 0..host_count {
        let h_off = hosts[i]
            .as_ref()
            .ok_or(AdapterError::InvalidEncoding)?
            .node_offset;
        let node = nodes
            .iter()
            .find(|n| n.node_offset == h_off)
            .ok_or(AdapterError::InvalidEncoding)?;
        let domain = match (domain_policy, node.linux_pci_domain, host_count) {
            (_, Some(raw), _) => parse_pci_domain(raw, node.node_offset)?,
            (DtbPciDomainPolicy::SingleHostDefaultsToZero, None, 1) => 0,
            (DtbPciDomainPolicy::SingleHostDefaultsToZero, None, _)
            | (DtbPciDomainPolicy::RequireExplicit, None, _) => {
                return Err(AdapterError::MissingDtbPciDomain {
                    node_offset: node.node_offset,
                });
            }
        };
        if let Some(ref mut h) = hosts[i] {
            h.segment = domain;
        }
    }

    // Overlaps
    for i in 0..host_count {
        let a = hosts[i].as_ref().ok_or(AdapterError::InvalidEncoding)?;
        for j in (i + 1)..host_count {
            let b = hosts[j].as_ref().ok_or(AdapterError::InvalidEncoding)?;
            if a.segment == b.segment
                && bus_ranges_overlap(a.bus_start, a.bus_end, b.bus_start, b.bus_end)
            {
                return Err(AdapterError::OverlappingPciBusRanges { segment: a.segment });
            }
            let a1 = a
                .config_base
                .checked_add(a.config_size)
                .ok_or(AdapterError::PciConfigRangeOverflow)?;
            let b1 = b
                .config_base
                .checked_add(b.config_size)
                .ok_or(AdapterError::PciConfigRangeOverflow)?;
            if ranges_overlap(a.config_base, a1, b.config_base, b1) {
                return Err(AdapterError::OverlappingPciConfigWindows);
            }
            let id_a = pci_host_bus_id(a.layout, a.bus_start, a.bus_end)?;
            let id_b = pci_host_bus_id(b.layout, b.bus_start, b.bus_end)?;
            if a.segment == b.segment && id_a == id_b {
                return Err(AdapterError::ConflictingPciHostCandidate {
                    segment: a.segment,
                    bus_id: id_a,
                });
            }
        }
    }

    // Deterministic order
    for i in 1..host_count {
        let mut j = i;
        while j > 0 {
            let left = hosts[j - 1].as_ref().ok_or(AdapterError::InvalidEncoding)?;
            let right = hosts[j].as_ref().ok_or(AdapterError::InvalidEncoding)?;
            let key_l = (
                left.segment,
                left.layout.tag(),
                left.bus_start,
                left.bus_end,
                left.config_base,
            );
            let key_r = (
                right.segment,
                right.layout.tag(),
                right.bus_start,
                right.bus_end,
                right.config_base,
            );
            if key_r >= key_l {
                break;
            }
            hosts.swap(j - 1, j);
            j -= 1;
        }
    }

    // SMMUv3 — capacity is exactly MAX_IOMMUS.
    let mut iommus: [Option<EmittedIommu>; MAX_IOMMUS] = [None; MAX_IOMMUS];
    let mut iommu_node_offsets: [Option<u64>; MAX_IOMMUS] = [None; MAX_IOMMUS];
    let mut iommu_count = 0usize;

    for node in nodes.iter() {
        if !node.status_okay {
            continue;
        }
        let Some(compat) = node.compatible else {
            continue;
        };
        if !compatible_list_contains(compat, b"arm,smmu-v3") {
            continue;
        }
        checked_inc(&mut counters.iommu_nodes_recognized)?;
        if !matches!(architecture, ArchitectureClass::Aarch64) {
            return Err(AdapterError::DtbIommuArchitectureMismatch {
                expected: architecture,
            });
        }
        // Absent → Missing*; present but wrong → Invalid*. Never use 0 for absence.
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
        // DTSpec: `reg` is encoded with the parent node's cell counts.
        let (addr_cells, size_cells) = parent_cells_for_reg(node)?;
        let (base, _) = parse_single_reg_aperture(reg, addr_cells, size_cells, node.node_offset)?;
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
        if iommu_count >= MAX_IOMMUS {
            return Err(AdapterError::IommuCandidateCapacityExceeded);
        }
        let _ = (root_address_cells, root_size_cells);
        let (handle, _fw, _) = emit_iommu_unit(
            builder,
            objects,
            desc,
            SemanticSourceObjectOrigin::DtbNode(node.object_id),
            DT_TAG_IOMMU,
            adapter_report,
        )?;
        checked_inc(&mut counters.iommu_units_emitted)?;
        iommus[iommu_count] = Some(EmittedIommu {
            handle,
            unit_id: desc.unit_id(),
            locator,
        });
        iommu_node_offsets[iommu_count] = Some(node.node_offset);
        iommu_count += 1;
    }

    // Emit hosts + iommu-map
    for i in 0..host_count {
        let h = hosts[i].as_ref().ok_or(AdapterError::InvalidEncoding)?;
        let (fw, obj) = emit_fw(
            h.object_id,
            DT_TAG_PCI_HOST,
            builder,
            objects,
            adapter_report,
        )?;
        let handle = emit_pci_host_bus(
            builder,
            objects,
            h.segment,
            h.layout,
            h.bus_start,
            h.bus_end,
            fw,
            obj,
            adapter_report,
        )?;
        checked_inc(&mut counters.pci_hosts_emitted)?;

        if let Some(map_bytes) = h.iommu_map {
            let (tuples, mapping_count) =
                parse_iommu_map::<MAX_DMA_MAPPINGS>(map_bytes, h.node_offset)?;
            for t in tuples.iter().take(mapping_count) {
                if t.is_some() {
                    checked_inc(&mut counters.iommu_map_tuples)?;
                }
            }
            let mask = parse_iommu_map_mask(h.iommu_map_mask, h.node_offset)?;
            let resolve = |ph: u32| -> Result<Option<usize>> {
                resolve_iommu_phandle_index(ph, nodes, &iommu_node_offsets, iommu_count)
            };
            match prove_dt_whole_host(
                h.bus_start,
                h.bus_end,
                mask,
                &tuples,
                mapping_count,
                h.node_offset,
                &resolve,
                &mut counters,
            )? {
                WholeHostProof::SameIommu(idx) => {
                    let iommu = iommus[idx].ok_or(AdapterError::InvalidEncoding)?;
                    emit_managed_by_iommu(builder, handle, iommu.handle, adapter_report)?;
                    checked_inc(&mut counters.whole_host_dma_relations_emitted)?;
                }
                WholeHostProof::Deferred => {
                    checked_inc(&mut counters.whole_host_dma_relations_deferred)?;
                }
                WholeHostProof::Absent => {}
            }
        }
    }

    Ok(counters)
}

fn remaining_bytes(len: usize, offset: usize) -> Result<u64> {
    let rem = len
        .checked_sub(offset)
        .ok_or(AdapterError::OffsetOverflow)?;
    usize_to_u64(rem)
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Result<u32> {
    let end = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: usize_to_u64(offset)?,
            needed: 4,
            remaining: remaining_bytes(bytes.len(), offset)?,
        });
    }
    Ok(u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}
