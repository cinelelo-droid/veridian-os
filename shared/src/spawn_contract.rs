//! Track U.5 (R-U-3 / ARCH-DECISION-5): the `pm` spawn-door wire
//! contract — init's own spawn authority served as a bounded
//! reply-bound door, registered under the service name `pm` by init's
//! spawn-door thread. The ops band is `0x70..0x78` (past CONSOLE
//! `0x60..0x68`), and the wire discipline is the A-31-BLK session shape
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
//!   published). `ver_min/ver_max` must intersect the served window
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

/// The single version this contract serves.
pub const SPAWN_VERSION: u32 = 1;
pub const SPAWN_VERSION_MIN: u32 = 1;
pub const SPAWN_VERSION_MAX: u32 = 1;

/// Request words (`w[0]` = op).
pub const SPAWN_REQUEST_WORDS: usize = 8;
/// Program-name field words on RUN (`w[1..5]` — the `ServiceName`
/// 32-byte layout).
pub const SPAWN_NAME_WORDS: usize = 4;
/// Program-name byte bound — the door appends `user-` + `.elf`
/// door-side into its own member buffer; the name field itself stays
/// inside the `ServiceName` layout.
pub const SPAWN_MAX_NAME_BYTES: usize = 28;
/// One process-table row on the LIST/STATUS pull: `[pid, state, name_w0..w3]`.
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
    }

    #[test]
    fn name_field_geometry() {
        // name + ".elf" must stay inside the 32-byte ServiceName field.
        assert!(SPAWN_MAX_NAME_BYTES + 4 <= SPAWN_NAME_WORDS * 8);
        assert_eq!(SPAWN_ROW_WORDS, 2 + SPAWN_NAME_WORDS);
    }
}
