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
    D3_VFS_APPEND, D3_VFS_COMPACT, D3_VFS_READ, D3_VFS_REMOUNT, D3_VFS_RENAME,
    D3_VFS_RENAME_REPLACE, D3_VFS_STAGE_BYTES, D3_VFS_STAT, D3_VFS_SYNC, D3_VFS_TRUNCATE,
    D3_VFS_UNMOUNT, D3_VFS_VSTAT, D3_VFS_WCHUNK, D3_VFS_WRITE,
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

    /// The COMPACT arm's gate — `pass_ok` models the transport's
    /// compact_layout verdict: an unmounted server or a refused pass
    /// both answer the clean ERR; only a mounted, completed repack
    /// returns the tagged reply word.
    fn on_compact(&self, pass_ok: bool) -> u64 {
        if self.mounted && pass_ok {
            D3_VFS_COMPACT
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
}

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
        D3_VFS_TRUNCATE,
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
}

// ── Mutation persistence across unmount/remount ──────────────────────────
// The storage-d2 chain's deepest evidence: a CREATED entry must survive a
// real mount teardown. `create_entry`/`delete_entry` persist their
// candidate table into the superblock through the sector writer BEFORE
// the live table commits, so a fresh `BlockVfsTransport::new` probe —
// the vfs_server REMOUNT body — rebuilds it off the device. These tests
// drive the PRODUCTION transport (the `veridian-vfs-proto` crate
// vfs_server itself consumes) over a shared in-memory sector store:
// dropping the transport and mounting again is the host stand-in for
// the wire's UNMOUNT → REMOUNT — a real sector-0 re-probe, never a
// cached table. A persisted form that dropped created entries or let a
// tombstone resurrect would fail these mounts, not the live table.

use std::cell::RefCell;
use std::rc::Rc;
use veridian_vfs_proto::{
    BlockVfsTransport, BufferRef, D1_CREATE_MAX_BYTES, FileMode, OpenFlags, PathRef, ProcessId,
    SeekWhence, VfsClient, VfsError, VfsResult,
};

/// In-memory VRD1FS device shared across mount generations: the
/// persisted superblock at LBA 0 plus each entry's extent, in 512-byte
/// sector slots. `mount()` builds a fresh `BlockVfsTransport` whose
/// sector accessors read and write THIS store — the same closures the
/// provider protocol would stand in front of on the wire.
struct HostImage {
    sectors: Rc<RefCell<Vec<[u8; 512]>>>,
}

impl HostImage {
    /// The deterministic storage-d2 image, byte-identical to
    /// tools/build_d1_disk.py's layout: four entries (hello.txt 49 B,
    /// about.txt 57 B, multisector.bin 768 B, scratch.bin 512 B) with
    /// writable mask bit 3 and tail-packed extents from LBA 1. Each
    /// extent carries a per-file tag byte so a wrong-LBA or stale read
    /// is distinguishable from real content.
    fn seeded() -> Self {
        let mut sectors = vec![[0u8; 512]; 64];
        sectors[0][..8].copy_from_slice(b"VRD1FS\0\0");
        sectors[0][8..12].copy_from_slice(&4u32.to_le_bytes());
        sectors[0][12..16].copy_from_slice(&(1u32 << 3).to_le_bytes());
        let files: [(&[u8], u64, u8); 4] = [
            (b"hello.txt", 49, 0x11),
            (b"about.txt", 57, 0x22),
            (b"multisector.bin", 768, 0x33),
            (b"scratch.bin", 512, 0x44),
        ];
        let mut lba = 1u64;
        for (index, (name, len, tag)) in files.iter().enumerate() {
            let base = 16 + index * 80;
            sectors[0][base..base + name.len()].copy_from_slice(name);
            sectors[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
            sectors[0][base + 72..base + 80].copy_from_slice(&len.to_le_bytes());
            let extent_sectors = len.div_ceil(512) as usize;
            for slot in sectors.iter_mut().skip(lba as usize).take(extent_sectors) {
                slot.fill(*tag);
            }
            lba += extent_sectors as u64;
        }
        Self { sectors: Rc::new(RefCell::new(sectors)) }
    }

    /// Mount a fresh transport over the shared store — the REMOUNT
    /// body: `BlockVfsTransport::new` re-reads and re-validates sector 0
    /// every call, so the mounted table comes off "the device".
    fn mount(
        &self,
    ) -> VfsResult<
        BlockVfsTransport<
            impl FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
            impl FnMut(u64, &[u8]) -> VfsResult<()>,
        >,
    > {
        let read_store = Rc::clone(&self.sectors);
        let write_store = Rc::clone(&self.sectors);
        BlockVfsTransport::new(
            move |lba: u64, count: u64, out: &mut [u8]| -> VfsResult<()> {
                let store = read_store.borrow();
                if out.len() != count as usize * 512 {
                    return Err(VfsError::IoError);
                }
                for (i, dst) in out.chunks_exact_mut(512).enumerate() {
                    let sector = store.get(lba as usize + i).ok_or(VfsError::IoError)?;
                    dst.copy_from_slice(sector);
                }
                Ok(())
            },
            move |lba: u64, data: &[u8]| -> VfsResult<()> {
                let mut store = write_store.borrow_mut();
                if data.is_empty() || data.len() % 512 != 0 {
                    return Err(VfsError::IoError);
                }
                for (i, src) in data.chunks_exact(512).enumerate() {
                    let sector =
                        store.get_mut(lba as usize + i).ok_or(VfsError::IoError)?;
                    sector.copy_from_slice(src);
                }
                Ok(())
            },
        )
    }

    fn sector(&self, lba: usize) -> [u8; 512] {
        self.sectors.borrow()[lba]
    }
}

/// Collect the mounted table the way the wire's LIST backend serializes
/// it: `(name, byte_len)` per entry in superblock order.
fn mounted_listing<F2, G2>(transport: &BlockVfsTransport<F2, G2>) -> Vec<(Vec<u8>, u64)>
where
    F2: FnMut(u64, u64, &mut [u8]) -> VfsResult<()>,
    G2: FnMut(u64, &[u8]) -> VfsResult<()>,
{
    let mut out = Vec::new();
    transport.for_each_entry(|name, byte_len| out.push((name.to_vec(), byte_len)));
    out
}

/// The seed image's four records — the ground truth every remount
/// starts from.
fn image_listing() -> Vec<(Vec<u8>, u64)> {
    vec![
        (b"hello.txt".to_vec(), 49),
        (b"about.txt".to_vec(), 57),
        (b"multisector.bin".to_vec(), 768),
        (b"scratch.bin".to_vec(), 512),
    ]
}

fn path_ref(name: &[u8]) -> PathRef {
    PathRef::new(name.as_ptr() as u64, name.len() as u32)
}

fn buf_ref(buf: &[u8]) -> BufferRef {
    BufferRef::new(buf.as_ptr() as u64, buf.len() as u32)
}

fn buf_ref_mut(buf: &mut [u8]) -> BufferRef {
    BufferRef::new(buf.as_mut_ptr() as u64, buf.len() as u32)
}

/// The payload landed on the first `persist.bin` extent — 96 bytes so
/// its tail occupies [48..96) of the minted sector: the span a skipped
/// zero-fill on the recreate path would surface as stale bytes (the
/// recreated entry reuses the same tail LBA).
const HOST_PERSIST_PATTERN: &[u8; 96] =
    b"VERIDIAN-D3-PERSIST-0 0123456789abcdef0123456789abcdef VERIDIAN-D3-PERSIST-TAIL-0 0123456789abcd";

#[test]
fn created_entry_round_trips_through_the_persisted_superblock() {
    // Candidate-table commit across unmount: the create must land in
    // the persisted superblock, not just the live table — a persisted
    // form that dropped unwritten-but-created entries would remount at
    // four entries.
    let image = HostImage::seeded();
    {
        let mut mounted = image.mount().unwrap();
        mounted.create_entry(b"persist.bin", 512).unwrap();
        assert_eq!(mounted_listing(&mounted).len(), 5);
        // Dropping the transport here is UNMOUNT: only the device —
        // the sector store — survives.
    }
    // REMOUNT: a fresh superblock probe rebuilds the table off the
    // device. The minted entry rides the persisted candidate: tail
    // index, declared length, and the writable bit re-derived at its
    // persisted slot (mask bit 4).
    let mounted = image.mount().unwrap();
    let listed = mounted_listing(&mounted);
    let mut want = image_listing();
    want.push((b"persist.bin".to_vec(), 512));
    assert_eq!(listed, want);
    assert_eq!(mounted.stat_name(b"persist.bin"), Some((512, true)));
    // The persisted superblock itself carries the minted record:
    // entry_count 5, slot 4 holds the name + LBA + length, and the
    // writable mask picked up bit 4 alongside the seed's bit 3.
    let sb = image.sector(0);
    assert_eq!(u32::from_le_bytes(sb[8..12].try_into().unwrap()), 5);
    assert_eq!(u32::from_le_bytes(sb[12..16].try_into().unwrap()), (1 << 3) | (1 << 4));
    assert_eq!(&sb[16 + 4 * 80..16 + 4 * 80 + 11], b"persist.bin");
    assert_eq!(
        u64::from_le_bytes(sb[16 + 4 * 80 + 72..16 + 4 * 80 + 80].try_into().unwrap()),
        512
    );
    // The seed entries' mask bits are untouched by the rebuild.
    assert_eq!(mounted.stat_name(b"hello.txt"), Some((49, false)));
    assert_eq!(mounted.stat_name(b"scratch.bin"), Some((512, true)));
}

#[test]
fn created_file_payload_survives_unmount_remount() {
    // The whole extent must round-trip: the pattern lands through the
    // write path before teardown and reads back byte-exact through a
    // handle minted on the NEW mount.
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        client
            .transport_mut()
            .create_entry(b"persist.bin", 512)
            .unwrap();
        let fd = client
            .open(path_ref(b"persist.bin"), OpenFlags::WRITE, FileMode::empty())
            .unwrap();
        assert_eq!(
            client.write(fd, buf_ref(HOST_PERSIST_PATTERN)).unwrap() as usize,
            HOST_PERSIST_PATTERN.len()
        );
        client.close(fd).unwrap();
    }
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let fd = client
        .open(path_ref(b"persist.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert_eq!(&extent[..HOST_PERSIST_PATTERN.len()], HOST_PERSIST_PATTERN);
    // The create's zero-fill — not a previous occupant's bytes — owns
    // the rest of the declared extent.
    assert!(extent[HOST_PERSIST_PATTERN.len()..].iter().all(|&b| b == 0));
    // The declared length bounds the stream: a second read hits EOF.
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 0);
    client.close(fd).unwrap();
}

#[test]
fn deleted_entry_stays_deleted_across_remount() {
    // Tombstone persistence: DELETE compacts the table AND persists it
    // — the shrunk entry_count is the tombstone. A remount that
    // resurrected the deleted name would mean only the live table
    // shrank.
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        client
            .transport_mut()
            .create_entry(b"persist.bin", 512)
            .unwrap();
        // Land payload bytes so the abandoned extent is provably stale
        // (not just coincidentally zero).
        let fd = client
            .open(path_ref(b"persist.bin"), OpenFlags::WRITE, FileMode::empty())
            .unwrap();
        client.write(fd, buf_ref(HOST_PERSIST_PATTERN)).unwrap();
        client.close(fd).unwrap();
        // A live handle would refuse (Busy) — closed above.
        client.transport_mut().delete_entry(b"persist.bin").unwrap();
        assert_eq!(mounted_listing(client.transport()), image_listing());
    }
    // Fresh probe: four entries, the name resolves nowhere.
    let mounted = image.mount().unwrap();
    assert_eq!(mounted_listing(&mounted), image_listing());
    assert_eq!(mounted.stat_name(b"persist.bin"), None);
    // The persisted superblock says so too — entry_count 4 and the
    // vacated record slot reads zero (the candidate's EMPTY tail).
    let sb = image.sector(0);
    assert_eq!(u32::from_le_bytes(sb[8..12].try_into().unwrap()), 4);
    assert_eq!(u32::from_le_bytes(sb[12..16].try_into().unwrap()), 1 << 3);
    assert!(sb[16 + 4 * 80..16 + 5 * 80].iter().all(|&b| b == 0));
    // The abandoned extent still holds the deleted file's bytes — the
    // format has no free-space map, so delete abandons rather than
    // scrubs (tail allocation only ever grows past them). Unreachable
    // by name; only create's zero-fill keeps them from resurfacing.
    let old_lba = 6; // seed tail end: 1+1+1+2+1 sectors → next free LBA
    assert_eq!(
        &image.sector(old_lba)[..HOST_PERSIST_PATTERN.len()],
        HOST_PERSIST_PATTERN
    );
}

#[test]
fn recreate_same_name_after_delete_mints_a_fresh_tail_entry() {
    // The recreate edge: after DELETE the name carries no lingering
    // tombstone — CREATE at the same name but a NEW byte_len must mint
    // a fresh tail entry (same LBA the victim occupied: tail allocation
    // recomputes over the shrunk table), declared at the new length.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"persist.bin", 512)
        .unwrap();
    let fd = client
        .open(path_ref(b"persist.bin"), OpenFlags::WRITE, FileMode::empty())
        .unwrap();
    client.write(fd, buf_ref(HOST_PERSIST_PATTERN)).unwrap();
    client.close(fd).unwrap();
    // A live handle would refuse the delete (Busy) — closed above.
    client.transport_mut().delete_entry(b"persist.bin").unwrap();

    // Same name, new declared length: the mint succeeds — the deleted
    // name left no tombstone in the live table.
    client
        .transport_mut()
        .create_entry(b"persist.bin", 256)
        .unwrap();
    // Tail position, NEW byte_len, writable bit — not the victim's 512.
    let mut want = image_listing();
    want.push((b"persist.bin".to_vec(), 256));
    assert_eq!(mounted_listing(client.transport()), want);
    assert_eq!(client.transport().stat_name(b"persist.bin"), Some((256, true)));
    // The fresh extent reused the victim's LBA — its zero-fill must
    // have cleared the old payload tail ([48..96) held the pattern).
    let fd = client
        .open(path_ref(b"persist.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 512];
    // Read is bounded by the NEW declared length — a stale 512-byte
    // table entry would answer 512.
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 256);
    assert!(extent[..256].iter().all(|&b| b == 0), "fresh extent must be zero-filled");
    client.close(fd).unwrap();
}

#[test]
fn recreate_on_a_fresh_mount_sees_the_persisted_tail() {
    // Full lifecycle through mount generations: create → remount →
    // delete → remount → recreate at a new length → remount. Every hop
    // re-probes the persisted superblock, so each stage's truth is the
    // device, not a carried-over table.
    let image = HostImage::seeded();
    {
        let mut mounted = image.mount().unwrap();
        mounted.create_entry(b"persist.bin", 512).unwrap();
    }
    {
        let mut mounted = image.mount().unwrap();
        assert_eq!(mounted.stat_name(b"persist.bin"), Some((512, true)));
        mounted.delete_entry(b"persist.bin").unwrap();
    }
    {
        let mut mounted = image.mount().unwrap();
        assert_eq!(mounted_listing(&mounted), image_listing());
        // Recreate off the freshly probed table: same name, new length.
        mounted.create_entry(b"persist.bin", 256).unwrap();
        assert_eq!(mounted.stat_name(b"persist.bin"), Some((256, true)));
    }
    let mounted = image.mount().unwrap();
    let mut want = image_listing();
    want.push((b"persist.bin".to_vec(), 256));
    assert_eq!(mounted_listing(&mounted), want);
    // The recreated record persisted with its new length — and the
    // writable bit rode to its persisted slot.
    let sb = image.sector(0);
    assert_eq!(u32::from_le_bytes(sb[8..12].try_into().unwrap()), 5);
    assert_eq!(u32::from_le_bytes(sb[12..16].try_into().unwrap()), (1 << 3) | (1 << 4));
}

#[test]
fn mutation_requests_stay_gated_across_the_unmount_cycle() {
    // Wire-side mirror: the serve loop's mount gate never lets a
    // mutation reach a dead table — CREATE/DELETE between UNMOUNT and
    // REMOUNT answer the clean ERR, and the ops resume only after the
    // fresh mount's probe lands.
    let mut gate = MountGate::new();
    let (_, create_out) = create_request(b"persist.bin", 512);
    let (_, delete_out) = delete_request(b"persist.bin");
    assert_eq!(serve_create_reply(&gate, &create_out, true), D3_VFS_CREATE);
    assert_eq!(serve_delete_reply(&gate, &delete_out, true), D3_VFS_DELETE);
    assert_eq!(gate.on_unmount(), D3_OP_DONE);
    assert_eq!(serve_create_reply(&gate, &create_out, true), D3_OP_ERR);
    assert_eq!(serve_delete_reply(&gate, &delete_out, true), D3_OP_ERR);
    // A failed probe leaves the gate unmounted — mutations still ERR.
    assert_eq!(gate.on_remount(false), D3_OP_ERR);
    assert_eq!(serve_create_reply(&gate, &create_out, true), D3_OP_ERR);
    assert_eq!(gate.on_remount(true), D3_OP_DONE);
    assert_eq!(serve_create_reply(&gate, &create_out, true), D3_VFS_CREATE);
    assert_eq!(serve_delete_reply(&gate, &delete_out, true), D3_VFS_DELETE);
}

// ── Reopen/write-in-place + open-handle semantics ─────────────────────
// The storage-d2 semantics pins, driven through the PRODUCTION
// `BlockVfsTransport` (the `veridian-vfs-proto` crate vfs_server itself
// consumes) over the shared in-memory sector store — the wire ops map
// 1:1 onto these transport calls (OPEN → client.open, WCHUNK+WRITE →
// stage + client.write, DELETE → delete_entry), so the behaviours below
// ARE the wire behaviours the driver chain observes:
//
// - reopen(WRITE) is bounded write-in-place at offset 0 — the fixed
//   layout has no truncate at all (the TRUNC/APPEND/CREATE flag bits
//   are format-level rejections at open), so a shorter rewrite leaves
//   the previous tail readable past the new prefix: retained content,
//   never a leak — the declared byte_len cannot shrink for it to bleed
//   past.
// - the declared byte_len is the write ceiling, byte-exact — a commit
//   whose end overruns it refuses `NoSpace` and lands nothing; the
//   length never grows.
// - the open table pins at `D1_MAX_OPEN_HANDLES` (16); a close frees
//   the slot for a clean refill.
// - handles are independent — per-handle offsets interleave cleanly
//   and writes land in the committing handle's own extent.
// - DELETE on a live-handled victim refuses `Busy`; the handle keeps
//   reading consistent bytes and the delete succeeds once it closes.

/// A position-tagged extent fill (every byte distinct) — the retained
/// tail checks prove position-exact retention, not just "nonzero".
fn tagged_fill(len: usize, salt: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8) ^ salt).collect()
}

#[test]
fn reopen_for_write_is_in_place_the_declared_tail_is_retained() {
    // Write a full extent, close, reopen WRITE, write a shorter
    // payload: the second open does NOT truncate — the old tail stays
    // readable because the entry's declared length is immutable.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"sem.bin", 512)
        .unwrap();

    let fill = tagged_fill(512, 0xA5);
    let fd = client
        .open(path_ref(b"sem.bin"), OpenFlags::WRITE, FileMode::empty())
        .unwrap();
    assert_eq!(client.write(fd, buf_ref(&fill)).unwrap(), 512);
    client.close(fd).unwrap();

    // Reopen(WRITE) + a shorter write: lands at offset 0, in place.
    let shrt = tagged_fill(32, 0x5A);
    let fd = client
        .open(path_ref(b"sem.bin"), OpenFlags::WRITE, FileMode::empty())
        .unwrap();
    assert_eq!(client.write(fd, buf_ref(&shrt)).unwrap(), 32);
    client.close(fd).unwrap();

    // Readback of the whole declared extent: new prefix + the previous
    // fill's retained tail — the format's pinned semantics.
    let fd = client
        .open(path_ref(b"sem.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert_eq!(&extent[..32], &shrt[..]);
    assert_eq!(
        &extent[32..],
        &fill[32..],
        "tail past the short rewrite is retained content"
    );
    // The declared length never shrank — STAT still reports 512 and a
    // second read hits EOF.
    assert_eq!(client.transport().stat_name(b"sem.bin"), Some((512, true)));
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 0);
    client.close(fd).unwrap();
}

#[test]
fn open_flag_bits_are_format_level_rejections() {
    // TRUNC, APPEND, CREATE are rejected at open on ANY entry — the
    // fixed layout has no truncate path at all, so "reopen-for-write"
    // can only ever mean write-in-place.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    for flags in [
        OpenFlags::WRITE.union(OpenFlags::TRUNC),
        OpenFlags::WRITE.union(OpenFlags::APPEND),
        OpenFlags::WRITE.union(OpenFlags::CREATE),
        // Even a plain flag-only combination: TRUNC alone is still a
        // truncate request.
        OpenFlags::TRUNC,
        OpenFlags::APPEND,
        OpenFlags::CREATE,
    ] {
        assert_eq!(
            client.open(path_ref(b"scratch.bin"), flags, FileMode::empty()),
            Err(VfsError::ReadOnly),
            "flags {:05x}",
            flags.raw()
        );
    }
    // DIRECTORY on a regular file is its own refusal.
    assert_eq!(
        client.open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ.union(OpenFlags::DIRECTORY),
            FileMode::empty()
        ),
        Err(VfsError::NotDirectory)
    );
    // The writable-mask bit still gates write intent independently:
    // WRITE on the unmasked hello.txt is ReadOnly, READ is fine.
    assert_eq!(
        client.open(path_ref(b"hello.txt"), OpenFlags::WRITE, FileMode::empty()),
        Err(VfsError::ReadOnly)
    );
    let fd = client
        .open(path_ref(b"hello.txt"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    client.close(fd).unwrap();
    // And a plain WRITE open on the masked entry still mints a handle.
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::WRITE,
            FileMode::empty(),
        )
        .unwrap();
    client.close(fd).unwrap();
}

#[test]
fn write_past_declared_byte_len_refuses_byte_exact() {
    // The write ceiling is the declared byte_len: a commit ending one
    // byte past it refuses `NoSpace` and lands nothing — the length
    // never grows and the device is untouched.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"sem.bin", 512)
        .unwrap();
    let fd = client
        .open(path_ref(b"sem.bin"), OpenFlags::WRITE, FileMode::empty())
        .unwrap();

    // The boundary lands whole: exactly byte_len.
    let fill = tagged_fill(512, 0xA5);
    assert_eq!(client.write(fd, buf_ref(&fill)).unwrap(), 512);
    // The handle's offset is now 512 — one more byte would end at 513.
    let one = tagged_fill(1, 0x11);
    assert_eq!(
        client.write(fd, buf_ref(&one)),
        Err(VfsError::NoSpace),
        "write ending past byte_len refuses"
    );
    // Mid-extent boundary: seek back to 500 — 12 bytes end at exactly
    // 512 (commits), 13 end at 513 (refuses).
    assert_eq!(client.seek(fd, 500, SeekWhence::Set).unwrap(), 500);
    let over = tagged_fill(13, 0x77);
    assert_eq!(client.write(fd, buf_ref(&over)), Err(VfsError::NoSpace));
    let fit = tagged_fill(12, 0x77);
    assert_eq!(client.write(fd, buf_ref(&fit)).unwrap(), 12);
    client.close(fd).unwrap();

    // byte_len never grew, and the refused writes landed nothing: the
    // extent is fill[0..500] + fit[0..12] at the tail.
    assert_eq!(client.transport().stat_name(b"sem.bin"), Some((512, true)));
    let fd = client
        .open(path_ref(b"sem.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert_eq!(&extent[..500], &fill[..500]);
    assert_eq!(&extent[500..512], &fit[..]);
    client.close(fd).unwrap();
}

#[test]
fn the_handle_table_pins_at_sixteen_and_close_frees_the_slot() {
    // D1_MAX_OPEN_HANDLES (16) is the wire's simultaneous-open bound:
    // the 17th open answers TooManyOpenFiles (the serve loop's ERR),
    // a close frees the slot, and the freed slot refills cleanly.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);

    let mut fds = Vec::new();
    for _ in 0..16 {
        fds.push(
            client
                .open(path_ref(b"scratch.bin"), OpenFlags::READ, FileMode::empty())
                .unwrap(),
        );
    }
    // All distinct — handles are independent slots, not aliases.
    for (i, a) in fds.iter().enumerate() {
        for b in &fds[i + 1..] {
            assert_ne!(a, b);
        }
    }
    // Lowest-slot fd allocation keeps every reply below the wire's
    // ERR word (0x37) — a handle can never alias the error reply.
    assert!(fds.iter().all(|fd| fd.0 < D3_OP_ERR as i32));
    assert_eq!(
        client.open(path_ref(b"scratch.bin"), OpenFlags::READ, FileMode::empty()),
        Err(VfsError::TooManyOpenFiles),
        "the 17th simultaneous open refuses"
    );
    // Close frees a slot: the refill open succeeds.
    let freed = fds.pop().unwrap();
    client.close(freed).unwrap();
    let refill = client
        .open(path_ref(b"scratch.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    fds.push(refill);
    for fd in fds {
        client.close(fd).unwrap();
    }
    // Fully drained: another 16 opens succeed — the bound is on
    // simultaneous handles, not a lifetime counter.
    for _ in 0..16 {
        client
            .open(path_ref(b"scratch.bin"), OpenFlags::READ, FileMode::empty())
            .unwrap();
    }
    assert_eq!(
        client.open(path_ref(b"scratch.bin"), OpenFlags::READ, FileMode::empty()),
        Err(VfsError::TooManyOpenFiles)
    );
}

#[test]
fn interleaved_reads_on_two_handles_keep_independent_offsets() {
    // Two live READ handles on different files carry their own offsets:
    // interleaving reads returns each stream's own next bytes — a
    // shared or cross-charged offset would serve the wrong span.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let r_a = client
        .open(
            path_ref(b"multisector.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let r_b = client
        .open(path_ref(b"hello.txt"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut a1 = [0u8; 48];
    let mut b1 = [0u8; 48];
    let mut a2 = [0u8; 48];
    assert_eq!(client.read(r_a, buf_ref_mut(&mut a1)).unwrap(), 48);
    assert_eq!(client.read(r_b, buf_ref_mut(&mut b1)).unwrap(), 48);
    assert_eq!(client.read(r_a, buf_ref_mut(&mut a2)).unwrap(), 48);
    // The host image's extents are tag-filled: multisector.bin carries
    // 0x33, hello.txt 0x11. The sharper offset pin is hello.txt's
    // length — 49 bytes — so r_b's next read must return exactly ONE
    // byte (offset 48 → EOF at 49): a shared offset parked at 96 would
    // answer 0, and an unadvanced one 48.
    assert!(a1.iter().all(|&b| b == 0x33));
    assert!(b1.iter().all(|&b| b == 0x11));
    assert!(a2.iter().all(|&b| b == 0x33));
    let mut b2 = [0u8; 48];
    assert_eq!(client.read(r_b, buf_ref_mut(&mut b2)).unwrap(), 1);
    assert_eq!(b2[0], 0x11);
    assert_eq!(client.read(r_b, buf_ref_mut(&mut b2)).unwrap(), 0);
    client.close(r_a).unwrap();
    client.close(r_b).unwrap();
}

#[test]
fn writes_through_two_handles_land_in_their_own_extents() {
    // Two live WRITE handles on two writable entries: each stream lands
    // in the committing handle's own extent — bytes never cross files
    // and a third file's extent is untouched.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"mixa.bin", 512)
        .unwrap();
    let h_a = client
        .open(path_ref(b"mixa.bin"), OpenFlags::WRITE, FileMode::empty())
        .unwrap();
    let h_b = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::WRITE,
            FileMode::empty(),
        )
        .unwrap();
    let a_bytes = tagged_fill(96, 0x33);
    let b_bytes = tagged_fill(48, 0x66);
    // Interleave the two writes at the call granularity.
    assert_eq!(client.write(h_a, buf_ref(&a_bytes)).unwrap(), 96);
    assert_eq!(client.write(h_b, buf_ref(&b_bytes)).unwrap(), 48);
    client.close(h_a).unwrap();
    client.close(h_b).unwrap();

    let h_a = client
        .open(path_ref(b"mixa.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(h_a, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert_eq!(&extent[..96], &a_bytes[..]);
    assert!(
        extent[96..].iter().all(|&b| b == 0),
        "created extents are zero-filled — mixa's tail"
    );
    client.close(h_a).unwrap();

    let h_b = client
        .open(path_ref(b"scratch.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(h_b, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert_eq!(&extent[..48], &b_bytes[..]);
    // scratch.bin's seeded tail tag (0x44) survives past the write —
    // write-in-place never disturbs bytes past the span.
    assert!(extent[48..].iter().all(|&b| b == 0x44));
    client.close(h_b).unwrap();

    // And a bystander file is byte-identical to its seeded tag fill.
    let h_c = client
        .open(path_ref(b"hello.txt"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut hello = [0u8; 49];
    assert_eq!(client.read(h_c, buf_ref_mut(&mut hello)).unwrap(), 49);
    assert!(hello.iter().all(|&b| b == 0x11));
    client.close(h_c).unwrap();
}

#[test]
fn delete_with_live_handle_refuses_and_the_handle_stays_consistent() {
    // A live handle on the delete victim refuses Busy: the entry is
    // never shifted under it, reads stay consistent, and the delete
    // succeeds once the handle closes.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"sem.bin", 512)
        .unwrap();
    let fill = tagged_fill(96, 0x33);
    let fd = client
        .open(path_ref(b"sem.bin"), OpenFlags::WRITE, FileMode::empty())
        .unwrap();
    client.write(fd, buf_ref(&fill)).unwrap();
    client.close(fd).unwrap();

    // Open a READ handle on the victim, then delete: Busy.
    let held = client
        .open(path_ref(b"sem.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    assert_eq!(
        client.transport_mut().delete_entry(b"sem.bin"),
        Err(VfsError::Busy)
    );
    // The refused delete changed nothing: the live handle still reads
    // the entry's full content — consistent post-refusal.
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(held, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert_eq!(&extent[..96], &fill[..]);
    assert!(extent[96..].iter().all(|&b| b == 0));
    // The name still resolves — the entry is fully live.
    assert_eq!(client.transport().stat_name(b"sem.bin"), Some((512, true)));
    // Close frees the victim: the delete now succeeds and the name is
    // gone from the mounted table.
    client.close(held).unwrap();
    assert_eq!(
        client.transport_mut().delete_entry(b"sem.bin"),
        Ok((512, true))
    );
    assert_eq!(client.transport().stat_name(b"sem.bin"), None);
    assert_eq!(mounted_listing(client.transport()), image_listing());
}

#[test]
fn delete_reindexes_handles_on_later_entries() {
    // Handles on entries AFTER the victim survive the compaction: they
    // re-index and still name their own file — the delete never
    // orphans a surviving open into aliasing the wrong extent.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"first.bin", 512)
        .unwrap();
    client
        .transport_mut()
        .create_entry(b"second.bin", 512)
        .unwrap();
    let payload = tagged_fill(64, 0x99);
    let fd = client
        .open(path_ref(b"second.bin"), OpenFlags::WRITE, FileMode::empty())
        .unwrap();
    client.write(fd, buf_ref(&payload)).unwrap();
    client.close(fd).unwrap();

    // Hold a handle on second.bin (the tail entry), delete first.bin.
    let survivor = client
        .open(path_ref(b"second.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    assert_eq!(
        client.transport_mut().delete_entry(b"first.bin"),
        Ok((512, true))
    );
    // The survivor handle still names second.bin — its bytes come back.
    let mut extent = [0xEEu8; 512];
    assert_eq!(
        client.read(survivor, buf_ref_mut(&mut extent)).unwrap(),
        512
    );
    assert_eq!(&extent[..64], &payload[..]);
    assert!(extent[64..].iter().all(|&b| b == 0));
    client.close(survivor).unwrap();
    // The compacted table lists second.bin at the tail slot.
    let mut want = image_listing();
    want.push((b"second.bin".to_vec(), 512));
    assert_eq!(mounted_listing(client.transport()), want);
}

// ── Wire mirrors for the semantics pins ──────────────────────────────
// The serve-loop arms these tests model: OPEN decodes the optional
// flags word only when the received length carries it (5-word = the
// pre-extension READ-only shape); WRITE commits only when `len` fits
// the stage AND the staged coverage — the transport's own verdict
// (writable bit, byte_len ceiling) maps to DONE/ERR behind that gate.

/// Mirror of the serve loop's D3_VFS_OPEN flags decode: the flags word
/// is message word5 (`out[9]`) and is only read when the received
/// length reaches six words — anything shorter is the pre-extension
/// READ-only open.
fn serve_open_flags(out: &[u64; 16]) -> OpenFlags {
    if out[2] >= 6 {
        OpenFlags::from(out[9] as u32)
    } else {
        OpenFlags::READ
    }
}

/// Mirror of the serve loop's D3_VFS_WRITE verdict: the commit is
/// gated on `len <= D3_VFS_STAGE_BYTES && len <= staged` before the
/// transport's write is even consulted; a transport verdict then maps
/// all-or-error onto DONE/ERR, and a short write (bytes != len) is ERR.
fn serve_write_reply(mounted: bool, staged: usize, len: usize, verdict: Result<u32, ()>) -> u64 {
    if !mounted || len > D3_VFS_STAGE_BYTES || len > staged {
        return D3_OP_ERR;
    }
    match verdict {
        Ok(bytes) if bytes as usize == len => D3_OP_DONE,
        _ => D3_OP_ERR,
    }
}

#[test]
fn serve_open_decodes_the_flags_word_only_at_full_length() {
    // Five-word OPEN (pre-extension): no flags word is read at all —
    // a stale register value at out[9] can never inject TRUNC bits.
    let mut out = wire_out(5, &[D3_VFS_OPEN, 1, 2, 3, 4, u64::MAX, 0, 0]);
    assert_eq!(serve_open_flags(&out), OpenFlags::READ);
    // Six-word OPEN carries the raw flag bits, masked to 0x03FF: a
    // WRITE|TRUNC request (0x12) decodes is_truncate — the transport
    // then refuses it ReadOnly — and an over-wide word (0xFFFF) masks
    // down inside the defined flag space. Note 0x0400 (DIRECTORY) sits
    // ABOVE the 0x03FF mask, so a wire flags word can never request it:
    // the masked value keeps TRUNC+APPEND (both refusals) but drops
    // DIRECTORY.
    out = wire_out(6, &[D3_VFS_OPEN, 1, 2, 3, 4, 0x12, 0, 0]);
    let flags = serve_open_flags(&out);
    assert!(flags.is_writable());
    assert!(flags.is_truncate());
    out = wire_out(6, &[D3_VFS_OPEN, 1, 2, 3, 4, 0xFFFF, 0, 0]);
    let flags = serve_open_flags(&out);
    assert_eq!(flags.raw(), 0x03FF);
    assert!(flags.is_truncate() && flags.is_append());
    assert!(!flags.is_directory(), "0x0400 is above the wire mask");
}

#[test]
fn serve_write_commit_maps_every_refusal_to_err() {
    // The commit arm is all-or-error: DONE only when the transport
    // reports exactly `len` bytes landed.
    // Gate failures first — before the transport is consulted.
    assert_eq!(serve_write_reply(false, 2048, 512, Ok(512)), D3_OP_ERR);
    assert_eq!(serve_write_reply(true, 48, 96, Ok(96)), D3_OP_ERR);
    assert_eq!(
        serve_write_reply(true, 2048, D3_VFS_STAGE_BYTES + 1, Ok(0)),
        D3_OP_ERR
    );
    // Transport-level refusals (NoSpace on the byte_len ceiling,
    // ReadOnly on the mask bit, BadHandle) all surface as ERR.
    assert_eq!(serve_write_reply(true, 528, 513, Err(())), D3_OP_ERR);
    // A hypothetical short write can never masquerade as DONE.
    assert_eq!(serve_write_reply(true, 528, 512, Ok(256)), D3_OP_ERR);
    // The boundary itself: staged coverage at exactly len commits.
    assert_eq!(serve_write_reply(true, 512, 512, Ok(512)), D3_OP_DONE);
}

// ── Round-2: grow-append, STAT handle count, volume stat ─────────────
// The round-2 surface, driven through the PRODUCTION transport like the
// semantics pins above: `append_entry` is the D3_VFS_APPEND commit's
// backend (name-addressed grow — VRD1FS length mutation is a table op,
// never a handle-offset trick), `stat_name_full` feeds the STAT reply's
// word5, and `volume_stat` feeds D3_VFS_VSTAT. The ordering contract the
// wire relies on — payload lands in the grown span BEFORE the candidate
// superblock persists through the writer, live table commits last — is
// the same discipline create/delete already prove on this rig.

/// Sector-0 byte offset of the round-2 `total_sectors` field
/// (16 + 6*80 — the superblock's post-table extension word).
const HOST_TOTAL_SECTORS_OFFSET: usize = 496;

/// Write the extension field into the shared store and remount — the
/// persisted superblock carries it, so the mount probe reads it back.
fn reseed_total_sectors(image: &HostImage, total: u64) {
    image.sectors.borrow_mut()[0][HOST_TOTAL_SECTORS_OFFSET..HOST_TOTAL_SECTORS_OFFSET + 8]
        .copy_from_slice(&total.to_le_bytes());
}

#[test]
fn append_grows_the_declared_length_and_lands_at_the_old_end() {
    // scratch.bin (the writable seed at the tail): 512 bytes of the
    // seeded tag fill. Appending 100 bytes grows byte_len to 612, lands
    // the payload at file offset 512 (the old end), and the span's
    // RMW/direct-write path leaves the head byte-exact.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);

    let payload = tagged_fill(100, 0x5A);
    let new_len = client
        .transport_mut()
        .append_entry(b"scratch.bin", &payload)
        .unwrap();
    assert_eq!(new_len, 612);
    assert_eq!(
        client.transport().stat_name(b"scratch.bin"),
        Some((612, true))
    );

    // Byte-exact readback across the grown boundary: bytes [0..512)
    // are the seeded extent, [512..612) are the appended payload.
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 612];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 612);
    assert!(
        extent[..512].iter().all(|&b| b == 0x44),
        "head of the grown file keeps the seeded extent byte-exact"
    );
    assert_eq!(&extent[512..], &payload[..], "payload at the old end");
    // EOF moved with the grow.
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 0);
    client.close(fd).unwrap();
}

#[test]
fn append_offset_math_is_the_old_byte_len_not_a_sector_boundary() {
    // The append lands at byte_len exactly — not at the next sector.
    // Create a 512-byte entry, then append a sub-sector payload: the
    // grown tail shares the minted sector, and a second append lands
    // directly behind it.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"math.bin", 512)
        .unwrap();

    let first = tagged_fill(40, 0x11);
    assert_eq!(
        client
            .transport_mut()
            .append_entry(b"math.bin", &first)
            .unwrap(),
        552
    );
    let second = tagged_fill(24, 0x22);
    assert_eq!(
        client
            .transport_mut()
            .append_entry(b"math.bin", &second)
            .unwrap(),
        576
    );
    let fd = client
        .open(path_ref(b"math.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0u8; 576];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 576);
    assert_eq!(&extent[512..552], &first[..], "first append at 512");
    assert_eq!(&extent[552..576], &second[..], "second append at 552");
    client.close(fd).unwrap();
}

#[test]
fn append_refuses_past_the_file_bound_and_a_neighbors_extent() {
    // Two refusal classes, both before a byte moves:
    // (a) byte_len + len > D1_CREATE_MAX_BYTES → FileTooLarge, and
    // (b) a grow whose new extent intersects a live neighbour → NoSpace
    // — only the tail-most entry (or one growing into an abandoned
    // gap) can ever grow under monotone tail allocation.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"a.bin", 512)
        .unwrap();
    client
        .transport_mut()
        .create_entry(b"b.bin", 512)
        .unwrap();
    // a.bin sits below b.bin at the tail: any grow lands in b.bin's
    // extent.
    let one = tagged_fill(1, 0x77);
    assert_eq!(
        client.transport_mut().append_entry(b"a.bin", &one),
        Err(VfsError::NoSpace),
        "grow into the neighbour's extent refuses"
    );
    // The tail-most entry still grows — its new sectors are unclaimed.
    assert_eq!(
        client.transport_mut().append_entry(b"b.bin", &one).unwrap(),
        513
    );
    // (a) The single-file bound: D1_CREATE_MAX_BYTES - 513 + 1 crosses
    // it; the boundary itself still commits.
    let to_bound = (D1_CREATE_MAX_BYTES - 513) as usize;
    let big = tagged_fill(to_bound + 1, 0x33);
    assert_eq!(
        client.transport_mut().append_entry(b"b.bin", &big),
        Err(VfsError::FileTooLarge),
        "grow past D1_CREATE_MAX_BYTES refuses"
    );
    let exact = tagged_fill(to_bound, 0x33);
    assert_eq!(
        client.transport_mut().append_entry(b"b.bin", &exact).unwrap(),
        D1_CREATE_MAX_BYTES
    );
    // Refusals landed nothing: a.bin still reads its minted extent and
    // b.bin grew exactly as reported.
    assert_eq!(
        client.transport().stat_name(b"a.bin"),
        Some((512, true))
    );
    assert_eq!(
        client.transport().stat_name(b"b.bin"),
        Some((D1_CREATE_MAX_BYTES, true))
    );
}

#[test]
fn append_refuses_readonly_and_missing_names() {
    // The mask bit gates append exactly like handle writes: an
    // unmasked entry is ReadOnly, an unknown name is NotFound — both
    // fail before a sector moves.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let payload = tagged_fill(8, 0x99);
    assert_eq!(
        client.transport_mut().append_entry(b"hello.txt", &payload),
        Err(VfsError::ReadOnly)
    );
    assert_eq!(
        client.transport_mut().append_entry(b"absent.bin", &payload),
        Err(VfsError::NotFound)
    );
    assert_eq!(
        client.transport().stat_name(b"hello.txt"),
        Some((49, false)),
        "a refused grow never touches the table"
    );
}

#[test]
fn appended_growth_persists_through_remount_and_handles_see_it() {
    // The candidate superblock persists before the live table commits:
    // a fresh mount re-reads the GROWN byte_len from the device. And a
    // handle open across the append observes the grown ceiling — the
    // handle re-resolves its entry per op (POSIX append visibility).
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        let payload = tagged_fill(48, 0xCC);
        assert_eq!(
            client
                .transport_mut()
                .append_entry(b"scratch.bin", &payload)
                .unwrap(),
            560
        );
        // The persisted superblock carries the grown length already.
        let sector0 = image.sector(0);
        let len_off = 16 + 3 * 80 + 72; // entry 3 (scratch.bin) byte_len
        assert_eq!(
            u64::from_le_bytes(sector0[len_off..len_off + 8].try_into().unwrap()),
            560
        );
    }
    // Remount (drop + re-probe): the grown entry survives off disk.
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(8), mounted);
    assert_eq!(
        client.transport().stat_name(b"scratch.bin"),
        Some((560, true))
    );
    // And the write ceiling moved with it: a handle write ending at
    // 560 commits where the old 512 bound would have refused.
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::WRITE,
            FileMode::empty(),
        )
        .unwrap();
    assert_eq!(client.seek(fd, 512, SeekWhence::Set).unwrap(), 512);
    let tail = tagged_fill(48, 0xDD);
    assert_eq!(client.write(fd, buf_ref(&tail)).unwrap(), 48);
    client.close(fd).unwrap();
}

#[test]
fn stat_reports_the_live_open_handle_count() {
    // stat_name_full's third field is the STAT reply's word5 — the
    // entry's live handle count, tracked as handles open and close.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"sem.bin", 512)
        .unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"sem.bin"),
        Some((512, true, 0))
    );
    let fd1 = client
        .open(path_ref(b"sem.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let fd2 = client
        .open(
            path_ref(b"sem.bin"),
            OpenFlags::WRITE,
            FileMode::empty(),
        )
        .unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"sem.bin"),
        Some((512, true, 2))
    );
    client.close(fd1).unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"sem.bin"),
        Some((512, true, 1))
    );
    client.close(fd2).unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"sem.bin"),
        Some((512, true, 0))
    );
    // Handles on OTHER entries do not leak into the count.
    let other = client
        .open(
            path_ref(b"hello.txt"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"sem.bin"),
        Some((512, true, 0))
    );
    client.close(other).unwrap();
}

#[test]
fn volume_stat_reports_tail_allocation_and_recorded_capacity() {
    // The seeded image carries no extension field — total_sectors
    // mounts as 0 ("capacity unknown", never a fabricated bound) while
    // the tail high-water and file-byte sums report the live layout.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let (entries, tail_lba, file_bytes, total, open) = mounted.volume_stat();
    assert_eq!(entries, 4);
    assert_eq!(tail_lba, 6, "extents claim sectors 1..6");
    assert_eq!(file_bytes, 49 + 57 + 768 + 512);
    assert_eq!(total, 0, "pre-extension image: capacity unknown");
    assert_eq!(open, 0);
    drop(mounted);

    // The extension field rides the persisted superblock: seed it the
    // way tools/build_d1_disk.py now does, remount, and the probe
    // reports capacity + free tail honestly.
    reseed_total_sectors(&image, 64);
    let mounted = image.mount().unwrap();
    let (_, tail_lba, _, total, _) = mounted.volume_stat();
    assert_eq!(total, 64);
    assert_eq!(tail_lba, 6);
    assert_eq!(total - tail_lba, 58, "free tail = capacity - high-water");
}

#[test]
fn append_grow_moves_the_tail_high_water() {
    // volume_stat's tail_lba is the allocation high-water the wire's
    // df line renders: creating at the tail claims a sector, and a
    // grow that crosses a sector boundary claims the next.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"tail.bin", 512)
        .unwrap();
    let (_, tail, _, _, _) = client.transport().volume_stat();
    assert_eq!(tail, 7);
    let cross = tagged_fill(1, 0x55);
    client
        .transport_mut()
        .append_entry(b"tail.bin", &cross)
        .unwrap();
    let (_, tail, _, _, _) = client.transport().volume_stat();
    assert_eq!(tail, 8, "the 513th byte claims a second sector");
}

#[test]
fn append_commit_wire_shape_mirrors_the_stage_gate() {
    // The wire arm's commit gate — identical coverage discipline to
    // WRITE: the staged length must cover the commit's declared len,
    // and len must fit the stage. Model: (staged, len) → commit ok.
    let commit_ok = |staged: usize, len: usize| -> bool {
        len <= D3_VFS_STAGE_BYTES && len <= staged
    };
    assert!(commit_ok(48, 48));
    assert!(commit_ok(0, 0), "a zero-length append is a metadata no-op");
    assert!(!commit_ok(47, 48), "a dropped byte dooms the commit");
    assert!(!commit_ok(2048, D3_VFS_STAGE_BYTES + 1));
    // The request layout shares CREATE's: name words 1..5, len at
    // word 5 — a short request (out[2] < 6) is refused before decode.
    let short = wire_out(5, &[D3_VFS_APPEND, 1, 2, 3, 4, 0xFFFF, 0, 0]);
    let full = wire_out(6, &[D3_VFS_APPEND, 1, 2, 3, 4, 100, 0, 0]);
    assert!(short[2] < 6, "short request never decodes the len word");
    assert_eq!(full[9], 100, "word5 carries the staged length");
}

#[test]
fn vstat_reply_fields_decode_on_the_stat_word_shape() {
    // The D3_VFS_VSTAT reply is one 8-word tagged message
    // [VSTAT, entry_count, tail_lba, file_bytes, total_sectors,
    // open_handles, 0, 0] — the same fixed field shape STAT uses, so a
    // word0 echo can never alias D3_OP_ERR/D3_OP_DONE whatever the
    // payload carries, and `total_sectors = 0` decodes verbatim as the
    // pre-extension "capacity unknown" sentinel. (wire_out lands the
    // message words at out[4..12].)
    let out = wire_out(8, &[D3_VFS_VSTAT, 5, 9, 1898, 16384, 3, 0, 0]);
    let w0 = out[4];
    assert_eq!(w0, D3_VFS_VSTAT);
    assert_ne!(w0, D3_OP_ERR);
    assert_ne!(w0, D3_OP_DONE);
    assert_eq!(out[5], 5, "entry_count");
    assert_eq!(out[6], 9, "tail_lba — allocation high-water");
    assert_eq!(out[7], 1898, "file_bytes — summed declared lengths");
    assert_eq!(out[8], 16384, "total_sectors — recorded device extent");
    assert_eq!(out[9], 3, "open_handles");
    // The pre-extension sentinel decodes as unknown, never zero-free.
    let out = wire_out(8, &[D3_VFS_VSTAT, 4, 6, 1386, 0, 0, 0, 0]);
    assert_eq!(out[8], 0, "0 = capacity unknown, not zero sectors");
}

// -- Rename: the inline-name metadata op (storage-d2-shell r5) ------
// `mv` rides D3_VFS_RENAME - a pure metadata op on the mounted layout:
// the candidate table rewrites the victim's inline 64-byte name field,
// the superblock persists through the sector writer, THEN the live
// table commits. No extent moves: tail_lba and the summed file bytes
// are identical before and after, a live handle keeps its stable slot
// index, and a REMOUNT re-probe sees the new name off the device. The
// destination name rides the WCHUNK stage - two names can never fit
// one 8-word message.

#[test]
fn rename_rewrites_the_inline_name_and_persists_across_a_remount() {
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        assert_eq!(
            client
                .transport_mut()
                .rename_entry(b"hello.txt", b"greeting.txt"),
            Ok((49, false))
        );
        // Slot order unchanged - the rename is a rewrite in place.
        let mut want = image_listing();
        want[0] = (b"greeting.txt".to_vec(), 49);
        assert_eq!(mounted_listing(client.transport()), want);
        // The new name resolves; the old is gone from the live table.
        assert_eq!(
            client.transport().stat_name(b"greeting.txt"),
            Some((49, false))
        );
        assert_eq!(client.transport().stat_name(b"hello.txt"), None);
        // The extent never moved: the same tag bytes answer under the
        // new name, byte-exact.
        let fd = client
            .open(
                path_ref(b"greeting.txt"),
                OpenFlags::READ,
                FileMode::empty(),
            )
            .unwrap();
        let mut extent = [0xEEu8; 512];
        assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 49);
        assert!(extent[..49].iter().all(|&b| b == 0x11));
        client.close(fd).unwrap();
        // The persisted superblock carries the new inline name at the
        // same slot - the old name is gone from sector 0 entirely.
        let sb = image.sector(0);
        assert_eq!(&sb[16..16 + 12], b"greeting.txt");
        assert_eq!(&sb[16 + 12..16 + 64], &[0u8; 52][..]);
    }
    // REMOUNT: the renamed record comes off the device - the new name,
    // the same slot order, the same declared length and writable bit.
    let mounted = image.mount().unwrap();
    let mut want = image_listing();
    want[0] = (b"greeting.txt".to_vec(), 49);
    assert_eq!(mounted_listing(&mounted), want);
    assert_eq!(mounted.stat_name(b"greeting.txt"), Some((49, false)));
    assert_eq!(mounted.stat_name(b"hello.txt"), None);
}

#[test]
fn rename_moves_no_extent_and_no_tail_water() {
    // `df`'s high-water and the byte sums are identical around a
    // rename - the metadata op claims nothing, and even a multi-sector
    // victim keeps its LBA start.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let before = client.transport().volume_stat();
    client
        .transport_mut()
        .rename_entry(b"multisector.bin", b"multi.bin")
        .unwrap();
    let after = client.transport().volume_stat();
    assert_eq!(
        before, after,
        "entries/tail/file_bytes/total/handles identical around a rename"
    );
    // The persisted LBA start at the renamed slot is untouched - only
    // the 64-byte name field changed.
    let sb = image.sector(0);
    let base = 16 + 2 * 80;
    let lba = u64::from_le_bytes(sb[base + 64..base + 72].try_into().unwrap());
    assert_eq!(lba, 3, "multisector.bin still claims LBAs 3..5");
    let len = u64::from_le_bytes(sb[base + 72..base + 80].try_into().unwrap());
    assert_eq!(len, 768);
}

#[test]
fn rename_to_an_existing_name_is_refused_and_the_table_is_untouched() {
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(
        client
            .transport_mut()
            .rename_entry(b"hello.txt", b"about.txt"),
        Err(VfsError::AlreadyExists)
    );
    // Self-rename refuses through the same gate - the destination
    // resolves, to the source itself.
    assert_eq!(
        client
            .transport_mut()
            .rename_entry(b"hello.txt", b"hello.txt"),
        Err(VfsError::AlreadyExists)
    );
    // A missing source is NotFound.
    assert_eq!(
        client
            .transport_mut()
            .rename_entry(b"ghost.bin", b"new.bin"),
        Err(VfsError::NotFound)
    );
    // A name the format refuses (embedded '/') is InvalidInput.
    assert_eq!(
        client
            .transport_mut()
            .rename_entry(b"hello.txt", b"a/b"),
        Err(VfsError::InvalidInput)
    );
    // Candidates rejected before the persist never dirty the device:
    // the live listing is the seed's and a remount agrees.
    assert_eq!(mounted_listing(client.transport()), image_listing());
    drop(client);
    let mounted = image.mount().unwrap();
    assert_eq!(mounted_listing(&mounted), image_listing());
}

#[test]
fn rename_preserves_an_open_handles_stable_slot() {
    // The entry keeps its table index - a live READ handle opened on
    // the old name still streams the same extent after the rename (no
    // busy-refusal needed: handles are slot-indexed, not name-indexed),
    // and the open-handle count follows the entry to its new name.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let held = client
        .open(path_ref(b"about.txt"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    client
        .transport_mut()
        .rename_entry(b"about.txt", b"renamed.txt")
        .unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"renamed.txt"),
        Some((57, false, 1)),
        "the handle count follows the entry to its new name"
    );
    assert_eq!(client.transport().stat_name(b"about.txt"), None);
    // The held handle still reads its own file - the slot kept it.
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(held, buf_ref_mut(&mut extent)).unwrap(), 57);
    assert!(extent[..57].iter().all(|&b| b == 0x22));
    client.close(held).unwrap();
    assert_eq!(
        client.transport().stat_name_full(b"renamed.txt"),
        Some((57, false, 0))
    );
}

#[test]
fn rename_commit_wire_shape_mirrors_the_stage_gate() {
    // The wire arm's commit gate - identical coverage discipline to
    // APPEND's staged payload, but the stage carries the destination
    // NAME: the staged bytes must cover the commit's declared len, and
    // len must fit the 32-byte ServiceName bound - a longer name could
    // be committed but no name-addressed op could ever reach it again.
    let commit_ok = |staged: usize, len: usize| -> bool {
        len > 0 && len <= 32 && len <= staged
    };
    assert!(commit_ok(9, 9));
    assert!(commit_ok(48, 32), "a full chunk covers the name bound");
    assert!(!commit_ok(8, 9), "a dropped byte dooms the commit");
    assert!(!commit_ok(48, 33), "a >32 name could never be addressed");
    assert!(!commit_ok(48, 0), "an empty name refuses");
    // The request shares CREATE's layout - source-name words 1..5,
    // dst-name length at word 5; a short request (out[2] < 6) is
    // refused before decode.
    let short = wire_out(5, &[D3_VFS_RENAME, 1, 2, 3, 4, 9, 0, 0]);
    let full = wire_out(6, &[D3_VFS_RENAME, 1, 2, 3, 4, 9, 0, 0]);
    assert!(short[2] < 6, "short request never decodes the len word");
    assert_eq!(full[9], 9, "word5 carries the staged dst-name length");
    // The word0 echo answers the verdict the way APPEND does: the tag
    // is the op, and neither verdict constant aliases it.
    assert_ne!(D3_VFS_RENAME, D3_OP_ERR);
    assert_ne!(D3_VFS_RENAME, D3_OP_DONE);
}

#[test]
fn rename_packing_on_the_spawn_wire_is_src_then_dst_flat() {
    // The spawn-srv pair op's request shape: word1 packs
    // `src_len | dst_len<<32`, words[2..8) carry `src ++ dst` in one
    // 48-byte flat region - the same name+payload shape
    // SPAWN_OP_VFS_WRITE uses, so two 24-byte names fit exactly and the
    // malformed/overage checks mirror it. This mirror pins the packing
    // the shell front-end and the svc decode agree on.
    let pack_lens = |src: usize, dst: usize| -> u64 { src as u64 | ((dst as u64) << 32) };
    assert_eq!(pack_lens(9, 12) & 0xFFFF_FFFF, 9);
    assert_eq!(pack_lens(9, 12) >> 32, 12);
    // Acceptance rule mirrored from spawn_unpack_vfs_pair: both names
    // non-empty and the flat span inside 48 bytes.
    let accept =
        |src: usize, dst: usize| -> bool { src > 0 && dst > 0 && src + dst <= 48 };
    assert!(accept(9, 12));
    assert!(accept(24, 24), "two maximal names fit exactly");
    assert!(!accept(0, 9), "an empty source is malformed");
    assert!(!accept(9, 0), "an empty destination is malformed");
    assert!(!accept(25, 24), "one byte over the flat region refuses");
}

// ── Round-6: in-place rewrite (D3_VFS_TRUNCATE) + rename-over ────────
// The format audit: VRD1FS carries `byte_len` as a plain field of the
// 80-byte superblock entry, so it resizes through the same candidate-
// persist-first ordering CREATE/DELETE/APPEND use — an in-place
// rewrite, never delete+create. A shrink frees nothing the layout can
// express (there is no free-space map: released tail sectors stay
// abandoned inside the allocation high-water exactly like a deleted
// extent); a grow passes the append intersection/device-extent gates
// and zero-fills newly claimed sectors before the table moves. These
// tests drive the PRODUCTION `rewrite_entry`/`rename_entry_over`
// backends over the shared in-memory store.

#[test]
fn rewrite_shrinks_the_declared_length_and_lands_the_payload() {
    // scratch.bin: 512 writable bytes at the tail. A 3-byte rewrite
    // shrinks byte_len to 3, lands the payload at offset 0, and a
    // read past the new length is EOF — the old tail can never leak.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);

    let new_len = client
        .transport_mut()
        .rewrite_entry(b"scratch.bin", b"bye")
        .unwrap();
    assert_eq!(new_len, 3);
    assert_eq!(client.transport().stat_name(b"scratch.bin"), Some((3, true)));

    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 3);
    assert_eq!(&extent[..3], b"bye");
    assert_eq!(
        client.read(fd, buf_ref_mut(&mut extent)).unwrap(),
        0,
        "the shrunk tail is unreachable — EOF at byte_len"
    );
    client.close(fd).unwrap();
    // The persisted superblock already reports the shrink — the
    // transport's persist-first ordering is a real device sector.
    let sb = image.sector(0);
    let base = 16 + 3 * 80;
    let len = u64::from_le_bytes(sb[base + 72..base + 80].try_into().unwrap());
    assert_eq!(len, 3, "persisted byte_len is the shrunk length");
}

#[test]
fn rewrite_shrink_abandons_tail_sectors_inside_the_high_water() {
    // Build a writable interior victim: a.bin claims two tail sectors
    // (LBAs 6..8), filled with a position-tagged payload; b.bin claims
    // the next (the table fills at six). Shrinking a.bin to 4 bytes
    // releases its second sector INTO the high-water: there is no
    // free-space map, so the tail accounting must NOT move (honest
    // abandonment — the same accounting a delete produces).
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"a.bin", 1024)
        .unwrap();
    let payload = tagged_fill(1024, 0x5A);
    client
        .transport_mut()
        .rewrite_entry(b"a.bin", &payload)
        .unwrap();
    client
        .transport_mut()
        .create_entry(b"b.bin", 512)
        .unwrap();
    let before = client.transport().volume_stat();
    assert_eq!(before.0, 6);
    assert_eq!(before.1, 9, "b.bin's extent ends the high-water");

    client
        .transport_mut()
        .rewrite_entry(b"a.bin", b"tiny")
        .unwrap();
    let after = client.transport().volume_stat();
    assert_eq!(
        before.0, after.0,
        "entry count unchanged — in-place, no delete+create"
    );
    assert_eq!(
        before.1, after.1,
        "tail high-water unchanged — the released sector stays inside it"
    );
    assert_eq!(
        before.2 - 1024 + 4,
        after.2,
        "file_bytes drops by exactly the shrunk length"
    );
    // The abandoned sector still holds the payload's tail bytes —
    // unreachable through the name (byte_len is the bound), which is
    // the honest "no free map" state: released, not reclaimed, not
    // zeroed.
    assert_eq!(
        &image.sector(7)[..],
        &payload[512..],
        "the abandoned sector is not zeroed — it is unreachable, not freed"
    );
    // And the name resolves only the shrunk extent: "tiny" then EOF.
    let fd = client
        .open(path_ref(b"a.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 1024];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 4);
    assert_eq!(&extent[..4], b"tiny");
    client.close(fd).unwrap();
}

#[test]
fn rewrite_grows_within_feasibility_and_zero_fills_the_claim() {
    // scratch.bin is the tail-most entry: a rewrite past its sector
    // grows it — newly claimed sectors are zero-filled BEFORE the
    // table moves so a crash between the persist and the payload
    // write can never surface abandoned-extent bytes.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);

    let payload = tagged_fill(600, 0x5A);
    let new_len = client
        .transport_mut()
        .rewrite_entry(b"scratch.bin", &payload)
        .unwrap();
    assert_eq!(new_len, 600);
    assert_eq!(
        client.transport().stat_name(b"scratch.bin"),
        Some((600, true))
    );
    // The grown extent: payload bytes land at offset 0..600 and the
    // claimed-but-unwritten tail [600..1024) is zero — never stale.
    let extent = image.sector(5);
    let extent2 = image.sector(6);
    assert_eq!(&extent[..512], &payload[..512]);
    assert_eq!(&extent2[..88], &payload[512..]);
    assert!(
        extent2[88..].iter().all(|&b| b == 0),
        "grown tail is pre-zeroed — no abandoned bytes surface"
    );
    // The high-water moved to the grown extent's end (LBA 5 + 2).
    let after = client.transport().volume_stat();
    assert_eq!(after.1, 7, "tail claims the grown sector");
}

#[test]
fn rewrite_grow_refuses_a_neighbours_extent_and_the_file_bound() {
    // hello.txt is NOT tail-most: any grow lands in about.txt's
    // extent — NoSpace. And past D1_CREATE_MAX_BYTES is FileTooLarge.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let big = tagged_fill(600, 0x77);
    // mask = 1<<3: only entry index 3 (scratch.bin) is writable — a
    // read-only entry refuses before any sector moves.
    assert_eq!(
        client.transport_mut().rewrite_entry(b"hello.txt", &big),
        Err(VfsError::ReadOnly),
        "the writable-mask bit gates rewrite like every mutation"
    );
    // Grow a non-tail writable entry: create a.bin then b.bin — a.bin
    // is boxed in.
    client
        .transport_mut()
        .create_entry(b"a.bin", 512)
        .unwrap();
    client
        .transport_mut()
        .create_entry(b"b.bin", 512)
        .unwrap();
    assert_eq!(
        client.transport_mut().rewrite_entry(b"a.bin", &big),
        Err(VfsError::NoSpace),
        "grow into the neighbour's extent refuses"
    );
    // Same grow on the tail-most entry commits.
    assert_eq!(
        client.transport_mut().rewrite_entry(b"b.bin", &big).unwrap(),
        600
    );
    // Past the file bound refuses before a sector moves.
    let over = tagged_fill((D1_CREATE_MAX_BYTES + 1) as usize, 0x11);
    assert_eq!(
        client.transport_mut().rewrite_entry(b"b.bin", &over),
        Err(VfsError::FileTooLarge)
    );
    // A name miss is NotFound; the refused candidates never dirtied
    // the persisted table.
    assert_eq!(
        client.transport_mut().rewrite_entry(b"ghost.bin", b"x"),
        Err(VfsError::NotFound)
    );
}

#[test]
fn rewrite_to_zero_truncates_to_empty_and_survives_remount() {
    // A zero-length payload is a real truncate: byte_len 0, reads
    // EOF, the entry keeps its slot and stays mountable.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(
        client.transport_mut().rewrite_entry(b"scratch.bin", &[]).unwrap(),
        0
    );
    assert_eq!(client.transport().stat_name(b"scratch.bin"), Some((0, true)));
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut byte = [0xEEu8; 1];
    assert_eq!(client.read(fd, buf_ref_mut(&mut byte)).unwrap(), 0);
    client.close(fd).unwrap();
    // Remount: the zero-length entry persists — the mount probe
    // tolerates it (zero sectors never intersect).
    drop(client);
    let mounted = image.mount().unwrap();
    let mut listing = Vec::new();
    mounted.for_each_entry(|name, len| listing.push((name.to_vec(), len)));
    assert_eq!(listing.len(), 4);
    assert_eq!(listing[3], (b"scratch.bin".to_vec(), 0));
}

#[test]
fn rewrite_live_handle_observes_the_new_length() {
    // POSIX truncate visibility: a handle open across the rewrite
    // re-resolves byte_len per op — a parked offset past the new
    // length reads EOF and a write refuses the new ceiling.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::RDWR,
            FileMode::empty(),
        )
        .unwrap();
    let mut head = [0u8; 16];
    assert_eq!(client.read(fd, buf_ref_mut(&mut head)).unwrap(), 16);
    client
        .transport_mut()
        .rewrite_entry(b"scratch.bin", b"tiny")
        .unwrap();
    // The handle's offset (16) is past the new byte_len (4): EOF.
    let mut more = [0u8; 16];
    assert_eq!(client.read(fd, buf_ref_mut(&mut more)).unwrap(), 0);
    // A write at the parked offset refuses the shrunk ceiling.
    let word = [0xAAu8; 8];
    assert_eq!(
        client.write(fd, buf_ref(&word)),
        Err(VfsError::NoSpace)
    );
    client.close(fd).unwrap();
}

#[test]
fn rewrite_persists_through_remount_byte_exact() {
    // The deepest evidence: rewrite + drop + fresh mount — the new
    // length AND the new bytes come back off the device.
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        let payload = tagged_fill(700, 0x42);
        client
            .transport_mut()
            .rewrite_entry(b"scratch.bin", &payload)
            .unwrap();
    }
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(
        client.transport().stat_name(b"scratch.bin"),
        Some((700, true))
    );
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 700];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 700);
    let payload = tagged_fill(700, 0x42);
    assert_eq!(&extent[..], &payload[..], "remounted bytes are the rewrite's");
    client.close(fd).unwrap();
}

#[test]
fn rename_over_removes_the_victim_and_keeps_the_src_extent() {
    // rename_entry_over(about.txt -> hello.txt): ONE persisted
    // superblock removes hello.txt AND renames about.txt onto the
    // name — the renamed entry keeps the SOURCE's extent (0x22 tag
    // bytes), the victim's extent is abandoned inside the high-water.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let (len, writable) = client
        .transport_mut()
        .rename_entry_over(b"about.txt", b"hello.txt")
        .unwrap();
    assert_eq!((len, writable), (57, false), "the renamed entry reports the SOURCE's fields");
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"hello.txt".to_vec(), 57),   // src's extent under the dst's name
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    // The name now resolves to the source's bytes (0x22 fill).
    let fd = client
        .open(
            path_ref(b"hello.txt"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 64];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 57);
    assert!(extent[..57].iter().all(|&b| b == 0x22), "dst name carries src's extent");
    client.close(fd).unwrap();
    // Tail accounting: file_bytes dropped by the victim's 49 B; the
    // high-water is unmoved (the victim's extent is abandoned, not
    // freed — there is no free-space map).
    let v = client.transport().volume_stat();
    assert_eq!(v.0, 3);
    assert_eq!(v.1, 6, "tail high-water unmoved by rename-over");
    assert_eq!(v.2, 49 + 57 + 768 + 512 - 49);
    // Remount persists the pair: dst-name content is the src extent.
    drop(client);
    let mounted = image.mount().unwrap();
    let mut listing = Vec::new();
    mounted.for_each_entry(|name, len| listing.push((name.to_vec(), len)));
    assert_eq!(
        listing,
        vec![
            (b"hello.txt".to_vec(), 57),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
}

#[test]
fn rename_over_reindexes_handles_after_the_victim_and_busy_refuses() {
    // A live handle ON the destination refuses Busy — it would alias
    // a shifted entry (the delete gate). A handle on an entry AFTER
    // the victim re-indexes and keeps its extent.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);

    // Busy: scratch.bin's handle (index 3) pins it as a destination.
    let held = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    assert_eq!(
        client
            .transport_mut()
            .rename_entry_over(b"hello.txt", b"scratch.bin"),
        Err(VfsError::Busy),
        "a live handle on the victim refuses the rename-over"
    );
    assert_eq!(mounted_listing(client.transport()), image_listing());

    // The same handle on a non-victim entry survives a rename-over of
    // an EARLIER slot — it re-indexes with the compaction and still
    // reads its own extent.
    client
        .transport_mut()
        .rename_entry_over(b"multisector.bin", b"about.txt")
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(held, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert!(
        extent[..].iter().all(|&b| b == 0x44),
        "the re-indexed handle still reads scratch.bin's extent"
    );
    client.close(held).unwrap();
    // Self-rename under REPLACE is a no-op success (POSIX `mv f f`).
    assert_eq!(
        client
            .transport_mut()
            .rename_entry_over(b"scratch.bin", b"scratch.bin"),
        Ok((512, true))
    );
}

#[test]
fn truncate_commit_wire_shape_and_rename_flag_word() {
    // The TRUNCATE commit mirrors APPEND's staged-stream gate: words
    // [op, name0..3, len] gated on the received length (a 5-word
    // request never decodes), len bounded by the stage and covered by
    // the staged bytes — but the staged bytes are the file's WHOLE
    // new content (len == new byte_len == payload length), and len 0
    // is a legal truncate-to-empty (0 <= staged always covers).
    let commit_ok = |staged: usize, len: usize| -> bool {
        len <= D3_VFS_STAGE_BYTES && len <= staged
    };
    assert!(commit_ok(48, 3), "a short rewrite commits");
    assert!(commit_ok(0, 0), "truncate-to-empty needs no chunks");
    assert!(commit_ok(2016, 2016), "whole-chunk stage coverage");
    assert!(!commit_ok(48, 49), "coverage break refuses");
    assert!(!commit_ok(2048, 2048 + 1), "past the stage bound refuses");
    // The op joins the 0x4x request space without aliasing.
    assert_ne!(D3_VFS_TRUNCATE, D3_VFS_APPEND);
    assert_ne!(D3_VFS_TRUNCATE, D3_VFS_RENAME);
    assert_ne!(D3_VFS_TRUNCATE, D3_OP_ERR);
    assert_ne!(D3_VFS_TRUNCATE, D3_OP_DONE);
    // The RENAME REPLACE flag rides request word6 — gated on the
    // received length like OPEN's flags word, so a 6-word request is
    // the pre-extension rename that refuses every existing dst.
    let without = wire_out(6, &[D3_VFS_RENAME, 1, 2, 3, 4, 9, 0, 0]);
    let with = wire_out(7, &[D3_VFS_RENAME, 1, 2, 3, 4, 9, D3_VFS_RENAME_REPLACE, 0]);
    assert!(without[2] < 7, "6-word request: REPLACE never decodes");
    assert_eq!(with[2], 7);
    assert_eq!(with[10] & D3_VFS_RENAME_REPLACE, D3_VFS_RENAME_REPLACE);
    // The spawn-srv pair wire: word1 bit63 is FORCE — both name
    // lengths stay below 2^31 by construction so the sign bit rides
    // free alongside them.
    let pack = |src: usize, dst: usize, force: bool| -> u64 {
        src as u64 | ((dst as u64) << 32) | ((force as u64) << 63)
    };
    assert_eq!(pack(6, 6, false), 6 | (6u64 << 32));
    assert_eq!((pack(6, 6, true) >> 32) & 0x7FFF_FFFF, 6);
    assert_eq!(pack(6, 6, true) >> 63, 1, "FORCE survives the packing");
    assert_eq!(pack(24, 24, true) >> 63, 1);
}

// ── Reclaim: D3_VFS_COMPACT ────────────────────────────────────────────
// The free-map-less layout's answer to leaked sectors: delete's vacated
// extent, rename-over's victim, a rewrite-shrink's released tail sectors
// all stay abandoned inside the allocation high-water until COMPACT
// repacks every live extent contiguously from LBA 1 through the free
// tail's bounce space. These pin the wire shape, the mount gate, the
// reclaim verdicts, live-file integrity, and the failure disciplines.

#[test]
fn compact_request_wire_shape_is_the_bare_op_and_reply_is_tagged() {
    // Words [op] — no operand decode, like SYNC/VSTAT: a one-word
    // request is the whole message and the tagged reply echoes the op
    // so its payload can never alias ERR/DONE.
    let out = wire_out(1, &[D3_VFS_COMPACT, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(out[4], D3_VFS_COMPACT);
    for op in [
        D3_OP_ERR,
        D3_OP_DONE,
        D3_VFS_SYNC,
        D3_VFS_UNMOUNT,
        D3_VFS_REMOUNT,
        D3_VFS_LIST,
        D3_VFS_STAT,
        D3_VFS_CREATE,
        D3_VFS_DELETE,
        D3_VFS_APPEND,
        D3_VFS_VSTAT,
        D3_VFS_RENAME,
        D3_VFS_TRUNCATE,
        D3_VFS_OPEN,
        D3_VFS_READ,
        D3_VFS_CLOSE,
        D3_VFS_WRITE,
        D3_VFS_WCHUNK,
    ] {
        assert_ne!(D3_VFS_COMPACT, op);
    }
    // The tagged reply: [COMPACT, 1, new_tail, reclaimed, entry_count,
    // 0,0,0] — word0 echoes the request op, word1 is the success tag.
    let reply = wire_out(8, &[D3_VFS_COMPACT, 1, 5, 1, 3, 0, 0, 0]);
    assert_eq!(reply[4], D3_VFS_COMPACT);
    assert_ne!(reply[4], D3_OP_ERR);
    assert_ne!(reply[4], D3_OP_DONE);
    assert_eq!(reply[5], 1, "compacted tag");
    assert_eq!(reply[6], 5, "new_tail_lba field");
    assert_eq!(reply[7], 1, "reclaimed_sectors field");
    assert_eq!(reply[8], 3, "entry_count field");
}

#[test]
fn compact_fails_closed_while_unmounted() {
    // The serve arm's `let Some(client)` gate: unmounted answers the
    // clean ERR — a typed refusal, never a hang and never a
    // fabricated reclaim.
    let mut gate = MountGate::new();
    assert_eq!(gate.on_compact(true), D3_VFS_COMPACT);
    assert_eq!(gate.on_unmount(), D3_OP_DONE);
    assert_eq!(gate.on_compact(true), D3_OP_ERR);
    assert_eq!(gate.on_remount(true), D3_OP_DONE);
    assert_eq!(gate.on_compact(false), D3_OP_ERR, "a refused pass is ERR");
    assert_eq!(gate.on_compact(true), D3_VFS_COMPACT);
}

#[test]
fn compact_reclaims_the_delete_abandoned_gap() {
    // about.txt@2 deleted: its sector stays abandoned under the
    // high-water (tail still 6). COMPACT repacks hello/multi/scratch
    // contiguously, drops the tail to 5, persists the packed table —
    // and the reclaimed span answers the next mint.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .delete_entry(b"about.txt")
        .unwrap();
    assert_eq!(
        client.transport().volume_stat().1,
        6,
        "the hole stays under the high-water"
    );
    assert_eq!(client.transport_mut().compact_layout(), Ok((5, 1)));
    // Table order and byte-exact contents survive the move.
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"hello.txt".to_vec(), 49),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    assert_eq!(client.transport().volume_stat().1, 5);
    // The persisted superblock carries the packed lbas.
    let sb = image.sector(0);
    let lba_of = |slot: usize| -> u64 {
        u64::from_le_bytes(
            sb[16 + slot * 80 + 64..16 + slot * 80 + 72]
                .try_into()
                .unwrap(),
        )
    };
    assert_eq!(u32::from_le_bytes(sb[8..12].try_into().unwrap()), 3);
    assert_eq!(lba_of(0), 1, "hello.txt repacks at LBA 1");
    assert_eq!(lba_of(1), 2, "multisector.bin packs behind it");
    assert_eq!(lba_of(2), 4, "scratch.bin at the packed tail");
    // Byte-exact reads through the moved extents.
    let fd = client
        .open(
            path_ref(b"multisector.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 768];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 768);
    assert!(extent[..512].iter().all(|&b| b == 0x33));
    client.close(fd).unwrap();
    // The reclaimed span rejoins the pool: the next mint lands at
    // LBA 5 — inside the old high-water.
    client
        .transport_mut()
        .create_entry(b"new.bin", 512)
        .unwrap();
    let sb = image.sector(0);
    assert_eq!(
        u64::from_le_bytes(
            sb[16 + 3 * 80 + 64..16 + 3 * 80 + 72]
                .try_into()
                .unwrap()
        ),
        5
    );
}

#[test]
fn compact_reclaims_a_rename_over_victims_extent() {
    // rename-over hello.txt → about.txt: the victim's sector at LBA 2
    // is abandoned; COMPACT repacks the three survivors to 1..5.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .rename_entry_over(b"hello.txt", b"about.txt")
        .unwrap();
    assert_eq!(client.transport().volume_stat().1, 6);
    assert_eq!(client.transport_mut().compact_layout(), Ok((5, 1)));
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"about.txt".to_vec(), 49), // renamed hello keeps its bytes
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    // The renamed file still serves hello's tagged extent — at LBA 1
    // already; multi/scratch are the movers this pass.
    let fd = client
        .open(
            path_ref(b"about.txt"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 49];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 49);
    assert!(extent.iter().all(|&b| b == 0x11));
    client.close(fd).unwrap();
    let sb = image.sector(0);
    assert_eq!(u32::from_le_bytes(sb[8..12].try_into().unwrap()), 3);
    assert_eq!(
        u64::from_le_bytes(sb[16 + 80 + 64..16 + 80 + 72].try_into().unwrap()),
        2,
        "multisector.bin repacked at LBA 2"
    );
}

#[test]
fn compact_reclaims_a_rewrite_shrinks_released_sectors() {
    // a.bin minted 2048 (sectors 6..10) behind b.bin (sector 10):
    // shrinking a to 512 abandons sectors 7..10 inside the high-water
    // — interior, so the tail stays 11. COMPACT releases all three.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .create_entry(b"a.bin", D3_VFS_STAGE_BYTES as u64)
        .unwrap();
    client.transport_mut().create_entry(b"b.bin", 512).unwrap();
    assert_eq!(client.transport().volume_stat().1, 11);
    let shrunk = tagged_fill(512, 0x5A);
    client
        .transport_mut()
        .rewrite_entry(b"a.bin", &shrunk)
        .unwrap();
    assert_eq!(
        client.transport().volume_stat().1,
        11,
        "shrink abandons inside the water"
    );
    assert_eq!(client.transport_mut().compact_layout(), Ok((8, 3)));
    assert_eq!(client.transport().volume_stat().1, 8);
    // b.bin's extent moved to LBA 7, a.bin keeps LBA 6 — byte-exact.
    let sb = image.sector(0);
    assert_eq!(
        u64::from_le_bytes(
            sb[16 + 4 * 80 + 64..16 + 4 * 80 + 72]
                .try_into()
                .unwrap()
        ),
        6
    );
    assert_eq!(
        u64::from_le_bytes(
            sb[16 + 5 * 80 + 64..16 + 5 * 80 + 72]
                .try_into()
                .unwrap()
        ),
        7
    );
    let fd = client
        .open(path_ref(b"a.bin"), OpenFlags::READ, FileMode::empty())
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert_eq!(&extent[..], &shrunk[..]);
    client.close(fd).unwrap();
}

#[test]
fn compact_reports_the_no_op_when_the_layout_is_packed() {
    // The seeded image packs contiguously by construction — the pass
    // must report (tail, 0) honestly rather than fabricate a reclaim.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(client.transport_mut().compact_layout(), Ok((6, 0)));
    assert_eq!(client.transport().volume_stat().1, 6);
    assert_eq!(mounted_listing(client.transport()), image_listing());
}

#[test]
fn compact_refuses_when_the_bounce_cannot_fit_the_recorded_extent() {
    // Record a 7-sector device: deleting about leaves live=4 sectors
    // under a tail of 6 — the bounce span [6, 10) does not fit, so
    // the refusal lands before a sector moves.
    let image = HostImage::seeded();
    reseed_total_sectors(&image, 7);
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    client
        .transport_mut()
        .delete_entry(b"about.txt")
        .unwrap();
    assert_eq!(
        client.transport_mut().compact_layout(),
        Err(VfsError::NoSpace)
    );
    // The mounted table and the device both hold the holed layout.
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"hello.txt".to_vec(), 49),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    assert_eq!(client.transport().volume_stat().1, 6);
}

#[test]
fn compact_keeps_a_live_handle_on_the_moved_extent() {
    // Handles pin table slots, never lbas: an open handle survives the
    // delete's re-index AND the repack's extent rebase — reads still
    // land on its file's bytes.
    let image = HostImage::seeded();
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    let held = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    client
        .transport_mut()
        .delete_entry(b"about.txt")
        .unwrap();
    assert_eq!(client.transport_mut().compact_layout(), Ok((5, 1)));
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(held, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert!(
        extent.iter().all(|&b| b == 0x44),
        "the open handle still reads scratch.bin's moved extent"
    );
    client.close(held).unwrap();
}

#[test]
fn compact_then_remount_serves_the_packed_layout_byte_exact() {
    // The persisted final table is the contract: unmount, remount off
    // the device, and the packed layout + byte contents answer.
    let image = HostImage::seeded();
    {
        let mounted = image.mount().unwrap();
        let mut client = VfsClient::new(ProcessId::new(7), mounted);
        client
            .transport_mut()
            .delete_entry(b"about.txt")
            .unwrap();
        assert_eq!(client.transport_mut().compact_layout(), Ok((5, 1)));
        // Dropping the transport is UNMOUNT.
    }
    let mounted = image.mount().unwrap();
    let mut client = VfsClient::new(ProcessId::new(7), mounted);
    assert_eq!(
        mounted_listing(client.transport()),
        vec![
            (b"hello.txt".to_vec(), 49),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    assert_eq!(client.transport().volume_stat().1, 5);
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert!(extent.iter().all(|&b| b == 0x44));
    client.close(fd).unwrap();
}

#[test]
fn compact_pack_failure_leaves_a_mountable_consistent_volume() {
    // A device failure inside the pack phase — after the bounce
    // candidate persisted — leaves device and mounted table agreed on
    // the bounce layout: a complete filesystem that remounts and
    // reads byte-exact, and the op is re-runnable.
    let image = HostImage::seeded();
    let armed = Rc::new(RefCell::new(true));
    let read_store = Rc::clone(&image.sectors);
    let write_store = Rc::clone(&image.sectors);
    let armed_writer = Rc::clone(&armed);
    let mut transport = BlockVfsTransport::new(
        move |lba: u64, _count: u64, out: &mut [u8]| -> VfsResult<()> {
            let store = read_store.borrow();
            for (i, dst) in out.chunks_exact_mut(512).enumerate() {
                let sector = store.get(lba as usize + i).ok_or(VfsError::IoError)?;
                dst.copy_from_slice(sector);
            }
            Ok(())
        },
        move |lba: u64, data: &[u8]| -> VfsResult<()> {
            // One-shot fault on the FIRST pack write (lba 1): the
            // bounce candidate already persisted, so the ERR leaves
            // both sides on the valid bounce layout.
            if lba == 1 {
                let mut armed = armed_writer.borrow_mut();
                if *armed {
                    *armed = false;
                    return Err(VfsError::IoError);
                }
            }
            let mut store = write_store.borrow_mut();
            for (i, src) in data.chunks_exact(512).enumerate() {
                let sector = store.get_mut(lba as usize + i).ok_or(VfsError::IoError)?;
                sector.copy_from_slice(src);
            }
            Ok(())
        },
    )
    .unwrap();
    transport.delete_entry(b"about.txt").unwrap();
    assert_eq!(transport.compact_layout(), Err(VfsError::IoError));
    // The persisted table is the bounce layout — remounting off the
    // device sees a complete, mountable filesystem.
    let remounted = image.mount().unwrap();
    assert_eq!(
        mounted_listing(&remounted),
        vec![
            (b"hello.txt".to_vec(), 49),
            (b"multisector.bin".to_vec(), 768),
            (b"scratch.bin".to_vec(), 512),
        ]
    );
    // And the surviving mounted transport still serves the bounce
    // extents byte-exact — live data was never torn.
    let mut client = VfsClient::new(ProcessId::new(7), transport);
    let fd = client
        .open(
            path_ref(b"scratch.bin"),
            OpenFlags::READ,
            FileMode::empty(),
        )
        .unwrap();
    let mut extent = [0xEEu8; 512];
    assert_eq!(client.read(fd, buf_ref_mut(&mut extent)).unwrap(), 512);
    assert!(
        extent.iter().all(|&b| b == 0x44),
        "scratch.bin reads its bounce extent byte-exact"
    );
    client.close(fd).unwrap();
}
