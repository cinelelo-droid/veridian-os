pub use libveridian::syscalls::{syscall, syscall7};
use veridian_shared::syscall_abi::*;

// -- Local constants --
pub(crate) const CPTR_BOOTSTRAP_UNTYPED: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT;
pub(crate) const CPTR_FRAME_UNTYPED: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT;
/// LANE-09 spawn-pool cycle model: the dedicated reset-capable untyped
/// every `spawn_component` mortal object carves from. When the last
/// generation is reaped, `SYS_UNTYPED_RESET` zeroes its watermark and
/// the next cycle gets a fresh 4 MiB (frameut.rs shadows it; slot 23
/// keeps the non-resettable misc/one-off consumers — and the row TCBs,
/// which are immortal and would pin the reset check forever).
pub(crate) const CPTR_SPAWN_UNTYPED: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT;
pub(crate) const CPTR_IPC_ENDPOINT: u64 = 11;
pub(crate) const CPTR_AUX_CNODE: u64 = 16;
pub(crate) const CPTR_AUX_FRAME: u64 = 4;
pub(crate) const CPTR_AUX_TCB: u64 = 5;
pub(crate) const CPTR_AUX_TCB_TEST: u64 = 6;
pub(crate) const CPTR_AUX_TCB_MANAGED: u64 = 7;
pub(crate) const CPTR_MINT_ENDPOINT: u64 = 8;
pub(crate) const CPTR_MOVED_ENDPOINT: u64 = 9;
pub(crate) const CPTR_IPC_CAP_ENDPOINT: u64 = 10;
pub(crate) const CPTR_NOTIFICATION: u64 = 12;
pub(crate) const CPTR_FAULT_ENDPOINT: u64 = 13;
pub(crate) const CPTR_CROSS_ENDPOINT: u64 = 14;
pub(crate) const CPTR_AUX_TCB_CROSS: u64 = 15;
pub(crate) const AUX_CNODE_ENDPOINT_SLOT: u64 = 1;
pub(crate) const AUX_CNODE_CROSS_ENDPOINT_SLOT: u64 = 2;
pub(crate) const AUX_CNODE_FRAME_NO_SHARE_SLOT: u64 = 3;
pub(crate) const AUX_CNODE_FRAME_SHARE_SLOT: u64 = 4;
// 0x6000_0000_0000 is reserved for initramfs/safetensors payload mappings.
pub(crate) const TEST_FRAME_VADDR: u64 = 0x0000_6100_0000_0000;
pub(crate) const TEST_FRAME_VADDR_ALT: u64 = TEST_FRAME_VADDR + 0x1000;
pub(crate) const TEST_FRAME_VADDR_CROSS: u64 = TEST_FRAME_VADDR + 0x2000;
pub(crate) const EXPECTED_PATCH_RAX: u64 = 0xDEAD_BEEF_CAFE_F00D;
pub(crate) const CROSS_CMD_MAP_NO_SHARE: u64 = 1;
pub(crate) const CROSS_CMD_MAP_SHARE: u64 = 2;
pub(crate) const CROSS_CMD_PROTECT_SHARE_RO: u64 = 3;
pub(crate) const CROSS_CMD_UNMAP_SHARE: u64 = 4;
pub(crate) const CROSS_RESP_MAGIC: u64 = 0x4352_4F53_535F_5245;
pub(crate) const ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST: bool =
    cfg!(feature = "experimental-multiprocess");
// Lane-07: moved off slot 32 — `AGENT_MEM_UNTYPED_SLOTS` (shared ABI,
// `syscall_abi.rs`) installed its sixth agent-memory untyped there
// (96c156ea98), so `SYS_RETYPE` into 32 now fails `destination slot
// already occupied`. 44 sits in the free band between the echo
// code-frame block (35 + ECHO_CODE_MAX_PAGES=8 → 35..=42) and the
// registry block at 51.
pub(crate) const CPTR_ECHO_ENDPOINT: u64 = 44;
pub(crate) const CPTR_ECHO_TCB: u64 = 33;
pub(crate) const CPTR_ECHO_CSPACE_ROOT: u64 = 34;
pub(crate) const CPTR_ECHO_CODE_FRAME_BASE: u64 = 35;
pub(crate) const ECHO_CODE_MAX_PAGES: usize = 8;
pub(crate) const ECHO_LABEL: u64 = 0xEC_0000;
pub(crate) const ECHO_NEG_LABEL: u64 = 0xEC_0001;
pub(crate) const ECHO_MAGIC: u64 = 0xEC_CAFE_BABE;
pub(crate) const ECHO_SERVICE_ENDPOINT_SLOT: u64 = 2; // Was 1, now 2 because 1 is Registry
pub(crate) const ECHO_SENDONLY_ENDPOINT_SLOT: u64 = 3;
pub(crate) const ECHO_SERVICE_NEGATIVE_PROBE_CPTR: u64 = CPTR_FAULT_ENDPOINT;

// Phase 5 Registry Service slots
pub(crate) const CPTR_REGISTRY_ENDPOINT: u64 = 51;
pub(crate) const CPTR_REGISTRY_TCB: u64 = 52;
pub(crate) const CPTR_REGISTRY_CSPACE_ROOT: u64 = 53;
pub(crate) const CPTR_REGISTRY_CODE_FRAME_BASE: u64 = 54;
pub(crate) const CPTR_REGISTRY_REPLY_ENDPOINT: u64 = 70;
pub(crate) const REGISTRY_CODE_MAX_PAGES: usize = 8;

// Embedded multi-process validation registry slots. These stay separate from
// CPTR_REGISTRY_ENDPOINT because slot 51 is the public initramfs registry.elf
// endpoint used by loader-spawned agents.
pub(crate) const CPTR_TEST_REGISTRY_ENDPOINT: u64 = 120;
pub(crate) const CPTR_TEST_REGISTRY_TCB: u64 = 121;
pub(crate) const CPTR_TEST_REGISTRY_CSPACE_ROOT: u64 = 122;
pub(crate) const CPTR_TEST_REGISTRY_CODE_FRAME_BASE: u64 = 123;
pub(crate) const CPTR_TEST_REGISTRY_REPLY_ENDPOINT: u64 = 131;
pub(crate) const CPTR_TEST_REGISTRY_FAULT_ENDPOINT: u64 = 132;
pub(crate) const CPTR_TEST_REGISTRY_RODATA_FRAME_BASE: u64 = 1200;
pub(crate) const CPTR_TEST_ECHO_RODATA_FRAME_BASE: u64 = 1300;
pub(crate) const TEST_REGISTRY_PAGER_SLOT: u64 = 31;

// Standardized Child Process CSpace Slots

// Phase 7 dedicated slots (start from 48 to avoid conflicts)
pub(crate) const CPTR_P7_FAULT_ENDPOINT: u64 = 80;
pub(crate) const CPTR_P7_IOPORT_MINTED: u64 = 81;
pub(crate) const CPTR_P7_IRQ_NOTIF: u64 = 82;
pub(crate) const CPTR_P7_IRQ_CAP: u64 = 83;
pub(crate) const CPTR_P7_FAST_ENDPOINT: u64 = 84;
pub(crate) const CPTR_P7_FAST_TCB: u64 = 85;
pub(crate) const CPTR_AI_TCB: u64 = 86;
pub(crate) const CPTR_POLICY_CAP: u64 = veridian_shared::slot_layout::BOOTSTRAP_ROOT_POLICY_SLOT;

// Keyboard driver slots
pub(crate) const CPTR_KB_IOPORT: u64 = 90;
pub(crate) const CPTR_KB_IRQ: u64 = 91;
pub(crate) const CPTR_KB_NOTIF: u64 = 92;
pub(crate) const CPTR_KB_TCB: u64 = 93;

// Serial input driver slots (COM1 polled bridge into the console queue)
pub(crate) const CPTR_SERIAL_TCB: u64 = 116;
pub(crate) const CPTR_SERIAL_IOPORT: u64 = 117;
// Private, never-signalled notification the serial-in poller blocks on
// with an R15 deadline between COM1 polls (a timed sleep, so the 140-band
// poller parks instead of yield-spinning over every lower-band thread on
// its core). Slot 118 is otherwise unused in init's CSpace.
pub(crate) const CPTR_SERIAL_POLL_NOTIF: u64 = 118;

// Shared memory IPC slots
pub(crate) const _CPTR_SHMEM_VSPACE: u64 = 68;
pub(crate) const CPTR_SHMEM_TCB: u64 = 95;
pub(crate) const CPTR_SHMEM_CSPACE_ROOT: u64 = 96;
pub(crate) const CPTR_SHMEM_FRAME: u64 = 97;
pub(crate) const CPTR_SHMEM_CODE_FRAME_BASE: u64 = 98;
pub(crate) const CPTR_SHMEM_NOTIF_P2C: u64 = 114;
pub(crate) const CPTR_SHMEM_NOTIF_C2P: u64 = 115;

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

/// Lane-07 lifecycle: like `send_words` but arms the IPC deadline in
/// R15 — a dead (receive-absent) endpoint blocks the sender at the
/// rendezvous; the deadline converts that into the typed
/// `SYS_ERR_IPC_TIMEOUT` instead of an unbounded wedge.
pub(crate) fn send_words_deadline(
    endpoint_cptr: u64,
    label: u64,
    words: &[u64],
    timeout_us: u64,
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
    let mut ret: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_SEND => ret,
            in("rdi") endpoint_cptr,
            in("rsi") word0,
            in("rdx") label,
            in("r10") extra as u64,
            in("r8") extra_ptr,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r15") timeout_us,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    ret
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

/// `SYS_RECV` with an R15 microsecond deadline: the wake lands the
/// sender's word0, `SYS_ERR_IPC_TIMEOUT` when the deadline fires
/// with the queue still empty, or `u64::MAX` on a hard failure.
/// Mirrors `ipc_receive`'s register contract (badge in rdi, sender
/// in rsi, label in rdx, `RecvOutput` copyout via r14) but arms the
/// C1 timeout -- used where a poll must never wedge (the gcp exec
/// agent's goodbye-pop interleave, lane-05 round-3).
pub(crate) fn recv_word_deadline(
    endpoint_cptr: u64,
    out: &mut libveridian::types::RecvOutput,
    timeout_us: u64,
) -> u64 {
    let mut word0: u64;
    let mut _badge: u64;
    let mut _sender_tid: u64;
    let mut _label: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => word0,
            inout("rdi") endpoint_cptr => _badge,
            inout("rsi") 0u64 => _sender_tid,
            inout("rdx") 0u64 => _label,
            inout("r14") out as *mut libveridian::types::RecvOutput as u64 => _,
            in("r15") timeout_us,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    out.words[0] = word0;
    word0
}

pub(crate) fn retype_endpoint(dest_cptr: u64) -> u64 {
    retype_endpoint_from(CPTR_BOOTSTRAP_UNTYPED, dest_cptr)
}

/// Lane-03 (spawn-srv): source-parameterized endpoint retype. The
/// dynamic-spawn path draws objects from `CPTR_SPAWN_UNTYPED` (the
/// reset-capable dedicated spawn pool — its shadow lives in
/// `frameut.rs`); boot-time services keep the bootstrap variant above.
pub(crate) fn retype_endpoint_from(source_cptr: u64, dest_cptr: u64) -> u64 {
    let rc = unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_ENDPOINT,
            ENDPOINT_SIZE_BITS as u64,
            1,
        )
    };
    if rc != u64::MAX {
        // LANE-09 r5: charge whichever pool sourced the carve — the
        // shadow dispatch in frameut maps every RAM untyped slot.
        crate::frameut::note_carve_for(source_cptr, ENDPOINT_SIZE_BITS);
    }
    rc
}

pub(crate) fn retype_cnode_into(dest_cptr: u64, radix_bits: u64) -> u64 {
    retype_cnode_from_into(CPTR_BOOTSTRAP_UNTYPED, dest_cptr, radix_bits)
}

/// Lane-03 (spawn-srv): source-parameterized cnode retype (see
/// `retype_endpoint_from`).
pub(crate) fn retype_cnode_from_into(source_cptr: u64, dest_cptr: u64, radix_bits: u64) -> u64 {
    let rc = unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_CNODE,
            radix_bits,
            1,
        )
    };
    if rc != u64::MAX {
        crate::frameut::note_carve_for(source_cptr, radix_bits as u8);
    }
    rc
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

/// LANE-09 spawn-pool cycle reset: ask the kernel to zero `cptr`'s
/// untyped watermark. Returns 0 on reset (the caller then mirrors it
/// via `frameut::note_reset`), `SYS_ERR_UNTYPED_BUSY` while a live
/// registry object still parents on the pool (transient — retry at a
/// later reap edge), `u64::MAX` on a real refusal. The cap itself is
/// never removed — authority survives, only the bump pointer resets.
pub(crate) fn untyped_reset(cptr: u64) -> u64 {
    unsafe { syscall(SYS_UNTYPED_RESET, cptr, 0, 0, 0, 0) }
}

pub(crate) fn sys_signal(notif_cptr: u64, bits: u64) -> u64 {
    unsafe { syscall(SYS_SIGNAL, notif_cptr, bits, 0, 0, 0) }
}

pub(crate) fn sys_wait(notif_cptr: u64) -> u64 {
    unsafe { syscall(SYS_WAIT, notif_cptr, 0, 0, 0, 0) }
}

/// Request a scheduler migration through the already-provisioned Policy
/// capability. This does not add or change a syscall ABI.
pub(crate) fn tcb_migrate(target_tid: u64, target_cpu: u64) -> u64 {
    unsafe {
        syscall(
            SYS_TCB_MIGRATE,
            CPTR_POLICY_CAP,
            target_tid,
            target_cpu,
            0,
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
    let rc = unsafe {
        syscall(
            SYS_RETYPE,
            CPTR_BOOTSTRAP_UNTYPED,
            dest_cptr,
            CAP_TYPE_NOTIFICATION,
            NOTIFICATION_SIZE_BITS as u64,
            1,
        )
    };
    if rc != u64::MAX {
        // LANE-09 r5: bootstrap-sourced, but still a real carve — the
        // slot-1 shadow must see it or `mem` under-reports.
        crate::frameut::note_carve_for(CPTR_BOOTSTRAP_UNTYPED, NOTIFICATION_SIZE_BITS);
    }
    rc
}

pub(crate) fn retype_frame_4k_into(dest_cptr: u64) -> u64 {
    retype_frame_4k_from_into(CPTR_BOOTSTRAP_UNTYPED, dest_cptr)
}

pub(crate) fn retype_frame_4k_from_into(source_cptr: u64, dest_cptr: u64) -> u64 {
    let rc = unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_FRAME,
            FRAME_4K_SIZE_BITS as u64,
            1,
        )
    };
    if rc != u64::MAX {
        crate::frameut::note_carve_for(source_cptr, FRAME_4K_SIZE_BITS);
    }
    rc
}

pub(crate) fn retype_frame_4k() -> u64 {
    retype_frame_4k_into(CPTR_AUX_FRAME)
}

pub(crate) fn retype_tcb(dest_cptr: u64) -> u64 {
    retype_tcb_from(CPTR_BOOTSTRAP_UNTYPED, dest_cptr)
}

/// Lane-03 (spawn-srv): source-parameterized TCB retype (see
/// `retype_endpoint_from`). LANE-09: row TCBs charge
/// `CPTR_FRAME_UNTYPED` (slot 23) — scheduler-pinned objects can never
/// leave the resettable spawn pool or `SYS_UNTYPED_RESET`'s
/// live-children gate would refuse forever.
pub(crate) fn retype_tcb_from(source_cptr: u64, dest_cptr: u64) -> u64 {
    let rc = unsafe {
        syscall(
            SYS_RETYPE,
            source_cptr,
            dest_cptr,
            CAP_TYPE_TCB,
            TCB_SIZE_BITS as u64,
            1,
        )
    };
    if rc != u64::MAX {
        crate::frameut::note_carve_for(source_cptr, TCB_SIZE_BITS);
    }
    rc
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

pub(crate) fn tcb_start(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_START, tcb_cptr, 0, 0, 0, 0) }
}

/// `user_argv` (rdx) is the packed startup-argument descriptor —
/// `(len << 48) | page_va`, or 0 for the legacy no-args spawn. The
/// kernel stores it on the TCB and SYS_TCB_CONFIGURE seeds the child's
/// initial RDI/RSI from it (`shared::syscall_abi::pack_user_argv`).
pub(crate) fn tcb_create(tcb_cptr: u64, user_arg0: u64, user_argv: u64) -> u64 {
    unsafe { syscall(SYS_TCB_CREATE, tcb_cptr, user_arg0, user_argv, 0, 0) }
}

/// LANE-09 thread naming: `name` is the TCB debug label the kernel
/// copies out of THIS caller's VSpace at create (SYS_TCB_CREATE
/// R10=name_ptr / R8=name_len, the post-argv reserved registers).
/// Clamped to `USER_TCB_NAME_MAX_LEN` (32) here — the wire contract
/// refuses longer, and `Tcb::new` keeps at most 31 bytes inside the
/// field. `&[]` is the legacy "tcb-child" placeholder.
pub(crate) fn tcb_create_named(
    tcb_cptr: u64,
    user_arg0: u64,
    user_argv: u64,
    name: &[u8],
) -> u64 {
    let len = name.len().min(USER_TCB_NAME_MAX_LEN as usize);
    let ptr = if len == 0 { 0 } else { name.as_ptr() as u64 };
    unsafe { syscall(SYS_TCB_CREATE, tcb_cptr, user_arg0, user_argv, ptr, len as u64) }
}

pub(crate) fn tcb_delete(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_DELETE, tcb_cptr, 0, 0, 0, 0) }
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

/// LANE-09 (spawn rollback): teardown for a doomed child VSpace —
/// `SpawnGuard::drop`'s last step, after the cap revokes have unmapped
/// every leaf frame. Owner-exact: the kernel destroys only while the
/// registry record still names this CSpace root, and refuses (nonzero
/// `MAX`) when the VSpace is active on a CPU, mid-teardown, or
/// walk-pinned — the caller then reports the bounded `vspace-leaked`
/// residual.
pub(crate) fn vspace_destroy(vspace_phys: u64) -> u64 {
    unsafe { syscall(SYS_VSPACE_DESTROY, vspace_phys, 0, 0, 0, 0) }
}
