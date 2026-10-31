//! The D2 persistent mount (ADR-0014, `kernel/docs/phase7/D2-PERSISTENT-FS.md`).
//!
//! Served only under the `d2-persist` feature on the DOMAIN arm: the
//! store below talks straight to the `blk` provider door with the
//! tagged ops (binary-safe reads, chunked writes, `FLUSH_DEV` — the
//! journal's device barrier — and `CAPACITY` for the mount geometry
//! check). The agent/mailbox arm never reaches this module: D2 is a
//! domain-arm contract (the runner boots it under DRIVER_DOMAINS).
//!
//! Wire conventions this server adds (all additive, ADR-0014):
//! - Path separator on the WIRE is `\` — the frozen wire-name
//!   validator forbids `/` and `:`; the server maps `\`↔`/` at the
//!   edge. Backend paths use `/`.
//! - `D2_FDS[sess][slot]` carries the backend's packed handle
//!   (`(ino, generation)`) — a stale token is refused by the backend's
//!   generation gate, never aliased.
//! - Writes stage per-handle (≤ 512 B) and commit as ONE journaled
//!   transaction at `D3_VFS_FLUSH`/CLOSE/read/seek — the explicit
//!   persistence points.
//! - Rights: the kernel-stamped badge class (`out[3]`) decides —
//!   badge 0 (boot class) is admin; a badged spawned program is rw
//!   (everything but the ATTR grant, the tmpfs-exec parity); a
//!   read-only mount refuses every mutation typed `read-only`.

use libveridian::syscalls::{print, yield_now};
use userland_rt::{call_words, recv_out, reply_one};
use veridian_d2fs::{BlockStore, D2Error, D2Fs, D2SeekWhence, MountOpts, SECTOR};
use veridian_shared::d3_contract as d3;
use veridian_shared::d3_contract::{
    d3_vfs_err, d3_vfs_val, d3_vfs_val_payload, d3_wire_name_ok, D3_BULK_MAX, D3_OP_CLOSE,
    D3_OP_NEXT, D3_MODE_FLUSH, D3_MODE_WRITABLE, D3_VFS_ATTR, D3_VFS_CLOSE, D3_VFS_CREATE,
    D3_VFS_DELETE, D3_VFS_ERR_BAD_HANDLE, D3_VFS_ERR_EXISTS, D3_VFS_ERR_IO,
    D3_VFS_ERR_IS_DIR, D3_VFS_ERR_MALFORMED, D3_VFS_ERR_NO_SESSION, D3_VFS_ERR_NO_SPACE,
    D3_VFS_ERR_NOT_FOUND, D3_VFS_ERR_PERMISSION, D3_VFS_ERR_READ_ONLY, D3_VFS_ERR_TOO_MANY_FDS,
    D3_VFS_ERR_UNKNOWN_OP, D3_VFS_FLUSH, D3_VFS_HELLO, D3_VFS_LS, D3_VFS_MKDIR, D3_VFS_OPEN,
    D3_VFS_READ, D3_VFS_READ_BULK, D3_VFS_READ_T, D3_VFS_RENAME_A, D3_VFS_RENAME_B,
    D3_VFS_SEEK, D3_VFS_SEEK_CUR, D3_VFS_SEEK_END, D3_VFS_SEEK_SET, D3_VFS_STAT,
    D3_VFS_TRUNCATE, D3_VFS_TYPE_DIR, D3_VFS_TYPE_FILE, D3_VFS_WRITE, D3_VFS_WRITE_BYTES,
};
use veridian_shared::d3_session::D3SessionTable;
use veridian_shared::d2_contract::{d3_tag_data, d3_tag_is_data, d3_tag_payload};

/// Pull timeout for provider legs: 0 = block on reply (the model-weight
/// precedent; a wedged provider is bounded by the runner's QEMU
/// timeout).
const PULL_TIMEOUT_US: u64 = 0;
const PROVIDER_RETRIES: u32 = 16;

// ── The provider store ───────────────────────────────────────────────────

struct ProviderStore {
    ep: u64,
}

impl ProviderStore {
    fn tagged_read(&mut self, lba: u64, count: u64, buf: &mut [u8]) -> bool {
        // The provider streams exactly count*512 bytes; the caller's
        // buffer must match (class3-corr F-C3C-2: the checked mul
        // precedes the length agreement).
        let Some(stream) = (count as usize).checked_mul(512) else {
            return false;
        };
        if buf.len() != stream {
            return false;
        }
        for _ in 0..PROVIDER_RETRIES {
            let first = call_words(self.ep, &[d3::D3_OP_LOAD_TAGGED, lba, count, 0, 0, 0, 0, 0]);
            if first != d3::D3_OP_CHUNK {
                yield_now();
                continue;
            }
            let mut off = 0usize;
            let mut complete = true;
            while off < stream {
                let w = userland_rt::call_words_deadline(
                    self.ep,
                    &[d3::D3_OP_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0],
                    PULL_TIMEOUT_US,
                );
                if d3_tag_is_data(w) {
                    let group = d3_tag_payload(w);
                    let take = core::cmp::min(7, stream - off);
                    if take == 7 {
                        buf[off..off + 7].copy_from_slice(&group);
                    } else {
                        // Zero-padded tail group: only the bytes inside
                        // the stream are real.
                        buf[off..off + take].copy_from_slice(&group[..take]);
                    }
                    off += 7;
                } else {
                    // DONE/ERR/lapse before the stream filled: restart.
                    complete = false;
                    break;
                }
            }
            if !complete {
                yield_now();
                continue;
            }
            let term = userland_rt::call_words_deadline(
                self.ep,
                &[d3::D3_OP_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0],
                PULL_TIMEOUT_US,
            );
            if term == d3::D3_OP_DONE {
                return true;
            }
            yield_now();
        }
        false
    }

    fn chunked_write(&mut self, lba: u64, data: &[u8]) -> bool {
        if data.len() != 512 {
            return false;
        }
        let mut off = 0usize;
        while off < data.len() {
            let mut msg = [0u64; 8];
            msg[0] = d3::D3_OP_STORE_CHUNK;
            msg[1] = off as u64;
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let base = off + i * 8;
                let mut word_bytes = [0u8; 8];
                let take = data.len().saturating_sub(base).min(8);
                word_bytes[..take].copy_from_slice(&data[base..base + take]);
                msg[2 + i] = u64::from_le_bytes(word_bytes);
            }
            let mut acked = false;
            for _ in 0..PROVIDER_RETRIES {
                if call_words(self.ep, &msg) == d3::D3_OP_ACK {
                    acked = true;
                    break;
                }
                yield_now();
            }
            if !acked {
                return false;
            }
            off += d3::D3_CHUNK_BYTES;
        }
        for _ in 0..PROVIDER_RETRIES {
            if call_words(
                self.ep,
                &[d3::D3_OP_STORE_RANGE, lba, 1, 0, 0, 0, 0, 0],
            ) == d3::D3_OP_DONE
            {
                return true;
            }
            yield_now();
        }
        false
    }
}

impl BlockStore for ProviderStore {
    fn read_block(&mut self, lba: u64, out: &mut [u8; SECTOR]) -> Result<(), D2Error> {
        if self.tagged_read(lba, 1, out) {
            Ok(())
        } else {
            Err(D2Error::Io)
        }
    }
    fn write_block(&mut self, lba: u64, data: &[u8; SECTOR]) -> Result<(), D2Error> {
        if self.chunked_write(lba, data) {
            Ok(())
        } else {
            Err(D2Error::Io)
        }
    }
    fn flush(&mut self) -> Result<(), D2Error> {
        for _ in 0..PROVIDER_RETRIES {
            let reply = call_words(self.ep, &[d3::D3_OP_FLUSH_DEV, 0, 0, 0, 0, 0, 0, 0]);
            if reply == d3::D3_OP_DONE {
                return Ok(());
            }
            if reply == d3::D3_OP_ERR {
                return Err(D2Error::Io);
            }
            yield_now();
        }
        Err(D2Error::Io)
    }
    fn capacity_blocks(&self) -> u64 {
        // A &self query through a door call: the trait's query shape is
        // satisfied through the interior ep (single-threaded server).
        let store = ProviderStore { ep: self.ep };
        store.capacity_query()
    }
}

impl ProviderStore {
    fn capacity_query(&self) -> u64 {
        // BlockStore::capacity_blocks takes &self; route through a raw
        // call (the ep copy is a u64).
        for _ in 0..PROVIDER_RETRIES {
            let reply = call_words(self.ep, &[d3::D3_OP_CAPACITY, 0, 0, 0, 0, 0, 0, 0]);
            if reply & 0xffff_ffff == d3::D3_OP_ACK {
                return d3_vfs_val_payload(reply);
            }
            if reply & 0xffff_ffff == d3::D3_OP_ERR {
                return 0;
            }
            yield_now();
        }
        0
    }
}

// ── Mount + sniff ────────────────────────────────────────────────────────

/// The D2 mount: MODE gates (flush is REQUIRED — the journal's commit
/// point does not exist without a device barrier), CAPACITY feeds the
/// geometry validation, then the backend mounts (replay + scan).
pub fn mount(ep: u64) -> Option<()> {
    let mode = call_words(ep, &[d3::D3_OP_MODE, 0, 0, 0, 0, 0, 0, 0]);
    if mode & 0xffff_ffff != d3::D3_OP_ACK {
        print("[D2] FAIL reason=provider-mode\n");
        return None;
    }
    let bits = d3_vfs_val_payload(mode);
    if bits & D3_MODE_FLUSH == 0 {
        // Fail closed: without a negotiated FLUSH there is no commit
        // point — a D2 mount would be silently non-durable.
        print("[D2] FAIL reason=flush-not-negotiated\n");
        return None;
    }
    let writable = bits & D3_MODE_WRITABLE != 0;
    let store = ProviderStore { ep };
    let capacity = store.capacity_query();
    if capacity == 0 {
        print("[D2] FAIL reason=provider-capacity\n");
        return None;
    }
    match D2Fs::mount(ProviderStore { ep }, MountOpts { writable }) {
        Ok(fs) => {
            let sb = fs.geometry();
            if u64::from(sb.total_blocks) > capacity {
                print("[D2] FAIL reason=geometry-capacity\n");
                return None;
            }
            print("[D2] vfs mount ok fmt=VRD2FS writable=");
            print(if writable { "1" } else { "0" });
            print("\n");
            unsafe {
                *(&raw mut D2FS) = Some(fs);
            }
            Some(())
        }
        Err(D2Error::CorruptSuperblock) => {
            print("[D2] FAIL reason=corrupt-superblock\n");
            None
        }
        Err(D2Error::CorruptJournal) => {
            print("[D2] FAIL reason=corrupt-journal\n");
            None
        }
        Err(D2Error::CorruptMetadata) => {
            print("[D2] FAIL reason=corrupt-metadata\n");
            None
        }
        Err(D2Error::VersionUnsupported) => {
            print("[D2] FAIL reason=version-unsupported\n");
            None
        }
        Err(D2Error::GeometryMismatch) => {
            print("[D2] FAIL reason=geometry\n");
            None
        }
        Err(_) => {
            print("[D2] FAIL reason=io\n");
            None
        }
    }
}

// ── Serve state ──────────────────────────────────────────────────────────

static mut D2FS: Option<D2Fs<ProviderStore>> = None;
static mut SESS: D3SessionTable = D3SessionTable::new();
static mut SESS_STAGE: [[u8; D3_BULK_MAX]; 4] = [[0; D3_BULK_MAX]; 4];

/// One open fd per (session, slot): the wire fd is the slot index.
#[derive(Clone, Copy)]
struct D2OpenFd {
    /// The packed backend handle ((ino, generation)).
    handle: u64,
    /// Write staging (one contiguous run at the handle's cursor).
    stage_len: u16,
    stage_buf: [u8; 512],
}

impl D2OpenFd {
    const fn empty(handle: u64) -> Self {
        D2OpenFd {
            handle,
            stage_len: 0,
            stage_buf: [0; 512],
        }
    }
}

static mut D2_FDS: [[Option<D2OpenFd>; 8]; 4] = [[None; 8]; 4];

/// Per-session single-outstanding rename staging (lapses on any other
/// non-NEXT op — the incomplete-transfer recovery).
#[derive(Clone, Copy)]
struct RenameStage {
    req_id: u64,
    old_path: [u8; 32],
}
static mut D2_RENAME: [Option<RenameStage>; 4] = [None; 4];

fn fs() -> &'static mut D2Fs<ProviderStore> {
    unsafe { (&mut *(&raw mut D2FS)).as_mut().unwrap() }
}

fn err_marker(op: u64, reason: &str) {
    print("[D2] ERR op=");
    userland_rt::print_hex(op);
    print(" reason=");
    print(reason);
    print("\n");
}

fn short_args(op: u64) -> u64 {
    err_marker(op, "short-args");
    d3_vfs_err(D3_VFS_ERR_MALFORMED)
}

fn d2_err_code(err: D2Error) -> u64 {
    match err {
        D2Error::Io => D3_VFS_ERR_IO,
        D2Error::NoSpace | D2Error::DirFull | D2Error::TxTooLarge => D3_VFS_ERR_NO_SPACE,
        D2Error::NotFound | D2Error::NotDir => D3_VFS_ERR_NOT_FOUND,
        D2Error::IsDir => D3_VFS_ERR_IS_DIR,
        D2Error::Exists => D3_VFS_ERR_EXISTS,
        D2Error::StaleHandle => D3_VFS_ERR_BAD_HANDLE,
        D2Error::TooManyHandles => D3_VFS_ERR_TOO_MANY_FDS,
        D2Error::NameInvalid | D2Error::PathTooLong | D2Error::InvalidOffset
        | D2Error::RenameCycle => D3_VFS_ERR_MALFORMED,
        D2Error::ReadOnly => D3_VFS_ERR_READ_ONLY,
        D2Error::CorruptSuperblock
        | D2Error::CorruptMetadata
        | D2Error::CorruptJournal
        | D2Error::VersionUnsupported
        | D2Error::GeometryMismatch => D3_VFS_ERR_IO,
    }
}

/// Wire name (NUL-padded 32B, `\` separator) → backend path (`/`).
/// Interior-NUL and wire-invalid names refuse malformed.
fn wire_name_to_path(words: &[u64]) -> Result<[u8; 32], ()> {
    let mut name = [0u8; 32];
    for i in 0..4 {
        name[i * 8..i * 8 + 8].copy_from_slice(&words[i].to_le_bytes());
    }
    if !d3_wire_name_ok(&name) {
        return Err(());
    }
    let len = name.iter().position(|&b| b == 0).unwrap_or(32);
    if len == 0 {
        return Err(());
    }
    for b in name.iter_mut().take(len) {
        if *b == b'\\' {
            *b = b'/';
        }
    }
    Ok(name)
}

fn path_len(path: &[u8; 32]) -> usize {
    path.iter().position(|&b| b == 0).unwrap_or(32)
}

/// Backend path → wire name (inverse map, for LS rows).
fn path_to_wire_name(path: &[u8]) -> [u8; 32] {
    let mut name = [0u8; 32];
    let take = path.len().min(31);
    for (i, b) in path.iter().take(take).enumerate() {
        name[i] = if *b == b'/' { b'\\' } else { *b };
    }
    name
}

/// Commit a handle's staged bytes as ONE journal transaction.
fn flush_stage(idx: usize, slot: usize) -> Result<(), D2Error> {
    let table = unsafe { &mut *(&raw mut D2_FDS) };
    let Some(open) = table[idx][slot].as_mut() else {
        return Err(D2Error::StaleHandle);
    };
    if open.stage_len > 0 {
        let len = open.stage_len as usize;
        let handle = open.handle;
        let buf = open.stage_buf;
        fs().write(handle, &buf[..len])?;
        open.stage_len = 0;
    }
    Ok(())
}

fn lapse_rename(idx: usize) {
    unsafe {
        let table = &mut *(&raw mut D2_RENAME);
        table[idx] = None;
    }
}

/// Find the session's fd slot for wire fd `fdv` (0-based).
fn fd_slot(idx: usize, fdv: u64) -> Option<usize> {
    if fdv >= 8 {
        return None;
    }
    let table = unsafe { &*(&raw const D2_FDS) };
    table[idx][fdv as usize].is_some().then_some(fdv as usize)
}

fn alloc_fd_slot(idx: usize, handle: u64) -> Option<usize> {
    let table = unsafe { &mut *(&raw mut D2_FDS) };
    for (slot, entry) in table[idx].iter_mut().enumerate() {
        if entry.is_none() {
            *entry = Some(D2OpenFd::empty(handle));
            return Some(slot);
        }
    }
    None
}

// ── The serve loop ───────────────────────────────────────────────────────

pub fn serve(door: u64) -> ! {
    print("[VFS] serving (d2)\n");
    let mut out = [0u64; 16];
    let mut w0 = recv_out(door, &mut out, 0);
    loop {
        // m-U-1 parity: deposits never carry authority here; free them.
        if out[12] > 0 {
            let _ = libveridian::syscalls::cnode_revoke(out[13]);
            for i in 1..out[12].min(3) {
                let _ = libveridian::syscalls::cnode_revoke(out[13 + i as usize]);
            }
        }
        let tid = out[0];
        let badge = out[3];
        let sess = unsafe { &mut *(&raw mut SESS) };
        let reply = match w0 {
            D3_VFS_HELLO if out[2] < 1 => short_args(w0),
            D3_VFS_HELLO => match sess.bind(tid) {
                Ok(idx) => {
                    // A fresh bind clears any leftover fd/rename state
                    // for the slot (close hygiene for dead clients).
                    unsafe {
                        let table = &mut *(&raw mut D2_FDS);
                        table[idx] = [None; 8];
                        let renames = &mut *(&raw mut D2_RENAME);
                        renames[idx] = None;
                    }
                    let _ = idx;
                    d3::D3_OP_ACK
                }
                Err(code) => {
                    err_marker(w0, "sessions-full");
                    d3_vfs_err(code)
                }
            },
            D3_OP_CLOSE if out[2] < 1 => short_args(w0),
            D3_OP_CLOSE => {
                if let Some(idx) = sess.find(tid) {
                    // Commit-or-discard the session's staged writes —
                    // CLOSE is a persistence point (documented).
                    for slot in 0..8 {
                        let _ = flush_stage(idx, slot);
                        let table = unsafe { &mut *(&raw mut D2_FDS) };
                        if let Some(open) = table[idx][slot].take() {
                            let _ = fs().close(open.handle);
                        }
                    }
                    lapse_rename(idx);
                    unsafe {
                        let stages = &mut *(&raw mut SESS_STAGE);
                        stages[idx].fill(0);
                    }
                }
                d3::D3_OP_ACK
            }
            _ => match sess.find(tid) {
                None => {
                    err_marker(w0, "no-session");
                    d3_vfs_err(D3_VFS_ERR_NO_SESSION)
                }
                Some(idx) => serve_op(idx, badge, w0, &out),
            },
        };
        w0 = reply_one(door, reply, &mut out);
    }
}

fn serve_op(idx: usize, badge: u64, op: u64, out: &[u64; 16]) -> u64 {
    // Any non-pull op lapses the session's armed pull (and the staged
    // rename — the incomplete-transfer recovery).
    let pulls = op == d3::D3_OP_NEXT || op == d3::D3_OP_NEXT_TAGGED;
    if !pulls {
        unsafe {
            let sess = &mut *(&raw mut SESS);
            sess.lapse_pull(idx);
        }
        lapse_rename(idx);
    }
    // Rights classes (kernel-stamped badge — never client-asserted):
    // boot class (badge 0) = admin; spawned programs (badge != 0) = rw.
    let admin = badge == 0;
    match op {
        D3_OP_NEXT if out[2] < 1 => short_args(op),
        D3_VFS_OPEN if out[2] < 5 => short_args(op),
        D3_VFS_READ if out[2] < 3 => short_args(op),
        D3_VFS_READ_BULK if out[2] < 3 => short_args(op),
        D3_VFS_READ_T if out[2] < 3 => short_args(op),
        D3_VFS_CLOSE if out[2] < 2 => short_args(op),
        D3_VFS_LS if out[2] < 1 => short_args(op),
        D3_VFS_STAT if out[2] < 5 => short_args(op),
        D3_VFS_SEEK if out[2] < 4 => short_args(op),
        D3_VFS_CREATE if out[2] < 5 => short_args(op),
        D3_VFS_WRITE if out[2] < 8 => short_args(op),
        D3_VFS_DELETE if out[2] < 5 => short_args(op),
        D3_VFS_MKDIR if out[2] < 5 => short_args(op),
        D3_VFS_TRUNCATE if out[2] < 6 => short_args(op),
        D3_VFS_FLUSH if out[2] < 2 => short_args(op),
        D3_VFS_RENAME_A if out[2] < 6 => short_args(op),
        D3_VFS_RENAME_B if out[2] < 6 => short_args(op),
        D3_VFS_ATTR if out[2] < 7 => short_args(op),
        d3::D3_OP_NEXT => {
            let stages = unsafe { &*(&raw const SESS_STAGE) };
            match unsafe { (&mut *(&raw mut SESS)).pull_next(idx) } {
                Some((off, len)) => {
                    let mut b = [0u8; 8];
                    let take = ((len - off).min(8)) as usize;
                    b[..take].copy_from_slice(&stages[idx][off as usize..off as usize + take]);
                    u64::from_le_bytes(b)
                }
                None => d3::D3_OP_DONE,
            }
        }
        d3::D3_OP_NEXT_TAGGED => {
            let stages = unsafe { &*(&raw const SESS_STAGE) };
            match unsafe { (&mut *(&raw mut SESS)).pull_next_tagged(idx) } {
                Some((off, len)) => {
                    let mut group = [0u8; 7];
                    let take = ((len - off).min(7)) as usize;
                    group[..take]
                        .copy_from_slice(&stages[idx][off as usize..off as usize + take]);
                    d3_tag_data(group)
                }
                None => d3::D3_OP_DONE,
            }
        }
        D3_VFS_OPEN => {
            let Ok(path) = wire_name_to_path(&out[5..9]) else {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            };
            let writable = out.len() > 9 && out[9] == 1;
            match fs().open(&path[..path_len(&path)], writable) {
                Ok(handle) => match alloc_fd_slot(idx, handle.pack()) {
                    Some(slot) => {
                        let table = unsafe { &mut *(&raw mut D2_FDS) };
                        let _ = table;
                        slot as u64
                    }
                    None => {
                        let _ = fs().close(handle.pack());
                        err_marker(op, "too-many-fds");
                        d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS)
                    }
                },
                Err(e) => {
                    err_marker(op, "open-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_CREATE => {
            let Ok(path) = wire_name_to_path(&out[5..9]) else {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            };
            match fs().create(&path[..path_len(&path)]) {
                Ok(handle) => match alloc_fd_slot(idx, handle.pack()) {
                    Some(slot) => slot as u64,
                    None => {
                        let _ = fs().close(handle.pack());
                        err_marker(op, "too-many-fds");
                        d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS)
                    }
                },
                Err(e) => {
                    err_marker(op, "create-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_READ | D3_VFS_READ_BULK | D3_VFS_READ_T => {
            if out[6] == 0 {
                err_marker(op, "short-args");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let Some(slot) = fd_slot(idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            // Reads are persistence points: staged writes commit
            // first so the read sees them.
            if let Err(e) = flush_stage(idx, slot) {
                err_marker(op, "stage-commit");
                return d3_vfs_err(d2_err_code(e));
            }
            let handle = unsafe { (&*(&raw const D2_FDS))[idx][slot].as_ref().unwrap().handle };
            let len = match op {
                D3_VFS_READ => core::cmp::min(out[6] as usize, 512),
                _ => core::cmp::min(out[6] as usize, D3_BULK_MAX),
            };
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let stage = &mut stages[idx];
            match fs().read(handle, &mut stage[..len]) {
                Ok(bytes) => {
                    if op == D3_VFS_READ_T {
                        unsafe { (&mut *(&raw mut SESS)).arm_pull_tagged(idx, bytes as u64) };
                    } else {
                        unsafe { (&mut *(&raw mut SESS)).arm_pull(idx, bytes as u64) };
                    }
                    d3::D3_OP_CHUNK
                }
                Err(e) => {
                    err_marker(op, "read-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_WRITE => {
            let len = out[6];
            if len == 0 || len > D3_VFS_WRITE_BYTES as u64 {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let Some(slot) = fd_slot(idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let mut data = [0u8; 40];
            for (i, word) in out[7..12].iter().enumerate() {
                data[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
            let table = unsafe { &mut *(&raw mut D2_FDS) };
            let Some(open) = table[idx][slot].as_mut() else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            // Stage fills → commit (one journal transaction per 512 B
            // window) and continue staging the tail.
            if open.stage_len as usize + len as usize > 512 {
                let handle = open.handle;
                let len_now = open.stage_len as usize;
                let buf = open.stage_buf;
                match fs().write(handle, &buf[..len_now]) {
                    Ok(_) => open.stage_len = 0,
                    Err(e) => {
                        err_marker(op, "stage-commit");
                        return d3_vfs_err(d2_err_code(e));
                    }
                }
            }
            let Some(open) = table[idx][slot].as_mut() else {
                unreachable!()
            };
            let at = open.stage_len as usize;
            open.stage_buf[at..at + len as usize].copy_from_slice(&data[..len as usize]);
            open.stage_len += len as u16;
            d3_vfs_val(d3::D3_OP_ACK, len)
        }
        D3_VFS_FLUSH => {
            let Some(slot) = fd_slot(idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            match flush_stage(idx, slot).and_then(|_| fs().sync()) {
                Ok(()) => d3::D3_OP_ACK,
                Err(e) => {
                    err_marker(op, "flush-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_CLOSE => {
            let Some(slot) = fd_slot(idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let verdict = flush_stage(idx, slot);
            let table = unsafe { &mut *(&raw mut D2_FDS) };
            let open = table[idx][slot].take();
            if let Some(open) = open {
                let _ = fs().close(open.handle);
            }
            match verdict {
                Ok(()) => d3::D3_OP_ACK,
                Err(e) => {
                    err_marker(op, "close-commit");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_SEEK => {
            let Some(slot) = fd_slot(idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            // Seek is a persistence point for the stage (contiguous
            // writes only).
            if let Err(e) = flush_stage(idx, slot) {
                err_marker(op, "stage-commit");
                return d3_vfs_err(d2_err_code(e));
            }
            let whence = match out[6] {
                D3_VFS_SEEK_SET => D2SeekWhence::Set,
                D3_VFS_SEEK_CUR => D2SeekWhence::Cur,
                D3_VFS_SEEK_END => D2SeekWhence::End,
                _ => {
                    err_marker(op, "malformed");
                    return d3_vfs_err(D3_VFS_ERR_MALFORMED);
                }
            };
            let handle = unsafe { (&*(&raw const D2_FDS))[idx][slot].as_ref().unwrap().handle };
            match fs().seek(handle, out[7] as i64, whence) {
                Ok(new_off) => d3_vfs_val(d3::D3_OP_ACK, new_off),
                Err(e) => {
                    err_marker(op, "seek-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_DELETE => {
            let Ok(path) = wire_name_to_path(&out[5..9]) else {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            };
            match fs().unlink(&path[..path_len(&path)]) {
                Ok(()) => d3::D3_OP_ACK,
                Err(e) => {
                    err_marker(op, "unlink-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_MKDIR => {
            let Ok(path) = wire_name_to_path(&out[5..9]) else {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            };
            match fs().mkdir(&path[..path_len(&path)]) {
                Ok(()) => d3::D3_OP_ACK,
                Err(e) => {
                    err_marker(op, "mkdir-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_TRUNCATE => {
            let Ok(path) = wire_name_to_path(&out[5..9]) else {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            };
            match fs().truncate(&path[..path_len(&path)], out[9]) {
                Ok(()) => d3::D3_OP_ACK,
                Err(e) => {
                    err_marker(op, "truncate-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_RENAME_A => {
            let Ok(path) = wire_name_to_path(&out[6..10]) else {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            };
            unsafe {
                let slot = (&mut *(&raw mut D2_RENAME)).get_unchecked_mut(idx);
                *slot = Some(RenameStage {
                    req_id: out[5],
                    old_path: path,
                });
            }
            d3::D3_OP_ACK
        }
        D3_VFS_RENAME_B => {
            let Ok(new_path) = wire_name_to_path(&out[6..10]) else {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            };
            let staged = unsafe { (&mut *(&raw mut D2_RENAME)).get_unchecked_mut(idx).take() };
            match staged {
                Some(stage) if stage.req_id == out[5] => {
                    let old_len = path_len(&stage.old_path);
                    let new_len = path_len(&new_path);
                    match fs().rename(
                        &stage.old_path[..old_len],
                        &new_path[..new_len],
                    ) {
                        Ok(()) => d3::D3_OP_ACK,
                        Err(e) => {
                            err_marker(op, "rename-failed");
                            d3_vfs_err(d2_err_code(e))
                        }
                    }
                }
                _ => {
                    // Mismatched or missing request id — the typed
                    // incomplete-transfer refusal.
                    err_marker(op, "rename-req-id-mismatch");
                    d3_vfs_err(D3_VFS_ERR_MALFORMED)
                }
            }
        }
        D3_VFS_LS => {
            // `[op]` lists the root; `[op, name0..3]` that directory.
            let path: [u8; 32] = if out[2] >= 5 {
                match wire_name_to_path(&out[5..9]) {
                    Ok(p) => p,
                    Err(()) => {
                        err_marker(op, "malformed");
                        return d3_vfs_err(D3_VFS_ERR_MALFORMED);
                    }
                }
            } else {
                [0u8; 32]
            };
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let stage = &mut stages[idx];
            let mut rows = [veridian_d2fs::D2Dirent {
                name_len: 0,
                name: [0; 48],
                kind: 0,
                size: 0,
            }; 64];
            let list_path: &[u8] = if out[2] >= 5 {
                &path[..path_len(&path)]
            } else {
                b""
            };
            match fs().list(list_path, &mut rows) {
                Ok(count) => {
                    let mut wlen = 0usize;
                    let mut served = 0usize;
                    for row in rows.iter().take(count) {
                        if wlen + 48 > stage.len() {
                            break;
                        }
                        let mut nw = [0u8; 32];
                        let wire = path_to_wire_name(row.name());
                        let take = row.name().len().min(31);
                        nw[..take].copy_from_slice(&wire[..take]);
                        if !d3_wire_name_ok(&nw) {
                            err_marker(op, "wire-ambiguous-name");
                            return d3_vfs_err(D3_VFS_ERR_IO);
                        }
                        stage[wlen..wlen + 32].copy_from_slice(&nw);
                        stage[wlen + 32..wlen + 40]
                            .copy_from_slice(&row.size.to_le_bytes());
                        let ty = if row.kind == 2 {
                            D3_VFS_TYPE_DIR
                        } else {
                            D3_VFS_TYPE_FILE
                        };
                        stage[wlen + 40..wlen + 48].copy_from_slice(&ty.to_le_bytes());
                        wlen += 48;
                        served += 1;
                    }
                    let _ = served;
                    unsafe { (&mut *(&raw mut SESS)).arm_pull(idx, wlen as u64) };
                    d3::D3_OP_CHUNK
                }
                Err(e) => {
                    err_marker(op, "ls-failed");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_STAT => {
            let Ok(path) = wire_name_to_path(&out[5..9]) else {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            };
            match fs().stat(&path[..path_len(&path)]) {
                Ok((kind, size)) => {
                    let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
                    stages[idx][0..8].copy_from_slice(&size.to_le_bytes());
                    let ty = if kind == 2 {
                        D3_VFS_TYPE_DIR
                    } else {
                        D3_VFS_TYPE_FILE
                    };
                    stages[idx][8..16].copy_from_slice(&ty.to_le_bytes());
                    unsafe { (&mut *(&raw mut SESS)).arm_pull(idx, 16) };
                    d3::D3_OP_CHUNK
                }
                Err(e) => {
                    err_marker(op, "not-found");
                    d3_vfs_err(d2_err_code(e))
                }
            }
        }
        D3_VFS_ATTR => {
            // D2 v1 carries no attr surface: a query answers attrs=0;
            // a write is boot-class-only (the tmpfs-exec parity) and
            // still unsupported on this backend — typed, never silent.
            if out[9] != 0 || out[10] != 0 {
                if !admin {
                    err_marker(op, "permission");
                    return d3_vfs_err(D3_VFS_ERR_PERMISSION);
                }
                err_marker(op, "attrs-unsupported");
                return d3_vfs_err(D3_VFS_ERR_IO);
            }
            d3_vfs_val(d3::D3_OP_ACK, 0)
        }
        _ => {
            err_marker(op, "unknown-op");
            d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)
        }
    }
}
