# External Re-Review — Phase 21 R0.10 Corrective Cycle (C1)

**Reviewer:** GLM-5.3 (external, read-only)
**Date:** 2026-09-14
**Repository:** `veridian-os`
**Branch:** `hoplite/parion-f1e092d0`
**Audited HEAD:** `78abe4a49122a479b5230107521a12330cf0c638` (confirmed; pulled, `0/0` vs origin)
**Prior audit:** `66b423ce` — `AUDIT-EXTERNAL-PHASE21-2026-09-13.md` (HOLD — CORRECTIVE CYCLE)
**Corrective commits:** `cf52cff4` (21.4a), `df05c96a` (21.4b), `78abe4a4` (21.4c)

---

## Verdict

**CONFORMANT**

The R0.10 SMP/concurrency-hardening gate closes. F-21-2-1 (HIGH) is
resolved by construction — the publish-after-save discipline makes it
syntactically impossible for a destination to `switch_to` a migrated
thread whose register save has not completed. F-21-4-1 is resolved by a
single admission funnel. The three LOW contract amendments and the
§3.2 scope qualifier are landed and accurate. The source-pin resolver
is sound: no environment combination silently reads the wrong source.
All gates pass, including a fresh re-run of the r01c2 `-smp 4` fixture
(all 7 markers, no `#PF`, verifier PASS).

---

## Accepted commit range

```
707fd3f4  phase21 21.0: R0.10 plan
bbfed8ec  phase21 21.0: reviewer approval — plan + roadmap sync conformant
9a0b72a0  phase21 21.0: corrective — THREADS table is 256 slots
df9a9268  phase21 21.0: reviewer approval — plan conformant after corrective
87ce176c  phase21 21.1: R0_10_CONCURRENCY_CONTRACT.md — normative lock order
4cbefd81  phase21 21.2: R0.10 evidence build-out; F-21-2-1 migration defect found
b9bb4791  phase21 21.1/21.2: reviewer approval — conformant; F-21-2-1 carried
0794e162  phase21 21.1/21.2: reviewer approval — APPROVED; F-21-2-1 + caveat to 21.3
66b423ce  phase21 21.3: external adversarial audit — R0.10 concurrency contract (HOLD)
44d87e4d  phase21: accept external HOLD (66b423ce) — corrective cycle 21.4
cf52cff4  phase21 21.4a: F-21-2-1 publish-after-save + F-21-4-1 idle-migration guard
df05c96a  phase21 21.4b: contract §5.1 missing lifecycle transitions + §3.2 scope-qualified heading
78abe4a4  phase21 21.4c: source-pin hygiene — anchors resolve via stamped/overridable repo root
```

Range: `707fd3f4..78abe4a4` (Phase 21.0 plan through 21.4c).

---

## 1. F-21-2-1 (HIGH) — CLOSED by construction

### Mechanism of the fix

The implementer chose the structurally cleaner of the two fix shapes
the prior audit adjudicated: **publish-after-save** (Option 2). The
running-thread migration decision no longer publishes; it stages.

1. **Stage (decision time, `reschedule_current_inner` :1901):** the
   migration message is written to `CoreQueue.staged_migration` under
   the source-queue lock. `enqueue_remote_ready` is **not** called
   here. Verified: `reschedule_current_inner`'s body contains
   `staged_migration = Some(message)` and zero occurrences of
   `enqueue_remote_ready`.

2. **Publish (post-save, `clear_last_switched_out` :3610-3634):** the
   mailbox enqueue + preemption IPI run only after the deferred
   `switch_to` save is durable. Publication is gated on
   `save_completed`, which is set **only** when
   `entry.tcb.switch_out_pending == Some(cpu)` is cleared by this cpu
   (:3595-3597) — i.e. the save this cpu owed the outgoing thread has
   completed. The staged slot is then taken from `CORE_QUEUES[cpu]`
   matching `m.tcb_id == idx` (:3617-3618) and published. Publication
   is the release edge; the destination needs no additional gate.

### Post-save on every path

`clear_last_switched_out` is the post-save hook on every entry path
that can follow a `switch_to`:

| Path | Call site | Save relationship |
|---|---|---|
| Resumed threads | `execute_switch` :3794 (immediately after `switch_to` :3792) | save durable before clear runs |
| Fresh threads | entry trampolines `context.rs` :169/:236 (jump target of `switch_to` for a first-run thread) | save (step 1 of `switch_to`) precedes the trampoline |
| Syscall fastpath | `try_fastpath_lookup` `syscall.rs` :278 | runs in a thread whose switch-in save already completed |
| Execute-switch entry | `execute_switch` :3670 (clears the *previous* switch's pending) | prior save long complete |

In every case the outgoing register save (inside `switch_to`) has
completed before `clear_last_switched_out` processes
`LAST_SWITCHED_OUT[cpu]`. The `save_completed` flag is set only in the
`else` branch (`idx != current_idx` — a real switch occurred), never
in the same-thread re-pick branch.

### No path publishes before the save

There are exactly **four** `enqueue_remote_ready` publish sites (plus
one declaration = 5 total, confirmed by grep):

| Site | Path | Why pre-save publication is impossible |
|---|---|---|
| `clear_last_switched_out` :3623 | running-thread migration | gated on `save_completed` (post-save flag clear) |
| `set_affinity` :2769 | affinity migration | migrates only `state == Ready` (non-running) threads — save already done |
| `migrate_thread_core` :2854 | explicit migrate | rejects `state != Ready \|\| active_on_cpu.is_some()` — non-running only |
| `handle_pull_task_ipi` :3899 | steal | candidate is `Ready && !is_migrating` — non-running only |

The **only** path that migrates a *running* thread is
`reschedule_current_inner`, which stages. The three non-running paths
publish immediately because the thread's register save already
completed when it was previously switched out. No path can publish a
migration whose save hasn't completed.

### Cancel paths cannot strand or publish a superseded message

- **`rollback_timed_out_migration` (:1177-1181):** cancels a still-staged
  message scoped to `m.tcb_id == thread_idx && m.sequence == sequence`.
  A stale-sequence or wrong-thread rollback is a no-op. An
  already-published message (slot already taken) is handled by
  destination-side staleness (sequence/`is_migrating` validation),
  unchanged.
- **Defensive `do_switch`-None revert (:1910-1918):** fires only when
  `do_switch_inner` returns `None` (old==new re-pick). A migrating
  thread is `is_migrating`, so `pick_next_inner` cannot re-pick it —
  this revert is purely defensive. It clears the slot and rolls back.
- **`set_affinity` `is_migrating` reject (:2741):** a staged in-flight
  migration is rejected before remove/begin, preventing double
  placement (the thread is not queued anywhere; the begin-failure
  restore would otherwise re-enqueue it while its staged message still
  publishes).

The staging→save→publish sequence is atomic: the caller disables
interrupts before `reschedule_current_inner` and `execute_switch`
runs synchronously in the same call stack. No timer/IPI can intervene
between stage and publish on the same cpu. A staged message is
therefore always either published (after its own save) or cancelled
(scoped to its thread+sequence) — never stranded, never superseded.

### `clear_last_switched_out` lock discipline

The publication acquires `CORE_QUEUES[cpu]` alone, under
`without_interrupts`, with no other scheduler lock held on any call
path. This is a bare acquisition — **no new lock-order edge**. The
`without_interrupts` is required because the hook also runs in the
syscall fastpath where IF may be 1 (an inbound preemption IPI spinning
on `CORE_QUEUES[cpu]` inside `yield_now` while its holder could not
release it).

### Runtime verification

- **Committed log** (`kernel/logs/r21-4a/r01c2-migration-smp4/`): all
  7 markers including the previously-missing `timeout rollback passed`
  and `all SMP ownership tests passed`; no `#PF`;
  `verify-r01c2-log.ps1` → `[R01C2] log verification passed`.
- **Fresh re-run** (this review, QEMU-TCG `-smp 4`, same ESP/OVMF
  artifacts): reproduced `bidirectional contention passed`, `timeout
  rollback passed`, `all SMP ownership tests passed`; **0** `#PF`;
  verifier PASS. The fix is deterministic under TCG.

---

## 2. F-21-4-1 — CLOSED

Idle threads (`idx < CORE_QUEUE_COUNT`) are per-CPU and must not
migrate. The guard lives in `begin_remote_migration` (:1078):
`if thread_idx < CORE_QUEUE_COUNT { return Err(...) }`, placed before
the TCB lock.

**Single admission funnel verified:** `is_migrating = true` is set in
exactly one place — inside `begin_remote_migration` (:1099). All four
migration callers funnel through it:
`reschedule_current_inner` (:1884), `set_affinity` (:2751),
`migrate_thread_core` (:2848), `handle_pull_task_ipi` (:3890). No path
sets `is_migrating` outside this funnel. One guard covers steal,
affinity, direct, and staged paths.

The defect it closes: idle threads carried `affinity_mask = u64::MAX`,
so the PULL_TASK steal path could admit a queued idle while the home
CPU's unconditional `idle_idx` fallback re-picked it — and
`do_switch_inner` exempts `idx < 4` from the migrated check — letting
two CPUs restore one saved `switch_ctx` onto a single kernel stack.

---

## 3. F-21-3-1 / F-21-3-2 / F-21-3-3 (LOW) — CLOSED

Contract §5.1 amended (commit `df05c96a`). All line references verified
against the post-21.4a source:

| Finding | Transition | Contract cite | Source (verified) |
|---|---|---|---|
| F-21-3-1 | `Suspended → Ready` | `resume_thread` :2678 | :2678 `entry.tcb.state = ThreadState::Ready` ✓ |
| F-21-3-1 | `Suspended` entry | `suspend_thread` :2617-2644 | :2617 `match entry.tcb.state` (Ready/BlockedOn*/Faulted/Running → Suspended) ✓ |
| F-21-3-2 | `BlockedOnException → Inactive` | action 0, :3011 | :3011 `entry.tcb.state = ThreadState::Inactive` ✓ |
| F-21-3-2/3 | `Faulted\|BlockedOnException → Ready` | actions 1-3, :3017/3048/3097 | :3017/3048/3097 `state = ThreadState::Ready` ✓ |
| F-21-3-3 | `Faulted → Inactive` | action 0, :3011 | (same as F-21-3-2 action 0) ✓ |

The `fault_reply_thread` gate (`Faulted|BlockedOnException` at :2998)
is also documented. No §5.1 transition remains undocumented.

---

## 4. R-21.1-3 — CLOSED

§3.2 heading qualified (commit `df05c96a`):

> **3.2 Verified edge table — complete within the audited host+TCG
> surface; production-path completeness remains KVM-gated under I.3B**

This honestly scopes the completeness claim: host+TCG-proven, not
KVM-proven. Matches the prior audit's recommendation exactly.

---

## 5. Source-pin resolver (21.4c) — SOUND

### Resolution order

`source_pins::resolve_root` orders anchors:
1. `R01A_HOST_REPO_ROOT` (runtime env, `std::env::var_os`) — highest;
2. `R01A_HOST_STAMPED_ROOT` (build.rs stamp, `option_env!` — compile-time);
3. `CARGO_MANIFEST_DIR/../../..` — in-tree default.

### No env combination silently reads the wrong source

- **Distinct names prevent shadowing.** The stamp
  (`R01A_HOST_STAMPED_ROOT`) and the runtime override
  (`R01A_HOST_REPO_ROOT`) use different names. Cargo re-exports
  `rustc-env` vars into the test process env; a shared name would let
  the stamp shadow the override under `cargo test`. The distinct names
  make the override authoritative at runtime. Verified by
  `resolution_order_runtime_stamp_manifest`: runtime > stamp > default.
- **The stamp is baked at compile time** (`option_env!`), not read at
  runtime. A binary compiled in-tree (stamp = real repo) and then
  copied still verifies against the real repo it was compiled for —
  not the copy. A runtime `R01A_HOST_STAMPED_ROOT` is ignored (the
  code never reads it via `var_os`). The stamp cannot be spoofed at
  runtime.
- **A copied harness with sources** (stamp points at the copy)
  verifies against the copy — that is the build location, not silent.
  To verify against the real repo, set `R01A_HOST_REPO_ROOT`. The
  resolver is deterministic and transparent.
- **Missing anchors error clearly.** `read_anchor_at` returns an
  `AnchorError` ("wrong invocation root ... environment error, not a
  pin violation") — never conflated with a pin violation. Verified by
  `missing_anchor_reports_wrong_invocation_root`.
- **Genuine mismatches still fail.** The resolver faithfully returns
  the content it finds; a pin predicate applied to a corrupted tree
  fails as before. Verified by `genuine_source_mismatch_still_fails`.

### Pin-site conversion

16 sites across `abi_gates.rs`, `r19_reclaim_a1.rs`, `r19_reclaim_b1.rs`,
`r19_vspace_b2.rs`, `r20_c2n1.rs`, `r21_2.rs`, `r21_4.rs` converted from
`concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/...")` to
`source_pins::read_anchor("repo-root-relative")`. Remaining
`CARGO_MANIFEST_DIR` uses are crate-local (virtio tests reading their
own `Cargo.toml`/`src/lib.rs`) — correctly left unconverted.

### Latent test-defect fix (bonus)

`threaded_commit_duplicate_effects_advance_once` treated a CAS-loser
`WrongState` as fatal. Production callers (`smp.rs:1719/2239`) treat
it as the benign idempotent-helping outcome and spin-wait. The test now
tolerates `WrongState` and panics on any other rejection — matching
production. Test-only; no production change.

---

## 6. Sweep of the three diffs — no new defects

### 21.4a (`cf52cff4`)

- `staged_migration` field added to `CoreQueue`; initialized `None`.
- `begin_remote_migration` idle guard precedes the TCB lock — correct
  ordering (reject before any state mutation).
- `rollback_timed_out_migration` cancel is sequence-scoped and runs
  before `push_ready_back_inner` (cancel precedes source restore —
  pinned by `r21_4::f_21_2_1_publish_after_save_source_pins`).
- `clear_last_switched_out` publication: `flag_clear < take < publish`
  (pinned), keyed on `m.tcb_id == idx`. Bounded-mailbox failure path
  calls `rollback_remote_migration` then re-enqueues under a second
  `without_interrupts` — this matches the existing
  `handle_pull_task_ipi` rollback pattern (rollback without the queue
  lock, then re-acquire for re-enqueue). Consistent; not a regression.
- `set_affinity` `is_migrating` reject precedes `remove`/`begin`.
- Contract §4.2 updated to document the publish-after-save resolution
  accurately.

### 21.4b (`df05c96a`)

- Doc-only. §3.2 heading qualified; §5.1 transitions added with
  verified line references. No test consumes the contract text.

### 21.4c (`78abe4a4`)

- `build.rs` probes `kernel/src/sched/scheduler.rs` (a real-checkout
  anchor) before stamping; emits a `cargo::warning` otherwise. Correct
  — the probe only exists in the real tree.
- `source_pins.rs` resolver and 6 self-tests (resolution order, in-tree
  anchors, copied-checkout, missing-anchor, genuine-mismatch). All pass.
- 16 pin-site conversions; no logic change to the consuming tests.

### Pre-existing observation (out of audited scope, not a 21.4 finding)

`LAST_SWITCHED_OUT` is sized `[Option<usize>; CORE_QUEUE_COUNT]` (4).
The pre-existing `clear_last_switched_out` clear logic (:3582-3602)
and `execute_switch` (:3772) index it by `cpu` without a
`cpu < CORE_QUEUE_COUNT` guard; `execute_switch` returns early for
`cpu >= 4` (:3738) but the entry `clear_last_switched_out` (:3670)
runs before that return. The 21.4a publication block is **correctly**
guarded by `cpu < CORE_QUEUE_COUNT` (:3610), so it does not worsen
this. In the audited scope (TCG `-smp 4` with `r02a1-topology-reconcile`,
`cpu` is always 0-3) this is safe. The raw-APIC-ID-without-logical-
topology path (`cpu >= 4`) remains a pre-existing defensive limitation,
unchanged by 21.4 and outside the R0.10 audited surface.

---

## 7. Gate execution results

### r01a-host serial suite (host)

Run from a copied harness outside the repo tree (to escape the
workspace `build-std` config) with `R01A_HOST_REPO_ROOT` pointing at
the real repo and `RUST_MIN_STACK=33554432` (one test,
`l_ord_3_destroy_serializes_against_concurrent_map`, overflows the
Windows default test-thread stack; with 32 MB it passes — environmental,
not a code defect; the 21.4c change to `r21_2.rs` was source-pin
conversion only).

- **Total:** 1230 (1211 passed + 19 ignored)
- **Passed:** 1211
- **Failed:** 0
- **Ignored:** 19

The 33 source-pinning `os error 2` failures from the prior audit are
**resolved** (1167 prior-pass + 33 prior-fail + 11 new tests
[r21_4: 5, source_pins: 6] = 1211). No `os error 2`, no logic failure.

### Targeted gates

| Gate | Result |
|---|---|
| `r21_4` (F-21-2-1 / F-21-4-1 evidence) | **5/5 passed** — state-machine model + source pins |
| `source_pins` (resolver) | **7/7 passed** — order, in-tree, copied, missing, mismatch |
| `abi_gates` | **5/5 passed** — numbering, error twins, contract/dispatch drift, posix exclusion, dma-map order |
| `r21_2` (lock-order, cross-CPU, lifecycle) | **11/11 passed** |
| Doctests (`--doc`) | **19 passed; 0 failed** |

### r01c2 TCG fixture (`-smp 4`)

| Run | Markers | `#PF` | Verifier |
|---|---|---|---|
| Committed log (`r21-4a/`) | 7/7 incl. `timeout rollback`, `all SMP ownership` | 0 | PASS |
| Fresh re-run (this review) | 7/7 (reproduced) | 0 | PASS |

---

## 8. Findings summary

| ID | Severity | Prior disposition | Closure |
|---|---|---|---|
| F-21-2-1 | HIGH | Carry to 21.3 | **CLOSED** — publish-after-save by construction; no path publishes before the deferred save; r01c2 re-run green |
| F-21-4-1 | (new, found in verification) | — | **CLOSED** — `begin_remote_migration` idle guard is the single admission funnel |
| F-21-3-1 | LOW | Amend §5.1 | **CLOSED** — `Suspended → Ready` documented (:2678) |
| F-21-3-2 | LOW | Amend §5.1 | **CLOSED** — `BlockedOnException → {Inactive, Ready}` documented (:3011/3017/3048/3097) |
| F-21-3-3 | LOW | Amend §5.1 | **CLOSED** — `Faulted → Inactive` documented (:3011) |
| R-21.1-3 | — | Qualify §3.2 heading | **CLOSED** — heading scope-qualified (host+TCG; KVM-gated under I.3B) |

**New findings:** None.

---

## 9. R0.10 gate verdict

**CONFORMANT — GATE CLOSES.**

F-21-2-1 is resolved by construction: the running-thread migration
stages its message, and the publish runs in `clear_last_switched_out`
strictly after the deferred `switch_to` save is durable — the post-save
hook on every entry path. No destination gate was needed; publication
is the release edge. The cancel paths are sequence-scoped and cannot
strand or supersede. F-21-4-1's idle guard is the single migration
admission funnel. The contract amendments and scope qualifier are
landed and accurate. The source-pin resolver is sound and resolves the
prior 33 environmental failures without masking genuine mismatches. All
gates pass, including a fresh r01c2 `-smp 4` re-run (all 7 markers, no
`#PF`).

The standing I.3B HOLD (real multi-AP contention / IRQ-at-IF=1 under
KVM) remains out of scope for R0.10, as in the prior audit — TCG proves
markers, not contention freedom.

---

*Generated by external re-review (GLM-5.3). Read-only: no source or
contract modifications were made. Only this report file was created.*
