# WORKORDER-PHASE18.md — Hand-off for Phase 18 (R0.6 implementation)

Audience: an implementing AI session with direct repo + build access.
Author: architect-of-record. Status: DRAFT for hand-off. Everything below
is verified fact unless explicitly marked otherwise. On contradiction with
this document, STOP and re-verify before acting.

The binding contract is `docs/ring0/R0_6_IOMMU_DESIGN.md` —
**RATIFIED-AMENDED** (verdict commit `770d2fe`, clause A-16-5) — plus
`PLAN-PHASE18.md`. Implement §§1–8 **verbatim**; a contradiction or
impossibility is STOP-and-report. The Phase-17 advisories are binding:
**A-17-a** (`IommuAssignmentInput` must be kernel-gathered — never
caller-supplied across a privilege boundary) and **A-17-b** (the §6.4
`DmaDomainAuthority` presentation is enforced at attach time).

**Scope discipline:** this phase lands the *contract in code*, not the
hardware. All IOMMU register programming stays behind the existing
`iommu`/`iommu-program`/`iommu-program-confirm` feature chain — OFF the
default profile. Where the contract needs a hardware transition no
compiled backend can perform, the path exists and **fails closed**
(the Phase-14 Vm-family pattern).

---

## 0. Base state (verify once, do not re-derive)

| Item | Value |
|---|---|
| Repository / branch | `origin` = github.com/cinelelo-droid/veridian-os, `hoplite/parion-f1e092d0` |
| Expected head | `6a41ea21` (Phase-17 verdict). If moved: `git fetch origin; git log` and re-baseline. |
| FIRST ACTION | `git fetch origin`; confirm head; push each step commit as it lands. |
| Toolchain | pinned `nightly-2026-09-02`. Never change. |
| Sandbox | QEMU/TCG only; all real hardware host-gated. |
| Gates at base | kernel check 0 errors (default/`iommu`/`iommu-program`/`pci-program`); `veridian-shared` clean; r01a host **1007/0/19** + 19 doctests (neutral CWD, serial, `RUST_MIN_STACK=16777216`). |

### Environment landmines (carried)

1. Host tests from a **neutral CWD** (e.g. `C:\Users\leo1l`) with
   `RUST_MIN_STACK=16777216` and `-- --test-threads=1`. In-repo `cargo
   test` inherits `.cargo/config.toml` `build-std` → E0152 noise.
2. No broad `cargo fmt` on the kernel crate.
3. No interpreter heredocs — `printf` octal or script files.
4. sha2 keeps `force-soft`; lockfile untouched.
5. Lock-order law inviolable; fail-closed over panic on
   syscall-reachable paths; never weaken/skip/delete a test.
6. `pi-inheritance*` stays OFF the default profile.
7. ADR-0010 RATIFIED-B: notifications carry `word0`+`label`+caps only —
   the fault notification carries **no caps**.
8. Kernel `default = []`: no new feature flags; existing gate chain
   (`iommu → iommu-smoke → iommu-program → iommu-program-confirm`,
   `kernel/Cargo.toml:88-91`) is the only mechanism for hardware paths.
9. Sidecars distinguish environment vs harness vs production-code
   failures honestly (the 14.3 lesson).

### Evidence/commit protocol

Sidecar per step under `kernel/logs/solo-integration/18.x-*.cmd.txt`
(timestamp, runner, commands, line-numbered markers, root-cause
narratives); `PLAN-PHASE18.md` ledger in the same commit; message
`phase18 18.x (TRACK): …` +
`Co-authored-by: Lelo Cinê <cinelelo@gmail.com>`; push each step to
`origin/hoplite/parion-f1e092d0`. **One report at phase end** — commits,
sidecars, pushes, test counts, per-clause conformance map. STOP-and-report
interrupts immediately.

---

## 1. Anchors (verified)

- `kernel/src/cap/capability.rs:147-165` — `VirtioDevice=13`, `Vm=14`,
  `Vcpu=15`, `GuestMemory=16` → allocate **`DmaDomain=17`**; rights helper
  at `:168-176` (`EXECUTE` never legal for the family).
- `shared/src/syscall_abi.rs:154-181` — Vm family owns 50–59; the kernel
  twin (`kernel/src/syscall_abi.rs` or the dispatch table — verify both)
  must pin the same numbers. Proposed: `SYS_DMA_DOMAIN_CREATE=60`,
  `SYS_DMA_DOMAIN_QUIESCE=61`, `SYS_DMA_MAP=62`, `SYS_DMA_UNMAP=63`,
  `SYS_DMA_ATTACH_DEVICE=64`, `SYS_DMA_DETACH_DEVICE=65`,
  `SYS_DMA_DOMAIN_GETFAULT=66`; reserve 67–69.
- `kernel/src/vm.rs` — the Vm-family object model: registry-index
  identity, CDT composition, revalidate-at-entry, authority-gated create
  (`VM_AUTHORITY_TAG` pattern, `capability.rs:147-156` comment).
- `kernel/src/iommu/domain.rs` — existing in-memory domain (root +
  assignments); the cap object owns this state. `iommu/mod.rs` —
  `assign_device` (`:653-684`, unsafe overwrite semantics — do NOT reuse
  without the §6.6 quiesce+detach rule), `attach_and_program_device`
  (`:867-887`, AMD arm is an `Ok(())` stub — F-15-2), dry-run map/unmap
  (`:275-307`), `SMOKE_MANAGER` (`:162`).
- `kernel/src/iommu/fault.rs` — fault/event log the §4 surface exposes.
- `kernel/src/platform/broker/{policy.rs, broker.rs:64-93,
  authority.rs}` — Phase-17 deliverables: pure evaluator,
  `may_be_assigned`, `DmaDomainAuthority`.
- `kernel/src/platform/iommu_wiring.rs:121-128`,
  `device_tree.rs:382-395` — coverage/unit resolution for
  kernel-gathered policy input.
- Teardown pass: the §9-composed `destroy_cspace` machinery from
  Phase 14.4 — extend the typed rank to
  `Vcpu→Vm→DmaDomain→GuestMemory→residual` (A16-D-6) without altering
  Vm-family behavior.

## 2. Step specs (contract citations are the spec — read them first)

### 18.1 (A1) — Object model + creation
`CapType::DmaDomain=17`; rights `R|W|G|V`, `EXECUTE` rejected at the
insert funnel; `SYS_DMA_DOMAIN_CREATE=60` + reserve 61–66 in both ABI
twins. Object: registry-index identity, §4.2 state machine +
`containment_confirmed` (A-16-5), `CapacityFull` bound. Creation
authority per §2.3 (VirtioDevice-family grant or `Vm` cap); cap is a CDT
child of the source; source revocation revokes children. Every op
revalidates the CDT node.

### 18.2 (A2) — map/unmap
§2.5 verbatim: `WRITE` on domain; per-`Frame` `READ` (device-readable) /
`WRITE` (device-writable); `GRANT` alone insufficient. Kernel holds a
Frame reference while mapped. IOVA validation + mapping records;
second-level population as software structure (host-testable);
invalidation calls behind the feature gate (§5.5 scope).

### 18.3 (A3) — quiesce + teardown
§3.2 verbatim: kernel-enforced (re-point → scoped flush → bounded poll),
all hardware steps behind `iommu-program`; **no attached devices ⇒
pure-software quiesce is complete** (no device can reference the root);
attached devices + no backend ⇒ `Quarantined`, fail-closed. `Quiescing`
transient; fault during `Quiescing` → `Quarantined`. Preflight
refuse-with-zero-mutation (R-16-1); teardown accepts `Quiesced` or
containment-confirmed `Quarantined` (A-16-5); unconfirmed ⇒ bounded leak.
Rank insertion `DmaDomain` between `Vm` and `GuestMemory`.

### 18.4 (A4) — fault surface
`SYS_DMA_DOMAIN_GETFAULT` (`READ`). Processing order §4.5 verbatim.
Storm budget 1 (A16-D-9). Notification `word0`+`label`, **no caps**
(ADR-0010).

### 18.5 (B1) — attach/detach contract (RESUMED: the A-18-1 wire)

The B1 STOP-report is resolved by architect amendment **A-18-1**
(`R0_6_IOMMU_DESIGN.md` §6.4.1 — read it first). The wire:

- `DmaDomainObject` gains `broker_token: DmaDomainToken` minted inside
  `dma_domain_create` (`MemoryDomainId::allocate()` → `DmaDomainId` →
  `DmaDomainToken::new(.., initial())`) — pure allocator, no broker
  instance needed — plus `iommu_domain: Option<iommu::domain::DmaDomainId>`
  (stays `None` this phase).
- `SYS_DMA_ATTACH_DEVICE(domain_cptr, device_cptr)`: `device_cptr` must be
  a **non-tagged** `VirtioDevice` cap (reject `is_vm_authority_ref` refs)
  whose `object_ref` names a live `VIRTIO_DEVICES` entry — the cap is the
  §6.4 presentation; the entry already holds the `DmaDomainAuthority`.
  The kernel gathers `IommuAssignmentInput` internally from
  `resolve_protection`/`resolve_device_iommu`/`pci_enumeration` snapshots
  (A-17-a — nothing caller-supplied), consults `DeviceBroker::
  may_be_assigned` (via `PHASE2_BROKER`; absent broker ⇒ fail-closed),
  then enforces the §5.1 IR precondition → **typed refusal this phase**
  (`UnsupportedBackend`/`InvalidState`), never silent success.
  Re-assignment rule §6.6/A16-D-13: device attached to a non-quiesced
  domain ⇒ refuse.
- Broker surface `issue_dma_attachment(device_id, domain_token)` (pure,
  host-testable): lifecycle-gated like `deliver_dma_domain`,
  single-issuance, returns a `DeviceAttachmentToken` bound to the *given*
  token — land it even though the IR gate keeps attach from reaching it.
- `SYS_DMA_DETACH_DEVICE`: §6.6 order (re-point → flush → poll → remove);
  hardware steps gated, bookkeeping always lands; never-attached ⇒
  `InvalidState`; success clears the broker issuance flag for §6.6.
- Host tests: every refusal class (no cap, wrong type, tagged ref, dead
  entry, policy `Blocked`, IR precondition, re-assign while attached,
  detach-never-attached) + `issue_dma_attachment` domain binding.

### 18.6 (D1) — closure
State docs updated honestly; marked implementation-status addendum in
`R0_6_IOMMU_DESIGN.md` mapping clauses to code anchors (ratified body
verbatim); ledger; full verification; host-gated opens verbatim;
conformance verdict is the architect's.

## 3. Forbidden (binding)

- No `iommu-program*` enablement in default profiles; no real-hardware
  claims; no passthrough or real device assignment.
- No ratified-text changes (marked addenda only).
- No changes to the R0.5 contract or Vm-family behavior except the
  teardown-rank insertion point.
- No new feature flags; no lockfile/toolchain changes; no broad fmt.
- No `assign_device` reuse bypassing the §6.6 quiesce+detach rule
  (`iommu/mod.rs:653-684` has unsafe overwrite semantics).

## 4. Host-gated opens (verbatim in every closure)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. Real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush, cross-CPU `vmclear`,
   multi-AP §9 teardown (R0.5 §7.5).
4. Any AMD-Vi hardware programming or DMA fault evidence.
5. `F-15-2` (per-device DTE on hardware) and `F-15-12` (real AMD-Vi
   hardware test) — contract paths land here; the hardware half does not.
