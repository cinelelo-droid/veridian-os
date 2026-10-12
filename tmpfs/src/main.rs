//! `tmpfs.elf` — the Track U.6 in-RAM write-path provider (R-U-4).
//!
//! A claims-free `DRIVER_DOMAINS` service on `userland_rt` serving the
//! SAME D3_VFS wire as `vfs` (A-U6-VFS): HELLO-bind + reply-bound +
//! per-session pull, the v1 ops OPEN/READ/CLOSE, the v2 enumeration
//! ops LS/STAT/SEEK — and, uniquely here, the write-path ops
//! CREATE/WRITE/DELETE. Clients cannot tell the two providers apart at
//! the contract level; the shell splits namespaces (`tmp:` prefix →
//! this door, bare path → `vfs`).
//!
//! The arena is honest and statically bounded: `TMPFS_MAX_FILES` = 8
//! files sharing the `TMPFS_ARENA_BYTES` = 64KiB arena in 4KiB
//! pages (U42). One file may use the whole pool; data demand is
//! structural, never a heap allocation. Recorded bounds for
//! disposition: 64KiB bss inside this domain's own address space,
//! ~1 spawned-domain of CDT headroom under the full fabric (the U5
//! edge — anything bigger is the architect's call, not a quiet bump).
//!
//! Write semantics, recorded per the amendment:
//!   * `CREATE name` — empty file: reuses a dead slot; an existing
//!     name truncates in place (len → 0, position preserved).
//!   * `WRITE fd len d0..d4` — ≤40 bytes at the fd's cursor;
//!     cursor < len overwrite-extends, cursor == len appends,
//!     cursor > len is `malformed` (no sparse files).
//!   * A file past 64KiB is `file-too-large`; a ninth CREATE is
//!     `too-many-files`; growth without enough free pages is
//!     `no-space`, with no byte/allocation/cursor change for that WRITE.
//!   * `DELETE name` frees the slot — open fds on a deleted file
//!     resolve to `bad-handle` (the slot's `used` flag gates them).
//!   * `SEEK` clamps into 0..=len (position may sit at len for
//!     append-shaped writes).

#![no_std]
#![no_main]

mod storage;

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::ipc::OP_PROBE_DEATH;
use libveridian::syscalls::{cnode_revoke, print};
use veridian_shared::d3_contract::{
    d3_vfs_err, d3_vfs_val, d3_wire_name_ok, D3_BULK_MAX, D3_OP_ACK, D3_OP_CHUNK,
    D3_OP_CLOSE, D3_OP_DONE,
    D3_OP_NEXT, D3_VFS_ATTR, D3_VFS_ATTR_KNOWN, D3_VFS_CLOSE, D3_VFS_CREATE,
    D3_VFS_DELETE, D3_VFS_DIRENT_WORDS,
    D3_VFS_ERR_BAD_HANDLE,
    D3_VFS_ERR_FILE_TOO_LARGE, D3_VFS_ERR_IO, D3_VFS_ERR_MALFORMED, D3_VFS_ERR_NO_SESSION,
    D3_VFS_ERR_NO_SPACE,
    D3_VFS_ERR_NOT_FOUND, D3_VFS_ERR_PERMISSION, D3_VFS_ERR_TOO_MANY_FDS,
    D3_VFS_ERR_TOO_MANY_FILES,
    D3_VFS_ERR_UNKNOWN_OP, D3_VFS_HELLO, D3_VFS_LS, D3_VFS_MAX_FDS, D3_VFS_MAX_SESSIONS,
    D3_VFS_OPEN, D3_VFS_READ, D3_VFS_READ_BULK, D3_VFS_SEEK, D3_VFS_SEEK_CUR,
    D3_VFS_SEEK_END, D3_VFS_SEEK_SET, D3_VFS_SESS_STAGE, D3_VFS_STAT, D3_VFS_TYPE_FILE,
    D3_VFS_WRITE, D3_VFS_WRITE_DATA_WORDS,
};
use veridian_shared::d3_session::D3SessionTable;
use veridian_shared::d3_contract::{D3_VFS_EXEC_OPEN, D3_VFS_EXEC_READ, D3_VFS_ERR_BUSY, D3_VFS_ATTR_EXEC};
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};
use userland_rt::{
    call_words_deadline, corroborate_ddenv_zero, entry_rdi, halt, park, print_dec,
    print_hex, recv_out, reply_one, IPC_REPLY_TIMEOUT_US,
};
use userland_rt::d3_len::d3_wire_len_ok;

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[TMPFS] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

// ── The bounded RAM arena (recorded R-U-4 bounds) ───────────────────

/// Data arena total — the disposition headline.
const TMPFS_ARENA_BYTES: usize = 64 * 1024;
/// File count bound — the ninth CREATE is `too-many-files`.
const TMPFS_MAX_FILES: usize = 8;
/// U42 per-file limit: the whole pool, subject to shared free pages.
/// Eight files still compete for exactly 64KiB of resident data.
const TMPFS_FILE_CAP: usize = TMPFS_ARENA_BYTES;
/// One request carries ≤5 data words (d0..d4).
const TMPFS_WRITE_CAP: usize = D3_VFS_WRITE_DATA_WORDS * 8;

struct TFile {
    used: bool,
    name: [u8; 32],
    name_len: u8,
    len: u64,
    /// tmpfs-exec (Track-U Wave B ruling 5): the file's attr word —
    /// `D3_VFS_ATTR_EXEC` is the execute permission. Minted `0` at
    /// CREATE and never implied by WRITE (write authority does not
    /// confer exec); only a `D3_VFS_ATTR` write from a boot-class
    /// (unbadged) caller sets it.
    attrs: u64,
    /// m-U2-2 + A-V1-4: per-slot generation — bumped each time a
    /// previously free slot is claimed, so an fd opened on a DELETED
    /// file can never alias to the new file that reuses its slot.
    /// u32 + saturating: the counter is monotonic per slot — a stale
    /// snapshot can never re-occur (the u8 wrap at 256 claims is
    /// gone; the only residual bound is the unreachable u32 ceiling).
    generation: u32,
}

const EMPTY_FILE: TFile = TFile {
    used: false,
    name: [0; 32],
    name_len: 0,
    len: 0,
    attrs: 0,
    generation: 0,
};

static mut FILES: [TFile; TMPFS_MAX_FILES] = [EMPTY_FILE; TMPFS_MAX_FILES];
static mut ARENA: storage::Arena = storage::Arena::new();
const _: () = assert!(
    TMPFS_ARENA_BYTES == storage::ARENA_BYTES && TMPFS_MAX_FILES == storage::FILES
);

/// Per-fd cursor + file binding — `TFDS[s][h]` is session s's fd h.
#[derive(Clone, Copy)]
struct TFd {
    file: u8,
    cursor: u64,
    /// Generation snapshot at open — `fd_get` requires it to still
    /// match the slot's live generation (m-U2-2).
    generation: u32,
    exec_lease: bool,
}

static mut TFDS: [[Option<TFd>; D3_VFS_MAX_FDS]; D3_VFS_MAX_SESSIONS] =
    [[None; D3_VFS_MAX_FDS]; D3_VFS_MAX_SESSIONS];

/// Sessions + their pull stages — the A-U6-VFS shape shared with vfs;
/// A-U12-BULK raised each stage to `D3_BULK_MAX` so one
/// `D3_VFS_READ_BULK` request stages the whole band (chunked READ
/// still clamps to `D3_VFS_SESS_STAGE`).
use veridian_vfs_proto::tagged_pull::TaggedPull;
use veridian_shared::d3_contract::{D3_VFS_READ_TAGGED, D3_VFS_NEXT_TAGGED, D3_VFS_CREATE_NEW, D3_VFS_FSTAT, D3_VFS_ERR_EXISTS};
use veridian_shared::d3_contract::{d3_tagged_name_ok, D3_VFS_LS_TAGGED, D3_VFS_STAT_TAGGED, D3_VFS_METADATA_BYTES, D3_VFS_METADATA_MAX};
use veridian_shared::d3_contract::{D3_VFS_OPEN_NAMED, D3_VFS_CREATE_NEW_NAMED};
use veridian_shared::d3_contract::D3_VFS_DELETE_NAMED;

static mut SESS: D3SessionTable = D3SessionTable::new();
static mut TAGGED_PULL: [TaggedPull; D3_VFS_MAX_SESSIONS] = [TaggedPull::new(); D3_VFS_MAX_SESSIONS];
static mut SESS_STAGE: [[u8; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS] =
    [[0; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS];

// ── Bring-up ────────────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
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
    print(" storage=shared-pages page=4096 pages=16\n");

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

// ── The serve loop — the same reply-bound D3_VFS shape as vfs ───────

fn err_marker(op: u64, reason: &str) {
    print("[D3] ERR op=");
    print_hex(op);
    print(" reason=");
    print(reason);
    print("\n");
}

/// a-vfs-corr/F-VFS-1-1: the uniform declared-length refusal — a send
/// whose declared `1 + extra_words` (delivered at `out[2]`) falls
/// short of the arm's arg shape is `malformed`, the same typed
/// alphabet the sibling bounds answer.
fn short_args(op: u64) -> u64 {
    err_marker(op, "short-args");
    d3_vfs_err(D3_VFS_ERR_MALFORMED)
}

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

fn release_session(sess: &mut D3SessionTable, idx: usize) {
    if sess.release(idx).is_some() {
        unsafe {
            (&mut *(&raw mut TFDS))[idx].fill(None);
            (&mut *(&raw mut SESS_STAGE))[idx].fill(0);
            (&mut *(&raw mut TAGGED_PULL))[idx].clear();
        }
    }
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
        let sess = unsafe { &mut *(&raw mut SESS) };
        let reply = match w0 {
            // a-vfs-corr/F-VFS-1-1: the delivered-length word `out[2]`
            // (the sender's declared `1 + extra_words`) gates EVERY
            // armed op arm — each arm declares the arg-word count its
            // shape needs and a declared-short send refuses `malformed`
            // instead of running on zero-filled words. HELLO and
            // OP_CLOSE carry no args: they need the op word alone.
            D3_VFS_HELLO if out[2] < 1 => short_args(w0),
            D3_VFS_HELLO => {
                match sess.bind(tid) {
                    Ok(_) => D3_OP_ACK,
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
                            let Some(dead_tid) = sess.bound_tid(i) else {
                                continue;
                            };
                            if !registry_probe_dead(dead_tid) {
                                continue;
                            }
                            release_session(sess, i);
                            print("[TMPFS] session reaped tid=");
                            print_hex(dead_tid);
                            print("\n");
                        }
                        match sess.bind(tid) {
                            Ok(_) => D3_OP_ACK,
                            Err(code) => {
                                err_marker(w0, "sessions-full");
                                d3_vfs_err(code)
                            }
                        }
                    }
                }
            }
            // Idempotent epoch teardown — release the caller's own
            // session, drop every fd it owned (file slots survive).
            D3_OP_CLOSE if out[2] < 1 => short_args(w0),
            D3_OP_CLOSE => {
                if let Some(idx) = sess.find(tid) {
                    // A-V1-7 (m-U-6 parity with vfs): staged read
                    // bytes die with the epoch — the pull cursor is
                    // dead with the slot, so the stage is cleared.
                    release_session(sess, idx);
                }
                D3_OP_ACK
            }
            _ => match sess.find(tid) {
                None => {
                    err_marker(w0, "no-session");
                    d3_vfs_err(D3_VFS_ERR_NO_SESSION)
                }
                Some(idx) => serve_op(sess, idx, w0, &out),
            },
        };
        w0 = reply_one(door, reply, &mut out);
    }
}

/// `w[1..5]` is the 32-byte name field shared by OPEN/STAT/CREATE/
/// DELETE — the vfs `name_from_words` shape.
fn name_from_words(w: &[u64]) -> [u8; 32] {
    let mut name = [0u8; 32];
    for (i, word) in w.iter().take(4).enumerate() {
        name[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
    }
    name
}

fn name_len(name: &[u8; 32]) -> usize {
    name.iter().position(|&b| b == 0).unwrap_or(32)
}

/// The slot owning `name`, if any.
fn file_index(name: &[u8]) -> Option<usize> {
    let files = unsafe { &*(&raw const FILES) };
    (0..TMPFS_MAX_FILES).find(|&i| {
        files[i].used && &files[i].name[..files[i].name_len as usize] == name
    })
}

/// Allocate a fd in session `idx` for file `f` — the wire fd is the
/// TFDS slot index (0-based, like the blk provider's fd index).
fn fd_alloc(sess: &mut D3SessionTable, idx: usize, f: usize) -> Result<u64, u64> {
    let generation = unsafe { &*(&raw const FILES) }[f].generation;
    let tfds = unsafe { &mut *(&raw mut TFDS) };
    for h in 0..D3_VFS_MAX_FDS {
        if tfds[idx][h].is_none() {
            tfds[idx][h] = Some(TFd {
                file: f as u8,
                cursor: 0,
                generation,
                exec_lease: false,
            });
            // Session slots record handle+1 so fd 0 stays a real fd
            // (0 is the table's empty sentinel).
            sess.add_fd(idx, h as u64 + 1)?;
            return Ok(h as u64);
        }
    }
    err_marker(D3_VFS_OPEN, "too-many-fds");
    Err(D3_VFS_ERR_TOO_MANY_FDS)
}

/// Gate a wire fd: session must own it AND the bound file must still
/// be live (DELETE invalidates open fds to bad-handle).
fn fd_get(sess: &D3SessionTable, idx: usize, fd: u64) -> Option<TFd> {
    if fd >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, fd + 1) {
        return None;
    }
    let tfds = unsafe { &*(&raw const TFDS) };
    let tf = tfds[idx][fd as usize]?;
    let files = unsafe { &*(&raw const FILES) };
    let file = &files[tf.file as usize];
    // Live check AND generation match — a deleted slot that was
    // re-created must not answer a stale fd's ops (m-U2-2).
    if file.used && file.generation == tf.generation {
        Some(tf)
    } else {
        None
    }
}

/// Locks are derived from live-generation handles, with no separate
/// counter to drift on CLOSE or the existing dead-session sweep.
fn file_exec_locked(f: usize) -> bool {
    let generation = unsafe { (&*(&raw const FILES))[f].generation };
    let tfds = unsafe { &*(&raw const TFDS) };
    tfds.iter().flatten().flatten().any(|tf| {
        tf.exec_lease && tf.file as usize == f && tf.generation == generation
    })
}

fn serve_op(sess: &mut D3SessionTable, idx: usize, op: u64, out: &[u64; 16]) -> u64 {
    let tagged = unsafe { &mut *(&raw mut TAGGED_PULL) };
    if op != D3_OP_NEXT && op != D3_VFS_NEXT_TAGGED {
        sess.lapse_pull(idx);
        tagged[idx].clear();
    } else if (op == D3_OP_NEXT && tagged[idx].is_armed())
        || (op == D3_VFS_NEXT_TAGGED && !tagged[idx].is_armed())
        || out[2] < 1
    {
        sess.lapse_pull(idx);
        tagged[idx].clear();
        return d3_vfs_err(D3_VFS_ERR_MALFORMED);
    }
    match op {
        // a-vfs-corr/F-VFS-1-1: EVERY armed op arm declares its
        // required arg-word count up front — `out[2]` (the sender's
        // declared `1 + extra_words`) must cover it or the send is
        // `malformed`, never zero-filled args:
        //   NEXT/LS are `[op]`-only (1); CLOSE needs fd (2);
        //   READ/READ_BULK need fd + len (3); SEEK needs fd +
        //   whence + offset (4); the name ops need the full
        //   4-word name field (5); WRITE needs fd + len + the
        //   5 data words (8, the whole message).
        // The READ arms' `out[6] == 0` belts stay: a fully-declared
        // `len == 0` must still refuse, a case `out[2]` can't cover.
        D3_OP_NEXT if out[2] < 1 => short_args(op),
        D3_VFS_OPEN if out[2] < 5 => short_args(op),
        D3_VFS_OPEN_NAMED if out[2] < 5 => short_args(op),
        D3_VFS_CREATE_NEW_NAMED if out[2] < 5 => short_args(op),
        D3_VFS_CREATE if out[2] < 5 => short_args(op),
        D3_VFS_READ if out[2] < 3 => short_args(op),
        D3_VFS_READ_BULK if out[2] < 3 => short_args(op),
        D3_VFS_READ_TAGGED if out[2] < 3 => short_args(op),
        D3_VFS_FSTAT if out[2] < 2 => short_args(op),
        D3_VFS_LS_TAGGED if out[2] < 1 => short_args(op),
        D3_VFS_STAT_TAGGED if out[2] < 5 => short_args(op),
        D3_VFS_CREATE_NEW if out[2] < 5 => short_args(op),
        D3_VFS_WRITE if out[2] < 8 => short_args(op),
        D3_VFS_CLOSE if out[2] < 2 => short_args(op),
        D3_VFS_LS if out[2] < 1 => short_args(op),
        D3_VFS_STAT if out[2] < 5 => short_args(op),
        D3_VFS_SEEK if out[2] < 4 => short_args(op),
        D3_VFS_DELETE if out[2] < 5 => short_args(op),
        D3_VFS_DELETE_NAMED if out[2] < 5 => short_args(op),
        // tmpfs-exec: `[op, name0..3, set_mask, attrs]` — 7 words.
        D3_VFS_ATTR if out[2] < 7 => short_args(op),
        D3_VFS_EXEC_OPEN if out[2] < 5 => short_args(op),
        D3_VFS_EXEC_READ if out[2] < 2 => short_args(op),
        D3_VFS_EXEC_OPEN => {
            let name = name_from_words(&out[5..9]);
            if !d3_wire_name_ok(&name) {
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let Some(f) = file_index(&name[..name_len(&name)]) else {
                return d3_vfs_err(D3_VFS_ERR_NOT_FOUND);
            };
            if unsafe { (&*(&raw const FILES))[f].attrs } & D3_VFS_ATTR_EXEC == 0 {
                return d3_vfs_err(D3_VFS_ERR_PERMISSION);
            }
            match fd_alloc(sess, idx, f) {
                Ok(fd) => {
                    unsafe {
                        (&mut *(&raw mut TFDS))[idx][fd as usize].as_mut().unwrap().exec_lease = true;
                    }
                    d3_vfs_val(D3_OP_ACK, fd)
                }
                Err(code) => d3_vfs_err(code),
            }
        }
        D3_VFS_EXEC_READ => {
            let Some(tf) = fd_get(sess, idx, out[5]) else {
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            if !tf.exec_lease {
                return d3_vfs_err(D3_VFS_ERR_PERMISSION);
            }
            let len = unsafe { (&*(&raw const FILES))[tf.file as usize].len };
            if tf.cursor >= len {
                return D3_OP_DONE;
            }
            let n = (len - tf.cursor).min(4) as usize;
            let mut data = [0u8; 4];
            if unsafe { &*(&raw const ARENA) }.read(tf.file as usize, tf.cursor as usize, &mut data[..n]) != Ok(n) {
                return d3_vfs_err(D3_VFS_ERR_IO);
            }
            unsafe { (&mut *(&raw mut TFDS))[idx][out[5] as usize].as_mut().unwrap().cursor += n as u64; }
            d3_vfs_val(D3_OP_CHUNK, u32::from_le_bytes(data) as u64)
        }
        D3_VFS_FSTAT => {
            let Some(tf) = fd_get(sess, idx, out[5]) else {
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let len = unsafe { (&*(&raw const FILES))[tf.file as usize].len };
            if len > u32::MAX as u64 { return d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE); }
            d3_vfs_val(D3_OP_ACK, len)
        }
        D3_VFS_NEXT_TAGGED => {
            let stages = unsafe { &*(&raw const SESS_STAGE) };
            match tagged[idx].next(&stages[idx]) {
                Ok(Some(data)) => d3_vfs_val(D3_OP_CHUNK, data as u64),
                Ok(None) => D3_OP_DONE,
                Err(()) => d3_vfs_err(D3_VFS_ERR_IO),
            }
        }
        D3_OP_NEXT => {
            let stages = unsafe { &*(&raw const SESS_STAGE) };
            match sess.pull_next(idx) {
                Some((off, len)) => {
                    let mut b = [0u8; 8];
                    // a-d3-corr/F-D3-A-5: the word-granular tail pad is
                    // zeros past `pull_len`, not the stage's residue
                    // (possibly an earlier fd's bytes).
                    let take = ((len - off).min(8)) as usize;
                    b[..take].copy_from_slice(&stages[idx][off as usize..off as usize + take]);
                    u64::from_le_bytes(b)
                }
                None => D3_OP_DONE,
            }
        }
        D3_VFS_OPEN | D3_VFS_OPEN_NAMED => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: interior-NUL wire names refuse malformed —
            // `a\0x`/`a\0y` can never truncate onto `a`'s object.
            if !(if op == D3_VFS_OPEN_NAMED { d3_tagged_name_ok(&name) } else { d3_wire_name_ok(&name) }) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => match fd_alloc(sess, idx, f) {
                    Ok(h) if op == D3_VFS_OPEN_NAMED => d3_vfs_val(D3_OP_ACK, h),
                    Ok(h) => h,
                    Err(code) => d3_vfs_err(code),
                },
                None => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        D3_VFS_CREATE | D3_VFS_CREATE_NEW | D3_VFS_CREATE_NEW_NAMED => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN — refuse interior-NUL wire names.
            if !(if op == D3_VFS_CREATE_NEW_NAMED { d3_tagged_name_ok(&name) } else { d3_wire_name_ok(&name) }) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let nlen = name_len(&name);
            if nlen == 0 {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            if op != D3_VFS_CREATE {
                if file_index(&name[..nlen]).is_some() {
                    return d3_vfs_err(D3_VFS_ERR_EXISTS);
                }
                // Preflight both tables before claiming a file: an fd-full
                // refusal must not leave an invisible empty destination.
                let tfds = unsafe { &*(&raw const TFDS) };
                if tfds[idx].iter().all(Option::is_some)
                    || sess.sessions[idx].as_ref().unwrap().fds.iter().all(|&fd| fd != 0)
                {
                    return d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS);
                }
            }
            let f = match file_index(&name[..nlen]) {
                // Existing name → truncate in place (the amendment's
                // recorded CREATE semantics).
                // class3-r1-corr (R-CLASS3-2): erase the file's resident
                // extent BEFORE truncating — otherwise the pre-truncate
                // tail survives the truncate AND the later DELETE (whose
                // fill covers only the post-truncate `len`), leaving
                // remanent bytes in the arena row. U42 releases and
                // scrubs every mapped page before resetting metadata.
                Some(f) => {
                    if file_exec_locked(f) {
                        return d3_vfs_err(D3_VFS_ERR_BUSY);
                    }
                    let files = unsafe { &mut *(&raw mut FILES) };
                    let arena = unsafe { &mut *(&raw mut ARENA) };
                    if arena.release(f).is_err() {
                        err_marker(op, "storage-inconsistent");
                        return d3_vfs_err(D3_VFS_ERR_IO);
                    }
                    files[f].len = 0;
                    // tmpfs-exec (Wave B ruling 5): a truncate-recreate
                    // re-mints the file's attrs at 0 — otherwise any
                    // writer could swap attacker content under an
                    // already-granted exec bit; the grant must be
                    // re-asserted for every new content.
                    files[f].attrs = 0;
                    f
                }
                // door2-corr (F-DOOR-4): a dead slot parked at
                // `u32::MAX` is tombstoned — re-admitting it would pin
                // the generation at the saturating ceiling across
                // recreates, letting an fd minted on a `gen == MAX`
                // file alias a later occupant of the same slot. The
                // scan skips tombstones; when none are usable the
                // answer is the same typed `too-many-files` the
                // ordinary slot bound carries (the slot is spent — a
                // permanently failed re-admission, not a new wire
                // code: the D3 alphabet is freeze-gated).
                None => match unsafe { &*(&raw const FILES) }
                    .iter()
                    .position(|e| !e.used && e.generation != u32::MAX)
                {
                    Some(f) => {
                        let files = unsafe { &mut *(&raw mut FILES) };
                        files[f].used = true;
                        files[f].name = name;
                        files[f].name_len = nlen as u8;
                        files[f].len = 0;
                        // tmpfs-exec: a fresh claim mints `attrs == 0`
                        // — exec is never inherited from a slot's
                        // previous tenant (refuse-unknown default).
                        files[f].attrs = 0;
                        // m-U2-2: claiming a slot bumps its
                        // generation — fds bound to the previous
                        // occupant fail the generation check from now on.
                        // A-V1-4: saturating, never wrapping — a stale
                        // snapshot can never re-occur on this slot;
                        // F-DOOR-4 closes the ceiling: the bump only
                        // runs on a slot proven below `u32::MAX`.
                        files[f].generation = files[f].generation.saturating_add(1);
                        f
                    }
                    None => {
                        err_marker(op, "too-many-files");
                        return d3_vfs_err(D3_VFS_ERR_TOO_MANY_FILES);
                    }
                },
            };
            match fd_alloc(sess, idx, f) {
                Ok(h) if op != D3_VFS_CREATE => d3_vfs_val(D3_OP_ACK, h),
                Ok(h) => h,
                Err(code) => d3_vfs_err(code),
            }
        }
        D3_VFS_READ => {
            // Zero-len is the dropped-extra-words signature (the vfs
            // shape) — callers retry until the args land.
            if out[6] == 0 {
                err_marker(op, "short-args");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let Some(tf) = fd_get(sess, idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let len = core::cmp::min(out[6] as usize, D3_VFS_SESS_STAGE);
            let files = unsafe { &*(&raw const FILES) };
            let file = &files[tf.file as usize];
            let avail = file.len.saturating_sub(tf.cursor);
            let n = core::cmp::min(avail, len as u64);
            if n > 0 {
                let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
                let arena = unsafe { &*(&raw const ARENA) };
                if arena.read(
                    tf.file as usize,
                    tf.cursor as usize,
                    &mut stages[idx][..n as usize],
                ) != Ok(n as usize)
                {
                    err_marker(op, "storage-inconsistent");
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
            }
            let tfds = unsafe { &mut *(&raw mut TFDS) };
            if let Some(t) = tfds[idx][out[5] as usize].as_mut() {
                t.cursor += n;
            }
            sess.arm_pull(idx, n);
            D3_OP_CHUNK
        }
        // A-U12-BULK: the READ shape with the window raised to
        // `D3_BULK_MAX` — one request stages the whole band in this
        // session's own stage (independent windows per requester); the
        // fd's own cursor advances, so a bulk read interleaved with
        // chunked reads on the same fd keeps one honest position.
        // `len` clamps to the band (READ's own rule), never a refusal.
        D3_VFS_READ_BULK | D3_VFS_READ_TAGGED => {
            if out[6] == 0 {
                err_marker(op, "short-args");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let Some(tf) = fd_get(sess, idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let len = core::cmp::min(out[6] as usize, D3_BULK_MAX);
            let files = unsafe { &*(&raw const FILES) };
            let file = &files[tf.file as usize];
            let avail = file.len.saturating_sub(tf.cursor);
            let n = core::cmp::min(avail, len as u64);
            if n > 0 {
                let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
                let arena = unsafe { &*(&raw const ARENA) };
                if arena.read(
                    tf.file as usize,
                    tf.cursor as usize,
                    &mut stages[idx][..n as usize],
                ) != Ok(n as usize)
                {
                    err_marker(op, "storage-inconsistent");
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
            }
            let tfds = unsafe { &mut *(&raw mut TFDS) };
            if let Some(t) = tfds[idx][out[5] as usize].as_mut() {
                t.cursor += n;
            }
            if op == D3_VFS_READ_TAGGED {
                tagged[idx].arm(n as usize);
                d3_vfs_val(D3_OP_CHUNK, n)
            } else {
                sess.arm_pull(idx, n);
                D3_OP_CHUNK
            }
        }
        D3_VFS_WRITE => {
            let len = out[6];
            if len == 0 || len > TMPFS_WRITE_CAP as u64 {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let Some(tf) = fd_get(sess, idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            if file_exec_locked(tf.file as usize) {
                return d3_vfs_err(D3_VFS_ERR_BUSY);
            }
            let files = unsafe { &mut *(&raw mut FILES) };
            let file = &mut files[tf.file as usize];
            if tf.cursor > file.len {
                // Writes are contiguous — SEEK may sit at len for
                // append, never past it.
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            if tf.cursor + len > TMPFS_FILE_CAP as u64 {
                err_marker(op, "file-too-large");
                return d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE);
            }
            // Payload: words 3..8 of the request (d0..d4).
            let mut data = [0u8; 40];
            for (i, word) in out[7..12].iter().enumerate() {
                data[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
            let arena = unsafe { &mut *(&raw mut ARENA) };
            if arena.len(tf.file as usize) != Ok(file.len as usize) {
                err_marker(op, "storage-inconsistent");
                return d3_vfs_err(D3_VFS_ERR_IO);
            }
            if let Err(error) = arena.write(
                tf.file as usize,
                tf.cursor as usize,
                &data[..len as usize],
            ) {
                let (tag, code) = match error {
                    storage::Error::NoSpace => ("no-space", D3_VFS_ERR_NO_SPACE),
                    storage::Error::FileTooLarge => {
                        ("file-too-large", D3_VFS_ERR_FILE_TOO_LARGE)
                    },
                    _ => ("storage-inconsistent", D3_VFS_ERR_IO),
                };
                err_marker(op, tag);
                return d3_vfs_err(code);
            }
            file.len = core::cmp::max(file.len, tf.cursor + len);
            let tfds = unsafe { &mut *(&raw mut TFDS) };
            if let Some(t) = tfds[idx][out[5] as usize].as_mut() {
                t.cursor += len;
            }
            d3_vfs_val(D3_OP_ACK, len)
        }
        D3_VFS_CLOSE => {
            let fdv = out[5];
            if fdv >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, fdv + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let tfds = unsafe { &mut *(&raw mut TFDS) };
            tfds[idx][fdv as usize] = None;
            sess.drop_fd(idx, fdv + 1);
            // m-U2-3: the close replies a proper ACK-class word —
            // the vfs parity fix (m-U-7) — a literal `0` is below
            // every reply class.
            D3_OP_ACK
        }
        // The flat listing — same 6-word dirent rows as vfs:
        // [name0..3, byte_len, type].
        D3_VFS_LS_TAGGED | D3_VFS_STAT_TAGGED => {
            let query = if op == D3_VFS_STAT_TAGGED {
                let name = name_from_words(&out[5..9]);
                if !d3_tagged_name_ok(&name) {
                    return d3_vfs_err(D3_VFS_ERR_MALFORMED);
                }
                Some(name)
            } else { None };
            let files = unsafe { &*(&raw const FILES) };
            let buf = &mut unsafe { &mut *(&raw mut SESS_STAGE) }[idx];
            let mut count = 0usize;
            for file in files.iter().filter(|file| file.used) {
                if query.is_some_and(|name| name != file.name) { continue; }
                if count == D3_VFS_METADATA_MAX {
                    return d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE);
                }
                if !d3_tagged_name_ok(&file.name) {
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
                let at = count * D3_VFS_METADATA_BYTES;
                buf[at..at + 32].copy_from_slice(&file.name);
                buf[at + 32..at + 40].copy_from_slice(&file.len.to_le_bytes());
                buf[at + 40..at + 48].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                buf[at + 48..at + 56].copy_from_slice(&file.attrs.to_le_bytes());
                count += 1;
            }
            if query.is_some() && count == 0 { return d3_vfs_err(D3_VFS_ERR_NOT_FOUND); }
            tagged[idx].arm(count * D3_VFS_METADATA_BYTES);
            d3_vfs_val(D3_OP_CHUNK, count as u64)
        }
        D3_VFS_LS => {
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let buf = &mut stages[idx];
            let files = unsafe { &*(&raw const FILES) };
            let mut wlen = 0usize;
            for file in files.iter() {
                if !file.used {
                    continue;
                }
                let need = D3_VFS_DIRENT_WORDS * 8;
                if wlen + need > buf.len() {
                    break;
                }
                // a-vfs2-corr/F-VFS-REV-1-M2: a byte_len the pull
                // wire would read as a sentinel/lapse word can never
                // be staged — typed refusal at request level, never a
                // minted DONE mid-row, never a fabricated length.
                if !d3_wire_len_ok(file.len) {
                    err_marker(op, "wire-ambiguous-len");
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
                let mut nw = [0u8; 32];
                nw[..file.name_len as usize]
                    .copy_from_slice(&file.name[..file.name_len as usize]);
                buf[wlen..wlen + 32].copy_from_slice(&nw);
                buf[wlen + 32..wlen + 40].copy_from_slice(&file.len.to_le_bytes());
                buf[wlen + 40..wlen + 48]
                    .copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                wlen += need;
            }
            sess.arm_pull(idx, wlen as u64);
            D3_OP_CHUNK
        }
        D3_VFS_STAT => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN — refuse interior-NUL wire names.
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => {
                    let files = unsafe { &*(&raw const FILES) };
                    // a-vfs2-corr/F-VFS-REV-1-M2: see LS — STAT's
                    // word0 is the same unservable-word class.
                    if !d3_wire_len_ok(files[f].len) {
                        err_marker(op, "wire-ambiguous-len");
                        return d3_vfs_err(D3_VFS_ERR_IO);
                    }
                    let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
                    stages[idx][0..8].copy_from_slice(&files[f].len.to_le_bytes());
                    stages[idx][8..16]
                        .copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                    sess.arm_pull(idx, 16);
                    D3_OP_CHUNK
                }
                None => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        // `[op, handle, whence, offset]` — clamped into 0..=len; the
        // cursor may sit AT len (append position).
        D3_VFS_SEEK => {
            let Some(mut tf) = fd_get(sess, idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let files = unsafe { &*(&raw const FILES) };
            let flen = files[tf.file as usize].len;
            let base: i64 = match out[6] {
                D3_VFS_SEEK_SET => 0,
                D3_VFS_SEEK_CUR => tf.cursor as i64,
                D3_VFS_SEEK_END => flen as i64,
                _ => {
                    err_marker(op, "malformed");
                    return d3_vfs_err(D3_VFS_ERR_MALFORMED);
                }
            };
            let want = base.saturating_add(out[7] as i64);
            let new = want.clamp(0, flen as i64) as u64;
            tf.cursor = new;
            let tfds = unsafe { &mut *(&raw mut TFDS) };
            tfds[idx][out[5] as usize] = Some(tf);
            d3_vfs_val(D3_OP_ACK, new)
        }
        D3_VFS_DELETE | D3_VFS_DELETE_NAMED => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN — refuse interior-NUL wire names.
            if !(if op == D3_VFS_DELETE_NAMED { d3_tagged_name_ok(&name) } else { d3_wire_name_ok(&name) }) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => {
                    if file_exec_locked(f) {
                        return d3_vfs_err(D3_VFS_ERR_BUSY);
                    }
                    let files = unsafe { &mut *(&raw mut FILES) };
                    // class3-corr (F-C3B-2): erase the file's resident
                    // pages before freeing the slot - U42 scrubs each
                    // owned 4KiB page, including tail padding; no write-
                    // posture change; a later slot reuse can't surface
                    // the freed bytes.
                    let arena = unsafe { &mut *(&raw mut ARENA) };
                    if arena.release(f).is_err() {
                        err_marker(op, "storage-inconsistent");
                        return d3_vfs_err(D3_VFS_ERR_IO);
                    }
                    files[f].used = false;
                    files[f].len = 0;
                    files[f].name_len = 0;
                    D3_OP_ACK
                }
                None => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        // tmpfs-exec (Track-U Wave B ruling 5): `[op, name0..name3,
        // set_mask, attrs]` — query (`set_mask == 0`) or write the
        // file's attr word. The grant is a boot-class act: the kernel
        // stamps the caller's badge on delivery (`out[3]`), and a
        // spawned program (badge != 0) attempting ANY attr write is
        // `permission` — refused before the name lookup, so a badged
        // caller can't probe file existence through this door.
        D3_VFS_ATTR => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN — refuse interior-NUL wire names.
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            // Fail-closed attr alphabet: a bit outside
            // `D3_VFS_ATTR_KNOWN` in either word is `malformed`,
            // never silently masked off.
            if (out[9] | out[10]) & !D3_VFS_ATTR_KNOWN != 0 {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            // The write leg is boot-class only — `out[3]` is the
            // kernel-stamped badge (a spawned program carries 1 and
            // cannot remint it away). Query (`set_mask == 0`) is
            // class-neutral: the exec bit is not privileged to read.
            if out[9] != 0 && out[3] != 0 {
                err_marker(op, "permission");
                return d3_vfs_err(D3_VFS_ERR_PERMISSION);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => {
                    if out[9] != 0 && file_exec_locked(f) {
                        return d3_vfs_err(D3_VFS_ERR_BUSY);
                    }
                    let files = unsafe { &mut *(&raw mut FILES) };
                    files[f].attrs =
                        (files[f].attrs & !out[9]) | (out[10] & out[9]);
                    d3_vfs_val(D3_OP_ACK, files[f].attrs)
                }
                None => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        // The write-path reach-back is impossible here — tmpfs IS the
        // write provider — but keep the refusal arm honest for the
        // symmetric contract view (a v1 client never sends these).
        _ => {
            err_marker(op, "unknown-op");
            d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)
        }
    }
}
