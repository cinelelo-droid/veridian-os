//! # x86_64 Architecture Support Module
//!
//! Contains all hardware-specific code for the x86_64 architecture,
//! including descriptor tables, interrupt handling, and CPU control.

pub mod bootstrap_deadline;
pub mod bootstrap_slot;
pub mod context;
pub mod fpu_policy;
pub mod cpu_hardening;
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
/// Pure 16550 interrupt-state logic shared by the SVM/VMX virtual UARTs
/// (lane04). Dependency-free so host tests can mount it by path; the
/// hypervisor backends carry different feature gates, so the module
/// compiles unconditionally — `pub` pure functions are never dead code.
pub mod uart16550;
/// Pure guest-COM2 (0x2F8/IRQ3) transport-UART model shared by the SVM
/// and VMX Linux-guest backends (lane04 interactive shell), plus the
/// pure VMX resume-boundary injection decision. Same mounting contract
/// as `uart16550` — compiles unconditionally, host tests mount by path.
pub mod uart16550_com2;
/// Pure PIT channel-0 tick accumulator + IRQ0 level latch shared by the
/// SVM and VMX Linux-guest backends — the lane04 guest-timer fix
/// (docs/lane04-guest-timer-jitter-audit.md): jiffies accrue by elapsed
/// host TSC, not by hlt-exit count. Same mounting contract as
/// `uart16550_com2` — compiles unconditionally, host tests mount by
/// path; the freestanding TSC-clock acquisition lives in a
/// `cfg(target_os = "none")` submodule.
pub mod pit_accum;
/// Pure intercept-bitmap indexing shared by the R0.5 §2.1
/// `set_msr_intercept`/`set_io_intercept` programming paths on both
/// backends (lane04 round-2 — closes the per-MSR/per-port A2 gap): VMX
/// MSR bitmap + I/O bitmap A/B, SVM MSRPM + IOPM. Same mounting
/// contract as `pit_accum` — compiles unconditionally, host tests mount
/// by path.
pub mod intercept_bitmaps;
#[cfg(feature = "hypervisor-vmx")]
pub mod vmx;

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

    unsafe fn switch_to(old: *mut Self, new: *const Self) {
        unsafe { context::switch_to(old, new) }
    }

    fn init_fpu() {
        unsafe { context::init_fpu() }
    }

    fn fpu_save(state: &mut Self::FpuState) {
        unsafe { context::fpu_save(state) }
    }

    fn fpu_restore(state: &Self::FpuState) {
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
        unsafe { smp::lapic_write(0x00B0, 0) }
    }

    fn set_oneshot(micros: u64) {
        smp::lapic_set_oneshot(micros);
    }

    fn oneshot_max_micros() -> u64 {
        smp::lapic_oneshot_max_micros()
    }

    fn oneshot_remaining_micros() -> Option<u64> {
        smp::lapic_oneshot_remaining_micros()
    }
}

pub struct X86InterruptController;

impl crate::arch::InterruptController for X86InterruptController {
    fn init() {
        init_interrupts();
    }

    fn enable() {
        unsafe { core::arch::asm!("sti", options(nomem, nostack)) }
    }

    fn disable() {
        unsafe { core::arch::asm!("cli", options(nomem, nostack)) }
    }

    fn send_ipi(_target_cpu: usize, _vector: u8) {
        // Will be implemented properly in Phase 3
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
    unsafe {
        context::init_fpu();
    }

    // F-1: CR0.WP + CR4.SMEP (if CPUID reports it) on the BSP.
    unsafe { cpu_hardening::init_this_cpu() };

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
    ioapic::configure_irq(1, 33, 0, false);
    // Serial port (IRQ 4) -> Vector 36, directed to BSP (APIC ID 0)
    ioapic::configure_irq(4, 36, 0, false);
    crate::serial_println!("[KERN] I/O APIC IRQ routing configured");

    // Boot secondary cores (APs)
    smp::boot_aps();

    // Enable interrupts
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }
    crate::serial_println!("[KERN] Interrupts enabled (STI)");
}
