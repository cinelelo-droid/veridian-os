# CORR-W25-SCHED-NITS -- corrective leg closing F-SCHED-15/16/17 + F-SAS-REV-1/2

Lane `corr-w25-sched-nits` at `wave1-integration` tip `7926c02b4`
(the fused tip carrying the `corr-w25-sched-switch-reap` and
`corr-w25-sched-affinity-wake` merges -- F-SCHED-10..14 already
MERGED) healing the three remaining OPEN findings of the record-only
deep static audit `w25-audit-sched` -- report
`docs/tracku/reviews/w25-audit-sched.md`, verdict `1c/2M/2m/3n`,
ledger `### w25-audit-sched findings` in
`docs/tracku/AUDIT_FINDINGS.md` -- plus the two rev-audit-sched
records repairs `### rev-audit-sched findings` (F-SAS-REV-1 the
unflippable pin assert, F-SAS-REV-2 the stale ledger site cite),
minted at the `rev-audit-sched` review (PR #847). The frozen audit
pin's asserts were never edited except the single sanctioned
`defect_sched15` re-aim (F-SAS-REV-1, Re-aim-tagged): a pin that can
never flip green is itself the defect. Every other byte of every
frozen pin stays verbatim -- all armed defect pins flip green via
the real literals.

## Findings

F-SCHED-15 (n) -- `LAST_TAIL_US` stored before `execute_switch`
runs (kernel/src/sched/scheduler.rs:2706-2729), so the switch +
`clear_last_switched_out` reap work escapes the tail charge and
lands in the next tick's `elapsed` charged to the NEW incumbent's
budget -- teardown/switch cost mis-attributed.

F-SCHED-16 (n) -- `pick_next_inner`'s `try_lock else break` skips
the remainder of a priority level on contention (transient priority
inversion); `handle_pull_task_ipi`'s steal scan has the same
early-termination shape (scheduler.rs:2126-2130,6523-6554).

F-SCHED-17 (n) -- feature `pi-inheritance` (non-default)
reintroduces blocking `THREADS` acquisitions on hardirq-reachable
paths: `pi_placement_priority` inside `push_ready_back_inner` during
`drain_expired_timer_events`, `pi_move_donation`/`pi_offer_chain`
inside the timer IRQ purge loop (scheduler.rs:1433-1437,2652-2660,
2914,3683-3685 + kernel/src/sched/pi.rs).

F-SAS-REV-1 (n) -- `defect_sched15_switch_cost_outside_tail`
(kernel/tests/r01a-host/src/r_audit_sched.rs) is unflippable by
construction: it derives `exec` strictly inside `body[store..]` then
asserts `store > exec` (unsatisfiable in every code state; the
`.expect` arms panic on every heal shape). The armed pin can never
flip green, so a corrective's defect-flip gate silently dies.

F-SAS-REV-2 (n) -- `| F-SCHED-13 |`'s ledger row cites
`resume (~4201)` as a `sched_ctx.replenish` site; at the pinned
base `ac73c9c31` the `resume_thread_inner` window carries zero
`sched_ctx` call (post-heal it calls `check_replenish`). The
universal claim is falsified by the very arm it cites.

## Heals

F-SCHED-15: the open tail window's start TSC is now published by
`timer_tick` into the new `TAIL_START_TSC[cpu]` slot before
`execute_switch(pending)` runs, and `execute_switch` closes the
window via the new `close_switch_tail(cpu, old_idx)` at the last
IRQ-time point of a switched tick -- immediately before
`switch_to`, and also on the raw-APIC `cpu >= 4` early exit. The
whole span (post-lock tail + reap sweep + FPU flush + TSS/GS/CR3
writes + timer re-arm) lands in `LAST_TAIL_US` and is
`tick_elapsed`-charged to the OUTGOING thread's TCB -- the switch
and reap cost can no longer leak into the next tick's `elapsed`
under the NEW incumbent. The publish/consume pair is a `0`-armed
one-shot: `timer_tick` publishes only on a pending-switch pass and
`close_switch_tail` `swap`s the slot back to `0`, so every non-timer
`execute_switch` entry (purge loop, vec250 yield arm, suspend,
reap-defer drain) is a `TAIL_START_TSC[cpu] == 0` no-op. The
no-switch arm keeps the pre-heal store verbatim (`else if
tail_start_tsc != 0`), and the incumbent budget charge inside
`close_switch_tail` is a `try_lock` -- the F-SCHED-4 non-blocking
discipline, same as the tick's own charge.

F-SCHED-16: both contention scans now retry through a bounded
`PICK_CONTENTION_RETRIES` (8) budget -- `try_lock` +
`core::hint::spin_loop()` + `continue` -- instead of abandoning the
rest of the priority level on first contention. A contended node's
`next` pointer lives inside the locked TCB, so a true
skip-and-advance is impossible; the bounded retry is the honest
shape: transient remote holds resolve inside the budget (remote
holders always release -- bounded spin, never deadlock), and a node
still busy after the bound ends that level's scan exactly as the
pre-heal code did (defer-to-next-pass residual). Still strictly
non-blocking: the budget is a compile-time constant, so no scan can
spin unboundedly inside hardirq.

F-SCHED-17: every PI donation helper now acquires `THREADS` via
`try_lock`, never a blocking `lock` -- `pi_placement_priority`
falls back to the caller's base priority on contention;
`pi_offer_chain`'s donor and peer legs, `pi_release_at`, and
`pi_move_donation` return early on a contended slot. The donation
records are bookkeeping consulted at push/admission time only --
never a correctness input -- so a deferred edge is re-derived by
the next PI event and the chain's own depth cap bounds every leg.
The hardirq-reachable callers (the timer-IRQ purge loop's
`pi_release_donation`, `drain_expired_timer_events`' wake requeue's
`pi_placement_priority`, `unblock_thread_inner_pred`'s
`pi_release_donation`) can never spin on a preempted holder: the
F-SCHED-4 preempted-holder deadlock class is closed on the PI
channel under `pi-inheritance`.

F-SAS-REV-1: `defect_sched15_switch_cost_outside_tail`'s assert
block is re-authored (Re-aim-tagged): the ordering check now locates
the FIRST `execute_switch(pending);` and asserts `exec < store` --
flippable in both directions: red while the store still precedes
the switch, green via the moved store. The function name, doc
comment, and defect wording are byte-verbatim; only the assert
block changed.

F-SAS-REV-2: `| F-SCHED-13 |`'s site cell drops `4201`
(`scheduler.rs:3730,4201,4701,2222` -> `scheduler.rs:3730,4701,2222`).
Row shape `| F-SCHED-13 | m | ... | corr-w25-sched-affinity-wake |
MERGED |` kept. The review-doc prose cite stays verbatim -- the
audit doc is frozen; this addendum is the correction record.

## Honest negatives / sweep

- Same-class sweep: every `THREADS[...]` acquisition inside `pi_`
  helpers and inside the pick/steal contention scans is `try_lock`
  post-heal. The remaining blocking `THREADS.lock()`s sit on
  non-IRQ paths (requeue/migration holds outside the
  hardirq-reachable callers enumerated by the audit -- the same
  scope the F-SCHED-10/11 heal already closed on the reap channel).
- `defective_sites_verbatim_at_pin` stays GREEN: the demote arm's
  `entry.sched_ctx.replenish(q.local_ticks);`, the
  `body[store..].contains("execute_switch(pending);")` verbatim
  (the four later `execute_switch` sites are untouched), and every
  other frozen defected literal re-derive byte-exact.
- `pi_placement_priority` consult a `try_lock` + `unwrap_or(fallback)`
  -- the placement fallback is the caller's base priority, the same
  value the pre-heal missing-TCB arm produced.
- Non-timer `execute_switch` callers see `TAIL_START_TSC == 0` and
  take the zero-cost no-op path; the flag is per-CPU and consumed
  exactly once per publication.

## Defect pins (expected red at fork, green via real literals at head)

- `r_audit_sched::defect_sched15_switch_cost_outside_tail` -- green:
  first `execute_switch(pending);` now precedes first
  `LAST_TAIL_US[cpu].store(tail_us` (post-F-SAS-REV-1 repair).
- `r_audit_sched::defect_sched16_contended_level_skip` -- green: the
  `try_lock else` arm's window now contains `continue` (bounded
  retry) ahead of the residual `break`.
- `r_audit_sched::defect_sched17_pi_blocking_in_irq` -- green:
  `pi_placement_priority`'s window contains `try_lock`.
- `r_rev_audit_sched::defect_n_sasrev1` -- green: the repaired
  function's window drops both defective-site literals.
- `r_rev_audit_sched::defect_n_sasrev2` -- green: the `| F-SCHED-13 |`
  row no longer contains `4201`.

| id | status |
|---|---|
| F-SCHED-15 | CLOSED |
| F-SCHED-16 | CLOSED |
| F-SCHED-17 | CLOSED |
| F-SAS-REV-1 | CLOSED |
| F-SAS-REV-2 | CLOSED |

All five findings are CLOSED at the lane head -- the armed defect
pins flip green via the real literals and both records repairs
land. Ledger `| OPEN |` cells stay for the integrator flip.

## Expected-red disclosures (classes, never hidden)

- `r_rev_audit_sched::audit_defect_pins_flip_and_stay_armed` -- its
  armed-side cells on 15/16/17 (`store < first`, `break`-only arm,
  `.lock()`-only pi window) now flip red on the healed literals; its
  armed-side cells on F-SCHED-12/13/14 stays green (no regression).
- `r_rev_audit_sched::bookkeeping_and_markers` -- the `pending | OPEN`
  wants on F-SCHED-15/16/17 + `fix lane pending` on F-SAS-REV-1/2
  flip red on this lane's assignee cells; integrator-owned re-aim
  class (assignee updates are lane business, status stays OPEN).
- `r_rev_audit_sched::audit_pin_p2m_diff_disclosed_only` /
  `fn_point_census`-class cells on `r_audit_sched.rs` -- the ONE
  sanctioned assert edit drifts frozen-shape cells keyed to that
  function's window; disclosed + Re-aim-tagged at the edit.
- Ambient live-census drift: every-lane +1/+1 (TRACK-U rows
  1,257 -> 1,258; decls 1,471 -> 1,472) + the +140 heal lines on
  sched/kernel-src dir_loc cells.

## Records

- corr pin `kernel/tests/r01a-host/src/r_corr_w25_sched_nits.rs`
  (+ `pub mod r_corr_w25_sched_nits;` at lib.rs END, sorted MODS
  seat `r_corr_w25_sched_attr` < it < `r_corr_w25_sched_switch_reap`,
  pair-adjacent ROWS inside the `| audit-w25-sched |` take(4)
  window) -- healed-shape re-derivations, same-class sweeps,
  literal lane window, append-only review addendum, live census
  cells, armed/expected-red disclosure, bookkeeping, US-ASCII.
- TRACK-U `| corr-w25-sched-nits |` END row.
- AUDIT_FINDINGS F-SCHED-15/16/17 + F-SAS-REV-1/2 assignee cells ->
  this lane (status stays `| OPEN |` for the integrator flip);
  F-SCHED-13 site cell corrected (F-SAS-REV-2).
- Review addendum `## Corrective addendum (corr-w25-sched-nits)`
  appended to `docs/tracku/reviews/w25-audit-sched.md`.
- `.gitignore` negations for `kernel/logs/corr-w25-sched-nits/`
  (brace + unbraced twins) and the sidecar.
- Evidence `kernel/logs/corr-w25-sched-nits/`; sidecar
  `kernel/logs/solo-integration/corr-sched-nits.cmd.txt` (verbatim
  gate tails).
- R0_14 re-aimed cells: sched/ dir_loc 9,242 -> 9,382 (+140 heal
  legs), kernel/src total 175,270 -> 175,410; unsafe{ carried (25 /
  842 -- zero new unsafe legs); asm carried (13 / 171).

## Census (live at lane tip)

TRACK-U `| ` rows 1,258 | `pub mod ` decls 1,472 | `fn defect_`
sites 1,618 + this pin's own sites (0 -- the needle is assembled) |
`kernel/src` dir_loc 175,410 | sched/ dir_loc 9,382 / unsafe 25 /
asm 13 | gates: paired suite + `cargo test --lib audit_sched` +
`cargo test --lib rev_audit_sched` + `cargo check -p
veridian-kernel` + `bash tools/check-abi-freeze.sh` +
`rustfmt --edition 2021` own pin + marker scan + US-ASCII --
verbatim tails in the sidecar.
