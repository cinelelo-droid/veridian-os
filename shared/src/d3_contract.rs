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
//! ## A-31-BLK — the v1.1 amendment (status: **RATIFIED —
//! architect-signed at merge `ef29ed4`**)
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
//! tid-checked set, and the stream arms bind to the RECORDED rider
//! set `{session_tid, BLK_PROBE_TID}` — the a-d3-corr/F-D3-A-1
//! doctrine: `door_probe` publishes its own tid into the second slot
//! before probing, and every other tid takes the same `busy` refusal
//! the boundary ops hand out (the pre-corrective 28.8 ride-along let
//! ANY tid ride the open session — the audit's filed reach). There is
//! no in-flight work to drain — every request on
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

// ── A-U6-VFS — the v2 amendment (status: PROPOSED — Track U.6 lane) ─
//
// Additive only, same rule as A-31-BLK: every v1 op code keeps its
// value and its row — no renumber, no v1 row re-speced. The contract
// bumps to v2; v1 remains fully served — a client speaking only the
// 0x40..0x43 ops + untyped ERR is unaffected. Two changes:
//
// **Multi-requester sessions.** The DQ-28-9a single-requester pin was
// a *policy* on the `vfs` door, not a wire limit — the per-session
// binding (`sender_tid` at HELLO) already carries everything a second
// requester needs. v2 lifts the pin: a HELLO binds its own session
// slot (`D3_VFS_MAX_SESSIONS` = 4) — same-tid re-HELLO re-ACKs its own
// bound session (idempotent, the v1 resend rule unchanged); a HELLO
// with no free slot takes the typed `sessions-full` refusal. Every
// non-HELLO op from a tid with no bound session is `no-session`.
// `D3_OP_CLOSE` releases the caller's own session (lapses its pull
// cursor, closes its handles, frees the slot) and stays idempotent on
// a dead epoch. The pull cursor is per session: a session's armed
// pull lapses only on ITS OWN non-NEXT op / ERR / CLOSE — another
// session's traffic never disturbs it. Session fds are owned: an op
// naming a handle the caller's session did not open is `bad-handle`.
// The gate remains: clients must still HELLO/bind their own epoch.
// v1 clients are unaffected — their single session is just slot 0.
//
// **Typed ERR payloads.** v2 replies carry a closed refusal alphabet
// in the reply word's high half: `D3_OP_ERR | (code << 32)`. A v1
// reader sees the unchanged low word `D3_OP_ERR`; a v2 reader decodes
// `d3_vfs_err_code`. Code 0 is the v1 untyped ERR.
//
// **v2 ops band (0x44..0x49).** `LS`/`STAT`/`SEEK` serve on every
// vfs-band provider; `CREATE`/`WRITE`/`DELETE` are the write path and
// serve only on a read-write provider (the RAM-backed `tmpfs` domain
// — R-U-4). On the blk-backed `vfs` (read-only forever) each write op
// is the typed `read-only` refusal — the refusal is on the wire, not
// silent.
//
// ── U-corr2 — session-liveness sweep (M-U2-2) — RETIRED ─────────
//
// corr/probe-death-siblings (F-AVS-1 sibling, A-AVS-14): the
// dead-holder sweep is retired on BOTH providers. Its liveness
// oracle was a `SYS_TCB_BIND_THREAD` on a self-retyped scratch TCB
// minted under the R|W|G bootstrap rights ceiling: the kernel's
// cross-root authority gate refuses every cross-root bind without
// REVOKE, so the probe failed every foreign tid on AUTHORITY, never
// on death — a full table reaped LIVE sessions.
//
// The wire carries no confirmed-dead oracle for a foreign tid, so
// the repaired shape refuses to reap: `sessions-full` is the
// terminal answer while every slot is bound, and a dead holder's
// slot is reclaimed only when its owning tid sends its own
// `D3_OP_CLOSE`. The dead-vs-parked distinction collapses with the
// sweep: a parked-but-alive holder is a legitimate lease — parking
// is not death — and a dead holder's leaked slot is the named
// residual (the leak is safer than reaping the living).
//
// No wire change: the retirement is provider-internal.
// `sessions-full`, `no-session`, and the whole op/err alphabet are
// unchanged — a client cannot tell whether its admission would have
// followed a sweep.
//
// ── A-U12-BULK — the bulk-read band (status: PROPOSED — Track U.12
// lane) ────────────────────────────────────────────────────────────
//
// Additive only, the same rule as A-31-BLK/A-U6-VFS: every prior op
// code keeps its value and its row — no renumber, no prior row
// re-speced; a client speaking only ops ≤ 0x49 is unaffected. The
// named U.6 carry it disposes: bulk reads above the 512-byte pull
// window walked `D3_VFS_READ` chunks one rendezvous round-trip per
// window — a 4 KiB file cost eight READ requests plus their pulls.
// `D3_VFS_READ_BULK` is the contract revisit: ONE request arms a pull
// of up to `D3_BULK_MAX` bytes — the same `D3_OP_CHUNK` + per-word
// `D3_OP_NEXT` + `D3_OP_DONE` band machinery, a bigger window. The
// request round-trips collapse; the pull stream is unchanged.
//
// **`D3_VFS_READ_BULK` — words `[op, handle, len]`, the READ shape.**
// Same gates as `D3_VFS_READ`: `len == 0` is the dropped-extra-words
// signature → `malformed`; a handle the session did not open is
// `bad-handle`; an unbound caller is `no-session`; a provider that
// does not serve the op takes the wildcard arm → `unknown-op` — a
// refusal is typed on the wire, never silent. `len` CLAMPS to
// `D3_BULK_MAX` (the READ op's own clamp rule carried up: a request
// for more serves the band's worth, not a refusal). On success the
// reply is `D3_OP_CHUNK` arming a pull of `min(len, remaining)`
// staged bytes; the staged bytes live in the session's own stage —
// independent windows per session, the A-U6-VFS pull discipline
// verbatim. The handle's own cursor advances by the served bytes —
// the SAME cursor `D3_VFS_READ` advances, so a chunked read and a
// bulk read interleaved on one fd keep one honest position.
//
// **`D3_BULK_MAX` — the honest bound.** Declared 4096: eight times
// the chunked window, twice the blk provider's real reply band
// (`g3`'s four-sector load-range bound — 2048 staged bytes per hop,
// the largest payload a provider reply band carries today; a bulk
// serve of 4 KiB rides two such hops inside the blk-backed
// provider). The wire itself bounds nothing further:
// a pull streams one u64 per `D3_OP_NEXT` for as long as `pull_len`
// runs — the band's real capacity is provider stage memory, and
// `D3_BULK_MAX` is declared as exactly the per-session staged bound,
// `D3_VFS_MAX_SESSIONS` × 4096 = 16 KiB per provider — measured
// inside both domains' declared staging spans, not inflated past
// them.

/// Client → provider: words `[op]` — enumerate the mounted namespace
/// (VRD1FS is flat; the listing is its root entries). Replies
/// `D3_OP_CHUNK` arming a NEXT pull of `D3_VFS_DIRENT_WORDS`-word rows
/// `[name0..name3, byte_len, type]`, then `D3_OP_DONE`.
pub const D3_VFS_LS: u64 = 0x44;
/// Client → provider: words `[op, name0..name3]` — replies
/// `D3_OP_CHUNK` arming a pull of `[byte_len, type]`; `not-found` ERR
/// on a path miss.
pub const D3_VFS_STAT: u64 = 0x45;
/// Client → provider: words `[op, handle, whence, offset]` — whence is
/// `D3_VFS_SEEK_SET|CUR|END`; repositions the open handle's cursor
/// (clamped to the file) and replies `D3_OP_ACK | new_off << 32`
/// (files on this wire are < 4 GiB, so the result fits the payload).
pub const D3_VFS_SEEK: u64 = 0x46;
/// Client → provider: words `[op, name0..name3]` — create-or-truncate
/// then open; the reply word carries the handle like `D3_VFS_OPEN`.
/// Write-path op: `read-only` refusal on a read-only provider.
pub const D3_VFS_CREATE: u64 = 0x47;
/// Client → provider: words `[op, handle, len, d0..d4]` — writes
/// `len` ≤ `D3_VFS_WRITE_DATA_WORDS * 8` bytes at the handle's cursor,
/// extending the file within the provider's bounds; replies
/// `D3_OP_ACK | written << 32`, or a typed `no-space` /
/// `file-too-large` / `bad-handle` ERR.
pub const D3_VFS_WRITE: u64 = 0x48;
/// Client → provider: words `[op, name0..name3]` — removes the entry;
/// `D3_OP_ACK`, or `not-found` / `read-only` ERR.
pub const D3_VFS_DELETE: u64 = 0x49;

/// Client → provider: words `[op, handle, len]` — the A-U12-BULK band:
/// reads up to `min(len, D3_BULK_MAX)` bytes at the handle's cursor in
/// ONE request, replies `D3_OP_CHUNK` arming the session's staged pull
/// (`D3_OP_NEXT` words, `D3_OP_DONE` at the end) — the chunked READ
/// shape with the window raised from `D3_VFS_SESS_STAGE` to
/// `D3_BULK_MAX`. `len == 0` is `malformed`; `len > D3_BULK_MAX`
/// clamps to the band (the READ op's own rule). The cursor is the
/// fd's own — chunked and bulk reads on one fd keep one position.
/// `unknown-op` on a provider that does not serve it — typed, never
/// silent (the v2 wildcard arm is the refusal).
pub const D3_VFS_READ_BULK: u64 = 0x4A;

/// Client → provider: words `[op, name0..name3, set_mask, attrs]` —
/// the tmpfs-exec attr door (Track-U Wave B ruling 5). The file's
/// `attrs` word carries its declared permissions; `set_mask` selects
/// the bits written from `attrs` (bit-set in mask ⇒ take that bit's
/// value). `set_mask == 0` is a pure query — no record field moves.
/// The reply is `D3_OP_ACK | attrs << 32` carrying the file's
/// post-op attr word, so a query reads current attrs outright.
/// Refusals: `malformed` (bad wire name, or `set_mask`/`attrs`
/// carrying a bit outside `D3_VFS_ATTR_KNOWN`), `permission`
/// (a non-boot-class — kernel-badged — caller attempting a write;
/// the badge is kernel-stamped on delivery and cannot be reminted
/// away, so a spawned program can never self-grant exec), and
/// `not-found`. The permission refusal precedes the name lookup —
/// a badged caller must not probe file existence through the grant
/// door. `unknown-op` on a provider without an attr surface (the
/// read-only blk provider carries none) — typed, never silent.
pub const D3_VFS_ATTR: u64 = 0x4B;

/// Attr bit 0: the file may be executed — the tmpfs-exec ruling's
/// explicit grant (never implied by CREATE/WRITE: every file mints
/// `attrs == 0`, and only an ATTR write from a boot-class caller
/// sets the bit). Consumers of the bit: the shell's script runner
/// (`source`/`.`/the boot `rc` leg) today, and the pm's planned
/// tmpfs PT_LOAD arm when B2's spawn-from-tmpfs lands.
pub const D3_VFS_ATTR_EXEC: u64 = 1;
/// Mask of every defined attr bit — an ATTR op carrying a bit
/// outside this set is `malformed` (fail-closed alphabet: a future
/// bit lands by amendment, never by silent acceptance).
pub const D3_VFS_ATTR_KNOWN: u64 = D3_VFS_ATTR_EXEC;

/// U43 additive exec lease: `[op, name0..name3]`. tmpfs atomically
/// checks ATTR_EXEC and opens a read-only handle; ACK carries fd.
/// While any such handle owns the file generation, WRITE, truncate,
/// DELETE and non-query ATTR refuse BUSY. CLOSE/epoch teardown/death
/// cleanup release the lease. Existing OPEN and read ops keep their wire.
pub const D3_VFS_EXEC_OPEN: u64 = 0x4C;
/// `[op, exec_fd]`: advance up to four bytes and reply
/// `D3_OP_CHUNK | u32_le_data << 32`, zero padded at the final tail.
/// At EOF reply exact DONE. A normal fd refuses PERMISSION. Payload
/// bytes are never untagged pull words; binary sentinels stay data.
pub const D3_VFS_EXEC_READ: u64 = 0x4D;

/// U44: `[op, fd, len]` stages up to D3_BULK_MAX bytes, advances the
/// ordinary fd cursor, and returns CHUNK | actual_byte_count << 32.
/// Zero requested length is malformed. The pull uses NEXT_TAGGED,
/// never raw NEXT. Existing READ/READ_BULK keep their raw wire.
pub const D3_VFS_READ_TAGGED: u64 = 0x4E;
/// `[op]`: CHUNK | u32_le_data << 32, with a zero-padded final tail;
/// exact DONE after the count returned by READ_TAGGED. Mixed raw/tagged
/// pulls refuse MALFORMED and abandon both cursors. Non-pull operations
/// and epoch teardown abandon the tagged stage. No retry after a lapse.
pub const D3_VFS_NEXT_TAGGED: u64 = 0x4F;
/// `[op, name0..name3]`: atomically create and open an absent name,
/// attributes zero, returning ACK | fd << 32. An existing name refuses
/// EXISTS without truncation; fd exhaustion refuses before creation.
/// Read-only providers refuse READ_ONLY. Legacy CREATE is unchanged.
pub const D3_VFS_CREATE_NEW: u64 = 0x50;
/// `[op, fd]`: size of the session-owned regular file, ACK | len << 32.
/// Lengths beyond u32 refuse FILE_TOO_LARGE. Unlike the legacy named
/// STAT pull, sizes 0x35 and 0x37 remain representable. Both native
/// providers serve it; ownership and generation gates match READ.
pub const D3_VFS_FSTAT: u64 = 0x51;

/// U46: flat metadata snapshot, `[op]`, CHUNK with exact row count.
/// Rows are pulled by NEXT_TAGGED, then one exact DONE. Legacy LS stays.
pub const D3_VFS_LS_TAGGED: u64 = 0x52;
/// U46: one named metadata row, `[op, name0..3]`, CHUNK with count 1.
/// Name validation uses d3_tagged_name_ok, not raw-pull sentinel rules.
pub const D3_VFS_STAT_TAGGED: u64 = 0x53;
/// Metadata row: name[32], little-endian u64 size, type and EXEC attrs.
pub const D3_VFS_METADATA_BYTES: usize = 56;
/// Complete listing bound. Providers refuse rather than truncate past it.
pub const D3_VFS_METADATA_MAX: usize = 16;

/// U47: `[op, name0..3]`, canonical tagged name, ACK | fd << 32.
/// Normal session-owned handle, zero cursor; no EXEC lease or grant.
/// Unlike legacy OPEN, names with raw-pull sentinel words are accepted.
pub const D3_VFS_OPEN_NAMED: u64 = 0x54;
/// U47: atomically create/open an absent canonical tagged name.
/// ACK | fd << 32, initial size/attrs zero; EXISTS never truncates.
/// File/fd exhaustion refuses before creation; the block VFS stays RO.
pub const D3_VFS_CREATE_NEW_NAMED: u64 = 0x55;
/// U48: `[op, name0..3]`, canonical tagged name, exact ACK on removal.
/// RAM deletion shares existing EXEC-lease, generation and page-scrub rules.
/// Typed refusals do not remove; the block VFS stays READ_ONLY.
pub const D3_VFS_DELETE_NAMED: u64 = 0x56;

/// U51 / ADR-0021: VFS -> blk `[op, lba, count]`, count 1..=4.
/// Exact tagged CHUNK(count*512) arms four-byte binary pulls.
pub const D3_OP_LOAD_RANGE_TAGGED: u64 = 0x57;
/// U51 / ADR-0021: VFS -> blk `[op]`. Tagged CHUNK(u32 payload),
/// exact tagged DONE(0) at EOF; no data value aliases control/status.
pub const D3_OP_NEXT_RANGE_TAGGED: u64 = 0x58;

/// Canonical nonempty metadata name. Keep the existing name grammar,
/// excluding the raw-u64 sentinel restriction: tagged bytes can name 5/7.
/// This does not change legacy OPEN/STAT/CREATE or their accepted names.
pub fn d3_tagged_name_ok(name: &[u8; 32]) -> bool {
    let len = name.iter().position(|&b| b == 0).unwrap_or(32);
    if len == 0 || name[len..].iter().any(|&b| b != 0) {
        return false;
    }
    let leaf = &name[..len];
    if leaf == b".." || leaf[0].is_ascii_whitespace()
        || leaf[len - 1].is_ascii_whitespace()
    {
        return false;
    }
    !leaf.iter().any(|&b| (1..=4).contains(&b) || b == b'/' || b == b':')
}

/// v2 session bound — the per-tid session table on every vfs-band
/// provider. Chosen against the CDT-arena headroom U.5 proved tight:
/// covers shell + a spawned program + assistant + one spare.
pub const D3_VFS_MAX_SESSIONS: usize = 4;
/// Per-session open-handle bound (the wire fd is opaque to clients;
/// session-owned — a foreign fd is `bad-handle`).
pub const D3_VFS_MAX_FDS: usize = 8;
/// Per-session pull stage bound in bytes — the sector window every v1
/// client already issues; larger `len` reads serve 512 B per READ and
/// the client loops.
pub const D3_VFS_SESS_STAGE: usize = 512;
/// A-U12-BULK band bound in bytes — the ceiling one
/// `D3_VFS_READ_BULK` request may stage (and therefore the per-session
/// stage size on a bulk-serving provider). Declared against the wire's
/// real reply capacity, not inflated past it: the reply word carries
/// one u64 and the pull streams one word per `D3_OP_NEXT`, so the
/// honest bound is provider stage memory — `D3_VFS_MAX_SESSIONS` ×
/// `D3_BULK_MAX` = 16 KiB — sized at twice the blk provider's own
/// 2048-byte reply band (four sectors per `g3` load hop, the largest
/// staged payload a provider reply carries today).
pub const D3_BULK_MAX: usize = 4096;
/// Name words on the wire (the 32-byte ServiceName layout).
pub const D3_VFS_NAME_WORDS: usize = 4;
/// Words per LS dirent row `[name0..name3, byte_len, type]`.
pub const D3_VFS_DIRENT_WORDS: usize = 6;
/// Words per STAT row `[byte_len, type]`.
pub const D3_VFS_STAT_WORDS: usize = 2;
/// Data words carried by one WRITE op (`[op, handle, len, d0..d4]`).
pub const D3_VFS_WRITE_DATA_WORDS: usize = 5;
/// Bytes carried by one WRITE op.
pub const D3_VFS_WRITE_BYTES: usize = D3_VFS_WRITE_DATA_WORDS * 8;

/// Dirent `type` field: regular file.
pub const D3_VFS_TYPE_FILE: u64 = 1;
/// Dirent `type` field: directory (unreachable on the flat providers —
/// recorded so the wire's type vocabulary is closed).
pub const D3_VFS_TYPE_DIR: u64 = 2;

/// SEEK whence: absolute. Starts at 1 so a dropped-words request
/// (whence 0) is `malformed`, not a silent seek to offset 0.
pub const D3_VFS_SEEK_SET: u64 = 1;
/// SEEK whence: relative to the handle's cursor.
pub const D3_VFS_SEEK_CUR: u64 = 2;
/// SEEK whence: relative to end of file.
pub const D3_VFS_SEEK_END: u64 = 3;

/// v2 typed ERR payload — reply `D3_OP_ERR | (code << 32)`.
pub const fn d3_vfs_err(code: u64) -> u64 {
    D3_OP_ERR | (code << 32)
}
/// Decode a v2 ERR code (0 = the v1 untyped ERR).
pub const fn d3_vfs_err_code(word: u64) -> u64 {
    word >> 32
}
/// True when the word IS the bare `D3_OP_ERR` — the pull wire's ERR
/// sentinel exactly (a-d3-corr/F-D3-A-3: the provider pull legs'
/// four-exact set — DONE, ERR, and the kernel lapse band — is the
/// whole stream-control alphabet; a word `≡0x37 mod 2³²` with set
/// high bits is staged DATA, not a terminator). Request-level
/// replies, where `D3_OP_ERR | code<<32` also answers, want
/// `d3_vfs_err_reply`.
pub const fn d3_vfs_is_err(word: u64) -> bool {
    word == D3_OP_ERR
}
/// True when the reply's low word is `D3_OP_ERR` (typed or untyped) —
/// the request-level class: any reply an op can answer in the
/// `D3_OP_ERR | code<<32` shape. NOT the pull-wire alphabet — on a
/// staged stream word this mask names ~2³² aliases as ERR where the
/// providers' exact set names one (F-D3-A-3); only `d3_vfs_is_err`
/// classifies a pulled word.
pub const fn d3_vfs_err_reply(word: u64) -> bool {
    word & 0xffff_ffff == D3_OP_ERR
}
/// Pack a value reply `class | (payload << 32)` (SEEK offset, WRITE
/// byte count).
pub const fn d3_vfs_val(class: u64, payload: u64) -> u64 {
    class | (payload << 32)
}
/// Decode the payload of a `d3_vfs_val` reply.
pub const fn d3_vfs_val_payload(word: u64) -> u64 {
    word >> 32
}

/// Malformed request (missing/short args).
pub const D3_VFS_ERR_MALFORMED: u64 = 1;
/// Unknown op word.
pub const D3_VFS_ERR_UNKNOWN_OP: u64 = 2;
/// Non-HELLO op from a tid with no bound session.
pub const D3_VFS_ERR_NO_SESSION: u64 = 3;
/// HELLO with every session slot bound.
pub const D3_VFS_ERR_SESSIONS_FULL: u64 = 4;
/// Path miss on OPEN/STAT/DELETE.
pub const D3_VFS_ERR_NOT_FOUND: u64 = 5;
/// Handle not open in the caller's session.
pub const D3_VFS_ERR_BAD_HANDLE: u64 = 6;
/// Provider storage exhausted (the tmpfs arena bound).
pub const D3_VFS_ERR_NO_SPACE: u64 = 7;
/// Write-path op on a read-only provider.
pub const D3_VFS_ERR_READ_ONLY: u64 = 8;
/// File table exhausted (the tmpfs file-slot bound).
pub const D3_VFS_ERR_TOO_MANY_FILES: u64 = 9;
/// Session/global handle table exhausted.
pub const D3_VFS_ERR_TOO_MANY_FDS: u64 = 10;
/// Write would exceed the provider's per-file bound.
pub const D3_VFS_ERR_FILE_TOO_LARGE: u64 = 11;
/// Provider I/O failure (device leg, staged read).
pub const D3_VFS_ERR_IO: u64 = 12;
/// The caller's class may not take the op's authority — today the
/// ATTR write path: a kernel-badged (spawned-program) caller asking
/// to set file attrs. tmpfs-exec ruling 5: the exec grant is a
/// boot-class act, not an implication of write authority.
pub const D3_VFS_ERR_PERMISSION: u64 = 13;
/// A file mutation refused because an exec read lease owns its content.
pub const D3_VFS_ERR_BUSY: u64 = 14;
/// CREATE_NEW found an existing name; its content and attributes remain.
pub const D3_VFS_ERR_EXISTS: u64 = 15;

/// A-V1-6 (a-v1-corr): the wire-name bound every name resolver
/// enforces — a 32-byte name field must be NUL-padded: any nonzero
/// byte after the first NUL is refused `malformed`, so the crafted
/// interior-NUL names `a\0x`/`a\0y` can never truncate onto `a`'s
/// object. The D1 mount validator (`block_transport.rs`) already
/// checks this exact padding shape on image entries; this is its
/// wire-side twin. Well-formed in-tree names (`ServiceName::from_str`
/// output) always pass — the bound only refuses raw-wire names no
/// designed caller can author.
///
/// F-VFS-1-2 (a-vfs-corr) extends the bound to the name's alphabet —
/// the classes a minted name must never carry:
///   * control bytes `0x01..=0x04` (the wire's low control band);
///   * `/` and `:` — the namespace grammar's separators (a `:`
///     squats another provider's namespace; a `/` names what the
///     flat grammar can't address — D1 parity);
///   * the exact name `..` (the parent-dir spelling);
///   * leading/trailing ASCII whitespace — the client's arg grammar
///     can't mint it, so the bound refuses it (never stricter than
///     the mint path itself);
///   * sentinel-aliasing packed words: each of the dirent's four
///     name words is u64-packed and compared against the wire's
///     sentinel alphabet — `D3_OP_DONE`, `D3_OP_ERR` (the pull
///     legs' exact-terminator class) and the lapse band via
///     `is_lapse_word` — derived from the constants, never a
///     hand-list. A 1-byte `\x35` name packs word0 = `0x35` = DONE
///     verbatim and would censor every later LS row on every
///     session's pull; that class is now unmintable.
pub const fn d3_wire_name_ok(name: &[u8; 32]) -> bool {
    let mut len = 32;
    let mut i = 0;
    while i < 32 {
        if name[i] == 0 {
            len = i;
            break;
        }
        i += 1;
    }
    let mut j = len;
    while j < 32 {
        if name[j] != 0 {
            return false;
        }
        j += 1;
    }
    let mut k = 0;
    while k < len {
        let b = name[k];
        if (b >= 0x01 && b <= 0x04) || b == b'/' || b == b':' {
            return false;
        }
        k += 1;
    }
    if len == 2 && name[0] == b'.' && name[1] == b'.' {
        return false;
    }
    if len > 0
        && (name[0].is_ascii_whitespace() || name[len - 1].is_ascii_whitespace())
    {
        return false;
    }
    let mut w = 0;
    while w < 4 {
        let mut word = 0u64;
        let mut b = 0;
        while b < 8 {
            word |= (name[w * 8 + b] as u64) << (b * 8);
            b += 1;
        }
        if word == D3_OP_DONE
            || word == D3_OP_ERR
            || crate::syscall_abi::is_lapse_word(word)
        {
            return false;
        }
        w += 1;
    }
    true
}
