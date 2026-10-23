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
/// Client → `vfs` server: words `[op]` — enumerate the mounted
/// directory. The reply is a [`D3_OP_CHUNK`] stream (the [`D3_VFS_READ`]
/// reply discipline) whose payload is `entry_count` fixed
/// [`D3_VFS_LIST_ENTRY_BYTES`]-byte records in superblock order,
/// terminated by `D3_OP_DONE` — bounded by the mounted layout's
/// entry ceiling ([`D3_VFS_LIST_MAX_BYTES`]). While unmounted the
/// server replies [`D3_OP_ERR`] — fail-closed.
pub const D3_VFS_LIST: u64 = 0x49;
/// Client → `vfs` server: words `[op, name0..name3]` (the 32-byte
/// ServiceName encoding — the same name shape [`D3_VFS_OPEN`] carries)
/// — a name → metadata probe over the mounted directory. The reply is
/// ONE 8-word message `[D3_VFS_STAT, exists, byte_len, file_type,
/// writable, open_handles, 0, 0]`: word0 echoes the request op so the
/// typed reply can never alias [`D3_OP_ERR`]/[`D3_OP_DONE`] whatever
/// size or type the payload carries. `exists` is 1 on a hit; a name
/// that does not resolve replies [`D3_OP_ERR`] — the wire's clean
/// error, never a hang (the server always answers). `file_type`
/// carries the vfs-core `FileType` raw value (the fixed layout only
/// ever reports `File`); `writable` is the entry's ADR-0008 mask bit;
/// `open_handles` counts live handles on the entry (0 on a
/// pre-extension server — the field was reserved, so old replies read
/// as "none open" which stays honest for stat's purposes). While
/// unmounted the server replies [`D3_OP_ERR`].
pub const D3_VFS_STAT: u64 = 0x4A;
/// Client → `vfs` server: words `[op, name0..name3, byte_len]` (the
/// 32-byte ServiceName name shape [`D3_VFS_OPEN`] carries, plus the
/// file's declared fixed length at message word5) — mint a fresh
/// directory entry at the next free tail extent. The fixed layout
/// carries no free-space map: allocation is monotone at the tail and
/// delete-abandoned extents are not reclaimed. The minted entry is
/// writable by construction — create implies write intent, so its
/// ADR-0008 mask bit lands set in the persisted superblock — and its
/// extent is zero-filled through the provider before the rebuilt
/// superblock commits, so a fresh file can never surface an abandoned
/// extent's stale bytes. Success replies ONE 8-word tagged message
/// `[D3_VFS_CREATE, 1, byte_len, file_type, writable, 0, 0, 0]` — the
/// [`D3_VFS_STAT`] reply shape reporting the minted entry; word0 echoes
/// the request op so the payload can never alias
/// [`D3_OP_ERR`]/[`D3_OP_DONE`]. A bad name (empty, over-long,
/// non-ASCII, '/'-carrying), a name already present, a full directory
/// (the layout's [`D3_VFS_LIST_MAX_ENTRIES`] ceiling), or a `byte_len`
/// outside `1..=D3_VFS_CREATE_MAX_BYTES` replies [`D3_OP_ERR`]; a
/// request shorter than six words never reaches the name/length fields
/// (the received length gates them, the [`D3_VFS_OPEN`] flags-word
/// convention) and fails the same way. While unmounted the server
/// replies [`D3_OP_ERR`] — fail-closed.
pub const D3_VFS_CREATE: u64 = 0x4B;
/// Client → `vfs` server: words `[op, name0..name3]` — remove the named
/// entry. The directory table compacts in superblock order (the mount
/// probe rejects interior holes), the writable mask re-derives from the
/// shifted entries inside the rebuilt superblock, and the candidate
/// table persists through the provider BEFORE the mounted table
/// commits — a failed device write leaves both sides untouched. A live
/// handle on the victim refuses (it would alias a shifted entry);
/// handles on later entries re-index with the compaction, so a delete
/// never orphans a surviving open. Success replies ONE 8-word tagged
/// message `[D3_VFS_DELETE, 1, byte_len, file_type, writable, 0, 0, 0]`
/// reporting the removed entry's former attributes; a name that does
/// not resolve replies [`D3_OP_ERR`], and while unmounted the server
/// replies [`D3_OP_ERR`].
pub const D3_VFS_DELETE: u64 = 0x4C;
/// Client → `vfs` server: the COMMIT message of an append stream —
/// words `[op, name0..name3, len]` (the [`D3_VFS_CREATE`] word shape:
/// the 32-byte ServiceName at words 1..5, the staged payload length at
/// word5). The client first SENDs `ceil(len / D3_CHUNK_BYTES)`
/// [`D3_VFS_WCHUNK`] messages filling the write stage, exactly like a
/// [`D3_VFS_WRITE`] stream; on this commit the server calls the
/// transport's append backend, which GROWS the named entry's declared
/// `byte_len` by `len` and lands the staged bytes at the old end —
/// VRD1FS has no length-mutation path on the handle write op, so
/// append is an explicit table mutation in the CREATE/DELETE family,
/// never a handle-offset trick. Grow constraints (the candidate
/// superblock persists through the provider BEFORE the mounted table
/// commits, exactly like CREATE): the entry must be writable, the
/// grown extent must not intersect another live entry's extent
/// (monotone tail allocation means only the tail-most entry — or one
/// growing into a delete-abandoned gap — can grow), the result must
/// stay within [`D3_VFS_CREATE_MAX_BYTES`] so every file keeps fitting
/// one bounded read stream, and (when the superblock's total-sectors
/// field is nonzero) inside the recorded device extent. Success
/// replies ONE 8-word tagged message `[D3_VFS_APPEND, 1, new_byte_len,
/// file_type, writable, 0, 0, 0]` — the [`D3_VFS_STAT`] reply shape
/// reporting the GROWN entry; a name miss, read-only entry, an
/// out-of-stage/coverage-broken stream, a bound violation, or a device
/// write failure replies [`D3_OP_ERR`]. While unmounted the server
/// replies [`D3_OP_ERR`] — fail-closed.
pub const D3_VFS_APPEND: u64 = 0x4D;
/// Client → `vfs` server: words `[op]` — a volume-metadata probe over
/// the mounted layout (`df`/`vfsfree`). Replies ONE 8-word tagged
/// message `[D3_VFS_VSTAT, entry_count, tail_lba, file_bytes,
/// total_sectors, open_handles, 0, 0]`: `entry_count` is the live
/// table size (ceiling [`D3_VFS_LIST_MAX_ENTRIES`]), `tail_lba` is the
/// allocation high-water — the lowest unallocated LBA — so `tail_lba *
/// 512` bytes of device tail are claimed (the fixed layout carries no
/// free-space map; delete-abandoned extents stay inside the
/// high-water), `file_bytes` sums every entry's `byte_len`,
/// `total_sectors` is the superblock's recorded device extent (0 on a
/// pre-extension image — the server reports it verbatim so the caller
/// can present "capacity unknown" rather than a fabricated number),
/// and `open_handles` counts live handles (ceiling 16). Word0 echoes
/// the request op so the payload can never alias
/// [`D3_OP_ERR`]/[`D3_OP_DONE`]. While unmounted the server replies
/// [`D3_OP_ERR`] — fail-closed.
pub const D3_VFS_VSTAT: u64 = 0x4E;
/// Client → `vfs` server: the COMMIT message of a rename request —
/// words `[op, name0..name3, len]` (the [`D3_VFS_APPEND`] word shape:
/// the SOURCE name at words 1..5 in the 32-byte ServiceName encoding,
/// the staged destination-name byte length at word5). The client first
/// SENDs one [`D3_VFS_WCHUNK`] whose payload is the raw destination
/// name (`len` bytes, `1..=32` — the ServiceName wire name bound; a
/// longer commit would mint a name no name-addressed op could ever
/// reach again, and one chunk always carries the bound whole),
/// exactly like a write/append stream;
/// on this commit the server calls the transport's rename backend,
/// which rewrites the entry's inline name field in the candidate
/// superblock and persists it through the provider BEFORE the mounted
/// table commits — the CREATE/DELETE/APPEND ordering. Rename is a
/// pure metadata op: no extent moves, no handle re-indexes (the
/// entry's table slot is stable), and monotone tail allocation is
/// untouched — nothing is consumed and nothing is abandoned, which a
/// copy+delete emulation could never honestly claim (the abandoned
/// source extent stays inside the high-water forever). Success
/// replies ONE 8-word tagged message `[D3_VFS_RENAME, 1, byte_len,
/// file_type, writable, 0, 0, 0]` — the [`D3_VFS_STAT`] reply shape
/// reporting the RENAMED entry; a source-name miss, a destination
/// name already present (the flat layout's create-time uniqueness
/// carried into rename — there is no POSIX replace), a bad
/// destination name (empty, over-long, non-ASCII, '/'-carrying), an
/// out-of-stage/coverage-broken stream, or a device write failure
/// replies [`D3_OP_ERR`]. While unmounted the server replies
/// [`D3_OP_ERR`] — fail-closed.
pub const D3_VFS_RENAME: u64 = 0x4F;

// ── netd wire protocol (lane-08 round-6 — service `net`) ───────────────────
//
// Same discipline as the `vfs` surface: a HELLO cap-transfer binds the
// client's receive endpoint once, request ops are 8-word register
// messages, payload moves in bounded D3_OP_CHUNK/D3_NET_WDATA chunks,
// every op's reply is a tagged word-set or a clean D3_OP_ERR — never a
// hang. `netd` is single-client exactly like `vfs_server` (spawn-srv
// serializes the shell's verbs), and ICMP/UDP/ARP only — no TCP state
// machine exists on this wire.

/// Client → `net` server: words `[op]` + ONE capability transfer (the
/// client's receive endpoint). Sent once before the first op; every
/// subsequent reply SENDs there.
pub const D3_NET_HELLO: u64 = 0x50;
/// Client → `net` server: words `[op, ip]` — one bounded ICMP
/// echo-request to the packed IPv4 address (octets in the low 32 bits,
/// little-endian `a.b.c.d → a|b<<8|c<<16|d<<24`). The server resolves
/// ARP when needed, emits the request, and pumps the rx ring until the
/// matching echo-reply lands or the bounded wait expires. Reply is ONE
/// tagged message `[D3_NET_PING, ok, src_ip, seq, ttl, 0,0,0]` —
/// `ok=1` reply received (src/seq/ttl valid), `ok=0` timeout — so the
/// verdict can never alias [`D3_OP_ERR`]/[`D3_OP_DONE`].
pub const D3_NET_PING: u64 = 0x51;
/// Client → `net` server: words `[op, byte_off, w0..w5]` — splice 48
/// bytes into the server's UDP payload stage (the [`D3_VFS_WCHUNK`]
/// discipline, bounded by [`D3_NET_STAGE_BYTES`]). A dropped chunk only
/// fails the send's coverage check — never a reply word here.
pub const D3_NET_WDATA: u64 = 0x52;
/// Client → `net` server: words `[op, ip, port, len]` — commit of a
/// staged UDP payload: emits one UDP/IPv4 datagram `server_ip:NET_SPORT`
/// → `ip:port`. Reply `[D3_NET_UDP_SEND, ok, len]` (`ok=1` emitted,
/// `ok=0` ARP/bounds refusal) or [`D3_OP_ERR`] when the stage cannot
/// cover `len`.
pub const D3_NET_UDP_SEND: u64 = 0x53;
/// Client → `net` server: words `[op, port, bound_ms]` — bounded wait
/// for an inbound UDP datagram addressed to `port`. On a datagram the
/// reply is `[D3_NET_UDP_RECV, 1, src_ip, src_port, len]` followed by a
/// [`D3_OP_CHUNK`] stream of the payload terminated by [`D3_OP_DONE`];
/// on timeout it is `[D3_NET_UDP_RECV, 0, 0, 0, 0]` alone.
pub const D3_NET_UDP_RECV: u64 = 0x54;
/// Client → `net` server: words `[op]` — the canned DNS A-record query
/// to SLIRP's DNS relay (10.0.2.3:53, `veridian-net-core` builds it —
/// the deterministic UDP round-trip `nc dns` needs; any well-formed
/// response — even NXDOMAIN — is a valid reply). Reply
/// `[D3_NET_DNS, ok, rcode, ancount]` (`ok=1` a bound response parsed,
/// `ok=0` timeout).
pub const D3_NET_DNS: u64 = 0x55;
/// Bounded UDP payload stage behind [`D3_NET_WDATA`]/[`D3_NET_UDP_SEND`]
/// — a demo datagram fits one tx slot with room to spare (≤ 256 B
/// payload ⇒ ≤ ~310 B frame inside the 1 KiB netd tx stage).
pub const D3_NET_STAGE_BYTES: usize = 256;

/// Bound on [`D3_VFS_CREATE`]'s declared byte length — the write-stage
/// geometry: a created file's whole extent always fits one commit
/// stream's stage, so create→write evidence never needs a multi-commit
/// span. The mounted transport enforces the same bound.
pub const D3_VFS_CREATE_MAX_BYTES: u64 = D3_VFS_STAGE_BYTES as u64;

/// Byte length of one [`D3_VFS_LIST`] record inside the reply's chunk
/// payload: `[name_len u64][byte_len u64][name 64B NUL-padded]` — the
/// superblock's 80-byte entry stride carried up to the client without
/// the device geometry (lba_start stays server-internal).
pub const D3_VFS_LIST_ENTRY_BYTES: usize = 80;
/// The name field's capacity inside a list record (the mounted layout's
/// on-disk name bound).
pub const D3_VFS_LIST_NAME_LEN: usize = 64;
/// The mounted layout's entry ceiling — bounds the serialized
/// [`D3_VFS_LIST`] payload ([`D3_VFS_LIST_MAX_BYTES`]) well below every
/// stage/buffer on the path.
pub const D3_VFS_LIST_MAX_ENTRIES: usize = 6;
/// Bound on the serialized [`D3_VFS_LIST`] chunk payload.
pub const D3_VFS_LIST_MAX_BYTES: usize =
    D3_VFS_LIST_MAX_ENTRIES * D3_VFS_LIST_ENTRY_BYTES;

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

/// Serialize one [`D3_VFS_LIST`] record (`[name_len u64][byte_len u64]
/// [name 64B NUL-padded]`) into `out`. Returns `false` — `out`
/// untouched — when `out` is shorter than the record or `name` exceeds
/// [`D3_VFS_LIST_NAME_LEN`]: a refused record only shrinks the stream,
/// it never writes a malformed one into it.
pub fn pack_list_record(out: &mut [u8], name: &[u8], byte_len: u64) -> bool {
    if out.len() < D3_VFS_LIST_ENTRY_BYTES || name.len() > D3_VFS_LIST_NAME_LEN {
        return false;
    }
    out[..8].copy_from_slice(&(name.len() as u64).to_le_bytes());
    out[8..16].copy_from_slice(&byte_len.to_le_bytes());
    out[16..16 + name.len()].copy_from_slice(name);
    out[16 + name.len()..D3_VFS_LIST_ENTRY_BYTES].fill(0);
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
            D3_VFS_LIST,
            D3_VFS_STAT,
            D3_VFS_CREATE,
            D3_VFS_DELETE,
            D3_VFS_APPEND,
            D3_VFS_VSTAT,
            D3_VFS_RENAME,
            D3_NET_HELLO,
            D3_NET_PING,
            D3_NET_WDATA,
            D3_NET_UDP_SEND,
            D3_NET_UDP_RECV,
            D3_NET_DNS,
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
        // The netd stage stays comfortably inside the 1 KiB tx slot:
        // 256 B payload + 14 eth + 20 ip + 8 udp + 12 virtio hdr = 310 B.
        assert_eq!(D3_NET_STAGE_BYTES, 256);
        assert!(D3_NET_STAGE_BYTES + 12 + 14 + 20 + 8 <= 1024);
        assert_eq!(D3_NET_STAGE_BYTES % D3_CHUNK_BYTES, 16); // 5 whole chunks + 16 B tail
    }

    #[test]
    fn list_record_geometry_stays_inside_the_stage_bound() {
        // Six 80-byte records serialize to 480 bytes — under the chunk
        // stream's practical bounds (the READ buffer and the write
        // stage alike), so a full directory always fits one bounded
        // reply.
        assert_eq!(D3_VFS_LIST_ENTRY_BYTES, 16 + D3_VFS_LIST_NAME_LEN);
        assert_eq!(D3_VFS_LIST_MAX_BYTES, 6 * D3_VFS_LIST_ENTRY_BYTES);
        assert!(D3_VFS_LIST_MAX_BYTES <= D3_VFS_STAGE_BYTES);
    }

    #[test]
    fn pack_list_record_layout_and_bounds() {
        let mut rec = [0xFFu8; D3_VFS_LIST_ENTRY_BYTES];
        assert!(pack_list_record(&mut rec, b"hello.txt", 49));
        // name_len and byte_len are the two leading u64s.
        assert_eq!(&rec[..8], &9u64.to_le_bytes());
        assert_eq!(&rec[8..16], &49u64.to_le_bytes());
        assert_eq!(&rec[16..25], b"hello.txt");
        assert!(rec[16 + 9..].iter().all(|&byte| byte == 0));
        // A short destination or an over-long name refuses without a
        // partial write.
        let mut short = [0u8; 8];
        assert!(!pack_list_record(&mut short, b"a", 1));
        let mut full = [0xAAu8; D3_VFS_LIST_ENTRY_BYTES];
        assert!(!pack_list_record(&mut full, &[b'x'; D3_VFS_LIST_NAME_LEN + 1], 1));
        assert!(full.iter().all(|&byte| byte == 0xAA));
        // A name at the exact boundary lands whole.
        let name = [b'y'; D3_VFS_LIST_NAME_LEN];
        assert!(pack_list_record(&mut full, &name, 7));
        assert_eq!(&full[16..], &name[..]);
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
