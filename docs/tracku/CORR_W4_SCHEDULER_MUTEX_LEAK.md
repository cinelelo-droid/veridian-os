# CORR-W4-SCHEDULER-MUTEX-LEAK — close rev/w4-scheduler-mutex-leak's REVISE findings (Track U, corr/w4-scheduler-mutex-leak)

Closes the REVISE verdict of
`docs/reviews/REVIEW_W4_SCHEDULER_MUTEX_LEAK.md` (0c/0M/0m/2n) on
lane `w4-scheduler-mutex-leak` @`fd006434`. Scope: evidence and doc
files only — `docs/tracku/W4_SCHEDULER_MUTEX_LEAK.md`, the impl pin's
doc comments (`kernel/tests/r01a-host/src/r_w4_scheduler_mutex_leak.rs`),
the impl sidecar
(`kernel/logs/solo-integration/w4-scheduler-mutex-leak.cmd.txt`), the
review doc addendum, the TRACK-U ledger, and this lane's own
pin/sidecar. Zero production bytes — `kernel/src/sched/scheduler.rs`
is untouched (the KV-U-1 fix was verified correct at the discipline;
both findings were evidence-narrative accuracy nits).

## F-W4SML-REV-1 (n) — "reachable at IF=1 (a syscall context)" mis-states F-22-12

### Finding (verbatim)

> the doc motivates the `arm_ipc_timeout` wrap as "reachable at IF=1
> (a syscall context)" — F-22-12 proves syscall contexts run IF=0
> (IA32_FMASK + was_enabled-guarded `sti`); the wrap is correct
> inert-today hardening, the stated reachability is false.

### Fix

The motivation was reworded everywhere the claim lived:

- `docs/tracku/W4_SCHEDULER_MUTEX_LEAK.md` §3 item 3 now describes
  `arm_ipc_timeout` as **the last remaining arm-under-`q` site
  outside an IRQ-atomic window**, hardened unconditionally because
  the arm-under-hold-at-IF=1 class demands it. It names the honest
  reachability: every caller is a `syscall/mod.rs` dispatch path,
  and F-22-12 keeps the whole syscall entry→exit window at IF=0
  (IA32_FMASK masks IF; every kernel `sti` is `was_enabled`-guarded)
  — no caller is interruptible today, so the wrap is inert-today
  hardening, nested-safe if a future IF=1 caller ever reaches it.
- The impl pin's doc comments (`r_w4_scheduler_mutex_leak.rs` header
  and `arm_ipc_timeout_hold_is_irq_atomic`'s comment) repeated the
  same "the other IF=1 arm-under-`q` site" wording — both now carry
  the scoped, honest framing.
- The impl sidecar's KV-U-1(c) line (`w4-scheduler-mutex-leak.cmd.txt`)
  repeated it too — corrected in place with a correction note naming
  this lane.

The defect pin `defect_n_w4sml_rev1_if1_reachability_overclaimed`
asserts the overclaimed wording is gone from the lane doc — green.

## F-W4SML-REV-2 (n) — census comment overclaims its file scope

### Finding (verbatim)

> the pin's census comment claims "every lock-held arm site in the
> scheduler"; the counted surface is scheduler.rs only, and
> `sched/mod.rs` holds three more arm-under-lock sites (benign
> self-test sites at 213/249/285).

### Fix

`arm_sites_all_irq_atomic_or_irq_context`'s doc comment in
`r_w4_scheduler_mutex_leak.rs` now names its file scope — "Every
lock-held arm site in scheduler.rs" — and records the residual the
review's kernel-wide census counted but this file's count does not:
`sched/mod.rs`'s three `test_ipc_timeout_stale_event`
`push_timer_event`-under-lock sites (benign on every axis: they run
pre-`start()` under the `SCHEDULER_ACTIVE` gate at scheduler.rs:2232,
and the pushes drain under the same hold). The census numbers
themselves (4 `set_oneshot` / 3 `schedule_next_timer` / 1
`push_timer_event` in scheduler.rs) are unchanged — comment scope
only, pin semantics untouched.

The defect pin `defect_n_w4sml_rev2_census_comment_scope` asserts
the overclaimed wording is gone from the impl pin — green.

## Conventions carried

- Pin `kernel/tests/r01a-host/src/r_corr_w4_scheduler_mutex_leak.rs`
  (4 tests — both findings' fixed shapes re-derived, review-addendum +
  corr-doc + lane-doc status pins, evidence/bookkeeping incl. the
  476→477 census re-aim).
- `pub mod r_corr_w4_scheduler_mutex_leak;` at lib.rs END + sorted
  MODS/ROWS admissions.
- TRACK-U END row (476→477) + impl/rev Evidence cells amended
  ("correction landed via corr-w4-scheduler-mutex-leak").
- Review-doc Corrective addendum; lane-doc Corrective status note.
- Sidecar `kernel/logs/solo-integration/corr-w4-scheduler-mutex-leak.cmd.txt`
  with verbatim gate tails.
- Zero production bytes — evidence/docs/pins only;
  `tools/check-abi-freeze.sh` PASS.
