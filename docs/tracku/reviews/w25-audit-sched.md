# w25-audit-sched -- hostile audit of `kernel/src/sched/`

Lane: `w25-audit-sched` | Branch: `feat/audit-sched` | Base: `wave1-integration` tip `ac73c9c31` | RECORD-ONLY: zero `kernel/src` production bytes.

**VERDICT: 1c / 2M / 2m / 3n** -- eight findings, F-SCHED-10..17 (the F-SCHED-1..9 family continues; all prior rows MERGED/BENIGN per `docs/tracku/AUDIT_FINDINGS.md`).

Scope walked at site: `kernel/src/sched/` -- `scheduler.rs` (6,592), `tcb.rs` (686), `mod.rs` (682), `placement.rs` (514), `sc.rs` (76), `timer_rearm.rs` (70), `pi.rs` (66), `pi_selftest.rs` (356) -- plus the call sites it touches: `arch/x86_64/idt.rs` vector arms (250 yield-IPI, 252 pull-IPI, 234 timer), `arch/x86_64/syscall.rs` fastpath entry, `syscall/abi.rs` IRQ-delivery drain, `ipc/endpoint.rs` prepare/pop/commit legs, `cap/space.rs` IPC-queue sweep + reclaim thread, `mm/tlb.rs` shootdown staleness walk, `syscall/mod.rs` door arms. sched/ cluster: 8 files, 9,042 lines, 21 unsafe sites, 13 asm sites (R0_14 live-recounted).

Prior heals honored and re-verified live: F-SCHED-1 (idle sti;hlt atomic window, 5603-5688), F-SCHED-2 (UNACCOUNTED_TICK_US carry on failed tick), F-SCHED-3 (BENIGN migration epoch -- architect ruling), F-SCHED-4 (IRQ-atomic queue holds + try_lock TCB consults at 2126/2163/2197/2830), F-SCHED-5 (#NM try_lock), F-SCHED-6 (publish-then-kick IPI ordering 3733-3754), F-SCHED-7 (TSC-measured elapsed + LAST_TAIL_US tail charge 2706-2726), F-SCHED-8 (counted DROPPED_PULL_REQUESTS 6512/5652), F-SCHED-9 (raw-APIC guard 6375). F-IPC-1-1/F-IT-1 (pre-block window consults), F-SCH-REV-1-4 (commit-evidence cancel gate 4052), F-TCB-REV-1-2 (incarnation re-checks under mutation holds), F-SYS2-1 (generation-pinned unlinks), F-ITA-REV-2 (neighbor-scan queue reclaim) all read at site and hold.

## Findings

### F-SCHED-10 (c) -- `suspend_thread` performs a LOCAL context switch for a REMOTE Running victim

`suspend_thread`'s `Running` arm (scheduler.rs:4077-4085) checks only `q.current == Some(thread_idx)` on the probed (remote) core's queue -- it never requires `cpu == current_cpu_index()`. A door call on CPU A against a thread Running on CPU B therefore: locks `CORE_QUEUES[B]`, marks the victim Suspended, runs `pick_next_inner` + `do_switch_inner(&mut q, cpu=B, thread_idx, next_idx)` -- repointing B's `q.current`, stamping `switch_out_pending = Some(B)` and `active_on_cpu = B` on B's-next -- then executes `execute_switch(p)` (4115-4116) **on CPU A**. `execute_switch` snapshots `cpu = current_cpu_index()` (6309): it writes A's TSS/GS, loads B's-next's `new_vspace` into A's CR3, records `LAST_SWITCHED_OUT[A] = thread_idx`, re-arms A's timer, and `switch_to(old_ctx = thread_idx.switch_ctx, new_ctx = B's-next.switch_ctx)` -- saving CPU **A's** live registers into the victim's `switch_ctx` while the victim is still executing real registers on B, and resuming B's-next's saved frame on A. Result: A's caller's register frame is lost inside a foreign TCB, B's-next physically executes on A while bookkeeping names it `active_on_cpu = B`, the victim continues on B marked `Suspended` with a poisoned `switch_ctx`, and A's own `q.current` still names the caller. Cross-core TCB/state corruption plus the same-index-on-two-cores class the codebase already treats as terminal. Sites: `scheduler.rs:4077-4085` (Running arm), `:4115-4116` (execute_switch post-hold), `:6307-6320` (cpu = local).

### F-SCHED-11 (M) -- the pending-exit reaper runs blocking `CAP_SPACE`/`THREADS`/VMM acquisitions inside hardirq

`execute_switch` calls `clear_last_switched_out` (6308) on every switch; its pending-exit sweep (6231-6304) drives `reap_exited_thread` -> `delete_thread_reaping` -> `delete_thread_impl_inner`, which blocks on `THREADS[...].lock()`, `CAP_SPACE.lock()` (`remove_thread_from_ipc_queues` space.rs:15889; `clear_bound_notification_for_thread` :15896; `unbind_all_tcb_objects_bound_to`; the `_cap_space` guard :5445), `destroy_vspace`, and `PMM.lock().free` (:5542). `execute_switch` is reachable inside the timer IRQ tail (`:2728`) and the vec250 yield-IPI hardirq arm (`yield_now_from_ipi` :2950 via `idt.rs:268`). IF=1 thread contexts DO hold CAP_SPACE and sched locks across preemptable windows: `ap_idle_loop` calls `drain_pending_irq_deliveries` at IF=1 (5588, before `disable_interrupts` :5617) which takes `CAP_SPACE.lock()` (abi.rs:1299); `reclaim_thread_round` (space.rs:1814) is the cap-space walk running on the IF=1 reclaim thread (`sti` :1897). A timer IRQ or 250-IPI on that CPU preempting the CAP_SPACE holder, with a committed pending-exit record present, spins forever on the lock the preempted context can never release -- the same-CPU deadlock class F-SCHED-4 (MERGED, PR #775) converted for CORE_QUEUES/THREADS consults but left live on the reap channel; the file's own purge acknowledges the preempted-CAP_SPACE class with `CAP_SPACE.try_lock` (~2659). Trigger requires a committed pending-exit record -- routine under teardown load. Sites: `scheduler.rs:2728,2950,6308,6231-6304` + `cap/space.rs:15889` + `arch/x86_64/idt.rs:256-268` + `syscall/abi.rs:1281-1301` + `cap/space.rs:1814-1911`.

### F-SCHED-12 (M) -- `set_affinity_inner` direct-write arm re-checks generation but not state: resume/start race strands a live Ready node

The probe hold (4244-4256) snapshots `state`/`current_cpu`; the non-Ready arm's mutation hold (4353-4379) re-verifies `generation` and `is_migrating` but never re-reads `entry.tcb.state` -- unlike the sibling Ready arm, which refuses on `state != Ready` (4293-4298). Between probe and mutation, a concurrent `resume_thread_inner` (Suspended->Ready) or `start_thread_inner` (Inactive/Suspended->Ready) enqueues the thread on the probed CPU's queue; the affinity arm then writes `entry.tcb.affinity_mask` + `entry.tcb.assigned_cpu = valid_cpu` (:4371-4372) leaving a live Ready node linked on CPU A's queue while `assigned_cpu = B`. On A's next pick the node is runnable, `pick_next_inner` splices it out, and `do_switch_inner`'s migrated arm (`new_idx >= 4 && entry.tcb.assigned_cpu != cpu`, ~2355) demotes the pick to the idle thread -- the thread is now dequeued, never re-placed anywhere (not `is_migrating`, no mailbox entry, no reaper arm): a permanently lost runnable thread, invisible to every recovery path. Sites: `scheduler.rs:4244-4256`, `:4353-4379` (missing state re-check), `:4293-4298` (Ready arm's own re-check for contrast), `:2355-2360` (migrated demotion).

### F-SCHED-13 (m) -- wake-side `sched_ctx.replenish` resets budget AND `period_start`, defeating budget/period accounting

Every Ready re-admission calls `entry.sched_ctx.replenish(q.local_ticks)`: unblock (3730), resume (~4201), start (4701), fault-reply (4822/4855/4905), incumbent reschedule (2222). `replenish` sets `remaining = budget` AND `period_start = current_tick` (sc.rs:56-59). `check_replenish` (sc.rs:62-68) only fires when `local_ticks >= period_start + period`, so a thread that blocks and wakes never lets its period elapse -- enforcement degenerates from `budget/period` to `budget per wake`. A thread with `budget=200, period=1000` ping-ponging on IPC every ~199us receives a fresh 200us on every wake and runs ~100% of a CPU against a 20% contract. Sites: `scheduler.rs:3730,4201,4701,2222` + `sched/sc.rs:56-68`.

### F-SCHED-14 (m) -- remote-enqueue paths publish onto the destination queue with no delivery kick

`resume_thread_inner` pushes onto the probed CPU's queue and returns (4198-4202); `start_thread_inner` identical (4700-4704); `fault_reply_thread_inner` identical (4918-4919). None sends a preemption IPI -- contrast `unblock_thread_inner_pred` (3738-3754) and `enqueue_remote_ready`/`remote_dispatch` (1122-1133), which do. A thread resumed/started/fault-replied onto a remote CPU that is halted with its LAPIC masked (`schedule_next_timer` disarms when `delay == 0` and the idle heartbeat is CPU0-only, ~2774) sits runnable-but-undelivered until an unrelated IRQ lands on the destination -- a lost-wake window bounded only by ambient activity. Sites: `scheduler.rs:4198-4202,4700-4704,4918-4919` vs `:3747-3754,:1122-1133`.

### F-SCHED-15 (n) -- `LAST_TAIL_US` cutoff excludes `execute_switch`; switch+reap cost lands on the incoming thread's budget

The tail-charge span is measured and stored (~2706-2716) BEFORE `execute_switch(pending)` runs (:2728). Everything inside execute_switch -- `clear_last_switched_out`'s reap sweep (destroy_vspace + CAP_SPACE sweeps + PMM frees), FPU flush, TSS/CR3 writes, `schedule_next_timer`, `switch_to` -- falls outside `tail_us`, lands in the NEXT tick's TSC-measured `elapsed`, and is charged to the NEW incumbent via `timer_tick_inner`'s `tick_elapsed`. Process-teardown cost (unbounded, attributable to the exited thread) is silently attributed to an innocent incoming thread's budget; the F-SCHED-7 tail-charge contract covers drain+reaper only by comment. Sites: `scheduler.rs:2706-2729`.

### F-SCHED-16 (n) -- contended-queue-node `break` skips the rest of a priority level

`pick_next_inner` (2126-2130): `THREADS[idx].try_lock() else { break; }` exits the whole level walk on a contended candidate -- runnable same-level successors are skipped for this pick, yielding to lower levels (transient priority inversion, self-heals next pass). Same shape in `handle_pull_task_ipi`'s steal scan (6523-6554: try_lock failure leaves `next = None` -> `current_opt = None` -> level abandoned). Bounded; noted for the record. Sites: `scheduler.rs:2126-2130,6523-6554`.

### F-SCHED-17 (n) -- feature `pi-inheritance` reintroduces blocking `THREADS` acquisitions on hardirq-reachable paths

`pi_placement_priority` takes `THREADS[idx].lock()` blocking (1433-1437) inside `push_ready_back_inner`, which `drain_expired_timer_events` calls inside the timer IRQ (~2914); `pi_release_donation`->`pi_move_donation`/`pi_offer_chain` take blocking `THREADS` locks inside the timer IRQ purge loop (~2652-2660) and under `unblock_thread_inner_pred` (3683-3685 before `disable_interrupts`). Under the non-default `pi-inheritance` feature the F-SCHED-4 class re-enters through these unconverted call sites; the in-source comment "The TCB lock is free here" is an invariant claim, not enforced. Sites: `scheduler.rs:1433-1437,2652-2660,2914,3683-3685` + `sched/pi.rs` chain.

## Ledger rows appended

`docs/tracku/AUDIT_FINDINGS.md` -> `### w25-audit-sched findings` -- F-SCHED-10..17, all `| OPEN |`, fix lane `pending`.

## Residuals / boundaries

- `handle_pull_task_ipi` scans lowest-priority first (`for pri in 0..NUM_PRIORITIES` :6518) -- judged the correct steal policy (least-valuable work first), not a defect.
- `timer_tick_inner`'s contended-incumbent `try_lock` return (:2163) defers the charge to the next tick -- documented, consistent.
- `drain_expired_timer_events`' single `deferred` slot and `q.current` consult hold; `arm_ipc_timeout`'s LAPSED consume path holds; `commit_pending_ipc`/`commit_reply_link` state+generation gates hold; `unblock_thread_inner_pred`'s push is idempotent through `remove_from_ready_queues_inner`.
- `R0_14_TCB_STATEMENT.md` total cell 174,805 re-derived exact in-pin (the non-UTF8 `kernel/src/test.rs` head is counted lossy -- same recipe); sched cluster cells 9,042/21/13 re-derived exact.

## Census (re-measured at lane tip)

TRACK-U `| ` rows 1,245 -> 1,246 (mine) | `pub mod ` decls 1,459 -> 1,460 | `fn defect_` sites 1,546 + this pin's own sites | `kernel/src` dir_loc 174,805 | sched/ dir_loc 9,042 / unsafe 21 / asm 13 | pin `kernel/tests/r01a-host/src/r_audit_sched.rs` | gates: paired suite + `bash tools/check-abi-freeze.sh` + `rustfmt --edition 2021` own pin + marker scan -- verbatim tails in `kernel/logs/solo-integration/audit-sched.cmd.txt`.

## Corrective addendum (corr-w25-sched-switch-reap)

Findings closed by the corrective lane `corr-w25-sched-switch-reap`
(branched off the `wave1-integration` tip `c5fe9808c` that carries
this review's merge). The findings above stand verbatim; this
section is append-only.

| id | status | closure |
| --- | --- | --- |
| F-SCHED-10 | CLOSED | `suspend_thread`'s `Running` arm now splits on `cpu == current_cpu_index()` (:4092-4109): the local arm keeps the pre-heal shape verbatim (pick + `do_switch_inner` + `execute_switch` here); the remote arm only marks the victim `Suspended` under the victim's own queue hold and records `remote_suspend_kick`, then post-hold sends `send_preemption_ipi` to the victim core when `cpu_online` (:4140-4162). The victim's vec250 arm / next unconditional reschedule runs `reschedule_current_inner` on ITS cpu -- its `do_switch_inner`/`execute_switch` bank ITS registers into ITS `switch_ctx`, ending the cross-core banking and the same-idx-live-on-two-cores shape. The mark is the source of truth, the IPI the delivery hint (F-SCHED-4 deferred-retry discipline): a contended victim queue defers to the victim's next tick/drain. |
| F-SCHED-11 | CLOSED | `IN_IRQ_SWITCH` + `DEFERRED_REAP` per-CPU markers (:6085-6094) gate `clear_last_switched_out`'s pending-exit sweep (:6308-6312): when the sweep is reached on a hardirq-reachable `execute_switch` entry (the two wraps mark the timer-IRQ tail :2733-2735 and the vec250 yield-IPI arm :2959-2961), the blocking CAP_SPACE/THREADS/VMM work in `reap_exited_thread` -> `delete_thread_reaping` is skipped and the deferred flag latched; the record table retries forever by design so the next non-IRQ pass drains the backlog. The F-SCHED-4 preempted-holder deadlock class is now closed on the reap channel. |

Defect pins: `r_audit_sched::defect_sched10_remote_switch_on_caller_cpu` (the `cpu == my_cpu` consult inside the `Running` arm) and `r_audit_sched::defect_sched11_reaper_blocking_in_hardirq` (`DEFERRED_REAP` inside the `clear_last_switched_out` window) assert the healed state and are green at this lane's head (integrator re-verifies post-merge); `defect_sched12`/`defect_sched13`/`defect_sched14`/`defect_sched15`/`defect_sched16`/`defect_sched17` stay armed red for the sibling corrective lanes. The corr pin `r_corr_w25_sched_switch_reap` re-derives the healed literals host-side (remote arm's Suspended-mark + kick + victim-cpu comment, both IN_IRQ_SWITCH wrap sites, the sweep's defer gate) and recounts the live census cells at its tip.
