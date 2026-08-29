//! Zero-copy ACPI RSDP and system-description table catalogue discovery.
//!
//! Validates RSDP envelopes, maps root and child tables through
//! [`crate::platform::adapters::address_space::AcpiAddressSpace`], and catalogues headers with
//! full-table checksums. Does **not** decode AML, FADT pointers, MADT, SRAT,
//! or emit platform graph nodes / adapter fragments.

use core::iter::FusedIterator;

use crate::platform::FirmwareSource;

use crate::platform::adapters::address_space::{AcpiAddressSpace, map_exact};
use crate::platform::adapters::cursor::ByteCursor;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::input::AdapterInput;

/// Legacy RSDP length in bytes (ACPI 1.0).
pub const ACPI_RSDP_V1_LENGTH: u32 = 20;
/// Minimum extended RSDP length in bytes (ACPI 2.0+).
pub const ACPI_RSDP_V2_MIN_LENGTH: u32 = 36;
/// Common system description table header length in bytes.
pub const ACPI_DESCRIPTION_HEADER_LENGTH: u32 = 36;

const RSDP_SIGNATURE: &[u8; 8] = b"RSD PTR ";

/// Four-byte ACPI table signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcpiSignature([u8; 4]);

impl AcpiSignature {
    /// Root System Description Table signature (`RSDT`).
    pub const RSDT: Self = Self(*b"RSDT");
    /// Extended System Description Table signature (`XSDT`).
    pub const XSDT: Self = Self(*b"XSDT");
    /// Fixed ACPI Description Table.
    ///
    /// Conceptual name: **FADT**. Binary signature bytes: **`FACP`**.
    pub const FADT: Self = Self(*b"FACP");
    /// Multiple APIC Description Table.
    ///
    /// Conceptual name: **MADT**. Binary signature bytes: **`APIC`**.
    pub const MADT: Self = Self(*b"APIC");

    /// Conceptual name: **GTDT**. Binary signature bytes: **`GTDT`**.
    pub const GTDT: Self = Self(*b"GTDT");

    /// Conceptual name: **HPET**. Binary signature bytes: **`HPET`**.
    pub const HPET: Self = Self(*b"HPET");
    /// System Resource Affinity Table.
    ///
    /// Conceptual name: **SRAT**. Binary signature bytes: **`SRAT`**.
    pub const SRAT: Self = Self(*b"SRAT");

    /// PCI Memory-mapped Configuration table.
    ///
    /// Conceptual name: **MCFG**. Binary signature bytes: **`MCFG`**.
    pub const MCFG: Self = Self(*b"MCFG");

    /// I/O Remapping Table (Arm).
    ///
    /// Conceptual name: **IORT**. Binary signature bytes: **`IORT`**.
    pub const IORT: Self = Self(*b"IORT");

    /// DMA Remapping Reporting table (Intel VT-d).
    ///
    /// Conceptual name: **DMAR**. Binary signature bytes: **`DMAR`**.
    pub const DMAR: Self = Self(*b"DMAR");

    /// I/O Virtualization Reporting Structure (AMD-Vi).
    ///
    /// Conceptual name: **IVRS**. Binary signature bytes: **`IVRS`**.
    pub const IVRS: Self = Self(*b"IVRS");

    /// Creates a signature from four raw bytes.
    pub const fn new(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    /// Returns the four signature bytes.
    pub const fn bytes(self) -> [u8; 4] {
        self.0
    }
}

/// Typed discovery identity for an ACPI object in a catalogue.
///
/// Fields are private. There is **no** packing into a single `u64` and no
/// automatic conversion to [`crate::platform::Provenance::source_object`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcpiObjectId {
    catalogue_object: u64,
    ordinal: u32,
}

impl AcpiObjectId {
    /// Opaque catalogue identity from the RSDP [`AdapterInput::source_object`].
    pub const fn catalogue_object(self) -> u64 {
        self.catalogue_object
    }

    /// Deterministic ordinal within the catalogue.
    ///
    /// - `0` = RSDP
    /// - `1` = root table (RSDT/XSDT)
    /// - `2..` = root entries in RSDT/XSDT order
    pub const fn ordinal(self) -> u32 {
        self.ordinal
    }

    const fn new(catalogue_object: u64, ordinal: u32) -> Self {
        Self {
            catalogue_object,
            ordinal,
        }
    }
}

/// Kind of ACPI root system description table selected from the RSDP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcpiRootKind {
    /// 32-bit entry root table (`RSDT`).
    Rsdt,
    /// 64-bit entry root table (`XSDT`).
    Xsdt,
}

/// Validated ACPI Root System Description Pointer envelope.
///
/// Bytes are borrowed from the caller-provided [`AdapterInput`]; fields are
/// parsed copies of fixed header values only.
#[derive(Clone, Copy, Debug)]
pub struct AcpiRsdp<'a> {
    object_id: AcpiObjectId,
    source_instance: u32,
    bytes: &'a [u8],
    revision: u8,
    oem_id: [u8; 6],
    rsdt_address: u32,
    xsdt_address: Option<u64>,
}

impl<'a> AcpiRsdp<'a> {
    /// Discovery object identity for this RSDP (`ordinal == 0`).
    pub const fn object_id(&self) -> AcpiObjectId {
        self.object_id
    }

    /// Source instance from the input boundary.
    pub const fn source_instance(&self) -> u32 {
        self.source_instance
    }

    /// RSDP revision byte.
    pub const fn revision(&self) -> u8 {
        self.revision
    }

    /// OEM identifier (6 raw bytes).
    pub const fn oem_id(&self) -> [u8; 6] {
        self.oem_id
    }

    /// 32-bit RSDT physical address from the legacy header.
    pub const fn rsdt_address(&self) -> u32 {
        self.rsdt_address
    }

    /// 64-bit XSDT physical address when revision ≥ 2.
    pub const fn xsdt_address(&self) -> Option<u64> {
        self.xsdt_address
    }

    /// Borrowed RSDP bytes (exact declared length).
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Selects the root table kind and physical address.
    ///
    /// Policy:
    /// - revision ≥ 2 and `XsdtAddress != 0` → XSDT
    /// - otherwise `RsdtAddress != 0` → RSDT
    /// - else [`AdapterError::MissingAcpiRootTable`]
    pub fn selected_root(&self) -> Result<(AcpiRootKind, u64)> {
        if self.revision >= 2
            && let Some(xsdt) = self.xsdt_address
            && xsdt != 0
        {
            return Ok((AcpiRootKind::Xsdt, xsdt));
        }
        if self.rsdt_address != 0 {
            return Ok((AcpiRootKind::Rsdt, u64::from(self.rsdt_address)));
        }
        Err(AdapterError::MissingAcpiRootTable)
    }
}

/// Parses and validates an ACPI RSDP from a borrowed input boundary.
///
/// Validation order is fixed (source, length, signature, checksums, revision,
/// extended length). Does not search EBDA/BIOS for an RSDP.
pub fn parse_acpi_rsdp(input: AdapterInput<'_>) -> Result<AcpiRsdp<'_>> {
    if input.source() != FirmwareSource::Acpi {
        return Err(AdapterError::UnexpectedInputSource {
            expected: FirmwareSource::Acpi,
            actual: input.source(),
        });
    }

    let raw = input.bytes();
    if raw.len() < ACPI_RSDP_V1_LENGTH as usize {
        return Err(AdapterError::TruncatedInput {
            offset: 0,
            needed: u64::from(ACPI_RSDP_V1_LENGTH),
            remaining: usize_to_u64(raw.len())?,
        });
    }

    if &raw[0..8] != RSDP_SIGNATURE.as_slice() {
        return Err(AdapterError::InvalidAcpiRsdpSignature);
    }

    if !acpi_checksum_ok(&raw[0..ACPI_RSDP_V1_LENGTH as usize]) {
        return Err(AdapterError::AcpiLegacyChecksumMismatch);
    }

    let revision = raw[15];
    let mut oem_id = [0u8; 6];
    oem_id.copy_from_slice(&raw[9..15]);
    let rsdt_address = u32::from_le_bytes([raw[16], raw[17], raw[18], raw[19]]);

    let (declared_length, xsdt_address) = if revision == 0 {
        (ACPI_RSDP_V1_LENGTH as usize, None)
    } else if revision == 1 {
        return Err(AdapterError::UnsupportedAcpiRsdpRevision { revision: 1 });
    } else {
        // revision >= 2: extended structure
        if raw.len() < ACPI_RSDP_V2_MIN_LENGTH as usize {
            let remaining = raw
                .len()
                .checked_sub(ACPI_RSDP_V1_LENGTH as usize)
                .ok_or(AdapterError::OffsetOverflow)?;
            return Err(AdapterError::TruncatedInput {
                offset: u64::from(ACPI_RSDP_V1_LENGTH),
                needed: u64::from(ACPI_RSDP_V2_MIN_LENGTH - ACPI_RSDP_V1_LENGTH),
                remaining: usize_to_u64(remaining)?,
            });
        }
        let length = u32::from_le_bytes([raw[20], raw[21], raw[22], raw[23]]);
        if length < ACPI_RSDP_V2_MIN_LENGTH {
            return Err(AdapterError::InvalidAcpiRsdpLength { length });
        }
        let length_usize =
            usize::try_from(length).map_err(|_| AdapterError::InvalidAcpiRsdpLength { length })?;
        if length_usize > raw.len() {
            return Err(AdapterError::InvalidAcpiRsdpLength { length });
        }
        if !acpi_checksum_ok(&raw[0..length_usize]) {
            return Err(AdapterError::AcpiExtendedChecksumMismatch);
        }
        let xsdt = u64::from_le_bytes([
            raw[24], raw[25], raw[26], raw[27], raw[28], raw[29], raw[30], raw[31],
        ]);
        (length_usize, Some(xsdt))
    };

    Ok(AcpiRsdp {
        object_id: AcpiObjectId::new(input.source_object(), 0),
        source_instance: input.source_instance(),
        bytes: &raw[..declared_length],
        revision,
        oem_id,
        rsdt_address,
        xsdt_address,
    })
}

/// Parsed ACPI system description table header (36 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcpiDescriptionHeader {
    signature: AcpiSignature,
    length: u32,
    revision: u8,
    checksum: u8,
    oem_id: [u8; 6],
    oem_table_id: [u8; 8],
    oem_revision: u32,
    creator_id: [u8; 4],
    creator_revision: u32,
}

impl AcpiDescriptionHeader {
    /// Table signature.
    pub const fn signature(&self) -> AcpiSignature {
        self.signature
    }

    /// Declared total table length including this header.
    pub const fn length(&self) -> u32 {
        self.length
    }

    /// Table revision.
    pub const fn revision(&self) -> u8 {
        self.revision
    }

    /// Stored checksum byte.
    pub const fn checksum(&self) -> u8 {
        self.checksum
    }

    /// OEM identifier (6 raw bytes).
    pub const fn oem_id(&self) -> [u8; 6] {
        self.oem_id
    }

    /// OEM table identifier (8 raw bytes).
    pub const fn oem_table_id(&self) -> [u8; 8] {
        self.oem_table_id
    }

    /// OEM revision.
    pub const fn oem_revision(&self) -> u32 {
        self.oem_revision
    }

    /// Creator identifier (4 raw bytes).
    pub const fn creator_id(&self) -> [u8; 4] {
        self.creator_id
    }

    /// Creator revision.
    pub const fn creator_revision(&self) -> u32 {
        self.creator_revision
    }
}

/// Parses the common 36-byte ACPI description header from little-endian bytes.
///
/// Requires at least 36 bytes and `length >= 36`. Does not validate checksum
/// (needs the full table). Does not interpret the body or reject unknown
/// signatures.
pub fn parse_acpi_description_header(bytes: &[u8]) -> Result<AcpiDescriptionHeader> {
    if bytes.len() < ACPI_DESCRIPTION_HEADER_LENGTH as usize {
        return Err(AdapterError::TruncatedInput {
            offset: 0,
            needed: u64::from(ACPI_DESCRIPTION_HEADER_LENGTH),
            remaining: usize_to_u64(bytes.len())?,
        });
    }

    let mut cursor = ByteCursor::new(bytes);
    let sig_bytes = cursor.take(4)?;
    let signature = AcpiSignature::new([sig_bytes[0], sig_bytes[1], sig_bytes[2], sig_bytes[3]]);
    let length = cursor.read_u32_le()?;
    let revision = cursor.read_u8()?;
    let checksum = cursor.read_u8()?;
    let oem_raw = cursor.take(6)?;
    let mut oem_id = [0u8; 6];
    oem_id.copy_from_slice(oem_raw);
    let oem_table_raw = cursor.take(8)?;
    let mut oem_table_id = [0u8; 8];
    oem_table_id.copy_from_slice(oem_table_raw);
    let oem_revision = cursor.read_u32_le()?;
    let creator_raw = cursor.take(4)?;
    let mut creator_id = [0u8; 4];
    creator_id.copy_from_slice(creator_raw);
    let creator_revision = cursor.read_u32_le()?;

    if length < ACPI_DESCRIPTION_HEADER_LENGTH {
        return Err(AdapterError::InvalidAcpiTableLength { address: 0, length });
    }

    Ok(AcpiDescriptionHeader {
        signature,
        length,
        revision,
        checksum,
        oem_id,
        oem_table_id,
        oem_revision,
        creator_id,
        creator_revision,
    })
}

/// Zero-copy validated ACPI system description table envelope.
#[derive(Clone, Copy, Debug)]
pub struct AcpiTableEnvelope<'a> {
    object_id: AcpiObjectId,
    physical_address: u64,
    header: AcpiDescriptionHeader,
    bytes: &'a [u8],
}

impl<'a> AcpiTableEnvelope<'a> {
    /// Discovery object identity for this table.
    pub const fn object_id(&self) -> AcpiObjectId {
        self.object_id
    }

    /// Firmware physical address used to map the table.
    ///
    /// Discovery metadata only — not converted to provenance.
    pub const fn physical_address(&self) -> u64 {
        self.physical_address
    }

    /// Parsed common header.
    pub const fn header(&self) -> &AcpiDescriptionHeader {
        &self.header
    }

    /// Full borrowed table bytes (`header.length` bytes).
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Body bytes after the 36-byte common header.
    pub fn body(&self) -> &'a [u8] {
        // Validated: bytes.len() == header.length >= 36.
        &self.bytes[ACPI_DESCRIPTION_HEADER_LENGTH as usize..]
    }
}

/// Fixed-capacity catalogue of validated ACPI tables discovered from one RSDP.
///
/// `MAX_TABLES` counts only RSDT/XSDT child entries (not RSDP or root).
///
/// Two lifetimes keep RSDP bytes and address-space table borrows distinct
/// without copying RSDP payload bytes.
#[derive(Debug)]
pub struct AcpiTableCatalogue<'rsdp, 'memory, const MAX_TABLES: usize> {
    source_instance: u32,
    catalogue_object: u64,
    rsdp: AcpiRsdp<'rsdp>,
    root_kind: AcpiRootKind,
    root: AcpiTableEnvelope<'memory>,
    tables: [Option<AcpiTableEnvelope<'memory>>; MAX_TABLES],
    table_count: usize,
}

impl<'rsdp, 'memory, const MAX_TABLES: usize> AcpiTableCatalogue<'rsdp, 'memory, MAX_TABLES> {
    /// Source instance of the RSDP input.
    pub const fn source_instance(&self) -> u32 {
        self.source_instance
    }

    /// Opaque catalogue object from the RSDP input.
    pub const fn catalogue_object(&self) -> u64 {
        self.catalogue_object
    }

    /// Validated RSDP envelope.
    pub const fn rsdp(&self) -> &AcpiRsdp<'rsdp> {
        &self.rsdp
    }

    /// Selected root kind.
    pub const fn root_kind(&self) -> AcpiRootKind {
        self.root_kind
    }

    /// Validated root table envelope.
    pub const fn root(&self) -> &AcpiTableEnvelope<'memory> {
        &self.root
    }

    /// Number of child tables catalogued.
    pub const fn table_count(&self) -> usize {
        self.table_count
    }

    /// Iterates child tables in physical RSDT/XSDT entry order.
    pub fn iter_tables(&self) -> impl Clone + FusedIterator<Item = &AcpiTableEnvelope<'memory>> {
        self.tables[..self.table_count]
            .iter()
            .filter_map(|slot| slot.as_ref())
    }

    /// Iterates child tables matching `signature`, preserving catalogue order.
    pub fn tables_with_signature(
        &self,
        signature: AcpiSignature,
    ) -> impl Clone + FusedIterator<Item = &AcpiTableEnvelope<'memory>> {
        self.iter_tables()
            .filter(move |t| t.header().signature() == signature)
    }
}

/// Discovers and validates the ACPI table catalogue reachable from an RSDP.
///
/// Does not follow FADT → DSDT/FACS or any internal table pointers.
/// Child ordinals start at 2 after root ordinal 1.
pub fn discover_acpi_tables<'input, 'memory, A, const MAX_TABLES: usize>(
    rsdp_input: AdapterInput<'input>,
    address_space: &'memory A,
) -> Result<AcpiTableCatalogue<'input, 'memory, MAX_TABLES>>
where
    A: AcpiAddressSpace + ?Sized,
{
    let rsdp = parse_acpi_rsdp(rsdp_input)?;
    let (root_kind, root_phys) = rsdp.selected_root()?;
    let catalogue_object = rsdp.object_id().catalogue_object();
    let source_instance = rsdp.source_instance();

    let root_id = AcpiObjectId::new(catalogue_object, 1);
    let root = map_acpi_table(address_space, root_phys, root_id)?;

    let expected_sig = match root_kind {
        AcpiRootKind::Rsdt => AcpiSignature::RSDT,
        AcpiRootKind::Xsdt => AcpiSignature::XSDT,
    };
    let actual_sig = root.header().signature();
    if actual_sig != expected_sig {
        return Err(AdapterError::UnexpectedAcpiRootSignature {
            expected: expected_sig.bytes(),
            actual: actual_sig.bytes(),
        });
    }

    let entry_width: u8 = match root_kind {
        AcpiRootKind::Rsdt => 4,
        AcpiRootKind::Xsdt => 8,
    };
    let root_length = root.header().length();
    let payload_length = root_length
        .checked_sub(ACPI_DESCRIPTION_HEADER_LENGTH)
        .ok_or(AdapterError::InvalidAcpiTableLength {
            address: root_phys,
            length: root_length,
        })?;

    if payload_length % u32::from(entry_width) != 0 {
        return Err(AdapterError::InvalidAcpiRootPayloadLength {
            payload_length,
            entry_width,
        });
    }

    let entry_count_u32 = payload_length / u32::from(entry_width);
    let entry_count = usize::try_from(entry_count_u32).map_err(|_| AdapterError::OffsetOverflow)?;
    if entry_count == 0 {
        // ACPI requires a FADT; an empty root table cannot satisfy that.
        return Err(AdapterError::MissingAcpiFadt);
    }
    if entry_count > MAX_TABLES {
        return Err(AdapterError::AcpiTableCapacityExceeded);
    }

    let body = root.body();
    let mut tables: [Option<AcpiTableEnvelope<'memory>>; MAX_TABLES] = [None; MAX_TABLES];
    let mut table_count = 0usize;

    for i in 0..entry_count {
        let off = i
            .checked_mul(usize::from(entry_width))
            .ok_or(AdapterError::OffsetOverflow)?;
        let entry_phys = match root_kind {
            AcpiRootKind::Rsdt => {
                let b = &body[off..off + 4];
                u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            AcpiRootKind::Xsdt => {
                let b = &body[off..off + 8];
                u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
            }
        };

        if entry_phys == 0 {
            return Err(AdapterError::ZeroAcpiTableAddress);
        }
        if entry_phys == root_phys {
            return Err(AdapterError::AcpiRootSelfReference {
                address: entry_phys,
            });
        }
        // Duplicate child physical addresses are preserved: each entry receives
        // a distinct ordinal. Semantic arbitration of repeated FADT/SSDT is
        // deferred to a future decoder.

        let ordinal = u32::try_from(i.checked_add(2).ok_or(AdapterError::OffsetOverflow)?)
            .map_err(|_| AdapterError::OffsetOverflow)?;
        let object_id = AcpiObjectId::new(catalogue_object, ordinal);
        let envelope = map_acpi_table(address_space, entry_phys, object_id)?;

        if i == 0 && envelope.header().signature() != AcpiSignature::FADT {
            return Err(AdapterError::AcpiFadtNotFirst {
                actual: envelope.header().signature().bytes(),
            });
        }

        tables[table_count] = Some(envelope);
        table_count += 1;
    }

    if table_count != entry_count {
        // Defensive: loop assigns exactly entry_count slots.
        return Err(AdapterError::InvalidLength);
    }

    Ok(AcpiTableCatalogue {
        source_instance,
        catalogue_object,
        rsdp,
        root_kind,
        root,
        tables,
        table_count,
    })
}

fn map_acpi_table<'a, A: AcpiAddressSpace + ?Sized>(
    address_space: &'a A,
    physical_address: u64,
    object_id: AcpiObjectId,
) -> Result<AcpiTableEnvelope<'a>> {
    if physical_address == 0 {
        return Err(AdapterError::ZeroAcpiTableAddress);
    }

    let header_bytes = map_exact(
        address_space,
        physical_address,
        u64::from(ACPI_DESCRIPTION_HEADER_LENGTH),
    )?;
    let header = parse_acpi_description_header(header_bytes).map_err(|e| match e {
        AdapterError::InvalidAcpiTableLength { length, .. } => {
            AdapterError::InvalidAcpiTableLength {
                address: physical_address,
                length,
            }
        }
        other => other,
    })?;

    let full_length = header.length();
    if full_length < ACPI_DESCRIPTION_HEADER_LENGTH {
        return Err(AdapterError::InvalidAcpiTableLength {
            address: physical_address,
            length: full_length,
        });
    }

    let full_bytes = map_exact(address_space, physical_address, u64::from(full_length))?;

    // Re-parse header from the full mapping (provider must be stable under borrow).
    let header = parse_acpi_description_header(full_bytes).map_err(|e| match e {
        AdapterError::InvalidAcpiTableLength { length, .. } => {
            AdapterError::InvalidAcpiTableLength {
                address: physical_address,
                length,
            }
        }
        other => other,
    })?;

    if header.length() != full_length {
        // Length changed between maps — treat as invalid length at this address.
        return Err(AdapterError::InvalidAcpiTableLength {
            address: physical_address,
            length: header.length(),
        });
    }

    if !acpi_checksum_ok(full_bytes) {
        return Err(AdapterError::AcpiTableChecksumMismatch {
            address: physical_address,
            signature: header.signature().bytes(),
        });
    }

    Ok(AcpiTableEnvelope {
        object_id,
        physical_address,
        header,
        bytes: full_bytes,
    })
}

/// Checked `usize` → `u64` for diagnostic fields (never invents `u64::MAX`).
fn usize_to_u64(value: usize) -> Result<u64> {
    u64::try_from(value).map_err(|_| AdapterError::OffsetOverflow)
}

/// ACPI checksum: sum of all bytes modulo 256 must be zero.
fn acpi_checksum_ok(bytes: &[u8]) -> bool {
    let mut sum: u8 = 0;
    for &b in bytes {
        sum = sum.wrapping_add(b);
    }
    sum == 0
}
