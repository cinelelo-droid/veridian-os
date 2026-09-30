# EXP-REVOKE-CDT: deep CDT subtree revocation reaches blocked IPC waits

- **Date:** 2026-09-30
- **Status:** **ACCEPTED** (EXP autonomous lane `exp-revoke`, branch
  `exp/cdt-revoke-cascade`, base `wave1/integration` @ `73a3bcedf`)
- **Wire amendment:** `docs/ring0/decisions/A-EXP-REV-1-IPC-REVOKED.md`
  (ABI-FREEZE-1.0 §8, additive: one new typed error word)
- **Review:** `docs/reviews/REVIEW_EXP_REVOKE.md`
- **Corrective:** `docs/tracku/CORR_EXP_REVOKE.md`

## 1. Context

`SYS_CNODE_REVOKE` is dispatch **row 23**. The lane brief named it
"row 62"; that is wrong: **row 62 is `SYS_DMA_MAP`**. This ADR and the
pins use row 23.

At the base, the revoke is already a deep subtree revocation on the
capability side:

- `CapDerivationTree::revoke()` (`kernel/src/cap/cdt.rs`) walks the full
  subtree iteratively (u16 worklists, bounded by `MAX_CDT_NODES`), marks
  every descendant `valid = false`, unlinks it from its parent, and
  frees it. A node re-allocated later carries a bumped generation, so a
  stale `(cdt_node, cdt_gen)` never matches a new derivation.
- `revoke_cap_in_slot` (`kernel/src/cap/space.rs`) runs the walk and
  the CNode slot sweep under ONE `CDT` guard, then the reclaim pass
  (objects whose last cap died are destroyed and their waiters are
  drained with `SYS_ERR_OBJECT_DESTROYED`), then the claim resolution.

**The gap.** A thread blocked on an object that SURVIVES the revoke
(another live cap outside the subtree keeps it alive) stays queued,
although the cap that authorized its wait is gone. The authority
outlives the revoke: a later peer can still pair with the wait, and the
revoker cannot observe that the wait ended. A seL4-style reading of
"revoke" requires that no operation authorized by a revoked cap can
still complete after the revoke returns.

## 2. Decision

1. **Record the authority of each wait.** `Tcb::ipc_wait_auth:
   Option<WaitAuth { cdt_node, cdt_gen, object, frame_resume }>`. The
   waiting doors stamp it after a FRESH bind, in the same `CAP_SPACE`
   hold as the bind:
   - `with_endpoint_wait_mut` (10 endpoint self-bind doors) and
     `with_notification_wait_mut` (`SYS_WAIT`) in `space.rs`;
   - the REPLY_RECV fastpath re-park (`arch/x86_64/syscall.rs`), with
     `frame_resume = true` (see F-EXP-REV-1).
   A stamp happens only when the wait-instance counter `ipc_block_seq`
   moved and `blocked_on` names the resolved object. A CDT-less cap
   stamps nothing. Kernel-originated binds (the fault forward) are
   never stamped, so they are never revoke-cancelled.
2. **Clear and carry.** Every fresh bind (`prepare_waiter(_, false)`,
   the notification bind) clears `ipc_wait_auth` and `ipc_cap_revoked`.
   A front requeue of a popped peer (`push_*_front`, `restore = true`)
   carries the auth verbatim: it is the same logical wait.
3. **Cancel in the revoke.** `revoke_cap_in_slot`:
   1. snapshots every stamped wait BEFORE it takes `CDT` (THREADS never
      nests inside CDT);
   2. under the ONE CDT guard: keeps the waits whose edge is live
      before the walk, runs `cdt.revoke`, keeps the waits whose edge is
      dead after it (the walk killed exactly those);
   3. sweeps, drops CDT, runs reclaim and claim resolution (destroy
      outranks revoke: a destroyed object's waiters are already
      drained with `SYS_ERR_OBJECT_DESTROYED`);
   4. `cancel_revoked_waits`: per wait, the live `(blocked_on,
      ipc_block_seq, ipc_wait_auth)` must equal the snapshot; a
      pre-check refuses a wait with a committed install or a sibling
      wake class; the identity-gated `remove_thread` is the
      linearization point (a wait a peer already popped is not
      cancelled); the re-check under the arming hold sets the flag,
      disarms the deadline and calls `unblock_thread` (the destroy-wake
      shape).
4. **Typed error.** Every block site that consumes
   `ipc_wait_cancelled` consumes `ipc_cap_revoked` right after it
   (14 sites) and returns **`SYS_ERR_IPC_REVOKED = u64::MAX - 20`**.
   `LAPSE_BAND_FLOOR` moves to it, so `is_lapse_word` classifies it as
   a wait-lapse word.
5. **Model.** The ipc-model gains `Action::Revoke`, `WaitState::Revoked`,
   `flag_revoked`, `Event::RevokeWake`, and invariant **I7**: a revoked
   wait is off every queue, never deposited, and resolves only through
   the revoked consume.

Invariants kept: `(index, generation)` identity on every object and
thread; `ipc_block_seq` wait-instance identity; transactional commit
order `CAP_SPACE -> THREADS`; lock order `CAP_SPACE -> CORE_QUEUES ->
THREADS` and `CAP_SPACE -> CDT`; distinct typed errors; no panic on a
user path (all new code returns or skips).

## 3. Rejected alternatives

- **Rejected: reuse `SYS_ERR_IPC_CANCELLED` (MAX-19).** CANCELLED means
  "`SYS_TCB_SUSPEND` cancelled your wait" and the suspended thread
  re-issues the wait on resume. A revoked wait must NOT be retried with
  the same cap: the cap is gone. Two causes with different recovery
  need two words (the typed-distinct-errors invariant).
- **Rejected: reuse `SYS_ERR_OBJECT_DESTROYED`.** The object is alive;
  the caller may hold another cap to it. Reporting a destroy would be
  false.
- **Rejected: seL4 `cancelBadgedSends` (badge-only cancel).** seL4
  cancels only pending sends with the revoked badge. Here, receivers
  and notification waiters also hold authority through a cap, and
  badges are not unique per derivation. The CDT edge is the exact
  identity of the authority; the badge is not.
- **Rejected: a lazy check only at delivery.** Checking the edge when a
  peer pairs leaves the waiter blocked forever when no peer comes, and
  the revoker cannot observe completion. It also puts a CDT lookup on
  the IPC hot path.
- **Rejected: a recursive walk.** The existing iterative u16 worklist
  walk is bounded and stack-safe; recursion over a 6144-node tree is
  not. The lane reuses the walk unchanged.
- **Rejected: a lock gap (drop CAP_SPACE, then cancel).** The cancel
  runs in the same `CAP_SPACE` hold as the walk. A gap would let a
  peer pop, or a new bind reuse the seq window, between the walk and
  the cancel. Under the hold, exactly one of {peer pop, revoke purge}
  claims a linked wait.
- **Rejected: cancel queue-less waits (the CALL reply wait).** A
  `BlockedOnReply` caller already delivered its message; the reply is
  bound to the server's `reply_owed`, not to the revoked cap. It is
  out of scope (see review note F-EXP-REV-5).

## 4. Consequences

- One additive wire word (A-EXP-REV-1). No existing row's shape
  changes. Userland that treats any lapse-band word as "wait ended"
  already handles it through `is_lapse_word`.
- Revoke cost grows by one THREADS pass (bounded by `MAX_THREADS`) plus
  one unlink per cancelled wait.
- Evidence is software-model evidence (host pins + ipc-model). No
  hardware claim.
