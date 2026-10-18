//! `spawn_exit` — Lane-03 natural-exit evidence payload for `run`.
//!
//! Staged into the initramfs as `spawn_exit.elf` and spawned by the
//! init spawn service (`init/src/main.rs` spawn-srv) when the shell
//! issues `run spawn_exit`. Unlike `hello` (which parks forever), this
//! component terminates ITSELF so the supervisor's dynamic spawn row
//! observes a natural death — the gate then proves the row is reclaimed
//! (LIVE→DRAINING→FREE) and handed out again on the next `run`.
//!
//! Child CSpace contract (provisioned by the dynamic loader): slot 0 =
//! self TCB (WRITE), slot 1 = registry endpoint (WRITE), slot 2 =
//! scratch frame, slot 3 = own endpoint (RW|GRANT).
//!
//! Sequence — every step serial-observable:
//! 1. `[SX] alive tid=<n>` — ring-3 under a fresh VSpace/CSpace.
//! 2. `[SX] self-tcb cap released` — SYS_CNODE_REVOKE on slot 0. The
//!    A3 `SYS_PROCESS_EXIT` gate refuses a CSpace that still owns a
//!    TCB object ("release TCB caps first"), so the exiting component
//!    drops its own self-TCB cap first — the documented contract. The
//!    TCB *object* survives (scheduler-managed, and the supervisor's
//!    mint root at init slot 251+row*10 still references it); only
//!    this process's authority over it dies.
//! 3. `[SX] exiting` — SYS_PROCESS_EXIT: the CSpace *contents* are
//!    destroyed in the syscall (`destroy_cspace_self_exit`; the empty
//!    root CNode object is retained under init's mint-root cap at slot
//!    250+row*10 — a foreign cap the dying process cannot drop — and
//!    freed when the supervisor revokes it); the VSpace destroy,
//!    scheduler-slot free and the TCB-object unbind ride the
//!    post-switch pending-exit reaper (`clear_last_switched_out` →
//!    `reap_exited_thread` → `delete_thread` →
//!    `unbind_tcb_objects_for_thread`). init's next spawn-srv request
//!    sees the dead binding (liveness probe fails) and sweeps the row
//!    LIVE→DRAINING→FREE.
//!
//! If SYS_PROCESS_EXIT unexpectedly returns, that is reported and the
//! component parks — a parked row stays LIVE and the gate's reuse
//! assertion fails loudly instead of passing on a zombie.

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
const SYS_PRINT: u64 = 4;
const SYS_THREAD_ID: u64 = 5;
const SYS_CNODE_REVOKE: u64 = 23;
const SYS_PROCESS_EXIT: u64 = 49;

/// CHILD_CSPACE_SELF_SLOT (shared/src/slot_layout.rs): self TCB cap.
const SELF_TCB_SLOT: u64 = 0;

#[unsafe(no_mangle)]
pub extern "C" fn _start(argv_va: u64, argv_len: u64) -> ! {
    print(b"[SX] alive tid=");
    let tid = syscall2(SYS_THREAD_ID, 0, 0);
    print_dec(tid);
    // Lane-03 argv handoff: the loader seeds RDI = argv page VA and
    // RSI = byte length; SysV binds them as `_start`'s first two
    // parameters. A legacy/no-arg spawn passes 0/0 and skips the echo.
    if argv_len != 0 {
        let argv = unsafe {
            core::slice::from_raw_parts(argv_va as *const u8, argv_len as usize)
        };
        print(b" argv='");
        print(argv);
        print(b"'");
    }
    print(b"\n");

    // Release the self-TCB cap: destroy_cspace refuses while the dying
    // CSpace still names a TCB object. The supervisor's own TCB cap is
    // untouched — this revoke kills only this CSpace's derived copy.
    let rc = syscall2(SYS_CNODE_REVOKE, SELF_TCB_SLOT, 0);
    if rc == u64::MAX {
        // Not fatal to the proof: keep going — SYS_PROCESS_EXIT will
        // refuse on the TCB-owns preflight and the parked loop below
        // leaves the row LIVE, which the gate detects as a failure.
        print(b"[SX] self-tcb revoke FAILED\n");
    } else {
        print(b"[SX] self-tcb cap released\n");
    }

    print(b"[SX] exiting\n");
    let rc = syscall2(SYS_PROCESS_EXIT, 0, 0);
    // Unreachable on success — a return means the kernel refused.
    print(b"[SX] exit RETURNED rc=");
    print_dec(rc);
    print(b"\n");
    loop {
        syscall2(SYS_YIELD, 0, 0);
    }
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
