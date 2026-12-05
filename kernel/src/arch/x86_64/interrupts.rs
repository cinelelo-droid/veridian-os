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

// --- F-ARCH-A2 (w25-arch-diag): bounded fault-path stack dump ---
//
/// Diagnostic stack walk bounded to provably-mapped bytes.
///
/// The only addresses a fault-path dump may dereference are the ones
/// sharing the live `InterruptFrame`'s own stack page: the CPU pushed
/// the frame there and the handler reads it, so that page is mapped by
/// construction. Any other `frame.rsp`-derived address -- including a
/// canonical higher-half one sitting in an unmapped hole -- is report-
/// only. The raw `*(addr as *const u64)` the old loop ran under a bare
/// `addr >= 0xffff_8000_0000_0000` numeric check was a #PF inside the
/// fault handler, i.e. a double fault with every diagnostic lost.
///
/// Residual risk class (accepted, documented): no exported helper
/// exposes the current kernel stack's full mapped bounds (KERNEL_STACKS
/// / CORE_IST_STACKS / CORE_KERNEL_STACKS are module-private), so the
/// bound is the frame's page rather than the whole stack -- a faulting
/// `rsp` near a page boundary yields a truncated dump, and an `rsp`
/// naming anything other than the handler's own stack page yields no
/// rows at all. Both lose diagnostics but never raise a second fault.
fn bounded_stack_dump(frame: &InterruptFrame) {
    // F-IRQ-7: exception-context diagnostics go through the lock-free
    // emergency path — every caller is a fatal exception handler, and a
    // locked print here deadlocks when the faulting context already
    // holds SERIAL (serial.rs:35 precedent).
    crate::serial::emergency_write_str("\n[DEBUG] Stack dump from RSP:\n");
    let frame_page = (frame as *const InterruptFrame as u64) & !0xfff;
    let rsp_aligned = frame.rsp & !7;
    for i in -8i64..24i64 {
        let addr = rsp_aligned.wrapping_add((i * 8) as u64);
        if addr >= 0xffff_8000_0000_0000 && (addr & !0xfff) == frame_page {
            // SAFETY: `addr` names a byte of the live InterruptFrame's own
            // stack page, which the CPU provably mapped pushing the frame.
            let val = unsafe { *(addr as *const u64) };
            let marker = if addr == frame.rsp { "=>" } else { "  " };
            crate::serial::emergency_write_str(marker);
            crate::serial::emergency_write_str(" 0x");
            crate::serial::emergency_write_hex(addr);
            crate::serial::emergency_write_str(": 0x");
            crate::serial::emergency_write_hex(val);
            crate::serial::emergency_write_str("\n");
        }
    }
}

// ─── Exception Handlers ─────────────────────────────────────────────────

/// Division Error (#DE, vector 0)
pub extern "C" fn divide_error_handler(frame: &InterruptFrame) {
    if handle_user_fault(frame, 0) {
        return;
    }
    // corr-w25-fix-irq-ipi-rev (F-IIRQ-REV-1): exception-context prints
    // ride the lock-free emergency path -- a fault raised while a
    // preempted locked print still holds the SERIAL mutex deadlocks on
    // re-entry with no record. Same idiom as the F-IRQ-7 #GP/#PF legs.
    crate::serial::emergency_write_str("\n[EXCEPTION] #DE Division Error rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n            This is fatal -- halting.\n");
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
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #DB Debug rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
}

/// Non-Maskable Interrupt (NMI, vector 2)
pub extern "C" fn nmi_handler(frame: &InterruptFrame) {
    // F-ARCH-A3 (w25-arch-diag): NMI lands on its IST stack and may
    // preempt a context holding the SERIAL mutex -- the locked print
    // path would deadlock mid-NMI, so the record
    // rides the lock-free emergency write end to end. The
    // `[EXCEPTION]` marker shape is kept verbatim so the TCG
    // exception_hit gate keeps counting a live NMI.
    crate::serial::emergency_write_str("\n[EXCEPTION] NMI rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
    // NMI can indicate hardware failure -- log but continue
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only -- NMI is hardware-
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
    // F-IIRQ-REV-1: lock-free emergency record (see #DE); the
    // `[EXCEPTION] #BP` marker stays verbatim for the TCG gate.
    crate::serial::emergency_write_str("\n[EXCEPTION] #BP Breakpoint rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
    // Breakpoints are non-fatal — used for debugging
}

/// Overflow (#OF, vector 4)
pub extern "C" fn overflow_handler(frame: &InterruptFrame) {
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #OF Overflow rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
    // #OF is not ring-3-raisable in long mode (`into` is #UD in 64-bit);
    // the non-fatal print+return is correct.
}

/// Bound Range Exceeded (#BR, vector 5)
pub extern "C" fn bound_range_handler(frame: &InterruptFrame) {
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #BR Bound Range Exceeded rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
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
    // F-IIRQ-REV-1: the register dump rides the lock-free emergency
    // path -- same flat idiom as the #GP/#PF legs; the boxed locked
    // dump deadlocked whenever #UD landed inside a
    // SERIAL hold (or nested inside one of these very prints).
    crate::serial::emergency_write_str("\n[EXCEPTION] #UD INVALID OPCODE rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" rsp=0x");
    crate::serial::emergency_write_hex(frame.rsp);
    crate::serial::emergency_write_str(" cs=0x");
    crate::serial::emergency_write_hex(frame.cs);
    crate::serial::emergency_write_str(" err=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str("\n rax=0x");
    crate::serial::emergency_write_hex(frame.rax);
    crate::serial::emergency_write_str(" rbx=0x");
    crate::serial::emergency_write_hex(frame.rbx);
    crate::serial::emergency_write_str(" rcx=0x");
    crate::serial::emergency_write_hex(frame.rcx);
    crate::serial::emergency_write_str(" rdx=0x");
    crate::serial::emergency_write_hex(frame.rdx);
    crate::serial::emergency_write_str(" rsi=0x");
    crate::serial::emergency_write_hex(frame.rsi);
    crate::serial::emergency_write_str(" rdi=0x");
    crate::serial::emergency_write_hex(frame.rdi);
    crate::serial::emergency_write_str("\n r8=0x");
    crate::serial::emergency_write_hex(frame.r8);
    crate::serial::emergency_write_str(" r9=0x");
    crate::serial::emergency_write_hex(frame.r9);
    crate::serial::emergency_write_str(" r10=0x");
    crate::serial::emergency_write_hex(frame.r10);
    crate::serial::emergency_write_str(" r11=0x");
    crate::serial::emergency_write_hex(frame.r11);
    crate::serial::emergency_write_str(" r12=0x");
    crate::serial::emergency_write_hex(frame.r12);
    crate::serial::emergency_write_str(" r13=0x");
    crate::serial::emergency_write_hex(frame.r13);
    crate::serial::emergency_write_str("\n r14=0x");
    crate::serial::emergency_write_hex(frame.r14);
    crate::serial::emergency_write_str(" r15=0x");
    crate::serial::emergency_write_hex(frame.r15);
    crate::serial::emergency_write_str("\n");

    bounded_stack_dump(frame);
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
        // SAFETY: `fninit` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("fninit", options(nomem, nostack));
        }
        return;
    }

    if let Some(current_idx) = current_thread {
        // fix-w25-sched-smp (F-SCHED-5): an exception context can never
        // spin on scheduler locks -- exceptions ignore IF, so a contended
        // acquisition parks this CPU inside #NM until the preempted
        // holder runs again (it cannot). A busy queue or TCB slot takes
        // the deferred-correct arm: fninit + return with `fpu_owner`
        // untouched, so the next #NM retries the switch.
        let Some(mut q) = crate::sched::scheduler::CORE_QUEUES[cpu_id].try_lock() else {
            // SAFETY: `fninit` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("fninit", options(nomem, nostack));
            }
            return;
        };
        let last_owner = q.fpu_owner;
        if last_owner != Some(current_idx) {
            // Save state of the last thread that used the FPU on this core
            if let Some(last_idx) = last_owner {
                let saved = crate::sched::scheduler::with_tcb_mut(last_idx, |tcb| {
                    // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
                    unsafe { crate::arch::x86_64::context::fpu_save(&mut tcb.fpu_state) };
                });
                if saved.is_none() {
                    // TCB slot contended: leave `fpu_owner` and retry on
                    // the next fault instead of spinning inside #NM.
                    // SAFETY: `fninit` -- privileged op; operands/options declare the effects.
                    unsafe {
                        core::arch::asm!("fninit", options(nomem, nostack));
                    }
                    return;
                }
            }

            // Restore or initialize state for the current thread
            let restored = crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| {
                if tcb.fpu_init {
                    // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
                    unsafe { crate::arch::x86_64::context::fpu_restore(&tcb.fpu_state) };
                } else {
                    // Reset FPU to default state
                    // SAFETY: `fninit` -- privileged op; operands/options declare the effects.
                    unsafe {
                        core::arch::asm!("fninit", options(nomem, nostack));

                        // Default MXCSR for SSE (mask all exceptions, round to nearest)
                        let default_mxcsr: u32 = 0x1F80;
                        core::arch::asm!("ldmxcsr [{}]", in(reg) &default_mxcsr);
                    }
                    tcb.fpu_init = true;
                }
            });
            if restored.is_none() {
                // SAFETY: `fninit` -- privileged op; operands/options declare the effects.
                unsafe {
                    core::arch::asm!("fninit", options(nomem, nostack));
                }
                return;
            }

            q.fpu_owner = Some(current_idx);
        }
    } else {
        // Thread-less execution (e.g. idle loop) touched FPU
        // SAFETY: `fninit` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("fninit", options(nomem, nostack));
        }
        if let Some(mut q) = crate::sched::scheduler::CORE_QUEUES[cpu_id].try_lock() {
            q.fpu_owner = None;
        }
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
    // F-ARCH-A3 (w25-arch-diag): the full frame record rides the same
    // lock-free path -- the locked box print that used to
    // follow deadlocked whenever #DF landed inside a serial critical
    // section, discarding every diagnostic after the preamble.
    crate::serial::emergency_write_str("[#DF] cs=0x");
    crate::serial::emergency_write_hex(frame.cs);
    crate::serial::emergency_write_str(" rflags=0x");
    crate::serial::emergency_write_hex(frame.rflags);
    crate::serial::emergency_write_str(" err=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    // The FATAL wedge marker rides the lock-free emit verbatim: the
    // TCG gate's FORBIDDEN list scans for it and the frozen census
    // counts it -- a live #DF must still light up both.
    crate::serial::emergency_write_str("\n[FATAL] Double Fault is unrecoverable -- halting\n");
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only door — #DF is a
    // compound exception delivered while dispatching a prior fault,
    // so the pushed frame's cs is already kernel; by the time we are
    // here, parking can't safely run (the fault delivery mechanism
    // itself faulted). halt_loop stands.
    halt_loop();
}

/// Invalid TSS (#TS, vector 10)
pub extern "C" fn invalid_tss_handler(frame: &InterruptFrame) {
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #TS Invalid TSS rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" error=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str("\n");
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
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #NP Segment Not Present rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" selector=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str("\n");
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
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #SS Stack Fault rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" error=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str("\n");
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
    use core::sync::atomic::Ordering;

    if cpu >= 4 {
        return None;
    }
    // SAFETY: `&raw` takes the address of the live static/table object only.
    // Every field read below is an atomic load on a UsercopyRecoveryCell —
    // remote CPUs publish the same bytes via GS-relative mov stores,
    // which are already atomic on x86_64; the atomic typing makes the
    // Rust side honest (F-PU-3, w25-ucv-aliasing).
    let locals = unsafe { &*(&raw const crate::arch::x86_64::syscall::CPU_LOCAL) };
    for cl in locals.iter() {
        // Publication contract: a CPU arms its slot by storing the bounds
        // [start_rip, end_rip) first and `recover_rip` LAST (release).
        // `recover_rip == 0` is the disarmed sentinel — a reader that
        // observes a nonzero recover_rip (acquire) provably observes the
        // bounds that were stored before it.
        let recover_rip = cl.usercopy_recover_rip.load(Ordering::Acquire);
        let start_rip = cl.usercopy_start_rip.load(Ordering::Acquire);
        let end_rip = cl.usercopy_end_rip.load(Ordering::Acquire);
        if recover_rip != 0 && rip >= start_rip && rip < end_rip {
            // F-VU-REV-5 (corr-w25-fix-vspace-ucv): seq-lock confirm --
            // the triple was assembled field-by-field under per-FIELD
            // atomicity (F-PU-3), so a disarm+rearm straddle can leave
            // bounds read from the old armed incarnation paired with a
            // recover rip republished for the new one. Re-load recover
            // (Acquire) after the bounds pair and discard the record
            // if it changed across the read pair: the release-order
            // publication stores bounds before recover, so a confirm
            // match proves the bounds belong to the same incarnation
            // the returned rip does. A mismatch skips this slot; the
            // next armed slot may still hold a valid window for the
            // migrated copy (F-ARCH-1-6).
            // F-CVU-REV-3 (corr-w25-corr-vu): the recover-only confirm
            // left one ABA open -- a same-function disarm+rearm
            // republishes the IDENTICAL triple, so bounds read inside
            // the (clear, rearm) gap could tear to (0,E) while recover
            // still re-confirmed R: a phantom [0,E) window admitting
            // any kernel rip < E. The confirm now re-loads the FULL
            // triple in publication order (bounds first, recover last
            // -- matching the arm sequence): every field must match
            // its first-read value. A torn observation then survives
            // only if the identical torn values re-publish inside the
            // confirm span -- i.e. the remote's complete
            // disarm(r->s->e)+arm(s->e->r) store sequence landing
            // between two adjacent reader loads, not the single
            // recover rewrite the old check admitted.
            if cl.usercopy_start_rip.load(Ordering::Acquire) != start_rip
                || cl.usercopy_end_rip.load(Ordering::Acquire) != end_rip
                || cl.usercopy_recover_rip.load(Ordering::Acquire) != recover_rip
            {
                continue;
            }
            return Some(recover_rip);
        }
    }
    None
}

/// B-011 deferred proof (#11C): the recovery redirect is scoped to the armed
/// copy window. Verifies the decision semantics without staging a real fault.
#[cfg(feature = "bringup-self-tests")]
pub fn usercopy_recovery_self_test() {
    use core::sync::atomic::Ordering;

    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu >= 4 {
        return;
    }
    // SAFETY: `CPU_LOCAL` is the per-CPU static table; the `cpu` bound above keeps the index in range.
    let (saved_r, saved_s, saved_e) = unsafe {
        let cl = &crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        (
            cl.usercopy_recover_rip.load(Ordering::Relaxed),
            cl.usercopy_start_rip.load(Ordering::Relaxed),
            cl.usercopy_end_rip.load(Ordering::Relaxed),
        )
    };
    // SAFETY: `CPU_LOCAL` is the per-CPU static table; the `cpu` bound above keeps the index in range.
    // Arm in the same publication order the copy routines use: bounds
    // first, recover_rip last (release) so a remote Acquire observer of
    // the sentinel sees the bounds.
    unsafe {
        let cl = &crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        cl.usercopy_start_rip.store(0x2000, Ordering::Relaxed);
        cl.usercopy_end_rip.store(0x3000, Ordering::Relaxed);
        cl.usercopy_recover_rip.store(0x1000, Ordering::Release);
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
    // SAFETY: `CPU_LOCAL` indexes the per-CPU static table; bounds on this path keep the index in range.
    unsafe {
        crate::arch::x86_64::syscall::CPU_LOCAL[cpu]
            .usercopy_recover_rip
            .store(0, Ordering::Relaxed)
    };
    assert_eq!(usercopy_redirect_target(cpu, 0x2800), None);
    // SAFETY: `CPU_LOCAL` indexes the per-CPU static table; bounds on this path keep the index in range.
    unsafe {
        let cl = &crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        cl.usercopy_start_rip.store(saved_s, Ordering::Relaxed);
        cl.usercopy_end_rip.store(saved_e, Ordering::Relaxed);
        cl.usercopy_recover_rip.store(saved_r, Ordering::Release);
    }
    // F-IIRQ-REV-1: the self-test mark rides the lock-free path too --
    // this fn runs at boot but shares the file's no-locked-print rule.
    crate::serial::emergency_write_str(
        "[B011] usercopy recovery window: PASS (outside no-redirect, inside redirect, half-open, disarmed)\n",
    );
}

/// General Protection Fault (#GP, vector 13)
///
/// `frame` is `&mut` (not `&`): the IDT asm stub pushes this frame onto a
/// stack location unique to this interrupt and hands it to us exactly
/// once via `interrupt_dispatch` — exclusive ownership is established at
/// that asm boundary, so the usercopy-recovery path may rewrite
/// `frame.rip` through real mutability instead of re-deriving a `*mut`
/// write handle from a live shared reference (F-PU-2, w25-ucv-aliasing).
pub extern "C" fn general_protection_handler(frame: &mut InterruptFrame) {
    // fix-w25-fault-entry (F-FE-5): recovery FIRST -- the armed
    // usercopy redirect must run before any serial diagnostic. A
    // `rep movsb` fault under an in-flight copy could otherwise
    // deadlock on the print lock while the recovery arm stands armed.
    // Intercept kernel GP faults inside the current CPU's armed
    // usercopy window and recover gracefully. Only redirect when the
    // faulting RIP is inside the [start, end) interval recorded by
    // the copy routine; otherwise a nested fault in another kernel
    // context would be misdirected to the usercopy recovery label.
    if frame.cs & 3 != 3 {
        if let Some(recover_rip) =
            usercopy_redirect_target(crate::mm::tlb::current_cpu_index(), frame.rip)
        {
            // corr-w25-fix-fault-entry-rev (F-FER-5): the recovered
            // class emits the same record the #PF twin emits -- a
            // lock-free EMERG line plus the recovered-fault counter
            // bump -- so an armed-window #GP is no longer invisible.
            crate::serial::emergency_write_str("\n[#GP-EMERG] rip=0x");
            crate::serial::emergency_write_hex(frame.rip);
            crate::serial::emergency_write_str(" err=0x");
            crate::serial::emergency_write_hex(frame.error_code);
            crate::serial::emergency_write_str(" rsp=0x");
            crate::serial::emergency_write_hex(frame.rsp);
            crate::serial::emergency_write_str(" -> recover_rip=0x");
            crate::serial::emergency_write_hex(recover_rip);
            crate::serial::emergency_write_str("\n");
            // Redirect by rewriting the faulting RIP through the &mut
            // frame handle owned since the dispatch boundary.
            frame.rip = recover_rip;
            crate::syscall::record_page_fault();
            return;
        }
    }

    // F-IRQ-7: print on every non-recovered #GP -- the recovered
    // usercopy class already returned through its own [#GP-EMERG]
    // record in the redirect arm above (F-FER-5). Still the lock-free
    // emergency path: a #GP raised inside a SERIAL hold would
    // re-lock the same mutex on the faulting stack and lose the CPU
    // with no record.
    crate::serial::emergency_write_str("\n[#GP DEBUG] rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" cs=0x");
    crate::serial::emergency_write_hex(frame.cs);
    crate::serial::emergency_write_str(" err=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str(" rsp=0x");
    crate::serial::emergency_write_hex(frame.rsp);
    crate::serial::emergency_write_str("\n");
    if handle_user_fault(frame, 0) {
        return;
    }
    // F-IRQ-7: the fatal dump is exception context too — same
    // lock-free path (a locked print here can deadlock mid-fault).
    crate::serial::emergency_write_str("\n[EXCEPTION] #GP rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" rsp=0x");
    crate::serial::emergency_write_hex(frame.rsp);
    crate::serial::emergency_write_str(" cs=0x");
    crate::serial::emergency_write_hex(frame.cs);
    crate::serial::emergency_write_str(" err=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str(" rax=0x");
    crate::serial::emergency_write_hex(frame.rax);
    crate::serial::emergency_write_str(" rbx=0x");
    crate::serial::emergency_write_hex(frame.rbx);
    crate::serial::emergency_write_str(" rcx=0x");
    crate::serial::emergency_write_hex(frame.rcx);
    crate::serial::emergency_write_str(" rdx=0x");
    crate::serial::emergency_write_hex(frame.rdx);
    crate::serial::emergency_write_str("\n[FATAL] General Protection Fault is unrecoverable -- halting\n");

    // F-ARCH-A2 (w25-arch-diag): the dump walks only bytes sharing the
    // live InterruptFrame's own stack page -- an unbounded rsp-derived
    // deref was a #PF inside #GP, i.e. a double fault.
    bounded_stack_dump(frame);

    halt_loop();
}

/// Page Fault (#PF, vector 14)
///
/// `frame` is `&mut` for the same dispatch contract as
/// `general_protection_handler` (F-PU-2, w25-ucv-aliasing).
pub extern "C" fn page_fault_handler(frame: &mut InterruptFrame) {
    // CR2 contains the faulting virtual address
    let faulting_address: u64;
    // SAFETY: `mov {}, cr2` -- privileged op; operands/options declare the effects.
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

    // fix-w25-fault-entry (F-FE-5): recovery FIRST -- the armed
    // usercopy redirect must be consulted before the diagnostic
    // block: a `rep movsb` fault taken through the print path could
    // deadlock on the serial lock while the copy's own recovery arm
    // stands ready. Only redirect when the faulting RIP is in the
    // [start, end) window the copy armed; the same misdirection guard
    // as before -- (a nested handler's unrelated kernel #PF must not
    // ride the recovery label).
    if frame.cs & 3 != 3 {
        if let Some(recover_rip) =
            usercopy_redirect_target(crate::mm::tlb::current_cpu_index(), frame.rip)
        {
            // Redirect by rewriting the faulting RIP through the &mut
            // frame handle owned since the dispatch boundary.
            frame.rip = recover_rip;
            crate::syscall::record_page_fault();
            return;
        }
    }

    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    crate::sched::scheduler::r01e_note_page_fault(frame, faulting_address);

    // F-IRQ-7: unconditional print to catch ALL page faults — the same
    // lock-free emergency path as the [#PF-EMERG] record above; the
    // locked print could deadlock a #PF raised inside a SERIAL hold.
    crate::serial::emergency_write_str("\n[#PF DEBUG] addr=0x");
    crate::serial::emergency_write_hex(faulting_address);
    crate::serial::emergency_write_str(" rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" cs=0x");
    crate::serial::emergency_write_hex(frame.cs);
    crate::serial::emergency_write_str(" err=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str(" rsp=0x");
    crate::serial::emergency_write_hex(frame.rsp);
    crate::serial::emergency_write_str("\n");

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
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3_val, options(nomem, nostack));
    }

    // F-IRQ-7: lock-free fatal dump (same serial-hold deadlock class).
    crate::serial::emergency_write_str("\n[EXCEPTION] #PF addr=0x");
    crate::serial::emergency_write_hex(faulting_address);
    crate::serial::emergency_write_str(" rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" cr3=0x");
    crate::serial::emergency_write_hex(cr3_val);
    crate::serial::emergency_write_str(" rsp=0x");
    crate::serial::emergency_write_hex(frame.rsp);
    crate::serial::emergency_write_str(" err=");
    crate::serial::emergency_write_str(present);
    crate::serial::emergency_write_str(" ");
    crate::serial::emergency_write_str(write);
    crate::serial::emergency_write_str(" ");
    crate::serial::emergency_write_str(user);
    crate::serial::emergency_write_str(rsvd);
    crate::serial::emergency_write_str(ifetch);
    crate::serial::emergency_write_str("\n[FATAL] Page Fault is unrecoverable -- halting\n");

    // F-ARCH-A2 (w25-arch-diag): same bounded walk -- an unbounded
    // rsp-derived deref here is a second #PF, i.e. a double fault.
    bounded_stack_dump(frame);

    halt_loop();
}

/// x87 FPU Error (#MF, vector 16)
pub extern "C" fn x87_fpu_handler(frame: &InterruptFrame) {
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #MF x87 FPU Error rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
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
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #AC Alignment Check rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(" error=0x");
    crate::serial::emergency_write_hex(frame.error_code);
    crate::serial::emergency_write_str("\n");
    halt_loop();
}

/// Machine Check (#MC, vector 18)
pub extern "C" fn machine_check_handler(frame: &InterruptFrame) {
    // F-ARCH-A3 (w25-arch-diag): #MC is IST-delivered like NMI/#DF --
    // it may preempt a serial-print critical section, so the record is
    // lock-free only; a locked print here would deadlock with no record.
    crate::serial::emergency_write_str("\n[EXCEPTION] #MC Machine Check rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    // The FATAL wedge marker stays verbatim too -- same
    // census/FORBIDDEN contract as the #DF marker above.
    crate::serial::emergency_write_str(
        "\n[FATAL] Machine Check -- possible hardware failure, halting\n",
    );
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
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #XM SIMD Floating-Point rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
    halt_loop();
}

/// Virtualization Exception (#VE, vector 20)
pub extern "C" fn virtualization_handler(frame: &InterruptFrame) {
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[EXCEPTION] #VE Virtualization rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
    // F-ARCH-REV-1-1 (arch-r1-corr): kernel-only — #VE is produced by
    // VT-x machinery (EPT violations exit to the VMM, not the host IDT);
    // native ring-3 cannot raise it.
    halt_loop();
}

/// Default handler for unregistered/reserved interrupt vectors.
pub extern "C" fn unhandled_interrupt(frame: &InterruptFrame) {
    // F-IIRQ-REV-1: lock-free emergency record (see #DE).
    crate::serial::emergency_write_str("\n[INT] Unhandled interrupt vector ");
    crate::serial::emergency_write_dec(frame.vector);
    crate::serial::emergency_write_str(" at RIP=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str("\n");
    // fix-w25-fault-entry (F-FE-6): fail-CLOSED for architected
    // vectors (0-31). The IDT wires stubs for every vector, so a
    // delivery here is a reserved-vector (21-31) or unwired exception
    // delivery -- printing and returning resumes the faulting RIP and
    // livelocks on the same delivery. Halt like the wired doors.
    // Vectors 32+ are IRQ space: a stray line is benign -- EOI was
    // already issued and the print is the record.
    if frame.vector < 32 {
        halt_loop();
    }
}

// ─── Userland Exception Routing ──────────────────────────────────────────

/// Park the faulting ring-3 thread on `ThreadState::Faulted` and report
/// the exception handled. The door every ring-3-raised vector takes when
/// no forward can run: no registered handler, a registered-but-dead
/// handler cap (F-ARCH-REV-1-3), or a forward the endpoint queued.
fn park_faulted(current_idx: usize, frame: &InterruptFrame, why: &'static str) -> bool {
    // F-IIRQ-REV-1: the park record is exception context -- lock-free
    // emergency write (see #DE); the `[USERFAULT]` marker is verbatim.
    crate::serial::emergency_write_str("\n[USERFAULT] ring-3 fault, ");
    crate::serial::emergency_write_str(why);
    crate::serial::emergency_write_str(" -- parking thread ");
    crate::serial::emergency_write_dec(current_idx as u64);
    crate::serial::emergency_write_str(" as Faulted (vector=");
    crate::serial::emergency_write_dec(frame.vector);
    crate::serial::emergency_write_str(" rip=0x");
    crate::serial::emergency_write_hex(frame.rip);
    crate::serial::emergency_write_str(")\n");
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

    // ADR-0005: the legacy fixed-slot-31 pager lookup is removed — nothing
    // ever placed a cap at slot 31 (init's pager endpoint lives at its own
    // CPTR), so the path was dead and its fixed slot collided with the
    // root-slot region (ROOT_POLICY_SLOT is 30). The per-TCB fault_handler
    // set via SYS_TCB_SET_FAULT_HANDLER is the single fault-routing
    // mechanism.
    let fault_handler =
<<<<<<< HEAD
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
    // fix-w25-fault-entry (F-FE-1/F-FE-2): the fault door — a
    // persistent endpoint-side record when no receiver is parked, so
    // the faulting thread never joins the send queue and the
    // insert-then-withdraw node-steal window cannot exist.
    // corr-w25-fix-fault-entry-rev (F-FER-3): the popped peer rides
    // back inside the SAME CAP_SPACE hold that delivered it. A second
    // hold gave a racing send-side call a window to clear or rewrite
    // `last_delivered`; commit_pending_ipc's generation re-verify
    // then refused the peer that was really ours and wedged the
    // already-popped receiver BlockedOnReceive off-queue. The
    // ordinary send doors get the same one-hold atomicity inside
    // `ipc_endpoint_send_window_checked`.
    let send_result = crate::cap::space::with_endpoint_mut(&fault_handler, |ep| {
        let result = ep.send_fault(current_idx, msg, 0);
        let peer = ep.take_last_delivered();
        (result, peer)
    });

    match send_result {
        Some((
            crate::ipc::endpoint::SendResult::Delivered {
                receiver_idx,
                delivered_msg,
            },
            peer,
        )) => {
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
            // SYS_TCB_FAULT_REPLY). The peer itself rode back on the
            // fused F-FER-3 hold above.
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
                    .then_some(p.generation)
                })
                .flatten();
            if let Some(generation) = committed {
                // w25-ipc-signal-wake (F-IE-1): the wake revalidates
                // the incarnation the commit just proved -- a slot
                // recycled between commit and wake drops the stale
                // Ready flip.
                crate::sched::scheduler::unblock_thread_if_generation(receiver_idx, generation);
            }
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        Some((crate::ipc::endpoint::SendResult::FaultRecorded, _)) => {
            // fix-w25-fault-entry (F-FE-1/F-FE-2): no receiver was
            // parked — the notification is recorded on the endpoint's
            // `pending_fault` slot and the next receive arm consumes
            // it. The faulting thread never entered the queue, so
            // there is nothing to withdraw: park Faulted directly.
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        // IPC-FASE2: `send_fault` reports only Delivered or
        // FaultRecorded — a queued/poll shape is a broken invariant.
        Some((crate::ipc::endpoint::SendResult::WouldBlock, _))
        | Some((crate::ipc::endpoint::SendResult::Blocked, _)) => {
            unreachable!("fault send reported a queued/poll result")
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
    // SAFETY: `pushfq` -- privileged op; operands/options declare the effects.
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
        // SAFETY: `cli` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
        }
    }
    let result = f();
    if was_enabled {
        // SAFETY: `sti` -- privileged op; operands/options declare the effects.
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
        // SAFETY: `cli; hlt` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}
=======
        match crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| tcb.fault_handler.clone())
            .flatten()
        {
            Some(cap) => cap,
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

    let send_result = crate::cap::space::with_endpoint_mut(fault_handler.object_ref, |ep| {
        ep.send(current_idx, msg, 0)
    });

    match send_result {
        Some(crate::ipc::endpoint::SendResult::Delivered {
            receiver_idx,
            receiver_generation,
            delivered_msg,
        }) => {
            let sender_generation = crate::sched::scheduler::with_tcb_mut(current_idx, |tcb| {
                tcb.generation
            })
            .unwrap_or(0);
            let stored = crate::sched::scheduler::with_tcb_mut(receiver_idx, |tcb| {
                if tcb.generation != receiver_generation
                    || !tcb.state.accepts_wake()
                    || tcb.dying
                {
                    return false;
                }
                tcb.pending_ipc = Some(crate::sched::tcb::PendingIpc {
                    sender_idx: current_idx,
                    sender_generation,
                    message: delivered_msg,
                    cap_slots: [0; 3],
                    cap_count: 0,
                });
                true
            })
            .unwrap_or(false);
            if stored {
                crate::sched::scheduler::unblock_thread_exact(receiver_idx, receiver_generation);
            }
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        Some(crate::ipc::endpoint::SendResult::Blocked) => {
            crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);
            true
        }
        None => false,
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
>>>>>>> origin/solo-integration
