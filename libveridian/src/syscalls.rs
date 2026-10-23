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
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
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
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

/// Send an IPC message to an endpoint.
#[inline(always)]
pub fn ipc_send(endpoint: u64, msg: &MessageRegisters) {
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
    for i in 0..msg.info.extra_caps.min(3) {
        if let Some(ref cap) = msg.cap_transfer[i] {
            cptrs[i] = cap.object_ref;
        }
    }
    let cptrs_ptr = if extra_caps > 0 {
        cptrs.as_ptr() as u64
    } else {
        0
    };
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SEND => _,
            inout("rdi") endpoint => _,
            inout("rsi") msg.words[0] => _,
            inout("rdx") msg.info.label => _,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inout("r9") extra_caps => _,
            inout("r12") cptrs_ptr => _,
            in("r15") 0u64, // C1: block forever — never arm a deadline from stale user r15
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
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
            inout("r14") out as *mut RecvOutput as u64 => _,
            in("r15") 0u64, // C1: block forever — never arm a deadline from stale user r15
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
pub fn ipc_call(endpoint: u64, msg: &MessageRegisters, out: &mut RecvOutput, window: u64) {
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
    for i in 0..msg.info.extra_caps.min(3) {
        if let Some(ref cap) = msg.cap_transfer[i] {
            cptrs[i] = cap.object_ref;
        }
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
            inout("rdi") endpoint => out.badge,
            inout("rsi") msg.words[0] => out.sender_tid,
            inout("rdx") msg.info.label => out.label,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inout("r9") extra_caps => out.extra_caps_count,
            inout("r12") cptrs_ptr => out_cap_slots_ptr,
            inout("r13") window => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            in("r15") 0u64, // C1: block forever — never arm a deadline from stale user r15
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    out.words[0] = word0; // Return value of SYS_CALL is word0
    if out.extra_caps_count > 0 {
        out.cap_slots[0] = out_cap_slots_ptr;
    }
}

/// Receive an IPC message utilizing the Zero-Copy IPC Window.
///
/// Kernel ABI (shared/src/syscall_abi.rs): RSI is unused by SYS_RECV;
/// RDX carries the receive window and **R14** carries the optional
/// `RecvOutput` out pointer — the same convention as [`ipc_receive`].
/// (An earlier revision of this wrapper placed `out` in RSI, which the
/// kernel never reads: the copyout was silently dropped, or a stale R14
/// became the destination.)
#[inline(always)]
pub fn ipc_receive_zero_copy(endpoint: u64, out: &mut RecvOutput, window: *mut u8) -> u64 {
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => ret,
            inout("rdi") endpoint => _,
            inout("rsi") 0u64 => _,
            inout("rdx") window as u64 => _, // RDX holds the receive window!
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _, // R14 = out ptr
            in("r15") 0u64, // C1: block forever — never arm a deadline from stale user r15
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
}

/// Reply to the last sender and immediately wait for the next message on an endpoint.
#[inline(always)]
pub fn ipc_reply_recv(
    endpoint: u64,
    msg: &MessageRegisters,
    out: &mut RecvOutput,
    window: u64,
) -> u64 {
    // Kernel ABI (post-T9): the reply direction carries word0 + label +
    // caps only — there is no extra-words channel, and R8 is the RECEIVE
    // WINDOW. Multi-word replies fail closed here instead of being
    // silently dropped at the kernel boundary.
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
    for i in 0..msg.info.extra_caps.min(3) {
        if let Some(ref cap) = msg.cap_transfer[i] {
            cptrs[i] = cap.object_ref;
        }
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
            in("r10") 0u64,
            in("r8") window,
            inout("r9") extra_caps => out.extra_caps_count,
            inout("r12") cptrs_ptr => out_cap_slots_ptr,
            inout("r14") out as *mut RecvOutput as u64 => _,
            in("r15") 0u64, // C1: block forever — never arm a deadline from stale user r15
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

/// Lane-07 lazy liveness: probe a thread's schedulable state by TID
/// (`SYS_TCB_STATE`). Returns the `ThreadState` discriminant for a live
/// thread (Ready/Running/Blocked*/Suspended/Faulted), or `u64::MAX` when
/// the tid names nothing a caller could still reach — absent or recycled
/// slot, a `dying` thread, or a permanently `Inactive` one. Read-only
/// and cap-free: tids are the kernel-delivered identity already exposed
/// as `sender_tid` on every IPC receive.
#[inline(always)]
pub fn tcb_state(tid: u64) -> u64 {
    unsafe { syscall(SYS_TCB_STATE, tid, 0, 0, 0, 0) }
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

/// Configure a managed user thread.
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

/// Start a configured managed user thread.
#[inline(always)]
pub fn tcb_start(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_START, tcb_cptr, 0, 0, 0, 0) }
}

/// Signal a notification object.
#[inline(always)]
pub fn signal(notification_cptr: u64, bits: u64) -> u64 {
    unsafe { syscall(SYS_SIGNAL, notification_cptr, bits, 0, 0, 0) }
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

/// Destroy a VSpace the caller created (`SYS_VSPACE_CREATE` handle in
/// `vspace_phys`). Owner-exact: the kernel destroys only while the
/// registry record still names the caller's CSpace root. Run AFTER
/// revoking the frame caps mapped into it — the revokes do the leaf
/// unmaps against the still-registered record.
#[inline(always)]
pub fn vspace_destroy(vspace_phys: u64) -> u64 {
    unsafe { syscall(SYS_VSPACE_DESTROY, vspace_phys, 0, 0, 0, 0) }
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

/// Print a string to the kernel serial output.
#[inline(always)]
pub fn print(s: &str) {
    unsafe {
        syscall(SYS_PRINT, s.as_ptr() as u64, s.len() as u64, 0, 0, 0);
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
) -> Result<u16, ()> {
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
        Ok(ret as u16)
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

/// Bind an Interrupt capability to a Notification (lane-08 IRQ stage-1).
///
/// Kernel ABI (SYS_INTERRUPT_BIND): RDI = interrupt cap cptr (READ
/// required), RSI = notification cap cptr (WRITE required), RDX =
/// notification badge latched into the waiter's word on delivery.
/// Returns `Ok(())` on success; `Err(())` when the kernel refused the
/// binding (bad caps, IRQ out of range, already bound) — callers must
/// treat `Err` as "stay on the polling path", never as fatal.
#[inline(always)]
pub fn interrupt_bind(irq_cptr: u64, notif_cptr: u64, badge: u64) -> Result<(), ()> {
    let ret = unsafe { syscall(SYS_INTERRUPT_BIND, irq_cptr, notif_cptr, badge, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(()) }
}

/// Acknowledge a bound interrupt line (lane-08 IRQ stage-1).
///
/// Kernel ABI (SYS_IRQ_ACK): RDI = the SAME Interrupt cap cptr used at
/// bind time. For IOAPIC-backed lines this unmasks the redirection
/// entry; for message-signalled (MSI-X) deliveries it is bookkeeping
/// parity only — the kernel skips the unmask because nothing masked the
/// line at dispatch. Always invoked AFTER the used-ring drain in the
/// driver's wait loop (drain-then-ack).
#[inline(always)]
pub fn irq_ack(irq_cptr: u64) -> Result<(), ()> {
    let ret = unsafe { syscall(SYS_IRQ_ACK, irq_cptr, 0, 0, 0, 0) };
    if ret == 0 { Ok(()) } else { Err(()) }
}

/// Bounded `SYS_WAIT` on a notification (lane-08 IRQ stage-1).
///
/// Same ABI as [`wait`] except R15 carries `timeout_us` (0 = block
/// forever, identical to `wait`). Returns the latched notification word
/// on wake, `SYS_ERR_IPC_TIMEOUT` (`u64::MAX - 1`) when the deadline
/// expires, `SYS_ERR_TIMER_EXHAUSTED` (`u64::MAX - 11`) when the core's
/// bounded timer queue cannot take the deadline event at all (the wait
/// is refused before blocking rather than silently unbounded), or
/// `u64::MAX` on cap-lookup failure. A nonzero word latched
/// before the call still returns immediately regardless of the
/// deadline — the timeout only bounds the *blocking* path.
#[inline(always)]
pub fn wait_timeout(notification_cptr: u64, timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_WAIT => ret,
            inout("rdi") notification_cptr => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            in("r15") timeout_us,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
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
/// `auth_cptr` names a `Policy` cap with WRITE — the kernel gates the
/// device claim on that system-manager authority token (same as
/// `SYS_TCB_MIGRATE` / `SYS_POLICY_INJECT`).
pub fn virtio_bind(cnode_cptr: u64, slot: u64, auth_cptr: u64, device_handle: u64) -> Result<(), ()> {
    let ret = unsafe { syscall(SYS_VIRTIO_BIND, cnode_cptr, slot, auth_cptr, device_handle, 0) };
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

/// Create a `Vm` from a broker-granted virtualization-authority
/// `VirtioDevice` capability.  On success, returns the selected backend
/// (`VM_BACKEND_VMX`/`VM_BACKEND_SVM`) and installs the `Vm` cap at
/// `dest_slot` of the root CNode.
#[inline(always)]
pub fn vm_create(authority_cptr: u64, dest_slot: u64, backend_hint: u64) -> Result<u64, u64> {
    let ret = unsafe { syscall(SYS_VM_CREATE, authority_cptr, 0, dest_slot, backend_hint, 0) };
    if ret >= SYS_ERR_VM_UNSUPPORTED {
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
    if ret == u64::MAX {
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

/// Map a 4 KiB backing `Frame` into a `GuestMemory` at `gpa`.
/// `perms` is a bitmask of `GMAP_PERM_*`.
#[inline(always)]
pub fn gmem_map(gmem_cptr: u64, frame_cptr: u64, gpa: u64, perms: u64) -> Result<(), u64> {
    let ret = unsafe { syscall(SYS_GMEM_MAP, gmem_cptr, frame_cptr, gpa, perms, 0) };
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
    if ret == 0 { Ok(()) } else { Err(ret) }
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

/// Exit the current process with status 0.  This syscall does not
/// return on success.
#[inline(always)]
pub fn process_exit() -> ! {
    process_exit_code(0)
}

/// Exit the current process, delivering `status` to the supervisor as
/// the exit-status word.  The status rides in **RDI** (arg1) — the
/// bounded ABI contract is `u32`, fail-closed: a word above
/// `u32::MAX` makes the kernel REFUSE the exit (returns `u64::MAX`
/// before any teardown), never a truncated fake status.  An in-bound
/// word lands on the pending-exit record and the post-switch reaper
/// stamps it onto every surviving TCB object bound to the dying
/// generation, where `SYS_TCB_GET_EXIT_STATUS` reads it post-mortem.
/// This syscall does not return on success (a refusal does — and the
/// hang below then pins the caller, matching any other exit refusal).
#[inline(always)]
pub fn process_exit_code(status: u64) -> ! {
    unsafe {
        syscall(SYS_PROCESS_EXIT, status, 0, 0, 0, 0);
    }
    // If the kernel unexpectedly returns, hang rather than running off
    // the end of a diverging function.
    loop {
        unsafe { core::arch::asm!("hlt", options(nomem, nostack)) };
    }
}

/// Post-mortem exit-status read on a `Tcb` object (lane-03): `Some(s)`
/// when the last generation bound to the object exited via
/// `SYS_PROCESS_EXIT` delivering status `s`; `None` when the object
/// names no recorded exit — a live or never-bound generation, a
/// killed/external teardown, or a cap resolving no live object.  The
/// kernel answers `u64::MAX` for every no-status case and a bounded
/// `u32` for a real status, so the two can never alias.  Meaningful
/// exactly when the binding is dead: the reaper stamps the status
/// before the binding tombstones, so death-implies-readable.
#[inline(always)]
pub fn tcb_exit_status(tcb_cptr: u64) -> Option<u32> {
    let ret = unsafe { syscall(SYS_TCB_GET_EXIT_STATUS, tcb_cptr, 0, 0, 0, 0) };
    if ret == u64::MAX {
        None
    } else {
        Some(ret as u32)
    }
}
