//! pm's syscall surface — the thin wrapper layer the moved spawn door
//! and the pm-side ELF loader share (C-pm). Same shapes as init's
//! `runtime.rs` minus the agent/aux/claim legs pm never runs; every
//! `SYS_RETYPE` draws from pm's delegated bootstrap Untyped (slot 1 —
//! the Minimal-root grant init minted at pm spawn).
#![allow(dead_code)]

pub use libveridian::syscalls::syscall;
use veridian_shared::syscall_abi::*;

/// The Minimal-root bootstrap Untyped — init minted it at pm's slot 1
/// (`grant_untyped` on the pm spec). Every pm-side retype spends from
/// it: this IS the delegated mint chain's untyped band.
pub(crate) const CPTR_BOOTSTRAP_UNTYPED: u64 =
    veridian_shared::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT;

/// Orch4 step 2: the Untyped the object-carving retypes (`retype_tcb`,
/// `retype_cnode_into`, `retype_frame_4k_into`) draw from. Defaults to the
/// bootstrap Untyped; `spawn_driver_domain` points it at the band's
/// sub-Untyped for the duration of one spawn so the kernel can rewind the
/// sub-Untyped when the band's process dies. pm is single-threaded here.
static RETYPE_SRC: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(CPTR_BOOTSTRAP_UNTYPED);

pub(crate) fn retype_src() -> u64 {
    RETYPE_SRC.load(core::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn set_retype_src(src: u64) {
    RETYPE_SRC.store(src, core::sync::atomic::Ordering::Relaxed);
}

/// Sub-Untyped size per program band: 2^17 = 128 KiB covers 29 staged
/// frames (24 PT_LOAD + 4 stack + 1 DDENV) + TCB + radix-12 CNode.
pub(crate) const BAND_UNTYPED_BITS: u64 = 17;

/// Carve a sub-Untyped from the bootstrap Untyped into `dest_cptr`.
pub(crate) fn retype_sub_untyped(dest_cptr: u64, size_bits: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            CPTR_BOOTSTRAP_UNTYPED,
            dest_cptr,
            CAP_TYPE_UNTYPED,
            size_bits,
            1,
        )
    }
}

/// Write a message to the serial console.
pub(crate) fn print(s: &str) {
    let _ = libveridian::syscalls::print(s);
}

pub(crate) fn yield_now() {
    unsafe {
        syscall(SYS_YIELD, 0, 0, 0, 0, 0);
    }
}

pub(crate) fn retype_endpoint(dest_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            CPTR_BOOTSTRAP_UNTYPED,
            dest_cptr,
            CAP_TYPE_ENDPOINT,
            ENDPOINT_SIZE_BITS as u64,
            1,
        )
    }
}

pub(crate) fn retype_cnode_into(dest_cptr: u64, radix_bits: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            retype_src(),
            dest_cptr,
            CAP_TYPE_CNODE,
            radix_bits,
            1,
        )
    }
}

pub(crate) fn retype_frame_4k_into(dest_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            retype_src(),
            dest_cptr,
            CAP_TYPE_FRAME,
            12,
            1,
        )
    }
}

pub(crate) fn retype_tcb(dest_cptr: u64) -> u64 {
    unsafe {
        syscall(
            SYS_RETYPE,
            retype_src(),
            dest_cptr,
            CAP_TYPE_TCB,
            TCB_SIZE_BITS as u64,
            1,
        )
    }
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

pub(crate) fn frame_map(frame_cptr: u64, user_vaddr: u64, map_flags: u64) -> u64 {
    unsafe {
        syscall(
            SYS_FRAME_MAP,
            frame_cptr,
            user_vaddr,
            map_flags,
            0,
            0,
        )
    }
}

pub(crate) fn frame_unmap(frame_cptr: u64) -> u64 {
    unsafe { syscall(SYS_FRAME_UNMAP, frame_cptr, 0, 0, 0, 0) }
}

pub(crate) fn frame_protect(frame_cptr: u64, map_flags: u64) -> u64 {
    unsafe { syscall(SYS_FRAME_PROTECT, frame_cptr, map_flags, 0, 0, 0) }
}

pub(crate) fn tcb_set_priority(tcb_cptr: u64, priority: u64) -> u64 {
    unsafe { syscall(SYS_TCB_SET_PRIORITY, tcb_cptr, priority, 0, 0, 0) }
}

pub(crate) fn tcb_bind_thread(tcb_cptr: u64, tid: u64) -> u64 {
    unsafe { syscall(SYS_TCB_BIND_THREAD, tcb_cptr, tid, 0, 0, 0) }
}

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

pub(crate) fn tcb_suspend(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_SUSPEND, tcb_cptr, 0, 0, 0, 0) }
}

pub(crate) fn tcb_resume(tcb_cptr: u64) -> u64 {
    unsafe { syscall(SYS_TCB_RESUME, tcb_cptr, 0, 0, 0, 0) }
}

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
