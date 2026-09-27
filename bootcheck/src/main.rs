//! `bootcheck.elf` — Wave A-c1: the bootcheck service domain, skeleton
//! stage.
//!
//! Per PLAN-TRACKU-NEXT ruling 1 ("bootcheck domain" — ruled
//! 2026-09-27 by architect under user directive) and
//! `docs/plans/WAVE-A-INIT-SLIM-MAP.md`, the init-resident evidence
//! stack (self-tests, probes, serial markers consumed by host pins
//! and the TCG fleet) moves out of `init.elf` into this domain,
//! leaving init with boot + spawn + bookkeeping only.
//!
//! A-c1 lands the skeleton only: a claims-free `DRIVER_DOMAINS` spec
//! (empty `requests`, `claim_span = EMPTY`, no platform claim, no
//! service door, no registry door) that corroborates the uniform
//! DDENV boot contract, announces `[bootcheck] up`, and parks. Every
//! capability the real gauntlet will need is declared in
//! `docs/tracku/WAVE-A-C1.md` with the A-c step that first uses it;
//! nothing is minted ahead of its consumer.

#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::print;
use userland_rt::{corroborate_ddenv_zero, entry_rdi, halt, park};

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[BOOTCHECK] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let entry_rdi = entry_rdi();
    if entry_rdi != DDENV_MAP_VADDR {
        print("[BOOTCHECK] FAIL reason=rdi-door\n");
        park();
    }
    if !corroborate_ddenv_zero(entry_rdi) {
        print("[BOOTCHECK] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[bootcheck] up\n");
    park()
}
