//! # Interrupt Handlers
//!
//! Rust-level handlers for CPU exceptions and hardware interrupts.
//! Each handler receives an `InterruptFrame` pushed by the IDT stub,
//! performs appropriate action (log, panic, etc.), and returns.
//!
//! ## x86_64 Interrupt Frame
//! When an interrupt fires, the CPU pushes onto the (IST or current) stack:
//!   - SS, RSP (if privilege change)
//!   - RFLAGS
//!   - CS, RIP
//!   - Error code (for some exceptions)
//!
//! Our assembly stubs additionally push all general-purpose registers
//! to create a complete `InterruptFrame`.

/// Saved register state pushed by our interrupt stubs.
///
/// This layout must match the push order in the IDT assembly stubs exactly.
/// Registers are pushed in reverse order (last pushed = lowest address = first field).
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct InterruptFrame {
    // Pushed by our stub (in reverse order of push):
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rbp: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rbx: u64,
    pub rax: u64,
    // Pushed by stub: interrupt vector number
    pub vector: u64,
    // Pushed by stub (or CPU for some exceptions): error code
    pub error_code: u64,
    // Pushed by CPU on interrupt:
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

// ─── Exception Handlers ─────────────────────────────────────────────────

/// Division Error (#DE, vector 0)
pub extern "C" fn divide_error_handler(frame: &InterruptFrame) {
    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!("[EXCEPTION] #DE Division Error at RIP={:#018x}", frame.rip);
    crate::serial_println!("            This is fatal — halting.");
    halt_loop();
}

/// Debug Exception (#DB, vector 1)
pub extern "C" fn debug_handler(frame: &InterruptFrame) {
    // F-ARCH-REV-1-1 (arch-r1-corr): a ring-3 `popfq` can set TF — every
    // following instruction then raises #DB and a print+return disposition
    // livelocks the CPU on serial output. Route identically to the other
    // wired doors: the livelock dies because the thread parks on Faulted,
    // not because the event is masked. A kernel-context #DB keeps the
    // print+return disposition (no halt, no park).
    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!("[EXCEPTION] #DB Debug at RIP={:#018x}", frame.rip);
}

/// Non-Maskable Interrupt (NMI, vector 2)
pub extern "C" fn nmi_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] NMI at RIP={:#018x}", frame.rip);
    // NMI can indicate hardware failure — log but continue
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only — NMI is hardware-
    // sourced; no ring-3 instruction raises it.
}

/// Breakpoint (#BP, vector 3)
pub extern "C" fn breakpoint_handler(frame: &InterruptFrame) {
    // F-ARCH-REV-1-1 (arch-r1-corr): `int3` is ring-3-raisable at any CPL
    // (it skips the gate DPL check) — the same fault dispatch covers it:
    // a registered handler receives the breakpoint; a handlerless thread
    // parks on Faulted. Kernel-context #BP (the boot self-check) keeps
    // the non-fatal print+return.
    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!("[EXCEPTION] #BP Breakpoint at RIP={:#018x}", frame.rip);
    // Breakpoints are non-fatal — used for debugging
}

/// Overflow (#OF, vector 4)
pub extern "C" fn overflow_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #OF Overflow at RIP={:#018x}", frame.rip);
    // #OF is not ring-3-raisable in long mode (`into` is #UD in 64-bit);
    // the non-fatal print+return is correct.
}

/// Bound Range Exceeded (#BR, vector 5)
pub extern "C" fn bound_range_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #BR Bound Range Exceeded at RIP={:#018x}",
        frame.rip
    );
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only — `bound` is #UD in
    // 64-bit mode, so this is a dead vector ring-3 cannot raise; the
    // Faulted park's "halt_loop unreachable from ring-3 faults" claim
    // never had a door here.
    halt_loop();
}

/// Invalid Opcode (#UD, vector 6)
pub extern "C" fn invalid_opcode_handler(frame: &InterruptFrame) {
    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!("╔══════════════════════════════════════════╗");
    crate::serial_println!("║     INVALID OPCODE (#UD)                 ║");
    crate::serial_println!("╠══════════════════════════════════════════╣");
    crate::serial_println!("║ RIP:    {:#018x}             ║", frame.rip);
    crate::serial_println!("║ RSP:    {:#018x}             ║", frame.rsp);
    crate::serial_println!("║ CS:     {:#06x}                         ║", frame.cs);
    crate::serial_println!("║ Error:  {:#018x}             ║", frame.error_code);
    crate::serial_println!("║ RAX:    {:#018x}             ║", frame.rax);
    crate::serial_println!("║ RBX:    {:#018x}             ║", frame.rbx);
    crate::serial_println!("║ RCX:    {:#018x}             ║", frame.rcx);
    crate::serial_println!("║ RDX:    {:#018x}             ║", frame.rdx);
    crate::serial_println!("║ RSI:    {:#018x}             ║", frame.rsi);
    crate::serial_println!("║ RDI:    {:#018x}             ║", frame.rdi);
    crate::serial_println!("║ R8:     {:#018x}             ║", frame.r8);
    crate::serial_println!("║ R9:     {:#018x}             ║", frame.r9);
    crate::serial_println!("║ R10:    {:#018x}             ║", frame.r10);
    crate::serial_println!("║ R11:    {:#018x}             ║", frame.r11);
    crate::serial_println!("║ R12:    {:#018x}             ║", frame.r12);
    crate::serial_println!("║ R13:    {:#018x}             ║", frame.r13);
    crate::serial_println!("║ R14:    {:#018x}             ║", frame.r14);
    crate::serial_println!("║ R15:    {:#018x}             ║", frame.r15);
    crate::serial_println!("╚══════════════════════════════════════════╝");

    crate::serial_println!("[DEBUG] Stack dump from RSP:");
    let rsp_aligned = frame.rsp & !7;
    for i in -8i64..24i64 {
        let addr = rsp_aligned.wrapping_add((i * 8) as u64);
        if addr >= 0xffff_8000_0000_0000 {
            let val = unsafe { *(addr as *const u64) };
            let marker = if addr == frame.rsp { "=>" } else { "  " };
            crate::serial_println!("{} {:#018x}: {:#018x}", marker, addr, val);
        }
    }
    halt_loop();
}

/// Device Not Available (#NM, vector 7)
pub extern "C" fn device_not_available_handler(_frame: &InterruptFrame) {
    // 1. Clear CR0.TS so FPU instructions can execute
    crate::arch::x86_64::context::clear_ts();

    let cpu_id = crate::mm::tlb::current_cpu_index();
    let current_thread = crate::sched::scheduler::current_thread_idx();

    // Defensive: CORE_QUEUES is sized for 4 cores. In the non-r02b path,
    // current_cpu_index() returns the raw APIC ID which could exceed 3.
    // The #GP and #PF handlers already guard with `if cpu < 4`; apply the
    // same guard here to prevent OOB panic in the #NM handler.
    if cpu_id >= crate::sched::placement::CORE_QUEUE_COUNT {
        // Cannot determine the core-local queue — just clear FPU state
        // and return. This is safe because no thread ownership tracking
        // can be done without a valid core index.
        unsafe {
            core::arch::asm!("fninit", options(nomem, nostack));
        }
        return;
    }

    if let Some(current_idx) = current_thread {
        let mut q = crate::sched::scheduler::CORE_QUEUES[cpu_id].lock();
        let last_owner = q.fpu_owner;
        if last_owner != Some(current_idx) {
            // Save state of the last thread that used the FPU on this core
            if let Some(last_idx) = last_owner {
                let _ = crate::sched::scheduler::with_tcb_mut(last_idx, |tcb| {
                    unsafe { crate::arch::x86_64::context::fpu_save(&mut tcb.fpu_state) };
                });
            }

            // Restore or initialize state for the current thread
            let _ = crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| {
                if tcb.fpu_init {
                    unsafe { crate::arch::x86_64::context::fpu_restore(&tcb.fpu_state) };
                } else {
                    // Reset FPU to default state
                    unsafe {
                        core::arch::asm!("fninit", options(nomem, nostack));

                        // Default MXCSR for SSE (mask all exceptions, round to nearest)
                        let default_mxcsr: u32 = 0x1F80;
                        core::arch::asm!("ldmxcsr [{}]", in(reg) &default_mxcsr);
                    }
                    tcb.fpu_init = true;
                }
            });

            q.fpu_owner = Some(current_idx);
        }
    } else {
        // Thread-less execution (e.g. idle loop) touched FPU
        unsafe {
            core::arch::asm!("fninit", options(nomem, nostack));
        }
        let mut q = crate::sched::scheduler::CORE_QUEUES[cpu_id].lock();
        q.fpu_owner = None;
    }
}

/// Double Fault (#DF, vector 8) — ALWAYS uses IST to guarantee clean stack
pub extern "C" fn double_fault_handler(frame: &InterruptFrame) {
    // Lock-free emit BEFORE any locked print: a #DF arriving while the
    // preempted context still holds the SERIAL mutex deadlocks the normal
    // path -- the emergency write is the only record that survives.
    crate::serial::emergency_write_str("\n[#DF-EMERG] rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" rsp=0x");
    crate::serial::emergency_write_hex(frame.rsp);
    crate::serial::emergency_write_str("\n");
    crate::serial_println!("╔══════════════════════════════════════════╗");
    crate::serial_println!("║         DOUBLE FAULT EXCEPTION           ║");
    crate::serial_println!("╠══════════════════════════════════════════╣");
    crate::serial_println!("║ RIP:    {:#018x}             ║", frame.rip);
    crate::serial_println!("║ RSP:    {:#018x}             ║", frame.rsp);
    crate::serial_println!("║ CS:     {:#06x}                         ║", frame.cs);
    crate::serial_println!("║ RFLAGS: {:#018x}             ║", frame.rflags);
    crate::serial_println!("║ Error:  {:#018x}             ║", frame.error_code);
    crate::serial_println!("╚══════════════════════════════════════════╝");
    crate::serial_println!("[FATAL] Double Fault is unrecoverable — halting.");
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only door — #DF is a
    // compound exception delivered while dispatching a prior fault,
    // so the pushed frame's cs is already kernel; by the time we are
    // here, parking can't safely run (the fault delivery mechanism
    // itself faulted). halt_loop stands.
    halt_loop();
}

/// Invalid TSS (#TS, vector 10)
pub extern "C" fn invalid_tss_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #TS Invalid TSS at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only — hardware task
    // switching is disabled in long mode, so no ring-3 instruction
    // raises #TS; a delivery here means a corrupt TSS/IST (a kernel
    // bug), which halt_loop rightly treats as fatal.
    halt_loop();
}

/// Segment Not Present (#NP, vector 11)
pub extern "C" fn segment_not_present_handler(frame: &InterruptFrame) {
    // F-ARCH-REV-1-1 (arch-r1-corr): a ring-3 `mov ds/es` (or iretq)
    // naming a non-present descriptor raises #NP — conditional on a
    // GDT/LDT entry existing, but ring-3-raisable all the same. Same
    // dispatch as the other wired doors.
    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!(
        "[EXCEPTION] #NP Segment Not Present at RIP={:#018x}, selector={:#x}",
        frame.rip,
        frame.error_code
    );
    halt_loop();
}

/// Stack-Segment Fault (#SS, vector 12)
pub extern "C" fn stack_segment_handler(frame: &InterruptFrame) {
    // F-ARCH-REV-1-1 (arch-r1-corr): ring-3 `mov ss`/`iretq` against a
    // non-present or bad stack descriptor raises #SS — same conditional
    // reach as #NP; route identically.
    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!(
        "[EXCEPTION] #SS Stack Fault at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    halt_loop();
}

/// Decide whether a kernel-mode #PF/#GP at `rip` on `cpu` redirects to the
/// in-flight usercopy recovery label. Only faults whose RIP lies inside an
/// armed [start, end) copy window redirect; anything else — including a
/// nested interrupt-handler fault while a copy is interrupted — takes the
/// normal kernel fault path.
///
/// F-ARCH-1-6 (a-arch-corr): the armed window lives in per-CPU slots but
/// the THREAD it was armed for can migrate mid-copy — a preempted copy
/// resumed on another CPU would then fault unprotected. The armed values
/// are universal kernel code addresses (the same copy loop, the same
/// recovery label, every CPU), so a match in ANY CPU's slot is a valid
/// armed window: scan all four slots rather than the faulting CPU's.
fn usercopy_redirect_target(cpu: usize, rip: u64) -> Option<u64> {
    if cpu >= 4 {
        return None;
    }
    let locals = unsafe { &*(&raw const crate::arch::x86_64::syscall::CPU_LOCAL) };
    for cl in locals.iter() {
        if cl.usercopy_recover_rip != 0
            && rip >= cl.usercopy_start_rip
            && rip < cl.usercopy_end_rip
        {
            return Some(cl.usercopy_recover_rip);
        }
    }
    None
}

/// B-011 deferred proof (#11C): the recovery redirect is scoped to the armed
/// copy window. Verifies the decision semantics without staging a real fault.
#[cfg(feature = "bringup-self-tests")]
pub fn usercopy_recovery_self_test() {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu >= 4 {
        return;
    }
    let (saved_r, saved_s, saved_e) = unsafe {
        let cl = &mut crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        (cl.usercopy_recover_rip, cl.usercopy_start_rip, cl.usercopy_end_rip)
    };
    unsafe {
        let cl = &mut crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        cl.usercopy_recover_rip = 0x1000;
        cl.usercopy_start_rip = 0x2000;
        cl.usercopy_end_rip = 0x3000;
    }
    // (a) armed window, RIP outside -> NOT redirected (normal kernel fault path)
    assert_eq!(usercopy_redirect_target(cpu, 0x4000), None);
    assert_eq!(usercopy_redirect_target(cpu, 0x1000), None);
    // half-open bounds: [start, end)
    assert_eq!(usercopy_redirect_target(cpu, 0x2000), Some(0x1000));
    assert_eq!(usercopy_redirect_target(cpu, 0x2fff), Some(0x1000));
    assert_eq!(usercopy_redirect_target(cpu, 0x3000), None);
    // (b) armed window, RIP at the copy -> redirected to the recovery label
    assert_eq!(usercopy_redirect_target(cpu, 0x2800), Some(0x1000));
    // disarmed -> never redirect
    unsafe { crate::arch::x86_64::syscall::CPU_LOCAL[cpu].usercopy_recover_rip = 0 };
    assert_eq!(usercopy_redirect_target(cpu, 0x2800), None);
    unsafe {
        let cl = &mut crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        cl.usercopy_recover_rip = saved_r;
        cl.usercopy_start_rip = saved_s;
        cl.usercopy_end_rip = saved_e;
    }
    crate::serial_println!(
        "[B011] usercopy recovery window: PASS (outside no-redirect, inside redirect, half-open, disarmed)"
    );
}

/// General Protection Fault (#GP, vector 13)
pub extern "C" fn general_protection_handler(frame: &InterruptFrame) {
    // DEBUG: Unconditional print to catch ALL #GP faults
    crate::serial_println!(
        "[#GP DEBUG] RIP={:#x} CS={:#x} err={:#x} RSP={:#x}",
        frame.rip,
        frame.cs,
        frame.error_code,
        frame.rsp
    );
    // Intercept kernel GP faults inside the current CPU's armed usercopy
    // window and recover gracefully. Only redirect when the faulting RIP
    // is inside the [start, end) interval recorded by the copy routine;
    // otherwise a nested fault in another kernel context would be misdirected
    // to the usercopy recovery label.
    if frame.cs & 3 != 3 {
        if let Some(recover_rip) =
            usercopy_redirect_target(crate::mm::tlb::current_cpu_index(), frame.rip)
        {
            unsafe {
                let mutable_frame = frame as *const InterruptFrame as *mut InterruptFrame;
                (*mutable_frame).rip = recover_rip;
            }
            return;
        }
    }

    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!("╔══════════════════════════════════════════╗");
    crate::serial_println!("║     GENERAL PROTECTION FAULT             ║");
    crate::serial_println!("╠══════════════════════════════════════════╣");
    crate::serial_println!("║ RIP:    {:#018x}             ║", frame.rip);
    crate::serial_println!("║ RSP:    {:#018x}             ║", frame.rsp);
    crate::serial_println!("║ CS:     {:#06x}                         ║", frame.cs);
    crate::serial_println!("║ Error:  {:#018x}             ║", frame.error_code);
    crate::serial_println!("║ RAX:    {:#018x}             ║", frame.rax);
    crate::serial_println!("║ RBX:    {:#018x}             ║", frame.rbx);
    crate::serial_println!("║ RCX:    {:#018x}             ║", frame.rcx);
    crate::serial_println!("║ RDX:    {:#018x}             ║", frame.rdx);
    crate::serial_println!("╚══════════════════════════════════════════╝");

    crate::serial_println!("[DEBUG] Stack dump from RSP:");
    let rsp_aligned = frame.rsp & !7;
    for i in -8..24 {
        let addr = rsp_aligned.wrapping_add((i * 8) as u64);
        if addr >= 0xffff_8000_0000_0000 {
            let val = unsafe { *(addr as *const u64) };
            let marker = if addr == frame.rsp { "=>" } else { "  " };
            crate::serial_println!("{} {:#018x}: {:#018x}", marker, addr, val);
        }
    }

    halt_loop();
}

/// Page Fault (#PF, vector 14)
pub extern "C" fn page_fault_handler(frame: &InterruptFrame) {
    // CR2 contains the faulting virtual address
    let faulting_address: u64;
    unsafe {
        core::arch::asm!("mov {}, cr2", out(reg) faulting_address, options(nomem, nostack));
    }

    // Lock-free emit BEFORE any locked print -- a #PF taken inside a
    // serial critical section would otherwise deadlock with no record.
    crate::serial::emergency_write_str("\n[#PF-EMERG] cr2=0x");
    crate::serial::emergency_write_hex(faulting_address);
    crate::serial::emergency_write_str(" rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" rsp=0x");
    crate::serial::emergency_write_hex(frame.rsp);
    crate::serial::emergency_write_str(" err=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str("\n");

    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    crate::sched::scheduler::r01e_note_page_fault(frame, faulting_address);

    // DEBUG: Unconditional print to catch ALL page faults
    crate::serial_println!(
        "[#PF DEBUG] addr={:#x} RIP={:#x} CS={:#x} err={:#x} RSP={:#x}",
        faulting_address,
        frame.rip,
        frame.cs,
        frame.error_code,
        frame.rsp
    );

    // Intercept kernel #PF only when it occurs inside the armed usercopy
    // window. The faulting RIP must be in [start, end); this prevents
    // misdirecting an unrelated kernel #PF (e.g. inside a nested interrupt
    // handler that ran while `rep movsb` was interrupted) to the usercopy
    // recovery path.
    if frame.cs & 3 != 3 {
        if let Some(recover_rip) =
            usercopy_redirect_target(crate::mm::tlb::current_cpu_index(), frame.rip)
        {
            unsafe {
                let mutable_frame = frame as *const InterruptFrame as *mut InterruptFrame;
                (*mutable_frame).rip = recover_rip;
            }
            crate::syscall::record_page_fault();
            return;
        }
    }

    crate::syscall::record_page_fault();

    if handle_user_fault(frame, faulting_address) {
        return;
    }

    let error = frame.error_code;
    let present = if error & 1 != 0 {
        "present"
    } else {
        "not-present"
    };
    let write = if error & 2 != 0 { "write" } else { "read" };
    let user = if error & 4 != 0 { "user" } else { "supervisor" };
    let rsvd = if error & 8 != 0 { " [RSVD]" } else { "" };
    let ifetch = if error & 16 != 0 { " [I-FETCH]" } else { "" };

    let cr3_val: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3_val, options(nomem, nostack));
    }

    crate::serial_println!("╔══════════════════════════════════════════╗");
    crate::serial_println!("║            PAGE FAULT                    ║");
    crate::serial_println!("╠══════════════════════════════════════════╣");
    crate::serial_println!("║ Address: {:#018x}             ║", faulting_address);
    crate::serial_println!("║ RIP:     {:#018x}             ║", frame.rip);
    crate::serial_println!("║ CR3:     {:#018x}             ║", cr3_val);
    crate::serial_println!(
        "║ Error:   {} {} {}{}{}         ",
        present,
        write,
        user,
        rsvd,
        ifetch
    );
    crate::serial_println!("║ RSP:     {:#018x}             ║", frame.rsp);
    crate::serial_println!("╚══════════════════════════════════════════╝");

    crate::serial_println!("[DEBUG] Stack dump from RSP:");
    let rsp_aligned = frame.rsp & !7;
    for i in -8..24 {
        let addr = rsp_aligned.wrapping_add((i * 8) as u64);
        if addr >= 0xffff_8000_0000_0000 {
            let val = unsafe { *(addr as *const u64) };
            let marker = if addr == frame.rsp { "=>" } else { "  " };
            crate::serial_println!("{} {:#018x}: {:#018x}", marker, addr, val);
        }
    }

    halt_loop();
}

/// x87 FPU Error (#MF, vector 16)
pub extern "C" fn x87_fpu_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #MF x87 FPU Error at RIP={:#018x}", frame.rip);
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only in practice —
    // `init_fpu` never sets CR0.NE (context.rs leaves bit 5 clear), so
    // x87 errors route to legacy IRQ13, not this vector. A delivery
    // means kernel state changed out from under that assumption.
    halt_loop();
}

/// Alignment Check (#AC, vector 17)
pub extern "C" fn alignment_check_handler(frame: &InterruptFrame) {
    // F-ARCH-REV-1-1 (arch-r1-corr): a ring-3 `popfq` can set AC, after
    // which any misaligned access raises #AC — ring-3-raisable, same
    // dispatch as the other wired doors.
    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!(
        "[EXCEPTION] #AC Alignment Check at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    halt_loop();
}

/// Machine Check (#MC, vector 18)
pub extern "C" fn machine_check_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #MC Machine Check at RIP={:#018x}", frame.rip);
    crate::serial_println!("[FATAL] Machine Check — possible hardware failure. Halting.");
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only — #MC is hardware-
    // sourced (MCE banks), never a ring-3 instruction's exception.
    halt_loop();
}

/// SIMD Floating-Point (#XM/#XF, vector 19)
pub extern "C" fn simd_fp_handler(frame: &InterruptFrame) {
    // F-ARCH-REV-1-1 (arch-r1-corr): the #NM first-touch arm seeds
    // MXCSR 0x1F80 (all exceptions masked) but a ring-3 `ldmxcsr` can
    // re-unmask at will — the next faulting SSE op raises #XM. Same
    // dispatch as the other wired doors.
    if handle_user_fault(frame, 0) {
        return;
    }
    crate::serial_println!(
        "[EXCEPTION] #XM SIMD Floating-Point at RIP={:#018x}",
        frame.rip
    );
    halt_loop();
}

/// Virtualization Exception (#VE, vector 20)
pub extern "C" fn virtualization_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #VE Virtualization at RIP={:#018x}", frame.rip);
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only — #VE is produced by
    // VT-x machinery (EPT violations exit to the VMM, not the host IDT);
    // native ring-3 cannot raise it.
    halt_loop();
}

/// Default handler for unregistered/reserved interrupt vectors.
pub extern "C" fn unhandled_interrupt(frame: &InterruptFrame) {
    crate::serial_println!(
        "[INT] Unhandled interrupt vector {} at RIP={:#018x}",
        frame.vector,
        frame.rip
    );
}

// ─── Userland Exception Routing ──────────────────────────────────────────

/// Park the faulting ring-3 thread on `ThreadState::Faulted` and report
/// the exception handled. The door every ring-3-raised vector takes when
/// no forward can run: no registered handler, a registered-but-dead
/// handler cap (F-ARCH-REV-1-3), or a forward the endpoint queued.
fn park_faulted(current_idx: usize, frame: &InterruptFrame, why: &'static str) -> bool {
    crate::serial_println!(
        "[USERFAULT] ring-3 fault, {why} — parking thread {} as Faulted (vector={} rip={:#x})",
        current_idx,
        frame.vector,
        frame.rip
    );
    // ADR-0013: kernel-assigned FAULTED status — the parked thread
    // stays bound, so a TCB cap holder can read+reap it via
    // SYS_TCB_EXIT_STATUS. `code` packs vector | (error_code << 8).
    let tcb_gen = crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| tcb.generation)
        .unwrap_or(0);
    crate::sched::scheduler::record_exit_status(
        current_idx,
        tcb_gen,
        (crate::syscall::EXIT_CLASS_FAULTED << 32)
            | ((frame.vector as u64 & 0xFF) | ((frame.error_code as u64 & 0xFF_FFFF) << 8)),
    );
    crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
    true
}

/// EXP-FAULT (ADR `docs/adr/EXP-FAULT.md` D2–D7): the row-91 leg.
/// Never blocks the kernel and never takes `CAP_SPACE`: it reads
/// `THREADS[cur]`, then scans `THREADS[i]` one slot at a time (L2), then
/// reads `THREADS[handler]`, and on Deliver pushes onto the leaf
/// `PENDING_FAULT_DELIVERIES` queue — the signal itself runs later in
/// thread context (`scheduler::drain_pending_fault_deliveries`), after
/// this thread has published `Faulted`. Returns `None` when the thread
/// has no route and is not a designated handler (legacy path).
fn route_user_fault(current_idx: usize, frame: &InterruptFrame) -> Option<bool> {
    use crate::sched::fault_route::{self, FaultVerdict};
    use crate::sched::scheduler;
    // One THREADS[cur] hold: stamp the fault's sequence number and read
    // the route + loop state it is classified against.
    let (generation, seq, inflight, route) = scheduler::with_tcb_mut(current_idx, |tcb| {
        tcb.fault_seq = tcb.fault_seq.wrapping_add(1);
        (
            tcb.generation,
            tcb.fault_seq,
            tcb.fault_inflight,
            tcb.fault_route.clone(),
        )
    })?;
    let designated = scheduler::is_designated_fault_handler(current_idx, generation);
    let route_handler = route
        .as_ref()
        .map(|r| (scheduler::fault_peer_view(r.handler_idx), r.handler_gen));
    let verdict = fault_route::classify_fault(inflight, designated, route_handler);
    let reason = match verdict {
        FaultVerdict::Legacy => return None,
        FaultVerdict::KillLoop => crate::syscall::EXIT_REASON_FAULT_LOOP,
        FaultVerdict::KillUndeliverable => crate::syscall::EXIT_REASON_FAULT_UNDELIVERABLE,
        FaultVerdict::Deliver => {
            let route = route?;
            // corr-exp-fault (F-EXPFAULT-REV-3): arm the in-flight mark only
            // while this hold still sees THIS fault (same seq) on a Running
            // thread. A suspend that landed after the verdict already
            // resolved the fault: skip the delivery and let the park honor
            // the Suspended mark - a resume then re-faults fresh.
            let armed = scheduler::with_tcb_mut(current_idx, |tcb| {
                let arm = tcb.fault_seq == seq && tcb.state == crate::sched::tcb::ThreadState::Running;
                if arm {
                    tcb.fault_inflight = true;
                }
                arm
            })
            .unwrap_or(false);
            if !armed {
                scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
                return Some(true);
            }
            let queued = fault_route::queue_pending_fault_delivery(
                fault_route::PendingFaultDelivery {
                    victim_idx: current_idx,
                    victim_gen: generation,
                    seq,
                    route,
                },
            );
            if queued {
                crate::serial_println!(
                    "[USERFAULT] ring-3 fault routed to notification — thread {} parks Faulted (vector={} rip={:#x} seq={})",
                    current_idx,
                    frame.vector,
                    frame.rip,
                    seq
                );
                scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
                return Some(true);
            }
            // Full queue (structurally unreachable, see the scheduler's
            // const assert): fail closed.
            crate::syscall::EXIT_REASON_FAULT_UNDELIVERABLE
        }
    };
    crate::serial_println!(
        "[USERFAULT] ring-3 fault killed (reason={}) — thread {} parks Inactive, no delivery (vector={} rip={:#x})",
        reason,
        current_idx,
        frame.vector,
        frame.rip
    );
    // corr-exp-fault (F-EXPFAULT-REV-5): the KILLED record is stamped
    // inside the park's CORE_QUEUES -> THREADS hold.
    scheduler::park_current_killed(
        generation,
        (crate::syscall::EXIT_CLASS_KILLED << 32) | reason,
    );
    Some(true)
}

fn handle_user_fault(frame: &InterruptFrame, fault_addr: u64) -> bool {
    // Only route exceptions originating from Ring 3
    if frame.cs & 3 != 3 {
        return false;
    }

    let current_idx = match crate::sched::scheduler::current_thread_idx() {
        Some(idx) => idx,
        None => return false,
    };

    let _ = crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| {
        tcb.fault_snapshot = Some(crate::sched::tcb::FaultSnapshot {
            vector: frame.vector,
            fault_addr,
            error_code: frame.error_code,
            rax: frame.rax,
            rip: frame.rip,
            rsp: frame.rsp,
            rflags: frame.rflags,
        });
    });

    // EXP-FAULT (A-EXP-FAULT-1): the row-91 notification route takes
    // precedence; `None` falls through to the legacy row-26 endpoint.
    if let Some(handled) = route_user_fault(current_idx, frame) {
        return handled;
    }

    // ADR-0005: the legacy fixed-slot-31 pager lookup is removed — nothing
    // ever placed a cap at slot 31 (init's pager endpoint lives at its own
    // CPTR), so the path was dead and its fixed slot collided with the
    // root-slot region (ROOT_POLICY_SLOT is 30). The per-TCB fault_handler
    // set via SYS_TCB_SET_FAULT_HANDLER is the single fault-routing
    // mechanism.
    let fault_handler =
        match crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| tcb.fault_handler.clone())
            .flatten()
        {
            Some(cap) => cap,
            None => {
                // F-ARCH-1-4 (a-arch-corr): a handlerless user fault parks
                // the faulting thread on Faulted — the teardown the old
                // comment promised — while the CPU keeps scheduling.
                // halt_loop stays reserved for faults in kernel context
                // (cs&3==0 returns false above, before this point).
                return park_faulted(current_idx, frame, "no fault_handler");
            }
        };

    let msg = crate::ipc::message::MessageRegisters {
        info: crate::ipc::message::MessageInfo::new(frame.vector, 4),
        // a-ipc-corr (F-IPC-1-13): badge names a channel cap — the
        // kernel is the producer of a fault forward, so 0 is the
        // correct provenance (no cap badge exists for this leg).
        badge: 0,
        words: [
            frame.rip,
            fault_addr,
            frame.error_code,
            frame.rflags,
            0,
            0,
            0,
            0,
        ],
        cap_transfer: [None, None, None],
    };

    // REV-01: the retained handler cap resolves only while it names the
    // exact live endpoint on a live edge — a stale cap (recycled slot or
    // revoked edge) is inert and falls back to the default handler.
    let send_result = crate::cap::space::with_endpoint_mut(&fault_handler, |ep| {
        ep.send(current_idx, msg, 0)
    });

    match send_result {
        Some(crate::ipc::endpoint::SendResult::Delivered {
            receiver_idx,
            delivered_msg,
        }) => {
            // 28.8 (28-rev F-1/F-4): deposit-time class + identity — a
            // fault forward is a send (no reply capability; the faulted
            // thread is resumed by SYS_TCB_FAULT_REPLY, not the IPC
            // reply binding). Captured before the receiver's TCB hold.
            let (sender_tid, sender_gen) =
                crate::sched::scheduler::with_tcb_mut(current_idx, |t| {
                    (t.tid, t.generation)
                })
                .unwrap_or((u64::MAX, 0));
            // sch-r1-corr (F-SCH-REV-1-3): the fault-forward install is a
            // commit-shaped path — route it through the same
            // generation+state+!timed_out revalidation and
            // `ipc_deadline` disarm every other `pending_ipc` install
            // takes, so a receiver that expired in the pop→install
            // window is never handed a ghost delivery. The receiver's
            // generation rides back on the popped peer `send()` just
            // delivered; a refused commit drops the forward (the
            // faulted thread still parks on Faulted for
            // SYS_TCB_FAULT_REPLY).
            let peer = crate::cap::space::with_endpoint_mut(&fault_handler, |ep| {
                ep.take_last_delivered()
            })
            .flatten();
            let committed = peer
                .map(|p| {
                    crate::sched::scheduler::commit_pending_ipc(
                        receiver_idx,
                        p.generation,
                        crate::sched::tcb::ThreadState::BlockedOnReceive,
                        crate::sched::tcb::PendingIpc {
                            sender_idx: current_idx,
                            is_call: false,
                            sender_tid,
                            sender_gen,
                            message: delivered_msg,
                            cap_slots: [0; 3],
                            cap_count: 0,
                        },
                    )
                })
                .unwrap_or(false);
            if committed {
                crate::sched::scheduler::unblock_thread(receiver_idx);
            }
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        Some(crate::ipc::endpoint::SendResult::Blocked) => {
            // a-ipc-corr (F-IPC-1-7): the forward queued but no live
            // receiver exists — a node left linked parks undeliverable
            // (the revalidation gates can never pass a Faulted mark)
            // and would ghost-pop a spurious wake into a later peer.
            // Pop it back out before the Faulted park so a later-armed
            // handler sees park_faulted-equivalent semantics. Runs
            // outside every scheduler hold: CAP_SPACE may not nest
            // under CQ+THREADS.
            crate::cap::space::remove_thread_from_ipc_queues(current_idx);
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        // IPC-FASE2: `ep.send` never produces WouldBlock — the poll
        // variant `send_nb` owns that result.
        Some(crate::ipc::endpoint::SendResult::WouldBlock) => {
            unreachable!("blocking send reported WouldBlock")
        }
        // F-ARCH-REV-1-3 (arch-r1-corr): `with_endpoint_mut` returned
        // `None` — the registered handler cap is stale or dead (revoked
        // derivation edge, freed endpoint). A registered-but-dead handler
        // is indistinguishable from no handler for safety purposes: take
        // the same Faulted park. `return false` here would fall through
        // to the caller's `halt_loop` — F-ARCH-1-4's consequence on the
        // stale-cap trigger.
        None => park_faulted(current_idx, frame, "fault_handler cap dead"),
    }
}

// ─── Utility ────────────────────────────────────────────────────────────

/// Check if interrupts are enabled on the current CPU
#[inline]
pub fn interrupts_enabled() -> bool {
    let rflags: u64;
    unsafe {
        core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
    }
    (rflags & (1 << 9)) != 0
}

/// Execute closure with interrupts disabled, restoring original state afterwards
#[inline]
pub fn without_interrupts<F, R>(f: F) -> R
where
    F: FnOnce() -> R,
{
    let was_enabled = interrupts_enabled();
    if was_enabled {
        unsafe {
            core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
        }
    }
    let result = f();
    if was_enabled {
        unsafe {
            core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
        }
    }
    result
}

/// Halt the CPU in an infinite loop.
/// Uses `hlt` to put the processor into a low-power state between interrupts.
pub fn halt_loop() -> ! {
    loop {
        unsafe {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}
