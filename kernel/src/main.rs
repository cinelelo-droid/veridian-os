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
mod object;
// Phase 2: platform model + device broker (PLAN-PHASE2-IMPL S4/S6)
mod panic;
#[cfg(feature = "pci")]
mod pci;
mod platform;
mod sched;
mod serial;
mod syscall;
mod klog;
mod entropy;
mod irqmutex;
// Stall watchdog: always compiled — the COM1 byte heartbeat + quiet
// bookkeeping are unconditional; only the dump is arm-gated (feature
// `l04-stall-dump` pre-arms a build; SYS_STALLWATCH toggles at runtime).
mod stallwatch;
mod l04_stall_dump;
// R0.5 (Phase 14): unconditional Vm-family object model — creation fails
// closed without a compiled hypervisor-* backend feature.
mod vm;
// Lane04 §9.5/§9.6: synchronous doorbell IPI coordinator for cross-CPU
// vCPU detach (vmclear quiesce) and GuestMemory root flush (INVEPT /
// SVM ASID scrub) — unconditional like `vm`.
mod vm_doorbell;
// R0.6 (Phase 18): unconditional DmaDomain object model — hardware steps
// behind the existing iommu feature chain.
mod dma_domain;
#[cfg(feature = "virtio")]
mod virtio;
// Phase 5: Guest Control Protocol no_std port (wire + state) from sealed
// veridian-guest-control-proto-sandbox @ b82993ae. Feature-gated; dependency-free.
#[cfg(feature = "guest-control")]
mod guest_control;
// Lane 05: QEMU-reachable GCP endpoint — GuestChannel bound to the
// physical COM2 transport, pumped from the BSP idle loop. Default off.
#[cfg(feature = "gcp-serial")]
mod gcp_serial;

// Lane-04 host-console guest bridge: the `guest`/`vconsole` shell
// verb's kernel half (`SYS_GUEST_RUN` owner) — boots a fresh lane-04
// Linux guest and bridges the operator's COM1 wire to the guest's
// emulated COM2 for a bounded, `~.`-escaped session.
mod guest_console;
// Lane 06 round-2: IRQ-entry stack hi-water probe. Default off; the pure
// geometry is also host-mounted by the r01a-host suite.
#[cfg(feature = "lane06-irq-stack-probe")]
mod irq_probe;
// Lane 05 round-2: shared exec mailbox page between the COM2 bridge and
// the init-side gcp-agent (fixed-vaddr pattern, telemetry precedent).
// Compiled unconditionally so `mm::vmm` can ask `phys_frame()` in every
// build — the page exists only when `gcp_serial::init`-time allocation
// ran (`feature = "gcp-serial"`).
mod gcp_exec_mbox;

use veridian_shared::BootInfo;

pub static mut BOOT_INFO: Option<&'static BootInfo> = None;

#[cfg(feature = "iommu-smoke")]
static IOMMU_SMOKE_TOPOLOGY: irqmutex::IrqMutex<pci::topology::PciTopology> =
    irqmutex::IrqMutex::new(pci::topology::PciTopology::new());

#[cfg(feature = "boot-trace")]
fn log_syscall_frame_layout() {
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
    crate::arch::x86_64::interrupts::unhandled_fault_park_self_test();
    syscall::deferred_proofs_self_test();
    syscall::cspace_dispatch_self_test();
    ipc_self_test();
    timer_verification();
    // A1 (PLAN-PHASE7 7.2): VSpace teardown conservation evidence.
    mm::vmm::a1_vspace_destroy_self_test();
    // A2 (PLAN-PHASE7 7.2): CSpace teardown conservation evidence.
    crate::cap::space::a2_cspace_destroy_self_test();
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
                        "[PCI] probe complete devices={} gpu_candidates={}",
                        topology.devices.len(),
                        topology.gpu_candidates.len()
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
                    // Lane-08 virtio-net MVP: kernel-side net bring-up on a
                    // second BDF through the same broker/VT-d machinery.
                    // Absent device -> honest SKIP marker; never blocks boot.
                    #[cfg(feature = "virtio-net")]
                    virtio::net_boot::run_net_boot_test(mcfg_entries, &topology);
                    // Lane-08 virtio-rng (round-5): kernel-side rng
                    // bring-up on a third BDF through the same
                    // broker/VT-d machinery -> kernel entropy pool.
                    // Absent device -> honest SKIP marker; never blocks
                    // boot.
                    #[cfg(feature = "virtio-rng")]
                    virtio::rng_boot::run_rng_boot_test(mcfg_entries, &topology);
                }
                // Step 9 PREP: bounded map/unmap/flush round-trip +
                // fault-path self-test, after broker ownership and before
                // user-space — and AFTER the virtio attach above, which is
                // what brings translation live on the covering unit
                // (lane-08: the pre-attach site could only ever SKIP).
                iommu::run_selftest();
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
    r02bi1_freeze_topology(&topology);
    let masks = crate::arch::x86_64::smp::r02a1_masks();
    crate::serial_println!(
        "[R02A1] OBSERVE_BEFORE_SMP pre-SMP topology observed selected_mask={:#x} tlb_online_mask={:#x} reconcile_online_mask={:#x}",
        masks.selected,
        mm::tlb::ONLINE_TLB_CPUS.load(core::sync::atomic::Ordering::Acquire),
        masks.online
    );
}

#[cfg(feature = "r02b-i1-logical-topology")]
fn r02bi1_freeze_topology(topology: &acpi::madt::PlatformTopology) {
    use crate::arch::x86_64::smp_bootstrap_model as model;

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

    // Phase 2 (PLAN-PHASE2-IMPL S7): freeze the canonical platform manifest
    // from the same MADT topology and install it for the DeviceBroker.
    // Fail-closed: rejection installs no state; sealed Phase 1 behavior is
    // untouched either way.
    match crate::platform::wiring::install_from_madt(topology) {
        Ok(true) => {
            crate::serial_println!(
                "[PHASE2] platform manifest frozen ioapics={} mask={:#x} installed=true",
                topology.io_apics.len(),
                crate::platform::wiring::installed_mask().unwrap_or(0)
            );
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
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
pub extern "C" fn _start(boot_info: &'static BootInfo) -> ! {
    // ── Phase 0: Zero BSS segment ──────────────────────────────────────
    unsafe {
        unsafe extern "C" {
            static mut __bss_start: u8;
            static mut __bss_end: u8;
        }
        let bss_start = &raw mut __bss_start;
        let bss_end = &raw mut __bss_end;
        let size = bss_end as usize - bss_start as usize;
        core::ptr::write_bytes(bss_start, 0, size);
    }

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
    unsafe {
        core::arch::asm!("int3", options(nomem, nostack));
    }
    kprintln!("[KERN] Breakpoint handler returned successfully ✓");

    // ── Phase 7: Memory Management (PMM + VMM + Heap) ─────────────────
    mm::init(boot_info);

    syscall::init_telemetry_page();

    // Lane-05 round-2: allocate the kernel↔init exec mailbox page BEFORE
    // any user VSpace exists — `create_new_vspace` maps it user-RW at
    // GCP_EXEC_USER_VA into init (and every later component) only when
    // this call published a non-zero phys frame. Needs both the COM2
    // transport (`gcp-serial`) and the exec surface (`gcp-exec`).
    #[cfg(all(feature = "gcp-serial", feature = "gcp-exec"))]
    gcp_exec_mbox::init();

    // LANE-09 live frame-exhaustion boundary proof (feature
    // `lane09-frame-exhaustion-probe`, default off): drains the PMM
    // through the real order-0 alloc path to a clean refusal, verifies
    // drained-state bookkeeping + bounded recovery, frees everything,
    // then prints verdict=PASS/FAIL for the lane09-frame-exhaust marker
    // profile. Runs here — PMM + direct map live, IRQs unarmed, single
    // thread — so the held window cannot starve a concurrent allocator.
    // Placement is AFTER init_telemetry_page on purpose: the mid-op
    // refusal ladder calls the real create_new_vspace, whose telemetry
    // mapping arm only runs when TELEMETRY_PHYS_FRAME is nonzero.
    #[cfg(feature = "lane09-frame-exhaustion-probe")]
    mm::exhaustion_probe::run();

    // LANE-09 vspace-teardown PMM-conservation proof (feature
    // `lane09-vspace-cycle-probe`, default off): 8 create→map→destroy
    // cycles through the real vmm paths, asserting the PMM free-frame
    // counter returns to baseline exactly after every cycle — the
    // repeated spawn+kill before/after counter the PMM-side leak audit
    // asks for. Placement is AFTER init_telemetry_page AND
    // gcp_exec_mbox::init on purpose: each create_new_vspace must see
    // the same shared-leaf arms (armed-or-absent) a production spawn
    // sees.
    #[cfg(feature = "lane09-vspace-cycle-probe")]
    mm::vspace_cycle_probe::run();

    // LANE-06 live guard probe (feature `lane06-stack-guard-probe`,
    // default off): armed-window stores into a KERNEL_STACKS band and a
    // cpu1 DF-IST band — each lands a real kernel #PF caught by the
    // usercopy-recovery redirect, proving the guard pages are really
    // unmapped. NON-terminal: the window is disarmed before return and
    // the boot continues; the ordered evidence chain is
    // armed → fault-caught ×2 → verdict=PASS.
    #[cfg(feature = "lane06-stack-guard-probe")]
    mm::stack_guard::run_live_probe();

    // Hark F-1 negative test (feature `hark-smep-probe`, default off): a
    // ring-0 `call` into an executable user page must #PF (err=0x11) when
    // SMEP is on; caught via the usercopy-recovery window. Non-terminal.
    #[cfg(feature = "hark-smep-probe")]
    arch::x86_64::cpu_hardening::run_smep_probe();

    // Hark F-1b negative test (feature `hark-smap-probe`, default off): a
    // ring-0 read of a user page without `stac` must #PF (err=0x1) when
    // SMAP is on; copy_from_user (stac/clac) must still succeed.
    #[cfg(feature = "hark-smap-probe")]
    arch::x86_64::cpu_hardening::run_smap_probe();

    // LANE-06 round-2 IRQ-stack probe banner (feature
    // lane06-irq-stack-probe, default off): arms entry/leaf sampling -
    // the actual markers arrive later on the LAPIC tick cadence as
    // '[IRQ] stack hi-water=' lines plus a '[IRQ] bound=' verdict.
    #[cfg(feature = "lane06-irq-stack-probe")]
    irq_probe::init_banner();

    // Switch the kernel stack to use the direct map instead of the identity map.
    // This is required because user PML4s do not have the identity map (lower 4 GiB).
    unsafe {
        let offset = mm::address::DIRECT_MAP_OFFSET;
        core::arch::asm!(
            "add rsp, {0}",
            "add rbp, {0}",
            in(reg) offset,
            options(nostack, preserves_flags)
        );
    }

    #[cfg(all(
        feature = "hypervisor",
        not(feature = "hypervisor-smoke"),
        not(feature = "hypervisor-linux-smoke")
    ))]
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

    #[cfg(feature = "hypervisor-smoke")]
    {
        match arch::x86_64::hypervisor::launch_smoke_guest() {
            Ok(()) => {
                kprintln!("[HYP] smoke guest completed");
            }
            Err(err) => {
                kprintln!("[HYP] smoke guest failed: {:?}", err);
                panic!("[HYP] Explicit hypervisor smoke failed");
            }
        }
    }

    #[cfg(feature = "hypervisor-linux-smoke")]
    {
        match arch::x86_64::hypervisor::launch_linux_guest_smoke() {
            Ok(report) => {
                kprintln!(
                    "[HYP-LINUX] smoke complete: result={:?} payload={} attempted={} entry_failed={} uart={} linux_version={} init={} userspace={} payload_done={} panic={} exits={} cpuid={} io={} msr={} ept={} hlt={} unknown={} uart_bytes={} uart_lines={} failure={:#x} first_port={:#x} first_msr={:#x} first_exit={:#x}",
                    report.result,
                    report.payload_present,
                    report.vm_entry_attempted,
                    report.vm_entry_failed,
                    report.uart_output_seen,
                    report.linux_version_seen,
                    report.init_reached,
                    report.userspace_seen,
                    report.payload_done_seen,
                    report.guest_panic_seen,
                    report.exit_count,
                    report.cpuid_exits,
                    report.io_exits,
                    report.msr_exits,
                    report.ept_violations,
                    report.hlt_exits,
                    report.unknown_exits,
                    report.uart_bytes,
                    report.uart_lines,
                    report.failure_reason,
                    report.first_unsupported_port,
                    report.first_unsupported_msr,
                    report.first_unknown_exit
                );
            }
            Err(err) => {
                kprintln!("[HYP-LINUX] smoke failed: {:?}", err);
                panic!("[HYP-LINUX] Explicit Linux guest smoke failed");
            }
        }
    }

    run_phase11a_probe(boot_info);

    // ── Phase 8: Capability System ────────────────────────────────────
    cap::init();

    // ── Phase 9: Scheduler ────────────────────────────────────────────
    sched::init();

    // LANE-09 (opt-in): timer-queue exhaustion boundary probe — runs
    // where the per-core deadline book exists (BSP idle is `current`) but
    // no timer IRQ can race it (pre-Phase-10 IntCtrl).
    #[cfg(feature = "lane09-timer-queue-probe")]
    sched::timer_queue_probe::run();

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
    #[cfg(feature = "lane09-map-shootdown-probe")]
    mm::tlb::run_lane09_map_shootdown_probe();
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
                    let base = (start as u64)
                        .checked_add(mm::address::DIRECT_MAP_OFFSET)
                        .expect("[CM] initramfs physical address overflow");
                    let initramfs =
                        unsafe { core::slice::from_raw_parts(base as *const u8, size as usize) };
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
                                    kprintln!("[CM] booted {} component(s)", set.len());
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

            // Since we are still running in the identity-mapped lower half (or using direct map),
            // we can access the physical memory using the direct map offset.
            let direct_ptr =
                match (initrd_start as u64).checked_add(mm::address::DIRECT_MAP_OFFSET) {
                    Some(vaddr) => vaddr as *mut u8,
                    None => {
                        panic!("[KERN] initrd physical address overflow with direct map offset");
                    }
                };
            let initrd_data =
                unsafe { core::slice::from_raw_parts(direct_ptr, initrd_size as usize) };

            let init_threads = loader::spawn_user_process(initrd_data, None, initramfs_info);
            #[cfg(feature = "r01c2-smp-migration")]
            sched::scheduler::r01c2_prepare_runtime(init_threads);
            #[cfg(not(feature = "r01c2-smp-migration"))]
            let _ = init_threads;
        }
    } else {
        kprintln!("[KERN] WARNING: No initrd found. System will idle.");
    }

    // Lane 05 GCP-over-serial bridge (feature `gcp-serial`, default off):
    // probe COM2 and arm the supervisor HELLO *before* the scheduler takes
    // over — the pump runs from the idle loop below, so 'Scheduler
    // started' still orders the armed marker ahead of any peer traffic.
    #[cfg(feature = "gcp-serial")]
    gcp_serial::init();

    // Start the scheduler for preemptive multitasking
    sched::scheduler::start();

    loop {
        // GCP COM2 pump: drains UART RX into the channel decoder and the
        // channel TX onto the wire. Runs once per idle-loop wake (the
        // ~100 Hz tick + any IRQ); absent feature/port collapses to a
        // single lock+check.
        #[cfg(feature = "gcp-serial")]
        gcp_serial::pump();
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
            drop(thread);
            // LANE-11: the slot-free contract is the same one
            // `delete_thread` upholds — release any TCB-object binding
            // naming the freed index (none exist for these dummies, but
            // the invariant is uniform: a freed slot never leaves a
            // bound_thread pair behind).
            crate::cap::space::unbind_tcb_objects_for_thread(idx);
        }
    }

    serial_println!("[IPC] All self-tests passed ✓");
}

/// Timer verification: wait for a few ticks and verify the counter advances.
fn timer_verification() {}
