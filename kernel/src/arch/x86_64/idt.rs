//! # Interrupt Descriptor Table (IDT)
//!
//! 256-entry IDT for x86_64. Uses naked ISR stubs with `naked_asm!`.

use super::gdt;
use super::tss;

const IDT_ENTRIES: usize = 256;
const GATE_INTERRUPT: u8 = 0x8E;

#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
pub(crate) struct IdtEntry {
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

pub(crate) static mut IDT: [IdtEntry; IDT_ENTRIES] = [IdtEntry::missing(); IDT_ENTRIES];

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
    );
}

extern "C" fn interrupt_dispatch(frame: &super::interrupts::InterruptFrame) {
    use super::interrupts::*;
    note_irq_enter(frame.vector);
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
            super::ioapic::mask(irq); // Mask IRQ on IOAPIC to prevent storm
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
        251 => {
            // Acknowledge the published TLB request after local invalidation.
            crate::mm::tlb::handle_tlb_shootdown_ipi();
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
    // DBG(lane10-postmerge): an iretq that consumes a kernel frame with a
    // zero/garbage rip faults as an in-kernel I-FETCH #PF at that address —
    // reported RIP=0 with no provenance.  Validate the outgoing rip here,
    // while the full interrupt frame (and the cpu identity) is still
    // attributable.
    if frame.cs & 3 == 0 && (frame.rip == 0 || (frame.rip >> 47) != 0x1ffff) {
        crate::serial_println!(
            "[IRET-BAD] vec={} rip={:#x} cs={:#x} rflags={:#x} rsp={:#x} ss={:#x}",
            frame.vector, frame.rip, frame.cs, frame.rflags, frame.rsp, frame.ss
        );
        crate::serial_println!(
            "[IRET-BAD] regs rax={:#x} rbx={:#x} rcx={:#x} rdx={:#x} rsi={:#x} rdi={:#x}",
            frame.rax, frame.rbx, frame.rcx, frame.rdx, frame.rsi, frame.rdi
        );
        crate::serial_println!(
            "[IRET-BAD]      r8={:#x} r9={:#x} r10={:#x} r11={:#x} r12={:#x} r13={:#x} r14={:#x} r15={:#x} rbp={:#x}",
            frame.r8, frame.r9, frame.r10, frame.r11, frame.r12, frame.r13, frame.r14, frame.r15, frame.rbp
        );
    }
    note_irq_exit(frame.vector);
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
isr_no_error!(isr_250, 250);
isr_no_error!(isr_251, 251);
isr_no_error!(isr_252, 252);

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

        // Hardware IRQ vectors 32-47
        let irq_stubs: [extern "C" fn(); 16] = [
            isr_32, isr_33, isr_34, isr_35, isr_36, isr_37, isr_38, isr_39, isr_40, isr_41, isr_42,
            isr_43, isr_44, isr_45, isr_46, isr_47,
        ];
        for i in 0..16 {
            set(32 + i, irq_stubs[i], 0);
        }

        // Preemption IPI vector 250
        set(250, isr_250, 0);

        // TLB Shootdown IPI vector 251
        set(251, isr_251, 0);

        // PULL_TASK IPI vector 252
        set(252, isr_252, 0);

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
