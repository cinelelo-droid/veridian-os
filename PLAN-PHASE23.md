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

## Design questions — decided 2026-09-17 on the 23.1 evidence

The surface audit (`R0_8_SURFACE_AUDIT.md`, `73bf7107`) returned no
contradictions but sharpened every ruling. Ratified decisions for the
contract:

| DQ | Ratified decision (architect, on 23.1 evidence) |
|---|---|
| DQ-23-1 | **Ownership enforced at creation AND delegation.** The broker gains a device-ownership relation (device → owning CSpace root), backed by a resource-bearing platform inventory (GAP-23-1/2 fix: `PlatformDevice` gains resource records — MMIO phys+len, IRQ identity, DMA scope). Creation gates: no device-resource cap may exist without a claim — `RETYPE` to IoMem over a declared range, `VIRTIO_BIND`, `DMA_DOMAIN_CREATE`, and the new claim op all consult the ownership table. Delegation gates: `CNODE_COPY`/`MINT`/`MOVE` of a device-resource cap to a CSpace whose root does not own the device → reject (the audit's bypass path, now closed by design). Exclusive access = exactly one owning domain; Shared = multiple owners permitted. |
| DQ-23-2 | **Declarative at spawn, two channels.** The loader resolves the child's `DeviceCapabilityRequest` against the platform inventory, calls the claim op, and injects the concrete values into the child environment. The audit's missing piece — how the driver *learns* the injected values — is answered by contract: a bootinfo-style env block (contract-defined layout, not a syscall). Init learns the device inventory the same way: the kernel publishes the platform-inventory subset to init's boot environment (declarative — no query syscall). |
| DQ-23-3 | **IRQ model stands with one correctness row**: `INTERRUPT_BIND`/`IRQ_ACK` must require a *singleton* Interrupt cap (range start==end); multi-line ranges are mint-subdivided first — silently binding only the start is rejected (fail-closed). Trigger/polarity/destination hardwiring and MSI remain honest hardware/policy deferrals. |
| DQ-23-4 | **Fault/recovery per the provisional ruling, adopting GCP-6 honesty**: driver fault → SystemManager handler → `DMA_DOMAIN_QUIESCE` → resource-cap revocation → broker lifecycle transition (the contract must define the driver-death↔broker coupling — the missing link per GAP-23-8) → `Revoked→Provisioned` re-provisioning legal via generation bump; cross-domain revoke modeled as *indeterminate* until cleanup confirms — never pretend synchronous certainty. |
| DQ-23-5 | **Split the authority.** The tagged-`VirtioDevice` overload (device handle vs `VM_AUTHORITY_TAG`) is retired: the contract defines a dedicated kernel-issued **authority cap** — non-retypeable, mint-once, generation-exact, non-delegable, carrying a grant-class discriminator (VM-hosting vs device-DMA vs broker-facing). Issued exclusively through the claim/provisioning path. `VirtioDevice` returns to being a pure device handle. `VM_CREATE` requires the VM-hosting grant class; `DMA_DOMAIN_CREATE` requires the device-DMA or VM-hosting class as the contract names it; `ATTACH/DETACH` keep the device-handle requirement. Exact CapType/badge shape is a 23.2/23.3 detail. |
| DQ-23-6 | **DMA domain issuance rides the claim op**: a claimed device that declares DMA capability receives its `DmaDomain` (or domain-creation authority, if the contract splits it) installed by the claim, pre-associated with the device identity — so the unreachable `issue_dma_attachment` path gains its production caller when the attach backend lands. Teardown ordering: R-19-3 drain + quiesce precede revocation observability. |
| DQ-23-7 | **TCB split pinned**: kernel-enforced = type/rights checks, W^X, IoMem/RAM polarity, untyped watermark, generation-exact identity, F-16 declaration gates, *plus the new ownership table* (exclusivity, claim-gated creation, ownership-checked delegation). SystemManager-policy = assignment decisions (which domain gets which device), respawn policy. Malicious init can violate only the policy column — contract §TCB must say so. |

**One new syscall is ratified in principle** (R-23-2 gap proven by
GAP-23-3/23-4): a claim/provision operation — kernel mints the
device's resource caps (IoMem, Interrupt singleton, DMA authority or
domain, device handle) directly into the target CNode under ownership
enforcement. Nothing else: release is revocation-driven (GCP-6);
discovery is declarative (DQ-23-2). Numbering/shape is 23.3's
amendment to decide.

**23.2 drafting dispositions (architect, on `f625e328`):** both
flagged drafting decisions ACCEPTED — (a) `Bound→Active` keyed to
first delivered-cap use (observable, zero new surface); (b)
`VM_HOSTING` claimed against an inventory authority record (uniform
claim op for devices and authorities). Carried to 23.3/impl:
§1.4's "SystemManager-associated sub-domain" mechanism must be named
concretely before or during implementation; §4.2's release path must
be mechanically concrete (a claim-anchor cap or equivalent — verify
the CDT topology supports a single-anchor revoke of the whole
installed generation; if not, STOP-and-report).

## Step table

| Step | Task | Depends |
|---|---|---|
| 23.0 | Architect: this plan + roadmap pointer | — |
| 23.1 | Surface/gap audit → `docs/ring0/R0_8_SURFACE_AUDIT.md`: (a) every `DeviceBroker` public call + actual callers (who calls `provision_device`/`deliver_*`/`revoke_device`/`bootstrap_devices` today — kernel-only? boot_selftest? virtio handoff?); (b) every existing Ring-3 device door (virtio_bind, INTERRUPT_BIND, IOPORT_ENABLE, IoMem map via VSPACE_MAP_FRAME, DMA block, VM block) with its authority chain; (c) the manifest↔platform join — `DeviceCapabilityRequest`/`DeviceClass`/`DeviceAccess` vs `PlatformManifest`/`PlatformDevice`/`device_tree` (who authors the kernel platform manifest at boot — `main.rs:603` MADT topology install site and friends); (d) `VCPU_RUN` exit classes + how a Ring-3 VMM would consume them; (e) sealed-sandbox provenance (`device-broker-core`, `virtio-core`, `guest-control-proto`, `platform-model` docs) — what design already ratified there must the contract honor; (f) the gap list + DQ-23-x evidence each. Audit memo only — no code changes. | 23.0 |
| 23.2 | `docs/ring0/R0_8_DRIVER_DOMAINS.md` — the normative contract, implementing the ratified DQ decisions above: ownership model (ownership table device→CSpace-root; creation+delegation gates; Exclusive vs Shared semantics); the claim operation's contract semantics (what it installs, ordering, failure atomicity — number/shape decided in 23.3); declarative delivery channels (child env block + init inventory publication); lifecycle (Unprovisioned→Provisioned→Bound→Active / Failed / Revoked as observed from Ring 3, incl. the driver-death↔broker coupling and GCP-6 indeterminate-revoke honesty); IRQ singleton-bind semantics; security invariants (fail-closed declarations — F-16 discipline; MMIO non-overlap; IRQ routing scoped to declared source; DMA quiesce-before-revoke; INV-SYM preserved as the cap-level counterpart); authority-cap model (grant classes, issuance exclusivity, non-delegability); VMM Ring-3 model (exit loop, device-model domains over IPC, gmem question — incl. whether SharedFrame stays deferred); TCB split (kernel-enforced vs SystemManager-policy columns); evidence classes per invariant. Sandbox-provenance obligations from the audit §e are binding. | 23.1 |
| 23.3 | ABI decision record + amendments to `R0_E1_RING3_ABI_CONTRACT.md`: the claim op's number/registers/errors/classification; the authority-cap type discriminant + badge/grant-class encoding; the INTERRUPT_BIND singleton requirement; any contract rows amended. Each addition is an A-20-1 amendment with rationale. | 23.2 |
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
| 23.2 | done | `docs/ring0/R0_8_DRIVER_DOMAINS.md` — normative contract implementing the f0168d9 DQ rulings: §1 ownership model (owns(DeviceId,gen)→root; Phase-24 resource-record mandate; creation+delegation gates; Exclusive/Shared), §2 claim op semantics (atomic install set, SystemManager-only, re-claim matrix — encoding left to 23.3), §3 DDENV child env block + init inventory publication (declarative, no query syscalls), §4 lifecycle incl. driver-death coupling (cap-death + containment → Revoked) + GCP-6 RevokeIndeterminate, §5 singleton-IRQ-bind row, §6 authority cap (VM_HOSTING/DEVICE_DMA/BROKER_FACING; VirtioDevice → pure handle), §7 VMM Ring-3 model + SharedFrame deferral STANDS (delegated-Frame path; honesty row recorded), §8 INV-DD-1..14, §9 TCB split, §10 evidence classes, §11 seven 23.3 amendment candidates. Doc-only; no code/contract-table/test changes. | `kernel/logs/solo-integration/r23-2-driver-domains-contract.cmd.txt` | doc-only; all cited ABI rows re-verified against dispatcher mapping; DQ-conformance check vs f0168d9 rulings — no contradiction, no STOP |
| 23.5 | done | C1 corrective: IPC delegation gate + band/citation/reserved-bit fixes — F-23-01 gate extended to `deposit_ipc_caps_transactional` (R0_E1 rows 1/33/34 + §8 IPC paragraph; R0_8 §1.4 channel paragraph + INV-DD-3 enforcement point; ADR-0011 C1 note); F-23-02 §2 band → MAX-15; F-23-03 rows 7/21/22 citation; F-23-04 RDI bits 55:48 reserved-zero → CLAIM_INVALID | `kernel/logs/solo-integration/r23-5-c1-corrective.cmd.txt` | contract-space only; deposit funnel verified at space.rs:3580; no build (no code touched) |
| 23.4 | done | external review C1 (`REVIEW-EXTERNAL-PHASE23-C1-2026-09-17.md`): verdict **HOLD — CORRECTIVE CYCLE** — F-23-01 gating (IPC cap transfer bypassed the delegation gate via `deposit_ipc_caps_transactional`) + F-23-02..04 (stale error band, bad row citation, unspecified RDI bits 55:48). CDT anchor-cascade independently re-derived and confirmed | brief `AUDIT-BRIEF-PHASE23-23.4.md` | read-only external; funnel + all "current state" citations re-derived against kernel/src |
| 23.6 | done | verification review C2 (`REVIEW-EXTERNAL-PHASE23-C2-2026-09-17.md`): verdict **CONFORMANT — CONTRACT RATIFIED** — all four findings verified-closed; regression hunt clean (funnel expressibility, REPLY_RECV reply-cap direction, no ungated foreign-CSpace deposit channel: spawn/loader, fault snapshot, DMA attach all audited; legitimate transfers preserved). **Phase 24 implementation may be planned** | brief `AUDIT-BRIEF-PHASE23-23.6.md` | read-only external; `deposit_ipc_caps_transactional`/`ipc_deposit_and_commit` re-derived |

**Phase 23 CLOSED — R0.8 contract ratified 2026-09-17.** Deliverables:
surface/gap audit (`R0_8_SURFACE_AUDIT.md`), normative contract
(`R0_8_DRIVER_DOMAINS.md`, INV-DD-1..14), ABI amendments
(`SYS_DEVICE_CLAIM`=70 / `Authority`=18 / `SYS_ERR_DEVICE_*`=MAX-11..15,
ownership+singleton gates on rows 1/3/7/21/22/32/33/34/36/47/50/60),
ADR-0011. Contract-ahead-of-code: implementation lands in Phase 24.
| 23.3 | done | ABI amendments landed in `R0_E1`: `SYS_DEVICE_CLAIM`=70 (block 70–79 Provisional, packed RDI target, R8 anchor slot, RDX=claim_generation), `SYS_ERR_DEVICE_*`=MAX-11..15, `CapType::Authority`=18 (grant classes 1–3, R\|W, non-delegable); row gates amended (3, 7/21/22, 32/36, 47, 50, 60, 64/65); new ADR-0011 (one claim op, anchor-revoke release, namespace encoding, authority-as-type); R0_8 §11 all 7 ticked + direction C applied (claims deliver authority, never domains) + §1.4 naming debt resolved (domain = one CSpace root). CDT verdict: single-anchor cascade IS expressible (global tree, cross-CNode children exist, revoke sweep clears all CNodes) — no STOP. Contract-ahead-of-code: twins/pins/code land in Phase 24. | `kernel/logs/solo-integration/r23-3-abi-amendments.cmd.txt` | contract-space only; CDT topology verified in cdt.rs/space.rs; amended rows re-checked against 23.1 dispatcher mapping; no build (no code touched) |
