# PLAN-PHASE17.md — Track A prerequisites: `IommuAssignmentPolicy`, `DeviceBroker` wiring, stable BDF identity

**Status:** COMPLETE (2026-09-09).
**Predecessor:** Phase 16 (R0.6 design **RATIFIED-AMENDED**, verdict
commit `770d2fe`, clause A-16-5 included). **Governing documents:**
`docs/ring0/R0_6_IOMMU_DESIGN.md` §6 (the ratified Track-A precondition
contract: `IommuAssignmentPolicy` output `Assignable` /
`AssignableWithPeerGroup` / `Blocked`; broker `DmaDomainAuthority` as the
may-be-assigned authority; re-assignment requires quiesce+detach),
`docs/ring0/R0_6_AMDV_I_AUDIT.md` (`F-15-x` dispositions),
`docs/ring0/IOMMU_STATE.md`, `docs/ring0/THREAT_MODEL.md` (DMA
attack-surface), ADR-0001/0002/0005/0010.

**This is an implementation phase — but a platform-side one.** It
delivers real code in `kernel/src/platform/`: the assignment-policy
evaluator, the broker wiring, and stable device identity. It does **not**
touch the IOMMU backends, does not enable `iommu-program*`, does not
attach devices to domains, and does not implement the `DmaDomain`
capability surface (that is a later phase gated on this one).

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `770d2fe` (`hoplite/parion-f1e092d0`, R0.6 re-verdict RATIFIED-AMENDED) | git log |
| R0.6 design | RATIFIED-AMENDED — `R0_6_IOMMU_DESIGN.md`; implementation must follow it verbatim (§6 Track-A contract); impossibility = STOP-and-report | verdict record |
| Existing seams | `platform/broker/broker.rs` — full `DeviceBroker` typestate (`Unprovisioned→Provisioned→Bound→Active`, `Revoked`, `Failed`), `deliver_dma_domain` single-issuance + generation, `deliver_mmio` broker-wide non-overlap, `deliver_irq` declared-source check, `revoke_device` issuance cleanup; **never constructed in the boot path** (per audit) | `broker.rs:18-416`, audit §5/DQ-5 |
| Identity seam | `broker.rs:129-134` — `DmaDomainId`/`DeviceIdentity` derive from `MemoryDomainId::allocate()` and the **manifest index** (`index+1`); not stable across enumeration-order changes → fails the ratified "stable BDF identity" requirement | `broker.rs`, `authority.rs:32-154` |
| Coverage seam | `platform/iommu_wiring.rs:93-128` — `materialize_iommu_units` + `resolve_protection` → `Covered`/`Blocked` (fail-closed) | audit gate 1 / DQ-5 evidence |
| BDF seam | `platform/device_tree.rs:382-395` — `resolve_device_iommu` maps `DeviceId` → owning IOMMU unit; whether `DeviceId` carries/derives BDF is a 17.1 discovery item | audit DQ-5 evidence |
| ACS seam | `platform/adapters/pci_enumeration.rs:314-315` records `acs_capabilities`/`ari`/`ats` snapshots; `pci_extended_capabilities.rs:109-110` snapshots ACS — recorded, **not interpreted** | audit DQ-5 evidence |
| Gates at base | kernel check 0 errors (default/iommu/iommu-program); veridian-shared clean; r01a host 980/0/19 + 19 doctests (neutral CWD, serial) | 16.x sidecars |
| Toolchain / sandbox | pinned `nightly-2026-09-02`; QEMU/TCG only — all real hardware host-gated | carried |

## Objective

Deliver the three Track-A prerequisites named by the ratified design
(`R0_6_IOMMU_DESIGN.md` §6.7) so that a later R0.6 implementation phase
can enforce the assignment contract without inventing platform plumbing:

1. **Stable device identity** — `DeviceId` → PCI BDF (segment:bus:dev.fn)
   resolution that does not depend on enumeration order; the broker's
   `DeviceIdentity`/attachment tokens bind to it.
2. **`IommuAssignmentPolicy`** — the platform-truth evaluator: given a
   device, produce `Assignable` / `AssignableWithPeerGroup` / `Blocked`
   per the ratified §6.2–6.5 predicates (firmware coverage, BDF identity,
   ACS/peer-group/downstream-port evaluation). Pure logic over gathered
   inputs, host-testable.
3. **`DeviceBroker` lifecycle wiring** — a kernel-owned construction path
   (how the broker is instantiated, where it lives, single-owner
   discipline, what the `may_be_assigned` entry point looks like
   consulting the policy), without changing the typestate invariants.

## Principles (carried; not negotiable per step)

1. Fail-closed everywhere: ambiguous topology, missing coverage, unknown
   capability snapshot, or unsettled peer group ⇒ `Blocked`.
2. The ratified R0.6 design is the contract — implement §6 as written;
   a contradiction is STOP-and-report, not silent reinterpretation.
3. Host-testable by construction: the policy evaluator and identity
   logic must be pure functions over input structs, exercised by r01a
   host tests with synthetic fixtures (no MMIO, no real PCI config reads
   in the tested path).
4. No `iommu-program*` enablement, no `attach_and_program_device` calls,
   no DTE/context writes, no `DmaDomain` cap/syscall surface — this phase
   delivers the *predicates*, not the mechanism.
5. Broker invariants preserved: generation-bound tokens, single-issuance
   flags, `revoke_device` cleanup — wiring may not weaken them.
6. Never weaken/skip/delete a test; lock order is law; toolchain pin and
   `sha2 force-soft` never change; no broad `cargo fmt`.
7. Evidence honestly labeled: host tests prove logic, not hardware.

## Track A — Platform prerequisites

**A1 (17.1) — Seam inventory + stable device identity.**

- Verify each audit anchor against the live code (`device_tree.rs`,
  `iommu_wiring.rs`, `pci_enumeration.rs`, `pci_extended_capabilities.rs`,
  `broker/*`, `pci/device.rs` `Bdf`). Produce the seam map: what
  `DeviceId` is today, whether/where BDF is recorded during enumeration,
  and what must be added for `DeviceId → BDF` to be order-independent.
- Implement stable BDF identity: a `DeviceId → Bdf` resolution (recorded
  at enumeration, namespaced by segment) plus the conversion path the
  broker tokens need. Update `DeviceIdentity`/`DeviceAttachmentToken`
  binding in `authority.rs`/`broker.rs` so identity is BDF-derived, not
  manifest-index-derived — generation semantics unchanged.
- Host tests: identity stability across reordered synthetic
  enumerations; collision/mismatch rejection.

Exit gate: identity code + tests landed; kernel check 0 errors on the
relevant feature set; sidecar + ledger.

**A2 (17.2) — `IommuAssignmentPolicy` evaluator.**

- Define the interface per ratified §6.3: input = `DeviceId`, BDF,
  segment/bus, the extended-capability snapshots (ACS, ARI, ATS, SR-IOV,
  PRI, PASID), and the bridge/peer topology from `DeviceTree`/
  `iommu_wiring`; output = `Assignable` / `AssignableWithPeerGroup` /
  `Blocked` (verbatim names from the ratified doc).
- Implement the §6.5 refusal predicates: no/ambiguous IOMMU coverage →
  `Blocked`; downstream port without enforced translation for peer
  traffic → `Blocked`; ACS peer-forwarding not disabled → `Blocked`;
  peer group member not co-assigned → `AssignableWithPeerGroup` naming
  the group (or `Blocked` where the design says so — follow §6.5
  literally; any ambiguity is STOP-or-record, never guess); unsafe
  SR-IOV/ARI/ATS/PRI/PASID → `Blocked`.
- Pure/host-testable: the evaluator takes gathered input, never reads
  hardware registers itself.
- Host tests: golden fixtures for each predicate and each output class,
  including the fail-closed ambiguity cases.

Exit gate: evaluator + tests landed; host suite green (neutral CWD,
serial, `RUST_MIN_STACK`); sidecar + ledger.

**A3 (17.3) — `DeviceBroker` lifecycle wiring.**

- Deliver a kernel-owned construction path for `DeviceBroker`: where the
  `PlatformManifest` comes from at boot, where the broker instance lives
  (the `DeviceBroker<'a>` lifetime must be resolved honestly — e.g., a
  manifest with `'static` provenance or a documented alternative; no fake
  lifetimes), and the single-owner discipline.
- Add the `may_be_assigned` entry point the ratified design requires: it
  consults `IommuAssignmentPolicy` (can-be-assigned) AND the broker
  lifecycle/ownership state (may-be-assigned) and returns a typed,
  fail-closed result. No `IommuManager` calls, no domain attach — the
  predicate only.
- Preserve invariants: `issued_dma` single-issuance, generation checks,
  `revoke_device` cleanup, MMIO non-overlap — add tests asserting them
  through the wired path.
- Host tests where reachable (broker logic is pure over the manifest);
  kernel check across the feature matrix.

Exit gate: wiring + tests landed; host suite green; sidecar + ledger.

## Track D — Closure

**D1 (17.4) — Phase-17 closure.**

- `IOMMU_STATE.md` / `RING0_ROADMAP.md`: Track-A prerequisites row →
  delivered-with-evidence or honestly partial; R0.6 row → "Track A
  delivered; next gate = R0.6 implementation phase (DmaDomain surface +
  per-device DTE, still post-verdict)". Passthrough/assignment/
  `iommu-program-confirm` prohibitions re-recorded verbatim.
- `R0_6_IOMMU_DESIGN.md` §6.7 "What Track A must still land" annotated
  with delivery status per item (do not rewrite ratified text — annotate
  in a marked Phase-17 addendum block or the state docs; the design doc's
  ratified body stays verbatim).
- Ledger complete; final verification set; host-gated opens re-recorded
  verbatim.

## Sequencing

```
17.0  plan + workorder (this document)
17.1  A1  seam inventory + stable BDF identity (host tests)
17.2  A2  IommuAssignmentPolicy evaluator (pure, host tests)
17.3  A3  DeviceBroker lifecycle wiring + may_be_assigned entry point
17.4  D1  closure: state docs, ledger, host-gated opens verbatim
```

Order rationale: identity precedes the policy (the policy consumes BDF
identity); the policy precedes broker wiring (the broker's
`may_be_assigned` consults it); closure last.

## Forbidden in this phase (binding)

- No `iommu-program`/`iommu-program-confirm` enablement or any IOMMU
  register programming.
- No `IommuManager` attach/assign/map/unmap calls — predicates only.
- No `DmaDomain` cap type, syscall numbers, or rights bits in code — the
  R0.6 §2.6 surface stays PROPOSED/unallocated until the implementation
  phase is dispatched.
- No changes to the ratified `R0_6_IOMMU_DESIGN.md` body or the R0.5
  contract/implementation.
- No weakening of broker invariants (single-issuance, generations,
  cleanup, MMIO non-overlap) to make wiring compile.
- No hardware claims beyond host-testable pure-logic evidence.

## Step protocol (carried; every step, no exceptions)

Implement → self-review → fix → re-review until a pass finds nothing;
sidecar `kernel/logs/solo-integration/<step>-<name>.cmd.txt` (timestamp,
runner, commands, line-numbered markers, root-cause narratives — honest
distinction between environment failures, harness failures, and
production-code failures, per the 14.3 lesson); `PLAN-PHASE17.md` ledger
updated in the same commit; commit style `phase17 17.x (TRACK): …` with
`Co-authored-by: Lelo Cinê <cinelelo@gmail.com>`; push each step commit
to `origin/hoplite/parion-f1e092d0`. Reporting to the coordinator is
**once at phase end** — per-step auditability lives in commits and
sidecars. Exception: STOP-and-report on contradiction/impossibility
interrupts immediately — never batched.

## Host-gated open (re-record verbatim in every closure)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. Real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush, cross-CPU `vmclear`,
   multi-AP §9 teardown (R0.5 §7.5).
4. Any AMD-Vi hardware programming or DMA fault evidence.
5. `F-15-2` (per-device DTE programming) and `F-15-12` (real AMD-Vi
   hardware test) — gated on a later R0.6 implementation phase AND
   hardware.

## Execution ledger

| Step | Status | Artifacts | Sidecar | Verification |
|---|---|---|---|---|
| 17.0 | done | `PLAN-PHASE17.md`, `WORKORDER-PHASE17.md` | `.commit_msg_17_0.txt` | plan authored post R0.6 RATIFIED-AMENDED verdict |
| 17.1 | done | stable `DeviceId`→BDF identity; `authority.rs` `from_device_id`; `broker.rs` `deliver_dma_domain`; host tests in `r01a-host/src/platform/broker/tests.rs` | `kernel/logs/solo-integration/17.1-a1-identity.cmd.txt` | kernel check 0 errors (default / iommu / iommu-program); r01a host 983/0/19 + 19 doctests; veridian-shared clean |
| 17.2 | done | `IommuAssignmentPolicy` evaluator + host tests | `kernel/logs/solo-integration/17.2-a2-policy.cmd.txt` | r01a host 1006/0/19 + 19 doctests; kernel 0 errors (default/iommu/iommu-program/pci-program) |
| 17.3 | done | `DeviceBroker` wiring + `may_be_assigned`; honest `'static` lifetime via `spin::Once` | `kernel/logs/solo-integration/17.3-a3-broker.cmd.txt` | r01a host 1006/0/19 + 19 doctests; kernel 0 errors (default/iommu/iommu-program/pci-program) |
| 17.4 | done | `IOMMU_STATE.md`, `RING0_ROADMAP.md`, §6.7 addendum, ledger | `kernel/logs/solo-integration/17.4-d1-closure.cmd.txt` | r01a host 1006/0/19 + 19 doctests; kernel 0 errors (default/iommu/iommu-program/pci-program) |
| 17.5 | done | architect verdict: `authority.rs` `from_device_id` injective fix + regression test | `kernel/logs/solo-integration/17.5-verdict-fix.cmd.txt` | r01a host 1007/0/19 + 19 doctests; kernel 0 errors (default/iommu/iommu-program/pci-program) |

**PHASE 17 CLOSED.** Architect post-implementation review 2026-09-09:
**CONFORMANT — AS FIXED**. Verified against the ratified §6.2–6.5
contract predicate-by-predicate: coverage + single-unit cross-check,
BDF resolvability, all four §6.5 refusal classes, fail-closed on
`None`/unknown everywhere, verbatim output names, `#![forbid(unsafe_code)]`,
no `IommuManager`/register access. One defect found and fixed in the
verdict commit: **R-17-1** — `DeviceAttachmentId::from_device_id` mapped
`packed == 0` to 1, colliding BDF `00:00.0` with `00:00.1` (both id 1);
now `packed + 1`, injective over the whole BDF space (regression test
`phase17_verdict_attachment_id_injective_across_zero_bdf`). Two
implementation-phase advisories recorded for R0.6 implementation:
**(A-17-a)** the eventual attach path must gather `IommuAssignmentInput`
from platform state inside the kernel — caller-supplied evidence across a
privilege boundary would be the R-16-3 class of bug; **(A-17-b)** the
§6.4 `DmaDomainAuthority` presentation check is attach-time and must be
enforced when `attach_device` lands. Protocol note: 17.2 and 17.3 were
merged into commit `9a7f03f` (justified: the host test surface exercises
both halves); per-step sidecars exist separately.
