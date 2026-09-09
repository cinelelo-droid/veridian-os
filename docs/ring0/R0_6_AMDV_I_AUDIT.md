# R0.6 AMD-Vi / common IOMMU audit — Phase 15.1 (A1)

> **Scope:** audit the existing IOMMU surface against the nine `IOMMU_STATE.md`
> pre-translation gates. This is an audit-only phase; no IOMMU enablement,
> map/unmap, passthrough, or new capability/syscall work was performed.
> **Base commit:** `ae019a7` (`hoplite/parion-f1e092d0`, Phase 15.0 + amend).
> **Date:** 2026-09-09.

## Method

Every claim below maps a gate to concrete source anchors with `file:line`
references. Verdicts are `Implemented`, `Partially implemented`, or `Missing`.
`Partially` means at least one prerequisite compiles but the gate cannot be
considered closed. `Missing` means no production surface exists. Named gaps are
`F-15-x` and feed the Phase-16 design doc.

Key feature boundary (checked, not enabled):

- `kernel/Cargo.toml:88-91` declares the chain
  `iommu → iommu-smoke → iommu-program → iommu-program-confirm`. All are OFF
  the default profile.
- `kernel/Cargo.toml:94` makes `virtio` depend on `iommu`; `pci-program`
  (`:95`) depends on `iommu-program`.
- `cargo check -p veridian-kernel --features iommu-program` completed with 0
  errors (warnings only) on the base commit — the sealed `iommu-program` code
  compiles; it is not enabled at runtime unless the feature is explicitly built
  and the boot path calls `iommu::program`.

All hardware runtime claims are host-gated (QEMU/TCG only; no bare-metal
IOMMU/passthrough evidence). Compilation evidence is not runtime evidence.

---

## 1. Inventory of IOMMU anchors

| Area | File | Relevant lines | What it holds |
|---|---|---|---|
| Feature chain | `kernel/Cargo.toml` | 85-104 | `iommu`, `iommu-smoke`, `iommu-program`, `iommu-program-confirm`, `virtio`, `pci-program` dependencies. |
| Common manager / dry-run surface | `kernel/src/iommu/mod.rs` | 1-1018 | `IommuManager`, `IommuUnit`, `DeviceAssignment`, `DmaDomain`, discovery, dry-run and `iommu-program` map/unmap/flush paths, `program_blocked_domains`. |
| Domain object | `kernel/src/iommu/domain.rs` | 1-114 | `DmaDomain`, `DmaDomainState`, `DmaDomainAuthority` binding, `authorize_mapping` gate. |
| Bounds / arithmetic | `kernel/src/iommu/bounds.rs` | 1-91 | Pure `validate_map_range`, `validate_unmap_range`, `page_address` (host-testable). |
| Table ownership metadata | `kernel/src/iommu/tables.rs` | 1-24 | `IommuUnitTables` with `Option<PhysAddr>` per table kind. |
| AMD-Vi backend | `kernel/src/iommu/amd_vi.rs` | 1-492 | IVRS discovery, blocked device-table write, page-table map/unmap/flush, register accessors. |
| AMD encoders (pure) | `kernel/src/iommu/amd_encoding.rs` | 1-204 | Bit-exact DTE, PTE, command-buffer, control-register encoders; `dte_for_domain` selector. |
| Intel VT-d backend | `kernel/src/iommu/intel_vtd.rs` | 1-537 | DMAR discovery, root/context table setup, `program_device_context`, map/unmap/flush, fault register read. |
| Fault / event logging | `kernel/src/iommu/fault.rs` | 1-32 | `log_intel_fault_status`, `log_amd_event_status`. |
| Boot self-test | `kernel/src/iommu/selftest.rs` | 1-215 | Bounded map/unmap/flush round-trip and fault-path poll, gated `iommu-program`. |
| ACPI AMD | `kernel/src/acpi/ivrs.rs` | 69-245 | IVRS/IVHD/IVMD parse. |
| ACPI Intel | `kernel/src/acpi/dmar.rs` | 63-267 | DMAR/DRHD/RMRR parse. |
| Platform IOMMU wiring | `kernel/src/platform/iommu_wiring.rs` | 1-129 | Reduction of firmware IOMMU units into platform `DeviceTree`; fail-closed `resolve_protection`. |
| DMA authority adapter | `kernel/src/platform/broker/authority.rs` | 1-439 | `DmaDomainAuthority`, `DmaDomainToken`, `authorize` range check. |
| VirtIO DMA handoff | `kernel/src/virtio/handoff.rs` | 1-339 | `VirtioDeviceEntry` with `DmaDomainAuthority`, `register_device`, `authorize_range`, `revoke_device`. |
| VirtIO transport | `kernel/src/virtio/transport.rs` | 342-353 | Queue bar writes of `desc_iova`/`avail_iova`/`used_iova`. |
| G3 DMA contract | `shared/src/g3_contract.rs` | 13-18 | `G3_DMA_VADDR_BASE`, `G3_DMA_WINDOW_LEN`. |
| Host tests — bounds | `kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs` | 1-80 | Pure arithmetic regression tests. |
| Host tests — ACPI | `kernel/tests/r01a-host/src/phase3_tests/dmar_ivrs.rs` | 1-401 | DMAR/IVRS golden and negative parse tests. |
| Host tests — AMD encoding | `kernel/tests/r01a-host/src/phase3_tests/amd_encoding.rs` | 1-120 | Bit-exact DTE/PTE/command golden vectors. |
| Host tests — ownership | `kernel/tests/r01a-host/src/phase3_tests/ownership_iommu.rs` | 1-294 | Broker-mediated IOMMU ownership fixtures. |

---

## 2. Gate dispositions

### Gate 1 — exclusive ownership (`ownership exclusivo`)

**Verdict: Partially implemented**

Evidence:

- `kernel/src/iommu/mod.rs:146-151` defines `DeviceAssignment { bdf, domain, state, hardware_programmed }`.
- `kernel/src/iommu/mod.rs:653-684` `assign_device` enforces at most one
  `DeviceAssignment` record per BDF by overwriting the existing record.
- `kernel/src/platform/iommu_wiring.rs:106-128` `DeviceProtection::Blocked` /
  `Covered` reduces firmware IOMMU scope to the platform `DeviceTree`.
- `kernel/src/virtio/handoff.rs:42-65` ties a `VirtioDeviceEntry` to a
  broker-issued `DmaDomainAuthority`.
- `kernel/src/platform/broker/authority.rs:330-335` `DmaDomainAuthority` is a
  copyable, generation-tagged authority binding, not a CSpace capability.
- `kernel/src/cap/capability.rs:147-156` defines `CapType::VirtioDevice = 13`,
  the device-family grant type.
- `kernel/src/vm.rs:20-23` documents that `DmaDomain`/`Device` typestate
  objects remain broker-internal and do **not** appear as capabilities; the
  `VirtioDevice` cap is the consumer-visible grant.

Gaps:

- There is **no** dedicated `CapType` for a `DmaDomain` itself. A `VirtioDevice`
  cap can be the device-family grant (Phase 4) and, under Phase 14, a
  virtualization-authority grant (`vm.rs:20-35`, `capability.rs:147-156`), but
  it is not a general IOMMU domain object. `THREAT_MODEL.md:25` explicitly
  records "sem cap DMA" as the current gap at the IOMMU boundary.
- `assign_device` at `mod.rs:653-684` overwrites the in-memory record but does
  not clear or invalidate the previous hardware context (root/context or DTE).
- `attach_and_program_device` at `mod.rs:867-888` programs the Intel
  root→context path but returns `Ok(())` for AMD (no per-device AMD DTE
  update). This means a device cannot be exclusively bound to a guest domain on
  AMD-Vi today.

**Finding F-15-1 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §2.1 / A16-D-1):** No dedicated `DmaDomain` capability; `VirtioDevice` is the
existing device-family grant, but IOMMU domain ownership and per-device
assignment are broker-mediated and not fully wired to CSpace/CDT lifecycle.

**Finding F-15-2 (implementation/hardware-gated in Phase 16, see `R0_6_IOMMU_DESIGN.md` §6.9/§8):** AMD per-device DTE programming is missing; only a global
blocked table is written.

**Finding F-15-3 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §6.6 / A16-D-13):** Device re-assignment does not tear down the previous
hardware context, so exclusive ownership across domain moves is not enforced at
the IOMMU level.

---

### Gate 2 — domain lifecycle (`domain lifecycle`)

**Verdict: Missing**

Evidence:

- `kernel/src/iommu/domain.rs:27-32` defines `DmaDomainState { Blocked,
  ReadOnlyProbe, GuestCandidate }`.
- `kernel/src/iommu/domain.rs:63-71` `DmaDomain` stores `id`, `state`,
  `second_level_root`, `mappings`, and a broker `authority`.
- `kernel/src/iommu/mod.rs:245-263` `create_blocked_domain` and
  `:461-480` `create_authorized_domain` allocate an in-memory `DmaDomain`.
- `kernel/src/iommu/mod.rs:635-651` `allocate_domain_root` allocates a page for
  the second-level root depending on backend.

Gaps:

- `DmaDomain` is not a `CapType`; it cannot be delegated, revoked, or destroyed
  through `destroy_cspace`. There is no teardown rank for DMA domains in
  `cap/space.rs` (the R0.5 §9 rank list stops at `GuestMemory` and residual
  types).
- No integration with the R0.5 §9 object-free pass; `IommuManager` is a static
  `SMOKE_MANAGER` (`mod.rs:162`) with no `destroy` or `drop` path.
- `create_authorized_domain` uses an index derived from `domains.len()`; there is
  no generation/identity contract like the one `Vm`/`Vcpu` use.

**Finding F-15-4 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §3.1/§3.4 / A16-D-1):** DMA domain is not an object family with CSpace/CDT
lifecycle; it cannot be revoked or torn down with the §9 protocol.

**Finding F-15-5 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §3 / A16-D-6):** No design decision on whether a `DmaDomain` should ride the
existing §9 rank (e.g., a new typed rank) or need a separate `destroy` model
(see DQ-2).

---

### Gate 3 — map/unmap

**Verdict: Partially implemented**

Evidence:

- `kernel/src/iommu/bounds.rs:27-45` `validate_map_range` and `:51-60`
  `validate_unmap_range` are pure, fail-closed on misalignment/overflow.
- `kernel/src/iommu/mod.rs:312-380` `map_iova` (gated `iommu-program`) performs
  bounds check, state+authority gate, then dispatches to the backend.
- `kernel/src/iommu/mod.rs:382-431` `unmap_iova` likewise validates and
  dispatches.
- `kernel/src/iommu/intel_vtd.rs:346-365` `map_domain_range` and `:369-381`
  `unmap_domain_range` allocate and write second-level page tables.
- `kernel/src/iommu/amd_vi.rs:288-307` `map_domain_range` and `:311-323`
  `unmap_domain_range` do the same for AMD 4-level tables.
- `kernel/src/iommu/mod.rs:945-998` `revoke_domain_mappings` unmaps every
  recorded mapping and proves each leaf is not-present.

Gaps:

- The map/unmap surface is a global API (`map_domain_iova` / `unmap_domain_iova`
  at `mod.rs:819-832`) without a user-facing capability. The caller today is
  internal broker/VirtIO code.
- Map/unmap for AMD is implemented at the page-table level but not wired to a
  per-device DTE (F-15-2), so a device cannot actually use an AMD guest-domain
  translation root.
- `map_iova` only supports pinned/bounce? The `DmaBufferKind` is recorded but
  not honored; there is no bounce buffer allocation path in the IOMMU layer.

**Finding F-15-6 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §2.5/§2.6):** Map/unmap page-table code compiles and is host-golden, but
AMD-Vi device attach is unimplemented, and the surface is not exposed through
any user capability.

---

### Gate 4 — IOTLB invalidation (`IOTLB invalidation`)

**Verdict: Partially implemented**

Evidence:

- `kernel/src/iommu/mod.rs:454-459` `flush_iotlb` dispatches to each backend.
- `kernel/src/iommu/intel_vtd.rs:525-536` `flush_domain` issues global context
  and IOTLB invalidation per unit.
- `kernel/src/iommu/intel_vtd.rs:251-265` `context_global_invalidate` and
  `iotlb_global_invalidate` wait for completion.
- `kernel/src/iommu/amd_vi.rs:365-427` `flush_domain` writes
  `INVALIDATE_IOMMU_PAGES` + `COMPLETION_WAIT`, rings the tail, and polls the
  completion store.
- `kernel/src/iommu/mod.rs:360-366` / `:414-419` map/unmap call the flush after
  table writes.

Gaps:

- All flushes are **global** (`IOTLB_GLOBAL` / `CCMD_GLOBAL` for Intel; S=1,
  all-pages for AMD). There is no per-domain / per-iova targeted invalidation.
  This is fail-closed but expensive and, with multiple domains, can be
  correctness-questionable if the flush does not guarantee all prior
  translations are gone (the AMD command uses domain 0; Intel uses global).
- No invalidation ordering guarantees are proven when a domain is torn down
  (F-15-4).

**Finding F-15-7 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §5.5 / A16-D-11):** IOTLB invalidation exists as a global flush; per-domain
scoped invalidation is missing.

---

### Gate 5 — fault handling (`fault handling`)

**Verdict: Missing**

Evidence:

- `kernel/src/iommu/fault.rs:1-32` logs Intel FSTS/FRCD and AMD STATUS bits but
  performs no action.
- `kernel/src/iommu/intel_vtd.rs:513-519` `read_fault_regs` reads VT-d fault
  status.
- `kernel/src/iommu/amd_vi.rs:350-353` `read_event_status` reads AMD status.
- `kernel/src/iommu/mod.rs:1000-1018` `nonzero_fault_snapshot` polls all Intel
  units for nonzero fault state (gated `iommu-program` + `pci-program`).
- `kernel/src/iommu/selftest.rs:138-171` `run_fault_path` logs the method as
  `hardware-recorded` or `unit-level` (deferred to G2 QEMU boot).

Gaps:

- No interrupt handler is registered for IOMMU fault events.
- No policy: a DMA fault neither kills the domain, quarantines the device, nor
  notifies a Ring-3 owner.
- `fault.rs` only prints; it does not clear/ack the hardware, does not stop the
  device, and does not record the fault for the owner.

**Finding F-15-8 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §4 / A16-D-8):** IOMMU fault handling is read-only logging; no response
policy or handler exists.

---

### Gate 6 — interrupt remapping (`interrupt remapping`)

**Verdict: Missing**

Evidence:

- `kernel/src/iommu/intel_vtd.rs:108-189` `program_blocked_unit` sets GCMD.TE
  but does not set GCMD.IRE or query `ECAP` IR capability.
- `kernel/src/iommu/amd_vi.rs:123-205` `program_blocked_unit` writes
  `IommuEn | EvtLogEn | CmdBufEn` to the AMD control register; it does not set
  `IntRemapEn` (not even modeled in `amd_encoding.rs`).
- `kernel/src/iommu/amd_encoding.rs:201-204` `encode_control_enable` is
  `IommuEn | EvtLogEn | CmdBufEn` only.
- `kernel/src/virtio/transport.rs` writes queue IOVAs to BARs but does not
  discuss MSI/MSI-X translation through the IOMMU.

Gaps:

- No capability check for Intel IR/AMD `GT`/`IV`.
- No remapping table allocation or programming.
- No integration with the platform/IRQ route for translated interrupts.

**Finding F-15-9 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §5.1/§5.2 / A16-D-10):** Interrupt remapping is not enabled or modeled; MSI/MSI-X
path assumptions in VirtIO are unverified against the IOMMU.

---

### Gate 7 — reset/quarantine (`reset/quarantine`)

**Verdict: Partially implemented**

Evidence:

- `kernel/src/iommu/intel_vtd.rs:201-231` `write_blocked_root_table` and
  `intel_vtd.rs:411-508` `program_device_context` can overwrite a device's
  context entry to the blocked context or to a guest SLPT.
- `kernel/src/iommu/amd_vi.rs:220-232` `write_blocked_device_table` writes a
  blocked DTE to every slot at boot.
- `kernel/src/virtio/handoff.rs:262-339` `revoke_device` performs an ordered
  unmap+flush and then a deterministic fault probe for VirtIO, but only under
  `iommu-program` + `pci-program`.

Gaps:

- No generic per-device reset/quarantine API in `IommuManager`.
- AMD has no per-device DTE update, so a device cannot be quarantined or
  reassigned on AMD (F-15-2).
- No quarantine state for a domain or a device (e.g., after a fault). There is
  no `DmaDomainState::Quarantined`.

**Finding F-15-10 (design-closed policy / implementation-open, see `R0_6_IOMMU_DESIGN.md` §3.3/§4.9):** Quarantine is limited to the boot-time blocked table and
VirtIO-specific revocation; there is no general per-device reset/quarantine
path.

---

### Gate 8 — recovery (`recovery`)

**Verdict: Missing**

Evidence:

- `kernel/src/iommu/fault.rs:1-32` logs only.
- `kernel/src/iommu/mod.rs` has no `recover_domain`, `reset_unit`, or
  `quarantine_device` functions.
- `kernel/src/virtio/handoff.rs:273-339` `revoke_device` does unmap and fault
  probe, but on failure it returns `HandoffError::OrderingViolation` and tears
  the device down (`teardown_device`); this is device-specific and not a
  generic DMA-domain recovery contract.

Gaps:

- No recovery path from an IOMMU fault: no owner notification, no domain
  disable, no TLB/d-cache recovery, no broker handoff to a fault handler.
- No design on whether recovery is synchronous (halt the domain) or
  asynchronous (notify a Ring-3 driver).

**Finding F-15-11 (design-closed in Phase 16, see `R0_6_IOMMU_DESIGN.md` §4.7):** IOMMU recovery is unimplemented; no fault-to-recovery
contract exists.

---

### Gate 9 — controlled hardware test (`hardware test controlado`)

**Verdict: Partially implemented**

Evidence:

- `kernel/src/iommu/selftest.rs:47-70` `run_selftest` is gated by
  `iommu-program` and by a unit having `translation_enabled`.
- `kernel/src/iommu/selftest.rs:72-136` `run_roundtrip` maps a fixed
  `SELFTEST_IOVA_BASE` window, verifies leaf PTEs, unmaps, flushes, and checks
  not-present.
- `kernel/src/iommu/selftest.rs:138-171` `run_fault_path` reads fault registers
  across all units and documents whether a fault was hardware-recorded or
  deferred to the G2 QEMU boot test.
- `kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs`,
  `dmar_ivrs.rs`, `amd_encoding.rs`, `ownership_iommu.rs` give pure/host
  coverage of the non-MMIO parts.

Gaps:

- The boot self-test is feature-gated and has not produced real hardware
  evidence in this session; it depends on `iommu-program` + a real
  QEMU-emulated IOMMU to reach `translation_enabled`.
- No AMD-Vi device context round-trip test exists because the per-device DTE
  writer is missing (F-15-2).
- No negative test for a malicious device DMA outside its domain (the fault
  probe in VirtIO is device-specific, not a generic IOMMU gate test).

**Finding F-15-12:** Controlled IOMMU tests are present as feature-gated
self-test scaffolding and host golden tests, but real AMD-Vi hardware evidence
for device assignment and fault containment is missing.

---

## 3. Named gap list `F-15-x`

| ID | Gate | Finding | Severity | Evidence |
|---|---|---|---|---|
| F-15-1 | 1 | No dedicated `DmaDomain` capability; `VirtioDevice` is the existing device-family grant but DMA domain ownership is broker-mediated. | Blocker | `THREAT_MODEL.md:25`, `kernel/src/cap/capability.rs:147-156`, `kernel/src/vm.rs:20-23`, `kernel/src/virtio/handoff.rs:42-65` |
| F-15-2 | 1, 3, 7 | AMD per-device DTE programming missing; `attach_and_program_device` returns `Ok(())` on AMD. | Blocker | `kernel/src/iommu/mod.rs:879-887`, `kernel/src/iommu/amd_vi.rs:220-232` |
| F-15-3 | 1 | Device re-assignment does not clear the previous hardware context. | High | `kernel/src/iommu/mod.rs:653-684` |
| F-15-4 | 2 | `DmaDomain` is not a CSpace/CDT object; no `destroy_cspace` teardown rank. | Blocker | `kernel/src/iommu/domain.rs:63-71`, `kernel/src/iommu/mod.rs:162`, `kernel/src/cap/capability.rs` (no DMA `CapType`) |
| F-15-5 | 2 | No design decision: DMA domain lifecycle inside or outside R0.5 §9. | Design | `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` §9.1-§9.8, `PLAN-PHASE15.md` DQ-2 |
| F-15-6 | 3 | Map/unmap not exposed through user capabilities; only broker/internal callers. | High | `kernel/src/iommu/mod.rs:819-832`, `kernel/src/virtio/handoff.rs:147-162` |
| F-15-7 | 4 | IOTLB invalidation is global, not per-domain / per-iova. | Medium | `kernel/src/iommu/intel_vtd.rs:525-536`, `kernel/src/iommu/amd_vi.rs:365-427` |
| F-15-8 | 5 | No fault handler or response policy; only log. | Blocker | `kernel/src/iommu/fault.rs:1-32`, `kernel/src/iommu/mod.rs:1000-1018` |
| F-15-9 | 6 | Interrupt remapping not enabled or modeled. | High | `kernel/src/iommu/intel_vtd.rs:108-189`, `kernel/src/iommu/amd_encoding.rs:201-204` |
| F-15-10 | 7 | No generic per-device reset/quarantine API. | High | `kernel/src/iommu/mod.rs` (no `reset`/`quarantine` fn), `kernel/src/virtio/handoff.rs:273-339` |
| F-15-11 | 8 | No recovery path from IOMMU fault. | Blocker | `kernel/src/iommu/mod.rs`, `kernel/src/iommu/fault.rs` |
| F-15-12 | 9 | Real AMD-Vi hardware test evidence missing; Phase-16 design pointer: `R0_6_IOMMU_DESIGN.md` §6.7/§8 (implementation/hardware-gated); self-test is gated/deferred. | Medium | `kernel/src/iommu/selftest.rs:138-171`, `kernel/src/iommu/amd_vi.rs` (no DTE update) |

---

## 4. Runtime feature status

- `iommu-program` and below are **not** in the default profile.
- `cargo check -p veridian-kernel --features iommu-program` passes with 0
  errors (warnings only) — the sealed MMIO surface compiles.
- No real IOMMU / passthrough evidence was collected in this phase.
- QEMU/TCG remains the only supported execution context; bare-metal / KVM
  passthrough is host-gated.

---

## 5. Design questions (A2)

These questions were deliberately **unresolved** in Phase 15 and are now
resolved in `docs/ring0/R0_6_IOMMU_DESIGN.md` (UNRATIFIED, architect verdict
pending). Each section below records the original evidence, constraints, and
options; the Phase-16 resolution is appended to each DQ.

### DQ-1 — DMA capability mediation

> What object model represents DMA-able buffers and device-assignment grants,
> and how does it relate to `Frame` caps and the R0.5 Vm-family? Does a
> `DmaDomain` use the existing CSpace/CDT lifecycle or require a distinct
> teardown rank?

**Evidence**

- `kernel/src/cap/capability.rs:147-156` defines `CapType::VirtioDevice = 13`
  (device-family / virtualization-authority grant) but no `DmaDomain` cap.
- `kernel/src/vm.rs:20-23` states `DmaDomain`/`Device` typestate objects are
  broker-internal and never capabilities.
- `kernel/src/platform/broker/authority.rs:330-335` `DmaDomainAuthority` and
  `:427` `authorize` bind a memory domain, a domain/attachment token, and
  approved IOVA ranges.
- `kernel/src/virtio/handoff.rs:42-65` `VirtioDeviceEntry` carries a
  `DmaDomainAuthority`; `handoff.rs:129-143` `register_device` and `:147-162`
  `authorize_range` are broker-mediated.
- `kernel/src/iommu/mod.rs:819-832` exposes `map_domain_iova` and
  `unmap_domain_iova` as internal wrappers, not as syscall surfaces.
- R0.5 `Vm`/`Vcpu`/`GuestMemory` use `READ|WRITE|GRANT|REVOKE` on typed caps,
  with §9.8 delegation-scoped ordering (`shared/src/r05_vm_policy.rs`).

**Invariants / constraints**

- No new rights bits or syscalls may be invented without a R0.6 ratification.
- A DMA-able buffer must ultimately resolve to a host physical frame the
  caller already owns (or a broker-pinned bounce window).
- The device grant must not outlive its domain; revocation must be fail-closed.
- The model must compose with the §9.8 rule that delegated children die with
  the parent's subtree.

**Options on the table**

1. **Broker-only DMA authority** (current trajectory): keep `DmaDomain` as a
   broker-internal object; user space holds only a `VirtioDevice` cap that
   names a registered broker attachment. Map/unmap is broker policy, not a
   user syscall. Simplest, but keeps DMA outside the CSpace revocation model.
2. **New `DmaDomain` capability family** (requires architect verdict): create
   `CapType::DmaDomain` (or reuse/extend `VirtioDevice`) as the grant; mint
   `DmaDomain` caps from a virtualization or device authority; teardown is a
   new §9 rank. Strongest lifecycle alignment, but adds a new cap type and
   `destroy_cspace` plumbing.
3. **`Frame`-backed DMA domain**: a `DmaDomain` is an object whose backing
   store is a set of `Frame` caps; map/unmap are operations on the domain that
   consume `WRITE` on the `Frame` and the domain. Keeps memory authority tied
   to existing `Frame` caps, but needs a per-domain `Frame` delegation model.
4. **`VirtioDevice` as the DMA cap**: reuse the existing `CapType::VirtioDevice`
   for both device and virtualization authority (the Phase 14 pattern), and
   make the IOMMU domain a *property* of that cap's registration. Avoids a new
   cap type, but conflates device ownership and VM authority.

**Phase-16 resolution.** DQ-1 is resolved in `docs/ring0/R0_6_IOMMU_DESIGN.md` §2 (A16-D-1..5): new `DmaDomain` cap family, Frame-cap-backed mappings, `VirtioDevice`/`Vm` creation right, existing `READ|WRITE|GRANT|REVOKE` rights, proposed syscalls with numbers unallocated.

### DQ-2 — Domain lifecycle inside §9

> Which parts of the R0.5 §9 teardown protocol transfer to IOMMU domains, and
> what replaces the vCPU "parked/entered" gate when in-flight DMA has no
> directly latchable parked state?

**Evidence**

- `kernel/src/iommu/domain.rs:63-71` `DmaDomain` is in-memory only;
  `kernel/src/iommu/mod.rs:162` `IommuManager` is a static `SMOKE_MANAGER`.
- `kernel/src/cap/space.rs` and `kernel/src/syscall/mod.rs` implement R0.5 §9
  teardown for `Vm`/`Vcpu`/`GuestMemory` (see `R0_5_COMMON_VIRTUALIZATION_ABI.md`
  §9.3-§9.7).
- `kernel/src/iommu/mod.rs:945-998` `revoke_domain_mappings` unmaps every
  recorded range and proves leaf PTEs are not-present, but only under
  `iommu-program`.
- `kernel/src/virtio/handoff.rs:262-339` `revoke_device` already enforces an
  ordering (unmap+flush, fault probe, teardown) for VirtIO; this is a
  device-specific precedent.
- `kernel/src/iommu/mod.rs:365-427` `flush_domain` gives a bounded completion
  poll for IOTLB invalidation (AMD command buffer / Intel IOTLB), which could
   be part of a "drain" gate.

**Invariants / constraints**

- §9.3 typed teardown rank: children before parents.
- §9.4 in-flight activity must be drained before an object is freed.
- §9.6 hardware teardown (IOTLB flush, device detachment) before memory
  reclamation.
- §9.7 failure is fail-closed and must not fabricate a successful lifecycle.
- DMA has no `Entered` vCPU state; the equivalent is "device has in-flight
  transactions" which is not directly latchable by the kernel.

**Options on the table**

1. **New §9 rank `DmaDomain` (child of `Vm`)**: place `DmaDomain` teardown
   after vCPUs but before `GuestMemory` (or beside it), so a VM's IOMMU domain
   is torn down while the VM is still alive. Requires the domain to be a
   CSpace object.
2. **Internal `Vm` lifecycle extension**: keep `DmaDomain` as a kernel-owned
   part of the `Vm` object (or `VirtioDevice` registration); teardown is
   ordered by the `Vm` destroy path. No new CSpace type, but adds a new
   sub-object to `Vm` teardown.
3. **Quiescence gate via IOTLB flush + device stop**: define "parked" for a
   device as "the IOMMU has no cached translations for this domain and the
   device has been stopped from issuing new requests" (e.g., bus-master
   disable). `revoke_domain_mappings` already does the flush/proof half.
4. **Never-free global `DmaDomain`** (current de-facto): leave `DmaDomain` in
   `SMOKE_MANAGER`, leak on reset. Rejected as a design, but it is what the
   code currently does.

**Phase-16 resolution.** DQ-2 is resolved in `docs/ring0/R0_6_IOMMU_DESIGN.md` §3 (A16-D-6, A16-D-7): `DmaDomain` receives a new teardown rank after `Vm` and before `GuestMemory`; quiescence gate uses bus-master stop + IOTLB flush + completion proof; hardware teardown failure quarantines the domain.

### DQ-3 — Fault/recovery contract

> What should happen on an IOMMU page fault? Kill the domain, quarantine the
> device, notify a Ring-3 owner, or another policy? What is the fail-closed
> default?

**Evidence**

- `kernel/src/iommu/fault.rs:1-32` only logs Intel FSTS/FRCD and AMD event
  status; no handler action.
- `kernel/src/iommu/amd_vi.rs:350-353` `read_event_status` and
  `kernel/src/iommu/intel_vtd.rs:513-519` `read_fault_regs` are read-only
  snapshots.
- `kernel/src/iommu/mod.rs:1000-1018` `nonzero_fault_snapshot` only returns a
  snapshot when both `iommu-program` and `pci-program` are on.
- `kernel/src/virtio/handoff.rs:329-336` treats a missing fault after unmap as
  `HandoffError::OrderingViolation` and tears the device down.
- `kernel/src/iommu/amd_vi.rs:216-232` a blocked DTE (TV=0) makes a device DMA
  fault; the same mechanism can quarantine a device.

**Invariants / constraints**

- Fail-closed default: a fault must not allow the device to continue
  uncontrolled DMA.
- Fault storms (repeated invalid DMA) must not saturate the kernel or hide
  earlier faults.
- The VMM / driver owner must be able to observe and recover from the fault,
  but must not gain authority from the fault path.
- Quarantine must preserve registry state while preventing further DMA, per
  R0.5 §9.6.

**Options on the table**

1. **Domain-kill + device quarantine (fail-closed)**: on any fault, mark the
   domain `Quarantined`, overwrite the device's DTE/context to blocked, and
   flush IOTLB. Notify the owner asynchronously only for diagnostics. This is
   the safest default and matches the Phase-3 blocked-DTE model.
2. **Domain-kill, device stays in current state**: kill the domain but leave
   the device context pointing at the now-removed root (it will continue to
   fault). Safer to quarantine; this option is weak.
3. **Notify-and-continue with bounded fault budget**: allow a small number of
   faults before quarantine, so the VMM can handle recoverable conditions.
   Requires an explicit handler slot and a fault budget; adds complexity.
4. **Synchronous fault delivered to a ring-3 handler**: the IOMMU fault
   becomes a message to the domain owner, which must respond before the
   device resumes. High correctness, high latency.

**Phase-16 resolution.** DQ-3 is resolved in `docs/ring0/R0_6_IOMMU_DESIGN.md` §4 (A16-D-8, A16-D-9): fail-closed default is domain quarantine on first fault; fault-storm budget is 1; owner notification is `word0 + label` with no caps (ADR-0010); `Quarantined` is terminal and recovery is destroy+recreate.

### DQ-4 — Interrupt remapping boundary

> What do the existing MSI/MSI-X and VirtIO paths assume, and what must be
> specified before interrupt remapping or device assignment?

**Evidence**

- `kernel/src/iommu/intel_vtd.rs:108-189` `program_blocked_unit` sets
  `GCMD.TE` but never sets `GCMD.IRE` or checks the `ECAP` interrupt-remapping
  capability.
- `kernel/src/iommu/amd_encoding.rs:201-204`
  `encode_control_enable() = IommuEn | EvtLogEn | CmdBufEn`; `IntRemapEn` is
  not modeled.
- `kernel/src/virtio/transport.rs:342-353` writes queue IOVA to the device
  BAR; it does not program MSI/MSI-X address/data, and it does not mention
  IOMMU interrupt translation.
- `kernel/src/platform/adapters/pci_msi.rs` and
  `kernel/src/platform/adapters/acpi_pci_msi.rs` parse/build MSI/MSI-X
  structure, but their module comment (`adapters/mod.rs:42-45`) explicitly
  says "No MSI/MSI-X enable, Message Address/Data programming, ITS/IMSIC/x86
  IR table programming".
- `kernel/src/platform/interrupt.rs` and `kernel/src/platform/device_tree.rs`
  resolve PCI interrupt sources, independent of the IOMMU.

**Invariants / constraints**

- If the IOMMU translates DMA but not interrupts, an assigned device can
  generate MSI/MSI-X with arbitrary bus addresses, bypassing the IOMMU for
  interrupt delivery.
- `VIRTIO_F_IOMMU_PLATFORM` requires the device to use translated addresses
  for both DMA and (depending on the platform) interrupts.
- AMD-Vi and Intel VT-d require separate enable bits for interrupt remapping;
   enabling one without the other leaves a bypass.

**Options on the table**

1. **Default-deny: require interrupt remapping before assignment**: a device
   cannot be assigned to a guest domain until the IOMMU's IR is enabled and
   the device is in the interrupt-remapping table.
2. **Untranslated MSI with DMA translation only** (current de-facto): keep the
   existing MSI path and only translate DMA. Simplest for the current virtio
   boot path, but creates a known bypass that must be documented as
   host-gated.
3. **Guest-virtualized interrupts**: instead of IOMMU IR, deliver device
   interrupts to a host interrupt handler that injects a virtual interrupt
   into the guest. No IOMMU IR needed, but adds a host-side switch.
4. **IR-first passthrough**: enable and program IOMMU interrupt remapping as
   part of `program_blocked_unit`, before any device is assigned.

**Phase-16 resolution.** DQ-4 is resolved in `docs/ring0/R0_6_IOMMU_DESIGN.md` §5 (A16-D-10, A16-D-11): default-deny: interrupt remapping is a precondition for device assignment; the broker G3 fixed DMA window is a documented, host-gated exception; IOTLB invalidation must be per-domain/IOVA with global flush as a fallback.

### DQ-5 — Track-A prerequisites

> Which device enumeration, BDF identity, ACS/isolation-group, and platform
> ownership facts are required before assignment, and which are already
> provided by `kernel/src/platform/`?

**Evidence**

- `kernel/src/acpi/ivrs.rs:69` and `kernel/src/acpi/dmar.rs:63` parse
  firmware IOMMU scopes.
- `kernel/src/platform/iommu_wiring.rs:93-104`
  `materialize_iommu_units` reduces firmware units into the platform
  `DeviceTree`; `:121-128` `resolve_protection` fails closed on no coverage.
- `kernel/src/platform/device_tree.rs:382-395` `resolve_device_iommu` returns
  the unique owning IOMMU unit for a `DeviceId`.
- `kernel/src/platform/adapters/pci_enumeration.rs:314-315` records
  `acs_capabilities`, `ari_capabilities`, `ats_capabilities`, etc., but does
   not enable or interpret them.
- `kernel/src/platform/adapters/pci_extended_capabilities.rs:109-110`
  snapshots the ACS capability, and `:19` declares `PCI_EXT_CAP_ID_ACS`.
- `kernel/src/platform/broker/broker.rs:1-?` defines `DeviceBroker` with
  lifecycle states, but the host build reports it as never constructed
  (unwired in the boot path).
- `kernel/src/iommu/mod.rs:493-498` `program_blocked_domains` sets every
  detected PCI device and GPU candidate to a blocked domain at boot.

**Invariants / constraints**

- A device must be covered by exactly one IOMMU unit before assignment
  (`resolve_protection::Covered`).
- Peer-to-peer traffic, downstream ports, and SR-IOV/ARI/ATS/ACS/PRI/PASID
  capabilities affect whether a BDF is safe to assign in isolation.
- Ownership transfer must be broker-mediated; a user process cannot take a
  device it was not granted.

**Options on the table**

1. **Firmware-only scope check** (current de-facto): rely on DMAR/IVRS to say
   a device is covered; reject if not. Does not validate ACS or peer groups.
2. **ACS + peer-group filter**: before assignment, walk the device's
   `acs_capabilities` and the bridge/peer topology; reject devices that can
   still bypass the IOMMU via peer-to-peer or downsteam forwarding.
3. **Broker lifecycle enforcement**: fully wire the existing
   `platform/broker/broker.rs` `DeviceBroker` (provision → bind → active →
   revoke) and have `IommuManager` consult it before `attach_device`.
4. **Hybrid: platform truth + broker authority**: `DeviceTree` / IOMMU wiring
   provides the *can-be-assigned* predicate; the broker `DmaDomainAuthority`
   provides the *may-be-assigned* predicate. Both must be true.

**Phase-16 resolution.** DQ-5 is resolved in `docs/ring0/R0_6_IOMMU_DESIGN.md` §6 (A16-D-12, A16-D-13): hybrid platform truth (`IommuAssignmentPolicy` / `resolve_protection` / BDF identity / ACS/peer-group evaluation) plus broker authority (`DmaDomainAuthority`); re-assignment requires quiesce+detach; Track A must still deliver the platform interface before implementation.
