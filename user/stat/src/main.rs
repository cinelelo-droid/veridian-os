//! Native name-based file metadata snapshot through the service fabric.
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
    if args.argc != 2 {
        let _ = services::write_stdout(b"usage: run stat <tmp:|blk:file>\r\n");
        return 2;
    }
    let Some(path) = args.arg(1) else {
        return 2;
    };
    match services::stat_file(path)
        .and_then(|entry| directory_apps::stat(&entry, path, services::write_stdout))
    {
        Ok(()) => 0,
        Err(error) => {
            let _ = services::write_stdout(b"stat: err ");
            let _ = services::write_stdout(error.name().as_bytes());
            let _ = services::write_stdout(b"\r\n");
            1
        }
    }
}
