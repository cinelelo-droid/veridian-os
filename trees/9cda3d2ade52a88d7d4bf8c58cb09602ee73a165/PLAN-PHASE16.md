# PLAN-PHASE16.md — R0.6 design: resolve DQ-1..5 into the IOMMU/DMA-domain design document

**Status:** DRAFT for execution (architect-authored, 2026-09-09).
**Predecessor:** Phase 15 (R0.6 readiness audit — landed `0d49717`,
`360533a`, `41497de`, `827758d`; coordinator reconciliation verdict:
**CONFORMANT**, verified 2026-09-09 — every gate disposition spot-checked
against source, zero `kernel/src` changes, no ABI surface touched).
**Governing documents:** `docs/ring0/R0_6_AMDV_I_AUDIT.md` (the named
`F-15-x` gap list and the DQ-1..5 question set with evidence),
`shared/src/r06_iommu_policy.rs` (UNRATIFIED vocabulary skeleton),
`docs/ring0/IOMMU_STATE.md` (audited nine-gate dispositions),
`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` §9 (RATIFIED-AMENDED
teardown protocol — every new kernel object family must compose with
it), `docs/ring0/THREAT_MODEL.md` (DMA attack-surface section), and
ADR-0001 (object identity), ADR-0002 (revocation boundary), ADR-0005
(least privilege), ADR-0010 (reply word parity).

**This is a design-only phase — no code, no new syscalls, no capability
types, no rights bits land.** R0.6's exit gate remains "maps, faults,
recovery"; Phase 16 produces the design document that answers DQ-1..5
precisely enough that a later implementation phase cannot invent
semantics. The architect's verdict on the design is a *separate* step
that follows this phase — the implementer never ratifies.

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `827758d` (`hoplite/parion-f1e092d0`, Phase 15.4 closure) | git log |
| Phase 15 state | 15.1–15.4 DONE and PUSHED; audit doc with nine audited gate dispositions, `F-15-1..12`, DQ-1..5; policy skeleton + threat-model section; IOMMU_STATE + roadmap refreshed | `R0_6_AMDV_I_AUDIT.md`; sidecars `15.1`–`15.4` |
| Coordinator verdict | **CONFORMANT** — anchors spot-checked (`mod.rs:653-684`, `:867-888`, `:162`, `:275-307`; `fault.rs:1-32`; `amd_encoding.rs:201-204`; `domain.rs:27-32`,`:63-71`; `capability.rs:147-156`; `Cargo.toml:88-95`); DQs genuinely unresolved; policy file doc-only UNRATIFIED | this plan |
| Gates at base | `cargo check -p veridian-kernel --features iommu` / `iommu-program` / default: 0 errors; `veridian-shared` clean; r01a host 980/0/19 + 19 doctests (neutral CWD, serial) | 15.x sidecars |
| Toolchain | pinned `nightly-2026-09-02` — never change | rust-toolchain.toml |
| Sandbox | QEMU/TCG only; KVM/VT-x/VT-d/AMD-Vi host-gated, no waiver | carried |

**The named work** — the design questions Phase 15 extracted (audit doc §5)
and the design-level subset of the gap list they map to:

- **DQ-1** — DMA capability mediation → closes (design-level) `F-15-1`,
  `F-15-6`.
- **DQ-2** — domain lifecycle inside R0.5 §9 → closes (design-level)
  `F-15-4`, `F-15-5`, and the lifecycle half of `F-15-10`.
- **DQ-3** — fault/recovery contract → closes (design-level) `F-15-8`,
  `F-15-11`, and the quarantine-policy half of `F-15-10`.
- **DQ-4** — interrupt-remapping boundary → closes (design-level)
  `F-15-9`; must also fix the `F-15-7` invalidation-scope position.
- **DQ-5** — Track-A prerequisites → closes (design-level) `F-15-3`
  (assignment-context teardown contract) and names what `F-15-2`
  (AMD per-device DTE) and `F-15-12` (hardware evidence) require before
  any implementation phase may run.
- `F-15-2`, `F-15-12` themselves are **implementation/hardware** gaps —
  this phase only specifies the contracts they must satisfy; it does not
  and cannot close them.

## Principles (carried; not negotiable per step)

1. Design-only: deliverables are documents; zero `kernel/src` changes,
   zero new constants/types/syscalls in `shared` (the r06 policy note may
   be *edited* to match picked answers — it stays UNRATIFIED).
2. Every resolution picks an option and records the rejected alternatives
   with reasons — the Phase-13 "pick one and say why" discipline. An item
   left "implementation will decide" without a specified mechanism is a
   failed step.
3. Composition, not contradiction: resolutions must compose with the
   RATIFIED-AMENDED R0.5 §9 (rank, park-gate analogue, quarantine,
   delegation-scoped ordering) and cite ADR-0001/0002/0005/0010 where
   they apply.
4. Fail-closed defaults everywhere a hardware or lifecycle failure can
   occur; quarantine over reclaim on hardware teardown failure (the
   F-14-A lesson, generalized).
5. Named design decisions get identifiers (`A16-D-x`) for anything
   ABI-facing, matching the Phase-14 convention.
6. Host-gated items stay host-gated; the design must name the evidence a
   future implementation phase must produce — it cannot launder sandbox
   compilation into hardware claims.
7. Never weaken/skip/delete a test; lock order is law; toolchain pin and
   `sha2 force-soft` never change.

## Track A — Design resolution

**A1 (16.1) — Object model + lifecycle: resolve DQ-1 and DQ-2.**

Create `docs/ring0/R0_6_IOMMU_DESIGN.md` (UNRATIFIED; carry a §-style
verdict-record stub the architect will fill). Resolve:

- **DQ-1 — DMA capability mediation.** Pick among the audit's four
  options (broker-only authority; new `DmaDomain` cap family;
  `Frame`-backed domain; `VirtioDevice` reuse) — or a justified hybrid.
  The resolution must specify: the object identity model (`object_ref`/
  CDT node per ADR-0001, never CPtr); the rights mask using only the
  existing `READ|WRITE|GRANT|REVOKE` vocabulary with the `EXECUTE`
  rejection analogue; how backing `Frame` caps authorize a mapping (the
  "caller may only map memory it owns" rule); the authority-grant gate
  for domain creation (the R0.5 `SYS_VM_CREATE` precedent); and — if a
  new `CapType` or syscall is proposed — the proposal is written as
  **PROPOSED, pending ratification**, with numbers left unallocated.
- **DQ-2 — domain lifecycle inside §9.** Specify the DMA-domain teardown
  contract as a §9-composition section: where `DmaDomain` sits in the
  typed teardown rank (new rank, `Vm`-internal sub-object, or separate
  destroy model — pick and justify); the quiescence gate that replaces
  the §9.4 park latch (in-flight DMA is bus state, not a latchable vCPU
  state — specify the "device stopped from issuing + IOTLB flushed +
  drain proven" gate, who enforces it, and the bounded/fail-closed
  refusal semantics); the §9.6-analogue hardware-teardown ordering
  (context/DTE teardown before memory reclaim; failure → quarantine,
  never silent free); and delegation-scoped ordering per §9.8 (delegated
  domain caps die in-scope).
- Closes at design level: `F-15-1`, `F-15-3` (the re-assignment context-
  teardown rule), `F-15-4`, `F-15-5`, `F-15-6`, lifecycle half of
  `F-15-10`.

Exit gate: design-doc sections committed; every DQ item cross-referenced
to its resolution; every resolution names the `F-15-x` it closes; doc
stays UNRATIFIED; doc-only commit + sidecar + ledger row.

**A2 (16.2) — Fault/recovery + interrupt-remapping boundary: resolve DQ-3 and DQ-4.**

- **DQ-3 — fault/recovery contract.** Pick the fail-closed default among
  the audit's options (domain-kill + device quarantine recommended shape,
  but the pick is the design's to justify). Specify: who observes a fault
  (event-log drain / register poll / interrupt — pick); what a fault does
  to the domain and the device (state transitions drawn); the fault-storm
  budget (no unbounded logging; no masked first-fault); owner
  notification semantics (Ring-3 delivery vs. recorded-for-poll — and
  whether notification can ever grant authority: it cannot); the
  ack/clear ordering for fault registers; and the recovery path
  (synchronous halt vs. asynchronous notify; what state a recovered or
  quarantined domain can return from — if any).
- **DQ-4 — interrupt-remapping boundary.** Pick the position: is IR a
  hard precondition for any device assignment (default-deny) or is
  DMA-translation-only ratified with the bypass consequence written down?
  Specify what the VirtIO MSI/MSI-X path must assume meanwhile, and what
  `program_blocked_unit` equivalents would have to program (ECAP/IVInfo
  capability checks, IR table allocation — design-level only).
- Also resolve the `F-15-7` scope position: per-domain (or per-IOVA)
  IOTLB invalidation as a design requirement, or global-flush ratified
  with its cost/correctness consequence written down.
- Closes at design level: `F-15-8`, `F-15-9`, `F-15-11`, `F-15-7`,
  quarantine-policy half of `F-15-10`.

Exit gate: same as A1 — sections committed, gaps cross-referenced,
UNRATIFIED, doc-only.

**A3 (16.3) — Track-A prerequisites + consistency pass: resolve DQ-5.**

- **DQ-5 — Track-A prerequisites.** Specify the contract a device must
  satisfy before assignment: firmware coverage (exactly-one-IOMMU-unit
  via `resolve_protection::Covered`), BDF identity, ACS/peer-to-peer/
  downstream-port isolation-group evaluation (which `pci_enumeration`/
  `pci_extended_capabilities` facts exist today and which predicates are
  required-new), and the broker-authority half (`DeviceBroker` lifecycle
  vs. `DmaDomainAuthority` — pick who owns the may-be-assigned decision).
  This is the "A+D antes de passthrough" gate made concrete: name what
  Track A must still land before any R0.6 implementation phase.
- **Consistency pass.** Sync `shared/src/r06_iommu_policy.rs` to the
  picked answers (still UNRATIFIED, still doc-only — no constants, no
  types). Cite ADR-0001/0002/0005/0010 where the resolutions bind them.
  Update `THREAT_MODEL.md` rows only if the design changes a boundary —
  record "no change" honestly if it doesn't. Name the evidence
  requirements that keep `F-15-2` and `F-15-12` host/implementation-gated.
- Named decisions: allocate `A16-D-x` identifiers for every ABI-facing
  resolution.

Exit gate: design doc complete (all five DQs resolved or explicitly
deferred-with-mechanism); policy note synced; doc-only.

## Track D — Closure

**D1 (16.4) — Phase-16 closure + architect hand-off.**

- `IOMMU_STATE.md`: per-gate rows annotated with "design resolution
  drafted — `R0_6_IOMMU_DESIGN.md` §X" where applicable; audited
  dispositions are NOT rewritten (implementation has not happened);
  `F-15-x` list gains a "design disposition" column or per-item pointer.
- `RING0_ROADMAP.md`: R0.6 row → "design drafted, architect verdict
  pending"; next-phase paragraph names the architect's R0.6 design
  verdict as the real next gate; passthrough/assignment prohibitions
  re-recorded verbatim.
- `R0_6_AMDV_I_AUDIT.md`: each DQ gains a one-line resolution pointer to
  the design doc section.
- Ledger complete; final verification (`cargo check` set per the base
  ledger — doc-only steps still run the compile gate honestly);
  host-gated opens re-recorded verbatim; closing report names exactly
  which `F-15-x` are design-closed vs. implementation/host-gated.
- **The implementer does not ratify.** The re-verdict is the architect's.

## Sequencing

```
16.0  plan + workorder (this document)
16.1  A1  object model + lifecycle (DQ-1, DQ-2) — R0_6_IOMMU_DESIGN.md
16.2  A2  fault/recovery + IR boundary (DQ-3, DQ-4, F-15-7 scope)
16.3  A3  Track-A prerequisites (DQ-5) + consistency pass + A16-D-x
16.4  D1  closure: state docs refreshed, verdict handed to architect
```

Order rationale: the object-model and lifecycle answers are the
foundation every other section references (you cannot specify the fault
policy for a domain whose lifecycle is undecided); fault/IR follow;
prerequisites and consistency last because they must cite the settled
sections; closure hands the verdict to the architect.

## Architect decision points (recorded, not decided by this plan)

- **R0.6 design verdict** — rendered by the architect on the 16.4
  disposition + design quality. Possible outcomes: RATIFIED,
  RATIFIED-AMENDED (with named `R-16-x` clauses for a 16.5-style
  amendment step), or UNRATIFIED — HOLD.
- **PI default-profile enablement** — stays DEFERRED (host-gated
  multi-AP evidence).
- **I.3B** — remains HOLD, host-gated.
- **Any `iommu-program` runtime enablement** — remains forbidden until
  R0.6 design ratification AND the Track-A prerequisites exist.

## Forbidden in this phase (binding)

- No `iommu-program`/`iommu-program-confirm` enablement or path change;
  no IOMMU runtime programming of any kind.
- No map/unmap implementation, device assignment, passthrough code or
  claims.
- No new syscalls, capability types, rights bits, or constants landing in
  code — proposals live in the design doc marked PROPOSED with numbers
  unallocated.
- No changes to the ratified R0.5 contract text or its implementation.
- No self-ratification: the design doc stays UNRATIFIED; no verdict
  language ("RATIFIED") may be asserted by the implementer.
- No claims of hardware support the sandbox cannot produce; `F-15-2` and
  `F-15-12` remain implementation/host-gated.
- No DQ left unresolved without an explicit deferral that names the
  mechanism and the reason.

## Step protocol (carried; every step, no exceptions)

Design → self-review → fix → re-review until a pass finds nothing;
evidence sidecar `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
(timestamp, runner, commands, line-numbered markers, root-cause
narratives); `PLAN-PHASE16.md` sequencing ledger updated in the same
commit; commit style `phase16 16.x (TRACK): …` with the
`Co-authored-by: Lelo Cinê <cinelelo@gmail.com>` trailer; push each step
commit to `origin/hoplite/parion-f1e092d0` as it lands; reporting to the
coordinator is **once at phase end** — the per-step audit trail lives in
commits and sidecars, not chat. Exception: STOP-and-report on a real
contradiction/impossibility interrupts immediately — never batched.

## Execution ledger

| Step | Status | Artifacts | Sidecar | Verification |
|---|---|---|---|---|
| 16.0 | done | `PLAN-PHASE16.md`, `WORKORDER-PHASE16.md` | `.commit_msg_16_0.txt` | plan authored; Phase-15 verdict recorded |
| 16.1 | done | `docs/ring0/R0_6_IOMMU_DESIGN.md` (DQ-1, DQ-2, §1-3, A16-D-1..7) | `kernel/logs/solo-integration/16.1-a1-object-lifecycle.cmd.txt` | `cargo check` default + iommu + iommu-program: 0 errors |
| 16.2 | done | design doc (DQ-3, DQ-4, F-15-7, §4-5, A16-D-8..11) | `kernel/logs/solo-integration/16.2-a2-fault-ir.cmd.txt` | `cargo check` default + iommu + iommu-program: 0 errors |
| 16.3 | done | design doc (DQ-5, §6-8, full A16-D-1..13), `r06_iommu_policy.rs` sync, `THREAT_MODEL.md` row | `kernel/logs/solo-integration/16.3-a3-prerequisites.cmd.txt` | `cargo check` default + iommu + veridian-shared: 0 errors |
| 16.4 | done | `IOMMU_STATE.md`, `RING0_ROADMAP.md`, `R0_6_AMDV_I_AUDIT.md` pointers, complete ledger, host-gated opens verbatim | `kernel/logs/solo-integration/16.4-d1-closure.cmd.txt` | `cargo check` default + iommu + iommu-program + veridian-shared: 0 errors |
| 16.5 | done | amendments R-16-1..4 + advisories landed in `R0_6_IOMMU_DESIGN.md`; `r06_iommu_policy.rs` sync; design remains UNRATIFIED | `kernel/logs/solo-integration/16.5-a4-review-amendments.cmd.txt` | `cargo check` default + iommu + iommu-program + veridian-shared; host `r01a-host-invariants`: 980 passed, 0 failed |

**PHASE 16 CLOSED.** Architect re-verdict 2026-09-09: R0.6 design
**RATIFIED-AMENDED** — the 16.5 amendments (R-16-1..4 + advisories)
verified landed; the verdict commit itself lands clause A-16-5
(`Quarantined` teardown-eligibility gated on confirmed containment —
prevents both the un-reclaimable-quarantined-domain deadlock and the
reclaim-while-device-referencing UAF). Downstream gates not unlocked:
implementation of the `DmaDomain` surface + per-device DTE (`F-15-2`),
Track-A deliverables (`IommuAssignmentPolicy`, `DeviceBroker` wiring,
stable BDF identity), ABI number allocation, real hardware evidence
(`F-15-12`). Passthrough / device assignment / `iommu-program-confirm`
remain forbidden.
