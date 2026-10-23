//! `spawn_fault` — Lane-07 crash evidence payload for `run`.
//!
//! Staged into the initramfs as `spawn_fault.elf` and spawned by the
//! init spawn service (`init/src/main.rs` spawn-srv) when the shell
//! issues `run spawn_fault`. Where `spawn_exit` proves the natural-
//! death row lifecycle (exit -> drain -> reuse), this component proves
//! the faulted-reap: it executes `ud2`, the kernel parks the thread
//! `ThreadState::Faulted` — ALIVE (resumable via SYS_TCB_FAULT_REPLY,
//! which `run` components never carry) — and the spawn-srv sweep's
//! `SYS_TCB_STATE` probe counts `FAULT_REAP_GRACE` consecutive faulted
//! reads before issuing the row's SYS_TCB_DELETE. That delete is the
//! event the kernel's dead-peer machinery keys on: every caller
//! blocked mid-request on the component wakes SYS_ERR_IPC_PEER_DEAD,
//! and the row drains LIVE -> DRAINING -> FREE with `last: spawn_fault
//! faulted` as the `tasks` epitaph.
//!
//! Sequence — every step serial-observable:
//! 1. `[SF] alive tid=<n>` — ring-3 under a fresh VSpace/CSpace.
//! 2. `[SF] crashing (ud2)` — the #UD fault: kernel parks the thread
//!    Faulted with a snapshot (vector 6, rip = this instruction).
//!    The sweep then prints
//!    `[spawn-srv] row N faulted vec=6 rip=<rip> -- reaping` after the
//!    grace and the row is reclaimed.
//!
//! If `ud2` unexpectedly returns (it cannot — the kernel handles #UD
//! by parking, never resuming without a fault reply), the yield loop
//! keeps the row LIVE-and-healthy so the gate fails observably rather
//! than passing on a zombie.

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

const SYS_PRINT: u64 = 4;
const SYS_THREAD_ID: u64 = 5;

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(b"[SF] alive tid=");
    let tid = syscall2(SYS_THREAD_ID, 0, 0);
    print_dec(tid);
    print(b"\n");

    print(b"[SF] crashing (ud2)\n");
    // Ring-3 #UD: an unhandled user fault parks this thread Faulted —
    // the documented wedge window the spawn-srv sweep now closes.
    unsafe { asm!("ud2", options(noreturn)) };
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
