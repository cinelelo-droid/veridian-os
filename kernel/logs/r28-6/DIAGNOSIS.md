# R-28-6 — agent endpoint-decay: bounded diagnosis

**Disposition: root cause found and it is small — fixed.** The decay still
reproduced at `origin/hoplite/parion-f1e092d0` (head 6ae35e7, post-28.3/28.4):
every baseline run wedged with `SYS_SEND: receiver slot 4 reused before
delivery` late in boot, and the registry lookup / echo test never completed.
With the fix the run reaches `multi-process echo test OK` and the full
choreography completes (`service continuity confirmed; choreography
complete`); 0 occurrences of the decay signature.

## Mechanism (confirmed live, host-pinned)

A thread's `prev_blocked`/`next_blocked` pair is shared by every wait queue it
can block on (endpoint send, endpoint recv, notification wait). Queue
membership lives only in the queue's `head`/`tail` fields — a *sole member's*
own links are both `None`, so "is this thread still queued" cannot be
answered from the node alone.

The seed, captured live on TCG: `SYS_RECV`'s pending-consume arm ran
`unblock_thread(pending.sender_idx)` unconditionally for non-CALL pendings.
A `pending_ipc` producer is *running* when it deposits — a delivered send
never blocks, and a queued sender is woken by the `Received` arm that pops
it — so the unblock had no correct target. When the recorded sender had
*since re-blocked* on another endpoint's queue, `unblock_thread` marked it
`Ready` + pushed it to the ready queue **while it was still queue-linked**:

1. echo-srv (spawned service) `SYS_SEND`s REGISTER to the registry EP;
   registry-srv is recv-blocked on it → send deposits `pending{sender=echo}`
   on it and wakes it. echo then `SYS_RECV`s on its own service EP —
   sole-member queued, state `BlockedOnReceive`.
2. registry-srv resumes, consumes the pending, and executes
   `unblock_thread(echo)` — echo is readied **without being popped** from its
   own EP's recv queue.
3. echo resumes the SYS_RECV with no pending ("woken without pending"), loops,
   and its next `SYS_RECV` tail-appends it to the queue that still names it →
   self-loop. From there pops hand out a live-but-not-waiting thread
   ("receiver slot N reused before delivery"), strand queued waiters, and the
   queue↔link desync propagates to other endpoints (the init-tx reply EP was
   the observed wedge). Deterministic, ~100% per boot at the same point.

The fix removes the unconditional sender unblock; a delivered send's sender
never needs a wake here, and a queued sender is always woken by the arm that
popped it. The identical `unblock_thread(pending.sender_idx)` in the two
`SYS_REPLY_RECV` pending-consume arms shares the same wrong assumption (the
pending producer was running at deposit — same callsite class, same one-line
deletion) and was removed too.

## Instrumentation used (removed after the run)

`R-28-6 DIAG` probes in `endpoint.rs`/`notification.rs`/`scheduler.rs`/
`syscall/mod.rs`: post-push relink detectors, foreign-pop detectors, an
unblock trace (`cur=` attribution), and resume-time queue-membership checks
(head-field test — sole members have clean links). Evidence:
`kernel/logs/r28-6/decay-seed-instrumented.log` (seed + wedge capture),
`kernel/logs/r28-6/fix-verify/logs/r28-4-svc-tcg.log` (SYS_RECV-arm fix,
clean run), and `kernel/logs/r28-6/fix-verify-siblings/logs/r28-4-svc-tcg.log`
(same fix extended to the two SYS_REPLY_RECV consume arms, post-28.5 rebase).

## Host pin

`ipc_stale_link_repush_corrupts_both_endpoint_queues`
(`kernel/tests/r01a-host`) exercises the real `IpcEndpoint` code: a waiter
marked Ready while queue-linked, re-blocked on a second endpoint, stale pop
on the first → stranded waiter + double hand-out. The seed itself lived in
`syscall/mod.rs` (not host-compilable); the pin locks the queue-layer
mechanism it exploited.

## agent-vs-domain provisioning delta (bisect record)

`spawn_agent` gives a child: self TCB (WRITE), registry EP (WRITE/RW), self-EP
(RW|GRANT), scratch frame, `tcb_configure`. `spawn_driver_domain` instead gets
self CNode (ALL), bootstrap Untyped, the `DOMAIN_SERVICE_*` band (96..102:
registry EP, svc EP, provider TCB, client EP, req/rsp/irq notifications),
`tcb_configure_rdi` + DDENV. The decayed participants here were the *manual*
service spawns in `init` (registry-srv #2, echo-srv) and init-tx's reply EP —
the send-then-block-elsewhere pattern that trips the seed. Reply-binding,
`reply_owed`, `wait_seq`, and timer re-arm (28.3/28.4) were checked first:
the decay still reproduced at this head, and the seed was elsewhere.

## Follow-up defects exposed (out of 28.6 scope)

With the wedge gone the system runs to steady state and two unrelated latent
bugs become visible (baseline runs never survived long enough to reach either):

- **send-queue stale entries survive TCB teardown.** In the fix-verify run the
  demand-paging `tcb-child` (idx 16, gen0) was `SYS_TCB_DELETE`d while an IPC
  queue entry still named it; the recycled pager-test child (idx 16, gen1)
  then tripped the generation revalidation: `SYS_RECV: sender slot 16 reused
  before delivery` → `VM Pager: fault message recv error`. The revalidation
  did its job (no wrong delivery), but the stale entry remains a corruption
  source and cost the pager-test recv. Racy — needs a queued member deleted
  while linked and a same-slot reuse before the entry is popped; absent in
  the two earlier fixed runs where the same test passed. **28.8 (28-rev
  F-5) correction — the real defect is a check-then-link TOCTOU, not a
  missing back-reference:** `push_send`/`push_recv` read `entry.tcb.dying`
  under a THREADS lock (`endpoint.rs:79–89`), drop it, then write
  `tail.next_blocked`/`*_tail` at `:91–107` under fresh locks — a
  `TCB_DELETE` can mark dying, sweep every queue (`cap/space.rs:6180–6191`,
  delete purge at `sched/scheduler.rs:3299`), and free the slot *between*
  the guard and the link writes, leaving an entry linked after the sweep.
  A correct fix must **close the guard→link window** — take the link under
  the same THREADS hold as the dying check, or recheck dying post-link and
  unlink. A TCB→queues back-reference alone is insufficient: it lets delete
  re-sweep, but the link can still land after that re-sweep — the window is
  the defect. **Documented deferral** (structural, exceeds the 28.6 bound).
- **AI-daemon panic under `-smp 1`.** init's imbalance heuristic calls
  `SYS_TCB_MIGRATE` to "core 1"; if the target thread is Running the syscall
  is refused gracefully (`only a non-running Ready thread may migrate`), and
  if it is Ready the migrate proceeds into
  `scheduler IPI target must resolve in the frozen topology: UnknownLogicalId`
  — a kernel panic, since only core 0 exists. Deterministic across the two
  earlier fixed runs; this run took the refused path. init-side heuristic +
  missing online-CPU check; **documented deferral** (init/src/main.rs is the
  28.5 lane's territory anyway).

## Residual hardening note (structural follow-up, not landed)

The corruption family — a queue-linked thread whose queue reference outlives
its membership (readied without pop, or deleted without dequeue) — is now
closed at all three pending-consume callsites, but the queue model has no
membership check
at push/pop/teardown time and no link-vs-field consistency assertion. Cheap
defense-in-depth candidates: `unblock_thread` refuses to ready a thread still
named by an IPC queue; `push_*` refuses/relinks an already-linked node; TCB
teardown scrubs the three shared-link queues. Left as follow-up work; the
pinned test documents the failure shape.
