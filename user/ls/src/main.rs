//! Native flat directory listing through the filesystem and console services.
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::exit;
use userland_rt::{corroborate_ddenv_zero, ddenv_args, directory_apps, entry_rdi, services};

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
    let (root, long) = match (args.argc, args.arg(1), args.arg(2)) {
        (1, _, _) => ("blk:", false),
        (2, Some("-l"), _) => ("blk:", true),
        (2, Some(root), _) => (root, false),
        (3, Some("-l"), Some(root)) => (root, true),
        _ => {
            let _ = services::write_stdout(b"usage: run ls [-l] [tmp:|blk:]\r\n");
            return 2;
        }
    };
    let result = services::list_files(root)
        .and_then(|directory| directory_apps::list(&directory, long, services::write_stdout));
    match result {
        Ok(()) => 0,
        Err(error) => {
            let _ = services::write_stdout(b"ls: err ");
            let _ = services::write_stdout(error.name().as_bytes());
            let _ = services::write_stdout(b"\r\n");
            1
        }
    }
}
