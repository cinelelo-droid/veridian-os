//! `user/flood` -- program-output test source (orch5-stdout).
//! `run flood N [crash|park]` prints a start line, N numbered 64-byte
//! lines, then `flood: last-bytes <mode>`, and ends as asked: exit 0
//! (default), a ring-3 fault right after the last byte (`crash`), or a
//! live yield loop that waits to be killed (`park`). Exit 2 = bad operand.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::{exit, print};
use userland_rt::{ddenv_args, entry_rdi, park};

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

userland_rt::domain_entry!();

const LINE: &[u8; 64] = b"flood 00000 abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNO\n";

fn usage() -> ! {
    print("flood: usage: flood N [crash|park]  (N <= 99999)\n");
    exit(2)
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let Some(args) = ddenv_args(entry_rdi()) else { usage() };
    let mut n = 0u32;
    match args.arg(1) {
        Some(a) if !a.is_empty() && a.len() <= 5 && a.bytes().all(|b| b.is_ascii_digit()) => {
            for b in a.bytes() {
                n = n * 10 + (b - b'0') as u32;
            }
        }
        _ => usage(),
    }
    let mode = args.arg(2).unwrap_or("exit");
    if mode != "exit" && mode != "crash" && mode != "park" {
        usage();
    }
    let mut line = *LINE;
    for i in 0..n {
        let mut v = i;
        for d in line[6..11].iter_mut().rev() {
            *d = b'0' + (v % 10) as u8;
            v /= 10;
        }
        print(core::str::from_utf8(&line).unwrap_or("?\n"));
    }
    match mode {
        "crash" => {
            print("flood: last-bytes crash\n");
            // `hlt` is privileged: #GP in ring 3, on purpose.
            userland_rt::halt()
        }
        "park" => {
            print("flood: last-bytes park\n");
            park()
        }
        _ => {
            print("flood: last-bytes exit\n");
            exit(0)
        }
    }
}
