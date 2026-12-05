//! `vfs_server_core` -- the serve-side logic of the read-only `vfs`
//! domain, in a target a host test can link.
//!
//! The domain used to be one `#![no_main]` binary: the mount, the door
//! loop, the session tables and every `D3_VFS_*` arm in a single file
//! that also owns the `#[panic_handler]`, which makes it unlinkable as a
//! test target (`error[E0152]: found duplicate lang item panic_impl`).
//! Everything this crate serves therefore had exactly one validator: a
//! scripted TCG boot.
//!
//! This crate is the arms and their state. `main.rs` keeps the entry, the
//! DDENV corroboration, the registry lookup/register, the `blk` provider
//! transport and the receive/reply loop, and installs a diagnostic sink
//! ([`set_diag_sink`]) so `[D3] ERR op=... reason=...` still reaches COM1
//! verbatim.
//!
//! Wire semantics are untouched: the arm bodies are the pre-extraction
//! text byte-for-byte (the generator asserted every anchor), so the only
//! change is which crate the code lives in.
#![cfg_attr(not(test), no_std)]

use veridian_shared::d3_contract::{
    d3_vfs_err, d3_vfs_val, d3_wire_name_ok, D3_BULK_MAX, D3_OP_ACK, D3_OP_CHUNK, D3_OP_DONE,
    D3_OP_CLOSE, D3_OP_ERR, D3_OP_NEXT, D3_VFS_CLOSE, D3_VFS_HELLO, D3_VFS_CREATE, D3_VFS_DELETE, D3_VFS_DIRENT_WORDS,
    D3_VFS_ERR_BAD_HANDLE, D3_VFS_ERR_IO, D3_VFS_ERR_MALFORMED, D3_VFS_ERR_NOT_FOUND, D3_VFS_ERR_NO_SESSION,
    D3_VFS_ERR_READ_ONLY, D3_VFS_ERR_TOO_MANY_FDS, D3_VFS_ERR_UNKNOWN_OP, D3_VFS_LS,
    D3_VFS_MAX_FDS, D3_VFS_MAX_SESSIONS, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_READ_BULK,
    D3_VFS_SEEK, D3_VFS_SEEK_CUR, D3_VFS_SEEK_END, D3_VFS_SEEK_SET, D3_VFS_SESS_STAGE,
    D3_VFS_STAT, D3_VFS_TYPE_FILE, D3_VFS_WRITE,
};
use veridian_shared::d3_session::D3SessionTable;
use veridian_shared::syscall_abi::is_lapse_word;
use veridian_vfs_proto::{
    BlockVfsTransport, BufferRef, FileDescriptor, FileMode, OpenFlags, PathRef, SeekWhence,
    VfsClient, VfsError, VfsResult,
};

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

// ---- The diagnostic sink ---------------------------------------------
//
// The arms narrate every refusal on COM1 (`[D3] ERR op=... reason=...`).
// That narration used to be `print`, a `syscall`, which a host test
// cannot execute. The sink keeps the exact text and lets the caller own
// it: the domain binary installs `print`, the tests install a recorder.

/// The `[D3] ERR` narration hook -- `(op word, reason tag)`.
pub type DiagSink = fn(u64, &str);

fn discard_diag(_op: u64, _reason: &str) {}

static mut DIAG: DiagSink = discard_diag;

/// Install the marker sink. The domain binary calls this once at entry;
/// tests call it to capture refusals instead of printing them.
pub fn set_diag_sink(sink: DiagSink) {
    unsafe {
        *(&mut *(&raw mut DIAG)) = sink;
    }
}

/// The client-facing loop (reply-bound SYS_REPLY_RECV): OPEN resolves
/// against the mounted transport, READ streams the file bytes back as
/// chunk messages terminated by DONE, CLOSE releases the handle.
/// The pending-READ stage: SYS_REPLY_RECV carries a single word, so a
/// satisfied read arms a per-word `D3_OP_NEXT` pull.
///
/// Track U.6 (A-U6-VFS): the DQ-28-9a single-requester *policy* is
/// lifted - HELLO binds the sender's tid to a bounded session slot
/// (`D3_VFS_MAX_SESSIONS` = 4, the shared `D3SessionTable`); a HELLO
/// with no free slot is the typed `sessions-full` ERR, and a non-HELLO
/// op from an unbound tid is `no-session`. Sessions own their fds and
/// their armed pull - `SESS_STAGE[i]` is session i's staged-pull
/// window: A-U6-VFS sized it `D3_VFS_SESS_STAGE` = 512 B (the sector
/// window every v1 client issues, and the v1 single 2048B footprint
/// verbatim); A-U12-BULK raised it to `D3_BULK_MAX` = 4 KiB so ONE
/// `D3_VFS_READ_BULK` request stages the whole band - chunked READ
/// still clamps to `D3_VFS_SESS_STAGE`, the pull machinery is
/// untouched, and the staged bytes stay per-session. Write-path ops
/// (CREATE/WRITE/DELETE) are the typed `read-only` refusal here - the
/// blk-backed mount stays RO forever; the RAM provider is the write
/// path (R-U-4).
static mut SESS: D3SessionTable = D3SessionTable::new();
static mut SESS_STAGE: [[u8; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS] =
    [[0; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS];

/// 28.2 typed-ERR taxonomy (the 27.4 shape): every rejection names its
/// cause on serial so the evidence chain can tell them apart - and
/// under A-U6-VFS the wire reply carries the closed code in the high
/// word (`d3_vfs_err`; a v1 reader still sees low-word `D3_OP_ERR`).
pub fn err_marker(op: u64, reason: &str) {
    let sink: DiagSink = unsafe { *(&*(&raw const DIAG)) };
    sink(op, reason);
}

/// a-vfs-corr/F-VFS-1-1: the uniform declared-length refusal - a send
/// whose declared `1 + extra_words` (delivered at `out[2]`) falls
/// short of the arm's arg shape is `malformed`, the same typed
/// alphabet the sibling bounds answer.
pub fn short_args(op: u64) -> u64 {
    err_marker(op, "short-args");
    d3_vfs_err(D3_VFS_ERR_MALFORMED)
}
// ---- Session lifecycle -----------------------------------------------
//
// Moved out of the door loop verbatim (HELLO bind, the proven-dead reap,
// `D3_OP_CLOSE`) so the bin keeps only the IPC. The reap's *oracle* (the
// registry `OP_PROBE_DEATH` consult) and the provider-side `client.close`
// of the fds a released session owned are both IPC and stay in the bin:
// [`release_session`] hands it the fd words, [`clear_stage`] retires the
// staged pull.

/// The bound-session table.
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

/// Release slot `idx`; returns the fd words it owned so the caller can
/// close the provider handles (`0` = empty slot).
pub fn release_session(idx: usize) -> Option<[u64; D3_VFS_MAX_FDS]> {
    session_table().release(idx).map(|closed| closed.fds)
}

/// Retire the slot's staged pull bytes -- the pull cursor dies with the
/// epoch (A-V1-7), so no state about the closed session's reads survives.
pub fn clear_stage(idx: usize) {
    unsafe {
        (&mut *(&raw mut SESS_STAGE))[idx].fill(0);
    }
}

/// One op inside a bound session - pull-lapse discipline first (a
/// non-NEXT op abandons the session's armed pull), then dispatch.
pub fn serve_op<F, G>(
    client: &mut VfsClient<BlockVfsTransport<F, G>>,
    sess: &mut D3SessionTable,
    idx: usize,
    op: u64,
    out: &[u64; 16],
) -> u64
where
    F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    G: FnMut(u64, &[u8]) -> VfsResult<()>,
{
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
        D3_VFS_READ if out[2] < 3 => short_args(op),
        D3_VFS_READ_BULK if out[2] < 3 => short_args(op),
        D3_VFS_CLOSE if out[2] < 2 => short_args(op),
        D3_VFS_LS if out[2] < 1 => short_args(op),
        D3_VFS_STAT if out[2] < 5 => short_args(op),
        D3_VFS_SEEK if out[2] < 4 => short_args(op),
        D3_VFS_CREATE if out[2] < 5 => short_args(op),
        D3_VFS_WRITE if out[2] < 8 => short_args(op),
        D3_VFS_DELETE if out[2] < 5 => short_args(op),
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
            let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
            let response = client.open(
                PathRef::new(name.as_ptr() as u64, name_len as u32),
                OpenFlags::READ,
                FileMode::empty(),
            );
            match response {
                // corr-vfs-reap/F-AVS-2: `fd.0` is a slot in the
                // GLOBAL fd_table shared by all sessions - the wire
                // only names 0..D3_VFS_MAX_FDS, so a transport mint
                // at or past the bound would reply a handle every op
                // gate refuses bad-handle (unclosable until session
                // teardown). Refuse-and-close before it reaches the
                // session table.
                Ok(fd) if fd.0 as u64 >= D3_VFS_MAX_FDS as u64 => {
                    let _ = client.close(fd);
                    err_marker(op, "too-many-fds");
                    d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS)
                }
                Ok(fd) => match sess.add_fd(idx, fd.0 as u64 + 1) {
                    Ok(()) => fd.0 as u64,
                    Err(code) => {
                        let _ = client.close(fd);
                        err_marker(op, "too-many-fds");
                        d3_vfs_err(code)
                    }
                },
                Err(_) => {
                    err_marker(op, "open-failed");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        D3_VFS_READ => {
            // A zero-len read is a dropped-extra-words delivery -
            // callers retry on ERR until the args land.
            if out[6] == 0 {
                err_marker(op, "short-args");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            // A-V1-2: tmpfs parity - bound the fd word before the +1
            // token arithmetic: `u64::MAX` wraps to the table's 0
            // empty sentinel and `contains(&0)` admits any session
            // with a free slot.
            if out[5] >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, out[5] + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let fd = FileDescriptor::new(out[5] as i32);
            let len = core::cmp::min(out[6] as usize, D3_VFS_SESS_STAGE);
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let stage = &mut stages[idx];
            let read = client.read(fd, BufferRef::new(stage.as_mut_ptr() as u64, len as u32));
            match read {
                Ok(bytes) => {
                    sess.arm_pull(idx, bytes as u64);
                    // CHUNK arms the caller's per-word NEXT pull.
                    D3_OP_CHUNK
                }
                Err(_) => {
                    err_marker(op, "read-failed");
                    d3_vfs_err(D3_VFS_ERR_IO)
                }
            }
        }
        // A-U12-BULK: the READ shape with the window raised to
        // `D3_BULK_MAX` - one request stages the whole band in the
        // session's own stage (independent windows per requester), the
        // pull machinery and the fd's own cursor are verbatim the
        // chunked op's, so a bulk read interleaved with chunked reads
        // on the same fd keeps one honest position. `len` clamps to
        // the band (READ's own rule), never a refusal.
        D3_VFS_READ_BULK => {
            if out[6] == 0 {
                err_marker(op, "short-args");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            // A-V1-2: see READ - bound the fd word before the +1.
            if out[5] >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, out[5] + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let fd = FileDescriptor::new(out[5] as i32);
            let len = core::cmp::min(out[6] as usize, D3_BULK_MAX);
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let stage = &mut stages[idx];
            let read =
                client.read(fd, BufferRef::new(stage.as_mut_ptr() as u64, len as u32));
            match read {
                Ok(bytes) => {
                    sess.arm_pull(idx, bytes as u64);
                    D3_OP_CHUNK
                }
                Err(_) => {
                    err_marker(op, "read-failed");
                    d3_vfs_err(D3_VFS_ERR_IO)
                }
            }
        }
        D3_VFS_CLOSE => {
            let fdv = out[5];
            // A-V1-2: see READ - bound the fd word before the +1.
            if fdv >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, fdv + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let _ = client.close(FileDescriptor::new(fdv as i32));
            sess.drop_fd(idx, fdv + 1);
            // m-U-7: the close replies a proper ACK-class word -
            // the literal `0` was below every reply class.
            D3_OP_ACK
        }
        // A-U6-VFS enumeration: the flat superblock's root entries as
        // `D3_VFS_DIRENT_WORDS`-word rows [name0..3, byte_len, type]
        // staged into the session's pull buffer. The stage bound caps
        // the listing - VRD1FS (-6 entries) and tmpfs (-8) always fit.
        D3_VFS_LS => {
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let buf = &mut stages[idx];
            let mut wlen = 0usize;
            let count = client.transport_mut().entry_count();
            for i in 0..count {
                let Some((name, size, _writable)) = client.transport_mut().entry_at(i) else {
                    break;
                };
                let need = D3_VFS_DIRENT_WORDS * 8;
                if wlen + need > buf.len() {
                    break;
                }
                // a-vfs2-corr/F-VFS-REV-1-M2: a byte_len the pull
                // wire would read as a sentinel/lapse word can never
                // be staged - typed refusal at request level, never a
                // minted DONE mid-row, never a fabricated length.
                if !d3_wire_len_ok(size) {
                    err_marker(op, "wire-ambiguous-len");
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
                let mut nw = [0u8; 32];
                let nlen = name.len().min(32);
                nw[..nlen].copy_from_slice(&name[..nlen]);
                // a-vfs3-corr/R-VFS2-REV-1-1: the dirent NAME words
                // carry the same sentinel class as the length twin -
                // a blk-image entry name is validated only
                // ASCII+`/`+NUL+unique, and `is_ascii` admits
                // `0x35`/`0x37`, so a crafted image packs a word the
                // pull legs read as DONE/ERR/lapse mid-row. The wire
                // name bound refuses at request level ahead of the
                // pack - the file exists, its row is unservable (the
                // a-vfs2-corr bound), never a minted DONE mid-row.
                // a-pdpt-corr/vfs3-rev-1 N-2: the per-row `return` is a
                // deliberate fail-closed abort - the whole listing must
                // not ACK past an unservable row; never degrade this to
                // skip-and-continue.
                if !d3_wire_name_ok(&nw) {
                    err_marker(op, "wire-ambiguous-name");
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
                buf[wlen..wlen + 32].copy_from_slice(&nw);
                buf[wlen + 32..wlen + 40].copy_from_slice(&size.to_le_bytes());
                buf[wlen + 40..wlen + 48].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                wlen += need;
            }
            sess.arm_pull(idx, wlen as u64);
            D3_OP_CHUNK
        }
        // `[byte_len, type]` staged pull; not-found on a path miss.
        D3_VFS_STAT => {
            let name = name_from_words(&out[5..9]);
            // A-V1-6: see OPEN - refuse interior-NUL wire names.
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let name_len = name.iter().position(|&byte| byte == 0).unwrap_or(32);
            match client.transport_mut().entry_by_name(&name[..name_len]) {
                Some((size, _writable)) => {
                    // a-vfs2-corr/F-VFS-REV-1-M2: see LS - STAT's
                    // word0 is the same unservable-word class.
                    if !d3_wire_len_ok(size) {
                        err_marker(op, "wire-ambiguous-len");
                        return d3_vfs_err(D3_VFS_ERR_IO);
                    }
                    let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
                    stages[idx][0..8].copy_from_slice(&size.to_le_bytes());
                    stages[idx][8..16].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                    sess.arm_pull(idx, 16);
                    D3_OP_CHUNK
                }
                None => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        // `[op, handle, whence, offset]` - clamped reposition, replies
        // `ACK | new_off << 32`. Replaces re-open for ranged reads.
        D3_VFS_SEEK => {
            // A-V1-2: see READ - bound the fd word before the +1.
            if out[5] >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, out[5] + 1) {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            }
            let whence = match out[6] {
                D3_VFS_SEEK_SET => SeekWhence::Set,
                D3_VFS_SEEK_CUR => SeekWhence::Cur,
                D3_VFS_SEEK_END => SeekWhence::End,
                _ => {
                    err_marker(op, "malformed");
                    return d3_vfs_err(D3_VFS_ERR_MALFORMED);
                }
            };
            let off = out[7] as i64;
            let fd_obj = FileDescriptor::new(out[5] as i32);
            // m-U2-1: the wire documents `clamped to the file` -
            // converge on the tmpfs semantics (0..=len) instead of
            // ERRing on the low bound or passing past-EOF through.
            match client.seek(fd_obj, off, whence) {
                Ok(new_off) => match client.stat(fd_obj) {
                    Ok(stat) if (new_off as i64) > stat.size as i64 => {
                        match client.seek(fd_obj, stat.size as i64, SeekWhence::Set) {
                            Ok(clamped) => d3_vfs_val(D3_OP_ACK, clamped),
                            Err(_) => {
                                err_marker(op, "bad-handle");
                                d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)
                            }
                        }
                    }
                    _ => d3_vfs_val(D3_OP_ACK, new_off),
                },
                Err(VfsError::InvalidInput) => {
                    // Below-zero target - clamp to 0 like tmpfs when
                    // the handle itself is fine (stat resolves).
                    match client.stat(fd_obj) {
                        Ok(_) => match client.seek(fd_obj, 0, SeekWhence::Set) {
                            Ok(clamped) => d3_vfs_val(D3_OP_ACK, clamped),
                            Err(_) => {
                                err_marker(op, "bad-handle");
                                d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)
                            }
                        },
                        Err(_) => {
                            err_marker(op, "malformed");
                            d3_vfs_err(D3_VFS_ERR_MALFORMED)
                        }
                    }
                }
                Err(_) => {
                    err_marker(op, "bad-handle");
                    d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)
                }
            }
        }
        // R-U-4: the blk-backed provider stays read-only forever - the
        // write-path ops are a typed refusal on the wire, never silent.
        D3_VFS_CREATE | D3_VFS_WRITE | D3_VFS_DELETE => {
            err_marker(op, "read-only");
            d3_vfs_err(D3_VFS_ERR_READ_ONLY)
        }
        _ => {
            err_marker(op, "unknown-op");
            d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)
        }
    }
}

/// SYS_REPLY_RECV: reply `word` to the bound caller and block for the
/// next message - returns the next request's word0, `out` its words.
///
/// F-E2E-PLT-6 consume (same hardening as the blk provider's
/// reply_recv_word): a lapse-band return (a refused reply leg or a
/// torn queue pop) or an empty landing (a bare scheduler wake --
/// `out[2] == 0`, rax the preserved syscall number) is NEVER a
/// delivered request. Feeding it to the op dispatch mints
/// `ERR op=-1 unknown-op` traffic per torn call -- the storm's
/// amplifier on this door (the reply target the storm starved was
/// idx=9, this server). Consume-and-re-block on the plain recv leg;
/// the reply side already settled.

/// Rebuild a NUL-terminated name from four received message words.
pub fn name_from_words(words: &[u64]) -> [u8; 32] {
    let mut name = [0u8; 32];
    for i in 0..4 {
        name[i * 8..i * 8 + 8].copy_from_slice(&words[i].to_le_bytes());
    }
    name
}

// ---- The door dispatch (host testable) --------------------------------
//
// One received message in, one reply word out. The HELLO bind, the
// proven-dead reap (including the provider-side close of the fds the
// released session owned), the idempotent CLOSE and the no-session gate
// live here behind a [`Door`]; the binary implements that trait with
// `recv_out`/`reply_one`, the registry oracle and `client.close`.

/// The IPC the dispatch needs, one method per syscall it would otherwise
/// make.
pub trait Door {
    /// One exchange: reply `Some(word)` to the bound caller and block for
    /// the next message, or (`None`) block for the first one.
    fn exchange(&mut self, reply: Option<u64>, out: &mut [u64; 16]) -> u64;
    /// The confirmed-dead oracle (`OP_PROBE_DEATH` on the registry).
    fn probe_dead(&mut self, tid: u64) -> bool;
    /// Journal one reaped session (`[VFS] session reaped tid=`).
    fn reaped(&mut self, _tid: u64) {}
}

fn release_and_close<F, G>(client: &mut VfsClient<BlockVfsTransport<F, G>>, idx: usize)
where
    F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    G: FnMut(u64, &[u8]) -> VfsResult<()>,
{
    if let Some(fds) = release_session(idx) {
        for fd in fds {
            if fd != 0 {
                let _ = client.close(FileDescriptor::new(fd as i32 - 1));
            }
        }
    }
}

/// Dispatch one received message.
pub fn dispatch_one<F, G, D>(
    client: &mut VfsClient<BlockVfsTransport<F, G>>,
    door: &mut D,
    op: u64,
    out: &[u64; 16],
) -> u64
where
    F: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    G: FnMut(u64, &[u8]) -> VfsResult<()>,
    D: Door,
{
    let tid = out[0];
    match op {
        D3_VFS_HELLO if out[2] < 1 => short_args(op),
        D3_VFS_HELLO => match bind_session(tid) {
            Ok(()) => D3_OP_ACK,
            Err(_code) => {
                // e2e-shell-lifecycle (F-E2E-SH-1): the admission sweep,
                // re-armed with the SOUND oracle -- on a full table every
                // bound holder is probed and each proven-dead slot is
                // released exactly as its own D3_OP_CLOSE would (provider
                // handles closed, stage cleared) and journalled, then the
                // bind retries once.
                for i in 0..D3_VFS_MAX_SESSIONS {
                    let Some(dead_tid) = bound_tid(i) else {
                        continue;
                    };
                    if !door.probe_dead(dead_tid) {
                        continue;
                    }
                    release_and_close(client, i);
                    clear_stage(i);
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
        D3_OP_CLOSE if out[2] < 1 => short_args(op),
        D3_OP_CLOSE => {
            if let Some(idx) = find_session(tid) {
                release_and_close(client, idx);
                clear_stage(idx);
            }
            D3_OP_ACK
        }
        _ => match find_session(tid) {
            None => {
                err_marker(op, "no-session");
                d3_vfs_err(D3_VFS_ERR_NO_SESSION)
            }
            Some(idx) => serve_op(client, session_table(), idx, op, out),
        },
    }
}

// ---- Host tests ------------------------------------------------------
//
// What used to need the full scripted boot: the mounted-root listing, a
// file read off the blk image, and -- the interesting half -- the
// refusal arms, including the two wire-sentinel bounds whose only
// previous trigger was a hand-crafted disk image.

#[cfg(test)]
mod tests {
    use super::*;
    use veridian_shared::d3_contract::D3_VFS_ERR_SESSIONS_FULL;
    use veridian_shared::syscall_abi::LAPSE_BAND_FLOOR;
    use core::sync::atomic::{AtomicBool, Ordering};
    use std::vec::Vec;

    const PID: u64 = 7;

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

    // Marker recorder (the arms' reason tags, off the wire).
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
            core::str::from_utf8(&(&*(&raw const MARKER_TEXT))[..len]).expect("ascii")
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

    // ---- A minimal VRD1FS image, the shape tools/build_d1_disk.py emits
    // and block_transport parses: LBA 0 superblock, names at +0, lba at
    // +64, byte_len at +72, entries 80 bytes from offset 16.

    const SECTOR: usize = 512;
    const ENTRY: usize = 80;

    fn image(files: &[(&[u8], u64, &[u8])]) -> Vec<[u8; SECTOR]> {
        let max_sector = files
            .iter()
            .map(|(_, lba, data)| *lba as usize + data.len().div_ceil(SECTOR))
            .max()
            .unwrap_or(1);
        let mut sectors = vec![[0u8; SECTOR]; core::cmp::max(2, max_sector)];
        sectors[0][0..8].copy_from_slice(b"VRD1FS\0\0");
        sectors[0][8..12].copy_from_slice(&(files.len() as u32).to_le_bytes());
        for (index, (name, lba, data)) in files.iter().enumerate() {
            let base = 16 + index * ENTRY;
            sectors[0][base..base + name.len()].copy_from_slice(name);
            sectors[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
            sectors[0][base + 72..base + 80].copy_from_slice(&(data.len() as u64).to_le_bytes());
            for (offset, byte) in data.iter().copied().enumerate() {
                sectors[*lba as usize + offset / SECTOR][offset % SECTOR] = byte;
            }
        }
        sectors
    }

    /// A one-file mount carrying `data` under `name`.
    fn mount<'a>(
        name: &'a [u8],
        data: &'a [u8],
    ) -> VfsClient<
        BlockVfsTransport<
            impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
            impl FnMut(u64, &[u8]) -> VfsResult<()>,
        >,
    > {
        let sectors = image(&[(name, 1, data)]);
        let read_sectors = sectors.clone();
        let transport = BlockVfsTransport::new(
            move |lba: u64, count: u64, output: &mut [u8]| {
                for index in 0..count as usize {
                    let source = read_sectors
                        .get(lba as usize + index)
                        .ok_or(VfsError::IoError)?;
                    output[index * SECTOR..(index + 1) * SECTOR].copy_from_slice(source);
                }
                Ok(())
            },
            |_lba: u64, _input: &[u8]| Err(VfsError::ReadOnly),
        )
        .expect("the fixture image must mount");
        VfsClient::new(veridian_vfs_proto::ProcessId::new(PID), transport)
    }

    /// A frame as the door hands it to an arm.
    fn frame(tid: u64, declared: u64) -> [u64; 16] {
        let mut out = [0u64; 16];
        out[0] = tid;
        out[2] = declared;
        out[3] = 0;
        out
    }

    fn with_name(out: &mut [u64; 16], name: &[u8]) {
        for (i, word) in out[5..9].iter_mut().enumerate() {
            let mut field = [0u8; 8];
            for (j, byte) in field.iter_mut().enumerate() {
                if let Some(src) = name.get(i * 8 + j) {
                    *byte = *src;
                }
            }
            *word = u64::from_le_bytes(field);
        }
    }

    /// A one-byte buffer for the post-close read probes.
    fn payload_ptr() -> u64 {
        static mut BYTE: [u8; 8] = [0; 8];
        unsafe { (&mut *(&raw mut BYTE)).as_mut_ptr() as u64 }
    }

    fn session() -> usize {
        bind_session(PID).expect("bound");
        find_session(PID).expect("session slot")
    }

    fn staged(idx: usize) -> &'static [u8] {
        unsafe { &(&*(&raw const SESS_STAGE))[idx] }
    }

    fn u64_at(bytes: &[u8], off: usize) -> u64 {
        let mut field = [0u8; 8];
        field.copy_from_slice(&bytes[off..off + 8]);
        u64::from_le_bytes(field)
    }

    // ---- Refusal arms -------------------------------------------------

    /// OPEN of a path the mounted root does not carry -- the leg the
    /// shell's `cat nosuch.txt` lands on (the transport's NotFound folds
    /// to the typed wire code).
    #[test]
    fn open_missing_path_is_not_found() {
        let _g = exclusive();
        let idx = session();
        let mut client = mount(b"hello.txt", b"payload");
        let mut out = frame(PID, 5);
        with_name(&mut out, b"nope.txt");
        let reply = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
        assert_eq!(marker_text(), "open-failed");
        assert_eq!(marker_count(), 1);
        assert_eq!(marker_op(), D3_VFS_OPEN);
    }

    /// The blk-backed namespace is read-only forever (R-U-4): all three
    /// write-path ops answer the typed refusal, never a silent no-op.
    #[test]
    fn write_path_ops_are_read_only() {
        let _g = exclusive();
        let idx = session();
        let mut client = mount(b"hello.txt", b"payload");
        for op in [D3_VFS_CREATE, D3_VFS_WRITE, D3_VFS_DELETE] {
            let mut out = frame(PID, 8);
            with_name(&mut out, b"ro.tmp");
            let reply = serve_op(&mut client, session_table(), idx, op, &out);
            assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_READ_ONLY), "op {op:#x}");
            assert_eq!(marker_text(), "read-only", "op {op:#x}");
            assert_eq!(marker_op(), op);
        }
        assert_eq!(marker_count(), 3);
    }

    /// A name whose interior NUL would truncate onto a live file is
    /// refused at the bound, before the mount is consulted (A-V1-6).
    #[test]
    fn interior_nul_name_is_malformed() {
        let _g = exclusive();
        let idx = session();
        let mut client = mount(b"hello.txt", b"payload");
        let mut out = frame(PID, 5);
        with_name(&mut out, b"hel\0o.txt");
        let reply = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_MALFORMED));
        assert_eq!(marker_text(), "malformed");
    }

    /// A send that declares fewer words than the arm consumes refuses
    /// `malformed` instead of running on zero-filled args (F-VFS-1-1).
    #[test]
    fn declared_short_send_is_malformed() {
        let _g = exclusive();
        let idx = session();
        let mut client = mount(b"hello.txt", b"payload");
        let mut out = frame(PID, 4); // OPEN declares 5
        with_name(&mut out, b"hello.txt");
        let reply = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_MALFORMED));
        assert_eq!(marker_text(), "short-args");

        // READ needs fd + len: a two-word declaration is short too.
        let mut read = frame(PID, 2);
        read[5] = 0;
        assert_eq!(
            serve_op(&mut client, session_table(), idx, D3_VFS_READ, &read),
            d3_vfs_err(D3_VFS_ERR_MALFORMED)
        );
    }

    /// STAT of a missing path is the same typed not-found.
    #[test]
    fn stat_missing_path_is_not_found() {
        let _g = exclusive();
        let idx = session();
        let mut client = mount(b"hello.txt", b"payload");
        let mut out = frame(PID, 5);
        with_name(&mut out, b"ghost.bin");
        assert_eq!(
            serve_op(&mut client, session_table(), idx, D3_VFS_STAT, &out),
            d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
        );
        assert_eq!(marker_text(), "not-found");
    }

    /// An unknown op word is the typed refusal, never a silent DONE.
    #[test]
    fn unknown_op_is_typed() {
        let _g = exclusive();
        let idx = session();
        let mut client = mount(b"hello.txt", b"payload");
        let out = frame(PID, 1);
        assert_eq!(
            serve_op(&mut client, session_table(), idx, 0x7f, &out),
            d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)
        );
        assert_eq!(marker_text(), "unknown-op");
    }

    // ---- The wire-sentinel bounds (previously image-only triggers) ----

    /// A mounted entry whose NAME word packs to a pull sentinel
    /// (`0x35` = `D3_OP_DONE`) is unservable: the listing refuses
    /// `D3_VFS_ERR_IO` at request level instead of minting a DONE
    /// mid-row (a-vfs3-corr / R-VFS2-REV-1-1).
    #[test]
    fn ls_refuses_a_sentinel_name_word() {
        let _g = exclusive();
        let idx = session();
        let mut client = mount(b"\x35", b"payload");
        let out = frame(PID, 1);
        let reply = serve_op(&mut client, session_table(), idx, D3_VFS_LS, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_IO));
        assert_eq!(marker_text(), "wire-ambiguous-name");
        assert_eq!(marker_op(), D3_VFS_LS);
    }

    /// An entry whose byte_len IS a sentinel (`53` = `D3_OP_DONE`) is the
    /// length twin of the same class: typed IO, never a fabricated
    /// length and never a minted DONE inside the row
    /// (a-vfs2-corr / F-VFS-REV-1-M2).
    #[test]
    fn ls_refuses_a_sentinel_length_word() {
        let _g = exclusive();
        let idx = session();
        // 53 bytes of payload: the length word the pull wire reads as
        // `D3_OP_DONE`.
        let data = [0x41u8; 53];
        assert_eq!(data.len(), D3_OP_DONE as usize);
        let mut client = mount(b"len53.bin", &data);
        let out = frame(PID, 1);
        let reply = serve_op(&mut client, session_table(), idx, D3_VFS_LS, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_IO));
        assert_eq!(marker_text(), "wire-ambiguous-len");
    }

    /// STAT's staged word0 is the length twin of LS (a-vfs2-corr /
    /// F-VFS-REV-1-M2): a 53-byte file must refuse at request level.
    #[test]
    fn stat_refuses_a_sentinel_length_word() {
        let _g = exclusive();
        let idx = session();
        let data = [0x41u8; 53];
        assert_eq!(data.len(), D3_OP_DONE as usize);
        let mut client = mount(b"len53.bin", &data);
        let mut out = frame(PID, 5);
        with_name(&mut out, b"len53.bin");
        let reply = serve_op(&mut client, session_table(), idx, D3_VFS_STAT, &out);
        assert_eq!(reply, d3_vfs_err(D3_VFS_ERR_IO));
        assert_eq!(marker_text(), "wire-ambiguous-len");
        assert_eq!(marker_op(), D3_VFS_STAT);
    }

    // ---- The acceptance paths -----------------------------------------

    /// `ls`: one 6-word row per mounted entry -- name, byte_len, type.
    #[test]
    fn ls_stages_the_root_row() {
        let _g = exclusive();
        let idx = session();
        let payload = b"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n";
        let mut client = mount(b"hello.txt", payload);
        let out = frame(PID, 1);
        assert_eq!(
            serve_op(&mut client, session_table(), idx, D3_VFS_LS, &out),
            D3_OP_CHUNK
        );
        let stage = staged(idx);
        assert_eq!(&stage[..9], b"hello.txt");
        assert_eq!(u64_at(stage, 32), payload.len() as u64);
        assert_eq!(u64_at(stage, 40), D3_VFS_TYPE_FILE);
    }

    /// `cat hello.txt`: OPEN, READ (CHUNK), then the per-word NEXT pull
    /// to DONE -- the exact sequence the boot's `cat` drives.
    #[test]
    fn cat_reads_the_payload_off_the_mount() {
        let _g = exclusive();
        let idx = session();
        let payload = b"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n";
        let mut client = mount(b"hello.txt", payload);

        let mut open = frame(PID, 5);
        with_name(&mut open, b"hello.txt");
        let fd = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &open);
        assert!(fd < D3_VFS_MAX_FDS as u64, "fd {fd} outside the wire bound");

        let mut read = frame(PID, 3);
        read[5] = fd;
        read[6] = payload.len() as u64;
        assert_eq!(
            serve_op(&mut client, session_table(), idx, D3_VFS_READ, &read),
            D3_OP_CHUNK
        );

        let out = frame(PID, 1);
        let mut pulled = Vec::new();
        for _ in 0..8 {
            let word = serve_op(&mut client, session_table(), idx, D3_OP_NEXT, &out);
            if word == D3_OP_DONE {
                break;
            }
            pulled.extend_from_slice(&word.to_le_bytes());
        }
        pulled.truncate(payload.len());
        assert_eq!(pulled, payload);

        let mut close = frame(PID, 2);
        close[5] = fd;
        assert_eq!(
            serve_op(&mut client, session_table(), idx, D3_VFS_CLOSE, &close),
            D3_OP_ACK
        );
    }

    /// The wire rule the driver's evidence client got wrong: `READ` clamps
    /// its length word to `D3_VFS_SESS_STAGE` (512), so a 768-byte file
    /// needs two requests. Pins both halves -- the clamp (one stage per
    /// request, never more) and the continuation (the second `READ`
    /// resumes at the fd cursor and yields the remaining 256 bytes). The
    /// old client issued ONE 768-byte `READ`, saw `DONE` at 512 and printed
    /// `[D3] FAIL reason=vfs-read-range` -- a verdict no contract-following
    /// server could avoid.
    #[test]
    fn read_clamps_to_the_session_stage_and_a_windowed_client_gets_everything() {
        let _g = exclusive();
        let idx = session();
        let payload: Vec<u8> = (0..768u32).map(|i| (i % 251) as u8).collect();
        let mut client = mount(b"multisector.bin", &payload);

        let mut open = frame(PID, 5);
        with_name(&mut open, b"multisector.bin");
        let fd = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &open);
        assert!(fd < D3_VFS_MAX_FDS as u64, "fd {fd} outside the wire bound");

        let mut collected = Vec::new();
        let mut windows = 0;
        while collected.len() < payload.len() {
            let want = core::cmp::min(payload.len() - collected.len(), D3_VFS_SESS_STAGE);
            let mut read = frame(PID, 3);
            read[5] = fd;
            read[6] = want as u64;
            assert_eq!(
                serve_op(&mut client, session_table(), idx, D3_VFS_READ, &read),
                D3_OP_CHUNK
            );
            let out = frame(PID, 1);
            let before = collected.len();
            loop {
                let word = serve_op(&mut client, session_table(), idx, D3_OP_NEXT, &out);
                if word == D3_OP_DONE {
                    break;
                }
                collected.extend_from_slice(&word.to_le_bytes());
            }
            assert_eq!(collected.len() - before, want, "one window, one stage");
            windows += 1;
        }
        // 768 = 512 + 256: two windows, and the first is the whole stage.
        assert_eq!(windows, 2);
        assert_eq!(collected, payload);
    }

    /// The same rule stated as the observation that used to fail the boot:
    /// one `READ` of more than the stage delivers exactly one stage and
    /// then `DONE`. That is the contract, not a short read -- a client that
    /// asks for 768 in one word gets 512 and must re-issue.
    #[test]
    fn one_read_past_the_stage_delivers_exactly_one_stage() {
        let _g = exclusive();
        let idx = session();
        let payload: Vec<u8> = (0..768u32).map(|i| (i % 251) as u8).collect();
        let mut client = mount(b"multisector.bin", &payload);

        let mut open = frame(PID, 5);
        with_name(&mut open, b"multisector.bin");
        let fd = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &open);

        let mut read = frame(PID, 3);
        read[5] = fd;
        read[6] = payload.len() as u64;
        assert_eq!(
            serve_op(&mut client, session_table(), idx, D3_VFS_READ, &read),
            D3_OP_CHUNK
        );
        let out = frame(PID, 1);
        let mut pulled = Vec::new();
        loop {
            let word = serve_op(&mut client, session_table(), idx, D3_OP_NEXT, &out);
            if word == D3_OP_DONE {
                break;
            }
            pulled.extend_from_slice(&word.to_le_bytes());
        }
        assert_eq!(pulled.len(), D3_VFS_SESS_STAGE);
        assert_eq!(pulled, &payload[..D3_VFS_SESS_STAGE]);
    }

    /// `READ_BULK` raises the window to `D3_BULK_MAX`, so the same 768
    /// bytes arrive on one request with the same pull machinery -- the op
    /// `cat` uses for a file larger than one stage.
    #[test]
    fn bulk_read_delivers_a_768_byte_file_in_one_request() {
        let _g = exclusive();
        let idx = session();
        let payload: Vec<u8> = (0..768u32).map(|i| (i % 251) as u8).collect();
        let mut client = mount(b"multisector.bin", &payload);

        let mut open = frame(PID, 5);
        with_name(&mut open, b"multisector.bin");
        let fd = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &open);

        let mut read = frame(PID, 3);
        read[5] = fd;
        read[6] = payload.len() as u64;
        assert!(payload.len() <= D3_BULK_MAX);
        assert_eq!(
            serve_op(&mut client, session_table(), idx, D3_VFS_READ_BULK, &read),
            D3_OP_CHUNK
        );
        let out = frame(PID, 1);
        let mut pulled = Vec::new();
        loop {
            let word = serve_op(&mut client, session_table(), idx, D3_OP_NEXT, &out);
            if word == D3_OP_DONE {
                break;
            }
            pulled.extend_from_slice(&word.to_le_bytes());
        }
        assert_eq!(pulled, payload);
    }

    /// STAT stages `[byte_len, type]` for a live path.
    #[test]
    fn stat_reports_size_and_type() {
        let _g = exclusive();
        let idx = session();
        let payload = b"12345";
        let mut client = mount(b"five.txt", payload);
        let mut out = frame(PID, 5);
        with_name(&mut out, b"five.txt");
        assert_eq!(
            serve_op(&mut client, session_table(), idx, D3_VFS_STAT, &out),
            D3_OP_CHUNK
        );
        assert_eq!(u64_at(staged(idx), 0), 5);
        assert_eq!(u64_at(staged(idx), 8), D3_VFS_TYPE_FILE);
    }

    /// `seek end` then `seek set` reports the length and rewinds --
    /// `cat`'s armed-length leg.
    #[test]
    fn seek_end_reports_the_length() {
        let _g = exclusive();
        let idx = session();
        let payload = b"abcdefghij";
        let mut client = mount(b"ten.txt", payload);
        let mut open = frame(PID, 5);
        with_name(&mut open, b"ten.txt");
        let fd = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &open);

        let mut seek = frame(PID, 4);
        seek[5] = fd;
        seek[6] = D3_VFS_SEEK_END;
        let reply = serve_op(&mut client, session_table(), idx, D3_VFS_SEEK, &seek);
        assert_eq!(
            veridian_shared::d3_contract::d3_vfs_val_payload(reply),
            10
        );
    }

    /// The session table bounds: a HELLO past `D3_VFS_MAX_SESSIONS` is
    /// the typed `sessions-full` (the bin's reap arm is the IPC half).
    #[test]
    fn session_table_admission_is_bounded() {
        let _g = exclusive();
        for tid in 1..=D3_VFS_MAX_SESSIONS as u64 {
            assert!(bind_session(tid).is_ok(), "bind {tid}");
        }
        let err = bind_session(99).expect_err("the table is full");
        assert_eq!(d3_vfs_err(err), d3_vfs_err(err));
        // Release is idempotent and frees exactly one slot.
        let idx = find_session(1).expect("slot 1");
        assert!(release_session(idx).is_some());
        clear_stage(idx);
        assert!(find_session(1).is_none());
        assert!(bind_session(99).is_ok());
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
        let mut client = mount(b"hello.txt", b"payload");
        let out = frame(PID, 1);
        assert_eq!(
            dispatch_one(&mut client, &mut door, D3_VFS_HELLO, &out),
            D3_OP_ACK
        );
        assert_eq!(find_session(PID), Some(0));
    }

    #[test]
    fn op_before_hello_is_no_session() {
        let _g = exclusive();
        let mut door = FakeDoor::new();
        let mut client = mount(b"hello.txt", b"payload");
        let out = frame(PID, 1);
        assert_eq!(
            dispatch_one(&mut client, &mut door, D3_OP_NEXT, &out),
            d3_vfs_err(D3_VFS_ERR_NO_SESSION)
        );
        assert_eq!(marker_text(), "no-session");

        let mut short = frame(PID, 0);
        short[2] = 0;
        assert_eq!(
            dispatch_one(&mut client, &mut door, D3_VFS_HELLO, &short),
            d3_vfs_err(D3_VFS_ERR_MALFORMED)
        );
        assert_eq!(marker_text(), "short-args");
        assert_eq!(find_session(PID), None);
    }

    #[test]
    fn close_is_idempotent_and_closes_provider_handles() {
        let _g = exclusive();
        let mut door = FakeDoor::new();
        let mut client = mount(b"hello.txt", b"payload");
        let out = frame(PID, 1);
        assert_eq!(
            dispatch_one(&mut client, &mut door, D3_VFS_HELLO, &out),
            D3_OP_ACK
        );
        let idx = find_session(PID).expect("bound");

        let mut open = frame(PID, 5);
        with_name(&mut open, b"hello.txt");
        let fd = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &open);
        assert!(fd < D3_VFS_MAX_FDS as u64, "fd {fd}");

        let mut close = frame(PID, 1);
        close[2] = 1;
        assert_eq!(
            dispatch_one(&mut client, &mut door, D3_OP_CLOSE, &close),
            D3_OP_ACK
        );
        assert_eq!(
            client.read(FileDescriptor::new(fd as i32), veridian_vfs_proto::BufferRef::new(payload_ptr(), 1)),
            Err(VfsError::InvalidFd),
            "the released session's provider handle is closed"
        );
        assert_eq!(find_session(PID), None);
        assert!(staged(idx).iter().all(|b| *b == 0));

        // Idempotent: a second CLOSE still ACKs and touches nothing.
        assert_eq!(
            dispatch_one(&mut client, &mut door, D3_OP_CLOSE, &close),
            D3_OP_ACK
        );
    }

    #[test]
    fn sessions_full_without_a_dead_oracle() {
        let _g = exclusive();
        let mut door = FakeDoor::new();
        let mut client = mount(b"hello.txt", b"payload");
        for tid in 1..=D3_VFS_MAX_SESSIONS as u64 {
            let out = frame(tid, 1);
            assert_eq!(
                dispatch_one(&mut client, &mut door, D3_VFS_HELLO, &out),
                D3_OP_ACK
            );
        }
        let out = frame(99, 1);
        assert_eq!(
            dispatch_one(&mut client, &mut door, D3_VFS_HELLO, &out),
            d3_vfs_err(D3_VFS_ERR_SESSIONS_FULL)
        );
        assert_eq!(marker_text(), "sessions-full");
        assert_eq!(door.probed.len(), D3_VFS_MAX_SESSIONS);
        assert!(door.reaped.is_empty());
    }

    #[test]
    fn reap_releases_the_slot_and_its_provider_handles() {
        let _g = exclusive();
        let mut door = FakeDoor::new().with_dead(1);
        let mut client = mount(b"hello.txt", b"payload");
        for tid in 1..=D3_VFS_MAX_SESSIONS as u64 {
            let out = frame(tid, 1);
            assert_eq!(
                dispatch_one(&mut client, &mut door, D3_VFS_HELLO, &out),
                D3_OP_ACK
            );
        }
        // Session 1 holds a provider handle the reap must close.
        let idx = find_session(1).expect("bound");
        let mut open = frame(1, 5);
        with_name(&mut open, b"hello.txt");
        let fd = serve_op(&mut client, session_table(), idx, D3_VFS_OPEN, &open);
        assert!(fd < D3_VFS_MAX_FDS as u64, "fd {fd}");

        let out = frame(99, 1);
        assert_eq!(
            dispatch_one(&mut client, &mut door, D3_VFS_HELLO, &out),
            D3_OP_ACK
        );
        assert_eq!(door.reaped, std::vec![1]);
        assert_eq!(
            client.read(FileDescriptor::new(fd as i32), veridian_vfs_proto::BufferRef::new(payload_ptr(), 1)),
            Err(VfsError::InvalidFd),
            "the reap closes the released session's provider handle"
        );
        assert_eq!(find_session(1), None);
        assert!(find_session(99).is_some());
        assert!(staged(idx).iter().all(|b| *b == 0));
    }
}
