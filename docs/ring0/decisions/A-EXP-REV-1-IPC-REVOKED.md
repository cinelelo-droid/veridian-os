# A-EXP-REV-1: `SYS_ERR_IPC_REVOKED` — a wait whose authorizing cap was revoked

- **Date:** 2026-09-30
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. One
  additive typed error word, `SYS_ERR_IPC_REVOKED = u64::MAX - 20`,
  adjoined under the `SYS_ERR_*` tail band directly below
  `SYS_ERR_IPC_CANCELLED` (`u64::MAX - 19`, A-SCH-1-1).
  `LAPSE_BAND_FLOOR` is re-pointed from `SYS_ERR_IPC_CANCELLED` to
  `SYS_ERR_IPC_REVOKED`. No syscall row is added, removed, or
  re-shaped.

## Context

`SYS_CNODE_REVOKE` (dispatch row 23) now cancels every IPC wait whose
authorizing capability edge the CDT subtree walk killed, when the
waited object survives. See `docs/adr/EXP-REVOKE-CDT.md`. The woken
thread needs a typed word: CANCELLED (suspend, retry is valid) and
OBJECT_DESTROYED (object gone) are both false for this cause.

## Semantics

- Twins: `kernel/src/syscall/abi.rs` and `shared/src/syscall_abi.rs`
  both carry `pub const SYS_ERR_IPC_REVOKED: u64 = u64::MAX - 20;`.
- Returned in RAX by every blocking IPC block site that consumes the
  cancelled flag (14 sites in `kernel/src/syscall/mod.rs`, the
  endpoint waits and `SYS_WAIT`) when the wait was bound through a cap
  that a later `SYS_CNODE_REVOKE` removed, and the object is still
  alive. Consumed after the timeout,
  destroyed, and cancelled consumes (each outranks it).
- A REPLY_RECV wait re-parked by the syscall fastpath receives the
  same word in RAX through its saved frame (F-EXP-REV-1).
- `LAPSE_BAND_FLOOR = SYS_ERR_IPC_REVOKED`; `is_lapse_word(w)` is
  `w >= LAPSE_BAND_FLOOR`, so the new word is a wait-lapse word and
  `u64::MAX - 21` is not.
- No other register is part of the error contract (the dispatcher
  writes only RAX on a typed failure).

## Out of scope

- Queue-less waits (a CALL caller in `BlockedOnReply`) are not
  cancelled; their completion is bound to the server's reply, not to
  the revoked cap.
- Kernel-originated binds (fault forward) carry no stamp and are never
  revoke-cancelled.
