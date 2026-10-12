//! `pm.elf` — the Track U Wave C process-manager domain (C-pm,
//! rulings §4.4+§4.8): init's spawn authority extracted into a
//! dedicated ELF domain. The spawn door (`spawn_door`), the process
//! table (`proc_table`), the band pool (`spawn_pool`), the tar
//! reader (`tar`), and the claims-free ELF-load spine (`pm_loader`)
//! all moved here verbatim-class; init's remaining spawn surface is
//! the bootstrap set (registry, agents, DRIVER_DOMAINS, pm itself).
//!
//! Delegation at spawn (see `veridian_shared::pm_pack`):
//!   * `PM_REGISTRY_ENDPOINT_SLOT` (5) — an unbadged WRITE copy of
//!     the registry endpoint, init-minted: pm's service surface
//!     (OP_REGISTER "pm", OP_NOTIFY_EXIT lease reports) and the mint
//!     source for badged client copies into spawned children.
//!   * `PM_PACK_FRAME_BASE + i` (64..) — the delegation pack frames,
//!     moved into pm's root: frame 0 is the header + seed rows
//!     (boot proc census + boot-domain tid map), frames 1.. carry a
//!     mini-ustar of the initramfs's `user-*.elf` members — program
//!     bytes init could not mint (it holds no caps for the
//!     kernel-mapped initramfs), so they are copied, not delegated.
//!   * Bootstrap Untyped at slot 1 — pm's retype authority for
//!     door/probe/pool objects (the delegated mint chain).
//!
//! pm's entry thread IS the door server — the dedicated door thread
//! init used to stage is gone (the domain's own staged stack carries
//! the spawn path's frame). The wire (ops 0x70..0x7C incl.
//! RUNV/ARG) and the registry name "pm" are byte-identical; the
//! endpoint's OWNER changed, not the bytes.
//!
//! Failure domain (C-pm-r1, N-PM-3): there is exactly one thread and
//! no reaper/restart path. A fault before `serve` runs (`pack::mount`
//! fail-fast, or `[PM] PANIC` → `halt()`) means the door endpoint is
//! never minted and "pm" never registers — clients get a clean
//! registry-lookup refusal. A fault AFTER registration leaves an
//! extant-but-unserved endpoint: every `ipc_call` into the door
//! wedges on it forever. That asymmetry is deliberate — pm must
//! never come up half-provisioned.

#![no_std]
#![no_main]
// The moved door/pool/table files keep their init-side shapes
// verbatim — including entries pm's own spawn path never consumes
// (e.g. the door-thread slot constants, unused proc-row views).
#![allow(dead_code)]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::print;
use userland_rt::{corroborate_ddenv_zero, entry_rdi, halt, park};

mod pack;
mod pm_loader;
mod proc_table;
mod runtime;
mod spawn_door;
mod spawn_pool;
mod tar;
mod elf_image;
mod tmpfs_exec;
mod tmpfs_native;

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[PM] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    // Claims-free domain contract — the same DDENV-zero corroboration
    // every userland_rt domain runs.
    let entry_rdi = entry_rdi();
    if entry_rdi != DDENV_MAP_VADDR {
        print("[PM] PM_RDI_MISMATCH\n");
        park();
    }
    if !corroborate_ddenv_zero(entry_rdi) {
        print("[PM] FAIL reason=ddenv-not-claims-free\n");
        park();
    }

    // Delegation pack: map + seed the moved boot state (proc census,
    // tid→name map) and bind the program tar for the door.
    pack::mount();

    // The door serve loop — never returns.
    spawn_door::serve()
}
