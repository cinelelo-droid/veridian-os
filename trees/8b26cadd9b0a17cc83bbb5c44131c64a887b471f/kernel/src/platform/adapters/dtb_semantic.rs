//! Foundational Device Tree CPU, memory, interrupt-domain and timer semantics
//! (P2-R4/R5).
//!
//! Emits `CpuNode`, `MemoryRegionNode`, `FirmwareNode`, and optionally
//! foundational `InterruptDomainNode` / `TimerSourceNode` under
//! [`InterruptTimerMode::Foundational`](crate::platform::adapters::semantic::InterruptTimerMode).
//!
//! Relations: `FirmwareParent`, `DescribedByFirmware`, and optionally
//! `ServedByInterruptDomain`.

#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]

use crate::platform::attributes::{
    ArchitectureClass, EnabledState, InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::node::{
    CpuNode, InterruptDomainNode, MemoryRegionNode, TimerSourceNode,
};
use crate::platform::{FirmwareSource, PlatformError, PlatformNode};

use crate::platform::adapters::contract::{AdapterOutput, AdapterReport};
use crate::platform::adapters::dtb::{DtbEnvelope, DtbEvent, DtbObjectId};
use crate::platform::adapters::dtb_pci_dma::{DtbPciDomainPolicy, decode_dtb_pci_dma};
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{AdapterFragmentBuilder, FragmentId, FragmentNodeId};
use crate::platform::adapters::pci_dma::{IommuSemanticAuthorityMap, PciDmaMode};
use crate::platform::adapters::semantic::{
    DT_TAG_ANCESTOR, DT_TAG_CPU, DT_TAG_CPUS, DT_TAG_INTERRUPT_CONTROLLER, DT_TAG_MEMORY,
    DT_TAG_ROOT, DT_TAG_TIMER, INTERRUPT_DOMAIN_ARM_GIC_GLOBAL, InterruptDomainPayload,
    InterruptTimerMode, SemanticAdapterOutput, SemanticSourceObjectId, SemanticSourceObjectMap,
    SemanticSourceObjectOrigin, TIMER_ID_ARM_HYP_PHYSICAL, TIMER_ID_ARM_HYP_VIRTUAL,
    TIMER_ID_ARM_NONSECURE_PHYSICAL, TIMER_ID_ARM_SECURE_PHYSICAL, TIMER_ID_ARM_VIRTUAL,
    TIMER_ID_RISCV_SUPERVISOR, TimerFrequencyPolicy, TimerPayload, candidate_at, checked_inc,
    emit_described_by_firmware, emit_firmware_node, emit_firmware_parent, emit_interrupt_domain,
    emit_served_by_interrupt_domain, emit_timer, inconsistent, local_interrupt_domain_node,
    per_cpu_timer_scope, provenance_for, record_node_delta, register_interrupt_domain_candidate,
    register_timer_candidate, u32_to_usize, usize_to_u32, validate_semantic_output,
};

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

/// Selects which authority owns memory availability classification for a DT
/// semantic decode.
///
/// The caller must choose explicitly. Authority is never inferred from
/// architecture, ACPI/UEFI presence, fragment order, or source instance.
///
/// There is intentionally no `Default` implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DtbMemoryAuthority {
    /// Device Tree is the selected memory-map authority.
    ///
    /// Memory nodes are validated and emitted as [`MemoryRegionNode`] with
    /// [`MemoryKind::Usable`].
    DeviceTree,
    /// An external system map (UEFI `GetMemoryMap`, E820, hypervisor map, …)
    /// is the memory authority.
    ///
    /// Memory nodes remain as firmware structure only: validated, not emitted
    /// as model memory regions, so a second memory authority is never created.
    ExternalSystemMap,
}

/// Configuration for foundational DTB semantic decoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DtbSemanticConfig {
    architecture: ArchitectureClass,
    memory_authority: DtbMemoryAuthority,
    interrupt_timer_mode: InterruptTimerMode,
    timer_frequency_policy: TimerFrequencyPolicy,
    pci_dma_mode: PciDmaMode,
    pci_domain_policy: DtbPciDomainPolicy,
}

impl DtbSemanticConfig {
    /// Creates a configuration for a supported architecture class.
    ///
    /// Accepts only `X86_64`, `Aarch64`, and `RiscV64`.
    /// Boot CPU id is taken from [`DtbHeader::boot_cpu_id`](crate::platform::adapters::dtb::DtbHeader::boot_cpu_id).
    ///
    /// `memory_authority`, `interrupt_timer_mode`, `timer_frequency_policy`,
    /// `pci_dma_mode`, and `pci_domain_policy` must be chosen by the caller;
    /// there are no silent defaults.
    pub fn try_new(
        architecture: ArchitectureClass,
        memory_authority: DtbMemoryAuthority,
        interrupt_timer_mode: InterruptTimerMode,
        timer_frequency_policy: TimerFrequencyPolicy,
        pci_dma_mode: PciDmaMode,
        pci_domain_policy: DtbPciDomainPolicy,
    ) -> Result<Self> {
        match architecture {
            ArchitectureClass::X86_64 | ArchitectureClass::Aarch64 | ArchitectureClass::RiscV64 => {
                Ok(DtbSemanticConfig {
                    architecture,
                    memory_authority,
                    interrupt_timer_mode,
                    timer_frequency_policy,
                    pci_dma_mode,
                    pci_domain_policy,
                })
            }
            other => Err(AdapterError::UnsupportedSemanticArchitecture {
                architecture: other,
            }),
        }
    }

    /// Architecture class applied to emitted CPUs.
    pub const fn architecture(&self) -> ArchitectureClass {
        self.architecture
    }

    /// Memory-map authority selected for this decode.
    pub const fn memory_authority(&self) -> DtbMemoryAuthority {
        self.memory_authority
    }

    /// Interrupt-domain and timer semantic mode for this decode.
    pub const fn interrupt_timer_mode(&self) -> InterruptTimerMode {
        self.interrupt_timer_mode
    }

    /// Policy for preserving DT-known timer frequencies on model nodes.
    pub const fn timer_frequency_policy(&self) -> TimerFrequencyPolicy {
        self.timer_frequency_policy
    }

    /// PCI host / IOMMU / DMA topology mode for this decode.
    pub const fn pci_dma_mode(&self) -> PciDmaMode {
        self.pci_dma_mode
    }

    /// Device Tree PCI domain resolution policy.
    pub const fn pci_domain_policy(&self) -> DtbPciDomainPolicy {
        self.pci_domain_policy
    }
}

/// Fixed-size classification of recognized Device Tree semantic properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DtbSemanticPropertyKind {
    /// `device_type`
    DeviceType,
    /// `status`
    Status,
    /// `#address-cells`
    AddressCells,
    /// `#size-cells`
    SizeCells,
    /// `reg`
    Reg,
    /// `compatible`
    Compatible,
    /// `interrupt-controller`
    InterruptController,
    /// `#interrupt-cells`
    InterruptCells,
    /// `clock-frequency`
    ClockFrequency,
    /// `timebase-frequency`
    TimebaseFrequency,
    /// `interrupts`
    Interrupts,
    /// `interrupts-extended`
    InterruptsExtended,
    /// `interrupt-names`
    InterruptNames,
    /// `always-on`
    AlwaysOn,
    /// `phandle`
    Phandle,
    /// `linux,phandle` (legacy synonym for [`Phandle`](Self::Phandle))
    LinuxPhandle,
    /// `interrupt-parent`
    InterruptParent,
    /// `interrupt-map` (recognized; nexus translation is unsupported in R5C)
    InterruptMap,
    /// `bus-range`
    BusRange,
    /// `linux,pci-domain`
    LinuxPciDomain,
    /// `ranges`
    Ranges,
    /// `dma-ranges`
    DmaRanges,
    /// `iommu-map`
    IommuMap,
    /// `iommu-map-mask`
    IommuMapMask,
    /// `#iommu-cells`
    IommuCells,
    /// `dma-coherent`
    DmaCoherent,
    /// `iommus`
    Iommus,
    /// `msi-controller`
    MsiController,
    /// `#msi-cells`
    MsiCells,
    /// `msi-map`
    MsiMap,
    /// `msi-map-mask`
    MsiMapMask,
    /// `msi-parent`
    MsiParent,
}

/// Kind of Device Tree interrupt encoding that is not supported by R5C.
///
/// R5C implements only direct `interrupts` + effective interrupt-parent
/// resolution to a single GIC. Authoritative forms that require additional
/// translation are rejected without fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DtbInterruptEncodingKind {
    /// `interrupts-extended` is present (alone or with `interrupts`).
    ///
    /// The DTSpec gives this property precedence over `interrupts`; R5C does
    /// not yet implement its multi-controller semantics, so the decode fails
    /// rather than silently falling back to `interrupts`.
    InterruptsExtended,
    /// An `interrupt-map` nexus was encountered on the interrupt-parent path.
    InterruptNexus,
}

/// Decoded Device Tree node `status` property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DtbDecodedStatus {
    /// Absent, `"okay"`, or `"ok"`.
    Okay,
    /// `"disabled"`.
    Disabled,
    /// `"reserved"`.
    Reserved,
    /// `"fail"` or `"fail-*"`.
    Failed,
}

/// Emission counters for a successful DTB semantic decode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DtbSemanticReport {
    /// Structure nodes scanned into the record array.
    pub nodes_scanned: u32,
    /// Firmware nodes inserted or reused.
    pub firmware_nodes: u32,
    /// CPU nodes recognized under `/cpus`.
    pub cpu_nodes_recognized: u32,
    /// CPU candidates from `reg` entries.
    pub cpu_candidates: u32,
    /// `CpuNode` values emitted.
    pub cpus_emitted: u32,
    /// Emitted CPUs with `PresentButUnavailable`.
    pub cpus_present_unavailable: u32,
    /// CPU nodes skipped (failed/reserved status or non-emitted).
    pub cpu_nodes_skipped: u32,
    /// Memory nodes recognized under root.
    pub memory_nodes_recognized: u32,
    /// Memory nodes whose ranges were deferred (`ExternalSystemMap`).
    pub memory_nodes_deferred: u32,
    /// Structurally valid `reg` entries observed on okay memory nodes.
    pub memory_ranges_observed: u32,
    /// `reg` entries not emitted because memory authority is external.
    pub memory_ranges_deferred: u32,
    /// `MemoryRegionNode` values emitted.
    pub memory_regions_emitted: u32,
    /// Memory nodes skipped by status.
    pub memory_nodes_skipped: u32,
    /// Non-recognized nodes under scanned hierarchy.
    pub ignored_nodes: u32,
    /// Non-recognized properties observed.
    pub ignored_properties: u32,

    // --- P2-R5 interrupt / timer counters (zero under Disabled mode) ---
    /// Interrupt-controller nodes recognized.
    pub interrupt_controller_nodes: u32,
    /// Interrupt-domain nodes emitted.
    pub interrupt_domains_emitted: u32,
    /// Local interrupt domains emitted.
    pub local_interrupt_domains: u32,
    /// Global interrupt domains emitted.
    pub global_interrupt_domains: u32,
    /// Timer nodes recognized by compatible matching.
    pub timer_nodes_recognized: u32,
    /// Timer-source nodes emitted.
    pub timers_emitted: u32,
    /// Per-CPU timers emitted.
    pub per_cpu_timers: u32,
    /// Timer frequency values observed in DT (report-only under PortableUnknown).
    pub timer_frequency_values_observed: u32,
    /// Timer frequency values preserved on model nodes.
    pub timer_frequency_values_preserved: u32,
    /// Ancestor firmware nodes emitted solely for evidence hierarchy.
    pub selected_ancestor_firmware_nodes: u32,
    /// Interrupt-controller-like nodes ignored (unsupported).
    pub unsupported_interrupt_nodes_ignored: u32,
    /// Timer-like nodes ignored (unsupported).
    pub unsupported_timer_nodes_ignored: u32,

    // --- P2-R6 PCI / IOMMU / DMA counters (zero under Disabled mode) ---
    /// Generic PCI host nodes recognized.
    pub pci_hosts_recognized: u32,
    /// PCI host bus nodes emitted.
    pub pci_hosts_emitted: u32,
    /// Vendor/unsupported PCI hosts preserved without BusNode emission.
    pub unsupported_pci_hosts: u32,
    /// SMMUv3 / IOMMU nodes recognized.
    pub iommu_nodes_recognized: u32,
    /// IOMMU unit nodes emitted.
    pub iommu_units_emitted: u32,
    /// PCI `ranges` windows observed.
    pub pci_ranges_observed: u32,
    /// PCI `ranges` windows deferred (no MemoryRegion emission).
    pub pci_ranges_deferred: u32,
    /// `dma-ranges` windows observed.
    pub dma_windows_observed: u32,
    /// `dma-ranges` windows deferred.
    pub dma_windows_deferred: u32,
    /// `iommu-map` tuples observed.
    pub iommu_map_tuples: u32,
    /// PCI RIDs evaluated for whole-host proof.
    pub pci_rids_evaluated: u32,
    /// PCI RIDs mapped by `iommu-map`.
    pub pci_rids_mapped: u32,
    /// PCI RIDs unmapped by `iommu-map`.
    pub pci_rids_unmapped: u32,
    /// Whole-host `ManagedByIommu` relations emitted.
    pub whole_host_dma_relations_emitted: u32,
    /// Whole-host DMA topologies deferred.
    pub whole_host_dma_relations_deferred: u32,
}

// ---------------------------------------------------------------------------
// Internal records
// ---------------------------------------------------------------------------

struct DtbSemanticNodeRecord<'a> {
    object_id: DtbObjectId,
    parent: Option<usize>,
    #[allow(dead_code)]
    depth: u32,
    name: &'a [u8],
    device_type: Option<&'a [u8]>,
    status: Option<&'a [u8]>,
    address_cells: Option<u32>,
    size_cells: Option<u32>,
    reg: Option<&'a [u8]>,
    compatible: Option<&'a [u8]>,
    interrupt_controller: bool,
    interrupt_cells: Option<u32>,
    clock_frequency: Option<u32>,
    timebase_frequency: Option<u32>,
    interrupts: Option<&'a [u8]>,
    interrupts_extended: Option<&'a [u8]>,
    interrupt_names: Option<&'a [u8]>,
    always_on: bool,
    /// `phandle` property value when present.
    phandle: Option<u32>,
    /// `linux,phandle` property value when present.
    linux_phandle: Option<u32>,
    /// `interrupt-parent` phandle when present.
    interrupt_parent: Option<u32>,
    /// Raw `interrupt-map` bytes when present (not interpreted in R5C).
    interrupt_map: Option<&'a [u8]>,
    /// `bus-range` property bytes.
    bus_range: Option<&'a [u8]>,
    /// `linux,pci-domain` property bytes.
    linux_pci_domain: Option<&'a [u8]>,
    /// `ranges` property bytes.
    ranges: Option<&'a [u8]>,
    /// `dma-ranges` property bytes.
    dma_ranges: Option<&'a [u8]>,
    /// `iommu-map` property bytes.
    iommu_map: Option<&'a [u8]>,
    /// `iommu-map-mask` property bytes.
    iommu_map_mask: Option<&'a [u8]>,
    /// `#iommu-cells` value when present.
    iommu_cells: Option<u32>,
    /// `dma-coherent` boolean property.
    dma_coherent: bool,
    /// `iommus` property bytes.
    iommus: Option<&'a [u8]>,
}

#[derive(Clone, Copy)]
struct DtbCpuCandidate {
    hardware_id: u64,
    enabled: EnabledState,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    /// Record index of the CPU node in the scanned array.
    node_index: usize,
}

#[derive(Clone, Copy)]
struct DtbEmittedCpu {
    handle: FragmentNodeId,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    logical_index: u32,
    #[allow(dead_code)]
    hardware_id: u64,
    node_index: usize,
    local_domain: Option<FragmentNodeId>,
}

// ---------------------------------------------------------------------------
// Public entry
// ---------------------------------------------------------------------------

/// Decodes foundational DTB CPU and memory semantics into an atomic fragment.
///
/// Source: [`FirmwareSource::DeviceTree`].
/// Source instance: `envelope.source_instance()`.
///
/// Nesting depth is limited only by the `MAX_DT_NODES` capacity parameter,
/// `u32` depth representability, and firmware validity — not by a hidden fixed
/// stack size.
pub fn decode_dtb_semantics<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_DT_NODES: usize,
    const MAX_CPUS: usize,
    const MAX_INTERRUPT_DOMAINS: usize,
    const MAX_TIMERS: usize,
    const MAX_PCI_HOSTS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    fragment_id: FragmentId,
    envelope: &DtbEnvelope<'_>,
    config: DtbSemanticConfig,
    iommu_authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
) -> Result<SemanticAdapterOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, DtbSemanticReport>> {
    let _ = (
        MAX_INTERRUPT_DOMAINS,
        MAX_TIMERS,
        MAX_PCI_HOSTS,
        MAX_IOMMUS,
        MAX_DMA_MAPPINGS,
        config.interrupt_timer_mode(),
        config.timer_frequency_policy(),
        config.pci_dma_mode(),
        config.pci_domain_policy(),
    );
    let source = FirmwareSource::DeviceTree;
    let source_instance = envelope.source_instance();
    let boot_cpu_id = u64::from(envelope.header().boot_cpu_id());

    let mut records: [Option<DtbSemanticNodeRecord<'_>>; MAX_DT_NODES] =
        [const { None }; MAX_DT_NODES];
    let mut record_count = 0usize;
    let mut semantic = DtbSemanticReport::default();

    scan_records::<MAX_DT_NODES>(envelope, &mut records, &mut record_count, &mut semantic)?;

    if record_count == 0 {
        return Err(AdapterError::InvalidDtbRootName);
    }
    let root = record_ref(&records, 0)?;
    if root.parent.is_some() || !root.name.is_empty() {
        return Err(AdapterError::InvalidDtbRootName);
    }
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

    // Find unique /cpus under root.
    let mut cpus_idx: Option<usize> = None;
    for i in 1..record_count {
        let rec = record_ref(&records, i)?;
        if rec.parent == Some(0) && rec.name == b"cpus" {
            if cpus_idx.is_some() {
                return Err(AdapterError::DuplicateDtbCpusNode);
            }
            cpus_idx = Some(i);
        }
    }
    let cpus_idx = cpus_idx.ok_or(AdapterError::MissingDtbCpusNode)?;
    let cpus_rec = record_ref(&records, cpus_idx)?;
    let cpus_status = decode_status(cpus_rec.status, cpus_rec.object_id.byte_offset())?;
    if !matches!(cpus_status, DtbDecodedStatus::Okay) {
        return Err(AdapterError::DtbCpusNodeUnavailable);
    }
    let cpus_address_cells = cpus_rec
        .address_cells
        .ok_or(AdapterError::MissingDtbCpusAddressCells)?;
    if cpus_address_cells == 0 || cpus_address_cells > 2 {
        return Err(AdapterError::InvalidDtbCpusAddressCells {
            value: cpus_address_cells,
        });
    }
    let cpus_size_cells = cpus_rec
        .size_cells
        .ok_or(AdapterError::MissingDtbCpusSizeCells)?;
    if cpus_size_cells != 0 {
        return Err(AdapterError::InvalidDtbCpusSizeCells {
            value: cpus_size_cells,
        });
    }

    // Memory node presence (at least one structural child of root named memory/memory@*)
    let mut memory_indices: [Option<usize>; MAX_DT_NODES] = [None; MAX_DT_NODES];
    let mut memory_count = 0usize;
    for i in 1..record_count {
        let rec = record_ref(&records, i)?;
        if rec.parent == Some(0) && is_memory_name(rec.name) {
            if memory_count >= MAX_DT_NODES {
                return Err(AdapterError::DtbSemanticNodeCapacityExceeded);
            }
            memory_indices[memory_count] = Some(i);
            memory_count += 1;
        }
    }
    if memory_count == 0 {
        return Err(AdapterError::MissingDtbMemoryNode);
    }

    // Build fragment atomically after validation of structure.
    let mut builder = AdapterFragmentBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(
        fragment_id,
        source,
        source_instance,
    )?;
    let mut objects = SemanticSourceObjectMap::<MAX_OBJECTS>::try_new(source, source_instance)?;
    let mut report = AdapterReport::default();

    // Root firmware
    let root_oid = record_ref(&records, 0)?.object_id;
    let (root_fw, _) = emit_firmware_node(
        &mut builder,
        &mut objects,
        SemanticSourceObjectOrigin::DtbNode(root_oid),
        DT_TAG_ROOT,
        &mut report,
    )?;
    checked_inc(&mut semantic.firmware_nodes)?;

    // /cpus firmware
    let cpus_oid = record_ref(&records, cpus_idx)?.object_id;
    let (cpus_fw, _) = emit_firmware_node(
        &mut builder,
        &mut objects,
        SemanticSourceObjectOrigin::DtbNode(cpus_oid),
        DT_TAG_CPUS,
        &mut report,
    )?;
    checked_inc(&mut semantic.firmware_nodes)?;
    emit_firmware_parent(&mut builder, cpus_fw, root_fw, &mut report)?;

    // CPU candidates
    let mut candidates: [Option<DtbCpuCandidate>; MAX_CPUS] = [None; MAX_CPUS];
    let mut candidate_count = 0usize;

    for i in 1..record_count {
        let rec = record_ref(&records, i)?;
        if rec.parent != Some(cpus_idx) {
            continue;
        }
        if !is_cpu_name(rec.name) {
            checked_inc(&mut semantic.ignored_nodes)?;
            continue;
        }
        checked_inc(&mut semantic.cpu_nodes_recognized)?;

        let (cpu_fw, cpu_obj) = emit_firmware_node(
            &mut builder,
            &mut objects,
            SemanticSourceObjectOrigin::DtbNode(rec.object_id),
            DT_TAG_CPU,
            &mut report,
        )?;
        checked_inc(&mut semantic.firmware_nodes)?;
        emit_firmware_parent(&mut builder, cpu_fw, cpus_fw, &mut report)?;

        let status = decode_status(rec.status, rec.object_id.byte_offset())?;
        let enabled = match status {
            DtbDecodedStatus::Okay => EnabledState::Enabled,
            DtbDecodedStatus::Disabled => EnabledState::PresentButUnavailable,
            DtbDecodedStatus::Reserved | DtbDecodedStatus::Failed => {
                checked_inc(&mut semantic.cpu_nodes_skipped)?;
                continue;
            }
        };

        match rec.device_type {
            None => {
                return Err(AdapterError::MissingDtbCpuDeviceType {
                    node_offset: rec.object_id.byte_offset(),
                });
            }
            Some(dt) if dt != b"cpu" => {
                return Err(AdapterError::InvalidDtbCpuDeviceType {
                    node_offset: rec.object_id.byte_offset(),
                });
            }
            Some(_) => {}
        }
        let reg = rec.reg.ok_or(AdapterError::MissingDtbCpuReg {
            node_offset: rec.object_id.byte_offset(),
        })?;

        let entry_width = cpus_address_cells
            .checked_mul(4)
            .ok_or(AdapterError::OffsetOverflow)?;
        let reg_len = usize_to_u32(reg.len())?;
        if entry_width == 0 || !reg_len.is_multiple_of(entry_width) || reg.is_empty() {
            return Err(AdapterError::InvalidDtbCpuRegLength {
                node_offset: rec.object_id.byte_offset(),
                length: reg_len,
                entry_width,
            });
        }
        let entry_width_usize = u32_to_usize(entry_width)?;

        let mut off = 0usize;
        while off < reg.len() {
            let id = decode_cells_u64(&reg[off..off + entry_width_usize], cpus_address_cells)?;
            for j in 0..candidate_count {
                if let Some(c) = candidates[j]
                    && c.hardware_id == id
                {
                    return Err(AdapterError::DuplicateDtbCpuHardwareId { hardware_id: id });
                }
            }
            if candidate_count >= MAX_CPUS {
                return Err(AdapterError::FragmentNodeCapacityExceeded);
            }
            candidates[candidate_count] = Some(DtbCpuCandidate {
                hardware_id: id,
                enabled,
                firmware_node: cpu_fw,
                source_object: cpu_obj,
                node_index: i,
            });
            candidate_count += 1;
            checked_inc(&mut semantic.cpu_candidates)?;
            off = off
                .checked_add(entry_width_usize)
                .ok_or(AdapterError::OffsetOverflow)?;
        }
    }

    sort_cpu_candidates(&mut candidates, candidate_count)?;

    let mut emitted_cpus: [Option<DtbEmittedCpu>; MAX_CPUS] = [None; MAX_CPUS];
    let mut emitted_cpu_count = 0usize;
    let mut boot_found = false;
    for i in 0..candidate_count {
        let cand = candidate_at(candidates[i])?;
        let logical_index = usize_to_u32(i)?;
        let is_boot = cand.hardware_id == boot_cpu_id;
        if is_boot {
            boot_found = true;
        }
        let prov = provenance_for(source, source_instance, cand.source_object);
        let cpu = PlatformNode::Cpu(CpuNode::new(
            logical_index,
            cand.hardware_id,
            cand.enabled,
            is_boot,
            config.architecture(),
            prov,
        ));
        let before = builder.node_count();
        let cpu_id = builder.add_node(cpu)?;
        record_node_delta(before, builder.node_count(), &mut report)?;
        emit_described_by_firmware(&mut builder, cpu_id, cand.firmware_node, &mut report)?;
        checked_inc(&mut semantic.cpus_emitted)?;
        if cand.enabled == EnabledState::PresentButUnavailable {
            checked_inc(&mut semantic.cpus_present_unavailable)?;
        }
        if emitted_cpu_count >= MAX_CPUS {
            return Err(AdapterError::FragmentNodeCapacityExceeded);
        }
        emitted_cpus[emitted_cpu_count] = Some(DtbEmittedCpu {
            handle: cpu_id,
            firmware_node: cand.firmware_node,
            source_object: cand.source_object,
            logical_index,
            hardware_id: cand.hardware_id,
            node_index: cand.node_index,
            local_domain: None,
        });
        emitted_cpu_count += 1;
    }
    if !boot_found {
        return Err(AdapterError::BootCpuNotFound {
            hardware_id: boot_cpu_id,
        });
    }

    // Memory nodes — always recognized as firmware; region emission depends on
    // the explicit memory authority selected by the caller.
    for mi in 0..memory_count {
        let idx = candidate_at(memory_indices[mi])?;
        let rec = record_ref(&records, idx)?;
        checked_inc(&mut semantic.memory_nodes_recognized)?;

        let (mem_fw, mem_obj) = emit_firmware_node(
            &mut builder,
            &mut objects,
            SemanticSourceObjectOrigin::DtbNode(rec.object_id),
            DT_TAG_MEMORY,
            &mut report,
        )?;
        checked_inc(&mut semantic.firmware_nodes)?;
        emit_firmware_parent(&mut builder, mem_fw, root_fw, &mut report)?;

        let status = decode_status(rec.status, rec.object_id.byte_offset())?;
        if !matches!(status, DtbDecodedStatus::Okay) {
            checked_inc(&mut semantic.memory_nodes_skipped)?;
            continue;
        }
        match rec.device_type {
            None => {
                return Err(AdapterError::MissingDtbMemoryDeviceType {
                    node_offset: rec.object_id.byte_offset(),
                });
            }
            Some(dt) if dt != b"memory" => {
                return Err(AdapterError::InvalidDtbMemoryDeviceType {
                    node_offset: rec.object_id.byte_offset(),
                });
            }
            Some(_) => {}
        }

        let reg = rec.reg.ok_or(AdapterError::MissingDtbMemoryReg {
            node_offset: rec.object_id.byte_offset(),
        })?;

        let entry_cells = root_address_cells
            .checked_add(root_size_cells)
            .ok_or(AdapterError::OffsetOverflow)?;
        let entry_width = entry_cells
            .checked_mul(4)
            .ok_or(AdapterError::OffsetOverflow)?;
        let reg_len = usize_to_u32(reg.len())?;
        if entry_width == 0 || !reg_len.is_multiple_of(entry_width) || reg.is_empty() {
            return Err(AdapterError::InvalidDtbMemoryRegLength {
                node_offset: rec.object_id.byte_offset(),
                length: reg_len,
                entry_width,
            });
        }
        let entry_width_usize = u32_to_usize(entry_width)?;
        let addr_width = u32_to_usize(
            root_address_cells
                .checked_mul(4)
                .ok_or(AdapterError::OffsetOverflow)?,
        )?;
        let size_width = u32_to_usize(
            root_size_cells
                .checked_mul(4)
                .ok_or(AdapterError::OffsetOverflow)?,
        )?;

        let emit_regions = matches!(config.memory_authority(), DtbMemoryAuthority::DeviceTree);
        if !emit_regions {
            checked_inc(&mut semantic.memory_nodes_deferred)?;
        }

        let mut off = 0usize;
        while off < reg.len() {
            let entry = &reg[off..off + entry_width_usize];
            let base = decode_cells_u64(&entry[..addr_width], root_address_cells)?;
            let length =
                decode_cells_u64(&entry[addr_width..addr_width + size_width], root_size_cells)?;
            if length == 0 {
                return Err(AdapterError::ZeroLengthDtbMemoryRange {
                    node_offset: rec.object_id.byte_offset(),
                    base,
                });
            }
            if base.checked_add(length).is_none() {
                return Err(AdapterError::DtbMemoryRangeOverflow {
                    node_offset: rec.object_id.byte_offset(),
                    base,
                    length,
                });
            }
            checked_inc(&mut semantic.memory_ranges_observed)?;

            if emit_regions {
                let prov = provenance_for(source, source_instance, mem_obj);
                let mem = PlatformNode::MemoryRegion(MemoryRegionNode::new(
                    base,
                    length,
                    MemoryKind::Usable,
                    MemoryAttributes::empty(),
                    prov,
                ));
                let before = builder.node_count();
                let mem_id = builder.add_node(mem)?;
                record_node_delta(before, builder.node_count(), &mut report)?;
                emit_described_by_firmware(&mut builder, mem_id, mem_fw, &mut report)?;
                checked_inc(&mut semantic.memory_regions_emitted)?;
            } else {
                // External authority: ranges validated but not inserted.
                // Do not emit DescribedByFirmware for a region that does not exist.
                checked_inc(&mut semantic.memory_ranges_deferred)?;
            }
            off = off
                .checked_add(entry_width_usize)
                .ok_or(AdapterError::OffsetOverflow)?;
        }
    }

    // Count ignored nodes (not root, not cpus, not cpus children handled, not memory)
    for i in 1..record_count {
        let rec = record_ref(&records, i)?;
        if rec.parent == Some(0) {
            if rec.name == b"cpus" || is_memory_name(rec.name) {
                continue;
            }
            checked_inc(&mut semantic.ignored_nodes)?;
        } else if rec.parent != Some(cpus_idx) && !is_descendant_of_cpus(rec, &records, cpus_idx)? {
            checked_inc(&mut semantic.ignored_nodes)?;
        }
    }

    match config.interrupt_timer_mode() {
        InterruptTimerMode::Disabled => {}
        InterruptTimerMode::Foundational => {
            decode_dtb_interrupt_timers::<
                MAX_NODES,
                MAX_RELATIONS,
                MAX_OBJECTS,
                MAX_DT_NODES,
                MAX_CPUS,
                MAX_INTERRUPT_DOMAINS,
                MAX_TIMERS,
            >(
                config,
                &records,
                record_count,
                cpus_idx,
                root_fw,
                cpus_fw,
                &mut emitted_cpus,
                emitted_cpu_count,
                &mut builder,
                &mut objects,
                &mut report,
                &mut semantic,
                source,
                source_instance,
            )?;
        }
    }

    // P2-R6: PCI host / SMMUv3 / iommu-map (no-op under Disabled).
    // Uses the same common DT PCI node-view scanner as R8 routing.
    {
        let view_set = crate::platform::adapters::dtb_pci_dma::scan_dtb_pci_node_views::<MAX_DT_NODES>(envelope)?;
        // Root cell counts must agree with the earlier R5C root validation.
        if view_set.root_address_cells != root_address_cells
            || view_set.root_size_cells != root_size_cells
        {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        let pci_dma = decode_dtb_pci_dma::<
            MAX_NODES,
            MAX_RELATIONS,
            MAX_OBJECTS,
            MAX_PCI_HOSTS,
            MAX_IOMMUS,
            MAX_DMA_MAPPINGS,
        >(
            config.architecture(),
            config.pci_dma_mode(),
            config.pci_domain_policy(),
            iommu_authority,
            view_set.as_slice(),
            root_address_cells,
            root_size_cells,
            &mut builder,
            &mut objects,
            &mut report,
            |object_id, tag, builder, objects, report| {
                emit_firmware_node(
                    builder,
                    objects,
                    SemanticSourceObjectOrigin::DtbNode(object_id),
                    tag,
                    report,
                )
            },
        )?;
        semantic.pci_hosts_recognized = pci_dma.pci_hosts_recognized;
        semantic.pci_hosts_emitted = pci_dma.pci_hosts_emitted;
        semantic.unsupported_pci_hosts = pci_dma.unsupported_pci_hosts;
        semantic.iommu_nodes_recognized = pci_dma.iommu_nodes_recognized;
        semantic.iommu_units_emitted = pci_dma.iommu_units_emitted;
        semantic.pci_ranges_observed = pci_dma.pci_ranges_observed;
        semantic.pci_ranges_deferred = pci_dma.pci_ranges_deferred;
        semantic.dma_windows_observed = pci_dma.dma_windows_observed;
        semantic.dma_windows_deferred = pci_dma.dma_windows_deferred;
        semantic.iommu_map_tuples = pci_dma.iommu_map_tuples;
        semantic.pci_rids_evaluated = pci_dma.pci_rids_evaluated;
        semantic.pci_rids_mapped = pci_dma.pci_rids_mapped;
        semantic.pci_rids_unmapped = pci_dma.pci_rids_unmapped;
        semantic.whole_host_dma_relations_emitted = pci_dma.whole_host_dma_relations_emitted;
        semantic.whole_host_dma_relations_deferred = pci_dma.whole_host_dma_relations_deferred;
    }

    let fragment = builder.finalize()?;
    validate_semantic_output(&fragment, &report, &objects)?;
    let adapter = AdapterOutput::new(fragment, report);
    Ok(SemanticAdapterOutput::new(adapter, objects, semantic))
}

fn record_ref<'a, 'b>(
    records: &'b [Option<DtbSemanticNodeRecord<'a>>],
    index: usize,
) -> Result<&'b DtbSemanticNodeRecord<'a>> {
    records
        .get(index)
        .and_then(|slot| slot.as_ref())
        .ok_or(AdapterError::Model(PlatformError::InconsistentModel))
}

fn record_mut<'a, 'b>(
    records: &'b mut [Option<DtbSemanticNodeRecord<'a>>],
    index: usize,
) -> Result<&'b mut DtbSemanticNodeRecord<'a>> {
    records
        .get_mut(index)
        .and_then(|slot| slot.as_mut())
        .ok_or(AdapterError::Model(PlatformError::InconsistentModel))
}

fn sort_cpu_candidates<const MAX_CPUS: usize>(
    candidates: &mut [Option<DtbCpuCandidate>; MAX_CPUS],
    count: usize,
) -> Result<()> {
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let left = candidate_at(candidates[j - 1])?.hardware_id;
            let right = candidate_at(candidates[j])?.hardware_id;
            if left <= right {
                break;
            }
            candidates.swap(j - 1, j);
            j -= 1;
        }
    }
    Ok(())
}

fn is_descendant_of_cpus(
    rec: &DtbSemanticNodeRecord<'_>,
    records: &[Option<DtbSemanticNodeRecord<'_>>],
    cpus_idx: usize,
) -> Result<bool> {
    let mut parent = rec.parent;
    while let Some(p) = parent {
        if p == cpus_idx {
            return Ok(true);
        }
        parent = record_ref(records, p)?.parent;
    }
    Ok(false)
}

// ---------------------------------------------------------------------------
// Event scan — depth tracking proportional to MAX_DT_NODES
// ---------------------------------------------------------------------------

/// Converts event depth (`root = 1`) into a zero-based open-slot index.
fn checked_depth_index(depth: u32) -> Result<usize> {
    let depth_index_u32 = depth
        .checked_sub(1)
        .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
    u32_to_usize(depth_index_u32)
}

fn scan_records<'a, const MAX_DT_NODES: usize>(
    envelope: &'a DtbEnvelope<'a>,
    records: &mut [Option<DtbSemanticNodeRecord<'a>>; MAX_DT_NODES],
    record_count: &mut usize,
    semantic: &mut DtbSemanticReport,
) -> Result<()> {
    // open_at_depth[d] holds the record index of the currently open node at
    // depth d+1 (root depth 1 → index 0). Sized by MAX_DT_NODES so nesting is
    // limited only by node capacity, never by a hidden fixed bound of 64.
    let mut open_at_depth: [Option<usize>; MAX_DT_NODES] = [None; MAX_DT_NODES];

    for event in envelope.events() {
        let event = event?;
        match event {
            DtbEvent::BeginNode(node) => {
                if *record_count >= MAX_DT_NODES {
                    return Err(AdapterError::DtbSemanticNodeCapacityExceeded);
                }
                let depth = node.depth();
                if depth < 1 {
                    return inconsistent();
                }
                let depth_index = checked_depth_index(depth)?;
                if depth_index >= MAX_DT_NODES {
                    // Nesting deeper than capacity would require more nodes than
                    // MAX_DT_NODES in a well-formed tree; report capacity, not
                    // DtbDepthOverflow (reserved for u32 depth overflow in envelope).
                    return Err(AdapterError::DtbSemanticNodeCapacityExceeded);
                }
                // Defensive: reject depth jumps (depth 1 → depth 3) and reopen
                // of an already-open level without EndNode.
                let parent = if depth_index == 0 {
                    None
                } else {
                    Some(candidate_at(open_at_depth[depth_index - 1])?)
                };
                if open_at_depth[depth_index].is_some() {
                    return inconsistent();
                }
                let idx = *record_count;
                records[idx] = Some(DtbSemanticNodeRecord {
                    object_id: node.object_id(),
                    parent,
                    depth,
                    name: node.name(),
                    device_type: None,
                    status: None,
                    address_cells: None,
                    size_cells: None,
                    reg: None,
                    compatible: None,
                    interrupt_controller: false,
                    interrupt_cells: None,
                    clock_frequency: None,
                    timebase_frequency: None,
                    interrupts: None,
                    interrupts_extended: None,
                    interrupt_names: None,
                    always_on: false,
                    phandle: None,
                    linux_phandle: None,
                    interrupt_parent: None,
                    interrupt_map: None,
                    bus_range: None,
                    linux_pci_domain: None,
                    ranges: None,
                    dma_ranges: None,
                    iommu_map: None,
                    iommu_map_mask: None,
                    iommu_cells: None,
                    dma_coherent: false,
                    iommus: None,
                });
                *record_count += 1;
                checked_inc(&mut semantic.nodes_scanned)?;
                open_at_depth[depth_index] = Some(idx);
            }
            DtbEvent::EndNode { depth, .. } => {
                let depth_index = checked_depth_index(depth)?;
                if depth_index >= MAX_DT_NODES {
                    return inconsistent();
                }
                if open_at_depth[depth_index].is_none() {
                    return inconsistent();
                }
                open_at_depth[depth_index] = None;
            }
            DtbEvent::Property(prop) => {
                let depth_index = checked_depth_index(prop.depth())?;
                if depth_index >= MAX_DT_NODES {
                    return inconsistent();
                }
                let record_index = candidate_at(open_at_depth[depth_index])?;
                let rec = record_mut(records, record_index)?;
                let name = prop.name();
                let value = prop.value();
                let node_offset = rec.object_id.byte_offset();
                if name == b"device_type" {
                    if rec.device_type.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::DeviceType,
                        });
                    }
                    rec.device_type = Some(decode_nul_string(
                        value,
                        node_offset,
                        DtbSemanticPropertyKind::DeviceType,
                    )?);
                } else if name == b"status" {
                    if rec.status.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::Status,
                        });
                    }
                    rec.status = Some(decode_nul_string(
                        value,
                        node_offset,
                        DtbSemanticPropertyKind::Status,
                    )?);
                } else if name == b"#address-cells" {
                    if rec.address_cells.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::AddressCells,
                        });
                    }
                    rec.address_cells = Some(decode_single_be_u32(value)?);
                } else if name == b"#size-cells" {
                    if rec.size_cells.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::SizeCells,
                        });
                    }
                    rec.size_cells = Some(decode_single_be_u32(value)?);
                } else if name == b"reg" {
                    if rec.reg.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::Reg,
                        });
                    }
                    rec.reg = Some(value);
                } else if name == b"compatible" {
                    if rec.compatible.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::Compatible,
                        });
                    }
                    // List validity is checked when decoded; store raw bytes.
                    rec.compatible = Some(value);
                } else if name == b"interrupt-controller" {
                    if rec.interrupt_controller {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::InterruptController,
                        });
                    }
                    if !value.is_empty() {
                        return Err(AdapterError::InvalidDtbBooleanProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::InterruptController,
                        });
                    }
                    rec.interrupt_controller = true;
                } else if name == b"#interrupt-cells" {
                    if rec.interrupt_cells.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::InterruptCells,
                        });
                    }
                    rec.interrupt_cells = Some(decode_single_be_u32(value)?);
                } else if name == b"clock-frequency" {
                    if rec.clock_frequency.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::ClockFrequency,
                        });
                    }
                    rec.clock_frequency = Some(decode_single_be_u32(value)?);
                } else if name == b"timebase-frequency" {
                    if rec.timebase_frequency.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::TimebaseFrequency,
                        });
                    }
                    rec.timebase_frequency = Some(decode_single_be_u32(value)?);
                } else if name == b"interrupts" {
                    if rec.interrupts.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::Interrupts,
                        });
                    }
                    rec.interrupts = Some(value);
                } else if name == b"interrupts-extended" {
                    if rec.interrupts_extended.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::InterruptsExtended,
                        });
                    }
                    rec.interrupts_extended = Some(value);
                } else if name == b"interrupt-names" {
                    if rec.interrupt_names.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::InterruptNames,
                        });
                    }
                    rec.interrupt_names = Some(value);
                } else if name == b"always-on" {
                    if rec.always_on {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::AlwaysOn,
                        });
                    }
                    if !value.is_empty() {
                        return Err(AdapterError::InvalidDtbBooleanProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::AlwaysOn,
                        });
                    }
                    rec.always_on = true;
                } else if name == b"phandle" {
                    if rec.phandle.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::Phandle,
                        });
                    }
                    rec.phandle = Some(decode_dtb_phandle(
                        value,
                        node_offset,
                        DtbSemanticPropertyKind::Phandle,
                    )?);
                } else if name == b"linux,phandle" {
                    if rec.linux_phandle.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::LinuxPhandle,
                        });
                    }
                    rec.linux_phandle = Some(decode_dtb_phandle(
                        value,
                        node_offset,
                        DtbSemanticPropertyKind::LinuxPhandle,
                    )?);
                } else if name == b"interrupt-parent" {
                    if rec.interrupt_parent.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::InterruptParent,
                        });
                    }
                    rec.interrupt_parent = Some(decode_dtb_phandle(
                        value,
                        node_offset,
                        DtbSemanticPropertyKind::InterruptParent,
                    )?);
                } else if name == b"interrupt-map" {
                    if rec.interrupt_map.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::InterruptMap,
                        });
                    }
                    // Lexical recognition only — R5C does not interpret the map.
                    rec.interrupt_map = Some(value);
                } else if name == b"bus-range" {
                    if rec.bus_range.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::BusRange,
                        });
                    }
                    rec.bus_range = Some(value);
                } else if name == b"linux,pci-domain" {
                    if rec.linux_pci_domain.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::LinuxPciDomain,
                        });
                    }
                    rec.linux_pci_domain = Some(value);
                } else if name == b"ranges" {
                    if rec.ranges.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::Ranges,
                        });
                    }
                    rec.ranges = Some(value);
                } else if name == b"dma-ranges" {
                    if rec.dma_ranges.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::DmaRanges,
                        });
                    }
                    rec.dma_ranges = Some(value);
                } else if name == b"iommu-map" {
                    if rec.iommu_map.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::IommuMap,
                        });
                    }
                    rec.iommu_map = Some(value);
                } else if name == b"iommu-map-mask" {
                    if rec.iommu_map_mask.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::IommuMapMask,
                        });
                    }
                    rec.iommu_map_mask = Some(value);
                } else if name == b"#iommu-cells" {
                    if rec.iommu_cells.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::IommuCells,
                        });
                    }
                    rec.iommu_cells = Some(decode_single_be_u32(value)?);
                } else if name == b"dma-coherent" {
                    if rec.dma_coherent {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::DmaCoherent,
                        });
                    }
                    if !value.is_empty() {
                        return Err(AdapterError::InvalidDtbBooleanProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::DmaCoherent,
                        });
                    }
                    rec.dma_coherent = true;
                } else if name == b"iommus" {
                    if rec.iommus.is_some() {
                        return Err(AdapterError::DuplicateDtbSemanticProperty {
                            node_offset,
                            property: DtbSemanticPropertyKind::Iommus,
                        });
                    }
                    rec.iommus = Some(value);
                } else {
                    checked_inc(&mut semantic.ignored_properties)?;
                }
            }
            DtbEvent::Nop { .. } => {}
            DtbEvent::End { .. } => {
                // Defensive: no open level may remain after FDT_END.
                for slot in open_at_depth.iter() {
                    if slot.is_some() {
                        return inconsistent();
                    }
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn is_cpu_name(name: &[u8]) -> bool {
    name == b"cpu" || name.starts_with(b"cpu@")
}

fn is_memory_name(name: &[u8]) -> bool {
    name == b"memory" || name.starts_with(b"memory@")
}

pub(crate) fn decode_nul_string(
    value: &[u8],
    node_offset: u64,
    property: DtbSemanticPropertyKind,
) -> Result<&[u8]> {
    if value.is_empty() {
        return Err(AdapterError::InvalidDtbSemanticString {
            node_offset,
            property,
        });
    }
    // Exactly one NUL-terminated string, no bytes after NUL.
    let mut nul_at = None;
    for (i, &b) in value.iter().enumerate() {
        if b == 0 {
            nul_at = Some(i);
            break;
        }
    }
    let Some(n) = nul_at else {
        return Err(AdapterError::InvalidDtbSemanticString {
            node_offset,
            property,
        });
    };
    if n + 1 != value.len() {
        return Err(AdapterError::InvalidDtbSemanticString {
            node_offset,
            property,
        });
    }
    Ok(&value[..n])
}

pub(crate) fn decode_status(raw: Option<&[u8]>, node_offset: u64) -> Result<DtbDecodedStatus> {
    let Some(s) = raw else {
        return Ok(DtbDecodedStatus::Okay);
    };
    if s == b"okay" || s == b"ok" {
        return Ok(DtbDecodedStatus::Okay);
    }
    if s == b"disabled" {
        return Ok(DtbDecodedStatus::Disabled);
    }
    if s == b"reserved" {
        return Ok(DtbDecodedStatus::Reserved);
    }
    if s == b"fail" || s.starts_with(b"fail-") {
        return Ok(DtbDecodedStatus::Failed);
    }
    Err(AdapterError::UnsupportedDtbStatus { node_offset })
}

pub(crate) fn decode_single_be_u32(value: &[u8]) -> Result<u32> {
    if value.len() != 4 {
        return Err(AdapterError::InvalidLength);
    }
    Ok(u32::from_be_bytes([value[0], value[1], value[2], value[3]]))
}

fn decode_cells_u64(cells: &[u8], cell_count: u32) -> Result<u64> {
    match cell_count {
        1 => {
            if cells.len() != 4 {
                return Err(AdapterError::InvalidLength);
            }
            Ok(u64::from(u32::from_be_bytes([
                cells[0], cells[1], cells[2], cells[3],
            ])))
        }
        2 => {
            if cells.len() != 8 {
                return Err(AdapterError::InvalidLength);
            }
            Ok(u64::from_be_bytes([
                cells[0], cells[1], cells[2], cells[3], cells[4], cells[5], cells[6], cells[7],
            ]))
        }
        0 => Err(AdapterError::UnsupportedDtbCellCount { count: 0 }),
        other => Err(AdapterError::UnsupportedDtbCellCount { count: other }),
    }
}

// ---------------------------------------------------------------------------
// P2-R5 — DT interrupt domains and timers
// ---------------------------------------------------------------------------

/// True when a NUL-terminated string list contains `expected` (without NUL).
fn string_list_contains(value: &[u8], expected: &[u8]) -> Result<bool> {
    if value.is_empty() || value[value.len() - 1] != 0 {
        return Err(AdapterError::InvalidDtbCompatibleList { node_offset: 0 });
    }
    let mut start = 0usize;
    let mut found_any = false;
    for i in 0..value.len() {
        if value[i] == 0 {
            if i == start {
                // empty string (intermediate or trailing double-NUL)
                if i + 1 != value.len() {
                    return Err(AdapterError::InvalidDtbCompatibleList { node_offset: 0 });
                }
                break;
            }
            found_any = true;
            if &value[start..i] == expected {
                return Ok(true);
            }
            start = i.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
        }
    }
    if !found_any {
        return Err(AdapterError::InvalidDtbCompatibleList { node_offset: 0 });
    }
    Ok(false)
}

pub(crate) fn string_list_contains_at(
    value: &[u8],
    expected: &[u8],
    node_offset: u64,
) -> Result<bool> {
    match string_list_contains(value, expected) {
        Ok(v) => Ok(v),
        Err(AdapterError::InvalidDtbCompatibleList { .. }) => {
            Err(AdapterError::InvalidDtbCompatibleList { node_offset })
        }
        Err(e) => Err(e),
    }
}

fn node_available(rec: &DtbSemanticNodeRecord<'_>) -> Result<bool> {
    match decode_status(rec.status, rec.object_id.byte_offset())? {
        DtbDecodedStatus::Okay => Ok(true),
        _ => Ok(false),
    }
}

fn firmware_tag_for_record(idx: usize, rec: &DtbSemanticNodeRecord<'_>, prefer_timer: bool) -> u32 {
    if idx == 0 {
        DT_TAG_ROOT
    } else if rec.parent == Some(0) && rec.name == b"cpus" {
        DT_TAG_CPUS
    } else if is_cpu_name(rec.name) {
        DT_TAG_CPU
    } else if is_memory_name(rec.name) {
        DT_TAG_MEMORY
    } else if rec.interrupt_controller {
        DT_TAG_INTERRUPT_CONTROLLER
    } else if prefer_timer {
        DT_TAG_TIMER
    } else {
        DT_TAG_ANCESTOR
    }
}

fn ensure_dtb_firmware_chain<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_DT_NODES: usize,
>(
    node_index: usize,
    records: &[Option<DtbSemanticNodeRecord<'_>>; MAX_DT_NODES],
    handles: &mut [Option<FragmentNodeId>; MAX_DT_NODES],
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut DtbSemanticReport,
    prefer_timer: bool,
) -> Result<FragmentNodeId> {
    if let Some(h) = handles[node_index] {
        return Ok(h);
    }

    let mut stack: [usize; MAX_DT_NODES] = [0; MAX_DT_NODES];
    let mut stack_len = 0usize;
    let mut cur = node_index;
    loop {
        if handles[cur].is_some() {
            break;
        }
        if stack_len >= MAX_DT_NODES {
            return Err(AdapterError::DtbSemanticNodeCapacityExceeded);
        }
        stack[stack_len] = cur;
        stack_len += 1;
        let rec = record_ref(records, cur)?;
        match rec.parent {
            Some(p) => cur = p,
            None => break,
        }
    }

    while stack_len > 0 {
        stack_len -= 1;
        let idx = stack[stack_len];
        if handles[idx].is_some() {
            continue;
        }
        let rec = record_ref(records, idx)?;
        let prefer = prefer_timer && idx == node_index;
        let tag = firmware_tag_for_record(idx, rec, prefer);
        let (fw, _) = emit_firmware_node(
            builder,
            objects,
            SemanticSourceObjectOrigin::DtbNode(rec.object_id),
            tag,
            report,
        )?;
        if matches!(
            tag,
            DT_TAG_ANCESTOR | DT_TAG_INTERRUPT_CONTROLLER | DT_TAG_TIMER
        ) {
            checked_inc(&mut semantic.firmware_nodes)?;
            if tag == DT_TAG_ANCESTOR {
                checked_inc(&mut semantic.selected_ancestor_firmware_nodes)?;
            }
        }
        if let Some(parent_idx) = rec.parent {
            let parent_fw =
                handles[parent_idx].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            emit_firmware_parent(builder, fw, parent_fw, report)?;
        }
        handles[idx] = Some(fw);
    }

    handles[node_index].ok_or(AdapterError::Model(PlatformError::InconsistentModel))
}

fn decode_dtb_interrupt_timers<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_DT_NODES: usize,
    const MAX_CPUS: usize,
    const MAX_INTERRUPT_DOMAINS: usize,
    const MAX_TIMERS: usize,
>(
    config: DtbSemanticConfig,
    records: &[Option<DtbSemanticNodeRecord<'_>>; MAX_DT_NODES],
    record_count: usize,
    cpus_idx: usize,
    root_fw: FragmentNodeId,
    cpus_fw: FragmentNodeId,
    emitted: &mut [Option<DtbEmittedCpu>; MAX_CPUS],
    emitted_count: usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut DtbSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
) -> Result<()> {
    match config.architecture() {
        ArchitectureClass::X86_64 => Err(AdapterError::UnsupportedDtbInterruptTimerArchitecture {
            architecture: ArchitectureClass::X86_64,
        }),
        ArchitectureClass::Aarch64 => decode_dtb_arm_interrupt_timers::<
            MAX_NODES,
            MAX_RELATIONS,
            MAX_OBJECTS,
            MAX_DT_NODES,
            MAX_CPUS,
            MAX_INTERRUPT_DOMAINS,
            MAX_TIMERS,
        >(
            config,
            records,
            record_count,
            cpus_idx,
            root_fw,
            cpus_fw,
            emitted,
            emitted_count,
            builder,
            objects,
            report,
            semantic,
            source,
            source_instance,
        ),
        ArchitectureClass::RiscV64 => decode_dtb_riscv_interrupt_timers::<
            MAX_NODES,
            MAX_RELATIONS,
            MAX_OBJECTS,
            MAX_DT_NODES,
            MAX_CPUS,
            MAX_INTERRUPT_DOMAINS,
            MAX_TIMERS,
        >(
            config,
            records,
            record_count,
            cpus_idx,
            root_fw,
            cpus_fw,
            emitted,
            emitted_count,
            builder,
            objects,
            report,
            semantic,
            source,
            source_instance,
        ),
        other => Err(AdapterError::UnsupportedSemanticArchitecture {
            architecture: other,
        }),
    }
}

/// Decoded Arm GIC class for interrupt-specifier validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DtbArmGicKind {
    V2,
    V3,
}

impl DtbArmGicKind {
    /// Public error identifier: `2` = GICv2, `3` = GICv3.
    const fn error_id(self) -> u8 {
        match self {
            DtbArmGicKind::V2 => 2,
            DtbArmGicKind::V3 => 3,
        }
    }
}

/// One binding of an effective phandle value to a scanned node record index.
#[derive(Clone, Copy)]
struct DtbPhandleBinding {
    phandle: u32,
    node_index: usize,
}

/// Validated Arm architected-timer interrupt specifier cells.
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct DtbArmTimerInterruptSpecifier {
    interrupt_type: u32,
    interrupt_number: u32,
    flags: u32,
    partition: Option<u32>,
}

/// Decode a phandle-valued property (`phandle`, `linux,phandle`, `interrupt-parent`).
///
/// Requires exactly four big-endian bytes and a non-zero value.
fn decode_dtb_phandle(
    value: &[u8],
    node_offset: u64,
    property: DtbSemanticPropertyKind,
) -> Result<u32> {
    if value.len() != 4 {
        return Err(AdapterError::InvalidDtbPhandleValue {
            node_offset,
            property,
            value: 0,
        });
    }
    let decoded = u32::from_be_bytes([value[0], value[1], value[2], value[3]]);
    if decoded == 0 {
        return Err(AdapterError::InvalidDtbPhandleValue {
            node_offset,
            property,
            value: decoded,
        });
    }
    Ok(decoded)
}

/// Effective node phandle under DTSpec `phandle` / `linux,phandle` rules.
fn effective_node_phandle(record: &DtbSemanticNodeRecord<'_>) -> Result<Option<u32>> {
    match (record.phandle, record.linux_phandle) {
        (Some(p), None) | (None, Some(p)) => Ok(Some(p)),
        (Some(p), Some(l)) if p == l => Ok(Some(p)),
        (Some(p), Some(l)) => Err(AdapterError::ConflictingDtbNodePhandles {
            node_offset: record.object_id.byte_offset(),
            phandle: p,
            linux_phandle: l,
        }),
        (None, None) => Ok(None),
    }
}

/// Build a dense, deterministic phandle index after the event scan.
fn build_dtb_phandle_index<const MAX_DT_NODES: usize>(
    records: &[Option<DtbSemanticNodeRecord<'_>>; MAX_DT_NODES],
    record_count: usize,
    bindings: &mut [Option<DtbPhandleBinding>; MAX_DT_NODES],
) -> Result<usize> {
    let mut count = 0usize;
    for i in 0..record_count {
        let rec = record_ref(records, i)?;
        let Some(ph) = effective_node_phandle(rec)? else {
            continue;
        };
        for j in 0..count {
            let existing =
                bindings[j].ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            if existing.phandle == ph {
                let first = record_ref(records, existing.node_index)?;
                return Err(AdapterError::DuplicateDtbPhandle {
                    phandle: ph,
                    first_node_offset: first.object_id.byte_offset(),
                    second_node_offset: rec.object_id.byte_offset(),
                });
            }
        }
        if count >= MAX_DT_NODES {
            return Err(AdapterError::DtbSemanticNodeCapacityExceeded);
        }
        bindings[count] = Some(DtbPhandleBinding {
            phandle: ph,
            node_index: i,
        });
        count += 1;
    }
    Ok(count)
}

/// Linear, deterministic phandle → node-index lookup.
fn resolve_dtb_phandle<const MAX_DT_NODES: usize>(
    bindings: &[Option<DtbPhandleBinding>; MAX_DT_NODES],
    binding_count: usize,
    phandle: u32,
) -> Result<usize> {
    for i in 0..binding_count {
        if let Some(b) = bindings[i]
            && b.phandle == phandle
        {
            return Ok(b.node_index);
        }
    }
    Err(AdapterError::UnresolvedDtbPhandle { phandle })
}

/// Resolve the effective interrupt controller for an interrupt-generating node.
///
/// Walks `interrupt-parent` when present, otherwise the structural parent, until
/// an `interrupt-controller` is found. `interrupt-map` nexus nodes are rejected.
fn resolve_effective_interrupt_parent<const MAX_DT_NODES: usize>(
    source_node_index: usize,
    records: &[Option<DtbSemanticNodeRecord<'_>>; MAX_DT_NODES],
    record_count: usize,
    phandles: &[Option<DtbPhandleBinding>; MAX_DT_NODES],
    phandle_count: usize,
) -> Result<usize> {
    let source_offset = record_ref(records, source_node_index)?
        .object_id
        .byte_offset();
    let mut visited = [false; MAX_DT_NODES];
    let mut current = source_node_index;
    let mut hops = 0usize;

    loop {
        if hops >= MAX_DT_NODES {
            return Err(AdapterError::DtbInterruptParentCycle {
                node_offset: source_offset,
            });
        }
        if current >= record_count || current >= MAX_DT_NODES {
            return inconsistent();
        }
        if visited[current] {
            return Err(AdapterError::DtbInterruptParentCycle {
                node_offset: record_ref(records, current)?.object_id.byte_offset(),
            });
        }
        visited[current] = true;
        hops = hops.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;

        let rec = record_ref(records, current)?;
        let next = if let Some(ph) = rec.interrupt_parent {
            resolve_dtb_phandle(phandles, phandle_count, ph)?
        } else {
            match rec.parent {
                Some(p) => p,
                None => {
                    return Err(AdapterError::MissingDtbInterruptParent {
                        node_offset: source_offset,
                    });
                }
            }
        };

        if next >= record_count {
            return inconsistent();
        }
        let next_rec = record_ref(records, next)?;
        if next_rec.interrupt_map.is_some() {
            return Err(AdapterError::UnsupportedDtbInterruptNexus {
                node_offset: next_rec.object_id.byte_offset(),
            });
        }
        if next_rec.interrupt_controller {
            return Ok(next);
        }
        current = next;
    }
}

/// Classify a GIC compatible string list; first supported entry wins.
fn classify_arm_gic(compatible: &[u8], node_offset: u64) -> Result<Option<DtbArmGicKind>> {
    if compatible.is_empty() || compatible[compatible.len() - 1] != 0 {
        return Err(AdapterError::InvalidDtbCompatibleList { node_offset });
    }
    let mut start = 0usize;
    let mut found_any = false;
    for i in 0..compatible.len() {
        if compatible[i] == 0 {
            if i == start {
                if i + 1 != compatible.len() {
                    return Err(AdapterError::InvalidDtbCompatibleList { node_offset });
                }
                break;
            }
            found_any = true;
            let entry = &compatible[start..i];
            if entry == b"arm,gic-v3" {
                return Ok(Some(DtbArmGicKind::V3));
            }
            if entry == b"arm,gic-400" || entry == b"arm,cortex-a15-gic" {
                return Ok(Some(DtbArmGicKind::V2));
            }
            start = i.checked_add(1).ok_or(AdapterError::OffsetOverflow)?;
        }
    }
    if !found_any {
        return Err(AdapterError::InvalidDtbCompatibleList { node_offset });
    }
    Ok(None)
}

fn validate_gic_interrupt_cells(
    gic_kind: DtbArmGicKind,
    cells: u32,
    node_offset: u64,
) -> Result<()> {
    let ok = match gic_kind {
        DtbArmGicKind::V2 => cells == 3,
        DtbArmGicKind::V3 => cells == 3 || cells == 4,
    };
    if ok {
        Ok(())
    } else {
        Err(AdapterError::InvalidDtbGicInterruptCells {
            node_offset,
            gic_kind: gic_kind.error_id(),
            value: cells,
        })
    }
}

fn is_arm_timer_compatible(value: &[u8], node_offset: u64) -> Result<bool> {
    Ok(
        string_list_contains_at(value, b"arm,armv8-timer", node_offset)?
            || string_list_contains_at(value, b"arm,armv7-timer", node_offset)?
            || string_list_contains_at(value, b"arm,cortex-a15-timer", node_offset)?,
    )
}

fn read_be_u32_at(bytes: &[u8], offset: usize) -> Result<u32> {
    let end = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::InvalidLength);
    }
    Ok(u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

fn decode_arm_timer_interrupt_specifier(
    entry: &[u8],
    gic_kind: DtbArmGicKind,
    interrupt_cells: u32,
    node_offset: u64,
    entry_index: u32,
) -> Result<DtbArmTimerInterruptSpecifier> {
    let expected_len = interrupt_cells
        .checked_mul(4)
        .ok_or(AdapterError::OffsetOverflow)?;
    let expected_usize = u32_to_usize(expected_len)?;
    if entry.len() != expected_usize {
        return Err(AdapterError::InvalidLength);
    }

    let interrupt_type = read_be_u32_at(entry, 0)?;
    let interrupt_number = read_be_u32_at(entry, 4)?;
    let flags = read_be_u32_at(entry, 8)?;
    let partition = if interrupt_cells == 4 {
        Some(read_be_u32_at(entry, 12)?)
    } else {
        None
    };

    match gic_kind {
        DtbArmGicKind::V2 => {
            // GICv2 architected timer: PPI only, numbers 0..15.
            if interrupt_type != 1 {
                return Err(AdapterError::InvalidDtbArmTimerInterruptType {
                    node_offset,
                    entry_index,
                    interrupt_type,
                });
            }
            if interrupt_number > 15 {
                return Err(AdapterError::InvalidDtbArmTimerInterruptNumber {
                    node_offset,
                    entry_index,
                    interrupt_number,
                });
            }
            // bits 3..0: 1/2/4/8; bits 15..8: PPI CPU mask; remaining bits zero.
            let trigger = flags & 0xF;
            let reserved_low = flags & 0xF0;
            let reserved_high = flags & 0xFFFF_0000;
            if reserved_low != 0
                || reserved_high != 0
                || !(trigger == 1 || trigger == 2 || trigger == 4 || trigger == 8)
            {
                return Err(AdapterError::InvalidDtbArmTimerInterruptFlags {
                    node_offset,
                    entry_index,
                    flags,
                });
            }
            if partition.is_some() {
                return Err(AdapterError::InvalidDtbGicInterruptCells {
                    node_offset,
                    gic_kind: gic_kind.error_id(),
                    value: interrupt_cells,
                });
            }
        }
        DtbArmGicKind::V3 => {
            // PPI (1) or EPPI (3); SPI/ESPI rejected for architected timer.
            match interrupt_type {
                1 => {
                    if interrupt_number > 15 {
                        return Err(AdapterError::InvalidDtbArmTimerInterruptNumber {
                            node_offset,
                            entry_index,
                            interrupt_number,
                        });
                    }
                }
                3 => {
                    if interrupt_number > 63 {
                        return Err(AdapterError::InvalidDtbArmTimerInterruptNumber {
                            node_offset,
                            entry_index,
                            interrupt_number,
                        });
                    }
                }
                other => {
                    return Err(AdapterError::InvalidDtbArmTimerInterruptType {
                        node_offset,
                        entry_index,
                        interrupt_type: other,
                    });
                }
            }
            // flags: 1 = edge, 4 = level; bits outside low nibble must be zero.
            let trigger = flags & 0xF;
            let reserved = flags & !0xF;
            if reserved != 0 || !(trigger == 1 || trigger == 4) {
                return Err(AdapterError::InvalidDtbArmTimerInterruptFlags {
                    node_offset,
                    entry_index,
                    flags,
                });
            }
            if let Some(part) = partition
                && part != 0
            {
                return Err(AdapterError::UnsupportedDtbPpiPartition {
                    node_offset,
                    entry_index,
                    phandle: part,
                });
            }
        }
    }

    Ok(DtbArmTimerInterruptSpecifier {
        interrupt_type,
        interrupt_number,
        flags,
        partition,
    })
}

fn decode_dtb_arm_interrupt_timers<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_DT_NODES: usize,
    const MAX_CPUS: usize,
    const MAX_INTERRUPT_DOMAINS: usize,
    const MAX_TIMERS: usize,
>(
    config: DtbSemanticConfig,
    records: &[Option<DtbSemanticNodeRecord<'_>>; MAX_DT_NODES],
    record_count: usize,
    cpus_idx: usize,
    root_fw: FragmentNodeId,
    cpus_fw: FragmentNodeId,
    emitted: &mut [Option<DtbEmittedCpu>; MAX_CPUS],
    emitted_count: usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut DtbSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
) -> Result<()> {
    let mut handles: [Option<FragmentNodeId>; MAX_DT_NODES] = [None; MAX_DT_NODES];
    handles[0] = Some(root_fw);
    handles[cpus_idx] = Some(cpus_fw);
    for i in 0..emitted_count {
        let cpu = candidate_at(emitted[i])?;
        handles[cpu.node_index] = Some(cpu.firmware_node);
    }

    // Phandle index before interrupt-controller selection.
    let mut phandle_bindings: [Option<DtbPhandleBinding>; MAX_DT_NODES] = [None; MAX_DT_NODES];
    let phandle_count = build_dtb_phandle_index(records, record_count, &mut phandle_bindings)?;

    // Find the single selected GIC controller.
    let mut gic_idx: Option<usize> = None;
    let mut gic_kind: Option<DtbArmGicKind> = None;
    for i in 0..record_count {
        let rec = record_ref(records, i)?;
        let Some(compat) = rec.compatible else {
            continue;
        };
        let kind = match classify_arm_gic(compat, rec.object_id.byte_offset())? {
            Some(k) => k,
            None => continue,
        };
        if !node_available(rec)? {
            checked_inc(&mut semantic.unsupported_interrupt_nodes_ignored)?;
            continue;
        }
        if gic_idx.is_some() {
            return Err(AdapterError::DuplicateDtbGicController);
        }
        gic_idx = Some(i);
        gic_kind = Some(kind);
        checked_inc(&mut semantic.interrupt_controller_nodes)?;
    }
    let gic_idx = gic_idx.ok_or(AdapterError::MissingDtbGicController)?;
    let gic_kind = gic_kind.ok_or(AdapterError::MissingDtbGicController)?;
    let gic = record_ref(records, gic_idx)?;
    if !gic.interrupt_controller {
        return Err(AdapterError::MissingDtbGicController);
    }
    let cells = gic.interrupt_cells.ok_or(AdapterError::InvalidLength)?;
    validate_gic_interrupt_cells(gic_kind, cells, gic.object_id.byte_offset())?;
    let reg = gic.reg.ok_or(AdapterError::InvalidLength)?;
    if reg.is_empty() {
        return Err(AdapterError::InvalidLength);
    }

    let gic_fw = ensure_dtb_firmware_chain::<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, MAX_DT_NODES>(
        gic_idx,
        records,
        &mut handles,
        builder,
        objects,
        report,
        semantic,
        false,
    )?;

    let mut domain_payloads: [Option<InterruptDomainPayload>; MAX_INTERRUPT_DOMAINS] =
        [None; MAX_INTERRUPT_DOMAINS];
    let mut domain_payload_count = 0usize;
    let mut timer_payloads: [Option<TimerPayload>; MAX_TIMERS] = [None; MAX_TIMERS];
    let mut timer_payload_count = 0usize;

    // Local domains per CPU.
    for i in 0..emitted_count {
        let cpu = candidate_at(emitted[i])?;
        let prov = provenance_for(source, source_instance, cpu.source_object);
        let node =
            local_interrupt_domain_node(ArchitectureClass::Aarch64, cpu.logical_index, prov)?;
        let payload = InterruptDomainPayload::from_node(&node);
        if register_interrupt_domain_candidate(
            &mut domain_payloads,
            &mut domain_payload_count,
            payload,
        )? {
            let handle = emit_interrupt_domain(builder, node, report)?;
            emit_described_by_firmware(builder, handle, gic_fw, report)?;
            emit_described_by_firmware(builder, handle, cpu.firmware_node, report)?;
            emit_served_by_interrupt_domain(builder, cpu.handle, handle, report)?;
            checked_inc(&mut semantic.interrupt_domains_emitted)?;
            checked_inc(&mut semantic.local_interrupt_domains)?;
            if let Some(slot) = emitted[i].as_mut() {
                slot.local_domain = Some(handle);
            }
        }
    }

    // Global GIC domain.
    {
        let gic_obj = objects
            .find_by_origin(SemanticSourceObjectOrigin::DtbNode(
                record_ref(records, gic_idx)?.object_id,
            ))
            .map(|b| b.id())
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let prov = provenance_for(source, source_instance, gic_obj);
        let node = InterruptDomainNode {
            domain_id: INTERRUPT_DOMAIN_ARM_GIC_GLOBAL,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: false,
            msi_capable: false,
            provenance: prov,
        };
        let payload = InterruptDomainPayload::from_node(&node);
        if register_interrupt_domain_candidate(
            &mut domain_payloads,
            &mut domain_payload_count,
            payload,
        )? {
            let handle = emit_interrupt_domain(builder, node, report)?;
            emit_described_by_firmware(builder, handle, gic_fw, report)?;
            checked_inc(&mut semantic.interrupt_domains_emitted)?;
            checked_inc(&mut semantic.global_interrupt_domains)?;
        }
    }

    // Architected timer: zero or one.
    let mut timer_idx: Option<usize> = None;
    for i in 0..record_count {
        let rec = record_ref(records, i)?;
        let Some(compat) = rec.compatible else {
            continue;
        };
        if !is_arm_timer_compatible(compat, rec.object_id.byte_offset())? {
            continue;
        }
        if !node_available(rec)? {
            checked_inc(&mut semantic.unsupported_timer_nodes_ignored)?;
            continue;
        }
        if timer_idx.is_some() {
            return Err(AdapterError::DuplicateDtbArchitectedTimer);
        }
        timer_idx = Some(i);
        checked_inc(&mut semantic.timer_nodes_recognized)?;
    }

    if let Some(tidx) = timer_idx {
        let trec = record_ref(records, tidx)?;
        let timer_offset = trec.object_id.byte_offset();

        // interrupts-extended has DTSpec precedence; R5C rejects without fallback.
        if trec.interrupts_extended.is_some() {
            return Err(AdapterError::UnsupportedDtbInterruptEncoding {
                node_offset: timer_offset,
                encoding: DtbInterruptEncodingKind::InterruptsExtended,
            });
        }

        // Resolve effective interrupt parent and require the selected GIC.
        let actual_controller_index = resolve_effective_interrupt_parent::<MAX_DT_NODES>(
            tidx,
            records,
            record_count,
            &phandle_bindings,
            phandle_count,
        )?;
        if actual_controller_index != gic_idx {
            let expected = record_ref(records, gic_idx)?.object_id.byte_offset();
            let actual = record_ref(records, actual_controller_index)?
                .object_id
                .byte_offset();
            return Err(AdapterError::DtbTimerInterruptParentMismatch {
                timer_node_offset: timer_offset,
                expected_controller_offset: expected,
                actual_controller_offset: actual,
            });
        }

        let interrupts = trec.interrupts.ok_or(AdapterError::InvalidLength)?;
        let entry_width = cells.checked_mul(4).ok_or(AdapterError::OffsetOverflow)?;
        let entry_width_usize = u32_to_usize(entry_width)?;
        let length_u32 = usize_to_u32(interrupts.len())?;
        if entry_width_usize == 0
            || interrupts.is_empty()
            || !interrupts.len().is_multiple_of(entry_width_usize)
        {
            return Err(AdapterError::InvalidDtbArmTimerInterruptLength {
                node_offset: timer_offset,
                length: length_u32,
                entry_width,
            });
        }
        let entry_count = interrupts.len() / entry_width_usize;
        if !(2..=5).contains(&entry_count) {
            return Err(AdapterError::InvalidDtbArmTimerInterruptLength {
                node_offset: timer_offset,
                length: length_u32,
                entry_width,
            });
        }

        // Validate every specifier before any timer emission.
        let mut specs: [Option<DtbArmTimerInterruptSpecifier>; 5] = [None; 5];
        for ei in 0..entry_count {
            let start = ei
                .checked_mul(entry_width_usize)
                .ok_or(AdapterError::OffsetOverflow)?;
            let end = start
                .checked_add(entry_width_usize)
                .ok_or(AdapterError::OffsetOverflow)?;
            let entry_index = usize_to_u32(ei)?;
            let spec = decode_arm_timer_interrupt_specifier(
                &interrupts[start..end],
                gic_kind,
                cells,
                timer_offset,
                entry_index,
            )?;
            specs[ei] = Some(spec);
        }
        // Silence unused-field lint: validation is the contract for R5C.
        let _ = specs;

        let kinds = arm_timer_kinds_from_encoding(entry_count, trec.interrupt_names, timer_offset)?;

        let freq_obs = match trec.clock_frequency {
            Some(0) => return Err(AdapterError::InvalidLength),
            Some(v) => {
                checked_inc(&mut semantic.timer_frequency_values_observed)?;
                Some(v)
            }
            None => None,
        };
        let freq_node = match config.timer_frequency_policy() {
            TimerFrequencyPolicy::PortableUnknown => None,
            TimerFrequencyPolicy::PreserveKnown => {
                if freq_obs.is_some() {
                    checked_inc(&mut semantic.timer_frequency_values_preserved)?;
                }
                freq_obs.map(u64::from)
            }
        };

        let timer_fw =
            ensure_dtb_firmware_chain::<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, MAX_DT_NODES>(
                tidx,
                records,
                &mut handles,
                builder,
                objects,
                report,
                semantic,
                true,
            )?;
        let timer_obj = objects
            .find_by_origin(SemanticSourceObjectOrigin::DtbNode(trec.object_id))
            .map(|b| b.id())
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;

        for &timer_id in kinds.iter().flatten() {
            for i in 0..emitted_count {
                let cpu = candidate_at(emitted[i])?;
                let scope = per_cpu_timer_scope(cpu.logical_index)?;
                let local = cpu
                    .local_domain
                    .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
                let prov = provenance_for(source, source_instance, timer_obj);
                let node = TimerSourceNode {
                    timer_id,
                    scope,
                    frequency_hz: freq_node,
                    monotonic: true,
                    periodic: false,
                    per_cpu: true,
                    provenance: prov,
                };
                let payload = TimerPayload::from_node(&node);
                if register_timer_candidate(&mut timer_payloads, &mut timer_payload_count, payload)?
                {
                    let handle = emit_timer(builder, node, report)?;
                    emit_described_by_firmware(builder, handle, timer_fw, report)?;
                    emit_served_by_interrupt_domain(builder, handle, local, report)?;
                    checked_inc(&mut semantic.timers_emitted)?;
                    checked_inc(&mut semantic.per_cpu_timers)?;
                }
            }
        }
    }

    Ok(())
}

fn arm_timer_kinds_from_encoding(
    entry_count: usize,
    interrupt_names: Option<&[u8]>,
    node_offset: u64,
) -> Result<[Option<u32>; 5]> {
    if let Some(names) = interrupt_names {
        return arm_timer_kinds_from_names(names, entry_count, node_offset);
    }
    // Without interrupt-names, use the secure-prefix default sequences of R5.
    let mut out = [None; 5];
    match entry_count {
        2 => {
            out[0] = Some(TIMER_ID_ARM_NONSECURE_PHYSICAL);
            out[1] = Some(TIMER_ID_ARM_VIRTUAL);
        }
        3 => {
            out[0] = Some(TIMER_ID_ARM_SECURE_PHYSICAL);
            out[1] = Some(TIMER_ID_ARM_NONSECURE_PHYSICAL);
            out[2] = Some(TIMER_ID_ARM_VIRTUAL);
        }
        4 => {
            out[0] = Some(TIMER_ID_ARM_SECURE_PHYSICAL);
            out[1] = Some(TIMER_ID_ARM_NONSECURE_PHYSICAL);
            out[2] = Some(TIMER_ID_ARM_VIRTUAL);
            out[3] = Some(TIMER_ID_ARM_HYP_PHYSICAL);
        }
        5 => {
            out[0] = Some(TIMER_ID_ARM_SECURE_PHYSICAL);
            out[1] = Some(TIMER_ID_ARM_NONSECURE_PHYSICAL);
            out[2] = Some(TIMER_ID_ARM_VIRTUAL);
            out[3] = Some(TIMER_ID_ARM_HYP_PHYSICAL);
            out[4] = Some(TIMER_ID_ARM_HYP_VIRTUAL);
        }
        _ => return Err(AdapterError::InvalidLength),
    }
    Ok(out)
}

/// Accept only exact positional prefixes of the Arm arch-timer name sequences.
fn arm_timer_kinds_from_names(
    names: &[u8],
    entry_count: usize,
    node_offset: u64,
) -> Result<[Option<u32>; 5]> {
    let mut parsed: [Option<&[u8]>; 5] = [None; 5];
    let mut count = 0usize;
    let mut start = 0usize;
    if names.is_empty() || names[names.len() - 1] != 0 {
        return Err(AdapterError::InvalidDtbTimerInterruptNames { node_offset });
    }
    for i in 0..names.len() {
        if names[i] == 0 {
            if i == start {
                return Err(AdapterError::InvalidDtbTimerInterruptNames { node_offset });
            }
            if count >= 5 {
                return Err(AdapterError::InvalidDtbTimerInterruptNames { node_offset });
            }
            parsed[count] = Some(&names[start..i]);
            count += 1;
            start = i + 1;
        }
    }
    if count != entry_count {
        return Err(AdapterError::InvalidDtbTimerInterruptNames { node_offset });
    }

    // Without secure timer: phys, virt, hyp-phys, hyp-virt (len 2..=4)
    const NO_SECURE: [&[u8]; 4] = [b"phys", b"virt", b"hyp-phys", b"hyp-virt"];
    const NO_SECURE_IDS: [u32; 4] = [
        TIMER_ID_ARM_NONSECURE_PHYSICAL,
        TIMER_ID_ARM_VIRTUAL,
        TIMER_ID_ARM_HYP_PHYSICAL,
        TIMER_ID_ARM_HYP_VIRTUAL,
    ];
    // With secure timer: sec-phys, phys, virt, hyp-phys, hyp-virt (len 3..=5)
    const WITH_SECURE: [&[u8]; 5] = [b"sec-phys", b"phys", b"virt", b"hyp-phys", b"hyp-virt"];
    const WITH_SECURE_IDS: [u32; 5] = [
        TIMER_ID_ARM_SECURE_PHYSICAL,
        TIMER_ID_ARM_NONSECURE_PHYSICAL,
        TIMER_ID_ARM_VIRTUAL,
        TIMER_ID_ARM_HYP_PHYSICAL,
        TIMER_ID_ARM_HYP_VIRTUAL,
    ];

    let mut out = [None; 5];
    if (2..=4).contains(&count) {
        let mut ok = true;
        for i in 0..count {
            let name =
                parsed[i].ok_or(AdapterError::InvalidDtbTimerInterruptNames { node_offset })?;
            if name != NO_SECURE[i] {
                ok = false;
                break;
            }
        }
        if ok {
            for i in 0..count {
                out[i] = Some(NO_SECURE_IDS[i]);
            }
            return Ok(out);
        }
    }
    if (3..=5).contains(&count) {
        let mut ok = true;
        for i in 0..count {
            let name =
                parsed[i].ok_or(AdapterError::InvalidDtbTimerInterruptNames { node_offset })?;
            if name != WITH_SECURE[i] {
                ok = false;
                break;
            }
        }
        if ok {
            for i in 0..count {
                out[i] = Some(WITH_SECURE_IDS[i]);
            }
            return Ok(out);
        }
    }

    Err(AdapterError::InvalidDtbTimerInterruptNames { node_offset })
}

fn decode_dtb_riscv_interrupt_timers<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_DT_NODES: usize,
    const MAX_CPUS: usize,
    const MAX_INTERRUPT_DOMAINS: usize,
    const MAX_TIMERS: usize,
>(
    config: DtbSemanticConfig,
    records: &[Option<DtbSemanticNodeRecord<'_>>; MAX_DT_NODES],
    record_count: usize,
    cpus_idx: usize,
    root_fw: FragmentNodeId,
    cpus_fw: FragmentNodeId,
    emitted: &mut [Option<DtbEmittedCpu>; MAX_CPUS],
    emitted_count: usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut DtbSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
) -> Result<()> {
    let mut handles: [Option<FragmentNodeId>; MAX_DT_NODES] = [None; MAX_DT_NODES];
    handles[0] = Some(root_fw);
    handles[cpus_idx] = Some(cpus_fw);
    for i in 0..emitted_count {
        let cpu = candidate_at(emitted[i])?;
        handles[cpu.node_index] = Some(cpu.firmware_node);
    }

    // timebase-frequency on /cpus.
    let cpus_rec = record_ref(records, cpus_idx)?;
    let timebase = match cpus_rec.timebase_frequency {
        None => return Err(AdapterError::MissingDtbRiscvTimebaseFrequency),
        Some(0) => return Err(AdapterError::InvalidDtbRiscvTimebaseFrequency),
        Some(v) => v,
    };
    checked_inc(&mut semantic.timer_frequency_values_observed)?;
    let freq_node = match config.timer_frequency_policy() {
        TimerFrequencyPolicy::PortableUnknown => None,
        TimerFrequencyPolicy::PreserveKnown => {
            checked_inc(&mut semantic.timer_frequency_values_preserved)?;
            Some(u64::from(timebase))
        }
    };

    let mut domain_payloads: [Option<InterruptDomainPayload>; MAX_INTERRUPT_DOMAINS] =
        [None; MAX_INTERRUPT_DOMAINS];
    let mut domain_payload_count = 0usize;
    let mut timer_payloads: [Option<TimerPayload>; MAX_TIMERS] = [None; MAX_TIMERS];
    let mut timer_payload_count = 0usize;

    // Multi-hart rejection: each emitted CPU must come from a single-reg CPU node.
    // If two emitted CPUs share node_index, the CPU node had multiple reg entries.
    for i in 0..emitted_count {
        let a = candidate_at(emitted[i])?;
        for j in (i + 1)..emitted_count {
            let b = candidate_at(emitted[j])?;
            if a.node_index == b.node_index {
                let rec = record_ref(records, a.node_index)?;
                return Err(AdapterError::UnsupportedDtbRiscvMultiHartCpuNode {
                    node_offset: rec.object_id.byte_offset(),
                });
            }
        }
    }

    for i in 0..emitted_count {
        let cpu = candidate_at(emitted[i])?;
        let cpu_rec = record_ref(records, cpu.node_index)?;

        // Exactly one direct child riscv,cpu-intc.
        let mut hlic_idx: Option<usize> = None;
        for j in 0..record_count {
            let rec = record_ref(records, j)?;
            if rec.parent != Some(cpu.node_index) {
                continue;
            }
            let Some(compat) = rec.compatible else {
                continue;
            };
            if !string_list_contains_at(compat, b"riscv,cpu-intc", rec.object_id.byte_offset())? {
                continue;
            }
            if !node_available(rec)? {
                return Err(AdapterError::MissingDtbRiscvCpuInterruptController {
                    cpu_node_offset: cpu_rec.object_id.byte_offset(),
                });
            }
            if hlic_idx.is_some() {
                return Err(AdapterError::DuplicateDtbRiscvCpuInterruptController {
                    cpu_node_offset: cpu_rec.object_id.byte_offset(),
                });
            }
            hlic_idx = Some(j);
            checked_inc(&mut semantic.interrupt_controller_nodes)?;
        }
        let hlic_idx = hlic_idx.ok_or(AdapterError::MissingDtbRiscvCpuInterruptController {
            cpu_node_offset: cpu_rec.object_id.byte_offset(),
        })?;
        let hlic = record_ref(records, hlic_idx)?;
        if !hlic.interrupt_controller {
            return Err(AdapterError::InvalidDtbBooleanProperty {
                node_offset: hlic.object_id.byte_offset(),
                property: DtbSemanticPropertyKind::InterruptController,
            });
        }
        if hlic.interrupt_cells != Some(1) {
            return Err(AdapterError::UnsupportedDtbCellCount {
                count: hlic.interrupt_cells.unwrap_or(0),
            });
        }

        let hlic_fw =
            ensure_dtb_firmware_chain::<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, MAX_DT_NODES>(
                hlic_idx,
                records,
                &mut handles,
                builder,
                objects,
                report,
                semantic,
                false,
            )?;

        let prov = provenance_for(source, source_instance, cpu.source_object);
        let node =
            local_interrupt_domain_node(ArchitectureClass::RiscV64, cpu.logical_index, prov)?;
        let payload = InterruptDomainPayload::from_node(&node);
        if register_interrupt_domain_candidate(
            &mut domain_payloads,
            &mut domain_payload_count,
            payload,
        )? {
            let handle = emit_interrupt_domain(builder, node, report)?;
            emit_described_by_firmware(builder, handle, hlic_fw, report)?;
            emit_described_by_firmware(builder, handle, cpu.firmware_node, report)?;
            emit_served_by_interrupt_domain(builder, cpu.handle, handle, report)?;
            checked_inc(&mut semantic.interrupt_domains_emitted)?;
            checked_inc(&mut semantic.local_interrupt_domains)?;
            if let Some(slot) = emitted[i].as_mut() {
                slot.local_domain = Some(handle);
            }
        }

        // Per-CPU RISC-V timer.
        let scope = per_cpu_timer_scope(cpu.logical_index)?;
        let local = candidate_at(emitted[i])?
            .local_domain
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        // Provenance: use /cpus source object for the timer (timebase authority).
        let cpus_obj = objects
            .find_by_origin(SemanticSourceObjectOrigin::DtbNode(cpus_rec.object_id))
            .map(|b| b.id())
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let prov = provenance_for(source, source_instance, cpus_obj);
        let tnode = TimerSourceNode {
            timer_id: TIMER_ID_RISCV_SUPERVISOR,
            scope,
            frequency_hz: freq_node,
            monotonic: true,
            periodic: false,
            per_cpu: true,
            provenance: prov,
        };
        let tpayload = TimerPayload::from_node(&tnode);
        if register_timer_candidate(&mut timer_payloads, &mut timer_payload_count, tpayload)? {
            let th = emit_timer(builder, tnode, report)?;
            emit_described_by_firmware(builder, th, cpus_fw, report)?;
            emit_described_by_firmware(builder, th, hlic_fw, report)?;
            emit_served_by_interrupt_domain(builder, th, local, report)?;
            checked_inc(&mut semantic.timers_emitted)?;
            checked_inc(&mut semantic.per_cpu_timers)?;
            checked_inc(&mut semantic.timer_nodes_recognized)?;
        }
    }

    Ok(())
}
