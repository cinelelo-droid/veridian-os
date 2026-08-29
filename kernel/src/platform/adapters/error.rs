//! Explicit, stable adapter and fragment error types.
//!
//! No dynamic strings, paths, pointers, or boxed sources.
//! Compatible with `no_std` (no `std::error::Error`).

use core::fmt;
use crate::platform::PlatformError;

/// Result alias used throughout the adapter crate.
pub type Result<T> = core::result::Result<T, AdapterError>;

/// All errors that adapter parsing, fragment construction, merge, and
/// multi-fragment composition can return.
///
/// Existing discriminants keep stable semantics across P2-R0 / P2-R1 / P2-R2.
/// New variants may be added in later blocks without changing existing ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterError {
    /// A platform-model validation or construction error was propagated.
    Model(PlatformError),

    /// `MAX_NODES` exceeds the number of slots representable by [`crate::platform::adapters::FragmentNodeId`].
    UnsupportedFragmentCapacity,
    /// The fragment node capacity has been exhausted.
    FragmentNodeCapacityExceeded,
    /// The fragment relation capacity has been exhausted.
    FragmentRelationCapacityExceeded,

    /// A fragment id is the reserved invalid sentinel.
    InvalidFragmentId,
    /// A local handle belongs to a different fragment than the receiver.
    ForeignFragmentNodeId,
    /// A local fragment node id has the correct fragment owner but no live slot.
    InvalidFragmentNodeId,

    /// Input ended before the requested number of bytes could be read.
    TruncatedInput {
        /// Cursor offset (bytes from the start of the slice) at the failure.
        offset: u64,
        /// Number of bytes that were required.
        needed: u64,
        /// Number of bytes that remained available.
        remaining: u64,
    },

    /// An offset or length computation overflowed.
    OffsetOverflow,
    /// A length, alignment, or size argument was invalid (e.g. alignment 0).
    InvalidLength,
    /// A firmware/header signature or structure was invalid.
    InvalidHeader,
    /// The input declared an unsupported format version.
    UnsupportedVersion {
        /// Version value found in the input.
        version: u32,
    },
    /// A checksum did not match the expected value.
    ChecksumMismatch,
    /// Bytes were not valid for the expected encoding.
    InvalidEncoding,

    /// Node provenance source/instance does not match the fragment builder.
    ProvenanceMismatch,
    /// An external `SemanticKey` shadows a node already present in this fragment.
    ExternalReferenceShadowsLocalNode,

    /// An exact duplicate fragment relation was supplied.
    DuplicateFragmentRelation,
    /// A singular parent family already has a different authority for this subject.
    MultipleFragmentParents,
    /// A cycle was proven among local hierarchical fragment relations.
    FragmentHierarchyCycle,
    /// The normalized relation is incompatible with the endpoint node kinds.
    IncompatibleFragmentRelation,

    /// Destination graph identity is the reserved invalid sentinel.
    InvalidDestinationGraphId,
    /// Destination graph identity collides with a live base graph identity.
    DestinationGraphIdCollision,
    /// An external fragment endpoint could not be resolved against the composed model.
    UnresolvedExternalReference {
        /// The unresolved semantic key from the fragment relation.
        key: crate::platform::SemanticKey,
    },
    /// A report counter overflowed during checked arithmetic.
    CounterOverflow,

    /// More composition inputs were supplied than `MAX_FRAGMENTS` allows.
    FragmentBatchCapacityExceeded,
    /// The same [`crate::platform::adapters::FragmentId`] appears more than once in a composition batch.
    DuplicateCompositionFragmentId {
        /// Repeated fragment identity.
        fragment_id: crate::platform::adapters::FragmentId,
    },
    /// The same [`crate::platform::adapters::SourceOrderKey`] appears more than once in a composition batch.
    DuplicateSourceOrderKey {
        /// Repeated explicit source order key.
        order: crate::platform::adapters::SourceOrderKey,
    },
    /// Two fragments conflict on the same semantic key under `Reject` policy.
    CrossFragmentNodeConflict {
        /// Conflicting semantic key.
        key: crate::platform::SemanticKey,
        /// Earlier fragment under the deterministic source order.
        winner: crate::platform::adapters::FragmentId,
        /// Later fragment that challenged the winner.
        challenger: crate::platform::adapters::FragmentId,
    },
    /// Two fragments conflict on a singular relation under `Reject` policy.
    CrossFragmentRelationConflict {
        /// Model relation kind of the singular family.
        kind: crate::platform::RelationKind,
        /// Earlier fragment under the deterministic source order.
        winner: crate::platform::adapters::FragmentId,
        /// Later fragment that challenged the winner.
        challenger: crate::platform::adapters::FragmentId,
    },
    /// Remapping endpoints of a fragment relation collapsed both ends onto one node.
    CompositionRelationCollapsedToSelf {
        /// Model relation kind of the collapsed edge.
        kind: crate::platform::RelationKind,
        /// Fragment that emitted the relation.
        fragment_id: crate::platform::adapters::FragmentId,
    },

    // --- P2-R3 firmware envelope errors ---
    /// Parser received an `AdapterInput` with the wrong
    /// [`FirmwareSource`](crate::platform::FirmwareSource).
    UnexpectedInputSource {
        /// Source kind the parser required.
        expected: crate::platform::FirmwareSource,
        /// Source kind present on the input.
        actual: crate::platform::FirmwareSource,
    },
    /// Physical address range is not mapped by the address-space provider.
    UnmappedPhysicalRange {
        /// Requested physical base address.
        address: u64,
        /// Requested length in bytes.
        length: u64,
    },
    /// Provider returned fewer bytes than the requested mapping length.
    TruncatedPhysicalRange {
        /// Requested physical base address.
        address: u64,
        /// Number of bytes required.
        needed: u64,
        /// Number of bytes the provider returned.
        available: u64,
    },
    /// `physical_address + length` is not representable as `u64`.
    PhysicalAddressOverflow,

    /// ACPI RSDP signature is not the exact 8-byte `"RSD PTR "` value.
    InvalidAcpiRsdpSignature,
    /// ACPI RSDP revision is not supported (revision 1 is rejected).
    UnsupportedAcpiRsdpRevision {
        /// Revision byte found in the RSDP.
        revision: u8,
    },
    /// ACPI RSDP extended `Length` field is invalid for the available bytes.
    InvalidAcpiRsdpLength {
        /// Declared length from the extended RSDP.
        length: u32,
    },
    /// Legacy (first 20 bytes) ACPI RSDP checksum failed.
    AcpiLegacyChecksumMismatch,
    /// Extended ACPI RSDP checksum over the declared length failed.
    AcpiExtendedChecksumMismatch,
    /// RSDP selected neither a usable RSDT nor XSDT address.
    MissingAcpiRootTable,

    /// ACPI table physical address was zero.
    ZeroAcpiTableAddress,
    /// ACPI table header `Length` is invalid for a system description table.
    InvalidAcpiTableLength {
        /// Physical address of the table.
        address: u64,
        /// Declared table length.
        length: u32,
    },
    /// Full-table ACPI checksum failed.
    AcpiTableChecksumMismatch {
        /// Physical address of the table.
        address: u64,
        /// Four-byte signature from the table header.
        signature: [u8; 4],
    },
    /// Root table signature was not the expected RSDT or XSDT.
    UnexpectedAcpiRootSignature {
        /// Signature required by the selected root kind.
        expected: [u8; 4],
        /// Signature found in the mapped root table.
        actual: [u8; 4],
    },
    /// Root table payload length is not divisible by the entry width.
    InvalidAcpiRootPayloadLength {
        /// Payload length after the 36-byte common header.
        payload_length: u32,
        /// Entry width in bytes (4 for RSDT, 8 for XSDT).
        entry_width: u8,
    },
    /// Root table has no entries; FADT is required as the first entry.
    MissingAcpiFadt,
    /// First root entry is not the FADT (binary signature `FACP`).
    AcpiFadtNotFirst {
        /// Four-byte signature found in the first entry.
        actual: [u8; 4],
    },
    /// A root entry points at the root table's own physical address.
    AcpiRootSelfReference {
        /// Physical address of the self-reference.
        address: u64,
    },
    /// Root entry count exceeds the catalogue `MAX_TABLES` capacity.
    AcpiTableCapacityExceeded,

    /// Flattened DTB magic number is not `0xD00DFEED`.
    InvalidDtbMagic {
        /// Magic value found in the header.
        found: u32,
    },
    /// DTB version / last-compatible-version pair is unsupported.
    UnsupportedDtbVersion {
        /// Header `version` field.
        version: u32,
        /// Header `last_comp_version` field.
        last_compatible: u32,
    },
    /// DTB `totalsize` is invalid relative to the header or input length.
    InvalidDtbTotalSize {
        /// Declared total size.
        total_size: u32,
    },
    /// A DTB block range falls outside `totalsize`.
    ///
    /// Stable `block` identifiers: `1` = memory reservations, `2` = structure,
    /// `3` = strings.
    DtbBlockOutOfBounds {
        /// Block identifier (see variant docs).
        block: u8,
        /// Block offset from the start of the blob.
        offset: u32,
        /// Block size in bytes (0 when size is unknown, e.g. reservations).
        size: u32,
    },
    /// A DTB block offset violates required alignment.
    ///
    /// Stable `block` identifiers emitted for misalignment: `1` = memory
    /// reservations, `2` = structure. The strings block is not required to be
    /// 4-byte aligned by the Devicetree Specification; `3` is reserved and is
    /// not emitted for alignment failures.
    DtbBlockMisaligned {
        /// Block identifier (see variant docs).
        block: u8,
        /// Misaligned offset.
        offset: u32,
        /// Required alignment in bytes.
        alignment: u8,
    },
    /// DTB block ordering constraints were violated.
    DtbBlockOrderInvalid,
    /// Memory reservation list lacks a zero/zero terminator before structure.
    MissingDtbReservationTerminator,
    /// A non-terminator memory reservation entry is invalid.
    InvalidDtbReservation {
        /// Reservation base address.
        address: u64,
        /// Reservation size.
        size: u64,
    },
    /// Two memory reservations overlap.
    OverlappingDtbReservations {
        /// Base address of the first overlapping reservation.
        first_address: u64,
        /// Base address of the second overlapping reservation.
        second_address: u64,
    },
    /// Structure block contains an unknown or invalid token.
    InvalidDtbToken {
        /// Absolute blob offset of the token.
        byte_offset: u64,
        /// Token value read.
        token: u32,
    },
    /// `FDT_PROP` appeared outside an open node.
    DtbPropertyOutsideNode {
        /// Absolute blob offset of the property token.
        byte_offset: u64,
    },
    /// `FDT_PROP` appeared after a subnode of the current node (properties must
    /// precede subnodes within a node).
    DtbPropertyAfterSubnode {
        /// Absolute blob offset of the property token.
        byte_offset: u64,
        /// Nesting depth of the current open node.
        depth: u32,
    },
    /// A structure token other than `FDT_END` appeared after the root node was closed.
    DtbTokenAfterRoot {
        /// Absolute blob offset of the token.
        byte_offset: u64,
        /// Token value read.
        token: u32,
    },
    /// `FDT_END_NODE` appeared with depth already zero.
    DtbEndNodeUnderflow {
        /// Absolute blob offset of the end-node token.
        byte_offset: u64,
    },
    /// A second root `FDT_BEGIN_NODE` was encountered.
    DtbSecondRootNode {
        /// Absolute blob offset of the second root.
        byte_offset: u64,
    },
    /// Root node name is not the empty string.
    InvalidDtbRootName,
    /// Structure ended while nodes remained open.
    DtbUnclosedNodes {
        /// Depth remaining when the structure ended.
        depth: u32,
    },
    /// Structure block ended without an `FDT_END` token.
    MissingDtbEndToken,
    /// Bytes remain in the structure block after `FDT_END`.
    TrailingDtbStructureData {
        /// Absolute blob offset of the trailing data.
        byte_offset: u64,
    },
    /// Node depth counter overflowed.
    DtbDepthOverflow,
    /// Property name offset falls outside the strings block.
    DtbStringOffsetOutOfRange {
        /// `nameoff` value from the property.
        name_offset: u32,
    },
    /// Strings block entry has no NUL terminator before the block end.
    UnterminatedDtbString {
        /// Offset of the string within the strings block.
        name_offset: u32,
    },
    /// Alignment padding after a node name or property value contained a non-zero byte.
    NonZeroDtbPadding {
        /// Absolute blob offset of the non-zero padding byte.
        byte_offset: u64,
    },
    /// A NUL-terminated string in the input was not terminated before the end.
    UnterminatedInputString {
        /// Cursor offset where the unterminated string began.
        offset: u64,
    },

    // --- P2-R4 semantic source-object registry errors ---
    /// A semantic source-object id is the reserved invalid sentinel (`0`).
    InvalidSemanticSourceObjectId,
    /// The semantic source-object registry capacity has been exhausted.
    SemanticSourceObjectCapacityExceeded,
    /// A non-zero semantic source-object id is not present in the registry.
    UnknownSemanticSourceObject {
        /// Unknown dense source-object id value.
        id: u64,
    },

    // --- P2-R4 ACPI semantic decoder errors ---
    /// Semantic decoding was requested for an unsupported architecture class.
    UnsupportedSemanticArchitecture {
        /// Architecture class that is not accepted by the semantic decoder.
        architecture: crate::platform::attributes::ArchitectureClass,
    },
    /// No MADT (`APIC`) table was present in the catalogue.
    MissingAcpiMadt,
    /// More than one MADT (`APIC`) table was present in the catalogue.
    DuplicateAcpiMadt,
    /// More than one SRAT table was present in the catalogue.
    DuplicateAcpiSrat,
    /// A recognized MADT CPU structure does not match the expected architecture.
    AcpiCpuArchitectureMismatch {
        /// Architecture required by the decoder configuration.
        expected: crate::platform::attributes::ArchitectureClass,
        /// MADT structure type that caused the mismatch.
        structure_type: u8,
    },
    /// Two MADT CPU candidates share the same architecture and hardware id.
    DuplicateAcpiCpuHardwareId {
        /// Architecture of the conflicting CPUs.
        architecture: crate::platform::attributes::ArchitectureClass,
        /// Conflicting hardware identity.
        hardware_id: u64,
    },
    /// Two MADT CPU candidates share the same affinity locator identity.
    ///
    /// Distinct from `DuplicateAcpiCpuHardwareId`: hardware IDs may differ
    /// while the SRAT matching key (APIC id, x2APIC id, or ACPI Processor UID)
    /// is duplicated, which would make affinity resolution ambiguous.
    DuplicateAcpiCpuAffinityLocator {
        /// MADT structure type of the conflicting candidates.
        structure_type: u8,
        /// Duplicated affinity identifier (APIC id, x2APIC id, or UID).
        identifier: u64,
    },
    /// No enabled/present CPU candidate matches the configured boot hardware id.
    BootCpuNotFound {
        /// Boot CPU hardware identity that was required.
        hardware_id: u64,
    },
    /// An enabled SRAT CPU affinity entry could not be resolved to a CPU candidate.
    UnresolvedAcpiCpuAffinity {
        /// SRAT affinity structure type.
        structure_type: u8,
        /// Identifier used to locate the target CPU (APIC id, x2APIC id, or UID).
        identifier: u64,
    },

    // --- P2-R4 Device Tree semantic decoder errors ---
    /// DTB semantic node record capacity was exhausted.
    DtbSemanticNodeCapacityExceeded,
    /// A recognized semantic property appeared more than once on a node.
    DuplicateDtbSemanticProperty {
        /// Absolute blob offset of the node.
        node_offset: u64,
        /// Property that was duplicated.
        property: crate::platform::adapters::dtb_semantic::DtbSemanticPropertyKind,
    },
    /// A recognized string property was not a single NUL-terminated string.
    InvalidDtbSemanticString {
        /// Absolute blob offset of the node.
        node_offset: u64,
        /// Property that failed string validation.
        property: crate::platform::adapters::dtb_semantic::DtbSemanticPropertyKind,
    },
    /// A `status` property value is not supported.
    UnsupportedDtbStatus {
        /// Absolute blob offset of the node.
        node_offset: u64,
    },
    /// Cell count is not supported (must be 1 or 2 for addresses; 0 allowed only for `/cpus` size-cells).
    UnsupportedDtbCellCount {
        /// Unsupported cell count value.
        count: u32,
    },
    /// Root node is missing an explicit `#address-cells` property.
    MissingDtbRootAddressCells,
    /// Root node is missing an explicit `#size-cells` property.
    MissingDtbRootSizeCells,
    /// No `/cpus` child of the root was found.
    MissingDtbCpusNode,
    /// More than one `/cpus` child of the root was found.
    DuplicateDtbCpusNode,
    /// `/cpus` is not available (status not okay).
    DtbCpusNodeUnavailable,
    /// `/cpus` is missing an explicit `#address-cells` property.
    MissingDtbCpusAddressCells,
    /// `/cpus` is missing an explicit `#size-cells` property.
    MissingDtbCpusSizeCells,
    /// `/cpus` `#address-cells` is present but invalid.
    InvalidDtbCpusAddressCells {
        /// Observed invalid value.
        value: u32,
    },
    /// `/cpus` `#size-cells` is present but not zero.
    InvalidDtbCpusSizeCells {
        /// Observed invalid value.
        value: u32,
    },
    /// A CPU node is missing `device_type`.
    MissingDtbCpuDeviceType {
        /// Absolute blob offset of the CPU node.
        node_offset: u64,
    },
    /// A CPU node has a non-`cpu` `device_type`.
    InvalidDtbCpuDeviceType {
        /// Absolute blob offset of the CPU node.
        node_offset: u64,
    },
    /// A CPU node is missing `reg`.
    MissingDtbCpuReg {
        /// Absolute blob offset of the CPU node.
        node_offset: u64,
    },
    /// A CPU node `reg` length is not a multiple of the entry width.
    InvalidDtbCpuRegLength {
        /// Absolute blob offset of the CPU node.
        node_offset: u64,
        /// Observed property length.
        length: u32,
        /// Expected entry width in bytes.
        entry_width: u32,
    },
    /// Two DT CPU candidates share the same hardware id.
    DuplicateDtbCpuHardwareId {
        /// Conflicting hardware identity.
        hardware_id: u64,
    },
    /// No structural memory node was found under the root.
    MissingDtbMemoryNode,
    /// A memory node is missing `device_type`.
    MissingDtbMemoryDeviceType {
        /// Absolute blob offset of the memory node.
        node_offset: u64,
    },
    /// A memory node has a non-`memory` `device_type`.
    InvalidDtbMemoryDeviceType {
        /// Absolute blob offset of the memory node.
        node_offset: u64,
    },
    /// A memory node is missing `reg`.
    MissingDtbMemoryReg {
        /// Absolute blob offset of the memory node.
        node_offset: u64,
    },
    /// A memory node `reg` length is invalid for the root cell counts.
    InvalidDtbMemoryRegLength {
        /// Absolute blob offset of the memory node.
        node_offset: u64,
        /// Observed property length.
        length: u32,
        /// Expected entry width in bytes.
        entry_width: u32,
    },
    /// A memory `reg` entry has zero length.
    ZeroLengthDtbMemoryRange {
        /// Absolute blob offset of the memory node.
        node_offset: u64,
        /// Base address of the zero-length range.
        base: u64,
    },
    /// A memory `reg` entry overflows `u64` address space.
    DtbMemoryRangeOverflow {
        /// Absolute blob offset of the memory node.
        node_offset: u64,
        /// Base address of the overflowing range.
        base: u64,
        /// Length of the overflowing range.
        length: u64,
    },

    // --- P2-R5 interrupt-domain / timer semantic errors ---
    /// A semantic domain id, timer id, or scope computation overflowed.
    SemanticIdentifierOverflow,
    /// Interrupt-domain candidate array capacity was exhausted.
    InterruptDomainCandidateCapacityExceeded,
    /// Timer candidate array capacity was exhausted.
    TimerCandidateCapacityExceeded,
    /// Two interrupt-domain candidates share a semantic key with different payload.
    ConflictingInterruptDomainCandidate {
        /// Conflicting domain identity.
        domain_id: u32,
        /// Conflicting domain class.
        class: crate::platform::attributes::InterruptDomainClass,
    },
    /// Two timer candidates share a semantic key with different payload.
    ConflictingTimerCandidate {
        /// Conflicting timer identity.
        timer_id: u32,
        /// Conflicting timer scope.
        scope: u32,
    },
    /// A recognized MADT interrupt controller structure mismatches architecture.
    AcpiInterruptArchitectureMismatch {
        /// Architecture required by the decoder configuration.
        expected: crate::platform::attributes::ArchitectureClass,
        /// MADT structure type that caused the mismatch.
        structure_type: u8,
    },
    /// Duplicate I/O APIC id within MADT.
    DuplicateAcpiIoApicId {
        /// Duplicated I/O APIC identifier.
        id: u8,
    },
    /// Duplicate I/O APIC physical address within MADT.
    DuplicateAcpiIoApicAddress {
        /// Duplicated physical address.
        address: u32,
    },
    /// AArch64 Foundational mode requires exactly one GICD; none found.
    MissingAcpiGicDistributor,
    /// More than one GICD structure was present in MADT.
    DuplicateAcpiGicDistributor,
    /// More than one GTDT table was present in the catalogue.
    DuplicateAcpiGtdt,
    /// More than one HPET table shared the same sequence number.
    DuplicateAcpiHpetSequence {
        /// Duplicated HPET sequence.
        sequence: u8,
    },
    /// GTDT/HPET present under an architecture that does not accept it.
    AcpiTimerArchitectureMismatch {
        /// Architecture required by the decoder configuration.
        expected: crate::platform::attributes::ArchitectureClass,
        /// Four-byte table signature that caused the mismatch.
        signature: [u8; 4],
    },
    /// GTDT timer flags used reserved bits.
    InvalidAcpiTimerFlags {
        /// Timer semantic id associated with the flags.
        timer_id: u32,
        /// Observed flags value.
        flags: u32,
    },
    /// Device Tree interrupt/timer Foundational mode is not supported for this arch.
    UnsupportedDtbInterruptTimerArchitecture {
        /// Architecture that cannot use foundational DT interrupt/timer decoding.
        architecture: crate::platform::attributes::ArchitectureClass,
    },
    /// No GIC interrupt-controller node was found under DT Foundational AArch64.
    MissingDtbGicController,
    /// More than one GIC interrupt-controller node was found.
    DuplicateDtbGicController,
    /// No Arm architected timer is required; this signals a duplicate when present.
    DuplicateDtbArchitectedTimer,
    /// A boolean DT property had a non-empty value.
    InvalidDtbBooleanProperty {
        /// Absolute blob offset of the node.
        node_offset: u64,
        /// Property that failed boolean validation.
        property: crate::platform::adapters::dtb_semantic::DtbSemanticPropertyKind,
    },
    /// A `compatible` string list was malformed.
    InvalidDtbCompatibleList {
        /// Absolute blob offset of the node.
        node_offset: u64,
    },
    /// An unsupported DT interrupt encoding was encountered.
    ///
    /// When `interrupts-extended` is present it has DTSpec precedence over
    /// `interrupts`; R5C rejects it rather than falling back.
    UnsupportedDtbInterruptEncoding {
        /// Absolute blob offset of the node that owns the encoding.
        node_offset: u64,
        /// Which unsupported encoding was observed.
        encoding: crate::platform::adapters::dtb_semantic::DtbInterruptEncodingKind,
    },
    /// Timer `interrupt-names` were invalid or inconsistent with interrupts.
    InvalidDtbTimerInterruptNames {
        /// Absolute blob offset of the timer node.
        node_offset: u64,
    },
    /// A phandle property value was zero or otherwise invalid.
    InvalidDtbPhandleValue {
        /// Absolute blob offset of the node.
        node_offset: u64,
        /// Property that carried the invalid phandle.
        property: crate::platform::adapters::dtb_semantic::DtbSemanticPropertyKind,
        /// Decoded numeric value (typically `0`).
        value: u32,
    },
    /// A node declared both `phandle` and `linux,phandle` with different values.
    ConflictingDtbNodePhandles {
        /// Absolute blob offset of the node.
        node_offset: u64,
        /// Value of `phandle`.
        phandle: u32,
        /// Value of `linux,phandle`.
        linux_phandle: u32,
    },
    /// The same effective phandle value was claimed by two nodes.
    DuplicateDtbPhandle {
        /// Conflicting phandle value.
        phandle: u32,
        /// Absolute blob offset of the first claimant.
        first_node_offset: u64,
        /// Absolute blob offset of the second claimant.
        second_node_offset: u64,
    },
    /// A phandle reference could not be resolved to any node.
    UnresolvedDtbPhandle {
        /// Unresolved phandle value.
        phandle: u32,
    },
    /// An `interrupt-map` nexus was found on the interrupt-parent path.
    ///
    /// R5C does not implement interrupt nexus translation.
    UnsupportedDtbInterruptNexus {
        /// Absolute blob offset of the nexus node.
        node_offset: u64,
    },
    /// No effective interrupt parent / controller could be resolved for a node.
    MissingDtbInterruptParent {
        /// Absolute blob offset of the interrupt-generating node.
        node_offset: u64,
    },
    /// Interrupt-parent resolution re-entered a previously visited node.
    DtbInterruptParentCycle {
        /// Absolute blob offset of a node on the cycle.
        node_offset: u64,
    },
    /// The timer's effective interrupt parent is not the selected GIC controller.
    DtbTimerInterruptParentMismatch {
        /// Absolute blob offset of the timer node.
        timer_node_offset: u64,
        /// Absolute blob offset of the expected (selected) GIC.
        expected_controller_offset: u64,
        /// Absolute blob offset of the controller actually resolved.
        actual_controller_offset: u64,
    },
    /// A GIC node has an invalid `#interrupt-cells` for its GIC class.
    ///
    /// `gic_kind`: `2` = GICv2, `3` = GICv3.
    InvalidDtbGicInterruptCells {
        /// Absolute blob offset of the GIC node.
        node_offset: u64,
        /// GIC class identifier (`2` = GICv2, `3` = GICv3).
        gic_kind: u8,
        /// Observed `#interrupt-cells` value.
        value: u32,
    },
    /// An Arm architected timer interrupt entry has an invalid type cell.
    InvalidDtbArmTimerInterruptType {
        /// Absolute blob offset of the timer node.
        node_offset: u64,
        /// Zero-based interrupt entry index.
        entry_index: u32,
        /// Observed interrupt type cell.
        interrupt_type: u32,
    },
    /// An Arm architected timer interrupt entry has an invalid number cell.
    InvalidDtbArmTimerInterruptNumber {
        /// Absolute blob offset of the timer node.
        node_offset: u64,
        /// Zero-based interrupt entry index.
        entry_index: u32,
        /// Observed interrupt number cell.
        interrupt_number: u32,
    },
    /// An Arm architected timer interrupt entry has invalid flags.
    InvalidDtbArmTimerInterruptFlags {
        /// Absolute blob offset of the timer node.
        node_offset: u64,
        /// Zero-based interrupt entry index.
        entry_index: u32,
        /// Observed flags cell.
        flags: u32,
    },
    /// A non-zero PPI partition cell was present (unsupported in R5C).
    UnsupportedDtbPpiPartition {
        /// Absolute blob offset of the timer node.
        node_offset: u64,
        /// Zero-based interrupt entry index.
        entry_index: u32,
        /// Partition cell value (also used as the phandle-like fourth cell).
        phandle: u32,
    },
    /// The `interrupts` property length is inconsistent with entry width.
    InvalidDtbArmTimerInterruptLength {
        /// Absolute blob offset of the timer node.
        node_offset: u64,
        /// Observed byte length of `interrupts`.
        length: u32,
        /// Expected width of one interrupt specifier entry in bytes.
        entry_width: u32,
    },
    /// A RISC-V CPU is missing its `riscv,cpu-intc` child.
    MissingDtbRiscvCpuInterruptController {
        /// Absolute blob offset of the CPU node.
        cpu_node_offset: u64,
    },
    /// A RISC-V CPU has more than one `riscv,cpu-intc` child.
    DuplicateDtbRiscvCpuInterruptController {
        /// Absolute blob offset of the CPU node.
        cpu_node_offset: u64,
    },
    /// A RISC-V CPU node encodes multiple harts in one `reg` entry list.
    UnsupportedDtbRiscvMultiHartCpuNode {
        /// Absolute blob offset of the CPU node.
        node_offset: u64,
    },
    /// `/cpus` is missing required `timebase-frequency` under RISC-V Foundational.
    MissingDtbRiscvTimebaseFrequency,
    /// `/cpus` `timebase-frequency` is zero or invalid.
    InvalidDtbRiscvTimebaseFrequency,

    // --- P2-R6 PCI host / IOMMU / DMA topology errors ---
    /// IOMMU authority map capacity was exhausted.
    IommuAuthorityCapacityExceeded,
    /// Two authority descriptors share the same physical locator.
    DuplicateIommuAuthorityLocator {
        /// Duplicated physical locator.
        locator: crate::platform::adapters::pci_dma::IommuPhysicalLocator,
    },
    /// Two authority descriptors share the same unit id.
    DuplicateIommuAuthorityUnitId {
        /// Duplicated unit identity.
        unit_id: u32,
    },
    /// Firmware referenced an IOMMU locator with no authority descriptor.
    MissingIommuSemanticAuthority {
        /// Locator that lacked authority.
        locator: crate::platform::adapters::pci_dma::IommuPhysicalLocator,
    },
    /// An IOMMU semantic descriptor failed validation (base, widths, mask).
    InvalidIommuSemanticDescriptor,
    /// Authority descriptor disagrees with firmware-observed capability evidence.
    IommuAuthorityMismatch {
        /// Locator of the mismatched unit.
        locator: crate::platform::adapters::pci_dma::IommuPhysicalLocator,
        /// Field that disagreed.
        field: crate::platform::adapters::pci_dma::IommuAuthorityField,
    },
    /// Two IOMMU candidates share a unit id with different payloads.
    ConflictingIommuCandidate {
        /// Conflicting unit identity.
        unit_id: u32,
    },
    /// Two IOMMU candidates claim the same physical locator incompatibly.
    IommuLocatorConflict {
        /// Conflicting physical locator.
        locator: crate::platform::adapters::pci_dma::IommuPhysicalLocator,
    },
    /// PCI host candidate capacity was exhausted.
    PciHostCandidateCapacityExceeded,
    /// IOMMU candidate capacity was exhausted.
    IommuCandidateCapacityExceeded,
    /// DMA mapping candidate capacity was exhausted.
    DmaMappingCandidateCapacityExceeded,
    /// IORT node / topology-record capacity was exhausted.
    ///
    /// Bound by the caller-configured `MAX_DMA_MAPPINGS` (maximum topology
    /// records/mappings decoded in R6).
    IortNodeCapacityExceeded,
    /// DMAR remapping-structure / DRHD staging capacity was exhausted.
    ///
    /// Bound by the caller-configured `MAX_DMA_MAPPINGS` (maximum topology
    /// records/mappings decoded in R6).
    DmarStructureCapacityExceeded,
    /// IVRS device-entry staging capacity was exhausted.
    ///
    /// Bound by the caller-configured `MAX_DMA_MAPPINGS` (maximum topology
    /// records/mappings decoded in R6).
    IvrsEntryCapacityExceeded,
    /// Device Tree phandle index capacity was exhausted.
    DtbPhandleCapacityExceeded,
    /// Two PCI host candidates share a semantic key with different payloads.
    ConflictingPciHostCandidate {
        /// PCI segment / domain.
        segment: u16,
        /// Conflicting bus identity.
        bus_id: u32,
    },
    /// Two MCFG/DT allocations claim the same host identity with different apertures.
    ConflictingPciHostConfiguration {
        /// PCI segment / domain.
        segment: u16,
        /// Bus range start.
        bus_start: u8,
        /// Bus range end.
        bus_end: u8,
    },
    /// PCI bus range is invalid (`start > end` or out of range).
    InvalidPciBusRange {
        /// PCI segment / domain associated with the range (0 when not applicable).
        segment: u16,
        /// Observed start bus.
        start: u8,
        /// Observed end bus.
        end: u8,
    },
    /// PCI config aperture size or base+size overflowed.
    PciConfigRangeOverflow,
    /// Two PCI bus ranges on the same segment overlap.
    OverlappingPciBusRanges {
        /// PCI segment with overlapping ranges.
        segment: u16,
    },
    /// Two PCI config windows overlap in physical address space.
    OverlappingPciConfigWindows,

    /// More than one MCFG table was present in the catalogue.
    DuplicateAcpiMcfg,
    /// MCFG table body length is invalid.
    InvalidAcpiMcfgLength,
    /// MCFG reserved fields are non-zero.
    InvalidAcpiMcfgReserved,
    /// One MCFG allocation structure is invalid.
    InvalidAcpiMcfgAllocation {
        /// Zero-based allocation ordinal within the table.
        ordinal: u32,
    },
    /// More than one IORT table was present in the catalogue.
    DuplicateAcpiIort,
    /// More than one DMAR table was present in the catalogue.
    DuplicateAcpiDmar,
    /// More than one IVRS table was present in the catalogue.
    DuplicateAcpiIvrs,
    /// Both DMAR and IVRS are present under X86_64 (conflicting IOMMU authorities).
    ConflictingAcpiIommuAuthorities,
    /// An ACPI IOMMU table is present under an architecture that does not accept it.
    AcpiIommuArchitectureMismatch {
        /// Architecture required by the decoder configuration.
        expected: crate::platform::attributes::ArchitectureClass,
        /// Four-byte table signature that caused the mismatch.
        signature: [u8; 4],
    },
    /// IORT node offset / length / count envelope is invalid.
    InvalidAcpiIortEnvelope,
    /// IORT node structure is invalid.
    InvalidAcpiIortNode {
        /// Byte offset of the node within the table.
        byte_offset: u32,
    },
    /// IORT ID mapping is invalid or out of bounds.
    InvalidAcpiIortIdMapping {
        /// Byte offset of the mapping within the table.
        byte_offset: u32,
    },
    /// IORT mapping output reference is invalid or forms a cycle.
    InvalidAcpiIortOutputReference {
        /// Byte offset of the mapping within the table.
        byte_offset: u32,
        /// Output reference value.
        output_reference: u32,
    },
    /// IORT ID mappings for a host RID are ambiguous (overlapping coverage).
    AmbiguousAcpiIortRidMapping {
        /// RID that matched more than one mapping.
        rid: u16,
    },
    /// DMAR remapping structure envelope is invalid.
    InvalidAcpiDmarEnvelope,
    /// One DMAR remapping structure is invalid.
    InvalidAcpiDmarStructure {
        /// Byte offset of the structure within the table.
        byte_offset: u32,
    },
    /// One DMAR device scope is invalid.
    InvalidAcpiDmarDeviceScope {
        /// Byte offset of the scope within the table.
        byte_offset: u32,
    },
    /// IVRS structure envelope is invalid.
    InvalidAcpiIvrsEnvelope,
    /// One IVRS structure is invalid.
    InvalidAcpiIvrsStructure {
        /// Byte offset of the structure within the table.
        byte_offset: u32,
    },
    /// One IVRS device entry is invalid.
    InvalidAcpiIvrsDeviceEntry {
        /// Byte offset of the entry within the table.
        byte_offset: u32,
    },

    /// Device Tree PCI domain policy could not resolve a domain.
    MissingDtbPciDomain {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree PCI host is missing `#address-cells`.
    MissingDtbPciAddressCells {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree PCI host is missing `#size-cells`.
    MissingDtbPciSizeCells {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree PCI host is missing `bus-range`.
    MissingDtbPciBusRange {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree `bus-range` is invalid.
    InvalidDtbPciBusRange {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
        /// Observed start value.
        start: u32,
        /// Observed end value.
        end: u32,
    },
    /// Device Tree `linux,pci-domain` is invalid.
    InvalidDtbPciDomain {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
        /// Observed domain value.
        domain: u32,
    },
    /// Device Tree PCI config `reg` is missing or invalid.
    InvalidDtbPciConfigReg {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree PCI host is missing required `ranges`.
    MissingDtbPciRanges {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree PCI `ranges` property is malformed.
    InvalidDtbPciRanges {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree `dma-ranges` property is malformed.
    InvalidDtbDmaRanges {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree PCI host carries unsupported generic `iommus`.
    UnsupportedDtbPciIommusProperty {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree `iommu-map-mask` is invalid.
    InvalidDtbIommuMapMask {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
        /// Observed mask value.
        mask: u32,
    },
    /// Device Tree `iommu-map` is malformed.
    InvalidDtbIommuMap {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree `iommu-map` is ambiguous for a RID after masking.
    AmbiguousDtbIommuMap {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
        /// RID that matched more than one tuple.
        rid: u16,
    },
    /// A Device Tree IOMMU node is present under a non-AArch64 architecture.
    DtbIommuArchitectureMismatch {
        /// Architecture required by the decoder configuration.
        expected: crate::platform::attributes::ArchitectureClass,
    },
    /// Device Tree SMMUv3 node is missing or has invalid `reg`.
    InvalidDtbIommuReg {
        /// Absolute blob offset of the IOMMU node.
        node_offset: u64,
    },
    /// Device Tree IOMMU node is missing `#iommu-cells`.
    MissingDtbIommuCells {
        /// Absolute blob offset of the IOMMU node.
        node_offset: u64,
    },
    /// Device Tree IOMMU node has invalid `#iommu-cells`.
    InvalidDtbIommuCells {
        /// Absolute blob offset of the IOMMU node.
        node_offset: u64,
        /// Observed cell count.
        value: u32,
    },

    // --- P2-R7 PCI enumeration errors ---
    /// PCI BDF location is outside the valid device/function range.
    InvalidPciLocation {
        /// PCI segment group.
        segment: u16,
        /// Bus number.
        bus: u8,
        /// Device number (invalid when > 31).
        device: u8,
        /// Function number (invalid when > 7).
        function: u8,
    },
    /// Configuration offset/length is outside the layout-bounded space.
    InvalidPciConfigOffset {
        /// Requested starting offset.
        offset: u16,
        /// Requested length in bytes (`0` when only the offset was checked).
        length: u16,
        /// Layout that bounds the configuration space.
        layout: crate::platform::adapters::pci_dma::PciConfigLayout,
    },
    /// Typed multi-byte configuration read was not naturally aligned.
    MisalignedPciConfigRead {
        /// Offending offset.
        offset: u16,
        /// Access width in bytes (`2` or `4`).
        width: u8,
    },
    /// Configuration header changed between progressive reads of one function.
    PciConfigSnapshotChanged {
        /// Function whose header was re-checked.
        location: crate::platform::adapters::pci_config::PciLocation,
    },
    /// Present function reported Vendor ID zero (invalid).
    InvalidPciVendorId {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Observed vendor id (always zero for this variant).
        vendor_id: u16,
    },
    /// Interrupt pin was outside the architected INTA..INTD range.
    InvalidPciInterruptPin {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Observed pin value.
        pin: u8,
    },
    /// Bridge header type and class code disagree.
    PciBridgeHeaderClassMismatch {
        /// Bridge function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Observed header type low bits.
        header_type: u8,
        /// Observed base class.
        base_class: u8,
        /// Observed subclass.
        subclass: u8,
    },
    /// Bridge primary bus number does not match the bus currently being scanned.
    PciBridgePrimaryBusMismatch {
        /// Bridge function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Expected primary bus (current scan bus).
        expected: u8,
        /// Observed primary bus register.
        observed: u8,
    },
    /// Bridge bus number triple is internally inconsistent.
    InvalidPciBridgeBusRange {
        /// Bridge function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Observed primary bus.
        primary: u8,
        /// Observed secondary bus.
        secondary: u8,
        /// Observed subordinate bus.
        subordinate: u8,
    },
    /// Bridge secondary/subordinate buses fall outside the host bus range.
    PciBridgeBusOutsideHost {
        /// Bridge function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Observed secondary bus.
        secondary: u8,
        /// Observed subordinate bus.
        subordinate: u8,
        /// Host bus range start.
        host_start: u8,
        /// Host bus range end.
        host_end: u8,
    },
    /// Two bridges claim the same secondary fabric bus with different parents.
    ///
    /// Retained for diagnostic compatibility; new enumeration paths prefer
    /// [`AdapterError::ConflictingPciBridgeBusClaim`].
    PciBusMultipleParents {
        /// PCI segment.
        segment: u16,
        /// Contested fabric bus number.
        bus: u8,
        /// First observed parent bus number.
        first_parent: u8,
        /// Second observed parent bus number.
        second_parent: u8,
    },
    /// Incompatible bridge claims for the same secondary fabric bus.
    ///
    /// Both claims carry a real bridge BDF and parent fabric bus. Absence of a
    /// bridge (root fabric bus) is never fabricated as `00:00.0` / parent `0`.
    ConflictingPciBridgeBusClaim {
        /// PCI segment.
        segment: u16,
        /// Contested secondary fabric bus number.
        bus: u8,
        /// First bridge that claimed the secondary bus.
        first_bridge: crate::platform::adapters::pci_config::PciLocation,
        /// Second bridge that claimed the secondary bus.
        second_bridge: crate::platform::adapters::pci_config::PciLocation,
        /// Parent fabric bus of the first claim.
        first_parent: u8,
        /// Parent fabric bus of the second claim.
        second_parent: u8,
    },
    /// Bridge secondary bus would introduce a cycle in the fabric hierarchy.
    ///
    /// Used when a secondary points at the current bus, an ancestor, or the
    /// root fabric bus without a bridge authority (no fabricated BDF).
    PciBridgeBusCycle {
        /// PCI segment.
        segment: u16,
        /// Bus involved in the cycle.
        bus: u8,
    },
    /// BAR encoding uses a reserved or unsupported type field.
    UnsupportedPciBarEncoding {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Logical BAR index.
        index: u8,
        /// Raw 32-bit BAR register value.
        raw: u32,
    },
    /// 64-bit memory BAR consumed the final BAR slot without a high dword.
    TruncatedPci64BitBar {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Logical BAR index of the low dword.
        index: u8,
    },
    /// Capability pointer is out of the standard linked-list window or unaligned.
    InvalidPciCapabilityPointer {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Offending pointer byte.
        pointer: u8,
    },
    /// Capability linked list revisits a previously seen pointer.
    PciCapabilityCycle {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Pointer that closed the cycle.
        pointer: u8,
    },
    /// Capability entry referenced by a non-zero pointer has ID zero.
    InvalidPciCapabilityId {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Capability entry offset.
        offset: u16,
        /// Observed capability ID (zero).
        capability_id: u8,
    },
    /// More PCI hosts were selected than `MAX_HOSTS` allows.
    PciEnumerationHostCapacityExceeded,
    /// More fabric buses were discovered than `MAX_BUSES` allows.
    PciEnumerationBusCapacityExceeded,
    /// More present functions were discovered than `MAX_FUNCTIONS` allows.
    PciEnumerationFunctionCapacityExceeded,
    /// More assigned BAR objects were collected than `MAX_BAR_OBJECTS` allows.
    PciBarEvidenceCapacityExceeded,
    /// More capability objects were collected than `MAX_CAPABILITY_OBJECTS` allows.
    PciCapabilityEvidenceCapacityExceeded,
    /// The same BDF was observed with conflicting header evidence.
    ConflictingPciFunctionSnapshot {
        /// Conflicting function location.
        location: crate::platform::adapters::pci_config::PciLocation,
    },
    /// The same fabric bus was observed with conflicting hierarchy evidence.
    ConflictingPciBusSnapshot {
        /// PCI segment.
        segment: u16,
        /// Fabric bus number.
        bus: u8,
    },
    /// The same BAR index was observed with conflicting evidence.
    ConflictingPciBarSnapshot {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Logical BAR index.
        index: u8,
    },
    /// The same capability offset was observed with conflicting evidence.
    ConflictingPciCapabilitySnapshot {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Capability entry offset.
        offset: u16,
    },
    /// Fabric bus id is not in the PCI fabric namespace or is malformed.
    InvalidPciFabricBusId {
        /// Observed bus identity.
        bus_id: u32,
    },

    // --- P2-R8 per-device PCI IOMMU routing and extended capabilities ---
    /// PCI device staging capacity was exceeded while collecting routes.
    PciDeviceRoutingCapacityExceeded,
    /// More than one PCI host matches a device BDF.
    AmbiguousPciHostForDevice {
        /// Device location under contention.
        location: crate::platform::adapters::pci_config::PciLocation,
    },
    /// Base graph and resolved route disagree on the managing IOMMU unit.
    ConflictingPciDeviceIommuRoute {
        /// Device location under contention.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Unit already present on the base graph.
        existing_unit_id: u32,
        /// Unit produced by the current resolver.
        resolved_unit_id: u32,
    },
    /// Routing fragment source identity does not match the raw R6 source.
    PciRoutingSourceMismatch,
    /// A required firmware evidence origin is missing from the R6 source map.
    MissingPciRoutingEvidence {
        /// Origin that could not be resolved.
        origin: crate::platform::adapters::semantic::SemanticSourceObjectOrigin,
    },
    /// Source-map binding exists but the R6 fragment has no matching FirmwareNode.
    PciRoutingEvidenceNodeMissing {
        /// Dense source-object identity that was expected.
        source_object: u64,
    },
    /// Relation-only route references a device key absent from the base graph.
    PciRoutingExternalDeviceMissing {
        /// Device location expected in the base graph.
        location: crate::platform::adapters::pci_config::PciLocation,
    },
    /// Relation-only route references an IOMMU unit absent from the base graph.
    PciRoutingExternalIommuMissing {
        /// IOMMU unit identity expected in the base graph.
        unit_id: u32,
    },
    /// Relation-only route evidence is not present as a FirmwareNode on the base graph.
    ///
    /// Evidence must exist on the composed R6 base; presence only in the original
    /// R6 fragment is not sufficient.
    PciRoutingEvidenceNotPresentInBase {
        /// Firmware source of the missing evidence node.
        source: crate::platform::FirmwareSource,
        /// Source instance of the missing evidence node.
        source_instance: u32,
        /// Dense source-object identity of the missing evidence node.
        source_object: u64,
    },
    /// An external routing endpoint key matches more than one base-graph node.
    PciRoutingExternalEndpointAmbiguous {
        /// Ambiguous semantic key.
        key: crate::platform::SemanticKey,
    },
    /// IORT mappings are ambiguous for a single device RID.
    AmbiguousIortDeviceMapping {
        /// PCI segment of the device.
        segment: u16,
        /// PCI requester ID.
        requester_id: u16,
    },
    /// IORT route target is unsupported or incomplete for per-device emission.
    UnsupportedIortDeviceRoute {
        /// PCI segment of the device.
        segment: u16,
        /// PCI requester ID.
        requester_id: u16,
    },
    /// IORT output references form a cycle while resolving a device RID.
    IortDeviceRouteCycle {
        /// PCI segment of the device.
        segment: u16,
        /// PCI requester ID.
        requester_id: u16,
    },
    /// More than one DMAR DRHD with INCLUDE_PCI_ALL claims a segment.
    MultipleDmarIncludeAllUnits {
        /// PCI segment under contention.
        segment: u16,
    },
    /// PCI extended-capability evidence capacity was exceeded.
    PciExtendedCapabilityEvidenceCapacityExceeded,
    /// Extended capability next pointer is invalid for ECAM space.
    InvalidPciExtendedCapabilityPointer {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Offending next/current pointer.
        pointer: u16,
    },
    /// Extended capability linked list contains a cycle.
    PciExtendedCapabilityCycle {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Pointer that re-entered a visited dword.
        pointer: u16,
    },
    /// Extended capability ID is invalid at a referenced entry.
    InvalidPciExtendedCapabilityId {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Capability entry offset.
        offset: u16,
        /// Observed capability ID.
        capability_id: u16,
    },
    /// SR-IOV NumVFs exceeds TotalVFs.
    InvalidPciSriovVfCount {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Observed NumVFs.
        num_vfs: u16,
        /// Observed TotalVFs.
        total_vfs: u16,
    },
    /// Resizable BAR entry is malformed or truncated.
    InvalidPciResizableBarEntry {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Capability base offset.
        capability_offset: u16,
        /// BAR index within the capability.
        bar_index: u8,
    },
    /// Conflicting Resizable BAR evidence for the same BAR index.
    ConflictingPciResizableBarEntry {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// BAR index under contention.
        bar_index: u8,
    },
    /// Extended capability snapshot recheck observed a field change.
    ConflictingPciExtendedCapabilitySnapshot {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Capability entry offset.
        offset: u16,
    },
    /// DMAR PCI path hop is invalid or cannot be resolved against enumeration.
    InvalidDmarPciPath {
        /// PCI segment of the path.
        segment: u16,
        /// Start bus of the path.
        start_bus: u8,
    },
    /// IVRS device range ownership is malformed or overlapping.
    InvalidIvrsDeviceRange {
        /// PCI segment of the IVHD unit.
        segment: u16,
        /// Range start requester ID when known.
        start_requester_id: u16,
    },

    // --- P2-R9 PCI MSI/MSI-X routing authority ---
    /// MSI domain authority map capacity was exhausted.
    MsiDomainAuthorityCapacityExceeded,
    /// Two MSI authority descriptors claim the same physical locator.
    DuplicateMsiDomainAuthorityLocator {
        /// Conflicting locator.
        locator: crate::platform::adapters::pci_msi::MsiDomainPhysicalLocator,
    },
    /// Two MSI authority descriptors claim the same domain id.
    DuplicateMsiDomainAuthorityId {
        /// Conflicting domain id.
        domain_id: u32,
    },
    /// Required MSI domain authority is missing for a physical locator.
    MissingMsiDomainSemanticAuthority {
        /// Locator that has no authority descriptor.
        locator: crate::platform::adapters::pci_msi::MsiDomainPhysicalLocator,
    },
    /// MSI domain semantic descriptor fields are invalid (zero base / namespace).
    InvalidMsiDomainSemanticDescriptor,
    /// Destination source-object map capacity is below the prepared map length.
    SemanticSourceObjectSeedCapacityExceeded,
    /// MSI-capable PCI device candidate capacity was exhausted.
    PciMsiDeviceCapacityExceeded,
    /// MSI controller candidate capacity was exhausted.
    MsiControllerCandidateCapacityExceeded,
    /// MSI routing candidate capacity was exhausted.
    MsiRoutingCandidateCapacityExceeded,
    /// MSI InterruptDomainNode emission capacity was exhausted.
    MsiDomainNodeCapacityExceeded,
    /// MSI evidence source-object capacity was exhausted.
    MsiEvidenceObjectCapacityExceeded,
    /// Prepared semantic output source identity does not match the MSI decoder input.
    PciMsiPreparedSourceMismatch,
    /// IORT MSI mappings are ambiguous for a device RID.
    AmbiguousIortMsiMapping {
        /// PCI segment of the device.
        segment: u16,
        /// PCI requester ID.
        requester_id: u16,
    },
    /// IORT ITS Group structure is invalid.
    InvalidIortItsGroup {
        /// Byte offset of the ITS Group node within the IORT table.
        node_offset: u32,
    },
    /// MADT GIC ITS entry required by an ITS Group is missing.
    MissingMadtGicIts {
        /// GIC ITS ID that was not found.
        its_id: u32,
    },
    /// Two MADT GIC ITS entries share the same ITS ID.
    DuplicateMadtGicItsId {
        /// Conflicting ITS ID.
        its_id: u32,
    },
    /// Two MADT GIC ITS entries share the same physical base.
    DuplicateMadtGicItsBase {
        /// Conflicting register base.
        register_base: u64,
    },
    /// IORT MSI route target is unsupported for foundational emission.
    UnsupportedIortMsiRoute {
        /// PCI segment of the device.
        segment: u16,
        /// PCI requester ID.
        requester_id: u16,
    },
    /// Device Tree `msi-map-mask` carries bits outside the 16-bit RID space.
    InvalidDtbMsiMapMask {
        /// Absolute blob offset of the host node.
        node_offset: u64,
    },
    /// Device Tree `msi-parent` encoding is invalid for the selected controller.
    InvalidDtbMsiParentEncoding {
        /// Absolute blob offset of the node carrying `msi-parent`.
        node_offset: u64,
    },
    /// Device Tree `msi-map` and `msi-parent` resolve to different controllers.
    ConflictingDtbMsiAuthorities {
        /// Absolute blob offset of the PCI host node.
        node_offset: u64,
    },
    /// Device Tree MSI controller is missing the `msi-controller` property.
    MissingDtbMsiController {
        /// Absolute blob offset of the node.
        node_offset: u64,
    },
    /// Device Tree `msi-controller` property is malformed (must be empty).
    InvalidDtbMsiControllerProperty {
        /// Absolute blob offset of the node.
        node_offset: u64,
    },
    /// Device Tree MSI controller is missing `#msi-cells`.
    MissingDtbMsiCells {
        /// Absolute blob offset of the node.
        node_offset: u64,
    },
    /// Device Tree `#msi-cells` value is not valid for the controller binding.
    InvalidDtbMsiCells {
        /// Absolute blob offset of the node.
        node_offset: u64,
        /// Observed cell count.
        value: u32,
    },
    /// Device Tree MSI controller `reg` is missing, multi-aperture, or zero base.
    InvalidDtbMsiControllerReg {
        /// Absolute blob offset of the node.
        node_offset: u64,
    },
    /// IORT PCI Root Complex segment field does not fit in `u16`.
    InvalidIortPciSegment {
        /// Raw 32-bit segment field value.
        value: u32,
    },
    /// Device Tree MSI specifier uses more cells than foundational R9 supports.
    UnsupportedDtbMsiSpecifierCells {
        /// Absolute blob offset of the host/controller node.
        node_offset: u64,
        /// Observed `#msi-cells` value.
        cells: u32,
    },
    /// Raw DT PCI host has no matching R6 BusNode on the prepared base graph.
    PciMsiPreparedHostMissing {
        /// Absolute blob offset of the host node.
        node_offset: u64,
    },
    /// More than one base-graph PCI host matches the DT host identity.
    AmbiguousPciMsiPreparedHost {
        /// PCI segment / domain.
        segment: u16,
        /// Inclusive bus range start.
        bus_start: u8,
        /// Inclusive bus range end.
        bus_end: u8,
    },
    /// DT raw host layout does not match the prepared R6 PCI host layout.
    PciMsiPreparedHostLayoutMismatch {
        /// Absolute blob offset of the DT host node.
        node_offset: u64,
        /// Layout implied by the raw DT compatible string.
        expected: crate::platform::adapters::pci_dma::PciConfigLayout,
        /// Layout decoded from the prepared R6 host `bus_id`.
        observed: crate::platform::adapters::pci_dma::PciConfigLayout,
    },
    /// DT host provenance source-instance does not match the decoder envelope.
    PciMsiPreparedHostSourceMismatch {
        /// Absolute blob offset of the DT host node.
        node_offset: u64,
        /// Envelope source instance expected by the decoder.
        expected_source_instance: u32,
        /// Provenance source instance observed on the R6 host.
        observed_source_instance: u32,
    },
    /// Two Device Tree MSI controllers share the same physical locator.
    DuplicateDtbMsiControllerLocator {
        /// Shared register base.
        register_base: u64,
        /// First controller node offset.
        first_node_offset: u64,
        /// Second controller node offset.
        second_node_offset: u64,
    },
    /// A single source assigned two different MSI domains to one PCI device.
    ConflictingPciMsiRoute {
        /// Device location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// First MSI domain id.
        first_domain_id: u32,
        /// Second MSI domain id.
        second_domain_id: u32,
    },
    /// Cross-source composition assigned incompatible MSI domains to one device.
    CrossSourcePciMsiRouteConflict {
        /// Device location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// First MSI domain id.
        first_domain_id: u32,
        /// Second MSI domain id.
        second_domain_id: u32,
    },
}

impl From<PlatformError> for AdapterError {
    fn from(value: PlatformError) -> Self {
        AdapterError::Model(value)
    }
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AdapterError::Model(e) => write!(f, "platform model error: {e}"),
            AdapterError::UnsupportedFragmentCapacity => {
                write!(
                    f,
                    "fragment node capacity is not representable by FragmentNodeId"
                )
            }
            AdapterError::FragmentNodeCapacityExceeded => {
                write!(f, "fragment node capacity exceeded")
            }
            AdapterError::FragmentRelationCapacityExceeded => {
                write!(f, "fragment relation capacity exceeded")
            }
            AdapterError::InvalidFragmentId => write!(f, "invalid fragment id"),
            AdapterError::ForeignFragmentNodeId => {
                write!(f, "fragment node id belongs to a different fragment")
            }
            AdapterError::InvalidFragmentNodeId => write!(f, "invalid fragment node id"),
            AdapterError::TruncatedInput {
                offset,
                needed,
                remaining,
            } => write!(
                f,
                "truncated input at offset {offset}: needed {needed} bytes, {remaining} remaining"
            ),
            AdapterError::OffsetOverflow => write!(f, "offset or length arithmetic overflow"),
            AdapterError::InvalidLength => write!(f, "invalid length or alignment"),
            AdapterError::InvalidHeader => write!(f, "invalid header"),
            AdapterError::UnsupportedVersion { version } => {
                write!(f, "unsupported version {version}")
            }
            AdapterError::ChecksumMismatch => write!(f, "checksum mismatch"),
            AdapterError::InvalidEncoding => write!(f, "invalid encoding"),
            AdapterError::ProvenanceMismatch => {
                write!(f, "provenance mismatch with fragment source")
            }
            AdapterError::ExternalReferenceShadowsLocalNode => {
                write!(f, "external reference shadows a local fragment node")
            }
            AdapterError::DuplicateFragmentRelation => write!(f, "duplicate fragment relation"),
            AdapterError::MultipleFragmentParents => {
                write!(
                    f,
                    "multiple parents forbidden for singular fragment relation"
                )
            }
            AdapterError::FragmentHierarchyCycle => {
                write!(f, "local hierarchical cycle in fragment")
            }
            AdapterError::IncompatibleFragmentRelation => {
                write!(f, "incompatible fragment relation")
            }
            AdapterError::InvalidDestinationGraphId => {
                write!(f, "invalid destination graph id")
            }
            AdapterError::DestinationGraphIdCollision => {
                write!(f, "destination graph id collides with base graph id")
            }
            AdapterError::UnresolvedExternalReference { key } => {
                write!(f, "unresolved external reference: {key:?}")
            }
            AdapterError::CounterOverflow => {
                write!(f, "report counter arithmetic overflow")
            }
            AdapterError::FragmentBatchCapacityExceeded => {
                write!(f, "fragment composition batch capacity exceeded")
            }
            AdapterError::DuplicateCompositionFragmentId { fragment_id } => {
                write!(f, "duplicate composition fragment id: {fragment_id:?}")
            }
            AdapterError::DuplicateSourceOrderKey { order } => {
                write!(f, "duplicate composition source order key: {order:?}")
            }
            AdapterError::CrossFragmentNodeConflict {
                key,
                winner,
                challenger,
            } => write!(
                f,
                "cross-fragment node conflict on {key:?}: winner {winner:?}, challenger {challenger:?}"
            ),
            AdapterError::CrossFragmentRelationConflict {
                kind,
                winner,
                challenger,
            } => write!(
                f,
                "cross-fragment relation conflict on {kind:?}: winner {winner:?}, challenger {challenger:?}"
            ),
            AdapterError::CompositionRelationCollapsedToSelf { kind, fragment_id } => {
                write!(
                    f,
                    "composition relation {kind:?} from fragment {fragment_id:?} collapsed to a self-edge"
                )
            }
            AdapterError::UnexpectedInputSource { expected, actual } => {
                write!(
                    f,
                    "unexpected input source: expected {:?}, got {:?}",
                    expected, actual
                )
            }
            AdapterError::UnmappedPhysicalRange { address, length } => {
                write!(f, "unmapped physical range at {address:#x} length {length}")
            }
            AdapterError::TruncatedPhysicalRange {
                address,
                needed,
                available,
            } => write!(
                f,
                "truncated physical range at {address:#x}: needed {needed}, available {available}"
            ),
            AdapterError::PhysicalAddressOverflow => {
                write!(f, "physical address range overflow")
            }
            AdapterError::InvalidAcpiRsdpSignature => {
                write!(f, "invalid ACPI RSDP signature")
            }
            AdapterError::UnsupportedAcpiRsdpRevision { revision } => {
                write!(f, "unsupported ACPI RSDP revision {revision}")
            }
            AdapterError::InvalidAcpiRsdpLength { length } => {
                write!(f, "invalid ACPI RSDP length {length}")
            }
            AdapterError::AcpiLegacyChecksumMismatch => {
                write!(f, "ACPI RSDP legacy checksum mismatch")
            }
            AdapterError::AcpiExtendedChecksumMismatch => {
                write!(f, "ACPI RSDP extended checksum mismatch")
            }
            AdapterError::MissingAcpiRootTable => {
                write!(f, "ACPI RSDP has no usable root table address")
            }
            AdapterError::ZeroAcpiTableAddress => {
                write!(f, "ACPI table physical address is zero")
            }
            AdapterError::InvalidAcpiTableLength { address, length } => {
                write!(
                    f,
                    "invalid ACPI table length {length} at physical address {address:#x}"
                )
            }
            AdapterError::AcpiTableChecksumMismatch { address, signature } => {
                write!(
                    f,
                    "ACPI table checksum mismatch at {address:#x} signature {:?}",
                    core::str::from_utf8(signature).unwrap_or("????")
                )
            }
            AdapterError::UnexpectedAcpiRootSignature { expected, actual } => {
                write!(
                    f,
                    "unexpected ACPI root signature: expected {:?}, got {:?}",
                    core::str::from_utf8(expected).unwrap_or("????"),
                    core::str::from_utf8(actual).unwrap_or("????")
                )
            }
            AdapterError::InvalidAcpiRootPayloadLength {
                payload_length,
                entry_width,
            } => write!(
                f,
                "invalid ACPI root payload length {payload_length} for entry width {entry_width}"
            ),
            AdapterError::MissingAcpiFadt => {
                write!(f, "ACPI root table has no FADT entry")
            }
            AdapterError::AcpiFadtNotFirst { actual } => write!(
                f,
                "ACPI first root entry is not FADT (FACP), got {:?}",
                core::str::from_utf8(actual).unwrap_or("????")
            ),
            AdapterError::AcpiRootSelfReference { address } => {
                write!(f, "ACPI root table self-reference at {address:#x}")
            }
            AdapterError::AcpiTableCapacityExceeded => {
                write!(f, "ACPI table catalogue capacity exceeded")
            }
            AdapterError::InvalidDtbMagic { found } => {
                write!(f, "invalid DTB magic {found:#010x}")
            }
            AdapterError::UnsupportedDtbVersion {
                version,
                last_compatible,
            } => write!(
                f,
                "unsupported DTB version {version} last_compatible {last_compatible}"
            ),
            AdapterError::InvalidDtbTotalSize { total_size } => {
                write!(f, "invalid DTB total size {total_size}")
            }
            AdapterError::DtbBlockOutOfBounds {
                block,
                offset,
                size,
            } => write!(
                f,
                "DTB block {block} out of bounds at offset {offset} size {size}"
            ),
            AdapterError::DtbBlockMisaligned {
                block,
                offset,
                alignment,
            } => write!(
                f,
                "DTB block {block} misaligned at offset {offset} (need align {alignment})"
            ),
            AdapterError::DtbBlockOrderInvalid => {
                write!(f, "DTB block order invalid")
            }
            AdapterError::MissingDtbReservationTerminator => {
                write!(f, "missing DTB memory reservation terminator")
            }
            AdapterError::InvalidDtbReservation { address, size } => {
                write!(
                    f,
                    "invalid DTB memory reservation at {address:#x} size {size}"
                )
            }
            AdapterError::OverlappingDtbReservations {
                first_address,
                second_address,
            } => write!(
                f,
                "overlapping DTB reservations at {first_address:#x} and {second_address:#x}"
            ),
            AdapterError::InvalidDtbToken { byte_offset, token } => {
                write!(f, "invalid DTB token {token} at offset {byte_offset}")
            }
            AdapterError::DtbPropertyOutsideNode { byte_offset } => {
                write!(f, "DTB property outside node at offset {byte_offset}")
            }
            AdapterError::DtbPropertyAfterSubnode { byte_offset, depth } => {
                write!(
                    f,
                    "DTB property after subnode at offset {byte_offset} depth {depth}"
                )
            }
            AdapterError::DtbTokenAfterRoot { byte_offset, token } => {
                write!(
                    f,
                    "DTB token {token} after closed root at offset {byte_offset}"
                )
            }
            AdapterError::DtbEndNodeUnderflow { byte_offset } => {
                write!(f, "DTB end-node underflow at offset {byte_offset}")
            }
            AdapterError::DtbSecondRootNode { byte_offset } => {
                write!(f, "second DTB root node at offset {byte_offset}")
            }
            AdapterError::InvalidDtbRootName => {
                write!(f, "invalid DTB root node name")
            }
            AdapterError::DtbUnclosedNodes { depth } => {
                write!(f, "DTB structure ended with {depth} unclosed node(s)")
            }
            AdapterError::MissingDtbEndToken => {
                write!(f, "missing DTB FDT_END token")
            }
            AdapterError::TrailingDtbStructureData { byte_offset } => {
                write!(f, "trailing DTB structure data at offset {byte_offset}")
            }
            AdapterError::DtbDepthOverflow => {
                write!(f, "DTB node depth overflow")
            }
            AdapterError::DtbStringOffsetOutOfRange { name_offset } => {
                write!(f, "DTB string offset {name_offset} out of range")
            }
            AdapterError::UnterminatedDtbString { name_offset } => {
                write!(f, "unterminated DTB string at name offset {name_offset}")
            }
            AdapterError::NonZeroDtbPadding { byte_offset } => {
                write!(f, "non-zero DTB padding at offset {byte_offset}")
            }
            AdapterError::UnterminatedInputString { offset } => {
                write!(f, "unterminated input string at offset {offset}")
            }
            AdapterError::InvalidSemanticSourceObjectId => {
                write!(f, "invalid semantic source-object id")
            }
            AdapterError::SemanticSourceObjectCapacityExceeded => {
                write!(f, "semantic source-object registry capacity exceeded")
            }
            AdapterError::UnknownSemanticSourceObject { id } => {
                write!(f, "unknown semantic source-object id {id}")
            }
            AdapterError::UnsupportedSemanticArchitecture { architecture } => {
                write!(f, "unsupported semantic architecture: {architecture:?}")
            }
            AdapterError::MissingAcpiMadt => write!(f, "missing ACPI MADT table"),
            AdapterError::DuplicateAcpiMadt => write!(f, "duplicate ACPI MADT tables"),
            AdapterError::DuplicateAcpiSrat => write!(f, "duplicate ACPI SRAT tables"),
            AdapterError::AcpiCpuArchitectureMismatch {
                expected,
                structure_type,
            } => write!(
                f,
                "ACPI CPU architecture mismatch: expected {expected:?}, structure type {structure_type}"
            ),
            AdapterError::DuplicateAcpiCpuHardwareId {
                architecture,
                hardware_id,
            } => write!(
                f,
                "duplicate ACPI CPU hardware id {hardware_id:#x} for {architecture:?}"
            ),
            AdapterError::DuplicateAcpiCpuAffinityLocator {
                structure_type,
                identifier,
            } => write!(
                f,
                "duplicate ACPI CPU affinity locator: MADT structure type {structure_type:#x}, identifier {identifier:#x}"
            ),
            AdapterError::BootCpuNotFound { hardware_id } => {
                write!(f, "boot CPU hardware id {hardware_id:#x} not found")
            }
            AdapterError::UnresolvedAcpiCpuAffinity {
                structure_type,
                identifier,
            } => write!(
                f,
                "unresolved ACPI CPU affinity structure {structure_type} identifier {identifier:#x}"
            ),
            AdapterError::DtbSemanticNodeCapacityExceeded => {
                write!(f, "DTB semantic node capacity exceeded")
            }
            AdapterError::DuplicateDtbSemanticProperty {
                node_offset,
                property,
            } => write!(
                f,
                "duplicate DTB semantic property {property:?} at node offset {node_offset}"
            ),
            AdapterError::InvalidDtbSemanticString {
                node_offset,
                property,
            } => write!(
                f,
                "invalid DTB semantic string for {property:?} at node offset {node_offset}"
            ),
            AdapterError::UnsupportedDtbStatus { node_offset } => {
                write!(f, "unsupported DTB status at node offset {node_offset}")
            }
            AdapterError::UnsupportedDtbCellCount { count } => {
                write!(f, "unsupported DTB cell count {count}")
            }
            AdapterError::MissingDtbRootAddressCells => {
                write!(f, "missing DTB root #address-cells")
            }
            AdapterError::MissingDtbRootSizeCells => {
                write!(f, "missing DTB root #size-cells")
            }
            AdapterError::MissingDtbCpusNode => write!(f, "missing DTB /cpus node"),
            AdapterError::DuplicateDtbCpusNode => write!(f, "duplicate DTB /cpus node"),
            AdapterError::DtbCpusNodeUnavailable => write!(f, "DTB /cpus node unavailable"),
            AdapterError::MissingDtbCpusAddressCells => {
                write!(f, "missing DTB /cpus #address-cells")
            }
            AdapterError::MissingDtbCpusSizeCells => {
                write!(f, "missing DTB /cpus #size-cells")
            }
            AdapterError::InvalidDtbCpusAddressCells { value } => {
                write!(f, "invalid DTB /cpus #address-cells {value}")
            }
            AdapterError::InvalidDtbCpusSizeCells { value } => {
                write!(f, "invalid DTB /cpus #size-cells {value}")
            }
            AdapterError::MissingDtbCpuDeviceType { node_offset } => {
                write!(f, "missing DTB cpu device_type at offset {node_offset}")
            }
            AdapterError::InvalidDtbCpuDeviceType { node_offset } => {
                write!(f, "invalid DTB cpu device_type at offset {node_offset}")
            }
            AdapterError::MissingDtbCpuReg { node_offset } => {
                write!(f, "missing DTB cpu reg at offset {node_offset}")
            }
            AdapterError::InvalidDtbCpuRegLength {
                node_offset,
                length,
                entry_width,
            } => write!(
                f,
                "invalid DTB cpu reg length {length} (entry width {entry_width}) at offset {node_offset}"
            ),
            AdapterError::DuplicateDtbCpuHardwareId { hardware_id } => {
                write!(f, "duplicate DTB CPU hardware id {hardware_id:#x}")
            }
            AdapterError::MissingDtbMemoryNode => write!(f, "missing DTB memory node"),
            AdapterError::MissingDtbMemoryDeviceType { node_offset } => {
                write!(f, "missing DTB memory device_type at offset {node_offset}")
            }
            AdapterError::InvalidDtbMemoryDeviceType { node_offset } => {
                write!(f, "invalid DTB memory device_type at offset {node_offset}")
            }
            AdapterError::MissingDtbMemoryReg { node_offset } => {
                write!(f, "missing DTB memory reg at offset {node_offset}")
            }
            AdapterError::InvalidDtbMemoryRegLength {
                node_offset,
                length,
                entry_width,
            } => write!(
                f,
                "invalid DTB memory reg length {length} (entry width {entry_width}) at offset {node_offset}"
            ),
            AdapterError::ZeroLengthDtbMemoryRange { node_offset, base } => {
                write!(
                    f,
                    "zero-length DTB memory range at offset {node_offset} base {base:#x}"
                )
            }
            AdapterError::DtbMemoryRangeOverflow {
                node_offset,
                base,
                length,
            } => write!(
                f,
                "DTB memory range overflow at offset {node_offset} base {base:#x} length {length:#x}"
            ),
            AdapterError::SemanticIdentifierOverflow => {
                write!(f, "semantic identifier or scope overflow")
            }
            AdapterError::InterruptDomainCandidateCapacityExceeded => {
                write!(f, "interrupt-domain candidate capacity exceeded")
            }
            AdapterError::TimerCandidateCapacityExceeded => {
                write!(f, "timer candidate capacity exceeded")
            }
            AdapterError::ConflictingInterruptDomainCandidate { domain_id, class } => write!(
                f,
                "conflicting interrupt-domain candidate id {domain_id:#x} class {class:?}"
            ),
            AdapterError::ConflictingTimerCandidate { timer_id, scope } => write!(
                f,
                "conflicting timer candidate id {timer_id:#x} scope {scope}"
            ),
            AdapterError::AcpiInterruptArchitectureMismatch {
                expected,
                structure_type,
            } => write!(
                f,
                "ACPI interrupt architecture mismatch: expected {expected:?}, structure type {structure_type:#x}"
            ),
            AdapterError::DuplicateAcpiIoApicId { id } => {
                write!(f, "duplicate ACPI I/O APIC id {id}")
            }
            AdapterError::DuplicateAcpiIoApicAddress { address } => {
                write!(f, "duplicate ACPI I/O APIC address {address:#x}")
            }
            AdapterError::MissingAcpiGicDistributor => {
                write!(f, "missing ACPI GIC distributor structure")
            }
            AdapterError::DuplicateAcpiGicDistributor => {
                write!(f, "duplicate ACPI GIC distributor structures")
            }
            AdapterError::DuplicateAcpiGtdt => write!(f, "duplicate ACPI GTDT tables"),
            AdapterError::DuplicateAcpiHpetSequence { sequence } => {
                write!(f, "duplicate ACPI HPET sequence {sequence}")
            }
            AdapterError::AcpiTimerArchitectureMismatch {
                expected,
                signature,
            } => write!(
                f,
                "ACPI timer architecture mismatch: expected {expected:?}, signature {:?}",
                core::str::from_utf8(signature).unwrap_or("????")
            ),
            AdapterError::InvalidAcpiTimerFlags { timer_id, flags } => {
                write!(
                    f,
                    "invalid ACPI timer flags {flags:#x} for timer id {timer_id:#x}"
                )
            }
            AdapterError::UnsupportedDtbInterruptTimerArchitecture { architecture } => write!(
                f,
                "unsupported DTB interrupt/timer architecture: {architecture:?}"
            ),
            AdapterError::MissingDtbGicController => {
                write!(f, "missing DTB GIC interrupt controller")
            }
            AdapterError::DuplicateDtbGicController => {
                write!(f, "duplicate DTB GIC interrupt controllers")
            }
            AdapterError::DuplicateDtbArchitectedTimer => {
                write!(f, "duplicate DTB architected timer nodes")
            }
            AdapterError::InvalidDtbBooleanProperty {
                node_offset,
                property,
            } => write!(
                f,
                "invalid DTB boolean property {property:?} at node offset {node_offset}"
            ),
            AdapterError::InvalidDtbCompatibleList { node_offset } => {
                write!(
                    f,
                    "invalid DTB compatible list at node offset {node_offset}"
                )
            }
            AdapterError::UnsupportedDtbInterruptEncoding {
                node_offset,
                encoding,
            } => write!(
                f,
                "unsupported DTB interrupt encoding {encoding:?} at node offset {node_offset}"
            ),
            AdapterError::InvalidDtbTimerInterruptNames { node_offset } => {
                write!(
                    f,
                    "invalid DTB timer interrupt-names at node offset {node_offset}"
                )
            }
            AdapterError::InvalidDtbPhandleValue {
                node_offset,
                property,
                value,
            } => write!(
                f,
                "invalid DTB phandle value {value:#x} for {property:?} at node offset {node_offset}"
            ),
            AdapterError::ConflictingDtbNodePhandles {
                node_offset,
                phandle,
                linux_phandle,
            } => write!(
                f,
                "conflicting DTB phandle ({phandle:#x}) and linux,phandle ({linux_phandle:#x}) at node offset {node_offset}"
            ),
            AdapterError::DuplicateDtbPhandle {
                phandle,
                first_node_offset,
                second_node_offset,
            } => write!(
                f,
                "duplicate DTB phandle {phandle:#x} at offsets {first_node_offset} and {second_node_offset}"
            ),
            AdapterError::UnresolvedDtbPhandle { phandle } => {
                write!(f, "unresolved DTB phandle {phandle:#x}")
            }
            AdapterError::UnsupportedDtbInterruptNexus { node_offset } => write!(
                f,
                "unsupported DTB interrupt nexus (interrupt-map) at node offset {node_offset}"
            ),
            AdapterError::MissingDtbInterruptParent { node_offset } => write!(
                f,
                "missing DTB interrupt parent for node at offset {node_offset}"
            ),
            AdapterError::DtbInterruptParentCycle { node_offset } => write!(
                f,
                "DTB interrupt-parent cycle involving node at offset {node_offset}"
            ),
            AdapterError::DtbTimerInterruptParentMismatch {
                timer_node_offset,
                expected_controller_offset,
                actual_controller_offset,
            } => write!(
                f,
                "DTB timer interrupt parent mismatch at timer {timer_node_offset}: expected controller {expected_controller_offset}, got {actual_controller_offset}"
            ),
            AdapterError::InvalidDtbGicInterruptCells {
                node_offset,
                gic_kind,
                value,
            } => write!(
                f,
                "invalid DTB GIC#interrupt-cells {value} for gic_kind {gic_kind} at node offset {node_offset}"
            ),
            AdapterError::InvalidDtbArmTimerInterruptType {
                node_offset,
                entry_index,
                interrupt_type,
            } => write!(
                f,
                "invalid DTB Arm timer interrupt type {interrupt_type} at entry {entry_index}, node offset {node_offset}"
            ),
            AdapterError::InvalidDtbArmTimerInterruptNumber {
                node_offset,
                entry_index,
                interrupt_number,
            } => write!(
                f,
                "invalid DTB Arm timer interrupt number {interrupt_number} at entry {entry_index}, node offset {node_offset}"
            ),
            AdapterError::InvalidDtbArmTimerInterruptFlags {
                node_offset,
                entry_index,
                flags,
            } => write!(
                f,
                "invalid DTB Arm timer interrupt flags {flags:#x} at entry {entry_index}, node offset {node_offset}"
            ),
            AdapterError::UnsupportedDtbPpiPartition {
                node_offset,
                entry_index,
                phandle,
            } => write!(
                f,
                "unsupported DTB PPI partition {phandle:#x} at entry {entry_index}, node offset {node_offset}"
            ),
            AdapterError::InvalidDtbArmTimerInterruptLength {
                node_offset,
                length,
                entry_width,
            } => write!(
                f,
                "invalid DTB Arm timer interrupts length {length} (entry width {entry_width}) at node offset {node_offset}"
            ),
            AdapterError::MissingDtbRiscvCpuInterruptController { cpu_node_offset } => write!(
                f,
                "missing DTB riscv,cpu-intc under CPU at offset {cpu_node_offset}"
            ),
            AdapterError::DuplicateDtbRiscvCpuInterruptController { cpu_node_offset } => write!(
                f,
                "duplicate DTB riscv,cpu-intc under CPU at offset {cpu_node_offset}"
            ),
            AdapterError::UnsupportedDtbRiscvMultiHartCpuNode { node_offset } => write!(
                f,
                "unsupported multi-hart DTB CPU node at offset {node_offset}"
            ),
            AdapterError::MissingDtbRiscvTimebaseFrequency => {
                write!(f, "missing DTB /cpus timebase-frequency")
            }
            AdapterError::InvalidDtbRiscvTimebaseFrequency => {
                write!(f, "invalid DTB /cpus timebase-frequency")
            }
            AdapterError::IommuAuthorityCapacityExceeded => {
                write!(f, "IOMMU authority map capacity exceeded")
            }
            AdapterError::DuplicateIommuAuthorityLocator { locator } => {
                write!(f, "duplicate IOMMU authority locator {locator:?}")
            }
            AdapterError::DuplicateIommuAuthorityUnitId { unit_id } => {
                write!(f, "duplicate IOMMU authority unit id {unit_id:#x}")
            }
            AdapterError::MissingIommuSemanticAuthority { locator } => {
                write!(f, "missing IOMMU semantic authority for {locator:?}")
            }
            AdapterError::InvalidIommuSemanticDescriptor => {
                write!(f, "invalid IOMMU semantic descriptor")
            }
            AdapterError::IommuAuthorityMismatch { locator, field } => {
                write!(f, "IOMMU authority mismatch on {field:?} for {locator:?}")
            }
            AdapterError::ConflictingIommuCandidate { unit_id } => {
                write!(f, "conflicting IOMMU candidate unit id {unit_id:#x}")
            }
            AdapterError::IommuLocatorConflict { locator } => {
                write!(f, "IOMMU locator conflict for {locator:?}")
            }
            AdapterError::PciHostCandidateCapacityExceeded => {
                write!(f, "PCI host candidate capacity exceeded")
            }
            AdapterError::IommuCandidateCapacityExceeded => {
                write!(f, "IOMMU candidate capacity exceeded")
            }
            AdapterError::DmaMappingCandidateCapacityExceeded => {
                write!(f, "DMA mapping candidate capacity exceeded")
            }
            AdapterError::IortNodeCapacityExceeded => {
                write!(f, "IORT node capacity exceeded")
            }
            AdapterError::DmarStructureCapacityExceeded => {
                write!(f, "DMAR structure capacity exceeded")
            }
            AdapterError::IvrsEntryCapacityExceeded => {
                write!(f, "IVRS device-entry capacity exceeded")
            }
            AdapterError::DtbPhandleCapacityExceeded => {
                write!(f, "Device Tree phandle index capacity exceeded")
            }
            AdapterError::ConflictingPciHostCandidate { segment, bus_id } => write!(
                f,
                "conflicting PCI host candidate segment {segment:#x} bus_id {bus_id:#x}"
            ),
            AdapterError::ConflictingPciHostConfiguration {
                segment,
                bus_start,
                bus_end,
            } => write!(
                f,
                "conflicting PCI host configuration segment {segment:#x} buses {bus_start}..={bus_end}"
            ),
            AdapterError::InvalidPciBusRange {
                segment,
                start,
                end,
            } => write!(
                f,
                "invalid PCI bus range segment {segment:#x} start {start} end {end}"
            ),
            AdapterError::PciConfigRangeOverflow => {
                write!(f, "PCI config aperture range overflow")
            }
            AdapterError::OverlappingPciBusRanges { segment } => {
                write!(f, "overlapping PCI bus ranges on segment {segment:#x}")
            }
            AdapterError::OverlappingPciConfigWindows => {
                write!(f, "overlapping PCI config windows")
            }
            AdapterError::DuplicateAcpiMcfg => write!(f, "duplicate ACPI MCFG tables"),
            AdapterError::InvalidAcpiMcfgLength => write!(f, "invalid ACPI MCFG length"),
            AdapterError::InvalidAcpiMcfgReserved => {
                write!(f, "invalid ACPI MCFG reserved fields")
            }
            AdapterError::InvalidAcpiMcfgAllocation { ordinal } => {
                write!(f, "invalid ACPI MCFG allocation ordinal {ordinal}")
            }
            AdapterError::DuplicateAcpiIort => write!(f, "duplicate ACPI IORT tables"),
            AdapterError::DuplicateAcpiDmar => write!(f, "duplicate ACPI DMAR tables"),
            AdapterError::DuplicateAcpiIvrs => write!(f, "duplicate ACPI IVRS tables"),
            AdapterError::ConflictingAcpiIommuAuthorities => {
                write!(f, "conflicting ACPI IOMMU authorities (DMAR and IVRS)")
            }
            AdapterError::AcpiIommuArchitectureMismatch {
                expected,
                signature,
            } => write!(
                f,
                "ACPI IOMMU architecture mismatch: expected {expected:?}, signature {:?}",
                core::str::from_utf8(signature).unwrap_or("????")
            ),
            AdapterError::InvalidAcpiIortEnvelope => write!(f, "invalid ACPI IORT envelope"),
            AdapterError::InvalidAcpiIortNode { byte_offset } => {
                write!(f, "invalid ACPI IORT node at offset {byte_offset}")
            }
            AdapterError::InvalidAcpiIortIdMapping { byte_offset } => {
                write!(f, "invalid ACPI IORT ID mapping at offset {byte_offset}")
            }
            AdapterError::InvalidAcpiIortOutputReference {
                byte_offset,
                output_reference,
            } => write!(
                f,
                "invalid ACPI IORT output reference {output_reference:#x} at offset {byte_offset}"
            ),
            AdapterError::AmbiguousAcpiIortRidMapping { rid } => {
                write!(f, "ambiguous ACPI IORT RID mapping for RID {rid:#x}")
            }
            AdapterError::InvalidAcpiDmarEnvelope => write!(f, "invalid ACPI DMAR envelope"),
            AdapterError::InvalidAcpiDmarStructure { byte_offset } => {
                write!(f, "invalid ACPI DMAR structure at offset {byte_offset}")
            }
            AdapterError::InvalidAcpiDmarDeviceScope { byte_offset } => {
                write!(f, "invalid ACPI DMAR device scope at offset {byte_offset}")
            }
            AdapterError::InvalidAcpiIvrsEnvelope => write!(f, "invalid ACPI IVRS envelope"),
            AdapterError::InvalidAcpiIvrsStructure { byte_offset } => {
                write!(f, "invalid ACPI IVRS structure at offset {byte_offset}")
            }
            AdapterError::InvalidAcpiIvrsDeviceEntry { byte_offset } => {
                write!(f, "invalid ACPI IVRS device entry at offset {byte_offset}")
            }
            AdapterError::MissingDtbPciDomain { node_offset } => {
                write!(f, "missing DTB PCI domain at node offset {node_offset}")
            }
            AdapterError::MissingDtbPciAddressCells { node_offset } => {
                write!(
                    f,
                    "missing DTB PCI #address-cells at node offset {node_offset}"
                )
            }
            AdapterError::MissingDtbPciSizeCells { node_offset } => {
                write!(
                    f,
                    "missing DTB PCI #size-cells at node offset {node_offset}"
                )
            }
            AdapterError::MissingDtbPciBusRange { node_offset } => {
                write!(f, "missing DTB PCI bus-range at node offset {node_offset}")
            }
            AdapterError::InvalidDtbPciBusRange {
                node_offset,
                start,
                end,
            } => write!(
                f,
                "invalid DTB PCI bus-range {start}..={end} at node offset {node_offset}"
            ),
            AdapterError::InvalidDtbPciDomain {
                node_offset,
                domain,
            } => write!(
                f,
                "invalid DTB PCI domain {domain:#x} at node offset {node_offset}"
            ),
            AdapterError::InvalidDtbPciConfigReg { node_offset } => {
                write!(f, "invalid DTB PCI config reg at node offset {node_offset}")
            }
            AdapterError::MissingDtbPciRanges { node_offset } => {
                write!(f, "missing DTB PCI ranges at node offset {node_offset}")
            }
            AdapterError::InvalidDtbPciRanges { node_offset } => {
                write!(f, "invalid DTB PCI ranges at node offset {node_offset}")
            }
            AdapterError::InvalidDtbDmaRanges { node_offset } => {
                write!(f, "invalid DTB dma-ranges at node offset {node_offset}")
            }
            AdapterError::UnsupportedDtbPciIommusProperty { node_offset } => write!(
                f,
                "unsupported DTB PCI iommus property at node offset {node_offset}"
            ),
            AdapterError::InvalidDtbIommuMapMask { node_offset, mask } => write!(
                f,
                "invalid DTB iommu-map-mask {mask:#x} at node offset {node_offset}"
            ),
            AdapterError::InvalidDtbIommuMap { node_offset } => {
                write!(f, "invalid DTB iommu-map at node offset {node_offset}")
            }
            AdapterError::AmbiguousDtbIommuMap { node_offset, rid } => write!(
                f,
                "ambiguous DTB iommu-map for RID {rid:#x} at node offset {node_offset}"
            ),
            AdapterError::DtbIommuArchitectureMismatch { expected } => {
                write!(f, "DTB IOMMU architecture mismatch: expected {expected:?}")
            }
            AdapterError::InvalidDtbIommuReg { node_offset } => {
                write!(f, "invalid DTB IOMMU reg at node offset {node_offset}")
            }
            AdapterError::MissingDtbIommuCells { node_offset } => {
                write!(f, "missing DTB #iommu-cells at node offset {node_offset}")
            }
            AdapterError::InvalidDtbIommuCells { node_offset, value } => write!(
                f,
                "invalid DTB #iommu-cells {value} at node offset {node_offset}"
            ),
            AdapterError::InvalidPciLocation {
                segment,
                bus,
                device,
                function,
            } => write!(
                f,
                "invalid PCI location {segment:04x}:{bus:02x}:{device:02x}.{function}"
            ),
            AdapterError::InvalidPciConfigOffset {
                offset,
                length,
                layout,
            } => write!(
                f,
                "invalid PCI config offset {offset:#x} length {length} for layout {layout:?}"
            ),
            AdapterError::MisalignedPciConfigRead { offset, width } => write!(
                f,
                "misaligned PCI config read offset {offset:#x} width {width}"
            ),
            AdapterError::PciConfigSnapshotChanged { location } => write!(
                f,
                "PCI config snapshot changed at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciVendorId {
                location,
                vendor_id,
            } => write!(
                f,
                "invalid PCI vendor id {vendor_id:#x} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciInterruptPin { location, pin } => write!(
                f,
                "invalid PCI interrupt pin {pin} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciBridgeHeaderClassMismatch {
                location,
                header_type,
                base_class,
                subclass,
            } => write!(
                f,
                "PCI bridge header/class mismatch type {header_type:#x} class {base_class:02x}/{subclass:02x} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciBridgePrimaryBusMismatch {
                location,
                expected,
                observed,
            } => write!(
                f,
                "PCI bridge primary bus mismatch expected {expected} observed {observed} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciBridgeBusRange {
                location,
                primary,
                secondary,
                subordinate,
            } => write!(
                f,
                "invalid PCI bridge bus range {primary}/{secondary}/{subordinate} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciBridgeBusOutsideHost {
                location,
                secondary,
                subordinate,
                host_start,
                host_end,
            } => write!(
                f,
                "PCI bridge buses {secondary}..{subordinate} outside host {host_start}..{host_end} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciBusMultipleParents {
                segment,
                bus,
                first_parent,
                second_parent,
            } => write!(
                f,
                "PCI bus {segment:04x}:{bus:02x} has multiple parents {first_parent} and {second_parent}"
            ),
            AdapterError::ConflictingPciBridgeBusClaim {
                segment,
                bus,
                first_bridge,
                second_bridge,
                first_parent,
                second_parent,
            } => write!(
                f,
                "conflicting PCI bridge claims for bus {segment:04x}:{bus:02x}: \
                 {:04x}:{:02x}:{:02x}.{} (parent {first_parent}) vs \
                 {:04x}:{:02x}:{:02x}.{} (parent {second_parent})",
                first_bridge.segment(),
                first_bridge.bus(),
                first_bridge.device(),
                first_bridge.function(),
                second_bridge.segment(),
                second_bridge.bus(),
                second_bridge.device(),
                second_bridge.function()
            ),
            AdapterError::PciBridgeBusCycle { segment, bus } => {
                write!(f, "PCI bridge bus cycle involving {segment:04x}:{bus:02x}")
            }
            AdapterError::UnsupportedPciBarEncoding {
                location,
                index,
                raw,
            } => write!(
                f,
                "unsupported PCI BAR encoding raw {raw:#x} index {index} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::TruncatedPci64BitBar { location, index } => write!(
                f,
                "truncated 64-bit PCI BAR index {index} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciCapabilityPointer { location, pointer } => write!(
                f,
                "invalid PCI capability pointer {pointer:#x} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciCapabilityCycle { location, pointer } => write!(
                f,
                "PCI capability cycle at pointer {pointer:#x} for {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciCapabilityId {
                location,
                offset,
                capability_id,
            } => write!(
                f,
                "invalid PCI capability id {capability_id} at offset {offset:#x} for {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciEnumerationHostCapacityExceeded => {
                write!(f, "PCI enumeration host capacity exceeded")
            }
            AdapterError::PciEnumerationBusCapacityExceeded => {
                write!(f, "PCI enumeration bus capacity exceeded")
            }
            AdapterError::PciEnumerationFunctionCapacityExceeded => {
                write!(f, "PCI enumeration function capacity exceeded")
            }
            AdapterError::PciBarEvidenceCapacityExceeded => {
                write!(f, "PCI BAR evidence capacity exceeded")
            }
            AdapterError::PciCapabilityEvidenceCapacityExceeded => {
                write!(f, "PCI capability evidence capacity exceeded")
            }
            AdapterError::ConflictingPciFunctionSnapshot { location } => write!(
                f,
                "conflicting PCI function snapshot at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::ConflictingPciBusSnapshot { segment, bus } => {
                write!(f, "conflicting PCI bus snapshot {segment:04x}:{bus:02x}")
            }
            AdapterError::ConflictingPciBarSnapshot { location, index } => write!(
                f,
                "conflicting PCI BAR snapshot index {index} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::ConflictingPciCapabilitySnapshot { location, offset } => write!(
                f,
                "conflicting PCI capability snapshot offset {offset:#x} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciFabricBusId { bus_id } => {
                write!(f, "invalid PCI fabric bus id {bus_id:#x}")
            }
            AdapterError::PciDeviceRoutingCapacityExceeded => {
                write!(f, "PCI device routing capacity exceeded")
            }
            AdapterError::AmbiguousPciHostForDevice { location } => write!(
                f,
                "ambiguous PCI host for device {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::ConflictingPciDeviceIommuRoute {
                location,
                existing_unit_id,
                resolved_unit_id,
            } => write!(
                f,
                "conflicting PCI device IOMMU route at {:04x}:{:02x}:{:02x}.{}: existing unit {existing_unit_id}, resolved unit {resolved_unit_id}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciRoutingSourceMismatch => {
                write!(f, "PCI routing source identity mismatch against R6 output")
            }
            AdapterError::MissingPciRoutingEvidence { origin } => {
                write!(f, "missing PCI routing evidence for origin {origin:?}")
            }
            AdapterError::PciRoutingEvidenceNodeMissing { source_object } => {
                write!(
                    f,
                    "PCI routing evidence FirmwareNode missing for source_object={source_object}"
                )
            }
            AdapterError::PciRoutingExternalDeviceMissing { location } => write!(
                f,
                "PCI routing external device missing at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciRoutingExternalIommuMissing { unit_id } => {
                write!(
                    f,
                    "PCI routing external IOMMU unit {unit_id} missing from base graph"
                )
            }
            AdapterError::PciRoutingEvidenceNotPresentInBase {
                source,
                source_instance,
                source_object,
            } => write!(
                f,
                "PCI routing evidence not present in base graph: source={source:?} instance={source_instance} object={source_object}"
            ),
            AdapterError::PciRoutingExternalEndpointAmbiguous { key } => {
                write!(f, "PCI routing external endpoint key is ambiguous: {key:?}")
            }
            AdapterError::AmbiguousIortDeviceMapping {
                segment,
                requester_id,
            } => write!(
                f,
                "ambiguous IORT device mapping for segment={segment} rid=0x{requester_id:04x}"
            ),
            AdapterError::UnsupportedIortDeviceRoute {
                segment,
                requester_id,
            } => write!(
                f,
                "unsupported IORT device route for segment={segment} rid=0x{requester_id:04x}"
            ),
            AdapterError::IortDeviceRouteCycle {
                segment,
                requester_id,
            } => write!(
                f,
                "IORT device route cycle for segment={segment} rid=0x{requester_id:04x}"
            ),
            AdapterError::MultipleDmarIncludeAllUnits { segment } => {
                write!(
                    f,
                    "multiple DMAR INCLUDE_PCI_ALL units on segment={segment}"
                )
            }
            AdapterError::PciExtendedCapabilityEvidenceCapacityExceeded => {
                write!(f, "PCI extended capability evidence capacity exceeded")
            }
            AdapterError::InvalidPciExtendedCapabilityPointer { location, pointer } => write!(
                f,
                "invalid PCI extended capability pointer {pointer:#x} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::PciExtendedCapabilityCycle { location, pointer } => write!(
                f,
                "PCI extended capability cycle at pointer {pointer:#x} for {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciExtendedCapabilityId {
                location,
                offset,
                capability_id,
            } => write!(
                f,
                "invalid PCI extended capability id {capability_id:#x} at offset {offset:#x} for {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciSriovVfCount {
                location,
                num_vfs,
                total_vfs,
            } => write!(
                f,
                "invalid SR-IOV VF count num_vfs={num_vfs} total_vfs={total_vfs} at {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidPciResizableBarEntry {
                location,
                capability_offset,
                bar_index,
            } => write!(
                f,
                "invalid Resizable BAR entry bar={bar_index} at cap {capability_offset:#x} for {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::ConflictingPciResizableBarEntry {
                location,
                bar_index,
            } => write!(
                f,
                "conflicting Resizable BAR entry bar={bar_index} for {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::ConflictingPciExtendedCapabilitySnapshot { location, offset } => write!(
                f,
                "conflicting PCI extended capability snapshot at offset {offset:#x} for {:04x}:{:02x}:{:02x}.{}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::InvalidDmarPciPath { segment, start_bus } => {
                write!(
                    f,
                    "invalid DMAR PCI path on segment={segment} start_bus={start_bus}"
                )
            }
            AdapterError::InvalidIvrsDeviceRange {
                segment,
                start_requester_id,
            } => write!(
                f,
                "invalid IVRS device range on segment={segment} start_rid=0x{start_requester_id:04x}"
            ),
            AdapterError::MsiDomainAuthorityCapacityExceeded => {
                write!(f, "MSI domain authority capacity exceeded")
            }
            AdapterError::DuplicateMsiDomainAuthorityLocator { locator } => {
                write!(f, "duplicate MSI domain authority locator {locator:?}")
            }
            AdapterError::DuplicateMsiDomainAuthorityId { domain_id } => {
                write!(f, "duplicate MSI domain authority id {domain_id:#x}")
            }
            AdapterError::MissingMsiDomainSemanticAuthority { locator } => {
                write!(f, "missing MSI domain semantic authority for {locator:?}")
            }
            AdapterError::InvalidMsiDomainSemanticDescriptor => {
                write!(f, "invalid MSI domain semantic descriptor")
            }
            AdapterError::SemanticSourceObjectSeedCapacityExceeded => {
                write!(f, "semantic source-object seed capacity exceeded")
            }
            AdapterError::PciMsiDeviceCapacityExceeded => {
                write!(f, "PCI MSI device candidate capacity exceeded")
            }
            AdapterError::MsiControllerCandidateCapacityExceeded => {
                write!(f, "MSI controller candidate capacity exceeded")
            }
            AdapterError::MsiRoutingCandidateCapacityExceeded => {
                write!(f, "MSI routing candidate capacity exceeded")
            }
            AdapterError::MsiDomainNodeCapacityExceeded => {
                write!(f, "MSI domain node capacity exceeded")
            }
            AdapterError::MsiEvidenceObjectCapacityExceeded => {
                write!(f, "MSI evidence object capacity exceeded")
            }
            AdapterError::PciMsiPreparedSourceMismatch => {
                write!(f, "PCI MSI prepared source identity mismatch")
            }
            AdapterError::AmbiguousIortMsiMapping {
                segment,
                requester_id,
            } => write!(
                f,
                "ambiguous IORT MSI mapping for segment={segment} rid=0x{requester_id:04x}"
            ),
            AdapterError::InvalidIortItsGroup { node_offset } => {
                write!(f, "invalid IORT ITS Group at offset {node_offset}")
            }
            AdapterError::MissingMadtGicIts { its_id } => {
                write!(f, "missing MADT GIC ITS id {its_id:#x}")
            }
            AdapterError::DuplicateMadtGicItsId { its_id } => {
                write!(f, "duplicate MADT GIC ITS id {its_id:#x}")
            }
            AdapterError::DuplicateMadtGicItsBase { register_base } => {
                write!(f, "duplicate MADT GIC ITS base {register_base:#x}")
            }
            AdapterError::UnsupportedIortMsiRoute {
                segment,
                requester_id,
            } => write!(
                f,
                "unsupported IORT MSI route for segment={segment} rid=0x{requester_id:04x}"
            ),
            AdapterError::InvalidDtbMsiMapMask { node_offset } => {
                write!(f, "invalid DTB msi-map-mask at node offset {node_offset}")
            }
            AdapterError::InvalidDtbMsiParentEncoding { node_offset } => {
                write!(
                    f,
                    "invalid DTB msi-parent encoding at node offset {node_offset}"
                )
            }
            AdapterError::ConflictingDtbMsiAuthorities { node_offset } => {
                write!(
                    f,
                    "conflicting DTB msi-map and msi-parent at node offset {node_offset}"
                )
            }
            AdapterError::MissingDtbMsiController { node_offset } => {
                write!(f, "missing DTB msi-controller at node offset {node_offset}")
            }
            AdapterError::InvalidDtbMsiControllerProperty { node_offset } => {
                write!(
                    f,
                    "invalid DTB msi-controller property at node offset {node_offset}"
                )
            }
            AdapterError::MissingDtbMsiCells { node_offset } => {
                write!(f, "missing DTB #msi-cells at node offset {node_offset}")
            }
            AdapterError::InvalidDtbMsiCells { node_offset, value } => {
                write!(
                    f,
                    "invalid DTB #msi-cells {value} at node offset {node_offset}"
                )
            }
            AdapterError::InvalidDtbMsiControllerReg { node_offset } => {
                write!(
                    f,
                    "invalid DTB MSI controller reg at node offset {node_offset}"
                )
            }
            AdapterError::InvalidIortPciSegment { value } => {
                write!(f, "invalid IORT PCI segment value {value:#x}")
            }
            AdapterError::UnsupportedDtbMsiSpecifierCells { node_offset, cells } => {
                write!(
                    f,
                    "unsupported DTB MSI specifier cells {cells} at node offset {node_offset}"
                )
            }
            AdapterError::PciMsiPreparedHostMissing { node_offset } => {
                write!(
                    f,
                    "PCI MSI prepared host missing for DT node offset {node_offset}"
                )
            }
            AdapterError::AmbiguousPciMsiPreparedHost {
                segment,
                bus_start,
                bus_end,
            } => write!(
                f,
                "ambiguous PCI MSI prepared host segment={segment:#x} buses {bus_start}..={bus_end}"
            ),
            AdapterError::PciMsiPreparedHostLayoutMismatch {
                node_offset,
                expected,
                observed,
            } => write!(
                f,
                "PCI MSI prepared host layout mismatch at DT offset {node_offset}: expected {expected:?} observed {observed:?}"
            ),
            AdapterError::PciMsiPreparedHostSourceMismatch {
                node_offset,
                expected_source_instance,
                observed_source_instance,
            } => write!(
                f,
                "PCI MSI prepared host source-instance mismatch at DT offset {node_offset}: expected {expected_source_instance} observed {observed_source_instance}"
            ),
            AdapterError::DuplicateDtbMsiControllerLocator {
                register_base,
                first_node_offset,
                second_node_offset,
            } => write!(
                f,
                "duplicate DT MSI controller at base {register_base:#x} nodes {first_node_offset}/{second_node_offset}"
            ),
            AdapterError::ConflictingPciMsiRoute {
                location,
                first_domain_id,
                second_domain_id,
            } => write!(
                f,
                "conflicting PCI MSI route for {:04x}:{:02x}:{:02x}.{} domains {first_domain_id:#x}/{second_domain_id:#x}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
            AdapterError::CrossSourcePciMsiRouteConflict {
                location,
                first_domain_id,
                second_domain_id,
            } => write!(
                f,
                "cross-source PCI MSI route conflict for {:04x}:{:02x}:{:02x}.{} domains {first_domain_id:#x}/{second_domain_id:#x}",
                location.segment(),
                location.bus(),
                location.device(),
                location.function()
            ),
        }
    }
}
