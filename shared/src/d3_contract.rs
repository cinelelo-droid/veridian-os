//! D3 provider/VFS IPC wire contract (ADR-0009 + the PLAN-PHASE10 10.6
//! addendum).
//!
//! Single source of truth for the ops exchanged between the virtio-blk
//! driver's provider thread (service `blk`), the `vfs_server` agent
//! (service `vfs`), and the evidence client. Per the addendum, data crosses
//! the IPC boundary in bounded 8-word register chunks — the receive
//! out-struct is the FIXED 128-byte `RecvOutput` (words[8] + cap_slots[3]),
//! never a raw buffer. The device-level streaming (one virtio-blk request
//! per range, D3a) is preserved by the provider's staging buffer: the
//! whole range moves over the device in ONE request, then the IPC carries
//! it in chunks.
//!
//! ## A-31-BLK — the v1.1 amendment (status: **PROPOSED — pending
//! architect ratification at the 31.6 merge**)
//!
//! Additive only: every v1 op code keeps its value and its row — no
//! renumber, no v1 row re-speced. The block disposes two Phase-30
//! findings — F-30-05-2 (pull-cursor lifetime unspecified) and
//! F-30-05-4 (no session close op) — and names the device-fault
//! semantics the 31.7 provider corrective is judged against.
//!
//! **Session teardown — `D3_OP_CLOSE`.** Words `[op]`. On an open
//! epoch the provider lapses the armed pull cursor, clears the
//! `session_tid` binding, and replies `D3_OP_ACK`; subsequent non-HELLO
//! ops take the typed `no-hello`/`D3_OP_ERR` refusal until a fresh
//! `D3_OP_HELLO` opens a new epoch (the cleared binding means any
//! sender may open it). CLOSE is idempotent on the epoch itself: with
//! no open session it still replies `D3_OP_ACK` — the requested
//! post-state already holds, and a retried CLOSE after a dropped ACK
//! converges instead of reading a refusal for a teardown that already
//! happened (the same resend-safety the same-sender re-HELLO carries).
//! A CLOSE from a sender other than the bound `session_tid` on an open
//! epoch is the typed `busy`/`D3_OP_ERR` — the epoch dies only by its
//! opener's hand; session-boundary ops (HELLO, CLOSE) are the
//! tid-checked set, and the 28.8 ride-along doctrine applies to stream
//! ops only. There is no in-flight work to drain — every request on
//! the reply-bound door is a synchronous call/reply — so teardown is
//! immediate. Uncommitted staged bytes are stage state, not epoch
//! state: they persist verbatim into the next epoch under the
//! torn-store rules, which are unchanged.
//!
//! **Pull-cursor lifetime (F-30-05-2, made normative).** The pull arms
//! when a successful `D3_OP_LOAD_RANGE` is answered `D3_OP_CHUNK` (and
//! identically on the vfs side at `D3_VFS_READ`). It lapses at the
//! earliest of: the pull reaching the staged end — the `D3_OP_NEXT`
//! whose offset sits at/past `len` replies `D3_OP_DONE`, and a lapsed
//! cursor is exactly that state, so an idle NEXT is always DONE; the
//! arrival of any op that is not `D3_OP_NEXT` — the stream is thereby
//! abandoned, and the arriving op is dispatched on its own merits,
//! never answered with residual stream words; any `D3_OP_ERR` reply;
//! `D3_OP_CLOSE`; or the epoch otherwise ending. A lapsed cursor
//! serves nothing: a later `D3_OP_NEXT` sees `D3_OP_DONE`, never stale
//! bytes. A `D3_OP_LOAD_RANGE` issued while a pull is armed abandons
//! the old stream — it is itself a non-NEXT op — and on success arms
//! the fresh cursor.
//!
//! **Device-fault semantics (named for the 31.7 corrective).** A
//! device error is per-op, never session-poisoning: it answers its own
//! op `D3_OP_ERR` (`reason=device-io`) and nothing more. The session
//! stays open and the provider MUST keep answering subsequent ops on
//! their merits — a healthy device serves the next request normally, a
//! still-faulting device answers `device-io` again — promptly and
//! typed, never silence. To hold that guarantee the provider MUST
//! leave the virtqueue consistent after every request outcome: consume
//! each used entry the device published, on success AND on the
//! `PollTimeout`/`BadUsedGeometry`/`BlockStatus` error paths, and
//! return the shared descriptor chain to its resting shape on every
//! exit. The observed F-30-05-1 modes — wedge and sticky `device-io` —
//! are the defect shape (the driver advances its consumed-cursor only
//! on the success path, so a published-but-errored entry leaves it
//! permanently behind the device's published index); after the
//! corrective lands, a persistent `device-io` means the device itself
//! still faults, never stale driver state.

/// vfs_server → `blk` provider: words `[op, lba, count]` — the provider
/// performs ONE `read_sectors(lba, count)` into its staging buffer, then
/// SENDs the chunk stream, then its REPLY_RECV replies `D3_OP_DONE`
/// (the terminator the requester's RECV loop sees).
pub const D3_OP_LOAD_RANGE: u64 = 0x31;
/// Provider → requester chunk message: words `[op, byte_off, w0..w5]`
/// (48 bytes of payload per message, 8 words total).
pub const D3_OP_CHUNK: u64 = 0x32;
/// vfs_server → `blk` provider: words `[op, byte_off, w0..w5]` — splice
/// 48 bytes into the provider's staging buffer at `byte_off`.
pub const D3_OP_STORE_CHUNK: u64 = 0x33;
/// vfs_server → `blk` provider: words `[op, lba, count]` — the provider
/// performs ONE `write_sectors(lba, staging[..count*512])`.
pub const D3_OP_STORE_RANGE: u64 = 0x34;
/// vfs_server → `blk` provider: words `[op]` + ONE capability transfer
/// (the requester's receive endpoint — a copy of its self endpoint). The
/// provider deposits the cap and SENDs every chunk/DONE/ERR to it. Sent
/// once at mount; the provider serves one requester at a time (the
/// single-writer D2 discipline carried into D3).
pub const D3_OP_HELLO: u64 = 0x30;
/// Client → `vfs` server: words `[op]` + ONE capability transfer (the
/// client's receive endpoint). Sent once before the first op.
pub const D3_VFS_HELLO: u64 = 0x40;
/// Reply word that terminates a chunk stream (the provider's REPLY_RECV
/// reply word after LOAD_RANGE / STORE_RANGE).
pub const D3_OP_DONE: u64 = 0x35;
/// Provider ack reply for intermediate STORE_CHUNK receives (the requester
/// ignores it; replies that cannot be delivered fail closed and the
/// provider loops on).
pub const D3_OP_ACK: u64 = 0x36;
/// Reply word for an unknown/invalid request.
pub const D3_OP_ERR: u64 = 0x37;

/// Client → `vfs` server: words `[op, name0..name3]` (the 32-byte
/// ServiceName encoding) — the reply word carries the handle (or `D3_OP_ERR`).
pub const D3_VFS_OPEN: u64 = 0x41;
/// Client → `vfs` server: words `[op, handle, len]` — the server reads up
/// to `len` bytes at the handle's offset, SENDs the chunk stream, then
/// replies `D3_OP_DONE`.
pub const D3_VFS_READ: u64 = 0x42;
/// Client → `vfs` server: words `[op, handle]` — the reply word is
/// `D3_OP_ACK` on success.
pub const D3_VFS_CLOSE: u64 = 0x43;

/// Data words per chunk message (8-word message: op + off + 6 data words).
pub const D3_CHUNK_DATA_WORDS: usize = 6;
/// Data bytes per chunk message.
pub const D3_CHUNK_BYTES: usize = D3_CHUNK_DATA_WORDS * 8;

/// 27.5: stream-pull op for reply-bound transports — SYS_REPLY_RECV
/// carries a single word, so a `D3_OP_CHUNK` reply after LOAD_RANGE /
/// D3_VFS_READ arms a per-word pull: each `D3_OP_NEXT` request is
/// answered with the next `u64` of the staged payload, and the reply
/// past the end is `D3_OP_DONE`.
pub const D3_OP_NEXT: u64 = 0x38;

/// vfs_server → `blk` provider: words `[op]` — closes the bound door
/// epoch (v1.1 / A-31-BLK). Lapses the armed pull cursor, clears the
/// `session_tid` binding, replies `D3_OP_ACK`; idempotent on a dead
/// epoch (still ACK); `busy`/`D3_OP_ERR` on a foreign-tid close. See
/// the amendment block in the module doc.
pub const D3_OP_CLOSE: u64 = 0x39;
