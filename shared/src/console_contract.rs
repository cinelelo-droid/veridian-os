//! CONSOLE v1 — the console service wire contract (Track U.3, R-U-2).
//!
//! Standalone contract — versioning, a single-requester epoch, a typed
//! ERR taxonomy, and a bounded inline byte-stream over the reply-bound
//! door. Modeled on D3 (`d3_contract.rs`, incl. the A-31-BLK
//! amendments) for the door discipline and on ASSIST
//! (`assist_contract.rs`) for the versioning discipline; CONSOLE is its
//! own alphabet — it shares the transport truths but none of their
//! constants.
//!
//! Transport truths (the frozen hardware rules this kernel family
//! carries — the same ones D3 and ASSIST are built on):
//!
//!   * A request is one SYS_CALL of up to `CONSOLE_REQUEST_WORDS` (8)
//!     words; word 0 is the op. Replies are exactly ONE word — the
//!     SYS_REPLY_RECV ABI refuses multi-word replies fail-closed. Byte
//!     payload therefore moves inline (WRITE) or one byte at a time
//!     (READ's byte-or-none shape); a bulk pull is not part of v1.
//!   * The door delivers the sender's tid as `out[0]` of the kernel's
//!     envelope; protocol words follow. On wire this file deals only in
//!     protocol words (`w[0]` = op); the tid is named `sender_tid` and
//!     is taken from the envelope.
//!   * HELLO may carry a cap transfer — the client deposits its own
//!     reply-door endpoint (D3 HELLO's deposit rule, verbatim). The v1
//!     door is reply-bound end to end, so the deposit is unused wire
//!     reserve — the future push channel (RX-available doorbells) rides
//!     it. A deposit is accepted, never required.
//!
//! ── Reply alphabet ────────────────────────────────────────────────
//!
//! Every reply is one word `class | payload<<32`. Payload classes:
//!
//!   * `CONSOLE_OP_ACK`  payload = negotiated version on HELLO, bytes
//!     written on WRITE, 0 elsewhere — affirmative without its own
//!     class.
//!   * `CONSOLE_OP_BYTE` payload = the served RX byte (0..=255). READ
//!     with data.
//!   * `CONSOLE_OP_NONE` READ with the RX ring empty — byte-or-none's
//!     none. Distinct from ERR: an empty UART is a state, not a fault.
//!   * `CONSOLE_OP_ERR`  payload = `CONSOLE_ERR_*` reason code.
//!
//! A request `w[0]` naming a reply-alphabet value is `ERR UNKNOWN_OP`.
//!
//! ── Epoch (the D3 single-requester discipline, cloned) ────────────
//!
//!   * `CONSOLE_OP_HELLO` opens the epoch: `w[1]` = client's
//!     `ver_min | ver_max<<32` window; overlap with the server's window
//!     negotiates per `console_negotiate_version` (max-of-intersection,
//!     VB1 rule). No overlap → `ERR UNSUPPORTED_VERSION`. The epoch
//!     binds to the HELLOing `sender_tid`.
//!   * Any non-HELLO, non-CLOSE op while no epoch is open → `ERR
//!     NO_HELLO` (D3's `no-session` refusal, renamed for the alphabet).
//!   * An op from a `sender_tid` ≠ the bound owner while an epoch is
//!     open → `ERR BUSY` (D3's foreign-tid refusal).
//!   * Re-HELLO by the bound tid re-ACKs the negotiated version —
//!     idempotent under resend, no re-bind.
//!   * `CONSOLE_OP_CLOSE` ends the epoch: replies ACK and clears the
//!     binding; idempotent on a dead epoch (still ACK — the requested
//!     post-state already holds); a CLOSE from a foreign tid on an
//!     open epoch is `ERR BUSY`.
//!   * The RX path is epoch-independent: UART RX drains into the
//!     domain's ring on interrupt regardless of who holds the epoch;
//!     READ is the serving door, not the interrupt path.
//!
//! ── Ops ───────────────────────────────────────────────────────────
//!
//!   * `WRITE` — `w[1]` = byte_len (1..=`CONSOLE_CHUNK_BYTES`),
//!     `w[2..8]` = payload (little-endian per word, low byte first).
//!     The provider pushes every byte to the UART TX holding register
//!     (THRE-gated). Reply `ACK | written<<32` / `ERR`.
//!   * `READ`  — `w[1]` = 0. Serves one byte of drained RX:
//!     `BYTE | byte<<32`, or `NONE` when the ring is empty.
//!   * `FLUSH` — `w[1]` = 0. Waits for the transmitter to go empty
//!     (LSR TEMT), bounded; reply `ACK` / `ERR FAULT` on bound lapse.
//!   * `CLOSE` — `w[1]` = 0. Ends the epoch (see above).
//!
//! ── ERR taxonomy (closed space) ───────────────────────────────────
//!
//! `CONSOLE_ERR_*` is a closed set (`CONSOLE_ERR_COUNT`);
//! implementations never invent codes. All refusals are exactly one
//! word. UART faults are typed (`FAULT`) and never poison the epoch —
//! A-31-BLK's device-fault rule, re-read for a byte-stream.
//!
//! ── Versioning ────────────────────────────────────────────────────
//!
//! `CONSOLE_VERSION = 1` is the only version. `w[2]` on HELLO offers a
//! features mask; v1 defines none (`CONSOLE_FEATURES_V1 = 0`) — the
//! negotiated mask under VB1's AND rule is always 0. A future version
//! that needs a negotiated-version reply adds it to the v2 alphabet
//! rather than overloading ACK's payload shape per-op.
//! Freeze status: frozen at v1, window [1,1] — R0.12 (Phase 40.2, `docs/ring0/ABI-FREEZE-1.0.md` §7).

// ── Wire geometry ───────────────────────────────────────────────────

/// Request size: one SYS_CALL message (8 words). w[0] = op.
pub const CONSOLE_REQUEST_WORDS: usize = 8;
/// Reply size: SYS_REPLY_RECV carries exactly one word.
pub const CONSOLE_REPLY_WORDS: usize = 1;
/// Bytes per payload word.
pub const CONSOLE_WORD_BYTES: usize = 8;
/// Payload words carried by WRITE (w[2..8]).
pub const CONSOLE_CHUNK_WORDS: usize = 6;
/// Bytes per WRITE payload.
pub const CONSOLE_CHUNK_BYTES: usize = CONSOLE_CHUNK_WORDS * CONSOLE_WORD_BYTES;

/// Contract version this module pins.
pub const CONSOLE_VERSION: u16 = 1;
/// Version window this build serves (inclusive both ends).
pub const CONSOLE_VERSION_MIN: u16 = 1;
pub const CONSOLE_VERSION_MAX: u16 = 1;
/// Features defined in v1: none — mask exists for forward shape only.
pub const CONSOLE_FEATURES_V1: u32 = 0;

// ── Op alphabet (request ops; reply-only alphabet follows) ──────────
//
// Band `0x60..` — D3 ends at 0x4B (`D3_VFS_ATTR`, tmpfs-exec), ASSIST
// occupies 0x50..0x5e; 0x60 is the next free door-alphabet band.

/// Open the epoch. `w[1]=ver_min|ver_max<<32`, `w[2]=features` +
/// optional cap transfer (client reply-door deposit — D3 HELLO's
/// rule; unused by the reply-bound v1 door). Reply `ACK|ver<<32` /
/// `ERR`.
pub const CONSOLE_OP_HELLO: u64 = 0x60;

/// Push `w[1]` bytes (1..=`CONSOLE_CHUNK_BYTES`) of `w[2..8]` to the
/// UART TX holding register. Reply `ACK|written<<32` / `ERR`.
pub const CONSOLE_OP_WRITE: u64 = 0x61;

/// Serve one drained RX byte — `BYTE|byte<<32`, or `NONE` when the
/// RX ring is empty (byte-or-none).
pub const CONSOLE_OP_READ: u64 = 0x62;

/// Wait the UART transmitter empty (LSR TEMT), bounded. Reply `ACK`
/// / `ERR FAULT` when the bound lapses.
pub const CONSOLE_OP_FLUSH: u64 = 0x63;

/// End the epoch. Reply `ACK` — idempotent; foreign-owner close →
/// `ERR BUSY`.
pub const CONSOLE_OP_CLOSE: u64 = 0x64;

/// Reply only: affirmative — payload is the negotiated version on
/// HELLO, the written count on WRITE, 0 otherwise.
pub const CONSOLE_OP_ACK: u64 = 0x65;
/// Reply only: `payload` = `CONSOLE_ERR_*` reason.
pub const CONSOLE_OP_ERR: u64 = 0x66;
/// Reply only: `payload` = the served RX byte (0..=255).
pub const CONSOLE_OP_BYTE: u64 = 0x67;
/// Reply only: READ's none — the RX ring was empty.
pub const CONSOLE_OP_NONE: u64 = 0x68;

/// U45 stateless output: `[op, byte_len, data0..data5]`, 1..48 bytes.
/// Any holder of this service endpoint may write without HELLO, including
/// while another caller owns the input epoch. ACK carries written bytes.
/// It never binds/closes an epoch, drains RX, or consumes input. A short
/// declared payload is MALFORMED before UART access; TX faults may leave
/// an emitted prefix. Clients must not retry an ambiguous append.
pub const CONSOLE_OP_OUTPUT: u64 = 0x69;
/// Additive requests beside the byte-stable original v1 request list.
pub const CONSOLE_REQUEST_OPS_EXT: [u64; 1] = [CONSOLE_OP_OUTPUT];

/// Every request-side op, in wire order.
pub const CONSOLE_REQUEST_OPS_V1: [u64; 5] = [
    CONSOLE_OP_HELLO,
    CONSOLE_OP_WRITE,
    CONSOLE_OP_READ,
    CONSOLE_OP_FLUSH,
    CONSOLE_OP_CLOSE,
];

/// Reply-alphabet ops — never legal as a request `w[0]`.
pub const CONSOLE_REPLY_OPS_V1: [u64; 4] = [
    CONSOLE_OP_ACK,
    CONSOLE_OP_ERR,
    CONSOLE_OP_BYTE,
    CONSOLE_OP_NONE,
];

// ── ERR taxonomy (closed) ───────────────────────────────────────────

/// Request word shape violated: HELLO with `ver_min > ver_max` (an
/// empty window), WRITE with `byte_len` 0 or > CONSOLE_CHUNK_BYTES —
/// shape errors detected before any semantic check. (WRITE's bound is
/// a shape rule: the field is the message's own payload extent.)
pub const CONSOLE_ERR_MALFORMED: u32 = 1;
/// HELLO window does not overlap the server's version window.
pub const CONSOLE_ERR_UNSUPPORTED_VERSION: u32 = 2;
/// `w[0]` is not in the request alphabet (incl. reply-alphabet ops).
pub const CONSOLE_ERR_UNKNOWN_OP: u32 = 3;
/// A non-HELLO, non-CLOSE op arrived with no epoch open (D3's
/// `no-session`, renamed for this alphabet).
pub const CONSOLE_ERR_NO_HELLO: u32 = 4;
/// An epoch is open and the `sender_tid` is not its owner (incl. a
/// foreign HELLO / CLOSE).
pub const CONSOLE_ERR_BUSY: u32 = 5;
/// Reserved for a future bounded-field refusal — kept so a future op
/// carrying a range field can name it (ASSIST's oversize row).
pub const CONSOLE_ERR_OVERSIZE: u32 = 6;
/// UART fault — typed and non-poisoning (the epoch survives; nothing
/// is armed). FLUSH's lapsed bound lands here.
pub const CONSOLE_ERR_FAULT: u32 = 7;

/// Number of defined ERR codes — the space is closed.
pub const CONSOLE_ERR_COUNT: u32 = 7;

// ── Codec helpers ───────────────────────────────────────────────────

/// Build a `class | payload<<32` reply word.
#[inline]
pub const fn console_reply(class: u64, payload: u32) -> u64 {
    class | ((payload as u64) << 32)
}

/// Split a reply word into `(class, payload)`. `class` is the low 32
/// bits — CONSOLE ops and `CONSOLE_ERR_*` codes all live in u32.
#[inline]
pub const fn console_reply_split(word: u64) -> (u64, u32) {
    (word & 0xffff_ffff, (word >> 32) as u32)
}

/// Is `w[0]` a legal request op?
#[inline]
pub fn console_op_known(op: u64) -> bool {
    CONSOLE_REQUEST_OPS_V1.contains(&op) || CONSOLE_REQUEST_OPS_EXT.contains(&op)
}

/// Version negotiation, VB1's rule: the greatest version inside both
/// windows. `None` → `ERR UNSUPPORTED_VERSION` — an unknown version is
/// a typed refusal, never a silent fallback.
#[inline]
pub const fn console_negotiate_version(client_min: u16, client_max: u16) -> Option<u16> {
    // corr-w25-shared (F-SHR-1): an inverted client window is empty
    // too — refuse it like spawn_negotiate_version's F-PMINT-4 gate
    // rather than bind below the client's declared floor.
    if client_min > client_max
        || client_max < CONSOLE_VERSION_MIN
        || client_min > CONSOLE_VERSION_MAX
    {
        return None;
    }
    if client_max < CONSOLE_VERSION_MAX {
        Some(client_max)
    } else {
        Some(CONSOLE_VERSION_MAX)
    }
}

/// Feature negotiation, VB1's AND rule: the offered set ∩ what this
/// version defines. Unknown bits are masked — never granted, never
/// fatal. v1 defines none, so this always returns 0.
#[inline]
pub const fn console_negotiate_features(client_offered: u32) -> u32 {
    client_offered & CONSOLE_FEATURES_V1
}

/// Is `code` inside the closed ERR space?
#[inline]
pub const fn console_err_known(code: u32) -> bool {
    code >= 1 && code <= CONSOLE_ERR_COUNT
}

/// Human-name for an ERR code (log/evidence strings).
pub const fn console_err_name(code: u32) -> &'static str {
    match code {
        CONSOLE_ERR_MALFORMED => "malformed",
        CONSOLE_ERR_UNSUPPORTED_VERSION => "unsupported-version",
        CONSOLE_ERR_UNKNOWN_OP => "unknown-op",
        CONSOLE_ERR_NO_HELLO => "no-hello",
        CONSOLE_ERR_BUSY => "busy",
        CONSOLE_ERR_OVERSIZE => "oversize",
        CONSOLE_ERR_FAULT => "fault",
        _ => "?",
    }
}

/// Human-name for an op value.
pub const fn console_op_name(op: u64) -> &'static str {
    match op {
        CONSOLE_OP_OUTPUT => "OUTPUT",
        CONSOLE_OP_HELLO => "HELLO",
        CONSOLE_OP_WRITE => "WRITE",
        CONSOLE_OP_READ => "READ",
        CONSOLE_OP_FLUSH => "FLUSH",
        CONSOLE_OP_CLOSE => "CLOSE",
        CONSOLE_OP_ACK => "ACK",
        CONSOLE_OP_ERR => "ERR",
        CONSOLE_OP_BYTE => "BYTE",
        CONSOLE_OP_NONE => "NONE",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op_alphabets_disjoint_and_banded() {
        for &op in CONSOLE_REQUEST_OPS_V1.iter().chain(CONSOLE_REPLY_OPS_V1.iter()) {
            assert!(op >= 0x60 && op <= 0x68, "op {op:#x} outside the 0x60 band");
        }
        for &r in &CONSOLE_REPLY_OPS_V1 {
            assert!(!console_op_known(r), "reply op {r:#x} leaked into request alphabet");
        }
        let mut sorted = CONSOLE_REQUEST_OPS_V1;
        sorted.sort();
        assert!(
            sorted.windows(2).all(|w| w[0] != w[1]),
            "dup request op"
        );
    }

    #[test]
    fn err_space_closed_and_named() {
        for c in 1..=CONSOLE_ERR_COUNT {
            assert!(console_err_known(c));
            assert_ne!(console_err_name(c), "?");
        }
        assert!(!console_err_known(0));
        assert!(!console_err_known(CONSOLE_ERR_COUNT + 1));
        assert_eq!(console_err_name(0), "?");
    }

    #[test]
    fn reply_pack_round_trips() {
        let w = console_reply(CONSOLE_OP_ACK, 1);
        assert_eq!(console_reply_split(w), (CONSOLE_OP_ACK, 1));
        let w = console_reply(CONSOLE_OP_ERR, CONSOLE_ERR_BUSY);
        assert_eq!(console_reply_split(w), (CONSOLE_OP_ERR, CONSOLE_ERR_BUSY));
        let w = console_reply(CONSOLE_OP_BYTE, 0x4b);
        assert_eq!(console_reply_split(w), (CONSOLE_OP_BYTE, 0x4b));
        assert_eq!(console_reply(CONSOLE_OP_NONE, 0), CONSOLE_OP_NONE);
    }

    #[test]
    fn negotiation_is_vb1() {
        assert_eq!(console_negotiate_version(1, 1), Some(1));
        assert_eq!(console_negotiate_version(0, 9), Some(1));
        assert_eq!(console_negotiate_version(2, 9), None);
        assert_eq!(console_negotiate_version(3, 2), None);
        assert_eq!(console_negotiate_features(0xffff_ffff), CONSOLE_FEATURES_V1);
    }

    #[test]
    fn bounds_hold_the_geometry() {
        assert_eq!(CONSOLE_CHUNK_BYTES, 48);
        assert_eq!(CONSOLE_REQUEST_WORDS, 8);
        assert_eq!(CONSOLE_REPLY_WORDS, 1);
        // WRITE's payload words fill the request's tail (w[2..8]).
        assert_eq!(CONSOLE_CHUNK_WORDS, CONSOLE_REQUEST_WORDS - 2);
    }
}
