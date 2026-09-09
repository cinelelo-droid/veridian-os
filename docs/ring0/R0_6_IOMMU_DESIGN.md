# R0.6 IOMMU / DMA-domain design document

> **Status:** UNRATIFIED — design draft for architect verdict.  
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
| _pending_ | _TBD_ | _TBD_ | _architect fills this row_ |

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

### 2.4 Rights mask

The existing `READ|WRITE|GRANT|REVOKE` vocabulary is used. `EXECUTE` carries no meaning and is rejected on mint (A16-D-4).

| Right | Meaning on `DmaDomain` |
|---|---|
| `READ` | Inspect domain state, IOVA mappings, fault status, attached devices. |
| `WRITE` | Map/unmap authorized IOVA ranges, attach/detach a device, quiesce the domain. |
| `GRANT` | Mint a child `DmaDomain` cap with a restricted IOVA window or restricted device list. |
| `REVOKE` | Destroy or quiesce the domain; initiate teardown. |

### 2.5 Frame-cap authorization for mappings

- `DmaDomain::map` requires `WRITE` on the `DmaDomain` cap and `WRITE` or `GRANT` on every backing `Frame` cap (A16-D-5). The driver/VMM can only map host physical memory it already owns.
- The kernel holds an internal reference to each mapped `Frame` (or a copy of the `Frame` cap inside the mapping record) so the `Frame` cannot be reclaimed while it is mapped.
- The broker-provided G3 fixed DMA window is represented as a set of `Frame` caps minted to the VMM by the broker. The VMM may map them into the `DmaDomain` with the same rule.

### 2.6 Proposed syscalls (numbers unallocated)

Because no ABI numbers may land in code yet, the design records the surface as **PROPOSED** with `TBD` constants:

- `SYS_DMA_DOMAIN_CREATE` (parent_cap, broker_authority_token)
- `SYS_DMA_DOMAIN_DESTROY`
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
Created → Active → Quiescing → Quiesced → Destroyed
                  \-> Faulted → Quarantined
                  \-> Quiescing -> Quarantined
```

- **Quiescence** is the DMA-domain analogue of the vCPU park gate. Before `DmaDomain` free, the domain must be in `Quiesced` state.
- The `DmaDomain::destroy` preflight checks state under the domain object lock. If not `Quiesced`, it sets `Quiescing`, releases the lock, and returns `Err("DmaDomain not quiesced")` with **zero mutation** of the domain. The caller must call `DmaDomain::quiesce` first (A16-D-7).
- `DmaDomain::quiesce` performs:
  1. caller (or broker) has stopped the device from issuing new DMA (e.g., bus-master disabled);
  2. the kernel issues an IOTLB invalidation for this domain (per-domain invalidation is the design requirement; see §5.2 for the global-flush fallback);
  3. the kernel polls a completion store or command-buffer completion bit with a bounded timeout.
- On success the domain moves to `Quiesced`. On failure (device still active, flush timeout, device not responding) it moves to `Quarantined` and the caller is notified; free is not attempted.
- No blocking is allowed inside `CAP_SPACE`; the preflight refuses and the caller retries, exactly as R0.5 §9.4.

### 3.3 §9.6-analogue hardware teardown

After the quiescence gate, `DmaDomain` free executes in order:

1. Unmap all recorded IOVA ranges.
2. Detach each attached device by clearing its DTE (AMD) or context entry (Intel) and pointing it back to the global blocked context.
3. Flush the IOTLB for this domain.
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
- Still implementation-gated: **F-15-2** (actual DTE/context detachment code), **F-15-7** (invalidation-scope contract is addressed in §5.5).

---

## 4. DQ-3 — Fault/recovery contract

### 4.1 Resolution

The fail-closed default is **domain-kill + device quarantine on the first fault**. This matches the Phase-3 blocked-DTE model and the F-14-A lesson: a faulting device must not continue uncontrolled DMA.

### 4.2 Domain/device state machine

```text
Created -> Active -> Quiescing -> Quiesced -> Destroyed
   |         |
   |         +-> Faulted -> Quarantined (terminal for active use)
   |         |
   +---------> Quarantined (hardware teardown / device stop failure)
```

- On a fault: the domain transitions from `Active` to `Faulted`, then to `Quarantined` once the fault is processed.
- During `quiesce` or `destroy`: if the device cannot be stopped or the IOTLB flush fails, the domain moves directly to `Quarantined`.
- `Quarantined` is **terminal for active use**. The owner may destroy the domain and create a new one; there is no automatic return to `Active`.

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
2. Log the record(s) in the domain's fault log.
3. Write the clear bit (Intel: write-1-to-clear on `FRCD`; AMD: advance event log tail and write completion store).
4. If any step fails, quarantine the domain.

The log must happen before the clear so that a lost fault cannot be hidden.

### 4.6 Owner notification

- The owner may register a `Notification` object (a capability already held) to receive an asynchronous fault message.
- The notification carries only `word0` (fault reason code) and `label` (domain / source hint). It carries **no capability slots** and grants **no authority** (ADR-0010 and ADR-0005).
- A `READ` on the `DmaDomain` cap allows polling the fault status (`DmaDomain::get_fault`).
- The notification path does not itself quarantine the device; the quarantine decision is made by the kernel at fault time.

### 4.7 Recovery path

- **Quarantined is terminal.** The owner destroys the `DmaDomain`, corrects the cause, and creates a new one. This is the fail-closed contract.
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
