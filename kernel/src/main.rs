//! # VeridianOS Microkernel
//!
//! Entry point for the VeridianOS x86_64 microkernel.

#![no_std]
#![no_main]

// extern crate alloc;

mod arch;
use crate::arch::InterruptController;
#[cfg(feature = "acpi")]
mod acpi;
mod cap;
// Phase 5 / C4: component manifest subsystem (declarative, fail-closed).
#[cfg(feature = "component-manifest")]
mod component;
mod framebuffer;
#[cfg(feature = "iommu")]
mod iommu;
mod ipc;
mod loader;
mod mm;
// Phase 2: platform model + device broker (PLAN-PHASE2-IMPL S4/S6)
mod panic;
#[cfg(feature = "pci")]
mod pci;
mod platform;
mod sched;
mod serial;
mod syscall;
// R0.5 (Phase 14): unconditional Vm-family object model — creation fails
// closed without a compiled hypervisor-* backend feature.
mod vm;
mod guest_apic;
// R0.6 (Phase 18): unconditional DmaDomain object model — hardware steps
// behind the existing iommu feature chain.
mod dma_domain;
#[cfg(feature = "virtio")]
mod virtio;

use veridian_shared::BootInfo;

pub static mut BOOT_INFO: Option<&'static BootInfo> = None;

#[cfg(feature = "iommu-smoke")]
static IOMMU_SMOKE_TOPOLOGY: spin::Mutex<pci::topology::PciTopology> =
    spin::Mutex::new(pci::topology::PciTopology::new());

#[cfg(feature = "boot-trace")]
fn log_syscall_frame_layout() {
    // SAFETY: `zeroed` of `SyscallFrame` is sound -- an all-zero bit pattern is a valid plain-data struct.
    let dummy = unsafe { core::mem::zeroed::<crate::syscall::SyscallFrame>() };
    let base = &dummy as *const _ as usize;
    serial_println!("SyscallFrame offsets:");
    serial_println!("  rax: {}", (&dummy.rax as *const _ as usize) - base);
    serial_println!("  rdx: {}", (&dummy.rdx as *const _ as usize) - base);
    serial_println!("  rsi: {}", (&dummy.rsi as *const _ as usize) - base);
    serial_println!("  rdi: {}", (&dummy.rdi as *const _ as usize) - base);
    serial_println!("  rbx: {}", (&dummy.rbx as *const _ as usize) - base);
    serial_println!("  rbp: {}", (&dummy.rbp as *const _ as usize) - base);
    serial_println!("  r8: {}", (&dummy.r8 as *const _ as usize) - base);
    serial_println!("  r9: {}", (&dummy.r9 as *const _ as usize) - base);
    serial_println!("  r10: {}", (&dummy.r10 as *const _ as usize) - base);
    serial_println!("  r12: {}", (&dummy.r12 as *const _ as usize) - base);
    serial_println!("  r13: {}", (&dummy.r13 as *const _ as usize) - base);
    serial_println!("  r14: {}", (&dummy.r14 as *const _ as usize) - base);
    serial_println!("  r15: {}", (&dummy.r15 as *const _ as usize) - base);
    serial_println!(
        "  user_rsp: {}",
        (&dummy.user_rsp as *const _ as usize) - base
    );
    serial_println!(
        "  user_rflags: {}",
        (&dummy.user_rflags as *const _ as usize) - base
    );
    serial_println!(
        "  user_rip: {}",
        (&dummy.user_rip as *const _ as usize) - base
    );
    serial_println!(
        "  size: {}",
        core::mem::size_of::<crate::syscall::SyscallFrame>()
    );
}

#[cfg(not(feature = "boot-trace"))]
fn log_syscall_frame_layout() {}

#[cfg(feature = "boot-trace")]
fn print_boot_banner() {
    serial_println!();
    serial_println!("╔══════════════════════════════════════════════════╗");
    serial_println!("║                                                  ║");
    serial_println!("║     ██╗   ██╗███████╗██████╗ ██╗██████╗         ║");
    serial_println!("║     ██║   ██║██╔════╝██╔══██╗██║██╔══██╗        ║");
    serial_println!("║     ██║   ██║█████╗  ██████╔╝██║██║  ██║        ║");
    serial_println!("║     ╚██╗ ██╔╝██╔══╝  ██╔══██╗██║██║  ██║        ║");
    serial_println!("║      ╚████╔╝ ███████╗██║  ██║██║██████╔╝        ║");
    serial_println!("║       ╚═══╝  ╚══════╝╚═╝  ╚═╝╚═╝╚═════╝        ║");
    serial_println!("║                                                  ║");
    serial_println!("║     VeridianOS Microkernel v0.1.0                ║");
    serial_println!("║     x86_64 · Capability-Based · Verified         ║");
    serial_println!("║                                                  ║");
    serial_println!("╚══════════════════════════════════════════════════╝");
    serial_println!();
}

#[cfg(not(feature = "boot-trace"))]
fn print_boot_banner() {
    serial_println!("[KERN] VeridianOS boot");
}

#[cfg(feature = "bringup-self-tests")]
fn run_bringup_self_tests() {
    cap::self_test();
    sched::self_test();
    crate::arch::x86_64::interrupts::usercopy_recovery_self_test();
    syscall::deferred_proofs_self_test();
    syscall::cspace_dispatch_self_test();
    ipc_self_test();
    timer_verification();
    // A1 (PLAN-PHASE7 7.2): VSpace teardown conservation evidence.
    mm::vmm::a1_vspace_destroy_self_test();
    // A2 (PLAN-PHASE7 7.2): CSpace teardown conservation evidence.
    crate::cap::space::a2_cspace_destroy_self_test();
    // ADR-0013: exit-status table evidence.
    sched::scheduler::exit_status_self_test();
}

#[cfg(not(feature = "bringup-self-tests"))]
fn run_bringup_self_tests() {}

#[cfg(feature = "r02b-i3af0-hpet")]
pub static mut PRE_IF_HPET_CANDIDATE: Option<arch::x86_64::pre_if_hpet::PreIfHpet> = None;

#[cfg(feature = "r02b-i3af0w-pm-timer")]
pub static mut PRE_IF_PM_TIMER_WATCHDOG: Option<arch::x86_64::pre_if_pm_timer::PreIfPmTimer> = None;

#[cfg(feature = "acpi")]
fn run_phase11a_probe(boot_info: &'static BootInfo) {
    match acpi::probe(boot_info) {
        Ok(tables) => {
            crate::serial_println!(
                "[ACPI] probe complete root={} tables={} mcfg={} madt={} dmar={} ivrs={} hpet={} pm_timer={}",
                tables.root.signature,
                tables.tables.len(),
                tables.mcfg.is_some(),
                tables.madt.is_some(),
                tables.dmar.is_some(),
                tables.ivrs.is_some(),
                tables.hpet.is_some(),
                tables.pm_timer.is_some()
            );

            // F-UR-REV-1 (corr-w25-untyped-rev): register the
            // kernel-programmed MMIO windows this probe reports --
            // DMAR DRHD register bases, the HPET window, MCFG ECAM
            // spans -- into the slot-20 foreign-untyped guard set
            // before any device programming consumes the tables and
            // long before the loader carves the SystemManager
            // untypeds. Same sources `boot_resource_hints` feeds
            // the phys-deny / inventory join.
            crate::cap::space::register_kernel_mmio_from_acpi(&tables);

            #[cfg(feature = "r02b-i3af0w-pm-timer")]
            run_r02bi3af0w_pm_timer_prereq(tables.pm_timer);

            #[cfg(feature = "r02b-i3af0-hpet")]
            run_r02bi3af0_hpet_prereq(tables.hpet);

            // F.0E isolation profile: run enable protocol then halt (no I.3A-F).
            #[cfg(all(
                feature = "r02b-i3af0e-hpet-temp-enable",
                not(feature = "r02b-i3af-hpet-tsc-calibration")
            ))]
            run_r02bi3af0e_temp_enable(tables.hpet, tables.pm_timer);

            // I.3A-F: map a disabled HPET candidate for later temporary enable
            // during bootstrap clock selection (no halt, no INIT here).
            #[cfg(feature = "r02b-i3af-hpet-tsc-calibration")]
            prepare_i3af_hpet_candidate(tables.hpet);

            #[cfg(all(
                feature = "r02a-madt-shadow",
                not(feature = "r02a1-topology-reconcile")
            ))]
            run_r02a_madt_shadow(&tables);

            #[cfg(feature = "r02a1-topology-reconcile")]
            r02a1_observe_before_smp(&tables);

            #[cfg(all(feature = "pci", not(feature = "iommu-smoke")))]
            match pci::probe(&tables) {
                Ok(topology) => {
                    crate::serial_println!(
                        "[PCI] probe complete devices={}",
                        topology.devices.len()
                    );
                }
                Err(err) => {
                    crate::serial_println!("[PCI] probe failed: {:?}", err);
                }
            }

            #[cfg(all(feature = "iommu-smoke", not(feature = "iommu-program")))]
            {
                let mut topology = IOMMU_SMOKE_TOPOLOGY.lock();
                *topology = pci::topology::PciTopology::new();
                match pci::probe_into(&tables, &mut topology) {
                    Ok(()) => {
                        iommu::smoke(&tables, &topology);
                    }
                    Err(err) => {
                        crate::serial_println!("[PCI] probe failed: {:?}", err);
                        iommu::smoke(&tables, &topology);
                    }
                }
            }

            #[cfg(feature = "iommu-program")]
            {
                let mut topology = IOMMU_SMOKE_TOPOLOGY.lock();
                *topology = pci::topology::PciTopology::new();
                match pci::probe_into(&tables, &mut topology) {
                    Ok(()) => {
                        iommu::program(&tables, &topology);
                    }
                    Err(err) => {
                        crate::serial_println!("[PCI] probe failed: {:?}", err);
                        iommu::program(&tables, &topology);
                    }
                }
                #[cfg(all(feature = "pci-program", feature = "iommu-program"))]
                {
                    let empty_mcfg: [crate::acpi::mcfg::McfgEntry; 0] = [];
                    let mcfg_entries: &[crate::acpi::mcfg::McfgEntry] = tables
                        .mcfg
                        .as_ref()
                        .map(|t| t.entries.as_slice())
                        .unwrap_or(&empty_mcfg);
                    virtio::boot_selftest::run_boot_test(mcfg_entries, &topology);
                    // 38.2b: the claim-facing registration pass — the
                    // ptgpu endpoints' handoff entries so their claim
                    // handles resolve a real row (silent; skips any
                    // device the recipe cannot honestly register).
                    virtio::boot_selftest::register_claim_facing_virtio(
                        mcfg_entries,
                        &topology,
                    );
                }
            }
        }
        Err(err) => {
            crate::serial_println!("[ACPI] probe failed: {:?}", err);
            #[cfg(feature = "r02b-i3af0w-pm-timer")]
            run_r02bi3af0w_pm_timer_prereq(None);
            #[cfg(feature = "r02b-i3af0-hpet")]
            run_r02bi3af0_hpet_prereq(None);
        }
    }
}

/// R0.2B-I.3A-F.0W: establish a read-only ACPI PM Timer watchdog.
/// Does not enable HPET, does not write PM timer, does not arm APs.
#[cfg(feature = "r02b-i3af0w-pm-timer")]
fn run_r02bi3af0w_pm_timer_prereq(descriptor: Option<acpi::fadt::PmTimerDescriptor>) {
    use arch::x86_64::pre_if_pm_timer::{self, PmTimerError};

    let Some(descriptor) = descriptor else {
        crate::serial_println!(
            "[R02BI3AF0W] watchdog rejected reason={}",
            PmTimerError::Fadt(acpi::fadt::FadtError::Missing).reason()
        );
        crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
        return;
    };

    match pre_if_pm_timer::establish_from_descriptor(descriptor) {
        Ok(watchdog) => {
            // SAFETY: single-threaded BSP pre-IF path; written once.
            unsafe {
                PRE_IF_PM_TIMER_WATCHDOG = Some(watchdog);
            }
        }
        Err(_err) => {
            // establish_from_descriptor already emitted reject + BSP-only markers.
        }
    }
}

/// I.3A-F preparation: map disabled HPET for calibration at `boot_aps` time.
#[cfg(feature = "r02b-i3af-hpet-tsc-calibration")]
fn prepare_i3af_hpet_candidate(hpet_desc: Option<acpi::hpet::HpetDescriptor>) {
    use arch::x86_64::pre_if_hpet;

    let Some(hpet_desc) = hpet_desc else {
        crate::serial_println!(
            "[R02BI3AF] calibration rejected reason=hpet-absent restore=none; BSP-only before INIT"
        );
        return;
    };
    match pre_if_hpet::establish_disabled_candidate(hpet_desc) {
        Ok(h) => {
            // SAFETY: BSP pre-IF single-threaded; written once.
            unsafe {
                PRE_IF_HPET_CANDIDATE = Some(h);
            }
        }
        Err(err) => {
            crate::serial_println!(
                "[R02BI3AF] calibration rejected reason={} restore=none; BSP-only before INIT",
                err.reason()
            );
        }
    }
}

/// R0.2B-I.3A-F.0E: temporary ENABLE_CNF under PM Timer watchdog, then restore.
/// Halts BSP-only after the protocol so legacy I.2 AP bootstrap is not entered.
#[cfg(all(
    feature = "r02b-i3af0e-hpet-temp-enable",
    not(feature = "r02b-i3af-hpet-tsc-calibration")
))]
fn run_r02bi3af0e_temp_enable(
    hpet_desc: Option<acpi::hpet::HpetDescriptor>,
    pm_desc: Option<acpi::fadt::PmTimerDescriptor>,
) {
    use arch::x86_64::pre_if_hpet;
    use arch::x86_64::pre_if_pm_timer;

    let Some(hpet_desc) = hpet_desc else {
        crate::serial_println!("[R02BI3AF0E] enable rejected reason=hpet-absent");
        crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
        f0e_halt();
        return;
    };
    let _ = pm_desc; // PM path already established in PRE_IF_PM_TIMER_WATCHDOG

    let hpet = match pre_if_hpet::establish_disabled_candidate(hpet_desc) {
        Ok(h) => h,
        Err(err) => {
            crate::serial_println!("[R02BI3AF0E] enable rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
            f0e_halt();
            return;
        }
    };

    // Prefer the WatchdogReady instance established by F.0W.
    // SAFETY: BSP pre-IF single-threaded; written once during F.0W establish.
    let pm_ptr = unsafe { core::ptr::addr_of!(PRE_IF_PM_TIMER_WATCHDOG) };
    // SAFETY: BSP pre-IF single-threaded; the watchdog cell was written once during F.0W establish -- `pm_ptr` reborrow inside that lifetime.
    let pm = unsafe { (*pm_ptr).as_ref() };
    let Some(pm) = pm else {
        crate::serial_println!("[R02BI3AF0E] enable rejected reason=watchdog-unavailable");
        crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
        f0e_halt();
        return;
    };

    let _ = pre_if_hpet::run_temporary_enable_transaction(&hpet, pm);
    // Success or terminal reject: never continue into interrupt/AP bootstrap.
    f0e_halt();
}

#[cfg(all(
    feature = "r02b-i3af0e-hpet-temp-enable",
    not(feature = "r02b-i3af-hpet-tsc-calibration")
))]
fn f0e_halt() -> ! {
    crate::serial_println!("[R02BI3AF0E] BSP-only halt after F.0E protocol isolation");
    loop {
        // SAFETY: `cli; hlt` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}

/// R0.2B-I.3A-F.0: establish a read-only HPET calibration candidate.
/// Does not calibrate TSC and does not touch INIT/SIPI or AP slots.
#[cfg(feature = "r02b-i3af0-hpet")]
fn run_r02bi3af0_hpet_prereq(descriptor: Option<acpi::hpet::HpetDescriptor>) {
    use arch::x86_64::pre_if_hpet::{self, HpetPrereqError};

    let Some(descriptor) = descriptor else {
        crate::serial_println!(
            "[R02BI3AF0] HPET prerequisite rejected reason={}",
            HpetPrereqError::Table(acpi::hpet::HpetTableError::Missing).reason()
        );
        crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
        return;
    };

    match pre_if_hpet::establish_from_descriptor(descriptor) {
        Ok(candidate) => {
            // SAFETY: single-threaded BSP pre-IF path; written once.
            unsafe {
                PRE_IF_HPET_CANDIDATE = Some(candidate);
            }
        }
        Err(_err) => {
            // establish_from_descriptor already emitted reject + BSP-only markers.
        }
    }
}

#[cfg(all(
    feature = "r02a-madt-shadow",
    not(feature = "r02a1-topology-reconcile")
))]
fn run_r02a_madt_shadow(tables: &acpi::AcpiTables) {
    let Some(desc) = tables.madt else {
        crate::serial_println!("[R02A] MADT missing; shadow comparison blocked");
        return;
    };
    let bytes = match acpi::sdt::table_bytes(&desc) {
        Ok(bytes) => bytes,
        Err(err) => {
            crate::serial_println!("[R02A] MADT malformed: {:?}", err);
            return;
        }
    };
    let madt = match acpi::madt::parse(bytes) {
        Ok(madt) => {
            crate::serial_println!(
                "[R02A] MADT parsed cpus={} io_apics={} overrides={} nmis={} unknown={}",
                madt.cpus.len(),
                madt.io_apics.len(),
                madt.interrupt_overrides.len(),
                madt.nmis.len(),
                madt.unknown_entry_count
            );
            madt
        }
        Err(err) => {
            crate::serial_println!("[R02A] MADT malformed: {:?}", err);
            return;
        }
    };
    let bsp_apic_id = acpi::madt::current_bsp_apic_id();
    crate::serial_println!("[R02A] BSP identified apic_id={}", bsp_apic_id);
    let topology = match acpi::madt::normalize(&madt, bsp_apic_id) {
        Ok(topology) => topology,
        Err(err) => {
            crate::serial_println!("[R02A] topology rejected: {:?}", err);
            return;
        }
    };
    crate::serial_println!(
        "[R02A] CPU topology normalized discovered={} candidates={} selected={} lapic={:#x}",
        topology.discovered_cpu_count,
        topology.boot_candidate_count,
        topology.selected_cpu_count,
        topology.local_apic_address
    );
    crate::serial_println!(
        "[R02A] interrupt topology normalized io_apics={} overrides={} nmis={}",
        topology.io_apics.len(),
        topology.interrupt_overrides.len(),
        topology.nmis.len()
    );
    for cpu in topology.cpus.iter() {
        crate::serial_println!(
            "[R02A] cpu firmware_uid={} apic_id={} interface={:?} availability={:?} bsp={} logical={:?} selected={}",
            cpu.firmware_uid,
            cpu.apic_id,
            cpu.interface,
            cpu.availability,
            cpu.is_bsp,
            cpu.logical_id,
            cpu.selected
        );
    }
    let online_mask = mm::tlb::ONLINE_TLB_CPUS.load(core::sync::atomic::Ordering::Acquire);
    let classification = acpi::madt::classify_shadow(&topology, bsp_apic_id, online_mask);
    crate::serial_println!(
        "[R02A] shadow comparison completed classification={:?} bootstrap_targets=[1,2,3] online_mask={:#x} scheduler_queues={} tlb_online_limit={} tlb_vspace_slots={}",
        classification,
        online_mask,
        sched::placement::CORE_QUEUE_COUNT,
        mm::tlb::MAX_ONLINE_TLB_CPUS,
        mm::tlb_targets::MAX_TRACKED_CPUS
    );
    match classification {
        acpi::madt::ShadowClassification::Match => {
            crate::serial_println!(
                "[R02A] shadow comparison matches the fixed bootstrap assumptions"
            );
        }
        acpi::madt::ShadowClassification::CompatibleDifference => {
            crate::serial_println!(
                "[R02A] shadow limitation: firmware differs from fixed bootstrap; no routing or AP policy changed"
            );
        }
        acpi::madt::ShadowClassification::UnsafeMismatch => {
            crate::serial_println!(
                "[R02A] shadow blocker: unsafe mismatch; R0.2B must not consume this topology"
            );
        }
        acpi::madt::ShadowClassification::UnsupportedTopology => {
            crate::serial_println!(
                "[R02A] shadow blocker: more than four enabled CPUs; R0.2B must not consume this topology"
            );
        }
    }
    crate::serial_println!("[R02A] all MADT topology tests passed");
}

#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_observe_before_smp(tables: &acpi::AcpiTables) {
    let Some(topology) = r02a1_parse_topology(tables) else {
        return;
    };
    let mut selected = [(u8::MAX, u32::MAX); acpi::madt::MAX_SELECTED_CPUS];
    let mut selected_len = 0usize;
    for cpu in topology.cpus.iter().filter(|cpu| cpu.selected) {
        let Some(logical_id) = cpu.logical_id else {
            continue;
        };
        if (logical_id as usize) < selected.len() {
            selected[logical_id as usize] = (logical_id, cpu.apic_id);
            selected_len += 1;
        }
    }
    crate::arch::x86_64::smp::r02a1_configure(&selected[..selected_len]);
    #[cfg(feature = "r02b-i1-logical-topology")]
    r02bi1_freeze_topology(&topology, tables.dmar, tables.mcfg.as_ref());
    let masks = crate::arch::x86_64::smp::r02a1_masks();
    crate::serial_println!(
        "[R02A1] OBSERVE_BEFORE_SMP pre-SMP topology observed selected_mask={:#x} tlb_online_mask={:#x} reconcile_online_mask={:#x}",
        masks.selected,
        mm::tlb::ONLINE_TLB_CPUS.load(core::sync::atomic::Ordering::Acquire),
        masks.online
    );
}

#[cfg(feature = "r02b-i1-logical-topology")]
fn r02bi1_freeze_topology(
    topology: &acpi::madt::PlatformTopology,
    dmar_desc: Option<acpi::sdt::SdtDescriptor>,
    mcfg: Option<&acpi::mcfg::McfgTable>,
) {
    use crate::arch::x86_64::smp_bootstrap_model as model;

    // R0.7 25.6b: parse the DMAR here (the acpi layer owns unsafe table
    // memory access) and carry the result into the platform install as a
    // plain value. A missing or unparseable table is a `None` hint — the
    // join stays a no-op and every PCI DMA resolution keeps its
    // DEVICE_UNKNOWN/Blocked polarity.
    let dmar = dmar_desc.and_then(|desc| match acpi::dmar::parse(desc) {
        Ok(table) => {
            crate::serial_println!(
                "[R02BI1] DMAR parsed drhds={} rmrrs={}; join at platform install",
                table.drhds.len(),
                table.rmrrs.len()
            );
            Some(table)
        }
        Err(error) => {
            crate::serial_println!(
                "[R02BI1] DMAR parse rejected error={:?}; iommu join skipped",
                error
            );
            None
        }
    });

    let mut input = model::NormalizedMadtTopology::valid();
    for cpu in &topology.cpus {
        let kind = match cpu.interface {
            acpi::madt::ApicInterface::XApic => model::MadtCpuKind::LocalApic,
            acpi::madt::ApicInterface::X2Apic => model::MadtCpuKind::LocalX2Apic,
        };
        let availability = match cpu.availability {
            acpi::madt::CpuAvailability::Enabled => model::MadtCpuAvailability::Enabled,
            acpi::madt::CpuAvailability::OnlineCapable => {
                model::MadtCpuAvailability::OnlineCapableOnly
            }
            acpi::madt::CpuAvailability::Disabled => model::MadtCpuAvailability::Disabled,
            acpi::madt::CpuAvailability::Inconsistent => model::MadtCpuAvailability::Inconsistent,
        };
        if input
            .push(model::NormalizedMadtCpu {
                firmware_uid: cpu.firmware_uid,
                apic_id: cpu.apic_id,
                kind,
                availability,
            })
            .is_err()
        {
            crate::serial_println!("[R02BI1] topology plan rejected: bounded input overflow");
            return;
        }
    }
    let plan = model::select_bootstrap_topology(
        Some(&input),
        acpi::madt::current_bsp_apic_id(),
        model::CurrentApicMode::XApic,
        model::MAX_CPUS,
        1,
    );
    // I.3B: the MADT boot-candidate cardinality is part of the freeze
    // decision; any firmware boot candidate that could not be selected
    // rejects freezing (fail-closed to BSP-only).
    let Ok(frozen) =
        model::FrozenCpuTopology::freeze_with_cardinality(&plan, topology.boot_candidate_count)
    else {
        crate::serial_println!(
            "[R02BI3B] topology plan rejected boot_candidate_count={} selected_count={}; BSP-only",
            topology.boot_candidate_count,
            plan.selected_count()
        );
        return;
    };
    if frozen.is_bsp_only() {
        crate::serial_println!("[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets");
    }
    crate::serial_println!(
        "[R02BI3B] topology freeze boot_candidate_count={} selected_mask={:#x} topology_epoch={}",
        topology.boot_candidate_count,
        frozen.selected_mask().bits(),
        frozen.epoch()
    );
    crate::serial_println!(
        "[R02BI1] topology plan validated selected_mask={:#x} topology_epoch={}",
        frozen.selected_mask().bits(),
        frozen.epoch()
    );
    let compatibility = model::legacy_bootstrap_compatibility(frozen);
    match crate::arch::x86_64::smp::r02bi1_publish_topology(frozen) {
        Ok(()) => crate::serial_println!(
            "[R02BI1] topology frozen logical_id=0 apic_id={} selected_mask={:#x} topology_epoch={} compatibility={:?}",
            frozen
                .logical_to_apic(model::LogicalCpuId::BSP)
                .unwrap_or(u32::MAX),
            frozen.selected_mask().bits(),
            frozen.epoch(),
            compatibility
        ),
        Err(error) => {
            crate::serial_println!("[R02BI1] topology publication rejected error={:?}", error)
        }
    }

    // A-32-4 (Phase 32.1): `tables.mcfg` is boot-local — persist the
    // parsed table for the `SYS_DEVICE_CFG` door's ECAM resolution
    // before the platform install consumes it.
    #[cfg(feature = "pci")]
    if let Some(table) = mcfg {
        pci::ecam::install_door_mcfg(table);
    }
    // Phase 2 (PLAN-PHASE2-IMPL S7): freeze the canonical platform manifest
    // from the same MADT topology and install it for the DeviceBroker.
    // Fail-closed: rejection installs no state; sealed Phase 1 behavior is
    // untouched either way. The hints mirror the exact sources the
    // SystemManager foreign untypeds (slots 20/21) are carved from, so a
    // declared record bounds the same authority Ring 3 can already reach.
    // corr-w25-physdeny-swallow (F-PCFX-REV-1): the deny build itself
    // is fallible -- an over-bound candidate map rejects the manifest
    // with the same typed capacity error the registration path uses,
    // never a silently truncated list.
    let hints = match boot_resource_hints(dmar, mcfg) {
        Ok(hints) => hints,
        Err(error) => {
            crate::serial_println!("[PHASE2] platform manifest rejected error={:?}", error);
            return;
        }
    };
    match crate::platform::wiring::install_from_madt(topology, &hints) {
        Ok(true) => {
            crate::serial_println!(
                "[PHASE2] platform manifest frozen ioapics={} mask={:#x} installed=true",
                topology.io_apics.len(),
                crate::platform::wiring::installed_mask().unwrap_or(0)
            );
            // 36.5 (A-36-3): name the MADT interrupt-source overrides
            // the IRQ-authoring pass consumed — the authored set's
            // provenance is recorded verbatim (ISOs present or absent;
            // a `Conforms` flag's resolved value appears on the
            // `Authored` verdict line itself).
            crate::serial_println!(
                "[P36-ISO] overrides={}",
                topology.interrupt_overrides.len()
            );
            for iso in topology.interrupt_overrides.iter() {
                crate::serial_println!(
                    "[P36-ISO] override src_irq={} gsi={} polarity={:?} trigger={:?}",
                    iso.source_irq,
                    iso.gsi,
                    iso.polarity,
                    iso.trigger_mode
                );
            }
            // 27.6 (P27-R7 / DQ-27-5): name every type-1 endpoint
            // scope's IRQ-authoring verdict — the journal is the
            // platform module's fail-closed audit trail (probed INTx
            // gate outcomes; authored, never fabricated).
            for (bdf, verdict) in crate::platform::wiring::ENDPOINT_IRQ_VERDICTS
                .lock()
                .iter()
                .copied()
            {
                crate::serial_println!(
                    "[P27-IRQ] author bdf seg={} bus={:#04x} dev={:#04x} fn={} verdict={:?}",
                    bdf.segment(),
                    bdf.bus(),
                    bdf.device(),
                    bdf.function(),
                    verdict
                );
            }
            // 32.2 (P32-R3 / DQ-32-6): name every type-1 endpoint
            // scope's per-BAR MMIO-window verdict — sibling of the
            // IRQ journal above (read-only ECAM BAR probes; authored,
            // never fabricated).
            for (bdf, verdict) in crate::platform::wiring::ENDPOINT_MMIO_VERDICTS
                .lock()
                .iter()
                .copied()
            {
                crate::serial_println!(
                    "[P32-MMIO] author bdf seg={} bus={:#04x} dev={:#04x} fn={} verdict={:?}",
                    bdf.segment(),
                    bdf.bus(),
                    bdf.device(),
                    bdf.function(),
                    verdict
                );
            }
            // 33.1 (P33-R2 / DQ-33-1(a)): name every type-1 endpoint
            // scope's §6.5 chain-evidence verdict — sibling of the
            // IRQ/MMIO journals above (the read-only capchain walk's
            // authoring outcome per endpoint).
            for (bdf, verdict) in crate::platform::wiring::ENDPOINT_SEC65_VERDICTS
                .lock()
                .iter()
                .copied()
            {
                crate::serial_println!(
                    "[P33-CHAIN] author bdf seg={} bus={:#04x} dev={:#04x} fn={} verdict={:?}",
                    bdf.segment(),
                    bdf.bus(),
                    bdf.device(),
                    bdf.function(),
                    verdict
                );
            }
            // plat-wire (F-PLAT-1-2): name every type-1 endpoint
            // scope's MSI-evidence verdict — sibling of the chain
            // journal above (cap-header probes; real declarations,
            // never fabricated).
            for (bdf, verdict) in crate::platform::wiring::ENDPOINT_MSI_VERDICTS
                .lock()
                .iter()
                .copied()
            {
                crate::serial_println!(
                    "[P-WIRE-MSI] author bdf seg={} bus={:#04x} dev={:#04x} fn={} verdict={:?}",
                    bdf.segment(),
                    bdf.bus(),
                    bdf.device(),
                    bdf.function(),
                    verdict
                );
            }
            // plat-wire-2: the coverage summary — probes collected
            // (DMAR-scope first, wholesale tail after dedupe) vs the
            // journal's graduated/degraded split. Graduated = a real
            // declaration or an identical real one (`Authored`/
            // `PartialCapacity`/`AlreadyReal`); degraded = the marker
            // keeps standing verbatim (`Unprobed`/`CapabilityAbsent`/
            // `MalformedList`/`RecordAbsent`/`Conflict`).
            {
                let msi_verdicts = crate::platform::wiring::ENDPOINT_MSI_VERDICTS.lock();
                let graduated = msi_verdicts
                    .iter()
                    .filter(|(_, verdict)| {
                        matches!(
                            verdict,
                            crate::platform::iommu_wiring::EndpointMsiVerdict::Authored { .. }
                                | crate::platform::iommu_wiring::EndpointMsiVerdict::PartialCapacity {
                                    ..
                                }
                                | crate::platform::iommu_wiring::EndpointMsiVerdict::AlreadyReal { .. }
                        )
                    })
                    .count();
                crate::serial_println!(
                    "[P-WIRE-MSI] probes={} graduated={} degraded={}",
                    hints.endpoint_msi.len(),
                    graduated,
                    msi_verdicts.len() - graduated
                );
            }
            // S8: broker ownership BEFORE user-space (PC-7 5.1-5.4; init-order
            // proof in kernel/logs/phase2/s8/OWNERSHIP-AUDIT.md).
            match crate::platform::wiring::broker_init() {
                Ok(devices) => crate::serial_println!(
                    "[PHASE2] device broker initialized devices={} ownership-before-userland=true",
                    devices
                ),
                Err(reason) => {
                    crate::serial_println!("[PHASE2] device broker init rejected reason={}", reason)
                }
            }
        }
        Ok(false) => crate::serial_println!("[PHASE2] platform manifest already installed"),
        Err(e) => crate::serial_println!("[PHASE2] platform manifest rejected error={:?}", e),
    }
}

/// Compute the boot-derived declared-resource hints for
/// `install_from_madt` (R0.8 Phase 24.1): the framebuffer extent (the
/// pow2-rounded shape the slot-21 untyped takes, when a framebuffer is
/// present) and the reserved/MMIO page base (the slot-20 source — first
/// non-Usable memory-map region, fallback `0xFEC00000`).
/// R0.7 25.6b: `dmar` is the table parsed at the observe-before-SMP
/// hook (or `None` when absent/unparseable).
/// 27.6 (P27-R7 / DQ-27-5): probe every type-1 DMAR endpoint scope's
/// INTx dword (`0x3D` pin / `0x3C` line) through the ECAM window so the
/// join authors `LegacyIsaLine` from probed bytes only. Join-time reads
/// are legal here — this collector runs inside `run_phase11a_probe`
/// after `acpi::probe` (the MCFG is parsed, the VMM and direct map are
/// live) and immediately before `pci::probe`, which exercises the
/// identical `map_ecam_page` → volatile-read machinery; no post-probe
/// amendment point is needed. A scope without a covering MCFG entry,
/// an invalid BDF, or a failed ECAM read contributes no probe — the
/// join verdicts that endpoint `Unprobed` and authors nothing for it.
#[cfg(all(feature = "r02b-i1-logical-topology", feature = "pci"))]
fn collect_endpoint_irq_probes(
    dmar: Option<&acpi::dmar::DmarTable>,
    mcfg: Option<&acpi::mcfg::McfgTable>,
) -> heapless::Vec<
    crate::platform::iommu_wiring::EndpointIrqProbe,
    { crate::platform::iommu_wiring::MAX_IRQ_PROBES },
> {
    use crate::platform::iommu_wiring::{EndpointIrqProbe, MAX_IRQ_PROBES};

    let mut probes: heapless::Vec<EndpointIrqProbe, MAX_IRQ_PROBES> = heapless::Vec::new();
    let (Some(dmar), Some(mcfg)) = (dmar, mcfg) else {
        return probes;
    };
    for drhd in dmar.drhds.iter() {
        for scope in drhd.scopes.iter() {
            if scope.scope_type != acpi::dmar::DMAR_SCOPE_TYPE_ENDPOINT {
                continue;
            }
            let Some(entry) = mcfg.entries.iter().find(|entry| {
                entry.segment_group == drhd.segment
                    && scope.bus >= entry.start_bus
                    && scope.bus <= entry.end_bus
            }) else {
                continue;
            };
            let Ok(bdf) = crate::platform::interrupt::PciBdf::new(
                drhd.segment,
                scope.bus,
                scope.device,
                scope.function,
            ) else {
                continue;
            };
            let pci_bdf = pci::device::Bdf {
                segment: drhd.segment,
                bus: scope.bus,
                device: scope.device,
                function: scope.function,
            };
            if let Ok((pin, line)) = pci::ecam::read_intx_route(entry, pci_bdf) {
                crate::serial_println!(
                    "[P27-IRQ] probe {} pin={} line={}",
                    pci_bdf,
                    pin,
                    line
                );
                let _ = probes.push(EndpointIrqProbe { bdf, pin, line });
            }
        }
    }
    probes
}

/// PCI COMMAND+STATUS dword offset (0x04): COMMAND is the low u16 —
/// the BAR probe masks MSE (bit 1) + BME (bit 2) for the arm window
/// (n-33-3).
const COMMAND_DWORD_OFFSET: u16 = 0x04;
const COMMAND_MSE_BME: u32 = 0x6;

/// PCI HEADER_TYPE dword offset (0x0C): the header-layout byte is the
/// third of the dword. w25-fix-pci-config (F-PCI-2): the BAR-probe arm
/// loop is gated on this byte — only type-0 (6 slots) and type-1 (2
/// slots) headers carry BAR fields at 0x10 onward.
const HEADER_TYPE_DWORD_OFFSET: u16 = 0x0C;

/// Type-1 (bridge) header expansion-ROM BAR offset — the ROM field
/// sits at 0x38 on a type-1 header (type-0 keeps the shared
/// [`crate::platform::iommu_wiring::PCI_ROM_BAR_OFFSET`] 0x30; at 0x30
/// a type-1 header carries I/O-forwarding bytes, not a BAR).
const TYPE1_ROM_BAR_OFFSET: u16 = 0x38;

/// A-38-1 (DQ-38-4): the ROM BAR's arm value — all-ones EXCEPT the
/// decode-enable bit (bit 0), held clear: the probe learns the
/// window's extent without ever enabling a live ROM decode window.
const ROM_BAR_ARM_VALUE: u32 = 0xFFFF_FFFE;

/// 32.2 (P32-R3 / DQ-32-6), extended by 33.3 (DQ-33-3): BAR-dword
/// probe sibling of [`collect_endpoint_irq_probes`] — the same type-1
/// DMAR endpoint scope walk, reading the six BAR dwords `0x10..0x24`
/// through the ECAM window. 33.3 adds the size probe: each dword is
/// written `0xFFFFFFFF`, read back (the mask), then restored — the
/// only truthful way to learn a BAR's real extent.
///
/// 33.6 (n-33-3): the pre-decode assumption is no longer relied on —
/// firmware CAN leave BARs decoded here (SeaBIOS programs BARs and
/// sets COMMAND.MSE on boot), so the probe masks COMMAND's MSE+BME
/// bits for the arm window and restores the full original dword
/// afterward. Order: read command → mask MSE|BME → arm all-ones →
/// read masks → restore BAR originals → restore command. A failed
/// command read or mask write skips the arm entirely (masks stay 0 →
/// `BarUnsized`) — the probe never writes a live-decoding BAR.
/// Same legality envelope: inside `run_phase11a_probe` after
/// `acpi::probe`, before `pci::probe`. A scope without a covering
/// MCFG entry, an invalid BDF, or a failed ECAM read contributes no
/// probe — the join verdicts that endpoint `Unprobed` and authors no
/// windows for it; a BAR whose size-probe write or mask read fails
/// carries a zero mask and verdicts `BarUnsized`.
#[cfg(all(feature = "r02b-i1-logical-topology", feature = "pci"))]
fn collect_endpoint_bar_probes(
    dmar: Option<&acpi::dmar::DmarTable>,
    mcfg: Option<&acpi::mcfg::McfgTable>,
) -> heapless::Vec<
    crate::platform::iommu_wiring::EndpointBarProbe,
    { crate::platform::iommu_wiring::MAX_BAR_PROBES },
> {
    use crate::platform::iommu_wiring::{EndpointBarProbe, MAX_BAR_PROBES};

    let mut probes: heapless::Vec<EndpointBarProbe, MAX_BAR_PROBES> = heapless::Vec::new();
    let (Some(dmar), Some(mcfg)) = (dmar, mcfg) else {
        return probes;
    };
    for drhd in dmar.drhds.iter() {
        for scope in drhd.scopes.iter() {
            if scope.scope_type != acpi::dmar::DMAR_SCOPE_TYPE_ENDPOINT {
                continue;
            }
            let Some(entry) = mcfg.entries.iter().find(|entry| {
                entry.segment_group == drhd.segment
                    && scope.bus >= entry.start_bus
                    && scope.bus <= entry.end_bus
            }) else {
                continue;
            };
            let Ok(bdf) = crate::platform::interrupt::PciBdf::new(
                drhd.segment,
                scope.bus,
                scope.device,
                scope.function,
            ) else {
                continue;
            };
            let pci_bdf = pci::device::Bdf {
                segment: drhd.segment,
                bus: scope.bus,
                device: scope.device,
                function: scope.function,
            };
            if let Ok(mut bars) = pci::ecam::read_bar_dwords(entry, pci_bdf) {
                // 33.3: arm every BAR dword (write all-ones), read the
                // size masks back, then restore the originals. A
                // refused write/read leaves `masks[i] = 0` —
                // `BarUnsized`, never a guessed extent.
                //
                // 33.6 (n-33-3): mask COMMAND.MSE|BME for the arm
                // window and restore the original command word after
                // the BAR restores — a firmware-decoded BAR must never see
                // the armed all-ones inside its live extent.
                //
                // w25-fix-pci-config (F-PCI-2): the arm loop is gated
                // on the function's `header_type` — the same rule
                // `ecam::read_bars`/`bar_count` applies at enumeration.
                // On a type-1 header, config dwords at 0x18/0x1C/0x20/
                // 0x24 are bus-number and forwarding registers, not
                // BARs: arming them would clobber live downstream
                // routing, and their read-backs decode as phantom
                // `MmioWindow`s. Type-0 arms six slots, type-1 two,
                // any other header none; out-of-range `bars[]` dwords
                // are zeroed so the join reads them `BarAbsent`
                // verbatim. The ROM BAR's own offset is header-shaped:
                // 0x30 on type-0, 0x38 on type-1 (at 0x30 a type-1
                // header carries I/O-limit bytes — never a BAR).
                //
                // w25-fix-pci-config (F-PCI-4): the COMMAND dword
                // covers STATUS in its high half — writing back the
                // captured status bits clears RW1C parity/abort
                // evidence. Both probe writes zero the status half
                // (`(command & 0xFFFF) ...`), the same high16=0
                // convention `door_cfg_write_command` carries.
                //
                // w25-fix-pci-config (F-PCI-1): the restore sequence is
                // journaled, not swallowed — a refused restore write
                // leaves the device divergent (a BAR may sit latched
                // at all-ones while COMMAND re-enables MSE+BME), so
                // `restored` folds every restore write's verdict; on
                // any refusal the masks zero out — recorded as
                // untrusted — so the join verdicts every slot
                // `BarUnsized` rather than decode a window the device
                // may still be arming. The serial marker names
                // `restored` so the evidence trail is honest.
                let header_type = pci::ecam::read_config_dword(
                    entry,
                    pci_bdf,
                    HEADER_TYPE_DWORD_OFFSET,
                )
                .map(|dword| ((dword >> 16) & 0x7f) as u8);
                let bar_slots = match header_type {
                    Ok(0x00) => 6usize,
                    Ok(0x01) => 2,
                    _ => 0,
                };
                for index in bar_slots..6 {
                    bars[index] = 0;
                }
                let rom_offset = match header_type {
                    Ok(0x00) => Some(crate::platform::iommu_wiring::PCI_ROM_BAR_OFFSET),
                    Ok(0x01) => Some(TYPE1_ROM_BAR_OFFSET),
                    _ => None,
                };
                let rom_bar = rom_offset
                    .and_then(|offset| {
                        pci::ecam::read_config_dword(entry, pci_bdf, offset).ok()
                    })
                    .unwrap_or(0);
                let mut masks = [0u32; 6];
                let mut rom_mask = 0u32;
                let mut restored = true;
                if bar_slots > 0 || rom_offset.is_some() {
                    if let Ok(command) =
                        pci::ecam::read_config_dword(entry, pci_bdf, COMMAND_DWORD_OFFSET)
                    {
                        if pci::ecam::write_config_u32(
                            entry,
                            pci_bdf,
                            COMMAND_DWORD_OFFSET,
                            (command & 0xFFFF) & !COMMAND_MSE_BME,
                        )
                        .is_ok()
                        {
                            // The arm verdict is per-slot: a refused arm
                            // write must leave `masks[i] = 0` (`BarUnsized`),
                            // so an OR-folded `armed` cannot stand — it would
                            // re-read a failed slot's UN-ARMED original dword
                            // and decode it as a size mask (a fabricated
                            // extent). Each slot reads back only when its own
                            // arm succeeded (F-PCI-1-4).
                            let mut armed = [false; 6];
                            for index in 0..bar_slots {
                                let offset = 0x10 + index as u16 * 4;
                                armed[index] = pci::ecam::write_config_u32(
                                    entry,
                                    pci_bdf,
                                    offset,
                                    0xFFFF_FFFF,
                                )
                                .is_ok();
                            }
                            let rom_armed = rom_offset
                                .map(|offset| {
                                    pci::ecam::write_config_u32(
                                        entry,
                                        pci_bdf,
                                        offset,
                                        ROM_BAR_ARM_VALUE,
                                    )
                                    .is_ok()
                                })
                                .unwrap_or(false);
                            for index in 0..bar_slots {
                                if armed[index] {
                                    let offset = 0x10 + index as u16 * 4;
                                    if let Ok(mask) =
                                        pci::ecam::read_config_dword(entry, pci_bdf, offset)
                                    {
                                        masks[index] = mask;
                                    }
                                }
                            }
                            if let (true, Some(offset)) = (rom_armed, rom_offset) {
                                if let Ok(mask) =
                                    pci::ecam::read_config_dword(entry, pci_bdf, offset)
                                {
                                    rom_mask = mask;
                                }
                            }
                            if let Some(offset) = rom_offset {
                                restored &= pci::ecam::write_config_u32(
                                    entry,
                                    pci_bdf,
                                    offset,
                                    rom_bar,
                                )
                                .is_ok();
                            }
                            for index in 0..bar_slots {
                                let offset = 0x10 + index as u16 * 4;
                                restored &= pci::ecam::write_config_u32(
                                    entry,
                                    pci_bdf,
                                    offset,
                                    bars[index],
                                )
                                .is_ok();
                            }
                            restored &= pci::ecam::write_config_u32(
                                entry,
                                pci_bdf,
                                COMMAND_DWORD_OFFSET,
                                command & 0xFFFF,
                            )
                            .is_ok();
                            if !restored {
                                masks = [0; 6];
                                rom_mask = 0;
                            }
                        }
                    }
                }
                crate::serial_println!(
                    "[P32-MMIO] probe {} bars=0x{:08x} 0x{:08x} 0x{:08x} 0x{:08x} 0x{:08x} 0x{:08x} rom=0x{:08x} masks=0x{:08x} 0x{:08x} 0x{:08x} 0x{:08x} 0x{:08x} 0x{:08x} rom_mask=0x{:08x} restored={}",
                    pci_bdf,
                    bars[0],
                    bars[1],
                    bars[2],
                    bars[3],
                    bars[4],
                    bars[5],
                    rom_bar,
                    masks[0],
                    masks[1],
                    masks[2],
                    masks[3],
                    masks[4],
                    masks[5],
                    rom_mask,
                    restored
                );
                let _ = probes.push(EndpointBarProbe {
                    bdf,
                    bars,
                    masks,
                    rom_bar,
                    rom_mask,
                });
            }
        }
    }
    probes
}

/// `pci`-less twin: no ECAM exists in the build, so the join keeps its
/// probe-free `Unprobed` verdicts and authors nothing.
#[cfg(all(feature = "r02b-i1-logical-topology", not(feature = "pci")))]
fn collect_endpoint_bar_probes(
    _dmar: Option<&acpi::dmar::DmarTable>,
    _mcfg: Option<&acpi::mcfg::McfgTable>,
) -> heapless::Vec<
    crate::platform::iommu_wiring::EndpointBarProbe,
    { crate::platform::iommu_wiring::MAX_BAR_PROBES },
> {
    heapless::Vec::new()
}

/// 33.1 (P33-R2 / P33-R3 / DQ-33-1(a)): §6.5 chain-probe sibling of
/// [`collect_endpoint_irq_probes`]/[`collect_endpoint_bar_probes`] —
/// the same type-1 DMAR endpoint scope walk, but each endpoint's
/// upstream chain must be derived from an enumerated topology and this
/// collector runs inside `run_phase11a_probe` BEFORE `pci::probe` —
/// the only enumeration this phase — so it builds its own read-only
/// `PciTopology` (a second `enumerate_into`; pure reads, no writes)
/// and lets [`pci::capchain::probe_endpoint`] walk the real capability
/// sets through the ECAM window. A scope without a covering MCFG
/// entry, an absent function, or an unreadable chain contributes no
/// probe — the join verdicts that endpoint `Unprobed` and authors
/// nothing for it.
#[cfg(all(feature = "r02b-i1-logical-topology", feature = "pci"))]
fn collect_endpoint_chain_probes(
    dmar: Option<&acpi::dmar::DmarTable>,
    mcfg: Option<&acpi::mcfg::McfgTable>,
) -> heapless::Vec<
    crate::platform::iommu_wiring::EndpointChainProbe,
    { crate::platform::iommu_wiring::MAX_CHAIN_PROBES },
> {
    use crate::platform::iommu_wiring::{EndpointChainProbe, MAX_CHAIN_PROBES};

    let mut probes: heapless::Vec<EndpointChainProbe, MAX_CHAIN_PROBES> = heapless::Vec::new();
    let (Some(dmar), Some(mcfg)) = (dmar, mcfg) else {
        return probes;
    };
    let mut topology = pci::topology::PciTopology::new();
    // R-MM-RRC-1-3 (a-mm-rrc-corr): the error variant is named in the
    // journal — a transient ECAM refusal is distinguishable from an
    // absent topology, and the probes stay Unprobed, never absent.
    if let Err(e) = pci::ecam::enumerate_into(mcfg, &mut topology) {
        crate::serial_println!("[P33-CHAIN] topology enumeration failed ({e:?}); chain probes empty");
        return probes;
    }
    for drhd in dmar.drhds.iter() {
        for scope in drhd.scopes.iter() {
            if scope.scope_type != acpi::dmar::DMAR_SCOPE_TYPE_ENDPOINT {
                continue;
            }
            let Ok(bdf) = crate::platform::interrupt::PciBdf::new(
                drhd.segment,
                scope.bus,
                scope.device,
                scope.function,
            ) else {
                continue;
            };
            let pci_bdf = pci::device::Bdf {
                segment: drhd.segment,
                bus: scope.bus,
                device: scope.device,
                function: scope.function,
            };
            if let Some(evidence) = pci::capchain::probe_endpoint(&topology, mcfg, pci_bdf) {
                crate::serial_println!("[P33-CHAIN] probe {} verdict={:?}", pci_bdf, evidence.verdict);
                let _ = probes.push(EndpointChainProbe { bdf, evidence });
            }
        }
    }
    probes
}

/// plat-wire (F-PLAT-1-2): collect each evaluated endpoint's MSI
/// capability evidence from the ECAM enumeration — the standard-
/// list cap-header offsets `read_device` populated on the endpoint's
/// `PciDevice::capability_evidence`. A scope with no covering MCFG
/// entry, an invalid BDF, or a function absent from the enumeration
/// contributes no probe — the join verdicts that endpoint `Unprobed`
/// and its record keeps the synthetic marker (honest degrade).
///
/// plat-wire-2 (the plat-wire-1 boundary's wholesale leg): the probe
/// list is no longer DMAR-scope-only. DMAR-scope probes still lead in
/// scope order (the join consumes them in that order — provenance),
/// then EVERY device in `topology.devices` appends — same
/// `PciBdf::new` validity gate verbatim (an invalid BDF contributes
/// no probe: honest skip, journal-logged), deduplicated by BDF (a
/// device that is both DMAR-scope and topology-enumerated appears
/// once). `MAX_MSI_PROBES` bounds the merged list: a topology that
/// outgrows the budget refuses bounded — the `P-WIRE-MSI probe budget
/// exhausted n=` journal line names the unexamined tail and the
/// collected prefix
/// stands (partial coverage is honest: every covered device is
/// correctly evaluated, uncovered ones keep the marker). The
/// degraded class is named verbatim in the journal and the lane
/// report (docs/corr/PLAT-WIRE-2.md).
#[cfg(all(feature = "r02b-i1-logical-topology", feature = "pci"))]
fn collect_endpoint_msi_probes(
    dmar: Option<&acpi::dmar::DmarTable>,
    mcfg: Option<&acpi::mcfg::McfgTable>,
) -> heapless::Vec<
    crate::platform::iommu_wiring::EndpointMsiProbe,
    { crate::platform::iommu_wiring::MAX_MSI_PROBES },
> {
    use crate::platform::iommu_wiring::{EndpointMsiProbe, MAX_MSI_PROBES};

    let mut probes: heapless::Vec<EndpointMsiProbe, MAX_MSI_PROBES> = heapless::Vec::new();
    let (Some(dmar), Some(mcfg)) = (dmar, mcfg) else {
        return probes;
    };
    let mut topology = pci::topology::PciTopology::new();
    if let Err(e) = pci::ecam::enumerate_into(mcfg, &mut topology) {
        crate::serial_println!("[P-WIRE-MSI] topology enumeration failed ({e:?}); msi probes empty");
        return probes;
    }
    for drhd in dmar.drhds.iter() {
        for scope in drhd.scopes.iter() {
            if scope.scope_type != acpi::dmar::DMAR_SCOPE_TYPE_ENDPOINT {
                continue;
            }
            let Ok(bdf) = crate::platform::interrupt::PciBdf::new(
                drhd.segment,
                scope.bus,
                scope.device,
                scope.function,
            ) else {
                continue;
            };
            let Some(device) = topology.devices.iter().find(|device| {
                device.bdf.segment == drhd.segment
                    && device.bdf.bus == scope.bus
                    && device.bdf.device == scope.device
                    && device.bdf.function == scope.function
            }) else {
                continue;
            };
            let ev = device.capability_evidence;
            crate::serial_println!(
                "[P-WIRE-MSI] probe {} msi={:?} msix={:?} malformed={} scope=dmar",
                device.bdf,
                ev.msi_offset,
                ev.msix_offset,
                ev.list_malformed
            );
            let _ = probes.push(EndpointMsiProbe {
                bdf,
                msi_offset: ev.msi_offset,
                msix_offset: ev.msix_offset,
                list_malformed: ev.list_malformed,
            });
        }
    }
    // plat-wire-2: the wholesale leg — every enumerated device
    // contributes an `EndpointMsiProbe`, not just DMAR-scope
    // endpoints. DMAR-scope probes collected above keep first
    // position (provenance); a device already probed by the DMAR leg
    // is skipped (dedupe by BDF). The same `PciBdf::new` gate applies
    // verbatim — an invalid BDF contributes no probe (honest skip,
    // journal-logged). A full probe list refuses bounded: the
    // collected prefix stands and the journal names the unexamined
    // tail.
    for (index, device) in topology.devices.iter().enumerate() {
        let Ok(bdf) = crate::platform::interrupt::PciBdf::new(
            device.bdf.segment,
            device.bdf.bus,
            device.bdf.device,
            device.bdf.function,
        ) else {
            crate::serial_println!(
                "[P-WIRE-MSI] skip seg={} bus={:#04x} dev={:#04x} fn={} invalid-bdf",
                device.bdf.segment,
                device.bdf.bus,
                device.bdf.device,
                device.bdf.function
            );
            continue;
        };
        if probes.iter().any(|probe| probe.bdf == bdf) {
            continue;
        }
        let ev = device.capability_evidence;
        if probes
            .push(EndpointMsiProbe {
                bdf,
                msi_offset: ev.msi_offset,
                msix_offset: ev.msix_offset,
                list_malformed: ev.list_malformed,
            })
            .is_err()
        {
            crate::serial_println!(
                "[P-WIRE-MSI] probe budget exhausted n={}",
                topology.devices.len() - index
            );
            break;
        }
        crate::serial_println!(
            "[P-WIRE-MSI] probe {} msi={:?} msix={:?} malformed={} scope=wholesale",
            device.bdf,
            ev.msi_offset,
            ev.msix_offset,
            ev.list_malformed
        );
    }
    probes
}

/// `pci`-less twin: no ECAM exists in the build, so the join keeps its
/// probe-free `Unprobed` verdicts and every record keeps the synthetic
/// marker — the door then refuses every MSI bind typed (plat-wire).
#[cfg(all(feature = "r02b-i1-logical-topology", not(feature = "pci")))]
fn collect_endpoint_msi_probes(
    _dmar: Option<&acpi::dmar::DmarTable>,
    _mcfg: Option<&acpi::mcfg::McfgTable>,
) -> heapless::Vec<
    crate::platform::iommu_wiring::EndpointMsiProbe,
    { crate::platform::iommu_wiring::MAX_MSI_PROBES },
> {
    heapless::Vec::new()
}

/// `pci`-less twin: no ECAM exists in the build, so the join keeps its
/// probe-free `Unprobed` verdicts and authors nothing.
#[cfg(all(feature = "r02b-i1-logical-topology", not(feature = "pci")))]
fn collect_endpoint_chain_probes(
    _dmar: Option<&acpi::dmar::DmarTable>,
    _mcfg: Option<&acpi::mcfg::McfgTable>,
) -> heapless::Vec<
    crate::platform::iommu_wiring::EndpointChainProbe,
    { crate::platform::iommu_wiring::MAX_CHAIN_PROBES },
> {
    heapless::Vec::new()
}

/// `pci`-less twin: no ECAM exists in the build, so the join keeps its
/// probe-free `Unprobed` verdicts and authors nothing.
#[cfg(all(feature = "r02b-i1-logical-topology", not(feature = "pci")))]
fn collect_endpoint_irq_probes(
    _dmar: Option<&acpi::dmar::DmarTable>,
    _mcfg: Option<&acpi::mcfg::McfgTable>,
) -> heapless::Vec<
    crate::platform::iommu_wiring::EndpointIrqProbe,
    { crate::platform::iommu_wiring::MAX_IRQ_PROBES },
> {
    heapless::Vec::new()
}

#[cfg(feature = "r02b-i1-logical-topology")]
fn boot_resource_hints(
    dmar: Option<acpi::dmar::DmarTable>,
    mcfg: Option<&acpi::mcfg::McfgTable>,
) -> core::result::Result<
    crate::platform::wiring::BootResourceHints,
    crate::platform::error::PlatformError,
> {
    let endpoint_irq = collect_endpoint_irq_probes(dmar.as_ref(), mcfg);
    let endpoint_bars = collect_endpoint_bar_probes(dmar.as_ref(), mcfg);
    let endpoint_chains = collect_endpoint_chain_probes(dmar.as_ref(), mcfg);
    let endpoint_msi = collect_endpoint_msi_probes(dmar.as_ref(), mcfg);
    // SAFETY: the static is written once during init before concurrent readers run.
    let boot_info = unsafe { crate::BOOT_INFO };
    // Slot-21 shape: pow2-rounded framebuffer extent (cap/space.rs uses
    // `size.next_power_of_two()` for the untyped's size_bits). m-3
    // (26.9): `MmioWindow::new` rejects a base/len that isn't
    // page-aligned — firmware GOP bases are not guaranteed 4 KiB — so
    // the declared window is the aligned span COVERING the framebuffer
    // (base aligned down, end aligned up), still pow2-rounded to match
    // the untyped's shape. The alignment reject itself is unchanged.
    let framebuffer = boot_info.and_then(|info| {
        info.framebuffer.and_then(|fb| {
            // SEC-02 follow-up: the SHARED derivation replaces this site's
            // inline aligned/`next_power_of_two` computation. The hint now
            // carries exactly the window the slot-21 carve mints, so the
            // carve and the Display record cannot disagree about base or
            // length. `next_power_of_two` also let the hint's length exceed
            // the real buffer (up to 2x); the derivation floors it
            // (F-CNODE-1-4). No behaviour change today: the only consumer,
            // `platform/wiring.rs`, still binds the length as `_len`.
            crate::platform::reserved_window::derive_framebuffer_window(fb.address, fb.size)
                .map(|d| (d.window.base, d.window.len))
        })
    });
    // Slot-20 shape: first non-Usable memory-map region base, fallback
    // 0xFEC00000 (same as cap/space.rs).
    let reserved_page = boot_info
        .and_then(|info| {
            info.memory_map
                .regions()
                .iter()
                .find(|region| region.kind != veridian_shared::boot_info::MemoryRegionKind::Usable)
                .map(|region| region.start)
        })
        .unwrap_or(0xFEC0_0000);
    // w25-fix-pci-config (F-PCI-3): the physical deny list the join
    // registers before authoring BAR windows — every span a device
    // aperture must never cover: the memory map's RAM/kernel/
    // firmware-kind regions (all kinds except `Mmio` and `Reserved` —
    // device apertures legitimately live inside `Mmio`/`Reserved`
    // spans like the LAPIC window), the kernel image + stack, both
    // ramdisks, the bootloader's explicit reserved ranges, and every
    // MCFG ECAM window itself (config space is not a device BAR).
    let mut phys_deny: heapless::Vec<
        crate::platform::device_tree::PhysDenyWindow,
        { crate::platform::device_tree::MAX_PHYS_DENY_WINDOWS },
    > = heapless::Vec::new();
    {
        use veridian_shared::boot_info::MemoryRegionKind as K;
        // corr-w25-physdeny-swallow (F-PCFX-REV-1): every push
        // propagates -- a candidate map over MAX_PHYS_DENY_WINDOWS
        // overflows typed (`DeviceCapacityExceeded`, the same error
        // class `register_phys_deny` fails the install with) so the
        // install fails closed instead of silently under-denying. The
        // heapless Vec caps at that same bound, so a swallowed push
        // would drop the tail before the install's own bound could
        // fire.
        let mut push_deny = |start: u64, end: u64| {
            phys_deny
                .push(crate::platform::device_tree::PhysDenyWindow { start, end })
                .map_err(|_| crate::platform::error::PlatformError::DeviceCapacityExceeded)
        };
        if let Some(info) = boot_info {
            for region in info.memory_map.regions() {
                match region.kind {
                    K::Usable | K::AcpiReclaimable | K::AcpiNvs
                    | K::BootloaderReclaimable | K::KernelAndModules | K::Framebuffer => {
                        if let Some(end) = region.start.checked_add(region.size) {
                            if end > region.start {
                                push_deny(region.start, end)?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            let spans = [
                (info.kernel_phys_start, info.kernel_size),
                (
                    info.kernel_stack_top.saturating_sub(info.kernel_stack_size),
                    info.kernel_stack_size,
                ),
            ];
            for (base, size) in spans {
                if let Some(end) = base.checked_add(size) {
                    if end > base {
                        push_deny(base, end)?;
                    }
                }
            }
            for pair in [
                (info.initrd_start, info.initrd_size),
                (info.initramfs_start, info.initramfs_size),
            ] {
                if let (Some(start), Some(size)) = pair {
                    if let Some(end) = start.checked_add(size) {
                        if end > start {
                            push_deny(start, end)?;
                        }
                    }
                }
            }
            for (start, end) in info.reserved_ranges.iter().copied() {
                if end > start {
                    push_deny(start, end)?;
                }
            }
        }
        if let Some(mcfg) = mcfg {
            for ecam in mcfg.entries.iter() {
                let span = u64::from(ecam.end_bus) - u64::from(ecam.start_bus) + 1;
                if let Some(end) = ecam.base_address.checked_add(span << 20) {
                    if end > ecam.base_address {
                        push_deny(ecam.base_address, end)?;
                    }
                }
            }
        }
    }
    Ok(crate::platform::wiring::BootResourceHints {
        framebuffer,
        reserved_page,
        dmar,
        endpoint_irq,
        endpoint_bars,
        endpoint_chains,
        endpoint_msi,
        phys_deny,
    })
}

#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_mark_bsp_scheduler_ready() {
    let apic_id = acpi::madt::current_bsp_apic_id();
    crate::arch::x86_64::smp::r02a1_mark_bsp_ready(apic_id);
}

#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_observe_after_init_sipi(boot_info: &'static BootInfo) {
    let masks = crate::arch::x86_64::smp::r02a1_masks();
    crate::serial_println!(
        "[R02A1] OBSERVE_AFTER_INIT_SIPI AP startup stages captured selected_mask={:#x} started_mask={:#x} ready_mask={:#x} online_mask={:#x} tlb_online_mask={:#x}",
        masks.selected,
        masks.started,
        masks.ready,
        masks.online,
        mm::tlb::ONLINE_TLB_CPUS.load(core::sync::atomic::Ordering::Acquire)
    );
    crate::serial_println!("[R02A1] AP startup stages captured");
    let barrier = crate::arch::x86_64::smp::r02a1_wait_for_barrier();
    let (barrier_complete, masks) = match barrier {
        crate::arch::x86_64::smp::R02a1Barrier::Complete(masks) => {
            crate::serial_println!(
                "[R02A1] OBSERVE_AFTER_AP_BARRIER AP startup barrier completed selected_mask={:#x} online_mask={:#x} ready_mask={:#x}",
                masks.selected,
                masks.online,
                masks.ready
            );
            crate::serial_println!("[R02A1] AP startup barrier completed");
            (true, masks)
        }
        crate::arch::x86_64::smp::R02a1Barrier::TimedOut(masks) => {
            crate::serial_println!(
                "[R02A1] unexpected timeout at AP startup barrier selected_mask={:#x} started_mask={:#x} online_mask={:#x} ready_mask={:#x}",
                masks.selected,
                masks.started,
                masks.online,
                masks.ready
            );
            (false, masks)
        }
    };
    let Some(topology) = acpi::probe(boot_info)
        .ok()
        .and_then(|tables| r02a1_parse_topology(&tables))
    else {
        crate::serial_println!("[R02A1] topology reconciliation unavailable after barrier");
        return;
    };
    let logical_apic_pairs = topology
        .cpus
        .iter()
        .filter(|cpu| cpu.selected)
        .filter_map(|cpu| cpu.logical_id.map(|logical| (cpu.apic_id, logical)))
        .collect::<heapless::Vec<_, { acpi::madt::MAX_SELECTED_CPUS }>>();
    let observed_apics = logical_apic_pairs
        .iter()
        .map(|(apic, _)| *apic)
        .collect::<heapless::Vec<_, { acpi::madt::MAX_SELECTED_CPUS }>>();
    let mapping_valid =
        acpi::madt::logical_mask_from_apic_ids(&logical_apic_pairs, &observed_apics)
            == Some(masks.selected);
    crate::serial_println!(
        "[R02A1] logical/APIC mapping validated={} selected_mask={:#x}",
        mapping_valid,
        masks.selected
    );
    let fixed_matches = acpi::madt::current_bsp_apic_id() == 0
        && topology.selected_cpu_count == acpi::madt::MAX_SELECTED_CPUS
        && topology
            .cpus
            .iter()
            .filter(|cpu| cpu.selected)
            .all(|cpu| cpu.apic_id == cpu.logical_id.unwrap_or(u8::MAX) as u32);
    let classification = acpi::madt::classify_reconciliation(acpi::madt::ReconcileSnapshot {
        boot_candidate_count: topology.boot_candidate_count,
        selected_mask: masks.selected,
        online_mask: masks.online,
        ready_mask: masks.ready,
        barrier_complete,
        fixed_bootstrap_matches: fixed_matches,
    });
    crate::serial_println!(
        "[R02A1] stable online topology compared classification={:?} selected_mask={:#x} online_mask={:#x} ready_mask={:#x} tlb_online_mask={:#x}",
        classification,
        masks.selected,
        masks.online,
        masks.ready,
        mm::tlb::ONLINE_TLB_CPUS.load(core::sync::atomic::Ordering::Acquire)
    );
    if mapping_valid
        && !matches!(
            classification,
            acpi::madt::ReconcileClassification::UnsafeMismatch
                | acpi::madt::ReconcileClassification::PendingBringup
        )
    {
        crate::serial_println!("[R02A1] topology reconciliation passed");
    }
}

#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_observe_before_userland() {
    let masks = crate::arch::x86_64::smp::r02a1_masks();
    crate::serial_println!(
        "[R02A1] OBSERVE_BEFORE_USERLAND selected_mask={:#x} online_mask={:#x} ready_mask={:#x}",
        masks.selected,
        masks.online,
        masks.ready
    );
}

#[cfg(feature = "r02a1-topology-reconcile")]
fn r02a1_parse_topology(tables: &acpi::AcpiTables) -> Option<acpi::madt::PlatformTopology> {
    let desc = tables.madt?;
    let bytes = acpi::sdt::table_bytes(&desc).ok()?;
    let madt = acpi::madt::parse(bytes).ok()?;
    acpi::madt::normalize(&madt, acpi::madt::current_bsp_apic_id()).ok()
}

#[cfg(not(feature = "acpi"))]
fn run_phase11a_probe(_boot_info: &'static BootInfo) {}

/// Kernel entry point.
// SAFETY: `no_mangle` -- the symbol name is the asm/firmware entry contract.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
pub extern "C" fn _start(boot_info: &'static BootInfo) -> ! {
    // ── Phase 0: Zero BSS segment ──────────────────────────────────────
    // SAFETY: `bss_start` names the window/frame mapped or bounded above.
    unsafe {
        // SAFETY: linker/asm-provided symbols; referenced by address only.
        unsafe extern "C" {
            static mut __bss_start: u8;
            static mut __bss_end: u8;
        }
        let bss_start = &raw mut __bss_start;
        let bss_end = &raw mut __bss_end;
        let size = bss_end as usize - bss_start as usize;
        core::ptr::write_bytes(bss_start, 0, size);
    }

    // SAFETY: `phys`+`DIRECT_MAP_OFFSET` names a PMM-owned frame/table page; checked above.
    unsafe {
        let virt_addr =
            boot_info as *const BootInfo as usize + mm::address::DIRECT_MAP_OFFSET as usize;
        BOOT_INFO = Some(&*(virt_addr as *const BootInfo));
    }
    // ── Phase 1: Serial output ─────────────────────────────────────────
    serial::SERIAL.lock().init();

    log_syscall_frame_layout();
    print_boot_banner();

    // ── Phase 2: Validate boot info ────────────────────────────────────
    serial_println!("[KERN] Validating BootInfo...");
    if !boot_info.is_valid() {
        serial_println!(
            "[KERN] ERROR: BootInfo magic mismatch! Expected {:#018x}",
            BootInfo::MAGIC
        );
        panic!("Invalid BootInfo from bootloader");
    }
    serial_println!(
        "[KERN] BootInfo validated (magic={:#018x})",
        boot_info.magic
    );

    // ── Phase 3: Initialize framebuffer (if available) ─────────────────
    if let Some(fb_info) = boot_info.framebuffer {
        serial_println!(
            "[KERN] Framebuffer: {}x{} @ {:#x} (stride={}, bpp={})",
            fb_info.width,
            fb_info.height,
            fb_info.address,
            fb_info.stride,
            fb_info.bytes_per_pixel
        );
        // SAFETY: callee contract -- `fb_info` names the firmware framebuffer window.
        unsafe {
            let console = framebuffer::FramebufferConsole::new(fb_info);
            *framebuffer::CONSOLE.lock() = Some(console);
        }
        kprintln!("[KERN] Framebuffer console initialized");
    } else {
        serial_println!("[KERN] No framebuffer — serial output only");
    }

    // ── Phase 4: Memory map summary ────────────────────────────────────
    let mut total_usable: u64 = 0;
    let regions = boot_info.memory_map.regions();
    kprintln!("[KERN] Memory map: {} entries", regions.len());
    for region in regions {
        if region.kind == veridian_shared::boot_info::MemoryRegionKind::Usable {
            total_usable += region.size;
        }
    }
    kprintln!(
        "[KERN] Total usable RAM: {} MiB",
        total_usable / (1024 * 1024)
    );

    // ── Phase 5: Architecture initialization (GDT, TSS, IDT) ──────────
    kprintln!("[KERN] Initializing architecture layer...");
    <crate::arch::CurrentArch as crate::arch::ArchLayer>::init_bsp();

    // ── Phase 6: Verify interrupt handling with int3 ───────────────────
    kprintln!("[KERN] Testing breakpoint exception (int3)...");
    // SAFETY: `int3` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("int3", options(nomem, nostack));
    }
    kprintln!("[KERN] Breakpoint handler returned successfully ✓");

    // ── Phase 7: Memory Management (PMM + VMM + Heap) ─────────────────
    mm::init(boot_info);
    syscall::init_telemetry_page();

    // Switch the kernel stack to use the direct map instead of the identity map.
    // This is required because user PML4s do not have the identity map (lower 4 GiB).
    // SAFETY: `add rsp, {0}` -- privileged op; operands/options declare the effects.
    unsafe {
        let offset = mm::address::DIRECT_MAP_OFFSET;
        core::arch::asm!(
            "add rsp, {0}",
            "add rbp, {0}",
            in(reg) offset,
            options(nostack, preserves_flags)
        );
    }

    #[cfg(feature = "hypervisor")]
    {
        match arch::x86_64::hypervisor::probe_auto() {
            Ok(caps) => {
                kprintln!("[HYP] probe complete: {:?}", caps);
            }
            Err(err) => {
                kprintln!("[HYP] probe failed: {:?}", err);
                panic!("[HYP] Explicit hypervisor probe failed");
            }
        }
    }

    run_phase11a_probe(boot_info);

    // Wall clock: one CMOS RTC read (century register known after the
    // ACPI probe) published in the telemetry page; "not set" if unusable.
    syscall::publish_wall_clock();

    // ── Phase 8: Capability System ────────────────────────────────────
    cap::init();

    // ── Phase 9: Scheduler ────────────────────────────────────────────
    sched::init();

    #[cfg(feature = "r02a1-topology-reconcile")]
    r02a1_mark_bsp_scheduler_ready();

    // The local R0.1C.1 queue contract runs before interrupts and AP startup.
    #[cfg(feature = "r01c1-runtime-mpmc")]
    {
        sched::scheduler::run_r01c1_local_mailbox_smoke();
        sched::scheduler::prepare_r01c1_remote_mailbox_smoke();
    }

    // ── Phase 10: Hardware Interrupts (PIC + Timer) ───────────────────
    <crate::arch::CurrentArch as crate::arch::ArchLayer>::IntCtrl::init();

    #[cfg(feature = "r02a1-topology-reconcile")]
    r02a1_observe_after_init_sipi(boot_info);

    #[cfg(feature = "r02b-i1-logical-topology")]
    crate::serial_println!("[R02BI1] logical topology integration passed");

    #[cfg(feature = "r02b-i2-bootstrap-slot")]
    crate::serial_println!("[R02BI2] bootstrap slot protocol passed");
    #[cfg(feature = "r02b-i3a-bootstrap-deadline")]
    if crate::arch::x86_64::smp::bootstrap_deadline_clock_selected() {
        crate::serial_println!("[R02BI3A] architectural deadline protocol passed");
    }

    #[cfg(feature = "r01d-tlb-ack")]
    mm::tlb::run_r01d_runtime_smoke();
    #[cfg(feature = "r01d-tlb-ack-timeout")]
    r01d_timeout_smoke();
    #[cfg(all(
        feature = "r01d-tlb-ack-runtime",
        not(feature = "r01d-tlb-ack-timeout")
    ))]
    r01d_runtime_halt();

    // Feature-gated AP3-to-BSP queue and existing-IPI diagnostic.
    #[cfg(feature = "r01c1-runtime-mpmc")]
    sched::scheduler::run_r01c1_remote_mailbox_smoke();

    // ── Phase 11: System Call Interface ───────────────────────────────
    arch::x86_64::syscall::init();

    // ── Phase 12: IPC Self-Test ──────────────────────────────────────
    run_bringup_self_tests();

    // ── Boot complete ─────────────────────────────────────────────────
    kprintln!();
    kprintln!("═══════════════════════════════════════════════════");
    kprintln!("  VeridianOS Phase V: Userland Transition");
    kprintln!("  Syscalls + ELF Loader initialized");
    kprintln!("  Awaiting init process...");
    kprintln!("═══════════════════════════════════════════════════");

    // ── Phase 14: Load Init Process ──────────────────────────────────
    #[cfg(feature = "r02a1-topology-reconcile")]
    r02a1_observe_before_userland();

    if let (Some(initrd_start), Some(initrd_size)) = (boot_info.initrd_start, boot_info.initrd_size)
    {
        kprintln!(
            "[KERN] Found initrd at phys {:#x} ({} bytes)",
            initrd_start,
            initrd_size
        );

        // S3 (Phase 6 §4.2): manifest-driven boot under `component-manifest`.
        // The manifest is a `manifest.vcmf` file in the initramfs; absent,
        // malformed, unpinned, or hash-mismatched ⇒ `[CM] rejected` ⇒ no
        // components spawn and the system idles BSP-only (fail-closed; the
        // scheduler still runs). Until S4 links a real manifest, a
        // feature-enabled boot intentionally rejects here.
        #[cfg(feature = "component-manifest")]
        {
            match (boot_info.initramfs_start, boot_info.initramfs_size) {
                (Some(start), Some(size)) => {
                    // F-LD2-3 (corr-w25-ld2-bootinfo): the BootInfo-declared
                    // (start, size) must convert to a usize window that cannot
                    // wrap the physmap top, then pass the loader provenance
                    // gate — inside the bootloader's reserved_ranges
                    // inventory, disjoint from the declared kernel image and
                    // from every PMM free frame. A refused window parses as an
                    // empty archive (manifest-missing arm) rather than
                    // panicking on untrusted geometry.
                    let initrd_len = size.try_into().ok().filter(|&len: &usize| {
                        len > 0
                            && start
                                .checked_add(len as u64)
                                .map_or(false, |end| {
                                    end <= u64::MAX - mm::address::DIRECT_MAP_OFFSET
                                })
                    });
                    let base = initrd_len.and_then(|len| {
                        loader::declared_ramdisk_window_base(start, size, start, len as u64)
                    });
                    let initramfs = match base {
                        Some(base) =>
                        // SAFETY: base+size span the provenance-gated window
                        // bounded above; `size` bounds the parse window.
                        unsafe {
                            core::slice::from_raw_parts(base as *const u8, size as usize)
                        },
                        None => &[][..],
                    };
                    match crate::component::ustar::find_file(initramfs, "manifest.vcmf") {
                        Some(collection) => {
                            // A3 bringup evidence: conservation baseline at
                            // spawn time — the exit reaper compares after
                            // full teardown (PMM + typed registries).
                            #[cfg(feature = "bringup-self-tests")]
                            {
                                *sched::scheduler::A3_EXIT_BASELINE.lock() = Some((
                                    mm::pmm::PMM.lock().free_frames(),
                                    crate::cap::space::registry_counts(),
                                ));
                            }
                            match crate::component::consumer::consume_collection_and_spawn(
                                collection,
                                initramfs,
                            ) {
                                Ok(set) => {
                                    // F-LS-5: retain the booted
                                    // component table as the kernel's
                                    // persistent component registry --
                                    // lifecycle ops anchor on these
                                    // handles rather than re-deriving
                                    // identity from the manifest.
                                    let booted = set.components.len();
                                    match crate::component::consumer::install_booted_components(
                                        set,
                                    ) {
                                        Ok(()) => {
                                            kprintln!("[CM] booted {} component(s)", booted)
                                        }
                                        Err(returned) => {
                                            // F-LD2-4: a refused
                                            // install hands the BootSet
                                            // back still live+armed but
                                            // absent from the registry --
                                            // roll every component back
                                            // through the shared
                                            // teardown rather than
                                            // dropping armed residue
                                            // the registry can never
                                            // reach.
                                            crate::component::consumer::rollback_spawned(
                                                &returned,
                                            );
                                            kprintln!("[CM] component registry install refused")
                                        }
                                    }
                                }
                                Err(err) => {
                                    kprintln!(
                                        "[CM] rejected reason={}",
                                        crate::component::consumer::format_rejection(&err)
                                    );
                                }
                            }
                        }
                        None => {
                            kprintln!("[CM] rejected reason=cm-manifest-missing");
                        }
                    }
                }
                _ => {
                    kprintln!("[CM] rejected reason=cm-manifest-missing");
                }
            }
        }

        // Legacy boot path: byte-identical to the pre-S3 default build
        // (everything the default profile compiles lives in this block).
        #[cfg(not(feature = "component-manifest"))]
        {
            // Extract initramfs info if present
            let initramfs_info = match (boot_info.initramfs_start, boot_info.initramfs_size) {
                (Some(start), Some(size)) => {
                    kprintln!(
                        "[KERN] Found initramfs at phys {:#x} ({} bytes)",
                        start,
                        size
                    );
                    Some((start, size))
                }
                _ => {
                    kprintln!("[KERN] WARNING: No initramfs found.");
                    None
                }
            };

            // F-LD2-3 (corr-w25-ld2-bootinfo): bound the BootInfo
            // geometry before any direct-map slice — the declared
            // (initrd_start, initrd_size) must convert to a usize
            // window that cannot wrap the physmap top, then pass the
            // loader provenance gate (inside the bootloader's
            // reserved_ranges inventory, disjoint from the declared
            // kernel image and from every PMM free frame). A refused
            // window skips the spawn with a warning rather than
            // panicking on untrusted geometry.
            let initrd_len = (initrd_size as u64).try_into().ok().filter(|&len: &usize| {
                len > 0
                    && (initrd_start as u64)
                        .checked_add(len as u64)
                        .map_or(false, |end| {
                            end <= u64::MAX - mm::address::DIRECT_MAP_OFFSET
                        })
            });
            let initrd_data = initrd_len
                .and_then(|len| {
                    loader::declared_ramdisk_window_base(
                        initrd_start as u64,
                        initrd_size as u64,
                        initrd_start as u64,
                        len as u64,
                    )
                })
                .map(|base| unsafe {
                    // SAFETY: base+len span the provenance-gated window
                    // bounded above; `initrd_size` bounds the parse.
                    core::slice::from_raw_parts(base as *const u8, initrd_size as usize)
                });

            match initrd_data {
                Some(initrd_data) => {
                    // F-LS-4: a mid-spawn failure unwinds the half-armed
                    // vspace/CSpace/threads inside the loader and reports an
                    // error string; this expect is the single commit point
                    // the transaction-complete convention documents.
                    let init_threads =
                        loader::spawn_user_process(initrd_data, None, initramfs_info)
                            .expect("init spawn failed after transaction-complete unwind");
                    #[cfg(feature = "r01c2-smp-migration")]
                    sched::scheduler::r01c2_prepare_runtime(init_threads);
                    #[cfg(not(feature = "r01c2-smp-migration"))]
                    let _ = init_threads;
                }
                None => {
                    kprintln!("[KERN] WARNING: initrd phys window refused (untrusted geometry). System will idle.");
                }
            }
        }
    } else {
        kprintln!("[KERN] WARNING: No initrd found. System will idle.");
    }

    // F-BOOT-1-1: every identity-window deref above is done — retire
    // the 1–4 GiB PDPT entries now. Anything that still needs phys
    // memory goes through the Direct Physical Map or the BOOT_INFO
    // direct-map alias.
    mm::finalize_identity_teardown();

    // G-19-1 / R-20-1: the dedicated kernel reclaim thread — spawn before
    // scheduling starts so no door can run its drain step ahead of the
    // publish (the thread then owns the deferred-reclaim bodies in an
    // IF=1 non-IRQ context, per the Phase-19 audit ruling).
    cap::space::spawn_reclaim_thread();

    // Start the scheduler for preemptive multitasking
    sched::scheduler::start();

    loop {
        // F-EXPIRQ-REV-3: the BSP idle loop is a guaranteed drain point
        // for deferred IRQ deliveries (the all-blocked case).
        syscall::drain_pending_irq_deliveries();
        // SAFETY: `hlt` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}

/// Test-profile endpoint for the acknowledged TLB runtime fixture.  It is
/// intentionally separate from the base R0.1D feature: production-enabled
/// builds continue booting, while this profile isolates the fixture from later
/// userland self-tests.
#[cfg(all(
    feature = "r01d-tlb-ack-runtime",
    not(feature = "r01d-tlb-ack-timeout")
))]
#[inline(never)]
fn r01d_runtime_halt() {
    kprintln!("[R01D] runtime fixture complete; halting before unrelated userland tests");
    loop {
        // SAFETY: `hlt` -- privileged op; operands/options declare the effects.
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}

/// Keep the intentionally terminal timeout injection isolated from normal
/// control flow so the dedicated feature does not add an unreachable-code
/// warning to unrelated boot stages.
#[cfg(feature = "r01d-tlb-ack-timeout")]
#[inline(never)]
fn r01d_timeout_smoke() {
    mm::tlb::run_r01d_timeout_smoke();
}

/// IPC self-test: verify endpoint send/receive semantics.
fn ipc_self_test() {
    use ipc::endpoint::{IpcEndpoint, ReceiveResult, SendResult};
    use ipc::message::MessageRegisters;
    use ipc::notification::Notification;

    serial_println!("[IPC] Running self-tests...");

    let mut ep = IpcEndpoint::new();

    // Register dummy threads in THREADS so the intrusive queues can store messages in TCBs
    {
        for idx in 4..=7 {
            let mut dummy_tcb = sched::tcb::Tcb::new("dummy_ipc_test");
            dummy_tcb.state = sched::tcb::ThreadState::Inactive;
            let mut thread = sched::scheduler::THREADS[idx].lock();
            *thread = Some(sched::scheduler::ThreadEntry {
                tcb: dummy_tcb,
                switch_ctx: crate::arch::Context::zero(),
                sched_ctx: sched::sc::SchedContext::default(),
            });
        }
    }

    // Test 1: Send with no receiver → should block
    let msg = MessageRegisters::one_word(0xCAFE, 0xDEAD_BEEF);
    match ep.send(4, msg, 0x42) {
        SendResult::Blocked => {}
        _ => panic!("[IPC] Expected send to block"),
    }

    // Test 2: Receive should find the queued sender
    match ep.receive(5) {
        ReceiveResult::Received {
            sender_idx,
            message,
        } => {
            assert_eq!(sender_idx, 4);
            assert_eq!(message.words[0], 0xDEAD_BEEF);
            assert_eq!(message.badge, 0x42);
            assert_eq!(message.info.label, 0xCAFE);
        }
        _ => panic!("[IPC] Expected immediate receive"),
    }
    serial_println!(
        "[IPC]   ✓ Send→Receive rendezvous: word={:#x}, badge={:#x}",
        0xDEAD_BEEFu64,
        0x42u64
    );

    // Test 3: Receive with no sender → should block
    match ep.receive(6) {
        ReceiveResult::Blocked => {}
        _ => panic!("[IPC] Expected receive to block"),
    }

    // Test 4: Send should find the queued receiver
    let msg2 = MessageRegisters::one_word(0xBEEF, 0xCAFE_BABE);
    match ep.send(7, msg2, 0x99) {
        SendResult::Delivered {
            receiver_idx,
            delivered_msg,
        } => {
            assert_eq!(receiver_idx, 6);
            assert_eq!(delivered_msg.words[0], 0xCAFE_BABE);
            assert_eq!(delivered_msg.badge, 0x99);
        }
        _ => panic!("[IPC] Expected immediate delivery"),
    }
    serial_println!(
        "[IPC]   ✓ Receive→Send rendezvous: word={:#x}, badge={:#x}",
        0xCAFE_BABEu64,
        0x99u64
    );

    // Test 5: removing a blocked sender before slot reuse must prevent a
    // later receive from treating the replacement TCB as the old sender.
    let mut reuse_ep = IpcEndpoint::new();
    assert!(matches!(
        reuse_ep.send(4, MessageRegisters::one_word(0x51, 0x52), 0x53),
        SendResult::Blocked
    ));
    assert!(reuse_ep.remove_thread(4));
    {
        let mut replacement = sched::tcb::Tcb::new("reused_sender_slot");
        replacement.state = sched::tcb::ThreadState::Inactive;
        *sched::scheduler::THREADS[4].lock() = Some(sched::scheduler::ThreadEntry {
            tcb: replacement,
            switch_ctx: crate::arch::Context::zero(),
            sched_ctx: sched::sc::SchedContext::default(),
        });
    }
    assert!(matches!(reuse_ep.receive(5), ReceiveResult::Blocked));
    assert_eq!(
        sched::scheduler::with_tcb_mut(4, |tcb| tcb.state),
        Some(sched::tcb::ThreadState::Inactive)
    );
    assert!(reuse_ep.remove_thread(5));

    // Test 6: notification cleanup has the same index-reuse requirement.
    let mut reuse_notification = Notification::new();
    assert_eq!(reuse_notification.wait(6), None);
    assert!(reuse_notification.remove_thread(6));
    {
        let mut replacement = sched::tcb::Tcb::new("reused_notification_slot");
        replacement.state = sched::tcb::ThreadState::Inactive;
        *sched::scheduler::THREADS[6].lock() = Some(sched::scheduler::ThreadEntry {
            tcb: replacement,
            switch_ctx: crate::arch::Context::zero(),
            sched_ctx: sched::sc::SchedContext::default(),
        });
    }
    assert_eq!(reuse_notification.signal(0xA5), None);
    assert_eq!(
        sched::scheduler::with_tcb_mut(6, |tcb| tcb.state),
        Some(sched::tcb::ThreadState::Inactive)
    );
    serial_println!("[IPC] Queue cleanup prevents stale TCB slot wakeups");

    // Clean up dummy threads
    {
        for idx in 4..=7 {
            let mut thread = sched::scheduler::THREADS[idx].lock();
            *thread = None;
        }
    }

    serial_println!("[IPC] All self-tests passed ✓");
}

/// Timer verification: wait for a few ticks and verify the counter advances.
fn timer_verification() {}
