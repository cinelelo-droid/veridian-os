# External Adversarial Audit — Phase 21 R0.10 Concurrency Contract

**Reviewer:** GLM-5.3 (external, read-only)
**Date:** 2026-09-13
**Repository:** `veridian-os`
**Branch:** `hoplite/parion-f1e092d0`
**Audited HEAD:** `0794e162c7f97fa44d0dc54c1b068ee9d6bf08b0`
**Contract document:** `docs/ring0/R0_10_CONCURRENCY_CONTRACT.md` (574 lines)

---

## Verdict

**HOLD — CORRECTIVE CYCLE**

The concurrency contract (§3–§5) is substantively well-formed: the
ratified partial lock order is acyclic, every §3.4 forbidden edge is
absent, the cross-CPU protocols match source, and the §6 evidence
matrix is honest. However, the R0.10 SMP/concurrency-hardening gate
cannot close while **F-21-2-1** (HIGH) remains unfixed: the r01c2
`-smp 4` composed fixture crashes with a supervisor `#PF` during the
timeout-rollback phase, proving the destination CPU can `switch_to` a
migrated thread whose register state was never saved. The contract
itself is approvable; the **implementation** requires a corrective
cycle before the gate closes.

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
```

Range: `707fd3f4..0794e162` (Phase 21.0 plan through 21.2 final approval).

---

## 1. §3.1 / §3.2 Lock-order verification (R-21.1-3 disposition)

### Method

Every static `Mutex`/lock-like object was identified from the §1 lock
inventory. Blocking and try-lock acquisition sites were traced through:
`cap/space.rs`, `sched/scheduler.rs`, `mm/vmm.rs`, `mm/tlb.rs`,
`arch/x86_64/syscall.rs`, `syscall/mod.rs`, `iommu/mod.rs`,
`iommu/amd_vi.rs`, `vm.rs`, `virtio/handoff.rs`, `cap/cnode.rs`,
`main.rs`. The runtime lock-edge monitor output (E60/E61) was treated
as evidence and cross-checked against lexical sweep results.

### Declared edges verified against source

All 61 declared edges (E1–E61) were confirmed present at the cited
representative sites. Key confirmations:

- **E4** `CAP_SPACE → EDIT`: `destroy_vspace` (`vmm.rs:1157-1158`)
  takes `CAP_SPACE` first (outermost), then `PAGE_TABLE_EDIT_LOCK`.
  Direction is `CAP_SPACE → EDIT`, never reversed.
- **E18** `CORE_QUEUES → THREADS`: 49 sites confirmed; steal scan
  (`scheduler.rs:3756`) uses `THREADS[i].try_lock` (try-only carve-out).
- **E21** `THREADS → CAP_SPACE`: fastpath `try_fastpath_lookup`
  (`syscall.rs:314,585`) uses `try_lock` only — never blocks while
  holding `THREADS[current]`.
- **E26** `EDIT → PMM`: `map_page` and `destroy_vspace` free PMM
  pages while holding `PAGE_TABLE_EDIT_LOCK`.
- **E30** `EDIT → THREADS`: `mark_inactive_threads_stale`
  (`tlb.rs:501-510`) acquires `THREADS` only after `TLB_COORDINATOR`
  release (post-release transitive, §4.1/X3).
- **E45/E46** `VIRTIO_DEVICES → CORE_QUEUES/THREADS`:
  `SYS_VIRTIO_DMA_MAP` (`syscall/mod.rs:4335`) → `current_thread_idx`
  (blocking `CORE_QUEUES`) → `with_tcb_mut` (`THREADS`).
- **E60** `CDT → CNODE_POOL`: `object_referenced` cnode scan
  (`space.rs:5848/5883`) calls `cnode.get` under the CDT guard.
- **E61** `THREADS → CNODE_POOL`: `ipc_deposit_and_commit`
  (`space.rs:3729-3738`) calls `cnode_mut`/`insert` under
  `CAP_SPACE`+`THREADS[peer]`.

### Undeclared edges found beyond E60/E61

**None.** The lexical + source sweep found no additional undeclared
edges in production code paths within the audit scope
(`CORE_QUEUE_COUNT=4`, `MAX_THREADS=256`, `MAX_ONLINE_TLB_CPUS=4`).
E60/E61 (found by the runtime monitor during Phase 21.2) are the only
edges the lexical scan had missed, and they were already added to §3.2.

### R-21.1-3 disposition

**Partially resolved.** The §3.2 table is complete within the audited
scope (host-harness + TCG `-smp` fixture paths). No undeclared edges
remain beyond E60/E61. However, the §3.2 heading claims
"Complete verified edge table" — this completeness is proven only
within the host/TCG scope, not under real multi-AP contention (KVM-gated
under the standing I.3B HOLD). The runtime monitor exercises harness
paths, not all production IRQ/dispatch interleavings.

**Recommendation:** Qualify the §3.2 heading to "Complete within
audited scope" or add a scope note: completeness is host+TCG-proven;
full production-path completeness remains KVM-gated (I.3B HOLD). This
is an honest scoping fix, not a contract defect.

---

## 2. §3.4 Forbidden-edge verification

All eight forbidden-edge classes were verified absent:

| # | Forbidden edge | Verification |
|---|---|---|
| 1 | Blocking `X → CAP_SPACE` (X ≠ none, except X1 try / E57 boot) | Fastpath uses `CAP_SPACE.try_lock()` only (`syscall.rs:314,585`). All 49 blocking `CAP_SPACE.lock()` sites acquire with no production lock held. **Absent.** |
| 2 | `THREADS → EDIT/TLB_COORDINATOR/VMM`; `CORE_QUEUES → CAP_SPACE/EDIT/TLB_COORDINATOR/VMM/PMM/CDT` | `delete_thread` (`scheduler.rs:3063-3267`) drops `THREADS`+`CORE_QUEUES` before VMM unmap/shootdown (X4). `timer_tick` collects `ipc_timeouts` under queue lock, purges after release (`scheduler.rs:2026-2060`). **Absent.** |
| 3 | `TLB_COORDINATOR → *` | Coordinator released before ACK wait and before `mark_inactive_threads_stale` (`tlb.rs:391-398`, X3). **Absent.** |
| 4 | `SERIAL/CONSOLE → *` | No lock acquired while a logging guard is live. **Absent.** |
| 5 | `CLAIMED_RECLAIM → PENDING_RECLAIM`; `DESTROYED_VSPACES → *` | Order is `PENDING → CLAIMED` only (E32). `DESTROYED_VSPACES` is a verified sink. **Absent.** |
| 6 | `THREADS[i] → THREADS[j]` blocking (i≠j) outside X1 try | Only multi-slot holds are X1 (try) and `unblock_thread` same-slot recheck. **Absent.** |
| 7 | New blocking IRQ-taken lock at IF=1 | R-6 mitigations (FMASK, cli-guard, try_lock) in place. Residual risk carried as L-IRQ-1 (d). **Absent in audited scope.** |
| 8 | `EDIT → CAP_SPACE` (holding EDIT across CAP_SPACE acquisition) | `destroy_vspace` takes `CAP_SPACE` first (`vmm.rs:1157`), then `EDIT` (`vmm.rs:1158`). Direction is fixed `CAP_SPACE → EDIT`. **Absent.** |

**No forbidden edges found.**

---

## 3. F-21-2-1 disposition

### Mechanism confirmed in source

The defect is confirmed exactly as described in the contract §4.2.
The execution ordering in `reschedule_current_inner` is:

1. **Line ~1837-1840:** FPU state saved for migration candidate.
2. **Line ~1854-1863:** `begin_remote_migration` creates the migration
   message; `enqueue_remote_ready(message)` publishes it into
   `PUSH_MAILBOXES[target_cpu]` and sends the preemption IPI
   (`scheduler.rs:1023-1048`).
3. **Line ~1994:** `do_switch_inner` sets
   `entry.tcb.switch_out_pending = Some(cpu as u8)` — **after** publish.
4. **`execute_switch` → `switch_to` (line ~3579+):** The actual
   register/context save is deferred to `execute_switch`, which calls
   `clear_last_switched_out` and then accesses the old context.

The destination pickup in `drain_push_mailbox` (`scheduler.rs:1403/1425-1450`)
validates: valid thread ID, valid checksum, source CPU, `Ready` state,
`is_migrating`, matching migration sequence, destination CPU. It does
**not** check `switch_out_pending` or any save-completion gate. It
updates `assigned_cpu`, clears migration fields, and pushes the thread
into the destination ready queue. `pick_next_inner`'s runnable test
(`Ready && !is_migrating`, line 1750-1758) has no save-completion check
either.

### Runtime reproduction

The r01c2 `-smp 4` composed fixture reproduces the crash:
- `kernel/logs/r21-2/r01c2-migration-smp4/logs/r21-2-tcg-smp4.log`:
  ends with `[#PF DEBUG] addr=0x600000002 RIP=0x600000002` — a
  supervisor #PF executing a live `message_id` as an instruction
  pointer (the migrated thread's `switch_ctx.rsp`/`rip` still
  references pre-save state).
- `r21-2-tcg-smp4-rerun.log`: ends with `[#PF DEBUG]
  addr=0x8001001b RIP=0xffffffff806c8080` — a #PF inside `.data` in
  the `THREADS` region during the timeout-rollback phase.

Markers that **PASS**: `legitimate wakeup passed`,
`duplicate wakeup contained`, `BSP to AP3 migration passed`,
`AP3 to BSP migration passed`, `bidirectional contention passed`.

Markers **MISSING** (per `tools/verify-r01c2-log.ps1`):
`timeout rollback passed`, `all SMP ownership tests passed`.

### Severity: HIGH

The destination CPU can `switch_to` a migrated thread whose register
state has not been saved, causing a supervisor `#PF` with a corrupted
RIP. This is a real cross-CPU correctness defect, not a theoretical
race — it reproduces deterministically under TCG `-smp 4`.

### Fix-shape adjudication (review only — not implemented)

Two viable fix directions, as the contract §4.2 notes:

1. **Gate destination pickup on `switch_out_pending`**: Have
   `drain_push_mailbox` defer delivery while `switch_out_pending` is
   set for the migration candidate. The destination CPU re-arms and
   retries on the next IPI/timer. This is the lower-risk change — it
   adds a check to the existing validation chain without reordering
   the publish path.

2. **Publish remote-ready after deferred save completion**: Move
   `enqueue_remote_ready` to the post-save path in `execute_switch`
   (after `clear_last_switched_out` and the context save). This is
   the structurally cleaner fix — the publish cannot precede the save
   by construction — but it reorders the scheduler's commit sequence
   and requires the post-save path to know the migration target.

**Recommendation:** Option 1 (gate on `switch_out_pending`) is
lower-risk and can be applied first; option 2 is the structurally
correct long-term fix. Either resolves the race.

### Disposition: CARRY TO 21.3 — corrective cycle required

F-21-2-1 must be fixed before the R0.10 gate can close. The contract
is honest about carrying it; the implementation is not.

---

## 4. §4 Cross-CPU protocol verification

### 4.1 TLB shootdown (R0.1D) — VERIFIED

`flush_vspace_invalidations_batched` (`tlb.rs:370-423`):
- Publishes request state + target mask under `TLB_COORDINATOR`.
- Acknowledges local CPU.
- Waits for exact target mask + matching request ID.
- **Releases `TLB_COORDINATOR` before** `mark_inactive_threads_stale`
  (which acquires `THREADS`) — X3 confirmed.
- Timeout returns structured error with target + acknowledged masks.

`handle_tlb_shootdown_ipi` (`tlb.rs:425+`):
- Lock-free state reads (Acquire).
- Validates request state, request ID, CPU bit, target mask.
- Local invalidation.
- At most one ACK bit per request (AcqRel).
- **No locks acquired in handler** — confirmed.

**r01d evidence:** `r01d-ack-runtime-smp4` log contains all 7 required
markers including `all TLB acknowledgment tests passed`. Timeout log
contains `timeout prevented unsafe reclamation` + `KERNEL PANIC`
(terminal by contract). Verifier `verify-r01d-log.ps1` passes.

### 4.2 Migration mailbox + PULL_TASK — VERIFIED (with F-21-2-1 caveat)

`drain_push_mailbox` validates: thread ID, checksum, source CPU,
`Ready` state, `is_migrating`, migration sequence, destination CPU.
`handle_pull_task_ipi` (`scheduler.rs:3738-3817`): victim
`CORE_QUEUES` blocking + `THREADS[i].try_lock` steal scan, F-20-1
revalidation (`Ready`, `!is_migrating`, affinity), removes candidate
under queue lock, releases queue before `ensure_fpu_saved`.

**F-21-2-1 caveat:** The mailbox validation does not check
`switch_out_pending` — see §3 above.

**r01c1 evidence:** `r01c1-mpmc-smp4` log contains all MPMC markers
including `runtime saturation passed`.

### 4.3 Timer events — VERIFIED

`timer_tick` / `drain_expired_timer_events` (`scheduler.rs:2036-2041`):
drain timer events under `CORE_QUEUES` lock, mark IPC waiters timed
out, release queue lock, purge IPC queues through `CAP_SPACE` after
release. `CAP_SPACE` is never taken under `CORE_QUEUES` (comment
`scheduler.rs:2026-2060`, C1). Migration rollback runs outside queue
lock. Deferred switch execution after cleanup.

### 4.4 Orphan epoch (`ORPHAN_STATE`) — VERIFIED

`drain_pending_reclaim` (`space.rs:669-700`): snapshots epoch at
revolution start, CAS-clears bit0 only if epoch unchanged. A
mid-revolution setter bumps the epoch, CAS fails, pending bit
survives. `DRAINING` (AtomicBool swap-Acquire) is the single-drainer
gate. `TEST_ORPHAN_MIDREV` test seam (`space.rs:2420`) exercises the
CAS-fail path.

### 4.5 Reclaim drain/claim — VERIFIED

`claim_drain_entry` (`space.rs:2276`): generation-exact revalidate →
move to `CLAIMED_RECLAIM` under `CAP_SPACE`.
`complete_drain_entry` (`space.rs:2316`): re-acquire `CAP_SPACE`,
compare pre/post lifecycle, write back or re-enqueue.
`drain_pending_reclaim_for` (`space.rs:2373`): `DRAINING` flag
exclusion, batch pop from `PENDING_RECLAIM`, per-entry claim→quiesce
(unlocked)→commit cycle. `enqueue_pending_reclaim` dedups against
`PENDING` then `CLAIMED` (E32).

---

## 5. §5 Lifecycle state-machine gaps

### 5.1 Thread state machine — three undocumented transitions

The §5.1 state machine lists `Suspended` and `BlockedOnException` in
the state enumeration but does not document all their transitions:

**F-21-3-1 (LOW):** `Suspended → Ready` via `resume_thread`
(`scheduler.rs:2611-2634`) is not documented. §5.1 mentions
`Suspended` in the state list but only documents `Faulted → Ready`.
`resume_thread` checks `state == Suspended` and sets `state = Ready`.

**F-21-3-2 (LOW):** `BlockedOnException → {Inactive, Ready}` via
`fault_reply_thread` (`scheduler.rs:2923-3001`) is not documented.
§5.1 lists `BlockedOnException` but does not describe its exit
transitions. `fault_reply_thread` accepts `Faulted` or
`BlockedOnException` (line 2948-2949) and transitions to `Inactive`
(action 0: restart policy) or `Ready` (action 1: resume, action 2:
restart-at, action 3: patch context).

**F-21-3-3 (LOW):** `Faulted → Inactive` via `fault_reply_thread`
action 0 (restart policy, `scheduler.rs:2961`) is not documented.
§5.1 documents `Faulted → Ready` but not `Faulted → Inactive`.

### 5.2 Other state machines — no gaps found

- **5.2 IPC wait/delivery:** Sender/receiver blocked states, delivery
  commit atomicity (`ipc_deposit_and_commit`), timeout purge after
  queue release — all match source.
- **5.3 Migration:** `Runnable → MigrationRequested → InTransit →
  QueuedAtDestination → Runnable(dst)` + rollback — matches source.
  F-21-2-1 is the only defect (documented in §4.2).
- **5.4 VSpaceRegistration:** tri-state fail-closed, tombstone order
  — matches source.
- **5.5 Broker device:** `PHASE2_STATE` Once → `PHASE2_BROKER` →
  attach/detach under `CAP_SPACE` — matches source.
- **5.6 Reclaim ranks:** DmaDomain lifecycle (live → deferred →
  claimed → quiesced → committed/quarantined → freed) — matches
  source. `SchedulerManaged` never cap-reclaimed — confirmed.

### 5.3 Destroy races — no gaps found

- `delete_thread` fails closed if `switch_out_pending` or `q.current`
  is set (`scheduler.rs:3063-3267`).
- `destroy_vspace` requires inactive VSpace (affinity == 0, not
  active CR3, tombstone recheck in-hold).
- `reap_exited_thread` runs lock-free, retries on refusal (bounded
  leak, never a wedge).
- vCPU `detach` requires `dying` latch + `Parked` state; cross-CPU
  detach refused/quarantined (`vm.rs:1026-1054`).

---

## 6. §6 Evidence honesty

### (a)/(b) rows — no overstatements found

| Row | Claim | Assessment |
|---|---|---|
| L-ORD-1 (a) | Lock-edge monitor + reversed-order self-test | **Honest.** `l_ord_1_declared_order_holds_across_real_paths` and `l_ord_1_monitor_flags_reversed_order` both PASS. |
| L-ORD-3 (a) | `CAP_SPACE → EDIT → PMM` destroy serialization | **Honest.** `l_ord_3_destroy_serializes_against_concurrent_map` PASS. |
| L-ORD-6 (a) | try-lock carve-outs never block | **Honest.** `l_ord_6_try_lock_never_blocks_while_holding` PASS. Source-gate test `l_ord_6_source_gates_pin_the_carveouts` is a source-pinning test (reads `syscall.rs` via `CARGO_MANIFEST_DIR`); passes in-tree, fails only when copied to a different location. |
| L-ORD-7 (a) | Claim discipline + drainer exclusion | **Honest.** `l_ord_7_claim_discipline_and_drainer_exclusion` PASS. |
| L-ORD-8 (a) | VSpace tombstone order | **Honest.** `l_ord_8_register_destroy_interleave_tri_state` PASS. |
| XCPU-1 (b) | Shootdown ACK completeness | **Honest.** r01d runtime + timeout logs verified; all required markers present. |
| XCPU-2 (a)/(b) | Mailbox identity + rollback | **Honest.** Explicitly notes "r01c2 composed fixture exposes F-21-2-1 — rollback untested at runtime." Does not claim rollback passes. |
| XCPU-3 (a) | Timer drain vs commit | **Honest.** `xcpu_3_deposit_commit_vs_timeout_purge` PASS. |
| XCPU-4 (a) | Orphan epoch CAS | **Honest.** `xcpu_4_orphan_epoch_cas_never_loses_a_setter` PASS. |
| XCPU-6 (a) | Steal vs migration | **Honest.** `xcpu_6_steal_scan_skips_migrating_or_locked_candidates` PASS. |
| LIFE-1 (a)/(b) | TCB ownership exclusivity | **Honest.** Explicitly states "fixture FAILS overall (F-21-2-1, timeout-rollback phase)" while noting individual markers PASS. |
| LIFE-3 (a) | Exit reaper liveness | **Honest.** `life_3_pending_exit_table_is_bounded_and_exact` PASS. |
| PI-1 (a)/(b) | PI donation | **Honest.** pi-selftest `-smp 4` log contains all `[PI]` markers including `bounded chain depth: PASS (stopped at hop 4)`. Notes "live multi-AP contention still (d)." |

### (d) rows — correctly classified, not host-provable

| Row | Claim | Assessment |
|---|---|---|
| L-IRQ-1 (d) | IRQ-taken locks at IF=1 | **Correctly (d).** Requires real IRQ injection under KVM (I.3B HOLD). Not host-provable. |
| XCPU-7 (d) | Multi-AP real contention | **Correctly (d).** TCG proves markers, not contention freedom. KVM required. |

No (d) row is host-provable with the current environment.

---

## 7. Gate execution results

### r01a-host serial suite

Executed from a host-copy at `/tmp/r01a-host-audit` (the workspace
`.cargo/config.toml` forces `build-std`, which conflicts with the
host-harness's standalone `[workspace]`; a clean copy with absolute
path resolution was used).

- **Total:** 1219 tests
- **Passed:** 1167
- **Failed:** 33
- **Ignored:** 19

All 33 failures are **source-pinning tests** that read kernel source
files via `env!("CARGO_MANIFEST_DIR") + "/../../src/..."` — these
paths resolve correctly in-tree but fail from the copy location. Every
failure message is `No such file or directory (os error 2)`. No
runtime/logic failure was found.

All r21_2 lock-order, cross-CPU, and lifecycle tests PASS:
`l_ord_1_*`, `l_ord_3_*`, `l_ord_6_try_lock_*`, `l_ord_7_*`,
`l_ord_8_*`, `life_3_*`, `xcpu_3_*`, `xcpu_4_*`, `xcpu_6_*`.

### r21 TCG fixtures (committed logs)

| Fixture | Log | Result |
|---|---|---|
| boot-smoke-smp2 | `boot-smoke-smp2/logs/r21-2-tcg-smp2.log` | **PASS** — `[SCHED] Scheduler started` |
| r01c1-mpmc-smp4 | `r01c1-mpmc-smp4/logs/r21-2-tcg-smp4.log` | **PASS** — all MPMC markers including `runtime saturation passed` |
| r01d-ack-runtime-smp4 | `r01d-ack-runtime-smp4/logs/r21-2-tcg-smp4.log` | **PASS** — all 7 required markers, no faults |
| r01d-ack-timeout-smp4 | `r01d-ack-timeout-smp4/logs/r21-2-tcg-smp4.log` | **PASS** — `timeout prevented unsafe reclamation` + `KERNEL PANIC` (terminal by contract) |
| pi-selftest-smp4 | `pi-selftest-smp4/logs/r21-2-tcg-smp4.log` | **PASS** — all `[PI]` markers including `bounded chain depth: PASS` |
| r01c2-migration-smp4 | `r01c2-migration-smp4/logs/r21-2-tcg-smp4.log` | **FAIL** — `#PF` at `RIP=0x600000002` (F-21-2-1); 5/7 markers PASS, `timeout rollback` + `all SMP ownership` MISSING |
| r01c2 rerun | `r01c2-migration-smp4/logs/r21-2-tcg-smp4-rerun.log` | **FAIL** — `#PF` at `RIP=0xffffffff806c8080` (F-21-2-1, different crash site) |

### Doctests

The kernel crate (`veridian-kernel`) has no library target (binary
crate only). Doctests are not applicable to the kernel package. The
r01a-host harness is the host gate.

---

## 8. Findings summary

| ID | Severity | Description | Disposition |
|---|---|---|---|
| F-21-2-1 | HIGH (carried) | Remote-ready publication precedes deferred context save; destination CPU `switch_to`s unsaved thread, causing `#PF` | Carry to 21.3; fix required before gate close |
| F-21-3-1 | LOW | §5.1 does not document `Suspended → Ready` via `resume_thread` | Amend §5.1 |
| F-21-3-2 | LOW | §5.1 does not document `BlockedOnException → {Inactive, Ready}` via `fault_reply_thread` | Amend §5.1 |
| F-21-3-3 | LOW | §5.1 does not document `Faulted → Inactive` (restart policy, action 0) | Amend §5.1 |
| R-21.1-3 | — | §3.2 edge table complete within audited scope; no undeclared edges beyond E60/E61. "Complete" claim needs scope qualifier (KVM-gated for full production paths) | Qualify §3.2 heading |

---

## 9. R0.10 gate verdict

**HOLD — CORRECTIVE CYCLE**

The R0.10 concurrency contract is well-formed and honest. The lock
order is acyclic, forbidden edges are absent, cross-CPU protocols match
source, and evidence classifications are truthful. The §3.2 edge table
is complete within the audited scope.

However, the R0.10 SMP/concurrency-hardening gate cannot close because:

1. **F-21-2-1 (HIGH) is unfixed.** The r01c2 `-smp 4` fixture crashes
   with a supervisor `#PF` — the destination CPU picks up a migrated
   thread whose register state was never saved. This is a real
   cross-CPU correctness defect that reproduces deterministically under
   TCG. The contract honestly carries it to 21.3; the implementation
   must be corrected first.

2. **R-21.1-3 completeness claim needs honest scoping.** The §3.2
   "Complete" heading should be qualified to reflect that completeness
   is host+TCG-proven, not KVM-proven.

3. **Three minor lifecycle documentation gaps** (F-21-3-1/2/3) in §5.1
   should be amended to document `Suspended`, `BlockedOnException`, and
   `Faulted → Inactive` transitions.

**Required corrective work before gate close:**
- Fix F-21-2-1 (gate destination pickup on `switch_out_pending`, or
  publish after save completion).
- Re-run r01c2 `-smp 4` fixture to verify the fix (all 7 markers must
  PASS).
- Qualify §3.2 heading scope.
- Amend §5.1 with the three undocumented transitions.

---

*Generated by external adversarial audit (GLM-5.3). Read-only: no
source or contract modifications were made. Only this report file was
created.*
