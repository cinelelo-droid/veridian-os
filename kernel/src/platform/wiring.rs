//! Phase 2 wiring: real ACPI/MADT -> PlatformGraphBuilder -> PlatformManifest
//! (PLAN-PHASE2-IMPL S7 / MERGE-MAP M7; new code, not a sandbox port — the
//! construction sequence mirrors the sandbox `synthetic::acpi_like` adapter,
//! fed with real `acpi::madt::PlatformTopology` data instead of fixtures).
//!
//! Phase 5 C1: when the `pci-program` feature is enabled, `freeze_from_madt`
//! consumes the P2 adapter framework (AdapterFragment -> merge_fragment ->
//! PlatformGraphBuilder) instead of constructing the graph directly. The
//! golden-vector contract (G3) guarantees byte-identical `PlatformManifest`
//! output between the two paths. See
//! `kernel/docs/phase5/platform-adapters/PLAN.md` for details.
//!
//! Fail-closed: any rejection returns `Err` and installs NO state — the kernel
//! continues with the sealed Phase 1 behavior. No heap, fixed capacities,
//! `forbid(unsafe_code)` (module root).

use heapless::Vec;

use crate::acpi::dmar::{
    DmarTable, DMAR_SCOPE_TYPE_BRIDGE, DMAR_SCOPE_TYPE_ENDPOINT, MAX_DEVICE_SCOPES,
    MAX_DMAR_DRHDS, MAX_DMAR_RMRRS,
};
use crate::acpi::madt::{
    ApicInterface, CpuAvailability, CpuDescriptor, InterruptOverride, InterruptPolarity,
    InterruptTriggerMode, MAX_MADT_OVERRIDES, PlatformTopology,
};
use crate::platform::PlatformManifest;
use crate::platform::attributes::{
    ArchitectureClass, DeviceCapabilities, EnabledState, InterruptDomainClass,
};
use crate::platform::broker::PlatformManifest as BrokerManifest;
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::device_tree::{
    AuthorityGrantClass, AuthorityRecord, DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree,
    DeviceType, IommuUnitId, MAX_PHYS_DENY_WINDOWS, PhysDenyWindow, PlatformDevice,
};
use crate::platform::error::{PlatformError, Result};
use crate::platform::interrupt::{
    InterruptSource, IrqPolarity, IrqSourceOverride, IrqTrigger, PciBdf,
};
use crate::platform::iommu_wiring::{
    EndpointBarProbe, EndpointChainProbe, EndpointIrqProbe, EndpointIrqVerdict,
    EndpointMmioVerdict, EndpointMsiProbe, EndpointMsiVerdict, EndpointSec65Verdict,
    FirmwareIommuScope, FirmwareIommuUnit, FirmwareRmrr, MAX_BAR_PROBES, MAX_CHAIN_PROBES,
    MAX_IRQ_PROBES, MAX_MMIO_VERDICTS, MAX_MSI_PROBES, MAX_MSI_VERDICTS,
    MAX_SEC65_VERDICTS, author_endpoint_bars, author_endpoint_irqs, author_endpoint_msi,
    author_endpoint_sec65, join_iommu_inventory, register_rmrr_deny_list,
};
use crate::platform::node::{CpuNode, InterruptDomainNode, PlatformNode};
use crate::platform::provenance::{FirmwareSource, Provenance};
// Phase 5 C1: adapter framework imports (only when pci-program is enabled).
#[cfg(feature = "pci-program")]
use crate::platform::adapters::fragment::{AdapterFragmentBuilder, FragmentId};
#[cfg(feature = "pci-program")]
use crate::platform::adapters::merge::merge_fragment;

/// Maps an `AdapterError` to `PlatformError` for the adapter-based
/// `freeze_from_madt` path. `AdapterError::Model(pe)` unwraps to the inner
/// `PlatformError`; all other adapter-specific errors map to
/// `InvalidProperty` (the adapter rejected the input — fail-closed).
#[cfg(feature = "pci-program")]
fn map_adapter_error(e: crate::platform::adapters::error::AdapterError) -> crate::platform::error::PlatformError {
    match e {
        crate::platform::adapters::error::AdapterError::Model(pe) => pe,
        _ => crate::platform::error::PlatformError::InvalidProperty,
    }
}

/// Manifest capacity: 64 MADT CPUs + interrupt domains + slack.
pub const PHASE2_MAX_NODES: usize = 80;
/// Relation capacity (MADT wiring is sparse; slack for later phases).
pub const PHASE2_MAX_RELATIONS: usize = 80;

// ─── R0.8 / Phase 24.1: statically-declared resource records (DQ-24-1) ──
// Authored data, not discovery — ACPI/PCI enumeration stays a
// hardware-gated deferral (R-24-3). Namespace 0 is the MADT/IOAPIC
// namespace; namespace `DECLARED_DEVICE_NAMESPACE` (defined in
// `device_tree` so the claim decode sees it in every build profile)
// carries the declared records a namespace-1 `SYS_DEVICE_CLAIM` target
// names by `identifier`.

/// TCG-path declared test device identifier (claim target id).
pub const DECLARED_TEST_DEVICE_ID: u64 = 0;
/// Framebuffer device record identifier (bootinfo-derived).
pub const DECLARED_FRAMEBUFFER_DEVICE_ID: u64 = 1;
/// Reserved/MMIO page device record identifier (bootinfo-derived).
pub const DECLARED_RESERVED_PAGE_DEVICE_ID: u64 = 2;
/// Declared test device MMIO window: inside the platform IO hole below
/// the IOAPIC range; non-overlapping with all other declared records.
pub const DECLARED_TEST_DEVICE_MMIO_PHYS: u64 = 0xFE80_0000;
/// Declared test device MMIO window length (one page).
pub const DECLARED_TEST_DEVICE_MMIO_LEN: u64 = 0x1000;
/// Declared test device IRQ singleton (ISA line 5 — unused by the
/// standard QEMU q35 ISA allocation and free of every probed/authored
/// line in the 27.6 IRQ journal across the committed TCG corpus;
/// moved off line 11 in 32.2 under DQ-32-7(a) so q35's INTxA-routed
/// endpoints (00:02.0/00:03.0 at GSI 11) author verdicts instead of
/// colliding with the fixture).
pub const DECLARED_TEST_DEVICE_IRQ: u16 = 5;
/// Authority-record id (claim namespace 2) for the virtualization grant
/// (R0.8 §6 `VM_HOSTING`). Hardware capability is NOT asserted here —
/// `SYS_VM_CREATE`'s backend probe remains the fail-closed gate.
pub const AUTHORITY_RECORD_VIRTUALIZATION: u64 = 0;

/// Boot-derived resource hints passed into `install_from_madt` by the
/// caller (the platform module is `forbid(unsafe_code)` and cannot read
/// `BOOT_INFO`; the caller mirrors the same sources the SystemManager
/// foreign untypeds use, so a declared record exactly bounds the
/// authority Ring 3 can already reach).
pub struct BootResourceHints {
    /// Framebuffer `(phys, len)` — len is the pow2-rounded extent of the
    /// slot-21 untyped — when the boot carries a framebuffer.
    pub framebuffer: Option<(u64, u64)>,
    /// Reserved/MMIO page phys — the slot-20 untyped base (first
    /// non-Usable memory-map region, fallback `0xFEC00000`).
    pub reserved_page: u64,
    /// The parsed DMAR when firmware supplied one and it parsed cleanly
    /// (R0.7 25.6b): DRHD units join the inventory and RMRR windows
    /// author the P25-R7 deny list. `None` leaves the join a no-op —
    /// same `DEVICE_UNKNOWN` polarity as before the join existed.
    pub dmar: Option<DmarTable>,
    /// 27.6 (P27-R7 / DQ-27-5): the probed INTx dword per type-1 DMAR
    /// endpoint scope — the caller reads `0x3D`/`0x3C` through the ECAM
    /// window (the volatile access stays in `pci::ecam`); the join
    /// authors `LegacyIsaLine` only from these probed bytes, never
    /// fabricated. Empty = nothing probed → every type-1 endpoint
    /// verdicts `Unprobed` and no IRQ source is authored.
    pub endpoint_irq: Vec<EndpointIrqProbe, MAX_IRQ_PROBES>,
    /// 32.2 (P32-R3 / DQ-32-6): the probed BAR dwords (`0x10..0x24`)
    /// per type-1 DMAR endpoint scope — the caller reads them
    /// READ-ONLY through the ECAM window (no `0xFFFFFFFF` size-probe
    /// writes this phase); the join authors per-page `MmioWindow`
    /// slices only from these probed values. Empty = nothing probed →
    /// every type-1 endpoint verdicts `Unprobed` and no window is
    /// authored.
    pub endpoint_bars: Vec<EndpointBarProbe, MAX_BAR_PROBES>,
    /// 33.1 (P33-R2 / P33-R3 / DQ-33-1(a)): the typed §6.5 chain
    /// evidence per type-1 DMAR endpoint scope — the caller derives it
    /// from a `PciTopology` walk + real ECAM capability reads in
    /// `pci::capchain` (the volatile access stays out of this module);
    /// the join authors each probe onto the endpoint record verbatim.
    /// Empty = nothing probed → every type-1 endpoint verdicts
    /// `Unprobed` and the claim path keeps its honest-unknown
    /// fail-closed defaults.
    pub endpoint_chains: Vec<EndpointChainProbe, MAX_CHAIN_PROBES>,
    /// plat-wire (F-PLAT-1-2): the probed MSI/MSI-X cap-header offsets
    /// per evaluated endpoint — the caller derives them from the ECAM
    /// enumeration's `PciDevice::capability_evidence` (the volatile
    /// access stays out of this module). plat-wire-2 widened coverage
    /// past type-1 DMAR endpoint scopes: the list is DMAR-scope probes
    /// first (scope order, provenance), then every other enumerated
    /// `PciDevice`, deduplicated by BDF — the join evaluates the union
    /// (`msi_author_bdfs`) so wholesale coverage journals a verdict
    /// (`RecordAbsent` where no record names the BDF — records are
    /// still join-authored only for DMAR scopes). The join graduates
    /// each endpoint's synthetic `PciMsi{bdf,0}` placeholder to a real
    /// declaration only through this evidence. Empty = nothing probed
    /// → every evaluated endpoint verdicts `Unprobed` and every record
    /// keeps its synthetic marker (honest degrade).
    pub endpoint_msi: Vec<EndpointMsiProbe, MAX_MSI_PROBES>,
    /// w25-fix-pci-config (F-PCI-3): physical spans an authored
    /// `MmioWindow` must never overlap — the caller mirrors the boot's
    /// memory map (every non-MMIO-kind region: RAM, kernel/firmware,
    /// framebuffer) plus the kernel image, ramdisks, reserved ranges,
    /// and ECAM spans. The join registers them before authoring so a
    /// probed BAR decoding over kernel-owned phys refuses typed
    /// (`InvalidMemoryOverlap` → the `BarConflict` verdict carries
    /// both collision classes; the serial marker names the window).
    /// A list that exceeds the bound fails the install closed — a
    /// truncated deny list would silently under-deny.
    pub phys_deny: Vec<PhysDenyWindow, MAX_PHYS_DENY_WINDOWS>,
}

/// 27.6 IRQ-authoring journal: the verdict the join recorded for every
/// type-1 DMAR endpoint scope at `install_from_madt` — read by the
/// caller for its serial markers (platform modules are
/// `forbid(unsafe_code)` and cannot log themselves). Cleared and
/// rewritten per install attempt.
pub static ENDPOINT_IRQ_VERDICTS: spin::Mutex<
    Vec<(PciBdf, EndpointIrqVerdict), MAX_IRQ_PROBES>,
> = spin::Mutex::new(Vec::new());

/// 32.2 MMIO-authoring journal: the per-BAR verdict the join recorded
/// for every type-1 DMAR endpoint scope at `install_from_madt` —
/// sibling of [`ENDPOINT_IRQ_VERDICTS`], read by the caller for its
/// serial markers. Cleared and rewritten per install attempt.
pub static ENDPOINT_MMIO_VERDICTS: spin::Mutex<
    Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS>,
> = spin::Mutex::new(Vec::new());

/// 33.1 §6.5-authoring journal: the chain-verdict outcome the join
/// recorded for every type-1 DMAR endpoint scope at
/// `install_from_madt` — sibling of [`ENDPOINT_IRQ_VERDICTS`] /
/// [`ENDPOINT_MMIO_VERDICTS`], read by the caller for its `P33-CHAIN`
/// serial markers. Cleared and rewritten per install attempt.
pub static ENDPOINT_SEC65_VERDICTS: spin::Mutex<
    Vec<(PciBdf, EndpointSec65Verdict), MAX_SEC65_VERDICTS>,
> = spin::Mutex::new(Vec::new());

/// plat-wire MSI-evidence-authoring journal: the verdict the join
/// recorded for every evaluated endpoint at `install_from_madt` —
/// sibling of [`ENDPOINT_SEC65_VERDICTS`], read by the caller for its
/// `P-WIRE-MSI` serial markers. plat-wire-2 widened the evaluated set
/// to the DMAR scope list union the wholesale probe tail
/// ([`msi_author_bdfs`]); `MAX_MSI_VERDICTS` bounds the union so no
/// evaluated endpoint can drop its row. Cleared and rewritten per
/// install attempt.
pub static ENDPOINT_MSI_VERDICTS: spin::Mutex<
    Vec<(PciBdf, EndpointMsiVerdict), MAX_MSI_VERDICTS>,
> = spin::Mutex::new(Vec::new());

// `iommu_wiring` stays `crate::acpi`-free so `MAX_IRQ_PROBES` mirrors
// the DMAR bounds numerically — pin the parity here where the real
// constants are in scope.
const _: () = assert!(MAX_IRQ_PROBES >= MAX_DMAR_DRHDS * MAX_DEVICE_SCOPES);

/// Author the statically-declared resource-bearing records into the
/// device tree (DQ-24-1). Runs inside `install_from_madt` — between the
/// pure-MADT `freeze_from_madt` (golden vectors preserved) and the
/// `PHASE2_STATE` install — so the broker's frozen inventory is
/// resource-bearing before user space. Fail-closed: an invalid record
/// rejects the whole install with no state installed.
fn author_declared_resources(
    device_tree: &mut BrokerManifest,
    hints: &BootResourceHints,
) -> Result<()> {
    // Declared TCG test device: one MMIO window, one declared IRQ
    // singleton, DMA scope None.
    device_tree.register_device(
        PlatformDevice::new(
            DeviceId::platform(DECLARED_DEVICE_NAMESPACE, DECLARED_TEST_DEVICE_ID),
            DeviceType::Generic(0x10), // documented tag: declared test device
            DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
            InterruptSource::LegacyIsaLine {
                line: DECLARED_TEST_DEVICE_IRQ,
            },
        )
        .try_with_mmio_window(DECLARED_TEST_DEVICE_MMIO_PHYS, DECLARED_TEST_DEVICE_MMIO_LEN)?
        .try_with_irq_source(InterruptSource::LegacyIsaLine {
            line: DECLARED_TEST_DEVICE_IRQ,
        })?,
    )?;

    // Framebuffer as a declared resource (when bootinfo carries one).
    // The window below is a single page at the fb base — the claim
    // anchor for ownership of the display device. The pixel buffer is
    // NOT claimed through this window: MAP_FRAME maps one frame per
    // call, so claimable IoMem windows are bounded to 4 KiB (26.5),
    // and the buffer itself is reached through the slot-21 untyped +
    // per-page map path the console already uses.
    // SEC02-NARROW-1 -- TWO-LANE DEPENDENCY, deliberately not applied.
    //
    // `hints` now carries the EXACT framebuffer window the slot-21 carve
    // mints (`reserved_window::derive_framebuffer_window`), so declaring
    // the whole buffer here is a one-line change:
    // `try_with_mmio_window(phys, _hint_len)`. It is not applied yet
    // because the §1.3 record leg of the ownership gate refuses an
    // unowned IoMem retype over ANY authored record window and does NOT
    // consult `GatePolicy` -- so widening this record would refuse the
    // console's own retype (bootcheck/src/payload_console.rs:304-306)
    // across the whole buffer instead of just its first page. Order:
    // console claims the Display record -> adopt `_hint_len` here ->
    // slot-21 carve's `GatePolicy::Exempt` becomes `RequireOwnership`.
    // See docs/tracku/SEC02-RETYPE-DECL-COVERAGE.md §9.
    if let Some((phys, _hint_len)) = hints.framebuffer {
        device_tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, DECLARED_FRAMEBUFFER_DEVICE_ID),
                DeviceType::Display,
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(phys, 0x1000)?,
        )?;
    }

    // The slot-20 reserved/MMIO page as a declared resource — mirrors the
    // foreign untyped init already receives.
    device_tree.register_device(
        PlatformDevice::new(
            DeviceId::platform(DECLARED_DEVICE_NAMESPACE, DECLARED_RESERVED_PAGE_DEVICE_ID),
            DeviceType::Generic(0x20), // documented tag: reserved page
            DeviceCapabilities::from_bits(0),
            InterruptSource::LegacyIsaLine { line: 0 },
        )
        .try_with_mmio_window(hints.reserved_page, 0x1000)?,
    )?;

    // Authority records (claim namespace 2): the virtualization grant.
    // Static authoring per DQ-24-1 — VMX/SVM presence is probed at
    // VM_CREATE, not asserted by this record.
    device_tree.register_authority_record(AuthorityRecord::new(
        AUTHORITY_RECORD_VIRTUALIZATION,
        AuthorityGrantClass::VmHosting,
    ))?;

    Ok(())
}

/// Frozen Phase 2 platform state installed exactly once at boot.
pub struct Phase2PlatformState {
    /// Immutable canonical manifest (see manifest_immutability proof, S5).
    pub manifest: PlatformManifest<PHASE2_MAX_NODES, PHASE2_MAX_RELATIONS>,
    /// Device inventory handed to the DeviceBroker (S8: ownership before
    /// user-space).
    pub device_tree: BrokerManifest,
    /// apic ids of the manifest CPU nodes, in canonical order (diagnostics).
    pub cpu_apic_ids: [u32; 64],
    /// Total CPU nodes described by the MADT (enabled + disabled).
    pub cpu_count: usize,
    /// Whether each canonical CPU slot is enabled (mask bits).
    pub cpu_enabled: [bool; 64],
}

impl Phase2PlatformState {
    /// Online mask derived from ENABLED CPU nodes (logical-index bits) —
    /// golden-vector semantics: smp=1 -> 0x1, smp=2 -> 0x3, smp=4 -> 0xf.
    pub fn online_mask(&self) -> u64 {
        let mut mask = 0u64;
        for i in 0..self.cpu_count.min(64) {
            if self.cpu_enabled[i] {
                mask |= 1u64 << i;
            }
        }
        mask
    }
}

fn real_madt_provenance(source_object: u64) -> Provenance {
    Provenance {
        source: FirmwareSource::Acpi,
        source_instance: 0,
        source_object,
    }
}

/// Build the platform graph from real MADT topology and freeze it into the
/// immutable manifest + broker device tree.
///
/// Golden vector contract (S7 tests): for QEMU q35 smp=1/2/4 the manifest
/// carries exactly the apic id set {0} / {0,1} / {0,1,2,3} with BSP apic 0,
/// and `online_mask()` equals the sealed Phase 1 masks 0x1 / 0x3 / 0xf.
///
/// Phase 5 C1: when `pci-program` is enabled, this function consumes the P2
/// adapter framework (AdapterFragment -> merge_fragment). The direct
/// construction path is preserved for non-`pci-program` builds (zero
/// regressions). Both paths produce a byte-identical `PlatformManifest`
/// (golden-vector G3).
#[cfg(not(feature = "pci-program"))]
pub fn freeze_from_madt(topology: &PlatformTopology) -> Result<Phase2PlatformState> {
    if topology.cpus.is_empty() {
        return Err(crate::platform::error::PlatformError::InvalidProperty);
    }

    let mut b = PlatformGraphBuilder::<PHASE2_MAX_NODES, PHASE2_MAX_RELATIONS>::try_new(
        crate::platform::GraphId::new(1),
    )?;

    let mut cpu_apic_ids = [0u32; 64];
    let mut cpu_enabled = [false; 64];
    let mut cpu_count = 0usize;
    let mut bsp_count = 0usize;

    // The dedup array stores one apic id per CPU — a table longer than
    // the array leaves a duplicate's first occurrence unrepresentable,
    // so the gate refuses the table rather than silently stop covering
    // (bound unified with the store arm: every scanned id is stored).
    if topology.cpus.len() > cpu_apic_ids.len() {
        return Err(crate::platform::error::PlatformError::InvalidProperty);
    }

    for (index, cpu) in topology.cpus.iter().enumerate() {
        // Real-MADT constraint: apic ids are unique hardware identities.
        // Duplicate ids describe a malformed table (negative vector).
        if cpu_apic_ids[..cpu_count].contains(&cpu.apic_id) {
            return Err(crate::platform::error::PlatformError::DuplicateNode);
        }
        let CpuDescriptor {
            firmware_uid,
            apic_id,
            availability,
            is_bsp,
            ..
        } = *cpu;

        let enabled = match availability {
            CpuAvailability::Enabled | CpuAvailability::OnlineCapable => EnabledState::Enabled,
            CpuAvailability::Disabled | CpuAvailability::Inconsistent => EnabledState::Disabled,
        };
        if is_bsp {
            bsp_count += 1;
        }
        if cpu_count < cpu_apic_ids.len() {
            cpu_apic_ids[cpu_count] = apic_id;
            cpu_enabled[cpu_count] = matches!(enabled, EnabledState::Enabled);
        }
        cpu_count += 1;

        // source_object: firmware uid of the MADT entry (opaque, stable).
        let provenance = real_madt_provenance(firmware_uid as u64);
        b.add_node(PlatformNode::Cpu(CpuNode::new(
            index as u32,
            apic_id as u64,
            enabled,
            is_bsp,
            ArchitectureClass::X86_64,
            provenance,
        )))?;
    }

    if bsp_count != 1 {
        return Err(crate::platform::error::PlatformError::InvalidProperty);
    }

    // Interrupt domains: one per IOAPIC (global system interrupts).
    let mut device_tree = DeviceTree::<512>::new();
    for ioapic in topology.io_apics.iter() {
        b.add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: ioapic.gsi_base,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: false,
            provenance: real_madt_provenance(ioapic.id as u64),
        }))?;
        // The broker owns the interrupt controller hardware itself.
        device_tree.register_device(PlatformDevice::new(
            crate::platform::device_tree::DeviceId::platform(0, ioapic.gsi_base as u64),
            DeviceType::Generic(0x1), // documented tag: interrupt controller
            DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
            InterruptSource::LegacyIsaLine { line: 0 },
        ))?;
    }

    b.validate_structural()?;
    let graph = b.finalize()?;
    let manifest = CanonicalSnapshot::from_graph(&graph)?;

    Ok(Phase2PlatformState {
        manifest,
        device_tree,
        cpu_apic_ids,
        cpu_count,
        cpu_enabled,
    })
}

/// Adapter-based `freeze_from_madt` (Phase 5 C1, `pci-program` path).
///
/// Consumes the P2 adapter framework: builds an `AdapterFragment` from the
/// MADT topology, merges it into an empty base graph via `merge_fragment`,
/// and freezes the result into the immutable manifest. The device-tree
/// registration logic is identical to the direct path. Golden-vector G3
/// verifies byte-identical `PlatformManifest` output.
#[cfg(feature = "pci-program")]
pub fn freeze_from_madt(topology: &PlatformTopology) -> Result<Phase2PlatformState> {
    if topology.cpus.is_empty() {
        return Err(crate::platform::error::PlatformError::InvalidProperty);
    }

    // --- Build an AdapterFragment from the MADT topology -------------------
    // Fragment source matches the node provenance (FirmwareSource::Acpi, 0).
    let mut frag = AdapterFragmentBuilder::<PHASE2_MAX_NODES, PHASE2_MAX_RELATIONS>::try_new(
        FragmentId::new(1),
        FirmwareSource::Acpi,
        0,
    )
    .map_err(map_adapter_error)?;

    let mut cpu_apic_ids = [0u32; 64];
    let mut cpu_enabled = [false; 64];
    let mut cpu_count = 0usize;
    let mut bsp_count = 0usize;

    // The dedup array stores one apic id per CPU — a table longer than
    // the array leaves a duplicate's first occurrence unrepresentable,
    // so the gate refuses the table rather than silently stop covering
    // (bound unified with the store arm: every scanned id is stored).
    if topology.cpus.len() > cpu_apic_ids.len() {
        return Err(crate::platform::error::PlatformError::InvalidProperty);
    }

    for (index, cpu) in topology.cpus.iter().enumerate() {
        // Real-MADT constraint: apic ids are unique hardware identities.
        // Duplicate ids describe a malformed table (negative vector).
        if cpu_apic_ids[..cpu_count].contains(&cpu.apic_id) {
            return Err(crate::platform::error::PlatformError::DuplicateNode);
        }
        let CpuDescriptor {
            firmware_uid,
            apic_id,
            availability,
            is_bsp,
            ..
        } = *cpu;

        let enabled = match availability {
            CpuAvailability::Enabled | CpuAvailability::OnlineCapable => EnabledState::Enabled,
            CpuAvailability::Disabled | CpuAvailability::Inconsistent => EnabledState::Disabled,
        };
        if is_bsp {
            bsp_count += 1;
        }
        if cpu_count < cpu_apic_ids.len() {
            cpu_apic_ids[cpu_count] = apic_id;
            cpu_enabled[cpu_count] = matches!(enabled, EnabledState::Enabled);
        }
        cpu_count += 1;

        // source_object: firmware uid of the MADT entry (opaque, stable).
        let provenance = real_madt_provenance(firmware_uid as u64);
        frag.add_node(PlatformNode::Cpu(CpuNode::new(
            index as u32,
            apic_id as u64,
            enabled,
            is_bsp,
            ArchitectureClass::X86_64,
            provenance,
        )))
        .map_err(map_adapter_error)?;
    }

    if bsp_count != 1 {
        return Err(crate::platform::error::PlatformError::InvalidProperty);
    }

    // Interrupt domains: one per IOAPIC (global system interrupts).
    let mut device_tree = DeviceTree::<512>::new();
    for ioapic in topology.io_apics.iter() {
        frag.add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: ioapic.gsi_base,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: false,
            provenance: real_madt_provenance(ioapic.id as u64),
        }))
        .map_err(map_adapter_error)?;
        // The broker owns the interrupt controller hardware itself.
        device_tree.register_device(PlatformDevice::new(
            crate::platform::device_tree::DeviceId::platform(0, ioapic.gsi_base as u64),
            DeviceType::Generic(0x1), // documented tag: interrupt controller
            DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
            InterruptSource::LegacyIsaLine { line: 0 },
        ))?;
    }

    let fragment = frag.finalize().map_err(map_adapter_error)?;

    // --- Merge the fragment into an empty base graph -----------------------
    // The base is an empty finalized graph with GraphId(0); the merged output
    // gets GraphId(1) — matching the direct path's GraphId::new(1).
    let base = PlatformGraphBuilder::<1, 1>::try_new(crate::platform::GraphId::new(0))?
        .finalize()?;
    let merged = merge_fragment::<1, 1, PHASE2_MAX_NODES, PHASE2_MAX_RELATIONS, PHASE2_MAX_NODES, PHASE2_MAX_RELATIONS>(
        &base,
        &fragment,
        crate::platform::GraphId::new(1),
    )
    .map_err(map_adapter_error)?;
    let manifest = CanonicalSnapshot::from_graph(merged.graph())?;

    Ok(Phase2PlatformState {
        manifest,
        device_tree,
        cpu_apic_ids,
        cpu_count,
        cpu_enabled,
    })
}

// The unused-interface warning for ApicInterface is intentional: interface
// kind (xAPIC/x2APIC) is part of the descriptor we read but carries no
// platform-model semantics yet; it is recorded for the next phase.
#[allow(unused_imports)]
use ApicInterface as _ApicInterfaceKindRecorded;

/// Boot-time Phase 2 state (installed exactly once by the S7 boot hook,
/// consumed by the DeviceBroker at S8 init — ownership established before
/// user-space). `spin::Once` hands out `&'static` references, which the
/// broker requires (`DeviceBroker<'a>` borrows the device tree by design —
/// sandbox semantics preserved). Safe code only.
pub static PHASE2_STATE: spin::Once<Phase2PlatformState> = spin::Once::new();

/// S8: the Device Broker itself, established before user-space. Holds
/// `DeviceBroker<'static>` borrowing the installed device tree.
pub static PHASE2_BROKER: spin::Mutex<Option<crate::platform::broker::DeviceBroker<'static>>> =
    spin::Mutex::new(None);

/// S8 (PC-7 5.1–5.4): establish broker ownership of the device inventory
/// BEFORE user-space launches. Called from the same pre-SMP boot hook that
/// installs the platform state — structurally earlier than the userland
/// transition (see kernel/logs/phase2/s8/OWNERSHIP-AUDIT.md for the
/// init-order proof). Idempotent; returns the number of devices placed under
/// broker authority.
pub fn broker_init() -> core::result::Result<usize, &'static str> {
    let state = PHASE2_STATE.get().ok_or("platform state not installed")?;
    let count = state.device_tree.devices().count();
    let mut guard = PHASE2_BROKER.lock();
    if guard.is_none() {
        // R0.8 Phase 24.1: the ownership table starts empty at boot —
        // the reset belongs to the FIRST init only. A repeat call under a
        // live broker must not wipe claims the surviving broker minted:
        // the "Idempotent" contract is enforced, not load-bearing.
        crate::platform::ownership::reset_ownership();
        *guard = Some(crate::platform::broker::DeviceBroker::new(
            &state.device_tree,
        ));
    }
    Ok(count)
}

// ─── R0.7 / Phase 25.6b: DMAR → inventory join (GAP-25-9 last mile) ──

/// Joined-unit registry for the 24.8d post-program republish (Phase-25.10
/// deferral): `apply_dmar_inventory` computes each record's
/// `IommuUnitId` BEFORE `iommu::program` runs, so the republication
/// driver needs the `register_base → IommuUnitId` map the join
/// produced — recorded here, bounded by the DRHD bound it mirrors.
#[cfg(feature = "iommu")]
static JOINED_DMAR_UNITS: spin::Mutex<Vec<(u64, IommuUnitId), MAX_DMAR_DRHDS>> =
    spin::Mutex::new(Vec::new());

/// 24.8d / Phase-25.10 deferral: republish each joined unit's realized
/// IR state onto the frozen inventory record. The join ran before the
/// program pass, so the install-time mirror is always `absent()`; this
/// writes the manager's real outcome through the post-freeze overlay
/// seam (`DeviceTree::republish_unit_ir`) — append/update, nothing
/// frozen is un-frozen, and a unit the manager never discovered simply
/// keeps its absent record (fail closed). Returns the count republished.
#[cfg(feature = "iommu")]
pub fn republish_dmar_unit_ir() -> usize {
    let Some(state) = PHASE2_STATE.get() else {
        return 0;
    };
    let mut republished = 0usize;
    let joined = JOINED_DMAR_UNITS.lock();
    for (register_base, id) in joined.iter().copied() {
        if let Some(ir) = crate::iommu::ir_state_for_unit(register_base) {
            if state.device_tree.republish_unit_ir(id, ir).is_ok() {
                republished += 1;
            }
        }
    }
    republished
}

/// Translate one DMAR device-scope entry into PCI identity terms.
///
/// Returns `None` for scope kinds that do not name PCI devices
/// (IOAPIC/HPET/ACPI-namespace and reserved types): they stay preserved
/// in the raw parse but cannot author PCI coverage, so skipping them
/// under-declares and remains fail-closed — devices whose scope is
/// skipped resolve `DeviceProtection::Blocked`, never `Covered`.
fn dmar_scope_to_firmware(scope: &crate::acpi::dmar::DeviceScope) -> Option<FirmwareIommuScope> {
    // M-1 (26.9/corrective review): a type-2 (sub-hierarchy) record's
    // `bus` is the bridge's PARENT bus — the covered range is its
    // secondary..=subordinate span, which this layer cannot read (the
    // inventory join runs before PCI probe and stays unsafe-free).
    // `bus_scope = true` here minted `DeviceScope::PciBus{bus}` — a bus
    // claim on the WRONG bus — so a sub-hierarchy scope under-claims to
    // `Exact(bridge)` instead: the bridge the record names is still
    // covered, downstream devices resolve Blocked until the manager
    // side authors the true range from `pci_topology` (its claim is
    // the authoritative coverage; under-claim never over-claims).
    let bus_scope = match scope.scope_type {
        DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE => false,
        _ => return None,
    };
    Some(FirmwareIommuScope {
        bus: scope.bus,
        device: scope.device,
        function: scope.function,
        bus_scope,
    })
}

/// The DMAR's type-1 endpoint scopes' BDF list — the DMAR-order list
/// the join's per-endpoint authoring passes (27.6 IRQ, 32.2 BAR, 33.1
/// §6.5 chain) all evaluate. Bounded by `MAX_IRQ_PROBES`; invalid
/// scopes drop out.
pub fn dmar_endpoint_bdfs(dmar: &DmarTable) -> Vec<PciBdf, MAX_IRQ_PROBES> {
    let mut endpoint_bdfs: Vec<PciBdf, MAX_IRQ_PROBES> = Vec::new();
    for drhd in dmar.drhds.iter() {
        for scope in drhd.scopes.iter() {
            if scope.scope_type != DMAR_SCOPE_TYPE_ENDPOINT {
                continue;
            }
            if let Ok(bdf) = PciBdf::new(drhd.segment, scope.bus, scope.device, scope.function) {
                let _ = endpoint_bdfs.push(bdf);
            }
        }
    }
    endpoint_bdfs
}

/// plat-wire-2 (F-PLAT-WIRE-2): the evaluated endpoint set for the
/// MSI-evidence authoring leg — the DMAR type-1 scope list verbatim
/// (DMAR order preserved: unprobed scopes keep their `Unprobed`
/// journal rows in scope position), then every probe BDF no DMAR scope
/// named, appended in probe order. Probes arrive DMAR-first from
/// `collect_endpoint_msi_probes`, so the union mirrors the consume
/// order exactly and a device that is both DMAR-scope and enumerated
/// appears once — dedupe by BDF. Bounded by `MAX_MSI_VERDICTS`
/// (DMAR `MAX_IRQ_PROBES` + probe list `MAX_MSI_PROBES`), so the
/// pushes below can never overflow — `let _ =` is honest by
/// construction.
pub fn msi_author_bdfs(
    dmar: &DmarTable,
    probes: &[EndpointMsiProbe],
) -> Vec<PciBdf, MAX_MSI_VERDICTS> {
    let mut bdfs = Vec::new();
    for bdf in dmar_endpoint_bdfs(dmar).iter() {
        let _ = bdfs.push(*bdf);
    }
    for probe in probes.iter() {
        if !bdfs.iter().any(|known| *known == probe.bdf) {
            let _ = bdfs.push(probe.bdf);
        }
    }
    bdfs
}

/// Feed a parsed DMAR into the frozen inventory (R0.7 25.6b + 25.7):
/// DRHD units join via `join_iommu_inventory`, RMRR windows author the
/// P25-R7 deny list via `register_rmrr_deny_list`.
///
/// Two passes per structure kind so translated scope pools live in fixed
/// buffers while units/RMRRs borrow them — no heap. A DRHD whose scopes
/// all translate to `None` (e.g. a unit scoping only IOAPICs) registers
/// no unit and authors nothing. Any `Err` aborts the install — callers
/// discard the partially-written tree; coverage stays
/// `DEVICE_UNKNOWN`/`Blocked` downstream.
///
/// Returns `(endpoint records authored, deny entries registered)`.
pub fn apply_dmar_inventory(
    tree: &mut BrokerManifest,
    dmar: &DmarTable,
) -> Result<(usize, usize)> {
    // Probe-free entry (host fixtures and pre-27.6 callers): no
    // `EndpointIrqProbe` reaches the join, so every type-1 endpoint
    // verdicts `Unprobed` — the discarded journal mirrors the authoring
    // pass running with nothing to author.
    let mut verdicts = Vec::new();
    apply_dmar_inventory_with_irq(tree, dmar, &[], &mut verdicts)
}

/// [`apply_dmar_inventory`] plus the 27.6 endpoint-IRQ authoring pass
/// (P27-R7 / DQ-27-5): after `join_iommu_inventory` guarantees every
/// type-1 scope's record exists, each endpoint's probed `0x3C`/`0x3D`
/// dword is evaluated by [`author_endpoint_irqs`] — `LegacyIsaLine`
/// authored only from the probed bytes (pin != 0, routed line != 0,
/// bindable, no ISA-singleton collision). `probes` carries the caller's
/// ECAM reads; `verdicts` journals one verdict per endpoint scope, in
/// DMAR order, for the caller's markers.
pub fn apply_dmar_inventory_with_irq(
    tree: &mut BrokerManifest,
    dmar: &DmarTable,
    probes: &[EndpointIrqProbe],
    verdicts: &mut Vec<(PciBdf, EndpointIrqVerdict), MAX_IRQ_PROBES>,
) -> Result<(usize, usize)> {
    // No BAR probes reach the join through this 27.6-shaped entry —
    // every memory BAR's journal lands via `apply_dmar_inventory_with_probes`.
    // 36.5: and no ISOs either — authored lines take the conforming
    // PCI-INTx default (level/low).
    let mut mmio_verdicts = Vec::new();
    apply_dmar_inventory_with_probes(tree, dmar, probes, &[], &[], verdicts, &mut mmio_verdicts)
}

/// [`apply_dmar_inventory_with_irq`] plus the 32.2 endpoint-BAR
/// authoring pass (P32-R3 / DQ-32-6/DQ-32-10): after the IRQ pass,
/// each endpoint's probed BAR dwords are decoded by
/// [`author_endpoint_bars`] — per-page `MmioWindow` slices authored
/// only from probed memory-BAR bases (≤4 pages per BAR, ≤
/// `MAX_MMIO_WINDOWS` per record); I/O BARs journal `BarIo` and are
/// never authored. `mmio_verdicts` journals every decision in
/// endpoint × BAR-slot order for the caller's markers.
pub fn apply_dmar_inventory_with_probes(
    tree: &mut BrokerManifest,
    dmar: &DmarTable,
    probes: &[EndpointIrqProbe],
    bar_probes: &[EndpointBarProbe],
    isos: &[IrqSourceOverride],
    verdicts: &mut Vec<(PciBdf, EndpointIrqVerdict), MAX_IRQ_PROBES>,
    mmio_verdicts: &mut Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS>,
) -> Result<(usize, usize)> {
    let mut drhd_scope_pool: Vec<Vec<FirmwareIommuScope, MAX_DEVICE_SCOPES>, MAX_DMAR_DRHDS> =
        Vec::new();
    for drhd in dmar.drhds.iter() {
        let mut scopes = Vec::new();
        for scope in drhd.scopes.iter() {
            if let Some(scope) = dmar_scope_to_firmware(scope) {
                scopes
                    .push(scope)
                    .map_err(|_| PlatformError::IommuCapacityExceeded)?;
            }
        }
        drhd_scope_pool
            .push(scopes)
            .map_err(|_| PlatformError::IommuCapacityExceeded)?;
    }
    let mut units: Vec<FirmwareIommuUnit, MAX_DMAR_DRHDS> = Vec::new();
    for (drhd, scopes) in dmar.drhds.iter().zip(drhd_scope_pool.iter()) {
        if scopes.is_empty() {
            continue;
        }
        units
            .push(FirmwareIommuUnit {
                segment: drhd.segment,
                include_all: drhd.include_all,
                scopes: scopes.as_slice(),
            })
            .map_err(|_| PlatformError::IommuCapacityExceeded)?;
    }
    let endpoints = join_iommu_inventory(tree, units.as_slice())?;

    // R0.7 25.8 (P25-R5): publish each joined unit's realized IR state —
    // the manager's program outcome, keyed by the DRHD register base —
    // onto its inventory record so the §5.1 attach gate reads the unit's
    // actual state rather than an absent default. Without an `iommu`
    // program pass nothing publishes and records stay absent (fail
    // closed). `joined` counts only scope-bearing DRHDs — the join's own
    // indexing (`(segment<<8)|index`) skips empty ones identically.
    #[cfg(feature = "iommu")]
    {
        let mut joined_ids = JOINED_DMAR_UNITS.lock();
        joined_ids.clear();
        let mut joined = 0usize;
        for (drhd, scopes) in dmar.drhds.iter().zip(drhd_scope_pool.iter()) {
            if scopes.is_empty() {
                continue;
            }
            let id = IommuUnitId::new(((drhd.segment as u32) << 8) | (joined as u32));
            joined += 1;
            if let Some(ir) = crate::iommu::ir_state_for_unit(drhd.register_base) {
                tree.set_unit_ir(id, ir)?;
            }
            // 24.8d: keep the base→id pair so the post-program republish
            // names the frozen record without re-parsing the DMAR. The
            // registry is bounded by the same DRHD bound that bounds the
            // join, so the push can only fail on a join/registry drift.
            joined_ids
                .push((drhd.register_base, id))
                .map_err(|_| PlatformError::IommuCapacityExceeded)?;
        }
    }

    // 27.6 (P27-R7 / DQ-27-5): endpoint IRQ authoring — every type-1
    // scope's record now exists (the join just ran), so evaluate its
    // probed INTx dword and author `LegacyIsaLine` under the gates.
    // Fail-closed per endpoint: a refusal authors nothing for that
    // record; the verdict journal carries the reason. 36.5 (A-36-3):
    // `isos` carries the MADT interrupt-source overrides the authoring
    // pass resolves into each authored line's redirection config
    // (empty slice = conforming PCI-INTx defaults).
    let endpoint_bdfs = dmar_endpoint_bdfs(dmar);
    author_endpoint_irqs(tree, endpoint_bdfs.as_slice(), probes, isos, verdicts);

    // 32.2 (P32-R3 / DQ-32-6): endpoint BAR-window authoring — the
    // same type-1 scope list the IRQ pass just evaluated; verdicts
    // journal per (endpoint, BAR slot).
    author_endpoint_bars(tree, endpoint_bdfs.as_slice(), bar_probes, mmio_verdicts);

    let mut rmrr_scope_pool: Vec<Vec<FirmwareIommuScope, MAX_DEVICE_SCOPES>, MAX_DMAR_RMRRS> =
        Vec::new();
    for rmrr in dmar.rmrrs.iter() {
        let mut scopes = Vec::new();
        for scope in rmrr.scopes.iter() {
            if let Some(scope) = dmar_scope_to_firmware(scope) {
                scopes
                    .push(scope)
                    .map_err(|_| PlatformError::IommuCapacityExceeded)?;
            }
        }
        rmrr_scope_pool
            .push(scopes)
            .map_err(|_| PlatformError::IommuCapacityExceeded)?;
    }
    let mut rmrrs: Vec<FirmwareRmrr, MAX_DMAR_RMRRS> = Vec::new();
    for (rmrr, scopes) in dmar.rmrrs.iter().zip(rmrr_scope_pool.iter()) {
        if scopes.is_empty() {
            continue;
        }
        rmrrs
            .push(FirmwareRmrr {
                segment: rmrr.segment,
                base: rmrr.base,
                limit: rmrr.limit,
                scopes: scopes.as_slice(),
            })
            .map_err(|_| PlatformError::IommuCapacityExceeded)?;
    }
    let deny_entries = register_rmrr_deny_list(tree, rmrrs.as_slice())?;
    Ok((endpoints, deny_entries))
}

/// 36.5 / A-36-3: reduce one MADT interrupt-source override to
/// platform terms — the firmware type's fields map verbatim
/// (`Conforms` flags included; the IRQ-authoring pass resolves them
/// against the line's bus default).
fn madt_iso_to_platform(iso: &InterruptOverride) -> IrqSourceOverride {
    IrqSourceOverride {
        bus: iso.bus,
        source_irq: iso.source_irq,
        gsi: iso.gsi,
        polarity: match iso.polarity {
            InterruptPolarity::Conforms => IrqPolarity::Conforms,
            InterruptPolarity::ActiveHigh => IrqPolarity::ActiveHigh,
            InterruptPolarity::ActiveLow => IrqPolarity::ActiveLow,
        },
        trigger: match iso.trigger_mode {
            InterruptTriggerMode::Conforms => IrqTrigger::Conforms,
            InterruptTriggerMode::Edge => IrqTrigger::Edge,
            InterruptTriggerMode::Level => IrqTrigger::Level,
        },
    }
}

/// Freeze from the MADT topology and install in one step (S7a-5: avoids the
/// extra by-value staging copy that doubled peak boot-stack usage — the
/// 256 KiB BSP stack overflowed with the naive hook; see S7-BLOCKER.md and
/// kernel/logs/phase2/s7a/). Ok(true) = installed; Ok(false) = already
/// present; Err = fail-closed rejection (no state installed).
pub fn install_from_madt(
    topology: &crate::acpi::madt::PlatformTopology,
    hints: &BootResourceHints,
) -> core::result::Result<bool, crate::platform::error::PlatformError> {
    if PHASE2_STATE.get().is_some() {
        return Ok(false);
    }
    // Single-threaded pre-SMP context: the check-then-install sequence is
    // race-free at every call site (boot hook; host tests are serialized).
    // Build inside the Once: `Phase2PlatformState` is ~262 KiB, so staging
    // it as a local and moving it through `call_once`'s by-value closure
    // chain multiplies peak boot-stack usage (S7-BLOCKER recurred after the
    // 25.6 multi-scope IommuUnit + 25.7 RMRR-deny inventory growth).
    PHASE2_STATE.try_call_once(|| {
        let mut state = freeze_from_madt(topology)?;
        // w25-fix-pci-config (F-PCI-3): register the boot's physical
        // deny windows before any authoring — a probed BAR decoding
        // over RAM/kernel/firmware/ECAM space is misdeclared and must
        // refuse typed. Registered unconditionally (not only under a
        // DMAR): the list describes the machine's physical map, not a
        // join artifact, and any future author path inherits the same
        // bound. Registration is fail-closed — a hint list over the
        // bound rejects the install rather than silently under-denying.
        for deny in hints.phys_deny.iter() {
            state.device_tree.register_phys_deny(*deny)?;
        }
        // R0.8 Phase 24.1: declared resource-bearing records are authored
        // into the frozen inventory here — `freeze_from_madt` itself stays
        // pure MADT (golden vectors preserved); invalid records fail the
        // install.
        author_declared_resources(&mut state.device_tree, hints)?;
        // R0.7 25.6b: when firmware supplied a parseable DMAR, its DRHD
        // units and RMRR deny entries join the inventory before the state
        // is published (P25-R6/P25-R7). No DMAR → no-op join → the claim
        // path keeps its DEVICE_UNKNOWN polarity.
        if let Some(dmar) = &hints.dmar {
            // Note: no logging here — platform modules are forbid(unsafe_code);
            // 27.6's per-endpoint IRQ verdicts, 32.2's per-BAR MMIO
            // verdicts, and 33.1's per-endpoint §6.5 chain verdicts
            // journal into `ENDPOINT_IRQ_VERDICTS` /
            // `ENDPOINT_MMIO_VERDICTS` / `ENDPOINT_SEC65_VERDICTS` so
            // the caller can name each authoring decision in its serial
            // markers.
            let mut verdicts = ENDPOINT_IRQ_VERDICTS.lock();
            let mut mmio_verdicts = ENDPOINT_MMIO_VERDICTS.lock();
            let mut chain_verdicts = ENDPOINT_SEC65_VERDICTS.lock();
            let mut msi_verdicts = ENDPOINT_MSI_VERDICTS.lock();
            verdicts.clear();
            mmio_verdicts.clear();
            chain_verdicts.clear();
            msi_verdicts.clear();
            // 36.5 (A-36-3): the already-parsed MADT interrupt-source
            // overrides join the IRQ-authoring pass — platform terms,
            // same capacity bound as the firmware table's list.
            let mut isos: Vec<IrqSourceOverride, MAX_MADT_OVERRIDES> = Vec::new();
            for iso in topology.interrupt_overrides.iter() {
                let _ = isos.push(madt_iso_to_platform(iso));
            }
            apply_dmar_inventory_with_probes(
                &mut state.device_tree,
                dmar,
                &hints.endpoint_irq,
                &hints.endpoint_bars,
                isos.as_slice(),
                &mut verdicts,
                &mut mmio_verdicts,
            )?;
            // 33.1 (P33-R2 / DQ-33-1(a)): the §6.5 chain-evidence
            // authoring leg — the same endpoint-scope list the IRQ/MMIO
            // passes evaluated, the same pre-publish window
            // (INV-DD-11). `apply_dmar_inventory_with_probes`'s call
            // shape is pinned, so the pass rides as a sibling call:
            // `author_endpoint_sec65` stamps each probed endpoint's
            // typed verdict onto its record; unprobed scopes keep the
            // record's fail-closed defaults.
            author_endpoint_sec65(
                &mut state.device_tree,
                dmar_endpoint_bdfs(dmar).as_slice(),
                &hints.endpoint_chains,
                &mut chain_verdicts,
            );
            // plat-wire (F-PLAT-1-2): the MSI-evidence authoring leg —
            // the same pre-publish window and sibling-call convention.
            // plat-wire-2: the evaluated set widens past the DMAR scope
            // list to `msi_author_bdfs` — DMAR scopes first (verbatim
            // order, unprobed scopes keep their `Unprobed` rows), then
            // the wholesale-only probe tail in probe order. Each probed
            // endpoint's synthetic `PciMsi{bdf,0}` placeholder graduates
            // to a real declaration only through the enumeration's
            // cap-header evidence; unprobed/malformed/cap-absent
            // endpoints keep the marker, and a probed BDF no record
            // names verdicts `RecordAbsent` (records still join only
            // through DMAR scope — the honest bound).
            author_endpoint_msi(
                &mut state.device_tree,
                msi_author_bdfs(dmar, &hints.endpoint_msi).as_slice(),
                &hints.endpoint_msi,
                &mut msi_verdicts,
            );
        }
        Ok::<_, crate::platform::error::PlatformError>(state)
    })?;
    Ok(true)
}

/// Install the frozen state; returns false if state already existed.
pub fn install(state: Phase2PlatformState) -> bool {
    if PHASE2_STATE.get().is_some() {
        return false;
    }
    PHASE2_STATE.call_once(|| state);
    true
}

/// Diagnostics helper: the installed manifest online mask (if any).
pub fn installed_mask() -> Option<u64> {
    PHASE2_STATE.get().map(|s| s.online_mask())
}
