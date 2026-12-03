//! `tmpfs.elf` — the Track U.6 in-RAM write-path provider (R-U-4).
//!
//! A claims-free `DRIVER_DOMAINS` service on `userland_rt` serving the
//! SAME D3_VFS wire as `vfs` (A-U6-VFS): HELLO-bind + reply-bound +
//! per-session pull, the v1 ops OPEN/READ/CLOSE, the v2 enumeration
//! ops LS/STAT/SEEK — and, uniquely here, the write-path ops
//! CREATE/WRITE/DELETE. Clients cannot tell the two providers apart at
//! the contract level; the shell splits namespaces (`tmp:` prefix → this
//! door, bare path → `vfs`).
//!
//! This file is only the *door*: the entry trampoline, the DDENV
//! corroboration, the registry publish, and the receive/reply loop. The
//! op arms, the RAM arena and the session/fd tables live in the
//! `tmpfs_core` library (`src/lib.rs`) so a host test can drive them
//! without a boot — a `bin` target that defines `#[panic_handler]` cannot
//! be a test target (`E0152: duplicate lang item panic_impl`), which is
//! what kept this whole alphabet boot-only until the split.
//!
//! The arena is honest and statically bounded: `TMPFS_MAX_FILES` = 8
//! files, each a dedicated `TMPFS_FILE_CAP` = 8KiB slice of the
//! `TMPFS_ARENA_BYTES` = 64KiB arena — total data demand is structural,
//! never a runtime allocation. Recorded bounds for disposition: 64KiB bss
//! inside this domain's own address space, ~1 spawned-domain of CDT
//! headroom under the full fabric (the U5 edge — anything bigger is the
//! architect's call, not a quiet bump).
//!
//! Write semantics, recorded per the amendment:
//!   * `CREATE name` — empty file: reuses a dead slot; an existing name
//!     truncates in place (len → 0, position preserved).
//!   * `WRITE fd len d0..d4` — ≤40 bytes at the fd's cursor; cursor < len
//!     overwrite-extends, cursor == len appends, cursor > len is
//!     `malformed` (no sparse files).
//!   * Per-file overflow is `file-too-large`; a ninth CREATE is
//!     `too-many-files`; `no-space` stays reserved for a shared-pool
//!     allocator if one is ever wanted.
//!   * `DELETE name` frees the slot — open fds on a deleted file resolve
//!     to `bad-handle` (the slot's `used` flag gates them).
//!   * `SEEK` clamps into 0..=len (position may sit at len for
//!     append-shaped writes).

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::ipc::OP_PROBE_DEATH;
use libveridian::syscalls::{cnode_revoke, print};
use tmpfs_core::{
    dispatch_one, Door, TMPFS_ARENA_BYTES, TMPFS_FILE_CAP, TMPFS_MAX_FILES,
};
use userland_rt::{
    call_words_deadline, corroborate_ddenv_zero, entry_rdi, halt, park, print_dec, print_hex,
    recv_out, reply_one, IPC_REPLY_TIMEOUT_US,
};
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[TMPFS] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

/// The provider's `[D3] ERR` narration: the same calls, in the same
/// order, the arm-level `err_marker` used to make inline. The core crate
/// owns the text so a host test can capture it; the binary owns the UART.
fn print_diag(op: u64, reason: &str) {
    print("[D3] ERR op=");
    print_hex(op);
    print(" reason=");
    print(reason);
    print("\n");
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    tmpfs_core::set_diag_sink(print_diag);
    print("[TMPFS] alive\n");
    let entry_rdi = entry_rdi();
    if entry_rdi != DDENV_MAP_VADDR {
        print("[TMPFS] TMPFS_RDI_MISMATCH rdi=");
        print_hex(entry_rdi);
        print("\n");
        print("[TMPFS] FAIL reason=rdi-door\n");
        park();
    }
    if !corroborate_ddenv_zero(entry_rdi) {
        print("[TMPFS] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[TMPFS] TMPFS_DDENV_CORROBORATED devices=0\n");
    print("[TMPFS] arena bytes=");
    print_dec(TMPFS_ARENA_BYTES as u64);
    print(" files=");
    print_dec(TMPFS_MAX_FILES as u64);
    print(" cap=");
    print_dec(TMPFS_FILE_CAP as u64);
    print("\n");

    // The registered name publishes only behind a serving door.
    if !userland_rt::register_service(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        "tmpfs",
        DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
        64,
    ) {
        print("[TMPFS] FAIL reason=tmpfs-register\n");
        park();
    }
    print("[TMPFS] tmpfs registered\n");
    print("[TMPFS] serving door=97\n");
    serve(DOMAIN_SERVICE_SELF_ENDPOINT_SLOT)
}

// ---- The serve loop — the same reply-bound D3_VFS shape as vfs -------

/// e2e-shell-lifecycle (F-E2E-SH-1): this domain's confirmed-dead
/// oracle — an `OP_PROBE_DEATH` consult on the registry endpoint
/// the domain already owns (badge-0, row-owning). The registry
/// re-proves death with its init-minted scratch-TCB bind and
/// replies status word0 == 0 only when the tid is proven dead;
/// every other word — live, unproven, a refusal, a deadline lapse
/// — keeps the lease. Deadline-armed like the lookup legs: a busy
/// registry must not wedge the serve loop.
const PROBE_DEATH_TIMEOUT_US: u64 = IPC_REPLY_TIMEOUT_US;
fn registry_probe_dead(tid: u64) -> bool {
    if tid == 0 {
        return false;
    }
    call_words_deadline(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        &[OP_PROBE_DEATH, tid, 0, 0, 0, 0, 0, 0],
        PROBE_DEATH_TIMEOUT_US,
    ) == 0
}

/// The binary's half of the dispatch: the exchange syscall, the registry
/// oracle and the reap journal. Everything the loop *decides* lives in
/// `tmpfs_core::dispatch_one`.
struct DoorIpc {
    ep: u64,
}

impl DoorIpc {
    fn new(ep: u64) -> Self {
        DoorIpc { ep }
    }
}

impl Door for DoorIpc {
    fn exchange(&mut self, reply: Option<u64>, out: &mut [u64; 16]) -> u64 {
        match reply {
            Some(word) => reply_one(self.ep, word, out),
            None => recv_out(self.ep, out, 0),
        }
    }

    fn probe_dead(&mut self, tid: u64) -> bool {
        registry_probe_dead(tid)
    }

    fn reaped(&mut self, tid: u64) {
        print("[TMPFS] session reaped tid=");
        print_hex(tid);
        print("\n");
    }
}

fn serve(door: u64) -> ! {
    let mut out = [0u64; 16];
    let mut ipc = DoorIpc::new(door);
    let mut w0 = ipc.exchange(None, &mut out);
    loop {
        // m-U2-4: deposit hygiene is loop-top, not HELLO-only —
        // every message may deposit ≤3 caps (the wire reserve
        // carries no authority) and the domain CNode is bounded, so
        // each message's deposits are freed before dispatch.
        if out[12] > 0 {
            let _ = cnode_revoke(out[13]);
            for i in 1..out[12].min(3) {
                let _ = cnode_revoke(out[13 + i as usize]);
            }
        }
        let reply = dispatch_one(&mut ipc, w0, &out);
        w0 = ipc.exchange(Some(reply), &mut out);
    }
}
