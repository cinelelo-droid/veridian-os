pub use libveridian::syscalls::{syscall, syscall7};
use veridian_shared::syscall_abi::*;

// -- Local constants --
pub(crate) const CPTR_BOOTSTRAP_UNTYPED: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT;
pub(crate) const CPTR_FRAME_UNTYPED: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT;
// wave-a-c5: the evidence-slot bands moved with the gauntlet — only the
// bootstrap masters and the slots the retained infra helpers
// (`nested_endpoint_cptr`, `retype_cnode_into`, `retype_frame_4k_into`,
// `recovery_check_rax`) name stay here; the verifier domain's copy is
// the live evidence layout.
pub(crate) const CPTR_AUX_CNODE: u64 = 16;
pub(crate) const CPTR_AUX_FRAME: u64 = 4;
pub(crate) const AUX_CNODE_ENDPOINT_SLOT: u64 = 1;
pub(crate) const EXPECTED_PATCH_RAX: u64 = 0xDEAD_BEEF_CAFE_F00D;

// Phase 5 Registry Service slot — production (spawn_door + loader).
pub(crate) const CPTR_REGISTRY_ENDPOINT: u64 = 51;

pub(crate) const CPTR_POLICY_CAP: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_POLICY_SLOT;

// `RecvOutput` is now imported from `libveridian`.

// -- Raw syscall (imported from libveridian) --

// -- Convenience wrappers --

pub(crate) fn print(s: &str) {
    let bytes = s.as_bytes();
    unsafe {
        syscall(
            SYS_PRINT,
            bytes.as_ptr() as u64,
            bytes.len() as u64,
            0,
            0,
            0,
        );
    }
}

pub(crate) fn trigger_fault() {
    unsafe { core::arch::asm!("ud2") }
}

pub(crate) fn recovery_spin() -> ! {
    loop {
        yield_now();
    }
}

pub(crate) fn recovery_check_rax() -> ! {
    let observed_rax: u64;
    unsafe {
        core::arch::asm!(
            "mov {}, rax",
            out(reg) observed_rax,
            options(nomem, nostack, preserves_flags)
        );
    }
    if observed_rax != EXPECTED_PATCH_RAX {
        trigger_fault();
    }
    recovery_spin()
}

pub(crate) fn yield_now() {
    unsafe {
        syscall(SYS_YIELD, 0, 0, 0, 0, 0);
    }
}

pub(crate) fn thread_id() -> u64 {
    unsafe { syscall(SYS_THREAD_ID, 0, 0, 0, 0, 0) }
}

pub(crate) fn thread_arg0() -> u64 {
    unsafe { syscall(SYS_THREAD_ARG0, 0, 0, 0, 0, 0) }
}

pub(crate) fn cspace_root_radix() -> u64 {
    unsafe { syscall(SYS_CSPACE_ROOT_RADIX, 0, 0, 0, 0, 0) }
}

pub(crate) fn cspace_max_slot(radix_bits: u64) -> Option<u64> {
    if radix_bits >= 64 {
        return None;
    }
    let slots = 1u64.checked_shl(radix_bits as u32)?;
    slots.checked_sub(1)
}

pub(crate) fn nested_cptr(root_slot: u64, child_slot: u64, root_radix_bits: u64) -> u64 {
    let max_root_slot = match cspace_max_slot(root_radix_bits) {
        Some(v) => v,
        None => return u64::MAX,
    };
    if root_slot > max_root_slot {
        return u64::MAX;
    }
    let shifted_child = match child_slot.checked_shl(root_radix_bits as u32) {
        Some(v) => v,
        None => return u64::MAX,
    };
    root_slot | shifted_child
}

pub(crate) fn nested_endpoint_cptr(root_radix_bits: u64) -> u64 {
    nested_cptr(CPTR_AUX_CNODE, AUX_CNODE_ENDPOINT_SLOT, root_radix_bits)
}

pub(crate) fn send_words(endpoint_cptr: u64, label: u64, words: &[u64]) -> u64 {
    if words.is_empty() || words.len() > 8 {
        return u64::MAX;
    }

    let word0 = words[0];
    let extra = words.len() - 1;
    let extra_ptr = if extra == 0 {
        0
    } else {
        words[1..].as_ptr() as u64
    };
    unsafe {
        syscall7(
            SYS_SEND,
            endpoint_cptr,
            word0,
            label,
            extra as u64,
            extra_ptr,
            0, // no extra caps
            0,
        )
    }
}

/// Send with data words AND capability transfer.
pub(crate) fn send_words_with_caps(
    endpoint_cptr: u64,
    label: u64,
    words: &[u64],
    cap_cptrs: &[u64],
) -> u64 {
    if words.is_empty() || words.len() > 8 {
        return u64::MAX;
    }

    let word0 = words[0];
    let extra = words.len() - 1;
    let extra_ptr = if extra == 0 {
        0
    } else {
        words[1..].as_ptr() as u64
    };
    let num_caps = cap_cptrs.len();
    let caps_ptr = if num_caps == 0 {
        0
    } else {
        cap_cptrs.as_ptr() as u64
    };
    unsafe {
        syscall7(
            SYS_SEND,
            endpoint_cptr,
            word0,
            label,
            extra as u64,
            extra_ptr,
            num_caps as u64,
            caps_ptr,
        )
    }
}

pub(crate) fn recv_word(endpoint_cptr: u64, out: &mut libveridian::types::RecvOutput) -> u64 {
    libveridian::syscalls::ipc_receive(endpoint_cptr, out)
}

pub(crate) fn retype_endpoint(dest_cptr: u64) -> u64 {
    retype_endpoint_from(CPTR_BOOTSTRAP_UNTYPED, dest_cptr)
}

pub(crate) fn retype_endpoint_from(source_cptr: u64, dest_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_ENDPOINT,
            ENDPOINT_SIZE_BITS as u64,
            1,
        )
    }
}

pub(crate) fn retype_cnode_into(dest_cptr: u64, radix_bits: u64) -> u64 {
    retype_cnode_from_into(CPTR_BOOTSTRAP_UNTYPED, dest_cptr, radix_bits)
}

pub(crate) fn retype_cnode_from_into(source_cptr: u64, dest_cptr: u64, radix_bits: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_CNODE,
            radix_bits,
            1,
        )
    }
}

pub(crate) fn retype_cnode() -> u64 {
    retype_cnode_into(CPTR_AUX_CNODE, 6)
}

pub(crate) fn cnode_copy(source_cptr: u64, dest_cnode_cptr: u64, dest_slot: u64) -> u64 {
    unsafe {
        syscall(
            SYS_CNODE_COPY,
            source_cptr,
            dest_cnode_cptr,
            dest_slot,
            0,
            0,
        )
    }
}

pub(crate) fn cnode_mint(
    source_cptr: u64,
    dest_cnode_cptr: u64,
    dest_slot: u64,
    new_rights: u32,
    badge: u64,
) -> u64 {
    unsafe {
        syscall(
            SYS_CNODE_MINT,
            source_cptr,
            dest_cnode_cptr,
            dest_slot,
            new_rights as u64,
            badge,
        )
    }
}

pub(crate) fn cnode_move(source_cptr: u64, dest_cnode_cptr: u64, dest_slot: u64) -> u64 {
    unsafe {
        syscall(
            SYS_CNODE_MOVE,
            source_cptr,
            dest_cnode_cptr,
            dest_slot,
            0,
            0,
        )
    }
}

pub(crate) fn cnode_revoke(target_cptr: u64) -> u64 {
    unsafe { syscall(SYS_CNODE_REVOKE, target_cptr, 0, 0, 0, 0) }
}

/// IPC-FASE4 (badge-authenticated signals): SYS_SIGNAL now ORs the
/// used cap's own badge — a caller wanting `bits` mints a scratch
/// badged copy into INIT_SIGNAL_SCRATCH_SLOT, signals it, and
/// revokes it. Init holds ALL-rights originals (GRANT intact), so
/// the scratch mint always lands. The single consumer is the
/// boot-time choreo doorbell — serialized by boot order, no lock.
pub(crate) const INIT_SIGNAL_SCRATCH_SLOT: u64 = 55;

pub(crate) fn sys_signal(notif_cptr: u64, bits: u64) -> u64 {
    if cnode_mint(
        notif_cptr,
        veridian_shared::slot_layout::BOOTSTRAP_ROOT_SELF_SLOT,
        INIT_SIGNAL_SCRATCH_SLOT,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        bits,
    ) == u64::MAX
    {
        return u64::MAX;
    }
    let ret = unsafe { syscall(SYS_SIGNAL, INIT_SIGNAL_SCRATCH_SLOT, 0, 0, 0, 0) };
    let _ = cnode_revoke(INIT_SIGNAL_SCRATCH_SLOT);
    ret
}

pub(crate) fn sys_wait(notif_cptr: u64) -> u64 {
    unsafe { syscall(SYS_WAIT, notif_cptr, 0, 0, 0, 0) }
}

/// Request a scheduler migration through the already-provisioned Policy
/// capability. `tcb_cptr` names the target thread's Tcb cap in the
/// caller's CSpace (d-CG-1); `target_tid` must equal its bound TID.
pub(crate) fn tcb_migrate(tcb_cptr: u64, target_tid: u64, target_cpu: u64) -> u64 {
    unsafe {
        syscall(
            SYS_TCB_MIGRATE,
            CPTR_POLICY_CAP,
            target_tid,
            target_cpu,
            tcb_cptr,
            0,
        )
    }
}

pub(crate) fn tcb_set_fault_handler(tcb_cptr: u64, endpoint_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_SET_FAULT_HANDLER, tcb_cptr, endpoint_cptr, 0, 0, 0) }
}

pub(crate) fn tcb_fault_reply(tcb_cptr: u64, action: u64) -> u64 {
    unsafe { syscall7(SYS_TCB_FAULT_REPLY, tcb_cptr, action, 0, 0, 0, 0, 0) }
}

pub(crate) fn tcb_fault_reply_restart_at(tcb_cptr: u64, entry: u64) -> u64 {
    unsafe {
        syscall7(
            SYS_TCB_FAULT_REPLY,
            tcb_cptr,
            FAULT_REPLY_RESTART_AT,
            entry,
            0,
            0,
            0,
            0,
        )
    }
}

pub(crate) fn tcb_fault_reply_patch(
    tcb_cptr: u64,
    patch_mask: u64,
    patched_rip: u64,
    patched_rsp: u64,
    patched_rflags: u64,
    patched_rax: u64,
) -> u64 {
    unsafe {
        syscall7(
            SYS_TCB_FAULT_REPLY,
            tcb_cptr,
            FAULT_REPLY_PATCH_CONTEXT,
            patch_mask,
            patched_rip,
            patched_rsp,
            patched_rflags,
            patched_rax,
        )
    }
}

pub(crate) fn tcb_fault_get_snapshot(tcb_cptr: u64, out: &mut FaultSnapshotAbi) -> u64 {
    unsafe {
        syscall7(
            SYS_TCB_FAULT_GET_SNAPSHOT,
            tcb_cptr,
            out as *mut FaultSnapshotAbi as u64,
            0,
            0,
            0,
            0,
            0,
        )
    }
}

pub(crate) fn retype_notification(dest_cptr: u64) -> u64 {
    retype_notification_from(CPTR_BOOTSTRAP_UNTYPED, dest_cptr)
}

pub(crate) fn retype_notification_from(source_cptr: u64, dest_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_NOTIFICATION,
            NOTIFICATION_SIZE_BITS as u64,
            1,
        )
    }
}

pub(crate) fn retype_frame_4k_into(dest_cptr: u64) -> u64 {
    retype_frame_4k_from_into(CPTR_BOOTSTRAP_UNTYPED, dest_cptr)
}

pub(crate) fn retype_frame_4k_from_into(source_cptr: u64, dest_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_FRAME,
            FRAME_4K_SIZE_BITS as u64,
            1,
        )
    }
}

pub(crate) fn retype_frame_4k() -> u64 {
    retype_frame_4k_into(CPTR_AUX_FRAME)
}

/// G8 (architect ruling): a 2 MiB frame mint — the grant's hugepage
/// granularity. The retype aligns the untyped's watermark to the frame
/// size, so a successful return implies a 2 MiB-aligned phys_base.
pub(crate) fn retype_frame_2m_from_into(source_cptr: u64, dest_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_FRAME,
            FRAME_2M_SIZE_BITS as u64,
            1,
        )
    }
}

pub(crate) fn retype_tcb(dest_cptr: u64) -> u64 {
    retype_tcb_from(CPTR_BOOTSTRAP_UNTYPED, dest_cptr)
}

pub(crate) fn retype_tcb_from(source_cptr: u64, dest_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_TCB,
            TCB_SIZE_BITS as u64,
            1,
        )
    }
}

pub(crate) fn frame_map(frame_cptr: u64, user_vaddr: u64, map_flags: u64) -> u64 {
    unsafe { syscall(SYS_FRAME_MAP, frame_cptr, user_vaddr, map_flags, 0, 0) }
}

pub(crate) fn frame_unmap(frame_cptr: u64) -> u64 {
    unsafe { syscall(SYS_FRAME_UNMAP, frame_cptr, 0, 0, 0, 0) }
}

pub(crate) fn frame_protect(frame_cptr: u64, map_flags: u64) -> u64 {
    unsafe { syscall(SYS_FRAME_PROTECT, frame_cptr, map_flags, 0, 0, 0) }
}

pub(crate) fn tcb_bind_current(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_BIND_CURRENT, tcb_cptr, 0, 0, 0, 0) }
}

pub(crate) fn tcb_set_priority(tcb_cptr: u64, priority: u64) -> u64 {
    unsafe { syscall(SYS_TCB_SET_PRIORITY, tcb_cptr, priority, 0, 0, 0) }
}

pub(crate) fn tcb_bind_thread(tcb_cptr: u64, tid: u64) -> u64 {
    unsafe { syscall(SYS_TCB_BIND_THREAD, tcb_cptr, tid, 0, 0, 0) }
}

pub(crate) fn tcb_suspend(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_SUSPEND, tcb_cptr, 0, 0, 0, 0) }
}

pub(crate) fn tcb_resume(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_RESUME, tcb_cptr, 0, 0, 0, 0) }
}

pub(crate) fn tcb_configure(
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

/// TCB_CONFIGURE with an explicit initial RDI (extended arg6/R9) — the
/// R0.8 §3 entry-register delivery channel used by driver-domain spawns
/// to hand the DDENV page vaddr to the child's first instruction.
/// Rides the libveridian sibling — the frozen R9 arg is expressible
/// there, so no private `syscall7` arm remains here.
pub(crate) fn tcb_configure_rdi(
    tcb_cptr: u64,
    entry: u64,
    user_stack_top: u64,
    vspace_root: u64,
    cspace_root_cptr: u64,
    initial_rdi: u64,
) -> u64 {
    libveridian::syscalls::tcb_configure_rdi(
        tcb_cptr,
        entry,
        user_stack_top,
        vspace_root,
        cspace_root_cptr,
        initial_rdi,
    )
}

pub(crate) fn tcb_start(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_START, tcb_cptr, 0, 0, 0, 0) }
}

pub(crate) fn tcb_create(tcb_cptr: u64, user_arg0: u64) -> u64 {
    unsafe { syscall(SYS_TCB_CREATE, tcb_cptr, user_arg0, 0, 0, 0) }
}

pub(crate) fn tcb_delete(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_DELETE, tcb_cptr, 0, 0, 0, 0) }
}

/// ADR-0013: read-and-consume the kernel-carried exit-status word of
/// the thread `tcb_cptr` is (or was — a dead breadcrumb still
/// authenticates the holder) bound to. `class<<32 | code` on the
/// first read after the terminal transition; `u64::MAX` for a live
/// thread, an already-reaped record, or an unbound cap.
pub(crate) fn tcb_exit_status(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_EXIT_STATUS, tcb_cptr, 0, 0, 0, 0) }
}

pub(crate) fn vspace_create() -> u64 {
    unsafe { syscall(SYS_VSPACE_CREATE, 0, 0, 0, 0, 0) }
}

pub(crate) fn vspace_map_frame(
    frame_cptr: u64,
    vspace_phys: u64,
    user_vaddr: u64,
    map_flags: u64,
) -> u64 {
    unsafe {
        syscall(
            SYS_VSPACE_MAP_FRAME,
            frame_cptr,
            vspace_phys,
            user_vaddr,
            map_flags,
            0,
        )
    }
}
