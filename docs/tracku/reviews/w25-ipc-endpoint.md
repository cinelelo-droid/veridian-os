# w25-ipc-endpoint -- IPC endpoint core findings

Lane `w25-audit-ipc-endpoint` (`| audit-ipc-endpoint |`),
record-only deep audit of the IPC endpoint core at
wave1/integration tip `42083ca8f`. Audit doc:
`docs/audits/AUDIT-IPC-ENDPOINT-W1.md`; pins:
`kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs`.

## Scope

IPC endpoint core in `kernel/src`: queue discipline
under destroy/migration, badge integrity,
reply-capability ABA, lock ordering, generation
machinery; re-verification of merged heals
F-IPC-1, F-TCB-DEEP-1, F-SYS2-1, F-SYS2-5 (all
re-derive TRUE at the pin SHA).

Verdict **0c/0M/1m/3n**.

## F-IE-1 (m) -- residual idx-only wake+stamp on five SignalDelivery/commit-consumer arms

The F-IPC-1 heal made every door-path wake
generation-exact, but five peripheral arms still
call the idx-only `crate::sched::scheduler::
unblock_thread` after destructuring `..` past a
generation the delivery machinery already resolved:

| site | arm |
|---|---|
| abi.rs:1317 | IRQ-drain `SignalDelivery::BoundWaiter` -- `unblock_thread(bound_idx)` + gen-free `with_tcb_mut` stamp of `notification_bits`/`ipc_notified`/`ipc_deadline`/`ipc_timed_out` |
| abi.rs:1327 | IRQ-drain `SignalDelivery::QueueWaiter` -- `unblock_thread(thread_idx)` + gen-free `notification_bits` stamp |
| interrupts.rs:852 | fault-forward post-commit wake -- `unblock_thread(receiver_idx)` after a gen-exact `commit_pending_ipc` |
| space.rs:6517 | domain-fault owner signal BoundWaiter arm |
| space.rs:6525 | domain-fault owner signal QueueWaiter arm |

Hazard: `alloc_slot` (scheduler.rs:923) takes only
THREADS[i] -- slot recycling is not serialized by
CAP_SPACE -- so a remote-CPU delete+spawn inside
the consult->stamp->wake gap lands the TCB-field
stamp and the Ready flip on a fresh incarnation
parked in any `BlockedOn*` state (or flips a
running replacement out of its queue membership
bookkeeping). Same ABA class as F-IPC-1; narrower
window (a few dozen instructions; needs a remote
delete+realloc during delivery).

Expected fix shape: carry `generation` out of the
SignalDelivery variants (the field already exists)
through `unblock_thread_if_generation`, and gate
the `with_tcb_mut` stamps on the same predicate.

defect pins asserting FIXED states (expected-red):
`defect_ie1_irq_drain_idx_only_wake`,
`defect_ie1_fault_forward_idx_only_wake`,
`defect_ie1_domain_fault_idx_only_wake`.

## F-IE-2 (n) -- reply_owed unconditional overwrite

Every CALL-delivery arm writes
`tcb.reply_owed = Some(sender_idx)`
unconditionally (mod.rs:1184, :1767, :5073,
:5183, :5740, :6092; pair_pending_call
mod.rs:143/:167; arch fastpath arms incl.
arch/syscall.rs:647). No `reply_owed.is_none()`
guard exists anywhere in `kernel/src`. A server
that RECVs a second CALL while a reply debt is
armed silently replaces it: the earlier caller's
`reply_thread` stays armed until its own timeout
or teardown -- there is no typed-loss arm on the
overwrite path (the `ipc_reply_lost` machinery
fires only on teardown/suspend). seL4-faithful
shape (a never-replying server orphans callers
there too); recorded because the drop is silent
and the orphan carries no diagnostic.

## F-IE-3 (n) -- Notification::signal() drops the popped generation

`notification.rs:404` `signal()` returns
`self.pop_wait().map(|peer| peer.idx)` -- the
`PoppedPeer.generation` is discarded while the
door path `signal_and_consume` (:440) carries it
into `SignalConsume`/`SignalDelivery`. Only
test/in-kernel callers reach `signal()` today, so
latent rather than live; any future door caller
must not copy the idx-only shape.

## F-IE-4 (n) -- reclaim-thread wake is idx-only, safe-by-lifecycle

`space.rs:1615` `signal_reclaim_thread` calls
`unblock_thread(idx)` on `RECLAIM_THREAD_IDX`
(the sixth and final idx-only `unblock_thread(`
call site kernel-wide). The reclaim thread is
cap-unreachable and never deleted, so its slot
never recycles and the wake cannot hit a fresh
incarnation. Recorded to close the idx-only
census; no action needed.

## Re-verified heals (no findings)

- F-IPC-1: gen-exact wakes on every door path
  (`unblock_thread_if_generation` x25 call sites;
  SignalDelivery carries generation; commit fns
  revalidate in-hold). Residual: F-IE-1 above.
- F-TCB-DEEP-1: `wake_reply_waiters_of`
  (scheduler.rs:3185) carries (idx,generation)
  pairs; `wake_with_object_destroyed` (:3238) is
  generation-exact.
- F-SYS2-1: suspend-first ordering + gen-pinned
  unlink (mod.rs:3125->:3127;
  scheduler.rs:3618-3760 refuse-list +
  post-hold generation re-check).
- F-SYS2-5: all ~13 commit->unblock door sites
  now `unblock_thread_if_generation`; refused
  sweeps use the pending_send_error admit gate
  (x4).
