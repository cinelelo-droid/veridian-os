//! Native single-file RAM removal through the filesystem service API.
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::exit;
use userland_rt::{corroborate_ddenv_zero, ddenv_args, entry_rdi, removal, services};

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}
userland_rt::domain_entry!();

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR || !corroborate_ddenv_zero(rdi) {
        exit(2);
    }
    let Some(args) = ddenv_args(rdi) else {
        exit(2);
    };
    exit(run(args))
}

fn run(args: &libveridian::ddenv::DdenvArgs) -> i32 {
    if args.argc != 2 {
        let _ = services::write_stdout(b"usage: run rm <tmp:file>\r\n");
        return 2;
    }
    let Some(path) = args.arg(1) else {
        return 2;
    };
    match services::remove_file(path) {
        Ok(()) => {
            if services::write_stdout(b"rm: removed\r\n").is_ok() {
                0
            } else {
                1
            }
        }
        Err(failure) => {
            let _ = removal::report_failure(failure, services::write_stdout);
            1
        }
    }
}
