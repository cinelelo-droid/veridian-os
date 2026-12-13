//! Lane 4 Wave-47: Linux timer-wake parity (VMX vs SVM).
//!
//! Blocker verified in code at base b7e0cbf0c: the SVM
//! backend wakes a halted Linux guest by injecting IRQ0
//! (IF set, IRQ0 unmasked, PIT ch0 programmed), while the
//! VMX backend stopped the guest on every HLT exit and
//! tracked neither the PIC1 vector base nor PIT
//! programming — an Intel host could never deliver the
//! timer interrupt Linux waits for before `/init`.
//!
//! Fix pinned here: shared `LinuxPicPitState` in
//! `linux_boot.rs` (real ICW1-ICW4 sequence), the
//! three-gate `timer_wake_vector` decision, and the
//! VM-entry interruption-info encoding. Both backends feed
//! the shared state: VMX since the first lane4 task, SVM
//! since the second (its value heuristic, which
//! misclassified mask writes 0xf8/0x20 as a vector base,
//! is deleted). Backend wiring is pinned by source census
//! because `vmx.rs`/`svm.rs` are not mounted here.
//!
//! TESTED only. Hardware/KVM validation BLOCKED: no
//! /dev/kvm on this host, QEMU TCG exposes no VMX/SVM to
//! the guest, and the Linux guest has never booted to
//! `/init`. Nothing here claims Linux compatibility.

use crate::linux_boot::{
    LINUX_PIC1_DEFAULT_BASE, LINUX_PROGRESS_HLT, LINUX_PROGRESS_INIT, LINUX_PROGRESS_PANIC,
    LINUX_PROGRESS_UART, LINUX_PROGRESS_VERSION, LINUX_RFLAGS_IF, LinuxPic1DataWrite,
    LinuxPicPitState, linux_progress_bits, linux_vmx_entry_intr_info,
};
use crate::source_pins;

const IF_ON: u64 = LINUX_RFLAGS_IF | 0x2;
const IF_OFF: u64 = 0x2;

/// Fully wake-ready base: PIC remapped to 0x20, IRQ0
/// unmasked, PIT ch0 programmed.
fn ready() -> LinuxPicPitState {
    let mut s = LinuxPicPitState::new();
    // Linux init_8259A master sequence: ICW1, ICW2, ICW3, ICW4.
    s.pic1_cmd_write(0x11); // ICW1: cascade + ICW4
    s.pic1_data_write(0x20); // ICW2 vector base
    s.pic1_data_write(0x04); // ICW3 cascade on IRQ2
    s.pic1_data_write(0x01); // ICW4 8086 mode
    s.pic1_data_write(0xfe); // mask: IRQ0 unmasked
    s.pit_ch0_write();
    s.pit_ch0_write();
    s
}

// (1) Wake decision: ready base wakes at the remapped
// vector; each single gate violation stays stopped.
#[test]
fn lane4_wave47_timer_wake_gates() {
    assert_eq!(ready().timer_wake_vector(IF_ON), Some(0x20));
    // IF clear: no injection even when fully programmed.
    assert_eq!(ready().timer_wake_vector(IF_OFF), None);
    // IRQ0 masked.
    let mut s = ready();
    s.pic1_data_write(0xff);
    assert_eq!(s.timer_wake_vector(IF_ON), None);
    // PIT never programmed.
    let mut s = LinuxPicPitState::new();
    s.pic1_cmd_write(0x11);
    s.pic1_data_write(0x20);
    s.pic1_data_write(0x04);
    s.pic1_data_write(0x01);
    s.pic1_data_write(0xfe);
    assert_eq!(s.timer_wake_vector(IF_ON), None);
    // Only the first PIT latch write: not yet programmed.
    s.pit_ch0_write();
    assert_eq!(s.timer_wake_vector(IF_ON), None);
    s.pit_ch0_write();
    assert_eq!(s.timer_wake_vector(IF_ON), Some(0x20));
    // Fresh state: masked, unprogrammed, default base.
    let s = LinuxPicPitState::new();
    assert_eq!(s.pic1_base, LINUX_PIC1_DEFAULT_BASE);
    assert_eq!(s.timer_wake_vector(IF_ON), None);
}

// (2) ICW sequence: data writes are mask until ICW1 arms
// ICW2; mask values the SVM heuristic misclassifies
// (0xf8, 0x20) stay mask writes here; EOI does not arm.
#[test]
fn lane4_wave47_pic_icw_sequence() {
    let mut s = LinuxPicPitState::new();
    s.pic1_data_write(0xf8); // mask, not a base
    assert_eq!(s.pic1_mask, 0xf8);
    assert_eq!(s.pic1_base, LINUX_PIC1_DEFAULT_BASE);
    s.pic1_cmd_write(0x20); // EOI: no state change
    s.pic1_data_write(0x20); // still a mask write
    assert_eq!(s.pic1_mask, 0x20);
    assert_eq!(s.pic1_base, LINUX_PIC1_DEFAULT_BASE);
    // Real remap: ICW1 then ICW2, low bits masked off.
    // ICW1 resets the mask to all-masked: deliberate
    // fail-closed divergence from the Intel datasheet
    // (which clears the IMR to 0x00), so the synthetic
    // HLT wake cannot fire mid-PIC-init; Linux writes its
    // real mask right after ICW4.
    s.pic1_cmd_write(0x11);
    assert_eq!(s.pic1_mask, 0xff);
    assert_eq!(s.pic1_data_write(0x23), LinuxPic1DataWrite::VectorBase);
    assert_eq!(s.pic1_base, 0x20);
    // ICW3/ICW4 are init bytes, never the mask: ICW4 0x01
    // must not mask IRQ0, ICW3 0x04 must not unmask it.
    assert_eq!(s.pic1_data_write(0x04), LinuxPic1DataWrite::InitByte);
    assert_eq!(s.pic1_mask, 0xff);
    assert_eq!(s.pic1_data_write(0x01), LinuxPic1DataWrite::InitByte);
    assert_eq!(s.pic1_mask, 0xff);
    // Sequence complete: data writes are the mask again.
    assert_eq!(s.pic1_data_write(0xfe), LinuxPic1DataWrite::Mask);
    assert_eq!(s.pic1_mask, 0xfe);
    assert_eq!(s.pic1_base, 0x20);
    // Single-PIC ICW1 (SNGL, no ICW4): mask right after ICW2.
    s.pic1_cmd_write(0x12);
    s.pic1_data_write(0x30);
    assert_eq!(s.pic1_base, 0x30);
    assert_eq!(s.pic1_data_write(0xfe), LinuxPic1DataWrite::Mask);
}

// (3) VM-entry interruption-info encoding: valid bit,
// external-interrupt type 0, vector, no error code.
#[test]
fn lane4_wave47_entry_intr_info_encoding() {
    assert_eq!(linux_vmx_entry_intr_info(0x20), 0x8000_0020);
    assert_eq!(linux_vmx_entry_intr_info(0x08), 0x8000_0008);
    assert_eq!(linux_vmx_entry_intr_info(0xff), 0x8000_00ff);
    assert_eq!(linux_vmx_entry_intr_info(0x20) & (0x7 << 8), 0, "type 0");
    assert_eq!(
        linux_vmx_entry_intr_info(0x20) & (1 << 11),
        0,
        "no error code"
    );
}

// (4) VMX wiring census: PIO tracking, HLT inject+resume,
// stale-injection clear; SVM wake gates unchanged.
#[test]
fn lane4_wave47_vmx_wiring_census() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    for needle in [
        "pic_pit: LinuxPicPitState::new()",
        ".pic1_cmd_write(io.value_from_rax(frame.rax) as u8)",
        ".pic1_data_write(io.value_from_rax(frame.rax) as u8)",
        "state.linux_pio.pic_pit.pit_ch0_write()",
        // PIT_CMD ch0 lo/hi resets the latch, SVM parity.
        "state.linux_pio.pic_pit.pit_ch0_reset_latch()",
        "timer_wake_vector(guest_rflags)",
        "linux_vmx_entry_intr_info(vector)",
        "\"entry_intr_clear\"",
        // Armed injection cleared if RIP advance fails.
        "\"entry_intr_clear_advance_fail\"",
        "\"entry_intr_timer\"",
        "[VM][LINUX] HLT wake by timer irq",
    ] {
        assert_eq!(vmx.matches(needle).count(), 1, "vmx wiring once: {needle}");
    }
    // The old unconditional Linux HLT stop is gone: the HLT
    // arm resumes on wake and only falls through to Stop.
    assert_eq!(
        vmx.matches("active_guest == GuestKind::Linux {\n                // Timer wake parity")
            .count(),
        1
    );
    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    assert_eq!(
        svm.matches("[HLT] wake by timer irq").count(),
        1,
        "svm wake unchanged"
    );
}

// (5) SVM wiring census + mask-misclassification regression:
// the heuristic is gone, SVM feeds the shared state and
// wakes via the shared decision; masks 0xf8/0x20 written
// after a real remap stay masks and the wake vector stays
// the ICW2 base.
#[test]
fn lane4_wave47_svm_shared_pic_pit() {
    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    for needle in [
        "pic_pit: super::linux_boot::LinuxPicPitState::new()",
        ".pic1_cmd_write(io.value_from_rax(frame.rax) as u8)",
        "match self.pio.pic_pit.pic1_data_write(val)",
        "self.pio.pic_pit.pit_ch0_write()",
        "self.pio.pic_pit.pit_ch0_reset_latch()",
        ".timer_wake_vector(vmcb.read_u64(VMCB_SAVE_RFLAGS).unwrap_or(0))",
    ] {
        assert_eq!(svm.matches(needle).count(), 1, "svm wiring once: {needle}");
    }
    for gone in [
        "Heuristic: If it's a vector base",
        "(val & 7) == 0 && val >= 0x20",
        "irq0_unmasked",
        "pit_ch0_programmed",
    ] {
        assert_eq!(svm.matches(gone).count(), 0, "svm heuristic gone: {gone}");
    }
    // Behavioural: remap to 0x20, program PIT, then write
    // masks the old heuristic read as bases.
    let mut s = ready();
    assert_eq!(s.timer_wake_vector(IF_ON), Some(0x20));
    assert_eq!(s.pic1_data_write(0xf8), LinuxPic1DataWrite::Mask);
    assert_eq!(s.pic1_base, 0x20);
    assert_eq!(s.pic1_mask, 0xf8);
    // 0xf8 leaves IRQ0 unmasked: wake still at 0x20, not 0xf8.
    assert_eq!(s.timer_wake_vector(IF_ON), Some(0x20));
    assert_eq!(s.pic1_data_write(0x20), LinuxPic1DataWrite::Mask);
    assert_eq!(s.pic1_base, 0x20);
    assert_eq!(s.pic1_mask, 0x20);
    // Mask 0x28: old heuristic remapped base to 0x28 and
    // kept mask 0xfe, waking at the wrong vector; now it
    // is a mask (IRQ0 unmasked) and wake stays at 0x20.
    assert_eq!(s.pic1_data_write(0x28), LinuxPic1DataWrite::Mask);
    assert_eq!(s.pic1_base, 0x20);
    assert_eq!(s.timer_wake_vector(IF_ON), Some(0x20));
    // A mask that really masks IRQ0 stops the wake.
    s.pic1_data_write(0x01);
    assert_eq!(s.timer_wake_vector(IF_ON), None);
    // PIT latch reset: reprogramming needs a fresh pair,
    // but programmed stays set meanwhile.
    assert!(s.pit_ch0_write() == false);
    s.pit_ch0_reset_latch();
    assert!(s.pit_ch0_write() == false);
    assert!(s.pit_ch0_write());
    // cmd->lo->cmd->lo on a fresh state must NOT mark the
    // timer programmed: no hi byte was ever written. This
    // is the sequence the VMX PIT_CMD arm now resets on,
    // matching SVM (lane8 ressalva).
    let mut s = LinuxPicPitState::new();
    s.pit_ch0_reset_latch(); // PIT_CMD ch0 lo/hi
    assert!(s.pit_ch0_write() == false); // lo
    s.pit_ch0_reset_latch(); // PIT_CMD again
    assert!(s.pit_ch0_write() == false); // lo again, not hi
    assert!(!s.pit_ch0_programmed);
    assert!(s.pit_ch0_write()); // real hi completes pair
    assert!(s.pit_ch0_programmed);
}

// (6) Exit reporting (task 3): first-unsupported state and
// budget exhaustion must be triageable from the serial log
// alone. Progress bits are behavioural; backend log wiring
// is census-pinned (vmx.rs/svm.rs not mounted here).
#[test]
fn lane4_wave47_exit_reporting() {
    // No progress: budget exhaustion with bits 0 is a guest
    // that never produced output, distinct from one that
    // reached version/init before the host budget ran out.
    assert_eq!(linux_progress_bits(false, false, false, false, false), 0);
    assert_eq!(
        linux_progress_bits(true, false, false, false, false),
        LINUX_PROGRESS_UART
    );
    assert_eq!(
        linux_progress_bits(true, true, false, false, true),
        LINUX_PROGRESS_UART | LINUX_PROGRESS_VERSION | LINUX_PROGRESS_HLT
    );
    assert_eq!(
        linux_progress_bits(true, true, true, false, false),
        LINUX_PROGRESS_UART | LINUX_PROGRESS_VERSION | LINUX_PROGRESS_INIT
    );
    // Panic bit is independent: panic-after-version is not
    // budget exhaustion and must read differently.
    assert_eq!(
        linux_progress_bits(true, true, false, true, false),
        LINUX_PROGRESS_UART | LINUX_PROGRESS_VERSION | LINUX_PROGRESS_PANIC
    );
    assert_eq!(
        linux_progress_bits(true, true, true, true, true),
        LINUX_PROGRESS_UART
            | LINUX_PROGRESS_VERSION
            | LINUX_PROGRESS_INIT
            | LINUX_PROGRESS_PANIC
            | LINUX_PROGRESS_HLT
    );

    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    for needle in [
        // Budget line carries reason + progress + UART volume.
        "[VM][LINUX] exit budget exhausted: count={} limit={} reason={:#x} rip={:#x} progress={:#x}",
        // Unknown exit carries instruction length.
        "[HYP] VM-exit unknown guest={:?} reason={:#x} qual={:#x} rip={:#x} len={}",
        // String/rep IO carries direction and records the
        // first unsupported port, at parity with SVM.
        "port={:#x} in={} size={} string={} rep={} qual={:#x} len={}",
        // Stopped line carries progress + first-unsupported.
        "progress={:#x} first_port={:#x} first_msr={:#x} first_exit={:#x}",
    ] {
        assert_eq!(
            vmx.matches(needle).count(),
            1,
            "vmx reporting once: {needle}"
        );
    }
    // First-unsupported port recorded on both IO refusal
    // paths (string/rep and unknown port), not just one.
    assert_eq!(
        vmx.matches("record_first_marker(&LINUX_FIRST_UNSUPPORTED_PORT, io.port as u64)")
            .count(),
        2,
        "vmx first-port on both IO refusals"
    );

    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    for needle in [
        // SVM now logs budget exhaustion explicitly, like VMX.
        "[SVM][LINUX] exit budget exhausted: count={} limit={} last_exit={:#x} progress={:#x}",
        // String/rep IO carries nrip like unknown-port does.
        "[SVM][LINUX] unsupported string/rep IO port={:#x} in={} size={} rip={:#x} nrip={:#x}",
        // Stopped line carries progress + first-unsupported.
        "progress={:#x} first_port={:#x} first_msr={:#x} first_exit={:#x}",
    ] {
        assert_eq!(
            svm.matches(needle).count(),
            1,
            "svm reporting once: {needle}"
        );
    }
    // Both backends compute progress via the shared helper:
    // VMX budget + stopped, SVM budget + stopped.
    assert_eq!(vmx.matches("linux_progress_bits(").count(), 2);
    assert_eq!(
        svm.matches("super::linux_boot::linux_progress_bits(")
            .count(),
        2
    );
}
