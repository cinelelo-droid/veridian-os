//! Selected ACPI MADT / SRAT / GTDT / HPET semantic decoding (P2-R4/R5).
//!
//! Emits `CpuNode`, `NumaNode`, `FirmwareNode`, and optionally foundational
//! `InterruptDomainNode` / `TimerSourceNode` under
//! [`InterruptTimerMode::Foundational`](crate::platform::adapters::semantic::InterruptTimerMode).
//!
//! Relations: `NumaParent`, `FirmwareParent`, `DescribedByFirmware`, and
//! optionally `ServedByInterruptDomain`.
//!
//! Does **not** emit buses, devices, IOMMU units, interrupt routing maps,
//! or `MemoryRegionNode` from SRAT memory affinity.

#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]

use core::iter::FusedIterator;

use crate::platform::attributes::{ArchitectureClass, EnabledState, InterruptDomainClass};
use crate::platform::node::{CpuNode, InterruptDomainNode, NumaNode, TimerSourceNode};
use crate::platform::{FirmwareSource, PlatformNode};

use crate::platform::adapters::acpi::{
    ACPI_DESCRIPTION_HEADER_LENGTH, AcpiObjectId, AcpiSignature, AcpiTableCatalogue,
    AcpiTableEnvelope,
};
use crate::platform::adapters::acpi_pci_dma::decode_acpi_pci_dma;
use crate::platform::adapters::contract::{AdapterOutput, AdapterReport};
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{AdapterFragmentBuilder, FragmentId, FragmentNodeId};
use crate::platform::adapters::pci_dma::{IommuSemanticAuthorityMap, PciDmaMode};
use crate::platform::adapters::semantic::{
    ACPI_TAG_GTDT, ACPI_TAG_HPET, ACPI_TAG_MADT, ACPI_TAG_SRAT, ACPI_TAG_SUBTABLE_BASE,
    INTERRUPT_DOMAIN_ARM_GIC_GLOBAL, INTERRUPT_DOMAIN_X86_IOAPIC_BASE, InterruptDomainPayload,
    InterruptTimerMode, SemanticAdapterOutput, SemanticSourceObjectId, SemanticSourceObjectMap,
    SemanticSourceObjectOrigin, TIMER_ID_ARM_HYP_PHYSICAL, TIMER_ID_ARM_HYP_VIRTUAL,
    TIMER_ID_ARM_NONSECURE_PHYSICAL, TIMER_ID_ARM_SECURE_PHYSICAL, TIMER_ID_ARM_VIRTUAL,
    TIMER_ID_HPET_BASE, TimerPayload, candidate_at, checked_inc, emit_described_by_firmware,
    emit_firmware_node, emit_firmware_parent, emit_interrupt_domain, emit_numa_parent,
    emit_served_by_interrupt_domain, emit_timer, local_interrupt_domain_node, per_cpu_timer_scope,
    provenance_for, record_node_delta, register_interrupt_domain_candidate,
    register_timer_candidate, usize_to_u32, usize_to_u64, validate_semantic_output,
};

const MADT_LOCAL_APIC: u8 = 0;
const MADT_IO_APIC: u8 = 1;
const MADT_X2APIC: u8 = 9;
const MADT_GICC: u8 = 0x0B;
const MADT_GICD: u8 = 0x0C;
const MADT_RINTC: u8 = 0x18;

const SRAT_LOCAL_APIC_AFFINITY: u8 = 0;
const SRAT_MEMORY_AFFINITY: u8 = 1;
const SRAT_X2APIC_AFFINITY: u8 = 2;
const SRAT_GICC_AFFINITY: u8 = 3;
const SRAT_RINTC_AFFINITY: u8 = 7;

// ---------------------------------------------------------------------------
// Public config / report
// ---------------------------------------------------------------------------

/// Configuration for selected ACPI semantic decoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcpiSemanticConfig {
    expected_architecture: ArchitectureClass,
    boot_cpu_hardware_id: u64,
    interrupt_timer_mode: InterruptTimerMode,
    pci_dma_mode: PciDmaMode,
}

impl AcpiSemanticConfig {
    /// Creates a configuration for a supported architecture class.
    ///
    /// Accepts only `X86_64`, `Aarch64`, and `RiscV64`.
    ///
    /// `interrupt_timer_mode` and `pci_dma_mode` must be chosen explicitly;
    /// there are no silent defaults.
    pub fn try_new(
        expected_architecture: ArchitectureClass,
        boot_cpu_hardware_id: u64,
        interrupt_timer_mode: InterruptTimerMode,
        pci_dma_mode: PciDmaMode,
    ) -> Result<Self> {
        match expected_architecture {
            ArchitectureClass::X86_64 | ArchitectureClass::Aarch64 | ArchitectureClass::RiscV64 => {
                Ok(AcpiSemanticConfig {
                    expected_architecture,
                    boot_cpu_hardware_id,
                    interrupt_timer_mode,
                    pci_dma_mode,
                })
            }
            other => Err(AdapterError::UnsupportedSemanticArchitecture {
                architecture: other,
            }),
        }
    }

    /// Expected platform architecture for MADT CPU structure selection.
    pub const fn expected_architecture(&self) -> ArchitectureClass {
        self.expected_architecture
    }

    /// Hardware id of the boot CPU that must appear among emitted CPUs.
    pub const fn boot_cpu_hardware_id(&self) -> u64 {
        self.boot_cpu_hardware_id
    }

    /// Interrupt-domain and timer semantic mode for this decode.
    pub const fn interrupt_timer_mode(&self) -> InterruptTimerMode {
        self.interrupt_timer_mode
    }

    /// PCI host / IOMMU / DMA topology mode for this decode.
    pub const fn pci_dma_mode(&self) -> PciDmaMode {
        self.pci_dma_mode
    }
}

/// Emission counters for a successful ACPI semantic decode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcpiSemanticReport {
    /// MADT subtables observed (all types).
    pub madt_subtables: u32,
    /// SRAT subtables observed (all types).
    pub srat_subtables: u32,
    /// Firmware nodes inserted or reused.
    pub firmware_nodes: u32,
    /// CPU candidates collected from MADT enabled/online-capable entries.
    pub cpu_candidates: u32,
    /// `CpuNode` values emitted into the fragment.
    pub cpus_emitted: u32,
    /// Emitted CPUs with `PresentButUnavailable`.
    pub cpus_present_unavailable: u32,
    /// MADT CPU entries skipped (both Enabled and OnlineCapable clear).
    pub cpu_entries_skipped: u32,
    /// Distinct NUMA domains emitted.
    pub numa_domains_emitted: u32,
    /// Enabled CPU affinity entries applied as `NumaParent`.
    pub cpu_affinities_applied: u32,
    /// Disabled CPU affinity entries preserved without `NumaParent`.
    pub disabled_cpu_affinities: u32,
    /// Enabled SRAT memory affinity entries observed (no region emission).
    pub enabled_memory_affinities: u32,
    /// Disabled SRAT memory affinity entries observed.
    pub disabled_memory_affinities: u32,
    /// Unknown MADT structure types preserved as firmware only.
    pub unknown_madt_structures: u32,
    /// Unknown SRAT structure types preserved as firmware only.
    pub unknown_srat_structures: u32,

    // --- P2-R5 interrupt / timer counters (zero under Disabled mode) ---
    /// Interrupt-domain nodes emitted.
    pub interrupt_domains_emitted: u32,
    /// Local interrupt domains emitted.
    pub local_interrupt_domains: u32,
    /// Global interrupt domains emitted.
    pub global_interrupt_domains: u32,
    /// MADT I/O APIC structures observed.
    pub ioapic_structures: u32,
    /// MADT GICD structures observed.
    pub gicd_structures: u32,
    /// Timer-source nodes emitted.
    pub timers_emitted: u32,
    /// Per-CPU timers emitted.
    pub per_cpu_timers: u32,
    /// Global timers emitted.
    pub global_timers: u32,
    /// GTDT tables selected/decoded.
    pub gtdt_tables: u32,
    /// Distinct GTDT timer kinds present (GSI non-zero).
    pub gtdt_timer_kinds_present: u32,
    /// GTDT platform timer structures deferred (preserved as firmware only).
    pub gtdt_platform_structures_deferred: u32,
    /// HPET tables observed.
    pub hpet_tables: u32,
    /// HPET timer blocks emitted.
    pub hpet_blocks_emitted: u32,

    // --- P2-R6 PCI / IOMMU / DMA counters (zero under Disabled mode) ---
    /// PCI host candidates observed (e.g. MCFG allocations).
    pub pci_hosts_observed: u32,
    /// PCI host bus nodes emitted.
    pub pci_hosts_emitted: u32,
    /// IOMMU units observed in firmware.
    pub iommu_units_observed: u32,
    /// IOMMU unit nodes emitted.
    pub iommu_units_emitted: u32,
    /// DMA mapping entries evaluated (e.g. IORT RID probes).
    pub dma_mappings_observed: u32,
    /// Whole-host `ManagedByIommu` relations emitted.
    pub whole_host_dma_relations_emitted: u32,
    /// Whole-host DMA topologies deferred (partial/multi-IOMMU/unsupported).
    pub whole_host_dma_relations_deferred: u32,
    /// MCFG allocation structures processed.
    pub mcfg_allocations: u32,
    /// IORT nodes observed.
    pub iort_nodes: u32,
    /// IORT ID mappings observed.
    pub iort_id_mappings: u32,
    /// IORT mapping chains deferred (unsupported targets / multi-hop).
    pub iort_mapping_chains_deferred: u32,
    /// DMAR remapping structures observed.
    pub dmar_structures: u32,
    /// DMAR DRHD units observed.
    pub dmar_drhd_units: u32,
    /// DMAR device scopes deferred (no per-device emission).
    pub dmar_device_scopes_deferred: u32,
    /// IVRS structures observed.
    pub ivrs_structures: u32,
    /// IVRS IVHD units observed.
    pub ivrs_ivhd_units: u32,
    /// IVRS device entries deferred (no whole-host relation from entries).
    pub ivrs_device_entries_deferred: u32,
}

// ---------------------------------------------------------------------------
// Subtable iterator
// ---------------------------------------------------------------------------

/// One ACPI subtable entry borrowed from a parent table body region.
#[derive(Clone, Copy, Debug)]
pub struct AcpiSubtable<'a> {
    table: AcpiObjectId,
    structure_type: u8,
    length: u8,
    byte_offset: u32,
    bytes: &'a [u8],
}

impl<'a> AcpiSubtable<'a> {
    /// Parent table discovery identity.
    pub const fn table(&self) -> AcpiObjectId {
        self.table
    }
    /// Subtable structure type byte.
    pub const fn structure_type(&self) -> u8 {
        self.structure_type
    }
    /// Declared subtable length in bytes.
    pub const fn length(&self) -> u8 {
        self.length
    }
    /// Byte offset of this entry from the start of the complete table.
    pub const fn byte_offset(&self) -> u32 {
        self.byte_offset
    }
    /// Borrowed subtable bytes (exactly `length` bytes).
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

/// Iterator over ACPI subtables in a contiguous body region.
///
/// After the first error, subsequent `next()` calls return `None` forever.
#[derive(Clone, Debug)]
pub struct AcpiSubtableIter<'a> {
    table: AcpiObjectId,
    body: &'a [u8],
    table_body_offset: u32,
    position: usize,
    finished: bool,
}

impl<'a> AcpiSubtableIter<'a> {
    /// Creates an iterator over `body`; `table_body_offset` is the absolute
    /// offset of `body[0]` within the complete table.
    pub fn new(table: AcpiObjectId, body: &'a [u8], table_body_offset: u32) -> Self {
        AcpiSubtableIter {
            table,
            body,
            table_body_offset,
            position: 0,
            finished: false,
        }
    }
}

impl<'a> Iterator for AcpiSubtableIter<'a> {
    type Item = Result<AcpiSubtable<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self.position >= self.body.len() {
            self.finished = true;
            return None;
        }

        let remaining = self.body.len() - self.position;
        let position_u64 = match usize_to_u64(self.position) {
            Ok(v) => v,
            Err(e) => {
                self.finished = true;
                return Some(Err(e));
            }
        };
        let remaining_u64 = match usize_to_u64(remaining) {
            Ok(v) => v,
            Err(e) => {
                self.finished = true;
                return Some(Err(e));
            }
        };
        if remaining < 2 {
            self.finished = true;
            return Some(Err(AdapterError::TruncatedInput {
                offset: u64::from(self.table_body_offset) + position_u64,
                needed: 2,
                remaining: remaining_u64,
            }));
        }

        let structure_type = self.body[self.position];
        let length = self.body[self.position + 1];
        if length < 2 {
            self.finished = true;
            return Some(Err(AdapterError::InvalidLength));
        }
        let length_usize = usize::from(length);
        if length_usize > remaining {
            self.finished = true;
            return Some(Err(AdapterError::TruncatedInput {
                offset: u64::from(self.table_body_offset) + position_u64,
                needed: u64::from(length),
                remaining: remaining_u64,
            }));
        }

        let position_u32 = match usize_to_u32(self.position) {
            Ok(v) => v,
            Err(e) => {
                self.finished = true;
                return Some(Err(e));
            }
        };
        let byte_offset = match self.table_body_offset.checked_add(position_u32) {
            Some(v) => v,
            None => {
                self.finished = true;
                return Some(Err(AdapterError::OffsetOverflow));
            }
        };

        let bytes = &self.body[self.position..self.position + length_usize];
        self.position += length_usize;

        Some(Ok(AcpiSubtable {
            table: self.table,
            structure_type,
            length,
            byte_offset,
            bytes,
        }))
    }
}

impl FusedIterator for AcpiSubtableIter<'_> {}

// ---------------------------------------------------------------------------
// Internal candidates
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AcpiCpuAffinityLocator {
    LocalApic { apic_id: u8 },
    X2Apic { x2apic_id: u32 },
    Gicc { acpi_processor_uid: u32 },
    Rintc { acpi_processor_uid: u32 },
}

impl AcpiCpuAffinityLocator {
    /// MADT structure type used for this affinity locator class.
    const fn structure_type(self) -> u8 {
        match self {
            AcpiCpuAffinityLocator::LocalApic { .. } => MADT_LOCAL_APIC,
            AcpiCpuAffinityLocator::X2Apic { .. } => MADT_X2APIC,
            AcpiCpuAffinityLocator::Gicc { .. } => MADT_GICC,
            AcpiCpuAffinityLocator::Rintc { .. } => MADT_RINTC,
        }
    }

    /// Affinity identifier used to match SRAT entries.
    ///
    /// - LocalApic → APIC ID
    /// - X2Apic → x2APIC ID
    /// - Gicc → ACPI Processor UID
    /// - Rintc → ACPI Processor UID
    const fn identifier(self) -> u64 {
        // Widening integer conversions are lossless and const-stable.
        match self {
            AcpiCpuAffinityLocator::LocalApic { apic_id } => apic_id as u64,
            AcpiCpuAffinityLocator::X2Apic { x2apic_id } => x2apic_id as u64,
            AcpiCpuAffinityLocator::Gicc { acpi_processor_uid } => acpi_processor_uid as u64,
            AcpiCpuAffinityLocator::Rintc { acpi_processor_uid } => acpi_processor_uid as u64,
        }
    }
}

#[derive(Clone, Copy)]
struct AcpiCpuCandidate {
    architecture: ArchitectureClass,
    hardware_id: u64,
    enabled: EnabledState,
    locator: AcpiCpuAffinityLocator,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
}

#[derive(Clone, Copy)]
struct EmittedCpu {
    handle: FragmentNodeId,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    architecture: ArchitectureClass,
    logical_index: u32,
    #[allow(dead_code)]
    hardware_id: u64,
    locator: AcpiCpuAffinityLocator,
    /// Local interrupt domain handle once emitted (Foundational mode).
    local_domain: Option<FragmentNodeId>,
}

#[derive(Clone, Copy)]
struct IoApicCandidate {
    id: u8,
    address: u32,
    gsi_base: u32,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
}

#[derive(Clone, Copy)]
struct GicdCandidate {
    #[allow(dead_code)]
    gic_id: u32,
    #[allow(dead_code)]
    physical_base: u64,
    #[allow(dead_code)]
    gic_version: u8,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Decodes selected ACPI MADT/SRAT semantics into an atomic adapter fragment.
///
/// Source: [`FirmwareSource::Acpi`]. Source instance: `catalogue.source_instance()`.
///
/// On error, no builder, fragment, map, or partial report is exposed.
pub fn decode_acpi_semantics<
    const MAX_TABLES: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_CPUS: usize,
    const MAX_INTERRUPT_DOMAINS: usize,
    const MAX_TIMERS: usize,
    const MAX_PCI_HOSTS: usize,
    const MAX_IOMMUS: usize,
    const MAX_DMA_MAPPINGS: usize,
>(
    fragment_id: FragmentId,
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    config: AcpiSemanticConfig,
    iommu_authority: &IommuSemanticAuthorityMap<MAX_IOMMUS>,
) -> Result<SemanticAdapterOutput<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, AcpiSemanticReport>> {
    // Capacities are explicit; zero is allowed only when Foundational mode is
    // not used for that candidate class. Always mention the consts so call
    // sites remain intentional.
    let _ = (
        MAX_INTERRUPT_DOMAINS,
        MAX_TIMERS,
        MAX_PCI_HOSTS,
        MAX_IOMMUS,
        MAX_DMA_MAPPINGS,
        config.interrupt_timer_mode(),
        config.pci_dma_mode(),
    );
    let source = FirmwareSource::Acpi;
    let source_instance = catalogue.source_instance();

    let madt = select_unique_table(catalogue, AcpiSignature::MADT, true)?
        .ok_or(AdapterError::MissingAcpiMadt)?;
    let srat = select_unique_table(catalogue, AcpiSignature::SRAT, false)?;

    let mut builder = AdapterFragmentBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(
        fragment_id,
        source,
        source_instance,
    )?;
    let mut objects = SemanticSourceObjectMap::<MAX_OBJECTS>::try_new(source, source_instance)?;
    let mut report = AdapterReport::default();
    let mut semantic = AcpiSemanticReport::default();

    // MADT table firmware node
    let (madt_fw, _) = emit_firmware_node(
        &mut builder,
        &mut objects,
        SemanticSourceObjectOrigin::AcpiTable(madt.object_id()),
        ACPI_TAG_MADT,
        &mut report,
    )?;
    checked_inc(&mut semantic.firmware_nodes)?;

    let madt_body = madt.body();
    if madt_body.len() < 8 {
        return Err(AdapterError::TruncatedInput {
            offset: u64::from(ACPI_DESCRIPTION_HEADER_LENGTH),
            needed: 8,
            remaining: usize_to_u64(madt_body.len())?,
        });
    }
    let madt_sub_body = &madt_body[8..];
    let madt_sub_offset = ACPI_DESCRIPTION_HEADER_LENGTH
        .checked_add(8)
        .ok_or(AdapterError::OffsetOverflow)?;

    let mut candidates: [Option<AcpiCpuCandidate>; MAX_CPUS] = [None; MAX_CPUS];
    let mut candidate_count = 0usize;
    let mut ioapics: [Option<IoApicCandidate>; MAX_INTERRUPT_DOMAINS] =
        [None; MAX_INTERRUPT_DOMAINS];
    let mut ioapic_count = 0usize;
    let mut gicds: [Option<GicdCandidate>; MAX_INTERRUPT_DOMAINS] = [None; MAX_INTERRUPT_DOMAINS];
    let mut gicd_count = 0usize;
    let foundational = matches!(
        config.interrupt_timer_mode(),
        InterruptTimerMode::Foundational
    );

    for entry in AcpiSubtableIter::new(madt.object_id(), madt_sub_body, madt_sub_offset) {
        let sub = entry?;
        checked_inc(&mut semantic.madt_subtables)?;

        let (sub_fw, sub_obj) = emit_firmware_node(
            &mut builder,
            &mut objects,
            SemanticSourceObjectOrigin::AcpiSubtable {
                table: madt.object_id(),
                byte_offset: sub.byte_offset(),
                structure_type: sub.structure_type(),
            },
            ACPI_TAG_SUBTABLE_BASE | u32::from(sub.structure_type()),
            &mut report,
        )?;
        checked_inc(&mut semantic.firmware_nodes)?;
        emit_firmware_parent(&mut builder, sub_fw, madt_fw, &mut report)?;

        match sub.structure_type() {
            MADT_LOCAL_APIC => process_local_apic(
                &sub,
                config,
                sub_fw,
                sub_obj,
                &mut candidates,
                &mut candidate_count,
                &mut semantic,
            )?,
            MADT_X2APIC => process_x2apic(
                &sub,
                config,
                sub_fw,
                sub_obj,
                &mut candidates,
                &mut candidate_count,
                &mut semantic,
            )?,
            MADT_GICC => process_gicc(
                &sub,
                config,
                sub_fw,
                sub_obj,
                &mut candidates,
                &mut candidate_count,
                &mut semantic,
            )?,
            MADT_RINTC => process_rintc(
                &sub,
                config,
                sub_fw,
                sub_obj,
                &mut candidates,
                &mut candidate_count,
                &mut semantic,
            )?,
            MADT_IO_APIC if foundational => collect_ioapic(
                &sub,
                config,
                sub_fw,
                sub_obj,
                &mut ioapics,
                &mut ioapic_count,
                &mut semantic,
            )?,
            MADT_GICD if foundational => collect_gicd(
                &sub,
                config,
                sub_fw,
                sub_obj,
                &mut gicds,
                &mut gicd_count,
                &mut semantic,
            )?,
            _ => checked_inc(&mut semantic.unknown_madt_structures)?,
        }
    }

    sort_candidates(&mut candidates, candidate_count)?;
    // Precedence: duplicate hardware ID first, then duplicate affinity locator.
    reject_duplicate_hardware_ids(&candidates, candidate_count)?;
    reject_duplicate_affinity_locators(&candidates, candidate_count)?;

    let mut emitted: [Option<EmittedCpu>; MAX_CPUS] = [None; MAX_CPUS];
    let mut emitted_count = 0usize;
    let mut boot_found = false;

    for i in 0..candidate_count {
        let cand = candidate_at(candidates[i])?;
        let logical_index = usize_to_u32(emitted_count)?;
        let is_boot = cand.hardware_id == config.boot_cpu_hardware_id();
        if is_boot {
            boot_found = true;
        }

        let cpu_prov = provenance_for(source, source_instance, cand.source_object);
        let cpu = PlatformNode::Cpu(CpuNode::new(
            logical_index,
            cand.hardware_id,
            cand.enabled,
            is_boot,
            cand.architecture,
            cpu_prov,
        ));
        let before = builder.node_count();
        let cpu_id = builder.add_node(cpu)?;
        record_node_delta(before, builder.node_count(), &mut report)?;
        emit_described_by_firmware(&mut builder, cpu_id, cand.firmware_node, &mut report)?;
        checked_inc(&mut semantic.cpus_emitted)?;
        if cand.enabled == EnabledState::PresentButUnavailable {
            checked_inc(&mut semantic.cpus_present_unavailable)?;
        }

        if emitted_count >= MAX_CPUS {
            return Err(AdapterError::FragmentNodeCapacityExceeded);
        }
        emitted[emitted_count] = Some(EmittedCpu {
            handle: cpu_id,
            firmware_node: cand.firmware_node,
            source_object: cand.source_object,
            architecture: cand.architecture,
            logical_index,
            hardware_id: cand.hardware_id,
            locator: cand.locator,
            local_domain: None,
        });
        emitted_count += 1;
    }

    if !boot_found {
        return Err(AdapterError::BootCpuNotFound {
            hardware_id: config.boot_cpu_hardware_id(),
        });
    }

    if let Some(srat_table) = srat {
        decode_srat(
            srat_table,
            &emitted,
            emitted_count,
            &mut builder,
            &mut objects,
            &mut report,
            &mut semantic,
            source,
            source_instance,
        )?;
    }

    if foundational {
        decode_acpi_interrupt_timers::<
            MAX_TABLES,
            MAX_NODES,
            MAX_RELATIONS,
            MAX_OBJECTS,
            MAX_CPUS,
            MAX_INTERRUPT_DOMAINS,
            MAX_TIMERS,
        >(
            catalogue,
            config,
            &mut emitted,
            emitted_count,
            &mut ioapics,
            ioapic_count,
            &gicds,
            gicd_count,
            &mut builder,
            &mut objects,
            &mut report,
            &mut semantic,
            source,
            source_instance,
        )?;
    }

    // P2-R6: PCI host / IOMMU / whole-host DMA topology (no-op under Disabled).
    let pci_dma = decode_acpi_pci_dma::<
        MAX_TABLES,
        MAX_NODES,
        MAX_RELATIONS,
        MAX_OBJECTS,
        MAX_PCI_HOSTS,
        MAX_IOMMUS,
        MAX_DMA_MAPPINGS,
    >(
        catalogue,
        config.expected_architecture(),
        config.pci_dma_mode(),
        iommu_authority,
        &mut builder,
        &mut objects,
        &mut report,
    )?;
    semantic.pci_hosts_observed = pci_dma.pci_hosts_observed;
    semantic.pci_hosts_emitted = pci_dma.pci_hosts_emitted;
    semantic.iommu_units_observed = pci_dma.iommu_units_observed;
    semantic.iommu_units_emitted = pci_dma.iommu_units_emitted;
    semantic.dma_mappings_observed = pci_dma.dma_mappings_observed;
    semantic.whole_host_dma_relations_emitted = pci_dma.whole_host_dma_relations_emitted;
    semantic.whole_host_dma_relations_deferred = pci_dma.whole_host_dma_relations_deferred;
    semantic.mcfg_allocations = pci_dma.mcfg_allocations;
    semantic.iort_nodes = pci_dma.iort_nodes;
    semantic.iort_id_mappings = pci_dma.iort_id_mappings;
    semantic.iort_mapping_chains_deferred = pci_dma.iort_mapping_chains_deferred;
    semantic.dmar_structures = pci_dma.dmar_structures;
    semantic.dmar_drhd_units = pci_dma.dmar_drhd_units;
    semantic.dmar_device_scopes_deferred = pci_dma.dmar_device_scopes_deferred;
    semantic.ivrs_structures = pci_dma.ivrs_structures;
    semantic.ivrs_ivhd_units = pci_dma.ivrs_ivhd_units;
    semantic.ivrs_device_entries_deferred = pci_dma.ivrs_device_entries_deferred;

    let fragment = builder.finalize()?;
    validate_semantic_output(&fragment, &report, &objects)?;
    let adapter = AdapterOutput::new(fragment, report);
    Ok(SemanticAdapterOutput::new(adapter, objects, semantic))
}

// ---------------------------------------------------------------------------
// Table selection
// ---------------------------------------------------------------------------

fn select_unique_table<'a, 'm, const MAX_TABLES: usize>(
    catalogue: &'a AcpiTableCatalogue<'_, 'm, MAX_TABLES>,
    signature: AcpiSignature,
    required: bool,
) -> Result<Option<&'a AcpiTableEnvelope<'m>>> {
    let mut found: Option<&AcpiTableEnvelope<'m>> = None;
    for table in catalogue.tables_with_signature(signature) {
        if found.is_some() {
            return Err(if signature == AcpiSignature::MADT {
                AdapterError::DuplicateAcpiMadt
            } else {
                AdapterError::DuplicateAcpiSrat
            });
        }
        found = Some(table);
    }
    if found.is_none() && required {
        return Err(AdapterError::MissingAcpiMadt);
    }
    Ok(found)
}

// ---------------------------------------------------------------------------
// MADT helpers
// ---------------------------------------------------------------------------

fn map_cpu_flags(flags: u32) -> Option<EnabledState> {
    let enabled = (flags & 1) != 0;
    let online_capable = (flags & 2) != 0;
    if enabled {
        Some(EnabledState::Enabled)
    } else if online_capable {
        Some(EnabledState::PresentButUnavailable)
    } else {
        None
    }
}

fn require_arch(
    config: AcpiSemanticConfig,
    actual: ArchitectureClass,
    structure_type: u8,
) -> Result<()> {
    if config.expected_architecture() != actual {
        return Err(AdapterError::AcpiCpuArchitectureMismatch {
            expected: config.expected_architecture(),
            structure_type,
        });
    }
    Ok(())
}

fn push_candidate<const MAX_CPUS: usize>(
    candidates: &mut [Option<AcpiCpuCandidate>; MAX_CPUS],
    candidate_count: &mut usize,
    candidate: AcpiCpuCandidate,
    semantic: &mut AcpiSemanticReport,
) -> Result<()> {
    if *candidate_count >= MAX_CPUS {
        return Err(AdapterError::FragmentNodeCapacityExceeded);
    }
    candidates[*candidate_count] = Some(candidate);
    *candidate_count += 1;
    checked_inc(&mut semantic.cpu_candidates)
}

fn process_local_apic<const MAX_CPUS: usize>(
    sub: &AcpiSubtable<'_>,
    config: AcpiSemanticConfig,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    candidates: &mut [Option<AcpiCpuCandidate>; MAX_CPUS],
    candidate_count: &mut usize,
    semantic: &mut AcpiSemanticReport,
) -> Result<()> {
    if sub.length() != 8 || sub.bytes().len() != 8 {
        return Err(AdapterError::InvalidLength);
    }
    require_arch(config, ArchitectureClass::X86_64, MADT_LOCAL_APIC)?;
    let apic_id = sub.bytes()[3];
    let flags = read_u32_le(sub.bytes(), 4)?;
    match map_cpu_flags(flags) {
        Some(enabled) => push_candidate(
            candidates,
            candidate_count,
            AcpiCpuCandidate {
                architecture: ArchitectureClass::X86_64,
                hardware_id: u64::from(apic_id),
                enabled,
                locator: AcpiCpuAffinityLocator::LocalApic { apic_id },
                firmware_node,
                source_object,
            },
            semantic,
        ),
        None => checked_inc(&mut semantic.cpu_entries_skipped),
    }
}

fn process_x2apic<const MAX_CPUS: usize>(
    sub: &AcpiSubtable<'_>,
    config: AcpiSemanticConfig,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    candidates: &mut [Option<AcpiCpuCandidate>; MAX_CPUS],
    candidate_count: &mut usize,
    semantic: &mut AcpiSemanticReport,
) -> Result<()> {
    if sub.length() != 16 || sub.bytes().len() < 16 {
        return Err(AdapterError::InvalidLength);
    }
    require_arch(config, ArchitectureClass::X86_64, MADT_X2APIC)?;
    let x2apic_id = read_u32_le(sub.bytes(), 4)?;
    let flags = read_u32_le(sub.bytes(), 8)?;
    match map_cpu_flags(flags) {
        Some(enabled) => push_candidate(
            candidates,
            candidate_count,
            AcpiCpuCandidate {
                architecture: ArchitectureClass::X86_64,
                hardware_id: u64::from(x2apic_id),
                enabled,
                locator: AcpiCpuAffinityLocator::X2Apic { x2apic_id },
                firmware_node,
                source_object,
            },
            semantic,
        ),
        None => checked_inc(&mut semantic.cpu_entries_skipped),
    }
}

fn process_gicc<const MAX_CPUS: usize>(
    sub: &AcpiSubtable<'_>,
    config: AcpiSemanticConfig,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    candidates: &mut [Option<AcpiCpuCandidate>; MAX_CPUS],
    candidate_count: &mut usize,
    semantic: &mut AcpiSemanticReport,
) -> Result<()> {
    if sub.length() < 76 || sub.bytes().len() < 76 {
        return Err(AdapterError::InvalidLength);
    }
    require_arch(config, ArchitectureClass::Aarch64, MADT_GICC)?;
    let uid = read_u32_le(sub.bytes(), 8)?;
    let flags = read_u32_le(sub.bytes(), 12)?;
    let mpidr = read_u64_le(sub.bytes(), 68)?;
    match map_cpu_flags(flags) {
        Some(enabled) => push_candidate(
            candidates,
            candidate_count,
            AcpiCpuCandidate {
                architecture: ArchitectureClass::Aarch64,
                hardware_id: mpidr,
                enabled,
                locator: AcpiCpuAffinityLocator::Gicc {
                    acpi_processor_uid: uid,
                },
                firmware_node,
                source_object,
            },
            semantic,
        ),
        None => checked_inc(&mut semantic.cpu_entries_skipped),
    }
}

fn process_rintc<const MAX_CPUS: usize>(
    sub: &AcpiSubtable<'_>,
    config: AcpiSemanticConfig,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    candidates: &mut [Option<AcpiCpuCandidate>; MAX_CPUS],
    candidate_count: &mut usize,
    semantic: &mut AcpiSemanticReport,
) -> Result<()> {
    if sub.length() < 36 || sub.bytes().len() < 36 {
        return Err(AdapterError::InvalidLength);
    }
    require_arch(config, ArchitectureClass::RiscV64, MADT_RINTC)?;
    let flags = read_u32_le(sub.bytes(), 4)?;
    let hart_id = read_u64_le(sub.bytes(), 8)?;
    let uid = read_u32_le(sub.bytes(), 16)?;
    match map_cpu_flags(flags) {
        Some(enabled) => push_candidate(
            candidates,
            candidate_count,
            AcpiCpuCandidate {
                architecture: ArchitectureClass::RiscV64,
                hardware_id: hart_id,
                enabled,
                locator: AcpiCpuAffinityLocator::Rintc {
                    acpi_processor_uid: uid,
                },
                firmware_node,
                source_object,
            },
            semantic,
        ),
        None => checked_inc(&mut semantic.cpu_entries_skipped),
    }
}

fn sort_candidates<const MAX_CPUS: usize>(
    candidates: &mut [Option<AcpiCpuCandidate>; MAX_CPUS],
    count: usize,
) -> Result<()> {
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let left = candidate_at(candidates[j - 1])?;
            let right = candidate_at(candidates[j])?;
            let out_of_order =
                (left.architecture, left.hardware_id) > (right.architecture, right.hardware_id);
            if !out_of_order {
                break;
            }
            candidates.swap(j - 1, j);
            j -= 1;
        }
    }
    Ok(())
}

fn reject_duplicate_hardware_ids<const MAX_CPUS: usize>(
    candidates: &[Option<AcpiCpuCandidate>; MAX_CPUS],
    count: usize,
) -> Result<()> {
    for i in 0..count {
        let a = candidate_at(candidates[i])?;
        for j in (i + 1)..count {
            let b = candidate_at(candidates[j])?;
            if a.architecture == b.architecture && a.hardware_id == b.hardware_id {
                return Err(AdapterError::DuplicateAcpiCpuHardwareId {
                    architecture: a.architecture,
                    hardware_id: a.hardware_id,
                });
            }
        }
    }
    Ok(())
}

/// Rejects candidates that share the same affinity locator identity.
///
/// GICC/RINTC SRAT affinity matches on ACPI Processor UID. Two MADT entries
/// with distinct hardware IDs but the same UID would otherwise make SRAT
/// silently select the first candidate. This check runs before emission so no
/// partial output is produced.
///
/// Precedence relative to hardware-id uniqueness: hardware ID is checked first
/// (see call site); this check only runs when hardware IDs are already unique.
fn reject_duplicate_affinity_locators<const MAX_CPUS: usize>(
    candidates: &[Option<AcpiCpuCandidate>; MAX_CPUS],
    count: usize,
) -> Result<()> {
    for i in 0..count {
        let a = candidate_at(candidates[i])?;
        for j in (i + 1)..count {
            let b = candidate_at(candidates[j])?;
            if a.locator.structure_type() == b.locator.structure_type()
                && a.locator.identifier() == b.locator.identifier()
            {
                return Err(AdapterError::DuplicateAcpiCpuAffinityLocator {
                    structure_type: a.locator.structure_type(),
                    identifier: a.locator.identifier(),
                });
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// SRAT
// ---------------------------------------------------------------------------

fn decode_srat<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_CPUS: usize,
>(
    srat_table: &AcpiTableEnvelope<'_>,
    cpus: &[Option<EmittedCpu>; MAX_CPUS],
    cpu_count: usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut AcpiSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
) -> Result<()> {
    let (srat_fw, _) = emit_firmware_node(
        builder,
        objects,
        SemanticSourceObjectOrigin::AcpiTable(srat_table.object_id()),
        ACPI_TAG_SRAT,
        report,
    )?;
    checked_inc(&mut semantic.firmware_nodes)?;

    let srat_body = srat_table.body();
    if srat_body.len() < 12 {
        return Err(AdapterError::TruncatedInput {
            offset: u64::from(ACPI_DESCRIPTION_HEADER_LENGTH),
            needed: 12,
            remaining: usize_to_u64(srat_body.len())?,
        });
    }
    let srat_sub_body = &srat_body[12..];
    let srat_sub_offset = ACPI_DESCRIPTION_HEADER_LENGTH
        .checked_add(12)
        .ok_or(AdapterError::OffsetOverflow)?;

    decode_srat_subtables::<MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, MAX_CPUS>(
        srat_table.object_id(),
        srat_sub_body,
        srat_sub_offset,
        srat_fw,
        cpus,
        cpu_count,
        builder,
        objects,
        report,
        semantic,
        source,
        source_instance,
    )
}

fn decode_srat_subtables<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_CPUS: usize,
>(
    table_id: AcpiObjectId,
    body: &[u8],
    body_offset: u32,
    srat_fw: FragmentNodeId,
    cpus: &[Option<EmittedCpu>; MAX_CPUS],
    cpu_count: usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut AcpiSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
) -> Result<()> {
    let mut domains: [Option<(u32, FragmentNodeId)>; MAX_NODES] = [None; MAX_NODES];
    let mut domain_count = 0usize;

    for entry in AcpiSubtableIter::new(table_id, body, body_offset) {
        let sub = entry?;
        checked_inc(&mut semantic.srat_subtables)?;

        let (sub_fw, sub_obj) = emit_firmware_node(
            builder,
            objects,
            SemanticSourceObjectOrigin::AcpiSubtable {
                table: table_id,
                byte_offset: sub.byte_offset(),
                structure_type: sub.structure_type(),
            },
            ACPI_TAG_SUBTABLE_BASE | u32::from(sub.structure_type()),
            report,
        )?;
        checked_inc(&mut semantic.firmware_nodes)?;
        emit_firmware_parent(builder, sub_fw, srat_fw, report)?;

        match sub.structure_type() {
            SRAT_LOCAL_APIC_AFFINITY => {
                apply_cpu_affinity(
                    &sub,
                    SRAT_LOCAL_APIC_AFFINITY,
                    16,
                    sub_fw,
                    sub_obj,
                    cpus,
                    cpu_count,
                    builder,
                    report,
                    semantic,
                    &mut domains,
                    &mut domain_count,
                    source,
                    source_instance,
                    |bytes| {
                        // Proximity: byte2 + bytes 9..11 as high bits
                        if bytes.len() < 16 {
                            return Err(AdapterError::InvalidLength);
                        }
                        let lo = u32::from(bytes[2]);
                        let hi = u32::from(bytes[9])
                            | (u32::from(bytes[10]) << 8)
                            | (u32::from(bytes[11]) << 16);
                        let domain = lo | (hi << 8);
                        let apic_id = bytes[3];
                        let flags = read_u32_le(bytes, 4)?;
                        Ok((
                            domain,
                            flags,
                            AcpiCpuAffinityLocator::LocalApic { apic_id },
                            u64::from(apic_id),
                        ))
                    },
                )?;
            }
            SRAT_X2APIC_AFFINITY => {
                apply_cpu_affinity(
                    &sub,
                    SRAT_X2APIC_AFFINITY,
                    24,
                    sub_fw,
                    sub_obj,
                    cpus,
                    cpu_count,
                    builder,
                    report,
                    semantic,
                    &mut domains,
                    &mut domain_count,
                    source,
                    source_instance,
                    |bytes| {
                        if bytes.len() < 24 {
                            return Err(AdapterError::InvalidLength);
                        }
                        let domain = read_u32_le(bytes, 4)?;
                        let x2apic_id = read_u32_le(bytes, 8)?;
                        let flags = read_u32_le(bytes, 12)?;
                        Ok((
                            domain,
                            flags,
                            AcpiCpuAffinityLocator::X2Apic { x2apic_id },
                            u64::from(x2apic_id),
                        ))
                    },
                )?;
            }
            SRAT_GICC_AFFINITY => {
                apply_cpu_affinity(
                    &sub,
                    SRAT_GICC_AFFINITY,
                    18,
                    sub_fw,
                    sub_obj,
                    cpus,
                    cpu_count,
                    builder,
                    report,
                    semantic,
                    &mut domains,
                    &mut domain_count,
                    source,
                    source_instance,
                    |bytes| {
                        if bytes.len() < 18 {
                            return Err(AdapterError::InvalidLength);
                        }
                        let domain = read_u32_le(bytes, 2)?;
                        let uid = read_u32_le(bytes, 6)?;
                        let flags = read_u32_le(bytes, 10)?;
                        Ok((
                            domain,
                            flags,
                            AcpiCpuAffinityLocator::Gicc {
                                acpi_processor_uid: uid,
                            },
                            u64::from(uid),
                        ))
                    },
                )?;
            }
            SRAT_RINTC_AFFINITY => {
                apply_cpu_affinity(
                    &sub,
                    SRAT_RINTC_AFFINITY,
                    20,
                    sub_fw,
                    sub_obj,
                    cpus,
                    cpu_count,
                    builder,
                    report,
                    semantic,
                    &mut domains,
                    &mut domain_count,
                    source,
                    source_instance,
                    |bytes| {
                        if bytes.len() < 20 {
                            return Err(AdapterError::InvalidLength);
                        }
                        let domain = read_u32_le(bytes, 4)?;
                        let uid = read_u32_le(bytes, 8)?;
                        let flags = read_u32_le(bytes, 12)?;
                        Ok((
                            domain,
                            flags,
                            AcpiCpuAffinityLocator::Rintc {
                                acpi_processor_uid: uid,
                            },
                            u64::from(uid),
                        ))
                    },
                )?;
            }
            SRAT_MEMORY_AFFINITY => {
                process_memory_affinity(&sub, semantic)?;
            }
            _ => checked_inc(&mut semantic.unknown_srat_structures)?,
        }
    }
    Ok(())
}

fn apply_cpu_affinity<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_CPUS: usize,
    F,
>(
    sub: &AcpiSubtable<'_>,
    structure_type: u8,
    expected_len: u8,
    sub_fw: FragmentNodeId,
    sub_obj: SemanticSourceObjectId,
    cpus: &[Option<EmittedCpu>; MAX_CPUS],
    cpu_count: usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    report: &mut AdapterReport,
    semantic: &mut AcpiSemanticReport,
    domains: &mut [Option<(u32, FragmentNodeId)>; MAX_NODES],
    domain_count: &mut usize,
    source: FirmwareSource,
    source_instance: u32,
    parse: F,
) -> Result<()>
where
    F: FnOnce(&[u8]) -> Result<(u32, u32, AcpiCpuAffinityLocator, u64)>,
{
    if sub.length() != expected_len {
        return Err(AdapterError::InvalidLength);
    }
    let (domain_id, flags, locator, identifier) = parse(sub.bytes())?;
    let enabled = (flags & 1) != 0;
    if !enabled {
        checked_inc(&mut semantic.disabled_cpu_affinities)?;
        return Ok(());
    }

    let mut found: Option<EmittedCpu> = None;
    for i in 0..cpu_count {
        if let Some(c) = cpus[i]
            && c.locator == locator
        {
            found = Some(c);
            break;
        }
    }
    let cpu = found.ok_or(AdapterError::UnresolvedAcpiCpuAffinity {
        structure_type,
        identifier,
    })?;

    let numa_handle = ensure_numa_domain(
        domain_id,
        sub_obj,
        domains,
        domain_count,
        builder,
        report,
        semantic,
        source,
        source_instance,
    )?;

    emit_numa_parent(builder, cpu.handle, numa_handle, report)?;
    emit_described_by_firmware(builder, numa_handle, sub_fw, report)?;
    checked_inc(&mut semantic.cpu_affinities_applied)?;
    Ok(())
}

fn ensure_numa_domain<const MAX_NODES: usize, const MAX_RELATIONS: usize>(
    domain_id: u32,
    source_object: SemanticSourceObjectId,
    domains: &mut [Option<(u32, FragmentNodeId)>; MAX_NODES],
    domain_count: &mut usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    report: &mut AdapterReport,
    semantic: &mut AcpiSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
) -> Result<FragmentNodeId> {
    for slot in 0..*domain_count {
        if let Some((id, handle)) = domains[slot]
            && id == domain_id
        {
            return Ok(handle);
        }
    }
    if *domain_count >= MAX_NODES {
        return Err(AdapterError::FragmentNodeCapacityExceeded);
    }
    let provenance = provenance_for(source, source_instance, source_object);
    let node = PlatformNode::Numa(NumaNode {
        domain_id,
        enabled: EnabledState::Enabled,
        provenance,
    });
    let before = builder.node_count();
    let handle = builder.add_node(node)?;
    let after = builder.node_count();
    record_node_delta(before, after, report)?;
    if after != before {
        checked_inc(&mut semantic.numa_domains_emitted)?;
    }
    domains[*domain_count] = Some((domain_id, handle));
    *domain_count += 1;
    Ok(handle)
}

fn process_memory_affinity(
    sub: &AcpiSubtable<'_>,
    semantic: &mut AcpiSemanticReport,
) -> Result<()> {
    if sub.length() != 40 || sub.bytes().len() < 40 {
        return Err(AdapterError::InvalidLength);
    }
    // Structurally validate required fields without emitting MemoryRegionNode.
    let _proximity = read_u32_le(sub.bytes(), 2)?;
    let base_lo = read_u32_le(sub.bytes(), 8)?;
    let base_hi = read_u32_le(sub.bytes(), 12)?;
    let len_lo = read_u32_le(sub.bytes(), 16)?;
    let len_hi = read_u32_le(sub.bytes(), 20)?;
    let flags = read_u32_le(sub.bytes(), 28)?;
    let _base = (u64::from(base_hi) << 32) | u64::from(base_lo);
    let _length = (u64::from(len_hi) << 32) | u64::from(len_lo);
    if (flags & 1) != 0 {
        checked_inc(&mut semantic.enabled_memory_affinities)
    } else {
        checked_inc(&mut semantic.disabled_memory_affinities)
    }
}

// ---------------------------------------------------------------------------
// Byte helpers
// ---------------------------------------------------------------------------

fn truncated_remaining(bytes_len: usize, offset: usize) -> Result<u64> {
    // Diagnostic only for TruncatedInput.remaining: bytes still available at
    // `offset`, or zero if the cursor is already past the end. This is not used
    // to invent addresses or hide arithmetic failures in live decoding.
    usize_to_u64(bytes_len.saturating_sub(offset))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32> {
    let end = offset.checked_add(4).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: usize_to_u64(offset)?,
            needed: 4,
            remaining: truncated_remaining(bytes.len(), offset)?,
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
            remaining: truncated_remaining(bytes.len(), offset)?,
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

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16> {
    let end = offset.checked_add(2).ok_or(AdapterError::OffsetOverflow)?;
    if end > bytes.len() {
        return Err(AdapterError::TruncatedInput {
            offset: usize_to_u64(offset)?,
            needed: 2,
            remaining: truncated_remaining(bytes.len(), offset)?,
        });
    }
    Ok(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
}

// ---------------------------------------------------------------------------
// P2-R5 — interrupt domains and timers
// ---------------------------------------------------------------------------

fn collect_ioapic<const MAX_INTERRUPT_DOMAINS: usize>(
    sub: &AcpiSubtable<'_>,
    config: AcpiSemanticConfig,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    ioapics: &mut [Option<IoApicCandidate>; MAX_INTERRUPT_DOMAINS],
    ioapic_count: &mut usize,
    semantic: &mut AcpiSemanticReport,
) -> Result<()> {
    if config.expected_architecture() != ArchitectureClass::X86_64 {
        return Err(AdapterError::AcpiInterruptArchitectureMismatch {
            expected: config.expected_architecture(),
            structure_type: MADT_IO_APIC,
        });
    }
    if sub.length() != 12 || sub.bytes().len() < 12 {
        return Err(AdapterError::InvalidLength);
    }
    let id = sub.bytes()[2];
    let address = read_u32_le(sub.bytes(), 4)?;
    let gsi_base = read_u32_le(sub.bytes(), 8)?;

    for i in 0..*ioapic_count {
        let existing = candidate_at(ioapics[i])?;
        if existing.id == id {
            return Err(AdapterError::DuplicateAcpiIoApicId { id });
        }
        if existing.address == address {
            return Err(AdapterError::DuplicateAcpiIoApicAddress { address });
        }
    }
    if *ioapic_count >= MAX_INTERRUPT_DOMAINS {
        return Err(AdapterError::InterruptDomainCandidateCapacityExceeded);
    }
    ioapics[*ioapic_count] = Some(IoApicCandidate {
        id,
        address,
        gsi_base,
        firmware_node,
        source_object,
    });
    *ioapic_count = ioapic_count
        .checked_add(1)
        .ok_or(AdapterError::CounterOverflow)?;
    checked_inc(&mut semantic.ioapic_structures)?;
    Ok(())
}

fn collect_gicd<const MAX_INTERRUPT_DOMAINS: usize>(
    sub: &AcpiSubtable<'_>,
    config: AcpiSemanticConfig,
    firmware_node: FragmentNodeId,
    source_object: SemanticSourceObjectId,
    gicds: &mut [Option<GicdCandidate>; MAX_INTERRUPT_DOMAINS],
    gicd_count: &mut usize,
    semantic: &mut AcpiSemanticReport,
) -> Result<()> {
    if config.expected_architecture() != ArchitectureClass::Aarch64 {
        return Err(AdapterError::AcpiInterruptArchitectureMismatch {
            expected: config.expected_architecture(),
            structure_type: MADT_GICD,
        });
    }
    if sub.length() != 24 || sub.bytes().len() < 24 {
        return Err(AdapterError::InvalidLength);
    }
    let gic_id = read_u32_le(sub.bytes(), 4)?;
    let physical_base = read_u64_le(sub.bytes(), 8)?;
    let gic_version = sub.bytes()[20];
    if *gicd_count >= MAX_INTERRUPT_DOMAINS {
        return Err(AdapterError::InterruptDomainCandidateCapacityExceeded);
    }
    gicds[*gicd_count] = Some(GicdCandidate {
        gic_id,
        physical_base,
        gic_version,
        firmware_node,
        source_object,
    });
    *gicd_count = gicd_count
        .checked_add(1)
        .ok_or(AdapterError::CounterOverflow)?;
    checked_inc(&mut semantic.gicd_structures)?;
    Ok(())
}

fn sort_ioapics<const MAX: usize>(
    ioapics: &mut [Option<IoApicCandidate>; MAX],
    count: usize,
) -> Result<()> {
    for i in 1..count {
        let mut j = i;
        while j > 0 {
            let left = candidate_at(ioapics[j - 1])?;
            let right = candidate_at(ioapics[j])?;
            let left_key = (left.gsi_base, left.id, left.address);
            let right_key = (right.gsi_base, right.id, right.address);
            if left_key <= right_key {
                break;
            }
            ioapics.swap(j - 1, j);
            j -= 1;
        }
    }
    Ok(())
}

fn decode_acpi_interrupt_timers<
    const MAX_TABLES: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_CPUS: usize,
    const MAX_INTERRUPT_DOMAINS: usize,
    const MAX_TIMERS: usize,
>(
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    config: AcpiSemanticConfig,
    emitted: &mut [Option<EmittedCpu>; MAX_CPUS],
    emitted_count: usize,
    ioapics: &mut [Option<IoApicCandidate>; MAX_INTERRUPT_DOMAINS],
    ioapic_count: usize,
    gicds: &[Option<GicdCandidate>; MAX_INTERRUPT_DOMAINS],
    gicd_count: usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut AcpiSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
) -> Result<()> {
    let mut domain_payloads: [Option<InterruptDomainPayload>; MAX_INTERRUPT_DOMAINS] =
        [None; MAX_INTERRUPT_DOMAINS];
    let mut domain_payload_count = 0usize;
    let mut timer_payloads: [Option<TimerPayload>; MAX_TIMERS] = [None; MAX_TIMERS];
    let mut timer_payload_count = 0usize;

    // 1. Local domains per emitted CPU (logical_index ascending — already ordered).
    for i in 0..emitted_count {
        let cpu = candidate_at(emitted[i])?;
        let prov = provenance_for(source, source_instance, cpu.source_object);
        let node = local_interrupt_domain_node(cpu.architecture, cpu.logical_index, prov)?;
        let payload = InterruptDomainPayload::from_node(&node);
        if register_interrupt_domain_candidate(
            &mut domain_payloads,
            &mut domain_payload_count,
            payload,
        )? {
            let handle = emit_interrupt_domain(builder, node, report)?;
            emit_described_by_firmware(builder, handle, cpu.firmware_node, report)?;
            emit_served_by_interrupt_domain(builder, cpu.handle, handle, report)?;
            checked_inc(&mut semantic.interrupt_domains_emitted)?;
            checked_inc(&mut semantic.local_interrupt_domains)?;
            if let Some(slot) = emitted[i].as_mut() {
                slot.local_domain = Some(handle);
            }
        }
    }

    // 2. Global domains by semantic domain id.
    match config.expected_architecture() {
        ArchitectureClass::X86_64 => {
            sort_ioapics(ioapics, ioapic_count)?;
            for i in 0..ioapic_count {
                let io = candidate_at(ioapics[i])?;
                let domain_id = INTERRUPT_DOMAIN_X86_IOAPIC_BASE
                    .checked_add(u32::from(io.id))
                    .ok_or(AdapterError::SemanticIdentifierOverflow)?;
                let prov = provenance_for(source, source_instance, io.source_object);
                let node = InterruptDomainNode {
                    domain_id,
                    class: InterruptDomainClass::Global,
                    supports_edge: true,
                    supports_level: true,
                    supports_active_high: true,
                    supports_active_low: true,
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
                    emit_described_by_firmware(builder, handle, io.firmware_node, report)?;
                    checked_inc(&mut semantic.interrupt_domains_emitted)?;
                    checked_inc(&mut semantic.global_interrupt_domains)?;
                }
            }
        }
        ArchitectureClass::Aarch64 => {
            if gicd_count == 0 {
                return Err(AdapterError::MissingAcpiGicDistributor);
            }
            if gicd_count > 1 {
                return Err(AdapterError::DuplicateAcpiGicDistributor);
            }
            let gicd = candidate_at(gicds[0])?;
            let prov = provenance_for(source, source_instance, gicd.source_object);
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
                emit_described_by_firmware(builder, handle, gicd.firmware_node, report)?;
                checked_inc(&mut semantic.interrupt_domains_emitted)?;
                checked_inc(&mut semantic.global_interrupt_domains)?;
            }
        }
        ArchitectureClass::RiscV64 => {
            // Local domains only; no global RISC-V controller in R5.
        }
        other => {
            return Err(AdapterError::UnsupportedSemanticArchitecture {
                architecture: other,
            });
        }
    }

    // 3. Timers: GTDT (AArch64) and/or HPET (X86_64).
    match config.expected_architecture() {
        ArchitectureClass::Aarch64 => {
            decode_gtdt_timers::<
                MAX_TABLES,
                MAX_NODES,
                MAX_RELATIONS,
                MAX_OBJECTS,
                MAX_CPUS,
                MAX_TIMERS,
            >(
                catalogue,
                emitted,
                emitted_count,
                builder,
                objects,
                report,
                semantic,
                source,
                source_instance,
                &mut timer_payloads,
                &mut timer_payload_count,
            )?;
        }
        ArchitectureClass::X86_64 => {
            decode_hpet_timers::<MAX_TABLES, MAX_NODES, MAX_RELATIONS, MAX_OBJECTS, MAX_TIMERS>(
                catalogue,
                builder,
                objects,
                report,
                semantic,
                source,
                source_instance,
                &mut timer_payloads,
                &mut timer_payload_count,
            )?;
        }
        ArchitectureClass::RiscV64 => {
            // Reject GTDT/HPET if present.
            reject_timer_table_for_arch(catalogue, AcpiSignature::GTDT, config)?;
            reject_timer_table_for_arch(catalogue, AcpiSignature::HPET, config)?;
        }
        other => {
            return Err(AdapterError::UnsupportedSemanticArchitecture {
                architecture: other,
            });
        }
    }

    Ok(())
}

fn reject_timer_table_for_arch<const MAX_TABLES: usize>(
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    signature: AcpiSignature,
    config: AcpiSemanticConfig,
) -> Result<()> {
    if catalogue.tables_with_signature(signature).next().is_some() {
        return Err(AdapterError::AcpiTimerArchitectureMismatch {
            expected: config.expected_architecture(),
            signature: signature.bytes(),
        });
    }
    Ok(())
}

fn select_optional_unique_table<'a, 'm, const MAX_TABLES: usize>(
    catalogue: &'a AcpiTableCatalogue<'_, 'm, MAX_TABLES>,
    signature: AcpiSignature,
) -> Result<Option<&'a AcpiTableEnvelope<'m>>> {
    let mut found: Option<&AcpiTableEnvelope<'m>> = None;
    for table in catalogue.tables_with_signature(signature) {
        if found.is_some() {
            return Err(if signature == AcpiSignature::GTDT {
                AdapterError::DuplicateAcpiGtdt
            } else if signature == AcpiSignature::MADT {
                AdapterError::DuplicateAcpiMadt
            } else if signature == AcpiSignature::SRAT {
                AdapterError::DuplicateAcpiSrat
            } else {
                AdapterError::DuplicateAcpiGtdt
            });
        }
        found = Some(table);
    }
    Ok(found)
}

/// One GTDT platform timer structure (deferred in R5).
#[derive(Clone, Copy, Debug)]
pub struct AcpiGtdtPlatformTimer<'a> {
    structure_type: u8,
    length: u16,
    byte_offset: u32,
    bytes: &'a [u8],
}

impl<'a> AcpiGtdtPlatformTimer<'a> {
    /// Platform timer structure type.
    pub const fn structure_type(&self) -> u8 {
        self.structure_type
    }
    /// Declared length.
    pub const fn length(&self) -> u16 {
        self.length
    }
    /// Absolute offset from the start of the GTDT table.
    pub const fn byte_offset(&self) -> u32 {
        self.byte_offset
    }
    /// Borrowed structure bytes.
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

/// Iterator over GTDT platform timer structures.
#[derive(Clone, Debug)]
pub struct AcpiGtdtPlatformTimerIter<'a> {
    table_base_offset: u32,
    region: &'a [u8],
    position: usize,
    remaining: u32,
    finished: bool,
}

impl<'a> AcpiGtdtPlatformTimerIter<'a> {
    fn new(table_base_offset: u32, region: &'a [u8], count: u32) -> Self {
        AcpiGtdtPlatformTimerIter {
            table_base_offset,
            region,
            position: 0,
            remaining: count,
            finished: false,
        }
    }
}

impl<'a> Iterator for AcpiGtdtPlatformTimerIter<'a> {
    type Item = Result<AcpiGtdtPlatformTimer<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self.remaining == 0 {
            if self.position != self.region.len() {
                self.finished = true;
                return Some(Err(AdapterError::InvalidLength));
            }
            self.finished = true;
            return None;
        }
        if self.position >= self.region.len() {
            self.finished = true;
            return Some(Err(AdapterError::TruncatedInput {
                offset: u64::from(self.table_base_offset)
                    + match usize_to_u64(self.position) {
                        Ok(v) => v,
                        Err(e) => {
                            return Some(Err(e));
                        }
                    },
                needed: 3,
                remaining: 0,
            }));
        }
        let remaining_bytes = self.region.len() - self.position;
        if remaining_bytes < 3 {
            self.finished = true;
            return Some(Err(AdapterError::TruncatedInput {
                offset: u64::from(self.table_base_offset)
                    + match usize_to_u64(self.position) {
                        Ok(v) => v,
                        Err(e) => return Some(Err(e)),
                    },
                needed: 3,
                remaining: match usize_to_u64(remaining_bytes) {
                    Ok(v) => v,
                    Err(e) => return Some(Err(e)),
                },
            }));
        }
        let structure_type = self.region[self.position];
        let length = match read_u16_le(self.region, self.position + 1) {
            Ok(v) => v,
            Err(e) => {
                self.finished = true;
                return Some(Err(e));
            }
        };
        if length < 3 {
            self.finished = true;
            return Some(Err(AdapterError::InvalidLength));
        }
        let length_usize = usize::from(length);
        if length_usize > remaining_bytes {
            self.finished = true;
            return Some(Err(AdapterError::TruncatedInput {
                offset: u64::from(self.table_base_offset)
                    + match usize_to_u64(self.position) {
                        Ok(v) => v,
                        Err(e) => return Some(Err(e)),
                    },
                needed: u64::from(length),
                remaining: match usize_to_u64(remaining_bytes) {
                    Ok(v) => v,
                    Err(e) => return Some(Err(e)),
                },
            }));
        }
        let pos_u32 = match usize_to_u32(self.position) {
            Ok(v) => v,
            Err(e) => {
                self.finished = true;
                return Some(Err(e));
            }
        };
        let byte_offset = match self.table_base_offset.checked_add(pos_u32) {
            Some(v) => v,
            None => {
                self.finished = true;
                return Some(Err(AdapterError::OffsetOverflow));
            }
        };
        let bytes = &self.region[self.position..self.position + length_usize];
        self.position += length_usize;
        self.remaining = match self.remaining.checked_sub(1) {
            Some(v) => v,
            None => {
                self.finished = true;
                return Some(Err(AdapterError::CounterOverflow));
            }
        };
        Some(Ok(AcpiGtdtPlatformTimer {
            structure_type,
            length,
            byte_offset,
            bytes,
        }))
    }
}

impl FusedIterator for AcpiGtdtPlatformTimerIter<'_> {}

fn decode_gtdt_timers<
    const MAX_TABLES: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_CPUS: usize,
    const MAX_TIMERS: usize,
>(
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    emitted: &[Option<EmittedCpu>; MAX_CPUS],
    emitted_count: usize,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut AcpiSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
    timer_payloads: &mut [Option<TimerPayload>; MAX_TIMERS],
    timer_payload_count: &mut usize,
) -> Result<()> {
    // Reject HPET on AArch64.
    if catalogue
        .tables_with_signature(AcpiSignature::HPET)
        .next()
        .is_some()
    {
        return Err(AdapterError::AcpiTimerArchitectureMismatch {
            expected: ArchitectureClass::Aarch64,
            signature: *b"HPET",
        });
    }

    let Some(gtdt) = select_optional_unique_table(catalogue, AcpiSignature::GTDT)? else {
        return Ok(());
    };
    checked_inc(&mut semantic.gtdt_tables)?;

    let table_bytes = gtdt.bytes();
    if table_bytes.len() < 96 {
        return Err(AdapterError::TruncatedInput {
            offset: 0,
            needed: 96,
            remaining: usize_to_u64(table_bytes.len())?,
        });
    }

    let (gtdt_fw, gtdt_obj) = emit_firmware_node(
        builder,
        objects,
        SemanticSourceObjectOrigin::AcpiTable(gtdt.object_id()),
        ACPI_TAG_GTDT,
        report,
    )?;
    checked_inc(&mut semantic.firmware_nodes)?;
    let _ = gtdt_obj;

    // Platform fields first — needed to know if Virtual EL2 fixed fields exist.
    let platform_count = read_u32_le(table_bytes, 88)?;
    let platform_offset = read_u32_le(table_bytes, 92)?;
    // Virtual EL2 fixed fields occupy offsets 96..104 only when the fixed
    // portion includes them (length >= 104 and platform starts at >= 104, or
    // no platform structures). Platform data must not be interpreted as EL2.
    let virtual_el2_present =
        table_bytes.len() >= 104 && (platform_count == 0 || platform_offset >= 104);

    // Timer kinds: (timer_id, gsi_offset, flags_offset)
    let kinds: [(u32, usize, usize); 5] = [
        (TIMER_ID_ARM_SECURE_PHYSICAL, 48, 52),
        (TIMER_ID_ARM_NONSECURE_PHYSICAL, 56, 60),
        (TIMER_ID_ARM_VIRTUAL, 64, 68),
        (TIMER_ID_ARM_HYP_PHYSICAL, 72, 76),
        (TIMER_ID_ARM_HYP_VIRTUAL, 96, 100),
    ];

    let mut kinds_present = 0u32;
    for (idx, &(timer_id, gsi_off, flags_off)) in kinds.iter().enumerate() {
        if idx == 4 && !virtual_el2_present {
            continue;
        }
        let gsi = read_u32_le(table_bytes, gsi_off)?;
        let flags = read_u32_le(table_bytes, flags_off)?;
        if gsi == 0 {
            continue;
        }
        // Reserved bits 3..31 must be zero.
        if (flags & !0b111) != 0 {
            return Err(AdapterError::InvalidAcpiTimerFlags { timer_id, flags });
        }
        kinds_present = kinds_present
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;

        for i in 0..emitted_count {
            let cpu = candidate_at(emitted[i])?;
            let scope = per_cpu_timer_scope(cpu.logical_index)?;
            let local_domain = cpu.local_domain.ok_or(AdapterError::Model(
                crate::platform::PlatformError::InconsistentModel,
            ))?;
            let prov = provenance_for(source, source_instance, gtdt_obj);
            let node = TimerSourceNode {
                timer_id,
                scope,
                frequency_hz: None,
                monotonic: true,
                periodic: false,
                per_cpu: true,
                provenance: prov,
            };
            let payload = TimerPayload::from_node(&node);
            if register_timer_candidate(timer_payloads, timer_payload_count, payload)? {
                let handle = emit_timer(builder, node, report)?;
                emit_described_by_firmware(builder, handle, gtdt_fw, report)?;
                emit_served_by_interrupt_domain(builder, handle, local_domain, report)?;
                checked_inc(&mut semantic.timers_emitted)?;
                checked_inc(&mut semantic.per_cpu_timers)?;
            }
        }
    }
    semantic.gtdt_timer_kinds_present = kinds_present;

    // Platform timer structures — deferred.
    if platform_count > 0 {
        let off = usize::try_from(platform_offset).map_err(|_| AdapterError::OffsetOverflow)?;
        if off > table_bytes.len() {
            return Err(AdapterError::TruncatedInput {
                offset: u64::from(platform_offset),
                needed: 0,
                remaining: 0,
            });
        }
        let region = &table_bytes[off..];
        let iter = AcpiGtdtPlatformTimerIter::new(platform_offset, region, platform_count);
        for entry in iter {
            let plat = entry?;
            let (plat_fw, _) = emit_firmware_node(
                builder,
                objects,
                SemanticSourceObjectOrigin::AcpiSubtable {
                    table: gtdt.object_id(),
                    byte_offset: plat.byte_offset(),
                    structure_type: plat.structure_type(),
                },
                ACPI_TAG_SUBTABLE_BASE | u32::from(plat.structure_type()),
                report,
            )?;
            checked_inc(&mut semantic.firmware_nodes)?;
            emit_firmware_parent(builder, plat_fw, gtdt_fw, report)?;
            checked_inc(&mut semantic.gtdt_platform_structures_deferred)?;
        }
    }

    Ok(())
}

fn decode_hpet_timers<
    const MAX_TABLES: usize,
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_OBJECTS: usize,
    const MAX_TIMERS: usize,
>(
    catalogue: &AcpiTableCatalogue<'_, '_, MAX_TABLES>,
    builder: &mut AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>,
    objects: &mut SemanticSourceObjectMap<MAX_OBJECTS>,
    report: &mut AdapterReport,
    semantic: &mut AcpiSemanticReport,
    source: FirmwareSource,
    source_instance: u32,
    timer_payloads: &mut [Option<TimerPayload>; MAX_TIMERS],
    timer_payload_count: &mut usize,
) -> Result<()> {
    // Reject GTDT on X86.
    if catalogue
        .tables_with_signature(AcpiSignature::GTDT)
        .next()
        .is_some()
    {
        return Err(AdapterError::AcpiTimerArchitectureMismatch {
            expected: ArchitectureClass::X86_64,
            signature: *b"GTDT",
        });
    }

    let mut seen_sequences: [Option<u8>; MAX_TIMERS] = [None; MAX_TIMERS];
    let mut seen_count = 0usize;

    for hpet in catalogue.tables_with_signature(AcpiSignature::HPET) {
        checked_inc(&mut semantic.hpet_tables)?;
        let table_bytes = hpet.bytes();
        if table_bytes.len() < 56 {
            return Err(AdapterError::TruncatedInput {
                offset: 0,
                needed: 56,
                remaining: usize_to_u64(table_bytes.len())?,
            });
        }
        let _block_id = read_u32_le(table_bytes, 36)?;
        let address_space_id = table_bytes[40];
        let address = read_u64_le(table_bytes, 44)?;
        let sequence = table_bytes[52];
        let _min_tick = read_u16_le(table_bytes, 53)?;
        let _page_prot = table_bytes[55];

        if address_space_id != 0 || address == 0 {
            return Err(AdapterError::InvalidLength);
        }

        for i in 0..seen_count {
            if seen_sequences[i] == Some(sequence) {
                return Err(AdapterError::DuplicateAcpiHpetSequence { sequence });
            }
        }
        if seen_count >= MAX_TIMERS {
            return Err(AdapterError::TimerCandidateCapacityExceeded);
        }
        seen_sequences[seen_count] = Some(sequence);
        seen_count = seen_count
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;

        let (hpet_fw, hpet_obj) = emit_firmware_node(
            builder,
            objects,
            SemanticSourceObjectOrigin::AcpiTable(hpet.object_id()),
            ACPI_TAG_HPET,
            report,
        )?;
        checked_inc(&mut semantic.firmware_nodes)?;

        let timer_id = TIMER_ID_HPET_BASE
            .checked_add(u32::from(sequence))
            .ok_or(AdapterError::SemanticIdentifierOverflow)?;
        let prov = provenance_for(source, source_instance, hpet_obj);
        let node = TimerSourceNode {
            timer_id,
            scope: 0,
            frequency_hz: None,
            monotonic: true,
            periodic: false,
            per_cpu: false,
            provenance: prov,
        };
        let payload = TimerPayload::from_node(&node);
        if register_timer_candidate(timer_payloads, timer_payload_count, payload)? {
            let handle = emit_timer(builder, node, report)?;
            emit_described_by_firmware(builder, handle, hpet_fw, report)?;
            checked_inc(&mut semantic.timers_emitted)?;
            checked_inc(&mut semantic.global_timers)?;
            checked_inc(&mut semantic.hpet_blocks_emitted)?;
        }
    }

    Ok(())
}
