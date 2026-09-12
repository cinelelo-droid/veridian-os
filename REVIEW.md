# REVIEW.md — Phase 21, step 21.0: R0.10 plan + roadmap sync — REVIEW

**Verdict: APPROVED (step 21.0 only)**

- Reviewer: Devin (reviewer pass — mandatory workflow step 3)
- Date: 2026-09-12 (UTC)
- Branch: `hoplite/parion-f1e092d0`
- Commit under review: `707fd3f4fb7d9e37bb9e6ba35473ad1f449403fd`
  (`phase21 21.0: R0.10 plan — concurrency contract, evidence, audit`)
- Base claimed by plan: `8491ad9f` (Phase-20 closure) — verified = HEAD~.
- Scope note: this approval covers the plan/architect step ONLY. Steps
  21.1+ require their own per-step review; no phase-level or R0.10 gate
  claim is made or implied here.
- Prior root `REVIEW.md` (WS4 integration-gate approval, 2026-08-11)
  archived to `REVIEW-WS4.md` per the `REVIEW-I3B.md` precedent; content
  unchanged, also retrievable from git history.

---

## Verification performed (independent re-derivation, nothing trusted)

1. **Diff scope** — `git show --stat 707fd3f4`: exactly 2 files,
   `PLAN-PHASE21.md` (new, +79) and `docs/ring0/RING0_ROADMAP.md` (+8).
   Docs-only; zero code, zero test/verifier/runner mutation. `git status
   --porcelain` at review time: clean.
2. **One commit per step / ledger** — single commit for 21.0; ledger row
   `21.0 | done | this plan + roadmap sync | — | architect`. No-sidecar
   convention matches Phase-20 precedent (step 20.0, commit `707ba970`,
   identical shape).
3. **Base-chain claims** — `8491ad9f` is the Phase-20 closure commit and
   HEAD~. `9c5ef7a` (R0.9 CONFORMANT record) resolves and is an ancestor.
   Claimed accepted range `707ba970..1732597d`: `707ba970` = phase20 20.0
   plan commit; `1732597d` (Phase 20.8 NF-C1-1) is an ancestor of
   `8491ad9f`. All accurate.
4. **Roadmap pointer** — appended Phase-21 block is consistent with the
   preceding "Next candidates" text (R0.10 named, partially host-gated on
   I.3B KVM) and references `PLAN-PHASE21.md` correctly. Placement at the
   roadmap tail is the established convention.
5. **Plan completeness vs architect spec** — context ("Why this phase,
   honestly"), ordered step table with explicit Depends column
   (21.0→21.1→21.2→21.3→21.4+→21.x), testable acceptance rule
   (R-21-2: every invariant discharged by exactly one of host interleaving
   test / TCG marker+verify / source-level proof / explicit
   VALIDATION-ENVIRONMENT-LIMITATION — "a row with no evidence class is a
   gap, not a pass"), and a test plan (21.2 evidence build-out, 21.3
   adversarial audit, 21.4 mutation-sensitive corrective cycle).
6. **Factual spot-checks** — "~30 static `Mutex`es": actual count in
   `kernel/src` is 27 (honest approximation). Every named structure
   exists in source: `THREADS`, `CORE_QUEUES`, `BOUND_INTERRUPTS`,
   `VIRTIO_DEVICES`, `VM_AUTHORITIES`, `ORPHAN_STATE`,
   `PAGE_TABLE_EDIT_LOCK`, `TLB_COORDINATOR`, `CAP_SPACE`. The 21.1
   target `docs/ring0/R0_10_CONCURRENCY_CONTRACT.md` does not yet exist
   (correctly a deliverable, not pre-seeded).
7. **Boundaries / forbidden** — host-gated boundary declared up front;
   explicit "does NOT claim SMP maturity" and "does NOT scale CPU support
   beyond the frozen ≤4 profile". I.3B HOLD confirmed still standing in
   roadmap (line ~410). Phase-19/20 standing constraints carried
   (generation-exact identity, fail-closed, no `cargo fmt --all`,
   sidecars, ledger rows, one commit per step). Carry-over items tracked:
   G-19-1, G-19-2b, A-18-a/c, F-8.
8. **Tests/lint** — docs-only step; nothing runnable. The applicable
   gates are the mechanical checks above; all pass.

## Observations (non-blocking)

- **O1 — `.claude/APPROVED` lifecycle.** The planner convention
  (`rm -f .claude/APPROVED` at planning start) was not executed for
  Phase 21; the file has evolved into a cumulative approvals record with
  provenance notes (Phase 4 + Phase 6 entries). This review appends a
  step-scoped entry rather than truncating history. If the strict
  sentinel semantics are wanted back, the next plan step should remove
  the file first and record removals explicitly.
- **O2 — plan-level granularity.** Per-file/exact-change specs are
  deferred to the 21.1 contract, which is correct for a phase-level
  plan; implementer steps 21.1+ must carry their own sidecars and
  ledger rows per standing constraints.
- **O3 — external auditor named.** Step 21.3 pre-names GLM-5.3 as the
  adversarial auditor, consistent with Phase-19/20 external review
  practice (`REVIEW-EXTERNAL-PHASE20-C1F-2026-09-12.md` et al.).

## Conclusion

Step 21.0 is CONFORMANT: the plan is complete, ordered, testable,
boundary-honest, and the roadmap sync is accurate. `REVIEW.md` verdict
APPROVED and `.claude/APPROVED` updated with a step-21.0-scoped entry.
Implementation may proceed to step 21.1 (concurrency contract).
