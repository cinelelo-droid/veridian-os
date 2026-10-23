//! `hello` — the `run <prog>` evidence payload (Lane-11 exec loader).
//!
//! Staged into the initramfs as `hello.elf` and spawned at runtime by
//! the init exec service (`init/src/exec.rs`) when the interactive
//! shell issues `run hello`. It is the *deliberately exiting* child:
//! it prints a banner and its own kernel thread id (SYS_THREAD_ID — a
//! live cap-mediated syscall, not a static string), announces its exit
//! to the exec server with a one-word SYS_SEND goodbye on child slot 4
//! (`EXEC_CMD_EXIT`), then invokes SYS_PROCESS_EXIT and never returns.
//!
//! Child CSpace contract (provisioned by `loader::spawn_component`,
//! same row shape as spawn_agent / `run`): slot 0 = self TCB cap
//! (WRITE), slot 1 = registry endpoint (WRITE), slot 2 = scratch
//! frame, slot 3 = own endpoint (RW|GRANT), slot 4 = exec endpoint
//! (WRITE — the goodbye channel; empty for `run` children, so the
//! goodbye send fails and hello parks there as before).
//!
//! The goodbye is queued on the endpoint (the send returns once the
//! message is deposited); the exec server pops it on its receive
//! side, so the notification provably precedes `SYS_PROCESS_EXIT`'s
//! kernel teardown (sibling gate → CSpace destroy → dying → reaper:
//! VSpace destroy + TCB delete). Any failure on the goodbye path
//! parks the child instead — a child that announced nothing must
//! never run the exit path half-way.
//!
//! A3 ordering preflight (lane-05 round-3): `destroy_cspace` refuses
//! a TCB-bearing CSpace, so a child that owns its self-TCB cap must
//! release it before `SYS_PROCESS_EXIT` — the same documented
//! preflight `spawn_exit` performs (its `[SX] self-tcb cap released`
//! step). Under the legacy exec-loader row slot 0 was empty and the
//! revoke just fails harmlessly; under `spawn_component` rows it
//! holds the self-TCB mint and the release is mandatory.

#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

const SYS_YIELD: u64 = 0;
const SYS_SEND: u64 = 1;
const SYS_TCB_SUSPEND: u64 = 15;
const SYS_PRINT: u64 = 4;
const SYS_THREAD_ID: u64 = 5;
const SYS_CNODE_REVOKE: u64 = 23;
const SYS_PROCESS_EXIT: u64 = 49;

/// `CHILD_CSPACE_SELF_SLOT` (shared/src/slot_layout.rs): the self-TCB
/// mint `spawn_component` places at slot 0. A3 ordering requires the
/// dying CSpace to hold no TCB caps — release before exit
/// (`spawn_exit`'s `[SX] self-tcb cap released` preflight).
const SELF_TCB_SLOT: u64 = 0;

/// Child CSpace slot carrying the WRITE mint of the exec service
/// endpoint (`EXEC_CHILD_EXEC_EP_SLOT` in init/src/execproto.rs).
const EXEC_EP_SLOT: u64 = 4;
/// Exec request label (`EXEC_REQ_LABEL`).
const EXEC_REQ_LABEL: u64 = 0xE5EC_0000_0000_0001;
/// One-word exit-notification command (`EXEC_CMD_EXIT`).
const EXEC_CMD_EXIT: u64 = 2;

#[unsafe(no_mangle)]
pub extern "C" fn _start(argv_va: u64, argv_len: u64) -> ! {
    print(b"[hello] exec-loader child alive, tid=");
    let tid = syscall2(SYS_THREAD_ID, 0, 0);
    print_dec(tid);
    // Lane-03 argv handoff: the loader maps a zero-filled page at
    // CHILD_ARGV_VADDR, copies the staged tail, and seeds RDI=VA /
    // RSI=len (SysV arg regs) at spawn -- so `_start`'s first two
    // parameters ARE the argv descriptor. rsi is authoritative; the
    // page is NUL-terminated beyond the tail. Legacy spawn paths pass
    // 0/0 and this echo is skipped.
    if argv_len != 0 {
        let argv = unsafe {
            core::slice::from_raw_parts(argv_va as *const u8, argv_len as usize)
        };
        print(b"\n[hello] argv='");
        print(argv);
        print(b"'\n");
    }
    print(b"\n[hello] exiting via exec goodbye\n");

    // Exit notification: a one-word SYS_SEND on the exec endpoint.
    // Blocking until the server pops it is the whole point — the
    // parent records "bank N is exiting" before the teardown starts.
    let sent = exec_goodbye();
    if sent == u64::MAX {
        // The goodbye never reached the server: exiting anyway would
        // strand the bank in LIVE forever. Park instead — fail-closed.
        print(b"[hello] goodbye send failed; parking (bank stays live)\n");
        park();
    }

    // A3 preflight: the dying CSpace must name no TCB object. The
    // `spawn_component` row minted our own TCB at slot 0 — release it
    // here (the same `spawn_exit` preflight). Under a row that leaves
    // slot 0 empty the revoke just fails; the exit gate is the TCB
    // count, not this rc, so a harmless miss is reported and the exit
    // attempt still runs.
    let rc = syscall2(SYS_CNODE_REVOKE, SELF_TCB_SLOT, 0);
    if rc == u64::MAX {
        print(b"[hello] self-tcb revoke skipped (slot 0 empty)\n");
    } else {
        print(b"[hello] self-tcb cap released\n");
    }

    // SYS_PROCESS_EXIT never returns: the kernel tears down the CSpace,
    // blocks this thread Inactive, and the post-switch reaper destroys
    // the VSpace and frees the scheduler slot.
    syscall2(SYS_PROCESS_EXIT, 0, 0);

    // Unreachable on success. If the syscall ever returned an error the
    // process would be half-torn (CSpace already gutted) — park rather
    // than execute more code on a destroyed capability space.
    print(b"[hello] SYS_PROCESS_EXIT returned; parking\n");
    park();
}

fn park() -> ! {
    loop {
        // LANE-06: self-suspend instead of a bare yield-spin. A parked
        // yield-looper owns its core's switch slot essentially forever —
        // `SYS_TCB_DELETE` from the spawn service refuses a thread that
        // is current or mid switch-out, so `kill <row>` can never land
        // (the -smp 4 stallwatch gate wedged on exactly this: 'kill
        // refused (thread busy/mid-switch)' storms). Suspended keeps the
        // bank live — the TCB still exists and the row stays occupied —
        // while freeing the core and becoming delete-able. If the
        // self-TCB cap at slot 0 is gone or the verb refuses, yield so
        // the park still costs only scheduling slack.
        if syscall2(SYS_TCB_SUSPEND, SELF_TCB_SLOT, 0) == u64::MAX {
            syscall2(SYS_YIELD, 0, 0);
        }
        // A suspended thread returning means somebody resumed us — no
        // run-child is ever resumed; loop and re-park.
    }
}

/// One-word SYS_SEND: rdi=endpoint, rsi=word0, rdx=label, all extra
/// fields zero. Returns 0 when the message was delivered (the sender
/// was popped and unblocked), u64::MAX on failure.
fn exec_goodbye() -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inout("rax") SYS_SEND => ret,
            inout("rdi") EXEC_EP_SLOT => _,
            inout("rsi") EXEC_CMD_EXIT => _,
            inout("rdx") EXEC_REQ_LABEL => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            in("r15") 0u64, // block until the server pops us
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

fn print(msg: &[u8]) {
    syscall2(SYS_PRINT, msg.as_ptr() as u64, msg.len() as u64);
}

/// Minimal decimal printer into a stack buffer (no allocation).
fn print_dec(v: u64) {
    let mut buf = [0u8; 20];
    let mut idx = 20usize;
    let mut val = v;
    if val == 0 {
        idx -= 1;
        buf[idx] = b'0';
    }
    while val > 0 {
        idx -= 1;
        buf[idx] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    print(&buf[idx..]);
}

#[inline(always)]
fn syscall2(num: u64, a1: u64, a2: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inout("rax") num => ret,
            in("rdi") a1,
            in("rsi") a2,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}
