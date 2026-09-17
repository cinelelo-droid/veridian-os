# PLAN-PHASE23 — R0.8 design: driver-domain ownership + Ring-3 delivery contract

**Base:** `hoplite/parion-f1e092d0` @ `092d976f` (Phase 22 closed —
Track-E ABI gate CONFORMANT, accepted range `ab9f3f11..722b46f1`).
**Track:** E — Ring-3 services. R0.8 ("Driver domains/VMM Ring 3")
gate: **ownership e ABI**. Roadmap prohibition: **no device models in
kernel**.
**Why now:** the Ring-3 ABI contract is ratified (Phase 22) — R0.8 is
its consumer. The kernel already carries the substrate: the ported
DeviceBroker (typestate lifecycle, INV-SYM three-call delivery
surface), the platform model (`platform/device_tree`, `wiring`,
`iommu_wiring`), the component manifest `DeviceCapabilityRequest`
(class + exclusive/shared access), and the full Ring-3 device ABI
(Interrupt cap + bind/ack + notification, IoPort, IoMem via foreign
untypeds, DMA domains 60–66, VirtIO 40–48, VM block 50–59). What is
missing is the **ownership model**: today every device resource
reaches Ring 3 through init's raw mint authority (global IoPort,
global Interrupt, foreign untypeds) with **no exclusivity check** —
the broker is only consulted by the kernel-internal virtio handoff.
Two children can be minted IoMem caps over the same BAR and the kernel
would not object. R0.8 exists to close that.

## What this phase produces

1. **A surface/gap audit** — the inventory the contract is written
   against: every kernel-internal broker call + its callers, every
   existing Ring-3 device door, the manifest↔platform-model join, the
   VCPU_RUN exit path, and the sealed-sandbox design docs that are the
   subsystems' provenance.
2. **The normative contract** —
   `docs/ring0/R0_8_DRIVER_DOMAINS.md`: the ownership model, the
   Ring-3 delivery ABI, the lifecycle + fault/recovery model, the
   security invariants, and the VMM Ring-3 model.
3. **ABI amendment decisions** — whether ownership enforcement needs
   new syscall surface or is discharged inside existing mint/retype
   gates (A-20-1 discipline: any new number/code is an amendment to
   `R0_E1_RING3_ABI_CONTRACT.md` requiring architect review).
4. External review of the contract, corrective cycle, closure —
   then implementation is a **separate phase** (Phase 24+), per the
   R0.5/R0.6 design-then-implement pattern.

## Architect rulings

### R-23-1 — contract before implementation

Same discipline as R-21-1/R-22-1: the contract is the normative
target; implementation conformance is measured against it in a later
phase. Nothing in this phase ships Ring-3-visible semantics.

### R-23-2 — zero new syscall surface unless a gap is proven

The preferred enforcement shape is mint-time gating inside existing
cap machinery (init already holds global IoPort/Interrupt/foreign-
untyped authority; the child manifests already declare
`DeviceCapabilityRequest`). A new `SYS_DEVICE_*` block is a design
failure unless the audit shows an existing gate cannot carry the
check. Every proposed addition is an ABI amendment.

### R-23-3 — device models live in Ring 3

Roadmap prohibition stands: the kernel delivers MMIO/IRQ/DMA
authority; it never emulates a device. VMM device models are Ring-3
components consuming VM exits and device authority.

### R-23-4 — honest evidence boundary

All evidence is host/TCG. Claims about real-device behavior
(passthrough, real IRQ lines, IOMMU programming) stay hardware-gated
and are named deferrals, not findings.

## Design questions (provisional rulings — ratified or revised in 23.2)

| DQ | Question | Provisional ruling |
|---|---|---|
| DQ-23-1 | Where is exclusive ownership enforced? | At cap-creation: mints/creations covering a *declared* device resource (IoMem over a manifest BAR, Interrupt for a manifest IRQ, DmaDomain for a claimed device, VirtioDevice bind) must consult broker/device-tree ownership state. SystemManager policy alone is insufficient — init bugs must not break exclusivity. Audit must verify an enforceable point exists in the mint/retype path. |
| DQ-23-2 | How does a driver learn its BAR/IRQ/etc.? | Declarative at spawn: the loader satisfies the child's `DeviceCapabilityRequest` and injects the concrete values (addresses, IRQ, caps) into the child's environment — no query syscall unless audit proves need. |
| DQ-23-3 | IRQ model sufficiency | Existing Interrupt cap → `INTERRUPT_BIND` → notification → `IRQ_ACK` covers single declared sources. MSI vector ranges / shared IRQs / level-vs-edge policy: deferred (hardware-bound) unless the audit shows a software-reachable gap. |
| DQ-23-4 | Driver fault/recovery | Driver fault → SystemManager (fault handler) → DMA-domain quiesce → cap revocation → device returns toward `Unprovisioned` → respawn is a policy decision of the SystemManager. Mirrors the R0.5 teardown ordering discipline. |
| DQ-23-5 | VMM Ring-3 model | `VCPU_RUN` synchronous register-returned exits drive a Ring-3 VMM loop; device models are separate Ring-3 domains reached over IPC; guest-memory authority derives from `VM_DERIVE_GMEM`. Open sub-question the audit must answer: is `VirtioDevice` the right authority for `VM_CREATE`, or does the VMM need its own authority path? |
| DQ-23-6 | DMA domain issuance to Ring 3 | `deliver_dma_domain` is kernel-internal today; the contract must name the path by which a driver domain receives a DmaDomain cap bound to its device (init-mediated mint at spawn vs broker issuance) and its teardown ordering vs cap revocation. |
| DQ-23-7 | Trusted computing base honesty | init/SystemManager remains fully trusted — the contract must state precisely which invariants are kernel-enforced vs SystemManager-policy, and which a malicious-but-not-buggy init could violate. |

## Step table

| Step | Task | Depends |
|---|---|---|
| 23.0 | Architect: this plan + roadmap pointer | — |
| 23.1 | Surface/gap audit → `docs/ring0/R0_8_SURFACE_AUDIT.md`: (a) every `DeviceBroker` public call + actual callers (who calls `provision_device`/`deliver_*`/`revoke_device`/`bootstrap_devices` today — kernel-only? boot_selftest? virtio handoff?); (b) every existing Ring-3 device door (virtio_bind, INTERRUPT_BIND, IOPORT_ENABLE, IoMem map via VSPACE_MAP_FRAME, DMA block, VM block) with its authority chain; (c) the manifest↔platform join — `DeviceCapabilityRequest`/`DeviceClass`/`DeviceAccess` vs `PlatformManifest`/`PlatformDevice`/`device_tree` (who authors the kernel platform manifest at boot — `main.rs:603` MADT topology install site and friends); (d) `VCPU_RUN` exit classes + how a Ring-3 VMM would consume them; (e) sealed-sandbox provenance (`device-broker-core`, `virtio-core`, `guest-control-proto`, `platform-model` docs) — what design already ratified there must the contract honor; (f) the gap list + DQ-23-x evidence each. Audit memo only — no code changes. | 23.0 |
| 23.2 | `docs/ring0/R0_8_DRIVER_DOMAINS.md` — the normative contract: ownership model (exclusivity, broker-mediated claims, generation-exact caps, INV-SYM preservation); Ring-3 delivery ABI (spawn-time declarative provisioning per DQ-23-2; the mint-gate set per DQ-23-1); lifecycle (Unprovisioned→Provisioned→Bound→Active / Failed / Revoked as observed from Ring 3); fault/recovery (DQ-23-4); security invariants (fail-closed declarations — F-16 discipline; MMIO non-overlap; IRQ routing scoped to declared source; DMA quiesce-before-revoke); VMM Ring-3 model (DQ-23-5); TCB split (DQ-23-7); evidence classes per invariant. | 23.1 |
| 23.3 | ABI decision record: for each proposed surface element either map it to an existing contract row (with the enforcement point named) or file an A-20-1 amendment to `R0_E1_RING3_ABI_CONTRACT.md` (number/code/classification). If the outcome is zero new syscalls, record that as a ratified negative result. | 23.2 |
| 23.4 | GLM-5.3 external review of the contract + audit (contract-vs-source fidelity, invariant enforceability, TCB honesty) → corrective cycle → verdict | 23.3 |
| 23.x | Closure: R0.8 design-gate position recorded (contract ratified; implementation = next phase); roadmap update; ledger close | all |

## Carry-over bookkeeping

Unchanged from Phase 22 closure: G-19-1 (reclaim thread, R-20-1),
G-19-2b (EPT/NPT shootdown), A-18-a/c, F-8, LAST_SWITCHED_OUT
raw-APIC cpu≥4, I.3B HOLD, SharedFrame deferral (R0.1B.4),
F-22-12 residual invariant (no gs-relative access in exit-window-
reachable handlers), F-22-1 deferral (ADR-0010), F-22-9 wrapper
coverage (lands in the R0.8 implementation phase — the contract
decides which wrappers are needed).

## Ledger

| Step | State | Summary | Sidecar | Verification |
|---|---|---|---|---|
| 23.0 | done | this plan | — | architect |
| 23.1 | done | `docs/ring0/R0_8_SURFACE_AUDIT.md`: broker inventory (zero syscall-reachable calls in production; PHASE2_BROKER custodies IOAPICs only), all Ring-3 device doors with authority chains, manifest↔platform join verdict (no shared key — `DeviceCapabilityRequest` is class-only, `PlatformDevice` has no resource fields), VCPU_RUN exit table + VMM loop shape + missing pieces, sandbox provenance invariants (device-broker/PM/virtio-core/GCP-6), gap list GAP-23-1..9 + DQ evidence table. Audit-only; no code/contract/test changes. | `kernel/logs/solo-integration/r23-1-surface-audit.cmd.txt` | source-level inventory; all caller claims verified by rg over kernel/src + tests; no build needed (no code touched) |
