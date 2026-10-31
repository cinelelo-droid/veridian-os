# R0.8 Surface/Gap Audit — driver domains & Ring-3 delivery

Phase 23.1 (audit-only). Scope: inventory the existing device-facing kernel
surface, every Ring-3 door, the manifest↔platform join, the `VCPU_RUN` exit
path, and the sealed-sandbox provenance — then name the gaps and supply the
evidence table DQ-23-1..7 needs for ratification in 23.2.

**Evidence boundary (R-23-4):** everything here is host/TCG-readable source
truth. Real-device passthrough, real IRQ lines, IOMMU programming, and real
`vmlaunch`/`vmrun` are named hardware-gated deferrals, not findings.

Line anchors are to `hoplite/parion-f1e092d0` @ `7ad522a2`.

---

## (a) DeviceBroker inventory — `kernel/src/platform/broker/` (1868 lines, 9 files)

Kernel port of sealed `device-broker-core` @ `143fb827` ("verbatim; imports
re-rooted"), extended by the S6 INV-SYM delivery surface (`deliver_mmio`,
`deliver_irq`, `deliver_dma_domain`) and the Phase 17–19 attachment machinery
(`may_be_assigned`, `issue_dma_attachment`, `clear_dma_attachment`,
`release_provisioned`, `lifecycle_of`, per-device `attachment_epoch`,
`issued_dma`/`issued_irq`/`issued_mmio` issuance tables).

### Public call → actual callers

| Broker call | Production callers | Test/feature callers | Syscall-reachable? |
|---|---|---|---|
| `DeviceBroker::new(manifest)` | `wiring::broker_init` (main.rs:615, boot S8) → installs `PHASE2_BROKER`; `boot_selftest` (local broker, `pci-program`+`iommu-program` only) | r01a-host, fuzz | no |
| `lifecycle_of` | — | `phase2_tests/ownership.rs` | no |
| `may_be_assigned` | — (the `#[cfg(test)]` arm of `dma_domain_attach_device`, space.rs:2827; the `not(test)` arm returns `UnsupportedBackend` first) | r06_iommu_b1 | **no** (test-only arm) |
| `provision_device` | — | boot_selftest (local broker), r01a-host, fuzz; internal via `bootstrap_devices` | no |
| `deliver_dma_domain` | internal only — called by `provision_device` (broker.rs:138) | tests | no |
| `issue_dma_attachment` | — | r06_iommu_b1 | no |
| `clear_dma_attachment` | — (cfg(test) + `iommu-program` arm of `dma_domain_detach_device`, space.rs:2986) | r06_iommu_b1 | **no** (unreachable arm) |
| `deliver_mmio` | — | boot_selftest (local broker), `broker_delivery.rs` | no |
| `deliver_irq` | — | `broker_delivery.rs` only | no |
| `bind_driver` / `activate_device` / `activate_factory_device` | — | tests + fuzz | no |
| `revoke_device` (broker) | — | boot_selftest (local broker), tests, fuzz | no |
| `release_provisioned` | — | tests | no |
| `bootstrap_devices` | — | tests | no |
| session `receive_mmio` / `receive_irq` | — | boot_selftest / tests | no |

**Verified answer:** *no* `DeviceBroker` method is reachable from any syscall
in a production build. The two syscall-adjacent call sites
(`may_be_assigned`, `clear_dma_attachment`) live inside `#[cfg(test)]` /
`cfg(iommu-program)` arms that the `not(test)` production arms short-circuit
with `UnsupportedBackend`. `PHASE2_BROKER` is created at boot and then never
consulted.

Two distinct "revoke" functions exist and must not be conflated in 23.2:
`DeviceBroker::revoke_device` (lifecycle transition on a `DriverSession`) vs
`virtio::handoff::revoke_device` (handoff-table teardown + IOMMU unmap +
fault probe, reached from `SYS_VIRTIO_ROUNDTRIP_RESULT`, mod.rs:5320). Only
the latter is syscall-reachable, and only under `all(virtio, pci-program)`.

### Broker custody contents

`PHASE2_BROKER` borrows `Phase2PlatformState.device_tree`, populated by
`wiring::freeze_from_madt` — **only** with IOAPIC interrupt-controller
records (`DeviceType::Generic(0x1)`, `InterruptSource::LegacyIsaLine{0}`),
one per MADT IOAPIC. No PCI device, no BAR, no endpoint device ever enters
the broker's manifest in production. The broker today owns an inventory of
interrupt controllers and nothing else.

### Kernel-side enforcement already present (usable substrate)

- Typestate lifecycle `Unprovisioned → Provisioned → Bound → Active` /
  `Failed` / `Revoked`; `Revoked→Provisioned` re-provisioning bumps the
  session generation so all old-cycle tokens go stale (`lifecycle.rs`).
- `DriverSession` drop bomb: an unrevoked session `Drop` panics
  (`session.rs`); the only legal exit is `revoke_device`.
- `deliver_mmio`: lifecycle gate + range shape + `checked_add` + phys-space
  bound + **global non-overlap table** (`issued_mmio`, `MmioRangeConflict`)
  — but the table is per-broker-instance and only the boot_selftest's local
  broker ever populates it.
- `deliver_irq`: the requested `InterruptSource` must equal the device's
  *declared* source in the manifest (`IrqNotDeclared`) — the
  declared-source-only pattern the contract wants.
- `issue_dma_attachment`: single-issuance per attachment cycle,
  `(device, domain, generation)`-scoped clear, monotone `attachment_epoch`
  (F-9/F-10/A-18-1).
- `may_be_assigned` = custody gate + pure `IommuAssignmentPolicy` evaluator
  (policy.rs: gathered-evidence-in, `Blocked` on any ambiguity — F-16
  discipline already in the codebase).

---

## (b) Every existing Ring-3 device door

Authority chains below start at the `SystemManager` root CSpace
(`create_root_cspace(SystemManager)`, space.rs:1261–1416): init receives the
global IoPort cap (`0..=0xFFFF`, slot `ROOT_IOPORT_SLOT`), the global
Interrupt cap (`0..=0xFF`, `ROOT_INTERRUPT_SLOT`), the Policy cap, the frame
untypeds, and two **foreign untypeds** — slot 20 (`BOOTSTRAP_ROOT_MMIO_
RESERVED_SLOT`, the *first* non-Usable memory-map region truncated to one
4 KiB page; fallback `0xFEC00000`) and slot 21 (UEFI framebuffer, pow2-
rounded). Every other process gets a `Minimal` root (ADR-0005) and can only
receive device authority by mint/copy from init.

| Door | Syscall | Cap + rights required | Authority chain / mediation |
|---|---|---|---|
| `SYS_VSPACE_MAP_FRAME` | 30 | Frame **or** IoMem cap, `WRITE`; W^X enforced; MMIO gets `NO_CACHE\|WRITE_THROUGH` (+PAT on `WC`) | IoMem cap ⇒ phys must be non-Usable (retype polarity, space.rs:1470). **No device/ownership check** — any IoMem cap maps its phys. |
| `SYS_IOPORT_ENABLE` | 31 | Tcb `WRITE` (target) + IoPort `READ`; `ensure_tcb_target_isolation` | Loads `(start,end)` from the cap's packed range into `tcb.allowed_io_ranges` (4 slots); TSS IOPB bits set. Range mints subdivide but nothing tracks cross-TCB overlap. |
| `SYS_INTERRUPT_BIND` | 32 | Interrupt `READ` + Notification `WRITE` | `irq = object_ref & 0xFFFF` — **the range cap's start only; the end is ignored**. First-come exclusivity via `BOUND_INTERRUPTS` ("already bound" → fail). Programs IOAPIC RTE: fixed/physical/dest=APIC0/edge/active-high, *masked*; vector = `IRQ_BASE + irq`. |
| `SYS_IRQ_ACK` | 36 | Interrupt `READ` | `ioapic::unmask(irq)` — again `object_ref & 0xFFFF`. |
| `SYS_VIRTIO_*` 40–47 | 40 SETUP_QUEUE(W), 41 NOTIFY(W), 42 READ_ISR(R), 43 GET_STATUS(R), 44 SET_STATUS(W), 45 DMA_MAP(W), 46 DMA_UNMAP(W), 47 BIND | `VirtioDevice` cap (R or W per arm); all under `#[cfg(feature="virtio")]` | Handoff-table mediation: entry holds `VirtioPciDevice` + broker-issued `DmaDomainAuthority` + `MMIOGrant`. **The kernel performs the MMIO register accesses** — Ring-3 never maps the BAR. DMA_MAP additionally calls `authority.authorize(vaddr,len,perms)` (mod.rs:4343). |
| `SYS_VIRTIO_BIND` | 47 | Writable dest CNode only — **no device authority required** | First-come claim on handoff slot 0..4 (`handed_off` mint-once latch); `DeviceNotFound` when the table is empty (always, in default builds). Fixed rights `R\|W\|G\|V`. |
| `SYS_VIRTIO_ROUNDTRIP_RESULT` | 48 | — (test arm) | `all(virtio, pci-program)`; drives the single round-trip then calls `handoff::revoke_device`. Not a general door. |
| `SYS_VM_CREATE` | 50 | tagged `VirtioDevice` authority ref (`VM_AUTHORITY_TAG`, WRITE, live, CDT-valid) → `claim_vm_authority_for_create` mint-once | `probe_backend` (hypervisor features) → `provision_*` → `vm_create`; backend kind out in RAX. **No production caller registers or installs a VM authority** (`register_vm_authority`, `bind_vm_authority_to_cnode_slot` are test-only) → VM_CREATE cannot succeed in a real boot today. |
| `SYS_VCPU_CREATE` | 51 | Vm `WRITE` | vCPU lands in the Vm's table; cap is CDT child of Vm. |
| `SYS_VCPU_RUN` | 52 | Vcpu cap via `vcpu_run_prepare`; runner = current thread | Synchronous; returns `VmExit` in RDX/R8/R9 (see §d). Real VMX/SVM entry returns `UnsupportedBackendFeature` (host-gated); ModelOnly is host-test-only. |
| `SYS_VCPU_PAUSE` | 53 | Vcpu `WRITE` | pause marker / SVM HLT intercept. |
| `SYS_VM_INJECT_INTERRUPT` | 56 | Vm cap | stages vector into `irq_injection`. |
| `SYS_VM_SET_MSR_INTERCEPT` / `SYS_VM_SET_IO_INTERCEPT` | 57 / 58 | Vm cap | staged MSR/port intercept tables (bounded `heapless::Vec`). |
| `SYS_VM_DERIVE_GMEM` | 59 | Vm cap | mints the one-per-Vm GuestMemory cap; `gmem_map`/`gmem_unmap` place Frame caps at GPAs. |
| `SYS_DMA_DOMAIN_CREATE` | 60 | tagged VirtioDevice authority **or** Vm cap, `WRITE`, CDT-valid | Creates a `DmaDomainObject` (registry-bounded, `broker_token` = registry-epoch-scoped `DmaDomainToken`). The domain is **not bound to any device** — attach is a separate call. |
| `SYS_DMA_DOMAIN_QUIESCE` | 61 | DmaDomain `WRITE` | `kernel_quiesce_dma_domain` → `Quarantined` with `containment_confirmed=false` absent an `iommu-program` backend (fail-closed). |
| `SYS_DMA_MAP` / `SYS_DMA_UNMAP` | 62 / 63 | DmaDomain `WRITE` + Frame `READ`/`WRITE` matching requested DMA perms | Software second-level mapping table (`domain.mappings`), IOVA alignment/overflow/bounds checks; bumps `dma_ref_count` on the frame (blocks reclaim). No IOMMU program in default builds — bookkeeping only. |
| `SYS_DMA_ATTACH_DEVICE` / `SYS_DMA_DETACH_DEVICE` | 64 / 65 | domain `WRITE` + VirtioDevice `READ` (attach); domain `WRITE` + VirtioDevice `READ` (detach) | `#[cfg(not(test))]` → `UnsupportedBackend` immediately: production builds refuse before touching the broker. The test arms are the only callers of `may_be_assigned`/`clear_dma_attachment`. |
| `SYS_DMA_DOMAIN_GETFAULT` | 66 | DmaDomain cap | register-out fault record (RSI=reason, RDX=iova, R10=attachment id); MAX when empty. |

**Where mint-time authority actually lives:** `Capability::mint`
(capability.rs:421) performs rights-masking and, for IoPort/Interrupt only,
badge-driven range subdivision (child ⊆ parent, non-inverted). For every
other type — including Untyped and IoMem — mint/copy preserves `object_ref`
verbatim. There is **no device-ownership consultation anywhere** in
retype/mint/copy/map. Two children can each hold a cap to the same IoMem
frame or overlapping IoPort ranges if init delegates so.

**Untyped reachability bound (structural):** `SYS_RETYPE` supports only
Endpoint/Notification/CNode/Tcb/Frame/IoMem — `Untyped` is not retypeable
and `new_foreign` is called only inside `create_root_cspace`. No syscall can
create a foreign untyped over an arbitrary physical range. The entire IoMem
surface reachable from Ring 3 is therefore bounded by the two boot-installed
foreign untypeds (one 4 KiB reserved page + framebuffer) unless the kernel
mints more at boot.

---

## (c) The manifest↔platform join

**Manifest side** (`component/types/capability_request.rs`):
`DeviceCapabilityRequest` = `DeviceClass` (`Display|HumanInput|AudioInput|
AudioOutput|Camera|RemovableStorage`) × `DeviceAccess` (`Shared|Exclusive`)
— **abstract class only; no instance identity, no BAR, no IRQ, no BDF.**
`capability_request_to_rights` (consumer.rs:157) maps a Device request to
generic `RIGHTS_READ|RIGHTS_WRITE` purely for the F-16 rights-subset gate —
which runs against a hardwired `parent_rights = RIGHTS_ALL`
(consumer.rs:292) and is therefore vacuous at boot. Spawn
(`spawn_component`, consumer.rs:467) hands every component a Minimal root
and **never provisions a device resource**: "authority … arrives only via
explicit S6 broker delivery — never by the manifest alone."

**Platform side** (`platform/device_tree.rs`): `PlatformDevice` =
`DeviceId` (Pci BDF | Platform namespace) + `DeviceType`
(Network|Storage|Display|Input|Serial|Generic(u16)) + `DeviceCapabilities`
(DMA/INTERRUPT/HOTPLUG/MSI/MSIX bits) + `InterruptSource`
(LegacyIsaLine|PciMsi|PciMsiX). **No MMIO/BAR field exists** — the model
knows a device's identity, class, capability bits, and declared IRQ source,
but not its address resources.

**Boot authoring** (main.rs:606 → `wiring::install_from_madt` →
`freeze_from_madt` + `broker_init`): the canonical `PlatformManifest` is
authored from **MADT only** — CPU nodes + one InterruptDomain per IOAPIC;
the broker `device_tree` gets the IOAPICs-as-devices. No PCI enumeration,
no ACPI device objects, no BAR/region records enter the manifest.
(`pci-program` builds probe PCI into `IOMMU_SMOKE_TOPOLOGY` — a separate
structure not merged into the device tree.)

**Answer to (c):** a child's device request is *never* validated against
platform reality — it cannot be: the two namespaces don't share a key
(`DeviceClass::Display` vs `DeviceType::Display` are parallel enums with no
mapping; the request has no instance selector; the platform record has no
resource list). The join point for mint-time ownership gating (DQ-23-1)
exists mechanically — `retype_into_slot`, `Capability::mint`,
`mint_cap_to_cnode_slot`, `copy_cap_to_cnode_slot`, and
`SYS_VIRTIO_BIND`/`SYS_DMA_DOMAIN_CREATE` are all funnels under `CAP_SPACE`
— but there is no ownership *relation* for a gate to consult: the platform
model cannot express "this phys range / IRQ belongs to device X", and the
broker's `issued_mmio` table is populated only by `deliver_mmio`, which no
production path calls.

---

## (d) `VCPU_RUN` exit path

`VmExit` (vm.rs:386) — 14 classes, encoded to Ring 3 as `RAX=0`,
`RDX`=kind, `R8`/`R9`=payloads (vm.rs:416–455; `VCPU_RUN_EXIT_*` consts):

| Class | RDX | R8 | R9 |
|---|---|---|---|
| Halt / Pause / Shutdown / InvalidInstruction / NestedPagingFailure / Timer / Debug | kind | — | — |
| Io | kind | port\|size<<16\|write<<24 | value |
| Msr | kind | index\|write<<32 | value |
| Cpuid | kind | leaf\|subleaf<<32 | — |
| Exception | kind | vector\|error_code<<8 (MAX when none) | — |
| EptViolation | kind | gpa | gva\|access<<60 |
| Npf | kind | gpa | access |
| ExternalInterrupt | kind | vector | — |
| Unknown | kind | raw | — |

**Ring-3 VMM loop shape** (vmm_smoke is the reference skeleton):
`vm_create` → `vm_derive_gmem` → `gmem_map` frames at GPAs → `vcpu_create`
→ program intercepts (`vm_set_io_intercept`, `vm_set_msr_intercept`,
`vm_inject_interrupt`) → `vcpu_run` in a loop, dispatching on `RDX`;
`vcpu_pause` for external stop; `SYS_PROCESS_EXIT` drives §9 teardown.

**Missing for Ring-3 device models:**
- Real entry is host-gated: VMX/SVM `run` returns
  `UnsupportedBackendFeature`; only the host-test `ModelOnly` backend
  returns `Halt`/`Pause` (vm.rs:903–976). Hardware-bound by R-23-4.
- The VM authority never reaches Ring 3 in production (§b) — the loop is
  unstartable outside host tests.
- No MMIO-exit routing metadata beyond `gpa`/`gva`/`access` — no
  instruction-length or decode assist; a device model must re-decode from
  guest memory (reachable via `gmem`, acceptable) — the contract must state
  this is intentional or amend the exit payload.
- `Io` exits carry port+size+value — sufficient for a port-I/O device
  model; `Msr`/`Cpuid` similar. No exit carries *which* registered region
  fired — gpa dispatch is VMM policy.
- No async channel: `VCPU_RUN` blocks the runner thread; nothing delivers
  "device X wants to inject" to a *paused* VMM other than notifications +
  `VM_INJECT_INTERRUPT` on the next entry. No irqfd/eventfd equivalent;
  no exit deadline/timeout parameter.
- Device models as *separate* domains (R-23-3) need IPC plumbing the
  contract must name: VMM ↔ model domain over Endpoint/Notification, with
  the guest-memory question (shared frame vs gmem-derived authority)
  deferred to 23.2.

---

## (e) Sealed-sandbox provenance — invariants the contract must honor

**`device-broker-core` @ `143fb827`** (verbatim kernel port):
- Typestate lifecycle is the only transition path; `Failed` is terminal —
  `revoke_device` refuses it and nothing re-enters `Unprovisioned` without
  a hardware reset ("no current caller performs" — lifecycle.rs note). The
  contract's fault/recovery model must not promise Failed→reuse.
- `Revoked→Provisioned` re-provisioning is *ratified* and bumps the
  generation — respawn-after-revoke is legal and staleness-safe.
- `DriverSession` is linear (drop bomb): a live session consumed anywhere
  but `revoke_device` is a bug that aborts — Ring-3 analog: device caps
  must map to revocable CDT children, not untracked state.
- INV-SYM: every device-facing resource reaches a provider through exactly
  three calls (`deliver_mmio`, `deliver_irq`, `deliver_dma_domain`);
  delivery outside this surface is a violation — the contract's Ring-3
  delivery ABI must be the cap-level counterpart of this, not a parallel
  mechanism.
- `deliver_irq` binds the *declared* source only (`IrqNotDeclared`);
  `deliver_mmio` is globally non-overlapping; `receive_*` on the session
  checks `(device, generation)` match — single-delivery per cycle.

**`veridian-platform-model`** (PM-I001..036, PM-INV-010..022):
- No heap, no unsafe, no `usize` in public data, `forbid(unsafe_code)` —
  production-discipline invariants already carried by the kernel port.
- `NodeId` = (GraphId, slot, generation) — foreign/stale identity is a
  typed error, the same discipline as generation-exact caps.
- PM-I020 memory-interval policy (non-empty, non-overflowing, overlap
  rules) and PM-INV-020/021/022 (bounded device tree, unique `DeviceId`,
  non-overlapping IOMMU scopes → exactly-one-unit resolution) — the
  contract's ownership claims inherit these as the authoritative device
  inventory.
- PM-INV-011: unique (processor, vector) pairs — IRQ routing collisions
  are already modeled and rejected at the platform layer; the syscall
  layer's `BOUND_INTERRUPTS` is the runtime half.
- PM-I026: canonicalization never silently drops — declaration/consume
  must surface conflicts as errors (F-16 precedent).

**`virtio-core`** (FN/DS/DC/SQ/PQ/EN families): device *model* behavior,
not delivery — but the contract must not require the kernel to do what the
sandbox forbids: no raw pointers in public APIs (EN-03), typed errors on
guest input, no silent success; `PQ-00`/`PKD-*` keep packed queues off
until formally enabled. For R-23-3 (models in Ring 3) these become
obligations on the *Ring-3* model crates, not the kernel.

**`guest-control-proto`** (GCP-6/7 + limits):
- Grant lifecycle is supervisor-authoritative with explicit phases:
  prepared → committed-for-send → attempted → accepted → **Active only
  after guest ACK**. The contract's cap-delivery semantics must not claim
  "granted" before the recipient's observable install.
- Revoke removes *local* authority first; `AuthorityRemovedAwaitingCleanup`
  is distinct from `Revoked`; timeout/disconnect yields
  `RevokeIndeterminate` — **never restores authority**; a late ACK can only
  confirm cleanup. This is the exact shape a driver-fault revoke needs:
  the contract should adopt indeterminate-revoke honesty rather than
  pretending synchronous certainty across domains.
- Same-epoch reconnect requires explicit reconciliation (still-installed /
  absent / revoked / unknown / cleanup-confirmed / cleanup-failed); new
  epochs clear registries and tombstones — maps onto driver respawn +
  broker generation bump.
- Bounded-everything (compile-time tables, `RESOURCE_EXHAUSTED` typed
  errors, no peer-controlled allocation) — matches kernel style.

---

## (f) Gap list + DQ-23-1..7 evidence

### Gaps

- **GAP-23-1 (central): no ownership relation to enforce.** Mint/copy/
  retype/map consult only cap type + rights + (for IoPort/Interrupt) range
  subset. There is no table anywhere recording which phys range / IRQ /
  device belongs to whom. `PHASE2_BROKER` has the lifecycle machinery but
  an inventory of IOAPICs only, and its `issued_mmio` ownership table is
  populated solely by `deliver_mmio` — never called in production.
- **GAP-23-2: the platform model cannot express device resources.**
  `PlatformDevice` has no MMIO/BAR/region field; the manifest has no
  instance key. The join needed by both DQ-23-1 (what to check against)
  and DQ-23-2 (what to inject) does not exist in data.
- **GAP-23-3: no door creates a foreign untyped over an arbitrary phys
  range.** `Untyped` is not retypeable; `new_foreign` is boot-only (two
  fixed regions). IoMem authority can only ever cover the slot-20 page and
  the framebuffer. Any real-BAR driver domain needs a new *source* of
  foreign-untyped/IoMem authority (boot-time kernel minting from a
  resource-bearing manifest is the zero-syscall option).
- **GAP-23-4: VM authority is unissued in production.** `register_vm_
  authority`/`bind_vm_authority_to_cnode_slot` have no production caller;
  `VM_CREATE` and `DMA_DOMAIN_CREATE` (tagged-authority arm) can never
  succeed on real boot. The tagged-`VirtioDevice` overload (handle vs
  `VM_AUTHORITY_TAG` ref) is the only authority type for both — flag for
  DQ-23-5.
- **GAP-23-5: IRQ door is single-line, fixed-config.** Bind uses only the
  cap range's start (`object_ref & 0xFFFF` — the range end is silently
  ignored), hardwires edge/active-high/fixed/physical-APIC0, and masks
  until ACK. `InterruptSource::PciMsi/PciMsiX` exist in the model but have
  no syscall door; no polarity/trigger/affinity control. First-come
  `BOUND_INTERRUPTS` exclusivity exists but is not ownership-aware.
- **GAP-23-6: the virtio surface is a different model.** 40–48 is a
  kernel-mediated device-driver door (the kernel does the MMIO; Ring-3
  holds a handle). It proves INV-SYM end-to-end for one device family but
  is not the generic driver-domain shape (driver-mapped IoMem + IRQ
  delivery) and is feature-gated off the default build.
- **GAP-23-7: DMA domain is device-agnostic at Ring 3.** `DOMAIN_CREATE`
  (60) needs only a tagged authority/Vm cap; attach (64/65) is
  `UnsupportedBackend` in production. The broker's `issue_dma_attachment`
  path exists but is unreachable — DQ-23-6's issuance path must be named.
- **GAP-23-8: driver-fault→device-recovery linkage is absent.** The fault
  model delivers to the SystemManager handler and process teardown drains
  DMA domains (R-19-3), but nothing maps a dead driver domain back to a
  broker lifecycle event (`Failed`/`Revoked`) — the broker's own states
  only move via native sessions. GCP-6 indeterminate-revoke semantics are
  the model to adopt.
- **GAP-23-9: `DeviceAccess::Exclusive` is declared but unenforceable** —
  nothing records or checks exclusivity; Shared vs Exclusive produce the
  same rights bits and are never consulted after validation.

### DQ evidence table

| DQ | Provisional ruling | Evidence | Verdict |
|---|---|---|---|
| **DQ-23-1** ownership at cap-creation | Enforce at mints/creations of declared resources | Enforceable funnels exist (retype/mint/copy under `CAP_SPACE`; `bind_virtio_to_cnode_slot`; `dma_domain_create`) — the *mechanism* seats cleanly. But the *relation* is missing: `PlatformDevice` has no resource fields (GAP-23-2) and no foreign-untyped creation door exists (GAP-23-3), so "covering a declared device resource" is neither expressible nor creatable today. Mint-gating also cannot see through `CNODE_COPY`/`MINT` of an already-created IoMem cap — the gate must live at *creation* (retype + handoff mint + domain create), not delegation, or copies bypass it. | **Supports the ruling's placement, with a dependency**: an ownership/resource record must first exist in the platform/broker layer. Recommend 23.2 state this explicitly. |
| **DQ-23-2** declarative delivery at spawn | Loader satisfies `DeviceCapabilityRequest`, injects values | The carrier exists (spawn pipeline builds child CSpaces; loader can install caps pre-launch — `bind_virtio_to_cnode_slot` proves the pattern). But the request names only an abstract class — nothing can resolve it to a concrete device, and there is no resource payload to inject (no BAR field; GAP-23-2/23-3). The injected *values* (phys/IRQ) also have no Ring-3-readable form — a cap's `object_ref` isn't introspectable by the holder. | **Ruling feasible in shape, underspecified in data**: needs a manifest↔platform join record (device-instance → resources) defined in 23.2, plus a stated channel for the driver to *learn* the injected values (bootinfo-style env block or equivalent — a contract decision, not a syscall). |
| **DQ-23-3** IRQ model sufficiency | Interrupt→bind→notify→ack covers single declared sources; MSI/shared/level deferred | Confirmed sufficient for single declared lines: bind programs the IOAPIC masked, delivery signals the badge, ACK unmasks. Software-reachable gaps found: (i) a multi-IRQ range cap silently binds only its start — bind should require a singleton range or select the line; (ii) trigger/polarity is hardwired (edge/active-high) though the IOAPIC supports both — level-triggered sources cannot be expressed; (iii) destination is hardwired APIC0. MSI sources exist in the model but no door. | **Ruling holds with one software-reachable fix**: (i) is a real, non-hardware-bound correctness gap worth a contract row. (ii)/(iii) are honest hardware/policy deferrals. |
| **DQ-23-4** driver fault/recovery | fault → SystemManager → quiesce → revoke → respawn | Substrate exists end-to-end: fault model delivers to the bound handler; `SYS_DMA_DOMAIN_QUIESCE` + drain quiesce domains fail-closed (`Quarantined`, `containment_confirmed=false` without IOMMU backend); process teardown + revoke machinery is generation-exact; broker `Revoked→Provisioned` re-provisioning is ratified. Missing link: nothing couples a dead Ring-3 driver to broker lifecycle (`Failed`/`Revoked` move only via native sessions), and GCP-6 says cross-domain revoke must be modeled as *indeterminate* until the peer confirms cleanup. | **Supports ruling**; contract must add the driver-domain↔broker lifecycle mapping and adopt indeterminate-revoke honesty. |
| **DQ-23-5** VMM Ring-3 model | VCPU_RUN sync exits drive the loop; device models in separate domains; gmem authority via `VM_DERIVE_GMEM`. Open: is `VirtioDevice` the right `VM_CREATE` authority? | Exit taxonomy + register contract are complete and synchronous-safe (see §d). But the authority path is unissued in production (GAP-23-4) and the `VirtioDevice` type is overloaded between raw device handles and `VM_AUTHORITY_TAG`-tagged refs — accepted by `VM_CREATE`, `DMA_DOMAIN_CREATE`, and `DMA_ATTACH/DETACH` (which explicitly reject raw handles). The overload works but conflates two authorities under one CapType. | **Ruling's open sub-question is the real issue**: evidence suggests a distinct authority (or at least a named, contract-visible split) is cleaner; if the tag-overload stands, the contract must make the two VirtioDevice meanings normative. Real run remains host-gated — not a blocker for contract. |
| **DQ-23-6** DMA domain issuance to Ring 3 | `deliver_dma_domain` is kernel-internal; contract must name the path | Today: `DOMAIN_CREATE` mints a device-agnostic `DmaDomain` under tagged/Vm authority; `issue_dma_attachment` (device↔domain binding, epoch-scoped) is unreachable outside tests; attach/detach refuse `UnsupportedBackend`. Two candidate paths: init-mediated mint at spawn (cap transfer of a domain the broker pre-bound) vs broker issuance into the child's CSpace (`bind_*_to_cnode_slot` pattern). | **Ruling correct — the path must be named; both candidate shapes reuse existing funnels (no new syscall needed).** Note the teardown ordering is already fixed by R-19-3 drain + quiesce. |
| **DQ-23-7** TCB honesty | State kernel-enforced vs SystemManager-policy split | Kernel-enforced today: type/rights checks, W^X, IoMem/RAM polarity, untyped watermark (per-object exclusivity *within* one untyped), mint-once handoff latch, first-come IRQ bind, generation-exact identity, F-16 fail-closed declaration gates. Init-discretion (a buggy-but-not-malicious init can violate): IoMem double-delegation, overlapping IoPort/Interrupt sub-ranges, arbitrary cap copies of device resources, and — since init holds the global caps — full device reachability is init's to hand out. A *malicious* init can violate everything not in the kernel-enforced column. | **Supports ruling**; contract should enumerate exactly the kernel column (above) and name the rest SystemManager policy. |

**Windows `r01a-host` note:** the `cargo test r01a-host` E0152 duplicate-
lang-item failure on this host is the known environmental `build-std`
interaction — noted, not a finding (consistent with Phase 22.1–22.4
sidecars).
