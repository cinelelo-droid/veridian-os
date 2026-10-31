//! Zero-copy flattened Device Tree (DTB) envelope validation and event iteration.
//!
//! Parses the DTB header, memory reservation block, and structure/strings
//! blocks per Devicetree Specification v0.4 (version 17 layout). Performs
//! lexical structure validation only — no binding semantics, `compatible`,
//! `reg`, phandles, overlays, or platform-node emission.

use core::iter::FusedIterator;

use crate::platform::FirmwareSource;

use crate::platform::adapters::cursor::ByteCursor;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::input::AdapterInput;

/// Flattened DTB magic number (`0xD00DFEED`).
pub const DTB_MAGIC: u32 = 0xD00D_FEED;
/// DTB header length in bytes (ten big-endian `u32` fields).
pub const DTB_HEADER_LENGTH: u32 = 40;

/// Structure token: begin node.
pub const FDT_BEGIN_NODE: u32 = 1;
/// Structure token: end node.
pub const FDT_END_NODE: u32 = 2;
/// Structure token: property.
pub const FDT_PROP: u32 = 3;
/// Structure token: no-op.
pub const FDT_NOP: u32 = 4;
/// Structure token: end of structure block.
pub const FDT_END: u32 = 9;

/// Stable block identifiers used in DTB block errors.
pub mod block_id {
    /// Memory reservation block.
    pub const RESERVATION: u8 = 1;
    /// Structure block.
    pub const STRUCTURE: u8 = 2;
    /// Strings block.
    pub const STRINGS: u8 = 3;
}

/// Parsed DTB header fields (host integers; on-wire encoding is big-endian).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DtbHeader {
    magic: u32,
    total_size: u32,
    structure_offset: u32,
    strings_offset: u32,
    reservation_offset: u32,
    version: u32,
    last_compatible_version: u32,
    boot_cpu_id: u32,
    strings_size: u32,
    structure_size: u32,
}

impl DtbHeader {
    /// Magic number field.
    pub const fn magic(&self) -> u32 {
        self.magic
    }
    /// Total blob size in bytes.
    pub const fn total_size(&self) -> u32 {
        self.total_size
    }
    /// Offset of the structure block.
    pub const fn structure_offset(&self) -> u32 {
        self.structure_offset
    }
    /// Offset of the strings block.
    pub const fn strings_offset(&self) -> u32 {
        self.strings_offset
    }
    /// Offset of the memory reservation block.
    pub const fn reservation_offset(&self) -> u32 {
        self.reservation_offset
    }
    /// Format version.
    pub const fn version(&self) -> u32 {
        self.version
    }
    /// Last compatible version.
    pub const fn last_compatible_version(&self) -> u32 {
        self.last_compatible_version
    }
    /// Boot CPU physical id.
    pub const fn boot_cpu_id(&self) -> u32 {
        self.boot_cpu_id
    }
    /// Size of the strings block.
    pub const fn strings_size(&self) -> u32 {
        self.strings_size
    }
    /// Size of the structure block.
    pub const fn structure_size(&self) -> u32 {
        self.structure_size
    }
}

/// Kind of a discovered DTB object for typed identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DtbObjectKind {
    /// The DTB blob as a whole (`byte_offset == 0`).
    Blob,
    /// A memory reservation entry.
    MemoryReservation,
    /// A device-tree node (`FDT_BEGIN_NODE`).
    Node,
    /// A property (`FDT_PROP`).
    Property,
}

/// Typed discovery identity for a DTB object.
///
/// No packing into a single `u64` and no conversion to provenance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DtbObjectId {
    blob_object: u64,
    kind: DtbObjectKind,
    byte_offset: u64,
}

impl DtbObjectId {
    /// Opaque blob identity from [`AdapterInput::source_object`].
    pub const fn blob_object(self) -> u64 {
        self.blob_object
    }
    /// Object kind.
    pub const fn kind(self) -> DtbObjectKind {
        self.kind
    }
    /// Absolute byte offset of the object within the blob.
    pub const fn byte_offset(self) -> u64 {
        self.byte_offset
    }

    const fn new(blob_object: u64, kind: DtbObjectKind, byte_offset: u64) -> Self {
        Self {
            blob_object,
            kind,
            byte_offset,
        }
    }
}

/// Counts collected while validating a DTB envelope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DtbDiscoveryReport {
    /// Number of non-terminator memory reservations.
    pub memory_reservations: u32,
    /// Number of nodes (`FDT_BEGIN_NODE`).
    pub nodes: u32,
    /// Number of properties.
    pub properties: u32,
    /// Number of `FDT_NOP` tokens.
    pub nop_tokens: u32,
    /// Maximum nesting depth (root = 1).
    pub max_depth: u32,
}

/// One memory reservation entry (excluding the zero/zero terminator).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DtbMemoryReservation {
    object_id: DtbObjectId,
    address: u64,
    size: u64,
}

impl DtbMemoryReservation {
    /// Discovery identity for this reservation.
    pub const fn object_id(&self) -> DtbObjectId {
        self.object_id
    }
    /// Physical address of the reserved region.
    pub const fn address(&self) -> u64 {
        self.address
    }
    /// Size of the reserved region in bytes.
    pub const fn size(&self) -> u64 {
        self.size
    }
}

/// A device-tree node discovered in the structure block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DtbNode<'a> {
    object_id: DtbObjectId,
    depth: u32,
    name: &'a [u8],
}

impl<'a> DtbNode<'a> {
    /// Discovery identity.
    pub const fn object_id(&self) -> DtbObjectId {
        self.object_id
    }
    /// Nesting depth (root = 1).
    pub const fn depth(&self) -> u32 {
        self.depth
    }
    /// Borrowed node name bytes (without trailing NUL).
    pub const fn name(&self) -> &'a [u8] {
        self.name
    }
}

/// A property discovered in the structure block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DtbProperty<'a> {
    object_id: DtbObjectId,
    depth: u32,
    name: &'a [u8],
    value: &'a [u8],
}

impl<'a> DtbProperty<'a> {
    /// Discovery identity.
    pub const fn object_id(&self) -> DtbObjectId {
        self.object_id
    }
    /// Nesting depth of the containing node.
    pub const fn depth(&self) -> u32 {
        self.depth
    }
    /// Borrowed property name from the strings block.
    pub const fn name(&self) -> &'a [u8] {
        self.name
    }
    /// Borrowed property value bytes.
    pub const fn value(&self) -> &'a [u8] {
        self.value
    }
}

/// Lexical structure events from a validated DTB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DtbEvent<'a> {
    /// Beginning of a node.
    BeginNode(DtbNode<'a>),
    /// End of a node.
    EndNode {
        /// Absolute blob offset of the `FDT_END_NODE` token.
        byte_offset: u64,
        /// Depth of the node that was closed.
        depth: u32,
    },
    /// A property inside the current node.
    Property(DtbProperty<'a>),
    /// A no-op token.
    Nop {
        /// Absolute blob offset of the `FDT_NOP` token.
        byte_offset: u64,
        /// Current open-node depth.
        depth: u32,
    },
    /// End of the structure block.
    End {
        /// Absolute blob offset of the `FDT_END` token.
        byte_offset: u64,
    },
}

/// Validated zero-copy DTB envelope.
#[derive(Clone, Copy, Debug)]
pub struct DtbEnvelope<'a> {
    source_instance: u32,
    blob_object: u64,
    header: DtbHeader,
    blob: &'a [u8],
    reservation_block: &'a [u8],
    structure_block: &'a [u8],
    strings_block: &'a [u8],
    report: DtbDiscoveryReport,
}

impl<'a> DtbEnvelope<'a> {
    /// Source instance from the input boundary.
    pub const fn source_instance(&self) -> u32 {
        self.source_instance
    }
    /// Opaque blob object from the input boundary.
    pub const fn blob_object(&self) -> u64 {
        self.blob_object
    }
    /// Parsed header.
    pub const fn header(&self) -> &DtbHeader {
        &self.header
    }
    /// Borrowed blob bytes of length `totalsize`.
    pub const fn bytes(&self) -> &'a [u8] {
        self.blob
    }
    /// Borrowed reservation block (through terminator inclusive).
    pub const fn reservation_block(&self) -> &'a [u8] {
        self.reservation_block
    }
    /// Borrowed structure block of `size_dt_struct` bytes.
    pub const fn structure_block(&self) -> &'a [u8] {
        self.structure_block
    }
    /// Borrowed strings block of `size_dt_strings` bytes.
    pub const fn strings_block(&self) -> &'a [u8] {
        self.strings_block
    }
    /// Discovery counts from envelope validation.
    pub const fn report(&self) -> &DtbDiscoveryReport {
        &self.report
    }

    /// Fallible iterator over memory reservations (terminator excluded).
    pub fn memory_reservations(&self) -> DtbMemoryReservationIter<'a> {
        DtbMemoryReservationIter {
            block: self.reservation_block,
            blob_offset: u64::from(self.header.reservation_offset),
            blob_object: self.blob_object,
            position: 0,
            finished: false,
        }
    }

    /// Fallible iterator over structure events.
    pub fn events(&self) -> DtbEventIter<'a> {
        DtbEventIter::new(
            self.structure_block,
            self.strings_block,
            u64::from(self.header.structure_offset),
            self.blob_object,
        )
    }
}

/// Fallible iterator over memory reservation entries.
#[derive(Clone, Debug)]
pub struct DtbMemoryReservationIter<'a> {
    block: &'a [u8],
    blob_offset: u64,
    blob_object: u64,
    position: usize,
    finished: bool,
}

impl<'a> Iterator for DtbMemoryReservationIter<'a> {
    type Item = Result<DtbMemoryReservation>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self
            .position
            .checked_add(16)
            .is_none_or(|e| e > self.block.len())
        {
            self.finished = true;
            return Some(Err(AdapterError::MissingDtbReservationTerminator));
        }
        let entry = &self.block[self.position..self.position + 16];
        let address = u64::from_be_bytes([
            entry[0], entry[1], entry[2], entry[3], entry[4], entry[5], entry[6], entry[7],
        ]);
        let size = u64::from_be_bytes([
            entry[8], entry[9], entry[10], entry[11], entry[12], entry[13], entry[14], entry[15],
        ]);
        let position_u64 = match u64::try_from(self.position) {
            Ok(v) => v,
            Err(_) => {
                self.finished = true;
                return Some(Err(AdapterError::OffsetOverflow));
            }
        };
        let entry_blob_offset = match self.blob_offset.checked_add(position_u64) {
            Some(v) => v,
            None => {
                self.finished = true;
                return Some(Err(AdapterError::OffsetOverflow));
            }
        };
        self.position += 16;

        if address == 0 && size == 0 {
            self.finished = true;
            return None;
        }
        // Non-terminator zero-size reservations are preserved (not a terminator).
        // Only address + size overflow is rejected for non-zero size entries;
        // size == 0 with address != 0 never overflows.
        if size != 0 && address.checked_add(size).is_none() {
            self.finished = true;
            return Some(Err(AdapterError::InvalidDtbReservation { address, size }));
        }
        Some(Ok(DtbMemoryReservation {
            object_id: DtbObjectId::new(
                self.blob_object,
                DtbObjectKind::MemoryReservation,
                entry_blob_offset,
            ),
            address,
            size,
        }))
    }
}

impl FusedIterator for DtbMemoryReservationIter<'_> {}

/// Fallible structure-block event iterator.
#[derive(Clone, Debug)]
pub struct DtbEventIter<'a> {
    /// Structure block bytes; retained for envelope identity alongside the cursor.
    #[allow(dead_code)]
    structure: &'a [u8],
    strings: &'a [u8],
    structure_blob_offset: u64,
    blob_object: u64,
    cursor: ByteCursor<'a>,
    depth: u32,
    root_started: bool,
    root_closed: bool,
    /// When true, the current open node has entered the subnode phase and may
    /// not accept further properties (Devicetree properties-before-subnodes).
    properties_closed_for_current_node: bool,
    finished: bool,
}

impl<'a> DtbEventIter<'a> {
    fn new(
        structure: &'a [u8],
        strings: &'a [u8],
        structure_blob_offset: u64,
        blob_object: u64,
    ) -> Self {
        Self {
            structure,
            strings,
            structure_blob_offset,
            blob_object,
            cursor: ByteCursor::new(structure),
            depth: 0,
            root_started: false,
            root_closed: false,
            properties_closed_for_current_node: false,
            finished: false,
        }
    }

    fn blob_offset(&self) -> Result<u64> {
        self.structure_blob_offset
            .checked_add(self.cursor.position())
            .ok_or(AdapterError::OffsetOverflow)
    }

    fn fail(&mut self, err: AdapterError) -> Option<Result<DtbEvent<'a>>> {
        self.finished = true;
        Some(Err(err))
    }

    fn next_event(&mut self) -> Option<Result<DtbEvent<'a>>> {
        if self.finished {
            return None;
        }
        if self.cursor.is_empty() {
            self.finished = true;
            return Some(Err(AdapterError::MissingDtbEndToken));
        }

        let token_offset = match self.blob_offset() {
            Ok(o) => o,
            Err(e) => return self.fail(e),
        };
        let token = match self.cursor.read_u32_be() {
            Ok(t) => t,
            Err(e) => return self.fail(e),
        };

        match token {
            FDT_BEGIN_NODE => {
                let name = match self.cursor.take_nul_terminated() {
                    Ok(n) => n,
                    Err(e) => return self.fail(e),
                };
                if let Err(e) =
                    consume_zero_padding(&mut self.cursor, 4, self.structure_blob_offset)
                {
                    return self.fail(e);
                }

                if !self.root_started {
                    if !name.is_empty() {
                        return self.fail(AdapterError::InvalidDtbRootName);
                    }
                    self.root_started = true;
                    self.depth = 1;
                    self.properties_closed_for_current_node = false;
                } else if self.root_closed || self.depth == 0 {
                    // Prefer DtbSecondRootNode over a generic after-root token error.
                    return self.fail(AdapterError::DtbSecondRootNode {
                        byte_offset: token_offset,
                    });
                } else {
                    // Opening a child permanently ends the parent's property phase.
                    // After depth increases, the new child starts a fresh property phase.
                    match self.depth.checked_add(1) {
                        Some(d) => self.depth = d,
                        None => return self.fail(AdapterError::DtbDepthOverflow),
                    }
                    self.properties_closed_for_current_node = false;
                }

                Some(Ok(DtbEvent::BeginNode(DtbNode {
                    object_id: DtbObjectId::new(
                        self.blob_object,
                        DtbObjectKind::Node,
                        token_offset,
                    ),
                    depth: self.depth,
                    name,
                })))
            }
            FDT_END_NODE => {
                if self.depth == 0 {
                    return self.fail(AdapterError::DtbEndNodeUnderflow {
                        byte_offset: token_offset,
                    });
                }
                let closed_depth = self.depth;
                self.depth -= 1;
                if self.depth == 0 {
                    self.root_closed = true;
                } else {
                    // Returning to the parent: parent had at least one child, so
                    // its property phase is closed.
                    self.properties_closed_for_current_node = true;
                }
                Some(Ok(DtbEvent::EndNode {
                    byte_offset: token_offset,
                    depth: closed_depth,
                }))
            }
            FDT_PROP => {
                if self.depth == 0 {
                    return self.fail(AdapterError::DtbPropertyOutsideNode {
                        byte_offset: token_offset,
                    });
                }
                if self.properties_closed_for_current_node {
                    return self.fail(AdapterError::DtbPropertyAfterSubnode {
                        byte_offset: token_offset,
                        depth: self.depth,
                    });
                }
                let len = match self.cursor.read_u32_be() {
                    Ok(v) => v,
                    Err(e) => return self.fail(e),
                };
                let nameoff = match self.cursor.read_u32_be() {
                    Ok(v) => v,
                    Err(e) => return self.fail(e),
                };
                let value = match self.cursor.take(u64::from(len)) {
                    Ok(v) => v,
                    Err(e) => return self.fail(e),
                };
                if let Err(e) =
                    consume_zero_padding(&mut self.cursor, 4, self.structure_blob_offset)
                {
                    return self.fail(e);
                }
                let name = match resolve_string(self.strings, nameoff) {
                    Ok(n) => n,
                    Err(e) => return self.fail(e),
                };
                Some(Ok(DtbEvent::Property(DtbProperty {
                    object_id: DtbObjectId::new(
                        self.blob_object,
                        DtbObjectKind::Property,
                        token_offset,
                    ),
                    depth: self.depth,
                    name,
                    value,
                })))
            }
            FDT_NOP => {
                // FDT_NOP is valid before the root (depth 0) and does not alter
                // root_started, depth, or the property phase.
                if self.root_closed {
                    return self.fail(AdapterError::DtbTokenAfterRoot {
                        byte_offset: token_offset,
                        token: FDT_NOP,
                    });
                }
                Some(Ok(DtbEvent::Nop {
                    byte_offset: token_offset,
                    depth: self.depth,
                }))
            }
            FDT_END => {
                if !self.root_started {
                    return self.fail(AdapterError::InvalidDtbToken {
                        byte_offset: token_offset,
                        token: FDT_END,
                    });
                }
                if !self.root_closed {
                    return self.fail(AdapterError::DtbUnclosedNodes { depth: self.depth });
                }
                if !self.cursor.is_empty() {
                    let trailing = match self.blob_offset() {
                        Ok(o) => o,
                        Err(e) => return self.fail(e),
                    };
                    self.finished = true;
                    return Some(Err(AdapterError::TrailingDtbStructureData {
                        byte_offset: trailing,
                    }));
                }
                self.finished = true;
                Some(Ok(DtbEvent::End {
                    byte_offset: token_offset,
                }))
            }
            other => self.fail(AdapterError::InvalidDtbToken {
                byte_offset: token_offset,
                token: other,
            }),
        }
    }
}

impl<'a> Iterator for DtbEventIter<'a> {
    type Item = Result<DtbEvent<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_event()
    }
}

impl FusedIterator for DtbEventIter<'_> {}

/// Parses and fully validates a DTB envelope from borrowed input bytes.
pub fn parse_dtb_envelope(input: AdapterInput<'_>) -> Result<DtbEnvelope<'_>> {
    if input.source() != FirmwareSource::DeviceTree {
        return Err(AdapterError::UnexpectedInputSource {
            expected: FirmwareSource::DeviceTree,
            actual: input.source(),
        });
    }

    let raw = input.bytes();
    if raw.len() < DTB_HEADER_LENGTH as usize {
        return Err(AdapterError::TruncatedInput {
            offset: 0,
            needed: u64::from(DTB_HEADER_LENGTH),
            remaining: usize_to_u64(raw.len())?,
        });
    }

    let header = parse_header_fields(raw)?;
    if header.magic != DTB_MAGIC {
        return Err(AdapterError::InvalidDtbMagic {
            found: header.magic,
        });
    }
    if header.total_size < DTB_HEADER_LENGTH {
        return Err(AdapterError::InvalidDtbTotalSize {
            total_size: header.total_size,
        });
    }
    let total_usize =
        usize::try_from(header.total_size).map_err(|_| AdapterError::InvalidDtbTotalSize {
            total_size: header.total_size,
        })?;
    if total_usize > raw.len() {
        return Err(AdapterError::InvalidDtbTotalSize {
            total_size: header.total_size,
        });
    }

    validate_version(header.version, header.last_compatible_version)?;
    validate_offsets_and_alignments(&header)?;

    let blob = &raw[..total_usize];
    let reservation_end = validate_reservation_block(blob, &header)?;
    validate_block_order(&header, reservation_end)?;

    let structure_start = header.structure_offset as usize;
    let structure_end = structure_start
        .checked_add(header.structure_size as usize)
        .ok_or(AdapterError::OffsetOverflow)?;
    let strings_start = header.strings_offset as usize;
    let strings_end = strings_start
        .checked_add(header.strings_size as usize)
        .ok_or(AdapterError::OffsetOverflow)?;

    if structure_end > total_usize || strings_end > total_usize {
        return Err(AdapterError::DtbBlockOutOfBounds {
            block: block_id::STRUCTURE,
            offset: header.structure_offset,
            size: header.structure_size,
        });
    }

    let reservation_block = &blob[header.reservation_offset as usize..reservation_end];
    let structure_block = &blob[structure_start..structure_end];
    let strings_block = &blob[strings_start..strings_end];

    let mut report = DtbDiscoveryReport::default();
    count_reservations(reservation_block, &mut report)?;

    // Full structure walk for counts and structural rules.
    let events = DtbEventIter::new(
        structure_block,
        strings_block,
        u64::from(header.structure_offset),
        input.source_object(),
    );
    let mut saw_end = false;
    for item in events {
        let event = item?;
        match event {
            DtbEvent::BeginNode(n) => {
                report.nodes = report
                    .nodes
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
                if n.depth() > report.max_depth {
                    report.max_depth = n.depth();
                }
            }
            DtbEvent::Property(_) => {
                report.properties = report
                    .properties
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            DtbEvent::Nop { .. } => {
                report.nop_tokens = report
                    .nop_tokens
                    .checked_add(1)
                    .ok_or(AdapterError::CounterOverflow)?;
            }
            DtbEvent::End { .. } => {
                saw_end = true;
            }
            DtbEvent::EndNode { .. } => {}
        }
    }
    if !saw_end {
        return Err(AdapterError::MissingDtbEndToken);
    }

    Ok(DtbEnvelope {
        source_instance: input.source_instance(),
        blob_object: input.source_object(),
        header,
        blob,
        reservation_block,
        structure_block,
        strings_block,
        report,
    })
}

fn parse_header_fields(raw: &[u8]) -> Result<DtbHeader> {
    let mut c = ByteCursor::new(raw);
    Ok(DtbHeader {
        magic: c.read_u32_be()?,
        total_size: c.read_u32_be()?,
        structure_offset: c.read_u32_be()?,
        strings_offset: c.read_u32_be()?,
        reservation_offset: c.read_u32_be()?,
        version: c.read_u32_be()?,
        last_compatible_version: c.read_u32_be()?,
        boot_cpu_id: c.read_u32_be()?,
        strings_size: c.read_u32_be()?,
        structure_size: c.read_u32_be()?,
    })
}

fn validate_version(version: u32, last_compatible: u32) -> Result<()> {
    if version < 17 {
        return Err(AdapterError::UnsupportedDtbVersion {
            version,
            last_compatible,
        });
    }
    if last_compatible > 17 {
        return Err(AdapterError::UnsupportedDtbVersion {
            version,
            last_compatible,
        });
    }
    if last_compatible > version {
        return Err(AdapterError::UnsupportedDtbVersion {
            version,
            last_compatible,
        });
    }
    Ok(())
}

fn validate_offsets_and_alignments(h: &DtbHeader) -> Result<()> {
    if h.reservation_offset < DTB_HEADER_LENGTH {
        return Err(AdapterError::DtbBlockOutOfBounds {
            block: block_id::RESERVATION,
            offset: h.reservation_offset,
            size: 0,
        });
    }
    if h.structure_offset < DTB_HEADER_LENGTH {
        return Err(AdapterError::DtbBlockOutOfBounds {
            block: block_id::STRUCTURE,
            offset: h.structure_offset,
            size: h.structure_size,
        });
    }
    if h.strings_offset < DTB_HEADER_LENGTH {
        return Err(AdapterError::DtbBlockOutOfBounds {
            block: block_id::STRINGS,
            offset: h.strings_offset,
            size: h.strings_size,
        });
    }
    if !h.reservation_offset.is_multiple_of(8) {
        return Err(AdapterError::DtbBlockMisaligned {
            block: block_id::RESERVATION,
            offset: h.reservation_offset,
            alignment: 8,
        });
    }
    if !h.structure_offset.is_multiple_of(4) {
        return Err(AdapterError::DtbBlockMisaligned {
            block: block_id::STRUCTURE,
            offset: h.structure_offset,
            alignment: 4,
        });
    }
    // Devicetree Spec v0.4 does not require `off_dt_strings` to be 4-byte aligned.
    // Structure tokens and reservation entries retain their alignment rules.
    Ok(())
}

/// Scans reservation entries until terminator; returns absolute end offset in blob.
fn validate_reservation_block(blob: &[u8], h: &DtbHeader) -> Result<usize> {
    let start = h.reservation_offset as usize;
    let structure_limit = h.structure_offset as usize;
    if start >= structure_limit {
        return Err(AdapterError::DtbBlockOrderInvalid);
    }
    let mut pos = start;

    loop {
        if pos.checked_add(16).is_none_or(|e| e > structure_limit) {
            return Err(AdapterError::MissingDtbReservationTerminator);
        }
        if pos + 16 > blob.len() {
            return Err(AdapterError::MissingDtbReservationTerminator);
        }
        let entry = &blob[pos..pos + 16];
        let address = u64::from_be_bytes([
            entry[0], entry[1], entry[2], entry[3], entry[4], entry[5], entry[6], entry[7],
        ]);
        let size = u64::from_be_bytes([
            entry[8], entry[9], entry[10], entry[11], entry[12], entry[13], entry[14], entry[15],
        ]);
        pos += 16;

        if address == 0 && size == 0 {
            // Terminator found. O(R²) overlap check via rescan of the borrowed block.
            check_reservation_overlaps(&blob[start..pos])?;
            return Ok(pos);
        }
        // address != 0 && size == 0 is a preserved non-terminator entry, not an error.
        // address + size overflow only applies when size is non-zero.
        if size != 0 && address.checked_add(size).is_none() {
            return Err(AdapterError::InvalidDtbReservation { address, size });
        }
    }
}

fn check_reservation_overlaps(block_through_terminator: &[u8]) -> Result<()> {
    // block includes terminator entry.
    let mut i = 0usize;
    while i + 16 <= block_through_terminator.len() {
        let a_entry = &block_through_terminator[i..i + 16];
        let a_addr = u64::from_be_bytes([
            a_entry[0], a_entry[1], a_entry[2], a_entry[3], a_entry[4], a_entry[5], a_entry[6],
            a_entry[7],
        ]);
        let a_size = u64::from_be_bytes([
            a_entry[8],
            a_entry[9],
            a_entry[10],
            a_entry[11],
            a_entry[12],
            a_entry[13],
            a_entry[14],
            a_entry[15],
        ]);
        if a_addr == 0 && a_size == 0 {
            break;
        }
        // Zero-size intervals [addr, addr) never overlap any other interval.
        let a_end = if a_size == 0 {
            a_addr
        } else {
            a_addr
                .checked_add(a_size)
                .ok_or(AdapterError::InvalidDtbReservation {
                    address: a_addr,
                    size: a_size,
                })?
        };
        let mut j = i + 16;
        while j + 16 <= block_through_terminator.len() {
            let b_entry = &block_through_terminator[j..j + 16];
            let b_addr = u64::from_be_bytes([
                b_entry[0], b_entry[1], b_entry[2], b_entry[3], b_entry[4], b_entry[5], b_entry[6],
                b_entry[7],
            ]);
            let b_size = u64::from_be_bytes([
                b_entry[8],
                b_entry[9],
                b_entry[10],
                b_entry[11],
                b_entry[12],
                b_entry[13],
                b_entry[14],
                b_entry[15],
            ]);
            if b_addr == 0 && b_size == 0 {
                break;
            }
            let b_end = if b_size == 0 {
                b_addr
            } else {
                b_addr
                    .checked_add(b_size)
                    .ok_or(AdapterError::InvalidDtbReservation {
                        address: b_addr,
                        size: b_size,
                    })?
            };
            // Overlap: [a, a+size) and [b, b+size). Empty intervals never overlap.
            if a_size != 0 && b_size != 0 && a_addr < b_end && b_addr < a_end {
                return Err(AdapterError::OverlappingDtbReservations {
                    first_address: a_addr,
                    second_address: b_addr,
                });
            }
            j += 16;
        }
        i += 16;
    }
    Ok(())
}

fn validate_block_order(h: &DtbHeader, reservation_end: usize) -> Result<()> {
    let res_off = h.reservation_offset as usize;
    let struct_off = h.structure_offset as usize;
    let strings_off = h.strings_offset as usize;
    let total = h.total_size as usize;

    if res_off >= struct_off {
        return Err(AdapterError::DtbBlockOrderInvalid);
    }
    if reservation_end > struct_off {
        return Err(AdapterError::DtbBlockOrderInvalid);
    }

    let structure_end = struct_off
        .checked_add(h.structure_size as usize)
        .ok_or(AdapterError::OffsetOverflow)?;
    let strings_end = strings_off
        .checked_add(h.strings_size as usize)
        .ok_or(AdapterError::OffsetOverflow)?;

    if structure_end > strings_off {
        return Err(AdapterError::DtbBlockOrderInvalid);
    }
    if strings_end > total {
        return Err(AdapterError::DtbBlockOutOfBounds {
            block: block_id::STRINGS,
            offset: h.strings_offset,
            size: h.strings_size,
        });
    }
    if structure_end > total {
        return Err(AdapterError::DtbBlockOutOfBounds {
            block: block_id::STRUCTURE,
            offset: h.structure_offset,
            size: h.structure_size,
        });
    }
    Ok(())
}

fn count_reservations(block: &[u8], report: &mut DtbDiscoveryReport) -> Result<()> {
    let mut pos = 0usize;
    loop {
        if pos + 16 > block.len() {
            return Err(AdapterError::MissingDtbReservationTerminator);
        }
        let entry = &block[pos..pos + 16];
        let address = u64::from_be_bytes([
            entry[0], entry[1], entry[2], entry[3], entry[4], entry[5], entry[6], entry[7],
        ]);
        let size = u64::from_be_bytes([
            entry[8], entry[9], entry[10], entry[11], entry[12], entry[13], entry[14], entry[15],
        ]);
        pos += 16;
        if address == 0 && size == 0 {
            return Ok(());
        }
        report.memory_reservations = report
            .memory_reservations
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
    }
}

fn resolve_string(strings: &[u8], nameoff: u32) -> Result<&[u8]> {
    let off = nameoff as usize;
    if off >= strings.len() {
        return Err(AdapterError::DtbStringOffsetOutOfRange {
            name_offset: nameoff,
        });
    }
    let rest = &strings[off..];
    match rest.iter().position(|&b| b == 0) {
        Some(n) => Ok(&rest[..n]),
        None => Err(AdapterError::UnterminatedDtbString {
            name_offset: nameoff,
        }),
    }
}

/// Consumes zero padding up to `alignment` relative to absolute blob offsets.
///
/// `blob_base_offset` is the absolute offset of `cursor` position 0 within the blob.
fn consume_zero_padding(
    cursor: &mut ByteCursor<'_>,
    alignment: u64,
    blob_base_offset: u64,
) -> Result<()> {
    if alignment == 0 {
        return Err(AdapterError::InvalidLength);
    }
    let abs = blob_base_offset
        .checked_add(cursor.position())
        .ok_or(AdapterError::OffsetOverflow)?;
    let rem = abs % alignment;
    if rem == 0 {
        return Ok(());
    }
    let pad = alignment - rem;
    let start_pos = cursor.position();
    let bytes = cursor.take(pad)?;
    for (i, &b) in bytes.iter().enumerate() {
        if b != 0 {
            let i_u64 = u64::try_from(i).map_err(|_| AdapterError::OffsetOverflow)?;
            let byte_offset = blob_base_offset
                .checked_add(start_pos)
                .and_then(|o| o.checked_add(i_u64))
                .ok_or(AdapterError::OffsetOverflow)?;
            return Err(AdapterError::NonZeroDtbPadding { byte_offset });
        }
    }
    Ok(())
}

/// Checked `usize` → `u64` conversion for diagnostic fields.
fn usize_to_u64(value: usize) -> Result<u64> {
    u64::try_from(value).map_err(|_| AdapterError::OffsetOverflow)
}
