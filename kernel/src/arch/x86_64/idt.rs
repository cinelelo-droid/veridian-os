//! # Interrupt Descriptor Table (IDT)
//!
//! 256-entry IDT for x86_64. Uses naked ISR stubs with `naked_asm!`.

use super::gdt;
use super::tss;
use core::sync::atomic::{AtomicBool, Ordering};

const IDT_ENTRIES: usize = 256;
const GATE_INTERRUPT: u8 = 0x8E;

/// M-36-1: one-shot latch for the parked-IRTE delivery journal — the
/// vector-253 gate logs at most once per boot.
static PARKED_IRTE_DELIVERY_LOGGED: AtomicBool = AtomicBool::new(false);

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
        // F-22-11 (22.4a): the IDT door — interrupt/exception delivery
        // clears TF/NT/RF in hardware but NOT DF. A Ring-3 thread
        // holding DF=1 across an IRQ/#PF hands DF=1 to the Rust handler,
        // where any compiled `rep movsb`/`stosb` would run backwards.
        "cld",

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
        // A-EXP-IRQ-1: the IOAPIC-routed window 33..=55 (lines 1..=23)
        // — mask-on-arrival, the badge OR (`irq_deliver` via
        // `trigger_hardware_interrupt`), EOI. Re-arm is SYS_IRQ_ACK.
        33..=55 => {
            let irq = (frame.vector - 32) as u8;
            // Mask IRQ on IOAPIC to prevent storm (dispatch lines are
            // 1..=23 — inside the RTE index bound — so this cannot fail).
            let _ = super::ioapic::mask(u16::from(irq));
            crate::syscall::trigger_hardware_interrupt(irq);
            unsafe {
                // Send EOI to Local APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        // A-36-2 (DQ-36-5(a)): the reserved MSI/MSI-X band — a delivered
        // vector routes straight to its binding's `signal_and_consume`.
        // Edge-triggered: no RTE exists to mask; re-arm is the driver's
        // `SYS_IRQ_ACK` on the minted cap.
        152..=167 => {
            crate::syscall::trigger_hardware_interrupt(frame.vector as u8);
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
        253 => {
            // M-36-1 / DQ-25-8: the parked sid-indexed attach IRTE
            // (PRESENT + SVT=ALL/SQ=FULL bound to the device's own sid)
            // delivers this vector when a device raises a remappable
            // request on `index = own sid`. Inert by design: journal
            // once per boot, EOI, return — never a fault, never a halt.
            if PARKED_IRTE_DELIVERY_LOGGED
                .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                crate::serial_println!("[IOMMU][VT-d] parked-irte delivery observed");
            }
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        254 => {
            // A-36-1 vCPU resident-kick IPI: the in-flight `vmrun` was
            // already forced out by the armed INTR intercept and the
            // exit fold consumed `kick_pending` — only EOI is owed here.
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        _ => unhandled_interrupt(frame),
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
// A-EXP-IRQ-1: IOAPIC lines 16..=23 (vectors 48..=55) — the upper
// RTEs of the single 24-entry IOAPIC (PCI INTx GSIs on q35/i440fx),
// served by `SYS_IRQ_CONTROL`'s 33..=55 window.
isr_no_error!(isr_48, 48);
isr_no_error!(isr_49, 49);
isr_no_error!(isr_50, 50);
isr_no_error!(isr_51, 51);
isr_no_error!(isr_52, 52);
isr_no_error!(isr_53, 53);
isr_no_error!(isr_54, 54);
isr_no_error!(isr_55, 55);
// A-36-2: the reserved MSI/MSI-X band 152..=167 (above the IOAPIC
// ceiling 151, below the IPI cluster 250..=254).
isr_no_error!(isr_152, 152);
isr_no_error!(isr_153, 153);
isr_no_error!(isr_154, 154);
isr_no_error!(isr_155, 155);
isr_no_error!(isr_156, 156);
isr_no_error!(isr_157, 157);
isr_no_error!(isr_158, 158);
isr_no_error!(isr_159, 159);
isr_no_error!(isr_160, 160);
isr_no_error!(isr_161, 161);
isr_no_error!(isr_162, 162);
isr_no_error!(isr_163, 163);
isr_no_error!(isr_164, 164);
isr_no_error!(isr_165, 165);
isr_no_error!(isr_166, 166);
isr_no_error!(isr_167, 167);
isr_no_error!(isr_250, 250);
isr_no_error!(isr_251, 251);
isr_no_error!(isr_252, 252);
// M-36-1: the parked attach IRTE's delivery vector (IRTE_ATTACH_VECTOR)
// — an EOI-only gate, inert by design.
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

        // Hardware IRQ vectors 32-47
        let irq_stubs: [extern "C" fn(); 16] = [
            isr_32, isr_33, isr_34, isr_35, isr_36, isr_37, isr_38, isr_39, isr_40, isr_41, isr_42,
            isr_43, isr_44, isr_45, isr_46, isr_47,
        ];
        for i in 0..16 {
            set(32 + i, irq_stubs[i], 0);
        }

        // A-EXP-IRQ-1: IOAPIC lines 16..=23 → vectors 48..=55
        let ioapic_hi_stubs: [extern "C" fn(); 8] =
            [isr_48, isr_49, isr_50, isr_51, isr_52, isr_53, isr_54, isr_55];
        for i in 0..8 {
            set(48 + i, ioapic_hi_stubs[i], 0);
        }

        // A-36-2 MSI/MSI-X band vectors 152..=167
        let msi_stubs: [extern "C" fn(); 16] = [
            isr_152, isr_153, isr_154, isr_155, isr_156, isr_157, isr_158, isr_159, isr_160,
            isr_161, isr_162, isr_163, isr_164, isr_165, isr_166, isr_167,
        ];
        for i in 0..16 {
            set(152 + i, msi_stubs[i], 0);
        }

        // Preemption IPI vector 250
        set(250, isr_250, 0);

        // TLB Shootdown IPI vector 251
        set(251, isr_251, 0);

        // PULL_TASK IPI vector 252
        set(252, isr_252, 0);

        // M-36-1: parked attach-IRTE delivery vector 253
        // (IRTE_ATTACH_VECTOR) — EOI-only, inert by design.
        set(253, isr_253, 0);

        // A-36-1 vCPU kick IPI vector 254 (253 = IRTE_ATTACH_VECTOR,
        // 255 = spurious)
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
