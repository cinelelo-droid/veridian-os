//! Traceable semantic adapter infrastructure for P2-R4/R5.
//!
//! Provides a fixed-capacity, reversible source-object registry used by
//! semantic decoders so that every emitted node's `Provenance::source_object`
//! maps back to a typed firmware origin without packing physical addresses
//! or DTB offsets into identity values.
//!
//! P2-R5 extends this module with stable interrupt-domain and timer semantic
//! identifiers, emission helpers, and explicit mode/frequency policies.

#![allow(clippy::needless_range_loop)]

use core::iter::FusedIterator;

use crate::platform::attributes::{ArchitectureClass, InterruptDomainClass};
use crate::platform::node::{FirmwareNode, InterruptDomainNode, TimerSourceNode};
use crate::platform::{FirmwareSource, PlatformError, PlatformNode, Provenance};

use crate::platform::adapters::acpi::AcpiObjectId;
use crate::platform::adapters::contract::{AdapterOutput, AdapterReport};
use crate::platform::adapters::dtb::DtbObjectId;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{
    AdapterFragment, AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentNodeId,
    FragmentRelation,
};

// ---------------------------------------------------------------------------
// Object tags (classification only — not identity)
// ---------------------------------------------------------------------------

/// Compact classification tag for an ACPI MADT table firmware node.
pub const ACPI_TAG_MADT: u32 = u32::from_le_bytes(*b"APIC");

/// Compact classification tag for an ACPI SRAT table firmware node.
pub const ACPI_TAG_SRAT: u32 = u32::from_le_bytes(*b"SRAT");

/// Compact classification tag for an ACPI GTDT table firmware node.
pub const ACPI_TAG_GTDT: u32 = u32::from_le_bytes(*b"GTDT");

/// Compact classification tag for an ACPI HPET table firmware node.
pub const ACPI_TAG_HPET: u32 = u32::from_le_bytes(*b"HPET");

/// Base tag for ACPI subtable firmware nodes.
///
/// Combined with `structure_type` as `ACPI_TAG_SUBTABLE_BASE | structure_type`.
/// This is classification only, never used as provenance identity.
pub const ACPI_TAG_SUBTABLE_BASE: u32 = 0xA100_0000;

/// Compact classification tag for a Device Tree root firmware node.
pub const DT_TAG_ROOT: u32 = u32::from_le_bytes(*b"ROOT");

/// Compact classification tag for a Device Tree `/cpus` firmware node.
pub const DT_TAG_CPUS: u32 = u32::from_le_bytes(*b"CPUS");

/// Compact classification tag for a Device Tree CPU firmware node.
pub const DT_TAG_CPU: u32 = u32::from_le_bytes(*b"CPU_");

/// Compact classification tag for a Device Tree memory firmware node.
pub const DT_TAG_MEMORY: u32 = u32::from_le_bytes(*b"MEM_");

/// Compact classification tag for a Device Tree ancestor firmware node
/// selected only as evidence hierarchy (not a semantic root/CPU/memory class).
pub const DT_TAG_ANCESTOR: u32 = u32::from_le_bytes(*b"ANCE");

/// Compact classification tag for a Device Tree interrupt-controller node.
pub const DT_TAG_INTERRUPT_CONTROLLER: u32 = u32::from_le_bytes(*b"INTC");

/// Compact classification tag for a Device Tree timer node.
pub const DT_TAG_TIMER: u32 = u32::from_le_bytes(*b"TIME");

// ---------------------------------------------------------------------------
// Interrupt-domain semantic ID namespaces (stable, architecture-scoped)
// ---------------------------------------------------------------------------

/// Base domain id for x86 local APIC domains (`+ logical_index`).
pub const INTERRUPT_DOMAIN_X86_LOCAL_BASE: u32 = 0x1000_0000;

/// Base domain id for x86 I/O APIC domains (`+ ioapic_id`).
pub const INTERRUPT_DOMAIN_X86_IOAPIC_BASE: u32 = 0x1100_0000;

/// Base domain id for Arm GIC CPU-interface local domains (`+ logical_index`).
pub const INTERRUPT_DOMAIN_ARM_LOCAL_BASE: u32 = 0x2000_0000;

/// Fixed domain id for the single Arm GIC distributor (global) domain.
pub const INTERRUPT_DOMAIN_ARM_GIC_GLOBAL: u32 = 0x2100_0000;

/// Base domain id for RISC-V HLIC/RINTC local domains (`+ logical_index`).
pub const INTERRUPT_DOMAIN_RISCV_LOCAL_BASE: u32 = 0x3000_0000;

// ---------------------------------------------------------------------------
// Timer semantic IDs (stable)
// ---------------------------------------------------------------------------

/// Arm Secure EL1 physical timer id.
pub const TIMER_ID_ARM_SECURE_PHYSICAL: u32 = 0x2000_0001;

/// Arm Non-Secure EL1 physical timer id.
pub const TIMER_ID_ARM_NONSECURE_PHYSICAL: u32 = 0x2000_0002;

/// Arm Virtual EL1 timer id.
pub const TIMER_ID_ARM_VIRTUAL: u32 = 0x2000_0003;

/// Arm EL2 physical (hyp) timer id.
pub const TIMER_ID_ARM_HYP_PHYSICAL: u32 = 0x2000_0004;

/// Arm Virtual EL2 (hyp-virtual) timer id.
pub const TIMER_ID_ARM_HYP_VIRTUAL: u32 = 0x2000_0005;

/// RISC-V supervisor timer id (per-CPU via `scope`).
pub const TIMER_ID_RISCV_SUPERVISOR: u32 = 0x3000_0001;

/// Base timer id for HPET blocks (`+ sequence`).
pub const TIMER_ID_HPET_BASE: u32 = 0x1000_0000;

/// Maximum logical index reserved within a local domain namespace.
pub const LOCAL_INTERRUPT_DOMAIN_INDEX_MAX: u32 = 0x00FF_FFFF;

// ---------------------------------------------------------------------------
// Explicit interrupt/timer mode and frequency policy
// ---------------------------------------------------------------------------

/// Selects whether foundational interrupt-domain and timer semantics are decoded.
///
/// There is intentionally no [`Default`] implementation: callers must choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterruptTimerMode {
    /// Preserve P2-R4C behaviour: no domain/timer nodes or relations.
    Disabled,
    /// Emit foundational interrupt domains and timers in decoder scope.
    Foundational,
}

/// Policy for whether DT-known timer frequencies are preserved on model nodes.
///
/// There is intentionally no [`Default`] implementation: callers must choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerFrequencyPolicy {
    /// Always emit `frequency_hz: None` on foundational timers (portable ACPI↔DT).
    ///
    /// Observed DT frequencies remain in the decoder report only.
    PortableUnknown,
    /// Preserve validated DT frequencies on timer nodes when known.
    ///
    /// ACPI GTDT/HPET remain `None` (no hardware register authority).
    PreserveKnown,
}

// ---------------------------------------------------------------------------
// Semantic source-object identity
// ---------------------------------------------------------------------------

/// Dense, deterministic identity for a firmware source object in a semantic decode.
///
/// Reserved:
/// - `0` = invalid
/// - `1..` = IDs assigned by [`SemanticSourceObjectMap::intern`]
///
/// There is no public raw constructor; IDs are only obtained from the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticSourceObjectId(u64);

impl SemanticSourceObjectId {
    /// Reserved invalid identity (`0`).
    pub const fn invalid() -> Self {
        SemanticSourceObjectId(0)
    }

    /// True when this is the reserved invalid identity.
    pub const fn is_invalid(self) -> bool {
        self.0 == 0
    }

    /// Opaque numeric value used as [`Provenance::source_object`].
    pub const fn value(self) -> u64 {
        self.0
    }

    const fn from_assigned(value: u64) -> Self {
        SemanticSourceObjectId(value)
    }
}

/// Typed, reversible origin of a semantic source-object binding.
///
/// Does not carry slices, pointers, or lifetime-bound references.
/// ACPI subtable offsets are relative to the start of the complete table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SemanticSourceObjectOrigin {
    /// An ACPI system description table (e.g. MADT, SRAT).
    AcpiTable(AcpiObjectId),

    /// An ACPI subtable entry within a parent table.
    AcpiSubtable {
        /// Parent table object identity.
        table: AcpiObjectId,
        /// Byte offset from the start of the complete table.
        byte_offset: u32,
        /// Subtable structure type byte.
        structure_type: u8,
    },

    /// A Device Tree structure node.
    DtbNode(DtbObjectId),

    /// Imported PCI host bridge selected from the R6 base graph.
    PciHost {
        /// PCI segment / domain.
        segment: u16,
        /// Host configuration layout.
        layout: crate::platform::adapters::pci_dma::PciConfigLayout,
        /// Inclusive host bus range start.
        bus_start: u8,
        /// Inclusive host bus range end.
        bus_end: u8,
    },

    /// Concrete PCI fabric bus discovered by enumeration.
    PciBus {
        /// PCI segment / domain.
        segment: u16,
        /// Bus number.
        bus: u8,
    },

    /// Present PCI function identified by BDF.
    ///
    /// Retains read-only header classification fields so later stages (for
    /// example DMAR endpoint-scope resolution) can distinguish endpoints from
    /// bridges without re-reading configuration space or inventing bridge
    /// identity solely from secondary-bus presence.
    PciFunction {
        /// Function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Header type layout bits (`header_type & 0x7F`): 0 = endpoint, 1 = PCI bridge.
        header_layout: u8,
        /// PCI base class code.
        base_class: u8,
        /// PCI subclass code.
        subclass: u8,
        /// PCI programming interface.
        programming_interface: u8,
    },

    /// Assigned BAR evidence observed in a read-only snapshot.
    PciBar {
        /// Owning function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Logical BAR index.
        index: u8,
        /// BAR encoding kind.
        kind: crate::platform::adapters::pci_config::PciBarKind,
        /// Assigned base address (I/O or memory).
        base: u64,
        /// Prefetchable bit for memory BARs (always false for I/O).
        prefetchable: bool,
    },

    /// Standard capability list entry observed in the first 256 bytes.
    PciCapability {
        /// Owning function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Capability entry offset within standard config space.
        offset: u16,
        /// Capability ID byte.
        capability_id: u8,
    },

    /// Whole-host IOMMU unit imported from the R6 base graph.
    PciImportedIommu {
        /// Semantic unit identity from the base graph.
        unit_id: u32,
    },

    /// Selected PCIe Extended Capability evidence (P2-R8-B).
    PciExtendedCapability {
        /// Owning function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Capability entry offset within ECAM space.
        offset: u16,
        /// Capability version from the extended header.
        version: u8,
        /// Typed snapshot of selected capability fields.
        snapshot: crate::platform::adapters::pci_extended_capabilities::PciExtendedCapabilitySnapshot,
    },

    /// One Resizable BAR entry under an Extended Capability.
    PciResizableBarEntry {
        /// Owning function location.
        location: crate::platform::adapters::pci_config::PciLocation,
        /// Resizable BAR capability base offset.
        capability_offset: u16,
        /// BAR index of this entry.
        bar_index: u8,
        /// Supported size bitmask.
        supported_size_mask: u32,
        /// Current size encoding.
        current_size_encoding: u8,
    },
}

/// One binding from a dense semantic source-object id to its typed origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SemanticSourceObjectBinding {
    id: SemanticSourceObjectId,
    origin: SemanticSourceObjectOrigin,
}

impl SemanticSourceObjectBinding {
    /// Dense semantic source-object identity of this binding.
    pub const fn id(&self) -> SemanticSourceObjectId {
        self.id
    }

    /// Typed origin of this binding.
    pub const fn origin(&self) -> SemanticSourceObjectOrigin {
        self.origin
    }
}

/// Fixed-capacity reversible map from dense source-object ids to typed origins.
///
/// `intern` is idempotent on origin equality: repeating the same origin reuses
/// the existing id. Capacity is checked before mutation. Id `0` is never assigned.
pub struct SemanticSourceObjectMap<const MAX_OBJECTS: usize> {
    source: FirmwareSource,
    source_instance: u32,
    bindings: [Option<SemanticSourceObjectBinding>; MAX_OBJECTS],
    binding_count: usize,
}

impl<const MAX_OBJECTS: usize> SemanticSourceObjectMap<MAX_OBJECTS> {
    /// Firmware source bound to this registry.
    pub const fn source(&self) -> FirmwareSource {
        self.source
    }

    /// Source instance bound to this registry.
    pub const fn source_instance(&self) -> u32 {
        self.source_instance
    }

    /// Number of live bindings.
    pub const fn len(&self) -> usize {
        self.binding_count
    }

    /// True when no bindings have been interned.
    pub const fn is_empty(&self) -> bool {
        self.binding_count == 0
    }

    /// Looks up a binding by dense semantic source-object id.
    ///
    /// Precedence:
    /// 1. invalid id (`0`) → [`AdapterError::InvalidSemanticSourceObjectId`]
    /// 2. unknown non-zero id → [`AdapterError::UnknownSemanticSourceObject`]
    pub fn find_by_id(&self, id: SemanticSourceObjectId) -> Result<&SemanticSourceObjectBinding> {
        if id.is_invalid() {
            return Err(AdapterError::InvalidSemanticSourceObjectId);
        }
        for slot in 0..self.binding_count {
            if let Some(ref binding) = self.bindings[slot]
                && binding.id == id
            {
                return Ok(binding);
            }
        }
        Err(AdapterError::UnknownSemanticSourceObject { id: id.value() })
    }

    /// Looks up a binding by typed origin, if present.
    pub fn find_by_origin(
        &self,
        origin: SemanticSourceObjectOrigin,
    ) -> Option<&SemanticSourceObjectBinding> {
        for slot in 0..self.binding_count {
            if let Some(ref binding) = self.bindings[slot]
                && binding.origin == origin
            {
                return Some(binding);
            }
        }
        None
    }

    /// Iterates live bindings in assignment order (dense id order).
    pub fn iter(&self) -> impl Clone + FusedIterator<Item = &SemanticSourceObjectBinding> {
        self.bindings[..self.binding_count]
            .iter()
            .filter_map(|slot| slot.as_ref())
    }

    /// Creates an empty registry bound to a firmware source identity.
    ///
    /// Intended for semantic decoders. External callers may construct a map for
    /// tests or tooling; production emission still goes through the decoders.
    pub fn try_new(source: FirmwareSource, source_instance: u32) -> Result<Self> {
        Ok(SemanticSourceObjectMap {
            source,
            source_instance,
            bindings: [None; MAX_OBJECTS],
            binding_count: 0,
        })
    }

    /// Interns an origin, reusing an existing id or assigning the next dense id.
    ///
    /// Algorithm:
    /// 1. reuse id if origin already exists;
    /// 2. otherwise assign `binding_count + 1` (checked `u64`);
    /// 3. reject capacity before mutation;
    /// 4. never return zero.
    ///
    /// Intended for semantic decoders. Available publicly so registry contracts
    /// can be tested without packing origins into raw ids.
    pub fn intern(&mut self, origin: SemanticSourceObjectOrigin) -> Result<SemanticSourceObjectId> {
        if let Some(existing) = self.find_by_origin(origin) {
            return Ok(existing.id());
        }

        if self.binding_count >= MAX_OBJECTS {
            return Err(AdapterError::SemanticSourceObjectCapacityExceeded);
        }

        let next = self
            .binding_count
            .checked_add(1)
            .ok_or(AdapterError::SemanticSourceObjectCapacityExceeded)?;
        let raw = u64::try_from(next).map_err(|_| AdapterError::OffsetOverflow)?;
        if raw == 0 {
            // Defensive: binding_count + 1 is always >= 1 for finite usize.
            return Err(AdapterError::InvalidSemanticSourceObjectId);
        }

        let id = SemanticSourceObjectId::from_assigned(raw);
        let binding = SemanticSourceObjectBinding { id, origin };
        self.bindings[self.binding_count] = Some(binding);
        self.binding_count = next;
        Ok(id)
    }
}

// ---------------------------------------------------------------------------
// Semantic adapter output
// ---------------------------------------------------------------------------

/// Atomic result of a successful semantic decode.
///
/// Carries the finalized adapter fragment, the reversible source-object map,
/// and a decoder-specific report. On error, no partial state is exposed.
pub struct SemanticAdapterOutput<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    DecoderReport,
> {
    adapter: AdapterOutput<MAX_NODES, MAX_RELATIONS>,
    source_objects: SemanticSourceObjectMap<MAX_OBJECTS>,
    decoder_report: DecoderReport,
}

impl<const MAX_NODES: usize, const MAX_RELATIONS: usize, const MAX_OBJECTS: usize, DecoderReport>
    SemanticAdapterOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, DecoderReport>
{
    /// Builds an output after successful finalization and validation.
    pub(crate) const fn new(
        adapter: AdapterOutput<MAX_NODES, MAX_RELATIONS>,
        source_objects: SemanticSourceObjectMap<MAX_OBJECTS>,
        decoder_report: DecoderReport,
    ) -> Self {
        SemanticAdapterOutput {
            adapter,
            source_objects,
            decoder_report,
        }
    }

    /// Borrowed finalized adapter output (fragment + emission report).
    pub const fn adapter(&self) -> &AdapterOutput<MAX_NODES, MAX_RELATIONS> {
        &self.adapter
    }

    /// Borrowed reversible source-object registry.
    pub const fn source_objects(&self) -> &SemanticSourceObjectMap<MAX_OBJECTS> {
        &self.source_objects
    }

    /// Borrowed decoder-specific report.
    pub const fn decoder_report(&self) -> &DecoderReport {
        &self.decoder_report
    }

    /// Consumes the output into its three parts.
    pub fn into_parts(
        self,
    ) -> (
        AdapterOutput<MAX_NODES, MAX_RELATIONS>,
        SemanticSourceObjectMap<MAX_OBJECTS>,
        DecoderReport,
    ) {
        (self.adapter, self.source_objects, self.decoder_report)
    }
}

// ---------------------------------------------------------------------------
// Shared emission helpers
// ---------------------------------------------------------------------------

/// Builds provenance whose `source_object` is a registry-assigned dense id.
pub(crate) fn provenance_for(
    source: FirmwareSource,
    source_instance: u32,
    object_id: SemanticSourceObjectId,
) -> Provenance {
    Provenance {
        source,
        source_instance,
        source_object: object_id.value(),
    }
}

/// Interns an origin, emits a [`FirmwareNode`], and updates the adapter report.
///
/// Classifies insert vs reuse by comparing builder node counts before/after.
/// Returns the local handle and the dense source-object id used for provenance.
pub(crate) fn emit_firmware_node<const N: usize, const R: usize, const O: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    objects: &mut SemanticSourceObjectMap<O>,
    origin: SemanticSourceObjectOrigin,
    object_tag: u32,
    report: &mut AdapterReport,
) -> Result<(FragmentNodeId, SemanticSourceObjectId)> {
    let object_id = objects.intern(origin)?;
    let provenance = provenance_for(objects.source(), objects.source_instance(), object_id);
    let node = PlatformNode::Firmware(FirmwareNode {
        source: objects.source(),
        source_instance: objects.source_instance(),
        source_object: object_id.value(),
        object_tag,
        provenance,
    });

    let before = builder.node_count();
    let handle = builder.add_node(node)?;
    let after = builder.node_count();
    record_node_delta(before, after, report)?;
    Ok((handle, object_id))
}

/// Adds a relation, treating exact duplicates as intentional reuse (no count bump).
pub(crate) fn add_relation_checked<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    relation: FragmentRelation,
    report: &mut AdapterReport,
) -> Result<()> {
    match builder.add_relation(relation) {
        Ok(()) => report.record_relation_emitted(),
        Err(AdapterError::DuplicateFragmentRelation) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Emits `subject DescribedByFirmware firmware`.
pub(crate) fn emit_described_by_firmware<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    subject: FragmentNodeId,
    firmware: FragmentNodeId,
    report: &mut AdapterReport,
) -> Result<()> {
    add_relation_checked(
        builder,
        FragmentRelation {
            kind: AdapterRelationKind::DescribedByFirmware,
            source: FragmentEndpoint::Local(subject),
            target: FragmentEndpoint::Local(firmware),
        },
        report,
    )
}

/// Emits `child FirmwareParent parent`.
pub(crate) fn emit_firmware_parent<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    child: FragmentNodeId,
    parent: FragmentNodeId,
    report: &mut AdapterReport,
) -> Result<()> {
    add_relation_checked(
        builder,
        FragmentRelation {
            kind: AdapterRelationKind::FirmwareParent,
            source: FragmentEndpoint::Local(child),
            target: FragmentEndpoint::Local(parent),
        },
        report,
    )
}

/// Emits `subject NumaParent numa`.
pub(crate) fn emit_numa_parent<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    subject: FragmentNodeId,
    numa: FragmentNodeId,
    report: &mut AdapterReport,
) -> Result<()> {
    add_relation_checked(
        builder,
        FragmentRelation {
            kind: AdapterRelationKind::NumaParent,
            source: FragmentEndpoint::Local(subject),
            target: FragmentEndpoint::Local(numa),
        },
        report,
    )
}

/// Final common validation before returning a semantic adapter output.
///
/// Checks emission counts, source-object registry consistency, and that every
/// node provenance maps to a live registry binding.
pub(crate) fn validate_semantic_output<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
>(
    fragment: &AdapterFragment<MAX_NODES, MAX_RELATIONS>,
    report: &AdapterReport,
    objects: &SemanticSourceObjectMap<MAX_OBJECTS>,
) -> Result<()> {
    let nodes_accounted = u32_to_usize(report.nodes_emitted)?
        .checked_add(u32_to_usize(report.nodes_reused)?)
        .ok_or(AdapterError::CounterOverflow)?;
    if fragment.node_count() != nodes_accounted {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    // Without a relation-reuse counter, every newly inserted relation must match.
    if fragment.relation_count() != u32_to_usize(report.relations_emitted)? {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    if objects.source() != fragment.source()
        || objects.source_instance() != fragment.source_instance()
    {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    // All registry ids are non-zero and unique (dense 1..=len by construction).
    let mut seen_ids: [u64; MAX_OBJECTS] = [0; MAX_OBJECTS];
    let mut seen_count = 0usize;
    for binding in objects.iter() {
        let id = binding.id().value();
        if id == 0 {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        for prev in seen_ids.iter().take(seen_count) {
            if *prev == id {
                return Err(AdapterError::Model(PlatformError::InconsistentModel));
            }
        }
        if seen_count >= MAX_OBJECTS {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        seen_ids[seen_count] = id;
        seen_count += 1;
    }

    if seen_count != objects.len() {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    for (_handle, node) in fragment.iter_nodes() {
        let object_id = SemanticSourceObjectId::from_assigned(node.provenance().source_object);
        if object_id.is_invalid() {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        let _binding = objects
            .find_by_id(object_id)
            .map_err(|_| AdapterError::Model(PlatformError::InconsistentModel))?;
    }

    Ok(())
}

/// Increments a `u32` report counter with checked overflow.
#[inline]
pub(crate) fn checked_inc(counter: &mut u32) -> Result<()> {
    *counter = counter
        .checked_add(1)
        .ok_or(AdapterError::CounterOverflow)?;
    Ok(())
}

/// Internal invariant failure: structure state is inconsistent with decoder contracts.
#[inline]
pub(crate) fn inconsistent<T>() -> Result<T> {
    Err(AdapterError::Model(PlatformError::InconsistentModel))
}

/// Requires a candidate/slot that must already be populated by construction.
#[inline]
pub(crate) fn candidate_at<T: Copy>(slot: Option<T>) -> Result<T> {
    slot.ok_or(AdapterError::Model(PlatformError::InconsistentModel))
}

/// Checked `usize` → `u32` conversion for diagnostics and counters.
#[inline]
pub(crate) fn usize_to_u32(value: usize) -> Result<u32> {
    u32::try_from(value).map_err(|_| AdapterError::OffsetOverflow)
}

/// Checked `usize` → `u64` conversion for diagnostics and offsets.
#[inline]
pub(crate) fn usize_to_u64(value: usize) -> Result<u64> {
    u64::try_from(value).map_err(|_| AdapterError::OffsetOverflow)
}

/// Checked `u32` → `usize` conversion for indexing.
#[inline]
pub(crate) fn u32_to_usize(value: u32) -> Result<usize> {
    usize::try_from(value).map_err(|_| AdapterError::OffsetOverflow)
}

/// Records exact node-count delta after a builder insertion attempt.
///
/// Contract:
/// - `after == before` → node reused
/// - `after == before + 1` → node emitted
/// - any other delta → [`PlatformError::InconsistentModel`]
#[inline]
pub(crate) fn record_node_delta(
    before: usize,
    after: usize,
    report: &mut AdapterReport,
) -> Result<()> {
    if after == before {
        report.record_node_reused()
    } else if before.checked_add(1) == Some(after) {
        report.record_node_emitted()
    } else {
        inconsistent()
    }
}

// ---------------------------------------------------------------------------
// Interrupt-domain / timer ID helpers
// ---------------------------------------------------------------------------

/// Computes a local interrupt-domain id for `architecture` and `logical_index`.
///
/// Uses the architecture namespace base and `checked_add`. Logical indices above
/// [`LOCAL_INTERRUPT_DOMAIN_INDEX_MAX`] overflow into
/// [`AdapterError::SemanticIdentifierOverflow`].
pub(crate) fn local_interrupt_domain_id(
    architecture: ArchitectureClass,
    logical_index: u32,
) -> Result<u32> {
    if logical_index > LOCAL_INTERRUPT_DOMAIN_INDEX_MAX {
        return Err(AdapterError::SemanticIdentifierOverflow);
    }
    let base = match architecture {
        ArchitectureClass::X86_64 => INTERRUPT_DOMAIN_X86_LOCAL_BASE,
        ArchitectureClass::Aarch64 => INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
        ArchitectureClass::RiscV64 => INTERRUPT_DOMAIN_RISCV_LOCAL_BASE,
        _ => {
            return Err(AdapterError::UnsupportedSemanticArchitecture { architecture });
        }
    };
    base.checked_add(logical_index)
        .ok_or(AdapterError::SemanticIdentifierOverflow)
}

/// Computes a per-CPU timer scope: `logical_index + 1` (scope `0` is global).
///
/// Rejects wrap-around via checked arithmetic.
pub(crate) fn per_cpu_timer_scope(logical_index: u32) -> Result<u32> {
    logical_index
        .checked_add(1)
        .ok_or(AdapterError::SemanticIdentifierOverflow)
}

/// Builds a local interrupt-domain node for the given architecture profile.
///
/// Capability flags are architecture profiles, not inferred from a single IRQ.
pub(crate) fn local_interrupt_domain_node(
    architecture: ArchitectureClass,
    logical_index: u32,
    provenance: Provenance,
) -> Result<InterruptDomainNode> {
    let domain_id = local_interrupt_domain_id(architecture, logical_index)?;
    let (edge, level, active_high, active_low, msi) = match architecture {
        // x86 local APIC and Arm GIC CPU interface share the broad local profile.
        ArchitectureClass::X86_64 | ArchitectureClass::Aarch64 => (true, true, true, true, false),
        // RISC-V HLIC/RINTC: level, active-high only.
        ArchitectureClass::RiscV64 => (false, true, true, false, false),
        other => {
            return Err(AdapterError::UnsupportedSemanticArchitecture {
                architecture: other,
            });
        }
    };
    Ok(InterruptDomainNode {
        domain_id,
        class: InterruptDomainClass::Local,
        supports_edge: edge,
        supports_level: level,
        supports_active_high: active_high,
        supports_active_low: active_low,
        msi_capable: msi,
        provenance,
    })
}

/// Semantic payload used for interrupt-domain candidate uniqueness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InterruptDomainPayload {
    pub domain_id: u32,
    pub class: InterruptDomainClass,
    pub supports_edge: bool,
    pub supports_level: bool,
    pub supports_active_high: bool,
    pub supports_active_low: bool,
    pub msi_capable: bool,
}

impl InterruptDomainPayload {
    pub(crate) const fn from_node(node: &InterruptDomainNode) -> Self {
        InterruptDomainPayload {
            domain_id: node.domain_id,
            class: node.class,
            supports_edge: node.supports_edge,
            supports_level: node.supports_level,
            supports_active_high: node.supports_active_high,
            supports_active_low: node.supports_active_low,
            msi_capable: node.msi_capable,
        }
    }
}

/// Semantic payload used for timer candidate uniqueness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TimerPayload {
    pub timer_id: u32,
    pub scope: u32,
    pub frequency_hz: Option<u64>,
    pub monotonic: bool,
    pub periodic: bool,
    pub per_cpu: bool,
}

impl TimerPayload {
    pub(crate) const fn from_node(node: &TimerSourceNode) -> Self {
        TimerPayload {
            timer_id: node.timer_id,
            scope: node.scope,
            frequency_hz: node.frequency_hz,
            monotonic: node.monotonic,
            periodic: node.periodic,
            per_cpu: node.per_cpu,
        }
    }
}

/// Records an interrupt-domain candidate, reusing identical payloads and
/// rejecting conflicting ones for the same semantic key.
pub(crate) fn register_interrupt_domain_candidate<const MAX: usize>(
    slots: &mut [Option<InterruptDomainPayload>; MAX],
    count: &mut usize,
    payload: InterruptDomainPayload,
) -> Result<bool> {
    for i in 0..*count {
        if let Some(existing) = slots[i]
            && existing.domain_id == payload.domain_id
            && existing.class == payload.class
        {
            if existing == payload {
                return Ok(false); // reuse
            }
            return Err(AdapterError::ConflictingInterruptDomainCandidate {
                domain_id: payload.domain_id,
                class: payload.class,
            });
        }
    }
    if *count >= MAX {
        return Err(AdapterError::InterruptDomainCandidateCapacityExceeded);
    }
    slots[*count] = Some(payload);
    *count = count.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
    Ok(true)
}

/// Records a timer candidate, reusing identical payloads and rejecting
/// conflicting ones for the same `(timer_id, scope)` key.
pub(crate) fn register_timer_candidate<const MAX: usize>(
    slots: &mut [Option<TimerPayload>; MAX],
    count: &mut usize,
    payload: TimerPayload,
) -> Result<bool> {
    for i in 0..*count {
        if let Some(existing) = slots[i]
            && existing.timer_id == payload.timer_id
            && existing.scope == payload.scope
        {
            if existing == payload {
                return Ok(false); // reuse
            }
            return Err(AdapterError::ConflictingTimerCandidate {
                timer_id: payload.timer_id,
                scope: payload.scope,
            });
        }
    }
    if *count >= MAX {
        return Err(AdapterError::TimerCandidateCapacityExceeded);
    }
    slots[*count] = Some(payload);
    *count = count.checked_add(1).ok_or(AdapterError::CounterOverflow)?;
    Ok(true)
}

/// Emits an interrupt-domain node and records the node-count delta.
///
/// Does **not** emit evidence or service relations automatically.
pub(crate) fn emit_interrupt_domain<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    node: InterruptDomainNode,
    report: &mut AdapterReport,
) -> Result<FragmentNodeId> {
    let platform = PlatformNode::InterruptDomain(node);
    let before = builder.node_count();
    let handle = builder.add_node(platform)?;
    let after = builder.node_count();
    record_node_delta(before, after, report)?;
    Ok(handle)
}

/// Emits a timer-source node and records the node-count delta.
///
/// Does **not** emit evidence or service relations automatically.
pub(crate) fn emit_timer<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    node: TimerSourceNode,
    report: &mut AdapterReport,
) -> Result<FragmentNodeId> {
    let platform = PlatformNode::Timer(node);
    let before = builder.node_count();
    let handle = builder.add_node(platform)?;
    let after = builder.node_count();
    record_node_delta(before, after, report)?;
    Ok(handle)
}

/// Emits `subject ServedByInterruptDomain domain`.
///
/// Exact duplicates are treated as intentional reuse (no relation-count bump).
pub(crate) fn emit_served_by_interrupt_domain<const N: usize, const R: usize>(
    builder: &mut AdapterFragmentBuilder<N, R>,
    subject: FragmentNodeId,
    domain: FragmentNodeId,
    report: &mut AdapterReport,
) -> Result<()> {
    add_relation_checked(
        builder,
        FragmentRelation {
            kind: AdapterRelationKind::ServedByInterruptDomain,
            source: FragmentEndpoint::Local(subject),
            target: FragmentEndpoint::Local(domain),
        },
        report,
    )
}
