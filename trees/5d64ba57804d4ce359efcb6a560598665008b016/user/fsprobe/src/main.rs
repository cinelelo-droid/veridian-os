//! `user/fsprobe` — Track U-corr2 evidence: the post-sweep admission
//! (M-U2-2 legs b/d). HELLOs `vfs` AND `tmpfs` after fsbind's dead
//! leases filled the session table beside filereader's parked-alive
//! ones: admission means the sweep reaped the PROVEN-dead holders
//! (`d3 session reaped`) and left the live leases standing —
//! `bound vfs=1 tmpfs=1` is the readout. Exits normally (it CLOSES
//! its own epochs on the way out, unlike fsbind).
//!
//! Budget: same 24-PT_LOAD-page bound as every spawned program —
//! no slice/`copy_from_slice` panic paths, no `core::fmt`.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, process_exit};
use userland_rt::{
    call_words, corroborate_ddenv_zero, entry_rdi, lookup_service, park, print_dec,
    print_hex,
};
use veridian_shared::d3_contract::{D3_OP_ACK, D3_OP_CLOSE, D3_VFS_HELLO};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[FSPROBE] PANIC\n");
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — userland_rt's trampoline.
userland_rt::domain_entry!();

const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;

fn hello(ep: u64) -> bool {
    call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) == D3_OP_ACK
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[FSPROBE] alive\n");
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[FSPROBE] FSPROBE_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print("\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[FSPROBE] FAIL reason=ddenv-not-claims-free\n");
        park();
    }

    let ep_v = lookup_service(REG, "vfs", 512);
    let ep_t = lookup_service(REG, "tmpfs", 512);
    if ep_v == u64::MAX || ep_t == u64::MAX {
        print("[FSPROBE] FAIL reason=provider-absent\n");
        park();
    }
    let bound_v = hello(ep_v);
    let bound_t = hello(ep_t);
    print("[FSPROBE] bound vfs=");
    print_dec(bound_v as u64);
    print(" tmpfs=");
    print_dec(bound_t as u64);
    print("\n");

    // Clean exit: unlike fsbind, this one releases its own epochs —
    // the sweep's job was the DEAD leases, not this live client's.
    let _ = call_words(ep_v, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    let _ = call_words(ep_t, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    print("[FSPROBE] done\n");
    process_exit()
}
