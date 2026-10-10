# CORR-W25-SCHED-SWITCH-REAP -- corrective leg closing F-SCHED-10 + F-SCHED-11

Lane `corr-w25-sched-switch-reap` at `wave1-integration` tip
`c5fe9808c` (already carrying the `w25-audit-sched` merge) healing
the `c` + `M` OPEN findings of the hostile audit of
`kernel/src/sched/` -- report
`docs/tracku/reviews/w25-audit-sched.md`, verdict
1c/2M/2m/3n. REAL heal: production-code changes in
`kernel/src/sched/scheduler.rs`; the armed review defect pins
`r_audit_sched::defect_sched10_remote_switch_on_caller_cpu` /
`defect_sched11_reaper_blocking_in_hardirq` flip green via real
literals -- their asserts were never edited. The six sibling
findings (F-SCHED-12 affinity stale state, F-SCHED-13
wake-replenish period reset, F-SCHED-14 remote enqueue no kick,
F-SCHED-15 switch cost outside tail, F-SCHED-16 contended level
skip, F-SCHED-17 pi blocking in IRQ) stay `pending` for their
corrective lanes and their defect pins stay armed red.

## F-SCHED-10 (c) -- remote-core switch on the caller's cpu

`suspend_thread`'s `Running` arm held the victim core's queue
lock, repointed its `q.current`, then ran `execute_switch` on the
CALLER's cpu -- banking the caller's registers into the still-
running remote victim's `switch_ctx` and resuming the remote
pick's frame locally: cross-core TCB corruption plus the same
thread index live on two cores.

### Heal

`kernel/src/sched/scheduler.rs` (:4087-4111): the `Running` arm
splits on `cpu == crate::mm::tlb::current_cpu_index()` after the
`Suspended` mark. The local arm (self-suspend) keeps the pre-heal
shape verbatim -- drop the thread guard, `pick_next_inner`,
`do_switch_inner(&mut q, cpu, thread_idx, next_idx)`, post-hold
`execute_switch` on this cpu. The remote arm marks the victim
`Suspended` under the victim's own queue hold and records
`remote_suspend_kick`; it never touches `do_switch_inner` or
`execute_switch`.

Post-hold (:4140-4162) the recorded victim core gets
`send_preemption_ipi` when `cpu_online` -- the vec250 arm (or the
victim's next unconditional reschedule point) runs
`reschedule_current_inner` on ITS cpu, whose `do_switch_inner` /
`execute_switch` bank ITS registers into ITS `switch_ctx`. The
mark published under the victim's queue hold is the release edge;
the IPI is only the delivery hint (the F-SCHED-4 deferred-retry
discipline: a contended victim queue defers to the victim's next
tick/drain). An offline victim needs no kick -- the mark stands
either way.

## F-SCHED-11 (M) -- reaper blocking locks in hardirq context

`execute_switch` -> `clear_last_switched_out`'s pending-exit
sweep reaches blocking `CAP_SPACE`/`THREADS`/VMM locks through
`reap_exited_thread` -> `delete_thread_reaping` ->
`remove_thread_from_ipc_queues`/`destroy_vspace`/`PMM.lock()`.
`execute_switch` is reachable in hardirq -- the timer-IRQ tail
and the vec250 yield-IPI arm -- where a preempted IF=1 holder
(`drain_pending_irq_deliveries`, the reclaim thread's sti window)
can never release before the IRQ returns: the F-SCHED-4
preempted-holder deadlock class left live on the reap channel.

### Heal

`kernel/src/sched/scheduler.rs` gains two per-CPU markers
(:6085-6094): `IN_IRQ_SWITCH` is set for the span of each
hardirq-reachable `execute_switch` -- wrapped around the
timer-IRQ tail call (:2733-2735) and the vec250 yield-IPI arm
call (:2959-2961). `clear_last_switched_out` consults it before
the pending-exit sweep (:6308-6312): on a hardirq entry the sweep
skips its blocking-lock work and latches `DEFERRED_REAP`; the
PENDING_EXIT_VSPACES record table retries forever by design, so
the next non-IRQ `clear_last_switched_out` pass drains the
backlog. The flag is visibility for the deferred class, not a
correctness input.

## Defect-pin flips (real literals, never edited asserts)

* `r_audit_sched::defect_sched10_remote_switch_on_caller_cpu` --
  baseline red (no `cpu == my_cpu` consult in the `Running` arm);
  post-heal GREEN: the arm consults `cpu == my_cpu` and only the
  local leg reaches `do_switch_inner`/`execute_switch`.
* `r_audit_sched::defect_sched11_reaper_blocking_in_hardirq` --
  baseline red (no `DEFERRED_REAP` in `clear_last_switched_out`);
  post-heal GREEN: the sweep defers via the `IN_IRQ_SWITCH` gate
  and latches `DEFERRED_REAP`.
* `r_audit_sched::defective_sites_verbatim_at_pin` -- kept GREEN:
  `pending = do_switch_inner(&mut q, cpu, thread_idx, next_idx);`,
  `execute_switch(p);`, `entry.tcb.assigned_cpu = valid_cpu as
  u8;`, `entry.sched_ctx.replenish(q.local_ticks);`, the
  LAST_TAIL_US store + `execute_switch(pending);` sequence, the
  `try_lock() else` in `pi_placement_priority`, and the
  `fn pi_placement_priority(`/`cap/space.rs` needles all stand.
* `r_audit_sched::honest_negatives_hold` -- kept GREEN: the
  `sti;hlt` arm, `try_lock`, `send_preemption_ipi`, the F-SCHED-9
  guard, `0x47700`, `CAP_SPACE` + `signal_notification_word_deliver`
  in abi.rs, and the space.rs `sti` needles all stand.
* `defect_sched12` / `defect_sched13` / `defect_sched14` /
  `defect_sched15` / `defect_sched16` / `defect_sched17` -- stay
  armed red (sibling lanes' seats).

## Ambient reds at the lane tip (not this lane's findings)

* `r_audit_sched::findings_rows_present` -- the sanctioned
  assignee flip (`| pending |` -> `| corr-w25-sched-switch-reap |`,
  `| OPEN |` kept -- every corr pin asserts "assignee cell not
  updated in place") turns the frozen `| pending |` needle red at
  this lane's tip: the disclosed ambient re-aim class, integrator
  re-aims at merge together with the `OPEN -> MERGED` flip.
* `r_audit_sched::lexical_spine_recount` -- sched/ dir grew
  (9,042 -> 9,136, scheduler.rs 6,592 -> 6,686); the pinned
  per-file cells are the every-lane census re-aim class the
  integrator fuses at merge.
* `r_audit_sched::census_re_derived_at_pin_point` -- rows
  1_247 -> 1_248 / decls 1_461 -> 1_462 (+1/+1 own admits) and
  `dir_loc("kernel/src")` 174_805 -> 174_899 (+94 heal legs)
  re-aim its literal cells ambient-red; its `sites` arm stays
  green (this pin carries ZERO `fn defect_` text -- the census
  needle is assembled, no `defect_` pins minted on a corr lane).
* `r_audit_sched::r0_14_sched_cluster_cells` -- sched loc
  **9,042** -> **9,136** / unsafe 21 -> 22 and **total**
  174,805 -> 174,899 / unsafe 830 -> 831 re-aim its literal
  cells ambient-red.
* Sibling live-census pins across the suite (rows/decls/dir_loc
  literal cells, e.g. `r_audit_sched_smp_timer`) are red at base
  identically or made redder by the same class --
  integrator-owned expected-reds, never this lane's findings.

## Bookkeeping

* Ledger `docs/tracku/AUDIT_FINDINGS.md` F-SCHED-10 / F-SCHED-11
  rows: fix-lane `pending` -> `corr-w25-sched-switch-reap`,
  status stays `| OPEN |` (integrator flips to MERGED); the
  ledger delta is exactly those two lines.
* Review doc `docs/tracku/reviews/w25-audit-sched.md`:
  append-only `## Corrective addendum
  (corr-w25-sched-switch-reap)` at file END, `| F-SCHED-10 |
  CLOSED |` + `| F-SCHED-11 | CLOSED |` rows; frozen content
  verbatim.
* R0_14 `docs/ring0/R0_14_TCB_STATEMENT.md` live-binding cells:
  `sched/` 9,042 -> 9,136 / unsafe 21 -> 22 / `scheduler`
  20/12 -> 21/12; `**total**` 174,805 -> 174,899 / unsafe
  830 -> 831 -- each cell carrying
  `Re-aim (corr-w25-sched-switch-reap)` provenance newest-first.
* Pin module
  `kernel/tests/r01a-host/src/r_corr_w25_sched_switch_reap.rs`:
  healed-literal re-derivations + frozen review-pin verbatim +
  window identity + records-declared-scope + LIVE census cells
  (rows 1,248 / decls 1,462 / sites base+0 / dir_loc 174,899 /
  sched 9,136) + corr bookkeeping + US-ASCII; ZERO `fn defect_`
  occurrences (assembled needles), ZERO defect_* pins minted.
* TRACK-U +1 END row `| corr-w25-sched-switch-reap |`; lib.rs x3
  (sorted MODS `r_corr_w25_sched_attr` <
  `r_corr_w25_sched_switch_reap` < `r_corr_w25_scm_rights` +
  pair-adjacent ROWS after `| audit-w25-sched |` + END `pub mod`
  decl + lane comment); `.gitignore` negations
  `!kernel/logs/corr-w25-sched-switch-reap/**/*.{log,txt}`
  (+ unbraced twins) +
  `!kernel/logs/solo-integration/corr-sched-switch-reap.cmd.txt`.
* Evidence `kernel/logs/corr-w25-sched-switch-reap/` + sidecar
  `kernel/logs/solo-integration/corr-sched-switch-reap.cmd.txt`
  carrying verbatim command tails.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_corr_w25_sched_switch_reap` -- own pins green.
* `cargo test --lib r_audit_sched` --
  defect_sched10_remote_switch_on_caller_cpu +
  defect_sched11_reaper_blocking_in_hardirq flip green via real
  literals; sched12-17 stay armed red; the census/spine/rows
  re-aim class disclosed above.
* `cargo check -p veridian-kernel` -- clean (warnings only,
  pre-existing).
* `bash tools/check-abi-freeze.sh` -- PASS.
* `rustfmt --edition 2021` on the own pin file only (scheduler.rs
  carries pre-existing fmt drift at base -- ambient; the added
  legs mimic the file's own cpu_online multiline shape).
* Marker scan `^(<{7}|>{7}|\|{7})` empty on touched files.
* US-ASCII on every authored file.

PR base `wave1-integration`; the lane does not merge its own PR.
