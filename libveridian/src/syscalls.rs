//! Syscall ABI and Wrappers for VeridianOS Userland

use crate::types::*;
use veridian_shared::syscall_abi::*;

/// Raw syscall invocation.
#[inline(always)]
pub unsafe fn syscall(num: u64, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") 0u64 => _,
            // F-22-10 (22.4d): zero the extended/reserved inputs so a
            // caller can never leak stale register values across the
            // boundary; drop `preserves_flags` (the kernel does not
            // guarantee flag preservation — conservative hygiene).
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// Extended syscall with 7-argument ABI (R9 + R12 carry extended args).
#[inline(always)]
pub unsafe fn syscall7(
    num: u64,
    arg1: u64,
    arg2: u64,
    arg3: u64,
    arg4: u64,
    arg5: u64,
    arg6: u64,
    arg7: u64,
) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") num => ret,
            inout("rdi") arg1 => _,
            inout("rsi") arg2 => _,
            inout("rdx") arg3 => _,
            inout("r10") arg4 => _,
            inout("r8") arg5 => _,
            inout("r9") arg6 => _,
            inout("r12") arg7 => _,
            // F-22-10 (22.4d): zero the remaining extended/reserved
            // inputs; drop `preserves_flags` (conservative hygiene).
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// Decode `msg.cap_transfer` into the flat `cptrs` array the kernel
/// ABI takes on the IPC send legs (`[u64; N]` CPtr slot indices, not
/// `Option<Capability>` structs). A `None` slot inside the declared
/// `extra_caps` window would decay to cptr 0 —
/// `BOOTSTRAP_ROOT_SELF_SLOT` — and the kernel's `resolve_send_caps`
/// cannot distinguish intended-cptr-0 from a None-hole, so it would
/// hand the receiver the sender's own root CNode cap, `CapRights::ALL`
/// incl. GRANT, deposited verbatim on the send leg (F-INIT-1-1). A
/// `None` in the window means the caller lied about its declared
/// transfer; the leg refuses pre-syscall — every encoder surfaces the
/// refusal through its own error convention (`u64::MAX` /
/// `CALL_ERROR` / the zeroed `RecvOutput`). Returns `true` when the
/// declared window decodes clean.
pub fn decode_cap_transfer_window(msg: &MessageRegisters, cptrs: &mut [u64; 3]) -> bool {
    for i in 0..msg.info.extra_caps.min(3) {
        match msg.cap_transfer[i] {
            Some(ref cap) => cptrs[i] = cap.object_ref,
            None => return false,
        }
    }
    true
}

/// IPC-FASE5: the published scheduler clock — `TelemetryData.sched_now_us`,
/// byte offset 72 of the RO telemetry page (`0x7FFF_FF00_0000`, mapped
/// into every spawned domain's vspace by the loader). Monotonic µs; every
/// R15 IPC deadline is an absolute instant on this clock (0 = forever).
/// Volatile read, never a syscall — same shape as `u40_ticks`'s cpu_ticks
/// read in the shell.
#[inline(always)]
pub fn sched_now_us() -> u64 {
    unsafe { core::ptr::read_volatile(0x7FFF_FF00_0048u64 as *const u64) }
}

/// IPC-FASE5: the absolute R15 instant `budget_us` µs from now on the
/// published scheduler clock — the operand for a bounded IPC wait. Derive
/// it ONCE outside a retry loop to bound the whole loop (re-derived per
/// retry is the skew IPC-FASE5 exists to kill).
///
/// corr-e2e-vfs (F-E2E-VFS-3): a zero budget is the UNARMED contract —
/// pre-fase5 callers passed 0 to block on the reply forever (the D3
/// NEXT pull loops). Once R15 became an absolute instant, `now + 0`
/// armed a born-expired deadline instead: every unarmed-intent pull
/// lapsed on entry and no stream word ever landed. Map 0 back to the
/// R15=0 (unbounded) operand; positive budgets are unchanged.
#[inline(always)]
pub fn ipc_deadline_after(budget_us: u64) -> u64 {
    // F-E2E-SVC-1: zero budget stays the ABI's unarmed r15=0
    // sentinel (independently healed as F-E2E-VFS-3 in e2e-vfs-storage).
    if budget_us == 0 {
        0
    } else {
        sched_now_us().saturating_add(budget_us)
    }
}

/// Send an IPC message to an endpoint.
///
/// Returns the row-1 result verbatim: `0` when the message delivered
/// (or the send committed after a block); on wake the kernel surfaces
/// the frozen wake/copyout codes here unmodified (`u64::MAX` refusal,
/// `SYS_ERR_IPC_TIMEOUT`, `SYS_ERR_OBJECT_DESTROYED`, the post-commit
/// copyout code). Callers that never needed the code keep compiling —
/// the IPC class returns raw `u64` like `ipc_receive`/`ipc_reply_recv`.
#[inline(always)]
pub fn ipc_send(endpoint: u64, msg: &MessageRegisters) -> u64 {
    let extra_count = msg.info.length.saturating_sub(1) as u64;
    let extra_ptr = if extra_count > 0 {
        msg.words[1..].as_ptr() as u64
    } else {
        0
    };
    let extra_caps = msg.info.extra_caps as u64;
    // Kernel ABI: R12 points at [u64; N] CPtrs, not Option<Capability>
    // structs (same extraction as ipc_call).
    let mut cptrs = [0u64; 3];
    if !decode_cap_transfer_window(msg, &mut cptrs) {
        return u64::MAX;
    }
    let cptrs_ptr = if extra_caps > 0 {
        cptrs.as_ptr() as u64
    } else {
        0
    };
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SEND => ret,
            inout("rdi") endpoint => _,
            inout("rsi") msg.words[0] => _,
            inout("rdx") msg.info.label => _,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inout("r9") extra_caps => _,
            inout("r12") cptrs_ptr => _,
            inout("r15") 0u64 => _, // C1: block forever — never arm a deadline from stale user r15
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

/// Receive an IPC message from an endpoint.
#[inline(always)]
pub fn ipc_receive(endpoint: u64, out: &mut RecvOutput) -> u64 {
    let mut word0: u64;
    let mut _badge: u64;
    let mut _sender_tid: u64;
    let mut _label: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => word0,
            inout("rdi") endpoint => _badge,
            inout("rsi") 0u64 => _sender_tid,
            inout("rdx") 0u64 => _label,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") 0u64 => _, // C1: block forever — never arm a deadline from stale user r15
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    out.words[0] = word0;
    word0
}

/// Send a message and immediately wait for a reply (Call).
#[inline(always)]
// F-22-2 (22.4e): `window` is vestigial — the receive-window ABI input
// (CALL R13 / REPLY_RECV R8 / RECV RDX) is reserved and ignored by the
// kernel (pass 0). The parameter is kept for API compatibility.
pub fn ipc_call(endpoint: u64, msg: &MessageRegisters, out: &mut RecvOutput, _window: u64) {
    let extra_count = msg.info.length.saturating_sub(1) as u64;
    let extra_ptr = if extra_count > 0 {
        msg.words[1..].as_ptr() as u64
    } else {
        0
    };
    let mut word0: u64;
    let mut out_cap_slots_ptr: u64;
    let extra_caps = msg.info.extra_caps as u64;

    // Extract CPtr slot indices from cap_transfer into a flat u64 array.
    // The kernel's resolve_send_caps expects a pointer to [u64; N] of CPtrs,
    // not the full Option<Capability> structs.
    let mut cptrs = [0u64; 3];
    if !decode_cap_transfer_window(msg, &mut cptrs) {
        out.badge = 0;
        out.sender_tid = 0;
        out.words[0] = u64::MAX;
        out.extra_caps_count = 0;
        return;
    }
    let cptrs_ptr = if extra_caps > 0 {
        cptrs.as_ptr() as u64
    } else {
        0
    };

    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_CALL => word0,
            // Reply identity is not exposed here, but both registers
            // may be overwritten by delivery and must be clobbers.
            inout("rdi") endpoint => _,
            inout("rsi") msg.words[0] => _,
            inout("rdx") msg.info.label => out.label,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inout("r9") extra_caps => out.extra_caps_count,
            inout("r12") cptrs_ptr => out_cap_slots_ptr,
            inout("r13") 0u64 => _, // F-22-2: reserved — pass 0
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") 0u64 => _, // C1: block forever — never arm a deadline from stale user r15
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    out.badge = 0;
    out.sender_tid = 0;
    out.words[0] = word0; // Return value of SYS_CALL is word0
    if out.extra_caps_count > 0 {
        out.cap_slots[0] = out_cap_slots_ptr;
    }
}

/// Receive an IPC message. F-22-2 (22.4e): the `window` argument is
/// vestigial — the kernel receive-window input (RECV RDX) is reserved
/// and ignored; this wrapper passes 0. Kept for API compatibility.
#[inline(always)]
pub fn ipc_receive_zero_copy(endpoint: u64, out: &mut RecvOutput, _window: *mut u8) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => ret,
            inout("rdi") endpoint => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _, // F-22-2: reserved — pass 0
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            // R14 is the RecvOutput pointer per the kernel dispatcher —
            // the stale RSI convention never delivered the out struct.
            inout("r12") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") 0u64 => _, // C1: block forever — never arm a deadline from stale user r15
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

/// IPC-FASE2 — non-blocking send (`SYS_NBSEND`). Same register map as
/// `ipc_send`; returns `SYS_ERR_IPC_WOULD_BLOCK` when no receiver can
/// take the message (and `SYS_ERR_IPC_NO_RECV_SLOTS` on the window
/// veto) — the row itself is the zero-timeout, R15 is unused.
#[inline(always)]
pub fn ipc_send_nb(endpoint: u64, msg: &MessageRegisters) -> u64 {
    let extra_count = msg.info.length.saturating_sub(1) as u64;
    let extra_ptr = if extra_count > 0 {
        msg.words[1..].as_ptr() as u64
    } else {
        0
    };
    let extra_caps = msg.info.extra_caps as u64;
    let mut cptrs = [0u64; 3];
    if !decode_cap_transfer_window(msg, &mut cptrs) {
        return u64::MAX;
    }
    let cptrs_ptr = if extra_caps > 0 {
        cptrs.as_ptr() as u64
    } else {
        0
    };
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_NBSEND => ret,
            inout("rdi") endpoint => _,
            inout("rsi") msg.words[0] => _,
            inout("rdx") msg.info.label => _,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inout("r9") extra_caps => _,
            inout("r12") cptrs_ptr => _,
            inout("r15") 0u64 => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

/// IPC-FASE2 — non-blocking receive (`SYS_NBRECV`). Same register map
/// as `ipc_receive` (R14 = out pointer); returns
/// `SYS_ERR_IPC_WOULD_BLOCK` in RAX when no sender waits — R15 unused.
#[inline(always)]
pub fn ipc_recv_nb(endpoint: u64, out: &mut RecvOutput) -> u64 {
    let mut word0: u64;
    let mut _badge: u64;
    let mut _sender_tid: u64;
    let mut _label: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_NBRECV => word0,
            inout("rdi") endpoint => _badge,
            inout("rsi") 0u64 => _sender_tid,
            inout("rdx") 0u64 => _label,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") 0u64 => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    out.words[0] = word0;
    word0
}

/// Reply to the last sender and immediately wait for the next message on an endpoint.
#[inline(always)]
pub fn ipc_reply_recv(
    endpoint: u64,
    msg: &MessageRegisters,
    out: &mut RecvOutput,
    _window: u64,
) -> u64 {
    // Kernel ABI (post-T9): the reply direction carries word0 + label +
    // caps only — there is no extra-words channel, and R8 is reserved
    // (was the receive window; F-22-2 removed it). Multi-word replies
    // fail closed here instead of being silently dropped at the kernel
    // boundary.
    if msg.info.length > 1 {
        return u64::MAX;
    }
    let mut badge: u64;
    let mut msg_word0: u64;
    let mut label: u64;
    let mut sender_tid: u64;
    let mut out_cap_slots_ptr: u64;
    let extra_caps = msg.info.extra_caps as u64;

    // Extract CPtr slot indices from cap_transfer into a flat u64 array.
    let mut cptrs = [0u64; 3];
    if !decode_cap_transfer_window(msg, &mut cptrs) {
        return u64::MAX;
    }
    let cptrs_ptr = if extra_caps > 0 {
        cptrs.as_ptr() as u64
    } else {
        0
    };

    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_REPLY_RECV => msg_word0,
            inout("rdi") endpoint => badge,
            inout("rsi") msg.words[0] => sender_tid,
            inout("rdx") msg.info.label => label,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _, // F-22-2: reserved — pass 0
            inout("r9") extra_caps => out.extra_caps_count,
            inout("r12") cptrs_ptr => out_cap_slots_ptr,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") 0u64 => _, // C1: block forever — never arm a deadline from stale user r15
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }

    out.badge = badge;
    out.label = label;
    out.sender_tid = sender_tid;
    out.words[0] = msg_word0;
    if out.extra_caps_count > 0 {
        out.cap_slots[0] = out_cap_slots_ptr;
    }

    msg_word0
}

/// Current thread identifier.
#[inline(always)]
pub fn thread_id() -> u64 {
    unsafe { syscall(SYS_THREAD_ID, 0, 0, 0, 0, 0) }
}

/// Initial user argument supplied when the current thread was created.
#[inline(always)]
pub fn thread_arg0() -> u64 {
    unsafe { syscall(SYS_THREAD_ARG0, 0, 0, 0, 0, 0) }
}

/// Create a managed user thread bound to a TCB capability.
#[inline(always)]
pub fn tcb_create(tcb_cptr: u64, user_arg0: u64) -> u64 {
    unsafe { syscall(SYS_TCB_CREATE, tcb_cptr, user_arg0, 0, 0, 0) }
}

/// Configure a managed user thread (`initial_rdi = 0` convenience —
/// the frozen row-17 R9 channel carries 0 = "none").
#[inline(always)]
pub fn tcb_configure(
    tcb_cptr: u64,
    entry: u64,
    user_stack_top: u64,
    vspace_root: u64,
    cspace_root_cptr: u64,
) -> u64 {
    unsafe {
        syscall(
            SYS_TCB_CONFIGURE,
            tcb_cptr,
            entry,
            user_stack_top,
            vspace_root,
            cspace_root_cptr,
        )
    }
}

/// Full form of `tcb_configure`: also emits the frozen `initial_rdi`
/// argument on R9 (extended arg6) — the value the child's first
/// instruction reads in RDI (R0.8 §3 entry-register delivery; the
/// driver-domain spawn path passes `DDENV_MAP_VADDR`). Pass 0 for the
/// same wire `tcb_configure` emits.
#[inline(always)]
pub fn tcb_configure_rdi(
    tcb_cptr: u64,
    entry: u64,
    user_stack_top: u64,
    vspace_root: u64,
    cspace_root_cptr: u64,
    initial_rdi: u64,
) -> u64 {
    unsafe {
        syscall7(
            SYS_TCB_CONFIGURE,
            tcb_cptr,
            entry,
            user_stack_top,
            vspace_root,
            cspace_root_cptr,
            initial_rdi,
            0,
        )
    }
}

/// Start a configured managed user thread.
#[inline(always)]
pub fn tcb_start(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_START, tcb_cptr, 0, 0, 0, 0) }
}

/// Signal a notification object.
///
/// IPC-FASE4 (badge-authenticated signals): the kernel ORs the
/// *used capability's own badge* into the notification's word —
/// callers no longer supply the bits. A signal on a cap whose
/// `badge == 0` fails with `SYS_ERR_NOTIFICATION_UNBADGED`; mint a
/// badged sibling (`cnode_mint(..., badge)`) for every distinct
/// word the domain emits.
#[inline(always)]
pub fn signal(notification_cptr: u64) -> u64 {
    unsafe { syscall(SYS_SIGNAL, notification_cptr, 0, 0, 0, 0) }
}

/// IPC-FASE4 (row 92): bind a notification to a Tcb — while the
/// bound thread is `BlockedOnReceive` on an endpoint, a signal
/// splices it out of the endpoint queue and wakes it with the
/// signal-class output (`out_sender_tid == u64::MAX` is the
/// signal-vs-message discriminator). Pass `0` as the notification
/// cptr to unbind. The Tcb cap gates `Tcb + WRITE`; the
/// notification resolves in the *target* thread's root and gates
/// `Notification + READ`. Binding is 1:1 in both directions.
#[inline(always)]
pub fn tcb_bind_notification(tcb_cptr: u64, notification_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_TCB_BIND_NOTIFICATION,
            tcb_cptr,
            notification_cptr,
            0,
            0,
            0,
        )
    }
}

/// Wait for a notification object.
#[inline(always)]
pub fn wait(notification_cptr: u64) -> u64 {
    unsafe { syscall(SYS_WAIT, notification_cptr, 0, 0, 0, 0) }
}

/// Set thread affinity mask. Kernel ABI (T7): RDI is the target's TCB
/// capability CPtr (Write right required), NOT a thread id.
#[inline(always)]
pub fn set_affinity(tcb_cptr: u64, mask: u64) -> u64 {
    unsafe { syscall(SYS_SET_AFFINITY, tcb_cptr, mask, 0, 0, 0) }
}

/// Map a Frame capability into the current VSpace.
#[inline(always)]
pub fn vspace_map_frame(frame_cptr: u64, vaddr: u64, map_flags: u64) -> u64 {
    // Kernel ABI: RDI=frame_cptr, RSI=vspace_phys (0=self), RDX=vaddr, R10=flags
    unsafe {
        syscall(
            SYS_VSPACE_MAP_FRAME,
            frame_cptr,
            0,         // RSI = 0 means "map into my own VSpace"
            vaddr,     // RDX = target virtual address
            map_flags, // R10 = FRAME_MAP_WRITE / FRAME_MAP_EXEC
            0,
        )
    }
}

/// Request anonymous physical frames mapped contiguously into the caller's VSpace.
#[inline(always)]
pub fn request_heap(vaddr: u64, size: u64, map_flags: u64) -> u64 {
    unsafe { syscall(SYS_VSPACE_MAP_ANON, vaddr, size, map_flags, 0, 0) }
}

/// Revoke the capability at `cptr` (root CNode slot) — removes it and every
/// derivation from all CSpaces. Used by the loader to recycle grant slots
/// after mappings are installed.
#[inline(always)]
pub fn cnode_revoke(cptr: u64) -> u64 {
    unsafe { syscall(SYS_CNODE_REVOKE, cptr, 0, 0, 0, 0) }
}

/// Request anonymous physical frames mapped contiguously into the caller's VSpace.
#[inline(always)]
pub fn vspace_map_anon(vaddr: u64, size: u64, map_flags: u64) -> u64 {
    request_heap(vaddr, size, map_flags)
}

/// Yield the current timeslice.
#[inline(always)]
pub fn yield_now() {
    unsafe {
        syscall(SYS_YIELD, 0, 0, 0, 0, 0);
    }
}

/// Print a string to the kernel serial output. Returns the row-4
/// result verbatim (`0` on success, `u64::MAX` on refusal).
#[inline(always)]
pub fn print(s: &str) -> u64 {
    unsafe {
        syscall(SYS_PRINT, s.as_ptr() as u64, s.len() as u64, 0, 0, 0)
    }
}

/// Setup VirtIO queue parameters via VirtioDevice capability.
#[inline(always)]
pub fn virtio_setup_queue(
    cap_cptr: u64,
    queue_idx: u16,
    queue_size: u16,
    desc_iova: u64,
    avail_iova: u64,
    used_iova: u64,
) -> Result<u64, ()> {
    let ret = unsafe {
        syscall7(
            SYS_VIRTIO_SETUP_QUEUE,
            cap_cptr,
            queue_idx as u64,
            queue_size as u64,
            desc_iova,
            avail_iova,
            used_iova,
            0,
        )
    };
    if ret == u64::MAX {
        Err(())
    } else {
        // a-ulib-corr (F-ULIB-1-5): the door returns a full word —
        // the u16 return type lied about the bound (a queue count
        // or index above u16::MAX would truncate silently).
        Ok(ret)
    }
}

/// Notify VirtIO device queue.
#[inline(always)]
pub fn virtio_notify(cap_cptr: u64, queue_idx: u16) -> Result<(), ()> {
    let ret = unsafe { syscall(SYS_VIRTIO_NOTIFY, cap_cptr, queue_idx as u64, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(()) }
}

/// Read ISR status byte.
#[inline(always)]
pub fn virtio_read_isr(cap_cptr: u64) -> Result<u8, ()> {
    let ret = unsafe { syscall(SYS_VIRTIO_READ_ISR, cap_cptr, 0, 0, 0, 0) };
    if ret == u64::MAX {
        Err(())
    } else {
        Ok(ret as u8)
    }
}

/// Get VirtIO device status.
#[inline(always)]
pub fn virtio_get_status(cap_cptr: u64) -> Result<u8, ()> {
    let ret = unsafe { syscall(SYS_VIRTIO_GET_STATUS, cap_cptr, 0, 0, 0, 0) };
    if ret == u64::MAX {
        Err(())
    } else {
        Ok(ret as u8)
    }
}

/// Set VirtIO device status.
#[inline(always)]
pub fn virtio_set_status(cap_cptr: u64, status: u8) -> Result<(), ()> {
    let ret = unsafe { syscall(SYS_VIRTIO_SET_STATUS, cap_cptr, status as u64, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(()) }
}

/// Map an authorized DMA buffer range via VirtioDevice capability.
#[inline(always)]
pub fn virtio_dma_map(cap_cptr: u64, vaddr: u64, len: u64, perms: u64) -> Result<u64, ()> {
    let ret = unsafe { syscall(SYS_VIRTIO_DMA_MAP, cap_cptr, vaddr, len, perms, 0) };
    if ret == u64::MAX { Err(()) } else { Ok(ret) }
}

/// Unmap an authorized DMA buffer range via VirtioDevice capability.
#[inline(always)]
pub fn virtio_dma_unmap(cap_cptr: u64, iova: u64, len: u64) -> Result<(), ()> {
    let ret = unsafe { syscall(SYS_VIRTIO_DMA_UNMAP, cap_cptr, iova, len, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(()) }
}

/// Ask the broker handoff table to mint the VirtioDevice capability for
/// `device_handle` into `slot` of the CNode addressed by `cnode_cptr`.
#[inline(always)]
pub fn virtio_bind(cnode_cptr: u64, slot: u64, device_handle: u64) -> Result<(), ()> {
    let ret = unsafe { syscall(SYS_VIRTIO_BIND, cnode_cptr, slot, 0, device_handle, 0) };
    if ret == 0 { Ok(()) } else { Err(()) }
}

/// Report the driver's local round-trip verdict to the kernel. `checksum`
/// must be FNV-1a over the full 512-byte data buffer; the kernel re-computes
/// it before accepting any PASS.
#[inline(always)]
pub fn virtio_roundtrip_result(
    cap_cptr: u64,
    verdict: u64,
    used_idx: u64,
    checksum: u64,
) -> Result<(), ()> {
    let ret = unsafe {
        syscall(
            SYS_VIRTIO_ROUNDTRIP_RESULT,
            cap_cptr,
            verdict,
            used_idx,
            checksum,
            0,
        )
    };
    if ret == 0 { Ok(()) } else { Err(()) }
}

// ── R0.5 common virtualization ABI (Phase 14) ──────────────────────────

/// Create a `Vm` under a `VM_HOSTING` `Authority` capability (cap type
/// 18, grant class 1 — kernel-issued via `SYS_DEVICE_CLAIM`, R0.8 §6 /
/// R0_E1 row 50; must carry `WRITE`).  On success, returns the selected
/// backend (`VM_BACKEND_VMX`/`VM_BACKEND_SVM`) and installs the `Vm`
/// cap at `dest_slot` of the root CNode.
#[inline(always)]
pub fn vm_create(authority_cptr: u64, dest_slot: u64, backend_hint: u64) -> Result<u64, u64> {
    let ret = unsafe { syscall(SYS_VM_CREATE, authority_cptr, 0, dest_slot, backend_hint, 0) };
    // The VM error band runs SYS_ERR_VM_INVALID (u64::MAX-5) upward —
    // SYS_ERR_VM_DENIED/INVALID are numerically BELOW UNSUPPORTED, so a
    // `>= SYS_ERR_VM_UNSUPPORTED` check would leak them into Ok().
    if ret >= SYS_ERR_VM_INVALID {
        Err(ret)
    } else {
        Ok(ret)
    }
}

/// Create a `Vcpu` from a `Vm` capability (must hold `WRITE`).
/// Installs the `Vcpu` cap at `dest_slot` of the root CNode.
#[inline(always)]
pub fn vcpu_create(vm_cptr: u64, dest_slot: u64) -> Result<u64, u64> {
    let ret = unsafe { syscall(SYS_VCPU_CREATE, vm_cptr, 0, dest_slot, 0, 0) };
    // Same band fix as vm_create: typed SYS_ERR_VM_* failures must not
    // be mistaken for a vcpu index.
    if ret >= SYS_ERR_VM_INVALID {
        Err(ret)
    } else {
        Ok(ret)
    }
}

/// Run a `Vcpu` until the next `VmExit`.  On success, returns the exit
/// kind in `exit_out` and the raw register-delivered payload in
/// `payload0`/`payload1`.
#[inline(always)]
pub fn vcpu_run(
    vcpu_cptr: u64,
    exit_out: &mut u64,
    payload0: &mut u64,
    payload1: &mut u64,
) -> Result<(), u64> {
    let mut ret: u64;
    let mut rdx: u64 = 0;
    let mut r8: u64 = 0;
    let mut r9: u64 = 0;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_VCPU_RUN => ret,
            in("rdi") vcpu_cptr,
            lateout("rdx") rdx,
            lateout("r8") r8,
            lateout("r9") r9,
            out("r10") _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    *exit_out = rdx;
    *payload0 = r8;
    *payload1 = r9;
    if ret == 0 {
        Ok(())
    } else {
        Err(ret)
    }
}

/// Cooperatively pause a `Vcpu`.  The pause is consumed at the next
/// `vcpu_run` entry.
#[inline(always)]
pub fn vcpu_pause(vcpu_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_VCPU_PAUSE, vcpu_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// `SYS_VCPU_KICK` (A-36-1, row 76) — the async vCPU interrupt door.
/// Kicks a resident `Vcpu` out of its in-flight `vmrun` (kick IPI →
/// armed INTR intercept → the consuming run reports exit class 16
/// `VCPU_RUN_EXIT_KICK`); a parked `Vcpu` consumes the flag at its
/// next `vcpu_run`.  Coalesced: a repeat kick while latched is `Ok`.
/// Returns once the kernel has latched the flag (and posted the IPI
/// when resident) — the exit itself is observed by the consuming run.
#[inline(always)]
pub fn vcpu_kick(vcpu_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_VCPU_KICK, vcpu_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// `SYS_VCPU_REGS` (A-29-1, row 71) — the VMM register door over the
/// kernel-held guest image (`SvmExitFrame` GPRs + VMCB
/// `RSP`/`RIP`/`RFLAGS`/`NRIP`). `op` is `VCPU_REGS_OP_*`, `reg_id` is
/// `VCPU_REG_*` (ignored by `SET_RIP`/`READ_NRIP` — the op names the
/// register), `value` is the write value for `WRITE`/`SET_RIP`. On
/// `Ok`, `out` carries the register value for `READ`/`READ_NRIP`
/// (0 for writes). Scalars only — no user
/// pointer crosses the boundary (P30-R4 / DQ-30-2). Typed
/// `SYS_ERR_VM_*` on failure.
#[inline(always)]
pub fn vcpu_regs(
    vcpu_cptr: u64,
    op: u64,
    reg_id: u64,
    value: u64,
    out: &mut u64,
) -> Result<(), u64> {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_VCPU_REGS => ret,
            in("rdi") vcpu_cptr,
            in("rsi") op,
            inout("rdx") reg_id => *out,
            // inout, not in: r10 is kernel-written across the boundary
            // (r27_8 pin — `in()` would let LLVM cache a stale value).
            inout("r10") value => _,
            lateout("r8") _,
            lateout("r9") _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 {
        Ok(())
    } else {
        Err(ret)
    }
}

/// `SYS_VCPU_REGS` op `READ` — read one allocated `VCPU_REG_*` slot.
#[inline(always)]
pub fn vcpu_reg_read(vcpu_cptr: u64, reg_id: u64) -> Result<u64, u64> {
    let mut out = 0u64;
    vcpu_regs(vcpu_cptr, VCPU_REGS_OP_READ, reg_id, 0, &mut out).map(|_| out)
}

/// `SYS_VCPU_REGS` op `WRITE` — write one writable `VCPU_REG_*` slot
/// (`NRIP` is read-only — the kernel refuses with `SYS_ERR_VM_INVALID`).
#[inline(always)]
pub fn vcpu_reg_write(vcpu_cptr: u64, reg_id: u64, value: u64) -> Result<(), u64> {
    let mut out = 0u64;
    vcpu_regs(vcpu_cptr, VCPU_REGS_OP_WRITE, reg_id, value, &mut out)
}

/// `SYS_VCPU_REGS` op `SET_RIP` — the draft's "advance RIP" verb:
/// writes the VMCB `RIP` field; `reg_id` is ignored.
#[inline(always)]
pub fn vcpu_set_rip(vcpu_cptr: u64, rip: u64) -> Result<(), u64> {
    let mut out = 0u64;
    vcpu_regs(vcpu_cptr, VCPU_REGS_OP_SET_RIP, 0, rip, &mut out)
}

/// `SYS_VCPU_REGS` op `READ_NRIP` — read the VMCB next-RIP field
/// (meaningful under NRIP-save; `reg_id` is ignored).
#[inline(always)]
pub fn vcpu_read_nrip(vcpu_cptr: u64) -> Result<u64, u64> {
    let mut out = 0u64;
    vcpu_regs(vcpu_cptr, VCPU_REGS_OP_READ_NRIP, 0, 0, &mut out).map(|_| out)
}

/// `SYS_VCPU_SREGS` (A-30-1, row 72) — the VMM segment door over the
/// guest-state image: per-segment selector/base/limit/access-rights
/// for ES..TR, GDTR/IDTR base+limit, and CR0/CR3/CR4/EFER — the
/// protected-mode-entry block a VMM programs before first entry
/// (e.g. the Linux 32-bit boot-protocol entry state). `op` is
/// `VCPU_SREGS_OP_*`, `sreg_id` is `VCPU_SREG_*`, `value` feeds
/// `WRITE`; on `Ok`, `out` carries the field value for `READ` (0 for
/// writes). `*_AR` values are the VMCS access-rights word (bit16 =
/// unusable). Scalars only — no user pointer crosses the boundary
/// (P30-R4 / DQ-30-2). Typed `SYS_ERR_VM_*` on failure.
#[inline(always)]
pub fn vcpu_sregs(
    vcpu_cptr: u64,
    op: u64,
    sreg_id: u64,
    value: u64,
    out: &mut u64,
) -> Result<(), u64> {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_VCPU_SREGS => ret,
            in("rdi") vcpu_cptr,
            in("rsi") op,
            inout("rdx") sreg_id => *out,
            // inout, not in: r10 is kernel-written across the boundary
            // (r27_8 pin — `in()` would let LLVM cache a stale value).
            inout("r10") value => _,
            lateout("r8") _,
            lateout("r9") _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 {
        Ok(())
    } else {
        Err(ret)
    }
}

/// `SYS_VCPU_SREGS` op `READ` — read one allocated `VCPU_SREG_*` slot.
#[inline(always)]
pub fn vcpu_sreg_read(vcpu_cptr: u64, sreg_id: u64) -> Result<u64, u64> {
    let mut out = 0u64;
    vcpu_sregs(vcpu_cptr, VCPU_SREGS_OP_READ, sreg_id, 0, &mut out).map(|_| out)
}

/// `SYS_VCPU_SREGS` op `WRITE` — author one `VCPU_SREG_*` slot
/// (landing on the image that feeds the next entry).
#[inline(always)]
pub fn vcpu_sreg_write(vcpu_cptr: u64, sreg_id: u64, value: u64) -> Result<(), u64> {
    let mut out = 0u64;
    vcpu_sregs(vcpu_cptr, VCPU_SREGS_OP_WRITE, sreg_id, value, &mut out)
}

/// Map a 4 KiB backing `Frame` into a `GuestMemory` at `gpa`.
/// `perms` is a bitmask of `GMAP_PERM_*`.
#[inline(always)]
pub fn gmem_map(gmem_cptr: u64, frame_cptr: u64, gpa: u64, perms: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_GMEM_MAP, gmem_cptr, frame_cptr, gpa, perms, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// A-30-2 (row 73): bulk-map the maximal contiguous-phys prefix run held
/// in the *window* CNode `window_cptr`, starting at `slot_base` and capped
/// at `page_count` slots, into `gmem` at `gpa_base` (one contiguous
/// gpa→hpa interval). `perms` is a bitmask of `GMAP_PERM_*`, validated
/// once for the range. On success returns the committed page count —
/// re-issue at `slot_base += ret`, `gpa_base += ret * 4096` to cover a
/// window a shared untyped interleaved (each call commits ≤1 tracker
/// interval).
#[inline(always)]
pub fn gmem_map_range(
    gmem_cptr: u64,
    window_cptr: u64,
    gpa_base: u64,
    perms: u64,
    page_count: u64,
    slot_base: u64,
) -> Result<u64, u64> {
    let mut ret: u64;
    let mut pages: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_GMEM_MAP_RANGE => ret,
            in("rdi") gmem_cptr,
            in("rsi") window_cptr,
            // rdx is kernel-written across the boundary (committed page
            // count) — inout so LLVM cannot cache a stale value.
            inout("rdx") gpa_base => pages,
            // r8–r15 are kernel-written across the boundary — inout so
            // LLVM cannot cache stale values (r27_8 pin).
            inout("r10") perms => _,
            inout("r8") page_count => _,
            inout("r9") slot_base => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 { Ok(pages) } else { Err(ret) }
}

/// A-32-1 (row 74): map ONE claim-minted `IoMem` page into a
/// `GuestMemory` at `gpa` as a UC leaf. `perms` is `GMAP_PERM_READ`
/// `|GMAP_PERM_WRITE` — EXEC is refused. Both caps carry WRITE; the
/// IoMem page's OwningRoot must be the caller's CSpace root and no
/// GuestMemory may already map the page (P32-R7). `gmem_unmap(gpa)`
/// removes the leaf uniformly.
#[inline(always)]
pub fn gmem_map_iomem(gmem_cptr: u64, iomem_cptr: u64, gpa: u64, perms: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_GMEM_MAP_IOMEM, gmem_cptr, iomem_cptr, gpa, perms, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Unmap a 4 KiB guest-physical page from a `GuestMemory`.
#[inline(always)]
pub fn gmem_unmap(gmem_cptr: u64, gpa: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_GMEM_UNMAP, gmem_cptr, gpa, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Inject a pending interrupt vector into a `Vm`.
#[inline(always)]
pub fn vm_inject_interrupt(vm_cptr: u64, vector: u8) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_VM_INJECT_INTERRUPT, vm_cptr, vector as u64, 0, 0, 0) };
    if ret == 0 {
        Ok(())
    } else {
        Err(ret)
    }
}

/// W19 (vm-reset-op, row 93 — F-DA-6 closure): the VM-wide reset
/// transaction — atomically discards every prior-epoch
/// interrupt-delivery occupant (VM pending latch, per-vCPU staged
/// head/code/tail/age, reported exception + #PF qualification,
/// last-exit-hlt mark, backend entry-event/window surface) and
/// advances the nonwrapping boot generation. Every vCPU must be
/// parked: a busy shape (entered / dying / kicked into entry /
/// runner prepare window) refuses `SYS_ERR_VM_INVALID` with no
/// mutation; `SYS_ERR_VM_DENIED` names cap/CDT/generation refusals.
/// On success returns the new boot generation (RDX).
#[inline(always)]
pub fn vm_reset(vm_cptr: u64) -> Result<u64, u64> {
    let mut ret: u64;
    let mut generation: u64 = 0;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_VM_RESET => ret,
            in("rdi") vm_cptr,
            lateout("rdx") generation,
            out("r8") _,
            out("r10") _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 {
        Ok(generation)
    } else {
        Err(ret)
    }
}

#[inline(always)]
pub fn vm_vcpu_init(vm_cptr: u64, target: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_VM_VCPU_INIT, vm_cptr, target, 0, 0, 0) };
    if ret == 0 {
        Ok(())
    } else {
        Err(ret)
    }
}

#[inline(always)]
pub fn vm_vcpu_sipi(vm_cptr: u64, target: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_VM_VCPU_INIT, vm_cptr, target, 1, 0, 0) };
    if ret == 0 {
        Ok(())
    } else {
        Err(ret)
    }
}

/// Set an MSR intercept on a `Vm`.  `flags` are `MSR_INTERCEPT_*`.
#[inline(always)]
pub fn vm_set_msr_intercept(vm_cptr: u64, msr: u32, flags: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_VM_SET_MSR_INTERCEPT, vm_cptr, msr as u64, flags, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Set an I/O intercept on a `Vm`.  `flags` are `IO_INTERCEPT_*`.
#[inline(always)]
pub fn vm_set_io_intercept(vm_cptr: u64, port: u16, flags: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_VM_SET_IO_INTERCEPT, vm_cptr, port as u64, flags, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Derive the one-per-`Vm` `GuestMemory` capability and install it at
/// `dest_slot` of the root CNode.
#[inline(always)]
pub fn vm_derive_gmem(vm_cptr: u64, dest_slot: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_VM_DERIVE_GMEM, vm_cptr, 0, dest_slot, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// A-D1-1 (row 81): mint a GPA-scoped `SharedFrame` window cap as a CDT
/// child of a GRANT-held `GuestMemory` cap — A-D1-6 also admits a
/// GRANT-held `SharedFrame` cap as `src_cptr`, minting a sub-window
/// confined inside the parent's span that re-binds its gmem —
/// installed at `dest_slot` of `dest_cnode_cptr` (0 = caller's root
/// CNode). The window `[gpa_base, gpa_base + len_pages * 4096)` must
/// lie wholly inside the bound gmem's committed guest-RAM coverage
/// (and inside the parent's span on the nested leg); `len_pages` is
/// 1..=524288 (A-D1-5 lifted the 1024 bound so a 1 GiB leaf's extent
/// fits), `gpa_base` 4 KiB-aligned. No HPA is pinned — resolution
/// happens per page at `sharedframe_map`.
#[inline(always)]
pub fn sharedframe_derive(
    src_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: u64,
    gpa_base: u64,
    len_pages: u64,
) -> Result<(), u64> {
    let ret = unsafe {
        syscall7(
            SYS_SHAREDFRAME_DERIVE,
            src_cptr,
            dest_cnode_cptr,
            dest_slot,
            gpa_base,
            0,
            len_pages,
            0,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// A-D1-1 (row 82): install one page of the window — page `page_index`
/// (0-based inside the minted span) — into `target_vspace` (0 = caller's
/// own) at `user_vaddr` (4 KiB-aligned, canonical, unmapped). `map_flags`
/// is `FRAME_MAP_*`: WRITE needs WRITE on the cap, EXEC refuses
/// outright. The page's HPA resolves through the bound gmem's current
/// interval table and must be the phys_base of a live 4 KiB
/// `FrameObject`. On success returns the installed HPA; the commit
/// wrote the PTE plus the paired frame/window bookkeeping records
/// inside the kernel's capability-space hold. A-D1-2:
/// `map_flags | SHAREDFRAME_MAP_HUGE` installs ONE 2 MiB PD-PS leaf
/// instead — 2 MiB-aligned window position and `user_vaddr`, the
/// whole 512-page extent inside the window and contiguously backed
/// by non-UC guest-RAM resolving to a live 2 MiB `FrameObject`. A-D1-5:
/// `map_flags | SHAREDFRAME_MAP_1G` installs ONE 1 GiB PDPT-PS leaf —
/// 1 GiB-aligned window position and `user_vaddr`, the whole
/// 262144-page extent inside the window and contiguously backed by
/// non-UC guest-RAM resolving to a live 1 GiB `FrameObject`; the two
/// leaf-size flags are mutually exclusive.
#[inline(always)]
pub fn sharedframe_map(
    sf_cptr: u64,
    target_vspace: u64,
    user_vaddr: u64,
    map_flags: u64,
    page_index: u64,
) -> Result<u64, u64> {
    let mut ret: u64;
    let mut hpa: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SHAREDFRAME_MAP => ret,
            in("rdi") sf_cptr,
            in("rsi") target_vspace,
            // rdx is kernel-written across the boundary (installed
            // HPA) — inout so LLVM cannot cache a stale value.
            inout("rdx") user_vaddr => hpa,
            inout("r10") map_flags => _,
            inout("r8") 0u64 => _,
            inout("r9") page_index => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 { Ok(hpa) } else { Err(ret) }
}

/// A-D1-4 (row 78): tighten the rights of every LIVE install of one
/// window page — `gpa_base` names the page inside the minted span
/// (4 KiB-aligned); `rights` is the `FRAME_MAP_*` word the installs
/// drop to. Demote-only: WRITE on the cap required, a bit no live
/// install carries refuses, `FRAME_MAP_EXEC` refuses outright —
/// read-only demotion is the honest first semantics. Refuses when the
/// page has no installs; a shootdown failure refuses with committed
/// demotions persisted. On success returns the installs re-protected.
#[inline(always)]
pub fn sharedframe_protect(sf_cptr: u64, gpa_base: u64, rights: u64) -> Result<u64, u64> {
    let mut ret: u64;
    let mut protected: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SHAREDFRAME_PROTECT => ret,
            in("rdi") sf_cptr,
            in("rsi") gpa_base,
            // rdx is kernel-written across the boundary (installs
            // re-protected) — inout so LLVM cannot cache a stale value.
            inout("rdx") rights => protected,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 { Ok(protected) } else { Err(ret) }
}

/// A-D1-1 (row 83): batch-uninstall the window's user-space
/// translations. The `owner_cspace_root` caller with WRITE sweeps every
/// install; a non-owner with REVOKE sweeps only the installs its own
/// root recorded. Idempotent — committed removals persist across a
/// refused call. On success returns the number of installs removed.
#[inline(always)]
pub fn sharedframe_unmap(sf_cptr: u64) -> Result<u64, u64> {
    let mut ret: u64;
    let mut removed: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SHAREDFRAME_UNMAP => ret,
            in("rdi") sf_cptr,
            inout("rsi") 0u64 => _,
            // rdx is kernel-written across the boundary (installs
            // removed) — inout so LLVM cannot cache a stale value.
            inout("rdx") 0u64 => removed,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 { Ok(removed) } else { Err(ret) }
}

/// A-D1-3 (row 79): bind a SharedFrame window into a `DmaDomain` —
/// `sf_cptr` must carry WRITE and `domain_cptr` WRITE. Once bound,
/// each `sharedframe_map` install plants a domain-side `DmaMapping`
/// (iova = installed GPA, R|W) so the window's pages are DMA-visible
/// under the domain's iommu context; the window's unmap/destroy
/// cascades release the domain rows. Bind precedes installation — a
/// window with live installs refuses; the binding is sticky for the
/// object's life. A-D1-10: `bind_perms` (RDX) is the
/// domain-visibility rights word over `DMA_PERM_READ |
/// DMA_PERM_WRITE` — 0 = unrestricted (pre-amendment semantics
/// verbatim); a nonzero word narrows each planted row to
/// `install_perms & bind_perms`; bits outside the mask refuse.
#[inline(always)]
pub fn sharedframe_dma_bind(
    sf_cptr: u64,
    domain_cptr: u64,
    bind_perms: u64,
) -> Result<(), u64> {
    let ret = unsafe {
        syscall7(
            SYS_SHAREDFRAME_DMA_BIND,
            sf_cptr,
            domain_cptr,
            bind_perms,
            0,
            0,
            0,
            0,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// A-D1-8 (row 84): program a dma-bound SharedFrame window onto the
/// bound domain's second-level page tables — `sf_cptr` must carry
/// WRITE and `dev_cptr` names the VirtioDevice cap (READ) whose
/// context-table slot the door (re-)programs under the domain's DID.
/// The bound domain must be DID-stamped by a prior
/// `dma_domain_attach_device`, and the named device must already
/// carry that DID's assignment. Every LIVE install plants its
/// `iova = gpa -> hpa` SLPT row at the install's effective perms;
/// later `sharedframe_map` installs plant their SLPT twin at commit
/// and the unmap/destroy cascades drain it. Idempotent — re-runnable
/// after a mid-door refusal. On success returns the installs
/// programmed.
#[inline(always)]
pub fn sharedframe_dma_program(sf_cptr: u64, dev_cptr: u64) -> Result<u64, u64> {
    let mut ret: u64;
    let mut programmed: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SHAREDFRAME_DMA_PROGRAM => ret,
            in("rdi") sf_cptr,
            in("rsi") dev_cptr,
            // rdx is kernel-written across the boundary (installs
            // programmed) — inout so LLVM cannot cache a stale value.
            // The door requires the arg slot carry 0 on entry.
            inout("rdx") 0u64 => programmed,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 { Ok(programmed) } else { Err(ret) }
}

/// A-D1-9 (row 85): unbind a dma-bound SharedFrame window's
/// programmed hardware footprint — the lifecycle counterpart to
/// `sharedframe_dma_program`. `sf_cptr` must carry WRITE. Every
/// live install's SLPT twin is drained off the bound domain
/// (drain-by-record; an absent twin is a no-op), then the window's
/// recorded device clears and `sharedframe_map`'s stamped-domain
/// refusal re-arms. The claim-ledger rows and the device↔domain
/// attachment stay — the window remains dma-bound and a re-program
/// re-plants. Idempotent — an unprogrammed window returns 0
/// drained. On success returns the installs drained.
#[inline(always)]
pub fn sharedframe_dma_unbind(sf_cptr: u64) -> Result<u64, u64> {
    let mut ret: u64;
    let mut drained: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SHAREDFRAME_DMA_UNBIND => ret,
            in("rdi") sf_cptr,
            in("rsi") 0u64,
            // rdx is kernel-written across the boundary (installs
            // drained) — inout so LLVM cannot cache a stale value.
            // The door requires the arg slot carry 0 on entry.
            inout("rdx") 0u64 => drained,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 { Ok(drained) } else { Err(ret) }
}

/// A-D1-12 (row 86): widen a live bound SharedFrame window's
/// domain-visibility ceiling on its live binding — `sf_cptr` must
/// carry WRITE. `widen_perms` is the new ceiling word over
/// `DMA_PERM_READ | DMA_PERM_WRITE` (0 = unrestricted `R | W`, the
/// row-79 mask alphabet). Widen-only: identical ⇒ `Ok(0)`
/// idempotent; a word that drops a held bit refuses. On success the
/// recorded ceiling, every live install's claim row, and each SLPT
/// twin have all moved to the widened word — returns the installs
/// replanted.
#[inline(always)]
pub fn sharedframe_dma_widen(sf_cptr: u64, widen_perms: u64) -> Result<u64, u64> {
    let mut ret: u64;
    let mut replanted: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SHAREDFRAME_DMA_WIDEN => ret,
            in("rdi") sf_cptr,
            in("rsi") widen_perms,
            // rdx is kernel-written across the boundary (installs
            // replanted) — inout so LLVM cannot cache a stale value.
            // The door requires the arg slot carry 0 on entry.
            inout("rdx") 0u64 => replanted,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags),
        );
    }
    if ret == 0 { Ok(replanted) } else { Err(ret) }
}

/// Retype a 4 KiB frame from an `Untyped` cap.
#[inline(always)]
pub fn retype(
    untyped_cptr: u64,
    dest_slot: u64,
    obj_type: u64,
    size_bits: u64,
    count: u64,
) -> u64 {
    unsafe { syscall(SYS_RETYPE, untyped_cptr, dest_slot, obj_type, size_bits, count) }
}

// ── R0.8 device/broker block (Phase 24.3) ────────────────────────────

/// Pack a `SYS_DEVICE_CLAIM` target for `device_claim` (R0_E1 §3.7 row
/// 70): `ns<<56 | id` — ns is `DEVICE_NS_*`, id is the record id
/// (PCI-BDF `bus<<16|dev<<11|fn<<8`; platform/authority record id).
/// Bits 55:48 must stay zero here — the kernel rejects them.
#[inline(always)]
pub const fn device_claim_target(namespace: u64, id: u64) -> u64 {
    // a-ulib-corr (F-ULIB-1-6): the pack must never alias — a
    // namespace ≥ 256 or an id ≥ 2^48 would bleed into the
    // reserved-zero band the kernel rejects, so refuse at pack
    // time instead of encoding a target the door can never mean.
    assert!(namespace < 256, "device_claim_target: namespace exceeds the 8-bit field");
    assert!(id < (1 << 48), "device_claim_target: record id exceeds the 48-bit field");
    (namespace << 56) | (id & 0xFFFF_FFFF_FFFF)
}

/// `SYS_DEVICE_CLAIM` — claim a device's whole declared resource set
/// into `target_cnode_cptr`'s window at `base_slot`, depositing the
/// `BROKER_FACING` claim-anchor `Authority` cap at `anchor_slot` of the
/// caller's root CNode. `access` is `CLAIM_ACCESS_*` (Shared resolves
/// like Exclusive, R0.8 §1.5).
///
/// On success returns `Ok(claim_generation)` — the generation stamps
/// every installed cap's binding and the ownership record. On failure
/// returns the raw syscall result: a typed `SYS_ERR_DEVICE_*` /
/// `SYS_ERR_CLAIM_INVALID` value, or `u64::MAX` for cap/rights
/// plumbing failures.
#[inline(always)]
pub fn device_claim(
    packed_target: u64,
    target_cnode_cptr: u64,
    base_slot: u64,
    access: u64,
    anchor_slot: u64,
) -> Result<u64, u64> {
    let mut ret: u64;
    let mut generation: u64 = 0;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_DEVICE_CLAIM => ret,
            inout("rdi") packed_target => _,
            inout("rsi") target_cnode_cptr => _,
            inout("rdx") base_slot => generation,
            inout("r10") access => _,
            inout("r8") anchor_slot => _,
            // Reserved-zero registers (F-22-10 hygiene + the row-70
            // contract): R9 and R12–R15 must read zero at dispatch.
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    if ret == 0 {
        // a-ulib-corr (F-ULIB-1-6): the door writes the claim
        // generation as a full word in rdx — the u32 return type
        // asserted a bound the door never declared; report it
        // honestly and let each u32 wire field bound itself.
        Ok(generation)
    } else {
        Err(ret)
    }
}

/// A-32-4 (row 75) `SYS_DEVICE_CFG` — the claimed-function
/// config-space door. `device_cptr` is the claim-minted handle (working
/// or tagged-inert — the kernel resolves both), `offset` a
/// dword-aligned index `< 0x1000`, `dir` is `DEVICE_CFG_DIR_*`.
/// Reads return `Ok(dword)`; writes return `Ok(0)` and are refused
/// unless `offset == PCI_COMMAND_CFG_OFFSET` and
/// `value & !PCI_COMMAND_DOOR_MASK == 0` (IO|MEM|BME|INTX_DISABLE).
#[inline(always)]
pub fn device_cfg(device_cptr: u64, offset: u64, dir: u64, value: u64) -> Result<u64, u64> {
    let mut ret: u64;
    let mut out: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_DEVICE_CFG => ret,
            inout("rdi") device_cptr => _,
            inout("rsi") offset => _,
            // rdx is kernel-written across the boundary (the read
            // dword) — inout so LLVM cannot cache a stale value.
            inout("rdx") dir => out,
            inout("r10") value => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    if ret == 0 { Ok(out) } else { Err(ret) }
}

/// A-32-4 read leg: the dword at `offset` of the claimed function's
/// config space.
#[inline(always)]
pub fn device_cfg_read(device_cptr: u64, offset: u64) -> Result<u32, u64> {
    device_cfg(device_cptr, offset, DEVICE_CFG_DIR_READ, 0).map(|dword| dword as u32)
}

/// A-32-4 write leg: set the masked `PCI_COMMAND` bits — `value` must
/// already satisfy `value & !PCI_COMMAND_DOOR_MASK == 0` (the kernel
/// preserves the off-mask bits and never writes the status half).
#[inline(always)]
pub fn device_cfg_write_command(device_cptr: u64, value: u32) -> Result<(), u64> {
    device_cfg(
        device_cptr,
        PCI_COMMAND_CFG_OFFSET,
        DEVICE_CFG_DIR_WRITE,
        value as u64,
    )
    .map(|_| ())
}

/// 36.4 write leg's second target: the MSI-X message-control dword at
/// `offset` — must be the function's walked cap-`0x11` base (the
/// kernel re-walks and refuses any other offset), `value` masked to
/// `MSIX_MSG_CTRL_DOOR_MASK` (Enable + Function Mask, dword bits
/// 31/30).
#[inline(always)]
pub fn device_cfg_write_msix_mc(
    device_cptr: u64,
    offset: u64,
    value: u32,
) -> Result<(), u64> {
    device_cfg(device_cptr, offset, DEVICE_CFG_DIR_WRITE, value as u64).map(|_| ())
}

/// A-36-2 (row 77) `SYS_INTERRUPT_MSI_BIND` — mint a lazy per-vector
/// singleton `Interrupt` cap bound to an authored MSI/MSI-X route.
///
/// `device_cptr` is the claim-minted device handle, `table_index` the
/// MSI/MSI-X table entry to bind (≤0x7FF), `notification_cptr` the
/// Notification cap the delivery signals, `badge` the asserted bits,
/// `out_slot` the caller's destination CNode slot for the minted cap.
///
/// On success returns `(message_addr, message_data)` — the
/// remappable-format dword pair the caller publishes into the device's
/// MSI/MSI-X entry so its writes route through the authored IRTE.
/// Errors carry the typed refusal band (`SYS_ERR_MSI_*`) or `u64::MAX`
/// plumbing.
pub fn interrupt_msi_bind(
    device_cptr: u64,
    table_index: u64,
    notification_cptr: u64,
    badge: u64,
    out_slot: u64,
) -> Result<(u32, u32), u64> {
    let mut ret: u64;
    let mut addr: u64;
    let mut data: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_INTERRUPT_MSI_BIND => ret,
            inout("rdi") device_cptr => _,
            inout("rsi") table_index => _,
            // rdx carries the notification cptr in and the message
            // address out — kernel-written across the boundary.
            inout("rdx") notification_cptr => addr,
            inout("r10") badge => _,
            inout("r9") out_slot => _,
            lateout("r8") data,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    if ret == 0 {
        Ok((addr as u32, data as u32))
    } else {
        Err(ret)
    }
}

// ── R0.8 driver-domain / VMM consuming surface (Phase 24.5e — F-22-9) ──
//
// The F-22-9 deferral (contract §9): every verb a driver domain or VMM
// calls gets a typed wrapper here. Conventions match the rest of the
// file — `syscall`/`syscall7` zero the unused extended/reserved inputs
// (F-22-10), `Ok` on the contract's success return, `Err(raw)` carrying
// the typed error band (`SYS_ERR_DMA_*`/`SYS_ERR_VM_*`/`u64::MAX`).

// ── CSpace derivation (rows 7/21/22) ─────────────────────────────────
//
// Device-resource caps stay inside their OwningRoot's CSpace
// (R0.8 §1.4): these verbs are the legal intra-domain delegation path.
// `cnode_mint` is also the IRQ range-subdivision door — a multi-line
// Interrupt cap must be mint-split into singletons before
// `interrupt_bind` (R0.8 §5 singleton row).

/// Copy `src_cptr` into `dest_slot` of the CNode addressed by
/// `dest_cnode_cptr` (root-CNode CPtr 0 = own root). Source needs GRANT;
/// the clone keeps rights + badge and lands as a CDT child.
#[inline(always)]
pub fn cnode_copy(src_cptr: u64, dest_cnode_cptr: u64, dest_slot: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_CNODE_COPY, src_cptr, dest_cnode_cptr, dest_slot, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Mint a derived cap at `dest_slot` of `dest_cnode_cptr`: rights are
/// `src.rights ∩ new_rights`, plus `badge`. For `IoPort`/`Interrupt`
/// caps a non-zero badge is **range subdivision** encoding
/// `child_start | child_end << 16` — the mechanism R0.8 §5 requires to
/// turn a multi-line Interrupt range into bindable singletons.
#[inline(always)]
pub fn cnode_mint(
    src_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: u64,
    new_rights: u64,
    badge: u64,
) -> Result<(), u64> {
    let ret = unsafe {
        syscall(
            SYS_CNODE_MINT,
            src_cptr,
            dest_cnode_cptr,
            dest_slot,
            new_rights,
            badge,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Move `src_cptr` into `dest_slot` of `dest_cnode_cptr`; the source
/// slot is cleared. Same ownership gate as copy/mint.
#[inline(always)]
pub fn cnode_move(src_cptr: u64, dest_cnode_cptr: u64, dest_slot: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_CNODE_MOVE, src_cptr, dest_cnode_cptr, dest_slot, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Root CNode radix bits (12 — the 4096-slot boot CSpace contract).
#[inline(always)]
pub fn cspace_root_radix() -> u64 {
    unsafe { syscall(SYS_CSPACE_ROOT_RADIX, 0, 0, 0, 0, 0) }
}

// ── Frame mappings (rows 8–10) ────────────────────────────────────────
//
// Distinct from row 30 `VSPACE_MAP_FRAME`: row 8 maps a `Frame` into the
// caller's own VSpace and can express read-only mappings (it gates READ
// up front); row 30 takes a target VSpace and accepts `Frame`/`IoMem`
// with WRITE (the driver-domain MMIO path).

/// Map a `Frame` cap into the caller's VSpace at `vaddr` with `flags`
/// (`FRAME_MAP_WRITE`/`FRAME_MAP_EXEC`/`FRAME_MAP_WC`; W^X enforced).
#[inline(always)]
pub fn frame_map(frame_cptr: u64, vaddr: u64, flags: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_FRAME_MAP, frame_cptr, vaddr, flags, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Unmap a `Frame` cap's mappings; returns the unmapped vaddr.
#[inline(always)]
pub fn frame_unmap(frame_cptr: u64) -> Result<u64, u64> {
    let ret = unsafe { syscall(SYS_FRAME_UNMAP, frame_cptr, 0, 0, 0, 0) };
    if ret == u64::MAX { Err(ret) } else { Ok(ret) }
}

/// Re-protect a `Frame` mapping to `new_flags` (same rights gating as
/// `frame_map`; REVOKE needed for non-owner mappings).
#[inline(always)]
pub fn frame_protect(frame_cptr: u64, new_flags: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_FRAME_PROTECT, frame_cptr, new_flags, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

// ── VSpace (rows 29–30) ───────────────────────────────────────────────

/// Create a new VSpace registered to the caller's root; returns the new
/// PML4 physical address used as `vspace_phys`/`vspace_root` elsewhere.
#[inline(always)]
pub fn vspace_create() -> Result<u64, u64> {
    let ret = unsafe { syscall(SYS_VSPACE_CREATE, 0, 0, 0, 0, 0) };
    if ret == u64::MAX { Err(ret) } else { Ok(ret) }
}

/// Full form of `vspace_map_frame`: map `frame_cptr` (Frame or IoMem,
/// WRITE required) into the VSpace whose PML4 root is `vspace_phys`
/// (`0` = caller's own VSpace; a foreign vspace must be owned or
/// TCB-authorized). This is the driver-domain MMIO door — claimed IoMem
/// caps map through here.
#[inline(always)]
pub fn vspace_map_frame_into(
    frame_cptr: u64,
    vspace_phys: u64,
    vaddr: u64,
    map_flags: u64,
) -> Result<(), u64> {
    // Kernel ABI: RDI=frame_cptr, RSI=vspace_phys (0=self), RDX=vaddr, R10=flags
    let ret = unsafe {
        syscall(
            SYS_VSPACE_MAP_FRAME,
            frame_cptr,
            vspace_phys,
            vaddr,
            map_flags,
            0,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

// ── TCB lifecycle (rows 12–16, 20) ────────────────────────────────────
//
// The recovery-loop surface beside the fault model below: a supervisor
// domain binds, suspends/resumes, and deletes managed threads.

/// Bind a `Tcb` cap to the calling thread.
#[inline(always)]
pub fn tcb_bind_current(tcb_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_TCB_BIND_CURRENT, tcb_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Bind a `Tcb` cap to an existing live thread id.
#[inline(always)]
pub fn tcb_bind_thread(tcb_cptr: u64, target_tid: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_TCB_BIND_THREAD, tcb_cptr, target_tid, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Set a bound `Tcb`'s scheduling priority (0..=255).
#[inline(always)]
pub fn tcb_set_priority(tcb_cptr: u64, priority: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_TCB_SET_PRIORITY, tcb_cptr, priority, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Suspend a bound `Tcb`; cancels in-flight blocking IPC first.
#[inline(always)]
pub fn tcb_suspend(tcb_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_TCB_SUSPEND, tcb_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Resume a suspended bound `Tcb`.
#[inline(always)]
pub fn tcb_resume(tcb_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_TCB_RESUME, tcb_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Delete the thread bound to a `Tcb` cap and unbind the TCB object.
#[inline(always)]
pub fn tcb_delete(tcb_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_TCB_DELETE, tcb_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

// ── Fault model (rows 26–28) — the recovery loop ─────────────────────
//
// Install the per-TCB handler endpoint once; on a fault the kernel
// delivers `label=vector`, `words[0..4]=[rip, fault_addr, error_code,
// rflags]` there (`RecvOutput.sender_tid` = faulted tid) and parks the
// thread in `Faulted`. The loop reads the snapshot and replies with one
// of the `FAULT_REPLY_*` actions.

/// Install `ep_cptr` (Endpoint+WRITE) as the fault-handler endpoint for
/// the thread bound to `tcb_cptr`.
#[inline(always)]
pub fn tcb_set_fault_handler(tcb_cptr: u64, ep_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_TCB_SET_FAULT_HANDLER, tcb_cptr, ep_cptr, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Copy the pending `FaultSnapshotAbi` of the thread bound to
/// `tcb_cptr` into `out`. Fails when no fault is pending. All
/// non-pointer argument registers must be zero at dispatch — the
/// `syscall` path passes only RDI/RSI and zeroes the rest.
#[inline(always)]
pub fn tcb_fault_get_snapshot(tcb_cptr: u64, out: &mut FaultSnapshotAbi) -> Result<(), u64> {
    let ret = unsafe {
        syscall(
            SYS_TCB_FAULT_GET_SNAPSHOT,
            tcb_cptr,
            out as *mut FaultSnapshotAbi as u64,
            0,
            0,
            0,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// `SYS_TCB_FAULT_REPLY` — raw action form (contract §6). `action` is
/// `FAULT_REPLY_*`; the remaining arguments map to RDX/R10/R8/R9/R12 in
/// order and must be zero when the action does not consume them (the
/// kernel fail-closes on non-zero reserved arguments).
#[inline(always)]
pub fn tcb_fault_reply(
    tcb_cptr: u64,
    action: u64,
    rdx_arg: u64,
    r10_arg: u64,
    r8_arg: u64,
    r9_arg: u64,
    r12_arg: u64,
) -> Result<(), u64> {
    let ret = unsafe {
        syscall7(
            SYS_TCB_FAULT_REPLY,
            tcb_cptr,
            action,
            rdx_arg,
            r10_arg,
            r8_arg,
            r9_arg,
            r12_arg,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// `FAULT_REPLY_RESTART` — faulted → `Inactive`; the thread needs an
/// explicit reconfigure/start before it runs again.
#[inline(always)]
pub fn tcb_fault_reply_restart(tcb_cptr: u64) -> Result<(), u64> {
    tcb_fault_reply(tcb_cptr, FAULT_REPLY_RESTART, 0, 0, 0, 0, 0)
}

/// `FAULT_REPLY_RESUME` — faulted → `Ready`, retrying the faulted
/// context unchanged.
#[inline(always)]
pub fn tcb_fault_reply_resume(tcb_cptr: u64) -> Result<(), u64> {
    tcb_fault_reply(tcb_cptr, FAULT_REPLY_RESUME, 0, 0, 0, 0, 0)
}

/// `FAULT_REPLY_RESTART_AT` — rebuild the user context at `new_rip`
/// (user-canonical, non-zero) and transition to `Ready`.
#[inline(always)]
pub fn tcb_fault_reply_restart_at(tcb_cptr: u64, new_rip: u64) -> Result<(), u64> {
    tcb_fault_reply(tcb_cptr, FAULT_REPLY_RESTART_AT, new_rip, 0, 0, 0, 0)
}

/// `FAULT_REPLY_PATCH_CONTEXT` — patch selected snapshot fields per
/// `mask` (`FAULT_PATCH_*`) and transition to `Ready`. An argument for
/// an unselected field must be `0`.
#[inline(always)]
pub fn tcb_fault_reply_patch_context(
    tcb_cptr: u64,
    mask: u64,
    rip: u64,
    rsp: u64,
    rflags: u64,
    rax: u64,
) -> Result<(), u64> {
    tcb_fault_reply(
        tcb_cptr,
        FAULT_REPLY_PATCH_CONTEXT,
        mask,
        rip,
        rsp,
        rflags,
        rax,
    )
}

// ── IRQ + I/O port (rows 31–32, 36) ───────────────────────────────────
//
// The driver-domain IRQ protocol (contract §7): `interrupt_bind` a
// singleton Interrupt cap to a Notification, drain deliveries with
// `wait`, re-arm the line with `irq_ack` (mask-on-arrival → ack).

/// Install `ioport_cptr`'s port range on the TCB bound to `tcb_cptr`
/// (max 4 ranges, idempotent). Tcb+WRITE + isolation; IoPort+READ.
#[inline(always)]
pub fn ioport_enable(tcb_cptr: u64, ioport_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_IOPORT_ENABLE, tcb_cptr, ioport_cptr, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Bind the singleton IRQ named by `interrupt_cptr` to
/// `notification_cptr`; deliveries signal the notification with
/// `badge` as the bits word. Interrupt+READ; Notification+WRITE.
/// The cap's range must be exactly one line — subdivide multi-line
/// ranges with `cnode_mint` first (R0.8 §5).
#[inline(always)]
pub fn interrupt_bind(
    interrupt_cptr: u64,
    notification_cptr: u64,
    badge: u64,
) -> Result<(), u64> {
    let ret = unsafe {
        syscall(
            SYS_INTERRUPT_BIND,
            interrupt_cptr,
            notification_cptr,
            badge,
            0,
            0,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Acknowledge (unmask) the bound line of singleton `interrupt_cptr`
/// after the handler drained the notification.
#[inline(always)]
pub fn irq_ack(interrupt_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_IRQ_ACK, interrupt_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// A-EXP-IRQ-1 (row 88, renumbered 87→88 at corr-exp-irq) `SYS_IRQ_CONTROL` — mint the per-line
/// IrqHandler object (a singleton `Interrupt` cap) into `out_slot`
/// and bind its IOAPIC line to `notification_cptr` in one door.
///
/// `control_cptr` is the IRQ authority: an Interrupt cap with GRANT
/// whose encoded range covers `line = vector - 32` (the bootstrap
/// global cap, a minted sub-range, or a claim-minted singleton).
/// `vector` is the IDT vector — servable window 33..=151 (IOAPIC
/// lines 1..=119); `badge` must be nonzero (the kernel stamps it into
/// the binding — the ISR ORs only the recorded badge).
///
/// The binding installs masked; `irq_ack` on the minted handler
/// re-arms the line. `Err` carries the typed `SYS_ERR_IRQ_*` band —
/// `SYS_ERR_IRQ_VECTOR` (vector outside the servable window),
/// `SYS_ERR_IRQ_BADGE` (badge=0), `SYS_ERR_IRQ_BOUND` (line already
/// bound), `SYS_ERR_IRQ_DENIED` (cap/authority/registry refusal).
#[inline(always)]
pub fn irq_control(
    control_cptr: u64,
    vector: u64,
    notification_cptr: u64,
    badge: u64,
    out_slot: u64,
) -> Result<(), u64> {
    let ret = unsafe {
        syscall7(
            SYS_IRQ_CONTROL,
            control_cptr,
            vector,
            notification_cptr,
            badge,
            0,
            out_slot,
            0,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

// ── DMA domains (rows 60–66) ──────────────────────────────────────────
//
// Typed `SYS_ERR_DMA_*` band (`u64::MAX-6 ..= u64::MAX-8`) plus generic
// `u64::MAX` for cap-plumbing failures; `Err` carries the raw code.

/// Create a `DmaDomain` from an `Authority` cap with grant class
/// `AUTHORITY_GRANT_DEVICE_DMA` or `AUTHORITY_GRANT_VM_HOSTING` (or a
/// `Vm` cap, WRITE), installed at `dest_slot` of the CNode addressed by
/// `dest_cnode_cptr` (`0` = own root). Returns the 1-based domain id.
#[inline(always)]
pub fn dma_domain_create(
    authority_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: u64,
) -> Result<u64, u64> {
    let ret = unsafe {
        syscall(
            SYS_DMA_DOMAIN_CREATE,
            authority_cptr,
            dest_cnode_cptr,
            dest_slot,
            0,
            0,
        )
    };
    // Error band check mirrors vm_create: a valid domain id is a small
    // 1-based index; every reachable failure is `SYS_ERR_DMA_*` or
    // `u64::MAX`, all `>= SYS_ERR_DMA_INVALID`.
    if ret >= SYS_ERR_DMA_INVALID {
        Err(ret)
    } else {
        Ok(ret)
    }
}

/// Cooperative pre-revocation quiesce — the DMA teardown ordering rule
/// (R0.8 §4.2: quiesce + containment precede `Revoked`).
#[inline(always)]
pub fn dma_domain_quiesce(domain_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_DMA_DOMAIN_QUIESCE, domain_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Map `frame_cptr` into `domain_cptr` at `iova` for `len` bytes with
/// `perms` (DMA read/write bits). **Argument order is the ratified
/// non-obvious one (R0.6 §2.6, F-6): RSI=iova precedes RDX=frame_cptr —
/// do not transpose** (pinned by `abi_gates`). iova+len page-aligned,
/// nonzero, non-overlapping, `len <= frame size`.
#[inline(always)]
pub fn dma_map(
    domain_cptr: u64,
    iova: u64,
    frame_cptr: u64,
    len: u64,
    perms: u64,
) -> Result<(), u64> {
    let ret = unsafe {
        syscall(
            SYS_DMA_MAP,
            domain_cptr,
            iova, // RSI — iova (ratified order; not the frame)
            frame_cptr, // RDX — frame_cptr
            len,
            perms,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Remove the mapping at `iova` for `len` bytes from `domain_cptr`.
#[inline(always)]
pub fn dma_unmap(domain_cptr: u64, iova: u64, len: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_DMA_UNMAP, domain_cptr, iova, len, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Attach `device_cptr` (a `VirtioDevice`+READ device handle) to
/// `domain_cptr`. The device argument travels in **R8** (contract §3.6
/// item 10). Host/virtio+broker profile only — other builds return
/// `SYS_ERR_DMA_UNSUPPORTED`.
#[inline(always)]
pub fn dma_attach_device(domain_cptr: u64, device_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_DMA_ATTACH_DEVICE, domain_cptr, 0, 0, 0, device_cptr) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Detach `device_cptr` from `domain_cptr` (device cptr in R8 as in
/// `dma_attach_device`).
#[inline(always)]
pub fn dma_detach_device(domain_cptr: u64, device_cptr: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_DMA_DETACH_DEVICE, domain_cptr, 0, 0, 0, device_cptr) };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Fetch the recorded DMA fault of `domain_cptr`, if any. On success
/// returns `(reason, iova, device_attachment_id)` — the register
/// outputs RSI/RDX/R10 (contract §3.6 item 8). `Err(u64::MAX)` means no
/// fault is recorded; a typed `SYS_ERR_DMA_*` is a real failure.
#[inline(always)]
pub fn dma_domain_getfault(domain_cptr: u64) -> Result<(u64, u64, u64), u64> {
    let mut ret: u64;
    let mut reason: u64 = 0;
    let mut iova: u64 = 0;
    let mut device_attachment_id: u64 = 0;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_DMA_DOMAIN_GETFAULT => ret,
            in("rdi") domain_cptr,
            lateout("rsi") reason,
            lateout("rdx") iova,
            lateout("r10") device_attachment_id,
            // F-22-10 (22.4d): zero the extended/reserved inputs the
            // outputs don't claim so no caller state leaks across.
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    if ret == 0 {
        Ok((reason, iova, device_attachment_id))
    } else {
        Err(ret)
    }
}

// ── Scheduling policy (rows 35, 37) — SystemManager surface ──────────
//
// Not part of the driver-domain/VMM consuming set; wrapped for surface
// completeness (F-22-9 closure).

/// Inject a dynamic scheduling `PolicyRules` update through a
/// `Policy`+WRITE cap (`policy_cptr`). `rules` is read through a user
/// pointer (RSI). The target thread is named by a `Tcb`+WRITE cap
/// (`tcb_cptr`, RDX); `rules.target_tid` must equal the cap's bound
/// TID — it is checked, never used for lookup (d-CG-1).
#[inline(always)]
pub fn policy_inject(policy_cptr: u64, rules: &PolicyRules, tcb_cptr: u64) -> Result<(), u64> {
    let ret = unsafe {
        syscall(
            SYS_POLICY_INJECT,
            policy_cptr,
            rules as *const PolicyRules as u64,
            tcb_cptr,
            0,
            0,
        )
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Migrate the thread bound to `tcb_cptr` (`Tcb`+WRITE, R10) to
/// `target_cpu` under a `Policy`+WRITE cap. `target_tid` must equal the
/// cap's bound TID — it is checked, never used for lookup (d-CG-1).
#[inline(always)]
pub fn tcb_migrate(
    policy_cptr: u64,
    tcb_cptr: u64,
    target_tid: u64,
    target_cpu: u64,
) -> Result<(), u64> {
    let ret = unsafe {
        syscall(SYS_TCB_MIGRATE, policy_cptr, target_tid, target_cpu, tcb_cptr, 0)
    };
    if ret == 0 { Ok(()) } else { Err(ret) }
}

/// Exit the current process with status 0.  This syscall does not
/// return on success.
#[inline(always)]
pub fn process_exit() -> ! {
    exit(0)
}

/// ADR-0013: exit the current process carrying `code` — the kernel
/// records `EXITED<<32 | code` as the thread's kernel-carried status,
/// readable (once) by a holder of this thread's TCB cap via
/// `tcb_exit_status`. Never returns on success.
#[inline(always)]
pub fn exit(code: i32) -> ! {
    // The kernel can refuse the exit BEFORE commit: the cspace teardown runs
    // its fail-closed preflights first (the A3 TCB-ordering gate and the
    // shared-sibling gate) and rolls the speculative exit back --
    // `release_pending_exit` in kernel/src/syscall/mod.rs -- then returns
    // u64::MAX. A refusal is a supported outcome, so this fallback owes it a
    // defined continuation.
    //
    // F-L4-EXIT-1: this fallback used to execute `hlt`. HLT is PRIVILEGED;
    // at CPL3 it raises #GP(0) with err=0 and can never "hang" an
    // unprivileged thread -- it can only fault it. Every refused exit was
    // therefore filed as a ring-3 crash (`[USERFAULT] ring-3 fault ...
    // (vector=13 ...)`) and the thread was parked as Faulted: an
    // orderly-shutdown refusal dressed up as a fault. Reproduced verbatim in
    // 8 recorded carrier logs (w19-second-boot, w21-cf9-reset,
    // w23-irq-storm, w25-exit-freeze and the L4 TCG leg); only the RIP moved
    // with the ELF.
    //
    // Bounded cooperative retry, then a non-privileged park. The retry is
    // bounded because a *stable* refusal (e.g. a domain that never deletes a
    // helper thread's TCB cap before exiting -- the observed vmm_smoke
    // watchdog case) would otherwise re-enter a kernel that serial-prints on
    // every refusal, unbounding the evidence log. The bound also keeps this
    // from becoming a CPU-burning spin on the stable path.
    let mut attempt = 0u32;
    while attempt < EXIT_REFUSAL_RETRIES {
        unsafe {
            syscall(SYS_PROCESS_EXIT, code as u32 as u64, 0, 0, 0, 0);
        }
        // `SYS_YIELD` hands the timeslice to whichever thread owns the cap
        // blocking the teardown, so a transient ordering refusal can resolve
        // on a later attempt instead of becoming a phantom crash.
        yield_now();
        attempt += 1;
    }
    // Still refused: park without faulting and without re-entering the
    // kernel. `pause` is unprivileged at every CPL, so unlike `hlt` this
    // actually hangs. The thread stays Inactive-equivalent rather than being
    // recorded as Faulted; the real repair is at the domain (delete the
    // helper TCB before exiting).
    loop {
        core::hint::spin_loop();
    }
}

/// F-L4-EXIT-1: how many times `exit` re-issues `SYS_PROCESS_EXIT` after a
/// pre-commit refusal before parking. Bounded so a *stable* refusal cannot
/// unbound the kernel evidence log (the kernel prints per refusal).
const EXIT_REFUSAL_RETRIES: u32 = 8;

/// ADR-0013: read-and-consume the kernel-carried exit-status word of
/// the thread `tcb_cptr` is bound to (or was unbound from — a dead
/// breadcrumb still authenticates the holder). `Some(word)` =
/// `class<<32 | code` on the first read after the terminal
/// transition; `None` for a live thread, an already-reaped record, or
/// a cap with no binding.
#[inline(always)]
pub fn tcb_exit_status(tcb_cptr: u64) -> Option<u64> {
    let ret = unsafe { syscall(SYS_TCB_EXIT_STATUS, tcb_cptr, 0, 0, 0, 0) };
    if ret == u64::MAX {
        None
    } else {
        Some(ret)
    }
}

/// Track-U B1 (SPAWN-RUNV): drive the pm door's RUNV + staged ARG
/// pushes on an already HELLO-bound epoch. `ep` is the bound pm door
/// cap; `name` is the `user-<name>.elf` member name (the RUN name
/// field); `argv[0]` carries the program name by POSIX convention,
/// `envp` entries are `NAME=value`. Returns the door's reply word
/// verbatim — `ACK | pid<<32` on the commit, the ERR word on the
/// first refusal. Every entry is pre-validated against the contract
/// bounds before the RUNV goes out, so the wire can never carry a
/// shape the door must refuse mid-stage; a refused push still
/// returns the door's ERR (the stage already lapsed door-side).
pub fn spawn_runv(ep: u64, name: &str, argv: &[&[u8]], envp: &[&[u8]]) -> u64 {
    use veridian_shared::spawn_contract as sc;

    // Client-side pre-validation — the door refuses the same shapes
    // typed, but refusing here means the armed stage never waits on
    // an entry the client could never have produced.
    if argv.is_empty()
        || argv.len() > sc::SPAWN_ARGV_MAX
        || envp.len() > sc::SPAWN_ENVP_MAX
        || name.len() > sc::SPAWN_MAX_NAME_BYTES
    {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
    }
    for (i, entry) in argv.iter().chain(envp.iter()).enumerate() {
        let mut probe = [0u64; sc::SPAWN_ARG_FIELD_WORDS];
        if entry.len() >= sc::SPAWN_ARG_BYTES || !sc::spawn_entry_pack(entry, &mut probe) {
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
        }
        if i >= argv.len() && !entry.iter().position(|&b| b == b'=').is_some_and(|p| p >= 1) {
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
        }
    }

    let mut msg = MessageRegisters::new();
    msg.words[0] = sc::SPAWN_OP_RUNV;
    // The name field is the ServiceName wire shape — little-endian
    // bytes across 4 words, NUL-padded — packed inline so this file
    // carries no `ipc` module dependency (the host-suite path-mount
    // compiles this file without `crate::ipc`).
    let nb = name.as_bytes();
    for i in 0..4 {
        let mut w = 0u64;
        for j in 0..8 {
            let idx = i * 8 + j;
            if idx < nb.len() {
                w |= (nb[idx] as u64) << (j * 8);
            }
        }
        msg.words[1 + i] = w;
    }
    msg.words[5] = argv.len() as u64;
    msg.words[6] = envp.len() as u64;
    msg.info.length = 8;
    let mut out = RecvOutput::new();
    ipc_call(ep, &msg, &mut out, 0);
    let (class, total) = sc::spawn_reply_split(out.words[0]);
    if class != sc::SPAWN_OP_ACK || total != (argv.len() + envp.len()) as u64 {
        return out.words[0];
    }
    let mut seq = 0u64;
    for entry in argv.iter().chain(envp.iter()) {
        let mut amsg = MessageRegisters::new();
        amsg.words[0] = sc::SPAWN_OP_ARG;
        amsg.words[1] = seq;
        let mut afield = [0u64; sc::SPAWN_ARG_FIELD_WORDS];
        if !sc::spawn_entry_pack(entry, &mut afield) {
            // unreachable — pre-validated above — but refuse honestly
            // rather than push a zeroed field.
            return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
        }
        amsg.words[2] = afield[0];
        amsg.words[3] = afield[1];
        amsg.words[4] = afield[2];
        amsg.words[5] = afield[3];
        amsg.info.length = 8;
        ipc_call(ep, &amsg, &mut out, 0);
        let (class, payload) = sc::spawn_reply_split(out.words[0]);
        if class != sc::SPAWN_OP_ACK {
            return out.words[0];
        }
        seq += 1;
        if seq < total as u64 {
            // Non-final pushes acknowledge with the next expected seq.
            if payload != seq {
                return out.words[0];
            }
        }
    }
    out.words[0]
}

/// `SPAWN_OP_RUN` — the contract's v1 arm: a bare program name and no
/// ARG stage, so pm's `op_run` spawns through `spawn_named(..., None)`
/// and the child reads the honest `argc=0`/`envc=0` v3 record. Kept
/// beside `spawn_runv` for the gate's bare-spawn evidence leg; replies
/// are the shared `SPAWN_OP_ACK|pid` / typed `SPAWN_OP_ERR` shape.
pub fn spawn_run(ep: u64, name: &str) -> u64 {
    use veridian_shared::spawn_contract as sc;

    if name.is_empty() || name.len() > sc::SPAWN_MAX_NAME_BYTES {
        return sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED);
    }
    let mut msg = MessageRegisters::new();
    msg.words[0] = sc::SPAWN_OP_RUN;
    // The name field is the same inline ServiceName wire shape
    // spawn_runv packs — little-endian bytes across 4 words,
    // NUL-padded, no `ipc` module dependency.
    let nb = name.as_bytes();
    for i in 0..4 {
        let mut w = 0u64;
        for j in 0..8 {
            let idx = i * 8 + j;
            if idx < nb.len() {
                w |= (nb[idx] as u64) << (j * 8);
            }
        }
        msg.words[1 + i] = w;
    }
    msg.info.length = 8;
    let mut out = RecvOutput::new();
    ipc_call(ep, &msg, &mut out, 0);
    out.words[0]
}
