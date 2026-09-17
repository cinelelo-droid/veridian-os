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

use crate::acpi::madt::{ApicInterface, CpuAvailability, CpuDescriptor, PlatformTopology};
use crate::platform::PlatformManifest;
use crate::platform::attributes::{
    ArchitectureClass, DeviceCapabilities, EnabledState, InterruptDomainClass,
};
use crate::platform::broker::PlatformManifest as BrokerManifest;
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::device_tree::{
    AuthorityGrantClass, AuthorityRecord, DeviceId, DeviceTree, DeviceType, PlatformDevice,
};
use crate::platform::error::Result;
use crate::platform::interrupt::InterruptSource;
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
// namespace; namespace `DECLARED_DEVICE_NAMESPACE` carries the declared
// records a namespace-1 `SYS_DEVICE_CLAIM` target names by `identifier`.

/// Device namespace for statically-declared (authored) device records.
pub const DECLARED_DEVICE_NAMESPACE: u32 = 1;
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
/// Declared test device IRQ singleton (ISA line 11 — unused by the
/// standard QEMU q35 ISA allocation).
pub const DECLARED_TEST_DEVICE_IRQ: u16 = 11;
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
}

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

    // Framebuffer as a declared resource (when bootinfo carries one) —
    // mirrors the slot-21 foreign untyped exactly.
    if let Some((phys, len)) = hints.framebuffer {
        device_tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, DECLARED_FRAMEBUFFER_DEVICE_ID),
                DeviceType::Display,
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(phys, len)?,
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

    for (index, cpu) in topology.cpus.iter().enumerate() {
        // Real-MADT constraint: apic ids are unique hardware identities.
        // Duplicate ids describe a malformed table (negative vector).
        if cpu_apic_ids[..cpu_count.min(64)].contains(&cpu.apic_id) {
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

    for (index, cpu) in topology.cpus.iter().enumerate() {
        // Real-MADT constraint: apic ids are unique hardware identities.
        // Duplicate ids describe a malformed table (negative vector).
        if cpu_apic_ids[..cpu_count.min(64)].contains(&cpu.apic_id) {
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
    // R0.8 Phase 24.1: the ownership table starts empty at boot — no
    // claims have been issued yet, and a re-init cannot leak stale
    // ownership (nothing consults it outside tests until Phase 24.3+).
    crate::platform::ownership::reset_ownership();
    let mut guard = PHASE2_BROKER.lock();
    if guard.is_none() {
        *guard = Some(crate::platform::broker::DeviceBroker::new(
            &state.device_tree,
        ));
    }
    Ok(count)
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
    let mut state = freeze_from_madt(topology)?;
    // R0.8 Phase 24.1: declared resource-bearing records are authored into
    // the frozen inventory here — `freeze_from_madt` itself stays pure
    // MADT (golden vectors preserved); invalid records fail the install.
    author_declared_resources(&mut state.device_tree, hints)?;
    PHASE2_STATE.call_once(|| state);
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
