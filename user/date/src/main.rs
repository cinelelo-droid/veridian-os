//! `user/date` -- wall-clock date (UTC). `run date` prints
//! `Fri Dec 25 10:00:05 UTC 2026`; `run date +%s` the Unix seconds;
//! `run date +FORMAT` a strftime subset (`%Y %m %d %H %M %S %s %F %T %a
//! %b %Z %%`). The kernel publishes the boot-time CMOS RTC in the
//! telemetry page; an unusable RTC prints `date: clock not set` and
//! exits 1 -- never a guessed date. Exit 2 = bad operand.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::syscalls::{exit, print};
use libveridian::time::{Buf, format_unix, wall_now_secs};
use userland_rt::{ddenv_args, entry_rdi};

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

userland_rt::domain_entry!();

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let mut fmt = Buf::<96>::new();
    let mut have_fmt = false;
    if let Some(args) = ddenv_args(entry_rdi()) {
        let mut i = 1u32;
        while let Some(a) = args.arg(i) {
            if i == 1 {
                match a.strip_prefix('+') {
                    Some(f) => {
                        fmt.push_str(f);
                        have_fmt = true;
                    }
                    None => {
                        print("date: invalid argument (usage: date [+FORMAT])\n");
                        exit(2);
                    }
                }
            } else if have_fmt {
                // The shell splits on spaces: `date +%F %T` arrives as two tokens.
                fmt.push(b' ');
                fmt.push_str(a);
            }
            i += 1;
        }
    }
    let Some(now) = wall_now_secs() else {
        print("date: clock not set\n");
        exit(1);
    };
    let mut out = Buf::<160>::new();
    let f = if have_fmt { fmt.as_str() } else { "%a %b %d %H:%M:%S %Z %Y" };
    format_unix(now, f, &mut out);
    out.push(b'\n');
    print(out.as_str());
    exit(0)
}
