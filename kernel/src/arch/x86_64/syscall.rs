//! # System Call Interface
//!
//! Handles x86_64 `syscall`/`sysret` configuration and the low-level entry point.

use crate::sched::scheduler::THREADS;
use crate::sched::tcb::ThreadState;
use core::arch::asm;

// MSR registers
const IA32_EFER: u32 = 0xC000_0080;
const IA32_STAR: u32 = 0xC000_0081;
const IA32_LSTAR: u32 = 0xC000_0082;
const IA32_FMASK: u32 = 0xC000_0084;
const IA32_GS_BASE: u32 = 0xC000_0101;
const IA32_KERNEL_GS_BASE: u32 = 0xC000_0102;

/// Initialize system call MSRs for a specific core.
pub fn init_core(cpu_id: usize) {
    // Defensive: CPU_LOCAL has 4 entries; skip if out of range (matches
    // the guard in tss::init_core). Without the r02b-i1-logical-topology
    // feature, cpu_id may be a raw APIC ID > 3 on non-contiguous hardware.
    if cpu_id >= 4 {
        return;
    }
    unsafe {
        // Enable SCE (System Call Enable) in EFER
        let mut efer_low: u32;
        let mut efer_high: u32;
        asm!("rdmsr", in("ecx") IA32_EFER, out("eax") efer_low, out("edx") efer_high);
        efer_low |= 1; // Bit 0 is SCE
        asm!("wrmsr", in("ecx") IA32_EFER, in("eax") efer_low, in("edx") efer_high);

        // Configure STAR: CS/SS for user and kernel mode
        // AMD SYSRET does not force RPL=3 on SS. It just sets SS = STAR[63:48] + 8.
        // Therefore, STAR[63:48] MUST include RPL=3 so that SS ends up with RPL=3.
        let kernel_cs = 0x08u16; // KCode (index 1)
        let sysret_cs = 0x13u16; // UCode (0x20) - 16 = 0x10, but we MUST add RPL=3!
        let star_high: u32 = ((sysret_cs as u32) << 16) | (kernel_cs as u32);
        asm!("wrmsr", in("ecx") IA32_STAR, in("eax") 0, in("edx") star_high);

        // LSTAR: System call entry point
        let lstar = syscall_entry as *const () as usize as u64;
        asm!("wrmsr", in("ecx") IA32_LSTAR, in("eax") lstar as u32, in("edx") (lstar >> 32) as u64 as u32);

        // FMASK: flags cleared on SYSCALL entry.
        //  - IF (bit 9): interrupts disabled until the kernel stack is live.
        //  - DF (bit 10): ring 3 can set DF; the SysV ABI and the
        //    `rep movsb` usercopy windows require DF=0 in the kernel.
        //  - AC (bit 18): ring 3 can set AC with popf; without masking it a
        //    syscall would run with SMAP's user-access override open
        //    (Hark F-1b). SYSRET restores the user's RFLAGS from R11.
        let fmask: u32 = 0x200 | 0x400 | 0x4_0000;
        asm!("wrmsr", in("ecx") IA32_FMASK, in("eax") fmask, in("edx") 0);

        // GS_BASE & KERNEL_GS_BASE: Point to CPU_LOCAL[cpu_id] for stack switching
        let gs_base = &raw mut CPU_LOCAL[cpu_id] as usize as u64;
        asm!("wrmsr", in("ecx") IA32_GS_BASE, in("eax") gs_base as u32, in("edx") (gs_base >> 32) as u32);
        asm!("wrmsr", in("ecx") IA32_KERNEL_GS_BASE, in("eax") gs_base as u32, in("edx") (gs_base >> 32) as u32);
    }
}

/// Initialize system call MSRs on BSP.
pub fn init() {
    init_core(0);
    crate::serial_println!("[KERN] System call interface (syscall/sysret) configured");
}

/// System call entry point (trampoline).
///
/// Preserves registers, switches stack, and calls the Rust dispatcher.
#[unsafe(naked)]
pub unsafe extern "C" fn syscall_entry() {
    core::arch::naked_asm!(
        // Switch to kernel stack
        "swapgs",
        "mov gs:[0], rsp",       // Save user RSP into GS base struct
        "mov rsp, gs:[8]",       // Load kernel RSP from GS base struct

        // Push SyscallFrame
        "push rcx",              // User RIP
        "push r11",              // User RFLAGS
        "push gs:[0]",           // User RSP
        "push r15",
        "push r14",
        "push r13",
        "push r12",
        "push r10",
        "push r9",
        "push r8",
        "push rbp",
        "push rbx",
        "push rdi",
        "push rsi",
        "push rdx",
        "push rax",              // Syscall number

        // Check if fastpath candidate
        "cmp rax, 33",           // SYS_CALL
        "je 10f",
        "cmp rax, 34",           // SYS_REPLY_RECV
        "je 10f",
        "jmp 11f",               // Go to slowpath

        "10:",
        // Call fastpath lookup.
        // L13-10: reserve a gap below the SyscallFrame BEFORE the call.
        // try_fastpath_lookup publishes the blocked thread's mock
        // switch frame at frame_addr-56..=frame_addr-8 *while the callee
        // is still live*; with rsp at the frame base that region
        // overlapped the pushed return address (frame_addr-8) and the
        // top of the callee's own stack frame, so every publish-path
        // `ret` popped fastpath_resume_trampoline — ejecting the
        // *blocking* thread to user mode while q.current/kernel_rsp
        // already named the other thread (the cross-stack rip=0
        // mechanism lane07 observed) — and the six zero words trampled
        // live spill slots. With the gap the mock region is dead stack
        // for the whole call.
        "sub rsp, 0x40",           // reserve gap (keeps rsp 16-aligned)
        "lea rdi, [rsp + 0x40]",   // Pass SyscallFrame pointer
        "call {try_fastpath_lookup}",
        "add rsp, 0x40",           // reclaim gap; published mock survives

        "cmp rax, 1",
        "je 20f",                // Success! Switch context and return

        "11:",
        // Slow path: Dispatch to Rust
        "mov rdi, rsp",
        "call {dispatcher}",

        // Restore context from SyscallFrame
        "add rsp, 8",            // Skip RAX
        "pop rdx",
        "pop rsi",
        "pop rdi",
        "pop rbx",
        "pop rbp",
        "pop r8",
        "pop r9",
        "pop r10",
        "pop r12",
        "pop r13",
        "pop r14",
        "pop r15",

        "mov r11, [rsp + 8]",    // user RFLAGS
        "mov rcx, [rsp + 16]",   // user RIP
        "mov rsp, [rsp]",        // user RSP
        "swapgs",
        "sysretq",

        "20:",
        // Fastpath success!
        // L13-7: the mock switch_to frame below the SyscallFrame is now
        // published by try_fastpath_lookup itself (see
        // publish_fastpath_resume_frame) at the same instant it stores
        // switch_ctx.rsp, so no agent can observe the saved rsp pointing
        // at an unpopulated frame — the torn window between the Rust
        // store and the post-return asm write that produced a `ret` to
        // RIP=0 (lane07 storage profile) is eliminated structurally.
        // L13-10: the publication is only safe because the `10:` stub
        // reserved the 0x40 gap below the frame before calling Rust —
        // the mock region is dead stack while the callee executes.

        // Switch CR3 to target VSpace
        "mov rax, gs:[24]",      // Target CR3
        "mov cr3, rax",          // Switch CR3

        // Switch stack pointer to target thread's kernel stack frame
        "mov rsp, gs:[88]",      // rsp = target's SyscallFrame pointer

        // Restore target's callee-saved registers from its SyscallFrame
        "mov rbp, [rsp + 40]",
        "mov rbx, [rsp + 32]",
        "mov r12, [rsp + 72]",
        "mov r13, [rsp + 80]",
        "mov r14, [rsp + 88]",
        "mov r15, [rsp + 96]",

        // B5 (K-1, kernel->user info leak): R8/R9/R10 are not restored
        // from the target frame on this path, so they still hold whatever
        // try_fastpath_lookup's Rust code left in them (kernel scratch,
        // possibly kernel pointers). Give them the values the slowpath
        // receive/reply ABI defines for a fastpath-eligible message:
        //   R8  = "extra words present" flag -> 0 (fastpath is 1-word only),
        //   R9  = transferred cap count      -> 0 (fastpath refuses R9!=0),
        //   R10 = extra word count           -> 0 (fastpath refuses R10!=0).
        // Every other GPR is loaded below from the target frame, CPU_LOCAL
        // payload, or the SYSRET RIP/RFLAGS pair. Pinned by
        // tools/asm-syscall-clobber-check.py (KERNEL-SYSRET) and r01a-host
        // b5_sysret_scrub.
        "xor r8d, r8d",
        "xor r9d, r9d",
        "xor r10d, r10d",

        // Load payload registers from gs:
        "mov rax, gs:[56]",      // Target RAX
        "mov rsi, gs:[64]",      // Target RSI
        "mov rdi, gs:[72]",      // Target RDI
        "mov rdx, gs:[80]",      // Target RDX

        // Restore target's user state and switch stack to user stack
        "mov r11, [rsp + 112]",  // target user RFLAGS
        "mov rcx, [rsp + 120]",  // target user RIP
        "mov rsp, [rsp + 104]",  // target user RSP

        "swapgs",
        "sysretq",

        dispatcher = sym crate::syscall::dispatch,
        try_fastpath_lookup = sym try_fastpath_lookup,
    );
}

/// Struct placed at KERNEL_GS_BASE to handle stack switching.
#[repr(C)]
pub struct CpuLocal {
    pub user_rsp: u64,             // offset 0
    pub kernel_rsp: u64,           // offset 8
    pub usercopy_recover_rip: u64, // offset 16
    pub target_cr3: u64,           // offset 24
    pub target_rsp: u64,           // offset 32
    pub target_rip: u64,           // offset 40
    pub target_rflags: u64,        // offset 48
    pub target_rax: u64,           // offset 56
    pub target_rsi: u64,           // offset 64
    pub target_rdi: u64,           // offset 72
    pub target_rdx: u64,           // offset 80
    pub target_kframe: u64,        // offset 88
    pub usercopy_start_rip: u64,   // offset 96
    pub usercopy_end_rip: u64,     // offset 104
}

pub static mut CPU_LOCAL: [CpuLocal; 4] = [
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: 0,
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: 0,
        usercopy_end_rip: 0,
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: 0,
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: 0,
        usercopy_end_rip: 0,
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: 0,
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: 0,
        usercopy_end_rip: 0,
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: 0,
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: 0,
        usercopy_end_rip: 0,
    },
];

pub fn set_kernel_stack(rsp: u64) {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu >= 4 {
        return;
    }
    unsafe {
        CPU_LOCAL[cpu].kernel_rsp = rsp;
    }
}

/// L13-7: Publish the mock switch_to frame below a fastpath syscall
/// frame *before* `switch_ctx.rsp` is pointed at it.
///
/// A thread blocked by the IPC fastpath is later resumed through
/// `execute_switch` → `Context::switch_to`, which pops six callee-saved
/// words at `switch_ctx.rsp` and `ret`s on the seventh slot
/// (`rsp + 0x30`). Historically that seven-word frame was written by
/// `syscall_entry` asm *after* `try_fastpath_lookup` returned, while
/// `switch_ctx.rsp` was stored earlier inside Rust — a two-step
/// publication in different languages. If `switch_to` ever consumed the
/// saved rsp before the frame landed (the mechanism lane07 observed once
/// on the storage profile), `ret` pops a zero and the CPU fetches at
/// RIP=0 in ring 0 — `[FATAL] unhandled page fault origin=kernel
/// (rip=0, cs=0x8)` at `rsp = stack_top - 0x80`.
///
/// Publishing the payload here, immediately before the pointer store
/// that exposes it, makes the pair a single atomic step: any agent that
/// can read `switch_ctx.rsp` already sees a fully populated frame.
/// `frame_addr` is the live `SyscallFrame` base on the blocked thread's
/// own kernel stack; the seven words below it are exactly the region
/// `switch_to` will consume.
///
/// SAFETY (L13-10): the mock region `frame_addr-56..=frame_addr-8` must
/// be dead stack at call time — `syscall_entry`'s `10:` stub reserves a
/// 0x40 gap below the frame before `call` so the writes below cannot
/// hit the callee's live frame or the pushed return address.
unsafe fn publish_fastpath_resume_frame(frame_addr: u64) {
    let base = frame_addr as *mut u64;
    // Layout consumed by switch_to (pop order, lowest address first):
    //   +0x00 r15, +0x08 r14, +0x10 r13, +0x18 r12,
    //   +0x20 rbp, +0x28 rbx, +0x30 return address.
    unsafe {
        for i in 2usize..=7 {
            core::ptr::write_volatile(base.sub(i), 0);
        }
        core::ptr::write_volatile(
            base.sub(1),
            crate::arch::x86_64::context::fastpath_resume_trampoline as *const () as usize
                as u64,
        );
        // Release ordering: the payload writes above must be visible
        // before any store that could expose `switch_ctx.rsp` naming this
        // frame (relevant if a future SMP build ever lets another CPU
        // consume the context).
        core::sync::atomic::fence(core::sync::atomic::Ordering::Release);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn try_fastpath_lookup(frame: &mut crate::syscall::SyscallFrame) -> u64 {
    crate::sched::scheduler::clear_last_switched_out();
    let cpu = crate::mm::tlb::current_cpu_index();
    // Defensive: without r02b-i1-logical-topology, cpu may be a raw APIC
    // ID > 3. Fall back to slowpath instead of OOB-accessing CORE_QUEUES.
    if cpu >= 4 {
        return 0;
    }
    crate::mm::tlb::synchronize_current_vspace(cpu);
    let current_idx = match crate::sched::scheduler::current_thread_idx() {
        Some(idx) => idx,
        None => return 0,
    };

    // L13-11: same xstack-frame divergence check as the slowpath — a
    // fastpath frame pushed on a stale kernel_rsp lands off the current
    // thread's canonical stack_top-0x80 slot; the publish below would
    // then build a mock on the *wrong* stack and point switch_ctx.rsp
    // at it. Emit only on divergence so the fast path stays silent.
    {
        let (krsp, ktop) = crate::sched::scheduler::kernel_rsp_and_stack_top(current_idx);
        let frame_ptr = frame as *mut crate::syscall::SyscallFrame as u64;
        if frame_ptr != ktop.wrapping_sub(0x80) {
            crate::sched::scheduler::swtrace_record(
                7,
                cpu,
                -1,
                current_idx as i64,
                frame_ptr,
                krsp,
            );
        }
    }

    let mut current_thread_lock = THREADS[current_idx].lock();
    let current_entry = match current_thread_lock.as_mut() {
        Some(entry) => entry,
        None => return 0,
    };

    if current_entry.sched_ctx.remaining == 0 {
        return 0;
    }

    if frame.rax == 33 {
        // SYS_CALL
        if frame.r10 != 0 || frame.r9 != 0 {
            return 0; // fastpath doesn't support extra words/caps
        }

        let root_cnode = match current_entry.tcb.cspace_root.as_ref() {
            Some(cap) if cap.cap_type == crate::cap::capability::CapType::CNode => cap.object_ref,
            _ => return 0,
        };

        let mut cap_space = match crate::cap::space::CAP_SPACE.try_lock() {
            Some(lk) => lk,
            None => return 0,
        };
        let endpoint_cap = match cap_space.lookup_slot_cap(root_cnode, frame.rdi) {
            Some(cap)
                if cap.cap_type == crate::cap::capability::CapType::Endpoint
                    && cap.has_right(crate::cap::capability::CapRights::WRITE) =>
            {
                cap
            }
            _ => return 0,
        };

        let ep = match cap_space.endpoint_mut(endpoint_cap.object_ref) {
            Some(ep) => ep,
            None => return 0,
        };

        // C2-D5 (feature `pi-inheritance-order`): the receiver is selected
        // by effective priority (FIFO tie-break), not the FIFO head.
        #[cfg(feature = "pi-inheritance-order")]
        let receiver_idx = match ep.select_recv_ordered() {
            Some(idx) => idx,
            None => return 0,
        };
        #[cfg(not(feature = "pi-inheritance-order"))]
        let receiver_idx = match ep.recv_head() {
            Some(idx) => idx,
            None => return 0,
        };

        let mut receiver_lock = match THREADS[receiver_idx].try_lock() {
            Some(lk) => lk,
            None => return 0,
        };
        let receiver_entry = match receiver_lock.as_mut() {
            Some(entry) => entry,
            None => return 0,
        };

        if receiver_entry.tcb.is_migrating {
            return 0;
        }

        if receiver_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu {
            return 0;
        }

        if receiver_entry.tcb.state != ThreadState::BlockedOnReceive {
            return 0;
        }

        // IPC-RR: a receive wait the timer already judged dead
        // (`ipc_timed_out`, still BlockedOnReceive until the deferred purge
        // wakes it) is not a delivery target — the slowpath's pop gate
        // drops it and the purge completes its timeout.
        if receiver_entry.tcb.ipc_timed_out {
            return 0;
        }

        let rx_frame_addr = receiver_entry.tcb.syscall_frame;
        if rx_frame_addr == 0 {
            return 0;
        }
        let rx_frame = unsafe { &mut *(rx_frame_addr as *mut crate::syscall::SyscallFrame) };
        if rx_frame.rax != 34 {
            // SYS_REPLY_RECV
            return 0;
        }
        if rx_frame.r14 != 0 {
            // C3 (PLAN-PHASE9 9.2, found by the ipc_copyout fixture): this
            // fastpath delivers register-only and never writes the
            // receiver's out buffer. A REPLY_RECV server that requested one
            // must take the slowpath, which performs the vspace copyout and
            // its typed-error contract — never a silently-unwritten buffer.
            return 0;
        }

        let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
            Some(lk) => lk,
            None => return 0,
        };

        if ep
            .pop_recv_already_locked(receiver_idx, receiver_entry)
            .is_none()
        {
            return 0;
        }

        // C2-D3/D4 (feature `pi-inheritance`): the popped receiver is now the
        // endpoint's engaged counterpart — a queued send head donates to it.
        // try_lock only: current+receiver locks are already held, so a
        // contended head defers to the next donation event (bounded
        // staleness, D8).
        #[cfg(feature = "pi-inheritance")]
        if let Some(head_idx) = ep.send_head() {
            if head_idx != current_idx && head_idx != receiver_idx {
                if let Some(mut head_guard) = THREADS[head_idx].try_lock() {
                    if let Some(head_entry) = head_guard.as_mut() {
                        if !head_entry.tcb.dying {
                            let head_eff = head_entry.tcb.effective_priority;
                            head_entry.tcb.pi_donated_to = Some(receiver_idx);
                            receiver_entry.tcb.donated_by = crate::sched::pi::apply_offer(
                                receiver_entry.tcb.donated_by,
                                head_idx,
                                head_eff,
                            );
                            receiver_entry.tcb.effective_priority =
                                crate::sched::pi::recompute_effective(
                                    receiver_entry.tcb.priority,
                                    receiver_entry.tcb.donated_by,
                                );
                        }
                    }
                }
            }
        }

        // Fastpath success!
        // Save caller's context
        current_entry.tcb.context.rip = frame.user_rip;
        current_entry.tcb.context.rsp = frame.user_rsp;
        current_entry.tcb.context.rflags = frame.user_rflags;
        // SEC-15: park-entry hygiene -- drain wait-instance residue before
        // the reply wait is established (the caller is running, so any
        // blocked-link or pending-outcome field is dead residue).
        current_entry.tcb.begin_ipc_wait();
        current_entry.tcb.state = ThreadState::BlockedOnReceive;
        // LANE-09 r10: mirror the park so `top` does not show the caller
        // as still Running while it reply-waits on the fastpath.
        crate::syscall::publish_sched_row(current_idx, &current_entry.tcb);
        unsafe {
            crate::sched::scheduler::LAST_SWITCHED_OUT[cpu] = Some(current_idx);
        }
        // Lane-07 (reply-pin split): caller-side pin is `reply_server`
        // (the awaited server); receiver-side `reply_thread` is the owed
        // reply. A server that is itself mid-service (its own
        // `reply_thread` naming ITS caller) can now nested-CALL without
        // losing the obligation.
        current_entry.tcb.reply_server = Some(receiver_idx);
        receiver_entry.tcb.reply_thread = Some(current_idx);
        // C2-D3 (feature `pi-inheritance`): the caller now reply-waits on the
        // receiver — record the donation on the already-held entries. The
        // receiver is being made runnable, so it is never a mid-chain donor
        // at this instant.
        #[cfg(feature = "pi-inheritance")]
        {
            current_entry.tcb.pi_donated_to = Some(receiver_idx);
            let donor_eff = current_entry.tcb.effective_priority;
            receiver_entry.tcb.donated_by = crate::sched::pi::apply_offer(
                receiver_entry.tcb.donated_by,
                current_idx,
                donor_eff,
            );
            receiver_entry.tcb.effective_priority = crate::sched::pi::recompute_effective(
                receiver_entry.tcb.priority,
                receiver_entry.tcb.donated_by,
            );
        }

        let frame_addr = frame as *mut crate::syscall::SyscallFrame as u64;
        current_entry.tcb.syscall_frame = frame_addr;

        // Populate switch_ctx for slowpath resume — frame first, then
        // the pointer that exposes it (L13-7: single-step publication).
        unsafe { publish_fastpath_resume_frame(frame_addr) };
        current_entry.switch_ctx.rsp = frame_addr - 56;
        crate::sched::scheduler::swtrace_record(
            4,
            cpu,
            current_idx as i64,
            current_idx as i64,
            frame_addr - 56,
            crate::arch::x86_64::context::fastpath_resume_trampoline as *const () as u64,
        );

        receiver_entry.tcb.state = ThreadState::Running;
        receiver_entry.tcb.active_on_cpu = Some(cpu as u8);
        // IPC-RR: delivery committed under the receiver lock — its receive
        // deadline dies with the wait (the expiry scan only marks a
        // non-zero armed deadline under this lock). It resumes straight in
        // user mode, never through `take_ipc_timeout`.
        receiver_entry.tcb.ipc_deadline = 0;
        // LANE-09 r10: the fastpath is a real dispatch (this core is
        // switching to the receiver) — count it and stamp last-run so
        // `top` does not undercount call-heavy threads.
        receiver_entry.tcb.sched_dispatches =
            receiver_entry.tcb.sched_dispatches.saturating_add(1);
        receiver_entry.tcb.sched_last_run_tick = crate::arch::x86_64::timer::ticks();
        crate::syscall::publish_sched_row(receiver_idx, &receiver_entry.tcb);

        q.current = Some(receiver_idx);
        receiver_entry.sched_ctx.replenish(q.local_ticks);

        let sender_tid = current_entry.tcb.tid;

        let old_vspace = current_entry.tcb.vspace_root;
        let new_vspace = receiver_entry.tcb.vspace_root;
        if old_vspace != new_vspace {
            crate::mm::vmm::update_vspace_affinity(old_vspace, new_vspace, cpu as usize);
        }

        unsafe {
            // Update CPU_LOCAL and TSS with receiver's kernel stack top!
            let rx_kstack = receiver_entry.tcb.kernel_stack_top;
            CPU_LOCAL[cpu].kernel_rsp = rx_kstack;
            crate::arch::x86_64::tss::set_rsp0(rx_kstack);

            // C6: thread change without switch_to -> re-arm lazy-FPU trap.
            crate::arch::x86_64::context::set_ts();
            CPU_LOCAL[cpu].target_cr3 = receiver_entry.tcb.vspace_root.as_u64();
            CPU_LOCAL[cpu].target_rsp = rx_frame.user_rsp;
            CPU_LOCAL[cpu].target_rip = rx_frame.user_rip;
            CPU_LOCAL[cpu].target_rflags = rx_frame.user_rflags;
            CPU_LOCAL[cpu].target_rax = frame.rsi; // message word0
            CPU_LOCAL[cpu].target_rsi = sender_tid;
            CPU_LOCAL[cpu].target_rdi = endpoint_cap.badge;
            CPU_LOCAL[cpu].target_rdx = frame.rdx; // label
            CPU_LOCAL[cpu].target_kframe = rx_frame_addr;
        }

        crate::sched::scheduler::swtrace_record(
            1,
            cpu,
            current_idx as i64,
            receiver_idx as i64,
            rx_frame_addr,
            0,
        );

        // crate::serial_println!("[FASTPATH CALL] current_idx={} -> receiver_idx={}, rip={:#x}, rsp={:#x}, rax={:#x}",
        //     current_idx, receiver_idx, rx_frame.user_rip, rx_frame.user_rsp, frame.rsi);

        crate::mm::tlb::publish_pending_vspace(cpu, new_vspace);
        return 1;
    } else if frame.rax == 34 {
        // SYS_REPLY_RECV
        if frame.r10 != 0 || frame.r9 != 0 {
            return 0;
        }

        if frame.r14 != 0 {
            // C3 (PLAN-PHASE10 10.1): the chained delivery writes the next
            // client's message into CPU_LOCAL registers only — a REPLY_RECV
            // that requested a receive out-struct must take the slowpath,
            // which performs the vspace copyout and its typed-error
            // contract (the 9.2 CALL-arm gate, applied to the reply arm).
            return 0;
        }

        let reply_idx = match current_entry.tcb.reply_thread.take() {
            Some(idx) => idx,
            None => return 0,
        };

        let mut client_lock = match THREADS[reply_idx].try_lock() {
            Some(lk) => lk,
            None => {
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };
        let client_entry = match client_lock.as_mut() {
            Some(entry) => entry,
            None => {
                drop(client_lock);
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };

        if client_entry.tcb.is_migrating {
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }

        if client_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu {
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }

        if !crate::ipc::reply_wait::reply_may_commit(
            client_entry.tcb.state,
            client_entry.tcb.reply_server,
            current_idx,
            client_entry.tcb.ipc_timed_out,
        ) {
            // SEC-15: DEAD pairing -- the client left this reply wait
            // (timed out, re-paired, died) or was never paired to THIS
            // server. A bare `state == BlockedOnReceive` check would
            // deliver the reply to a QUEUED receive wait or a re-paired
            // caller.
            // IPC-LR: `ipc_timed_out` joins the gate (a timer-marked wait
            // awaiting its deferred wake is dead), and the pin is handed
            // BACK to the slowpath instead of being dropped here: the
            // fastpath bail-out used to leave `reply_thread` consumed, so
            // the slowpath took None and the server's reply vanished with
            // no failure reported. The slowpath re-runs the same gate,
            // drops the dead pin there (it is never re-published), and
            // fails the server's SYS_REPLY_RECV with the typed error.
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }

        // L03-IPC (reply_wait::belongs_to parity): the fastpath took the
        // server->client edge (current.reply_thread) but must also prove
        // the client->server edge still names this server — a stale
        // pairing leaves a client re-blocked in a *different* receive
        // wait that is also BlockedOnReceive; without this check the
        // reply would be injected into that wait's saved frame.
        if client_entry.tcb.reply_server != Some(current_idx) {
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }

        let tx_frame_addr = client_entry.tcb.syscall_frame;
        if tx_frame_addr == 0 {
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }
        let tx_frame = unsafe { &mut *(tx_frame_addr as *mut crate::syscall::SyscallFrame) };

        if tx_frame.rax != 33 && tx_frame.rsi != 0 {
            // C3 (PLAN-PHASE10 10.1): out-struct replies take the complete
            // slowpath, which performs the reply copyout with the 9.1 typed
            // SYS_ERR_IPC_COPYOUT contract. The fastpath is copyout-free by
            // construction — register-only for SYS_CALL clients and
            // no-out_ptr receivers alike.
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }

        current_entry.tcb.syscall_frame = frame as *mut crate::syscall::SyscallFrame as u64;

        // Try to pop next client
        let root_cnode = match current_entry.tcb.cspace_root.as_ref() {
            Some(cap) if cap.cap_type == crate::cap::capability::CapType::CNode => cap.object_ref,
            _ => {
                drop(client_lock);
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };

        let mut cap_space = match crate::cap::space::CAP_SPACE.try_lock() {
            Some(lk) => lk,
            None => {
                drop(client_lock);
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };
        let endpoint_cap = match cap_space.lookup_slot_cap(root_cnode, frame.rdi) {
            Some(cap)
                if cap.cap_type == crate::cap::capability::CapType::Endpoint
                    && cap.has_right(crate::cap::capability::CapRights::READ) =>
            {
                cap
            }
            _ => {
                drop(client_lock);
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };

        let ep = match cap_space.endpoint_mut(endpoint_cap.object_ref) {
            Some(ep) => ep,
            None => {
                drop(client_lock);
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };

        // C2-D5 (feature `pi-inheritance-order`): the next client is
        // selected by effective priority (FIFO tie-break), not the FIFO
        // head.
        let next_client_idx = match {
            #[cfg(feature = "pi-inheritance-order")]
            {
                ep.select_send_ordered()
            }
            #[cfg(not(feature = "pi-inheritance-order"))]
            {
                ep.send_head()
            }
        } {
            Some(idx) => idx,
            None => {
                let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
                    Some(lk) => lk,
                    None => {
                        drop(client_lock);
                        current_entry.tcb.reply_thread = Some(reply_idx);
                        return 0;
                    }
                };

                current_entry.tcb.context.rip = frame.user_rip;
                current_entry.tcb.context.rsp = frame.user_rsp;
                current_entry.tcb.context.rflags = frame.user_rflags;
                // SEC-15: park-entry hygiene on the fastpath too -- the
                // running server carries no live links, so this only ever
                // drains residue; a refused push_recv would park the
                // server in a linkless BlockedOnReceive (the wedge class).
                current_entry.tcb.begin_ipc_wait();
                current_entry.tcb.state = ThreadState::BlockedOnReceive;
                // LANE-09 r10: mirror the fastpath park so `top` does not
                // show the server as still Running while it reply-waits.
                crate::syscall::publish_sched_row(current_idx, &current_entry.tcb);
                unsafe {
                    crate::sched::scheduler::LAST_SWITCHED_OUT[cpu] = Some(current_idx);
                }

                // Populate switch_ctx for slowpath resume — frame first,
                // then the pointer that exposes it (L13-7).
                let frame_addr = frame as *mut crate::syscall::SyscallFrame as u64;
                current_entry.tcb.syscall_frame = frame_addr;
                unsafe { publish_fastpath_resume_frame(frame_addr) };
                current_entry.switch_ctx.rsp = frame_addr - 56;
                crate::sched::scheduler::swtrace_record(
                    4,
                    cpu,
                    current_idx as i64,
                    current_idx as i64,
                    frame_addr - 56,
                    crate::arch::x86_64::context::fastpath_resume_trampoline
                        as *const () as u64,
                );

                client_entry.tcb.state = ThreadState::Running;
                client_entry.tcb.active_on_cpu = Some(cpu as u8);
                // IPC-LR: reply committed under the client lock — disarm
                // the deadline so a stale heap event can never time out
                // this (or a later untimed) wait. The client resumes
                // straight in user mode here, never through
                // `take_ipc_timeout`, so no committed mark is left behind.
                client_entry.tcb.ipc_deadline = 0;
                // LANE-09 r10: reply fastpath dispatch — count and stamp.
                client_entry.tcb.sched_dispatches =
                    client_entry.tcb.sched_dispatches.saturating_add(1);
                client_entry.tcb.sched_last_run_tick =
                    crate::arch::x86_64::timer::ticks();
                crate::syscall::publish_sched_row(reply_idx, &client_entry.tcb);
                // C2-D3/D7 (feature `pi-inheritance`): the reply wait ended —
                // release the client's donation record on the server
                // (current). Both entries are already locked here.
                #[cfg(feature = "pi-inheritance")]
                {
                    client_entry.tcb.pi_donated_to = None;
                    current_entry.tcb.donated_by = crate::sched::pi::apply_release(
                        current_entry.tcb.donated_by,
                        reply_idx,
                    );
                    current_entry.tcb.effective_priority =
                        crate::sched::pi::recompute_effective(
                            current_entry.tcb.priority,
                            current_entry.tcb.donated_by,
                        );
                }

                q.current = Some(reply_idx);
                client_entry.sched_ctx.replenish(q.local_ticks);

                let old_vspace = current_entry.tcb.vspace_root;
                let new_vspace = client_entry.tcb.vspace_root;
                if old_vspace != new_vspace {
                    crate::mm::vmm::update_vspace_affinity(old_vspace, new_vspace, cpu as usize);
                }

                unsafe {
                    // Update CPU_LOCAL and TSS with client's kernel stack top!
                    let client_kstack = client_entry.tcb.kernel_stack_top;
                    CPU_LOCAL[cpu].kernel_rsp = client_kstack;
                    crate::arch::x86_64::tss::set_rsp0(client_kstack);

                    // C6: thread change without switch_to -> re-arm lazy-FPU trap.
                    crate::arch::x86_64::context::set_ts();
                    CPU_LOCAL[cpu].target_cr3 = client_entry.tcb.vspace_root.as_u64();
                    CPU_LOCAL[cpu].target_rsp = tx_frame.user_rsp;
                    CPU_LOCAL[cpu].target_rip = tx_frame.user_rip;
                    CPU_LOCAL[cpu].target_rflags = tx_frame.user_rflags;
                    CPU_LOCAL[cpu].target_rax = frame.rsi; // reply word0
                    CPU_LOCAL[cpu].target_rsi = 0;
                    CPU_LOCAL[cpu].target_rdi = 0;
                    CPU_LOCAL[cpu].target_rdx = frame.rdx; // reply label
                    CPU_LOCAL[cpu].target_kframe = tx_frame_addr;
                }

                crate::sched::scheduler::swtrace_record(
                    2,
                    cpu,
                    current_idx as i64,
                    reply_idx as i64,
                    tx_frame_addr,
                    0,
                );

                // Drop client_lock and current_thread_lock before push_recv to avoid self-deadlock!
                drop(client_lock);
                drop(current_thread_lock);

                ep.push_recv(current_idx);

                // crate::serial_println!("[FASTPATH REPLY] current_idx={} -> client_idx={}, rip={:#x}, rsp={:#x}, rax={:#x}",
                //     current_idx, reply_idx, tx_frame.user_rip, tx_frame.user_rsp, frame.rsi);

                crate::mm::tlb::publish_pending_vspace(cpu, new_vspace);
                return 1;
            }
        };

        let mut next_client_lock = match THREADS[next_client_idx].try_lock() {
            Some(lk) => lk,
            None => {
                drop(client_lock);
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };
        let next_client_entry = match next_client_lock.as_mut() {
            Some(entry) => entry,
            None => {
                drop(next_client_lock);
                drop(client_lock);
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };

        if next_client_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }

        let next_frame_addr = next_client_entry.tcb.syscall_frame;
        if next_frame_addr == 0 {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }
        let next_frame = unsafe { &mut *(next_frame_addr as *mut crate::syscall::SyscallFrame) };

        // L03-IPC (send-side stale-frame drop): the chained fastpath
        // delivers registers read straight off the queued client's saved
        // frame and unconditionally re-parks it as a reply-waiter on this
        // server. That contract is only valid for a queued SYS_CALL
        // client — a plain SYS_SEND waiter must be woken, not paired; a
        // Faulted fault-report sender is never a CALL client; and a
        // stale-frame / residual-link entry must be dropped, never
        // delivered or paired. All three defer to the slowpath, which
        // runs the same wait-identity gate (drop permanently, never
        // re-link, never mis-pair).
        if next_client_entry.tcb.state != ThreadState::BlockedOnSend
            || next_client_entry.tcb.active_on_cpu.is_some()
            || next_frame.rax != 33
        {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }

        let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
            Some(lk) => lk,
            None => {
                drop(next_client_lock);
                drop(client_lock);
                current_entry.tcb.reply_thread = Some(reply_idx);
                return 0;
            }
        };

        if ep
            .pop_send_already_locked(next_client_idx, next_client_entry)
            .is_none()
        {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.reply_thread = Some(reply_idx);
            return 0;
        }

        // Update old client's reply registers in its SyscallFrame
        tx_frame.rax = frame.rsi;
        tx_frame.rsi = 0;
        tx_frame.rdi = 0;
        tx_frame.rdx = frame.rdx;

        // Transition old client to Ready
        client_entry.tcb.state = ThreadState::Ready;
        client_entry.tcb.active_on_cpu = None;
        // IPC-LR: reply committed under the client lock — the deadline
        // dies with the wait (same commit rule as the slowpath).
        client_entry.tcb.ipc_deadline = 0;
        crate::sched::scheduler::swtrace_record(
            3,
            cpu,
            current_idx as i64,
            reply_idx as i64,
            client_entry.switch_ctx.rsp,
            0,
        );
        // C2-D3/D7 (feature `pi-inheritance`): the reply wait ended —
        // release the client's donation record on the server (current).
        // Both entries are already locked here.
        #[cfg(feature = "pi-inheritance")]
        {
            client_entry.tcb.pi_donated_to = None;
            current_entry.tcb.donated_by = crate::sched::pi::apply_release(
                current_entry.tcb.donated_by,
                reply_idx,
            );
            current_entry.tcb.effective_priority = crate::sched::pi::recompute_effective(
                current_entry.tcb.priority,
                current_entry.tcb.donated_by,
            );
        }
        let client_pri = client_entry.tcb.priority;
        drop(client_lock);
        crate::sched::scheduler::push_ready_back_inner(&mut q, client_pri as usize, reply_idx);

        // Next client becomes BlockedOnReceive (waiting for server reply).
        // SEC-15: pair via reply_wait::begin only while the slot still names
        // a LIVE send wait -- a Faulted park belongs to the supervisor and
        // must not be converted (its send was already consumed off the
        // queue); a timed-out waiter would be re-parked over a wait its
        // resume already abandoned.
        let next_paired = next_client_entry.tcb.state == ThreadState::BlockedOnSend
            && !next_client_entry.tcb.ipc_timed_out;
        if next_paired {
            crate::ipc::reply_wait::begin(
                &mut next_client_entry.tcb.state,
                &mut next_client_entry.tcb.reply_server,
                current_idx,
            );
            current_entry.tcb.reply_thread = Some(next_client_idx);
        }
        // C2-D3 (feature `pi-inheritance`): the next client now reply-waits
        // on the server — record the donation edge, then re-donate any new
        // send-queue head to the still-engaged counterpart (current).
        #[cfg(feature = "pi-inheritance")]
        if next_paired {
            next_client_entry.tcb.pi_donated_to = Some(current_idx);
            let donor_eff = next_client_entry.tcb.effective_priority;
            current_entry.tcb.donated_by = crate::sched::pi::apply_offer(
                current_entry.tcb.donated_by,
                next_client_idx,
                donor_eff,
            );
            current_entry.tcb.effective_priority = crate::sched::pi::recompute_effective(
                current_entry.tcb.priority,
                current_entry.tcb.donated_by,
            );
        }
        #[cfg(feature = "pi-inheritance")]
        if let Some(head_idx) = ep.send_head() {
            if head_idx != current_idx && head_idx != next_client_idx && head_idx != reply_idx {
                if let Some(mut head_guard) = THREADS[head_idx].try_lock() {
                    if let Some(head_entry) = head_guard.as_mut() {
                        if !head_entry.tcb.dying {
                            let head_eff = head_entry.tcb.effective_priority;
                            head_entry.tcb.pi_donated_to = Some(current_idx);
                            current_entry.tcb.donated_by = crate::sched::pi::apply_offer(
                                current_entry.tcb.donated_by,
                                head_idx,
                                head_eff,
                            );
                            current_entry.tcb.effective_priority =
                                crate::sched::pi::recompute_effective(
                                    current_entry.tcb.priority,
                                    current_entry.tcb.donated_by,
                                );
                        }
                    }
                }
            }
        }

        // Deliver new client's message to server
        // NO usercopy for server! It's registers-only!
        let next_tid = next_client_entry.tcb.tid;

        // Server stays Running. Since server is current thread, no kernel stack switch is needed.
        unsafe {
            CPU_LOCAL[cpu].target_cr3 = current_entry.tcb.vspace_root.as_u64();
            CPU_LOCAL[cpu].target_rsp = frame.user_rsp;
            CPU_LOCAL[cpu].target_rip = frame.user_rip;
            CPU_LOCAL[cpu].target_rflags = frame.user_rflags;
            CPU_LOCAL[cpu].target_rax = next_frame.rsi; // new client's word0
            CPU_LOCAL[cpu].target_rsi = next_tid;
            CPU_LOCAL[cpu].target_rdi = endpoint_cap.badge;
            CPU_LOCAL[cpu].target_rdx = next_frame.rdx; // new client's label
            CPU_LOCAL[cpu].target_kframe = frame as *mut crate::syscall::SyscallFrame as u64;
        }

        // crate::serial_println!("[FASTPATH CALL NEXT] current_idx={} stays running, next_client={} -> server, rip={:#x}, rsp={:#x}",
        //     current_idx, next_client_idx, frame.user_rip, frame.user_rsp);

        crate::mm::tlb::publish_pending_vspace(cpu, current_entry.tcb.vspace_root);
        return 1;
    }

    0
}
