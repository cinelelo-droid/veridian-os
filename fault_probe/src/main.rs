//! `fault_probe` — Lane-09 user-#PF decode evidence payload.
//!
//! Staged into the initramfs as `fault_probe.elf` and spawned by the
//! init spawn service on `run fault_probe [mode]`. The component has
//! no fault handler configured, so whichever access it performs reaches
//! `park_unhandled_user_thread` and produces the decoded
//! `[FAULT] unhandled ring-3 #PF ... reason=<cause>` serial line —
//! the guest-side answer to "why did my program die".
//!
//! Modes (argv tail, matched by prefix):
//!   (none) / `unmapped` — byte write to an unmapped user VA
//!        (0x0000_4000_0000_0000): `reason=write to unmapped VA`.
//!   `ro`   — byte write to this image's own text page (agent.ld maps
//!        .text R_E): `reason=write to read-only page`.
//!   `nx`   — call through a function pointer aimed at a stack byte
//!        (user stack is RW+NX): `reason=exec-NX violation ...`.
//!   `fetch`— call an unmapped user VA: `reason=instruction fetch from
//!        unmapped VA`.
//!   `guard`— byte write to the page directly below the 4-page user
//!        stack floor (0x7FFF_FFFE_C000, loader-fixed): `reason=
//!        guard-page hit (unmapped access directly below a live
//!        mapping)`.
//!
//! Every mode parks the row `faulted` (`tasks` shows
//! `faulted vec=14 rip=...`) — there is no recovery path to test, so
//! the post-fault lines below only execute if the kernel unexpectedly
//! declines to park, in which case the component reports and halts.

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

/// Mode tail: `run fault_probe ro` stages `ro` (the head is the
/// component name — the tail begins after the first space, so argv
/// here IS just the mode word).
fn arg_is(argv: &[u8], want: &[u8]) -> bool {
    argv.len() == want.len() && argv.iter().zip(want.iter()).all(|(a, b)| a == b)
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(argv_va: u64, argv_len: u64) -> ! {
    print(b"[FP] fault-probe alive\n");
    let argv: &[u8] = if argv_len != 0 && argv_va != 0 {
        unsafe { core::slice::from_raw_parts(argv_va as *const u8, argv_len as usize) }
    } else {
        &[]
    };

    if arg_is(argv, b"ro") {
        // Write into our own .text (agent.ld: PT_LOAD FLAGS(5) = R_E):
        // P=1 W=1, leaf user+non-writable -> write to read-only page.
        print(b"[FP] mode=ro: writing own text page\n");
        let target = _start as *const () as usize as *mut u8;
        unsafe { target.write_volatile(0xAA) };
    } else if arg_is(argv, b"nx") {
        // A stack byte is a present user RW+NX page: fetching through
        // it is I/D=1 P=1 -> exec-NX violation.
        print(b"[FP] mode=nx: fetching from stack (NX) page\n");
        let code: [u8; 1] = [0xC3]; // `ret` — never actually executes
        let f: extern "C" fn() = unsafe { core::mem::transmute(code.as_ptr()) };
        f();
    } else if arg_is(argv, b"fetch") {
        // Call an unmapped user-canonical VA: I/D=1 P=0 -> fetch from
        // unmapped VA.
        print(b"[FP] mode=fetch: calling unmapped VA\n");
        let f: extern "C" fn() =
            unsafe { core::mem::transmute(0x0000_4000_0000_0000usize) };
        f();
    } else if arg_is(argv, b"guard") {
        // The loader fixes the 4-page user stack at
        // [0x7FFF_FFFE_C000, 0x7FFF_FFFF_0000). One page below the
        // floor is the unmapped band a downward underflow hits; the
        // page above it is the live stack mapping -> guard-page hit.
        print(b"[FP] mode=guard: writing below stack floor\n");
        let target = (0x7FFF_FFFE_C000u64 - 1) as *mut u8;
        unsafe { target.write_volatile(0xAA) };
    } else {
        // Unmapped user-canonical VA far from the stack, image, and
        // the telemetry/argv pages -> write to unmapped VA.
        print(b"[FP] mode=unmapped: writing unmapped VA\n");
        unsafe {
            (0x0000_4000_0000_0000u64 as *mut u8).write_volatile(0xAA);
        }
    }

    print(b"[FP] UNEXPECTEDLY SURVIVED (no park?)\n");
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}
