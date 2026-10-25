//! # Interrupt Descriptor Table (IDT)
//!
//! 256-entry IDT for x86_64. Uses naked ISR stubs with `naked_asm!`.

use super::gdt;
use super::tss;

const IDT_ENTRIES: usize = 256;
const GATE_INTERRUPT: u8 = 0x8E;

#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
struct IdtEntry {
    offset_lo: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    offset_mid: u16,
    offset_hi: u32,
    _reserved: u32,
}

impl IdtEntry {
    const fn missing() -> Self {
        Self {
            offset_lo: 0,
            selector: 0,
            ist: 0,
            type_attr: 0,
            offset_mid: 0,
            offset_hi: 0,
            _reserved: 0,
        }
    }

    fn new(handler: u64, selector: u16, ist_index: u8, type_attr: u8) -> Self {
        Self {
            offset_lo: handler as u16,
            selector,
            ist: ist_index & 0x07,
            type_attr,
            offset_mid: (handler >> 16) as u16,
            offset_hi: (handler >> 32) as u32,
            _reserved: 0,
        }
    }
}

#[repr(C, packed)]
struct IdtPointer {
    limit: u16,
    base: u64,
}

static mut IDT: [IdtEntry; IDT_ENTRIES] = [IdtEntry::missing(); IDT_ENTRIES];

macro_rules! isr_no_error {
    ($name:ident, $vector:expr) => {
        #[unsafe(naked)]
        extern "C" fn $name() {
            core::arch::naked_asm!(
                "push 0",
                "push {}",
                "jmp {}",
                const $vector as i32,
                sym isr_common_stub,
            );
        }
    };
}

macro_rules! isr_with_error {
    ($name:ident, $vector:expr) => {
        #[unsafe(naked)]
        extern "C" fn $name() {
            core::arch::naked_asm!(
                "push {}",
                "jmp {}",
                const $vector as i32,
                sym isr_common_stub,
            );
        }
    };
}

#[unsafe(naked)]
extern "C" fn isr_common_stub() {
    core::arch::naked_asm!(
        // We need to check if we came from Ring 3 by checking CS in the IRETQ frame
        // Stack at entry: [vector (pushed by stub), error_code (pushed by CPU or stub),
        //                   RIP, CS, RFLAGS, RSP, SS] (pushed by CPU)
        // CS is at RSP + 24
        "test qword ptr [rsp + 24], 3",
        "jz 1f",
        "swapgs",
        "1:",
        // F-1b SMAP: an interrupt/exception taken inside a stac'd usercopy
        // window arrives with RFLAGS.AC=1 (hardware does not clear AC on
        // gate delivery). Scrub it so handlers run with SMAP enforced; the
        // interrupted context's AC is restored by iretq from the frame.
        // `clac` #UDs without SMAP, hence the gate (flags are already saved
        // in the hardware frame, so clobbering ZF here is fine).
        "test byte ptr [rip + {smap}], 1",
        "jz 3f",
        "clac",
        "3:",

        "push rax",
        "push rbx",
        "push rcx",
        "push rdx",
        "push rsi",
        "push rdi",
        "push rbp",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "push r12",
        "push r13",
        "push r14",
        "push r15",

        "mov rdi, rsp",
        "call {}",

        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rbp",
        "pop rdi",
        "pop rsi",
        "pop rdx",
        "pop rcx",
        "pop rbx",
        "pop rax",
        "add rsp, 16", // Skip vector + error code

        // Check if returning to Ring 3
        "test qword ptr [rsp + 8], 3", // Now CS is at RSP+8 because error code is popped
        "jz 2f",
        "swapgs",
        "2:",

        "iretq",
        sym interrupt_dispatch,
        smap = sym super::cpu_hardening::SMAP_ACTIVE,
    );
}

extern "C" fn interrupt_dispatch(frame: &super::interrupts::InterruptFrame) {
    use super::interrupts::*;
    // Stall watchdog (unconditional): an IRQ heartbeat so a dump whose
    // value freezes across snapshots names an IRQ-context wedge. One
    // Relaxed fetch_add per hardware vector — cheap even when unarmed.
    crate::stallwatch::IRQ_ENTRY_SEQ.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    // Lane-06 IRQ-stack probe (feature lane06-irq-stack-probe): record the
    // entry RSP vs the containing stack's bounds for every hardware vector.
    // `frame`'s address IS the post-push RSP on the interrupted stack, for
    // both ring-0 and ring-3 origins.
    #[cfg(feature = "lane06-irq-stack-probe")]
    let _irq_probe = frame.vector >= 32 && {
        crate::irq_probe::on_irq_entry(frame.vector, frame as *const _ as u64);
        true
    };
    match frame.vector {
        0 => divide_error_handler(frame),
        1 => debug_handler(frame),
        2 => nmi_handler(frame),
        3 => breakpoint_handler(frame),
        4 => overflow_handler(frame),
        5 => bound_range_handler(frame),
        6 => invalid_opcode_handler(frame),
        7 => device_not_available_handler(frame),
        8 => double_fault_handler(frame),
        10 => invalid_tss_handler(frame),
        11 => segment_not_present_handler(frame),
        12 => stack_segment_handler(frame),
        13 => general_protection_handler(frame),
        14 => page_fault_handler(frame),
        16 => x87_fpu_handler(frame),
        17 => alignment_check_handler(frame),
        18 => machine_check_handler(frame),
        19 => simd_fp_handler(frame),
        20 => virtualization_handler(frame),
        // Hardware IRQs (remapped to 32-47)
        32 => super::timer::timer_tick(), // Local APIC Timer tick
        33..=47 => {
            let irq = (frame.vector - 32) as u8;
            // Lane-08 IRQ stage-1: a claimed MSI-X token has no IOAPIC
            // redirection entry — the device wrote the vector straight to
            // the LAPIC. Masking RTE `irq` here would (a) do nothing for
            // the MSI-X source and (b) potentially silence an unrelated
            // real GSI that shares the index. The notification path
            // (`trigger_hardware_interrupt`) and the LAPIC EOI are
            // identical either way; only the anti-storm line mask is
            // delivery-specific.
            if !crate::syscall::abi::irq_is_msix(irq) {
                super::ioapic::mask(irq); // Mask IRQ on IOAPIC to prevent storm
            }
            crate::syscall::trigger_hardware_interrupt(irq);
            unsafe {
                // Send EOI to Local APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        250 => {
            // Preemption IPI
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
            // Trigger preemption yield
            crate::sched::scheduler::yield_now();
        }
        249 => {
            // Lane04 §9.5/§9.6 VM teardown doorbell — serve the
            // published request (remote vmclear / INVEPT / SVM ASID
            // scrub), then EOI. The handler takes no lock and emits no
            // serial output.
            crate::vm_doorbell::handle_vm_doorbell_ipi();
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        253 => {
            // TLB Shootdown IPI — sits above PULL_TASK (252) so a pull
            // flood cannot starve it in IRR arbitration (LANE-06; see
            // TLB_IPI_VECTOR in mm/tlb.rs). Acknowledge the published
            // request after local invalidation.
            crate::mm::tlb::handle_tlb_shootdown_ipi();
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        254 => {
            // hark/fpu-ipi: cross-core lazy-FPU flush request — XSAVE the
            // named thread's live registers into its TCB and drop this
            // core's ownership record, then acknowledge (bounded try-locks,
            // no serial output). See sched/fpu_flush.rs.
            crate::sched::fpu_flush::handle_fpu_flush_ipi();
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        252 => {
            // Work-Stealing PULL_TASK IPI
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
            crate::sched::scheduler::handle_pull_task_ipi();
        }
        _ => unhandled_interrupt(frame),
    }
    // Probe tail (normal return path only — a switch_to inside the handler
    // disarmed the flag via note_switch_away before leaving this stack).
    #[cfg(feature = "lane06-irq-stack-probe")]
    if _irq_probe {
        crate::irq_probe::on_irq_exit();
    }
}

isr_no_error!(isr_0, 0);
isr_no_error!(isr_1, 1);
isr_no_error!(isr_2, 2);
isr_no_error!(isr_3, 3);
isr_no_error!(isr_4, 4);
isr_no_error!(isr_5, 5);
isr_no_error!(isr_6, 6);
isr_no_error!(isr_7, 7);
isr_with_error!(isr_8, 8);
isr_no_error!(isr_9, 9);
isr_with_error!(isr_10, 10);
isr_with_error!(isr_11, 11);
isr_with_error!(isr_12, 12);
isr_with_error!(isr_13, 13);
isr_with_error!(isr_14, 14);
isr_no_error!(isr_15, 15);
isr_no_error!(isr_16, 16);
isr_with_error!(isr_17, 17);
isr_no_error!(isr_18, 18);
isr_no_error!(isr_19, 19);
isr_no_error!(isr_20, 20);
isr_no_error!(isr_21, 21);
isr_no_error!(isr_22, 22);
isr_no_error!(isr_23, 23);
isr_no_error!(isr_24, 24);
isr_no_error!(isr_25, 25);
isr_no_error!(isr_26, 26);
isr_no_error!(isr_27, 27);
isr_no_error!(isr_28, 28);
isr_no_error!(isr_29, 29);
isr_no_error!(isr_30, 30);
isr_no_error!(isr_31, 31);

// Hardware IRQ stubs (vectors 32-47)
isr_no_error!(isr_32, 32);
isr_no_error!(isr_33, 33);
isr_no_error!(isr_34, 34);
isr_no_error!(isr_35, 35);
isr_no_error!(isr_36, 36);
isr_no_error!(isr_37, 37);
isr_no_error!(isr_38, 38);
isr_no_error!(isr_39, 39);
isr_no_error!(isr_40, 40);
isr_no_error!(isr_41, 41);
isr_no_error!(isr_42, 42);
isr_no_error!(isr_43, 43);
isr_no_error!(isr_44, 44);
isr_no_error!(isr_45, 45);
isr_no_error!(isr_46, 46);
isr_no_error!(isr_47, 47);
isr_no_error!(isr_249, 249);
isr_no_error!(isr_250, 250);
isr_no_error!(isr_252, 252);
isr_no_error!(isr_253, 253);
isr_no_error!(isr_254, 254);

/// Initialize and load the IDT.
pub fn init() {
    unsafe {
        let set = |idx: usize, handler: extern "C" fn(), ist: u8| {
            IDT[idx] = IdtEntry::new(handler as u64, gdt::KERNEL_CS, ist, GATE_INTERRUPT);
        };

        set(0, isr_0, 0);
        set(1, isr_1, 0);
        set(2, isr_2, (tss::NMI_IST_INDEX + 1) as u8);
        set(3, isr_3, 0);
        set(4, isr_4, 0);
        set(5, isr_5, 0);
        set(6, isr_6, 0);
        set(7, isr_7, 0);
        set(8, isr_8, (tss::DOUBLE_FAULT_IST_INDEX + 1) as u8);
        set(9, isr_9, 0);
        set(10, isr_10, 0);
        set(11, isr_11, 0);
        set(12, isr_12, 0);
        set(13, isr_13, 0);
        set(14, isr_14, 0);
        set(15, isr_15, 0);
        set(16, isr_16, 0);
        set(17, isr_17, 0);
        set(18, isr_18, (tss::MACHINE_CHECK_IST_INDEX + 1) as u8);
        set(19, isr_19, 0);
        set(20, isr_20, 0);
        let stubs_21_31: [extern "C" fn(); 11] = [
            isr_21, isr_22, isr_23, isr_24, isr_25, isr_26, isr_27, isr_28, isr_29, isr_30, isr_31,
        ];
        for i in 21..=31 {
            set(i, stubs_21_31[i - 21], 0);
        }

        // Hardware IRQ vectors 32-47 — DELIBERATELY ist=0 (ADR-0011,
        // lane06-irq-stack-probe evidence): the handler chain's measured
        // appetite is ~8.7 KiB against >= 117 KiB worst-case residual on
        // the 256 KiB thread/idle stacks it lands on, nesting is
        // impossible (interrupt gate => IF cleared for the whole
        // dispatch; every in-tree sti is irqsave-gated), and a dedicated
        // 16 KiB IST stack would SHRINK handler headroom while adding a
        // stack switch to every IRQ. Same reasoning for the IPIs below.
        let irq_stubs: [extern "C" fn(); 16] = [
            isr_32, isr_33, isr_34, isr_35, isr_36, isr_37, isr_38, isr_39, isr_40, isr_41, isr_42,
            isr_43, isr_44, isr_45, isr_46, isr_47,
        ];
        for i in 0..16 {
            set(32 + i, irq_stubs[i], 0);
        }

        // Lane04 VM teardown doorbell IPI vector 249
        set(249, isr_249, 0);

        // Preemption IPI vector 250
        set(250, isr_250, 0);

        // PULL_TASK IPI vector 252
        set(252, isr_252, 0);

        // TLB Shootdown IPI vector 253 — must stay above PULL_TASK so a
        // pull flood cannot park it in IRR (LANE-06 arbitration fix).
        set(253, isr_253, 0);

        // hark/fpu-ipi: cross-core lazy-FPU flush IPI vector 254 (above
        // PULL_TASK for the same IRR-arbitration reason as 253).
        set(254, isr_254, 0);

        load();
    }
}

/// Load the IDT into the CPU's IDTR register.
pub fn load() {
    unsafe {
        let idt_ptr = IdtPointer {
            limit: (core::mem::size_of::<[IdtEntry; IDT_ENTRIES]>() - 1) as u16,
            base: &raw const IDT as u64,
        };

        core::arch::asm!(
            "lidt [{}]",
            in(reg) &idt_ptr,
            options(readonly, nostack, preserves_flags)
        );
    }
}
