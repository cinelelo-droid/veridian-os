//! Lane-02 storage-d2: host coverage for the VFS mount chain's wire
//! discipline (ADR-0009 + the PLAN-PHASE10 10.6 addendum).
//!
//! Two surfaces, both driven against PRODUCTION code:
//!
//! 1. The provider→requester chunk transport — [`ChunkReceiver`] fed
//!    through a wire-faithful `RecvOutput` shape (the same `out[2] ==
//!    length`, `out[5] == byte_off`, `out[6..12] == data words` layout
//!    `vfs_server::provider_read_range` reads after the kernel's
//!    copyout), with chunk words packed by the production
//!    [`pack_chunk_words`]. These tests pin the edge cases the in-tree
//!    unit tests leave open: sub-chunk requests, sector-unaligned tails,
//!    streams that overrun the request, and message-length truncation.
//!
//! 2. Mount/write protocol ordering — the mount chain is HELLO (cap
//!    transfer deposits the requester endpoint) → LOAD/STORE ops →
//!    chunk streams → DONE/ERR terminators, and the client-facing
//!    mirror is HELLO → WCHUNK stream → WRITE commit. A `ProviderWire`
//!    model records the phase order the real provider relies on
//!    (`REQUESTER_EP` is only ever set by HELLO — a data op before it
//!    has no one to answer), and `splice_write_chunk` + the serve
//!    loop's commit gate pin the write-stream coverage contract.

use crate::d3_contract::{
    pack_chunk_words, pack_list_record, splice_write_chunk, D3_CHUNK_BYTES, D3_OP_ACK,
    D3_OP_CHUNK, D3_OP_DONE, D3_OP_ERR, D3_OP_HELLO, D3_OP_LOAD_RANGE, D3_OP_STORE_CHUNK,
    D3_OP_STORE_RANGE, D3_VFS_CLOSE, D3_VFS_CREATE, D3_VFS_DELETE, D3_VFS_LIST,
    D3_VFS_LIST_ENTRY_BYTES, D3_VFS_LIST_MAX_BYTES, D3_VFS_LIST_NAME_LEN, D3_VFS_OPEN,
    D3_VFS_READ, D3_VFS_REMOUNT, D3_VFS_STAGE_BYTES, D3_VFS_STAT, D3_VFS_SYNC,
    D3_VFS_UNMOUNT, D3_VFS_WCHUNK, D3_VFS_WRITE,
};
use crate::vfs_chunk_receiver::ChunkReceiver;

// ── Wire-shape helpers ────────────────────────────────────────────────────
// The kernel's RecvOutput copyout lands: out[0]=sender_tid, out[1]=label,
// out[2]=length, out[3]=badge, out[4..12]=words[0..8], out[12]=cap_count,
// out[13..16]=cap_slots. vfs_server's loop reads the op from the syscall's
// rax (`w0`), so a wire event is `(w0, out)`.

/// Build the `out` block for a full 8-word message `[op, a1, a2, ...]`.
fn wire_out(length: u64, words: &[u64; 8]) -> [u64; 16] {
    let mut out = [0u64; 16];
    out[2] = length;
    out[4..12].copy_from_slice(words);
    out
}

/// A D3_OP_CHUNK wire event: `[op, byte_off, w0..w5]` — 48 payload bytes
/// per message, packed by the production [`pack_chunk_words`] (tail
/// zero-padded). `msg_len` is what the sender put in info.length — the
/// receiver gate requires 8.
fn chunk_event(byte_off: u64, chunk: &[u8], msg_len: u64) -> (u64, [u64; 16]) {
    let mut words = [0u64; 8];
    words[0] = D3_OP_CHUNK;
    words[1] = byte_off;
    words[2..8].copy_from_slice(&pack_chunk_words(chunk));
    (D3_OP_CHUNK, wire_out(msg_len, &words))
}

/// The requester-side admission gate exactly as `provider_read_range`
/// runs it: right op, a live result, and a full-length message — then
/// the real [`ChunkReceiver`] enforces ordering.
fn feed_chunk(receiver: &mut ChunkReceiver<'_>, w0: u64, out: &[u64; 16]) -> Result<(), ()> {
    if w0 != D3_OP_CHUNK || w0 == u64::MAX || out[2] != 8 {
        return Err(());
    }
    receiver.push(out[5], &out[6..12])
}

/// One DONE terminator event (a one-word message: op only).
fn done_event() -> (u64, [u64; 16]) {
    (D3_OP_DONE, wire_out(1, &[D3_OP_DONE, 0, 0, 0, 0, 0, 0, 0]))
}

/// Replay a transcript the way `provider_read_range` consumes it: chunks
/// feed the receiver; DONE completes it; anything else fails the op gate.
fn replay_read_stream(buf_len: usize, events: &[(u64, [u64; 16])]) -> Result<Vec<u8>, ()> {
    let mut buf = vec![0xA5u8; buf_len];
    let mut receiver = ChunkReceiver::new(&mut buf);
    let mut finished = None;
    for &(w0, ref out) in events {
        if w0 == D3_OP_DONE {
            finished = Some(receiver.finish());
            break;
        }
        feed_chunk(&mut receiver, w0, out)?;
    }
    finished.ok_or(())??;
    Ok(buf)
}

/// The provider's stream for a LOAD_RANGE: sequential CHUNK events at
/// `0, 48, 96, ...` (the final chunk carries the ≤48-byte tail), then
/// DONE — the same shape `provider_server`'s `send_chunked` +
/// `send_one(DONE)` emits on the wire.
fn provider_stream(data: &[u8]) -> Vec<(u64, [u64; 16])> {
    let mut events = Vec::new();
    let mut off = 0usize;
    while off < data.len() {
        let end = (off + D3_CHUNK_BYTES).min(data.len());
        events.push(chunk_event(off as u64, &data[off..end], 8));
        off += D3_CHUNK_BYTES;
    }
    events.push(done_event());
    events
}

// ── pack_chunk_words (the production wire packer) ─────────────────────────

#[test]
fn packer_carries_a_partial_tail_words_real_bytes() {
    // The failure pack_chunk_words fixes: whole-words-only packing sends
    // a 500-byte payload's last word as 0, silently corrupting the read.
    let chunk: Vec<u8> = (0..20u8).collect();
    let words = pack_chunk_words(&chunk);
    assert_eq!(words[0], u64::from_le_bytes(chunk[0..8].try_into().unwrap()));
    assert_eq!(words[1], u64::from_le_bytes(chunk[8..16].try_into().unwrap()));
    // Word 2: 4 real bytes + zero pad — must NOT be 0.
    let mut tail = [0u8; 8];
    tail[..4].copy_from_slice(&chunk[16..20]);
    assert_eq!(words[2], u64::from_le_bytes(tail));
    assert_eq!(&words[3..], &[0u64; 3]);
}

#[test]
fn packer_full_chunk_and_empty_chunk() {
    let full: Vec<u8> = (0..48u8).map(|b| b.wrapping_mul(3)).collect();
    let words = pack_chunk_words(&full);
    for (i, word) in words.iter().enumerate() {
        assert_eq!(*word, u64::from_le_bytes(full[i * 8..i * 8 + 8].try_into().unwrap()));
    }
    assert_eq!(pack_chunk_words(&[]), [0u64; 6]);
    // A slice longer than one chunk packs only the first 48 bytes.
    let long: Vec<u8> = (0..64u8).collect();
    assert_eq!(pack_chunk_words(&long), pack_chunk_words(&long[..48]));
}

// ── ChunkReceiver edge cases (the ones the in-tree tests leave open) ──────

#[test]
fn sub_chunk_request_lands_one_partial_chunk() {
    // A 32-byte request is a single chunk whose tail (bytes 32..48 of
    // the message) is provider padding — only the in-range prefix lands.
    let data: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_mul(7));
    let mut buf = [0xEEu8; 32];
    let mut receiver = ChunkReceiver::new(&mut buf);
    let (w0, out) = chunk_event(0, &data, 8);
    feed_chunk(&mut receiver, w0, &out).unwrap();
    receiver.finish().unwrap();
    assert_eq!(buf, data);
}

#[test]
fn one_byte_request_still_completes() {
    // len=1: the lone data word carries exactly one real byte — this is
    // the case a whole-words-only packer silently zeroes.
    let mut buf = [0u8; 1];
    let mut receiver = ChunkReceiver::new(&mut buf);
    let (w0, out) = chunk_event(0, &[0x5Au8; 1], 8);
    feed_chunk(&mut receiver, w0, &out).unwrap();
    receiver.finish().unwrap();
    assert_eq!(buf[0], 0x5A);
}

#[test]
fn sector_unaligned_tail_clips_the_last_chunk() {
    // 500 = 10*48 + 20 — the last chunk carries 20 real bytes + 28 pad;
    // inside it, bytes 16..20 share a word with the pad region.
    let data: Vec<u8> = (0..500).map(|i| (i % 251) as u8).collect();
    let events = provider_stream(&data);
    let got = replay_read_stream(500, &events).unwrap();
    assert_eq!(got, data);
}

#[test]
fn sector_write_size_is_an_11_chunk_stream() {
    // Every 512-byte range: ceil(512/48) = 11 chunks — the last carries
    // 32 real bytes + 2 pad words. This is the geometry every sector
    // read AND write flows through.
    let data: Vec<u8> = (0..512).map(|i| (i % 256) as u8).collect();
    let events = provider_stream(&data);
    assert_eq!(events.len(), 11 + 1);
    // The tail chunk's pad words are zero.
    assert_eq!(events[10].1[10], 0, "word4 of the tail chunk");
    assert_eq!(events[10].1[11], 0, "word5 of the tail chunk");
    let got = replay_read_stream(512, &events).unwrap();
    assert_eq!(got, data);
}

#[test]
fn exact_chunk_multiple_needs_no_padding() {
    let data: Vec<u8> = (0..96).map(|i| (i * 3) as u8).collect();
    let events = provider_stream(&data);
    let got = replay_read_stream(96, &events).unwrap();
    assert_eq!(got, data);
}

#[test]
fn overrun_chunk_after_full_coverage_is_rejected() {
    // A provider that keeps sending after the requested range — the
    // receiver refuses rather than writing past `buf`.
    let data: Vec<u8> = (0..48).map(|i| i as u8).collect();
    let mut events = provider_stream(&data);
    let extra = chunk_event(48, &[0xFFu8; 48], 8);
    events.insert(events.len() - 1, extra);
    assert_eq!(replay_read_stream(48, &events), Err(()));
}

#[test]
fn truncated_message_length_is_rejected_before_the_receiver() {
    // out[2] is the message word count — a short chunk message (7 words
    // means a missing data word) must fail the length gate, not splice a
    // hole. Mirrors `out[2] != 8` in provider_read_range.
    let data: Vec<u8> = (0..48).map(|i| i as u8).collect();
    let mut events = provider_stream(&data);
    events[0].1[2] = 7;
    assert_eq!(replay_read_stream(48, &events), Err(()));
}

#[test]
fn mid_stream_err_word_fails_the_exchange() {
    // Provider answered ERR (e.g. over-large range) instead of a chunk —
    // the op gate fails the whole range, no partial data escapes as Ok.
    let data: Vec<u8> = (0..96).map(|i| i as u8).collect();
    let mut events = provider_stream(&data);
    events[1] = (D3_OP_ERR, wire_out(1, &[D3_OP_ERR, 0, 0, 0, 0, 0, 0, 0]));
    assert_eq!(replay_read_stream(96, &events), Err(()));
}

#[test]
fn reordered_chunks_fail_closed() {
    // Swap the second and third chunks of a 144-byte stream: the second
    // arrives with byte_off == 96 while coverage is 48 — rejected.
    let data: Vec<u8> = (0..144).map(|i| i as u8).collect();
    let mut events = provider_stream(&data);
    events.swap(1, 2);
    assert_eq!(replay_read_stream(144, &events), Err(()));
}

#[test]
fn duplicate_chunk_cannot_rewrite_landed_bytes() {
    // Replaying the first chunk after it landed: byte_off 0 != received
    // 48 — the receiver refuses, so a duplicated packet can't corrupt
    // earlier coverage.
    let data: Vec<u8> = (0..96).map(|i| i as u8).collect();
    let mut events = provider_stream(&data);
    events.insert(1, events[0]);
    assert_eq!(replay_read_stream(96, &events), Err(()));
}

#[test]
fn premature_done_leaves_the_range_incomplete() {
    // DONE after half the stream — finish() refuses: a short stream is
    // an error, never a partially-correct buffer.
    let data: Vec<u8> = (0..96).map(|i| i as u8).collect();
    let mut events = provider_stream(&data);
    events.truncate(2); // first chunk + DONE
    assert_eq!(replay_read_stream(96, &events), Err(()));
}

#[test]
fn empty_request_completes_with_zero_chunks() {
    // DONE immediately — a zero-length range is trivially complete.
    let events = vec![done_event()];
    assert_eq!(replay_read_stream(0, &events).unwrap(), Vec::<u8>::new());
}

// ── Mount-chain ordering ──────────────────────────────────────────────────

/// Wire-level model of the provider's requester dependency: the provider
/// answers on `REQUESTER_EP`, which only a HELLO's cap transfer deposits.
/// A data op before HELLO has no one to answer — the mount chain orders
/// HELLO first precisely because of this.
struct ProviderWire {
    requester_ep: Option<u64>,
    /// Log of the ops the provider observed, in order.
    log: Vec<u64>,
}

impl ProviderWire {
    fn new() -> Self {
        Self { requester_ep: None, log: Vec::new() }
    }

    fn on_hello(&mut self, deposited_ep: u64) {
        self.log.push(D3_OP_HELLO);
        self.requester_ep = Some(deposited_ep);
    }

    /// LOAD_RANGE handler: the chunk stream + terminator can only leave
    /// toward a deposited endpoint.
    fn on_load_range(&mut self, lba: u64, count: u64) -> Result<Vec<(u64, [u64; 16])>, ()> {
        self.log.push(D3_OP_LOAD_RANGE);
        let _ = lba;
        self.requester_ep.ok_or(())?;
        Ok(provider_stream(&vec![0xAB; count as usize * 512]))
    }
}

#[test]
fn hello_must_precede_the_first_data_op() {
    // vfs_server::_start sends HELLO right after the `blk` lookup and
    // before the mount probe's LOAD_RANGE — the provider can only SEND
    // chunks to the endpoint HELLO deposits.
    let mut wire = ProviderWire::new();
    assert!(wire.on_load_range(0, 1).is_err(), "LOAD_RANGE before HELLO has no requester");
    wire.on_hello(7);
    assert!(wire.on_load_range(0, 1).is_ok());
    assert_eq!(wire.log, vec![D3_OP_LOAD_RANGE, D3_OP_HELLO, D3_OP_LOAD_RANGE]);
}

#[test]
fn mount_probe_read_reassembles_the_superblock_range() {
    // The mount's first transport read is a single-sector LOAD_RANGE —
    // replay its wire transcript through the real receiver.
    let mut wire = ProviderWire::new();
    wire.on_hello(7);
    let events = wire.on_load_range(0, 1).unwrap();
    let got = replay_read_stream(512, &events).unwrap();
    assert_eq!(got, vec![0xABu8; 512]);
}

#[test]
fn provider_stage_ceiling_range_streams_end_to_end() {
    // 2048-byte range = 42 whole chunks + a 32-byte tail chunk — the
    // provider-stage ceiling. Every chunk must arrive; DONE completes.
    let data: Vec<u8> = (0..2048).map(|i| (i % 256) as u8).collect();
    let events = provider_stream(&data);
    assert_eq!(events.len(), 43 + 1); // ceil(2048/48) = 43 chunk events + DONE
    let got = replay_read_stream(2048, &events).unwrap();
    assert_eq!(got, data);
}

// ── Write-stream ordering (WCHUNK → WRITE commit mirror) ─────────────────

/// The serve loop's commit gate (D3_VFS_WRITE): `len` must fit the stage
/// and the staged coverage must already reach it — a dropped WCHUNK only
/// ever shrinks `staged`, so the check fails closed.
fn vfs_commit_ok(staged: usize, len: usize) -> bool {
    len <= D3_VFS_STAGE_BYTES && len <= staged
}

/// Feed one requester→server WCHUNK message into a stage mirror.
fn feed_wchunk(stage: &mut [u8], staged: &mut usize, byte_off: usize, data: &[u8]) -> bool {
    splice_write_chunk(stage, staged, byte_off, &pack_chunk_words(data))
}

#[test]
fn write_commit_requires_coverage() {
    let mut stage = vec![0u8; D3_VFS_STAGE_BYTES];
    let mut staged = 0usize;
    let payload = [0xCCu8; 96];
    assert!(feed_wchunk(&mut stage, &mut staged, 0, &payload[..48]));
    assert!(feed_wchunk(&mut stage, &mut staged, 48, &payload[48..]));
    // len within coverage: commits.
    assert!(vfs_commit_ok(staged, 96));
    assert!(vfs_commit_ok(staged, 64));
    // len beyond coverage (the dropped-third-chunk case): refuses.
    assert!(!vfs_commit_ok(staged, 97));
}

#[test]
fn dropped_middle_wchunk_dooms_the_commit() {
    let mut stage = vec![0u8; D3_VFS_STAGE_BYTES];
    let mut staged = 0usize;
    assert!(feed_wchunk(&mut stage, &mut staged, 0, &[0x11; 48]));
    // chunk for off=48 lost on the wire; the third chunk is dropped by
    // splice (out of order) — coverage stays 48.
    assert!(!feed_wchunk(&mut stage, &mut staged, 96, &[0x33; 48]));
    assert_eq!(staged, 48);
    assert!(!vfs_commit_ok(staged, 144));
    assert!(vfs_commit_ok(staged, 48));
}

#[test]
fn write_stage_whole_chunk_ceiling_is_2016() {
    // 2048 / 48 = 42.67 — the 43rd chunk's span [2016, 2064) overflows
    // the stage and drops, so 2016 is the largest committable write.
    let mut stage = vec![0u8; D3_VFS_STAGE_BYTES];
    let mut staged = 0usize;
    for off in (0..2016).step_by(D3_CHUNK_BYTES) {
        assert!(feed_wchunk(&mut stage, &mut staged, off, &[0x5Du8; 48]), "off {off}");
    }
    assert_eq!(staged, 2016);
    assert!(!feed_wchunk(&mut stage, &mut staged, 2016, &[0x5Du8; 48]));
    assert!(!vfs_commit_ok(staged, D3_VFS_STAGE_BYTES));
    assert!(vfs_commit_ok(staged, 2016));
}

#[test]
fn aborted_write_stream_cannot_leak_into_the_next() {
    // Stream A stages 96 bytes then dies; stream B restarts at off 0
    // (splice's restart rule) and commits its own length — A's bytes
    // never satisfy B's coverage.
    let mut stage = vec![0u8; D3_VFS_STAGE_BYTES];
    let mut staged = 0usize;
    assert!(feed_wchunk(&mut stage, &mut staged, 0, &[0xAA; 48]));
    assert!(feed_wchunk(&mut stage, &mut staged, 48, &[0xAA; 48]));
    // Stream B: off == 0 resets coverage.
    assert!(feed_wchunk(&mut stage, &mut staged, 0, &[0xBB; 48]));
    assert_eq!(staged, 48);
    assert!(!vfs_commit_ok(staged, 96));
    assert!(vfs_commit_ok(staged, 48));
    assert_eq!(&stage[..48], &[0xBBu8; 48]);
}

#[test]
fn wchunk_stream_with_byte_tail_commits_real_bytes() {
    // A 20-byte write: one WCHUNK whose only word carries 4 real bytes +
    // pad — the commit sees staged=48 ≥ 20 and the stage holds them.
    let mut stage = vec![0u8; D3_VFS_STAGE_BYTES];
    let mut staged = 0usize;
    let payload: Vec<u8> = (0..20u8).map(|b| b + 1).collect();
    assert!(feed_wchunk(&mut stage, &mut staged, 0, &payload));
    assert_eq!(staged, D3_CHUNK_BYTES);
    assert!(vfs_commit_ok(staged, 20));
    assert_eq!(&stage[..20], &payload[..]);
}

// ── Opcode direction separation ───────────────────────────────────────────

#[test]
fn wchunk_and_chunk_opcodes_never_alias_across_directions() {
    // The server multiplexes both directions on one endpoint: provider→
    // requester chunks are D3_OP_CHUNK, requester→server write chunks
    // are D3_VFS_WCHUNK — aliasing them would let a provider stream be
    // mistaken for a write stream (or vice versa).
    assert_ne!(D3_OP_CHUNK, D3_VFS_WCHUNK);
    assert_ne!(D3_OP_STORE_CHUNK, D3_VFS_WCHUNK);
    assert_ne!(D3_VFS_WRITE, D3_OP_STORE_RANGE);
    // Terminators and errors share the reply space on purpose (the
    // requester treats any non-CHUNK/non-DONE as failure), but the
    // request ops themselves are all distinct.
    let request_ops = [
        D3_OP_HELLO,
        D3_OP_LOAD_RANGE,
        D3_OP_STORE_CHUNK,
        D3_OP_STORE_RANGE,
        D3_VFS_WCHUNK,
        D3_VFS_WRITE,
        D3_VFS_SYNC,
        D3_VFS_UNMOUNT,
        D3_VFS_REMOUNT,
    ];
    for (i, a) in request_ops.iter().enumerate() {
        for b in &request_ops[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

// ── Persistence round-trip ops (SYNC / UNMOUNT / REMOUNT) ─────────────────

/// Wire-level model of the serve loop's mount gate, exactly as
/// `vfs_server::serve` runs it: `None` == unmounted. File ops and SYNC
/// answer ERR while unmounted; UNMOUNT of a live mount drops the client
/// and drains the staged write coverage; REMOUNT refuses over a live
/// mount and re-probes the superblock otherwise (a failed probe leaves
/// the gate unmounted).
struct MountGate {
    mounted: bool,
    staged: usize,
}

impl MountGate {
    fn new() -> Self {
        Self { mounted: true, staged: 0 }
    }

    /// The shared gate every file op (OPEN/READ/CLOSE/WRITE) passes.
    fn file_op_reply(&self) -> u64 {
        if self.mounted { D3_OP_DONE } else { D3_OP_ERR }
    }

    fn on_sync(&self) -> u64 {
        self.file_op_reply()
    }

    fn on_unmount(&mut self) -> u64 {
        if !self.mounted {
            return D3_OP_ERR;
        }
        self.mounted = false;
        self.staged = 0;
        D3_OP_DONE
    }

    /// `probe_ok` models the remount's `BlockVfsTransport::new` result —
    /// the fresh superblock read through the provider.
    fn on_remount(&mut self, probe_ok: bool) -> u64 {
        if self.mounted || !probe_ok {
            return D3_OP_ERR;
        }
        self.mounted = true;
        D3_OP_DONE
    }

    /// The LIST arm's gate — same fail-closed shape as every file op
    /// (mounted, the chunk stream runs to its DONE terminator; the gate
    /// verdict is that terminal word).
    fn on_list(&self) -> u64 {
        self.file_op_reply()
    }

    /// The STAT arm's gate — `name_hit` models the entry-table probe:
    /// an unmounted server or a name that does not resolve both answer
    /// the clean ERR; only a mounted hit returns the tagged reply.
    fn on_stat(&self, name_hit: bool) -> u64 {
        if self.mounted && name_hit {
            D3_VFS_STAT
        } else {
            D3_OP_ERR
        }
    }
}

#[test]
fn persistence_ops_are_distinct_across_the_wire_space() {
    let ops = [
        D3_VFS_SYNC,
        D3_VFS_UNMOUNT,
        D3_VFS_REMOUNT,
        D3_VFS_WRITE,
        D3_VFS_WCHUNK,
        D3_OP_HELLO,
        D3_OP_STORE_RANGE,
        D3_OP_DONE,
        D3_OP_ERR,
    ];
    for (i, a) in ops.iter().enumerate() {
        for b in &ops[i + 1..] {
            assert_ne!(*a, *b);
        }
    }
}

#[test]
fn unmount_fails_file_ops_closed_until_remount() {
    let mut gate = MountGate::new();
    assert_eq!(gate.on_sync(), D3_OP_DONE);
    assert_eq!(gate.on_unmount(), D3_OP_DONE);
    // Unmounted: every file op — and SYNC — fails closed.
    assert_eq!(gate.file_op_reply(), D3_OP_ERR);
    assert_eq!(gate.on_sync(), D3_OP_ERR);
    // A second unmount is an error, never a silent no-op.
    assert_eq!(gate.on_unmount(), D3_OP_ERR);
    // A failed superblock probe leaves the gate unmounted.
    assert_eq!(gate.on_remount(false), D3_OP_ERR);
    assert_eq!(gate.file_op_reply(), D3_OP_ERR);
    // A successful remount reopens the gate.
    assert_eq!(gate.on_remount(true), D3_OP_DONE);
    assert_eq!(gate.file_op_reply(), D3_OP_DONE);
    assert_eq!(gate.on_sync(), D3_OP_DONE);
}

#[test]
fn remount_refuses_over_a_live_mount() {
    // Silently orphaning handles would hide the state transition the op
    // exists to evidence — REMOUNT over a mounted client fails closed.
    let mut gate = MountGate::new();
    assert_eq!(gate.on_remount(true), D3_OP_ERR);
    assert_eq!(gate.file_op_reply(), D3_OP_DONE);
}

#[test]
fn unmount_drains_the_staged_write_coverage() {
    // A write stream that dies mid-flight cannot satisfy a commit issued
    // after the next mount — the stage's coverage drops with the mount.
    let mut gate = MountGate::new();
    gate.staged = 96; // mid-stream coverage
    assert_eq!(gate.on_unmount(), D3_OP_DONE);
    assert_eq!(gate.staged, 0);
    assert!(!vfs_commit_ok(gate.staged, 48));
    assert_eq!(gate.on_remount(true), D3_OP_DONE);
    assert!(!vfs_commit_ok(gate.staged, 48));
}

// ── File-navigation ops (LIST / STAT) ─────────────────────────────────
// The wire contract's directory surface: LIST replies with a chunk
// stream of fixed D3_VFS_LIST_ENTRY_BYTES records serialized by the
// production pack_list_record; STAT replies with one 8-word typed
// message [D3_VFS_STAT, exists, byte_len, file_type, writable, 0,0,0] or
// a clean D3_OP_ERR on a name miss. Both arms fail closed while
// unmounted, exactly like every other file op.

/// Mirror of the server's LIST serialize: one production
/// [`pack_list_record`] per mounted entry, sequentially, bounded by the
/// reply buffer — a refused record only shrinks the stream.
fn serialize_listing(entries: &[(&[u8], u64)], buf: &mut [u8]) -> usize {
    let mut off = 0usize;
    for &(name, byte_len) in entries {
        if off + D3_VFS_LIST_ENTRY_BYTES <= buf.len()
            && pack_list_record(&mut buf[off..off + D3_VFS_LIST_ENTRY_BYTES], name, byte_len)
        {
            off += D3_VFS_LIST_ENTRY_BYTES;
        }
    }
    off
}

/// Mirror of the client's record walk: whole records only, name_len in
/// bounds, then (name, byte_len) per record.
fn parse_listing(payload: &[u8]) -> Result<Vec<(Vec<u8>, u64)>, ()> {
    if payload.len() % D3_VFS_LIST_ENTRY_BYTES != 0 {
        return Err(());
    }
    let mut out = Vec::new();
    for rec in payload.chunks_exact(D3_VFS_LIST_ENTRY_BYTES) {
        let name_len = u64::from_le_bytes(rec[..8].try_into().unwrap()) as usize;
        if name_len == 0 || name_len > D3_VFS_LIST_NAME_LEN {
            return Err(());
        }
        let byte_len = u64::from_le_bytes(rec[8..16].try_into().unwrap());
        out.push((rec[16..16 + name_len].to_vec(), byte_len));
    }
    Ok(out)
}

#[test]
fn navigation_opcodes_join_the_distinct_wire_space() {
    // LIST/STAT are client→server requests like the other 0x4x ops:
    // they must alias neither a request, a write-stream chunk, nor the
    // reply terminators.
    let ops = [
        D3_VFS_LIST,
        D3_VFS_STAT,
        D3_VFS_OPEN,
        D3_VFS_READ,
        D3_VFS_CLOSE,
        D3_VFS_WRITE,
        D3_VFS_WCHUNK,
        D3_VFS_SYNC,
        D3_VFS_UNMOUNT,
        D3_VFS_REMOUNT,
        D3_OP_HELLO,
        D3_OP_LOAD_RANGE,
        D3_OP_STORE_CHUNK,
        D3_OP_STORE_RANGE,
        D3_OP_CHUNK,
        D3_OP_DONE,
        D3_OP_ACK,
        D3_OP_ERR,
    ];
    for (i, a) in ops.iter().enumerate() {
        for b in &ops[i + 1..] {
            assert_ne!(*a, *b);
        }
    }
}

// ── Lane-08 churn: repeated unmount→remount→read cycles ──────────────────
// The storage-d3 churn row runs 12 write→sync→unmount→remount→readback
// rounds against the live serve loop. These tests pin the wire-level
// invariants that loop relies on: the mount gate cycles cleanly an
// unbounded number of times, the provider's requester endpoint (set once
// by HELLO) keeps answering across every remount's superblock probe, and
// an aborted write stream can never leak coverage across a cycle.

#[test]
fn mount_gate_cycles_cleanly_across_churn_rounds() {
    // The churn loop's skeleton: each round is sync→unmount→remount with
    // file ops live on both sides of the teardown. The gate must accept
    // every round identically — a state leak (e.g. a mount flag stuck
    // set, or staged coverage surviving) breaks round N the same way it
    // would break round 2.
    let mut gate = MountGate::new();
    for round in 0..12 {
        assert_eq!(gate.on_sync(), D3_OP_DONE, "sync before round {round}");
        assert_eq!(gate.file_op_reply(), D3_OP_DONE, "file ops live round {round}");
        assert_eq!(gate.on_unmount(), D3_OP_DONE, "unmount round {round}");
        // While unmounted mid-churn, file ops and sync fail closed.
        assert_eq!(gate.file_op_reply(), D3_OP_ERR, "round {round} must fail closed");
        assert_eq!(gate.on_sync(), D3_OP_ERR);
        assert_eq!(gate.on_remount(true), D3_OP_DONE, "remount round {round}");
        assert_eq!(gate.file_op_reply(), D3_OP_DONE);
    }
}

#[test]
fn list_records_survive_the_chunk_stream_round_trip() {
    // Serialize the mounted table exactly as the server does, stream it
    // as chunk events (the READ reply discipline), then reassemble and
    // parse it the way the client does — production code on both ends.
    let entries: [(&[u8], u64); 4] = [
        (b"hello.txt", 49),
        (b"about.txt", 57),
        (b"multisector.bin", 768),
        (b"scratch.bin", 512),
    ];
    let mut payload = vec![0xEEu8; D3_VFS_LIST_MAX_BYTES];
    let len = serialize_listing(&entries, &mut payload);
    assert_eq!(len, 4 * D3_VFS_LIST_ENTRY_BYTES);
    let events = provider_stream(&payload[..len]);
    let got = replay_read_stream(len, &events).unwrap();
    let parsed = parse_listing(&got).unwrap();
    assert_eq!(parsed.len(), entries.len());
    for ((name, size), (want_name, want_size)) in parsed.iter().zip(entries.iter()) {
        assert_eq!(name.as_slice(), *want_name);
        assert_eq!(*size, *want_size);
    }
}

#[test]
fn list_reply_is_bounded_by_the_layout_ceiling() {
    // The mounted layout caps at six entries: a full table serializes
    // to exactly D3_VFS_LIST_MAX_BYTES — and the serializer refuses to
    // write past the buffer rather than emit a partial record.
    let six: [(&[u8], u64); 6] = [
        (b"a", 1),
        (b"b", 2),
        (b"c", 3),
        (b"d", 4),
        (b"e", 5),
        (b"f", 6),
    ];
    let mut payload = vec![0u8; D3_VFS_LIST_MAX_BYTES];
    assert_eq!(serialize_listing(&six, &mut payload), D3_VFS_LIST_MAX_BYTES);
    // One byte short of the last record's room: five records land, the
    // sixth is refused — bounded, never malformed.
    let mut tight = vec![0u8; D3_VFS_LIST_MAX_BYTES - 1];
    assert_eq!(
        serialize_listing(&six, &mut tight),
        5 * D3_VFS_LIST_ENTRY_BYTES
    );
}

#[test]
fn provider_requester_endpoint_survives_every_remount_probe() {
    // The provider learns REQUESTER_EP exactly once (the boot HELLO) and
    // serves every later LOAD_RANGE on it — each remount's superblock
    // probe included. If the endpoint deposit were per-mount or the
    // provider dropped it, round 2's probe would have no one to answer:
    // the host-visible shape of the 'provider endpoint exhaustion' churn
    // hazard. Model: ONE hello, then a probe per churn round.
    let mut wire = ProviderWire::new();
    wire.on_hello(7);
    for round in 0..12 {
        let events = wire
            .on_load_range(0, 1)
            .unwrap_or_else(|_| panic!("round {round} probe lost the requester endpoint"));
        // And the stream still reassembles byte-exact every round.
        let got = replay_read_stream(512, &events).unwrap();
        assert_eq!(got, vec![0xABu8; 512]);
    }
    // Twelve probes logged after the single hello — no re-deposit needed.
    let probes = wire
        .log
        .iter()
        .filter(|&&op| op == D3_OP_LOAD_RANGE)
        .count();
    assert_eq!(probes, 12);
    assert_eq!(
        wire.log.iter().filter(|&&op| op == D3_OP_HELLO).count(),
        1
    );
}

#[test]
fn list_truncated_or_malformed_records_fail_closed() {
    let entries: [(&[u8], u64); 2] = [(b"hello.txt", 49), (b"about.txt", 57)];
    let mut payload = vec![0u8; D3_VFS_LIST_MAX_BYTES];
    let len = serialize_listing(&entries, &mut payload);
    assert_eq!(len, 2 * D3_VFS_LIST_ENTRY_BYTES);
    // A stream that ends mid-record (received % 80 != 0) — the client
    // never consumes a torn record.
    assert!(parse_listing(&payload[..len - 1]).is_err());
    // A record whose name_len escapes its field bound refuses rather
    // than slicing out of the record.
    payload[..8].copy_from_slice(&65u64.to_le_bytes());
    assert!(parse_listing(&payload[..len]).is_err());
    // And pack_list_record itself refuses an over-long name outright.
    let mut rec = [0u8; D3_VFS_LIST_ENTRY_BYTES];
    assert!(!pack_list_record(
        &mut rec,
        &[b'n'; D3_VFS_LIST_NAME_LEN + 1],
        1
    ));
}

/// The server's STAT reply as a wire event: one 8-word message whose
/// word0 echoes the request op — the tag that keeps the typed payload
/// from ever aliasing ERR/DONE.
fn stat_reply_event(
    exists: u64,
    byte_len: u64,
    file_type: u64,
    writable: u64,
) -> (u64, [u64; 16]) {
    let words = [D3_VFS_STAT, exists, byte_len, file_type, writable, 0, 0, 0];
    (D3_VFS_STAT, wire_out(8, &words))
}

/// Mirror of the client's stat decode: word0 tags the reply; the fields
/// land at out[5..9] (message words 1..5).
fn decode_stat_reply(w0: u64, out: &[u64; 16]) -> Result<(u64, u64, u64, u64), ()> {
    if w0 == D3_VFS_STAT {
        Ok((out[5], out[6], out[7], out[8]))
    } else {
        Err(())
    }
}

#[test]
fn stat_reply_carries_size_type_and_writable_without_aliasing() {
    // A hit on a 512-byte writable regular file.
    let (w0, out) = stat_reply_event(1, 512, 1, 1);
    let (exists, size, ftype, writable) = decode_stat_reply(w0, &out).unwrap();
    assert_eq!((exists, size, ftype, writable), (1, 512, 1, 1));
    // The tag is what carries the verdict: a payload word equal to
    // D3_OP_ERR (a 55-byte file) still decodes — no aliasing.
    let (w0, out) = stat_reply_event(1, D3_OP_ERR, 1, 0);
    assert_eq!(decode_stat_reply(w0, &out).unwrap().1, D3_OP_ERR);
    // A miss answers ERR — the clean error word, distinct from the tag
    // and from a hang (the recv timeout rides u64::MAX-1).
    let miss = (D3_OP_ERR, wire_out(1, &[D3_OP_ERR, 0, 0, 0, 0, 0, 0, 0]));
    assert!(decode_stat_reply(miss.0, &miss.1).is_err());
    assert_ne!(miss.0, u64::MAX - 1);
}

#[test]
fn navigation_ops_fail_closed_while_unmounted() {
    // Both arms sit behind the same mounted gate as every file op: the
    // entry table exists only under a live mount.
    let mut gate = MountGate::new();
    // Mounted: LIST's stream runs to DONE; STAT's tag reply on a hit,
    // clean ERR on a miss.
    assert_eq!(gate.on_list(), D3_OP_DONE);
    assert_eq!(gate.on_stat(true), D3_VFS_STAT);
    assert_eq!(gate.on_stat(false), D3_OP_ERR);
    gate.on_unmount();
    assert_eq!(gate.on_list(), D3_OP_ERR);
    // Even a name that exists on the disk answers ERR while unmounted —
    // the probe has no table to consult.
    assert_eq!(gate.on_stat(true), D3_OP_ERR);
    // Remount restores the gate (the table re-probes off the device).
    gate.on_remount(true);
    assert_eq!(gate.on_stat(true), D3_VFS_STAT);
}

<<<<<<< HEAD
#[test]
fn churn_write_stream_coverage_never_crosses_a_cycle() {
    // Every churn round writes its own 48-byte pattern and commits before
    // the unmount. Pin that a stream interrupted by the teardown can't
    // supply coverage to the NEXT round's commit: the unmount drains
    // `staged`, and splice's restart rule (byte_off==0) additionally
    // means a fresh stream never inherits offsets.
    let mut stage = vec![0u8; D3_VFS_STAGE_BYTES];
    let mut gate = MountGate::new();
    for round in 0..12u8 {
        let fill = 0x41 + round; // 'A'..'L', the per-cycle fill byte
        // Round's write stream: one WCHUNK carrying the 48-byte pattern.
        assert!(feed_wchunk(
            &mut stage,
            &mut gate.staged,
            0,
            &[fill; D3_CHUNK_BYTES]
        ));
        assert!(vfs_commit_ok(gate.staged, 48));
        // Teardown drains the coverage; the remount starts clean.
        assert_eq!(gate.on_unmount(), D3_OP_DONE);
        assert_eq!(gate.staged, 0);
        assert!(!vfs_commit_ok(gate.staged, 48));
        assert_eq!(gate.on_remount(true), D3_OP_DONE);
    }
    // The LAST round's bytes are what the post-teardown stage still
    // physically holds — but coverage is 0, so nothing commits.
    assert_eq!(&stage[..48], &[0x41 + 11; 48]);
    assert!(!vfs_commit_ok(gate.staged, 48));
=======
// ── File-mutation ops (CREATE / DELETE) ────────────────────────────────
// The wire contract's mutation surface: CREATE carries `[op, name0..3,
// byte_len]` (STAT's name shape + the declared fixed length at message
// word5); DELETE carries `[op, name0..3]`. Both answer ONE 8-word tagged
// message `[op, 1, byte_len, file_type, writable, 0,0,0]` on success —
// the STAT field shape, op-tagged so the payload can never alias
// ERR/DONE — and a clean D3_OP_ERR on any reject or while unmounted.

/// Pack a name into the four message words exactly as the client's
/// `ServiceName::from_str(name).into_words()` does: 32 bytes little-endian
/// across four u64s, zero-padded.
fn name_words(name: &[u8]) -> [u64; 4] {
    let mut bytes = [0u8; 32];
    let n = name.len().min(32);
    bytes[..n].copy_from_slice(&name[..n]);
    [
        u64::from_le_bytes(bytes[0..8].try_into().unwrap()),
        u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
        u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
        u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
    ]
}

/// The client's CREATE request as a wire event: `[D3_VFS_CREATE,
/// name0..3, byte_len]`, six message words.
fn create_request(name: &[u8], byte_len: u64) -> (u64, [u64; 16]) {
    let words = name_words(name);
    let msg = [
        D3_VFS_CREATE,
        words[0],
        words[1],
        words[2],
        words[3],
        byte_len,
        0,
        0,
    ];
    (D3_VFS_CREATE, wire_out(6, &msg))
}

/// The client's DELETE request as a wire event: `[D3_VFS_DELETE,
/// name0..3]`, five message words — STAT's exact request shape.
fn delete_request(name: &[u8]) -> (u64, [u64; 16]) {
    let words = name_words(name);
    let msg = [
        D3_VFS_DELETE,
        words[0],
        words[1],
        words[2],
        words[3],
        0,
        0,
        0,
    ];
    (D3_VFS_DELETE, wire_out(5, &msg))
}

/// The server's CREATE/DELETE reply as a wire event: one 8-word message
/// whose word0 echoes the request op (the same tag discipline STAT
/// uses).
fn mutation_reply_event(
    op: u64,
    verdict: u64,
    byte_len: u64,
    file_type: u64,
    writable: u64,
) -> (u64, [u64; 16]) {
    let words = [op, verdict, byte_len, file_type, writable, 0, 0, 0];
    (op, wire_out(8, &words))
}

/// Mirror of the client's tagged-reply decode: word0 must carry the
/// request's own op tag; the fields land at out[5..9]. ERR/mistagged
/// replies fail closed.
fn decode_mutation_reply(w0: u64, out: &[u64; 16], op: u64) -> Result<(u64, u64, u64, u64), ()> {
    if w0 == op {
        Ok((out[5], out[6], out[7], out[8]))
    } else {
        Err(())
    }
}

/// Mirror of the serve loop's CREATE arm: mount gate → the six-word
/// length gate (`out[2] < 6` rejects before the name/length fields are
/// read, the OPEN flags-word convention) → the transport's entry-table
/// verdict.
fn serve_create_reply(gate: &MountGate, out: &[u64; 16], entry_ok: bool) -> u64 {
    if !gate.mounted || out[2] < 6 {
        return D3_OP_ERR;
    }
    if entry_ok {
        D3_VFS_CREATE
    } else {
        D3_OP_ERR
    }
}

/// Mirror of the serve loop's DELETE arm: mount gate → the five-word
/// length gate → the transport's table verdict (miss, busy victim, or
/// device failure all answer ERR).
fn serve_delete_reply(gate: &MountGate, out: &[u64; 16], entry_ok: bool) -> u64 {
    if !gate.mounted || out[2] < 5 {
        return D3_OP_ERR;
    }
    if entry_ok {
        D3_VFS_DELETE
    } else {
        D3_OP_ERR
    }
}

#[test]
fn mutation_opcodes_join_the_distinct_wire_space() {
    // CREATE/DELETE are client→server requests in the 0x4x space like
    // the other navigation ops — they must alias neither a request, a
    // chunk op in either direction, nor the reply terminators.
    let ops = [
        D3_VFS_CREATE,
        D3_VFS_DELETE,
        D3_VFS_LIST,
        D3_VFS_STAT,
        D3_VFS_OPEN,
        D3_VFS_READ,
        D3_VFS_CLOSE,
        D3_VFS_WRITE,
        D3_VFS_WCHUNK,
        D3_VFS_SYNC,
        D3_VFS_UNMOUNT,
        D3_VFS_REMOUNT,
        D3_OP_HELLO,
        D3_OP_LOAD_RANGE,
        D3_OP_CHUNK,
        D3_OP_STORE_CHUNK,
        D3_OP_STORE_RANGE,
        D3_OP_DONE,
        D3_OP_ACK,
        D3_OP_ERR,
    ];
    for (i, a) in ops.iter().enumerate() {
        for b in &ops[i + 1..] {
            assert_ne!(*a, *b);
        }
    }
}

#[test]
fn create_request_wire_shape_carries_name_and_declared_length() {
    // The client's message: op at word0, the 32-byte ServiceName name
    // across words1..4, byte_len at word5, length 6.
    let (w0, out) = create_request(b"created.bin", 512);
    assert_eq!(w0, D3_VFS_CREATE);
    assert_eq!(out[2], 6, "CREATE is a six-word message");
    assert_eq!(out[4], D3_VFS_CREATE);
    assert_eq!(out[9], 512, "byte_len is message word5 → out[9]");
    // The name words round-trip to the raw bytes the server decodes
    // (name_from_words: four LE u64s → 32 bytes, first NUL bounds it).
    let mut name_bytes = [0u8; 32];
    for i in 0..4 {
        name_bytes[i * 8..i * 8 + 8].copy_from_slice(&out[5 + i].to_le_bytes());
    }
    let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(32);
    assert_eq!(&name_bytes[..name_len], b"created.bin");
    // Words 6..8 are unused padding — the declared length rides word5
    // only.
    assert_eq!(out[10], 0);
}

#[test]
fn delete_request_wire_shape_is_the_stat_name_shape() {
    let (w0, out) = delete_request(b"created.bin");
    assert_eq!(w0, D3_VFS_DELETE);
    assert_eq!(out[2], 5, "DELETE is a five-word message");
    assert_eq!(out[4], D3_VFS_DELETE);
    let mut name_bytes = [0u8; 32];
    for i in 0..4 {
        name_bytes[i * 8..i * 8 + 8].copy_from_slice(&out[5 + i].to_le_bytes());
    }
    let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(32);
    assert_eq!(&name_bytes[..name_len], b"created.bin");
}

#[test]
fn mutation_tagged_replies_decode_without_aliasing() {
    // A CREATE hit on a minted 512-byte writable regular file.
    let (w0, out) = mutation_reply_event(D3_VFS_CREATE, 1, 512, 1, 1);
    let (created, size, ftype, writable) =
        decode_mutation_reply(w0, &out, D3_VFS_CREATE).unwrap();
    assert_eq!((created, size, ftype, writable), (1, 512, 1, 1));
    // The op tag is the verdict's carrier: a payload field equal to
    // D3_OP_ERR (a 55-byte minted file) still decodes — no aliasing.
    let (w0, out) = mutation_reply_event(D3_VFS_CREATE, 1, D3_OP_ERR, 1, 1);
    assert_eq!(decode_mutation_reply(w0, &out, D3_VFS_CREATE).unwrap().1, D3_OP_ERR);
    // A DELETE hit reports the removed entry's former attributes.
    let (w0, out) = mutation_reply_event(D3_VFS_DELETE, 1, 512, 1, 1);
    let (removed, size, _, _) = decode_mutation_reply(w0, &out, D3_VFS_DELETE).unwrap();
    assert_eq!((removed, size), (1, 512));
    // A mistagged reply (a STAT tag where CREATE was requested) fails
    // closed — the decode binds the reply to its own op.
    let (w0, out) = mutation_reply_event(D3_VFS_STAT, 1, 512, 1, 1);
    assert!(decode_mutation_reply(w0, &out, D3_VFS_CREATE).is_err());
    // A reject answers the clean ERR word — distinct from the tag and
    // from a hang (the recv timeout rides u64::MAX-1).
    let miss = (D3_OP_ERR, wire_out(1, &[D3_OP_ERR, 0, 0, 0, 0, 0, 0, 0]));
    assert!(decode_mutation_reply(miss.0, &miss.1, D3_VFS_DELETE).is_err());
    assert_ne!(miss.0, u64::MAX - 1);
}

#[test]
fn malformed_mutation_requests_fail_the_serve_length_gates() {
    let gate = MountGate::new();
    // A CREATE carrying only the five-word name shape (no byte_len
    // field — a truncated message or a pre-extension client) must be
    // rejected at the length gate, never decode stale register words
    // as a declared size.
    let (_, mut out) = create_request(b"x.bin", 512);
    out[2] = 5;
    assert_eq!(serve_create_reply(&gate, &out, true), D3_OP_ERR);
    out[2] = 0;
    assert_eq!(serve_create_reply(&gate, &out, true), D3_OP_ERR);
    // The full six-word shape reaches the transport.
    let (_, out) = create_request(b"x.bin", 512);
    assert_eq!(serve_create_reply(&gate, &out, true), D3_VFS_CREATE);
    // And a transport-side reject (bad name, duplicate, full table,
    // out-of-bound length, device failure) is a clean ERR.
    assert_eq!(serve_create_reply(&gate, &out, false), D3_OP_ERR);
    // DELETE's gate is five words — the name shape alone.
    let (_, mut out) = delete_request(b"x.bin");
    out[2] = 4;
    assert_eq!(serve_delete_reply(&gate, &out, true), D3_OP_ERR);
    let (_, out) = delete_request(b"x.bin");
    assert_eq!(serve_delete_reply(&gate, &out, true), D3_VFS_DELETE);
    // A name miss answers ERR, never a silent success.
    assert_eq!(serve_delete_reply(&gate, &out, false), D3_OP_ERR);
}

#[test]
fn mutation_ops_fail_closed_while_unmounted() {
    // Both arms sit behind the same mounted gate as every file op: the
    // entry table exists only under a live mount — mints and removes
    // alike answer ERR while unmounted, even for well-formed requests
    // naming a file the disk carries.
    let mut gate = MountGate::new();
    let (_, create_out) = create_request(b"created.bin", 512);
    let (_, delete_out) = delete_request(b"scratch.bin");
    assert_eq!(serve_create_reply(&gate, &create_out, true), D3_VFS_CREATE);
    assert_eq!(serve_delete_reply(&gate, &delete_out, true), D3_VFS_DELETE);
    gate.on_unmount();
    assert_eq!(serve_create_reply(&gate, &create_out, true), D3_OP_ERR);
    assert_eq!(serve_delete_reply(&gate, &delete_out, true), D3_OP_ERR);
    gate.on_remount(true);
    assert_eq!(serve_delete_reply(&gate, &delete_out, true), D3_VFS_DELETE);
}

#[test]
fn mutation_listings_reflect_the_table_after_each_op() {
    // The mutation chain's LIST verifies: serialize the grown and the
    // shrunk tables exactly as the server does and prove the client's
    // record walk sees the minted entry appear and disappear.
    let grown: [(&[u8], u64); 5] = [
        (b"hello.txt", 49),
        (b"about.txt", 57),
        (b"multisector.bin", 768),
        (b"scratch.bin", 512),
        (b"created.bin", 512),
    ];
    let mut payload = vec![0u8; D3_VFS_LIST_MAX_BYTES];
    let len = serialize_listing(&grown, &mut payload);
    assert_eq!(len, 5 * D3_VFS_LIST_ENTRY_BYTES);
    let parsed = parse_listing(&payload[..len]).unwrap();
    assert_eq!(parsed.len(), 5);
    assert_eq!(parsed[4].0, b"created.bin");
    assert_eq!(parsed[4].1, 512);
    // After DELETE the table compacts back to the image's four — the
    // fifth record is simply absent, never a torn tail.
    let shrunk: [(&[u8], u64); 4] = [
        (b"hello.txt", 49),
        (b"about.txt", 57),
        (b"multisector.bin", 768),
        (b"scratch.bin", 512),
    ];
    let len = serialize_listing(&shrunk, &mut payload);
    let parsed = parse_listing(&payload[..len]).unwrap();
    assert_eq!(parsed.len(), 4);
    assert!(parsed.iter().all(|(name, _)| name.as_slice() != b"created.bin"));
>>>>>>> b072ad0 (feat(storage-d2): file mutation ops — CREATE + DELETE over the D3 wire)
}
