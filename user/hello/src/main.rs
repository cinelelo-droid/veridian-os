//! `user/hello` — the Track U program template (U2): the smallest
//! claims-free domain program on `userland_rt`. Every new program is
//! this file plus a workspace member line; the spawn wiring (`init`'s
//! `DRIVER_DOMAINS` spec) is deferred to U5 — this lane proves the
//! runtime contract compiles, links under `agent.ld`, and boots the
//! same entry env the service domains consume.
//!
//! Link contract (from `userland_rt`): `_start` is rt's `.weak`
//! prologue — it captures the entry `rdi` into `ENTRY_RDI` and jumps
//! the `#[unsafe(no_mangle)] rust_entry` below. The domain needs no
//! `_start` of its own.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, thread_arg0};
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

/// Domain entry. A claims-free `DRIVER_DOMAINS` spawn delivers
/// `DDENV_MAP_VADDR` on BOTH the entry-RDI door and thread arg0, and
/// the mapped env block reads back as zero-entry — corroborate all
/// three before touching anything the spec didn't provide.
#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[HELLO] alive\n");

    let rdi = entry_rdi();
    let arg0 = thread_arg0();
    if rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        print("[HELLO] HELLO_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        print("[HELLO] FAIL reason=not-a-domain-spawn\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[HELLO] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[HELLO] domain-arm corroborated\n");

    // The service band is minted by the spec: registry door EP@96 is
    // the discovery channel. A bounded lookup that misses returns
    // `u64::MAX` — the template names it rather than hanging (the
    // domain has no service of its own to publish).
    let blk = userland_rt::lookup_service(DOMAIN_SERVICE_REGISTRY_SLOT, "blk", 64);
    print("[HELLO] registry blk=");
    print_hex(blk);
    print("\n");

    print("[HELLO] done\n");
    park()
}
