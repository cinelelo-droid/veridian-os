# PLAN-PHASE13.md — Continuation: R0.5 teardown-protocol design (resolve the §1.5 gap set), roadmap currency, R0.5 re-review

Planner: architect-of-record (solo continuation) · Base: `d6c3e0d` (`hoplite/parion-f1e092d0`, post-phase-12 architect verdicts)
Status: **RATIFIED by the architect-of-record, 2026-09-08** — implementation delegated to the implementing session per `WORKORDER-PHASE13.md` · Convention: every step lands with its own commit, gate, and evidence artifact; no step starts before its predecessor's exit gate.

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `d6c3e0d` (architect verdict: ADR-0010 RATIFIED-B) | git log; R0_5 §7.2 + ADR-0010 Verdict Record |
| Phase 12 state | 12.1–12.7 all DONE and PUSHED (retype flood classified (a) + cursor fix; R0.5 mapping audit §8 with F-12-1..5; VmExit coverage §8.3 + decode skeleton; capability-rights policy note + teardown composition audit §8.4 with gaps G-B3-1..5; ADR-0010; D3 deferral; closure) | PLAN-PHASE12.md sequencing; phase12-closure sidecar |
| Architect verdicts since | **R0.5: UNRATIFIED — HOLD** (R0_5 §7.2, commit `b342be9`); **ADR-0010: RATIFIED-B** (Verdict Record, commit `d6c3e0d`) | R0_5 §7.2; ADR-0010 tail |
| Gates at base | checks ×3 profiles 0 errors; r01a 944/0/19; platform 1109/0; component 272+453/0; VFS 1186/0(+1 doc-test); shared 2/0; default TCG smoke PASS (free=0 ≈ 4 lines, [REG] chain green) | 12.7-d1-phase12-closure.cmd.txt |
| Toolchain | pinned `nightly-2026-09-02` | rust-toolchain.toml — never change |
| Sandbox | QEMU/TCG ONLY; KVM/VT-x/VT-d host-gated, no waiver. Note: the phase-12 sandbox reported QEMU 10.2.1 (vs 8.2.2 historical) — recorded honestly, keep recording the version in every sidecar | WORKORDER-PHASE7-5-6 landmines; 12.7 record |

**Known-open ledger** (re-verified against `d6c3e0d` on 2026-09-08; none invented):

1. **R0.5 teardown ordering law is inexpressible today** (the HOLD
   verdict, R0_5 §7.2): gaps G-B3-1..5 from the §8.4 audit are
   *unspecified mechanisms*, not missing code —
   - G-B3-1: no per-type ordering hook in `destroy_cspace`'s free pass
     (only untypeds-first exists);
   - G-B3-2: no running-vCPU analogue to the "TCB still inside"
     preflight — a `Vcpu` is not a scheduler `Tcb`; a vCPU-active check
     or stop handshake is undesigned;
   - G-B3-3: the reaper's activity test is a CR3 test; guest EPT/NPT
     roots are referenced by VMCS/VMCB, not CR3 — no "no live vCPU
     references this guest root" gate exists;
   - G-B3-4: hardware teardown asymmetry — `vmclear`/`vmxoff` are
     BSP-global bringup machinery, not per-Vm; SVM has no disable path
     and `EFER.SVME` is never restored (F-12-1) — the per-Vm teardown
     sequence and the SVME policy are undecided;
   - G-B3-5: delegation-scoped ordering — a `GuestMemory` frame minted
     into a sub-component's CSpace outlives the parent `Vm`'s teardown;
     the cross-CSpace ordering semantics are undefined.
   This is THE phase-13 work: resolve all five at **design level** so the
   ordering law becomes expressible; implementation stays post-ratification.
2. **RING0_ROADMAP currency** — the "Próxima fase recomendada" section
   still reads R0.1A-era; the roadmap's status sections end at the
   I.3A-R2 close-out. A doc-only refresh records the post-phase-12
   position (R0.5 as the active gate; I.3B HOLD; phase-11/12 outcomes).
3. **PI default-profile enablement** — DEFERRED (architect verdict
   2026-09-07): awaits owner-side multi-AP contention evidence.
4. **I.3B multi-AP** — HOLD, host-gated.
5. **Host-gated (owner-side, no waiver)**: KVM/multi-AP PI contention;
   I.3B matrix; PS1 twin; multi-AMD-unit flush; multi-AP AUD-055; VT-x
   launch runtime; D1/D2/D3a/D3b storage markers; r01c2
   documented-blocked; smp=1 BspOnly external classification; SVM-side
   runtime verification (F-12-5).

## Principles (carried; not negotiable per step)

1. Evidence-first: kernel-side steps end with a gate run AND a QEMU boot artifact.
2. Fail-closed; no panic on syscall-reachable paths (TLB-1 rule).
3. Least-privilege by default (ADR-0005); no ABI/wire change without a policy note in `shared`.
4. Lock order is law; never hold THREADS/CORE_QUEUES across VMM edits.
5. Never weaken/skip/delete a test. Regressions are added, never loosened.
6. This phase is **design-only** — no `Vm`/`Vcpu`/`GuestMemory` code, no
   new cap types or syscalls; the deliverables are documents precise
   enough that a later implementation phase cannot misread them.

## Track A — R0.5 teardown-protocol design (resolve the HOLD)

**A1 (13.1) — Teardown protocol, part 1: in-CSpace lifecycle mechanics.**
What: amend R0_5 §1.5 and add a new **§9 "Teardown protocol"** section
specifying, with source anchors to the existing machinery it composes
with:
- **G-B3-1 — ordered free pass:** extend the `destroy_cspace` candidates
  model (`cap/space.rs:1492`, untypeds-first precedent) with a per-type
  order vCPU→VM→memory; specify whether ordering is a second pass or a
  typed sort key, and what happens when the order can't be honored in
  one sweep (the reaper-retry precedent).
- **G-B3-2 — vCPU-active stop handshake:** the analogue of the
  "TCB still inside" preflight (`space.rs:1550`) and the sibling-Running
  refusal (`syscall/mod.rs:1062-1090`): specify the vCPU state check
  (parked/stopped vs runnable-on-pCPU), who initiates the stop, the
  bounded wait/fail-closed rule, and the failure surface (refuse teardown
  vs. quarantine — pick one and say why).
- **G-B3-3 — guest-root liveness gate:** the analogue of the reaper's
  CR3 test (`scheduler.rs:3255-3262`): "no live vCPU references this
  EPT/NPT root" — where the liveness is tracked (the Vm's vCPU table per
  §1.1), and when the gate is evaluated (preflight vs. reaper sweep).
- **G-B3-4 — per-Vm hardware teardown + SVME policy:** per-VMCS
  `vmclear` requirement (vs the BSP-global `vmxoff`), and the F-12-1
  decision: whether SVM gains a `svm_disable` path restoring
  `EFER.SVME`, or SVME-set-for-lifetime is ratified with the consequence
  written down (there is no reachable SVM teardown today — the decision
  is policy-level either way).
Design-only: every mechanism named, every state transition drawn, every
failure rule explicit — an implementation phase must be able to code it
without inventing semantics.
Exit gate: §9 committed (doc-only); each G-B3 item cross-referenced to
its resolution; the doc stays UNRATIFIED.

**A2 (13.2) — Teardown protocol, part 2: delegation-scoped ordering (G-B3-5).**
What: the cross-CSpace half of the law — how teardown ordering behaves
when `GuestMemory` (or any Vm-family object) is minted into a
sub-component's CSpace: delegation-scope rules in
`shared/src/r05_vm_policy.rs` updated to cover lifecycle (who may
outlive whom; whether delegated frames pin the parent Vm or get
revoked-in-scope; the CDT-revocation interplay with the ordered pass of
part 1). Consistency check against ADR-0001 (cptr identity/slot reuse)
and ADR-0002 (SharedFrame lifecycle) — cite them.
Exit gate: the delegation-scoped ordering section committed into §9 and
`r05_vm_policy.rs`; doc-only.

## Track B — Documentation hygiene

**B1 (13.3) — RING0_ROADMAP currency refresh.**
What: update `docs/ring0/RING0_ROADMAP.md` — the stale
"Próxima fase recomendada" (still reads R0.1A) and the trailing status
sections get the post-phase-12 position: I.3A-R2 CLOSED (11.5), I.3B
HOLD (host-gated), R0.5 as the active gate with the HOLD verdict and
the named path, phases 9–12 outcomes one-lined. Doc-only; the roadmap's
accreted evidence sections are preserved, not rewritten.
Exit gate: doc diff committed; the roadmap's "next recommended" names
the real next gate.

## Track D — Closure

**D1 (13.4) — Phase-13 closure + R0.5 re-review disposition.**
Threat-model refresh (the §1.5 resolution recorded; R0.5 stays
UNRATIFIED pending the architect's re-verdict); ledger complete;
closing report; host-gated opens re-recorded verbatim. The step ALSO
produces the updated §7.1 disposition line for the teardown item —
"resolution DESIGNED, evidence = §9 + §1.5 amendment" — and hands the
re-verdict to the architect. **The implementer does not mark R0.5
ratified.**
Exit gate: final check set + host suites + default TCG smoke; sidecar
per step.

## Sequencing

```
13.0  plan + workorder (this document)
13.1  A1  DONE — teardown protocol part 1: §9 added to R0_5 +
      §1.5 expressibility amendment. G-B3-1 → §9.3 typed teardown
      rank (ordered multi-pass over the existing candidates vector;
      Untyped→Vcpu→Vm→GuestMemory→residual, root last; static order
      ⇒ one sweep always completes, dynamic conditions preflighted).
      G-B3-2 → §9.4 vCPU park gate (run_state Parked|Entered{cpu} +
      dying latch, CDT-revalidate-then-latch run() entry, holder
      initiates stop via Vcpu::pause, fail-closed refusal with caller
      retry — no wait under CAP_SPACE; forced-exit doorbell named as
      deferred machinery). G-B3-3 → §9.5 sole-carrier rule + liveness
      = park gate at preflight + second-level TLB rule (INVEPT /
      ASID-scoped flush). G-B3-4 → §9.6 per-VMCS vmclear on last_cpu
      iff ever-current (remote via shootdown-doorbell discipline), no
      per-Vm vmxoff, SVME-set-for-lifetime picked + justified +
      consequence written, quarantine-not-panic failure rule.
      G-B3-5 → §9.8 marked stub (part 2). Doc-only, +353 lines.
      Evidence: kernel/logs/solo-integration/13.1-a1-teardown-protocol-part1.cmd.txt
13.2  A2  DONE — teardown protocol part 2: §9.8 delegation-scoped
      ordering (G-B3-5). Decision: delegation never pins — delegated
      caps are CDT children, revoked in-scope at the delegator's
      phase-2 (mint-scope = revocation-scope, post-order children-
      first); object reclamation is last-VALID-reference (the
      validity-aware reference predicate, scoped to Vm-family
      objects); in-flight delegate run()s drain via the §9.4
      revalidation contract (park-gate refusal self-heals on retry);
      ADR-0001 (object_ref/CDT-node identity, never CPtr) and
      ADR-0002 (revoke stops future ops, no unmap — guest-physical
      mappings live in kernel-owned EPT/NPT tables, wholesale reclaim)
      consistency cited. r05_vm_policy.rs lifecycle-rules section
      added (still doc-level, UNRATIFIED). shared check+test 2/0.
      Evidence: kernel/logs/solo-integration/13.2-a2-teardown-protocol-part2.cmd.txt
13.3  B1  DONE — RING0_ROADMAP currency refresh: "Próxima fase
      recomendada" now names R0.5 (the architect's re-verdict is the
      real next gate; §9 design position recorded; I.3B HOLD, PI
      DEFERRED); new "Status tail — Phase-13 currency refresh" table:
      I.3A-R2 CLOSED (11.5), I.3B HOLD host-gated, R0.5 active gate,
      phases 9-12 one-liners from the commit log. Accreted evidence
      sections preserved verbatim. Doc-only.
      Evidence: kernel/logs/solo-integration/13.3-b1-ring0-roadmap-refresh.cmd.txt
13.4  D1  DONE — closure + re-review disposition: R0_5 §7.1 teardown
      row -> RESOLUTION DESIGNED (evidence §9 + §1.5 amendment; merge
      stays post-ratification implementation), §7.2 post-verdict note
      recorded (not a re-verdict); THREAT_MODEL Phase-13 boundaries +
      R0.5 gap update; final check set green (944+1109+272+453+1186+2,
      kernel+init checks 0 errors); default TCG smoke healthy
      (exit=124 expected, free=0=5, [REG] PASS x1, spawn chain green,
      panic=0/FAIL=0); host-gated opens re-recorded verbatim. R0.5
      remains UNRATIFIED — re-verdict handed to the architect.
      Evidence: kernel/logs/solo-integration/13.4-d1-phase13-closure.cmd.txt
13.5  A3  DONE — review amendments R-13-1..3 landed into §9 per the
      architect's re-verdict (R0_5 §7.3, verdict commit 37a5f85) and
      WORKORDER-PHASE13 §4. R-13-1 → §9.4: Entered{cpu,runner} (runner
      = thread index, object identity per ADR-0001) + runner-TCB
      `active_vcpu` set before the latch attempt and cleared on every
      run() return; `delete_thread` refuse-and-undo while set (AUD-055
      discipline) makes mid-run threads undeletable and orphaned-
      `Entered` unreachable; rejected death-test-and-force-park
      recorded; §9.7 failure-table row + lock-order note + §9.8.4
      drain wording updated (guaranteed, not assumed). R-13-2 → §9.3
      rank-2 row + §9.6 scope: the wholesale vcpu_table drop iterates
      entries and runs the per-vCPU §9.6 detach for every occupied
      slot (stale current-VMCS into a reused page = UAF, not leak).
      R-13-3 → §9.5: flush set named = the Vm's accumulated run-CPU
      history mask (broadcast to virtualization-active CPUs recorded
      as the legal simplification); union of current last_cpu rejected
      — last_cpu stays for §9.6 vmclear currency only. §7.1 teardown
      row → "amendments landed, re-verdict pending"; §7.3
      implementer-recorded post-verdict note (not a re-verdict);
      r05_vm_policy.rs in-flight-drain bullet synced (doc-level).
      shared check+test green from neutral CWD (2/0); in-repo cargo
      test hits the documented build-std E0152 landmine — recorded.
      Doc-only; R0.5 stays UNRATIFIED — the re-verdict is the
      architect's.
      Evidence: kernel/logs/solo-integration/13.5-a3-review-amendments.cmd.txt
```

**PHASE 13 CLOSED (implementer side).** All steps landed and pushed:
13.0 7c8b355 / 13.1 34350e5 / 13.2 94fc761 / 13.3 5e7c808 /
13.4 closure commit `e29e0a8`.

**Architect re-verdict (commit `37a5f85`, R0_5 §7.3): UNRATIFIED —
HOLD continues, narrowed.** The five named gaps verified resolved at
design level; three residual specification defects in §9 (R-13-1..3)
require the 13.5 amendment step above before the re-verdict. **13.5
landed the three clauses** — the re-verdict on the twice-amended §9
remains the architect's; R0.5 stays UNRATIFIED.

Order rationale: the phase exists to unblock the R0.5 HOLD; part 1
(kernel-internal lifecycle) precedes part 2 (delegation semantics)
because the delegation rules reference the ordered pass defined in part
1; the roadmap refresh lands after the design so it can cite the
resolution; D closes and hands the re-verdict to the architect.

## Architect decision points (recorded, not decided by this plan)

- **R0.5 re-verdict** — rendered by the architect on the 13.4
  disposition + the §9 design quality.
- **PI default-profile enablement** — stays DEFERRED (host-gated
  multi-AP evidence).
- **I.3B entry** — remains HOLD.

## Forbidden before the corresponding exits

- No `Vm`/`Vcpu`/`GuestMemory` implementation code — R0.5 is UNRATIFIED;
  this phase is design-only.
- No new capability types, syscalls, feature gates, or mint paths.
- No PI code in the default profile (enablement not ratified).
- No ABI/wire change without a `shared` policy note.
- No passthrough or active-IOMMU expansion without the R0.6/R0.7 gates.
- No I.3B start (HOLD, host-gated).
- Toolchain pin and `sha2` `force-soft` never change to clear a gate.
- Never weaken a test; unproducible evidence = STOP-and-report.
- No sandbox substitute for host-gated markers.
- §9 must resolve every G-B3 item — a gap left "implementation will
  decide" without a specified mechanism is a failed step.

## Step protocol (carried; every step, no exceptions)

Design/implement → self-review → fix → re-review until a pass finds
nothing; doc-only steps commit the diff and record "no build/boot
impact" honestly; evidence sidecar
`kernel/logs/solo-integration/<step>-<name>.cmd.txt`; PLAN-PHASE13.md
sequencing ledger updated in the same commit; commit style
`phase13 13.x (TRACK): …`; push each step commit to
`origin hoplite/parion-f1e092d0` as it lands; never touch
`master`/`phase5-reconciled`/`solo-integration` directly.
