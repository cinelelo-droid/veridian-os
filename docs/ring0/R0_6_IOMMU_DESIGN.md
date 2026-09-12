# R0.6 IOMMU / DMA-domain design document

> **Status:** RATIFIED-AMENDED — architect verdict 2026-09-09 (verdict commit on `hoplite/parion-f1e092d0`). Implementation, ABI number allocation, and hardware evidence remain downstream gates.  
> **Implementation status (Phase 18, 2026-09-10):** software surfaces landed per ratified contract; hardware transitions and real evidence remain host-gated. See "Phase-18 implementation-status addendum" below.  
> **Predecessor:** `docs/ring0/R0_6_AMDV_I_AUDIT.md` (DQ-1..5 and F-15-x),  
> `shared/src/r06_iommu_policy.rs` (UNRATIFIED vocabulary skeleton),  
> `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` §9 (RATIFIED-AMENDED),  
> `docs/ring0/IOMMU_STATE.md` (audited dispositions),  
> `docs/ring0/THREAT_MODEL.md` (DMA attack-surface), and  
> ADR-0001, ADR-0002, ADR-0005, ADR-0010.  
> **Scope:** design only. No implementation, no new syscalls/capability types/rights in code, no `iommu-program` enablement.  
> **Base commit:** `dd0f7bb` (`hoplite/parion-f1e092d0`, Phase 16.0 plan).

## Verdict record (architect only)

| Verdict | Date | Commit | Conditions / amendments |
|---|---|---|---|
| UNRATIFIED — HOLD (narrowed) | 2026-09-09 | `4925764` | R-16-1..4 required in a 16.5 amendment step; see "Verdict detail" below. |
| **RATIFIED-AMENDED** | 2026-09-09 | _this commit_ | 16.5 amendments R-16-1..4 verified landed; the verdict itself lands clause **A-16-5** (Quarantined teardown-eligibility gate). See "Re-verdict detail" below. |
| RATIFIED-AMENDED (continued) | 2026-09-09 | Phase-18 B1 stop | **A-18-1** (§6.4.1): cap-mediated authority presentation + broker-token domain identity — resolves the Phase-18 attach-wire gap reported by the implementer as a STOP. |
| IMPLEMENTATION LANDED — software surface | 2026-09-10 | Phase-18 18.5+18.6 | Contract path implemented per the ratified text (commits `58e3adb1`–`2e4460fa`); all hardware transitions remain host-gated; no real device assignment or passthrough. See "Phase-18 implementation-status addendum". |
| PHASE-19 AMENDMENTS LANDED | 2026-09-11 | Phase-19 closure (`427c7405`) | **A-19-1** (§3.2.1 below): kernel-initiated deferred quiesce when the last valid cap is revoked. **A-19-4** (§2.4.1 below): first-cap rights are the family mask intersected with the authority. **§6.4.2** below: broker-token epochs (ruling 7) supersede the A-18-1 minting detail. See "Phase-19 implementation-status addendum". |

### Verdict detail — 2026-09-09 (architect review of the 16.1–16.3 design)

The five design questions are answered at the required structural
precision: the DQ-1 hybrid (new `DmaDomain` cap family + `Frame`-backed
mappings), the §9-composed teardown-rank extension, the fail-closed fault
contract (first-fault quarantine, terminal `Quarantined`, recreate
recovery), the IR-as-precondition boundary with the documented G3 bypass,
the per-domain invalidation contract, and the Track-A hybrid (platform
truth + broker authority) are all coherent picks with rejected
alternatives properly recorded. The `F-15-x` dispositions are honest —
`F-15-2` and `F-15-12` correctly remain implementation/host-gated. No
self-ratification, no code, no ABI numbers allocated.

However, four specification defects must be amended before this design can
be ratified. Each is a correctness-of-contract defect, not a style issue:

- **R-16-1 — §3.2 destroy preflight is self-contradictory.** The text
  reads "it sets `Quiescing`, releases the lock, and returns `Err` with
  **zero mutation**" while also requiring "the caller must call
  `DmaDomain::quiesce` first". Setting `Quiescing` is a mutation, and a
  domain parked in `Quiescing` without the quiescence work having run is
  a state the machine has no specified exit from. Pick exactly one:
  (a) refuse-with-zero-mutation — `destroy` on a non-`Quiesced` domain
  returns `Err` and mutates nothing; `quiesce` is the separate required
  verb (recommended — it mirrors R0.5 §9.4 where the operation refuses
  and the holder performs the cooperative stop); or (b) `destroy`
  initiates quiescence — then the in-flight `Quiescing` semantics, the
  bounded-wait/retry rule, and the failure transition must be specified,
  and the "zero mutation"/"caller must quiesce first" wording removed.
  Whichever is picked, the state machine must show how `Quiescing` is
  entered, how it exits, and what an abandoned `Quiescing` means.
- **R-16-2 — `SYS_DMA_DOMAIN_DESTROY` diverges silently from the ratified
  no-destroy-verb rule.** The R0.5 contract deliberately has no destroy
  syscalls: object destruction is capability lifecycle — `CNode::revoke`
  on the cap revokes the CDT subtree and the §9-composed teardown pass
  reclaims the object. §2.6 must either drop the verb (revocation is the
  destroy path; `SYS_DMA_DOMAIN_QUIESCE` stays as the explicit
  cooperative pre-verb — the `SYS_VCPU_PAUSE` analogue) or carry an
  explicit, justified deviation explaining why `DmaDomain` needs an
  explicit destroy and how it composes with CDT-scoped reclamation.
- **R-16-3 — the §3.2 quiescence gate is caller-trusted, not
  kernel-enforced.** Step 1 of `quiesce` makes "caller (or broker) has
  stopped the device" a precondition the kernel cannot verify; a lying or
  buggy caller leaves the device issuing DMA and the subsequent IOTLB
  flush races new translations — the domain can then be freed under live
  DMA, the exact UAF shape §9 exists to prevent. Specify the
  kernel-enforced ordering: quiesce first re-points the device's
  DTE/context to the blocked table (the §6.6 detach mechanism), then
  issues the domain-scoped IOTLB invalidation, then polls the bounded
  completion — after which further device DMA faults against the blocked
  context are expected, not fatal. Specify how a fault raised while the
  domain is `Quiescing` interacts with the §4 storm-budget contract
  (e.g., `Quiescing` + fault → `Quarantined` is an acceptable terminal;
  it must not deadlock the teardown). The caller's bus-master stop may
  remain a cooperating precondition but cannot be the gate.
- **R-16-4 — A16-D-5 is not perms-aware (authority amplification).**
  "`WRITE` or `GRANT` on every backing `Frame`" lets a GRANT-only holder
  (delegatable, non-writable) map a frame with device-*writable* perms —
  the device gains a write authority the caller never had. The rule must
  be conditioned on the requested DMA perms: device-readable requires
  `READ` on the `Frame`; device-writable requires `WRITE`; `GRANT` alone
  authorizes delegation of mapping rights, not the mapping itself. Amend
  §2.5 and the §7 A16-D-5 row.

Advisory (non-blocking, fold into the 16.5 pass):

- §2.3: state the creation bound explicitly — creation is not mint-once;
  it is bounded by registry capacity (fail-closed `CapacityFull`), and
  revocation of the source cap revokes every child `DmaDomain` cap via
  CDT.
- §4.2/§4.5: name the device-quarantine action (DTE/context re-point to
  the blocked table) as an explicit step of fault processing — it is
  currently implied by "domain-kill + device quarantine" but never stated.

Re-verdict path: a **16.5 amendment step** lands R-16-1..4 (and the two
advisories) into this document; the re-verdict on the amended design is
the architect's. R0.6 remains UNRATIFIED.

### Re-verdict detail — 2026-09-09 (second review, post-16.5)

The 16.5 amendments landed correctly:

- **R-16-1** — refuse-with-zero-mutation preflight; `Quiescing` is
  transient, entered only by `quiesce`, exits only to `Quiesced` or
  `Quarantined`. Verified §3.2.
- **R-16-2** — `SYS_DMA_DOMAIN_DESTROY` removed; destruction is the
  ratified `CNode::revoke` → CDT → §9 path; `SYS_DMA_DOMAIN_QUIESCE` is
  the cooperative pre-verb. Verified §2.4/§2.6.
- **R-16-3** — quiescence is kernel-enforced (DTE/context re-point →
  domain-scoped flush → bounded poll); caller bus-master stop demoted to
  cooperating precondition; `Quiescing` + fault → `Quarantined`
  specified. Verified §3.2/§4.2.
- **R-16-4** — A16-D-5 is perms-aware; `GRANT`-alone no longer authorizes
  a mapping. Verified §2.5/§7.
- Both advisories landed (creation bound §2.3; explicit device-quarantine
  step §4.1/§4.5).

One residual defect introduced by the amendment cycle is corrected by the
verdict itself:

- **A-16-5 — `Quarantined` teardown eligibility.** As amended, the §3.2
  preflight accepts only `Quiesced`, and §4.2 gives `Quarantined` no
  exit — so a quarantined domain could never be reclaimed and §4.7's
  "revoke and recreate" recovery would be impossible. The clause: the
  teardown preflight accepts `Quiesced`, **or** `Quarantined` *with
  containment confirmed* — i.e., the domain records whether the device
  re-point to the blocked table and the domain-scoped IOTLB flush
  completed before quarantine was declared (true on the §4.5 fault path
  when steps 2–3 succeed; true mid-`Quiescing` after step 1–2 succeed).
  A `Quarantined` domain *without* confirmed containment may still have a
  device referencing its second-level root — the object is kept as a
  visible bounded leak and teardown refuses (the §9.6 / F-14-A rule), so
  reclaim is never a UAF. `Quarantined` remains terminal for active use
  either way. Landed in §3.2, §4.2, §4.7 by this verdict.

With R-16-1..4 verified and A-16-5 applied, the design is ratified as the
R0.6 contract baseline: **RATIFIED-AMENDED**. Downstream gates that this
verdict does NOT unlock: implementation of the `DmaDomain` surface and
per-device DTE programming (`F-15-2`), the Track-A deliverables
(`IommuAssignmentPolicy`, `DeviceBroker` wiring, BDF identity), ABI
number allocation for the §2.6 proposed syscalls, and real hardware
evidence (`F-15-12`). Passthrough, device assignment, and
`iommu-program-confirm` remain forbidden.

---

## 1. Design principles

1. **Composition with R0.5 §9.** Every IOMMU/DMA-domain rule must compose with the existing typed teardown rank, park/quiescence gate, hardware-teardown ordering, fail-closed quarantine, and delegation-scoped ordering of R0.5 §9.
2. **ADR-0001.** Object identity for `DmaDomain` is `object_ref` plus CDT node, never CPtr. Internal references use index-plus-generation.
3. **ADR-0002.** Revoking a delegated `DmaDomain` cap prevents future operations through it but does not by itself unmap the IOVA ranges. Reclamation is wholesale at `DmaDomain` free, which cannot run while any valid delegated cap references it.
4. **ADR-0005 (least privilege).** CPUID-style discovery is free; `DmaDomain` creation is gated on a `VirtioDevice` or `Vm` cap with the appropriate authority.
5. **ADR-0010.** Any fault notification sent to a Ring-3 owner is limited to `word0 + label + caps` and may never carry authority the owner did not already hold.
6. **Fail-closed defaults.** A hardware or lifecycle failure quarantines the object rather than silently reclaiming or continuing.
7. **No self-ratification.** This document is a proposal. Implementation, ABI allocation, and ratification are later gates.

---

## 2. DQ-1 — DMA capability mediation

### 2.1 Resolution

The design picks a **hybrid of audit options 2 and 3**: a new capability-mediated `DmaDomain` object family, whose mappings are backed by `Frame` caps held by the caller. This gives the CSpace/CDT lifecycle of option 2 and the memory-authority discipline of option 3.

- `DmaDomain` is a new typed kernel object and a new `CapType` (**PROPOSED, number unallocated** — A16-D-1). It is a **sibling** of `Vm`, `Vcpu`, and `GuestMemory`, not a child of `Vm`.
- The `DmaDomain` object owns an IOVA → HPA second-level page-table root and a set of device attachments.
- `CapType::DmaBuffer` is **optional / deferred** in this design; a DMA buffer is represented by a `Frame` cap whose owner has pinned/granted it for DMA. If the architect later wants a distinct `DmaBuffer` cap, it is A16-D-2 (PROPOSED, number unallocated).

### 2.2 Object identity

- Identity follows ADR-0001: the kernel object is referenced by `object_ref` and a generation counter; the user-visible cap is a CPtr to a CSpace slot. The `IommuManager` table stores an index, not a CPtr.
- The object is created in a kernel registry (`DmaDomainTable`). The first cap is minted into the caller's CSpace as a CDT child of the source cap.

### 2.3 Creation right

`DmaDomain::create` requires `WRITE` on one of:

- a `CapType::VirtioDevice` cap (the device-family grant), or
- a `CapType::Vm` cap that the caller holds with the device/virtualization authority.

The new `DmaDomain` cap becomes a CDT child of the source cap. This satisfies ADR-0005 (object creation is gated) and keeps the authority chain explicit.

Creation is **not mint-once**: it is bounded by the kernel `DmaDomain` registry capacity. If the registry is full, `DmaDomain::create` returns a fail-closed `CapacityFull` error. Revocation of the source cap (e.g., `CNode::revoke` on the `VirtioDevice` or `Vm` cap) revokes every child `DmaDomain` cap via the CDT subtree; no orphan `DmaDomain` cap can outlive its source.

### 2.4 Rights mask

The existing `READ|WRITE|GRANT|REVOKE` vocabulary is used. `EXECUTE` carries no meaning and is rejected on mint (A16-D-4).

| Right | Meaning on `DmaDomain` |
|---|---|
| `READ` | Inspect domain state, IOVA mappings, fault status, attached devices. |
| `WRITE` | Map/unmap authorized IOVA ranges, attach/detach a device, quiesce the domain. |
| `GRANT` | Mint a child `DmaDomain` cap with a restricted IOVA window or restricted device list. |
| `REVOKE` | Initiate quiesce or revoke the cap; revocation is the destruction path through the §9 teardown pass. No explicit destroy syscall. |

#### 2.4.1 Amendment A-19-4 — created-cap rights are intersected with the authority (Phase-19 ruling, 2026-09-11)

The vocabulary table above is unchanged. This amendment constrains the rights
on a **newly created object's first capability** (any creation site):
`family_mask(type) ∩ authority_rights` for `READ`/`WRITE`/`GRANT`, plus
`REVOKE` unconditionally (self-scoped destruction must never be
unavailable to the creator), with `EXECUTE` excluded from the
intersection and governed by the family mask (`A16-D-4` still rejects it
for `DmaDomain`). A write-only authority therefore mints a
non-delegable, non-quiescing domain cap — least privilege per ADR-0005.
Bootstrap roots carry `ALL`, so the boot path is unchanged.

### 2.5 Frame-cap authorization for mappings

- `DmaDomain::map` requires `WRITE` on the `DmaDomain` cap and, on every backing `Frame` cap, the right that matches the requested DMA permissions (A16-D-5):
  - a device-**readable** mapping requires `READ` on the `Frame`;
  - a device-**writable** mapping requires `WRITE` on the `Frame`;
  - `GRANT` on a `Frame` authorizes delegating the *right to map* that `Frame` to another `DmaDomain`, but it does **not** authorize the mapping itself.
- The kernel holds an internal reference to each mapped `Frame` (or a copy of the `Frame` cap inside the mapping record) so the `Frame` cannot be reclaimed while it is mapped.
- The broker-provided G3 fixed DMA window is represented as a set of `Frame` caps minted to the VMM by the broker. The VMM may map them into the `DmaDomain` with the same perms-aware rule.

### 2.6 Proposed syscalls (numbers unallocated)

Because no ABI numbers may land in code yet, the design records the surface as **PROPOSED** with `TBD` constants.

There is **no `SYS_DMA_DOMAIN_DESTROY`**. Object destruction follows the ratified R0.5 no-destroy-verb rule: a `CNode::revoke` on the `DmaDomain` cap revokes its CDT subtree and the existing §9-composed teardown pass reclaims the object. `SYS_DMA_DOMAIN_QUIESCE` is the explicit cooperative pre-verb (the `SYS_VCPU_PAUSE` analogue) that the holder must call before revocation can succeed.

Proposed syscalls:

- `SYS_DMA_DOMAIN_CREATE` (parent_cap, broker_authority_token)
- `SYS_DMA_DOMAIN_QUIESCE`
- `SYS_DMA_MAP` (domain, iova, frame_cap, len, perms)
- `SYS_DMA_UNMAP` (domain, iova, len)
- `SYS_DMA_ATTACH` (domain, device_id)
- `SYS_DMA_DETACH` (domain, device_id)
- `SYS_DMA_GET_FAULT` (domain)

### 2.7 Rejected alternatives

- **Option 1 — broker-only DMA authority:** keeps DMA outside the CSpace/CDT revocation fabric. Rejected because it cannot close F-15-1 (no `DmaDomain` cap) or F-15-4 (no CSpace lifecycle) and provides no delegation-scoped ordering.
- **Option 4 — `VirtioDevice` as the DMA cap:** reuses one cap for both device ownership and VM authority. Rejected because it conflates two distinct authorities and makes multi-device domains and independent domain teardown awkward.

### 2.8 Gap disposition

- Design-closed: **F-15-1** (no `DmaDomain` cap), **F-15-4** (CSpace lifecycle), **F-15-6** (map/unmap exposed through capabilities).
- Still implementation-gated: **F-15-2** (per-device DTE programming — the contract is defined in §2.6 and later sections, but the actual AMD/Intel backend code is not yet written).

---

## 3. DQ-2 — Domain lifecycle inside R0.5 §9

### 3.1 Teardown-rank placement

`DmaDomain` is a new typed object with its own teardown rank. The proposed sequence extends the R0.5 §9.3 table by inserting `DmaDomain` after `Vm` and before `GuestMemory`:

```text
Untyped (0) → Vcpu (1) → Vm (2) → DmaDomain (3) → GuestMemory (4) → residual (5)
```

The numeric labels are implementation-defined; the relative order is the contract (A16-D-6). `DmaDomain` is freed before `GuestMemory` so that IOMMU mappings to `Frame`s are removed before `GuestMemory` teardown could drop `Frame` references. Both objects hold `Frame` references, so this is a conservative ordering rather than a strict dependency.

### 3.2 Quiescence gate (the §9.4 park-latch analogue)

A `DmaDomain` carries a lifecycle state:

```text
Created → Active → Quiescing → Quiesced → (revoked / freed)
                  \-> Faulted → Quarantined
                  \-> Quiescing -> Quarantined
```

- **Quiescence** is the DMA-domain analogue of the vCPU park gate. Before a `DmaDomain` can be reclaimed, the domain must be in `Quiesced` state — or in `Quarantined` **with containment confirmed** (see A-16-5 in §4.2).
- **Destroy preflight is refuse-with-zero-mutation.** The teardown pass (triggered by `CNode::revoke` on the last valid `DmaDomain` cap) checks the domain state under the domain object lock. If the state is not `Quiesced` and not teardown-eligible `Quarantined` (containment confirmed per §4.2 / A-16-5), the pass returns `Err("DmaDomain not quiesced")` and leaves the object **unchanged** — it does not set `Quiescing`, it does not unmap, and it does not free. The caller must call `DmaDomain::quiesce` first and then retry the revocation (A16-D-7, R-16-1).
- **`DmaDomain::quiesce` is kernel-enforced.** The kernel does not trust the caller's claim that the device has stopped issuing DMA. `quiesce` performs, in order, under the domain object lock (R-16-3):
  1. **Re-point each attached device DTE (AMD) or context entry (Intel) to the global blocked context.** This is the same detach mechanism as §6.6. After this step, further device DMA is either blocked at the root table or faults; it cannot install new translations.
  2. **Issue a domain-scoped IOTLB invalidation** (per-domain invalidation is the design requirement; see §5.2 for the global-flush fallback).
  3. **Poll the bounded completion** (completion store / command-buffer completion bit).
- The caller may also stop the device's bus-mastering as a cooperating precondition, but that is **not the gate**. The kernel's DTE re-point + IOTLB flush is the gate.
- On success, the domain moves to `Quiesced`. On failure (fault raised during `Quiescing`, flush timeout, device context not accepted) it moves to `Quarantined` and the caller is notified; free is not attempted.
- `Quiescing` is a **transient** state with no allowed abandonment. It is entered only by `quiesce`, and it exits only to `Quiesced` (success) or `Quarantined` (any failure). If the `quiesce` caller is interrupted, the kernel still completes the `Quiescing → Quiesced` or `Quiescing → Quarantined` transition before the call returns; there is no orphan `Quiescing` state.
- A fault raised while the domain is `Quiescing` does not wait for quiescence to complete; it immediately moves the domain to `Quarantined` and stops the quiesce attempt. This is fail-closed and prevents a deadlock between teardown and a faulting device (R-16-3).
- No blocking is allowed inside `CAP_SPACE`; the preflight refuses and the caller retries, exactly as R0.5 §9.4.

#### 3.2.1 Amendment A-19-1 — kernel-initiated deferred quiesce when the last cap is revoked (Phase-19 ruling 2, 2026-09-11)

The refuse-with-zero-mutation preflight above presupposes a live caller
who can be told "quiesce first". When the **last valid cap** to a domain
is revoked, no such caller remains — the refusal would manufacture an
unquiesceable, unreclaimable object. This amendment narrows §3.2 without
changing the caller-visible fast path:

- `destroy_cspace` and every non-last revoke keep the
  refuse-with-zero-mutation contract verbatim (R-16-1): a live caller
  exists to be told "quiesce first".
- When the last valid cap is revoked and the domain is not
  teardown-eligible, the object is *retained* (never an error —
  `SYS_CNODE_REVOKE` reports `SYS_ERR_RECLAIM_RETAINED`) and the kernel
  performs the §3.2 quiesce sequence itself, from a deferred
  non-`CAP_SPACE` context: claim the generation-exact entry under
  `CAP_SPACE`, release, run the (software-only) quiesce body, reacquire,
  revalidate, then free. Drains run at the ratified opportunistic points
  (top of `SYS_CNODE_REVOKE` / `SYS_PROCESS_EXIT`), never from a reclaim
  pass or an IRQ handler.
- The hardware body (per-device DTE/context re-point, domain-scoped IOTLB
  flush, bounded completion poll) is **deferred-hardware** behind open
  item G-19-1: it requires an IF=1 non-IRQ reclaim-thread context and is
  re-adjudicated before any `iommu-program` enablement. Without a
  backend, attached devices are unprovable and the quiesce fails closed to
  unconfirmed `Quarantined` (bounded, visible leak).

##### 3.2.1 Addendum R-20-1 — reclaim execution context model (Phase-20 ruling, 2026-09-12)

G-19-1 is adjudicated. The ratified model for the hardware quiesce body
is a **dedicated kernel reclaim thread**: a kernel-owned execution
context, scheduled like any TCB, that owns the unlocked quiesce body.

- **Caller-side drain points keep claim + enqueue only.** The
  opportunistic drains (top of `SYS_CNODE_REVOKE` / `SYS_PROCESS_EXIT`)
  claim the slot-keyed `PENDING_RECLAIM` entry under `CAP_SPACE`, enqueue
  it for the reclaim thread, and return — they never run the body.
- **The reclaim thread runs IF=1, non-IRQ.** It is the legal context for
  the hardware body: DTE/context re-point, domain-scoped IOTLB flush,
  and the bounded completion poll — a context where interrupts are
  enabled and a bounded poll is lawful.
- **Revalidation stays generation-exact.** After the unlocked body the
  reclaim thread reacquires `CAP_SPACE` and re-observes the completion
  record generation-exactly (same `slot_matches_handle` discipline as
  REV-06); a stale-generation entry is a no-op, never a blind free.
- **The software-only body remains legal in today's drain context** —
  nothing in this addendum forces the thread to exist before hardware
  work lands.

**Rejected alternatives** (recorded, do not resurrect without a new
ruling):

- *Blocking bounded poll inside the caller's syscall context.* x86
  syscall entry runs with IF masked (`SF_MASK`); enabling IF mid-syscall
  invades a context that was not designed for interrupt re-entry.
- *A softirq/deferred-work layer.* This kernel has no such layer and
  inventing one for a single consumer is unjustified complexity.
- *Polling under `CAP_SPACE`.* Forbidden verbatim by §3.2 ("no blocking
  is allowed inside `CAP_SPACE`") — it would also re-serialize all
  capability traffic behind hardware timing.

**Status:** design ratified; implementation **DEFERRED** to the phase
that enables `iommu-program` (building the thread today would be
speculative — the software body is already legal). Any `iommu-program`
enablement must implement this context first; the drain-points' contract
then narrows to claim + enqueue.

### 3.3 §9.6-analogue hardware teardown

After the quiescence gate, `DmaDomain` free executes in order:

1. Unmap all recorded IOVA ranges.
2. Flush the IOTLB for this domain.
3. Remove each attached device entry from the device table (or re-point it to the global blocked context, which is already the post-quiesce value). This is the final detach.
4. Free the second-level page-table root and table pages.

If any hardware step fails (DTE write not accepted, flush timeout, device context still live), the domain transitions to `Quarantined` and **the object is not freed**. This is a visible, bounded leak rather than a UAF, mirroring R0.5 §9.6 and the F-14-A lesson.

### 3.4 Delegation-scoped ordering

- A `DmaDomain` cap minted into a sub-component's CSpace is a CDT child of the delegating cap (ADR-0001). When the delegating CSpace is torn down, the subtree is revoked and the child cap becomes invalid.
- A delegated cap does not pin the `DmaDomain` object. The object is freed only when the last valid CDT reference is gone.
- A `DmaDomain` free cannot run while any valid delegated cap references it, because the reference predicate counts only valid CDT nodes (ADR-0002; §9.8.3 pattern of R0.5).

### 3.5 Rejected alternatives

- **Option 2 — internal `Vm` lifecycle extension:** would make `DmaDomain` a sub-object of `Vm`. Rejected because `DmaDomain` is used by device drivers and VMMs that are not tied to a single `Vm`, and because the policy skeleton already states it is not a child of `Vm`.
- **Option 4 — never-free global `DmaDomain`:** the current de-facto. Rejected outright as a leak, not a lifecycle.

### 3.6 Gap disposition

- Design-closed: **F-15-4** (`DmaDomain` is a CSpace/CDT object with teardown rank), **F-15-5** (lifecycle inside §9 resolved), lifecycle half of **F-15-10** (quarantine on teardown failure defined).
- Still implementation-gated: **F-15-2** (actual DTE/context detachment code), **F-15-7** (invalidation-scope contract is addressed in §3.2 and §5.5).

---

## 4. DQ-3 — Fault/recovery contract

### 4.1 Resolution

The fail-closed default is **domain-kill + device quarantine on the first fault**. This matches the Phase-3 blocked-DTE model and the F-14-A lesson: a faulting device must not continue uncontrolled DMA.

The device-quarantine action is explicit: the kernel **re-points the faulting device's DTE (AMD) or context entry (Intel) to the global blocked table** before the domain is moved to `Quarantined`. This stops the device from installing new translations and makes further DMA from that device fault against a safe, already-loaded blocked context.

### 4.2 Domain/device state machine

```text
Created -> Active -> Quiescing -> Quiesced -> (revoked / freed)
            |           |
            |           +-> Quarantined (quiesce failure or fault during Quiescing)
            |
            +-> Faulted -> Quarantined (terminal for active use)
```

- `Active → Quiescing` is entered only by `quiesce`.
- `Quiescing → Quiesced` is the success path.
- `Quiescing → Quarantined` happens on any failure (fault raised during quiescence, IOTLB flush timeout, device context not accepted). It is an acceptable terminal that stops the quiesce attempt and prevents teardown deadlock (R-16-3).
- `Active → Faulted → Quarantined` is the first-fault path: the domain moves to `Quarantined` once the fault is processed and the device context has been re-pointed to the blocked table.
- `Quarantined` is **terminal for active use**. The owner may revoke the cap and create a new domain; there is no automatic return to `Active`.
- **A-16-5 — `Quarantined` teardown eligibility.** The domain records whether *containment was confirmed*: every attached device's DTE/context was successfully re-pointed to the blocked table and the domain-scoped IOTLB flush completed before quarantine was declared (true on the §4.5 fault path when steps 2–3 succeed; true mid-`Quiescing` when §3.2 steps 1–2 already succeeded). The §3.2 teardown preflight accepts `Quiesced`, or `Quarantined` **with containment confirmed** — teardown then proceeds through §3.3, whose steps are idempotent-safe on an already-contained domain. A `Quarantined` domain *without* confirmed containment may still have a device referencing its second-level root: the object is kept as a visible bounded leak and teardown refuses — the R0.5 §9.6 / F-14-A rule, never a silent free.

### 4.3 Fault observation

- The kernel observes IOMMU faults by polling the IOMMU fault registers (the current `fault.rs` path) or, if an interrupt path is later wired, by consuming a dedicated IOMMU-fault interrupt.
- Intel: read `FSTS` and `FRCD` (`intel_vtd.rs:513-519` evidence). AMD: read `STATUS` and event log head/tail (`amd_vi.rs:350-353` evidence).
- The first fault is recorded with source ID / device ID, IOVA, and reason code. Subsequent faults increment a `fault_count` until the domain is quarantined.

### 4.4 Fault-storm budget

- The default budget is **one fault per domain** (A16-D-8). A single DMA fault quarantines the domain. This is the safest fail-closed default.
- The budget is a domain property set at creation; the design permits a higher budget only for diagnostic/development profiles, never by default.
- A small, fixed-size circular fault log (e.g., 4 entries) is retained for post-mortem diagnosis. The first fault is never overwritten until the domain is quarantined.

### 4.5 Ack/clear ordering

1. Read fault record(s).
2. Re-point the faulting device DTE (AMD) or context entry (Intel) to the global blocked table. This is the device-quarantine action; it must happen before the IOTLB flush so the device cannot install new translations while the domain is being quarantined.
3. Issue a domain-scoped IOTLB invalidation to flush cached translations for the faulting device/domain.
4. Log the record(s) in the domain's fault log.
5. Write the clear bit (Intel: write-1-to-clear on `FRCD`; AMD: advance event log tail and write completion store).
6. If any step fails, quarantine the domain and preserve the object; do not free.

The log must happen before the clear so that a lost fault cannot be hidden. The device-quarantine re-point and IOTLB flush must happen before the clear so a faulting device cannot continue DMA while the fault is being acknowledged.

### 4.6 Owner notification

- The owner may register a `Notification` object (a capability already held) to receive an asynchronous fault message.
- The notification carries only `word0` (fault reason code) and `label` (domain / source hint). It carries **no capability slots** and grants **no authority** (ADR-0010 and ADR-0005).
- A `READ` on the `DmaDomain` cap allows polling the fault status (`DmaDomain::get_fault`).
- The notification path does not itself quarantine the device; the quarantine decision is made by the kernel at fault time.

### 4.7 Recovery path

- **Quarantined is terminal.** The owner revokes the `DmaDomain` cap (which runs the §9 teardown pass once the domain is `Quiesced` or teardown-eligible `Quarantined` per §4.2 / A-16-5), corrects the cause, and creates a new one. A `Quarantined` domain whose containment could not be confirmed is retained as a bounded leak — the §9.6 rule — and recovery for its resources is deferred, not faked. This is the fail-closed contract.
- A `Faulted` (not yet `Quarantined`) state may, in a future implementation, allow a carefully ordered sequence: `quiesce` → `unmap` all faulting ranges → `clear_fault` → `quiesce` → return to `Quiesced`. This path is **not required** by the design and is deferred; the only guaranteed recovery is recreate.

### 4.8 Rejected alternatives

- **Option 2 — domain-kill, device stays current:** leaves the device context pointing at a removed root, so the device continues to fault. Rejected as unsafe.
- **Option 3 — notify-and-continue with fault budget:** would allow the device to continue faulting until a budget is exhausted. Rejected for the default because it tolerates uncontrolled DMA while the owner is notified.
- **Option 4 — synchronous fault handler:** the device waits for a Ring-3 response before resuming. Rejected as high-latency and as a potential denial-of-service path.

### 4.9 Gap disposition

- Design-closed: **F-15-8** (fault handler / response policy), **F-15-11** (recovery path), quarantine-policy half of **F-15-10**.
- Still implementation-gated: the actual fault-log wiring, register clear, and interrupt handler.

---

## 5. DQ-4 — Interrupt-remapping boundary and F-15-7 invalidation scope

### 5.1 Resolution: IR is a precondition for assignment

The design picks **default-deny** for interrupt remapping (A16-D-10):

- A device may be attached to a `DmaDomain` **only if** the IOMMU supports and has enabled interrupt remapping (IR) and the device has been entered in the IR table.
- If IR cannot be enabled for a unit, device assignment to a non-broker domain is refused.
- `program_blocked_unit` and any future `program_assigned_domain` must check `ECAP.IR` (Intel) and `IVInfo`/`EFR` (AMD) before setting `GCMD.IRE` or `IntRemapEn`.

### 5.2 Documented exception: the G3 fixed DMA window

- The existing broker-mediated G3 fixed DMA window (`G3_DMA_VADDR_BASE`, `virtio/handoff.rs`) is not a passthrough/assignment path. It may continue to operate with DMA translation only and untranslated MSI/MSI-X.
- This is a **known bypass** and must be recorded as host-gated. It is allowed only because the kernel's host interrupt handler mediates the device's interrupts and injects them to the guest; the device is not directly assigned.
- This exception does **not** apply to any `DmaDomain` with device assignment.

### 5.3 What the VirtIO MSI/MSI-X path must assume

- For the G3 fixed window, the VirtIO transport (`virtio/transport.rs`) continues to write queue IOVAs to the device BAR; it does not program MSI/MSI-X address/data, and it does not require IOMMU IR.
- For any assigned device, the MSI/MSI-X message address and data must be routed through the IOMMU IR table. The VMM must ensure the device's MSI address is an IR-indexed address, not a raw host physical/bus address.

### 5.4 IR enablement sequence (design-level)

1. Probe `ECAP.IR` (Intel) or `IVInfo` / `EFR` (AMD).
2. If supported, allocate and zero the IR table.
3. Program the IR table base into the IOMMU.
4. Set `GCMD.IRE` (Intel) or `IntRemapEn` (AMD) only after the table is valid.
5. Add the device to the IR table before `attach_device` returns.

Any step failing quarantines the unit or the domain.

### 5.5 F-15-7 — IOTLB invalidation scope

The design resolves **F-15-7** at the contract level (A16-D-11):

- `DmaDomain::unmap` and `DmaDomain::quiesce` must issue an IOTLB invalidation that **names the domain** and, when the hardware supports it, **the IOVA range**.
- The invalidation completion must be polled with a bounded timeout.
- **Global IOTLB flush** is acceptable only as a fallback for hardware that does not support per-domain invalidation, or for the initial boot blocked-domain setup.
- For assigned `DmaDomain`s, the contract is per-domain/IOVA invalidation. The implementation must not rely on global flush as the default for correctness or performance.

### 5.6 Rejected alternatives

- **Option 2 — untranslated MSI with DMA translation only as the default:** would make the known bypass the default for all assigned devices. Rejected for passthrough because it breaks DMA-isolation for interrupts.
- **Option 3 — guest-virtualized interrupts as the default:** a host-side interrupt handler injects virtual interrupts. Rejected as the primary path because it adds a host-side switch and does not address the IOMMU bypass directly; it may be a future fallback.
- **Option 4 — IR-first passthrough that enables IR globally before any device is assigned:** would require IR for the G3 fixed window, which the current VirtIO path does not support and which is unnecessary for that path. Rejected as over-broad.

### 5.7 Gap disposition

- Design-closed: **F-15-9** (IR precondition), **F-15-7** (invalidation scope contract).
- Still implementation-gated: IR table allocation and programming, per-device IR entry, and per-device DTE programming (F-15-2, F-15-12).

---

## 6. DQ-5 — Track-A prerequisites and assignment contract

### 6.1 Resolution

The design picks the **hybrid platform-truth + broker-authority option** from the audit (A16-D-12). A device may be attached to a `DmaDomain` only when all of the following are true.

### 6.2 Predicate 1: firmware IOMMU coverage

- `platform/iommu_wiring.rs:121-128` `resolve_protection` must return `Covered(id)` for the `DeviceId`.
- The device must be in the scope of exactly one IOMMU unit. Multi-scope reduction (`materialize_iommu_units`, `iommu_wiring.rs:93-104`) must not leave the device with no coverage; any ambiguity is resolved fail-closed (`DeviceProtection::Blocked`).
- If the device is `Blocked`, `attach_device` refuses with an explicit assignment error.

### 6.3 Predicate 2: BDF identity and platform ownership

- The `DeviceId` resolves to a unique BDF via `DeviceTree::resolve_device_iommu` (`device_tree.rs:382-395`) and the PCI enumeration tables.
- A new Track-A interface, **`IommuAssignmentPolicy`**, evaluates the device for assignment. The interface is design-level only; its implementation is a Track-A deliverable before any R0.6 implementation phase.
- `IommuAssignmentPolicy` input: the `DeviceId`, BDF, segment, bus, `pci_enumeration.rs` extended-capability snapshots (ACS, ARI, ATS, SR-IOV, PRI, PASID), and the bridge/peer topology.
- `IommuAssignmentPolicy` output: `Assignable`, `AssignableWithPeerGroup`, or `Blocked`. A `Blocked` result refuses the assignment.

### 6.4 Predicate 3: broker authority

- The caller must present a broker-issued `DmaDomainAuthority` (or a future `DeviceBroker` `ResourceBundle`) that binds the device attachment token, the memory domain, and the authorized IOVA ranges.
- The broker is the owner of the `may-be-assigned` predicate: it certifies that the caller is the device owner and that the requested memory domain is authorized for this device.
- The existing `DmaDomainAuthority` (`platform/broker/authority.rs:330-335`, `:427`) is the current representative of this authority; the future `DeviceBroker` lifecycle may be the implementation vehicle.

#### 6.4.1 Amendment A-18-1 — authority presentation is cap-mediated; domain identity is broker-token-bound (architect, 2026-09-09, resolving the Phase-18 B1 STOP-report)

The ratified text above says "the caller must present" a
`DmaDomainAuthority`, but never specified how an authority value crosses
the syscall boundary — a `DmaDomainAuthority` is a kernel-internal struct
with no ABI representation, and the `DmaDomainObject` carried no
broker-level domain identity to verify a presentation against. This
amendment supplies the wire. It narrows, not changes, §6.4:

1. **Domain identity.** `SYS_DMA_DOMAIN_CREATE` mints and records a
   broker-level domain identity on the `DmaDomainObject`:
   `broker_token: DmaDomainToken` built from
   `MemoryDomainId::allocate()` → `DmaDomainId::new(..)` →
   `DmaDomainToken::new(id, DmaDomainGeneration::initial())`. Identity
   minting is a pure allocator step and does **not** require the
   `DeviceBroker` instance (which only owns *device-side* issuance).
   The token is immutable for the object's lifetime and is what every
   attachment into this domain must name.
2. **Presentation mechanism.** The §6.4 "presentation" is **cap-mediated**:
   `SYS_DMA_ATTACH_DEVICE(domain_cptr, device_cptr)` takes a `device_cptr`
   naming a non-tagged `VirtioDevice` cap whose `object_ref` indexes a
   live `VIRTIO_DEVICES` handoff entry. That entry already holds the
   broker-issued `DmaDomainAuthority` — so the cap *is* the presentation;
   the kernel resolves the authority internally and **never accepts
   authority data from the caller** (the A-17-a / R-16-3 rule).
3. **Attachment issuance.** On the post-IR success path the broker issues
   the device→domain binding via a new surface
   `DeviceBroker::issue_dma_attachment(device_id, domain_token)`, which
   returns a `DeviceAttachmentToken` whose `domain()` is the *target*
   domain's `broker_token` (single-issuance per device per provisioning
   cycle, generation-bound, same lifecycle gates as
   `deliver_dma_domain`). The domain check
   `attachment.domain() == domain.broker_token` is then structural.
   The kernel-side `DmaDomainAuthority` for the attached device is
   constructed with that token so `AuthorityDomainMismatch` is
   unreachable by construction.
4. **IOMMU-side link.** `DmaDomainObject` records
   `iommu_domain: Option<iommu::domain::DmaDomainId>`, materialized at the
   first *successful* attach under the `iommu` feature chain. Until any
   attach succeeds (always the case in the Phase-18 profile: the §5.1 IR
   precondition fails closed), the field stays `None` and the in-object
   `mappings` record remains the software-level domain state.
5. **Detach.** `SYS_DMA_DETACH_DEVICE` follows §6.6 verbatim; for a
   device never successfully attached it refuses with `InvalidState`; a
   completed detach clears the broker single-issuance flag so the §6.6
   re-assignment rule can pass.

`DmaDomainObject` additionally records `attached_devices` as broker
attachment ids (already present from 18.1) — with A-18-1 the entries are
the ids minted by `issue_dma_attachment`.

#### 6.4.2 Amendment (Phase-19 ruling 7) — token epochs: domain epoch is the registry-slot generation; device attachments carry a per-device cycle epoch (2026-09-11)

This supersedes the minting detail of A-18-1 §6.4.1 item 1
(`DmaDomainGeneration::initial()`); the wire mechanism of §6.4.1 is
unchanged. Closes F-9/F-10/F-11:

1. **Domain token.** The `broker_token` generation is the `DmaDomain`
   registry-**slot generation** (monotone, retire-not-wrap), minted
   before the object is constructed. A token minted by a dead or recycled
   domain instance therefore never equals a live domain's token.
2. **Validation.** `issue_dma_attachment(device, domain, presented)`
   validates the presented `DmaDomainToken` byte-for-byte against the
   live `DmaDomainObject::broker_token()` — forged or stale presentations
   are refused. The §6.6 "already attached elsewhere" guard lives in the
   broker (`attachment_issued`/`attachment_domain`), not only in the
   kernel-side domain scan.
3. **Device token.** The minted `DeviceAttachmentToken` carries the
   device's per-device monotone `attachment_epoch` (bumped by every retire
   path: `clear_dma_attachment`, `revoke_device`,
   `release_provisioned`) in addition to the domain token and its
   generation — a re-issued token is never byte-equal to a retired one.
4. **Detach scope.** The recorded binding is
   `(device, domain, generation)`-scoped: `clear_dma_attachment` accepts
   only the exact token the live attachment was issued against, and the
   domain-side record match requires `attachment_id` **and** the live
   `broker_token()`.
5. **Lifecycle.** `Failed` is terminal (`retire_session` keeps it);
   `revoke_device` is Bound/Active-only; `release_provisioned` is the
   Provisioned→Unprovisioned exit; `Revoked→Provisioned` is the
   documented re-provisioning transition (session generation bumps, every
   prior token and grant is stale).

### 6.5 ACS / peer-group / downstream-port evaluation

- `pci_enumeration.rs:314-315` records `acs_capabilities` and related isolation flags, but does not interpret them. The `IommuAssignmentPolicy` must interpret them.
- A device is refused if:
  - it is behind a downstream port that does not enforce IOMMU translation for peer-to-peer traffic;
  - its `acs_capabilities` indicate that peer forwarding is not disabled;
  - it is in a peer group with another device that is not also being assigned to the same domain;
  - it has active SR-IOV/ARI/ATS/PRI/PASID capabilities that the IOMMU cannot safely disable or scope.

### 6.6 Device re-assignment (F-15-3)

- A device already attached to a `DmaDomain` cannot be attached to a new `DmaDomain` until the previous domain is `quiesced` and `detach_device` has cleared the device context.
- `attach_device` must query the `IommuManager` assignment table and refuse if the device is currently attached to any non-quiesced domain.
- `detach_device` is the inverse of `attach_device`: it re-points the DTE/context entry to the global blocked context, issues a domain-scoped IOTLB flush, polls completion, and removes the in-memory mapping record (A16-D-13).

### 6.7 What Track A must still land

Before any R0.6 implementation phase, Track A must deliver:

- `IommuAssignmentPolicy` interface and its PCI/topology evaluation (design-level contract captured here, code in `kernel/src/platform/`).
- Stable `DeviceId` → BDF identity for re-assignment.
- `DeviceBroker` lifecycle wiring, or an equivalent broker authority path, so `DmaDomainAuthority` is not an isolated type-state object.

#### 6.7.1 Phase-17 Track-A delivery addendum (NOT RATIFIED — implementation status only; architect review 2026-09-09: **CONFORMANT — AS FIXED**, R-17-1 landed by the verdict commit)

The three §6.7 prerequisites were implemented in Phase 17 (branch `hoplite/parion-f1e092d0`, commits following the base `7251df3`):

1. **Stable `DeviceId` → BDF identity** — delivered in Phase 17.1/A1 (commit `4c4527a`). `DeviceAttachmentId` and `DeviceIdentity` now pack the segment-qualified BDF from `DeviceId::Pci(PciBdf)` instead of the manifest index. See `kernel/src/platform/broker/authority.rs` and `kernel/src/platform/interrupt.rs`.

2. **`IommuAssignmentPolicy` interface and PCI/topology evaluation** — delivered in Phase 17.2/A2. The pure evaluator lives in `kernel/src/platform/broker/policy.rs`. It produces the ratified `Assignable` / `AssignableWithPeerGroup` / `Blocked` outputs, covers all §6.2–§6.5 predicates, and is exercised by golden host fixtures in `kernel/tests/r01a-host/src/platform/broker/tests.rs`. It does not call `IommuManager`, does not read PCI config space, and does not write hardware.

3. **`DeviceBroker` lifecycle wiring and `may_be_assigned` gate** — delivered in Phase 17.3/A3. `DeviceBroker::may_be_assigned` in `kernel/src/platform/broker/broker.rs` combines the broker lifecycle predicate (`may-be`) with `IommuAssignmentPolicy::evaluate` (`can-be`) and returns a typed, fail-closed result. The broker is constructed from `PHASE2_STATE` (`spin::Once<Phase2PlatformState>`), giving an honest `&'static` manifest reference and single-owner discipline.

This addendum is documentation, not a design amendment. The ratified §6.1–§6.9 text above is unchanged. None of the §6.7 deliveries enable passthrough, per-device DTE programming, real IOMMU hardware access, or the `DmaDomain` cap/syscall surface; those remain blocked behind the implementation/hardware gates listed in §8.

### 6.8 Rejected alternatives

- **Option 1 — firmware-only scope check:** too weak; does not validate ACS or peer groups, so a device could bypass the IOMMU. Rejected.
- **Option 2 — ACS + peer-group filter without broker authority:** would allow a process that has no device ownership to request assignment if the platform says the BDF is safe. Rejected because ownership must be broker-mediated (ADR-0005).
- **Option 3 — broker lifecycle without platform truth:** would let a broker claim ownership of a device that has no IOMMU coverage or is in an unsafe peer group. Rejected because the platform facts are the hard boundary.

### 6.9 Gap disposition

- Design-closed: **F-15-3** (re-assignment requires quiesce+detach; assignment contract defined).
- Track-A remaining work: `IommuAssignmentPolicy` implementation, `DeviceBroker` lifecycle wiring, stable BDF identity, ACS/peer-group interpretation.
- Still implementation/hardware-gated: **F-15-2** (per-device DTE programming contract defined but not coded), **F-15-12** (real AMD-Vi hardware test evidence).

---

## 7. Named design decisions (A16-D-x)

| ID | Decision | Evidence / rationale | Where used |
|---|---|---|---|
| A16-D-1 | New `CapType::DmaDomain` (PROPOSED, number unallocated) | closes F-15-1, F-15-4 | §2.1, §2.3 |
| A16-D-2 | `CapType::DmaBuffer` optional / deferred (PROPOSED, number unallocated) | a `Frame` cap is sufficient for the first design | §2.1 |
| A16-D-3 | `DmaDomain` creation right derives from `VirtioDevice` or `Vm` cap | ADR-0005 least-privilege | §2.3 |
| A16-D-4 | `DmaDomain` legal rights = `READ\|WRITE\|GRANT\|REVOKE`; `EXECUTE` rejected | no executable semantics for a DMA domain | §2.4 |
| A16-D-5 | Mapping requires `WRITE` on `DmaDomain`; perms-aware `Frame` right (`READ` for device-readable, `WRITE` for device-writable); `GRANT` alone does not authorize a mapping | caller maps only memory it owns | §2.5 |
| A16-D-6 | New teardown rank: `Vcpu -> Vm -> DmaDomain -> GuestMemory -> residual` | IOMMU mappings removed before `GuestMemory` may drop `Frame` references | §3.1 |
| A16-D-7 | Quiescence gate: kernel re-points DTE/context to blocked table, then domain-scoped IOTLB flush, then completion proof; destroy preflight refuses with zero mutation (R-16-1, R-16-3) | replaces §9.4 park latch for in-flight DMA | §3.2, §3.3 |
| A16-D-8 | Fault fail-closed: domain quarantine on first fault; `Quarantined` is terminal | F-14-A lesson, R0.5 §9.6 | §4.2, §4.4 |
| A16-D-9 | Fault notification = `word0 + label`, no caps; storm budget default = 1 | ADR-0010, no authority grant from fault path | §4.5, §4.6 |
| A16-D-10 | Interrupt remapping is a precondition for device assignment; G3 fixed window is a documented bypass | closes F-15-9, honest about existing bypass | §5.1, §5.2 |
| A16-D-11 | IOTLB invalidation must be per-domain/IOVA; global flush is a fallback | closes F-15-7 | §5.5 |
| A16-D-12 | Track-A precondition: `IommuAssignmentPolicy` (platform truth) + `DmaDomainAuthority` (broker authority) | closes F-15-3, A+D-before-passthrough | §6.1, §6.4 |
| A16-D-13 | Device re-assignment requires quiesce and successful detach from the previous `DmaDomain` | closes F-15-3 | §6.6 |

---

## 8. Gap disposition summary

| F-15-x | Design status | Rationale |
|---|---|---|
| F-15-1 | **design-closed** | `CapType::DmaDomain` introduced (A16-D-1). |
| F-15-2 | **implementation/hardware-gated** | per-device DTE/context programming contract defined; AMD `attach_and_program_device` and Intel device-context attach still to implement. |
| F-15-3 | **design-closed** | re-assignment requires quiesce+detach; assignment predicates require `IommuAssignmentPolicy` + broker authority (A16-D-12, A16-D-13). |
| F-15-4 | **design-closed** | `DmaDomain` is a CSpace/CDT object with `object_ref`/CDT identity (A16-D-1, §3.4). |
| F-15-5 | **design-closed** | `DmaDomain` lifecycle inside §9 resolved: rank, quiescence gate, quarantine, delegation-scoped ordering (§3). |
| F-15-6 | **design-closed** | map/unmap/attach are operations on a `DmaDomain` cap (§2.6). |
| F-15-7 | **design-closed** | per-domain/IOVA invalidation required, global flush as fallback (A16-D-11). |
| F-15-8 | **design-closed** | fault handler policy: first fault quarantines, bounded log, ack/clear ordering (§4). |
| F-15-9 | **design-closed** | IR precondition for assignment, documented G3 bypass (A16-D-10). |
| F-15-10 | **partially design-closed** | quarantine-on-failure and quiescence-failure defined; per-device reset/quarantine API still to implement. |
| F-15-11 | **design-closed** | recovery path = recreate; `Quarantined` terminal (§4.7). |
| F-15-12 | **implementation/hardware-gated** | real AMD-Vi / IOMMU hardware test evidence cannot be produced in QEMU/TCG sandbox. |

---

## Phase-18 implementation-status addendum (non-normative — implementation evidence only; ratified body above is verbatim)

> **Status:** implementation landed per ratified contract (software surfaces); hardware steps + real evidence remain host-gated. The post-implementation conformance verdict is the architect's.
> **Scope:** This block records code anchors only; it does not amend the ratified text.

| Ratified clause | Code anchor | Implementation status |
|---|---|---|
| §2.1 `CapType::DmaDomain` (17) + rights mask | `kernel/src/cap/capability.rs`, `kernel/src/cap/space.rs` | Implemented; `EXECUTE` rejected |
| §2.3 creation bound + authority-gated create | `kernel/src/cap/space.rs` `dma_domain_create` | Implemented; `CapacityFull` fail-closed; CDT children |
| §2.4/§2.6 syscalls 60–66 | `kernel/src/syscall/abi.rs`, `shared/src/syscall_abi.rs`, `kernel/src/syscall/mod.rs` | Implemented; 67–69 reserved |
| §2.5 perms-aware `Frame` mapping | `kernel/src/cap/space.rs` `dma_domain_map`/`unmap` | Implemented; `GRANT`-alone not a mapping right |
| §3.1/§3.2 quiesce + teardown rank | `kernel/src/cap/space.rs` `dma_domain_quiesce`, `destroy_cspace` `dma_domains_freed` | Implemented; refuse-with-zero-mutation preflight |
| §4 fault surface + owner notification | `kernel/src/cap/space.rs` `dma_domain_get_fault`, `dma_domain_process_fault` | Implemented; word0+label notification, storm budget |
| §6.4.1 authority presentation (A-18-1) | `kernel/src/cap/space.rs` `dma_domain_attach_device`, `DeviceBroker::issue_dma_attachment` | Implemented; non-tagged `VirtioDevice` cap + `broker_token` binding |
| §6.6 device re-assignment | `dma_domain_attach_device` + `dma_domain_detach_device` | Implemented; detach clears broker issuance |
| §5.1 IR precondition | `dma_domain_attach_device` returns `UnsupportedBackend` | Implemented — no real attach |
| F-15-2 per-device DTE on hardware | `iommu-program` backend | Not implemented — host-gated |
| F-15-12 real AMD-Vi hardware test | — | Not implemented — host-gated |

Host evidence: `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml -- --test-threads=1` → 1057 passed, 0 failed, 19 ignored; 19 merged doctests passed. Production builds (`veridian-kernel`, `veridian-shared`, `iommu`, `iommu-program`) check clean.

---

## Phase-19 implementation-status addendum (non-normative — implementation evidence only; ratified body above is verbatim)

> **Status:** Phase-19 foundation repair landed (`8713271d..427c7405`); external closure verdict **CONFORMANT** (`REVIEW-EXTERNAL-PHASE19-FINAL-2026-09-11.md`, `a7351c6`) — Phase 19 closed. Hardware steps + real evidence remain host-gated; open items are carried (G-19-1, G-19-2, C2-N1, A-18-a, A-18-c — see `PLAN-PHASE19.md` §19.19).
> **Scope:** code anchors only; the amendments above carry the normative deltas (A-19-1, A-19-4, §6.4.2, A-19-5).

| Ratified clause / amendment | Code anchor | Implementation status |
|---|---|---|
| §3.2.1 A-19-1 kernel-initiated deferred quiesce | `kernel/src/cap/space.rs` `PENDING_RECLAIM`/`enqueue_pending_reclaim`, `claim_drain_entry`, `kernel_quiesce_dma_domain_unlocked`, `complete_drain_entry`, `drain_pending_reclaim` | Implemented (software body); slot-keyed queue, claim→release→unlocked body→reacquire→revalidate→free; hardware body deferred behind G-19-1 |
| §3.2 quiesce sequence (caller-driven fast path) | `kernel_quiesce_dma_domain` | Implemented; re-point/IOTLB/poll fail closed to unconfirmed `Quarantined` without a backend |
| §2.4.1 A-19-4 created-cap rights | `kernel/src/cap/capability.rs` `created_cap_rights` | Implemented; used by all five creation groups; bootstrap unchanged |
| §2.6 `SYS_ERR_RECLAIM_RETAINED` (A-19-5) | `kernel/src/syscall/abi.rs`, `shared/src/syscall_abi.rs` (`u64::MAX - 9`, both twins; `abi_gates` value-equality) | Implemented; complete retained accounting; revoke-mode infallible interface |
| §6.4.2 token epochs (F-9/F-10/F-11) | `kernel/src/platform/broker/broker.rs` (`attachment_epoch`, `attachment_domain`, `issue_dma_attachment`, `clear_dma_attachment`, `release_provisioned`, `retire_session`), `kernel/src/dma_domain.rs` (`broker_token`, registry-slot generation), `kernel/src/cap/space.rs` `alloc_dma_domain` | Implemented; both anti-replay epochs live (domain = slot generation, device = monotone cycle); detach (device,domain,generation)-scoped |
| §6.6 detach | `dma_domain_detach_device` | Implemented fail-closed: default profile refuses (`UnsupportedBackend`); the bookkeeping mutation sits behind the re-point proof in the `iommu-program` arm (F-16) |
| §2.6 SYS_DMA_MAP register order (F-6) | `kernel/src/syscall/mod.rs` dispatch + `shared/src/syscall_abi.rs` | Implemented; RDI=domain RSI=iova RDX=frame R10=len R8=perms, pinned in both twins by `abi_gates` |
| F-17 IOMMU register windows | `kernel/src/iommu/intel_vtd.rs`, `amd_vi.rs` (`VtdRegs::map`, `AmdRegs::map`), `kernel/src/platform/graph.rs` | Implemented (feature-gated compile evidence): unaligned base refused in release, masked stored base, OOM propagated, graph slot bound release-asserted |
| F-14/F-15 pi fastpath (off by default) | `kernel/src/ipc/endpoint.rs` `select_max_effective`, `unlink_ordered_already_locked` | Implemented (compile + review evidence): try_lock-only walk; both neighbour locks before any link write |
| F-15-2 per-device DTE on hardware | `iommu-program` backend | Not implemented — host-gated |
| F-15-12 real AMD-Vi hardware test | — | Not implemented — host-gated |

Host evidence at close (`427c7405`): full `r01a-host` suite → 1159 passed, 0 failed, 19 ignored; `r19_*` 89/89; `r06_iommu_b1` 19/19; `abi_gates` 5/5; 19 merged doctests passed; `cargo check` ×5 clean (default, `virtio`, `bringup-self-tests`, `x86_64-unknown-none`, `+component-manifest`). Full matrix in `kernel/logs/solo-integration/r19-19-closure.cmd.txt`.

