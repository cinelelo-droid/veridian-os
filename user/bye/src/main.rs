//! `user/bye` — the exiting program (U-rev M-U-1b wedge). Where
//! `user/hello` parks forever (the pool-fill cells depend on it not
//! exiting), bye runs the same corroboration surface — entry-RDI +
//! arg0 + zero-entry DDENV + a registry lookup through the badged,
//! lookup-scoped mint — then calls `SYS_PROCESS_EXIT` and dies for
//! real. The pm door's RUN-time lazy sweep must then probe the band
//! dead (the band TCB's bound thread is reaped by the scheduler
//! post-switch) and release the band — `run bye` twice reuses band 0,
//! and that reuse is the wedge cell's pinned evidence.
//!
//! Link contract is `userland_rt::domain_entry!()` — same as hello.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, process_exit, thread_arg0};
use userland_rt::{corroborate_ddenv_zero, entry_rdi, park, print_hex};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

/// A claims-free spec declares no device requests — the panic path is
/// the hlt park vfs/assistant carry.
#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — emitted by userland_rt's trampoline
// (`sym rust_entry` resolves to the domain entry below).
userland_rt::domain_entry!();

/// Domain entry — corroborate the claims-free spawn env, exercise the
/// badged registry mint's LOOKUP arm (M-U-2a: lookup stays open to a
/// spawned program even though REGISTER is refused), then exit.
#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[BYE] alive\n");

    let rdi = entry_rdi();
    let arg0 = thread_arg0();
    if rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        print("[BYE] BYE_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        print("[BYE] FAIL reason=not-a-domain-spawn\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[BYE] FAIL reason=ddenv-not-claims-free\n");
        park();
    }

    let blk = userland_rt::lookup_service(DOMAIN_SERVICE_REGISTRY_SLOT, "blk", 64);
    print("[BYE] registry blk=");
    print_hex(blk);
    print("\n");

    print("[BYE] exit\n");
    process_exit()
}
