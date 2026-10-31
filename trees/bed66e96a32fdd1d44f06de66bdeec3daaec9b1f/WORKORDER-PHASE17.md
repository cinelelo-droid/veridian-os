# WORKORDER-PHASE17.md — Hand-off for Phase 17 (Track A prerequisites)

Audience: an implementing AI session with direct repo + build access.
Author: architect-of-record (solo continuation line). Status: DRAFT for
hand-off. Everything below is verified fact unless explicitly marked
otherwise. When you discover a contradiction with this document, STOP and
re-verify before acting on either claim — do not silently pick one.

The binding contract is `PLAN-PHASE17.md` plus the ratified
`docs/ring0/R0_6_IOMMU_DESIGN.md` §6 (RATIFIED-AMENDED, verdict commit
`770d2fe` — §6.2–6.5 predicates and §6.7 deliverables are the spec you
implement; a contradiction is STOP-and-report, never silent
reinterpretation) and `docs/ring0/R0_6_AMDV_I_AUDIT.md` §5/DQ-5 (the
seam evidence). **This is a platform-side implementation phase** — real
code lands in `kernel/src/platform/` and host tests, but nothing IOMMU
gets programmed and nothing is assigned.

---

## 0. Base state (do not re-derive; verify once)

| Item | Value |
|---|---|
| Repository | github.com/cinelelo-droid/veridian-os (remote `origin`) |
| Branch | `hoplite/parion-f1e092d0` |
| Expected head at start | `770d2fe` (R0.6 re-verdict) or the Phase-17.0 plan commit on top of it. If the remote moved, `git log` first and re-baseline. |
| FIRST ACTION | `git fetch origin`; confirm branch/head; push each step commit as it lands. |
| Toolchain | pinned `nightly-2026-09-02`. Never change it. |
| Sandbox | QEMU/TCG only. All real hardware host-gated, no waiver. |
| Gates at base | kernel check 0 errors (default + `iommu` + `iommu-program`); `veridian-shared` clean; r01a host 980/0/19 + 19 doctests (neutral CWD, serial). |

### Environment landmines (carried — each cost a debugging cycle)

1. Host tests from a NEUTRAL CWD (e.g. `C:\Users\leo1l`) with
   `RUST_MIN_STACK=16777216` and `-- --test-threads=1`. Cargo config
   discovery is **cwd-based**: running `cargo test` from inside the repo
   tree inherits root `.cargo/config.toml` `build-std` and hits E0152 —
   environment noise, not a regression. (14.3 incident; 14.3.1 sidecar
   has the corrected account.)
2. `cargo fmt` on the kernel crate reformats ~76 files — never broadly.
3. No interpreter heredocs — `printf` octal or script files.
4. sha2 keeps `force-soft`; the toolchain pin never changes.
5. Lock-order law inviolable; fail-closed over panic on
   syscall-reachable paths; never weaken/skip/delete a test.
6. `pi-inheritance`/`pi-inheritance-order` stay OFF the default profile.
7. ADR-0010 is RATIFIED-B — replies carry word0+label+caps only.
8. Kernel `default = []`: `iommu*`, `virtio`, `hypervisor-*` all OFF the
   default profile. This phase changes no feature gates.
9. Sidecars must distinguish environment failures, harness-compile
   failures, and production-code failures (the 14.3 lesson — a false
   diagnosis stays in the record, corrected, never deleted).

### Evidence/commit protocol (every step, no exceptions)

Sidecar `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
(timestamp, runner, commands, markers with line numbers, root-cause
narratives); `PLAN-PHASE17.md` ledger updated in the same commit; message
style `phase17 17.x (TRACK): …` with the
`Co-authored-by: Lelo Cinê <cinelelo@gmail.com>` trailer; push each
commit to `origin/hoplite/parion-f1e092d0`. Reporting to the coordinator
is **once at phase end** (commit list, sidecar paths, push confirmations,
test counts, and exactly which §6.7 deliverables landed) — the per-step
audit trail lives in commits and sidecars, not chat. Exception:
STOP-and-report interrupts immediately — never batched.

---

## 1. Step-by-step instructions

Read `PLAN-PHASE17.md` fully first. Read the ratified
`R0_6_IOMMU_DESIGN.md` §6 before writing code — predicate names and the
`Assignable` / `AssignableWithPeerGroup` / `Blocked` output are verbatim
contract.

### 17.1 (A1) — Seam inventory + stable BDF identity

Verify anchors: `platform/device_tree.rs` (`DeviceId` shape,
`resolve_device_iommu`), `platform/iommu_wiring.rs:93-128`,
`platform/adapters/pci_enumeration.rs` (where BDF is recorded, what
`acs_capabilities` snapshots contain), `pci_extended_capabilities.rs`,
`broker/{broker,authority,lifecycle,session,resource}.rs`,
`pci/device.rs` (`Bdf`). Produce the seam map in the sidecar: what
`DeviceId` is, where BDF is (or must be) recorded, and the
order-independence requirement.

Then implement stable BDF identity: `DeviceId → Bdf` resolution recorded
at enumeration (namespaced by segment), and re-bind the broker's
`DeviceIdentity`/`DeviceAttachmentToken` so identity is BDF-derived —
**not** manifest-index-derived (current `broker.rs:129-134` derives from
`index+1`, which is not stable across enumeration reordering).
Generation semantics unchanged; single-issuance flags unchanged. Host
tests: identity stable under reordered synthetic enumerations;
collision/mismatch rejection.

### 17.2 (A2) — `IommuAssignmentPolicy` evaluator

Define the interface and implement the §6.2–6.5 predicates literally:
coverage (`resolve_protection`/`resolve_device_iommu` — exactly one unit
or `Blocked`), BDF identity resolvable, downstream-port/peer-to-peer
translation enforcement, ACS interpretation (peer forwarding not
disabled → `Blocked`), peer-group co-assignment (`AssignableWithPeerGroup`
naming the group, or `Blocked` where §6.5 requires), unsafe
SR-IOV/ARI/ATS/PRI/PASID → `Blocked`. The evaluator is **pure** — it
consumes a gathered input struct; it never reads hardware registers.
Ambiguity is always `Blocked`. Host tests: golden fixtures per predicate
and per output class, including ambiguity → `Blocked`.

### 17.3 (A3) — `DeviceBroker` lifecycle wiring

Deliver the kernel-owned construction path: where the `PlatformManifest`
comes from at boot, where the `DeviceBroker<'a>` instance lives (resolve
the manifest lifetime honestly — `'static` provenance or a documented
alternative; no fake lifetimes, no `unsafe` to force it), and the
single-owner discipline. Add the `may_be_assigned` entry point per the
ratified §6.4: it consults `IommuAssignmentPolicy` (can-be-assigned) AND
broker lifecycle/ownership (may-be-assigned) and returns a typed,
fail-closed result. **No `IommuManager` calls** — predicate only.
Preserve every existing invariant (`issued_dma` single-issuance,
generation checks, `revoke_device` cleanup, MMIO non-overlap); add tests
asserting them through the wired path where host-reachable.

### 17.4 (D1) — Closure

`IOMMU_STATE.md` / `RING0_ROADMAP.md`: Track-A row → delivery status;
R0.6 row → "Track A delivered (or honestly partial); next gate = R0.6
implementation phase". Annotate `R0_6_IOMMU_DESIGN.md` §6.7 per item in a
marked Phase-17 addendum block — **the ratified body stays verbatim**.
Ledger complete; final verification (kernel check across default/iommu/
iommu-program + veridian-shared + host suite from neutral CWD); host-gated
opens re-recorded verbatim.

## 2. Forbidden list (binding)

- No `iommu-program*` enablement, path change, or IOMMU register
  programming of any kind.
- No `IommuManager` attach/assign/map/unmap calls — predicates only.
- No `DmaDomain` cap type, syscall numbers, or rights bits in code.
- No changes to the ratified `R0_6_IOMMU_DESIGN.md` body (Phase-17
  addendum annotation only) or the R0.5 contract/implementation.
- No weakening of broker invariants to make wiring compile.
- No hardware claims beyond host-testable pure-logic evidence.
- No feature-gate changes; kernel `default` stays `[]`-equivalent.

## 3. Host-gated open (re-record verbatim in every closure)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. Real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush, cross-CPU `vmclear`,
   multi-AP §9 teardown (R0.5 §7.5).
4. Any AMD-Vi hardware programming or DMA fault evidence.
5. `F-15-2` (per-device DTE programming) and `F-15-12` (real AMD-Vi
   hardware test) — gated on a later R0.6 implementation phase AND
   hardware.
