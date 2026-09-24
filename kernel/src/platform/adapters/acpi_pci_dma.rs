//! ACPI MCFG / IORT / DMAR / IVRS PCI host and IOMMU topology decoding (P2-R6).
//!
//! Coordinated by [`crate::platform::adapters::acpi_semantic::decode_acpi_semantics`]. This module
//! provides zero-copy iterators, validators, candidate collection, and internal
//! emission helpers — not a second public decoder entry point.
//!
//! Capacity note: topology records and ID mappings decoded in R6 are bounded by
//! the caller-configured `MAX_DMA_MAPPINGS` generic (maximum topology
//! records/mappings decoded in R6). Host and IOMMU unit emission use
//! `MAX_PCI_HOSTS` and `MAX_IOMMUS` respectively. No hidden module-local caps.

use core::iter::FusedIterator;

use crate::platform::attributes::ArchitectureClass;
use crate::platform::{FirmwareSource, PlatformNode};

use crate::platform::adapters::acpi::{
    ACPI_DESCRIPTION_HEADER_LENGTH, AcpiObjectId, AcpiSignature, AcpiTableCatalogue,
    AcpiTableEnvelope,
};
use crate::platform::adapters::contract::AdapterReport;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{AdapterFragmentBuilder, FragmentNodeId};
use crate::platform::adapters::pci_dma::{
    ACPI_STRUCTURE_DMAR_DEVICE_SCOPE, ACPI_STRUCTURE_DMAR_STRUCTURE,
    ACPI_STRUCTURE_IORT_ID_MAPPING, ACPI_STRUCTURE_IORT_NODE, ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
    ACPI_STRUCTURE_IVRS_STRUCTURE, ACPI_STRUCTURE_MCFG_ALLOCATION, ACPI_TAG_DMAR, ACPI_TAG_IORT,
    ACPI_TAG_IVRS, ACPI_TAG_MCFG, IommuPhysicalLocator, IommuSemanticAuthorityMap, PciConfigLayout,
    PciDmaMode, bus_ranges_overlap, ecam_size, emit_managed_by_iommu, emit_pci_host_bus,
    iommu_node_from_authority, pci_host_bus_id, pci_host_end_rid_exclusive, pci_host_first_rid,
    ranges_overlap,
};
use crate::platform::adapters::semantic::{
    SemanticSourceObjectId, SemanticSourceObjectMap, SemanticSourceObjectOrigin, checked_inc,
    emit_described_by_firmware, emit_firmware_node, emit_firmware_parent, provenance_for,
    record_node_delta, usize_to_u32, usize_to_u64,
};

// IORT node types (DEN0049 / ACPI 6.6 IORT)
const IORT_TYPE_ITS_GROUP: u8 = 0;
const IORT_TYPE_NAMED_COMPONENT: u8 = 1;
const IORT_TYPE_PCI_ROOT_COMPLEX: u8 = 2;
const IORT_TYPE_SMMUV1V2: u8 = 3;
const IORT_TYPE_SMMUV3: u8 = 4;
const IORT_TYPE_PMCG: u8 = 5;
const IORT_TYPE_RMR: u8 = 6;

/// Normative IORT generic node header length (Type, Length, Revision,
/// Identifier, Mapping Count, Mapping Offset).
const IORT_GENERIC_HEADER_LEN: usize = 16;

// DMAR structure types
const DMAR_TYPE_DRHD: u16 = 0;
const DMAR_DRHD_INCLUDE_PCI_ALL: u8 = 1;
const DMAR_SCOPE_TYPE_ENDPOINT: u8 = 1;
const DMAR_SCOPE_TYPE_BRIDGE: u8 = 2;

// IVHD types
const IVHD_TYPE_10: u8 = 0x10;
const IVHD_TYPE_11: u8 = 0x11;
const IVHD_TYPE_40: u8 = 0x40;
const IVHD_ENTRY_TYPE_HID: u8 = 0xF0;
/// Minimum fixed header of a type-0xF0 HID entry before the UID payload.
const IVHD_HID_HEADER_LEN: usize = 22;

/// Absolute table offset from a body-relative position. Never fabricates
/// sentinel offsets on overflow.
fn absolute_u32_offset(base: u32, relative: usize) -> Result<u32> {
    let rel = usize_to_u32(relative)?;
    base.checked_add(rel).ok_or(AdapterError::OffsetOverflow)
}

// ---------------------------------------------------------------------------
// Public iterators / views
// ---------------------------------------------------------------------------

/// One IORT node borrowed from an IORT table body.
#[derive(Clone, Copy, Debug)]
pub struct AcpiIortNode<'a> {
    node_type: u8,
    length: u16,
    revision: u8,
    identifier: u32,
    byte_offset: u32,
    bytes: &'a [u8],
}

impl<'a> AcpiIortNode<'a> {
    /// IORT node type field.
    pub const fn node_type(&self) -> u8 {
        self.node_type
    }
    /// Declared node length in bytes.
    pub const fn length(&self) -> u16 {
        self.length
    }
    /// Node revision.
    pub const fn revision(&self) -> u8 {
        self.revision
    }
    /// Node identifier field.
    pub const fn identifier(&self) -> u32 {
        self.identifier
    }
    /// Byte offset of this node from the start of the complete table.
    pub const fn byte_offset(&self) -> u32 {
        self.byte_offset
    }
    /// Borrowed node bytes (exactly `length` bytes).
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

/// One IORT ID mapping entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcpiIortIdMapping {
    /// Input base ID.
    pub input_base: u32,
    /// ACPI "ID Count" field: number of IDs in the range **minus one**.
    ///
    /// Normative semantics: the mapping covers `id_count + 1` IDs, so
    /// `id_count == 0` maps exactly one ID (`input_base`).
    pub id_count: u32,
    /// Output base ID.
    pub output_base: u32,
    /// Byte offset of the output reference node within the table.
    pub output_reference: u32,
    /// Mapping flags.
    pub flags: u32,
    /// Byte offset of this mapping within the complete table.
    pub byte_offset: u32,
}

/// Half-open input ID range `[start, end_exclusive)` for an IORT mapping.
///
/// Per the IORT specification, `ID Count` is one less than the number of IDs:
/// `end_exclusive = input_base + id_count + 1` (checked arithmetic).
pub fn iort_input_range(mapping: AcpiIortIdMapping) -> Result<(u32, u32)> {
    let span = mapping
        .id_count
        .checked_add(1)
        .ok_or(AdapterError::InvalidAcpiIortIdMapping {
            byte_offset: mapping.byte_offset,
        })?;
    let end =
        mapping
            .input_base
            .checked_add(span)
            .ok_or(AdapterError::InvalidAcpiIortIdMapping {
                byte_offset: mapping.byte_offset,
            })?;
    Ok((mapping.input_base, end))
}

/// Iterator over IORT nodes.
///
/// After the first error, subsequent `next()` calls return `None` forever.
#[derive(Clone, Debug)]
pub struct AcpiIortNodeIter<'a> {
    table_bytes: &'a [u8],
    table_body_offset: u32,
    position: usize,
    remaining_nodes: u32,
    finished: bool,
}

impl<'a> AcpiIortNodeIter<'a> {
    /// Creates an iterator over IORT nodes in `body`.
    ///
    /// `table_body_offset` is the absolute offset of `body[0]` within the table.
    /// `node_count` and `node_offset` are the IORT header fields (node offset is
    /// absolute within the table; body must start at the common header end).
    pub fn try_new(
        table_bytes: &'a [u8],
        body: &'a [u8],
        table_body_offset: u32,
        node_count: u32,
        node_offset: u32,
    ) -> Result<Self> {
        // node_offset is absolute from table start; body starts at header end.
        let body_start = table_body_offset;
        if node_offset < body_start {
            return Err(AdapterError::InvalidAcpiIortEnvelope);
        }
        let rel = node_offset
            .checked_sub(body_start)
            .ok_or(AdapterError::InvalidAcpiIortEnvelope)?;
        let rel_usize = usize::try_from(rel).map_err(|_| AdapterError::OffsetOverflow)?;
        if rel_usize > body.len() {
            return Err(AdapterError::InvalidAcpiIortEnvelope);
        }
        // Verify nodes end exactly at body end when fully consumed later.
        let _ = table_bytes;
        Ok(AcpiIortNodeIter {
            table_bytes: body,
            table_body_offset: body_start,
            position: rel_usize,
            remaining_nodes: node_count,
            finished: false,
        })
    }
}

impl<'a> Iterator for AcpiIortNodeIter<'a> {
    type Item = Result<AcpiIortNode<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self.remaining_nodes == 0 {
            // Exact end: no trailing bytes after declared nodes.
            if self.position != self.table_bytes.len() {
                self.finished = true;
                return Some(Err(AdapterError::InvalidAcpiIortEnvelope));
            }
            self.finished = true;
            return None;
        }
        let abs = match absolute_u32_offset(self.table_body_offset, self.position) {
            Ok(v) => v,
            Err(e) => {
                self.finished = true;
                return Some(Err(e));
            }
        };
        if self
            .position
            .checked_add(IORT_GENERIC_HEADER_LEN)
            .map(|e| e > self.table_bytes.len())
            != Some(false)
        {
            self.finished = true;
            return Some(Err(AdapterError::InvalidAcpiIortNode { byte_offset: abs }));
        }
        let node_type = self.table_bytes[self.position];
        let length = u16::from_le_bytes([
            self.table_bytes[self.position + 1],
            self.table_bytes[self.position + 2],
        ]);
        // IORT generic header (normative): Type u8 @0, Length u16 @1, Revision u8 @3,
        // Identifier u32 @4, Mapping Count u32 @8, Mapping Offset u32 @12 → 16 bytes.
        // Node-specific data begins at offset 16.
        if usize::from(length) < IORT_GENERIC_HEADER_LEN {
            self.finished = true;
            return Some(Err(AdapterError::InvalidAcpiIortNode { byte_offset: abs }));
        }
        let len_usize = usize::from(length);
        let end = match self.position.checked_add(len_usize) {
            Some(e) if e <= self.table_bytes.len() => e,
            _ => {
                self.finished = true;
                return Some(Err(AdapterError::InvalidAcpiIortNode { byte_offset: abs }));
            }
        };
        // Node start must be 4-byte aligned relative to table start.
        if abs % 4 != 0 {
            self.finished = true;
            return Some(Err(AdapterError::InvalidAcpiIortNode { byte_offset: abs }));
        }
        let bytes = &self.table_bytes[self.position..end];
        let revision = bytes[3];
        let identifier = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let node = AcpiIortNode {
            node_type,
            length,
            revision,
            identifier,
            byte_offset: abs,
            bytes,
        };
        self.position = end;
        match self.remaining_nodes.checked_sub(1) {
            Some(n) => self.remaining_nodes = n,
            None => {
                self.finished = true;
                return Some(Err(AdapterError::InvalidEncoding));
            }
        }
        Some(Ok(node))
    }
}

impl FusedIterator for AcpiIortNodeIter<'_> {}

/// One DMAR remapping structure.
#[derive(Clone, Copy, Debug)]
pub struct AcpiDmarStructure<'a> {
    structure_type: u16,
    length: u16,
    byte_offset: u32,
    bytes: &'a [u8],
}

impl<'a> AcpiDmarStructure<'a> {
    /// Structure type field.
    pub const fn structure_type(&self) -> u16 {
        self.structure_type
    }
    /// Declared length.
    pub const fn length(&self) -> u16 {
        self.length
    }
    /// Absolute byte offset within the table.
    pub const fn byte_offset(&self) -> u32 {
        self.byte_offset
    }
    /// Borrowed structure bytes.
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

/// Iterator over DMAR remapping structures.
#[derive(Clone, Debug)]
pub struct AcpiDmarStructureIter<'a> {
    body: &'a [u8],
    table_body_offset: u32,
    position: usize,
    finished: bool,
}

impl<'a> AcpiDmarStructureIter<'a> {
    /// Creates an iterator over remapping structures in the DMAR body after the
    /// host-address-width / flags / reserved header (16 bytes of body prefix).
    pub fn new(body_after_prefix: &'a [u8], table_body_offset: u32) -> Self {
        AcpiDmarStructureIter {
            body: body_after_prefix,
            table_body_offset,
            position: 0,
            finished: false,
        }
    }
}

impl<'a> Iterator for AcpiDmarStructureIter<'a> {
    type Item = Result<AcpiDmarStructure<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self.position >= self.body.len() {
            self.finished = true;
            return None;
        }
        let abs = match absolute_u32_offset(self.table_body_offset, self.position) {
            Ok(v) => v,
            Err(e) => {
                self.finished = true;
                return Some(Err(e));
            }
        };
        if self.position.checked_add(4).map(|e| e > self.body.len()) != Some(false) {
            self.finished = true;
            return Some(Err(AdapterError::InvalidAcpiDmarStructure {
                byte_offset: abs,
            }));
        }
        let structure_type =
            u16::from_le_bytes([self.body[self.position], self.body[self.position + 1]]);
        let length =
            u16::from_le_bytes([self.body[self.position + 2], self.body[self.position + 3]]);
        if length < 4 {
            self.finished = true;
            return Some(Err(AdapterError::InvalidAcpiDmarStructure {
                byte_offset: abs,
            }));
        }
        let len_usize = usize::from(length);
        let end = match self.position.checked_add(len_usize) {
            Some(e) if e <= self.body.len() => e,
            _ => {
                self.finished = true;
                return Some(Err(AdapterError::InvalidAcpiDmarStructure {
                    byte_offset: abs,
                }));
            }
        };
        let bytes = &self.body[self.position..end];
        self.position = end;
        Some(Ok(AcpiDmarStructure {
            structure_type,
            length,
            byte_offset: abs,
            bytes,
        }))
    }
}

impl FusedIterator for AcpiDmarStructureIter<'_> {}

/// One IVRS structure (IVHD/IVMD/unknown).
#[derive(Clone, Copy, Debug)]
pub struct AcpiIvrsStructure<'a> {
    structure_type: u8,
    length: u16,
    byte_offset: u32,
    bytes: &'a [u8],
}

impl<'a> AcpiIvrsStructure<'a> {
    /// Structure type byte.
    pub const fn structure_type(&self) -> u8 {
        self.structure_type
    }
    /// Declared length.
    pub const fn length(&self) -> u16 {
        self.length
    }
    /// Absolute byte offset within the table.
    pub const fn byte_offset(&self) -> u32 {
        self.byte_offset
    }
    /// Borrowed structure bytes.
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

/// Iterator over IVRS structures.
#[derive(Clone, Debug)]
pub struct AcpiIvrsStructureIter<'a> {
    body: &'a [u8],
    table_body_offset: u32,
    position: usize,
    finished: bool,
}

impl<'a> AcpiIvrsStructureIter<'a> {
    /// Creates an iterator over IVRS structures after the IVInfo/reserved prefix.
    pub fn new(body_after_prefix: &'a [u8], table_body_offset: u32) -> Self {
        AcpiIvrsStructureIter {
            body: body_after_prefix,
            table_body_offset,
            position: 0,
            finished: false,
        }
    }
}

impl<'a> Iterator for AcpiIvrsStructureIter<'a> {
    type Item = Result<AcpiIvrsStructure<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self.position >= self.body.len() {
            self.finished = true;
            return None;
        }
        // IVHD/IVMD common header: Type(1) Flags(1) Length(2) ...
        let abs = match absolute_u32_offset(self.table_body_offset, self.position) {
            Ok(v) => v,
            Err(e) => {
                self.finished = true;
                return Some(Err(e));
            }
        };
        if self.position.checked_add(4).map(|e| e > self.body.len()) != Some(false) {
            self.finished = true;
            return Some(Err(AdapterError::InvalidAcpiIvrsStructure {
                byte_offset: abs,
            }));
        }
        let structure_type = self.body[self.position];
        let length =
            u16::from_le_bytes([self.body[self.position + 2], self.body[self.position + 3]]);
        if length < 4 {
            self.finished = true;
            return Some(Err(AdapterError::InvalidAcpiIvrsStructure {
                byte_offset: abs,
            }));
        }
        let len_usize = usize::from(length);
        let end = match self.position.checked_add(len_usize) {
            Some(e) if e <= self.body.len() => e,
            _ => {
                self.finished = true;
                return Some(Err(AdapterError::InvalidAcpiIvrsStructure {
                    byte_offset: abs,
                }));
            }
        };
        let bytes = &self.body[self.position..end];
        self.position = end;
        Some(Ok(AcpiIvrsStructure {
            structure_type,
            length,
            byte_offset: abs,
            bytes,
        }))
    }
}

impl FusedIterator for AcpiIvrsStructureIter<'_> {}

// ---------------------------------------------------------------------------
// Candidates
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct PciHostCandidate {
    pub segment: u16,
    pub layout: PciConfigLayout,
    pub bus_start: u8,
    pub bus_end: u8,
    pub config_base: u64,
    pub config_size: u64,
    pub firmware_node: FragmentNodeId,
    pub source_object: SemanticSourceObjectId,
}

#[derive(Clone, Copy)]
pub(crate) struct EmittedPciHost {
    pub handle: FragmentNodeId,
    pub segment: u16,
    #[allow(dead_code)]
    pub layout: PciConfigLayout,
    pub bus_start: u8,
    pub bus_end: u8,
    #[allow(dead_code)]
    pub firmware_node: FragmentNodeId,
    #[allow(dead_code)]
    pub source_object: SemanticSourceObjectId,
}

#[derive(Clone, Copy)]
struct EmittedIommu {
    handle: FragmentNodeId,
    #[allow(dead_code)]
    unit_id: u32,
    locator: IommuPhysicalLocator,
    #[allow(dead_code)]
    firmware_node: FragmentNodeId,
}

// ---------------------------------------------------------------------------
// Report counters (subset mirrored into AcpiSemanticReport by caller)
// ---------------------------------------------------------------------------

/// Mutable PCI/DMA counters accumulated during ACPI R6 emission.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AcpiPciDmaCounters {
    pub pci_hosts_observed: u32,
    pub pci_hosts_emitted: u32,
    pub iommu_units_observed: u32,
    pub iommu_units_emitted: u32,
    pub dma_mappings_observed: u32,
    pub whole_host_dma_relations_emitted: u32,
    pub whole_host_dma_relations_deferred: u32,
    pub mcfg_allocations: u32,
    pub iort_nodes: u32,
    pub iort_id_mappings: u32,
    pub iort_mapping_chains_deferred: u32,
    pub dmar_structures: u32,
    pub dmar_drhd_units: u32,
    pub dmar_device_scopes_deferred: u32,
    pub ivrs_structures: u32,
    pub ivrs_ivhd_units: u32,
    pub ivrs_device_entries_deferred: u32,
}

// ---------------------------------------------------------------------------
// Table selection
// ---------------------------------------------------------------------------

fn select_unique_named<'a, 'm, const MAX_TABLES: usize>(
    catalogue: &'a AcpiTableCatalogue<'_, 'm, MAX_TABLES>,
    signature: AcpiSignature,
    duplicate: AdapterError,
) -> Result<Option<&'a AcpiTableEnvelope<'m>>> {
    let mut found: Option<&AcpiTableEnvelope<'m>> = None;
    for table in catalogue.tables_with_signature(signature) {
        if found.is_some() {
            return Err(duplicate);
        }
        found = Some(table);
    }
    Ok(found)
}

fn arch_mismatch(expected: ArchitectureClass, signature: AcpiSignature) -> AdapterError {
    AdapterError::AcpiIommuArchitectureMismatch {
        expected,
        signature: signature.bytes(),
    }
}

// ---------------------------------------------------------------------------
// MCFG
// ---------------------------------------------------------------------------

/// Fixed-capacity MCFG allocation staging tuple (segment, start, end, base,
/// size, ordinal) without heap allocation.
#[allow(clippy::type_complexity)] // staging tuples for MCFG sort without heap
type McfgCandidateStorage<const MAX_PCI_HOSTS: usize> =
    [Option<(u16, u8, u8, u64, u64, u32)>; MAX_PCI_HOSTS];

/// Collect MCFG allocations into fixed Option[] buffers; dual-index range
/// loops are intentional for no-heap topology staging.
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
fn process_mcfg<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_PCI_HOSTS: usize,
>(
    table: &AcpiTableEnvelope<'_>,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    adapter_report: &mut AdapterReport,
    counters: &mut AcpiPciDmaCounters,
    hosts: &mut [Option<PciHostCandidate>; MAX_PCI_HOSTS],
    host_count: &mut usize,
) -> Result<()> {
    let body = table.body();
    if body.len() < 8 {
        return Err(AdapterError::InvalidAcpiMcfgLength);
    }
    // reserved 8 bytes must be zero
    if body[..8].iter().any(|&b| b != 0) {
        return Err(AdapterError::InvalidAcpiMcfgReserved);
    }
    let allocs = &body[8..];
    if !allocs.len().is_multiple_of(16) {
        return Err(AdapterError::InvalidAcpiMcfgLength);
    }

    let (mcfg_fw, _) = emit_firmware_node(
        builder,
        objects,
        SemanticSourceObjectOrigin::AcpiTable(table.object_id()),
        ACPI_TAG_MCFG,
        adapter_report,
    )?;

    let alloc_count = allocs.len() / 16;
    // Collect then sort for semantic order: segment, start, end, base
    let mut staging: McfgCandidateStorage<MAX_PCI_HOSTS> = [None; MAX_PCI_HOSTS];
    let mut staging_count = 0usize;

    for ordinal in 0..alloc_count {
        let off = ordinal * 16;
        let base = read_u64_le(allocs, off)?;
        let segment = read_u16_le(allocs, off + 8)?;
        let bus_start = allocs[off + 10];
        let bus_end = allocs[off + 11];
        let reserved = read_u32_le(allocs, off + 12)?;
        let ordinal_u32 = usize_to_u32(ordinal)?;

        if reserved != 0 {
            return Err(AdapterError::InvalidAcpiMcfgAllocation {
                ordinal: ordinal_u32,
            });
        }
        if base == 0 {
            return Err(AdapterError::InvalidAcpiMcfgAllocation {
                ordinal: ordinal_u32,
            });
        }
        if base % 1_048_576 != 0 {
            return Err(AdapterError::InvalidAcpiMcfgAllocation {
                ordinal: ordinal_u32,
            });
        }
        if bus_start > bus_end {
            return Err(AdapterError::InvalidPciBusRange {
                segment,
                start: bus_start,
                end: bus_end,
            });
        }
        let size = ecam_size(bus_start, bus_end)?;
        let end_addr = base
            .checked_add(size)
            .ok_or(AdapterError::PciConfigRangeOverflow)?;
        let _ = end_addr;

        // Check capacity before staging
        if staging_count >= MAX_PCI_HOSTS {
            return Err(AdapterError::PciHostCandidateCapacityExceeded);
        }
        staging[staging_count] = Some((segment, bus_start, bus_end, base, size, ordinal_u32));
        staging_count += 1;
        checked_inc(&mut counters.mcfg_allocations)?;
        checked_inc(&mut counters.pci_hosts_observed)?;
    }

    // Overlap checks
    for i in 0..staging_count {
        let (seg_i, s_i, e_i, base_i, size_i, _) =
            staging[i].ok_or(AdapterError::InvalidEncoding)?;
        for j in (i + 1)..staging_count {
            let (seg_j, s_j, e_j, base_j, size_j, _) =
                staging[j].ok_or(AdapterError::InvalidEncoding)?;
            if seg_i == seg_j && bus_ranges_overlap(s_i, e_i, s_j, e_j) {
                return Err(AdapterError::OverlappingPciBusRanges { segment: seg_i });
            }
            let a0 = base_i;
            let a1 = base_i
                .checked_add(size_i)
                .ok_or(AdapterError::PciConfigRangeOverflow)?;
            let b0 = base_j;
            let b1 = base_j
                .checked_add(size_j)
                .ok_or(AdapterError::PciConfigRangeOverflow)?;
            if ranges_overlap(a0, a1, b0, b1) {
                return Err(AdapterError::OverlappingPciConfigWindows);
            }
        }
    }

    // Sort by (segment, start, end, base) — insertion sort, no heap
    for i in 1..staging_count {
        let mut j = i;
        while j > 0 {
            let a = staging[j - 1].ok_or(AdapterError::InvalidEncoding)?;
            let b = staging[j].ok_or(AdapterError::InvalidEncoding)?;
            let less = (b.0, b.1, b.2, b.3) < (a.0, a.1, a.2, a.3);
            if !less {
                break;
            }
            staging.swap(j - 1, j);
            j -= 1;
        }
    }

    for i in 0..staging_count {
        let (segment, bus_start, bus_end, base, size, ordinal) =
            staging[i].ok_or(AdapterError::InvalidEncoding)?;
        let alloc_rel = ordinal
            .checked_mul(16)
            .ok_or(AdapterError::OffsetOverflow)?;
        let alloc_table_offset = ACPI_DESCRIPTION_HEADER_LENGTH
            .checked_add(8)
            .and_then(|o| o.checked_add(alloc_rel))
            .ok_or(AdapterError::OffsetOverflow)?;

        // Duplicate semantic identity with different aperture → conflict
        let bus_id = pci_host_bus_id(PciConfigLayout::Ecam, bus_start, bus_end)?;
        for h in 0..*host_count {
            if let Some(existing) = hosts[h]
                && existing.segment == segment
            {
                let existing_id =
                    pci_host_bus_id(existing.layout, existing.bus_start, existing.bus_end)?;
                if existing_id == bus_id {
                    if existing.config_base == base && existing.config_size == size {
                        // byte-for-byte reuse: still emit allocation firmware under same host
                        // but do not create a second host candidate
                        let (alloc_fw, _) = emit_firmware_node(
                            builder,
                            objects,
                            SemanticSourceObjectOrigin::AcpiSubtable {
                                table: table.object_id(),
                                byte_offset: alloc_table_offset,
                                structure_type: ACPI_STRUCTURE_MCFG_ALLOCATION,
                            },
                            ACPI_TAG_SUBTABLE_LIKE | u32::from(ACPI_STRUCTURE_MCFG_ALLOCATION),
                            adapter_report,
                        )?;
                        emit_firmware_parent(builder, alloc_fw, mcfg_fw, adapter_report)?;
                        continue;
                    }
                    return Err(AdapterError::ConflictingPciHostConfiguration {
                        segment,
                        bus_start,
                        bus_end,
                    });
                }
            }
        }

        let (alloc_fw, alloc_obj) = emit_firmware_node(
            builder,
            objects,
            SemanticSourceObjectOrigin::AcpiSubtable {
                table: table.object_id(),
                byte_offset: alloc_table_offset,
                structure_type: ACPI_STRUCTURE_MCFG_ALLOCATION,
            },
            ACPI_TAG_SUBTABLE_LIKE | u32::from(ACPI_STRUCTURE_MCFG_ALLOCATION),
            adapter_report,
        )?;
        emit_firmware_parent(builder, alloc_fw, mcfg_fw, adapter_report)?;

        if *host_count >= MAX_PCI_HOSTS {
            return Err(AdapterError::PciHostCandidateCapacityExceeded);
        }
        hosts[*host_count] = Some(PciHostCandidate {
            segment,
            layout: PciConfigLayout::Ecam,
            bus_start,
            bus_end,
            config_base: base,
            config_size: size,
            firmware_node: alloc_fw,
            source_object: alloc_obj,
        });
        *host_count += 1;
    }

    Ok(())
}

/// Classification tag for ACPI subtable-like evidence (aligned with SUBTABLE_BASE idea).
const ACPI_TAG_SUBTABLE_LIKE: u32 = 0xA100_0000;

// ---------------------------------------------------------------------------
// Emit hosts
// ---------------------------------------------------------------------------

/// Multi-buffer host emission over fixed Option[] candidate slots.
#[allow(clippy::too_many_arguments)] // coordinated multi-buffer emission path
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
fn emit_hosts<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_PCI_HOSTS: usize,
>(
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    adapter_report: &mut AdapterReport,
    counters: &mut AcpiPciDmaCounters,
    hosts: &[Option<PciHostCandidate>; MAX_PCI_HOSTS],
    host_count: usize,
    emitted: &mut [Option<EmittedPciHost>; MAX_PCI_HOSTS],
    emitted_count: &mut usize,
) -> Result<()> {
    for i in 0..host_count {
        let c = hosts[i].ok_or(AdapterError::InvalidEncoding)?;
        let handle = emit_pci_host_bus(
            builder,
            objects,
            c.segment,
            c.layout,
            c.bus_start,
            c.bus_end,
            c.firmware_node,
            c.source_object,
            adapter_report,
        )?;
        checked_inc(&mut counters.pci_hosts_emitted)?;
        if *emitted_count >= MAX_PCI_HOSTS {
            return Err(AdapterError::PciHostCandidateCapacityExceeded);
        }
        emitted[*emitted_count] = Some(EmittedPciHost {
            handle,
            segment: c.segment,
            layout: c.layout,
            bus_start: c.bus_start,
            bus_end: c.bus_end,
            firmware_node: c.firmware_node,
            source_object: c.source_object,
        });
        *emitted_count += 1;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// IORT
// ---------------------------------------------------------------------------

/// Multi-buffer IORT emission over fixed Option[] host/IOMMU slots.
#[allow(clippy::too_many_arguments)] // coordinated multi-buffer emission path
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
fn process_iort<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_PCI_HOSTS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    table: &AcpiTableEnvelope<'_>,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    adapter_report: &mut AdapterReport,
    counters: &mut AcpiPciDmaCounters,
    emitted_hosts: &[Option<EmittedPciHost>; MAX_PCI_HOSTS],
    host_count: usize,
    emitted_iommus: &mut [Option<EmittedIommu>; MAX_IOMMUS],
    iommu_count: &mut usize,
) -> Result<()> {
    let body = table.body();
    // IORT body: Node Count (u32), Node Offset (u32), Reserved (u32)
    if body.len() < 12 {
        return Err(AdapterError::InvalidAcpiIortEnvelope);
    }
    let node_count = read_u32_le(body, 0)?;
    let node_offset = read_u32_le(body, 4)?;
    let reserved = read_u32_le(body, 8)?;
    if reserved != 0 {
        return Err(AdapterError::InvalidAcpiIortEnvelope);
    }

    let (iort_fw, _) = emit_firmware_node(
        builder,
        objects,
        SemanticSourceObjectOrigin::AcpiTable(table.object_id()),
        ACPI_TAG_IORT,
        adapter_report,
    )?;

    let table_body_offset = ACPI_DESCRIPTION_HEADER_LENGTH;
    let iter = AcpiIortNodeIter::try_new(
        table.bytes(),
        body,
        table_body_offset,
        node_count,
        node_offset,
    )?;

    // Topology node index bounded by MAX_DMA_MAPPINGS (maximum topology records
    // decoded in R6). No hidden module-local capacity.
    let mut collected: [Option<AcpiIortNode<'_>>; MAX_DMA_MAPPINGS] = [None; MAX_DMA_MAPPINGS];
    let mut collected_count = 0usize;

    for entry in iter {
        let node = entry?;
        checked_inc(&mut counters.iort_nodes)?;
        if collected_count >= MAX_DMA_MAPPINGS {
            return Err(AdapterError::IortNodeCapacityExceeded);
        }
        collected[collected_count] = Some(node);
        collected_count += 1;

        let (node_fw, _) = emit_firmware_node(
            builder,
            objects,
            SemanticSourceObjectOrigin::AcpiSubtable {
                table: table.object_id(),
                byte_offset: node.byte_offset(),
                structure_type: ACPI_STRUCTURE_IORT_NODE,
            },
            ACPI_TAG_SUBTABLE_LIKE | u32::from(ACPI_STRUCTURE_IORT_NODE),
            adapter_report,
        )?;
        emit_firmware_parent(builder, node_fw, iort_fw, adapter_report)?;

        // Mapping Count @8, Mapping Offset @12 (generic 16-byte header).
        let mapping_count = read_u32_le(node.bytes(), 8)?;
        let mapping_offset = read_u32_le(node.bytes(), 12)?;
        if mapping_count > 0 {
            if mapping_count as usize > MAX_DMA_MAPPINGS {
                return Err(AdapterError::DmaMappingCandidateCapacityExceeded);
            }
            let map_start =
                usize::try_from(mapping_offset).map_err(|_| AdapterError::OffsetOverflow)?;
            let map_bytes_len =
                mapping_count
                    .checked_mul(20)
                    .ok_or(AdapterError::InvalidAcpiIortIdMapping {
                        byte_offset: node.byte_offset(),
                    })?;
            let map_end = map_start
                .checked_add(
                    usize::try_from(map_bytes_len).map_err(|_| AdapterError::OffsetOverflow)?,
                )
                .ok_or(AdapterError::OffsetOverflow)?;
            if map_end > node.bytes().len() {
                return Err(AdapterError::InvalidAcpiIortIdMapping {
                    byte_offset: node.byte_offset(),
                });
            }
            for m in 0..mapping_count {
                let m_off = map_start
                    + usize::try_from(m.checked_mul(20).ok_or(AdapterError::OffsetOverflow)?)
                        .map_err(|_| AdapterError::OffsetOverflow)?;
                let abs = absolute_u32_offset(node.byte_offset(), m_off)?;
                checked_inc(&mut counters.iort_id_mappings)?;
                let (map_fw, _) = emit_firmware_node(
                    builder,
                    objects,
                    SemanticSourceObjectOrigin::AcpiSubtable {
                        table: table.object_id(),
                        byte_offset: abs,
                        structure_type: ACPI_STRUCTURE_IORT_ID_MAPPING,
                    },
                    ACPI_TAG_SUBTABLE_LIKE | u32::from(ACPI_STRUCTURE_IORT_ID_MAPPING),
                    adapter_report,
                )?;
                emit_firmware_parent(builder, map_fw, node_fw, adapter_report)?;
            }
        }

        match node.node_type() {
            IORT_TYPE_SMMUV3 => {
                emit_iort_smmuv3(
                    &node,
                    node_fw,
                    table.object_id(),
                    authority,
                    builder,
                    objects,
                    adapter_report,
                    counters,
                    emitted_iommus,
                    iommu_count,
                )?;
            }
            IORT_TYPE_PCI_ROOT_COMPLEX
            | IORT_TYPE_ITS_GROUP
            | IORT_TYPE_NAMED_COMPONENT
            | IORT_TYPE_SMMUV1V2
            | IORT_TYPE_PMCG
            | IORT_TYPE_RMR => {
                // preserved as firmware; topology deferred when used as targets
            }
            _ => {
                // unknown — preserved
            }
        }
    }

    // Whole-host proof for each emitted PCI host matching RC segment
    for hi in 0..host_count {
        let host = emitted_hosts[hi].ok_or(AdapterError::InvalidEncoding)?;
        let mut matched_relation = false;
        let mut deferred = false;
        for ni in 0..collected_count {
            let node = collected[ni].ok_or(AdapterError::InvalidEncoding)?;
            if node.node_type() != IORT_TYPE_PCI_ROOT_COMPLEX {
                continue;
            }
            // PCI Root Complex node-specific (after 16-byte generic header):
            // Memory Access Properties @16 (8 bytes), ATS Attribute @24 (4),
            // PCI Segment Number @28 (4).
            if node.bytes().len() < 32 {
                return Err(AdapterError::InvalidAcpiIortNode {
                    byte_offset: node.byte_offset(),
                });
            }
            // The segment dword is validated, never truncated — the same
            // `try_from` gate the MSI twin applies to the identical field:
            // a wrapped `0x0001_xxxx` value is malformed, not segment `xxxx`.
            let raw_segment = read_u32_le(node.bytes(), 28)?;
            let rc_segment = u16::try_from(raw_segment)
                .map_err(|_| AdapterError::InvalidIortPciSegment { value: raw_segment })?;
            if rc_segment != host.segment {
                continue;
            }
            match prove_iort_whole_host::<MAX_IOMMUS, MAX_DMA_MAPPINGS>(
                &node,
                &host,
                &collected,
                collected_count,
                emitted_iommus,
                *iommu_count,
                counters,
            )? {
                WholeHostProof::SameIommu(unit_handle) => {
                    emit_managed_by_iommu(builder, host.handle, unit_handle, adapter_report)?;
                    checked_inc(&mut counters.whole_host_dma_relations_emitted)?;
                    matched_relation = true;
                }
                WholeHostProof::Deferred => {
                    deferred = true;
                }
                WholeHostProof::Absent => {}
            }
        }
        if !matched_relation && deferred {
            checked_inc(&mut counters.whole_host_dma_relations_deferred)?;
        }
    }

    let _ = FirmwareSource::Acpi;
    Ok(())
}

enum WholeHostProof {
    SameIommu(FragmentNodeId),
    Deferred,
    Absent,
}

/// Multi-buffer SMMUv3 emission with authority map and fixed Option[] slots.
#[allow(clippy::too_many_arguments)] // multi-buffer emission with authority map
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
fn emit_iort_smmuv3<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_IOMMUS: usize,
>(
    node: &AcpiIortNode<'_>,
    node_fw: FragmentNodeId,
    table_id: AcpiObjectId,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    adapter_report: &mut AdapterReport,
    counters: &mut AcpiPciDmaCounters,
    emitted_iommus: &mut [Option<EmittedIommu>; MAX_IOMMUS],
    iommu_count: &mut usize,
) -> Result<()> {
    // SMMUv3 node-specific (after 16-byte generic header):
    // Base Address @16 u64, Flags @24 u32, Reserved @28 u32, VATOS @32 u64, Model @40 u32, ...
    if node.bytes().len() < 24 {
        return Err(AdapterError::InvalidAcpiIortNode {
            byte_offset: node.byte_offset(),
        });
    }
    let base = read_u64_le(node.bytes(), 16)?;
    if base == 0 {
        return Err(AdapterError::InvalidAcpiIortNode {
            byte_offset: node.byte_offset(),
        });
    }
    let locator = IommuPhysicalLocator::ArmSmmuV3 {
        register_base: base,
    };
    checked_inc(&mut counters.iommu_units_observed)?;
    let desc = authority
        .find_by_locator(locator)
        .ok_or(AdapterError::MissingIommuSemanticAuthority { locator })?;

    // Reuse if already emitted
    for i in 0..*iommu_count {
        if let Some(existing) = emitted_iommus[i]
            && existing.locator == locator
        {
            return Ok(());
        }
    }

    // Firmware evidence already emitted for this IORT node (`node_fw`).
    let provenance = provenance_for(
        objects.source(),
        objects.source_instance(),
        // Re-intern the same origin to obtain the dense source-object id.
        {
            let _ = table_id;
            objects.intern(SemanticSourceObjectOrigin::AcpiSubtable {
                table: table_id,
                byte_offset: node.byte_offset(),
                structure_type: ACPI_STRUCTURE_IORT_NODE,
            })?
        },
    );
    let platform = PlatformNode::Iommu(iommu_node_from_authority(desc, provenance));
    let before = builder.node_count();
    let handle = builder.add_node(platform)?;
    let after = builder.node_count();
    record_node_delta(before, after, adapter_report)?;
    emit_described_by_firmware(builder, handle, node_fw, adapter_report)?;
    checked_inc(&mut counters.iommu_units_emitted)?;
    if *iommu_count >= MAX_IOMMUS {
        return Err(AdapterError::IommuCandidateCapacityExceeded);
    }
    emitted_iommus[*iommu_count] = Some(EmittedIommu {
        handle,
        unit_id: desc.unit_id(),
        locator,
        firmware_node: node_fw,
    });
    *iommu_count += 1;
    Ok(())
}

/// Dense prefix walk over fixed Option[] IORT node staging.
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
/// Returns true when `mapping` references an SMMUv3 node (DMA-purpose target).
///
/// Self-references and unresolved offsets return errors so callers can surface
/// the same envelope failures as the RID walk. Non-SMMU targets (ITS Group,
/// Named Component, …) return `Ok(false)` and are ignored for DMA whole-host
/// proof / overlap checks.
fn iort_mapping_targets_smmuv3(
    mapping: AcpiIortIdMapping,
    nodes: &[Option<AcpiIortNode<'_>>],
    node_count: usize,
    rc_byte_offset: u32,
) -> Result<bool> {
    if mapping.output_reference == rc_byte_offset {
        return Err(AdapterError::InvalidAcpiIortOutputReference {
            byte_offset: mapping.byte_offset,
            output_reference: mapping.output_reference,
        });
    }
    let target = find_node_by_offset(nodes, node_count, mapping.output_reference).ok_or(
        AdapterError::InvalidAcpiIortOutputReference {
            byte_offset: mapping.byte_offset,
            output_reference: mapping.output_reference,
        },
    )?;
    Ok(target.node_type() == IORT_TYPE_SMMUV3)
}

fn find_node_by_offset<'a>(
    nodes: &[Option<AcpiIortNode<'a>>],
    count: usize,
    offset: u32,
) -> Option<AcpiIortNode<'a>> {
    nodes
        .iter()
        .take(count)
        .flatten()
        .find(|n| n.byte_offset() == offset)
        .copied()
}

/// Parse IORT ID mappings from a node.
///
/// Mapping Count @8, Mapping Offset @12. Capacity is the caller-configured
/// `MAX_DMA_MAPPINGS` (maximum topology records/mappings decoded in R6).
/// Returns `(slots, count)` with trailing slots `None`.
/// Fill fixed Option[] mapping slots by absolute index (capacity-bounded).
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
pub(crate) fn parse_iort_mappings<const MAX_DMA_MAPPINGS: usize>(
    node: &AcpiIortNode<'_>,
) -> Result<([Option<AcpiIortIdMapping>; MAX_DMA_MAPPINGS], usize)> {
    let mut out: [Option<AcpiIortIdMapping>; MAX_DMA_MAPPINGS] = [None; MAX_DMA_MAPPINGS];
    let mapping_count = read_u32_le(node.bytes(), 8)?;
    let mapping_offset = read_u32_le(node.bytes(), 12)?;
    if mapping_count == 0 {
        return Ok((out, 0));
    }
    let count_usize = usize::try_from(mapping_count).map_err(|_| AdapterError::OffsetOverflow)?;
    if count_usize > MAX_DMA_MAPPINGS {
        return Err(AdapterError::DmaMappingCandidateCapacityExceeded);
    }
    let map_start = usize::try_from(mapping_offset).map_err(|_| AdapterError::OffsetOverflow)?;
    for m in 0..count_usize {
        let m_off = map_start
            .checked_add(m.checked_mul(20).ok_or(AdapterError::OffsetOverflow)?)
            .ok_or(AdapterError::OffsetOverflow)?;
        let end = m_off.checked_add(20).ok_or(AdapterError::OffsetOverflow)?;
        if end > node.bytes().len() {
            return Err(AdapterError::InvalidAcpiIortIdMapping {
                byte_offset: node.byte_offset(),
            });
        }
        let input_base = read_u32_le(node.bytes(), m_off)?;
        let id_count = read_u32_le(node.bytes(), m_off + 4)?;
        let output_base = read_u32_le(node.bytes(), m_off + 8)?;
        let output_reference = read_u32_le(node.bytes(), m_off + 12)?;
        let flags = read_u32_le(node.bytes(), m_off + 16)?;
        let abs = absolute_u32_offset(node.byte_offset(), m_off)?;
        // Single mapping flag is bit 0; other bits reserved → reject non-zero reserved
        if flags & !1 != 0 {
            return Err(AdapterError::InvalidAcpiIortIdMapping { byte_offset: abs });
        }
        // id_count == 0 is valid (exactly one ID). Validate range arithmetic only.
        let _ = iort_input_range(AcpiIortIdMapping {
            input_base,
            id_count,
            output_base,
            output_reference,
            flags,
            byte_offset: abs,
        })?;
        out[m] = Some(AcpiIortIdMapping {
            input_base,
            id_count,
            output_base,
            output_reference,
            flags,
            byte_offset: abs,
        });
    }
    Ok((out, count_usize))
}

/// Whole-host IORT proof over dual-index fixed Option[] mapping/IOMMU buffers.
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
fn prove_iort_whole_host<const MAX_IOMMUS: usize, const MAX_DMA_MAPPINGS: usize>(
    rc: &AcpiIortNode<'_>,
    host: &EmittedPciHost,
    nodes: &[Option<AcpiIortNode<'_>>; MAX_DMA_MAPPINGS],
    node_count: usize,
    emitted_iommus: &[Option<EmittedIommu>; MAX_IOMMUS],
    iommu_count: usize,
    counters: &mut AcpiPciDmaCounters,
) -> Result<WholeHostProof> {
    let (mappings, mapping_count) = parse_iort_mappings::<MAX_DMA_MAPPINGS>(rc)?;
    // Reject overlapping *DMA* input ranges before the RID walk. IORT routinely
    // overlays MSI (ITS Group) mappings on the same RID space as SMMUv3; those
    // co-located non-SMMU mappings are MSI-purpose and must not trigger DMA
    // ambiguity (DEN0049 dual-purpose RC mappings).
    for i in 0..mapping_count {
        let a = mappings[i].ok_or(AdapterError::InvalidEncoding)?;
        if !iort_mapping_targets_smmuv3(a, nodes, node_count, rc.byte_offset())? {
            continue;
        }
        let (a0, a1) = iort_input_range(a)?;
        for j in (i + 1)..mapping_count {
            let b = mappings[j].ok_or(AdapterError::InvalidEncoding)?;
            if !iort_mapping_targets_smmuv3(b, nodes, node_count, rc.byte_offset())? {
                continue;
            }
            let (b0, b1) = iort_input_range(b)?;
            if a0 < b1 && b0 < a1 {
                // First RID in the overlap is max(start_a, start_b); never
                // fabricate rid=0 when the domain does not fit in u16.
                let first_overlap =
                    u16::try_from(a0.max(b0)).map_err(|_| AdapterError::OffsetOverflow)?;
                return Err(AdapterError::AmbiguousAcpiIortRidMapping { rid: first_overlap });
            }
        }
    }

    let first = pci_host_first_rid(host.bus_start);
    let end = pci_host_end_rid_exclusive(host.bus_end)?;

    let mut common_iommu: Option<FragmentNodeId> = None;
    let mut any_mapped = false;
    let mut any_gap = false;
    let mut any_unsupported = false;

    // RID space is at most 65536; iterate deterministically
    let mut rid = first;
    while rid < end {
        let rid_u16 = u16::try_from(rid).map_err(|_| AdapterError::OffsetOverflow)?;
        checked_inc(&mut counters.dma_mappings_observed)?;

        // Count only SMMUv3-targeted mappings for DMA whole-host proof. MSI/ITS
        // co-mappings covering the same RID are ignored here (handled by R9).
        let mut hits = 0u32;
        let mut hit_mapping: Option<AcpiIortIdMapping> = None;
        let mut non_smmu_cover = false;
        for m in mappings.iter().take(mapping_count).flatten() {
            let (start, end_excl) = iort_input_range(*m)?;
            if rid < start || rid >= end_excl {
                continue;
            }
            if iort_mapping_targets_smmuv3(*m, nodes, node_count, rc.byte_offset())? {
                hits = hits.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
                hit_mapping = Some(*m);
            } else {
                non_smmu_cover = true;
            }
        }
        if hits > 1 {
            return Err(AdapterError::AmbiguousAcpiIortRidMapping { rid: rid_u16 });
        }
        if hits == 0 {
            if non_smmu_cover {
                // MSI-only cover still leaves a DMA gap for whole-host proof.
                checked_inc(&mut counters.iort_mapping_chains_deferred)?;
            }
            any_gap = true;
            rid = rid.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
            continue;
        }
        any_mapped = true;
        let m = hit_mapping.ok_or(AdapterError::InvalidEncoding)?;

        // Output reference must point to a node start, not self
        if m.output_reference == rc.byte_offset() {
            return Err(AdapterError::InvalidAcpiIortOutputReference {
                byte_offset: m.byte_offset,
                output_reference: m.output_reference,
            });
        }
        let target = find_node_by_offset(nodes, node_count, m.output_reference).ok_or(
            AdapterError::InvalidAcpiIortOutputReference {
                byte_offset: m.byte_offset,
                output_reference: m.output_reference,
            },
        )?;

        // hit_mapping is SMMUv3-targeted by construction above.
        if target.node_type() != IORT_TYPE_SMMUV3 {
            checked_inc(&mut counters.iort_mapping_chains_deferred)?;
            any_unsupported = true;
            rid = rid.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
            continue;
        }
        if target.bytes().len() < 24 {
            return Err(AdapterError::InvalidAcpiIortNode {
                byte_offset: target.byte_offset(),
            });
        }
        let base = read_u64_le(target.bytes(), 16)?;
        let locator = IommuPhysicalLocator::ArmSmmuV3 {
            register_base: base,
        };
        let mut handle: Option<FragmentNodeId> = None;
        for i in 0..iommu_count {
            if let Some(em) = emitted_iommus[i]
                && em.locator == locator
            {
                handle = Some(em.handle);
                break;
            }
        }
        let handle = match handle {
            Some(h) => h,
            None => {
                any_unsupported = true;
                rid = rid.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
                continue;
            }
        };
        match common_iommu {
            None => common_iommu = Some(handle),
            Some(existing) if existing == handle => {}
            Some(_) => {
                // multiple IOMMUs
                any_unsupported = true;
            }
        }

        rid = rid.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
    }

    if any_unsupported || any_gap {
        if any_mapped || any_gap || any_unsupported {
            return Ok(WholeHostProof::Deferred);
        }
        return Ok(WholeHostProof::Absent);
    }
    if let Some(h) = common_iommu
        && any_mapped
        && !any_gap
    {
        return Ok(WholeHostProof::SameIommu(h));
    }
    if !any_mapped {
        return Ok(WholeHostProof::Absent);
    }
    Ok(WholeHostProof::Deferred)
}

// ---------------------------------------------------------------------------
// DMAR
// ---------------------------------------------------------------------------

/// Multi-buffer DMAR emission over fixed Option[] host/DRHD slots.
#[allow(clippy::too_many_arguments)] // multi-buffer DMAR emission path
#[allow(clippy::needless_range_loop)] // dual-index fixed Option[] topology buffers
fn process_dmar<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_PCI_HOSTS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    table: &AcpiTableEnvelope<'_>,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    adapter_report: &mut AdapterReport,
    counters: &mut AcpiPciDmaCounters,
    emitted_hosts: &[Option<EmittedPciHost>; MAX_PCI_HOSTS],
    host_count: usize,
    emitted_iommus: &mut [Option<EmittedIommu>; MAX_IOMMUS],
    iommu_count: &mut usize,
) -> Result<()> {
    let body = table.body();
    // Host Address Width u8, Flags u8, Reserved u8[10]
    if body.len() < 12 {
        return Err(AdapterError::InvalidAcpiDmarEnvelope);
    }
    let _haw = body[0];
    let flags = body[1];
    if body[2..12].iter().any(|&b| b != 0) {
        return Err(AdapterError::InvalidAcpiDmarEnvelope);
    }
    // Table flags: bits beyond known IR/X2APIC may be present; do not invent behaviour.
    let _ = flags;

    let (dmar_fw, _) = emit_firmware_node(
        builder,
        objects,
        SemanticSourceObjectOrigin::AcpiTable(table.object_id()),
        ACPI_TAG_DMAR,
        adapter_report,
    )?;

    let struct_body = &body[12..];
    let struct_abs = ACPI_DESCRIPTION_HEADER_LENGTH
        .checked_add(12)
        .ok_or(AdapterError::OffsetOverflow)?;

    // DRHD staging bounded by MAX_DMA_MAPPINGS (maximum topology records in R6).
    let mut drhds: [Option<(u16, bool, IommuPhysicalLocator, FragmentNodeId)>; MAX_DMA_MAPPINGS] =
        [None; MAX_DMA_MAPPINGS];
    let mut drhd_count = 0usize;

    let iter = AcpiDmarStructureIter::new(struct_body, struct_abs);
    for entry in iter {
        let st = entry?;
        checked_inc(&mut counters.dmar_structures)?;
        let (st_fw, _) = emit_firmware_node(
            builder,
            objects,
            SemanticSourceObjectOrigin::AcpiSubtable {
                table: table.object_id(),
                byte_offset: st.byte_offset(),
                structure_type: ACPI_STRUCTURE_DMAR_STRUCTURE,
            },
            ACPI_TAG_SUBTABLE_LIKE | u32::from(ACPI_STRUCTURE_DMAR_STRUCTURE),
            adapter_report,
        )?;
        emit_firmware_parent(builder, st_fw, dmar_fw, adapter_report)?;

        if st.structure_type() == DMAR_TYPE_DRHD {
            if st.bytes().len() < 16 {
                return Err(AdapterError::InvalidAcpiDmarStructure {
                    byte_offset: st.byte_offset(),
                });
            }
            let drhd_flags = st.bytes()[4];
            // Reserved byte at offset 5 must be zero.
            if st.bytes()[5] != 0 {
                return Err(AdapterError::InvalidAcpiDmarStructure {
                    byte_offset: st.byte_offset(),
                });
            }
            // Only INCLUDE_PCI_ALL (bit 0) is defined for DRHD flags.
            if drhd_flags & !DMAR_DRHD_INCLUDE_PCI_ALL != 0 {
                return Err(AdapterError::InvalidAcpiDmarStructure {
                    byte_offset: st.byte_offset(),
                });
            }
            let segment = u16::from_le_bytes([st.bytes()[6], st.bytes()[7]]);
            let base = read_u64_le(st.bytes(), 8)?;
            if base == 0 {
                return Err(AdapterError::InvalidAcpiDmarStructure {
                    byte_offset: st.byte_offset(),
                });
            }
            let include_all = (drhd_flags & DMAR_DRHD_INCLUDE_PCI_ALL) != 0;
            let locator = IommuPhysicalLocator::IntelVtd {
                segment,
                register_base: base,
            };
            checked_inc(&mut counters.iommu_units_observed)?;
            checked_inc(&mut counters.dmar_drhd_units)?;

            let desc = authority
                .find_by_locator(locator)
                .ok_or(AdapterError::MissingIommuSemanticAuthority { locator })?;

            // Reuse the DRHD firmware node already emitted (`st_fw`); do not
            // double-emit the same origin via `emit_iommu_unit`.
            let provenance = provenance_for(
                objects.source(),
                objects.source_instance(),
                objects.intern(SemanticSourceObjectOrigin::AcpiSubtable {
                    table: table.object_id(),
                    byte_offset: st.byte_offset(),
                    structure_type: ACPI_STRUCTURE_DMAR_STRUCTURE,
                })?,
            );
            let platform = PlatformNode::Iommu(iommu_node_from_authority(desc, provenance));
            let before = builder.node_count();
            let handle = builder.add_node(platform)?;
            let after = builder.node_count();
            record_node_delta(before, after, adapter_report)?;
            emit_described_by_firmware(builder, handle, st_fw, adapter_report)?;
            checked_inc(&mut counters.iommu_units_emitted)?;
            if *iommu_count >= MAX_IOMMUS {
                return Err(AdapterError::IommuCandidateCapacityExceeded);
            }
            emitted_iommus[*iommu_count] = Some(EmittedIommu {
                handle,
                unit_id: desc.unit_id(),
                locator,
                firmware_node: st_fw,
            });
            *iommu_count += 1;

            // Walk device scopes — exact end of DRHD body.
            let mut pos = 16usize;
            while pos < st.bytes().len() {
                let abs = absolute_u32_offset(st.byte_offset(), pos)?;
                if pos.checked_add(6).map(|e| e > st.bytes().len()) != Some(false) {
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
                let path_len = sl.checked_sub(6).ok_or(AdapterError::OffsetOverflow)?;
                if path_len % 2 != 0 {
                    return Err(AdapterError::InvalidAcpiDmarDeviceScope { byte_offset: abs });
                }
                // PCI endpoint / bridge scopes require a non-empty PCI path.
                if matches!(
                    scope_type,
                    DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE
                ) {
                    if path_len == 0 {
                        return Err(AdapterError::InvalidAcpiDmarDeviceScope { byte_offset: abs });
                    }
                    let path = &st.bytes()[pos + 6..send];
                    let mut p = 0usize;
                    while p < path.len() {
                        let dev = path[p];
                        let func = path[p + 1];
                        if dev > 31 || func > 7 {
                            return Err(AdapterError::InvalidAcpiDmarDeviceScope {
                                byte_offset: abs,
                            });
                        }
                        p = p.checked_add(2).ok_or(AdapterError::OffsetOverflow)?;
                    }
                }
                // Unknown scope types: preserve as firmware, defer; do not interpret path.
                let (scope_fw, _) = emit_firmware_node(
                    builder,
                    objects,
                    SemanticSourceObjectOrigin::AcpiSubtable {
                        table: table.object_id(),
                        byte_offset: abs,
                        structure_type: ACPI_STRUCTURE_DMAR_DEVICE_SCOPE,
                    },
                    ACPI_TAG_SUBTABLE_LIKE | u32::from(ACPI_STRUCTURE_DMAR_DEVICE_SCOPE),
                    adapter_report,
                )?;
                emit_firmware_parent(builder, scope_fw, st_fw, adapter_report)?;
                checked_inc(&mut counters.dmar_device_scopes_deferred)?;
                pos = send;
            }
            // Exact end: pos must equal structure length.
            if pos != st.bytes().len() {
                return Err(AdapterError::InvalidAcpiDmarStructure {
                    byte_offset: st.byte_offset(),
                });
            }

            if drhd_count >= MAX_DMA_MAPPINGS {
                return Err(AdapterError::DmarStructureCapacityExceeded);
            }
            drhds[drhd_count] = Some((segment, include_all, locator, handle));
            drhd_count += 1;
            let _ = st_fw;
        } else {
            // RMRR, ATSR, RHSA, ANDD, SATC, unknown — preserve only
        }
    }

    // INCLUDE_PCI_ALL whole-host proof: exactly one DRHD per segment with flag, no other DRHD
    for hi in 0..host_count {
        let host = emitted_hosts[hi].ok_or(AdapterError::InvalidEncoding)?;
        let mut match_count = 0u32;
        let mut include_handle: Option<FragmentNodeId> = None;
        let mut other_on_segment = false;
        for d in 0..drhd_count {
            let (seg, include_all, _loc, handle) = drhds[d].ok_or(AdapterError::InvalidEncoding)?;
            if seg != host.segment {
                continue;
            }
            if include_all {
                match_count = match_count
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
                include_handle = Some(handle);
            } else {
                other_on_segment = true;
            }
        }
        // Also count total DRHDs on segment
        let mut total_on_seg = 0u32;
        for d in 0..drhd_count {
            let (seg, _, _, _) = drhds[d].ok_or(AdapterError::InvalidEncoding)?;
            if seg == host.segment {
                total_on_seg = total_on_seg
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
        }
        if match_count == 1 && total_on_seg == 1 {
            if let Some(h) = include_handle {
                emit_managed_by_iommu(builder, host.handle, h, adapter_report)?;
                checked_inc(&mut counters.whole_host_dma_relations_emitted)?;
            }
        } else if match_count > 0 || other_on_segment || total_on_seg > 0 {
            // partial scopes / multiple units → defer
            checked_inc(&mut counters.whole_host_dma_relations_deferred)?;
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// IVRS
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)] // multi-buffer IVRS emission path
fn process_ivrs<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    table: &AcpiTableEnvelope<'_>,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    adapter_report: &mut AdapterReport,
    counters: &mut AcpiPciDmaCounters,
    emitted_iommus: &mut [Option<EmittedIommu>; MAX_IOMMUS],
    iommu_count: &mut usize,
) -> Result<()> {
    let body = table.body();
    // IVInfo u32 + Reserved u64 = 12 bytes
    if body.len() < 12 {
        return Err(AdapterError::InvalidAcpiIvrsEnvelope);
    }
    let _iv_info = read_u32_le(body, 0)?;
    if body[4..12].iter().any(|&b| b != 0) {
        return Err(AdapterError::InvalidAcpiIvrsEnvelope);
    }

    let (ivrs_fw, _) = emit_firmware_node(
        builder,
        objects,
        SemanticSourceObjectOrigin::AcpiTable(table.object_id()),
        ACPI_TAG_IVRS,
        adapter_report,
    )?;

    let struct_body = &body[12..];
    let struct_abs = ACPI_DESCRIPTION_HEADER_LENGTH
        .checked_add(12)
        .ok_or(AdapterError::OffsetOverflow)?;

    let iter = AcpiIvrsStructureIter::new(struct_body, struct_abs);
    for entry in iter {
        let st = entry?;
        checked_inc(&mut counters.ivrs_structures)?;
        let (st_fw, _) = emit_firmware_node(
            builder,
            objects,
            SemanticSourceObjectOrigin::AcpiSubtable {
                table: table.object_id(),
                byte_offset: st.byte_offset(),
                structure_type: ACPI_STRUCTURE_IVRS_STRUCTURE,
            },
            ACPI_TAG_SUBTABLE_LIKE | u32::from(ACPI_STRUCTURE_IVRS_STRUCTURE),
            adapter_report,
        )?;
        emit_firmware_parent(builder, st_fw, ivrs_fw, adapter_report)?;

        match st.structure_type() {
            IVHD_TYPE_10 | IVHD_TYPE_11 | IVHD_TYPE_40 => {
                // IVHD type 10 header is 24 bytes; type 11/40 extended header is 40.
                let header_len = match st.structure_type() {
                    IVHD_TYPE_10 => 24usize,
                    IVHD_TYPE_11 | IVHD_TYPE_40 => 40usize,
                    _ => 24,
                };
                if st.bytes().len() < header_len {
                    return Err(AdapterError::InvalidAcpiIvrsStructure {
                        byte_offset: st.byte_offset(),
                    });
                }
                let base = read_u64_le(st.bytes(), 8)?;
                let segment = u16::from_le_bytes([st.bytes()[16], st.bytes()[17]]);
                if base == 0 {
                    return Err(AdapterError::InvalidAcpiIvrsStructure {
                        byte_offset: st.byte_offset(),
                    });
                }
                let locator = IommuPhysicalLocator::AmdVi {
                    segment,
                    register_base: base,
                };
                checked_inc(&mut counters.iommu_units_observed)?;
                checked_inc(&mut counters.ivrs_ivhd_units)?;
                let desc = authority
                    .find_by_locator(locator)
                    .ok_or(AdapterError::MissingIommuSemanticAuthority { locator })?;

                // Reuse IVHD firmware node (`st_fw`); avoid double-emitting origin.
                let provenance = provenance_for(
                    objects.source(),
                    objects.source_instance(),
                    objects.intern(SemanticSourceObjectOrigin::AcpiSubtable {
                        table: table.object_id(),
                        byte_offset: st.byte_offset(),
                        structure_type: ACPI_STRUCTURE_IVRS_STRUCTURE,
                    })?,
                );
                let platform = PlatformNode::Iommu(iommu_node_from_authority(desc, provenance));
                let before = builder.node_count();
                let handle = builder.add_node(platform)?;
                let after = builder.node_count();
                record_node_delta(before, after, adapter_report)?;
                emit_described_by_firmware(builder, handle, st_fw, adapter_report)?;
                checked_inc(&mut counters.iommu_units_emitted)?;
                if *iommu_count >= MAX_IOMMUS {
                    return Err(AdapterError::IommuCandidateCapacityExceeded);
                }
                emitted_iommus[*iommu_count] = Some(EmittedIommu {
                    handle,
                    unit_id: desc.unit_id(),
                    locator,
                    firmware_node: st_fw,
                });
                *iommu_count += 1;

                // Walk device entries using type-encoded length (never guess 4 bytes).
                let mut pos = header_len;
                let mut entry_staging = 0usize;
                while pos < st.bytes().len() {
                    let abs = absolute_u32_offset(st.byte_offset(), pos)?;
                    let elen = ivhd_entry_span(st.bytes(), pos)?;
                    let end = pos.checked_add(elen).ok_or(AdapterError::OffsetOverflow)?;
                    if end > st.bytes().len() {
                        return Err(AdapterError::InvalidAcpiIvrsDeviceEntry { byte_offset: abs });
                    }
                    if entry_staging >= MAX_DMA_MAPPINGS {
                        return Err(AdapterError::IvrsEntryCapacityExceeded);
                    }
                    entry_staging = entry_staging
                        .checked_add(1)
                        .ok_or(AdapterError::OffsetOverflow)?;
                    let (efw, _) = emit_firmware_node(
                        builder,
                        objects,
                        SemanticSourceObjectOrigin::AcpiSubtable {
                            table: table.object_id(),
                            byte_offset: abs,
                            structure_type: ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
                        },
                        ACPI_TAG_SUBTABLE_LIKE | u32::from(ACPI_STRUCTURE_IVRS_DEVICE_ENTRY),
                        adapter_report,
                    )?;
                    emit_firmware_parent(builder, efw, st_fw, adapter_report)?;
                    checked_inc(&mut counters.ivrs_device_entries_deferred)?;
                    pos = end;
                }
                if pos != st.bytes().len() {
                    return Err(AdapterError::InvalidAcpiIvrsStructure {
                        byte_offset: st.byte_offset(),
                    });
                }
                let _ = handle;
            }
            _ => {
                // IVMD / unknown — preserve as firmware, defer topology
            }
        }
    }

    // No ManagedByIommu from IVHD entries in R6
    Ok(())
}

/// Fixed IVHD device-entry length from the two high bits of the type byte.
///
/// ```text
/// 00 → 4 bytes
/// 01 → 8 bytes
/// 10 → 16 bytes (reserved / not supported)
/// 11 → 32 bytes or special/variable (only 0xF0 HID is handled separately)
/// ```
///
/// Returns `Ok(Some(len))` for fixed-size entries, `Ok(None)` when the type is
/// the variable HID entry (`0xF0`), and `Err` for reserved/unknown encodings.
pub(crate) fn ivhd_fixed_entry_length(entry_type: u8) -> Result<Option<usize>> {
    match entry_type >> 6 {
        0b00 => Ok(Some(4)),
        0b01 => Ok(Some(8)),
        0b10 => Err(AdapterError::InvalidAcpiIvrsDeviceEntry { byte_offset: 0 }),
        0b11 => {
            if entry_type == IVHD_ENTRY_TYPE_HID {
                Ok(None) // variable; use ivhd_hid_entry_length
            } else {
                // 32-byte / unknown special: do not guess layout.
                Err(AdapterError::InvalidAcpiIvrsDeviceEntry { byte_offset: 0 })
            }
        }
        _ => Err(AdapterError::InvalidEncoding),
    }
}

/// Length of a type-0xF0 HID variable entry starting at `pos` within `bytes`.
///
/// Layout: 22-byte fixed header (type, device id, data setting, HID, CID,
/// uid_format, uid_length) followed by `uid_length` UID bytes. Bounds and exact
/// end are enforced by the caller.
fn ivhd_hid_entry_length(bytes: &[u8], pos: usize) -> Result<usize> {
    let abs_probe = absolute_u32_offset(0, pos)?;
    let header_end = pos
        .checked_add(IVHD_HID_HEADER_LEN)
        .ok_or(AdapterError::OffsetOverflow)?;
    if header_end > bytes.len() {
        return Err(AdapterError::InvalidAcpiIvrsDeviceEntry {
            byte_offset: abs_probe,
        });
    }
    if bytes[pos] != IVHD_ENTRY_TYPE_HID {
        return Err(AdapterError::InvalidAcpiIvrsDeviceEntry {
            byte_offset: abs_probe,
        });
    }
    let uid_length = bytes[pos + 21];
    let total = IVHD_HID_HEADER_LEN
        .checked_add(usize::from(uid_length))
        .ok_or(AdapterError::OffsetOverflow)?;
    Ok(total)
}

/// Span of one IVHD device entry at `pos` (fixed or variable HID).
pub(crate) fn ivhd_entry_span(bytes: &[u8], pos: usize) -> Result<usize> {
    if pos >= bytes.len() {
        return Err(AdapterError::InvalidAcpiIvrsDeviceEntry {
            byte_offset: absolute_u32_offset(0, pos)?,
        });
    }
    let etype = bytes[pos];
    match ivhd_fixed_entry_length(etype) {
        Ok(Some(len)) => Ok(len),
        Ok(None) => ivhd_hid_entry_length(bytes, pos),
        Err(AdapterError::InvalidAcpiIvrsDeviceEntry { .. }) => {
            // Re-emit with a position-aware offset (structure-relative; absolute
            // is computed by the caller when available). Never fabricate 0.
            Err(AdapterError::InvalidAcpiIvrsDeviceEntry {
                byte_offset: absolute_u32_offset(0, pos)?,
            })
        }
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------
// Public orchestration entry (crate-internal)
// ---------------------------------------------------------------------------

/// Runs foundational ACPI PCI/IOMMU/DMA topology decoding when enabled.
pub(crate) fn decode_acpi_pci_dma<
    const MAX_TABLES: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_PCI_HOSTS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    architecture: ArchitectureClass,
    mode: PciDmaMode,
    authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    adapter_report: &mut AdapterReport,
) -> Result<AcpiPciDmaCounters> {
    // MAX_DMA_MAPPINGS bounds topology records/mappings decoded in R6 (IORT
    // nodes, ID mappings, DRHD staging, IVHD entries). It is used on the
    // Foundational path via monomorphisation; the Disabled branch needs no
    // artificial reference.
    let mut counters = AcpiPciDmaCounters::default();
    if !matches!(mode, PciDmaMode::Foundational) {
        return Ok(counters);
    }

    // Table uniqueness + architecture policy (precedence: arch, uniqueness, envelope)
    let mcfg = select_unique_named(
        catalogue,
        AcpiSignature::MCFG,
        AdapterError::DuplicateAcpiMcfg,
    )?;
    let iort = select_unique_named(
        catalogue,
        AcpiSignature::IORT,
        AdapterError::DuplicateAcpiIort,
    )?;
    let dmar = select_unique_named(
        catalogue,
        AcpiSignature::DMAR,
        AdapterError::DuplicateAcpiDmar,
    )?;
    let ivrs = select_unique_named(
        catalogue,
        AcpiSignature::IVRS,
        AdapterError::DuplicateAcpiIvrs,
    )?;

    match architecture {
        ArchitectureClass::Aarch64 => {
            if dmar.is_some() {
                return Err(arch_mismatch(architecture, AcpiSignature::DMAR));
            }
            if ivrs.is_some() {
                return Err(arch_mismatch(architecture, AcpiSignature::IVRS));
            }
        }
        ArchitectureClass::X86_64 => {
            if iort.is_some() {
                return Err(arch_mismatch(architecture, AcpiSignature::IORT));
            }
            if dmar.is_some() && ivrs.is_some() {
                return Err(AdapterError::ConflictingAcpiIommuAuthorities);
            }
        }
        ArchitectureClass::RiscV64 => {
            if iort.is_some() {
                return Err(arch_mismatch(architecture, AcpiSignature::IORT));
            }
            if dmar.is_some() {
                return Err(arch_mismatch(architecture, AcpiSignature::DMAR));
            }
            if ivrs.is_some() {
                return Err(arch_mismatch(architecture, AcpiSignature::IVRS));
            }
        }
        other => {
            return Err(AdapterError::UnsupportedSemanticArchitecture {
                architecture: other,
            });
        }
    }

    let mut hosts: [Option<PciHostCandidate>; MAX_PCI_HOSTS] = [None; MAX_PCI_HOSTS];
    let mut host_count = 0usize;
    let mut emitted_hosts: [Option<EmittedPciHost>; MAX_PCI_HOSTS] = [None; MAX_PCI_HOSTS];
    let mut emitted_host_count = 0usize;
    let mut emitted_iommus: [Option<EmittedIommu>; MAX_IOMMUS] = [None; MAX_IOMMUS];
    let mut iommu_count = 0usize;

    if let Some(table) = mcfg {
        process_mcfg(
            table,
            builder,
            objects,
            adapter_report,
            &mut counters,
            &mut hosts,
            &mut host_count,
        )?;
    }

    emit_hosts(
        builder,
        objects,
        adapter_report,
        &mut counters,
        &hosts,
        host_count,
        &mut emitted_hosts,
        &mut emitted_host_count,
    )?;

    if let Some(table) = iort {
        process_iort::<
            MAX_NODES,
            MAX_RELATIONS,
            MAX_OBJECTS,
            MAX_PCI_HOSTS,
            MAX_IOMMUS,
            MAX_DMA_MAPPINGS,
        >(
            table,
            authority,
            builder,
            objects,
            adapter_report,
            &mut counters,
            &emitted_hosts,
            emitted_host_count,
            &mut emitted_iommus,
            &mut iommu_count,
        )?;
    }

    if let Some(table) = dmar {
        process_dmar::<
            MAX_NODES,
            MAX_RELATIONS,
            MAX_OBJECTS,
            MAX_PCI_HOSTS,
            MAX_IOMMUS,
            MAX_DMA_MAPPINGS,
        >(
            table,
            authority,
            builder,
            objects,
            adapter_report,
            &mut counters,
            &emitted_hosts,
            emitted_host_count,
            &mut emitted_iommus,
            &mut iommu_count,
        )?;
    }

    if let Some(table) = ivrs {
        process_ivrs::<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, MAX_IOMMUS, MAX_DMA_MAPPINGS>(
            table,
            authority,
            builder,
            objects,
            adapter_report,
            &mut counters,
            &mut emitted_iommus,
            &mut iommu_count,
        )?;
    }

    Ok(counters)
}

// ---------------------------------------------------------------------------
// LE readers
// ---------------------------------------------------------------------------

fn remaining_bytes(len: usize, offset: usize) -> Result<u64> {
    let rem = len
        .checked_sub(offset)
        .ok_or(AdapterError::OffsetOverflow)?;
    usize_to_u64(rem)
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16> {
    let end = offset.checked_add(2).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: usize_to_u64(offset)?,
            needed: 2,
            remaining: remaining_bytes(bytes.len(), offset)?,
        });
    }
    Ok(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32> {
    let end = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: usize_to_u64(offset)?,
            needed: 4,
            remaining: remaining_bytes(bytes.len(), offset)?,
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
            offset: usize_to_u64(offset)?,
            needed: 8,
            remaining: remaining_bytes(bytes.len(), offset)?,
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
