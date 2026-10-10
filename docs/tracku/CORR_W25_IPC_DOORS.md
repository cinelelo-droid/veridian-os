# CORR-W25-IPC-DOORS -- corrective leg for rev-fix-ipc-threads + rev-audit-ipc-threads

Lane `corr-w25-ipc-doors`, branch `corr/w25-ipc-doors`, PR base
`wave1/integration`. Branched off the wave1/integration tip
`49c272388` (which already carries both review merges --
`rev-audit-ipc-threads` and `rev-fix-ipc-threads`).

Review docs: `docs/tracku/REV_AUDIT_IPC_THREADS.md` (verdict
REVISE -- 0c/1M/1m/0n) and `docs/tracku/REV_FIX_IPC_THREADS.md`
(verdict REVISE -- 0C/0M/4m/1n). This lane heals F-IT-REV-3 and
F-IT-REV-5 (from the fix review) plus F-ITA-REV-2 (from the audit
review) -- three of the five open door findings, inside
`kernel/src/sched/scheduler.rs`, `kernel/src/ipc/endpoint.rs` and
`kernel/src/ipc/notification.rs`. The sibling lane
`corr-w25-ipc-pairing` owns F-IT-REV-1, F-IT-REV-2, F-IT-REV-4 and
F-ITA-REV-1. Ledger rows in `docs/tracku/AUDIT_FINDINGS.md` are
updated in place (assignee `corr-w25-ipc-doors`, status stays OPEN
for the integrator flip).

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_ipc_doors.rs`. Sidecar:
`kernel/logs/solo-integration/corr-w25-ipc-doors.cmd.txt`;
gate logs `kernel/logs/corr-w25-ipc-doors/`.

## F-IT-REV-3 (m) -- SYS_TCB_START admits Suspended->Ready with no IPC consult

`start_thread_inner` (kernel/src/sched/scheduler.rs) accepted a
Suspended TCB, marked it Ready and enqueued it with no IPC
consult -- the second Suspended->Ready door the F-IT-1 heal does
not cover. Suspend parks a reply-waiter with `reply_thread` armed
and `ipc_wait_cancelled` deliberately unarmed (the :3975-3981 gate
skips the cancel arm on a standing pairing), so a thread re-admitted
through SYS_TCB_START would run its consume tail on
`read_volatile(&frame.rax)` -- the saved syscall number as word0,
the audited phantom -- while `reply_thread` rides a Running
thread.

Heal: `start_thread_inner` now runs the same pairing consult
`resume_thread_inner` carries, placed after the
Inactive/Suspended admission check and before the Ready mark --
a standing `reply_thread` pairing dies under the hold,
`ipc_deadline` disarms, and `ipc_reply_lost` arms when no
`pending_ipc` stands (a standing pending IS the delivered reply,
so no loss flag fires). Every other Suspended->Ready door was
already gated or cannot carry a pairing; this closes the last
one. Defect pin
`defect_rev3_tcb_start_skips_pairing_consult`
(r_rev_fix_ipc_threads.rs) flips green on the real literals --
the window contains both `entry.tcb.state = ThreadState::Ready;`
and `reply_thread`.

## F-IT-REV-5 (n) -- tail-ward reclaim walk was single-erasure-only

The F-IT-4 reclaim walk in both endpoint queues
(kernel/src/ipc/endpoint.rs send + recv) and `pop_wait`
(kernel/src/ipc/notification.rs) stopped at the FIRST node that
was erased or not bound-here (`if !bound { break }`), so a second
dead or foreign-bound node anywhere head-ward still orphaned the
whole segment -- unreachable bound waiters were never popped nor
woken.

Heal: a dead or foreign-bound node's own `prev_blocked` link is
unreadable (or points off-queue), so the predecessor is now
re-derived by inversion -- `bound_pred_here(c)` scans for a live
bound member whose `next_blocked == c`, exactly the
F-SCH-REV-1-1 identity discipline (never write through a
foreign-bound node's links). The walk's else arm steps to that
re-derived predecessor instead of breaking, so the bounded
`0..MAX_THREADS` walk skips every dead link down to the deepest
live bound node. Defect pin
`defect_rev5_reclaim_single_erasure_only`
(r_rev_fix_ipc_threads.rs) flips green -- the banned literal no
longer appears in either file.

## F-ITA-REV-2 (m) -- ready-queue erased-entry stall

`remove_from_ready_queues_inner` early-returned when the
unlinked node's `ThreadEntry` was erased, leaving the dead node
as `queue.head`; `pick_next_inner` then resolved head to
`next=None` -> `runnable=false` -> remove no-ops, masking the
entire priority level permanently (live waiters behind the dead
node starved, `ready_count` leaked) -- the F-IT-4 class on the
ready queue.

Heal: the erased arm now reclaims the dead node by the same
inversion -- a table scan recovers the live predecessor (entry
whose `next_ready` names the dead index) and successor (entry
whose `prev_ready` names it) plus the queue level from the
neighbour's `ready_pri`, with `ready[l].head`/`tail` cursor
coverage for the sole-member edge case. Each neighbour link is
re-verified to still name the dead index before the splice
(the identity discipline), head/tail cursors re-point,
`ready_count` decrements, and the walk returns the entry so
`pick_next_inner` sees a consistent queue. Defect pin
`defect_m_itarev2_ready_queue_erased_reclaim`
(r_rev_audit_ipc_threads.rs) flips green -- the empty `else`
early-return literal is gone.

## Discipline kept

- kernel/src production edits only: scheduler.rs, endpoint.rs,
  notification.rs. Both rev pin files frozen byte-for-byte; the
  three defect pins flipped on real literals alone.
- Review docs received append-only `## Corrective addendum
  (corr-w25-ipc-doors)` sections at file END; no review prose
  edited.
- Ledger: F-IT-REV-3 + F-IT-REV-5 assignee cells ->
  `corr-w25-ipc-doors`; F-ITA-REV-2 was already pre-named to
  this lane by the cap-lifecycle integrator. All three rows
  stay OPEN for the integrator flip.
- Identity discipline throughout: every splice site re-verifies
  the neighbour link still names the dead index before writing
  (F-SCH-REV-1-1); no write ever goes through a foreign-bound
  node's links.
- Ambient redness disclosed, not touched: sibling-owned defect
  pins (rev1/rev2/rev4 in the fix pin, itarev1 in the audit pin)
  and both `census_*` cells remain expected-red until the
  sibling lane + integrator land.

## Gates

- `cargo test --lib r_corr_w25_ipc_doors` -- all green.
- `cargo test --lib r_rev_fix_ipc_threads` --
  `defect_rev3_tcb_start_skips_pairing_consult` and
  `defect_rev5_reclaim_single_erasure_only` green.
- `cargo test --lib r_rev_audit_ipc_threads` --
  `defect_m_itarev2_ready_queue_erased_reclaim` green.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the own pin file only; US-ASCII on
  all authored files.
- Verbatim gate tails live in
  `kernel/logs/solo-integration/corr-w25-ipc-doors.cmd.txt`.
