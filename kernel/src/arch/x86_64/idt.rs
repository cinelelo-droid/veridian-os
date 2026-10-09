//! # Interrupt Descriptor Table (IDT)
//!
//! 256-entry IDT for x86_64. Uses naked ISR stubs with `naked_asm!`.

use super::gdt;
use super::tss;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const IDT_ENTRIES: usize = 256;
const GATE_INTERRUPT: u8 = 0x8E;

/// M-36-1: one-shot latch for the parked-IRTE delivery journal — the
/// vector-253 gate logs at most once per boot.
static PARKED_IRTE_DELIVERY_LOGGED: AtomicBool = AtomicBool::new(false);

/// F-IRQ-5: per-vector once-latches for the stray-delivery journal —
/// a 256-bit bitmap, so each stray vector is identified once per boot
/// without taking a lock in ISR context.
static STRAY_VECTOR_LOGGED: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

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
        // SAFETY: `naked` -- the asm body is the whole routine; register effects are explicit.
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
        // SAFETY: `naked` -- the asm body is the whole routine; register effects are explicit.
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

// fix-w25-fault-entry (F-FE-7): the F-22-12 swapgs-window invariant
// applies on the IDT stub side exactly as on the syscall door
// (arch/x86_64/syscall.rs documents it for the post-swapgs ->
// pre-sysretq window). Between `swapgs` and `iretq` below -- and
// symmetrically between a ring-3 entry's `swapgs` and the Rust
// handler's first gs-relative access -- KERNEL_GS already names the
// USER's GS base while a kernel-cs frame is still executing. ANY
// gs-relative access in that window reads user GS, never the
// kernel's CPU_LOCAL table. This stub performs none in either
// window (the only gs-touching instruction is `swapgs` itself,
// gated on the iretq frame's cs&3), and that is asserted
// structurally: adding a gs-relative op between a `swapgs` and the
// matching `iretq`/`call` boundary here is a fault-class bug -- it
// would dereference an attacker-controlled GS base. Keep the
// window empty; the syscall-side counterpart carries the same
// contract comment so both doors state it at the asm site.
//
// SAFETY: `naked` -- the asm body is the whole routine; register effects are explicit.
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

/// Dispatch contract (F-PU-2, w25-ucv-aliasing): `isr_common_stub` pushes
/// the `InterruptFrame` onto the current exception stack and passes its
/// address to us exactly once (`mov rdi, rsp`). That stack slot is owned
/// by this interrupt entry — no other code path holds a reference to it —
/// so exclusive `&mut` provenance is established HERE at the asm boundary
/// and is the only place it is ever derived. Handlers that rewrite the
/// frame (the usercopy-recovery RIP redirect) take it by real `&mut`;
/// read-only handlers receive an auto-reborrowed `&` from it.
extern "C" fn interrupt_dispatch(frame: &mut super::interrupts::InterruptFrame) {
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
        // A-EXP-IRQ-1: the full IOAPIC line window — lines 1..=119
        // arrive on vectors 33..=151 (previously only 33..=47; lines
        // 16..119 — the PCI INTx space — now deliver instead of
        // landing in unhandled_interrupt).
        33..=151 => {
            let irq = (frame.vector - 32) as u8;
            // F-IRQ-6: mask-on-arrival applies only to LEVEL-triggered
            // lines. A level RTE re-delivers the still-asserted input
            // after EOI unless masked, so masking is the storm
            // prevention there (`SYS_IRQ_ACK` re-arms by unmasking the
            // same line). An edge RTE latches exactly one edge per
            // assertion with no queue — masking on arrival silently
            // drops every edge that lands while an ack is pending,
            // which is how sharer-less lines still lose interrupts
            // (and under the singleton-per-line policy, one bound
            // line's mask once suppressed every same-IRQ sharer too).
            // Edge lines deliver edge -> queue -> EOI with no mask;
            // their re-arm is implicit.
            // (dispatch lines are 1..=119 — inside the RTE index
            // bound — so this cannot fail).
            if super::ioapic::line_is_level(u16::from(irq)) {
                let _ = super::ioapic::mask(u16::from(irq));
            }
            crate::syscall::trigger_hardware_interrupt(irq);
            // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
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
            // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
            unsafe {
                // Send EOI to Local APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        250 => {
            // Preemption IPI
            // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
            // Trigger preemption yield -- fix-w25-sched-smp (F-SCHED-4):
            // the IPI arm never takes a blocking queue acquisition in
            // hardirq; a contended queue defers the reschedule to the
            // next timer tick or drain point.
            crate::sched::scheduler::yield_now_from_ipi();
        }
        251 => {
            // Acknowledge the published TLB request after local invalidation.
            crate::mm::tlb::handle_tlb_shootdown_ipi();
            // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        252 => {
            // Work-Stealing PULL_TASK IPI
            // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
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
            // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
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
            // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
            unsafe {
                // Send EOI to APIC
                let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                lapic.add(0xB0 / 4).write_volatile(0);
            }
        }
        // F-IRQ-5: the unassigned delivery band 168..=249 and the
        // spurious vector 255 have real gates now. A stray LAPIC
        // delivery (a misprogrammed/torn RTE, a reserved vector, or
        // the SVR-programmed spurious vector itself) used to fall
        // through the not-present hole into #GP -> halt_loop — silent
        // CPU loss. Inert by design: journal once per vector through
        // the lock-free emergency path (an ISR must not take the
        // SERIAL lock), EOI, return. EOI on a genuine spurious
        // delivery is architecturally harmless.
        168..=249 | 255 => {
            let vector = frame.vector as usize;
            let slot = vector / 64;
            let bit = 1u64 << (vector % 64);
            if STRAY_VECTOR_LOGGED[slot].fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                crate::serial::emergency_write_str("\n[IRQ] stray LAPIC delivery on vector 0x");
                crate::serial::emergency_write_hex(vector as u64);
                crate::serial::emergency_write_str("\n");
            }
            // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
            unsafe {
                // Send EOI to Local APIC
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
// A-EXP-IRQ-1: hardware IRQ stubs for the extended window — the full
// IOAPIC line space (lines 16..119 -> vectors 48..=151) so every
// bound line lands on a wired stub, never `unhandled_interrupt`.
isr_no_error!(isr_48, 48);
isr_no_error!(isr_49, 49);
isr_no_error!(isr_50, 50);
isr_no_error!(isr_51, 51);
isr_no_error!(isr_52, 52);
isr_no_error!(isr_53, 53);
isr_no_error!(isr_54, 54);
isr_no_error!(isr_55, 55);
isr_no_error!(isr_56, 56);
isr_no_error!(isr_57, 57);
isr_no_error!(isr_58, 58);
isr_no_error!(isr_59, 59);
isr_no_error!(isr_60, 60);
isr_no_error!(isr_61, 61);
isr_no_error!(isr_62, 62);
isr_no_error!(isr_63, 63);
isr_no_error!(isr_64, 64);
isr_no_error!(isr_65, 65);
isr_no_error!(isr_66, 66);
isr_no_error!(isr_67, 67);
isr_no_error!(isr_68, 68);
isr_no_error!(isr_69, 69);
isr_no_error!(isr_70, 70);
isr_no_error!(isr_71, 71);
isr_no_error!(isr_72, 72);
isr_no_error!(isr_73, 73);
isr_no_error!(isr_74, 74);
isr_no_error!(isr_75, 75);
isr_no_error!(isr_76, 76);
isr_no_error!(isr_77, 77);
isr_no_error!(isr_78, 78);
isr_no_error!(isr_79, 79);
isr_no_error!(isr_80, 80);
isr_no_error!(isr_81, 81);
isr_no_error!(isr_82, 82);
isr_no_error!(isr_83, 83);
isr_no_error!(isr_84, 84);
isr_no_error!(isr_85, 85);
isr_no_error!(isr_86, 86);
isr_no_error!(isr_87, 87);
isr_no_error!(isr_88, 88);
isr_no_error!(isr_89, 89);
isr_no_error!(isr_90, 90);
isr_no_error!(isr_91, 91);
isr_no_error!(isr_92, 92);
isr_no_error!(isr_93, 93);
isr_no_error!(isr_94, 94);
isr_no_error!(isr_95, 95);
isr_no_error!(isr_96, 96);
isr_no_error!(isr_97, 97);
isr_no_error!(isr_98, 98);
isr_no_error!(isr_99, 99);
isr_no_error!(isr_100, 100);
isr_no_error!(isr_101, 101);
isr_no_error!(isr_102, 102);
isr_no_error!(isr_103, 103);
isr_no_error!(isr_104, 104);
isr_no_error!(isr_105, 105);
isr_no_error!(isr_106, 106);
isr_no_error!(isr_107, 107);
isr_no_error!(isr_108, 108);
isr_no_error!(isr_109, 109);
isr_no_error!(isr_110, 110);
isr_no_error!(isr_111, 111);
isr_no_error!(isr_112, 112);
isr_no_error!(isr_113, 113);
isr_no_error!(isr_114, 114);
isr_no_error!(isr_115, 115);
isr_no_error!(isr_116, 116);
isr_no_error!(isr_117, 117);
isr_no_error!(isr_118, 118);
isr_no_error!(isr_119, 119);
isr_no_error!(isr_120, 120);
isr_no_error!(isr_121, 121);
isr_no_error!(isr_122, 122);
isr_no_error!(isr_123, 123);
isr_no_error!(isr_124, 124);
isr_no_error!(isr_125, 125);
isr_no_error!(isr_126, 126);
isr_no_error!(isr_127, 127);
isr_no_error!(isr_128, 128);
isr_no_error!(isr_129, 129);
isr_no_error!(isr_130, 130);
isr_no_error!(isr_131, 131);
isr_no_error!(isr_132, 132);
isr_no_error!(isr_133, 133);
isr_no_error!(isr_134, 134);
isr_no_error!(isr_135, 135);
isr_no_error!(isr_136, 136);
isr_no_error!(isr_137, 137);
isr_no_error!(isr_138, 138);
isr_no_error!(isr_139, 139);
isr_no_error!(isr_140, 140);
isr_no_error!(isr_141, 141);
isr_no_error!(isr_142, 142);
isr_no_error!(isr_143, 143);
isr_no_error!(isr_144, 144);
isr_no_error!(isr_145, 145);
isr_no_error!(isr_146, 146);
isr_no_error!(isr_147, 147);
isr_no_error!(isr_148, 148);
isr_no_error!(isr_149, 149);
isr_no_error!(isr_150, 150);
isr_no_error!(isr_151, 151);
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
// F-IRQ-5: stray-delivery catch-all stubs for the unassigned delivery
// band 168..=249 and the spurious vector 255 — every vector the LAPIC
// could raise now lands on a real gate (inert ISR -> journal + EOI +
// return, never #GP -> halt_loop).
isr_no_error!(isr_168, 168);
isr_no_error!(isr_169, 169);
isr_no_error!(isr_170, 170);
isr_no_error!(isr_171, 171);
isr_no_error!(isr_172, 172);
isr_no_error!(isr_173, 173);
isr_no_error!(isr_174, 174);
isr_no_error!(isr_175, 175);
isr_no_error!(isr_176, 176);
isr_no_error!(isr_177, 177);
isr_no_error!(isr_178, 178);
isr_no_error!(isr_179, 179);
isr_no_error!(isr_180, 180);
isr_no_error!(isr_181, 181);
isr_no_error!(isr_182, 182);
isr_no_error!(isr_183, 183);
isr_no_error!(isr_184, 184);
isr_no_error!(isr_185, 185);
isr_no_error!(isr_186, 186);
isr_no_error!(isr_187, 187);
isr_no_error!(isr_188, 188);
isr_no_error!(isr_189, 189);
isr_no_error!(isr_190, 190);
isr_no_error!(isr_191, 191);
isr_no_error!(isr_192, 192);
isr_no_error!(isr_193, 193);
isr_no_error!(isr_194, 194);
isr_no_error!(isr_195, 195);
isr_no_error!(isr_196, 196);
isr_no_error!(isr_197, 197);
isr_no_error!(isr_198, 198);
isr_no_error!(isr_199, 199);
isr_no_error!(isr_200, 200);
isr_no_error!(isr_201, 201);
isr_no_error!(isr_202, 202);
isr_no_error!(isr_203, 203);
isr_no_error!(isr_204, 204);
isr_no_error!(isr_205, 205);
isr_no_error!(isr_206, 206);
isr_no_error!(isr_207, 207);
isr_no_error!(isr_208, 208);
isr_no_error!(isr_209, 209);
isr_no_error!(isr_210, 210);
isr_no_error!(isr_211, 211);
isr_no_error!(isr_212, 212);
isr_no_error!(isr_213, 213);
isr_no_error!(isr_214, 214);
isr_no_error!(isr_215, 215);
isr_no_error!(isr_216, 216);
isr_no_error!(isr_217, 217);
isr_no_error!(isr_218, 218);
isr_no_error!(isr_219, 219);
isr_no_error!(isr_220, 220);
isr_no_error!(isr_221, 221);
isr_no_error!(isr_222, 222);
isr_no_error!(isr_223, 223);
isr_no_error!(isr_224, 224);
isr_no_error!(isr_225, 225);
isr_no_error!(isr_226, 226);
isr_no_error!(isr_227, 227);
isr_no_error!(isr_228, 228);
isr_no_error!(isr_229, 229);
isr_no_error!(isr_230, 230);
isr_no_error!(isr_231, 231);
isr_no_error!(isr_232, 232);
isr_no_error!(isr_233, 233);
isr_no_error!(isr_234, 234);
isr_no_error!(isr_235, 235);
isr_no_error!(isr_236, 236);
isr_no_error!(isr_237, 237);
isr_no_error!(isr_238, 238);
isr_no_error!(isr_239, 239);
isr_no_error!(isr_240, 240);
isr_no_error!(isr_241, 241);
isr_no_error!(isr_242, 242);
isr_no_error!(isr_243, 243);
isr_no_error!(isr_244, 244);
isr_no_error!(isr_245, 245);
isr_no_error!(isr_246, 246);
isr_no_error!(isr_247, 247);
isr_no_error!(isr_248, 248);
isr_no_error!(isr_249, 249);
isr_no_error!(isr_255, 255);

/// Initialize and load the IDT.
pub fn init() {
    // SAFETY: `IDT` indexes the per-CPU static table; bounds on this path keep the index in range.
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

        // Hardware IRQ vectors 32-151 — A-EXP-IRQ-1 extends the wired
        // window to the full IOAPIC line space (vector = IRQ_BASE +
        // line for lines 0..=119; line 0's vector 32 stays the
        // kernel-owned LAPIC timer gate).
        let irq_stubs: [extern "C" fn(); 120] = [
            isr_32, isr_33, isr_34, isr_35, isr_36, isr_37, isr_38, isr_39, isr_40, isr_41, isr_42,
            isr_43, isr_44, isr_45, isr_46, isr_47, isr_48, isr_49, isr_50, isr_51, isr_52, isr_53,
            isr_54, isr_55, isr_56, isr_57, isr_58, isr_59, isr_60, isr_61, isr_62, isr_63, isr_64,
            isr_65, isr_66, isr_67, isr_68, isr_69, isr_70, isr_71, isr_72, isr_73, isr_74, isr_75,
            isr_76, isr_77, isr_78, isr_79, isr_80, isr_81, isr_82, isr_83, isr_84, isr_85, isr_86,
            isr_87, isr_88, isr_89, isr_90, isr_91, isr_92, isr_93, isr_94, isr_95, isr_96, isr_97,
            isr_98, isr_99, isr_100, isr_101, isr_102, isr_103, isr_104, isr_105, isr_106, isr_107,
            isr_108, isr_109, isr_110, isr_111, isr_112, isr_113, isr_114, isr_115, isr_116,
            isr_117, isr_118, isr_119, isr_120, isr_121, isr_122, isr_123, isr_124, isr_125,
            isr_126, isr_127, isr_128, isr_129, isr_130, isr_131, isr_132, isr_133, isr_134,
            isr_135, isr_136, isr_137, isr_138, isr_139, isr_140, isr_141, isr_142, isr_143,
            isr_144, isr_145, isr_146, isr_147, isr_148, isr_149, isr_150, isr_151,
        ];
        for i in 0..120 {
            set(32 + i, irq_stubs[i], 0);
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

        // F-IRQ-5: stray-delivery catch-all vectors 168..=249 and the
        // spurious vector 255 — a misdelivery now journals + EOIs +
        // returns instead of falling through the not-present hole
        // into #GP -> halt_loop.
        let stray_stubs: [extern "C" fn(); 82] = [
            isr_168, isr_169, isr_170, isr_171, isr_172, isr_173, isr_174, isr_175, isr_176,
            isr_177, isr_178, isr_179, isr_180, isr_181, isr_182, isr_183, isr_184, isr_185,
            isr_186, isr_187, isr_188, isr_189, isr_190, isr_191, isr_192, isr_193, isr_194,
            isr_195, isr_196, isr_197, isr_198, isr_199, isr_200, isr_201, isr_202, isr_203,
            isr_204, isr_205, isr_206, isr_207, isr_208, isr_209, isr_210, isr_211, isr_212,
            isr_213, isr_214, isr_215, isr_216, isr_217, isr_218, isr_219, isr_220, isr_221,
            isr_222, isr_223, isr_224, isr_225, isr_226, isr_227, isr_228, isr_229, isr_230,
            isr_231, isr_232, isr_233, isr_234, isr_235, isr_236, isr_237, isr_238, isr_239,
            isr_240, isr_241, isr_242, isr_243, isr_244, isr_245, isr_246, isr_247, isr_248,
            isr_249,
        ];
        for i in 0..82 {
            set(168 + i, stray_stubs[i], 0);
        }
        // The SVR programs the spurious vector to 255 — it needs a
        // real gate of its own.
        set(255, isr_255, 0);

        load();
    }
}

/// Load the IDT into the CPU's IDTR register.
pub fn load() {
    // SAFETY: `lidt [{}]` -- privileged op; operands/options declare the effects.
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
