//! `user/pmhold` -- e2e-ipc-multiproc evidence: a LIVE pm-epoch
//! holder (the multiprocess-contention leg). HELLOs the pm spawn
//! door -- binding the single-requester epoch -- then stays alive
//! holding it for a bounded REAL-TIME window (the published
//! scheduler clock, `sched_now_us`, not a yield count -- TCG jitter
//! can never stretch or collapse the window). While it holds, every
//! other pm client's HELLO collides `busy`: the shell's `run`/`ps`/
//! `kill`/`status` legs earn the typed `pm: door absent or epoch
//! busy` refusal -- the sanctioned live-holder starvation (A-I1-6),
//! exercised on the wire. It then CLOSEs and SYS_PROCESS_EXITs:
//! release is an ordinary CLOSE (never a proven-dead reclaim -- that
//! leg is pmprobe's), so the next client HELLO binds clean and the
//! pm door serves again immediately.
//!
//! Budget: same 24-PT_LOAD-page bound as every spawned program --
//! no slice/`copy_from_slice` panic paths, no `core::fmt`.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, process_exit, sched_now_us, yield_now};
use userland_rt::{
    call_words, corroborate_ddenv_zero, entry_rdi, lookup_service, park, print_dec, print_hex,
};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;
use veridian_shared::spawn_contract as sc;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[PMHOLD] PANIC\n");
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture -- userland_rt's trampoline.
userland_rt::domain_entry!();

const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;

/// The live-hold window -- long enough under TCG for the injector's
/// contending-HELLO legs (each a prompt-gated `pm: door absent or
/// epoch busy` refusal) and short enough that the block still fits
/// the run's timeout. Bounded on the real scheduler clock.
const HOLD_US: u64 = 45_000_000;

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[PMHOLD] alive\n");
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[PMHOLD] PMHOLD_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print("\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[PMHOLD] FAIL reason=ddenv-not-claims-free\n");
        park();
    }

    let ep = lookup_service(REG, "pm", 512);
    print("[PMHOLD] lookup pm=");
    print_hex(ep);
    print("\n");
    if ep == u64::MAX {
        print("[PMHOLD] FAIL reason=pm-absent\n");
        park();
    }

    // Bind the epoch -- like pmprobe's open loop: the shell that
    // spawned us may still hold its own epoch through the `run`
    // leg's CLOSE, so HELLO retries on `busy`.
    let mut w = [0u64; 8];
    w[0] = sc::SPAWN_OP_HELLO;
    w[1] = (sc::SPAWN_VERSION_MIN as u64) | ((sc::SPAWN_VERSION_MAX as u64) << 32);
    let mut class = u64::MAX;
    for _ in 0..512 {
        let reply = call_words(ep, &w);
        let (c, _) = sc::spawn_reply_split(reply);
        class = c;
        if class == sc::SPAWN_OP_ACK {
            break;
        }
        yield_now();
    }
    print("[PMHOLD] hello class=");
    print_dec(class);
    print("\n");
    if class != sc::SPAWN_OP_ACK {
        print("[PMHOLD] FAIL reason=hello-refused\n");
        park();
    }

    // The leg's evidence edge: the epoch is LIVE-held from here to
    // `[PMHOLD] released` -- every foreign HELLO in the window is a
    // contending client (busy), never a steal.
    print("[PMHOLD] epoch-held\n");
    let deadline = sched_now_us().saturating_add(HOLD_US);
    while sched_now_us() < deadline {
        yield_now();
    }

    let _ = call_words(ep, &[sc::SPAWN_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    print("[PMHOLD] released\n");
    print("[PMHOLD] exit\n");
    process_exit()
}
