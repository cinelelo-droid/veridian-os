//! RootTask exit payload (A3 process-exit evidence) — the A3 exit evidence component spawned through the
//! manifest pipeline (S4-tail evidence).
//!
//! Boot contract (COMPONENT-ABI.md): entry `_start` at the ELF `e_entry`,
//! kernel-provided stack top 0x7FFF_FFFF_F000, rdi=rsi=0, MINIMAL CSpace
//! root (slot 0 = self CNode, slot 1 = bootstrap Untyped per ADR-0005).
//!
//! Evidence sequence, each step observable in the boot log:
//! 1. `[RX] alive` — the component runs ring-3, resolved from the
//!    initramfs by name, hash-pinned, spawned with a fresh VSpace.
//! 2. `[RX] tid=<n>` — SYS_THREAD_ID through its own CSpace.
//! 3. `[RX] retype ok` — SYS_RETYPE carves one 4K frame from the bootstrap
//!    untyped into slot 2: real, granted authority through the minimal
//!    root (not manifest theater).
//! 4. yield loop — a schedulable, well-behaved component.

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
const SYS_RETYPE: u64 = 3;
const SYS_PRINT: u64 = 4;
const SYS_THREAD_ID: u64 = 5;

/// CapType::Frame (kernel/src/cap/capability.rs).
const CAP_TYPE_FRAME: u64 = 7;
/// Minimal-root slot layout (ADR-0005): 0 = self CNode, 1 = bootstrap Untyped.
const UNTYPED_SLOT: u64 = 1;
const DEST_SLOT: u64 = 2;

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(b"[RX] alive tid=");
    let tid = syscall2(SYS_THREAD_ID, 0, 0);
    print_hex(tid);
    print(b"\n");

    let rc = syscall5(
        SYS_RETYPE,
        UNTYPED_SLOT,
        DEST_SLOT,
        CAP_TYPE_FRAME,
        12, // 4 KiB frame
        1,
    );
    if rc == 0 {
        print(b"[RX] retype ok: granted untyped authority live\n");
    } else {
        print(b"[RX] retype FAILED rc=");
        print_hex(rc);
        print(b"\n");
    }

    // A3 (PLAN-PHASE7 7.3): self process exit — the kernel tears down this
    // process (CSpace here, VSpace + TCB via the post-switch reaper) and
    // never returns to ring 3. If it unexpectedly returns, report it.
    const SYS_PROCESS_EXIT: u64 = 49;
    print(b"[RX] exiting\n");
    let rc = syscall2(SYS_PROCESS_EXIT, 0, 0);
    print(b"[RX] exit RETURNED rc=");
    print_hex(rc);
    print(b"\n");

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
            inout("rdi") a1 => _,
            inout("rsi") a2 => _,
            lateout("rdx") _,
            lateout("r10") _,
            lateout("r8") _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _, // B5: kernel reads this reg; never pass stale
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
            inout("rdi") a1 => _,
            inout("rsi") a2 => _,
            inout("rdx") a3 => _,
            inout("r10") a4 => _,
            inout("r8") a5 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") 0u64 => _, // B5: kernel reads this reg; never pass stale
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

/// Minimal hex printer into a stack buffer (no allocation).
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
