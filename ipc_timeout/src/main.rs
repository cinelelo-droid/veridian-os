//! IPC timeout evidence component (C1, PLAN-PHASE7 7.4).
//!
//! Boot contract: minimal CSpace root (slot 0 = self CNode, slot 1 =
//! bootstrap Untyped). Evidence sequence:
//! 1. Retype one Endpoint from the bootstrap untyped into slot 2.
//! 2. RECV on it with an R15 timeout and a null out-buffer — nobody
//!    ever sends, so the block must expire and the caller must resume
//!    with the TYPED timeout error (u64::MAX - 1), never an ambiguous
//!    success.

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
const SYS_RECV: u64 = 2;
const SYS_RETYPE: u64 = 3;
const SYS_PRINT: u64 = 4;

const CAP_TYPE_ENDPOINT: u64 = 4;
const UNTYPED_SLOT: u64 = 1;
const DEST_SLOT: u64 = 2;
/// SYS_ERR_IPC_TIMEOUT (shared ABI): u64::MAX - 1.
const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;
/// 1 second of emulated time (local-tick microseconds).
const TIMEOUT_US: u64 = 1_000_000;

/// IPC-FASE5: the published scheduler clock — `sched_now_us` at byte
/// offset 56 of the RO telemetry page (0x7FFF_FF00_0000). Monotonic µs;
/// r15 is an absolute instant on it, so TIMEOUT_US converts to one.
#[inline(always)]
fn sched_now_us() -> u64 {
    unsafe { core::ptr::read_volatile(0x7FFF_FF00_0056u64 as *const u64) }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(b"[IT] alive\n");

    let rc = syscall5(
        SYS_RETYPE,
        UNTYPED_SLOT,
        DEST_SLOT,
        CAP_TYPE_ENDPOINT,
        6, // ENDPOINT_OBJECT_SIZE_BITS (kernel contract)
        1,
    );
    if rc != 0 {
        print(b"[IT] endpoint retype FAILED rc=");
        print_hex(rc);
        print(b"\n");
        loop {
            syscall2(SYS_YIELD, 0, 0);
        }
    }
    print(b"[IT] endpoint retype ok\n");

    // RECV(slot 2, out=0) with the R15 timeout. r15 is the timeout
    // register (C1 ABI note in shared/src/syscall_abi.rs).
    let rc: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") SYS_RECV => rc,
            inout("rdi") DEST_SLOT => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") sched_now_us().saturating_add(TIMEOUT_US) => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }

    if rc == SYS_ERR_IPC_TIMEOUT {
        print(b"[IT] recv timeout: PASS typed error observed\n");
    } else {
        print(b"[IT] recv timeout: FAIL rc=");
        print_hex(rc);
        print(b"\n");
    }

    loop {
        syscall2(SYS_YIELD, 0, 0);
    }
}

#[inline(always)]
fn syscall2(nr: u64, a1: u64, a2: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            in("rsi") a2,
            out("r8") _,
            out("r9") _,
            out("r10") _,
            out("r12") _,
            out("r13") _,
            out("r14") _,
            out("r15") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

#[inline(always)]
fn syscall5(nr: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            in("rsi") a2,
            in("rdx") a3,
            inout("r10") a4 => _,
            inout("r8") a5 => _,
            out("r9") _,
            out("r12") _,
            out("r13") _,
            out("r14") _,
            out("r15") _,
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

fn print_hex(v: u64) {
    let mut buf = [0u8; 18];
    buf[0] = b'0';
    buf[1] = b'x';
    let mut idx = 2;
    let mut started = false;
    let mut shift = 60;
    while shift >= 0 {
        let nibble = ((v >> shift) & 0xF) as u8;
        if nibble != 0 || started || shift == 0 {
            started = true;
            buf[idx] = if nibble < 10 {
                b'0' + nibble
            } else {
                b'a' + (nibble - 10)
            };
            idx += 1;
        }
        if shift == 0 {
            break;
        }
        shift -= 4;
    }
    print(&buf[..idx]);
}
