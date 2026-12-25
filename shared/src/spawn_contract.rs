//! Track U.5 (R-U-3 / ARCH-DECISION-5): the `pm` spawn-door wire
//! contract — init's own spawn authority served as a bounded
//! reply-bound door, registered under the service name `pm` by init's
//! spawn-door thread. The ops band is `0x70..0x7C` (past CONSOLE
//! `0x60..0x68`; v2 appends KILL/BUDGET and v3 RUNV/ARG past the
//! reply alphabet — the amendment blocks below), and the wire
//! discipline is the A-31-BLK session shape
//! the D3/CONSOLE contracts already ratified, verbatim:
//!
//!   * one requester epoch, bound by `sender_tid` on HELLO;
//!   * non-HELLO non-CLOSE ops without an open epoch take the typed
//!     `no-hello` refusal; a sender other than the bound tid takes
//!     `busy`;
//!   * CLOSE is idempotent and owner-only (a CLOSE with no open epoch
//!     still ACKs — the requested post-state already holds);
//!   * the pull cursor arms on a successful LIST/STATUS and lapses at
//!     the earliest of: the pull reaching its staged end (that NEXT
//!     replies DONE — a lapsed cursor serves DONE to every later NEXT),
//!     the arrival of any op that is not NEXT (the stream is abandoned
//!     and the arriving op dispatches on its own merits), any ERR
//!     reply, CLOSE, or the epoch otherwise ending;
//!   * a HELLO-deposited cap is accepted and immediately revoked —
//!     the wire reserve carries no authority (same as console).
//!
//! Requests are 8 words (`w[0]` = op); every reply is exactly one word,
//! `class | payload<<32` — the reply channel carries a single register
//! (`SYS_REPLY_RECV` has no extra-words path, F-22-2).
//!
//! ## The ops
//!
//! * `SPAWN_OP_HELLO` `0x70` — `[op, ver_min|ver_max<<32, features]`.
//!   Negotiates the epoch; `features` must be 0 on v1 (a non-zero word
//!   is `malformed` — a client claiming capability the door never
//!   published). door9-corr/F-DOOR-9: `w[3..8]` are reserved-zero — a
//!   set reserved word is `malformed` too (the assist door's strict
//!   reserved-word shape; a future extension field must not inherit
//!   pre-validated garbage). `ver_min/ver_max` must intersect the served window
//!   `[1,1]` — an empty window is `unsupported-version`. Replies
//!   `ACK | SPAWN_VERSION<<32`. A HELLO while the epoch is bound to a
//!   LIVE different tid is `busy`; the same tid re-HELLOs idempotently
//!   (lapses any armed pull).
//! * `SPAWN_OP_RUN` `0x71` — `[op, name_w0..w3]` — the program name as
//!   a `ServiceName`-layout 32-byte field (little-endian bytes inside
//!   each word, `libveridian::ipc::ServiceName::into_words`). The door
//!   maps `name` → initramfs member `user-<name>.elf` — the declared
//!   program-manifest bound (U-rev M-U-1a): only the `user-` class of
//!   tar members is a spawnable program; a service ELF name
//!   (`registry`, `vfs_server`, `console`, ...) resolves to an absent
//!   member, never a spawn. RUN is also the pool's liveness sweep
//!   (U-rev M-U-1b): before the acquire, every used band's domain TCB
//!   is probed and a dead one is reaped (see `SPAWN_STATE_EXITED`).
//!   Replies `ACK | pid<<32` or the typed ERR (`malformed`,
//!   `no-such-program`, `program-too-large`, `pool-exhausted`,
//!   `spawn-failed`). RUN is synchronous — the reply lands only after
//!   the domain's TCB starts (or the refusal is decided).
//! * `SPAWN_OP_LIST` `0x72` — `[op]` — arms a pull over the process
//!   table at reply time: `ACK | row_count<<32`, then each NEXT serves
//!   one word of the flattened `row_count * SPAWN_ROW_WORDS` stream,
//!   `DONE` past the end. Row order is pid order (registration order).
//!   A LIST while a pull is armed abandons the old stream and arms
//!   fresh.
//! * `SPAWN_OP_STATUS` `0x73` — `[op, pid]` — LIST scoped to one row:
//!   `ACK | 1<<32` and the pull arms on that row's `SPAWN_ROW_WORDS`
//!   words; an unknown pid is `no-such-pid` (not an empty stream — the
//!   client asked about a row that was never registered).
//! * `SPAWN_OP_NEXT` `0x74` — `[op]` — one staged word per call. With
//!   no armed pull it is `DONE` by definition (idle NEXT is DONE).
//! * `SPAWN_OP_CLOSE` `0x75` — `[op]` — end the epoch: lapse any armed
//!   pull, clear the tid binding, `ACK`. Idempotent on a dead epoch;
//!   `busy` from a live foreign sender.
//! * `SPAWN_OP_RUNV` `0x7B` — `[op, name_w0..w3, argc, envc]`, w7
//!   reserved 0 — RUN with argv/envp: the same member resolve and ELF
//!   preflight as RUN at arm time, then `argc + envc` bounded string
//!   entries stage inbound through ARG (the amendment block below).
//! * `SPAWN_OP_ARG` `0x7C` — `[op, seq, str_w0..w3]`, w6..w7 reserved 0
//!   — pushes one staged entry of an armed RUNV (the inbound mirror
//!   of NEXT); the final entry commits the spawn and replies
//!   `ACK | pid<<32` like RUN.
//!
//! ## The reply alphabet
//!
//! * `SPAWN_OP_ACK` `0x76` — payload: negotiated version (HELLO), pid
//!   (RUN), live row count (LIST), `1` (STATUS), `0` (CLOSE).
//! * `SPAWN_OP_ERR` `0x77` — payload is a `SPAWN_ERR_*` code.
//! * `SPAWN_OP_DONE` `0x78` — pull terminator (also the idle-NEXT
//!   reply).
//!
//! ## The refusal taxonomy (closed)
//!
//! `malformed` (wire shape), `unsupported-version` (empty HELLO
//! window), `unknown-op`, `no-hello` (gated op without epoch), `busy`
//! (foreign tid on a live epoch), `no-such-program` (name not in the
//! initramfs program set), `pool-exhausted` (the programmatic pool is
//! full — the honest bound, refuse typed never die), `spawn-failed`
//! (the domain spawn path's own preflight refused), `no-such-pid`
//! (STATUS on an unregistered pid), `program-too-large` (ELF staging
//! demand over the declared per-program bound).
//! Freeze status: frozen at v3, window [1,3] — R0.12 (Phase 40.2,
//! `docs/ring0/ABI-FREEZE-1.0.md` §7; the v2 and v3 amendments append
//! under the contract's own convention).

/// v1 request ops.
pub const SPAWN_OP_HELLO: u64 = 0x70;
pub const SPAWN_OP_RUN: u64 = 0x71;
pub const SPAWN_OP_LIST: u64 = 0x72;
pub const SPAWN_OP_STATUS: u64 = 0x73;
pub const SPAWN_OP_NEXT: u64 = 0x74;
pub const SPAWN_OP_CLOSE: u64 = 0x75;

/// v1 reply classes (payload rides `<<32` — same packing as D3/CONSOLE).
pub const SPAWN_OP_ACK: u64 = 0x76;
pub const SPAWN_OP_ERR: u64 = 0x77;
pub const SPAWN_OP_DONE: u64 = 0x78;

/// v2 request ops (Track U.8 — appended past the reply alphabet
/// under the file's own D3-v1.1 amendment convention: existing ops'
/// wire shapes never change; new ops continue the number sequence).
pub const SPAWN_OP_KILL: u64 = 0x79;
pub const SPAWN_OP_BUDGET: u64 = 0x7A;

/// v3 request ops (Track U Wave B1 — SPAWN-RUNV, the amendment block
/// below): `RUNV` is RUN with a staged argv/envp; `ARG` pushes one
/// staged string entry per call — the inbound-direction mirror of
/// the NEXT pull.
pub const SPAWN_OP_RUNV: u64 = 0x7B;
pub const SPAWN_OP_ARG: u64 = 0x7C;

/// The single version this contract serves — v2 adds KILL/BUDGET,
/// v3 adds RUNV/ARG; an epoch negotiated below an op's version
/// refuses it `unsupported-version`.
pub const SPAWN_VERSION: u32 = 3;
pub const SPAWN_VERSION_MIN: u32 = 1;
pub const SPAWN_VERSION_MAX: u32 = 3;

/// VB1 negotiation — max-of-intersection, the assist/console rule
/// verbatim. `None` is the empty window: the door replies
/// `unsupported-version`, never a silent fallback.
/// corr/pm-internals-r1 (F-PMINT-4): an inverted window
/// (`client_min > client_max`) is empty too — it must refuse rather
/// than bind the epoch below the caller's own floor.
pub const fn spawn_negotiate_version(client_min: u32, client_max: u32) -> Option<u32> {
    if client_min > client_max
        || client_max < SPAWN_VERSION_MIN
        || client_min > SPAWN_VERSION_MAX
    {
        return None;
    }
    if client_max < SPAWN_VERSION_MAX {
        Some(client_max)
    } else {
        Some(SPAWN_VERSION_MAX)
    }
}

/// Request words (`w[0]` = op).
pub const SPAWN_REQUEST_WORDS: usize = 8;
/// Program-name field words on RUN (`w[1..5]` — the `ServiceName`
/// 32-byte layout).
pub const SPAWN_NAME_WORDS: usize = 4;
/// Program-name byte bound — the door appends `user-` + `.elf`
/// door-side into its own member buffer; the name field itself stays
/// inside the `ServiceName` layout.
pub const SPAWN_MAX_NAME_BYTES: usize = 28;

/// RUNV header words — `[op, name_w0..w3, argc, envc]`; `w[7]` is
/// reserved and must be 0.
pub const SPAWN_RUNV_WORDS: usize = 7;
/// ARG entry-push words — `[op, seq, str_w0..w3]`; `w[6]`/`w[7]` are
/// reserved and must be 0.
pub const SPAWN_ARG_WORDS: usize = 6;
/// One staged entry's wire field — 4 words, the `ServiceName` 32-byte
/// layout (little-endian bytes inside each word, NUL-terminated,
/// zero tail).
pub const SPAWN_ARG_FIELD_WORDS: usize = 4;
/// Entry byte cap — the field is 32 B with a mandatory NUL, so an
/// entry's text is ≤31 bytes of printable ASCII (0x20..=0x7E).
pub const SPAWN_ARG_BYTES: usize = 32;
/// The argv count bound — `argc` ∈ `1..=SPAWN_ARGV_MAX`; argv[0] is
/// the program name by POSIX convention, so a zero-arg RUNV is
/// `malformed`, never a silent argv-less spawn.
pub const SPAWN_ARGV_MAX: usize = 8;
/// The envp count bound — `envc` ∈ `0..=SPAWN_ENVP_MAX`; each envp
/// entry must carry `=` at position ≥1 (`NAME=value`).
pub const SPAWN_ENVP_MAX: usize = 8;

/// Pack one bounded text entry into an ARG wire field — `None` when
/// the text is over `SPAWN_ARG_BYTES - 1` or carries a byte outside
/// printable ASCII (0x20..=0x7E). The field's tail is zeroed — the
/// wire entry is NUL-terminated by construction and the decoder
/// requires the clean tail.
pub fn spawn_entry_pack(text: &[u8], out: &mut [u64; SPAWN_ARG_FIELD_WORDS]) -> bool {
    *out = [0; SPAWN_ARG_FIELD_WORDS];
    if text.len() >= SPAWN_ARG_BYTES {
        return false;
    }
    for (i, &b) in text.iter().enumerate() {
        if !(0x20..=0x7e).contains(&b) {
            *out = [0; SPAWN_ARG_FIELD_WORDS];
            return false;
        }
        out[i >> 3] |= (b as u64) << ((i & 7) * 8);
    }
    true
}

/// Decode an ARG entry field — the strict wire shape: an in-field
/// NUL (its position is the text length), every byte before it
/// printable ASCII, every byte past it zero (the wire-overrun
/// refusal). `out` receives the text; `Some(len)` on success.
pub fn spawn_entry_decode(
    field: &[u64; SPAWN_ARG_FIELD_WORDS],
    out: &mut [u8; SPAWN_ARG_BYTES],
) -> Option<usize> {
    let mut bytes = [0u8; SPAWN_ARG_BYTES];
    for (i, w) in field.iter().enumerate() {
        bytes[i * 8..i * 8 + 8].copy_from_slice(&w.to_le_bytes());
    }
    let len = bytes.iter().position(|&b| b == 0)?;
    for &b in &bytes[..len] {
        if !(0x20..=0x7e).contains(&b) {
            return None;
        }
    }
    if bytes[len..].iter().any(|&b| b != 0) {
        return None;
    }
    out[..len].copy_from_slice(&bytes[..len]);
    Some(len)
}
/// One process-table row on the LIST/STATUS pull: `[pid, state, name_w0..w3]`.
/// ADR-0013 (exit-status amendment): word 1 packs
/// `state | exit_code<<32` — `state` keeps the low-32 class
/// (LIVE/EXITED/KILLED/FAULTED), the kernel-carried status's `code`
/// rides the high half. Live rows and zero-code deaths read exactly
/// as before; a pre-amendment reader sees `state` unchanged.
pub const SPAWN_ROW_WORDS: usize = 6;

/// Process states v1 publishes. `live` is what init corroborates at
/// spawn; `exited` is the RUN-time lazy sweep's honest record — the
/// band's domain TCB no longer resolves (the 28.7 exit path:
/// SYS_PROCESS_EXIT marks the thread dying+Inactive and the
/// scheduler's post-switch reaper erases it). U-rev M-U-1b — an
/// exited row's band is already released back to the pool.
pub const SPAWN_STATE_LIVE: u64 = 1;
/// The row's domain exited — its band TCB failed the door's liveness
/// probe on a later RUN and the band was reaped.
pub const SPAWN_STATE_EXITED: u64 = 2;
/// The row's domain was killed by KILL — a door-initiated teardown,
/// distinct from the sweep-observed `exited` (the exit-status record
/// is the state word — see the v2 amendment note).
pub const SPAWN_STATE_KILLED: u64 = 3;
/// ADR-0013: the row's domain faulted — the sweep read a
/// `EXIT_CLASS_FAULTED` kernel status for the band's TCB before
/// reap. Distinct from `exited`/`killed` so the fault is never
/// misreported as an orderly teardown.
pub const SPAWN_STATE_FAULTED: u64 = 4;

/// The closed ERR payload space.
pub const SPAWN_ERR_MALFORMED: u64 = 1;
pub const SPAWN_ERR_UNSUPPORTED_VERSION: u64 = 2;
pub const SPAWN_ERR_UNKNOWN_OP: u64 = 3;
pub const SPAWN_ERR_NO_HELLO: u64 = 4;
pub const SPAWN_ERR_BUSY: u64 = 5;
pub const SPAWN_ERR_NO_SUCH_PROGRAM: u64 = 6;
pub const SPAWN_ERR_POOL_EXHAUSTED: u64 = 7;
pub const SPAWN_ERR_SPAWN_FAILED: u64 = 8;
pub const SPAWN_ERR_NO_SUCH_PID: u64 = 9;
pub const SPAWN_ERR_PROGRAM_TOO_LARGE: u64 = 10;
/// v2 refusals (U8): the pid's row names no pool band — a service,
/// agent, or boot row; KILL kills spawned programs only (R-U-3).
pub const SPAWN_ERR_NOT_SPAWNED: u64 = 11;
/// The row's domain is already dead — a `exited`/`killed` state, or
/// the liveness probe found the band's domain gone mid-request.
pub const SPAWN_ERR_ALREADY_EXITED: u64 = 12;
/// The kernel's TCB_DELETE refused the kill (the only refusal the
/// door doesn't own — transient, retry-legal).
pub const SPAWN_ERR_KILL_FAILED: u64 = 13;

/// `SPAWN_ERR_FORBIDDEN` `14` — an init-authority op (`RUN`/`KILL`/
/// `BUDGET`) arrived from a caller whose kernel-delivered sender tid
/// is a live program band's spawned tid (the spawned-program class —
/// M-U2-3). The class mark is structural, never a name check.
pub const SPAWN_ERR_FORBIDDEN: u64 = 14;

/// `SPAWN_ERR_PROC_TABLE_FULL` `15` — RUN completed the spawn but
/// the proc table could not record it (`record` returned 0): a
/// pid-less domain would be unkillable, so the band is torn down
/// and the refusal is typed (m-U2-6).
pub const SPAWN_ERR_PROC_TABLE_FULL: u64 = 15;

/// `SPAWN_ERR_STALE_BINDING` `16` — KILL's victim-identity check's
/// refusal (a-i1-corr/A-I1-1) — the check itself is RETIRED at
/// corr/probe-death-siblings (F-AVS-1 sibling): the R|W|G scratch
/// probe read every foreign tid dead on AUTHORITY, and the guarded
/// state is unconstructible anyway (tids never reused, nothing
/// rebinds a band TCB). The code stays reserved in the closed
/// alphabet — never emitted, never reissued.
pub const SPAWN_ERR_STALE_BINDING: u64 = 16;

/// orch5-exec (additive): the refusals a `disk:` program can earn on top
/// of `no-such-program`/`program-too-large`. `BAD_ELF` `17` — the bytes
/// read from the disk failed the strict image validation; nothing was
/// spawned.
pub const SPAWN_ERR_BAD_ELF: u64 = 17;
/// `IO` `18` — the disk provider refused, lapsed or returned a short read.
pub const SPAWN_ERR_IO: u64 = 18;

/// orch5-exec: a RUN/RUNV name field that starts with this prefix names a
/// file of the persistent `disk:` namespace, never a boot member. A name
/// without the prefix keeps meaning the boot member only (`:` was, and
/// stays, refused in a member name), so neither class can shadow the other.
pub const SPAWN_DISK_PREFIX: &str = "disk:";

/// Split a RUN/RUNV name (its text, no NULs) into the disk file it names:
/// `Some(file)` iff it is `disk:` + 1.. bytes of `[A-Za-z0-9_.-]` not
/// starting with a dot, and the whole name fits `SPAWN_MAX_NAME_BYTES`.
pub fn spawn_disk_file(name: &[u8]) -> Option<&[u8]> {
    let file = name.strip_prefix(SPAWN_DISK_PREFIX.as_bytes())?;
    if name.len() > SPAWN_MAX_NAME_BYTES || file.is_empty() || file[0] == b'.' {
        return None;
    }
    if file
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
    {
        Some(file)
    } else {
        None
    }
}

/// The service name the door registers under (`registry` OP_REGISTER).
pub const SPAWN_SERVICE_NAME: &str = "pm";

/// Pack a reply word: `class | payload<<32`.
pub const fn spawn_reply(class: u64, payload: u64) -> u64 {
    class | (payload << 32)
}

/// Split a reply word into `(class, payload)`.
pub const fn spawn_reply_split(word: u64) -> (u64, u64) {
    (word & 0xffff_ffff, word >> 32)
}

/// The v1 request ops in band order — the door refuses anything else
/// `unknown-op`; a client may feature-check against this list.
pub const SPAWN_REQUEST_OPS_V1: [u64; 6] = [
    SPAWN_OP_HELLO,
    SPAWN_OP_RUN,
    SPAWN_OP_LIST,
    SPAWN_OP_STATUS,
    SPAWN_OP_NEXT,
    SPAWN_OP_CLOSE,
];

/// The v1 reply classes.
pub const SPAWN_REPLY_OPS_V1: [u64; 3] = [SPAWN_OP_ACK, SPAWN_OP_ERR, SPAWN_OP_DONE];

/// The v1 ERR payload codes in band order (closed space — a client
/// prints the code it cannot name).
pub const SPAWN_ERR_CODES_V1: [u64; 10] = [
    SPAWN_ERR_MALFORMED,
    SPAWN_ERR_UNSUPPORTED_VERSION,
    SPAWN_ERR_UNKNOWN_OP,
    SPAWN_ERR_NO_HELLO,
    SPAWN_ERR_BUSY,
    SPAWN_ERR_NO_SUCH_PROGRAM,
    SPAWN_ERR_POOL_EXHAUSTED,
    SPAWN_ERR_SPAWN_FAILED,
    SPAWN_ERR_NO_SUCH_PID,
    SPAWN_ERR_PROGRAM_TOO_LARGE,
];

/// The v2 request ops — appended under the amendment convention.
pub const SPAWN_REQUEST_OPS_V2: [u64; 2] = [SPAWN_OP_KILL, SPAWN_OP_BUDGET];

/// The v3 request ops (Track U Wave B1) — appended under the same
/// convention: RUNV carries the name + entry counts, ARG pushes one
/// staged entry per call.
pub const SPAWN_REQUEST_OPS_V3: [u64; 2] = [SPAWN_OP_RUNV, SPAWN_OP_ARG];

/// The v2 ERR codes — the refusal alphabet stays contiguous 1..=16
/// (11..=13 at U8; `FORBIDDEN`/`PROC_TABLE_FULL` adjoin under the
/// U-corr2 amendment; `STALE_BINDING` adjoins under the a-i1-corr
/// amendment).
pub const SPAWN_ERR_CODES_V2: [u64; 6] = [
    SPAWN_ERR_NOT_SPAWNED,
    SPAWN_ERR_ALREADY_EXITED,
    SPAWN_ERR_KILL_FAILED,
    SPAWN_ERR_FORBIDDEN,
    SPAWN_ERR_PROC_TABLE_FULL,
    SPAWN_ERR_STALE_BINDING,
];

/// orch5-exec: the `disk:` program refusals, contiguous past V2.
pub const SPAWN_ERR_CODES_V3: [u64; 2] = [SPAWN_ERR_BAD_ELF, SPAWN_ERR_IO];

/// One BUDGET pull row — `[totals|band_index, live|used, ...]`; the
/// pull carries one totals row then one row per pool band:
/// totals `[max_programs, live_bands, band_stride, stage_slots,
/// pool_base, pool_limit]`, band `[band_index, used, cnode_slot,
/// tcb_slot, stage_base, stage_limit]`.
pub const SPAWN_BUDGET_ROW_WORDS: usize = 6;

// ─── Track U.8 amendment (lifecycle + observability) ─────────────
//
// `SPAWN_OP_KILL` `0x79` — `[op, pid]` — terminate a spawned domain
// by pid through the same teardown the lazy reap uses (liveness
// probe → real TCB_DELETE → band revokes → row state → pool
// release). The refusal lattice, all typed: `no-such-pid` (no proc
// row), `already-exited` (row not `live`, or the band's domain
// already died — a kill that wins no race), `not-spawned` (the row
// names no pool band — service/agent/boot rows sit outside KILL's
// authority: R-U-3), `kill-failed` (the kernel's TCB_DELETE itself
// refused — the only refusal the door doesn't own; transient,
// retry-legal). A successful kill records `SPAWN_STATE_KILLED`.
//
// `SPAWN_OP_BUDGET` `0x7A` — `[op]` — arms a pull over the spawn
// budget: `ACK | row_count<<32` (1 totals row + 1 row per pool band,
// `SPAWN_BUDGET_ROW_WORDS` words each). The accounting's named
// limit, verbatim: the kernel's untyped watermark is an internal
// monotone retype counter with NO init-readable surface — band
// occupancy is the entire honest budget figure (R-U-6 stands; no
// debug-syscall door exists).
//
// Exit status (ADR-0013): `SYS_PROCESS_EXIT` gained a status word —
// RDI carries the caller's low-32 exit code; the kernel stamps the
// class (`exited`/`killed`/`faulted`) in the status word's high 32
// bits, kernel-assigned on each terminal transition so userland
// cannot forge a kill or fault. The proc row's low-32 `state` stays
// the class; the code rides `state | exit_code<<32` in word 1.
// Kill/fault codes are kernel evidence, never caller-supplied.
//
// STATUS becomes a sweep entry point like RUN/KILL (the U-rev
// read-only rule is amended here): a served row's `live` is fresh —
// checked against the band TCB, never the optimistic window — while
// LIST stays the read-only pull. v2 ops on a v1-negotiated epoch
// take `unsupported-version`; the reply alphabet, row shapes, and
// every v1 op's wire are unchanged.

// ─── Track U-corr2 amendment (death-blind doors) ─────────────────
//
// M-U2-1 dead-epoch reclaim — RETIRED at corr/probe-death-siblings
// (F-AVS-1 sibling, A-AVS-14): the probe was a `SYS_TCB_BIND_THREAD`
// on an R|W|G scratch TCB, which fails every foreign tid on
// AUTHORITY (the kernel's cross-root REVOKE gate), never on death —
// so it freed LIVE bound epochs to any colliding HELLO. No
// confirmed-dead oracle for a foreign tid exists on this wire, so a
// bound epoch is released only by its holder's own CLOSE; a dead
// holder's parked epoch leaks rather than being reaped on a false
// proof (the leak is safer than reaping the living). Parking is
// not death: a parked-but-alive holder is a legitimate lease —
// `busy` stands for as long as the epoch is bound.
//
// M-U2-3 caller-class gate. `RUN`/`KILL`/`BUDGET` are init-
// authority ops: a caller whose kernel-delivered `sender_tid` is a
// live program band's spawned tid earns `forbidden` typed, never
// the op. The mark is structural, never a name: RUN records the
// spawned thread's `SYS_TCB_CREATE`-returned tid on the pool band;
// the door matches `sender_tid` (kernel-written into the delivered
// message — the caller cannot lie about its own tid) against the
// live-band map; every band release clears the entry. A cap-
// carried badge was considered and dropped: IPC transfer requires
// GRANT on the deposited cap, and any cap carrying GRANT is
// re-mintable by its holder — a badge minted onto a transferable
// cap is always forgeable in-domain; the tid class cannot be
// forged because the caller never authors it. Services, agents,
// and the shell run no pool band — their tids never match, so the
// unbadged path is untouched. The epoch-lifecycle and read/pull
// ops (HELLO/CLOSE/LIST/STATUS/NEXT) stay open to a spawned-
// program caller: a bound holder is a bounded read lease —
// non-mutating, reclaimed on death by M-U2-1. The residual is
// named: a LIVE spawned-program holder still occupies the epoch
// for the duration of its lease; that is a legitimate live lease,
// never a permanent brick (its death is reclaimed, its ops cannot
// mutate). `forbidden` is v2-appended code 14 — a spawned-program
// caller on a v1-negotiated epoch still earns it (the alphabet is
// closed globally, not per-epoch).
//
// m-U2-6 proc-table bound. `record` returning 0 (table full) now
// refuses the RUN typed `proc-table-full` and tears the spawned
// band down — a pid-less domain could never be KILLed by pid, so
// the spawn rolls back instead of recording nothing.

// ─── Track U Wave B1 amendment (SPAWN-RUNV — argv/envp transport) ─
//
// `SPAWN_OP_RUNV` `0x7B` — `[op, name_w0..w3, argc, envc]`, w7
// reserved 0 — RUN with a staged argv/envp. `argc` ∈
// 1..=SPAWN_ARGV_MAX (argv[0] is the program name — the POSIX
// convention, so argc ≥ 1) and `envc` ∈ 0..=SPAWN_ENVP_MAX; a count
// past its cap or a set reserved word is `malformed`. The arm runs
// RUN's full arm-time preflight — name decode, `user-<name>.elf`
// member resolve, the ELF demand bound — and replies
// `ACK | total<<32` (total = argc + envc) with the staged-entry
// sequence armed, or the typed refusal verbatim (malformed /
// no-such-program / program-too-large).
//
// `SPAWN_OP_ARG` `0x7C` — `[op, seq, str_w0..w3]`, w6..w7 reserved 0
// — pushes one staged entry, `seq` in order `0..total` (the argv
// entries first, then envp). Each entry's field is the strict shape
// `spawn_entry_decode` enforces: an in-field NUL, ≤31 bytes of
// printable ASCII before it, a zero tail past it; envp entries
// additionally carry `=` at position ≥1. A non-final push replies
// `ACK | (seq+1)<<32` (the next seq the door expects — the flow-
// control acknowledgement). The final push COMMITS: the pool
// acquire → spawn → record leg runs RUN's own path and replies
// `ACK | pid<<32` or RUN's typed refusal (`pool-exhausted`,
// `spawn-failed`, `proc-table-full`). An ARG with no stage armed,
// a seq out of order, or a field failing the decode is `malformed`
// — and the stage lapses: the contract's ERR-lapses rule applied to
// the inbound direction.
//
// Wire-shape rationale: the request's 8-word ceiling rules an
// inline argv vector out of the header, so entries travel as a
// bounded inbound STAGE — the NEXT pull's arm/lapse/drain
// discipline run in reverse, owner-scoped (door9-corr): any non-ARG
// op FROM THE BOUND OWNER, any ERR reply to the owner, CLOSE, or
// epoch end lapses the stage — a foreign `busy`/`no-hello` refusal
// leaves another owner's armed stage untouched; a re-RUNV abandons
// and re-arms.
// Chosen over a deposited-frame channel: no cap hand-off, no
// unbounded block, and the refusal decision stays atomic — every
// refusal (count, charset, termination, seq) precedes the commit,
// so a malformed set can never half-spawn.
//
// Delivery: the staged set lands in the child's DDENV page — the
// boot contract the domain already reads through arg0 — as the v3
// `args` block (`DdenvArgs`; `DDENV_VERSION` 2 → 3 under ddenv's
// own field-change rule, never a silent extension). RUN/claim
// spawns stamp the block zeroed — `argc == 0` is the honest
// no-argv record on a v3 page, not a v2 layout.
//
// RUNV/ARG join the init-authority caller-class gate (the same
// `PM_SPAWN_CLIENTS` + band-tid rules as RUN/KILL/BUDGET) and need
// a v3-negotiated epoch — `epoch_ver < 3` answers
// `unsupported-version`. Every v1/v2 wire shape is unchanged; the
// op sequence continues past BUDGET, never a reshuffle.

// ─── a-i1-corr amendment (audit-init-1 dispositions) ────────────
//
// A-I1-1 KILL victim-identity check. A band TCB cap whose binding
// outlived its thread resolves the recycled index's next thread as
// if it were the band's — a `kill` would then delete an innocent
// (the stale-binding chain the audit found: wedge + wrong-victim).
// Post-fix the state is unreachable — `delete_thread` sweeps every
// bound TCB object, and `SYS_TCB_BIND_THREAD` refuses a target on
// the death path — but the door still proves identity before the
// delete: it binds its scratch probe TCB to the band's recorded
// spawn tid, and a dead recorded tid under a live-resolving band
// cap answers typed `stale-binding` (`16`). The refusal never
// deletes and never reaps — the sweep's corrected state, not a
// guessed victim, clears the band. The code adjoins contiguously
// per the amendment convention; every existing op's wire shape is
// unchanged.
//
// A-I1-4 sanctioned probe-priority — SUPERSEDED at a-wave4-corr
// (m-WAVE4-3): `SYS_TCB_BIND_THREAD` no longer applies the probe
// object's stored priority to the probed thread — the bind arm
// reads `configured_priority()`, which is `None` on a never-
// `set_priority`'d scratch TCB (retype default `128` untouched),
// so the sanctioned probe-priority posture is retired by the
// read-only liveness verb this record deferred to as over-scope.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_roundtrip() {
        for class in SPAWN_REPLY_OPS_V1 {
            for payload in [0u64, 1, 7, u32::MAX as u64] {
                let (c, p) = spawn_reply_split(spawn_reply(class, payload));
                assert_eq!(c, class);
                assert_eq!(p, payload);
            }
        }
    }

    #[test]
    fn request_band_is_closed_and_ordered() {
        // Six request ops, contiguous from HELLO through CLOSE, all
        // below the reply alphabet.
        assert_eq!(SPAWN_REQUEST_OPS_V1.len(), 6);
        for (i, op) in SPAWN_REQUEST_OPS_V1.iter().enumerate() {
            assert_eq!(*op, SPAWN_OP_HELLO + i as u64);
        }
        for op in SPAWN_REQUEST_OPS_V1 {
            assert!(op < SPAWN_OP_ACK);
        }
        assert_eq!(SPAWN_REPLY_OPS_V1.len(), 3);
        assert_eq!(SPAWN_ERR_CODES_V1.len(), 10);
        // v2 ops continue the sequence past the reply alphabet.
        for (i, op) in SPAWN_REQUEST_OPS_V2.iter().enumerate() {
            assert_eq!(*op, SPAWN_OP_DONE + 1 + i as u64);
        }
        assert_eq!(SPAWN_ERR_CODES_V2.len(), 6);
        assert_eq!(SPAWN_ERR_CODES_V2[0], SPAWN_ERR_CODES_V1[9] + 1);
        for (i, code) in SPAWN_ERR_CODES_V2.iter().enumerate() {
            assert_eq!(*code, 11 + i as u64);
        }
        // v3 ops continue the sequence past BUDGET.
        assert_eq!(SPAWN_REQUEST_OPS_V3, [0x7B, 0x7C]);
        for (i, op) in SPAWN_REQUEST_OPS_V3.iter().enumerate() {
            assert_eq!(*op, SPAWN_OP_BUDGET + 1 + i as u64);
        }
    }

    #[test]
    fn entry_field_roundtrip() {
        // The pack/decode pair shares the strict wire shape — a
        // staged entry is NUL-terminated inside the 4-word field
        // with a clean tail.
        let mut field = [0u64; SPAWN_ARG_FIELD_WORDS];
        let mut text = [0u8; SPAWN_ARG_BYTES];
        for sample in [&b"fetch"[..], &b"hello.txt"[..], &b"K=V"[..], &b""[..]] {
            assert!(spawn_entry_pack(sample, &mut field));
            let len = spawn_entry_decode(&field, &mut text).expect("decode");
            assert_eq!(&text[..len], sample);
        }
        // Over-cap, unprintable, dirty tail, no-NUL — all refuse.
        assert!(!spawn_entry_pack(&[b'x'; SPAWN_ARG_BYTES], &mut field));
        assert!(!spawn_entry_pack(&[0x01], &mut field));
        field = [u64::MAX; SPAWN_ARG_FIELD_WORDS];
        assert_eq!(spawn_entry_decode(&field, &mut text), None);
        field = [0x00ff_ffff_ffff_ffff, 0, 0, 0];
        assert_eq!(spawn_entry_decode(&field, &mut text), None);
    }

    #[test]
    fn disk_names_are_explicit_and_bounded() {
        assert_eq!(spawn_disk_file(b"disk:hello"), Some(&b"hello"[..]));
        assert_eq!(spawn_disk_file(b"disk:my-prog_2.elf"), Some(&b"my-prog_2.elf"[..]));
        for bad in [
            &b"hello"[..], b"disk", b"disk:", b"disk:.hid", b"disk:a/b", b"disk:a:b",
            b"disk:disk:a", b"disk:a b", b"DISK:a", b"tmp:a", b"xdisk:a",
            b"disk:aaaaaaaaaaaaaaaaaaaaaaaa", // 29 bytes
        ] {
            assert_eq!(spawn_disk_file(bad), None, "{bad:?}");
        }
        assert!(spawn_disk_file(b"disk:aaaaaaaaaaaaaaaaaaaaaaa").is_some()); // 28
        for (i, code) in SPAWN_ERR_CODES_V3.iter().enumerate() {
            assert_eq!(*code, 17 + i as u64);
        }
    }

    #[test]
    fn name_field_geometry() {
        // name + ".elf" must stay inside the 32-byte ServiceName field.
        assert!(SPAWN_MAX_NAME_BYTES + 4 <= SPAWN_NAME_WORDS * 8);
        assert_eq!(SPAWN_ROW_WORDS, 2 + SPAWN_NAME_WORDS);
    }
}
