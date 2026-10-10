# REV_CORR_AFFINITY_WAKE -- hostile re-verification of the corr-w25-sched-affinity-wake merge

Lane: `rev-corr-affinity-wake` (feat/rev-corr-affinity-wake)
Class: RECORD-ONLY review -- zero kernel/src bytes; every assertion lands on git/text surfaces.
Subject merge: `5dcf9b86f` (PR #838; parents `518bbb28e` integration / `cecdb99d0` lane tip; merge-base `284215d31`) + single-parent integrator heals `2fcdfc209`.
Reviewed at tip `185e6acc2` (29 commits on top of the heals commit, including merges #851 corr-w25-sched-nits, the rev-corr-io-amd / io-irte / sched-switch-reap / ld2-bootinfo merges, rev-audit-sched, corr-w25-ld2-residues).

## VERDICT: SOUND -- 0c/0M/0m/0n

Zero findings minted. Every dispatch claim re-derived and found honest; every
disclosure verified against the merge tree; the union resolved strictly
keep-both with the two disclosed casualties canonicalized by integrator heals.

## What was re-derived (not re-implemented)

### F-SCHED-12 (M) -- affinity direct-write state re-check

`kernel/src/sched/scheduler.rs` direct-write arm, live at tip: after the
`entry.tcb.is_migrating` refusal, the arm evaluates
`let probed_state_held = entry.tcb.state == state && entry.tcb.assigned_cpu as usize == current_cpu && !entry.tcb.dying;`
and returns `Err("thread state changed during affinity write")` when the
snapshot drifted -- strictly before `entry.tcb.assigned_cpu = valid_cpu as u8;`
and the `affinity_mask` write. The probe race the finding minted is closed.

### F-SCHED-13 (m) -- replenish owns top-up only; check_replenish owns rollover

`kernel/src/sched/sc.rs`: `fn replenish` is now a pure
`self.remaining = self.budget` top-up -- `period_start` does not appear in its
body. `fn check_replenish` owns the rollover edge
(`current_tick >= period_start + period` -> `replenish` + `period_start = current_tick`).
Every Ready re-admission rides `check_replenish`: seven
`check_replenish(q.local_ticks)` call sites in scheduler.rs cover unblock,
resume, start, fault-reply x3, and the incumbent-budget consult. Surviving
`.replenish(` callers across kernel/src are exactly the disclosed set:
scheduler.rs demote arm, syscall.rs:791 and :1115 dispatch handoffs,
sc.rs:63 (inside check_replenish itself), and the mod.rs selftest.

### F-SCHED-14 (m) -- publish-then-IPI on all three remote doors

`resume_thread_inner`, `start_thread_inner`, and
`fault_reply_thread_inner` each do `push_ready_back_inner` under the queue
lock, `drop(q)`, then the remote kick
`cpu != my_cpu && veridian_shared::sched_gate::cpu_online(online_cpus_mask(), cpu)` ->
`send_preemption_ipi`. The fault-reply kick is gated on
`ready_priority.is_some()` (kick only when the re-queue happened).

### Armed surfaces flip via real literals

`r_audit_sched` defect_sched10..17 ALL GREEN live -- 12/13/14 assert exactly
the healed literals re-derived above; 15/16/17 were healed by
corr-w25-sched-nits (PR #851, merged after the merge window) and verified
green at review tip, not re-flagged.

## Merge honesty

- **Identity**: two-parent merge, disclosed parents, disclosed merge-base;
  integrator heals is a single-parent commit atop the merge.
- **Union junctions**: exactly the five additive-append surfaces conflicted
  (.gitignore, TRACK-U, AUDIT_FINDINGS, w25-audit-sched.md, lib.rs). Zero
  base-only content lines dropped on any of them; lane-only drops are
  exactly five AUDIT_FINDINGS rows superseded by more-current values
  (F-IO-4/5 `fix lane pending|OPEN` -> sibling `MERGED`; F-SCHED-12/13/14
  `OPEN` -> `MERGED` by this merge). TRACK-U union kept every row:
  merge-base 1,249 + lane-only delta -> 1,252 at merge.
- **Ledger canonicalized**: canonical 8 sched rows F-SCHED-10..17, ALL
  `| MERGED |`, correct assignees (10/11 switch-reap, 12/13/14 this lane,
  15/16/17 sched-nits), zero duplicates at tip. The transient dupes the
  naive union produced were deduped by the integrator heals and the sched-nits
  merge as disclosed.
- **Review doc addenda**: all three `## Corrective addendum (...)` sections
  present with `| id | status | closure |` headers; the affinity-wake header
  the union ate was restored by `2fcdfc209`.
- **Heals-commit footprint**: touches exactly the six disclosed files
  (AUDIT_FINDINGS, w25-audit-sched.md, r_audit_sched, r_audit_sched_smp_timer,
  r_corr_w25_sched_affinity_wake, r_corr_w25_sched_switch_reap); every touched
  pin carries the `Re-aim (merge-corr-w25-sched-affinity-wake)` tag.
- **R0_14 cells live-true**: sched/ `**9,382**`, total `**175,459**`, unsafe
  `**842**`; the `merge-corr-w25-sched-affinity-wake` chain entries are
  present (9,136 -> 9,242; 175,164 -> 175,270; 835 -> 838 -- the -4 unsafe
  drift is already ledgered F-SSR-REV-2, MERGED upstream).
- **Marker scan**: zero `<<<<<<<` / `=======` / `>>>>>>>` / `|||||||` lines
  authored across the merge diff, the heals diff, and the reviewed doc
  surfaces at tip.
- **Census at merge exact**: rows 1,252 / decls 1,466 / kernel/src dir_loc
  175,270 / sched 9,242 / `fn defect_` sites 1,569 / unsafe 842 -- all
  re-measured against the merge tree.

## Ambient reds attributed (not reported as new)

- `r_corr_w25_sched::corr_rev2_mods_rows_sorted_admit` -- r_w25_sched_affinity
  seat ambient.
- `r_corr_w25_sched_attr::corr_scope_declared_surfaces` -- merge-base sha
  drift.
- `r_rev_w4_scheduler_mutex_leak::discipline_not_timing_fudge` -- IRQ-atomic
  window count drift.
- `r_sched_audit1` f_sch_1_1/1_2/1_3 "moved" asserts.
- `r_w25_sched` scope_zero_frozen_bytes + stage_span_reaimed.
- `r_audit_merge38` defect_m_am38_2.
- Pin-point census classes in sibling r_audit_* pins.
- Pre-existing markers in docs/tracku/reviews/w25-fchmodat2.md:152-158.

## Records produced by this lane

- `kernel/tests/r01a-host/src/r_rev_corr_affinity_wake.rs` -- 18 tests:
  merge identity + window; F-SCHED-12/13/14 re-derivations; heals reached
  the merge byte-intact; union junctions byte-honest; ledger canonical;
  addenda headers; disclosed integrator edits; R0_14 live cells; census at
  merge exact; markers clean; corr lane records present; TRACK-U END
  chronology; live census; records-only window; bookkeeping + US-ASCII;
  abi-freeze gate observed.
- `docs/tracku/REV_CORR_AFFINITY_WAKE.md` (this file).
- TRACK-U +1 END row `| rev-corr-affinity-wake |`.
- lib.rs x3 admits: sorted MODS seat `r_rev_cnode_gates_d1` < it <
  `r_rev_corr_cap_lifecycle_rev`; ROWS `| rev-corr-affinity-wake |`
  pair-adjacent after `| corr-w25-sched-affinity-wake |`; `pub mod` at END
  with the lane comment + successor_admits hatch.
- `.gitignore` negations for `kernel/logs/rev-corr-affinity-wake/` (+unbraced
  twins) and the sidecar.
- Sidecar `kernel/logs/solo-integration/rev-corr-affinity-wake.cmd.txt`;
  evidence under `kernel/logs/rev-corr-affinity-wake/`.

AUDIT_FINDINGS.md untouched: zero findings, no section authored.
