//! `user/uptime` -- time since boot on the monotonic scheduler clock,
//! plus the wall time when the clock is set. Output:
//! `up 0 days 00:01:23 (83 s)` and, if set, `now 2026-12-25 10:01:23 UTC`.
//! (A live-process count would need a pm LIST round trip; not included.)

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::{exit, print};
use libveridian::time::{Buf, format_unix, monotonic_us, wall_now_secs};
use userland_rt::print_dec;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

userland_rt::domain_entry!();

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let secs = monotonic_us() / 1_000_000;
    let mut b = Buf::<80>::new();
    b.push_str("up ");
    b.push_dec(secs / 86_400, 1);
    b.push_str(" days ");
    b.push_dec(secs % 86_400 / 3600, 2);
    b.push(b':');
    b.push_dec(secs % 3600 / 60, 2);
    b.push(b':');
    b.push_dec(secs % 60, 2);
    b.push_str(" (");
    print(b.as_str());
    print_dec(secs);
    print(" s)\n");
    match wall_now_secs() {
        Some(now) => {
            let mut w = Buf::<64>::new();
            w.push_str("now ");
            format_unix(now, "%F %T UTC\n", &mut w);
            print(w.as_str());
        }
        None => {
            print("now: clock not set\n");
        }
    }
    exit(0)
}
