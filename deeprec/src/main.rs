//! `deeprec` — Lane-09 user-stack-underflow evidence payload.
//!
//! Staged into the initramfs as `deeprec.elf` and spawned by the init
//! spawn service on `run deeprec`. The component recurses without a
//! bound until the `run`-child stack — a fixed **4-page** (16 KiB)
//! mapping at `[0x7FFF_FFFE_C000, 0x7FFF_FFFF_0000)`, loader-fixed in
//! `init/src/loader.rs::spawn_component` — underflows into the unmapped
//! band beneath its floor. No fault handler is configured, so the
//! resulting ring-3 #PF reaches `park_unhandled_user_thread` and prints
//! the decoded `[FAULT] unhandled ring-3 #PF ... reason=...` line.
//!
//! Expected decode: the faulting write lands in the page directly
//! below the stack floor with the saved user RSP within bytes of the
//! fault address (a `push`/`call` pre-instruction RSP, or a post-`sub`
//! RSP pointing at the touched cell), so `pf_decode::classify` reports
//! `reason=stack underflow (unmapped access within 8KiB of live rsp)`
//! — the honest underflow class. The below-floor page also sits under
//! a live user mapping, which is the `guard-page hit` class the
//! classifier would report for a *non*-RSP-proximate probe of the same
//! band (fault_probe's `guard` mode covers that input shape).
//!
//! The band below the floor is deep — no mapping exists between the
//! argv page (0x7FFF_F000_0000, only present when `run` passes args)
//! and the stack floor, a ~256 MiB moat — so a sequential
//! frame-by-frame descent can never reach another live page first:
//! the first touch below the floor IS the fault. Reaching a mapped
//! page past the band would need a single access >0xFFEB000 below
//! RSP, which no recursion frame can produce.
//!
//! Recursion-shape contract: `rec` is `#[inline(never)]` and its call
//! is NOT in tail position — the return value feeds a `wrapping_add`
//! on a volatile-read cell, so neither the release optimizer
//! (opt-level=s + LTO) nor the linker can collapse the calls into a
//! jump loop. Every level materializes a real frame that writes below
//! the previous RSP — the monotone descent a stack-growth guard would
//! have to catch if one existed.

#![no_std]
#![no_main]
// The unbounded recursion is the payload — the "cannot return" lint
// would fire on purpose here.
#![allow(unconditional_recursion)]

use core::arch::asm;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

const SYS_PRINT: u64 = 4;

fn syscall2(num: u64, a1: u64, a2: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inout("rax") num => ret,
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

fn print(s: &[u8]) {
    syscall2(SYS_PRINT, s.as_ptr() as u64, s.len() as u64);
}

fn print_dec(mut v: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    if v == 0 {
        print(b"0");
        return;
    }
    while v != 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    print(&buf[i..]);
}

/// Recurse one level deeper per call, materializing a live frame each
/// time: a volatile cell keeps `cell`'s stack slot written on every
/// level, and the `wrapping_add` *after* the recursive call puts the
/// call out of tail position — the caller's frame must stay live to
/// finish the add, so ~32–64 bytes of stack are consumed per level.
/// Depth is unbounded by construction: the only exit is the #PF when
/// a frame's touch lands below the 16 KiB stack floor.
#[inline(never)]
fn rec(n: u64) -> u64 {
    let mut cell = n ^ 0x5EED_5EED_5EED_5EED;
    // The volatile write IS the page touch a guard band exists to
    // catch — it cannot be sunk, folded, or moved off the stack slot.
    unsafe { core::ptr::write_volatile(&mut cell, cell) };
    let deeper = rec(n.wrapping_add(1));
    // Non-tail: the call's result feeds an add on a volatile-read
    // value — no static folding, no tail-call collapse.
    deeper.wrapping_add(unsafe { core::ptr::read_volatile(&cell) })
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(argv_va: u64, argv_len: u64) -> ! {
    let _ = (argv_va, argv_len); // `run deeprec` takes no mode word
    print(b"[DR] deeprec alive -- unbounded recursion into the 16KiB child stack\n");
    let acc = rec(0);
    // Unreachable: the 4-page stack underflows a few hundred frames in
    // and the kernel parks this thread Faulted. Landing here means the
    // park path declined — report it rather than die silently.
    print(b"[DR] UNEXPECTEDLY RETURNED acc=");
    print_dec(acc);
    print(b"\n");
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}
