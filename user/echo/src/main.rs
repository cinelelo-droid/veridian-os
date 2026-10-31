//! `user/echo` — the argv/envp consumer (feat/user-elf-args). Track U's
//! RUNV transport stages argv/envp through the pm door's ARG pushes and
//! pm's loader stamps them into the spawned domain's DDENV args block —
//! but until this program no user template read them back. echo is the
//! first: it corroborates the claims-free spawn env, reads the
//! pack-delivered `DdenvArgs` out of the entry-RDI page, and prints
//! `argv[0]=… argc=…` plus every argv/envp entry through SYS_PRINT.
//!
//! The exit code IS the argv readback (the `run bye 7` convention):
//! `exit(argc)` — `run echo a b` reports `wait pid=N exited code=3`
//! on the wire, so the child's own argv consumption is observable even
//! on the claimed-COM1 profile where the `[ECHO]` lines themselves
//! land in the kernel's held ring (same class as every `[BYE]`/
//! `[FETCH]` marker; unclaimed profiles carry them on the wire).
//!
//! Link contract is `userland_rt::domain_entry!()` — same as hello/bye:
//! the `.weak _start` trampoline captures the entry `rdi` into
//! `ENTRY_RDI` as its first instruction, then `call`s `rust_entry`
//! (corr/userland-rt-r1's call-not-jmp ABI — `rust_entry` runs on the
//! ≡8 SysV callee convention, never reached by a `jmp`).

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{exit, print, thread_arg0};
use userland_rt::{corroborate_ddenv_zero, ddenv_args, entry_rdi, park, print_dec, print_hex};
use veridian_shared::spawn_contract::SPAWN_ARGV_MAX;

/// A claims-free spec declares no device requests — the panic path is
/// the hlt park vfs/assistant carry.
#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — emitted by userland_rt's trampoline
// (`sym rust_entry` resolves to the domain entry below).
userland_rt::domain_entry!();

/// Domain entry — corroborate the claims-free spawn env, then read the
/// pack-delivered argv/envp block out of the DDENV page and echo it:
/// `argv[0]` is the program name by POSIX convention, `argv[1..]` are
/// the tokens `run <name> [args...]` staged through ARG, envp entries
/// are the shell's exported `NAME=value` vars. A missing args block
/// means the wrong domain spawned us — fail loud and park.
#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[ECHO] alive\n");

    let rdi = entry_rdi();
    let arg0 = thread_arg0();
    if rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        print("[ECHO] ECHO_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        print("[ECHO] FAIL reason=not-a-domain-spawn\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[ECHO] FAIL reason=ddenv-not-claims-free\n");
        park();
    }

    let Some(args) = ddenv_args(rdi) else {
        // A v3 page always stamps the block — `ddenv_args` returning
        // None means the header or args magic/version failed, the
        // same not-our-spawn class the ddenv corroboration gates.
        print("[ECHO] FAIL reason=no-args-block\n");
        park();
    };

    if args.argc == 0 {
        // A bare RUN spawn delivers the honest argc=0 record. Code 9
        // sits outside the 0..=8 RUNV argc band, so the wire verdict
        // `wait pid=N exited code=9` attests the no-argv path —
        // distinct from `run echo`'s argc=1 readback, which shares
        // code 1 with every failure class below.
        print("[ECHO] FAIL reason=no-argv\n");
        exit(9);
    }

    // `argv[0]=… argc=…` on one line — the lane's named shape.
    print("[ECHO] argv[0]=");
    print(args.arg(0).unwrap_or("?"));
    print(" argc=");
    print_dec(args.argc as u64);
    print("\n");
    let mut i = 1u32;
    while let Some(a) = args.arg(i) {
        print("[ECHO] argv[");
        print_dec(i as u64);
        print("]=");
        print(a);
        print("\n");
        i += 1;
    }
    print("[ECHO] envc=");
    print_dec(args.envc as u64);
    print("\n");
    let mut i = 0u32;
    while let Some(e) = args.env(i) {
        print("[ECHO] env[");
        print_dec(i as u64);
        print("]=");
        print(e);
        print("\n");
        i += 1;
    }

    // `run echo --envp <entry>` — the envp-content readback: scan the
    // DDENV envp block for the exact `NAME=value` token and answer on
    // out-of-band codes so the wire attests CONTENT crossed the RUNV
    // transport, not just that a child ran. 30 = entry present, 31 =
    // absent, 32 = no expectation token given; all sit outside the
    // 0..=8 argc band and the argc=0 arm's 9.
    if args.arg(1) == Some("--envp") {
        let Some(want) = args.arg(2) else {
            print("[ECHO] FAIL reason=envp-scan-no-entry\n");
            exit(32);
        };
        let mut found = 0u32;
        let mut i = 0u32;
        while let Some(e) = args.env(i) {
            if e == want {
                found = 1;
            }
            i += 1;
        }
        print("[ECHO] envp-scan want=");
        print(want);
        print(" found=");
        print_dec(found as u64);
        print("\n");
        exit(if found == 1 { 30 } else { 31 });
    }

    // The exit code is the argv readback — bounded by the contract's
    // own argv cap so it always fits the low-32 exit-code field.
    let code = args.argc.min(SPAWN_ARGV_MAX as u32) as i32;
    print("[ECHO] exit code=");
    print_dec(code as u32 as u64);
    print("\n");
    exit(code)
}
