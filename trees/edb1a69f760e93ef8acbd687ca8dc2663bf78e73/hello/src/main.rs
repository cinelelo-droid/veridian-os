//! `hello` — the `run <prog>` evidence payload (Lane-11 exec loader).
//!
//! Staged into the initramfs as `hello.elf` and spawned at runtime by
//! the init exec service (`init/src/exec.rs`) when the interactive
//! shell issues `run hello`. Its only job is to prove a real ring-3
//! process ran under a fresh VSpace/CSpace: it prints a banner and its
//! own kernel thread id (SYS_THREAD_ID — a live cap-mediated syscall,
//! not a static string), then parks in a yield loop like every other
//! long-lived agent.
//!
//! Child CSpace contract (provisioned by the exec loader): slot 0 =
//! self TCB (WRITE), slot 1 = registry endpoint (WRITE), slot 2 =
//! scratch frame, slot 3 = own endpoint (RW|GRANT). `hello` uses none
//! of them — SYS_PRINT and SYS_THREAD_ID need no caps.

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

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(b"[hello] exec-loader child alive, tid=");
    let tid = syscall2(SYS_THREAD_ID, 0, 0);
    print_dec(tid);
    print(b"\n[hello] parked - exec spawn path verified\n");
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
