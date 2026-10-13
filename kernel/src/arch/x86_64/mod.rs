//! # x86_64 Architecture Support Module
//!
//! Contains all hardware-specific code for the x86_64 architecture,
//! including descriptor tables, interrupt handling, and CPU control.

pub mod bootstrap_deadline;
pub mod bootstrap_slot;
pub mod context;
pub mod gdt;
#[cfg(feature = "r02b-i3af0e-hpet-temp-enable")]
pub mod hpet_temp_enable;
#[cfg(feature = "hypervisor-common")]
pub mod hypervisor;
pub mod idt;
pub mod interrupts;
pub mod ioapic;
pub mod pic;
#[cfg(feature = "r02b-i3af0-hpet")]
pub mod pre_if_hpet;
#[cfg(feature = "r02b-i3af0w-pm-timer")]
pub mod pre_if_pm_timer;
pub mod smp;
/// Pure R0.2B-T models; intentionally not wired to the live AP bootstrap.
pub mod smp_bootstrap_model;
#[cfg(feature = "hypervisor-svm")]
pub mod svm;
pub mod syscall;
pub mod timer;
#[cfg(feature = "r02b-i3af-hpet-tsc-calibration")]
pub mod tsc_hpet_calibration;
pub mod tss;
#[cfg(feature = "hypervisor-vmx")]
pub mod vmx;
/// W1 (vmx-exec-kvm): the VMX arm of `VcpuObject::run` — consumes the
/// provisioned-but-uncalled machinery in `vmx.rs` (its r41_1 census
/// binds that file's own lines, so the callers live here).
#[cfg(feature = "hypervisor-vmx")]
pub mod vmxrun;

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub struct ArchImpl;

impl crate::arch::CpuContext for context::SwitchContext {
    type FpuState = crate::sched::tcb::FpuState;

    fn zero() -> Self {
        Self::zero()
    }

    fn new_kernel_thread(stack_top: u64, entry: u64) -> Self {
        Self::new_kernel_thread(stack_top, entry)
    }

    fn new_user_thread(
        stack_top: u64,
        entry: u64,
        user_stack_top: u64,
        rdi: u64,
        rsi: u64,
    ) -> Self {
        Self::new_user_thread(stack_top, entry, user_stack_top, rdi, rsi)
    }

    fn new_user_thread_with_state(
        stack_top: u64,
        entry: u64,
        user_stack_top: u64,
        user_rflags: u64,
        user_rax: u64,
        user_rdi: u64,
        user_rsi: u64,
    ) -> Self {
        Self::new_user_thread_with_state(
            stack_top,
            entry,
            user_stack_top,
            user_rflags,
            user_rax,
            user_rdi,
            user_rsi,
        )
    }

    // SAFETY: contract -- `old`/`new` name live Thread frames per the switch convention.
    unsafe fn switch_to(old: *mut Self, new: *const Self) {
        // SAFETY: callee contract -- `old`/`new` name live Thread frames.
        unsafe { context::switch_to(old, new) }
    }

    fn init_fpu() {
        // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
        unsafe { context::init_fpu() }
    }

    fn fpu_save(state: &mut Self::FpuState) {
        // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
        unsafe { context::fpu_save(state) }
    }

    fn fpu_restore(state: &Self::FpuState) {
        // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
        unsafe { context::fpu_restore(state) }
    }

    fn clear_ts() {
        context::clear_ts()
    }
}

pub struct X86Timer;

impl crate::arch::Timer for X86Timer {
    fn init(_frequency: u32) {
        timer::init();
        // APIC timer is initialized during interrupts init right now.
        // We'll migrate this fully in Phase 2.
    }

    fn ack() {
        // SAFETY: callee contract -- LAPIC MMIO window mapped; reg is a LAPIC offset.
        unsafe { smp::lapic_write(0x00B0, 0) }
    }

    fn set_oneshot(micros: u64) {
        interrupts::without_interrupts(|| {
            let cpu = crate::mm::tlb::current_cpu_index();
            // U50: yielding must not postpone an outstanding timer forever.
            // Keep the existing arm (and its accounting shadow) when it is
            // already due no later than this request. A fired IRQ consumes it.
            if micros != 0
                && ONESHOT_PENDING
                    .get(cpu)
                    .is_some_and(|slot| slot.load(Ordering::Acquire))
                && smp::lapic_preserve_oneshot(micros)
            {
                return;
            }
            smp::lapic_set_oneshot(micros);
            // F-IRQ-9: publish the new interval only after the arm commits
            // -- the old order stored first, so a stale LAPIC fire inside
            // the arm window was charged at the new interval by
            // `last_oneshot_us`. A fire racing this store charges the
            // interval that actually elapsed.
            if cpu < smp_bootstrap_model::MAX_CPUS {
                LAST_ONESHOT_US[cpu].store(micros, Ordering::Release);
                ONESHOT_PENDING[cpu].store(
                    micros != 0 && smp::lapic_timer_calibrated(),
                    Ordering::Release,
                );
            }
        });
    }
}

static LAST_ONESHOT_US: [AtomicU64; smp_bootstrap_model::MAX_CPUS] =
    [const { AtomicU64::new(0) }; smp_bootstrap_model::MAX_CPUS];

static ONESHOT_PENDING: [AtomicBool; smp_bootstrap_model::MAX_CPUS] =
    [const { AtomicBool::new(false) }; smp_bootstrap_model::MAX_CPUS];

/// Consume the firing arm before the scheduler attempts a fresh rearm,
/// including its contended-queue retry. Keep LAST_ONESHOT_US for accounting.
pub fn consume_oneshot(cpu: usize) {
    if let Some(slot) = ONESHOT_PENDING.get(cpu) {
        slot.store(false, Ordering::Release);
    }
}

/// The one-shot interval (microseconds) last armed on `cpu`'s LAPIC
/// through `set_oneshot`, or 0 when unarmed/unrecorded. Advisory
/// scheduler accounting; an out-of-range index reports 0.
pub fn last_oneshot_us(cpu: usize) -> u64 {
    LAST_ONESHOT_US
        .get(cpu)
        .map(|slot| slot.load(Ordering::Acquire))
        .unwrap_or(0)
}

pub struct X86InterruptController;

impl crate::arch::InterruptController for X86InterruptController {
    fn init() {
        init_interrupts();
    }

    fn enable() {
        // SAFETY: `sti` -- privileged op; operands/options declare the effects.
        unsafe { core::arch::asm!("sti", options(nomem, nostack)) }
    }

    fn disable() {
        // SAFETY: `cli` -- privileged op; operands/options declare the effects.
        unsafe { core::arch::asm!("cli", options(nomem, nostack)) }
    }

    fn send_ipi(target_cpu: usize, vector: u8) {
        // F-IRQ-10: route through the real senders -- the old stub
        // dropped every trait-routed IPI silently. The topology arm
        // resolves logical -> APIC through the frozen model; the
        // non-topology arm keeps the dense-index convention (physical
        // id == index). Both run IRQ-atomic via `send_icr_atomic`.
        let logical = smp_bootstrap_model::LogicalCpuId::try_new(
            u8::try_from(target_cpu)
                .expect("InterruptController::send_ipi target must fit a logical CPU id"),
        )
        .expect("InterruptController::send_ipi target must be a logical CPU id");
        #[cfg(feature = "r02b-i1-logical-topology")]
        // SAFETY: callee contract -- IPI via the mapped LAPIC window.
        unsafe {
            smp::send_ipi_to_logical(logical, vector)
                .expect("InterruptController::send_ipi target must resolve in the frozen topology");
        }
        #[cfg(not(feature = "r02b-i1-logical-topology"))]
        // SAFETY: callee contract -- LAPIC MMIO window mapped; `apic_id`
        // is the dense logical index on this model.
        unsafe {
            smp::send_icr_atomic(logical.index() as u8, vector);
        }
    }
}

impl crate::arch::ArchLayer for ArchImpl {
    type Context = context::SwitchContext;
    type Timer = X86Timer;
    type IntCtrl = X86InterruptController;

    fn init_bsp() {
        init();
    }

    fn init_ap(_cpu_id: usize) {
        // Will be called when AP boots
    }

    fn halt() -> ! {
        loop {
            // SAFETY: `hlt` -- privileged op; operands/options declare the effects.
            unsafe { core::arch::asm!("hlt", options(nomem, nostack)) }
        }
    }
}

pub fn init_pat() {
    const IA32_PAT: u32 = 0x277;
    // PA0=WB (06), PA1=WT (04), PA2=UC- (07), PA3=UC (00)
    // PA4=WC (01), PA5=WT (04), PA6=UC- (07), PA7=UC (00)
    let low = 0x0007_0406u32;
    let high = 0x0007_0401u32;
    // SAFETY: `wrmsr` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!(
            "wrmsr",
            in("ecx") IA32_PAT,
            in("eax") low,
            in("edx") high,
            options(nostack, preserves_flags)
        );
    }
}

/// Initialize all x86_64 architecture-specific subsystems.
///
/// This must be called early in kernel initialization, after serial
/// output is available but before any interrupt-generating code runs.
///
/// Order matters:
/// 1. TSS (provides IST stacks needed by IDT)
/// 2. GDT (loads TSS descriptor, establishes segments)
/// 3. IDT (requires GDT segments to be active)
pub fn init() {
    // Initialize PAT (Page Attribute Table) for Write-Combining support
    init_pat();

    // Initialize FPU for this core
    // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
    unsafe {
        context::init_fpu();
    }

    // Initialize TSS with dedicated interrupt stacks
    tss::init();

    // Load GDT with kernel/user segments and TSS descriptor
    gdt::init();

    // Load IDT with exception and interrupt handlers
    idt::init();

    crate::serial_println!("[KERN] x86_64 architecture initialized");
    crate::serial_println!(
        "[KERN]   GDT: 6 entries loaded (Null, KCode, KData, UData, UCode, TSS)"
    );
    crate::serial_println!("[KERN]   TSS: IST[0] configured for Double Fault isolation");
    crate::serial_println!("[KERN]   IDT: 256 vectors installed");
}

/// Initialize hardware interrupts (IOAPIC + Local APIC).
/// Called after mm::init() since we need the heap for scheduler init.
pub fn init_interrupts() {
    // Disable legacy 8259 PIC
    pic::disable();
    crate::serial_println!("[KERN] Legacy 8259 PIC disabled");

    // Initialize PIT timer briefly for calibration
    timer::init();

    // Calibrate Local APIC timer using PIT Channel 2
    smp::calibrate_lapic_timer();

    // Configure Local APIC Timer on BSP
    smp::setup_local_timer();
    crate::serial_println!("[KERN] Local APIC Timer configured on BSP");

    // Configure basic IRQ routing in the I/O APIC
    // Keyboard (IRQ 1) -> Vector 33, directed to BSP (APIC ID 0)
    // (lines 1 and 4 are inside the RTE index bound — infallible here).
    let _ = ioapic::configure_irq(1, 33, 0, false);
    // Serial port (IRQ 4) -> Vector 36, directed to BSP (APIC ID 0)
    let _ = ioapic::configure_irq(4, 36, 0, false);
    crate::serial_println!("[KERN] I/O APIC IRQ routing configured");

    // Boot secondary cores (APs)
    smp::boot_aps();

    // Enable interrupts
    // SAFETY: `sti` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }
    crate::serial_println!("[KERN] Interrupts enabled (STI)");
}
