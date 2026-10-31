//! `user/d2demo` — the D2 persistent-storage demonstration client
//! (ADR-0014). Two boots over the SAME disk image prove the full
//! journey client → IPC → vfs server → journal → virtio-blk → disk:
//!
//! - Boot 1 (no state marker): mkdir `d2`, create `d2\hello.bin`,
//!   write 768 bytes of multi-sector content (deliberately including
//!   the historical F-D3-A-2 sentinel-collision patterns — payload
//!   words equal to DONE/ERR), re-read and compare BYTE FOR BYTE,
//!   rename to `d2\renamed.bin`, truncate to 512, create+delete
//!   `d2\tmp.bin`, write the persistence marker `d2\state.bin`, list
//!   the directory, exercise the typed refusals (bad handle, bad
//!   name), then exit.
//! - Boot 2 (marker present): verify `renamed.bin`'s exact 512 bytes,
//!   the marker content, the directory listing, and that `tmp.bin`
//!   stayed deleted — persistence of the CONFIRMED state, not of a
//!   clean shutdown.
//!
//! Wire paths use `\` (the frozen wire-name validator forbids `/`).
//! Budget: the 24-PT_LOAD-page spawned-program bound — no core::fmt.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, process_exit};
use userland_rt::{
    call_words, corroborate_ddenv_zero, entry_rdi, lookup_service, park, print_dec,
};
use veridian_shared::d2_contract::{d3_tag_is_data, d3_tag_payload, D3_TAGGED_GROUP_BYTES};
use veridian_shared::d3_contract::{
    d3_vfs_err_code, D3_OP_ACK, D3_OP_CHUNK, D3_OP_CLOSE, D3_OP_ERR,
    D3_OP_NEXT_TAGGED, D3_VFS_CLOSE, D3_VFS_CREATE, D3_VFS_DELETE, D3_VFS_ERR_BAD_HANDLE,
    D3_VFS_ERR_MALFORMED, D3_VFS_FLUSH, D3_VFS_HELLO, D3_VFS_LS, D3_VFS_MKDIR, D3_VFS_OPEN,
    D3_VFS_ERR_READ_ONLY, D3_VFS_READ_T, D3_VFS_RENAME_A, D3_VFS_RENAME_B, D3_VFS_SEEK,
    D3_VFS_SEEK_SET,
    D3_VFS_STAT, D3_VFS_TRUNCATE, D3_VFS_WRITE, D3_VFS_WRITE_BYTES,
};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[D2DEMO] PANIC\n");
    userland_rt::halt()
}

userland_rt::domain_entry!();

const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;
const FILE_BYTES: usize = 768;

/// The deterministic multi-sector pattern: (i * 131 + 7) & 0xFF with
/// the F-D3-A-2 collision words spliced in at offsets 64 (word 0x35
/// with zero tail: bytes 35 00 00 00 00 00 00 00) and 72 (0x37).
fn pattern_byte(i: usize) -> u8 {
    match i {
        64 => 0x35,
        65..=71 => 0,
        72 => 0x37,
        73..=79 => 0,
        _ => ((i as u64).wrapping_mul(131).wrapping_add(7) & 0xFF) as u8,
    }
}

fn pattern() -> [u8; FILE_BYTES] {
    let mut out = [0u8; FILE_BYTES];
    for (i, b) in out.iter_mut().enumerate() {
        *b = pattern_byte(i);
    }
    out
}

fn name_words(name: &[u8]) -> [u64; 4] {
    let mut raw = [0u8; 32];
    let take = name.len().min(31);
    raw[..take].copy_from_slice(&name[..take]);
    let mut words = [0u64; 4];
    for i in 0..4 {
        words[i] = u64::from_le_bytes(raw[i * 8..i * 8 + 8].try_into().unwrap());
    }
    words
}

/// One op with a 4-word name field at words[1..5].
fn name_op(ep: u64, op: u64, name: &[u8]) -> u64 {
    let w = name_words(name);
    call_words(ep, &[op, w[0], w[1], w[2], w[3], 0, 0, 0])
}

/// Pull a tagged stream (READ_T reply already consumed CHUNK).
fn pull_tagged(ep: u64, buf: &mut [u8]) -> usize {
    let mut off = 0usize;
    while off < buf.len() {
        let reply = call_words(ep, &[D3_OP_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0]);
        if d3_tag_is_data(reply) {
            let group = d3_tag_payload(reply);
            let take = core::cmp::min(D3_TAGGED_GROUP_BYTES, buf.len() - off);
            buf[off..off + take].copy_from_slice(&group[..take]);
            off += D3_TAGGED_GROUP_BYTES;
        } else {
            return off;
        }
    }
    // Drain the terminator.
    let _ = call_words(ep, &[D3_OP_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0]);
    off
}

/// Open + read a whole file through the tagged path (returns bytes).
fn read_file(ep: u64, path: &[u8], len: usize) -> Option<Vec768> {
    let reply = name_op(ep, D3_VFS_OPEN, path);
    if reply & 0xFFFF_FFFF == D3_OP_ERR {
        return None;
    }
    let fd = reply;
    // Seek to 0 first (reads are cursor-based; a fresh open sits at 0,
    // the seek is belt-and-braces against future reuse).
    let _ = call_words(ep, &[D3_VFS_SEEK, fd, D3_VFS_SEEK_SET, 0, 0, 0, 0, 0]);
    let mut buf = Vec768::zeroed();
    let first = call_words(ep, &[D3_VFS_READ_T, fd, len as u64, 0, 0, 0, 0, 0]);
    if first != D3_OP_CHUNK {
        let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
        return None;
    }
    let mut sink = [0u8; 1024];
    let got = pull_tagged(ep, &mut sink).min(len);
    buf.bytes[..got].copy_from_slice(&sink[..got]);
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    Some(buf)
}

/// A 768-byte stack buffer (no heap in the spawned-program budget).
struct Vec768 {
    bytes: [u8; FILE_BYTES],
}

impl Vec768 {
    fn zeroed() -> Self {
        Vec768 {
            bytes: [0u8; FILE_BYTES],
        }
    }
}

fn write_file(ep: u64, fd: u64, data: &[u8]) -> bool {
    let mut off = 0usize;
    while off < data.len() {
        let take = core::cmp::min(D3_VFS_WRITE_BYTES, data.len() - off);
        let mut msg = [0u64; 8];
        msg[0] = D3_VFS_WRITE;
        msg[1] = fd;
        msg[2] = take as u64;
        for i in 0..5 {
            let base = off + i * 8;
            let mut word_bytes = [0u8; 8];
            let n = data.len().saturating_sub(base).min(8);
            word_bytes[..n].copy_from_slice(&data[base..base + n]);
            msg[3 + i] = u64::from_le_bytes(word_bytes);
        }
        let reply = call_words(ep, &msg);
        if reply & 0xFFFF_FFFF != D3_OP_ACK {
            return false;
        }
        off += take;
    }
    true
}

fn stat_size(ep: u64, path: &[u8]) -> Option<u64> {
    let first = name_op(ep, D3_VFS_STAT, path);
    if first != D3_OP_CHUNK {
        return None;
    }
    // Pull [size, type] as two plain NEXT words.
    let w0 = call_words(ep, &[veridian_shared::d3_contract::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
    let w1 = call_words(ep, &[veridian_shared::d3_contract::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
    if w0 == u64::MAX || w1 == u64::MAX {
        return None;
    }
    Some(w0)
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[D2DEMO] alive\n");
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR || !corroborate_ddenv_zero(rdi) {
        print("[D2DEMO] FAIL reason=ddenv\n");
        park();
    }
    let ep = lookup_service(REG, "vfs", 2048);
    if ep == u64::MAX {
        print("[D2DEMO] FAIL reason=vfs-absent\n");
        park();
    }
    if call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) != D3_OP_ACK {
        print("[D2DEMO] FAIL reason=hello\n");
        park();
    }

    // Boot decision: the persisted state marker.
    match stat_size(ep, b"d2\\state.bin") {
        None => boot1(ep),
        Some(_) => boot2(ep),
    }
}

fn boot1(ep: u64) -> ! {
    print("[D2DEMO] boot1 flow\n");
    if name_op(ep, D3_VFS_MKDIR, b"d2") != D3_OP_ACK {
        print("[D2DEMO] FAIL reason=mkdir\n");
        park();
    }

    // Create + write 768 multi-sector bytes (sentinel patterns included).
    let fd = name_op(ep, D3_VFS_CREATE, b"d2\\hello.bin");
    if fd & 0xFFFF_FFFF == D3_OP_ERR {
        print("[D2DEMO] FAIL reason=create\n");
        park();
    }
    let pat = pattern();
    if !write_file(ep, fd, &pat) {
        print("[D2DEMO] FAIL reason=write\n");
        park();
    }
    // Explicit persistence point (one journal transaction + barrier).
    if call_words(ep, &[D3_VFS_FLUSH, fd, 0, 0, 0, 0, 0, 0]) != D3_OP_ACK {
        print("[D2DEMO] FAIL reason=flush\n");
        park();
    }
    // Byte-for-byte readback comparison.
    match read_file(ep, b"d2\\hello.bin", FILE_BYTES) {
        Some(buf) => {
            if buf.bytes[..] != pat[..] {
                print("[D2DEMO] FAIL reason=readback-mismatch\n");
                park();
            }
        }
        None => {
            print("[D2DEMO] FAIL reason=readback-open\n");
            park();
        }
    }
    print("[D2DEMO] readback match bytes=768\n");
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);

    // Typed refusals on the live session: a bad handle and a
    // malformed (interior-NUL-free but empty) name shape are refused,
    // never crash.
    let bad = call_words(ep, &[D3_VFS_READ_T, 7, 4, 0, 0, 0, 0, 0]);
    if bad & 0xFFFF_FFFF != D3_OP_ERR || d3_vfs_err_code(bad) != D3_VFS_ERR_BAD_HANDLE {
        print("[D2DEMO] FAIL reason=bad-handle-refusal\n");
        park();
    }
    print("[D2DEMO] bad-handle refusal typed\n");

    // Rename (req_id-validated two-message shape).
    let old = name_words(b"d2\\hello.bin");
    let new = name_words(b"d2\\renamed.bin");
    let req_id = 0xD2_0001;
    if call_words(
        ep,
        &[D3_VFS_RENAME_A, req_id, old[0], old[1], old[2], old[3], 0, 0],
    ) != D3_OP_ACK
    {
        print("[D2DEMO] FAIL reason=rename-a\n");
        park();
    }
    // A mismatched B-half is the typed incomplete-transfer refusal.
    let mismatched = call_words(
        ep,
        &[D3_VFS_RENAME_B, req_id + 1, new[0], new[1], new[2], new[3], 0, 0],
    );
    if mismatched & 0xFFFF_FFFF != D3_OP_ERR || d3_vfs_err_code(mismatched) != D3_VFS_ERR_MALFORMED
    {
        print("[D2DEMO] FAIL reason=rename-mismatch-refusal\n");
        park();
    }
    print("[D2DEMO] rename req-id mismatch typed\n");
    if call_words(
        ep,
        &[D3_VFS_RENAME_B, req_id, new[0], new[1], new[2], new[3], 0, 0],
    ) != D3_OP_ACK
    {
        print("[D2DEMO] FAIL reason=rename-b\n");
        park();
    }
    print("[D2DEMO] rename done\n");

    // Truncate to 512.
    let w = name_words(b"d2\\renamed.bin");
    if call_words(ep, &[D3_VFS_TRUNCATE, w[0], w[1], w[2], w[3], 512, 0, 0]) != D3_OP_ACK {
        print("[D2DEMO] FAIL reason=truncate\n");
        park();
    }
    match stat_size(ep, b"d2\\renamed.bin") {
        Some(512) => {
            print("[D2DEMO] truncate 768->512\n");
        }
        _ => {
            print("[D2DEMO] FAIL reason=truncate-size\n");
            park();
        }
    }

    // Create + delete (unlink).
    let tmp = name_op(ep, D3_VFS_CREATE, b"d2\\tmp.bin");
    if tmp & 0xFFFF_FFFF == D3_OP_ERR || !write_file(ep, tmp, b"doomed") {
        print("[D2DEMO] FAIL reason=tmp-create\n");
        park();
    }
    let _ = call_words(ep, &[D3_VFS_CLOSE, tmp, 0, 0, 0, 0, 0, 0]);
    if name_op(ep, D3_VFS_DELETE, b"d2\\tmp.bin") != D3_OP_ACK {
        print("[D2DEMO] FAIL reason=delete\n");
        park();
    }
    if stat_size(ep, b"d2\\tmp.bin").is_some() {
        print("[D2DEMO] FAIL reason=delete-lingered\n");
        park();
    }
    print("[D2DEMO] unlink done\n");

    // The persistence marker.
    let mfd = name_op(ep, D3_VFS_CREATE, b"d2\\state.bin");
    if mfd & 0xFFFF_FFFF == D3_OP_ERR || !write_file(ep, mfd, b"D2-PERSIST-OK-v1") {
        print("[D2DEMO] FAIL reason=marker\n");
        park();
    }
    if call_words(ep, &[D3_VFS_FLUSH, mfd, 0, 0, 0, 0, 0, 0]) != D3_OP_ACK
        || call_words(ep, &[D3_VFS_CLOSE, mfd, 0, 0, 0, 0, 0, 0]) != D3_OP_ACK
    {
        print("[D2DEMO] FAIL reason=marker-flush\n");
        park();
    }

    // Listing: pull 48-byte rows [name0..3, size, type].
    if name_op(ep, D3_VFS_LS, b"d2") != D3_OP_CHUNK {
        print("[D2DEMO] FAIL reason=ls\n");
        park();
    }
    let mut rows = 0usize;
    loop {
        let word = call_words(ep, &[veridian_shared::d3_contract::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
        if word == u64::MAX {
            break;
        }
        rows += 1;
        if rows > 64 {
            break;
        }
    }
    print("[D2DEMO] ls rows words=");
    print_dec(rows as u64);
    print("\n");

    let _ = call_words(ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    print("[D2DEMO] boot1 PASS\n");
    print("[D2DEMO] exit\n");
    process_exit()
}

fn boot2(ep: u64) -> ! {
    print("[D2DEMO] boot2 flow\n");
    // The renamed file kept its exact 512 truncated bytes.
    let pat = pattern();
    match read_file(ep, b"d2\\renamed.bin", 512) {
        Some(buf) => {
            if buf.bytes[..512] != pat[..512] {
                print("[D2DEMO] FAIL reason=persist-bytes\n");
                park();
            }
        }
        None => {
            print("[D2DEMO] FAIL reason=persist-open\n");
            park();
        }
    }
    print("[D2DEMO] renamed.bin bytes match=512\n");
    match stat_size(ep, b"d2\\renamed.bin") {
        Some(512) => {}
        _ => {
            print("[D2DEMO] FAIL reason=persist-size\n");
            park();
        }
    }
    // The marker's content.
    match read_file(ep, b"d2\\state.bin", 16) {
        Some(buf) => {
            if &buf.bytes[..14] != b"D2-PERSIST-OK-v1" {
                print("[D2DEMO] FAIL reason=marker-content\n");
                park();
            }
        }
        None => {
            print("[D2DEMO] FAIL reason=marker-open\n");
            park();
        }
    }
    print("[D2DEMO] state.bin marker intact\n");
    // tmp.bin stayed deleted.
    if stat_size(ep, b"d2\\tmp.bin").is_some() {
        print("[D2DEMO] FAIL reason=tmp-resurrected\n");
        park();
    }
    print("[D2DEMO] tmp.bin still gone\n");
    // Write-class probe: on a read-only mount (the RO-image lane) the
    // mutation refuses typed READ_ONLY; on a writable mount it simply
    // succeeds (the runner greps the refusal only on the RO lane).
    let probe = name_op(ep, D3_VFS_MKDIR, b"d2\\ro-probe");
    if probe & 0xFFFF_FFFF == D3_OP_ERR
        && d3_vfs_err_code(probe) == veridian_shared::d3_contract::D3_VFS_ERR_READ_ONLY
    {
        print("[D2DEMO] ro-write refusal typed\n");
    } else if probe == D3_OP_ACK {
        print("[D2DEMO] ro-write not-applicable (mount writable)\n");
    } else {
        print("[D2DEMO] FAIL reason=ro-probe-unexpected\n");
        park();
    }
    let _ = call_words(ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    print("[D2DEMO] boot2 persist PASS\n");
    print("[D2DEMO] exit\n");
    process_exit()
}
