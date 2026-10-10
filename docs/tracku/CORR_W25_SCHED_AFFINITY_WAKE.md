# CORR-W25-SCHED-AFFINITY-WAKE -- corrective leg closing F-SCHED-12/13/14

Lane `corr-w25-sched-affinity-wake` at `wave1-integration` tip
`284215d31` (the `merge-corr-w25-io-irte` tip; the audit itself
merged earlier as `w25-audit-sched`) healing three of the eight
OPEN findings of the record-only deep static audit
`w25-audit-sched` -- report `docs/tracku/reviews/w25-audit-sched.md`,
verdict `1c/2M/2m/3n`, ledger `### w25-audit-sched findings` in
`docs/tracku/AUDIT_FINDINGS.md`. F-SCHED-10 (remote-Running
suspend), F-SCHED-11 (reaper blocking locks in hardirq
context), F-SCHED-15 (switch cost outside the tail charge),
F-SCHED-16 (contended level skip) and F-SCHED-17 (pi-inheritance
blocking locks) are out of scope: their `defect_sched*` pins
stay armed red for the sibling lanes (corr-w25-sched-switch-reap
is hot on the same scheduler.rs region -- junction conflicts are
the integrator's), and their ledger rows keep
`fix lane pending`. The frozen audit pin's asserts were never
edited -- all three armed defect pins flip green via the real
literals.

## Findings

F-SCHED-12 (M) -- `set_affinity_inner`'s direct-write arm
(kernel/src/sched/scheduler.rs:4244-4256,4353-4379) re-checks
`generation`/`is_migrating` but not the snapshotted `state`,
unlike its sibling Ready arm (:4293). A concurrent resume/start
between the probe and the `assigned_cpu` mutation leaves a live
Ready node on the probed cpu's queue with `assigned_cpu` moved:
`do_switch_inner`'s migrated arm (:2355-2360) demotes it to
idle after `pick_next_inner` already spliced it -- a
permanently lost runnable thread.

F-SCHED-13 (m) -- `sched_ctx.replenish(local_ticks)` on every
Ready re-admission (scheduler.rs:3730,4201,4701 + the demote
arm :2222) reset `remaining` AND `period_start`
(kernel/src/sched/sc.rs:56-68), so `check_replenish`'s period
never elapses for a thread that blocks and wakes: budget/period
degenerates to budget-per-wake (a budget<period IPC ping-pong
runs unboundedly).

F-SCHED-14 (m) -- `resume_thread_inner`,
`start_thread_inner` and `fault_reply_thread_inner`
(scheduler.rs:4198-4202,4700-4704,4918-4919) push onto the
destination cpu's queue with no preemption IPI, where
`unblock_thread_inner_pred`/`enqueue_remote_ready` (:3747-3754,
:1122-1133) kick. A runnable thread strands on a halted remote
core with masked LAPIC until an unrelated IRQ lands.

## Heals

F-SCHED-12: inside the direct-write arm, between the
`is_migrating` re-check and the `assigned_cpu = valid_cpu as u8`
store, the arm now re-validates the snapshotted state --
`entry.tcb.state == state && entry.tcb.assigned_cpu as usize
== current_cpu && !entry.tcb.dying` -- and returns
`Err("thread state changed during affinity write")` on drift.
A racing resume/start between probe and mutation now aborts
the write instead of stranding the live Ready node. The
`generation`/`is_migrating` re-checks and the whole gated Ready
arm are verbatim; the defect pin's own 2,900-byte window parse
finds the state literal.

F-SCHED-13: `SchedContext::replenish` no longer touches
`period_start` -- it only tops up `remaining` (signature kept
for the surviving call sites). `check_replenish` owns the
rollover edge: `period_start = current_tick` only when
`current_tick >= period_start + period`, and returns whether a
rollover ran. Every Ready re-admission now calls
`check_replenish` -- the `unblock_thread_inner_pred` wake arm,
`resume_thread_inner`, `start_thread_inner`, and all three
`fault_reply_thread_inner` action legs (resume /
restart-at / patch-context). A wake inside an open budget
window keeps `remaining`/`period_start`; budget/period
semantics are restored. The demote arm in
`reschedule_current_inner` (:2222) keeps `replenish` verbatim:
a demote that re-queues the incumbent IS a new dispatch
quantum, and the sibling pins (`r_tcb_r1_corr`, `r_tcb_rev1`)
freeze that literal. The two `syscall.rs` fastpath handoffs
(:791,:1115) also keep `replenish`: they hand the runqueue slot
to a newly admitted thread -- a dispatch refill, not a wake
re-admission, and the finding never cited them.

F-SCHED-14: all three enqueue paths now kick publish-then-IPI
like `unblock_thread_inner_pred`: after `push_ready_back_inner`
and `drop(q)`, when the destination `cpu != my_cpu` and
`cpu_online(online_cpus_mask(), cpu)` holds, the arm sends
`send_preemption_ipi(LogicalCpuId::try_new(cpu as u8)...)`.
`resume_thread_inner` kicks before its `Ok(())` tail,
`start_thread_inner` kicks right after the `TCB_ENQUEUE`
trace, and `fault_reply_thread_inner` kicks gated on
`ready_priority.is_some()` (action 0 parks Inactive -- no
enqueue, no kick) before `wake_reply_waiters_of`. A runnable
thread on a halted remote core wakes on the IPI, not at the
next unrelated IRQ.

## Sweep (same miss class)

Every `sched_ctx.replenish(` call in kernel/src was
enumerated; every remote-enqueue path was audited.

| site | verdict |
|------|---------|
| `reschedule_current_inner` demote arm (scheduler.rs:2222) | honest negative -- dispatch-quantum refill, sibling-pinned verbatim |
| `syscall.rs:791` / `:1115` fastpath handoffs | honest negatives -- dispatch refill to a newly admitted thread, not wake re-admission; not cited by the finding |
| unblock / resume / start / fault-reply wake re-admissions | HEALED -- all ride `check_replenish` rollover edge |
| `unblock_thread_inner_pred` / `enqueue_remote_ready` remote enqueue | already kicked (the model the heals follow) |
| resume / start / fault-reply remote enqueue | HEALED -- publish-then-IPI added |
| `suspend_thread` remote arm | out of scope -- F-SCHED-10's own finding, sibling lane |

Honest negatives: the demote arm refills a dispatch quantum (the
incumbent re-queues and picks again -- a new period is correct,
and the sibling tcb pins freeze the literal); the two
`syscall.rs` fastpath handoffs refill for a newly admitted
thread on the runqueue slot -- a dispatch refill the finding
never cited. Neither is a wake re-admission.

## Defect-pin flips (real literals, never edited asserts)

All three findings are CLOSED at the lane head -- the armed
defect pins' own parses now land on the healed literals:

- `r_audit_sched::defect_sched12_affinity_stale_state` --
  baseline RED (the pin's own window found `is_migrating` but
  no `state` literal before the `assigned_cpu` store);
  post-heal GREEN: the window carries
  `entry.tcb.state == state` between the `is_migrating`
  re-check and the store.
- `r_audit_sched::defect_sched13_wake_replenish_resets_period`
  -- baseline RED (`fn replenish`'s window contained
  `period_start`); post-heal GREEN: `replenish` is a pure
  `remaining` top-up and `check_replenish` owns the
  `period_start = current_tick` rollover edge.
- `r_audit_sched::defect_sched14_remote_enqueue_no_kick` --
  baseline RED (none of the three fn_windows carried a kick);
  post-heal GREEN: each window carries `send_preemption_ipi`.

## Ambient reds at the lane tip (not this lane's findings)

- `r_audit_sched::defect_sched10_remote_switch_on_caller_cpu`,
  `defect_sched11_reaper_blocking_in_hardirq`,
  `defect_sched15_switch_cost_outside_tail`,
  `defect_sched16_contended_level_skip`,
  `defect_sched17_pi_blocking_in_irq` -- ARMED for sibling
  lanes; verified still red at head.
- `r_audit_sched::findings_rows_present` -- asserts every
  F-SCHED-10..17 row carries `| pending |`; this lane's three
  assignee-cell updates (pending -> lane) flip it red on the
  12/13/14 rows. Integrator-owned re-aim class.
- `r_audit_sched::lexical_spine_recount` -- the sched/ scope
  census drifts 9,042 -> 9,148 (+106 heal lines).
- `r_audit_sched::census_re_derived_at_pin_point` +
  `r_audit_sched_smp_timer::{census_re_derived_at_pin_point,
  lexical_spine_recount}` -- TRACK-U rows / decls / dir_loc /
  scope-line cells drift by the heal + the every-lane census
  wave (rows 1,249 -> 1,250; decls 1,463 -> 1,464;
  kernel/src dir_loc 175,000 -> 175,106); integrator-owned
  re-aim class.
- `r_audit_sched::defective_sites_verbatim_at_pin` stays GREEN:
  the demote arm's `entry.sched_ctx.replenish(q.local_ticks);`
  (:2222) and every other frozen defected literal are verbatim.

## Records

- corr pin `kernel/tests/r01a-host/src/r_corr_w25_sched_affinity_wake.rs`
  (+ `pub mod r_corr_w25_sched_affinity_wake;` at lib.rs END,
  sorted MODS seat `r_corr_w25_sched` < it <
  `r_corr_w25_sched_attr`, pair-adjacent ROWS after
  `| audit-w25-sched |`) -- healed-shape re-derivations,
  same-class sweeps, literal lane window, append-only review
  addendum, live census cells, armed/expected-red disclosure,
  bookkeeping.
- TRACK-U `| corr-w25-sched-affinity-wake |` END row.
- AUDIT_FINDINGS F-SCHED-12/13/14 assignee cells -> this lane
  (status stays `| OPEN |` for the integrator flip).
- Review addendum `## Corrective addendum
  (corr-w25-sched-affinity-wake)` appended to
  `docs/tracku/reviews/w25-audit-sched.md`.
- `.gitignore` negations for
  `kernel/logs/corr-w25-sched-affinity-wake/` (brace + unbraced
  twins) and the sidecar.
- Evidence `kernel/logs/corr-w25-sched-affinity-wake/`; sidecar
  `kernel/logs/solo-integration/corr-sched-affinity-wake.cmd.txt`
  (verbatim gate tails).

## Census (live at lane tip)

TRACK-U `| ` rows 1,250 | `pub mod ` decls 1,464 |
`fn defect_` sites 1,569 + this pin's own sites (0 -- the
needle is assembled) | `kernel/src` dir_loc 175,106 |
sched/ dir_loc 9,148 | gates: paired suite + `cargo check -p
veridian-kernel` + `bash tools/check-abi-freeze.sh` +
`rustfmt --edition 2021` own pin + US-ASCII -- verbatim tails
in the sidecar.
