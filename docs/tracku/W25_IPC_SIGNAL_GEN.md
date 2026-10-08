# W25-IPC-SIGNAL-GEN: generation-validated notification delivery + reply-waiter wakes

Base: `8c695e05a` (`origin/wave1/integration` tip at branch).
Branch: `fix/w25-ipc-signal-gen`. Pin file:
`kernel/tests/r01a-host/src/r_fix_ipc_signal_gen.rs`; sidecar
`kernel/logs/solo-integration/w25-ipc-signal-gen.cmd.txt`; evidence
`kernel/logs/w25-ipc-signal-gen/`.

This lane closes the two P1 wrong-incarnation defects of the
deferred-wake class from the static kernel audit ledger
(`docs/tracku/AUDIT_FINDINGS.md`, rows F-IPC-1 and F-TCB-DEEP-1).
Both share one shape: a waiter is captured under a hold (a
CAP_SPACE pop/consult, or the per-slot sweep), the hold drops, and
the post-hold write+wake re-reads the TCB by index alone. Between
capture and wake, `delete_thread` can free the slot and a fresh
`create` reincarnates it -- the stale wake then lands on a
different thread. The lane's fix is the existing incarnation
discipline applied to both sites: carry `(thread_idx, generation)`
through the deferred path, and re-validate the pair inside the
same `THREADS` hold that performs the state write/Ready flip.

## F-IPC-1 (P1) -- notification delivery lost the generation (fixed)

`signal_deliver_legs` (`cap/space.rs`) pops or consults the waiter
under `CAP_SPACE`: `Notification::pop_wait` already returns
`PoppedPeer { idx, generation }` (the generation captured under the
same hold, F-EXP-REV-2), and `bound_endpoint_wait` validated the
bound pairing's generation in-lock. But both dropped it: the
returned `SignalDelivery::{QueueWaiter, BoundWaiter}` carried only
`thread_idx` + `word`, and the SYS_SIGNAL arm's post-lock
`with_tcb_mut(thread_idx)` + `unblock_thread(thread_idx)` re-read
the slot index-only.

Fix:

* `SignalConsume::{QueueWaiter, BoundWaiter}` (notification.rs)
  and `SignalDelivery::{QueueWaiter, BoundWaiter}` (space.rs) gain
  `generation: u64`. The queue leg fills it from
  `peer.generation`; the bound leg gets a new triple
  `bound_endpoint_wait() -> Option<(usize, u64, ObjectHandle)>`
  returning the consult-validated `bound_gen`, and the deliver
  leg's re-consult now compares `hit_gen == generation` too (a
  pairing that flipped under the hold is a different bound
  thread).
* The SYS_SIGNAL arm (`syscall/mod.rs`) writes
  `notification_bits` (+ `ipc_notified`/deadline disarm on the
  bound arm) through the new
  `scheduler::with_tcb_mut_if_generation(idx, generation, ..)`
  and wakes through
  `scheduler::unblock_thread_if_generation(idx, generation)`,
  gated on `armed.is_some()`. A generation mismatch drops the
  delivery in place: the word was consumed at pop and is never
  resurrected.
* The `r01c2_note_notification_signal` probe (scheduler.rs,
  `r01c2-smp-migration`) now takes `Option<(usize, u64)>` and
  revalidates the generation on `THREADS` before counting a
  WAKE_ACCEPT -- a stale wake is never an accepted wake.

## F-TCB-DEEP-1 (P1) -- `wake_reply_waiters_of` deferred wake carried idx only (fixed)

`wake_reply_waiters_of(server_idx)` (scheduler.rs) marked each
reply waiter's `ipc_reply_lost` + cleared `reply_thread` under the
per-slot lock, collected `woken.push(idx)` index-only, dropped the
locks, then ran `unblock_thread(idx)` -- which re-read the slot
checking `dying` + state but never the generation. A
delete->reincarnate between mark and wake landed the stale wake on
the wrong incarnation.

Fix: `woken` is `heapless::Vec<(usize, u64), MAX_THREADS>` pushing
`(idx, t.generation)` captured inside the same slot hold that arms
the loss flag; the drain calls `unblock_thread_if_generation`.
That door routes into the new `unblock_thread_inner(idx,
expected_generation: Option<u64>)`, which verifies
`entry.tcb.generation != expected_gen` INSIDE the same `THREADS`
hold that flips the state to `Ready` -- before the `dying` gate
and the `Ready` write -- because a pre-check outside the lock
would only move the TOCTOU.

`unblock_thread` keeps its signature and delegates with
`expected_generation = None`; every pre-existing caller's shape is
unchanged.

## Sweep (in-grant deferred wakes)

* `wake_with_object_destroyed` (scheduler.rs): its post-mark
  unblock now goes through `unblock_thread_if_generation` -- same
  deferred-wake class, same discipline (its flag+disarm mark was
  already generation-gated, F-EXP-REV-2).
* `deferred_ipc_purge` / `ipc_timeouts` (scheduler.rs ->
  `cap::space::purge_ipc_waiter`): already carry
  `(idx, Option<BlockedOn>, ipc_block_seq)` instance discriminators
  and re-validate `(blocked_on, ipc_block_seq)` under the
  CAP_SPACE hold (F-SCH-REV-1-6) -- no index-only wake remains in
  the granted surface.

## Out-of-grant residuals (disclosed, flagged for next dispatch)

Two sibling doors share the delivery shape but sit outside this
lane's permitted surfaces; they keep their pre-existing index-only
write+wake and carry compile-only `..` pattern binds:

* `drain_pending_irq_deliveries` (`syscall/abi.rs`) -- the IRQ
  drain's `BoundWaiter`/`QueueWaiter` arms still run index-only
  `with_tcb_mut` + `unblock_thread`.
* The P37 domain-fault owner-notification leg (`cap/space.rs`,
  `dma_fault` region) -- same index-only pair.

Both should switch to the gen-checked helpers in a follow-up grant
(`syscall/abi.rs` + the P37 section were not in this lane's
kernel/src permit list). `signal_reclaim_thread`
(`cap/space.rs:1601`) is a different atomic kick -- disclosed for
completeness, not a deferred-wake defect of this shape.

## Pins

`r_fix_ipc_signal_gen.rs` asserts:

* Textual: both enums carry `generation: u64` on both waiter
  variants; `bound_endpoint_wait` returns the triple; the
  SYS_SIGNAL hunk (`SYS_SIGNAL =>` .. `SYS_WAIT =>`) runs both
  arms through the gen-checked helpers with the `armed` gate and
  no index-only write/wake survives there; the r01c2 note takes
  `(usize, u64)`; `woken` is `(idx, generation)` pairs and the
  drain calls `unblock_thread_if_generation`; the inner unblock's
  generation check sits inside the THREADS hold before the dying
  gate and the Ready write; the timeout/purge queues still carry
  `(blocked_on, ipc_block_seq)`.
* Behavioral (host fixtures + real `Notification`/
  `CapabilitySpace` code + scheduler host mirrors): the pop leg
  and the bound consult deliver the live generation;
  `signal_notification_deliver` carries it end to end; a
  generation-moved (recycled) slot refuses the write AND the
  wake while the live incarnation lands both;
  `wake_with_object_destroyed` stays gen-exact on the mirror.
* Bookkeeping: kernel/src delta is exactly {cap/space.rs,
  ipc/notification.rs, sched/scheduler.rs, syscall/abi.rs,
  syscall/mod.rs}; sibling-pin re-aims carry the
  `Re-aim (w25-ipc-signal-gen)` tag; TRACK-U END row, lib.rs
  sorted MODS/ROWS admits + END decl, this doc, the sidecar,
  US-ASCII authored surfaces.
