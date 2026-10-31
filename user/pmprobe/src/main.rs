//! `user/pmprobe` — Track U-corr2 evidence, both pm findings at
//! once:
//!
//!   * M-U2-3 caller-class gate: a spawned program's tid is
//!     recorded on its pool band at RUN — the pm door sees the
//!     kernel-delivered `sender_tid` and every RUN/KILL/BUDGET from
//!     a live band's tid is the typed `forbidden` (code 14). This
//!     program is the caller the gate exists for.
//!   * M-U2-1 dead-epoch reclaim: it HELLOs (binding the epoch —
//!     epoch-lifecycle stays open to the spawned class), then exits
//!     WITHOUT `SPAWN_OP_CLOSE`. The shell's next pm command finds a
//!     dead `bound_tid`, reclaims it (`pm epoch reclaimed dead-tid`),
//!     and is admitted — not `busy` forever.
//!
//! Budget: same 24-PT_LOAD-page bound as every spawned program —
//! no slice/`copy_from_slice` panic paths, no `core::fmt`.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, process_exit, yield_now};
use userland_rt::{
    call_words, corroborate_ddenv_zero, entry_rdi, lookup_service, park, print_dec,
    print_hex,
};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;
use veridian_shared::spawn_contract as sc;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[PMPROBE] PANIC\n");
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — userland_rt's trampoline.
userland_rt::domain_entry!();

const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;

/// Send `op` on the bound epoch and print the typed reply code —
/// the gate's readout: every init-authority op lands `forbidden`.
fn probe_op(ep: u64, op: u64, tag: &str) {
    let reply = call_words(ep, &[op, 0, 0, 0, 0, 0, 0, 0]);
    let (class, code) = sc::spawn_reply_split(reply);
    print("[PMPROBE] ");
    print(tag);
    print(" class=");
    print_dec(class);
    print(" code=");
    print_dec(code);
    print("\n");
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[PMPROBE] alive\n");
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[PMPROBE] PMPROBE_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print("\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[PMPROBE] FAIL reason=ddenv-not-claims-free\n");
        park();
    }

    let ep = lookup_service(REG, "pm", 512);
    print("[PMPROBE] lookup pm=");
    print_hex(ep);
    print("\n");
    if ep == u64::MAX {
        print("[PMPROBE] FAIL reason=pm-absent\n");
        park();
    }

    // Bind the epoch — the spawned class may still HELLO/CLOSE/LIST
    // (bounded read lease; mutating ops are what the gate types).
    // The shell that spawned us still holds its own epoch until its
    // `run` leg CLOSES — HELLO retries on `busy` like every pm
    // client's open loop.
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
    print("[PMPROBE] hello class=");
    print_dec(class);
    print("\n");
    if class != sc::SPAWN_OP_ACK {
        print("[PMPROBE] FAIL reason=hello-refused\n");
        park();
    }

    // The gate legs: all three init-authority ops → forbidden(14).
    probe_op(ep, sc::SPAWN_OP_RUN, "run");
    probe_op(ep, sc::SPAWN_OP_KILL, "kill");
    probe_op(ep, sc::SPAWN_OP_BUDGET, "budget");

    // Exit WITHOUT close: bound_tid now names a dead tid — the
    // M-U2-1 reclaim shape the shell's next pm command reads.
    print("[PMPROBE] exiting epoch-held\n");
    process_exit()
}
