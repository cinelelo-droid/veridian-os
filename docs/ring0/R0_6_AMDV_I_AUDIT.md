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

**Finding F-15-1:** No dedicated `DmaDomain` capability; `VirtioDevice` is the
existing device-family grant, but IOMMU domain ownership and per-device
assignment are broker-mediated and not fully wired to CSpace/CDT lifecycle.

**Finding F-15-2:** AMD per-device DTE programming is missing; only a global
blocked table is written.

**Finding F-15-3:** Device re-assignment does not tear down the previous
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

**Finding F-15-4:** DMA domain is not an object family with CSpace/CDT
lifecycle; it cannot be revoked or torn down with the §9 protocol.

**Finding F-15-5:** No design decision on whether a `DmaDomain` should ride the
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

**Finding F-15-6:** Map/unmap page-table code compiles and is host-golden, but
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

**Finding F-15-7:** IOTLB invalidation exists as a global flush; per-domain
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

**Finding F-15-8:** IOMMU fault handling is read-only logging; no response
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

**Finding F-15-9:** Interrupt remapping is not enabled or modeled; MSI/MSI-X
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

**Finding F-15-10:** Quarantine is limited to the boot-time blocked table and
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

**Finding F-15-11:** IOMMU recovery is unimplemented; no fault-to-recovery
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
| F-15-12 | 9 | Real AMD-Vi hardware test evidence missing; self-test is gated/deferred. | Medium | `kernel/src/iommu/selftest.rs:138-171`, `kernel/src/iommu/amd_vi.rs` (no DTE update) |

---

## 4. Runtime feature status

- `iommu-program` and below are **not** in the default profile.
- `cargo check -p veridian-kernel --features iommu-program` passes with 0
  errors (warnings only) — the sealed MMIO surface compiles.
- No real IOMMU / passthrough evidence was collected in this phase.
- QEMU/TCG remains the only supported execution context; bare-metal / KVM
  passthrough is host-gated.
