# REVIEW.md — Phase 21, step 21.0: R0.10 plan + roadmap sync — REVIEW

**Verdict: APPROVED (step 21.0 only)**

- Reviewer: Devin (reviewer pass — mandatory workflow step 3)
- Date: 2026-09-12
- Branch: `hoplite/parion-f1e092d0`
- Commits under review: `707fd3f4fb7d9e37bb9e6ba35473ad1f449403fd`
  (`phase21 21.0: R0.10 plan — concurrency contract, evidence, audit`)
  plus corrective `9a0b72a0c859897c49f335d220719f61a9f493af`
  (`phase21 21.0: corrective — THREADS table is 256 slots`).
- Scope note: this approval covers the plan/architect step ONLY. Steps
  21.1+ require their own per-step review; no phase-level or R0.10 gate
  claim is made or implied here.
- Review trail: first pass found one factual error (see Findings);
  corrective commit `9a0b72a` applied the fix (docs file, one token +
  ledger row) and this second pass re-verified the full checklist.

## Findings (closed)

1. **R-21.0-1 — `THREADS[1024]` factual error (CLOSED in `9a0b72a`).**
   First-pass review found PLAN-PHASE21.md:15 citing the per-element
   lock array as `THREADS[1024]`. Source of truth: `MAX_THREADS = 256`
   (`kernel/src/sched/scheduler.rs:24`), `THREADS:
   [Mutex<Option<ThreadEntry>>; MAX_THREADS]` (`scheduler.rs:188–189`).
   `MAX_THREADS` was introduced as 256 (`29cb8798`); never 1024.
   Corrected to `THREADS[256]` in `9a0b72a` and re-verified against
   source; a `21.0-fix` ledger row records the correction per the
   plan's own standing constraints.

## Verification performed (independent re-derivation, nothing trusted)

1. **Diff scope** — step 21.0 comprises two docs-only commits:
   `707fd3f4` = `PLAN-PHASE21.md` (new, +79) + `docs/ring0/
   RING0_ROADMAP.md` (+8); `9a0b72a` = `PLAN-PHASE21.md` (+2/−1).
   Zero code/test/verifier mutation. `git status --porcelain` clean at
   verdict time.
2. **Base-chain claims** — plan header base `8491ad9` = `707fd3f4`'s
   parent (`8491ad9f`, Phase-20 closure). `9c5ef7a` resolves and is an
   ancestor. Accepted range `707ba970..1732597d`: `707ba970` is the
   phase20 20.0 plan commit; `git merge-base --is-ancestor 1732597d
   8491ad9f` holds. All accurate.
3. **Roadmap append** — appended Phase-21 block is consistent with the
   preceding "Next candidates" text (R0.10 named, partially host-gated
   on I.3B KVM) and correctly references `PLAN-PHASE21.md`; tail
   placement matches convention.
4. **Plan completeness vs architect spec** — context ("Why this phase,
   honestly"), ordered step table with explicit Depends column
   (21.1 contract → 21.2 evidence → 21.3 adversarial audit → 21.4+
   corrective → closure), testable acceptance rule R-21-2 (each
   invariant discharged by exactly one of (a) host interleaving test,
   (b) TCG `-smp` marker + verify script, (c) source-level proof
   argument, (d) named VALIDATION-ENVIRONMENT-LIMITATION — "a row with
   no evidence class is a gap, not a pass"), test plan via 21.2/21.3/
   21.4, boundaries declared up front.
5. **Boundaries cross-checked against source/roadmap** — no
   SMP-maturity claim; frozen ≤4-logical-CPU profile is real:
   `CORE_QUEUE_COUNT = 4` (`kernel/src/sched/placement.rs:9`),
   `MAX_CPUS = 4` (`smp_bootstrap_model.rs:6`), `R02A1_MAX_CPUS = 4`
   (`smp.rs:460`). I.3B HOLD still recorded in `RING0_ROADMAP.md`
   (§R0.2B-I.3B "HOLD — R2 baseline" ~line 390; ledger row ~line 410).
6. **Factual spot-checks** — every named structure exists in
   `kernel/src`: `THREADS` (now correctly `256`), `CORE_QUEUES[4]`
   (`CORE_QUEUE_COUNT = 4`, exact and correct), `BOUND_INTERRUPTS`,
   `VIRTIO_DEVICES`, `VM_AUTHORITIES`, `ORPHAN_STATE`,
   `PAGE_TABLE_EDIT_LOCK` (`vmm.rs:217`), `TLB_COORDINATOR`
   (`mm/tlb.rs`), `CAP_SPACE`. `static.*Mutex` count = 27 vs claimed
   "~30" — honest approximation. Documented edges cited verified in
   source comments: `CAP_SPACE → THREADS` (`ipc/endpoint.rs:67`),
   `CAP_SPACE → PAGE_TABLE_EDIT_LOCK → PMM` (`mm/vmm.rs:1153`,
   `:1182`), TLB-coordinator release-before-THREADS (`mm/tlb.rs:391`).
   Cross-CPU protocols cited all exist (shootdown, `PULL_TASK`
   mailbox/IPI, timer, orphan epoch, drain claims). The 21.1
   deliverable `docs/ring0/R0_10_CONCURRENCY_CONTRACT.md` does not yet
   exist — correctly a deliverable, not pre-seeded.
7. **Ledger / commit hygiene** — ledger rows present for 21.0 and the
   21.0-fix correction; one commit per change; commit-message
   convention matches the phase-20 plan-step and corrective-cycle
   precedent. Standing Phase-19/20 constraints carried.
8. **Tests** — docs-only step; nothing runnable. Applicable gates are
   the mechanical checks above; all pass.

## Conclusion

Step 21.0 is CONFORMANT: the plan is complete, ordered, testable,
boundary-honest, and now factually correct; the roadmap sync is
accurate. `REVIEW.md` verdict APPROVED and `.claude/APPROVED` updated
with a step-21.0-scoped entry. Implementation may proceed to step 21.1
(concurrency contract).
