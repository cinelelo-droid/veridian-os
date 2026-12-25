//! `blkfs_svc` -- serve-side D3_VFS arms of the persistent `disk:` provider.
//!
//! Mesma superficie de fio que `tmpfs_core` (HELLO/CLOSE por sessao, OPEN,
//! CREATE, READ, READ_BULK, WRITE <=40 B, CLOSE, LS, STAT, SEEK, DELETE),
//! mas o armazenamento e `blkfs_core::BlkFs` sobre setores de disco
//! (ordem de escrita dados -> superblock, ver blkfs-core). Sem ATTR
//! (exec bit nao existe no formato D2): `unknown-op`.
//!
//! O binario instala os ganchos de setor (perna D3/blk) com [`install_disk`]
//! e monta/formata com [`mount_or_format`]; os testes instalam um disco RAM.
#![cfg_attr(not(test), no_std)]

use blkfs_core::{BlkFs, BlockDev, FsError, NAME_MAX, SECTOR};
use veridian_shared::d3_contract::{
    d3_tag_pack, d3_vfs_err, d3_vfs_val, d3_wire_name_ok, D3_BULK_MAX, D3_OP_ACK, D3_OP_CHUNK,
    D3_OP_DONE, D3_OP_CLOSE, D3_OP_ERR, D3_OP_NEXT, D3_OP_NEXT_TAGGED, D3_TAG_BYTES, D3_VFS_CLOSE, D3_VFS_CREATE, D3_VFS_DELETE,
    D3_VFS_DIRENT_WORDS, D3_VFS_ERR_BAD_HANDLE, D3_VFS_ERR_FILE_TOO_LARGE, D3_VFS_ERR_IO,
    D3_VFS_ERR_MALFORMED, D3_VFS_ERR_NOT_FOUND, D3_VFS_ERR_NO_SESSION, D3_VFS_ERR_TOO_MANY_FDS,
    D3_VFS_ERR_TOO_MANY_FILES, D3_VFS_ERR_UNKNOWN_OP, D3_VFS_HELLO, D3_VFS_LS, D3_VFS_MAX_FDS,
    D3_VFS_MAX_SESSIONS, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_READ_BULK, D3_VFS_SEEK,
    D3_VFS_SEEK_CUR, D3_VFS_SEEK_END, D3_VFS_SEEK_SET, D3_VFS_SESS_STAGE, D3_VFS_STAT,
    D3_VFS_TYPE_FILE, D3_VFS_WRITE, D3_VFS_WRITE_DATA_WORDS,
};
use veridian_shared::d3_session::D3SessionTable;
use veridian_shared::syscall_abi::is_lapse_word;

const fn d3_wire_len_ok(len: u64) -> bool {
    !(len == D3_OP_DONE || len == D3_OP_ERR || is_lapse_word(len))
}

/// Ficheiros maximos de uma regiao formatada agora (tabela de 2 setores).
/// orch5-exec: 8 -> 16 (programas no disco competem com ficheiros); a
/// extensao por ficheiro passa de 511,5 KiB a 255,5 KiB numa regiao de
/// 4 MiB. A geometria esta no superblock: discos antigos de 8 ficheiros
/// continuam a montar com a geometria deles.
pub const BLKFS_MAX_FILES: u32 = 16;
const WRITE_CAP: usize = D3_VFS_WRITE_DATA_WORDS * 8;

// ---- Ganchos de disco ---------------------------------------------------

pub type ReadHook = fn(lba: u32, buf: &mut [u8; SECTOR]) -> Result<(), ()>;
pub type WriteHook = fn(lba: u32, buf: &[u8; SECTOR]) -> Result<(), ()>;

struct Hooks { read: ReadHook, write: WriteHook, sectors: u32 }
fn no_read(_: u32, _: &mut [u8; SECTOR]) -> Result<(), ()> { Err(()) }
fn no_write(_: u32, _: &[u8; SECTOR]) -> Result<(), ()> { Err(()) }
static mut HOOKS: Hooks = Hooks { read: no_read, write: no_write, sectors: 0 };

/// Dispositivo de blocos formado pelos ganchos instalados.
pub struct HookDev;
impl BlockDev for HookDev {
    fn sector_count(&self) -> u32 { unsafe { (&*(&raw const HOOKS)).sectors } }
    fn read_sector(&mut self, lba: u32, buf: &mut [u8; SECTOR]) -> Result<(), ()> {
        let h = unsafe { (&*(&raw const HOOKS)).read };
        h(lba, buf)
    }
    fn write_sector(&mut self, lba: u32, buf: &[u8; SECTOR]) -> Result<(), ()> {
        let h = unsafe { (&*(&raw const HOOKS)).write };
        h(lba, buf)
    }
}

static mut FS: Option<BlkFs<HookDev>> = None;

/// Instala a regiao de disco (`sectors` setores, LBA relativo a regiao).
pub fn install_disk(read: ReadHook, write: WriteHook, sectors: u32) {
    unsafe {
        *(&raw mut HOOKS) = Hooks { read, write, sectors };
        *(&raw mut FS) = None;
    }
}

/// Monta; se a regiao nunca foi formatada (`NotFormatted`), formata e monta.
/// `Ok(true)` = formatou agora. Superblock corrompido => `Err` (falha fechado).
pub fn mount_or_format() -> Result<bool, FsError> {
    // Pre-teste barato (3 leituras): sem magic nos cabecalhos dos slots
    // (A no setor 0; B no setor 1 com tabela de 1 setor, no 2 com tabela de
    // 2) a regiao nunca foi formatada -> formata sem o varrimento de
    // geometrias do mount (cada leitura e ~80 IPC).
    let mut any_magic = false;
    let mut dev = HookDev;
    for s in 0..3u32 {
        let mut b = [0u8; SECTOR];
        dev.read_sector(s, &mut b).map_err(|_| FsError::Io)?;
        any_magic |= b[0..8] == blkfs_core::MAGIC;
    }
    if !any_magic {
        return match BlkFs::format(HookDev, BLKFS_MAX_FILES) {
            Ok(fs) => { unsafe { *(&raw mut FS) = Some(fs); } Ok(true) }
            Err((_, e)) => Err(e),
        };
    }
    let (fs, formatted) = match BlkFs::mount(HookDev) {
        Ok(fs) => (fs, false),
        Err((_, FsError::NotFormatted)) => match BlkFs::format(HookDev, BLKFS_MAX_FILES) {
            Ok(fs) => (fs, true),
            Err((_, e)) => return Err(e),
        },
        Err((_, e)) => return Err(e),
    };
    unsafe { *(&raw mut FS) = Some(fs); }
    Ok(formatted)
}

fn fs_get() -> Option<&'static mut BlkFs<HookDev>> {
    unsafe { (&mut *(&raw mut FS)).as_mut() }
}

/// Geometria para o banner: (max_files, bytes por ficheiro).
pub fn geometry() -> Option<(usize, u32)> {
    fs_get().map(|f| (f.max_files(), f.file_capacity()))
}

fn io_code(e: FsError) -> u64 {
    match e {
        FsError::NoSpace => D3_VFS_ERR_FILE_TOO_LARGE,
        FsError::TooManyFiles => D3_VFS_ERR_TOO_MANY_FILES,
        FsError::NotFound => D3_VFS_ERR_NOT_FOUND,
        FsError::NameTooLong | FsError::NameInvalid | FsError::BadOffset | FsError::Exists =>
            D3_VFS_ERR_MALFORMED,
        _ => D3_VFS_ERR_IO,
    }
}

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

/// Slot do ficheiro `name`, se existir.
fn file_index(name: &[u8]) -> Option<usize> {
    fs_get()?.lookup(name).ok().map(|i| i.slot)
}

/// Fd na sessao `idx` para o slot `f`; o fd da fio e o indice TFDS.
fn fd_alloc(sess: &mut D3SessionTable, idx: usize, f: usize) -> Result<u64, u64> {
    let generation = fs_get().and_then(|fs| fs.entry(f)).map(|(_, i)| i.fgen).unwrap_or(0);
    let tfds = unsafe { &mut *(&raw mut TFDS) };
    for h in 0..D3_VFS_MAX_FDS {
        if tfds[idx][h].is_none() {
            tfds[idx][h] = Some(TFd { file: f as u8, cursor: 0, generation });
            sess.add_fd(idx, h as u64 + 1)?;
            return Ok(h as u64);
        }
    }
    err_marker(D3_VFS_OPEN, "too-many-fds");
    Err(D3_VFS_ERR_TOO_MANY_FDS)
}

/// Gate de fd: a sessao detem-no E o ficheiro continua vivo com a mesma geracao.
fn fd_get(sess: &D3SessionTable, idx: usize, fd: u64) -> Option<TFd> {
    if fd >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, fd + 1) {
        return None;
    }
    let tfds = unsafe { &*(&raw const TFDS) };
    let tf = tfds[idx][fd as usize]?;
    let (_, info) = fs_get()?.entry(tf.file as usize)?;
    if info.fgen == tf.generation { Some(tf) } else { None }
}

/// (nome copiado, comprimento) do slot.
fn slot_name(f: usize) -> Option<([u8; NAME_MAX], usize, u32)> {
    let (n, info) = fs_get()?.entry(f)?;
    let mut buf = [0u8; NAME_MAX];
    buf[..n.len()].copy_from_slice(n);
    Some((buf, n.len(), info.len))
}

fn read_into_stage(idx: usize, tf: &TFd, want: usize) -> Result<u64, u64> {
    let Some((nm, nl, flen)) = slot_name(tf.file as usize) else { return Err(D3_VFS_ERR_BAD_HANDLE) };
    let avail = (flen as u64).saturating_sub(tf.cursor);
    let n = core::cmp::min(avail, want as u64) as usize;
    if n > 0 {
        let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
        let fs = fs_get().ok_or(D3_VFS_ERR_IO)?;
        let got = fs.read(&nm[..nl], tf.cursor as u32, &mut stages[idx][..n]).map_err(io_code)?;
        if got != n { return Err(D3_VFS_ERR_IO); }
    }
    Ok(n as u64)
}

fn advance(idx: usize, fd: u64, by: u64) {
    let tfds = unsafe { &mut *(&raw mut TFDS) };
    if let Some(t) = tfds[idx][fd as usize].as_mut() { t.cursor += by; }
}

pub fn serve_op(sess: &mut D3SessionTable, idx: usize, op: u64, out: &[u64; 16]) -> u64 {
    if op != D3_OP_NEXT && op != D3_OP_NEXT_TAGGED {
        sess.lapse_pull(idx);
    }
    if fs_get().is_none() {
        err_marker(op, "not-mounted");
        return d3_vfs_err(D3_VFS_ERR_IO);
    }
    match op {
        D3_OP_NEXT | D3_OP_NEXT_TAGGED if out[2] < 1 => short_args(op),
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
        D3_OP_NEXT => {
            let stages = unsafe { &*(&raw const SESS_STAGE) };
            match sess.pull_next(idx) {
                Some((off, len)) => {
                    let mut b = [0u8; 8];
                    let take = ((len - off).min(8)) as usize;
                    b[..take].copy_from_slice(&stages[idx][off as usize..off as usize + take]);
                    u64::from_le_bytes(b)
                }
                None => D3_OP_DONE,
            }
        }
        D3_OP_NEXT_TAGGED => {
            let stages = unsafe { &*(&raw const SESS_STAGE) };
            match sess.pull_take(idx, D3_TAG_BYTES as u64) {
                Some((off, len)) => {
                    let take = (len - off).min(D3_TAG_BYTES as u64);
                    d3_tag_pack(&stages[idx][off as usize..(off + take) as usize])
                }
                None => D3_OP_DONE,
            }
        }
        D3_VFS_OPEN => {
            let name = name_from_words(&out[5..9]);
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match file_index(&name[..name_len(&name)]) {
                Some(f) => match fd_alloc(sess, idx, f) { Ok(h) => h, Err(code) => d3_vfs_err(code) },
                None => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        D3_VFS_CREATE => {
            let name = name_from_words(&out[5..9]);
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let nlen = name_len(&name);
            if nlen == 0 {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            if unsafe { &*(&raw const TFDS) }[idx].iter().all(Option::is_some) {
                err_marker(op, "too-many-fds");
                return d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS);
            }
            let fs = fs_get().unwrap();
            let r = match fs.lookup(&name[..nlen]) {
                Ok(_) => fs.truncate(&name[..nlen]),
                Err(FsError::NotFound) => fs.create(&name[..nlen]),
                Err(e) => Err(e),
            };
            match r {
                Ok(info) => match fd_alloc(sess, idx, info.slot) { Ok(h) => h, Err(code) => d3_vfs_err(code) },
                Err(e) => {
                    err_marker(op, match e {
                        FsError::TooManyFiles => "too-many-files",
                        FsError::NoSpace => "file-too-large",
                        FsError::Io => "device-io",
                        _ => "malformed",
                    });
                    d3_vfs_err(io_code(e))
                }
            }
        }
        D3_VFS_READ => {
            if out[6] == 0 {
                err_marker(op, "short-args");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let Some(tf) = fd_get(sess, idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let len = core::cmp::min(out[6] as usize, D3_VFS_SESS_STAGE);
            match read_into_stage(idx, &tf, len) {
                Ok(n) => {
                    advance(idx, out[5], n);
                    sess.arm_pull(idx, n);
                    D3_OP_CHUNK
                }
                Err(code) => { err_marker(op, "device-io"); d3_vfs_err(code) }
            }
        }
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
            match read_into_stage(idx, &tf, len) {
                Ok(n) => {
                    advance(idx, out[5], n);
                    sess.arm_pull(idx, n);
                    D3_OP_CHUNK
                }
                Err(code) => { err_marker(op, "device-io"); d3_vfs_err(code) }
            }
        }
        D3_VFS_WRITE => {
            let len = out[6];
            if len == 0 || len > WRITE_CAP as u64 {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let Some(tf) = fd_get(sess, idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let Some((nm, nl, flen)) = slot_name(tf.file as usize) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            if tf.cursor > flen as u64 {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            let fs = fs_get().unwrap();
            if tf.cursor + len > fs.file_capacity() as u64 {
                err_marker(op, "file-too-large");
                return d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE);
            }
            if !d3_wire_len_ok(core::cmp::max(flen as u64, tf.cursor + len)) {
                err_marker(op, "wire-ambiguous-len");
                return d3_vfs_err(D3_VFS_ERR_IO);
            }
            let mut data = [0u8; 40];
            for (i, word) in out[7..12].iter().enumerate() {
                data[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
            }
            match fs.write(&nm[..nl], tf.cursor as u32, &data[..len as usize]) {
                Ok(_) => {
                    advance(idx, out[5], len);
                    d3_vfs_val(D3_OP_ACK, len)
                }
                Err(e) => {
                    err_marker(op, if e == FsError::NoSpace { "file-too-large" } else { "device-io" });
                    d3_vfs_err(io_code(e))
                }
            }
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
            D3_OP_ACK
        }
        D3_VFS_LS => {
            let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
            let buf = &mut stages[idx];
            let fs = fs_get().unwrap();
            let mut wlen = 0usize;
            for slot in 0..fs.max_files() {
                let Some((name, info)) = fs.entry(slot) else { continue };
                let need = D3_VFS_DIRENT_WORDS * 8;
                if wlen + need > buf.len() { break; }
                if !d3_wire_len_ok(info.len as u64) {
                    err_marker(op, "wire-ambiguous-len");
                    return d3_vfs_err(D3_VFS_ERR_IO);
                }
                let mut nw = [0u8; 32];
                nw[..name.len()].copy_from_slice(name);
                buf[wlen..wlen + 32].copy_from_slice(&nw);
                buf[wlen + 32..wlen + 40].copy_from_slice(&(info.len as u64).to_le_bytes());
                buf[wlen + 40..wlen + 48].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                wlen += need;
            }
            sess.arm_pull(idx, wlen as u64);
            D3_OP_CHUNK
        }
        D3_VFS_STAT => {
            let name = name_from_words(&out[5..9]);
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match fs_get().unwrap().lookup(&name[..name_len(&name)]) {
                Ok(info) => {
                    if !d3_wire_len_ok(info.len as u64) {
                        err_marker(op, "wire-ambiguous-len");
                        return d3_vfs_err(D3_VFS_ERR_IO);
                    }
                    let stages = unsafe { &mut *(&raw mut SESS_STAGE) };
                    stages[idx][0..8].copy_from_slice(&(info.len as u64).to_le_bytes());
                    stages[idx][8..16].copy_from_slice(&D3_VFS_TYPE_FILE.to_le_bytes());
                    sess.arm_pull(idx, 16);
                    D3_OP_CHUNK
                }
                Err(_) => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
            }
        }
        D3_VFS_SEEK => {
            let Some(mut tf) = fd_get(sess, idx, out[5]) else {
                err_marker(op, "bad-handle");
                return d3_vfs_err(D3_VFS_ERR_BAD_HANDLE);
            };
            let flen = slot_name(tf.file as usize).map(|t| t.2).unwrap_or(0) as u64;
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
            if !d3_wire_name_ok(&name) {
                err_marker(op, "malformed");
                return d3_vfs_err(D3_VFS_ERR_MALFORMED);
            }
            match fs_get().unwrap().delete(&name[..name_len(&name)]) {
                Ok(()) => D3_OP_ACK,
                Err(FsError::NotFound) => {
                    err_marker(op, "not-found");
                    d3_vfs_err(D3_VFS_ERR_NOT_FOUND)
                }
                Err(e) => {
                    err_marker(op, "device-io");
                    d3_vfs_err(io_code(e))
                }
            }
        }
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
    /// Journal one reaped session (`[BLKFS] session reaped tid=`).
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


#[cfg(test)]
mod tests;
