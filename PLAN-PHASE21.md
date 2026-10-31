# PLAN-PHASE21 — R0.10: SMP/Concurrency Hardening

**Base:** `hoplite/parion-f1e092d0` @ `8491ad9` (Phase 20 closed —
R0.9 CONFORMANT `9c5ef7a`, accepted range `707ba970..1732597d`).
**Gate:** R0.10 — SMP/concurrency hardening (roadmap row: blocker =
stress/ack/lifecycle; prohibited = scaling CPU support beyond the
ratified ≤4-logical-CPU profile).
**Track:** C (Caps/IPC/SMP invariants). With R0.9 closed, R0.10 is the
remaining C gate on the R0.12 (ABI freeze) critical path.

## Why this phase, honestly

Phase 19/20 hardened object lifecycle and IPC under adversarial review,
but always *one lock at a time* or in bounded pairs. The kernel now has
~30 static `Mutex`es plus per-element arrays (`THREADS[256]`,
`CORE_QUEUES[4]`, `BOUND_INTERRUPTS`, `VIRTIO_DEVICES`,
`VM_AUTHORITIES`, the CDT/CNode pools, `ORPHAN_STATE`, the deferred
reclaim queues) and five distinct cross-CPU protocols (TLB shootdown
with ACK, migration mailbox + PULL_TASK IPI, timer events, orphan
work, drain claims). No consolidated lock order exists — edges are
documented piecemeal (`CAP_SPACE → THREADS`, `CAP_SPACE →
PAGE_TABLE_EDIT_LOCK → PMM`, the TLB_COORDINATOR release-before-THREADS
exception). Cycles hiding in unmapped territory are the highest-risk
remaining software class.

**Host-gated boundary (declared up front):** real multi-AP contention
evidence is KVM-gated (I.3B HOLD stands). This phase closes everything
software- or TCG-provable — contract, static order verification, host
interleaving tests, TCG `-smp` fixture markers — and classifies the
remainder VALIDATION-ENVIRONMENT-LIMITATION. It does NOT claim SMP
maturity and does NOT scale CPU support beyond the frozen ≤4 profile.

## Architect rulings

### R-21-1 — contract before audit

R0.10's exit is "stress/ack/lifecycle" evidence against *defined*
invariants. Auditing concurrency without a written order just
re-finds ad-hoc bugs. Step 21.1 writes the contract; step 21.3 audits
the code against it. The contract doc is normative once ratified —
future phases must not add lock edges outside it without amendment.

### R-21-2 — evidence classes

Each invariant is discharged by exactly one of: (a) host-model
interleaving test, (b) TCG `-smp` runtime marker + verify script, (c)
source-level proof argument recorded in the contract, or (d) explicit
VALIDATION-ENVIRONMENT-LIMITATION with the missing environment named.
A row with no evidence class is a gap, not a pass.

### Standing constraints

All Phase-19/20 constraints carry: generation-exact identity,
fail-closed everywhere, no hardware claims, no `cargo fmt --all`,
one sidecar per step, ledger rows per commit, one commit per step.

## Step table

| Step | Task | Depends |
|---|---|---|
| 21.0 | Architect: this plan + roadmap pointer | — |
| 21.1 | `docs/ring0/R0_10_CONCURRENCY_CONTRACT.md`: complete static-lock inventory; every lock-pair edge found in source with held-context; the ratified partial order (extending `CAP_SPACE → THREADS`, `CAP_SPACE → PAGE_TABLE_EDIT_LOCK → PMM`, TLB_COORDINATOR release-before-THREADS exception, PI try_lock discipline); forbidden edges; cross-CPU protocol inventory (shootdown, mailbox/IPI, timer, orphan epoch, drain claims) with the state machine each protects; lifecycle state machines (thread, IPC wait, migration, VSpaceRegistration, broker device, reclaim ranks). Per-invariant evidence-class assignment per R-21-2 | 21.0 |
| 21.2 | Evidence build-out: implement the feasible (a)/(b) rows from the contract — host interleaving tests for declared order violations (e.g. lock-edge monitors under the harness), TCG `-smp 2/4` fixtures where a marker protocol exists or is cheap to add; classify the rest (d) with exact reasons. Includes the known delicate sites: steal-scan/migration interplay, timer drain vs delivery commit, orphan epoch CAS, destroy vs map under EDIT, PI try_lock fallbacks | 21.1 |
| 21.3 | GLM-5.3 adversarial audit: contract vs source — verify every declared edge exists/closed, hunt for undeclared edges, lock-cycle search, ACK-path completeness, lifecycle holes — **done: HOLD — CORRECTIVE CYCLE** (`66b423ce`, `AUDIT-EXTERNAL-PHASE21-2026-09-13.md`): contract approvable (order acyclic, 61 declared edges verified, all 8 forbidden-edge classes absent, all 5 protocols verified, evidence rows honest); implementation fails on **F-21-2-1 HIGH** (remote-ready publish precedes the deferred register save — r01c2 `-smp 4` crashes `#PF RIP=0x600000002`); R-21.1-3 disposed (§3.2 complete within audited scope; heading must be scope-qualified); F-21-3-1/2/3 LOW (§5.1 missing transitions). Accepted range `707fd3f4..0794e162` | 21.2 |
| 21.4a | F-21-2-1: migration publication must happen-after the deferred register save — stage the message at decision time; `switch_to`/`execute_switch` publishes mailbox+IPI only after the outgoing context save is durable (publication IS the release edge). If that ordering is structurally impossible, gate destination pickup on an explicit save-complete flag with a defined re-trigger — STOP-and-report if so | 21.3 |
| 21.4b | Doc corrective: contract §5.1 gains the missing transitions (Suspended→Ready, BlockedOnException→{Inactive,Ready}, Faulted→Inactive); §3.2 heading scope-qualified (complete within audited host+TCG scope; production-path completeness KVM-gated under I.3B) | 21.3 |
| 21.4c | Hygiene: source-pinning tests must not fail on a copied checkout (33 failures in the audit's copy run) — resolve anchors relative to a stamped repo root or skip when the anchor file is absent; a gate that fails on location hides real failures | 21.3 |
| 21.5 | GLM-5.3 re-review of the corrective cycle; r01c2 `-smp 4` must go green — **done: CONFORMANT — R0.10 GATE CLOSES** (`d75a669f`): F-21-2-1 closed by construction (staged migration publishes in `clear_last_switched_out`, strictly post-save, on every entry path; the 4 `enqueue_remote_ready` sites verified — no pre-save publish exists); F-21-4-1 closed (single admission funnel); F-21-3-1/2/3 + R-21.1-3 closed; source-pin resolver sound; fresh r01c2 `-smp 4` re-run all 7 markers, 0 #PF, verifier PASS; r01a-host 1211/0/19. New findings: none. Pre-existing observation recorded out-of-scope: `LAST_SWITCHED_OUT` unguarded for `cpu>=4` on the raw-APIC-without-logical-topology path (21.4a's publish block is correctly guarded; unchanged limitation) | 21.4a–c |
| 21.x | done | **PHASE 21 CLOSED — R0.10 gate discharged at the declared evidence boundary.** Contract ratified (`R0_10_CONCURRENCY_CONTRACT.md` — normative partial lock order, 61 verified edges, 8 forbidden classes absent, 5 cross-CPU protocols, lifecycle machines); adversarial audit cycle converged (HOLD → corrective → CONFORMANT). Validation boundary honestly recorded: TCG markers prove protocol completion, not contention freedom — real multi-AP contention (XCPU-7) and IRQ-at-IF=1 (L-IRQ-1) remain KVM-gated under the I.3B HOLD; ≤4-CPU profile unchanged. Accepted range `707fd3f4..78abe4a4` | — | architect closure |
| 21.x | Closure: R0.10 verdict (CONFORMANT or CONFORMANT-WITH-VALIDATION-LIMITATIONS), docs sync, ledger close, roadmap update | all |

## Carry-over bookkeeping

Unchanged hardware-bound items inherited from Phase 19/20 (not in
scope, tracked): G-19-1 (reclaim thread — ruled R-20-1, impl deferred
to `iommu-program`), G-19-2b (EPT/NPT shootdown), A-18-a/c, F-8. New
items found here become 21.4+ corrective work or named deferrals.

## Ledger

| Step | State | Summary | Sidecar | Verification |
|---|---|---|---|---|
| 21.0 | done | this plan + roadmap sync | — | architect |
| 21.0-fix | done | `THREADS[1024]` → `THREADS[256]` per step-3 review (actual `MAX_THREADS = 256`, `kernel/src/sched/scheduler.rs:24`) | — | reviewer |
| 21.1 | done | `docs/ring0/R0_10_CONCURRENCY_CONTRACT.md` — 27 static mutexes + per-object latch + MPMC queues + atomics inventoried; 59-edge verified table; ratified partial order (CAP_SPACE outermost; fastpath try carve-out; TLB coordinator + delete_thread release exceptions); IRQ-context R-6 rule; cross-CPU + lifecycle state machines; per-invariant R-21-2 evidence classes. No order contradiction found — no stop-report triggered | `kernel/logs/solo-integration/r21-1-concurrency-contract.cmd.txt` | source-verified edge scan (lexical + transitive closure), every edge hand-classified prod/try/feature/test |
| 21.2 | done | Evidence build-out per contract §6. (a) host: armed lock-edge monitor + EDIT serialization + production cfg(test) seams → 11 `r21_2` tests; suite 1200/0/19. Monitor caught a real missing edge — contract amended E60/E61 (CDT→CNODE_POOL, THREADS→CNODE_POOL; CNODE_POOL stays a sink). (b) TCG `-smp`: r01d runtime+timeout PASS (verifier), r01c1 MPMC PASS, PI selftest PASS, `-smp 2` boot smoke PASS. **F-21-2-1 (new defect → 21.3):** r01c2 composed fixture — first-ever full run (init needed `r01c2-runtime`, never enabled before) — crashes in the timeout-rollback phase: remote-ready publish precedes the deferred switch-out save; destination pickup lacks a save-completion gate. Verifier FAIL (honest): timeout-rollback + aggregate markers absent. XCPU-7/L-IRQ-1 stay (d) under I.3B | `kernel/logs/solo-integration/r21-2-concurrency-evidence.cmd.txt` | host `cargo +nightly-2026-09-02 test` 1200/0/19; QEMU-TCG windows-wsl `-cpu max` fixtures + `verify-r01d-log.ps1` PASS (one verdict over runtime+timeout logs), `verify-r01c2-log.ps1` FAIL |
| 21.1+21.2-review | done | Independent step-3 review (this commit): **APPROVED both steps** — nothing trusted from the implementer's own record (`b9bb4791`); every claim re-derived. Two doc-accuracy nits closed in-pass (sidecar said "Match", log records `CompatibleDifference`; contract §1.1 CNODE_POOL cell stale post-E60/E61). Carried OPEN to 21.3: **F-21-2-1** (r01c2 verifier still FAILING) and **R-21.1-3** (edge-table completeness unproven — runtime monitor found edges the lexical scan missed) | `REVIEW.md` | independent re-derivation: host suite re-run 1200/0/19 + 19 doctests (`nightly-2026-09-02`); 7/7 log SHA-256s recomputed = sidecars; markers grepped from committed logs; `verify-r01d-log.ps1` PASS / `verify-r01c2-log.ps1` FAIL reproduced; F-21-2-1 mechanism confirmed at scheduler.rs:1863/1994/3072/3124/3538/1756 + `nm` symbol check |
| 21.4a | done | **F-21-2-1 RESOLVED (publish-after-save).** `reschedule_current_inner` stages the migration message in `CoreQueue.staged_migration` under the source-queue lock; `clear_last_switched_out` publishes (mailbox + IPI) only after the deferred `switch_to` save is durable — keyed on `switch_out_pending == Some(cpu)` → `save_completed` and `m.tcb_id == idx`, under `without_interrupts` (the hook also runs on the IF=1 syscall fastpath). Publication IS the release edge — no destination gate. Cancels: `rollback_timed_out_migration` (tcb+seq scoped), defensive do_switch-None revert; `set_affinity` rejects `is_migrating` before mutation. **F-21-4-1 also fixed (found by instrumented verification):** idle threads were migratable (`affinity_mask=u64::MAX` → steal path admitted them; `do_switch_inner` exempts idx<4 → double `switch_to` of one saved ctx onto one kernel stack); `begin_remote_migration` now rejects `thread_idx < CORE_QUEUE_COUNT`, the single admission funnel | `kernel/logs/solo-integration/r21-4a-migration-publish-after-save.cmd.txt` | host `cargo test` r21_4 5/5 + suite 1205/0/19 (+19 doctests); TCG r01c2 `-smp 4` (`r01c2-smp-migration,r02a1-topology-reconcile` + init `r01c2-runtime`) ALL 7 markers incl. previously-missing `bidirectional contention`/`timeout rollback`, no #PF; `verify-r01c2-log.ps1` PASS; log sha256 `17a9b583…cb4f1a4` |
| 21.4b | done | Doc corrective (LOW findings F-21-3-1/2/3 + R-21.1-3 disposition). §5.1 gains the missing transitions with code anchors: `Suspended → Ready` (`resume_thread` :2678; entry via `suspend_thread` :2617-2644), `Faulted\|BlockedOnException → Inactive` (`fault_reply_thread` action 0, :3011) and `→ Ready` (actions 1-3, :3017/3048/3097). §3.2 heading scope-qualified: "complete within the audited host+TCG surface; production-path completeness remains KVM-gated under I.3B" — per the audit's R-21.1-3 recommendation | `kernel/logs/solo-integration/r21-4b-contract-lifecycle-scope.cmd.txt` | all cited anchors re-read against committed source @ cf52cff4; grep confirms no host test consumes the contract text (doc-comment refs only — order-monitor ranks are registered in code); diff confined to the contract; no `cargo fmt --all` |
| 21.4c | done | Source-pin hygiene (audit §7: 33 env failures from a host copy). New `source_pins` resolver: `R01A_HOST_REPO_ROOT` runtime override > `R01A_HOST_STAMPED_ROOT` build.rs stamp (distinct name — cargo re-exports rustc-env into test env, a shared name would shadow the override) > manifest-relative default. Missing anchor = explicit "wrong invocation root … environment error, not a pin violation" panic naming the override. All 16 kernel-src pin sites converted (abi_gates, r19_reclaim_a1/b1, r19_vspace_b2, r20_c2n1, r21_2, r21_4). Also fixed latent test over-strictness surfaced by verification: `threaded_commit_duplicate_effects_advance_once` expected helpers never to be rejected — production callers (smp.rs:1719/2239) and the pre-R2 authority (5a8a6f96) both treat CAS-loser `WrongState` as benign idempotent-helping fallout; test now accepts `Committed`/`WrongState`, other rejections stay fatal | `kernel/logs/solo-integration/r21-4c-source-pin-hygiene.cmd.txt` | 6 new source_pins unit tests; e2e on compile-able copy — no-env (stamp=copy) PASS, wrong-root FAILs with env-error text, env→real-repo PASS; full suite 1211/0/19 +19 doctests (`RUST_MIN_STACK=32MiB`, neutral cwd — repo build-std leaks otherwise) |
