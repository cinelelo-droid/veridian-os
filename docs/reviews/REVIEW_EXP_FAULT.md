# REVIEW-EXP-FAULT - hostile self-review of lane `exp-fault`

Date: 2026-09-30. Branch `exp/fault-endpoints` (lane tip `f2789608e`,
cut from `origin/wave1/integration` @`4a50e8145`). Review leg - findings
filed, no production code changed in this leg (pin file + this report +
ledger row + sidecar only). The corrective leg closes every finding
without editing the `defect_*` pins (addendum at the end of this file).

Lane under review: amendment A-EXP-FAULT-1 -
`SYS_TCB_SET_FAULT_NOTIFICATION` (row 91,
`(tcb_cptr, notification_cptr, badge)` in RDI/RSI/RDX, R10/R8/R9/R12 = 0)
binds a victim TCB's ring-3 faults to a Notification + badge; the caller
thread is the handler, recorded as `(idx, generation)`. A routed ring-3
fault stores the `FaultSnapshot`, bumps `fault_seq`, runs the loop checks
(L1 in-flight, L2 designated handler), and either kills
(`KILLED | EXIT_REASON_FAULT_LOOP` / `..._UNDELIVERABLE`) or queues one
deferred delivery on the leaf `PENDING_FAULT_DELIVERIES` queue and parks
`Faulted`. The drain (`scheduler::drain_pending_fault_deliveries`, top of
`drain_pending_irq_deliveries`) signals the badge in thread context.
Error band `SYS_ERR_FAULT_{DENIED,BADGE,LOOP}` = `MAX-26..28`; lapse floor
re-pointed to `SYS_ERR_FAULT_LOOP`. ADR `docs/adr/EXP-FAULT.md`; pins
`kernel/tests/r01a-host/src/r_exp_fault.rs`; sidecar
`kernel/logs/solo-integration/exp-fault.cmd.txt`.

Verdict: **REVISE** - `0c/2M/2m/1n` (0 critical / 2 major / 2 minor /
1 note). The mechanism is sound where it matters most: the exception
path never takes `CAP_SPACE`, never blocks on a rendezvous, and never
recurses (a delivery is one deferred signal; a re-fault while in flight
is killed, not re-delivered). Every dereferenced handle is
generation-checked. The findings are one real same-CPU deadlock the lane
introduced (IF=1 drain holders vs the IF=0 exception push), one
widening of an inherited exception-context lock exposure, one
check-then-arm window that kills an innocent thread, one bind TOCTOU
that breaks the contract's `FAULT_LOOP` promise, and one commit-shape
gap on the kill path.

| id | class | file:line | summary - reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-EXPFAULT-REV-1 | major | `kernel/src/sched/scheduler.rs` `drain_pending_fault_deliveries`; `kernel/src/sched/fault_route.rs` `queue_pending_fault_delivery`; `kernel/src/cap/space.rs` `reclaim_thread_round` (drain call, IF=1); ADR D7 | Same-CPU deadlock between the drain and the exception push. The drain rides `drain_pending_irq_deliveries`, which the reclaim thread calls with IF=1 (`reclaim_thread_round`, the thread runs after an explicit `sti`). On a `Defer` verdict the drain re-queues through `queue_pending_fault_delivery`, which takes the leaf `PENDING_FAULT_DELIVERIES` lock bare; the drain also takes `THREADS[v]`, `THREADS[h]`, `CAP_SPACE` and `CORE_QUEUES` with IF=1 on that thread. A preemption (vector 250 -> `yield_now`) or timer tick inside any of those holds switches to a ring-3 thread on the same CPU; if that thread faults with a live route, the exception (interrupt gate, IF=0) spins on the leaf lock (or on `THREADS[v]`) forever - the holder is parked on this CPU and can never run again. ADR D7 states the opposite ("nao ha inversao contra detentores IF=1"). | Run every drain entry with interrupts disabled (`disable_interrupts`/`restore_interrupts` around the per-entry body) and take the leaf queue lock only inside `without_interrupts` on bare metal, so no holder of any lock the exception path takes runs IF=1 inside this machinery. Correct ADR D7. Expected-red pin `defect_M_expfault_rev1_drain_runs_if0`. |
| F-EXPFAULT-REV-2 | minor | `kernel/src/sched/scheduler.rs` `is_designated_fault_handler` (L2) called from `interrupts.rs::route_user_fault` | The L2 check scans `THREADS.iter()` and takes every `THREADS[i]` lock (256 acquisitions, `MAX_THREADS`) on EVERY ring-3 fault, even on a system with zero routes. The reclaim thread holds `CAP_SPACE -> THREADS[i]` with IF=1 (for example the frame-reclaim gate's `any_ipc_buffer_binding` scan), so a same-CPU preemption inside such a hold wedges the faulting CPU. The base exception path already takes `THREADS[cur]` (snapshot), so the class is inherited, but the scan widens the exposure from one slot to every slot, and adds O(MAX_THREADS) lock traffic in exception context. | Make L2 lock-free on the common path: a per-victim-slot atomic mirror of the route's handler generation (generations are globally unique, `NEXT_GENERATION`), written under the victim's `THREADS` hold wherever the route changes; the exception scans atomics and takes one `THREADS[i]` only to verify a hit. Expected-red pin `defect_m_expfault_rev2_l2_scan_lock_free`. |
| F-EXPFAULT-REV-3 | major | `kernel/src/arch/x86_64/interrupts.rs` `route_user_fault` (`Deliver` arm: `with_tcb_mut(.., fault_inflight = true)`); `kernel/src/sched/scheduler.rs` `resume_thread` | Check-then-arm window. The `fault_seq` stamp and the verdict read run in the first `THREADS[cur]` hold; `fault_inflight = true` is written in a second, unconditional hold. A `SYS_TCB_SUSPEND` that lands between the two holds (suspend's `Running` arm sets `Suspended` and clears `fault_inflight`) is then overwritten: the thread parks `Suspended` (block_current honors the mark) with a stale `fault_inflight == true`, the drain drops the entry (Suspended), and `resume_thread` does not clear the mark. The resumed thread re-executes the faulting instruction, hits L1, and is killed `KILLED | EXIT_REASON_FAULT_LOOP` - contract section 6 and ADR D4 promise that a resume after a suspend is a fresh fault, never a loop. | Arm the in-flight mark only while the hold still sees the same `fault_seq` and a `Running` state (skip the queue otherwise), and clear `fault_inflight` in `resume_thread` (a resume always resolves the fault). Expected-red pin `defect_M_expfault_rev3_inflight_armed_with_seq_gate`. |
| F-EXPFAULT-REV-4 | minor | `kernel/src/syscall/mod.rs` row-91 arm (caller-route read, `validate_bind`, target write) | Bind TOCTOU. The 2-cycle check reads the caller's route in one `THREADS[caller]` hold and writes the victim's route in a later `THREADS[target]` hold. Two concurrent binds A:bind(victim=B) and B:bind(victim=A) both read an empty caller route, both pass `validate_bind`, and both write - a 2-cycle the contract promises to refuse with `SYS_ERR_FAULT_LOOP`. Runtime safety holds (L2 kills the second fault; no recursion), but the refusal contract is false under concurrency. | Serialize row-91 binds with a leaf `FAULT_BIND_LOCK` held from the caller-route read through the target write (thread context, IF=0; order `FAULT_BIND_LOCK -> THREADS`; never taken in exception context). Expected-red pin `defect_m_expfault_rev4_bind_serialized`. |
| F-EXPFAULT-REV-5 | note | `kernel/src/arch/x86_64/interrupts.rs` `route_user_fault` (kill tail); `kernel/src/sched/scheduler.rs` `park_current_killed` | The exception-time kill writes `record_exit_status(KILLED | reason)` before `park_current_killed` takes `CORE_QUEUES -> THREADS`; between the two, the slot publishes a terminal record while still `Running`. `fault_kill_parked` (drain kill) already stamps inside the hold; the ADR "commit atomico" bullet claims the same for both kills. Inert today (the thread is current on its CPU with IF=0), but the two kill legs have different commit shapes. | Stamp the record inside `park_current_killed`'s `THREADS` hold (generation-gated), one commit shape for both kill legs. Expected-red pin `defect_n_expfault_rev5_kill_record_inside_park_hold`. |

## Axis dispositions (verified, not findings)

1. **Delivery end-to-end.** `handle_user_fault` returns `false` for
   `cs & 3 != 3` before any route read (L4: no kernel-mode fault reaches
   userland). The snapshot is stored, then `route_user_fault` runs ahead
   of the row-26 lookup (precedence row 91 > row 26 > `park_faulted`).
   `Deliver` pushes one `PendingFaultDelivery{victim_idx, victim_gen,
   seq, route}` and parks `Faulted`; the drain signals
   `signal_and_consume(route.badge)` only when `classify_drain` sees the
   same generation, the same `fault_seq`, `fault_inflight`, and a
   published `Faulted` state (`Running` defers, never signals early). The
   handler reads the record with row 28 and answers with row 27, which
   clears `fault_inflight`. The end-to-end run itself is parked (no host
   seam - `sched` is a shim), recorded verbatim in the lane sidecar.
2. **No fault-loop recursion.** Delivery is asynchronous and one-shot:
   the exception path never calls into the handler, and a re-fault while
   the previous delivery is in flight is killed (L1) with no second
   delivery. A handler's own fault is killed (L2). Self-bind and
   2-cycles are refused at bind (L3; see REV-4 for the concurrent case).
   Coalescing per victim slot, newest `(gen, seq)` wins, gives
   at-most-once delivery per fault (L5); a stale `Defer` re-queue never
   overwrites a newer entry.
3. **Dead or revoked handler.** `handler_live` requires the recorded
   generation, `!dying`, and a state other than `Inactive`/`Faulted`, at
   exception time (kill UNDELIVERABLE) and again at drain time. A
   recycled handler slot fails the generation check. A revoked or
   destroyed notification makes `with_notification_mut` return `None`
   (`cap_usable`: CDT edge validity + registry generation), including the
   exp-revoke row-23 subtree cascade, and the drain kills the parked
   victim through `fault_kill_parked` (UNDELIVERABLE). A `Suspended`
   handler counts as live by design (seL4: the fault stays pending until
   the handler runs) - the victim waits, it is not lost.
4. **Interleavings.** fault vs reap: `fault_kill_parked` re-checks
   generation + `dying` + `fault_seq` + `fault_inflight` + `Faulted`
   under `CORE_QUEUES -> THREADS[v]`; a reap that won turns it into a
   no-op, and first-terminal-wins keeps the earliest record. fault vs
   revoke: covered in 3. fault vs suspend: suspend's `Faulted` and
   `Running` arms clear `fault_inflight`, so the drain drops the entry;
   the window before the arm is REV-3. A drain `Signal` that races a
   later reply/delete produces at most one spurious badge bit on the
   handler's word (row 28 then refuses typed on a gone victim) - never a
   second delivery and never a wake of the victim.
5. **Generations and `ipc_block_seq`.** Victim and handler are
   `(idx, gen)` everywhere; the bind writes only on the probed,
   non-dying incarnation. `ipc_block_seq` is untouched: the victim never
   enters an IPC queue on this route, and the notification wake reuses
   the existing `signal_and_consume` waiter path (one waiter, one queue).
6. **Contract, amendment, rebake.** Contract section 3.9 row 91,
   section 6 fault rules, the error-band table rows `MAX-26..28`, the
   free/reserved line (`u64::MAX-29` and below), and the reserved range
   (`67-69, 92+`, `MAX-29+`) match the twins verbatim; the section 8
   amendment `docs/ring0/decisions/A-EXP-FAULT-1-FAULT-NOTIFICATION.md`
   exists; the manifest was rebaked from the HEAD manifest with
   `tools/freeze_manifest.py --amend` and `tools/check-abi-freeze.sh`
   PASSes. Twins are byte-identical on the frozen surface.
7. **Numbering.** Row 91 is the next free row; `MAX-26..28` sits below
   `SYS_ERR_IPC_WOULD_BLOCK` (`MAX-25`) and does not overlap
   `SYS_ERR_IRQ_*` (`MAX-21..24`) or any `SYS_ERR_IPC_*` word.

## Corrective addendum (corr-exp-fault)

Corrective leg on branch `exp/fault-endpoints` (lane doc
`docs/tracku/CORR_EXP_FAULT.md`, pins
`kernel/tests/r01a-host/src/r_corr_exp_fault.rs`, sidecar
`kernel/logs/solo-integration/corr-exp-fault.cmd.txt`). All five
findings are closed with zero edits to the five `defect_*` pins: each
defect pin went green against the corrected source unchanged. The only
edit in `r_rev_exp_fault.rs` is the bookkeeping pin
`tracker_census_and_bookkeeping` (TRACK-U row census 546 -> 547 for this
leg's END row, marker `Re-aim (corr-exp-fault)`) - not a defect pin.

| ID | Status | Closure |
|----|--------|---------|
| F-EXPFAULT-REV-1 | CLOSED | `drain_pending_fault_deliveries` runs each entry (`drain_one_fault_delivery`) between `disable_interrupts()` and `restore_interrupts(..)`, so no drain-held `THREADS`/`CAP_SPACE`/`CORE_QUEUES`/leaf lock can be preempted on the reclaim thread; `queue_pending_fault_delivery` takes the leaf lock only inside `without_interrupts` (`push_locked`). ADR D7 corrected (names F-EXPFAULT-REV-1; the false "no inversion" claim removed). |
| F-EXPFAULT-REV-2 | CLOSED | L2 scans `FAULT_HANDLER_MIRROR` (one `AtomicU64` per victim slot = its route's handler generation). The row-91 arm stamps it inside the victim-route write hold; `park_current_killed`, `fault_kill_parked` and the slot free clear it. A miss takes no lock; a hit takes one `THREADS[i]` to verify the live route. A hint is retired (CAS) only when the route no longer names the handler, so a bound, not-yet-started victim keeps its hint. |
| F-EXPFAULT-REV-3 | CLOSED | `route_user_fault` arms `fault_inflight` only if the same hold still sees `fault_seq == seq` and `Running`; a lost arm (a suspend won) skips the queue and parks via `block_current(Faulted)`, which honors `Suspended`. `resume_thread` clears `fault_inflight` in its hold. |
| F-EXPFAULT-REV-4 | CLOSED | `FAULT_BIND_LOCK` (leaf, syscall context only, order `FAULT_BIND_LOCK -> THREADS`) is taken before the caller-route read and held through `validate_bind` and the victim-route write. |
| F-EXPFAULT-REV-5 | CLOSED | `park_current_killed(generation, status_word)` stamps the KILLED record inside its `CORE_QUEUES -> THREADS` hold, gated on the generation; `route_user_fault` no longer calls `record_exit_status`. |

Wire contract: row 91 is unchanged (same registers, shapes, refusal
alphabet). The arm body hash drifts, so `ABI-FREEZE-1.0.md` section 13
carries a `corr-exp-fault` record-class row and the manifest was
rebaked through `tools/freeze_manifest.py --amend`.

Residual (not a finding of this review, inherited): the reclaim thread
still holds `CAP_SPACE -> THREADS[i]` with IF=1 in its own sweep
(outside this machinery); the ring-3 exception base path already takes
`THREADS[cur]`. Recorded in ADR D7.

Post-corrective verdict: **PASS** - 0 open findings.
