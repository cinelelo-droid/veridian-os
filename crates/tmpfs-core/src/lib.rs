//! `tmpfs_core` -- the serve-side logic of the `tmpfs` write provider,
//! in a target a host test can link.
//!
//! The provider used to be one `#![no_main]` binary: every op arm, the
//! RAM arena, the session/fd tables and the door loop in a single file.
//! That is unlinkable as a test target on the host -- a `bin` target that
//! defines `#[panic_handler]` collides with the std harness
//! (`error[E0152]: found duplicate lang item panic_impl`) -- so the whole
//! `D3_VFS_*` alphabet this domain serves could only ever be exercised by
//! a scripted TCG boot.
//!
//! This crate is that logic and nothing else: no door, no `_start`, no
//! panic handler, no syscall. `main.rs` keeps the entry, the
//! receive/reply loop and the proven-dead reap; it installs a diagnostic
//! sink ([`set_diag_sink`]) so the arms' `[D3] ERR op=<op> reason=<tag>` markers
//! still reach COM1 verbatim, and the tests read the same markers through
//! the same hook.
//!
//! Wire semantics are untouched: every arm below is the pre-extraction
//! body byte-for-byte, so the only change is which crate the code lives
//! in.

// A host test links std (the harness needs it); the freestanding
// provider build never does.
#![cfg_attr(not(test), no_std)]

use veridian_shared::d3_contract::{
    d3_vfs_err, d3_vfs_val, d3_wire_name_ok, D3_BULK_MAX, D3_OP_ACK, D3_OP_CHUNK, D3_OP_DONE,
    D3_OP_CLOSE, D3_OP_ERR, D3_OP_NEXT, D3_VFS_ATTR, D3_VFS_HELLO, D3_VFS_ATTR_KNOWN, D3_VFS_CLOSE, D3_VFS_CREATE, D3_VFS_DELETE,
    D3_VFS_DIRENT_WORDS, D3_VFS_ERR_BAD_HANDLE, D3_VFS_ERR_FILE_TOO_LARGE, D3_VFS_ERR_IO,
    D3_VFS_ERR_MALFORMED, D3_VFS_ERR_NOT_FOUND, D3_VFS_ERR_NO_SESSION, D3_VFS_ERR_PERMISSION, D3_VFS_ERR_TOO_MANY_FDS,
    D3_VFS_ERR_TOO_MANY_FILES, D3_VFS_ERR_UNKNOWN_OP, D3_VFS_LS, D3_VFS_MAX_FDS,
    D3_VFS_MAX_SESSIONS, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_READ_BULK, D3_VFS_SEEK,
    D3_VFS_SEEK_CUR, D3_VFS_SEEK_END, D3_VFS_SEEK_SET, D3_VFS_SESS_STAGE, D3_VFS_STAT,
    D3_VFS_TYPE_FILE, D3_VFS_WRITE, D3_VFS_WRITE_DATA_WORDS,
};
use veridian_shared::d3_session::D3SessionTable;
use veridian_shared::syscall_abi::is_lapse_word;

// ---- The length-word bound (serve side) -------------------------------
//
// A dirent `byte_len` (LS word 4) and the STAT reply word 0 ride the pull
// stream as raw payload, and the pull machinery cannot tell a length from
// a terminator: a staged word equal to `D3_OP_DONE`, equal to `D3_OP_ERR`,
// or inside the lapse band is read as control, never as the file's size.
// The bound is the same three terms `userland_rt::d3_len::d3_wire_len_ok`
// applies, DERIVED from the frozen constants (never literals).
//
// It is repeated here rather than imported because `userland_rt` is
// exactly the crate this one cannot link: it pulls in `libveridian`,
// whose `#[alloc_error_handler]` collides with the std test harness --
// the blocker that kept these arms boot-only. `veridian-shared` is the
// only dependency, and [`tests::the_length_bound_refuses_the_sentinel_set`]
// pins the refused set. One copy in `shared/src/d3_contract.rs` (retiring
// both) is an ABI-freeze amendment, not a lane change.
const fn d3_wire_len_ok(len: u64) -> bool {
    !(len == D3_OP_DONE || len == D3_OP_ERR || is_lapse_word(len))
}

// ---- The bounded RAM arena (recorded R-U-4 bounds) --------------------

pub const TMPFS_ARENA_BYTES: usize = 64 * 1024;
/// File count bound - the ninth CREATE is `too-many-files`.
pub const TMPFS_MAX_FILES: usize = 8;
/// Per-file bound - a dedicated slice, so total demand is structural:
/// 8 x 8KiB = 64KiB exactly.
pub const TMPFS_FILE_CAP: usize = TMPFS_ARENA_BYTES / TMPFS_MAX_FILES;
/// One request carries -5 data words (d0..d4).
const TMPFS_WRITE_CAP: usize = D3_VFS_WRITE_DATA_WORDS * 8;

struct TFile {
    used: bool,
    name: [u8; 32],
    name_len: u8,
    len: u64,
    /// tmpfs-exec (Track-U Wave B ruling 5): the file's attr word -
    /// `D3_VFS_ATTR_EXEC` is the execute permission. Minted `0` at
    /// CREATE and never implied by WRITE (write authority does not
    /// confer exec); only a `D3_VFS_ATTR` write from a boot-class
    /// (unbadged) caller sets it.
    attrs: u64,
    /// m-U2-2 + A-V1-4: per-slot generation - bumped each time a
    /// previously free slot is claimed, so an fd opened on a DELETED
    /// file can never alias to the new file that reuses its slot.
    /// u32 + saturating: the counter is monotonic per slot - a stale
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
static mut ARENA: [[u8; TMPFS_FILE_CAP]; TMPFS_MAX_FILES] =
    [[0; TMPFS_FILE_CAP]; TMPFS_MAX_FILES];

/// Per-fd cursor + file binding - `TFDS[s][h]` is session s's fd h.
#[derive(Clone, Copy)]
struct TFd {
    file: u8,
    cursor: u64,
    /// Generation snapshot at open - `fd_get` requires it to still
    /// match the slot's live generation (m-U2-2).
    generation: u32,
}

static mut TFDS: [[Option<TFd>; D3_VFS_MAX_FDS]; D3_VFS_MAX_SESSIONS] =
    [[None; D3_VFS_MAX_FDS]; D3_VFS_MAX_SESSIONS];

/// Sessions + their pull stages - the A-U6-VFS shape shared with vfs;
/// A-U12-BULK raised each stage to `D3_BULK_MAX` so one
/// `D3_VFS_READ_BULK` request stages the whole band (chunked READ
/// still clamps to `D3_VFS_SESS_STAGE`).
static mut SESS: D3SessionTable = D3SessionTable::new();
static mut SESS_STAGE: [[u8; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS] =
    [[0; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS];
// ---- The diagnostic sink --------------------
//
// The arms narrate every refusal on COM1 (`[D3] ERR op=<op> reason=<tag>`).
// That narration used to be `print` -- a `syscall` -- which a host test
// cannot execute. The sink keeps the exact text and lets the caller own
// it: the provider binary installs `print`, the tests install a
// recorder. Nothing else about the arms changes.

/// The `[D3] ERR` narration hook -- `(op word, reason tag)`.
pub type DiagSink = fn(u64, &str);

fn discard_diag(_op: u64, _reason: &str) {}

static mut DIAG: DiagSink = discard_diag;

/// Install the marker sink. The provider binary calls this once at
/// entry; tests call it to capture refusals instead of printing them.
pub fn set_diag_sink(sink: DiagSink) {
    unsafe {
        *(&mut *(&raw mut DIAG)) = sink;
    }
}

pub fn err_marker(op: u64, reason: &str) {
    let sink: DiagSink = unsafe { *(&*(&raw const DIAG)) };
    sink(op, reason);
}

/// a-vfs-corr/F-VFS-1-1: the uniform declared-length refusal -- a send
/// whose declared `1 + extra_words` (delivered at `out[2]`) falls
/// short of the arm's arg shape is `malformed`, the same typed
/// alphabet the sibling bounds answer.
pub fn short_args(op: u64) -> u64 {
    err_marker(op, "short-args");
    d3_vfs_err(D3_VFS_ERR_MALFORMED)
}

// ---- Session lifecycle --------------------
//
// Moved out of the door loop verbatim (HELLO bind, the proven-dead reap,
// `D3_OP_CLOSE`) so the bin keeps only the IPC. The reap's *oracle* (the
// registry `OP_PROBE_DEATH` consult) is IPC and stays in the bin:
// [`reap_release`] is the release half it calls once death is proven.

/// The bound-session table (the bin's HELLO/CLOSE arms read it here).
pub fn session_table() -> &'static mut D3SessionTable {
    unsafe { &mut *(&raw mut SESS) }
}

/// The session slot bound to `tid`, if any.
pub fn find_session(tid: u64) -> Option<usize> {
    session_table().find(tid)
}

/// The tid bound to slot `i`, if any -- the reap sweep's cursor.
pub fn bound_tid(i: usize) -> Option<u64> {
    session_table().bound_tid(i)
}

/// Bind `tid` -- `Ok(())` on a free or already-owned slot.
pub fn bind_session(tid: u64) -> Result<(), u64> {
    match session_table().bind(tid) {
        Ok(_) => Ok(()),
        Err(code) => Err(code),
    }
}

/// Release slot `idx` exactly as its own `D3_OP_CLOSE` would: drop the
/// fds the session owned (file slots survive) and clear the staged pull
/// bytes (A-V1-7 -- the pull cursor dies with the epoch).
pub fn reap_release(idx: usize) {
    if let Some(closed) = session_table().release(idx) {
        let tfds = unsafe { &mut *(&raw mut TFDS) };
        for h in 0..D3_VFS_MAX_FDS {
            if closed.fds[h] != 0 {
                tfds[idx][h] = None;
            }
        }
    }
    unsafe {
        (&mut *(&raw mut SESS_STAGE))[idx].fill(0);
    }
}

// ---- Op helpers --------------------

pub fn name_from_words(w: &[u64]) -> [u8; 32] {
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

/// Allocate a fd in session `idx` for file `f` - the wire fd is the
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
    // Live check AND generation match - a deleted slot that was
    // re-created must not answer a stale fd's ops (m-U2-2).
    if file.used && file.generation == tf.generation {
        Some(tf)
    } else {
        None
    }
}

pub fn serve_op(sess: &mut D3SessionTable, idx: usize, op: u64, out: &[u64; 16]) -> u64 {
    if op != D3_OP_NEXT {
        sess.lapse_pull(idx);
    }
    match op {
        // a-vfs-corr/F-VFS-1-1: EVERY armed op arm declares its
        // required arg-word count up front - `out[2]` (the sender's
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
        D3_VFS_CREATE if out[2] < 5 => short_args(op),
        D3_VFS_READ if out[2] < 3 => short_args(op),
        D3_VFS_READ_BULK if out[2] < 3 => short_args(op),
        D3_VFS_WRITE if out[2] < 8 => short_args(op),
        D3_VFS_CLOSE if out[2] < 2 => short_args(op),
        D3_VFS_LS if out[2] < 1 => short_args(op),
        D3_VFS_STAT if out[2] < 5 => short_args(op),
        D3_VFS_SEEK if out[2] < 4 => short_args(op),
        D3_VFS_DELETE if out[2] < 5 => short_args(op),
        // tmpfs-exec: `[op, name0..3, set_mask, attrs]` - 7 words.
        D3_VFS_ATTR if out[2] < 7 => short_args(op),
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
        D3_VFS_OPEN => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: interior-NUL wire names refuse malformed -
            // `a\0x`/`a\0y` can never truncate onto `a`'s object.
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => match fd_alloc(sess, idx, f) {
                    Ok(h) => h,
                    Err(code) => d3_vfs_err(code),
                },
                None => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        D3_VFS_CREATE => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN - refuse interior-NUL wire names.
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let nlen = name_len(&name);
            if nlen == 0 {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            // Dispatch is serialized and TFDS/session fd tables are paired.
            if unsafe { &*(&raw const TFDS) }[idx].iter().all(Option::is_some) {
                err_marker(op, "too-many-fds");
                return d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS);
            }
            let files = unsafe { &mut *(&raw mut FILES) };
            let f = match file_index(&name[..nlen]) {
                // Existing name - truncate in place (the amendment's
                // recorded CREATE semantics).
                // class3-r1-corr (R-CLASS3-2): erase the file's resident
                // extent BEFORE truncating - otherwise the pre-truncate
                // tail survives the truncate AND the later DELETE (whose
                // fill covers only the post-truncate `len`), leaving
                // remanent bytes in the arena row.
                Some(f) => {
                    let arena = unsafe { &mut *(&raw mut ARENA) };
                    arena[f][..files[f].len as usize].fill(0);
                    files[f].len = 0;
                    // tmpfs-exec (Wave B ruling 5): a truncate-recreate
                    // re-mints the file's attrs at 0 - otherwise any
                    // writer could swap attacker content under an
                    // already-granted exec bit; the grant must be
                    // re-asserted for every new content.
                    files[f].attrs = 0;
                    f
                }
                // door2-corr (F-DOOR-4): a dead slot parked at
                // `u32::MAX` is tombstoned - re-admitting it would pin
                // the generation at the saturating ceiling across
                // recreates, letting an fd minted on a `gen == MAX`
                // file alias a later occupant of the same slot. The
                // scan skips tombstones; when none are usable the
                // answer is the same typed `too-many-files` the
                // ordinary slot bound carries (the slot is spent - a
                // permanently failed re-admission, not a new wire
                // code: the D3 alphabet is freeze-gated).
                None => match files
                    .iter()
                    .position(|e| !e.used && e.generation != u32::MAX)
                {
                    Some(f) => {
                        files[f].used = true;
                        files[f].name = name;
                        files[f].name_len = nlen as u8;
                        files[f].len = 0;
                        // tmpfs-exec: a fresh claim mints `attrs == 0`
                        // - exec is never inherited from a slot's
                        // previous tenant (refuse-unknown default).
                        files[f].attrs = 0;
                        // m-U2-2: claiming a slot bumps its
                        // generation - fds bound to the previous
                        // occupant fail the generation check from now on.
                        // A-V1-4: saturating, never wrapping - a stale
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
                Ok(h) => h,
                Err(code) => d3_vfs_err(code),
            }
        }
        D3_VFS_READ => {
            // Zero-len is the dropped-extra-words signature (the vfs
            // shape) - callers retry until the args land.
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
                stages[idx][..n as usize].copy_from_slice(
                    &arena[tf.file as usize]
                        [tf.cursor as usize..(tf.cursor + n) as usize],
                );
            }
            let tfds = unsafe { &mut *(&raw mut TFDS) };
            if let Some(t) = tfds[idx][out[5] as usize].as_mut() {
                t.cursor += n;
            }
            sess.arm_pull(idx, n);
            D3_OP_CHUNK
        }
        // A-U12-BULK: the READ shape with the window raised to
        // `D3_BULK_MAX` - one request stages the whole band in this
        // session's own stage (independent windows per requester); the
        // fd's own cursor advances, so a bulk read interleaved with
        // chunked reads on the same fd keeps one honest position.
        // `len` clamps to the band (READ's own rule), never a refusal.
        D3_VFS_READ_BULK => {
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
                stages[idx][..n as usize].copy_from_slice(
                    &arena[tf.file as usize]
                        [tf.cursor as usize..(tf.cursor + n) as usize],
                );
            }
            let tfds = unsafe { &mut *(&raw mut TFDS) };
            if let Some(t) = tfds[idx][out[5] as usize].as_mut() {
                t.cursor += n;
            }
            sess.arm_pull(idx, n);
            D3_OP_CHUNK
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
            let files = unsafe { &mut *(&raw mut FILES) };
            let file = &mut files[tf.file as usize];
            if tf.cursor > file.len {
                // Writes are contiguous - SEEK may sit at len for
                // append, never past it.
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            if tf.cursor + len > TMPFS_FILE_CAP as u64 {
                err_marker(op, "file-too-large");
                return d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE);
            }
            let new_len = core::cmp::max(file.len, tf.cursor + len);
            // a-vfs2-corr/F-VFS-REV-1-M2: refuse before mutating the
            // extent — a post-write byte_len the pull wire reads as a
            // sentinel would make every `ls` on this provider fail at
            // request level (tmpfs can mint such lengths via WRITE).
            if !d3_wire_len_ok(new_len) {
                err_marker(op, "wire-ambiguous-len");
                return d3_vfs_err(D3_VFS_ERR_IO);
            }
            // Payload: words 3..8 of the request (d0..d4).
            let mut data = [0u8; 40];
            for (i, word) in out[7..12].iter().enumerate() {
                data[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
            let arena = unsafe { &mut *(&raw mut ARENA) };
            arena[tf.file as usize][tf.cursor as usize..(tf.cursor + len) as usize]
                .copy_from_slice(&data[..len as usize]);
            file.len = new_len;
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
            // m-U2-3: the close replies a proper ACK-class word -
            // the vfs parity fix (m-U-7) - a literal `0` is below
            // every reply class.
            D3_OP_ACK
        }
        // The flat listing - same 6-word dirent rows as vfs:
        // [name0..3, byte_len, type].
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
                // be staged - typed refusal at request level, never a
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
            // A-V1-6: see OPEN - refuse interior-NUL wire names.
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => {
                    let files = unsafe { &*(&raw const FILES) };
                    // a-vfs2-corr/F-VFS-REV-1-M2: see LS - STAT's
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
        // `[op, handle, whence, offset]` - clamped into 0..=len; the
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
        D3_VFS_DELETE => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN - refuse interior-NUL wire names.
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => {
                    let files = unsafe { &mut *(&raw mut FILES) };
                    // class3-corr (F-C3B-2): erase the file's resident
                    // arena span before freeing the slot - a bounded
                    // `len`-sized fill on a rare control op, no write-
                    // posture change; a later slot reuse can't surface
                    // the freed bytes.
                    let arena = unsafe { &mut *(&raw mut ARENA) };
                    arena[f][..files[f].len as usize].fill(0);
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
        // set_mask, attrs]` - query (`set_mask == 0`) or write the
        // file's attr word. The grant is a boot-class act: the kernel
        // stamps the caller's badge on delivery (`out[3]`), and a
        // spawned program (badge != 0) attempting ANY attr write is
        // `permission` - refused before the name lookup, so a badged
        // caller can't probe file existence through this door.
        D3_VFS_ATTR => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN - refuse interior-NUL wire names.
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
            // The write leg is boot-class only - `out[3]` is the
            // kernel-stamped badge (a spawned program carries 1 and
            // cannot remint it away). Query (`set_mask == 0`) is
            // class-neutral: the exec bit is not privileged to read.
            if out[9] != 0 && out[3] != 0 {
                err_marker(op, "permission");
                return d3_vfs_err(D3_VFS_ERR_PERMISSION);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => {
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
        // The write-path reach-back is impossible here - tmpfs IS the
        // write provider - but keep the refusal arm honest for the
        // symmetric contract view (a v1 client never sends these).
        _ => {
            err_marker(op, "unknown-op");
            d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)
        }
    }
}

// ---- The door dispatch (host testable) --------------------------------
//
// One received message in, one reply word out. Everything the loop does
// beyond the exchange itself -- the HELLO bind, the proven-dead reap, the
// idempotent CLOSE, the no-session gate -- is here, behind a [`Door`] the
// binary implements with `recv_out`/`reply_one` and the registry oracle.
// The loop that calls it is eight lines in `main.rs`; a host test supplies
// a scripted door and asserts the reply plus the callbacks.

/// The IPC the dispatch needs, one method per syscall it would otherwise
/// make.
pub trait Door {
    /// One exchange: reply `Some(word)` to the bound caller and block for
    /// the next message, or (`None`) block for the first one. Returns the
    /// next request's word0 and fills `out`.
    fn exchange(&mut self, reply: Option<u64>, out: &mut [u64; 16]) -> u64;
    /// The confirmed-dead oracle (`OP_PROBE_DEATH` on the registry).
    fn probe_dead(&mut self, tid: u64) -> bool;
    /// Journal one reaped session (`[TMPFS] session reaped tid=`).
    fn reaped(&mut self, _tid: u64) {}
}

/// Dispatch one received message. `out` is the frame the door delivered:
/// `out[0]` the caller tid, `out[2]` the sender's declared `1 + extra
/// words`, `out[3]` the kernel-stamped badge.
pub fn dispatch_one<D: Door>(door: &mut D, op: u64, out: &[u64; 16]) -> u64 {
    let tid = out[0];
    match op {
        // a-vfs-corr/F-VFS-1-1: the delivered-length word `out[2]` gates
        // EVERY armed op arm -- HELLO and OP_CLOSE carry no args: they
        // need the op word alone.
        D3_VFS_HELLO if out[2] < 1 => short_args(op),
        D3_VFS_HELLO => match bind_session(tid) {
            Ok(()) => D3_OP_ACK,
            Err(_code) => {
                // e2e-shell-lifecycle (F-E2E-SH-1): the admission sweep,
                // re-armed with the SOUND oracle. On a full table every
                // bound holder is probed; each proven-dead slot is
                // released exactly as its own D3_OP_CLOSE would (fds +
                // stage) and journalled `session reaped`, then the bind
                // retries once. A table that is honestly full still earns
                // the typed sessions-full.
                for i in 0..D3_VFS_MAX_SESSIONS {
                    let Some(dead_tid) = bound_tid(i) else {
                        continue;
                    };
                    if !door.probe_dead(dead_tid) {
                        continue;
                    }
                    reap_release(i);
                    door.reaped(dead_tid);
                }
                match bind_session(tid) {
                    Ok(()) => D3_OP_ACK,
                    Err(code) => {
                        err_marker(op, "sessions-full");
                        d3_vfs_err(code)
                    }
                }
            }
        },
        // Idempotent epoch teardown -- release the caller's own session,
        // drop every fd it owned (file slots survive).
        D3_OP_CLOSE if out[2] < 1 => short_args(op),
        D3_OP_CLOSE => {
            if let Some(idx) = find_session(tid) {
                reap_release(idx);
            }
            D3_OP_ACK
        }
        _ => match find_session(tid) {
            None => {
                err_marker(op, "no-session");
                d3_vfs_err(D3_VFS_ERR_NO_SESSION)
            }
            Some(idx) => serve_op(session_table(), idx, op, out),
        },
    }
}

// ---- Host tests --------------------
//
// These run in milliseconds and used to require the full TCG boot. The
// arms share process-wide state (the arena and the session tables are
// the domain's), so the cases serialise on one spin lock and reset
// between runs -- the discipline the single serve loop has by
// construction.

#[cfg(test)]
mod tests {
    use super::*;
    use veridian_shared::d3_contract::D3_VFS_ERR_SESSIONS_FULL;
    use veridian_shared::syscall_abi::LAPSE_BAND_FLOOR;
    use core::sync::atomic::{AtomicBool, Ordering};

    static LOCK: AtomicBool = AtomicBool::new(false);

    struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            LOCK.store(false, Ordering::Release);
        }
    }

    fn exclusive() -> Guard {
        while LOCK.swap(true, Ordering::Acquire) {
            core::hint::spin_loop();
        }
        reset();
        Guard
    }

    // ---- Marker recorder --------------------

    const MARKER_TEXT_CAP: usize = 32;
    static mut MARKER_TEXT: [u8; MARKER_TEXT_CAP] = [0; MARKER_TEXT_CAP];
    static mut MARKER_LEN: usize = 0;
    static mut MARKER_COUNT: usize = 0;
    static mut MARKER_OP: u64 = 0;

    fn record(op: u64, reason: &str) {
        unsafe {
            MARKER_OP = op;
            MARKER_COUNT += 1;
            let bytes = reason.as_bytes();
            let n = core::cmp::min(bytes.len(), MARKER_TEXT_CAP);
            (&mut *(&raw mut MARKER_TEXT))[..n].copy_from_slice(&bytes[..n]);
            MARKER_LEN = n;
        }
    }

    fn marker_text() -> &'static str {
        unsafe {
            let len = *(&*(&raw const MARKER_LEN));
            let bytes = &(&*(&raw const MARKER_TEXT))[..len];
            core::str::from_utf8(bytes).expect("marker text is ascii")
        }
    }

    fn marker_count() -> usize {
        unsafe { *(&*(&raw const MARKER_COUNT)) }
    }

    fn marker_op() -> u64 {
        unsafe { *(&*(&raw const MARKER_OP)) }
    }

    fn reset() {
        unsafe {
            for slot in (&mut *(&raw mut FILES)).iter_mut() {
                *slot = EMPTY_FILE;
            }
            for row in (&mut *(&raw mut ARENA)).iter_mut() {
                row.fill(0);
            }
            for session in (&mut *(&raw mut TFDS)).iter_mut() {
                session.fill(None);
            }
            *(&mut *(&raw mut SESS)) = D3SessionTable::new();
            for stage in (&mut *(&raw mut SESS_STAGE)).iter_mut() {
                stage.fill(0);
            }
            (&mut *(&raw mut MARKER_TEXT)).fill(0);
            *(&mut *(&raw mut MARKER_LEN)) = 0;
            *(&mut *(&raw mut MARKER_COUNT)) = 0;
            *(&mut *(&raw mut MARKER_OP)) = 0;
        }
        set_diag_sink(record);
    }

    /// The provider's own tid, and the slot a HELLO binds it to -- every
    /// data arm resolves through a bound session, exactly as the door
    /// loop guarantees before it dispatches.
    const TID: u64 = 11;

    fn idx() -> usize {
        if let Some(slot) = find_session(TID) {
            return slot;
        }
        bind_session(TID).expect("bind");
        find_session(TID).expect("session slot")
    }

    /// A request frame as the door hands it to an arm: `out[0]` the
    /// caller tid, `out[2]` the sender's declared `1 + extra_words`,
    /// `out[3]` the kernel-stamped badge, `out[5..]` the args.
    fn frame(tid: u64, declared: u64, badge: u64) -> [u64; 16] {
        let mut out = [0u64; 16];
        out[0] = tid;
        out[2] = declared;
        out[3] = badge;
        out
    }

    /// Pack a name into the wire's four little-endian name words.
    fn with_name(out: &mut [u64; 16], name: &str) {
        let bytes = name.as_bytes();
        for (i, word) in out[5..9].iter_mut().enumerate() {
            let mut field = [0u8; 8];
            for (j, byte) in field.iter_mut().enumerate() {
                if let Some(src) = bytes.get(i * 8 + j) {
                    *byte = *src;
                }
            }
            *word = u64::from_le_bytes(field);
        }
    }

    /// CREATE's reply is the minted fd (a bare index, not ACK): assert the
    /// shape once here so every case can just name the file.
    fn created(name: &str) -> u64 {
        let fd = create(idx(), TID, name);
        assert!(fd < D3_VFS_MAX_FDS as u64, "create {name} must mint an fd");
        fd
    }

    fn live_files() -> usize {
        unsafe { (&*(&raw const FILES)).iter().filter(|f| f.used).count() }
    }

    fn staged(idx: usize) -> &'static [u8] {
        unsafe { &(&*(&raw const SESS_STAGE))[idx] }
    }

    /// The little-endian u64 at `off` -- the dirent rows and STAT payload
    /// are word-aligned, so every length/type assertion goes through here.
    fn u64_at(bytes: &[u8], off: usize) -> u64 {
        let mut field = [0u8; 8];
        field.copy_from_slice(&bytes[off..off + 8]);
        u64::from_le_bytes(field)
    }

    /// `d3_vfs_val` keeps the payload in the high word -- read it back the
    /// way the shell does.
    fn payload_of(word: u64) -> u64 {
        veridian_shared::d3_contract::d3_vfs_val_payload(word)
    }

    fn create(idx: usize, tid: u64, name: &str) -> u64 {
        let mut out = frame(tid, 5, 0);
        with_name(&mut out, name);
        serve_op(session_table(), idx, D3_VFS_CREATE, &out)
    }

    fn write(idx: usize, fd: u64, text: &[u8]) -> u64 {
        assert!(text.len() <= TMPFS_WRITE_CAP);
        let mut out = frame(TID, 8, 0);
        out[1] = fd;
        out[5] = fd;
        out[6] = text.len() as u64;
        for (i, chunk) in text.chunks(8).enumerate() {
            let mut field = [0u8; 8];
            field[..chunk.len()].copy_from_slice(chunk);
            out[7 + i] = u64::from_le_bytes(field);
        }
        serve_op(session_table(), idx, D3_VFS_WRITE, &out)
    }

    fn seek_set(idx: usize, fd: u64, off: u64) {
        let mut seek = frame(TID, 4, 0);
        seek[5] = fd;
        seek[6] = D3_VFS_SEEK_SET;
        seek[7] = off;
        assert_eq!(payload_of(serve_op(session_table(), idx, D3_VFS_SEEK, &seek)), off);
    }

    /// Staged READ pull: one `D3_VFS_READ` plus `D3_OP_NEXT` until DONE.
    fn read_exact(idx: usize, fd: u64, want: usize) -> std::vec::Vec<u8> {
        let mut read = frame(TID, 3, 0);
        read[5] = fd;
        read[6] = want as u64;
        assert_eq!(
            serve_op(session_table(), idx, D3_VFS_READ, &read),
            D3_OP_CHUNK
        );
        let pull = frame(TID, 1, 0);
        let mut collected = std::vec::Vec::new();
        loop {
            let word = serve_op(session_table(), idx, D3_OP_NEXT, &pull);
            if word == D3_OP_DONE {
                break;
            }
            collected.extend_from_slice(&word.to_le_bytes());
        }
        collected.truncate(want);
        collected
    }

    fn open_name(idx: usize, name: &str) -> u64 {
        let mut out = frame(TID, 5, 0);
        with_name(&mut out, name);
        serve_op(session_table(), idx, D3_VFS_OPEN, &out)
    }

    fn delete_name(idx: usize, name: &str) -> u64 {
        let mut del = frame(TID, 5, 0);
        with_name(&mut del, name);
        serve_op(session_table(), idx, D3_VFS_DELETE, &del)
    }

    // ---- Refusal arms --------------------

    /// OPEN of a name that was never created -- the leg the shell's
    /// `cat nosuch.txt` lands on.
    #[test]
    fn open_missing_name_is_not_found() {
        let _g = exclusive();
        let mut out = frame(TID, 5, 0);
        with_name(&mut out, "hello.tmp");
        let reply = serve_op(session_table(), idx(), D3_VFS_OPEN, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
        assert_eq!(marker_text(), "not-found");
        assert_eq!(marker_count(), 1);
        assert_eq!(marker_op(), D3_VFS_OPEN);
    }

    /// DELETE of a name that is not there -- and nothing is claimed as a
    /// side effect of the refusal.
    #[test]
    fn delete_absent_name_is_not_found() {
        let _g = exclusive();
        let mut out = frame(TID, 5, 0);
        with_name(&mut out, "ghost.tmp");
        let reply = serve_op(session_table(), idx(), D3_VFS_DELETE, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
        assert_eq!(marker_text(), "not-found");
        assert_eq!(marker_op(), D3_VFS_DELETE);
        assert_eq!(live_files(), 0, "a refused delete must not claim a slot");
    }

    /// STAT of a missing name is the same typed refusal on the metadata
    /// leg (its own marker site).
    #[test]
    fn stat_missing_name_is_not_found() {
        let _g = exclusive();
        let mut out = frame(TID, 5, 0);
        with_name(&mut out, "missing.tmp");
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_STAT, &out),
            d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
        );
        assert_eq!(marker_text(), "not-found");
    }

    /// A name whose interior NUL would truncate onto a live file is
    /// refused at the bound, ahead of the slot scan (A-V1-6).
    #[test]
    fn interior_nul_name_is_malformed() {
        let _g = exclusive();
        created("a");
        let mut out = frame(TID, 5, 0);
        out[5] = u64::from_le_bytes(*b"a\0b\0\0\0\0\0");
        let reply = serve_op(session_table(), idx(), D3_VFS_OPEN, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_MALFORMED));
        assert_eq!(marker_text(), "malformed");
    }

    /// An empty create name is `malformed`, never an empty-name file.
    #[test]
    fn create_empty_name_is_malformed() {
        let _g = exclusive();
        assert_eq!(
            create(idx(), TID, ""),
            d3_vfs_err(D3_VFS_ERR_MALFORMED)
        );
        assert_eq!(marker_text(), "malformed");
        assert_eq!(live_files(), 0);
    }

    /// A send that declares fewer words than the arm consumes is
    /// `malformed`, never a run on zero-filled args (F-VFS-1-1).
    #[test]
    fn declared_short_send_is_malformed() {
        let _g = exclusive();
        let mut out = frame(TID, 4, 0); // OPEN declares 5
        with_name(&mut out, "hello.tmp");
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_OPEN, &out),
            d3_vfs_err(D3_VFS_ERR_MALFORMED)
        );
        assert_eq!(marker_text(), "short-args");
    }

    // ---- Write-path bounds --------------------

    /// The per-file cap is a typed refusal, not a silent truncation.
    #[test]
    fn write_past_the_file_cap_is_file_too_large() {
        let _g = exclusive();
        let fd = create(idx(), TID, "big.tmp");
        assert!(fd < D3_VFS_MAX_FDS as u64, "fd {fd} outside the wire bound");

        let block = [0x41u8; TMPFS_WRITE_CAP];
        let mut written = 0usize;
        while written + TMPFS_WRITE_CAP <= TMPFS_FILE_CAP {
            assert_eq!(write(idx(), fd, &block), d3_vfs_val(D3_OP_ACK, TMPFS_WRITE_CAP as u64));
            written += TMPFS_WRITE_CAP;
        }
        assert_eq!(written, 8160, "the 8 KiB slice fills to the last whole block");
        assert_eq!(
            write(idx(), fd, &block),
            d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE)
        );
        assert_eq!(marker_text(), "file-too-large");
    }

    /// A write that would set byte_len to a pull sentinel (`D3_OP_DONE` =
    /// 53 or `D3_OP_ERR` = 55 — the only sentinels reachable below
    /// `TMPFS_FILE_CAP`) is refused before the extent changes, so the
    /// directory stays listable.
    #[test]
    fn write_refuses_a_sentinel_byte_len_and_ls_stays_listable() {
        let _g = exclusive();
        let session = idx();
        assert_eq!(D3_OP_DONE, 53);
        assert_eq!(D3_OP_ERR, 55);

        let fd = create(session, TID, "len52.tmp");
        assert_eq!(
            write(session, fd, &[0x41u8; 40]),
            d3_vfs_val(D3_OP_ACK, 40)
        );
        assert_eq!(
            write(session, fd, &[0x42u8; 12]),
            d3_vfs_val(D3_OP_ACK, 12)
        );
        let mut stat = frame(TID, 5, 0);
        with_name(&mut stat, "len52.tmp");
        assert_eq!(
            serve_op(session_table(), session, D3_VFS_STAT, &stat),
            D3_OP_CHUNK
        );
        assert_eq!(u64_at(staged(session), 0), 52);

        assert_eq!(
            write(session, fd, b"x"),
            d3_vfs_err(D3_VFS_ERR_IO)
        );
        assert_eq!(marker_text(), "wire-ambiguous-len");
        assert_eq!(marker_op(), D3_VFS_WRITE);

        assert_eq!(
            serve_op(session_table(), session, D3_VFS_LS, &frame(TID, 1, 0)),
            D3_OP_CHUNK
        );
        assert_eq!(u64_at(staged(session), 32), 52);
        assert_eq!(
            serve_op(session_table(), session, D3_VFS_STAT, &stat),
            D3_OP_CHUNK
        );
        assert_eq!(u64_at(staged(session), 0), 52);

        // `D3_OP_ERR` twin: 54 is legal, the 55th byte is not.
        let fd2 = create(session, TID, "len54.tmp");
        assert_eq!(
            write(session, fd2, &[0x43u8; 40]),
            d3_vfs_val(D3_OP_ACK, 40)
        );
        assert_eq!(
            write(session, fd2, &[0x44u8; 14]),
            d3_vfs_val(D3_OP_ACK, 14)
        );
        let mut stat54 = frame(TID, 5, 0);
        with_name(&mut stat54, "len54.tmp");
        assert_eq!(
            serve_op(session_table(), session, D3_VFS_STAT, &stat54),
            D3_OP_CHUNK
        );
        assert_eq!(u64_at(staged(session), 0), 54);

        assert_eq!(
            write(session, fd2, b"y"),
            d3_vfs_err(D3_VFS_ERR_IO)
        );
        assert_eq!(marker_text(), "wire-ambiguous-len");

        assert_eq!(
            serve_op(session_table(), session, D3_VFS_LS, &frame(TID, 1, 0)),
            D3_OP_CHUNK
        );
        assert_eq!(
            serve_op(session_table(), session, D3_VFS_STAT, &stat54),
            D3_OP_CHUNK
        );
        assert_eq!(u64_at(staged(session), 0), 54);
    }

    /// A refused sentinel-length WRITE must not advance the fd cursor or
    /// alter bytes already stored — overwrite at offset 0 still sees the
    /// original tail intact.
    #[test]
    fn refused_sentinel_write_keeps_cursor_and_stored_bytes() {
        let _g = exclusive();
        let session = idx();

        let fd = create(session, TID, "cur52.tmp");
        assert_eq!(
            write(session, fd, &[0x41u8; 40]),
            d3_vfs_val(D3_OP_ACK, 40)
        );
        assert_eq!(
            write(session, fd, &[0x42u8; 12]),
            d3_vfs_val(D3_OP_ACK, 12)
        );

        assert_eq!(
            write(session, fd, b"x"),
            d3_vfs_err(D3_VFS_ERR_IO)
        );
        assert_eq!(marker_text(), "wire-ambiguous-len");

        // Cursor must still sit at 52 — another append byte is still refused.
        assert_eq!(
            write(session, fd, b"y"),
            d3_vfs_err(D3_VFS_ERR_IO)
        );

        seek_set(session, fd, 0);
        assert_eq!(
            write(session, fd, b"Z"),
            d3_vfs_val(D3_OP_ACK, 1)
        );

        let mut want = [0u8; 52];
        want[0] = b'Z';
        want[1..40].fill(0x41);
        want[40..52].fill(0x42);
        seek_set(session, fd, 0);
        assert_eq!(read_exact(session, fd, 52), want);
    }

    /// A WRITE whose declared length is zero or past one message's five
    /// data words is `malformed` (the dropped-extra-words signature).
    #[test]
    fn write_with_bad_length_word_is_malformed() {
        let _g = exclusive();
        let fd = create(idx(), TID, "w.tmp");
        let mut out = frame(TID, 8, 0);
        out[1] = fd;
        out[5] = fd;
        out[6] = 0;
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_WRITE, &out),
            d3_vfs_err(D3_VFS_ERR_MALFORMED)
        );
        out[6] = TMPFS_WRITE_CAP as u64 + 1;
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_WRITE, &out),
            d3_vfs_err(D3_VFS_ERR_MALFORMED)
        );
        assert_eq!(marker_text(), "malformed");
    }

    /// An fd the session does not own is `bad-handle` on every data leg.
    #[test]
    fn unowned_fd_is_bad_handle() {
        let _g = exclusive();
        let mut out = frame(TID, 3, 0);
        out[5] = 3;
        out[6] = 8;
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_READ, &out),
            d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)
        );
        assert_eq!(marker_text(), "bad-handle");
    }

    /// The exec grant is boot-class only: a badged writer is refused
    /// before the name lookup, so it cannot even probe existence.
    #[test]
    fn attribute_write_from_a_badged_caller_is_permission() {
        let _g = exclusive();
        created("x.tmp");
        let mut out = frame(TID, 11, 1);
        with_name(&mut out, "x.tmp");
        out[9] = D3_VFS_ATTR_KNOWN;
        out[10] = D3_VFS_ATTR_KNOWN;
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_ATTR, &out),
            d3_vfs_err(D3_VFS_ERR_PERMISSION)
        );
        assert_eq!(marker_text(), "permission");

        // The same request from the boot class (badge 0) is granted.
        let mut boot = frame(TID, 11, 0);
        with_name(&mut boot, "x.tmp");
        boot[9] = D3_VFS_ATTR_KNOWN;
        boot[10] = D3_VFS_ATTR_KNOWN;
        assert_eq!(payload_of(serve_op(session_table(), idx(), D3_VFS_ATTR, &boot)), D3_VFS_ATTR_KNOWN);
    }

    /// A word outside the attr alphabet is `malformed` in either word.
    #[test]
    fn unknown_attribute_bits_are_malformed() {
        let _g = exclusive();
        created("y.tmp");
        let mut out = frame(TID, 11, 0);
        with_name(&mut out, "y.tmp");
        out[9] = D3_VFS_ATTR_KNOWN << 1;
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_ATTR, &out),
            d3_vfs_err(D3_VFS_ERR_MALFORMED)
        );
        assert_eq!(marker_text(), "malformed");
    }

    #[test]
    fn unknown_op_is_typed_and_marked() {
        let _g = exclusive();
        let out = frame(TID, 1, 0);
        assert_eq!(
            serve_op(session_table(), idx(), 0x7f, &out),
            d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)
        );
        assert_eq!(marker_text(), "unknown-op");
    }

    // ---- The acceptance paths (what the boot used to prove) --------------------

    /// CREATE on an existing name must erase the prior extent before
    /// truncating (class3-r1-corr / R-CLASS3-2): remanent arena bytes
    /// must not survive into a shorter rewrite.
    #[test]
    fn recreate_truncates_without_remanent_arena_bytes() {
        let _g = exclusive();
        let session = idx();
        let fd = create(session, TID, "t.tmp");
        let blob = [0xffu8; 32];
        assert_eq!(
            write(session, fd, &blob),
            d3_vfs_val(D3_OP_ACK, blob.len() as u64)
        );

        let fd2 = create(session, TID, "t.tmp");
        assert_eq!(
            write(session, fd2, b"abcd"),
            d3_vfs_val(D3_OP_ACK, 4)
        );
        seek_set(session, fd2, 0);
        let got = read_exact(session, fd2, 32);
        assert_eq!(&got[..4], b"abcd");
        assert!(
            got[4..].iter().all(|b| *b == 0),
            "a truncated file must not expose the pre-truncate 0xff tail"
        );
    }

    /// Criterion 5 pin: create → write → read-back → unlink → open is
    /// not-found and the name drops out of `ls` (reviewed `serve_op`
    /// CREATE/WRITE/READ/DELETE and `file_index`).
    #[test]
    fn create_write_read_unlink_open_missing_and_ls_absent() {
        let _g = exclusive();
        let session = idx();
        let payload = b"pin-bytes-42";
        let fd = create(session, TID, "pin.tmp");
        assert_eq!(
            write(session, fd, payload),
            d3_vfs_val(D3_OP_ACK, payload.len() as u64)
        );
        seek_set(session, fd, 0);
        assert_eq!(read_exact(session, fd, payload.len()), payload);

        assert_eq!(delete_name(session, "pin.tmp"), D3_OP_ACK);
        assert_eq!(live_files(), 0);

        let open = open_name(session, "pin.tmp");
        assert_eq!(open, d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
        assert_eq!(marker_text(), "not-found");

        assert_eq!(serve_op(session_table(), session, D3_VFS_LS, &frame(TID, 1, 0)), D3_OP_CHUNK);
        let pull = frame(TID, 1, 0);
        let mut rows = std::vec::Vec::new();
        loop {
            let word = serve_op(session_table(), session, D3_OP_NEXT, &pull);
            if word == D3_OP_DONE {
                break;
            }
            rows.extend_from_slice(&word.to_le_bytes());
        }
        assert!(rows.is_empty(), "deleted names must not appear in ls pulls");
    }

    /// CLOSE then OPEN mints a fresh cursor; the second read in one session
    /// must still return the full payload (shell `cat` after `write`).
    #[test]
    fn close_then_open_reads_back_after_write() {
        let _g = exclusive();
        let session = idx();
        let payload = b"round2-payload";
        let fd = create(session, TID, "r2.tmp");
        assert_eq!(
            write(session, fd, payload),
            d3_vfs_val(D3_OP_ACK, payload.len() as u64)
        );
        let mut close = frame(TID, 2, 0);
        close[5] = fd;
        assert_eq!(serve_op(session_table(), session, D3_VFS_CLOSE, &close), D3_OP_ACK);

        let fd2 = open_name(session, "r2.tmp");
        assert!(fd2 < D3_VFS_MAX_FDS as u64);
        assert_eq!(read_exact(session, fd2, payload.len()), payload);

        assert_eq!(write(session, fd2, b"+extra"), d3_vfs_val(D3_OP_ACK, 6));
        seek_set(session, fd2, 0);
        let mut expected = std::vec::Vec::from(payload.as_slice());
        expected.extend_from_slice(b"+extra");
        assert_eq!(read_exact(session, fd2, expected.len()), expected);
    }

    /// The shell's `write tmp:- ` then `cat tmp:-` round trip:
    /// CREATE -' WRITE -' SEEK_END -' SEEK_SET -' READ stages the bytes.
    #[test]
    fn write_then_cat_round_trip() {
        let _g = exclusive();
        let fd = create(idx(), TID, "rt.tmp");
        assert_eq!(write(idx(), fd, b"AABBCCDD"), d3_vfs_val(D3_OP_ACK, 8));
        assert_eq!(write(idx(), fd, b"EFGH"), d3_vfs_val(D3_OP_ACK, 4));

        let mut seek = frame(TID, 4, 0);
        seek[5] = fd;
        seek[6] = D3_VFS_SEEK_END;
        assert_eq!(payload_of(serve_op(session_table(), idx(), D3_VFS_SEEK, &seek)), 12);

        seek[6] = D3_VFS_SEEK_SET;
        assert_eq!(payload_of(serve_op(session_table(), idx(), D3_VFS_SEEK, &seek)), 0);

        let mut read = frame(TID, 3, 0);
        read[5] = fd;
        read[6] = 12;
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_READ, &read),
            D3_OP_CHUNK
        );
        assert_eq!(&staged(idx())[..12], &b"AABBCCDDEFGH"[..]);
    }

    /// DELETE invalidates the fds that were open on the file, and a
    /// re-created name cannot be reached by the stale fd (m-U2-2).
    #[test]
    fn delete_invalidates_open_fds() {
        let _g = exclusive();
        let fd = create(idx(), TID, "gone.tmp");
        assert_eq!(write(idx(), fd, b"abc"), d3_vfs_val(D3_OP_ACK, 3));

        let mut del = frame(TID, 5, 0);
        with_name(&mut del, "gone.tmp");
        assert_eq!(serve_op(session_table(), idx(), D3_VFS_DELETE, &del), D3_OP_ACK);
        assert_eq!(live_files(), 0);

        let mut read = frame(TID, 3, 0);
        read[5] = fd;
        read[6] = 3;
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_READ, &read),
            d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)
        );

        // Re-creating the slot mints a new generation: the old fd still
        // cannot read the new file.
        let fresh = create(idx(), TID, "new.tmp");
        assert_eq!(write(idx(), fresh, b"xyz"), d3_vfs_val(D3_OP_ACK, 3));
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_READ, &read),
            d3_vfs_err(D3_VFS_ERR_BAD_HANDLE),
            "a stale fd must not alias the re-created slot"
        );
    }

    /// `ls`: one 6-word row per live file, name then byte_len then type.
    #[test]
    fn ls_stages_a_row_per_live_file() {
        let _g = exclusive();
        create(idx(), TID, "one.tmp");
        let fd = create(idx(), TID, "two.tmp");
        assert_eq!(write(idx(), fd, b"abc"), d3_vfs_val(D3_OP_ACK, 3));

        let out = frame(TID, 1, 0);
        assert_eq!(serve_op(session_table(), idx(), D3_VFS_LS, &out), D3_OP_CHUNK);

        let row = D3_VFS_DIRENT_WORDS * 8;
        let stage = staged(idx());
        let name_of = |i: usize| {
            let base = i * row;
            let field = &stage[base..base + 32];
            let end = field.iter().position(|b| *b == 0).unwrap_or(32);
            &field[..end]
        };
        assert_eq!(name_of(0), &b"one.tmp"[..]);
        assert_eq!(u64_at(stage, 32), 0);
        assert_eq!(name_of(1), &b"two.tmp"[..]);
        assert_eq!(u64_at(stage, row + 32), 3);
        assert_eq!(u64_at(stage, row + 40), D3_VFS_TYPE_FILE);
    }

    /// STAT stages `[byte_len, type]` for a live name.
    #[test]
    fn stat_reports_the_byte_length() {
        let _g = exclusive();
        let fd = create(idx(), TID, "s.tmp");
        assert_eq!(write(idx(), fd, b"abc"), d3_vfs_val(D3_OP_ACK, 3));

        let mut out = frame(TID, 5, 0);
        with_name(&mut out, "s.tmp");
        assert_eq!(serve_op(session_table(), idx(), D3_VFS_STAT, &out), D3_OP_CHUNK);
        assert_eq!(u64_at(staged(idx()), 0), 3);
        assert_eq!(u64_at(staged(idx()), 8), D3_VFS_TYPE_FILE);
    }

    /// The roster bound: with the fd table free, the ninth CREATE is the
    /// typed `too-many-files`.
    ///
    /// The arms check the fd table *first* (a CREATE that cannot mint an
    /// fd must not claim a slot), and `D3_VFS_MAX_FDS` == 8 == the roster
    /// bound, so a ninth CREATE on eight live fds answers `too-many-fds`
    /// instead -- the two bounds are distinguishable only if one fd is
    /// released first. Both orderings are pinned here: the observation
    /// that was only reachable at boot.
    #[test]
    fn ninth_create_is_too_many_files_once_an_fd_is_free() {
        let _g = exclusive();
        let names = ["f0", "f1", "f2", "f3", "f4", "f5", "f6", "f7"];
        let mut fds = [0u64; TMPFS_MAX_FILES];
        for (i, name) in names.iter().enumerate() {
            fds[i] = created(name);
        }
        // The fd word is the first bound the arm consults: no slot left.
        let mut ninth = frame(TID, 5, 0);
        with_name(&mut ninth, "f8");
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_CREATE, &ninth),
            d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS)
        );
        assert_eq!(marker_text(), "too-many-fds");

        // Release one fd: now the file-count bound is the binding one.
        let mut close = frame(TID, 2, 0);
        close[5] = fds[7];
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_CLOSE, &close),
            D3_OP_ACK
        );
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_CREATE, &ninth),
            d3_vfs_err(D3_VFS_ERR_TOO_MANY_FILES)
        );
        assert_eq!(marker_text(), "too-many-files");
        assert_eq!(live_files(), TMPFS_MAX_FILES);
    }

    /// OPEN spends an fd slot too: with all eight minted by CREATE, the
    /// next OPEN is the typed `too-many-fds` rather than a silent alias.
    #[test]
    fn fd_exhaustion_is_too_many_fds() {
        let _g = exclusive();
        let names = ["g0", "g1", "g2", "g3", "g4", "g5", "g6", "g7"];
        for name in names {
            created(name);
        }
        let mut out = frame(TID, 5, 0);
        with_name(&mut out, "g0");
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_OPEN, &out),
            d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS)
        );
        assert_eq!(marker_text(), "too-many-fds");

        // A CLOSE frees exactly one slot and the same OPEN then succeeds.
        let mut close = frame(TID, 2, 0);
        close[5] = 0;
        assert_eq!(
            serve_op(session_table(), idx(), D3_VFS_CLOSE, &close),
            D3_OP_ACK
        );
        let fd = serve_op(session_table(), idx(), D3_VFS_OPEN, &out);
        assert!(fd < D3_VFS_MAX_FDS as u64, "open must mint an fd");
    }

    /// The length bound's refused set, derived: the two bare sentinels and
    /// the whole lapse band, while an ordinary (or masked-ERR-shaped)
    /// length stays admissible. `D3_OP_DONE` is decimal 53, so a 53-byte
    /// file's row is exactly the case this bound exists for.
    #[test]
    fn the_length_bound_refuses_the_sentinel_set() {
        assert_eq!(D3_OP_DONE, 53);
        for refused in [D3_OP_DONE, D3_OP_ERR, LAPSE_BAND_FLOOR, u64::MAX, 53] {
            assert!(!d3_wire_len_ok(refused), "{refused} must be refused");
        }
        for admitted in [0u64, 1, 49, 54, 56, 512, 768, 8192, D3_OP_ERR | (5 << 32)] {
            assert!(d3_wire_len_ok(admitted), "{admitted} must be admitted");
        }
    }

    // ---- The door dispatch (HELLO / CLOSE / reap / gates) ------------

    /// A scripted door: records the exchanges and the callbacks, answers
    /// the dead oracle from a set the test controls.
    struct FakeDoor {
        replies: std::vec::Vec<u64>,
        dead: std::vec::Vec<u64>,
        reaped: std::vec::Vec<u64>,
        probed: std::vec::Vec<u64>,
        next: u64,
    }

    impl FakeDoor {
        fn new() -> Self {
            FakeDoor {
                replies: std::vec::Vec::new(),
                dead: std::vec::Vec::new(),
                reaped: std::vec::Vec::new(),
                probed: std::vec::Vec::new(),
                next: 0,
            }
        }

        fn with_dead(mut self, tid: u64) -> Self {
            self.dead.push(tid);
            self
        }
    }

    impl Door for FakeDoor {
        fn exchange(&mut self, reply: Option<u64>, _out: &mut [u64; 16]) -> u64 {
            if let Some(word) = reply {
                self.replies.push(word);
            }
            self.next
        }

        fn probe_dead(&mut self, tid: u64) -> bool {
            self.probed.push(tid);
            self.dead.contains(&tid)
        }

        fn reaped(&mut self, tid: u64) {
            self.reaped.push(tid);
        }
    }

    #[test]
    fn hello_binds_a_session_and_acks() {
        let _g = exclusive();
        let mut door = FakeDoor::new();
        let out = frame(TID, 1, 0);
        assert_eq!(dispatch_one(&mut door, D3_VFS_HELLO, &out), D3_OP_ACK);
        assert_eq!(find_session(TID), Some(0));
        assert!(door.probed.is_empty(), "a free slot never probes");
    }

    #[test]
    fn op_before_hello_is_no_session() {
        let _g = exclusive();
        let mut door = FakeDoor::new();
        let mut out = frame(TID, 1, 0);
        assert_eq!(
            dispatch_one(&mut door, D3_OP_NEXT, &out),
            d3_vfs_err(D3_VFS_ERR_NO_SESSION)
        );
        assert_eq!(marker_text(), "no-session");
        assert_eq!(marker_op(), D3_OP_NEXT);

        // A declared-short HELLO is malformed before any bind.
        out[2] = 0;
        assert_eq!(
            dispatch_one(&mut door, D3_VFS_HELLO, &out),
            d3_vfs_err(D3_VFS_ERR_MALFORMED)
        );
        assert_eq!(marker_text(), "short-args");
        assert_eq!(find_session(TID), None);
    }

    #[test]
    fn close_is_idempotent_and_releases_the_slot() {
        let _g = exclusive();
        let mut door = FakeDoor::new();
        let mut out = frame(TID, 1, 0);
        assert_eq!(dispatch_one(&mut door, D3_VFS_HELLO, &out), D3_OP_ACK);
        let idx = find_session(TID).expect("bound");
        let fd = created("open.tmp");
        assert!(fd < D3_VFS_MAX_FDS as u64);

        out[2] = 1;
        assert_eq!(dispatch_one(&mut door, D3_OP_CLOSE, &out), D3_OP_ACK);
        assert_eq!(find_session(TID), None, "the epoch is gone");
        assert_eq!(unsafe { (&*(&raw const TFDS))[idx].iter().filter(|f| f.is_some()).count() }, 0);
        assert!(staged(idx).iter().all(|b| *b == 0), "the stage dies with the epoch");

        // A second CLOSE from the same tid is the same ACK (idempotent).
        assert_eq!(dispatch_one(&mut door, D3_OP_CLOSE, &out), D3_OP_ACK);
        assert!(door.reaped.is_empty(), "a CLOSE is not a reap");
    }

    #[test]
    fn sessions_full_without_a_dead_oracle() {
        let _g = exclusive();
        let mut door = FakeDoor::new();
        for tid in 1..=D3_VFS_MAX_SESSIONS as u64 {
            let out = frame(tid, 1, 0);
            assert_eq!(dispatch_one(&mut door, D3_VFS_HELLO, &out), D3_OP_ACK);
        }
        // Every holder is probed and none is proven dead: the typed fill.
        let out = frame(99, 1, 0);
        let reply = dispatch_one(&mut door, D3_VFS_HELLO, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_SESSIONS_FULL));
        assert_eq!(marker_text(), "sessions-full");
        assert_eq!(door.probed.len(), D3_VFS_MAX_SESSIONS);
        assert!(door.reaped.is_empty());
        assert_eq!(find_session(99), None);
    }

    #[test]
    fn reap_hands_a_proven_dead_slot_back() {
        let _g = exclusive();
        let mut door = FakeDoor::new().with_dead(1);
        for tid in 1..=D3_VFS_MAX_SESSIONS as u64 {
            let out = frame(tid, 1, 0);
            assert_eq!(dispatch_one(&mut door, D3_VFS_HELLO, &out), D3_OP_ACK);
        }
        let stale = find_session(1).expect("bound");
        let out = frame(99, 1, 0);
        assert_eq!(dispatch_one(&mut door, D3_VFS_HELLO, &out), D3_OP_ACK);
        assert_eq!(door.reaped, std::vec![1]);
        assert_eq!(find_session(1), None, "the proven-dead slot is released");
        assert!(find_session(99).is_some(), "and the newcomer takes it");
        assert_eq!(unsafe { (&*(&raw const TFDS))[stale].iter().filter(|f| f.is_some()).count() }, 0);
    }
}
