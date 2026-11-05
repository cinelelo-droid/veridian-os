//! `bootcheck.elf` — the bootcheck service domain (Track U Wave A step 3,
//! `docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 A-c3): owns the evidence
//! gauntlet that used to run inside `init.elf`'s `sender_loop` — the same
//! self-tests, probes, and serial markers, now executed in this domain's
//! own Minimal-root CSpace on the bootstrap masters init mints into it
//! (`shared::slot_layout::BOOTCHECK_*`). The kernel still spawns init's
//! arg0 == 0/2 threads, but the receiver/worker roles live here as managed
//! threads; init's tail is now arm-door → idle.

#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::Ordering;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::print;
use userland_rt::{corroborate_ddenv_zero, entry_rdi, halt, park};
use veridian_shared::inventory::INVENTORY_MAP_VADDR;
use veridian_shared::slot_layout::{
    BOOTCHECK_INV_SCRATCH_SLOT, BOOTCHECK_PROBE_SCRATCH_SLOT,
    BOOTCHECK_R01B3_MODE_SLOT, BOOTCHECK_READY_SLOT,
};
use veridian_shared::syscall_abi::{CSPACE_SELF_SLOT, FRAME_MAP_WRITE};

mod choreo;
mod gauntlet;
mod runtime;
mod signal_scratch;

use gauntlet::*;
use runtime::*;

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[BOOTCHECK] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

/// True when `slot` in this root holds a cap — probed by copying it to a
/// scratch slot (an empty source makes the copy fail). A landed probe
/// copy is revoked again: the scratch must be empty for the next probe,
/// or every later `cap_present` dies on the occupied destination.
pub(crate) fn cap_present(slot: u64) -> bool {
    let present = cnode_copy(slot, CSPACE_SELF_SLOT, BOOTCHECK_PROBE_SCRATCH_SLOT) != u64::MAX;
    if present {
        let _ = cnode_revoke(BOOTCHECK_PROBE_SCRATCH_SLOT);
    }
    present
}

/// Spin until init's post-spawn provisioning mint has landed. init mints
/// the sentinel only after `arm_spawn_door`, so the gauntlet never outruns
/// the boot it is meant to check.
fn wait_for_provisioning() {
    while !cap_present(BOOTCHECK_READY_SLOT) {
        yield_now();
    }
}

/// The inventory page is mapped only into init's vspace — map a zeroed
/// frame at INVENTORY_MAP_VADDR here so the legs' `INVENTORY_MAGIC` guards
/// take their claim-free arm (the same path a profile that publishes no
/// claimable records produces inside init).
fn provision_inventory_scratch() -> bool {
    if retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, BOOTCHECK_INV_SCRATCH_SLOT)
        == u64::MAX
    {
        return false;
    }
    if vspace_map_frame(
        BOOTCHECK_INV_SCRATCH_SLOT,
        0,
        INVENTORY_MAP_VADDR,
        FRAME_MAP_WRITE,
    ) == u64::MAX
    {
        return false;
    }
    unsafe {
        core::ptr::write_bytes(INVENTORY_MAP_VADDR as *mut u8, 0, 4096);
    }
    true
}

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

    wait_for_provisioning();
    // wave-a-c4: the moved tcg/svc/pt choreography threads launch here —
    // init's sweep latched the doorbell program pre-READY, so this is a
    // read of the accumulated mask, not a rendezvous. Drivers parked on
    // their sync notifications resume as soon as the threads start.
    choreo::run_domain_choreo();
    if cap_present(BOOTCHECK_R01B3_MODE_SLOT) {
        gauntlet::R01B3_RUNTIME_MODE.store(true, Ordering::Release);
    }
    if !provision_inventory_scratch() {
        print("[BOOTCHECK] FAIL reason=inventory-scratch\n");
        park();
    }
    if !setup_bootstrap_ipc_endpoint() {
        park();
    }
    let endpoint_cptr = nested_endpoint_cptr(cspace_root_radix());
    if endpoint_cptr == u64::MAX {
        print("[BOOTCHECK] FAIL reason=endpoint-cptr\n");
        park();
    }
    spawn_role_twins();

    // Track U wave-a-c5: the `[REG] reply-failure` doomed probe — the
    // `_start` inline block is now this gauntlet leg. It consumes the
    // registry endpoint + agent-TCB mints (delivered pre-READY) and
    // runs once here, outside the gauntlet dispatch, so
    // `r01c2-runtime` builds keep the same evidence.
    let _ = gauntlet::validate_registry_reply_failure();

    run_gauntlet(endpoint_cptr)
}

#[cfg(feature = "r01c2-runtime")]
fn run_gauntlet(endpoint_cptr: u64) -> ! {
    r01c2_sender_loop(endpoint_cptr)
}

#[cfg(not(feature = "r01c2-runtime"))]
fn run_gauntlet(endpoint_cptr: u64) -> ! {
    sender_loop(endpoint_cptr)
}
