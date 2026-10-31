# PLAN-PHASE18.md — R0.6 implementation: `DmaDomain` capability surface, map/unmap, quiesce+teardown, fault surface, attach/detach contract

**Status:** DRAFT for execution (architect-authored, 2026-09-09).
**Predecessor:** Phase 17 (Track A **CONFORMANT — AS FIXED**, verdict
commit `6a41ea21`). **Governing contract:**
`docs/ring0/R0_6_IOMMU_DESIGN.md` — **RATIFIED-AMENDED** (verdict
`770d2fe`, clause A-16-5). This is the Phase-14 analogue for R0.6: the
ratified contract becomes kernel code, **verbatim**; a contradiction or
impossibility is STOP-and-report, never silent reinterpretation. Advisory
constraints recorded in `PLAN-PHASE17.md` (A-17-a: kernel-gathered
evidence; A-17-b: §6.4 authority presentation at attach) are binding here.

**This phase lands the contract, not the hardware.** All IOMMU register
programming stays behind the existing `iommu`/`iommu-program`/
`iommu-program-confirm` feature chain — off the default profile — and no
real-hardware claim is made. Where the contract requires a hardware
transition that no compiled backend can perform (IR precondition, DTE
re-point, IOTLB flush on real units), the path exists and **fails
closed** without the backend — exactly the Phase-14 pattern for the
Vm-family (probe+provision gated, evidence host-gated).

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `6a41ea21` (`hoplite/parion-f1e092d0`, Phase-17 verdict) | git log |
| Ratified contract | `R0_6_IOMMU_DESIGN.md` §§1–8 + verdict record (A-16-5) | §7 table |
| Track-A deliverables | `IommuAssignmentPolicy` (`broker/policy.rs`), `DeviceBroker::may_be_assigned` (`broker.rs:64-93`), stable BDF identity (`authority.rs:from_device_id`), `PHASE2_BROKER` wiring (`wiring.rs:324-347`) | 17.x commits |
| Cap identity precedent | `Vm=14`, `Vcpu=15`, `GuestMemory=16` → **`DmaDomain=17`**; legal rights `R\|W\|G\|V`, `EXECUTE` rejected at the insert funnel; `is_vm_family`-style helper | `cap/capability.rs:147-176` |
| ABI precedent | Vm family owns syscalls **50–59**; next free range **60–69**; numbers pinned in both ABI twins | `shared/src/syscall_abi.rs:154-181` |
| Object-model precedent | `kernel/src/vm.rs` — registry-index identity (ADR-0001), CDT-children, revalidate-at-entry, kernel-provisioned backing (§9.2) | Phase 14 |
| Teardown machinery | §9-composed pass in `destroy_cspace`; typed rank must extend to `Vcpu→Vm→DmaDomain→GuestMemory→residual` | R0.5 §9.3 + Phase-14 impl |
| IOMMU-side domain | `kernel/src/iommu/domain.rs` in-memory domain (page-table root + assignments); `iommu/mod.rs` manager/`assign_device`/`attach_and_program_device` (AMD arm is `Ok(())` stub, `mod.rs:867-887`) | audit F-15-2 |
| Gates at base | kernel check 0 errors (default/iommu/iommu-program/pci-program); host 1007/0/19 + 19 doctests | 17.5 sidecar |
| Toolchain / sandbox | `nightly-2026-09-02`; QEMU/TCG only | carried |

## Objective

Implement the ratified R0.6 contract as a `DmaDomain` capability family:

1. `CapType::DmaDomain` + the §2.6 syscall surface (numbers allocated),
   creation gated by the §2.3 authority rule, CDT-composed lifecycle.
2. `SYS_DMA_MAP`/`SYS_DMA_UNMAP` with the perms-aware Frame rule
   (A16-D-5 as amended: `READ`→device-readable, `WRITE`→device-writable,
   `GRANT` alone insufficient).
3. `SYS_DMA_DOMAIN_QUIESCE` + the §9-composed teardown integration:
   kernel-enforced gate (re-point → scoped flush → bounded poll),
   refuse-with-zero-mutation preflight, A-16-5 `Quarantined` eligibility.
4. Fault surface per §4: first-fault quarantine ordering, owner
   notification `word0 + label` only (ADR-0010), `GETFAULT` polling.
5. Attach/detach contract per §6: kernel-gathered `IommuAssignmentInput`
   (A-17-a), `DmaDomainAuthority` presentation (A-17-b), re-assignment
   requires quiesce+detach — all fail-closed absent IR/backend.

## Principles (binding per step)

1. The ratified doc is verbatim contract; impossibility = STOP-and-report.
2. Fail-closed: missing backend, missing IR, ambiguous evidence, or any
   hardware-step failure ⇒ refuse/quarantine, never silent success.
3. ADR-0001 (`object_ref`/CDT identity), ADR-0002 (revocation),
   ADR-0005 (least privilege), ADR-0010 (word0+label+caps only).
4. No hardware claims; all IOMMU register paths behind existing feature
   gates; default profile unchanged.
5. Reuse `iommu/domain.rs`/`IommuManager` structures where the contract
   allows; the cap object owns the IOMMU-side domain state.
6. Never weaken/skip/delete a test; lock order is law; no broad
   `cargo fmt`; no toolchain/lockfile changes.

## Track A — Implementation

**A1 (18.1) — `DmaDomain` object model + creation surface.**

- `CapType::DmaDomain = 17`; legal-rights mask `R|W|G|V`, `EXECUTE`
  rejected; extend the family helper(s).
- `SYS_DMA_DOMAIN_CREATE = 60` (proposed range 60–66, reserve 67–69 —
  verify both ABI twins and pin all seven names even where later steps
  land the bodies: `QUIESCE=61`, `MAP=62`, `UNMAP=63`,
  `ATTACH_DEVICE=64`, `DETACH_DEVICE=65`, `GETFAULT=66`).
- Kernel object: registry-index identity (ADR-0001); lifecycle states per
  ratified §4.2 (`Created/Active/Quiescing/Quiesced/Faulted/
  Quarantined` + the A-16-5 `containment_confirmed` record); capacity
  bound → `CapacityFull` fail-closed.
- Creation authority per §2.3: derives from a `VirtioDevice`-family grant
  or a `Vm` cap with appropriate authority; the new cap is a CDT child of
  the source cap; source revocation revokes children (§2.3 advisory).
- All ops revalidate the CDT node at entry (§9.4-analogue discipline).

Exit gate: creation surface + object model + host tests; 0 errors.

**A2 (18.2) — `SYS_DMA_MAP` / `SYS_DMA_UNMAP`.**

- Perms-aware Frame authorization verbatim (§2.5): `WRITE` on the domain
  cap; `READ` on each `Frame` for device-readable, `WRITE` for
  device-writable; `GRANT` alone insufficient.
- Kernel holds a `Frame` reference (or cap copy in the mapping record) so
  the Frame cannot be reclaimed while mapped (§2.5).
- IOVA range validation + mapping records in the domain object; populate
  the domain's second-level tables / mapping records as software
  structures (host-testable). IOTLB invalidation calls stay behind the
  feature gate (§5.5 scope contract: domain/IOVA-scoped where available).
- `UNMAP`: `WRITE` on the domain; removal + scoped-invalidation contract
  path (gated).

Exit gate: map/unmap + host tests over synthetic fixtures; 0 errors.

**A3 (18.3) — `SYS_DMA_DOMAIN_QUIESCE` + §9-composed teardown.**

- `quiesce` implements the kernel-enforced sequence verbatim (§3.2):
  under the domain lock, (1) re-point each attached device's
  DTE/context to the global blocked context — behind the
  `iommu-program` gate, absent backend ⇒ the transition is not provable ⇒
  fail-closed to `Quarantined` unless the domain has **no attached
  devices** (pure-software quiesce is then complete: no device can
  reference the root); (2) domain-scoped IOTLB invalidation (gated);
  (3) bounded completion poll (gated).
- `Quiescing` transient; `Quiescing`+fault → `Quarantined` (§3.2/§4.2).
- Extend the typed teardown rank to `Vcpu→Vm→DmaDomain→GuestMemory→
  residual` inside `destroy_cspace` (§9.3 + A16-D-6).
- Destroy preflight refuse-with-zero-mutation (R-16-1); `Quiesced` or
  containment-confirmed `Quarantined` only (A-16-5); unconfirmed-
  containment `Quarantined` ⇒ bounded leak, object kept (§9.6 rule).
- Revocation path: `CNode::revoke` subtree → teardown pass; delegation
  ordering per §3.4 (delegated caps never pin; last-valid-reference).

Exit gate: quiesce/teardown + host tests (state-machine coverage,
zero-mutation refusal, quarantine retention); 0 errors.

**A4 (18.4) — Fault surface + owner notification.**

- `SYS_DMA_DOMAIN_GETFAULT` (`READ` on the domain): poll the recorded
  fault record(s) — read-only surface over `iommu/fault.rs` data.
- Fault processing order per §4.5 verbatim: read → device re-point to
  blocked (gated) → domain-scoped flush (gated) → log → clear; any
  failure → quarantine, object kept.
- Storm budget default 1 (A16-D-9); first fault → `Faulted`→`Quarantined`
  with `containment_confirmed` set per A-16-5 only if the re-point+flush
  completed.
- Owner notification: `word0` (reason) + `label` (domain/source hint),
  **no capability slots** (ADR-0010/ADR-0005).

Exit gate: fault surface + host tests; 0 errors.

**B1 (18.5) — Attach/detach contract surface.**

- `SYS_DMA_ATTACH_DEVICE` (domain, device authority): enforce §6 verbatim —
  kernel gathers `IommuAssignmentInput` from platform state (**A-17-a:
  never caller-supplied**), requires broker-issued `DmaDomainAuthority`
  binding device+domain+ranges (**A-17-b**), consults
  `DeviceBroker::may_be_assigned`; `Blocked` or missing authority ⇒
  refuse.
- IR precondition (§5.1/A16-D-10): no IR implementation exists ⇒ attach
  to any real device **must refuse fail-closed** in this phase — the
  contract path is complete, the success path is host-gated. Record the
  refusal as `PreconditionFailed`/`NotSupported`, not a silent pass.
- Re-assignment rule (§6.6/A16-D-13): device attached to a non-quiesced
  domain ⇒ refuse.
- `SYS_DMA_DETACH_DEVICE`: re-point → scoped flush → poll → remove record
  (hardware steps gated; bookkeeping always lands).
- No `iommu-program-confirm` ever; no actual passthrough.

Exit gate: contract path + host tests over the refuse paths; 0 errors.

## Track D — Closure

**D1 (18.6) — Phase-18 closure + conformance hand-off.**

- `IOMMU_STATE.md`/`RING0_ROADMAP.md`: R0.6 row → "implementation landed
  per ratified contract (software surfaces); hardware steps + real
  evidence remain host-gated"; F-15-x rows updated honestly (F-15-2
  remains implementation/hardware-gated in part: the contract path
  exists, per-device DTE *on hardware* does not).
- Marked addendum in `R0_6_IOMMU_DESIGN.md` (implementation-status block
  only — ratified body verbatim) mapping each ratified clause to its code
  anchor.
- Ledger complete; full verification set; host-gated opens verbatim;
  the post-implementation conformance verdict is the architect's.

## Sequencing

```
18.0  plan + workorder (this document)
18.1  A1  DmaDomain object model + creation (CapType 17, SYS 60–66 pinned)
18.2  A2  map/unmap surface (perms-aware Frame rule)
18.3  A3  quiesce + §9 teardown integration (rank, A-16-5, preflight)
18.4  A4  fault surface + owner notification
18.5  B1  attach/detach contract (§6 + A-17-a/b; fail-closed absent IR)
18.6  D1  closure + conformance hand-off
```

Order rationale: the object model and creation precede everything; map/
unmap precede quiesce (teardown unmaps); quiesce precedes attach
(detach/re-assignment consume it); fault surface before attach (the
quarantine record must exist for attach-time containment); closure last.

## Forbidden in this phase (binding)

- No `iommu-program`/`iommu-program-confirm` enablement in any default
  profile; no real-hardware claims.
- No weakening of the ratified contract text (marked addenda only).
- No passthrough, no real device assignment, no Ring-3 DMA consumer.
- No changes to the R0.5 contract or Vm-family implementation except the
  teardown-rank insertion point (§9.3 composition — and that change must
  not alter Vm-family behavior).
- No new feature flags; no lockfile/toolchain changes; no broad fmt.

## Step protocol (carried; every step, no exceptions)

Implement → self-review → fix → re-review until clean; sidecar
`kernel/logs/solo-integration/<step>-<name>.cmd.txt`; ledger in the same
commit; message `phase18 18.x (TRACK): …` +
`Co-authored-by: Lelo Cinê <cinelelo@gmail.com>`; push each step.
Reporting once at phase end; STOP-and-report interrupts immediately.

## Host-gated opens (re-record verbatim in every closure)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. Real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush, cross-CPU `vmclear`,
   multi-AP §9 teardown (R0.5 §7.5).
4. Any AMD-Vi hardware programming or DMA fault evidence.
5. `F-15-2` (per-device DTE on hardware) and `F-15-12` (real AMD-Vi
   hardware test) — the contract paths land here; the hardware half does
   not.

## Execution ledger

| Step | Status | Artifacts | Sidecar | Verification |
|---|---|---|---|---|
| 18.0 | done | `PLAN-PHASE18.md`, `WORKORDER-PHASE18.md` | `.commit_msg_18_0.txt` | plan authored post Phase-17 CONFORMANT verdict |
| 18.1 | done | `CapType::DmaDomain`, `SYS_DMA_*` 60–66, `kernel/src/dma_domain.rs`, `cap/space.rs` `dma_domain_create` | `kernel/logs/solo-integration/18.1-a1.cmd.txt` | 1017 host tests passed; `veridian-kernel` and `veridian-shared` check clean |
| 18.2 | done | `SYS_DMA_MAP`/`UNMAP`, perms-aware Frame rule, `FrameObject.dma_ref_count`, `r06_iommu_a2.rs` | `kernel/logs/solo-integration/18.2-a2.cmd.txt` | 10/10 A2 host tests passed; full host suite 1027 passed, 0 failed; kernel/shared checks clean |
| 18.3 | done | `SYS_DMA_DOMAIN_QUIESCE`, §9 teardown rank, `DestroyCspaceReport` `dma_domains_freed`, zero-mutation preflight | `kernel/logs/solo-integration/18.3-a3-dma-domain-quiesce.cmd.txt` | 1038 host tests passed; kernel/shared checks clean |
| 18.4 | done | `SYS_DMA_DOMAIN_GETFAULT`, `dma_domain_process_fault`, storm budget, owner notification | `kernel/logs/solo-integration/18.4-a4-dma-domain-fault.cmd.txt` | 1045 host tests passed; kernel/shared checks clean |
| 18.5 | done | `SYS_DMA_ATTACH_DEVICE`/`DETACH_DEVICE` contract surface, `broker_token`, `issue_dma_attachment`, `clear_dma_attachment`, `B1_TEST_DEVICE_TREE` override, `r06_iommu_b1.rs` | `kernel/logs/solo-integration/18.5-b1-attach-detach.cmd.txt` | 12/12 B1 host tests passed; full host suite 1057 passed, 0 failed; kernel/shared checks clean |
| 18.6 | done | `IOMMU_STATE.md`/`RING0_ROADMAP.md` R0.6 update, `R0_6_IOMMU_DESIGN.md` implementation-status addendum, ledger complete | `kernel/logs/solo-integration/18.6-d1-closure.cmd.txt` | 1057 host tests passed, 0 failed; kernel/shared checks clean; all hardware evidence remains host-gated |
| 18.7 | verdict | architect post-implementation conformance review (this section) | — | diff-scope + clause-by-clause code inspection vs the ratified-amended contract |

## Architect post-implementation verdict (18.7)

**IMPLEMENTATION CONFORMANT.** Clause-by-clause verification of the
`5df668c..d7127f3` delta against the ratified-amended R0.6 contract
(verdict `770d2fe`, clause A-16-5, amendment A-18-1 at `27a38bf`):

- **A1 (§2.2–2.4, A16-D-1/4):** `CapType::DmaDomain = 17`,
  `CapRights::DMA_DOMAIN_FAMILY = READ|WRITE|GRANT|REVOKE` with EXECUTE
  rejected at the insert funnel; syscalls 60–66 pinned in both ABI twins,
  67–69 reserved; creation is authority-gated and CDT-parented; bounded
  registry (`MAX_DMA_DOMAINS`).
- **A2 (§2.5, R-16-4):** `dma_domain_map` is perms-aware — device-readable
  requires Frame `READ`, device-writable requires Frame `WRITE`, `GRANT`
  alone cannot map (perms=0 and unknown bits rejected); IOVA alignment /
  overflow / frame-bounds / overlap all validated before mutation;
  `FrameObject.dma_ref_count` retains mapped frames and gates Frame
  teardown in `destroy_cspace`; unmap is exact-match.
- **A3 (§3.2–3.3, §9.3, R-16-1/3, A-16-5):** `dma_domain_quiesce`
  transitions `Created|Active → Quiescing`, refuses closed with
  `Quarantined + containment_confirmed=false` when attached devices cannot
  be re-pointed (no backend), completes to `Quiesced` otherwise;
  `dma_domain_teardown_preflight` refuses with zero mutation (R-16-1);
  `free_dma_domain` accepts `Quiesced` or `Quarantined` only with
  `containment_confirmed` — unconfirmed containment is a bounded visible
  leak (`report.quarantined`), never a free (A-16-5); teardown rank
  `Vcpu → Vm → DmaDomain → GuestMemory` is in position in the
  `destroy_cspace` loop without altering Vm-family behavior.
- **A4 (§4.5–4.6):** `dma_domain_process_fault` preserves the first-fault
  log head, counts against `quarantine_budget = 1`, quarantines on
  `Quiescing`-concurrent fault (R-16-3), attempts device quarantine behind
  the `iommu-program` gate (always unproven → `containment_confirmed=false`
  in default builds); owner notification carries word0+label with no
  capability slots; `GETFAULT` is a read-only poll under `READ`.
- **B1 / A-18-1 (§6, §6.4.1):** `broker_token` minted at create via the
  pure `MemoryDomainId → DmaDomainId → DmaDomainToken` allocator;
  presentation is cap-mediated — `device_cptr` must be a non-tagged
  `VirtioDevice` cap (`is_vm_authority_ref` rejected, `READ` required)
  resolving to a live `VIRTIO_DEVICES` entry; `IommuAssignmentInput` is
  kernel-gathered from `PHASE2_STATE`/the device tree (A-17-a: no caller
  data); `DeviceBroker::may_be_assigned` enforces custody + lifecycle +
  policy; the §5.1 IR precondition fails closed as `UnsupportedBackend`;
  `issue_dma_attachment` mints attachments bound to the presented domain
  token (structural `AuthorityDomainMismatch` impossibility),
  single-issuance per provisioning cycle, generation-bound, cleared by
  `clear_dma_attachment` on successful detach and by `revoke_device`;
  §6.6 re-assignment rule enforced by the cross-domain `attached_devices`
  scan; detach on a never-attached device is `InvalidState`, under
  `iommu-program` refuses `UnsupportedBackend` rather than mutating before
  proven hardware ordering.
- **Scope/forbidden list:** no `iommu-program`/`iommu-program-confirm`
  enablement, no passthrough, no real-device success path, no hardware
  claims, ratified design body verbatim (addenda only), no new feature
  flags, no lockfile/toolchain changes, no broad fmt. `B1_TEST_DEVICE_TREE`
  is `#[cfg(test)]`-gated and unreachable in production builds. Protocol:
  one commit per step 18.1–18.6, sidecars present for every step.

**Advisories (non-blocking, binding on the next phase):**

- **A-18-a:** `DeviceBroker::issue_dma_attachment` has no production call
  site yet — it belongs to the post-IR attach success path that does not
  exist this phase. When that path is implemented it MUST mint the
  attachment via `issue_dma_attachment(device, domain.broker_token)`
  BEFORE recording `attached_devices`, and MUST NOT present the handoff
  entry's provisioning-time `DmaDomainAuthority` (bound to the
  provisioning-cycle token) as the target-domain authority.
- **A-18-b:** the `SYS_DMA_ATTACH_DEVICE`/`DETACH` dispatch carries
  `device_cptr` in `R8` without the `RDI = …` register annotation used by
  sibling syscalls; pin the register mapping in the dispatch comment and
  the design addendum before any userspace caller exists.
- **A-18-c:** `attached_devices` has no production writer in this phase —
  consistent with "no success path on real devices"; the §6.6
  duplicate-attach guard and the detach success path are exercised only by
  host fixtures. Trivial: the `domain_id` binding in
  `dma_domain_attach_device` is an unused-variable warning on the
  early-exit path.

Phase 18 closes: the R0.6 ratified-amended contract is implemented in
software with every hardware transition host-gated. Kernel 1.0 still
requires the hardware-evidence gates listed in "Host-gated opens" above
plus the post-IR attach wiring of advisory A-18-a.
