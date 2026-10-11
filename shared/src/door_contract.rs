//! DOOR — the service-door contract (Track U Wave C, C1).
//!
//! One named surface for the discipline `d3` (`d3_contract.rs`,
//! vfs_server + tmpfs), `console` (`console_contract.rs`), `spawn`
//! (`spawn_contract.rs`, `init/src/spawn_door.rs`), and `assist`
//! (`assist_contract.rs`, `assistant`) each re-implemented: the
//! HELLO-bound epoch, the deadline-armed reply-bound transport, the
//! staged NEXT pull, the typed ERR alphabet, the `*_PROBE_TCB_SLOT`
//! liveness reclaim, and the loop-top deposit revoke. The per-door
//! contracts stay the wire authorities — their op values, alphabets,
//! and semantics are frozen at their own rows. This file names the
//! shared SHAPE (and its wire-geometry constants) so the next service
//! lands on the pattern instead of re-deriving it, and so pins cite
//! one surface. No wire change, no ABI drift — the four doors keep
//! their code until a later adoption lane.
//!
//! ── Transport (the frozen hardware rules) ────────────────────────
//!   * A request is one SYS_CALL of up to `DOOR_REQUEST_WORDS` (8)
//!     words; `w[0]` is the op. A reply is exactly ONE word —
//!     `SYS_REPLY_RECV` refuses multi-word replies fail-closed — so
//!     every reply is `class | payload<<32`; `door_reply` /
//!     `door_reply_split` are the canonical codec (the per-door
//!     `d3_vfs_val` / `console_reply` / `spawn_reply` /
//!     `assist_reply` are the same packing at their own classes).
//!   * The receive envelope is the kernel's 16-word `RecvOutput`
//!     image: `out[DOOR_ENV_SENDER_TID]` is the kernel-stamped
//!     `sender_tid` (the epoch's binding evidence — unforgeable),
//!     `out[DOOR_ENV_DECLARED]` is the sender's declared
//!     `1 + extra_words` (the short-args gate),
//!     `out[DOOR_ENV_WORDS .. DOOR_ENV_WORDS + DOOR_REQUEST_WORDS]`
//!     are `w[0..8]`, and `out[DOOR_ENV_CAPS_COUNT]` /
//!     `out[DOOR_ENV_CAP_SLOTS ..]` are the deposited caps (≤
//!     `DOOR_DEPOSIT_MAX`).
//!   * The serve loop is reply-bound: receive once, then the reply
//!     leg folds each reply into the next receive
//!     (`recv_out` → `reply_one`, or `ipc_receive` →
//!     `ipc_reply_recv`) and loops on delivery failure — never
//!     wedge. assist shares one dispatcher between the door leg and
//!     its mailbox leg.
//!   * The client legs are deadline-armed (`call_deadline`,
//!     `IPC_REPLY_TIMEOUT_US`): a lapse means the reply never
//!     landed, so only idempotent requests may be re-driven.
//!
//! ── Epoch bind (the HELLO discipline) ────────────────────────────
//!   * `*_OP_HELLO` opens the epoch and binds it to the HELLOing
//!     `sender_tid`: one slot on the single-requester doors
//!     (console's `session_tid`, spawn's `bound_tid`), a bounded
//!     table on the multi-session ones (d3's `D3SessionTable`, the
//!     assist `sid = epoch<<8 | slot+1` mint).
//!   * Version-window negotiation is VB1 max-of-intersection
//!     (`door_negotiate_version`); an empty window is the
//!     unsupported-version refusal, never a silent fallback.
//!     HELLO's reserved words are zero-checked — a stray bit is
//!     `malformed`.
//!   * A gated op with no bound epoch is the alphabet's no-epoch
//!     refusal (`DOOR_ERR_NO_EPOCH` — named `no-hello` on console
//!     and spawn, `no-session` on d3, `bad-sid` on assist).
//!   * A gated op from a `sender_tid` ≠ the bound owner on a live
//!     epoch is `busy` (`DOOR_ERR_BUSY`).
//!   * Re-HELLO by the bound owner re-ACKs idempotently (the resend
//!     rule) and lapses any armed pull/stage.
//!   * `*_OP_CLOSE` ends the epoch — owner-only, and idempotent on
//!     a dead epoch: the requested post-state already holds, so a
//!     retried CLOSE after a dropped ACK converges (still ACK). On
//!     the gate order it sits inside the busy gate but ahead of the
//!     no-epoch gate.
//!
//! ── NEXT pull (staged streaming over one-word replies) ───────────
//!   * A door that streams arms a staged cursor on the answering op
//!     (d3's `D3_OP_CHUNK`, spawn's `ACK | rows<<32`, assist's
//!     `TOKEN | len<<32`); each `*_OP_NEXT` request is answered with
//!     the next staged word; the reply past the end is the
//!     terminator (`*_OP_DONE`).
//!   * An idle NEXT — no pull armed — is the terminator by
//!     definition, or the alphabet's typed equivalent (assist's
//!     `bad-state`).
//!   * The cursor lapses at the earliest of: the pull reaching its
//!     staged end, the arrival of any op that is not NEXT (the
//!     stream is abandoned; the op dispatches on its own merits),
//!     any ERR reply to the epoch's owner, CLOSE, or the epoch
//!     otherwise ending. A lapsed cursor serves nothing — a later
//!     NEXT sees the terminator, never stale bytes.
//!   * Lapse is owner-scoped and refuse-first: a foreign-tid
//!     refusal is evaluated before any lapse, so a foreign probe
//!     never tears down a live cursor.
//!   * console is the non-streaming member: READ serves a
//!     byte-or-none reply inline and v1 carries no pull.
//!
//! ── ERR alphabet (closed, typed, one word) ───────────────────────
//!   * Every refusal is exactly one word `*_OP_ERR | code<<32`
//!     (`door_err`), from a closed per-door code set —
//!     implementations never invent codes and never refuse
//!     silently.
//!   * The canonical leading roles — `DOOR_ERR_MALFORMED`,
//!     `DOOR_ERR_UNSUPPORTED_VERSION`, `DOOR_ERR_UNKNOWN_OP`,
//!     `DOOR_ERR_NO_EPOCH`, `DOOR_ERR_BUSY` at ordinals 1..=5 — sit
//!     at exactly those positions in console, spawn, and assist
//!     (the no-epoch NAME varies per door; the role is the same).
//!     Door-local codes append at `DOOR_ERR_LOCAL_BASE` (6) and up.
//!   * d3 is the pre-versioning member: its alphabet orders
//!     `malformed`, `unknown-op`, `no-session`, `sessions-full` at
//!     1..=4 — the same closed-set rule under the older ordinals.
//!   * An op not in the request alphabet is `unknown-op`; a request
//!     naming a reply-alphabet value is `unknown-op` too.
//!   * Faults are typed and never poison the epoch (A-31-BLK): the
//!     door keeps answering subsequent ops on their merits.
//!
//! ── Probe-liveness reclaim (the `*_PROBE_TCB_SLOT` pattern) ──────
//!   * `corr/probe-death-siblings` retired the domain-service and pm
//!     self-retyped R|W|G probes: their cross-root bind fails on
//!     isolation even for a live tid, so refusal cannot prove death.
//!     `DOMAIN_SERVICE_PROBE_TCB_SLOT` and
//!     `SPAWN_DOOR_PROBE_TCB_SLOT` remain reserved, not rearmed.
//!     The registry's init-minted probe retains REVOKE authority and
//!     may use `SYS_TCB_BIND_THREAD` as a death oracle. Its scratch
//!     occupies `REGISTRY_PROBE_TCB_SLOT` and is never
//!     priority-configured, so a successful bind to a live thread
//!     does not change its priority.
//!   * Only an authorized probe may release a proven-dead holder as
//!     its own CLOSE would (slot freed, owned handles closed, armed
//!     pull lapsed, stage cleared). Without that proof the lease
//!     remains until its owner closes it.
//!   * Parking is not death: a parked-but-alive holder is a
//!     legitimate lease; `busy` stands while it lives.
//!   * An unarmed probe fails conservative: no sweep, no reclaim —
//!     the refusal stands.
//!   * assist's variant is declared lapse, not probe: at capacity
//!     HELLO evicts the least-recently-touched session by rule and
//!     the `sid|epoch` mint makes the evicted handle unresolvable —
//!     the same no-silent-leak duty under a different mechanism.
//!     console carries no reclaim — its epoch is the operator's.
//!
//! ── Deposit revoke (loop-top hygiene) ────────────────────────────
//!   * Every received message may deposit ≤ `DOOR_DEPOSIT_MAX` caps
//!     into the envelope tail — the wire reserve carries no
//!     authority on v1 (a HELLO-deposited reply-door cap is
//!     accepted, never required, and unused) — and the domain
//!     CNode is bounded, so each message's deposits are revoked
//!     before dispatch, on EVERY op (m-U-1: a HELLO-arm-only
//!     revoke leaked a slot per deposit).
//!     `userland_rt::door_revoke_deposits` is the shared leg.
//!
//! ── Server helpers (`userland_rt`) ───────────────────────────────
//!   `door_request` (envelope → `w[0..8]` image),
//!   `door_revoke_deposits`, `door_probe_armed` / `door_tid_dead`
//!   (the probe legs), `DoorEpoch` (the single-holder lattice),
//!   `DoorPull` (the staged cursor). The four existing doors keep
//!   their own code — the helpers are the surface the next door
//!   lands on.

// ── Wire geometry ────────────────────────────────────────────────

/// Request shape: one SYS_CALL carries up to this many protocol
/// words; `w[0]` is the op.
pub const DOOR_REQUEST_WORDS: usize = 8;

/// Reply shape: exactly one word per reply — `SYS_REPLY_RECV`
/// refuses multi-word replies fail-closed.
pub const DOOR_REPLY_WORDS: usize = 1;

/// Byte width of one protocol word.
pub const DOOR_WORD_BYTES: usize = 8;

// ── Envelope layout (the kernel's 16-word receive image) ──────────

/// `out[0]` — the kernel-stamped `sender_tid` (the epoch's binding
/// evidence).
pub const DOOR_ENV_SENDER_TID: usize = 0;

/// `out[1]` — the sender's label word.
pub const DOOR_ENV_LABEL: usize = 1;

/// `out[2]` — the declared `1 + extra_words` (the short-args gate).
pub const DOOR_ENV_DECLARED: usize = 2;

/// `out[3]` — the sender's badge.
pub const DOOR_ENV_BADGE: usize = 3;

/// `out[4..12]` — the message words `w[0..8]` (word0 is delivered
/// separately on the reply-bound leg and re-keyed in by
/// `door_request`).
pub const DOOR_ENV_WORDS: usize = 4;

/// `out[12]` — the count of caps this message deposited.
pub const DOOR_ENV_CAPS_COUNT: usize = 12;

/// `out[13..16]` — the deposited cap slots.
pub const DOOR_ENV_CAP_SLOTS: usize = 13;

/// The most caps one message may deposit — a door revokes each
/// before dispatch (the loop-top hygiene leg).
pub const DOOR_DEPOSIT_MAX: usize = 3;

// ── Reply codec: `class | payload<<32` ─────────────────────────────

/// Pack a one-word reply — the canonical form the per-door
/// `*_reply` fns (console_reply/spawn_reply/assist_reply/
/// d3_vfs_val) all implement.
pub const fn door_reply(class: u64, payload: u64) -> u64 {
    class | (payload << 32)
}

/// Unpack a reply word into `(class, payload)`.
pub const fn door_reply_split(word: u64) -> (u64, u64) {
    (word & 0xffff_ffff, word >> 32)
}

/// The typed-refusal reply word — `err_class | code<<32`. Every
/// refusal rides this shape (`d3_vfs_err` / the per-door
/// `err_reply` are it at their own ERR classes).
pub const fn door_err(err_class: u64, code: u64) -> u64 {
    door_reply(err_class, code)
}

/// The refusal code carried by a `door_err` word.
pub const fn door_err_code(word: u64) -> u64 {
    word >> 32
}

/// Is `word` an ERR-class reply (any code)? Class band only —
/// suitable when the pull arm is not live, where a payload-carrying
/// word of the same class cannot arrive.
pub const fn door_is_err(err_class: u64, word: u64) -> bool {
    door_reply_split(word).0 == err_class
}

/// Is `word` exactly `err_class` with a zero payload? The pull-wire
/// rule: on a reply stream where data words can carry the class
/// bits, the sentinel match is exact-word (`w == D3_OP_ERR`,
/// `w == SPAWN_OP_ERR`), never class-band.
pub const fn door_err_exact(err_class: u64, word: u64) -> bool {
    word == err_class
}

// ── ERR alphabet: the canonical leading roles ──────────────────────
// console/spawn/assist carry them at exactly ordinals 1..=5 (the
// no-epoch name varies: `no-hello` on console+spawn, `bad-sid` on
// assist); d3's pre-versioning alphabet carries `malformed`,
// `unknown-op`, `no-session`, `sessions-full` at 1..=4. Door-local
// codes append from `DOOR_ERR_LOCAL_BASE`.

/// Request word shape violates the op's grammar (reserved-bit
/// check, length bound, zero where nonzero required).
pub const DOOR_ERR_MALFORMED: u64 = 1;

/// HELLO's version window cannot intersect the door's served
/// range — an empty window is a refusal, never a fallback.
pub const DOOR_ERR_UNSUPPORTED_VERSION: u64 = 2;

/// The op is not in the request alphabet — including a request
/// naming a reply-alphabet value.
pub const DOOR_ERR_UNKNOWN_OP: u64 = 3;

/// A gated op arrived with no bound epoch (per-door name:
/// `no-hello`, `no-session`, `bad-sid`).
pub const DOOR_ERR_NO_EPOCH: u64 = 4;

/// A foreign `sender_tid` addressed a live epoch it does not own.
pub const DOOR_ERR_BUSY: u64 = 5;

/// Door-local codes append here (console OVERSIZE/FAULT, spawn's
/// door-local 6.., assist's NO_MEM/BAD_STATE/…, d3's table bounds).
pub const DOOR_ERR_LOCAL_BASE: u64 = 6;

// ── Version negotiation (VB1) ──────────────────────────────────────

/// VB1 max-of-intersection — the rule `console_negotiate_version`,
/// `spawn_negotiate_version`, and `assist_negotiate_version` all
/// implement: the highest version in `[client_min, client_max] ∩
/// [serve_min, serve_max]`, `None` when the window is empty (the
/// door then refuses `unsupported-version`).
pub const fn door_negotiate_version(
    client_min: u64,
    client_max: u64,
    serve_min: u64,
    serve_max: u64,
) -> Option<u64> {
    // corr-w25-shared (F-SHR-1): an inverted client window is empty
    // too — refuse it like spawn_negotiate_version's F-PMINT-4 gate
    // rather than bind below the client's declared floor.
    if client_min > client_max || serve_max < client_min || client_max < serve_min {
        return None;
    }
    Some(if client_max < serve_max {
        client_max
    } else {
        serve_max
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_codec_round_trip() {
        let w = door_reply(0x36, 7);
        assert_eq!(w, 0x36 | (7u64 << 32));
        assert_eq!(door_reply_split(w), (0x36, 7));
        assert_eq!(door_reply(0x66, 3), door_err(0x66, 3));
        assert_eq!(door_err_code(door_err(0x5c, 10)), 10);
        assert!(door_is_err(0x37, door_err(0x37, 1)));
        assert!(!door_is_err(0x37, door_reply(0x36, 0)));
        // The pull-wire distinction: exact-word vs class-band.
        assert!(door_err_exact(0x37, 0x37));
        assert!(!door_err_exact(0x37, door_err(0x37, 1)));
        assert!(door_is_err(0x37, door_err(0x37, 1)));
    }

    #[test]
    fn negotiate_is_max_of_intersection() {
        assert_eq!(door_negotiate_version(1, 3, 1, 2), Some(2));
        assert_eq!(door_negotiate_version(1, 1, 2, 3), None);
        assert_eq!(door_negotiate_version(2, 9, 1, 4), Some(4));
        assert_eq!(door_negotiate_version(0, 0, 0, 0), Some(0));
    }

    #[test]
    fn err_roles_are_the_canonical_ordinals() {
        assert_eq!(DOOR_ERR_MALFORMED, 1);
        assert_eq!(DOOR_ERR_UNSUPPORTED_VERSION, 2);
        assert_eq!(DOOR_ERR_UNKNOWN_OP, 3);
        assert_eq!(DOOR_ERR_NO_EPOCH, 4);
        assert_eq!(DOOR_ERR_BUSY, 5);
        assert_eq!(DOOR_ERR_LOCAL_BASE, 6);
    }
}
