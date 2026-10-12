//! Native bounded RAM-file generation; no stdin or heap allocation.
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::exit;
use userland_rt::{corroborate_ddenv_zero, ddenv_args, entry_rdi, genfile, services};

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
    let usage = || {
        let _ = services::write_stdout(b"usage: run genfile <tmp:file> <0..65536> [pattern]\r\n");
        2
    };
    if args.argc != 3 && args.argc != 4 {
        return usage();
    }
    let (Some(path), Some(text)) = (args.arg(1), args.arg(2)) else {
        return usage();
    };
    let Ok(len) = genfile::size(text) else {
        return usage();
    };
    let pattern = if args.argc == 4 {
        let Some(pattern) = args.arg(3).filter(|p| !p.is_empty()) else {
            return usage();
        };
        Some(pattern.as_bytes())
    } else {
        None
    };
    match services::create_file_with(path, len, |offset, bytes| {
        genfile::fill(offset, bytes, pattern)
    }) {
        Ok(count) => {
            if genfile::success(count, services::write_stdout).is_ok() {
                0
            } else {
                1
            }
        }
        Err(failure) => {
            let _ = genfile::failure(failure, services::write_stdout);
            1
        }
    }
}
