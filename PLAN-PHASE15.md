# PLAN-PHASE15.md — R0.6 readiness: AMD-Vi audit + design questions

**Status:** DRAFT for execution (architect-authored, 2026-09-09).
**Predecessor:** Phase 14 (R0.5 implementation, CONFORMANT-AS-FIXED per
R0_5 §7.5, commit `8664c45`). **Governing documents:**
`docs/ring0/IOMMU_STATE.md` (the nine pre-translation gates),
`docs/ring0/RING0_ROADMAP.md` (R0.6 row + "A+D antes de passthrough"
convergence), `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` (the §9
teardown protocol every new kernel object family must compose with).

**This is an audit + design-question phase — no hardware programming, no
new syscalls, no capability types, no passthrough work.** R0.6's exit
gate is "maps, faults, recovery"; Phase 15 produces the audited gap
list and the design-question set that a later design phase (16) must
resolve before any `iommu-program` enablement is even considered.

## Objective

Mirror the Phase-12 role that R0.5 went through: audit the existing
AMD-Vi / common-IOMMU surface against the nine `IOMMU_STATE.md` gates,
produce a named gap list, extract the design questions the R0.6
contract must answer (capability mediation for DMA/MMIO, domain
lifecycle inside §9 teardown, device-ownership model, fault/recovery
semantics), and hand the architect a ratification-ready input. Nothing
in this phase authorizes translation, device assignment, or
passthrough — `program_blocked_unit`'s "not yet safe" posture stands.

## Track A — Audit

**A1 (15.1) — Inventory + gate-mapping audit.**
Map every IOMMU source anchor to the nine gates of `IOMMU_STATE.md`
(§"Gates antes de tradução/passthrough": exclusive ownership, domain
lifecycle, map/unmap, IOTLB invalidation, fault handling, interrupt
remapping, reset/quarantine, recovery, controlled hardware test).
Anchors: `kernel/src/iommu/{mod.rs, amd_vi.rs, amd_encoding.rs,
domain.rs, fault.rs, tables.rs, bounds.rs, selftest.rs}`,
`kernel/src/acpi/ivrs.rs`, `kernel/src/platform/iommu_wiring.rs`,
the `iommu{,-smoke,-program,-program-confirm}` feature chain in
`kernel/Cargo.toml`, and the virtio DMA surface
(`kernel/src/virtio/` handoff + queue paths — where does DMA actually
go today?). Per gate: `Implemented` / `Partially implemented` /
`Missing` with file:line evidence — same discipline as the R0.5 §8
backend-mapping audit. Output: `docs/ring0/R0_6_AMDV_I_AUDIT.md`
plus a named gap list `F-15-x`.

**A2 (15.2) — Design-question extraction.**
The questions a R0.6 design doc must answer, each recorded with the
evidence the audit surfaced and the invariants that constrain the
answer. Minimum set (the audit may add):

- **DQ-1 — DMA capability mediation.** No DMA/MMIO capability type
  exists today (`IOMMU_STATE.md` limitations). What is the object model
  for a DMA-able buffer and a device-assignment grant — and how does it
  relate to `Frame` caps and the R0.5 Vm-family? Does a DMA domain ride
  the CSpace/CDT lifecycle (children revoked in-scope, §9.8) or does it
  need its own teardown rank (the §9.3 pattern)?
- **DQ-2 — Domain lifecycle inside §9.** An IOMMU domain is kernel
  state with a hardware-visible root (the device-table entry) — the
  exact analogue of a guest root. Which parts of the R0.5 §9 protocol
  transfer (typed rank, park-gate analogue for in-flight DMA, the
  "object stays on backend failure" quarantine rule) and which need new
  machinery (DMA has no "parked" state — in-flight transactions are not
  a latchable state)?
- **DQ-3 — Fault/recovery contract.** What does an IOMMU page-fault
  event do — kill the domain, quarantine the device, notify a Ring-3
  owner? Where is the fault log (`amd_vi.rs` event log prep) wired, and
  what is the fail-closed default?
- **DQ-4 — Interrupt remapping boundary.** Remapping is a separate
  gate; what does the audit find about MSI/MSI-X path assumptions in
  `platform/adapters/*msi*` and virtio?
- **DQ-5 — Track-A prerequisites.** The "A+D antes de passthrough"
  convergence: which platform facts (device enumeration truth, BDF
  identity, ACS/isolation groups) must exist before a device can be
  assigned — and which are already provided by `kernel/src/platform/`?

**A3 (15.3) — Policy note skeleton + threat-model touch.**
`shared/src/r06_iommu_policy.rs` — the R0.6 analogue of
`r05_vm_policy.rs`: the rights/lifecycle vocabulary a DMA domain will
need, written as a *design proposal marked UNRATIFIED* (the §7-style
verdict belongs to the architect, in Phase 16). THREAT_MODEL gains the
DMA-attack-surface section the audit exposes (malicious/buggy device
DMA, fault storms, remapping confusion).

## Track D — Closure

**D1 (15.4) — Phase-15 closure.** `IOMMU_STATE.md` refreshed with the
audited per-gate dispositions; `RING0_ROADMAP.md` R0.6 row updated to
"audit complete, gap list named, design phase next"; the gap list
`F-15-x` handed to the architect for the Phase-16 design doc. Host-gated
opens re-recorded verbatim — this phase changes no runtime behavior.

## Forbidden in this phase

- No `iommu-program`/`iommu-program-confirm` enablement or path change.
- No map/unmap implementation, no translation enablement, no device
  assignment, no passthrough code or claims.
- No new syscalls, capability types, or rights bits.
- No changes to the ratified R0.5 contract or its implementation.
- Doc/audit phase: code changes limited to none — findings only.
  (Exception: host-test additions are permitted ONLY if needed to
  verify an audit claim about existing pure logic.)

## Sequencing

```
15.0  plan + workorder (this document)
15.1  A1  inventory + gate-mapping audit (R0_6_AMDV_I_AUDIT.md, F-15-x)
15.2  A2  design-question extraction (DQ-1..5 minimum)
15.3  A3  policy note skeleton + threat-model touch
15.4  D1  closure: IOMMU_STATE + roadmap refresh, gap list to architect
```

Order rationale: the audit grounds the design questions; the policy
note can only be written once the questions exist; closure last.

## Execution ledger

| Step | Status | Artifacts | Sidecar | Verification |
|---|---|---|---|---|
| 15.0 | done | `PLAN-PHASE15.md`, `WORKORDER-PHASE15.md` | `.commit_msg_15_0.txt` | plan ratified |
| 15.1 | done | `docs/ring0/R0_6_AMDV_I_AUDIT.md` | `kernel/logs/solo-integration/15.1-a1-amd-vi-audit.cmd.txt` | `cargo check -p veridian-kernel --features iommu` and `--features iommu-program`: 0 errors |
| 15.2 | done | DQ-1..5 appended to `docs/ring0/R0_6_AMDV_I_AUDIT.md` | `kernel/logs/solo-integration/15.2-a2-design-questions.cmd.txt` | review of DQs against source anchors; no new code |
| 15.3 | done | `shared/src/r06_iommu_policy.rs`, `shared/src/lib.rs` module, `docs/ring0/THREAT_MODEL.md` update | `kernel/logs/solo-integration/15.3-a3-policy-threat-model.cmd.txt` | `cargo check -p veridian-shared` and `cargo check -p veridian-kernel --features iommu`: 0 errors |
| 15.4 | done | `docs/ring0/IOMMU_STATE.md`, `docs/ring0/RING0_ROADMAP.md` | `kernel/logs/solo-integration/15.4-d1-closure.cmd.txt` | doc refresh; passthrough still forbidden |
