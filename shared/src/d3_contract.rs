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
/// Message word5 (`length >= 6`) optionally carries the raw `OpenFlags`
/// bits (the vfs-core `u32` value space, masked to 0x03FF); a pre-extension
/// 5-word OPEN means READ-only. The handle's stored flags gate every later
/// read/write at the client library, so a write request needs WRITE or RDWR
/// here — the transport additionally enforces the entry's writable-mask bit.
pub const D3_VFS_OPEN: u64 = 0x41;
/// Client → `vfs` server: words `[op, handle, len]` — the server reads up
/// to `len` bytes at the handle's offset, SENDs the chunk stream, then
/// replies `D3_OP_DONE`.
pub const D3_VFS_READ: u64 = 0x42;
/// Client → `vfs` server: words `[op, handle]` — the reply word is
/// `D3_OP_ACK` on success.
pub const D3_VFS_CLOSE: u64 = 0x43;
/// Client → `vfs` server: the COMMIT message of a write stream —
/// words `[op, handle, len]`. The client first SENDs
/// `ceil(len / D3_CHUNK_BYTES)` [`D3_VFS_WCHUNK`] messages filling the
/// server's write stage at offsets `0, 48, 96, …`; on this commit the
/// server writes `stage[..len]` at the handle's offset and replies
/// `D3_OP_DONE` (all-or-error — DONE implies the full `len` landed) or
/// `D3_OP_ERR`. `len` beyond [`D3_VFS_STAGE_BYTES`] or beyond the staged
/// coverage rejects — whole-chunk stage capacity is 2016 bytes (42 × 48),
/// since a partial chunk never lands. The requester-side mirror of
/// STORE_CHUNK+STORE_RANGE:
/// there the requester streams into the PROVIDER's stage and commits a
/// device range; here it streams into the SERVER's stage and commits a
/// file write.
pub const D3_VFS_WRITE: u64 = 0x44;
/// Client → `vfs` server write-stream chunk: words `[op, byte_off, w0..w5]`
/// (48 bytes of payload per message, the [`D3_OP_CHUNK`] geometry). A
/// distinct opcode — not `D3_OP_CHUNK` — keeps the two data directions
/// unambiguous on the server's single receive endpoint: `D3_OP_CHUNK` only
/// ever flows provider/server → requester. Chunks splice sequentially
/// (see [`splice_write_chunk`]); an out-of-order or out-of-stage chunk is
/// dropped and the commit's coverage check then fails closed.
pub const D3_VFS_WCHUNK: u64 = 0x45;

/// Client → `vfs` server: words `[op]` — the flush/sync op. The stack is
/// write-through by construction: a [`D3_VFS_WRITE`] commit only replies
/// `D3_OP_DONE` after the provider's STORE_RANGE has landed on the
/// device, so SYNC has no cache to drain — its `D3_OP_DONE` reply
/// re-asserts that commit-point invariant at a distinct, auditable point
/// in the wire protocol. While unmounted the server replies
/// [`D3_OP_ERR`].
pub const D3_VFS_SYNC: u64 = 0x46;
/// Client → `vfs` server: words `[op]` — drop the mounted transport and
/// every open handle with it (the server-side client is rebuilt
/// wholesale on remount, so pre-unmount handles are dead by
/// construction), and drain the staged-write coverage so a stream that
/// died mid-flight can never leak into the next mount. Replies
/// `D3_OP_DONE` on a real unmount, [`D3_OP_ERR`] when nothing is
/// mounted. File ops received while unmounted reply `D3_OP_ERR` —
/// fail-closed.
pub const D3_VFS_UNMOUNT: u64 = 0x47;
/// Client → `vfs` server: words `[op]` — rebuild the mount: a fresh
/// `BlockVfsTransport` whose constructor re-reads and re-validates
/// sector 0 THROUGH the provider (a real device round-trip, never a
/// cached structure — this is what makes the persistence evidence
/// meaningful). Replies `D3_OP_DONE` on success, [`D3_OP_ERR`] when the
/// FS is still mounted or the superblock probe fails; the server stays
/// unmounted after a failed remount.
pub const D3_VFS_REMOUNT: u64 = 0x48;

/// Bound of the server's write stage — the same 2048 bytes the provider
/// stages for a device range (the 10.6-addendum geometry carried upward).
pub const D3_VFS_STAGE_BYTES: usize = 2048;

/// Data words per chunk message (8-word message: op + off + 6 data words).
pub const D3_CHUNK_DATA_WORDS: usize = 6;
/// Data bytes per chunk message.
pub const D3_CHUNK_BYTES: usize = D3_CHUNK_DATA_WORDS * 8;

/// Pack one chunk message's six data words from `chunk` (up to
/// [`D3_CHUNK_BYTES`] payload bytes; a longer slice packs only its
/// first 48). Bytes past `chunk.len()` stay zero — the wire's
/// trailing-pad discipline. Receivers clip to the requested range, so
/// the sender MUST transmit a partial tail word's real bytes: a
/// whole-words-only copy (`base + 8 <= len`) silently zeroes the last
/// `len % 8` bytes of every stream, and an unguarded copy panics on
/// any length not divisible by [`D3_CHUNK_BYTES`] (every 512-byte
/// sector write hits both — 512 = 10×48 + 32).
pub fn pack_chunk_words(chunk: &[u8]) -> [u64; D3_CHUNK_DATA_WORDS] {
    let mut words = [0u64; D3_CHUNK_DATA_WORDS];
    for (index, word) in words.iter_mut().enumerate() {
        let base = index * 8;
        if base < chunk.len() {
            let n = core::cmp::min(8, chunk.len() - base);
            let mut bytes = [0u8; 8];
            bytes[..n].copy_from_slice(&chunk[base..base + n]);
            *word = u64::from_le_bytes(bytes);
        }
    }
    words
}

/// Splice one [`D3_VFS_WCHUNK`] payload into a write stage.
///
/// Sequential fill only: `byte_off` must continue the stream
/// (`byte_off == *staged`), except that `byte_off == 0` always restarts the
/// stage — a fresh stream must not inherit coverage staged by an aborted
/// one. The whole chunk must also fit inside `stage.len()`. Returns
/// `false` (stage and `*staged` untouched) on any violation: a dropped
/// chunk never corrupts the stage, it only fails the commit's
/// `staged >= len` coverage check — fail-closed, the exact mirror of the
/// provider's STORE_CHUNK discipline.
pub fn splice_write_chunk(
    stage: &mut [u8],
    staged: &mut usize,
    byte_off: usize,
    words: &[u64; D3_CHUNK_DATA_WORDS],
) -> bool {
    if byte_off == 0 {
        *staged = 0;
    }
    if byte_off != *staged || byte_off + D3_CHUNK_BYTES > stage.len() {
        return false;
    }
    for (index, word) in words.iter().enumerate() {
        stage[byte_off + index * 8..byte_off + index * 8 + 8]
            .copy_from_slice(&word.to_le_bytes());
    }
    *staged = byte_off + D3_CHUNK_BYTES;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opcodes_are_distinct() {
        let ops = [
            D3_OP_HELLO,
            D3_OP_LOAD_RANGE,
            D3_OP_CHUNK,
            D3_OP_STORE_CHUNK,
            D3_OP_STORE_RANGE,
            D3_OP_DONE,
            D3_OP_ACK,
            D3_OP_ERR,
            D3_VFS_HELLO,
            D3_VFS_OPEN,
            D3_VFS_READ,
            D3_VFS_CLOSE,
            D3_VFS_WRITE,
            D3_VFS_WCHUNK,
            D3_VFS_SYNC,
            D3_VFS_UNMOUNT,
            D3_VFS_REMOUNT,
        ];
        for (i, a) in ops.iter().enumerate() {
            for b in &ops[i + 1..] {
                assert_ne!(*a, *b);
            }
        }
    }

    #[test]
    fn write_stage_geometry_matches_chunk_geometry() {
        // The write-side geometry mirrors the provider's stage bound; the
        // stage's whole-chunk capacity is 2016 bytes (a partial chunk at
        // the boundary never lands — the commit's coverage check is the
        // gate).
        assert_eq!(D3_CHUNK_BYTES, D3_CHUNK_DATA_WORDS * 8);
        assert_eq!(D3_VFS_STAGE_BYTES, 2048);
        assert_eq!(D3_VFS_STAGE_BYTES / D3_CHUNK_BYTES, 42);
    }

    fn chunk(bytes: &[u8; D3_CHUNK_BYTES]) -> [u64; D3_CHUNK_DATA_WORDS] {
        let mut words = [0u64; D3_CHUNK_DATA_WORDS];
        for (index, word) in words.iter_mut().enumerate() {
            *word = u64::from_le_bytes(bytes[index * 8..index * 8 + 8].try_into().unwrap());
        }
        words
    }

    #[test]
    fn splice_sequential_fill_then_restart() {
        let mut stage = [0u8; D3_VFS_STAGE_BYTES];
        let mut staged = 0usize;
        let a = chunk(&[0xAA; D3_CHUNK_BYTES]);
        let b = chunk(&[0xBB; D3_CHUNK_BYTES]);
        assert!(splice_write_chunk(&mut stage, &mut staged, 0, &a));
        assert!(splice_write_chunk(&mut stage, &mut staged, 48, &b));
        assert_eq!(staged, 96);
        assert_eq!(&stage[..48], &[0xAA; 48]);
        assert_eq!(&stage[48..96], &[0xBB; 48]);
        // Out-of-order chunk: dropped, coverage unchanged.
        assert!(!splice_write_chunk(&mut stage, &mut staged, 192, &a));
        assert_eq!(staged, 96);
        // A chunk at offset 0 restarts the stream (aborted streams never
        // contaminate a new one).
        assert!(splice_write_chunk(&mut stage, &mut staged, 0, &b));
        assert_eq!(staged, 48);
        assert_eq!(&stage[..48], &[0xBB; 48]);
    }

    #[test]
    fn splice_rejects_overflow() {
        let mut stage = [0u8; D3_CHUNK_BYTES];
        let mut staged = 0usize;
        let a = chunk(&[0xAA; D3_CHUNK_BYTES]);
        assert!(splice_write_chunk(&mut stage, &mut staged, 0, &a));
        // The next chunk would run past the stage end — dropped.
        assert!(!splice_write_chunk(&mut stage, &mut staged, 48, &a));
        assert_eq!(staged, 48);
    }
}
