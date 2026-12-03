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
    bind_session, bound_tid, err_marker, find_session, reap_release, serve_op, session_table,
    short_args, TMPFS_ARENA_BYTES, TMPFS_FILE_CAP, TMPFS_MAX_FILES,
};
use userland_rt::{
    call_words_deadline, corroborate_ddenv_zero, entry_rdi, halt, park, print_dec, print_hex,
    recv_out, reply_one, IPC_REPLY_TIMEOUT_US,
};
use veridian_shared::d3_contract::{
    d3_vfs_err, D3_OP_ACK, D3_OP_CLOSE, D3_VFS_ERR_NO_SESSION, D3_VFS_HELLO, D3_VFS_MAX_SESSIONS,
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

fn serve(door: u64) -> ! {
    let mut out = [0u64; 16];
    let mut w0 = recv_out(door, &mut out, 0);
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
        let tid = out[0];
        let reply = match w0 {
            // a-vfs-corr/F-VFS-1-1: the delivered-length word `out[2]`
            // (the sender's declared `1 + extra_words`) gates EVERY
            // armed op arm — each arm declares the arg-word count its
            // shape needs and a declared-short send refuses `malformed`
            // instead of running on zero-filled words. HELLO and
            // OP_CLOSE carry no args: they need the op word alone.
            D3_VFS_HELLO if out[2] < 1 => short_args(w0),
            D3_VFS_HELLO => match bind_session(tid) {
                Ok(()) => D3_OP_ACK,
                Err(_code) => {
                    // e2e-shell-lifecycle (F-E2E-SH-1): the
                    // admission sweep, re-armed with the SOUND
                    // oracle — the corr/probe-death-siblings
                    // retirement held because no confirmed-dead
                    // oracle for a foreign tid existed; the
                    // registry's OP_PROBE_DEATH is one now (it
                    // re-proves death registry-side, so a live
                    // or unproven holder can never fall here).
                    // On a full table every bound holder is
                    // probed; each proven-dead slot is released
                    // exactly as its own D3_OP_CLOSE would
                    // (fds + stage) and journalled `session
                    // reaped`, then the bind retries once. A
                    // table that is honestly full still earns
                    // the typed sessions-full.
                    for i in 0..D3_VFS_MAX_SESSIONS {
                        let Some(dead_tid) = bound_tid(i) else {
                            continue;
                        };
                        if !registry_probe_dead(dead_tid) {
                            continue;
                        }
                        reap_release(i);
                        print("[TMPFS] session reaped tid=");
                        print_hex(dead_tid);
                        print("\n");
                    }
                    match bind_session(tid) {
                        Ok(()) => D3_OP_ACK,
                        Err(code) => {
                            err_marker(w0, "sessions-full");
                            d3_vfs_err(code)
                        }
                    }
                }
            },
            // Idempotent epoch teardown — release the caller's own
            // session, drop every fd it owned (file slots survive).
            D3_OP_CLOSE if out[2] < 1 => short_args(w0),
            D3_OP_CLOSE => {
                if let Some(idx) = find_session(tid) {
                    reap_release(idx);
                }
                D3_OP_ACK
            }
            _ => match find_session(tid) {
                None => {
                    err_marker(w0, "no-session");
                    d3_vfs_err(D3_VFS_ERR_NO_SESSION)
                }
                Some(idx) => serve_op(session_table(), idx, w0, &out),
            },
        };
        w0 = reply_one(door, reply, &mut out);
    }
}
