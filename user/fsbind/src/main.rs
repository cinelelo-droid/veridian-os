//! `user/fsbind` — Track U-corr2 evidence: the dead D3 leaseholder
//! (M-U2-2). HELLOs `vfs` AND `tmpfs`, then exits WITHOUT
//! `D3_OP_CLOSE` — both session slots stay bound to a tid whose
//! thread is gone. The provider's sessions-full admission sweep must
//! reclaim a PROVEN-dead holder (journal `d3 session reaped`); the
//! shell's fsprobe legs that follow are the readout. filereader's
//! parked-alive sessions are the counterexample: parking is not
//! death — they must survive every sweep.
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
use veridian_shared::d3_contract::{D3_OP_ACK, D3_VFS_HELLO};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[FSBIND] PANIC\n");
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
    print("[FSBIND] alive\n");
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[FSBIND] FSBIND_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print("\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[FSBIND] FAIL reason=ddenv-not-claims-free\n");
        park();
    }

    let ep_v = lookup_service(REG, "vfs", 512);
    let ep_t = lookup_service(REG, "tmpfs", 512);
    if ep_v == u64::MAX || ep_t == u64::MAX {
        print("[FSBIND] FAIL reason=provider-absent\n");
        park();
    }
    let bound_v = hello(ep_v);
    let bound_t = hello(ep_t);
    print("[FSBIND] bound vfs=");
    print_dec(bound_v as u64);
    print(" tmpfs=");
    print_dec(bound_t as u64);
    print("\n");
    if !bound_v || !bound_t {
        // A swept-admission is still an ACK — a refusal here means
        // the table was genuinely full of LIVE holders, so the run
        // reports it instead of fabricating a dead-lease leak.
        print("[FSBIND] FAIL reason=bind-refused\n");
        park();
    }

    // Exit WITHOUT close: the tid dies holding both sessions — the
    // dead-lease shape the M-U2-2 sweep exists to reclaim.
    print("[FSBIND] exiting epochs-held\n");
    process_exit()
}
