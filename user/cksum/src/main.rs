//! Native single-file POSIX checksum over a bounded binary file stream.
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::exit;
use userland_rt::{corroborate_ddenv_zero, ddenv_args, entry_rdi, file_apps, services};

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
        let _ = services::write_stdout(b"usage: run cksum <tmp:|blk:file>\r\n");
        return 2;
    }
    let Some(path) = args.arg(1) else {
        return 2;
    };
    match file_apps::cksum(
        path,
        |sink| services::read_file(path, sink),
        services::write_stdout,
    ) {
        Ok(_) => 0,
        Err(error) => {
            let _ = services::write_stdout(b"cksum: err ");
            let _ = services::write_stdout(error.name().as_bytes());
            let _ = services::write_stdout(b"\r\n");
            1
        }
    }
}
