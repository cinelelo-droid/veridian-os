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
