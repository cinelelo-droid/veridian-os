//! `user/bench` — the Track U.7 demo suite's micro-benchmark program
//! (A-U7-DEMOS): a bounded compute loop that proves a spawned domain
//! runs real work for real, then exits — no service wire at all (the
//! fetch/ask demos carry the client evidence; this one's claim is
//! CPU time inside a spawned VSpace).
//!
//! The kernel is a fixed 8×8 u64 multiply-accumulate over a const
//! block — deterministic input, deterministic checksum, `iters`
//! passes of it. `rdtsc` brackets the loop and prints the elapsed
//! count: at TCG cadence that is a *print*, never a performance
//! verdict — the honest marker chain is `iters` + `done`, with
//! `check` corroborating the run did the declared arithmetic.
//!
//! Exits via `SYS_PROCESS_EXIT` like the suite's other demos so the
//! pm door's lazy sweep reaps the band.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, process_exit, thread_arg0};
use userland_rt::{
    corroborate_ddenv_zero, entry_rdi, print_dec, print_hex,
};

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[BENCH] PANIC\n");
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — userland_rt's trampoline.
userland_rt::domain_entry!();

/// Passes over the kernel block — bounded, declared, deterministic.
const ITERS: u64 = 4096;
/// The kernel block: 8×8 u64 multiply-accumulate per pass — 64 MACs
/// on a fixed table, no allocation, no input.
const BLOCK: [u64; 64] = [
    1, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71,
    73, 79, 83, 89, 97, 101, 103, 107, 109, 113, 127, 131, 137, 139, 149, 151,
    157, 163, 167, 173, 179, 181, 191, 193, 197, 199, 211, 223, 227, 229, 233,
    239, 241, 251, 257, 263, 269, 271, 277, 281, 283, 293, 307, 311,
];

/// `rdtsc` — the TCG-cadence cycle count, printed as information only.
#[allow(unsafe_code)]
fn rdtsc() -> u64 {
    let lo: u32;
    let hi: u32;
    unsafe {
        core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack));
    }
    ((hi as u64) << 32) | lo as u64
}

/// One pass: multiply-accumulate the 64-entry block — `wrapping_*`
/// keeps the checksum deterministic on overflow instead of panicking
/// (a debug-build overflow panic would drag `core::fmt` into the
/// link — the 24-page spawn budget's named hazard).
fn kernel_pass(seed: u64) -> u64 {
    let mut acc = seed;
    let mut i = 0usize;
    while i < 64 {
        let a = match BLOCK.get(i) {
            Some(&v) => v,
            None => 0,
        };
        let b = match BLOCK.get((i + 7) & 63) {
            Some(&v) => v,
            None => 0,
        };
        acc = acc.wrapping_add(a.wrapping_mul(b).wrapping_add(i as u64));
        i += 1;
    }
    acc
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[BENCH] alive\n");
    let rdi = entry_rdi();
    let arg0 = thread_arg0();
    if rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        print("[BENCH] BENCH_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        process_exit();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[BENCH] FAIL reason=ddenv-not-claims-free\n");
        process_exit();
    }
    print("[BENCH] domain-arm corroborated\n");

    let t0 = rdtsc();
    let mut check = 0x9e3779b97f4a7c15u64;
    let mut i = 0u64;
    while i < ITERS {
        check = kernel_pass(check);
        i += 1;
    }
    let t1 = rdtsc();

    print("[BENCH] iters=");
    print_dec(ITERS);
    print(" check=");
    print_dec(check);
    print(" tsc=");
    print_dec(t1.wrapping_sub(t0));
    print("\n[BENCH] done\n");

    print("[BENCH] exit\n");
    process_exit()
}
