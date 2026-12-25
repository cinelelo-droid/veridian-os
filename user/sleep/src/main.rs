//! `user/sleep` -- `run sleep N` blocks for N seconds (fractions allowed:
//! `0.5`, `1.25`). The wait is a deadline receive on an endpoint nobody
//! sends to (`libveridian::time::sleep_us`): the thread is parked by the
//! kernel, other programs keep running. Prints how long the monotonic
//! clock really advanced. Exit 2 = bad operand, 3 = could not arm the wait.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::{exit, print};
use libveridian::time::{monotonic_us, parse_interval_us, sleep_us};
use userland_rt::{ddenv_args, entry_rdi, print_dec};

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

userland_rt::domain_entry!();

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let arg = ddenv_args(entry_rdi()).and_then(|a| a.arg(1));
    let Some(us) = arg.and_then(parse_interval_us) else {
        print("sleep: invalid time interval (usage: sleep SECONDS)\n");
        exit(2);
    };
    let t0 = monotonic_us();
    if sleep_us(us).is_err() {
        print("sleep: cannot arm the timed wait rc=");
        userland_rt::print_hex(libveridian::time::LAST_RC.load(core::sync::atomic::Ordering::Relaxed));
        print("\n");
        exit(3);
    }
    let dt = monotonic_us().saturating_sub(t0);
    print("sleep: slept ");
    print_dec(dt);
    print(" us (requested ");
    print_dec(us);
    print(")\n");
    exit(0)
}
