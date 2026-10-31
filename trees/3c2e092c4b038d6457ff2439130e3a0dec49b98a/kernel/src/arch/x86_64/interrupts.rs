<<<<<<< HEAD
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
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    crate::serial_println!("[EXCEPTION] #DE Division Error at RIP={:#018x}", frame.rip);
    crate::serial_println!("            This is fatal — halting.");
    halt_loop();
}

/// Debug Exception (#DB, vector 1)
pub extern "C" fn debug_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #DB Debug at RIP={:#018x}", frame.rip);
}

/// Non-Maskable Interrupt (NMI, vector 2)
pub extern "C" fn nmi_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] NMI at RIP={:#018x}", frame.rip);
    // NMI can indicate hardware failure — log but continue
}

/// Breakpoint (#BP, vector 3)
pub extern "C" fn breakpoint_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #BP Breakpoint at RIP={:#018x}", frame.rip);
    // Breakpoints are non-fatal — used for debugging
}

/// Overflow (#OF, vector 4)
pub extern "C" fn overflow_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #OF Overflow at RIP={:#018x}", frame.rip);
}

/// Bound Range Exceeded (#BR, vector 5)
pub extern "C" fn bound_range_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #BR Bound Range Exceeded at RIP={:#018x}",
        frame.rip
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Invalid Opcode (#UD, vector 6)
pub extern "C" fn invalid_opcode_handler(frame: &InterruptFrame) {
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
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

    dump_kernel_stack_window(frame.rsp);
    fatal_halt("invalid opcode", frame);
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
    // Lane-04: release the COM1 wire so fatal output cannot be gated
    // off mid-session.
    crate::syscall::set_guest_console_active(false);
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
    halt_loop();
}

/// Invalid TSS (#TS, vector 10)
pub extern "C" fn invalid_tss_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #TS Invalid TSS at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Segment Not Present (#NP, vector 11)
pub extern "C" fn segment_not_present_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #NP Segment Not Present at RIP={:#018x}, selector={:#x}",
        frame.rip,
        frame.error_code
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Stack-Segment Fault (#SS, vector 12)
pub extern "C" fn stack_segment_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #SS Stack Fault at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Decide whether a kernel-mode #PF/#GP at `rip` on `cpu` redirects to the
/// in-flight usercopy recovery label. Only faults whose RIP lies inside the
/// armed [start, end) copy window redirect; anything else — including a
/// nested interrupt-handler fault while a copy is interrupted — takes the
/// normal kernel fault path.
fn usercopy_redirect_target(cpu: usize, rip: u64) -> Option<u64> {
    if cpu >= 4 {
        return None;
    }
    let cl = unsafe { &crate::arch::x86_64::syscall::CPU_LOCAL[cpu] };
    if cl.usercopy_recover_rip != 0
        && rip >= cl.usercopy_start_rip
        && rip < cl.usercopy_end_rip
    {
        Some(cl.usercopy_recover_rip)
    } else {
        None
    }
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
    if park_unhandled_user_thread(frame, 0) {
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

    dump_kernel_stack_window(frame.rsp);
    if frame.cs & 3 == 0 {
        crate::sched::scheduler::dump_fault_provenance();
    }
    fatal_halt("general protection fault", frame);
}

/// Page Fault (#PF, vector 14)
pub extern "C" fn page_fault_handler(frame: &InterruptFrame) {
    // Lane-06 IRQ-stack probe: a #PF taken while an IRQ handler is in
    // flight stays on the IRQ's stack — this sample charges the fault
    // path to that IRQ's budget (in_irq-gated; no-op on normal faults).
    #[cfg(feature = "lane06-irq-stack-probe")]
    crate::irq_probe::sample();
    // CR2 contains the faulting virtual address
    let faulting_address: u64;
    unsafe {
        core::arch::asm!("mov {}, cr2", out(reg) faulting_address, options(nomem, nostack));
    }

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
    if park_unhandled_user_thread(frame, faulting_address) {
        return;
    }

    // Lane-04: kernel-fatal path committed — release the COM1 wire so
    // the fault box and marker cannot be gated off mid-session.
    crate::syscall::set_guest_console_active(false);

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

    dump_kernel_stack_window(frame.rsp);
    if frame.cs & 3 == 0 {
        crate::sched::scheduler::dump_fault_provenance();
    }
    fatal_halt("page fault", frame);
}

/// x87 FPU Error (#MF, vector 16)
pub extern "C" fn x87_fpu_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #MF x87 FPU Error at RIP={:#018x}", frame.rip);
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Alignment Check (#AC, vector 17)
pub extern "C" fn alignment_check_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #AC Alignment Check at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Machine Check (#MC, vector 18)
pub extern "C" fn machine_check_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #MC Machine Check at RIP={:#018x}", frame.rip);
    // Lane-04: release the COM1 wire so fatal output cannot be gated off.
    crate::syscall::set_guest_console_active(false);
    crate::serial_println!("[FATAL] Machine Check — possible hardware failure. Halting.");
    halt_loop();
}

/// SIMD Floating-Point (#XM/#XF, vector 19)
pub extern "C" fn simd_fp_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #XM SIMD Floating-Point at RIP={:#018x}",
        frame.rip
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Virtualization Exception (#VE, vector 20)
pub extern "C" fn virtualization_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #VE Virtualization at RIP={:#018x}", frame.rip);
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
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

fn handle_user_fault(frame: &InterruptFrame, fault_addr: u64) -> bool {
    // Only route exceptions originating from Ring 3
    if frame.cs & 3 != 3 {
        return false;
    }

    let current_idx = match crate::sched::scheduler::current_thread_idx() {
        Some(idx) => idx,
        None => return false,
    };

    // ADR-0005: the legacy fixed-slot-31 pager lookup is removed — nothing
    // ever placed a cap at slot 31 (init's pager endpoint lives at its own
    // CPTR), so the path was dead and its fixed slot collided with the
    // root-slot region (ROOT_POLICY_SLOT is 30). The per-TCB fault_handler
    // set via SYS_TCB_SET_FAULT_HANDLER is the single fault-routing
    // mechanism.
    let (fault_handler, sender_tid) =
        match crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| {
            tcb.fault_handler.clone().map(|cap| (cap, tcb.tid))
        })
        .flatten()
        {
            Some(handler) => handler,
            None => return false, // Process will be halted by default handler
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

    let msg = crate::ipc::message::MessageRegisters {
        info: crate::ipc::message::MessageInfo::new(frame.vector, 4),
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
    // L03-IPC: capture the popped peer so the report install can be
    // generation-gated — a lock-free pop→install window means the receiver
    // may have died or its slot turned over in between.
    let send_result = crate::cap::space::with_endpoint_mut(&fault_handler, |ep| {
        let result = ep.send(current_idx, msg, 0);
        (result, ep.take_last_delivered())
    });

    match send_result {
        Some((crate::ipc::endpoint::SendResult::Delivered {
            receiver_idx,
            delivered_msg,
        }, receiver)) => {
            let Some(receiver) = receiver else {
                return false;
            };
            if receiver.idx != receiver_idx {
                return false;
            }
            let stored = crate::sched::scheduler::with_tcb_mut(receiver_idx, |tcb| {
                if tcb.generation != receiver.generation
                    || tcb.state != crate::sched::tcb::ThreadState::BlockedOnReceive
                    || tcb.dying
                    || tcb.pending_ipc.is_some()
                {
                    return false;
                }
                // L03-IPC (stale-frame drop, fault arm): the popped
                // receiver's saved frame must still decode the receive
                // that queued it — a same-generation reply-waiter left
                // residually linked on this endpoint must not have a
                // fault report injected into its pending slot.
                let rax = if tcb.syscall_frame == 0 {
                    None
                } else {
                    Some(unsafe {
                        (*(tcb.syscall_frame as *const crate::syscall::SyscallFrame)).rax
                    })
                };
                if !crate::sched::placement::recv_wait_frame_live(
                    rax,
                    crate::syscall::abi::SYS_RECV,
                    crate::syscall::abi::SYS_REPLY_RECV,
                ) {
                    return false;
                }
                tcb.set_pending_ipc(crate::sched::tcb::PendingIpc {
                    sender_idx: current_idx,
                    sender_tid,
                    message: delivered_msg,
                    cap_slots: [0; 3],
                    cap_count: 0,
                });
                true
            });
            if stored != Some(true) {
                return false;
            }
            crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| {
                tcb.state = crate::sched::tcb::ThreadState::Faulted;
            });
            // L03-IPC (dequeue→wake sweep): the wake rides on the pop
            // receipt's generation and the just-installed pending delivery —
            // a slot recycled or re-blocked between `stored` and here is
            // never spuriously resumed.
            crate::sched::scheduler::unblock_thread_at(
                receiver_idx,
                Some(receiver.generation),
                |e| {
                    e.tcb.state == crate::sched::tcb::ThreadState::BlockedOnReceive
                        && e.tcb.pending_ipc.is_some()
                },
            );
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        Some((crate::ipc::endpoint::SendResult::Blocked, _)) => {
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        // L07: the fault-handler endpoint is latched server-dead — the
        // report can never be served; fall back to the default handler
        // rather than parking on a dead letter.
        Some((crate::ipc::endpoint::SendResult::PeerDead, _)) => false,
        None => false,
    }
}

/// Disposition for a fault `handle_user_fault` could not deliver: park only
/// when the CPU was executing ring 3 (`cs & 3 == 3`, pushed by the CPU on
/// every exception frame) AND a schedulable thread is current. Kernel-context
/// faults — and faults taken before/without a thread context — must never be
/// swallowed, so they stay `false` and the caller keeps its fatal path.
/// Kept as a pure predicate so `bringup-self-tests` can pin the boundary
/// without staging a real fault.
fn should_park_unhandled_fault(cs: u64, current_thread: Option<usize>) -> bool {
    cs & 3 == 3 && current_thread.is_some()
}

/// Lane-03 lifecycle hardening: a ring-3 exception that `handle_user_fault`
/// could not route — the TCB has no fault handler, or the installed handler
/// cap resolves dead (REV-01 stale/inert edge) — must not halt the machine.
/// The faulting thread is parked as `ThreadState::Faulted` with the same
/// snapshot shape the handler-delivery path records, so a supervisor holding
/// its TCB cap can still post-mortem it (SYS_TCB_FAULT_GET_SNAPSHOT),
/// restart/resume it (SYS_TCB_FAULT_REPLY), or reap it (SYS_TCB_DELETE).
///
/// Returns `false` (caller keeps its fatal path) for kernel-context faults;
/// `true` once the user thread is parked — `block_current` switched away and
/// the handler must return without halting. A parked thread resumed by a
/// fault-reply simply re-runs from the interrupt frame like any `Faulted`
/// thread.
fn park_unhandled_user_thread(frame: &InterruptFrame, fault_addr: u64) -> bool {
    if !should_park_unhandled_fault(frame.cs, crate::sched::scheduler::current_thread_idx()) {
        return false;
    }
    let current_idx = crate::sched::scheduler::current_thread_idx()
        .expect("park gate guarantees a current thread");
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
    // LANE-09 "why did my program die": decode the cause BEFORE the
    // park — a #PF gets the error-bits + leaf-perms reason; other
    // vectors get the trap name. Same line shape, one serial print.
    if frame.vector == 14 {
        let cause = decode_user_pf_cause(frame, fault_addr);
        crate::serial_println!(
            "[FAULT] unhandled ring-3 #PF rip={:#x} fault_addr={:#x} rsp={:#x} err={:#x} reason={} — thread {} parked (Faulted)",
            frame.rip,
            fault_addr,
            frame.rsp,
            frame.error_code,
            cause,
            current_idx
        );
    } else {
        crate::serial_println!(
            "[FAULT] unhandled ring-3 fault vector={} ({}) rip={:#x} fault_addr={:#x} — thread {} parked (Faulted)",
            frame.vector,
            crate::mm::pf_decode::vector_name(frame.vector),
            frame.rip,
            fault_addr,
            current_idx
        );
    }
    crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
    true
}

/// LANE-09 #PF decode for the park path: fold the faulting VSpace's
/// leaf permissions (live CR3 — the parked thread's own address space)
/// for the fault page AND the page above it, then run the pure
/// classifier. The extra walk is what separates "write to a read-only
/// user page" from "touched a supervisor page", and the page-above
/// probe is the below-stack guard signature; both are read-only walks
/// through the direct map — no VMM lock, no page-table mutation, and
/// the classifier itself stays pure for the host tests.
fn decode_user_pf_cause(frame: &InterruptFrame, fault_addr: u64) -> &'static str {
    use crate::mm::pf_decode as pf;
    use crate::mm::vmm::{PageFlags, PageTableManager};

    let cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    // 0x000F_FFFF_FFFF_F000 = PTE phys-address mask (vmm.rs::PTE_ADDR_MASK,
    // private); the live CR3 IS the faulting thread's vspace root.
    let mgr = PageTableManager::new_for_process(crate::mm::address::PhysAddr::new(
        cr3 & 0x000F_FFFF_FFFF_F000,
    ));
    let to_leaf = |mask: Option<u64>| {
        mask.map(|m| pf::PfLeaf {
            user: m & PageFlags::USER.bits() != 0,
            writable: m & PageFlags::WRITABLE.bits() != 0,
            executable: m & PageFlags::NO_EXECUTE.bits() == 0,
        })
    };
    let leaf = to_leaf(mgr.effective_perms(crate::mm::address::VirtAddr::new(fault_addr)));
    // Guard-band signature: is the page ABOVE the fault page a live
    // user mapping? A downward stack underflow lands in the unmapped
    // band whose next page up is the stack floor.
    let above_va = (fault_addr & !0xFFFu64).wrapping_add(4096);
    let above = if above_va <= crate::mm::user_range::USER_CANONICAL_TOP {
        to_leaf(mgr.effective_perms(crate::mm::address::VirtAddr::new(above_va)))
    } else {
        None
    };
    pf::classify(frame.error_code, fault_addr, frame.rsp, leaf, above).as_str()
}

/// Deferred proof for the park gate: ring-3 fault + current thread parks;
/// kernel-cs or thread-less faults stay fatal (never swallowed).
#[cfg(feature = "bringup-self-tests")]
pub(crate) fn unhandled_fault_park_self_test() {
    // Ring-3 code segment (CS with RPL=3) + schedulable thread -> park.
    assert!(should_park_unhandled_fault(0x23, Some(4)));
    assert!(should_park_unhandled_fault(0x1b, Some(0)));
    // Ring-3 cs but no schedulable thread -> fatal (nothing to park).
    assert!(!should_park_unhandled_fault(0x23, None));
    // Kernel-context faults (RPL=0) stay fatal even with a current thread.
    assert!(!should_park_unhandled_fault(0x08, Some(4)));
    assert!(!should_park_unhandled_fault(0x10, None));
    crate::serial_println!(
        "[L3] unhandled-fault park gate: PASS (ring3+thread parks, kernel/threadless fatal)"
    );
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

/// Dump the kernel-half stack window around `rsp` (8 qwords before, 24 after).
///
/// Only kernel-half addresses (>= 0xffff_8000_0000_0000) are dereferenced: a
/// user-space `rsp` produces no data lines, which is expected — probing a
/// user stack in the interrupted context could fault again. The explicit
/// empty-dump note keeps "nothing to dump" distinguishable from a stalled
/// or truncated print when auditing serial logs.
fn dump_kernel_stack_window(rsp: u64) {
    crate::serial_println!("[DEBUG] Stack dump from RSP:");
    let rsp_aligned = rsp & !7;
    let mut dumped = 0usize;
    for i in -8i64..24i64 {
        let addr = rsp_aligned.wrapping_add((i * 8) as u64);
        if addr >= 0xffff_8000_0000_0000 {
            let val = unsafe { *(addr as *const u64) };
            let marker = if addr == rsp { "=>" } else { "  " };
            crate::serial_println!("{} {:#018x}: {:#018x}", marker, addr, val);
            dumped += 1;
        }
    }
    if dumped == 0 {
        crate::serial_println!(
            "  (no kernel-space words; rsp={:#018x} is outside the kernel half)",
            rsp
        );
    }
}

/// Emit the terminal marker for an exception that reached the halt path,
/// then stop the CPU. The marker runs before `halt_loop` so a frozen VM is
/// distinguishable from a mid-dump stall when auditing serial logs.
fn fatal_halt(exception: &str, frame: &InterruptFrame) -> ! {
    crate::serial_println!(
        "[FATAL] unhandled {} origin={} — halting CPU",
        exception,
        if frame.cs & 3 == 3 { "user" } else { "kernel" }
    );
    halt_loop()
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
=======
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
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    crate::serial_println!("[EXCEPTION] #DE Division Error at RIP={:#018x}", frame.rip);
    crate::serial_println!("            This is fatal — halting.");
    halt_loop();
}

/// Debug Exception (#DB, vector 1)
pub extern "C" fn debug_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #DB Debug at RIP={:#018x}", frame.rip);
}

/// Non-Maskable Interrupt (NMI, vector 2)
pub extern "C" fn nmi_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] NMI at RIP={:#018x}", frame.rip);
    // NMI can indicate hardware failure — log but continue
}

/// Breakpoint (#BP, vector 3)
pub extern "C" fn breakpoint_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #BP Breakpoint at RIP={:#018x}", frame.rip);
    // Breakpoints are non-fatal — used for debugging
}

/// Overflow (#OF, vector 4)
pub extern "C" fn overflow_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #OF Overflow at RIP={:#018x}", frame.rip);
}

/// Bound Range Exceeded (#BR, vector 5)
pub extern "C" fn bound_range_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #BR Bound Range Exceeded at RIP={:#018x}",
        frame.rip
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Invalid Opcode (#UD, vector 6)
pub extern "C" fn invalid_opcode_handler(frame: &InterruptFrame) {
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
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

    dump_kernel_stack_window(frame.rsp);
    fatal_halt("invalid opcode", frame);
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
    halt_loop();
}

/// Invalid TSS (#TS, vector 10)
pub extern "C" fn invalid_tss_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #TS Invalid TSS at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Segment Not Present (#NP, vector 11)
pub extern "C" fn segment_not_present_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #NP Segment Not Present at RIP={:#018x}, selector={:#x}",
        frame.rip,
        frame.error_code
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Stack-Segment Fault (#SS, vector 12)
pub extern "C" fn stack_segment_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #SS Stack Fault at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Decide whether a kernel-mode #PF/#GP at `rip` on `cpu` redirects to the
/// in-flight usercopy recovery label. Only faults whose RIP lies inside the
/// armed [start, end) copy window redirect; anything else — including a
/// nested interrupt-handler fault while a copy is interrupted — takes the
/// normal kernel fault path.
fn usercopy_redirect_target(cpu: usize, rip: u64) -> Option<u64> {
    if cpu >= 4 {
        return None;
    }
    let cl = unsafe { &crate::arch::x86_64::syscall::CPU_LOCAL[cpu] };
    if cl.usercopy_recover_rip != 0
        && rip >= cl.usercopy_start_rip
        && rip < cl.usercopy_end_rip
    {
        Some(cl.usercopy_recover_rip)
    } else {
        None
    }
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
    if park_unhandled_user_thread(frame, 0) {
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

    dump_kernel_stack_window(frame.rsp);
    if frame.cs & 3 == 0 {
        crate::sched::scheduler::dump_fault_provenance();
    }
    fatal_halt("general protection fault", frame);
}

/// Page Fault (#PF, vector 14)
pub extern "C" fn page_fault_handler(frame: &InterruptFrame) {
    // Lane-06 IRQ-stack probe: a #PF taken while an IRQ handler is in
    // flight stays on the IRQ's stack — this sample charges the fault
    // path to that IRQ's budget (in_irq-gated; no-op on normal faults).
    #[cfg(feature = "lane06-irq-stack-probe")]
    crate::irq_probe::sample();
    // CR2 contains the faulting virtual address
    let faulting_address: u64;
    unsafe {
        core::arch::asm!("mov {}, cr2", out(reg) faulting_address, options(nomem, nostack));
    }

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
    if park_unhandled_user_thread(frame, faulting_address) {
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

    dump_kernel_stack_window(frame.rsp);
    if frame.cs & 3 == 0 {
        crate::sched::scheduler::dump_fault_provenance();
    }
    fatal_halt("page fault", frame);
}

/// x87 FPU Error (#MF, vector 16)
pub extern "C" fn x87_fpu_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #MF x87 FPU Error at RIP={:#018x}", frame.rip);
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Alignment Check (#AC, vector 17)
pub extern "C" fn alignment_check_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #AC Alignment Check at RIP={:#018x}, error={:#x}",
        frame.rip,
        frame.error_code
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Machine Check (#MC, vector 18)
pub extern "C" fn machine_check_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #MC Machine Check at RIP={:#018x}", frame.rip);
    crate::serial_println!("[FATAL] Machine Check — possible hardware failure. Halting.");
    halt_loop();
}

/// SIMD Floating-Point (#XM/#XF, vector 19)
pub extern "C" fn simd_fp_handler(frame: &InterruptFrame) {
    crate::serial_println!(
        "[EXCEPTION] #XM SIMD Floating-Point at RIP={:#018x}",
        frame.rip
    );
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
    halt_loop();
}

/// Virtualization Exception (#VE, vector 20)
pub extern "C" fn virtualization_handler(frame: &InterruptFrame) {
    crate::serial_println!("[EXCEPTION] #VE Virtualization at RIP={:#018x}", frame.rip);
    if handle_user_fault(frame, 0) {
        return;
    }
    if park_unhandled_user_thread(frame, 0) {
        return;
    }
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

fn handle_user_fault(frame: &InterruptFrame, fault_addr: u64) -> bool {
    // Only route exceptions originating from Ring 3
    if frame.cs & 3 != 3 {
        return false;
    }

    let current_idx = match crate::sched::scheduler::current_thread_idx() {
        Some(idx) => idx,
        None => return false,
    };

    // ADR-0005: the legacy fixed-slot-31 pager lookup is removed — nothing
    // ever placed a cap at slot 31 (init's pager endpoint lives at its own
    // CPTR), so the path was dead and its fixed slot collided with the
    // root-slot region (ROOT_POLICY_SLOT is 30). The per-TCB fault_handler
    // set via SYS_TCB_SET_FAULT_HANDLER is the single fault-routing
    // mechanism.
    let (fault_handler, sender_tid) =
        match crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| {
            tcb.fault_handler.clone().map(|cap| (cap, tcb.tid))
        })
        .flatten()
        {
            Some(handler) => handler,
            None => return false, // Process will be halted by default handler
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

    let msg = crate::ipc::message::MessageRegisters {
        info: crate::ipc::message::MessageInfo::new(frame.vector, 4),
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
    // L03-IPC: capture the popped peer so the report install can be
    // generation-gated — a lock-free pop→install window means the receiver
    // may have died or its slot turned over in between.
    let send_result = crate::cap::space::with_endpoint_mut(&fault_handler, |ep| {
        let result = ep.send(current_idx, msg, 0);
        (result, ep.take_last_delivered())
    });

    match send_result {
        Some((crate::ipc::endpoint::SendResult::Delivered {
            receiver_idx,
            delivered_msg,
        }, receiver)) => {
            let Some(receiver) = receiver else {
                return false;
            };
            if receiver.idx != receiver_idx {
                return false;
            }
            let stored = crate::sched::scheduler::with_tcb_mut(receiver_idx, |tcb| {
                if tcb.generation != receiver.generation
                    || tcb.state != crate::sched::tcb::ThreadState::BlockedOnReceive
                    || tcb.dying
                    || tcb.pending_ipc.is_some()
                {
                    return false;
                }
                // L03-IPC (stale-frame drop, fault arm): the popped
                // receiver's saved frame must still decode the receive
                // that queued it — a same-generation reply-waiter left
                // residually linked on this endpoint must not have a
                // fault report injected into its pending slot.
                let rax = if tcb.syscall_frame == 0 {
                    None
                } else {
                    Some(unsafe {
                        (*(tcb.syscall_frame as *const crate::syscall::SyscallFrame)).rax
                    })
                };
                if !crate::sched::placement::recv_wait_frame_live(
                    rax,
                    crate::syscall::abi::SYS_RECV,
                    crate::syscall::abi::SYS_REPLY_RECV,
                ) {
                    return false;
                }
                tcb.set_pending_ipc(crate::sched::tcb::PendingIpc {
                    sender_idx: current_idx,
                    sender_tid,
                    message: delivered_msg,
                    cap_slots: [0; 3],
                    cap_count: 0,
                });
                true
            });
            if stored != Some(true) {
                return false;
            }
            crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| {
                tcb.state = crate::sched::tcb::ThreadState::Faulted;
            });
            // L03-IPC (dequeue→wake sweep): the wake rides on the pop
            // receipt's generation and the just-installed pending delivery —
            // a slot recycled or re-blocked between `stored` and here is
            // never spuriously resumed.
            crate::sched::scheduler::unblock_thread_at(
                receiver_idx,
                Some(receiver.generation),
                |e| {
                    e.tcb.state == crate::sched::tcb::ThreadState::BlockedOnReceive
                        && e.tcb.pending_ipc.is_some()
                },
            );
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        Some((crate::ipc::endpoint::SendResult::Blocked, _)) => {
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        // L07: the fault-handler endpoint is latched server-dead — the
        // report can never be served; fall back to the default handler
        // rather than parking on a dead letter.
        Some((crate::ipc::endpoint::SendResult::PeerDead, _)) => false,
        None => false,
    }
}

/// Disposition for a fault `handle_user_fault` could not deliver: park only
/// when the CPU was executing ring 3 (`cs & 3 == 3`, pushed by the CPU on
/// every exception frame) AND a schedulable thread is current. Kernel-context
/// faults — and faults taken before/without a thread context — must never be
/// swallowed, so they stay `false` and the caller keeps its fatal path.
/// Kept as a pure predicate so `bringup-self-tests` can pin the boundary
/// without staging a real fault.
fn should_park_unhandled_fault(cs: u64, current_thread: Option<usize>) -> bool {
    cs & 3 == 3 && current_thread.is_some()
}

/// Lane-03 lifecycle hardening: a ring-3 exception that `handle_user_fault`
/// could not route — the TCB has no fault handler, or the installed handler
/// cap resolves dead (REV-01 stale/inert edge) — must not halt the machine.
/// The faulting thread is parked as `ThreadState::Faulted` with the same
/// snapshot shape the handler-delivery path records, so a supervisor holding
/// its TCB cap can still post-mortem it (SYS_TCB_FAULT_GET_SNAPSHOT),
/// restart/resume it (SYS_TCB_FAULT_REPLY), or reap it (SYS_TCB_DELETE).
///
/// Returns `false` (caller keeps its fatal path) for kernel-context faults;
/// `true` once the user thread is parked — `block_current` switched away and
/// the handler must return without halting. A parked thread resumed by a
/// fault-reply simply re-runs from the interrupt frame like any `Faulted`
/// thread.
fn park_unhandled_user_thread(frame: &InterruptFrame, fault_addr: u64) -> bool {
    if !should_park_unhandled_fault(frame.cs, crate::sched::scheduler::current_thread_idx()) {
        return false;
    }
    let current_idx = crate::sched::scheduler::current_thread_idx()
        .expect("park gate guarantees a current thread");
    let mut fault_tid = 0u64;
    let mut fault_name = [0u8; 32];
    let mut fault_name_len = 0usize;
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
        // LANE-09 "why did my program die": the park line also names the
        // parked thread — `tid` is the public handle SYS_TCB_STATE /
        // SYS_TCB_FAULT_GET_SNAPSHOT key on; the TCB debug name rides
        // alongside (spawned rows all carry "tcb-child" — honest, if not
        // unique; the row name resolves on the `tasks` side). Both are
        // copied out under the lock so the print never formats through
        // a &str borrowed from a mutex-guarded TCB.
        fault_tid = tcb.tid;
        fault_name_len = tcb.name_len.min(32);
        fault_name[..fault_name_len].copy_from_slice(&tcb.name[..fault_name_len]);
    });
    let fault_name_str =
        core::str::from_utf8(&fault_name[..fault_name_len]).unwrap_or("?");
    // LANE-09 "why did my program die": decode the cause BEFORE the
    // park — a #PF gets the error-bits + leaf-perms reason; other
    // vectors get the trap name. Same line shape, one serial print.
    if frame.vector == 14 {
        let cause = decode_user_pf_cause(frame, fault_addr);
        crate::serial_println!(
            "[FAULT] unhandled ring-3 #PF rip={:#x} fault_addr={:#x} rsp={:#x} err={:#x} reason={} — thread \"{}\" tid={} (idx={}) parked (Faulted)",
            frame.rip,
            fault_addr,
            frame.rsp,
            frame.error_code,
            cause,
            fault_name_str,
            fault_tid,
            current_idx
        );
    } else {
        crate::serial_println!(
            "[FAULT] unhandled ring-3 fault vector={} ({}) rip={:#x} fault_addr={:#x} — thread \"{}\" tid={} (idx={}) parked (Faulted)",
            frame.vector,
            crate::mm::pf_decode::vector_name(frame.vector),
            frame.rip,
            fault_addr,
            fault_name_str,
            fault_tid,
            current_idx
        );
    }
    crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
    true
}

/// LANE-09 #PF decode for the park path: fold the faulting VSpace's
/// leaf permissions (live CR3 — the parked thread's own address space)
/// for the fault page AND the page above it, then run the pure
/// classifier. The extra walk is what separates "write to a read-only
/// user page" from "touched a supervisor page", and the page-above
/// probe is the below-stack guard signature; both are read-only walks
/// through the direct map — no VMM lock, no page-table mutation, and
/// the classifier itself stays pure for the host tests.
fn decode_user_pf_cause(frame: &InterruptFrame, fault_addr: u64) -> &'static str {
    use crate::mm::pf_decode as pf;
    use crate::mm::vmm::{PageFlags, PageTableManager};

    let cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    // 0x000F_FFFF_FFFF_F000 = PTE phys-address mask (vmm.rs::PTE_ADDR_MASK,
    // private); the live CR3 IS the faulting thread's vspace root.
    let mgr = PageTableManager::new_for_process(crate::mm::address::PhysAddr::new(
        cr3 & 0x000F_FFFF_FFFF_F000,
    ));
    let to_leaf = |mask: Option<u64>| {
        mask.map(|m| pf::PfLeaf {
            user: m & PageFlags::USER.bits() != 0,
            writable: m & PageFlags::WRITABLE.bits() != 0,
            executable: m & PageFlags::NO_EXECUTE.bits() == 0,
        })
    };
    let leaf = to_leaf(mgr.effective_perms(crate::mm::address::VirtAddr::new(fault_addr)));
    // Guard-band signature: is the page ABOVE the fault page a live
    // user mapping? A downward stack underflow lands in the unmapped
    // band whose next page up is the stack floor.
    let above_va = (fault_addr & !0xFFFu64).wrapping_add(4096);
    let above = if above_va <= crate::mm::user_range::USER_CANONICAL_TOP {
        to_leaf(mgr.effective_perms(crate::mm::address::VirtAddr::new(above_va)))
    } else {
        None
    };
    pf::classify(frame.error_code, fault_addr, frame.rsp, leaf, above).as_str()
}

/// Deferred proof for the park gate: ring-3 fault + current thread parks;
/// kernel-cs or thread-less faults stay fatal (never swallowed).
#[cfg(feature = "bringup-self-tests")]
pub(crate) fn unhandled_fault_park_self_test() {
    // Ring-3 code segment (CS with RPL=3) + schedulable thread -> park.
    assert!(should_park_unhandled_fault(0x23, Some(4)));
    assert!(should_park_unhandled_fault(0x1b, Some(0)));
    // Ring-3 cs but no schedulable thread -> fatal (nothing to park).
    assert!(!should_park_unhandled_fault(0x23, None));
    // Kernel-context faults (RPL=0) stay fatal even with a current thread.
    assert!(!should_park_unhandled_fault(0x08, Some(4)));
    assert!(!should_park_unhandled_fault(0x10, None));
    crate::serial_println!(
        "[L3] unhandled-fault park gate: PASS (ring3+thread parks, kernel/threadless fatal)"
    );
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

/// Dump the kernel-half stack window around `rsp` (8 qwords before, 24 after).
///
/// Only kernel-half addresses (>= 0xffff_8000_0000_0000) are dereferenced: a
/// user-space `rsp` produces no data lines, which is expected — probing a
/// user stack in the interrupted context could fault again. The explicit
/// empty-dump note keeps "nothing to dump" distinguishable from a stalled
/// or truncated print when auditing serial logs.
fn dump_kernel_stack_window(rsp: u64) {
    crate::serial_println!("[DEBUG] Stack dump from RSP:");
    let rsp_aligned = rsp & !7;
    let mut dumped = 0usize;
    for i in -8i64..24i64 {
        let addr = rsp_aligned.wrapping_add((i * 8) as u64);
        if addr >= 0xffff_8000_0000_0000 {
            let val = unsafe { *(addr as *const u64) };
            let marker = if addr == rsp { "=>" } else { "  " };
            crate::serial_println!("{} {:#018x}: {:#018x}", marker, addr, val);
            dumped += 1;
        }
    }
    if dumped == 0 {
        crate::serial_println!(
            "  (no kernel-space words; rsp={:#018x} is outside the kernel half)",
            rsp
        );
    }
}

/// Emit the terminal marker for an exception that reached the halt path,
/// then stop the CPU. The marker runs before `halt_loop` so a frozen VM is
/// distinguishable from a mid-dump stall when auditing serial logs.
fn fatal_halt(exception: &str, frame: &InterruptFrame) -> ! {
    crate::serial_println!(
        "[FATAL] unhandled {} origin={} — halting CPU",
        exception,
        if frame.cs & 3 == 3 { "user" } else { "kernel" }
    );
    halt_loop()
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
>>>>>>> d6ea4abfa (lane09 r4: mem verb + user-#PF reason decode — live QEMU evidence, name/tid on park line)
