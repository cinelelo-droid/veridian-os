# WORKORDER-PHASE15.md — Hand-off for Phase 15 (R0.6 readiness: AMD-Vi audit)

Audience: an implementing AI session with direct repo + build access.
Author: architect-of-record (solo continuation line). Status: DRAFT for
hand-off. Everything below is verified fact unless explicitly marked
otherwise. When you discover a contradiction with this document, STOP and
re-verify before acting on either claim — do not silently pick one.

The binding contract is `PLAN-PHASE15.md` plus `docs/ring0/IOMMU_STATE.md`
(the nine gates), `docs/ring0/RING0_ROADMAP.md` (R0.6 row + the
"A+D antes de passthrough" convergence), and — as the compositional
reference — `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` §9 (RATIFIED-
AMENDED, §7.4; implementation CONFORMANT-AS-FIXED, §7.5, commits
`118710b`/`8664c45`). **This is an audit + design-question phase** — the
Phase-12 analogue for R0.6. No code implementation of IOMMU
functionality; findings and design questions only.

---

## 0. Base state (do not re-derive; verify once)

| Item | Value |
|---|---|
| Repository | github.com/cinelelo-droid/veridian-os (remote `origin`) |
| Branch | `hoplite/parion-f1e092d0` |
| Expected head at start | `8664c45` (architect post-implementation review) or later. If the remote moved, `git log` first and re-baseline. |
| FIRST ACTION | `git fetch origin`; confirm branch/head; push each step commit as it lands. |
| Toolchain | pinned `nightly-2026-09-02`. Never change it. |
| Sandbox | QEMU/TCG only. KVM/VT-x/VT-d host-gated. |
| Gates at base | kernel check 0 errors (default + hypervisor{,-common,-vmx,-svm,-smoke}); r01a host 980/0/19 + 19 doctests (neutral CWD, serial); veridian-shared clean. |

### Environment landmines (carried — each cost a debugging cycle)

1. Host tests from a NEUTRAL CWD (e.g. `C:\Users\leo1l`) with
   `RUST_MIN_STACK=16777216` and `-- --test-threads=1`. Cargo config
   discovery is **cwd-based**: running `cargo test` from anywhere inside
   the repo tree inherits the root `.cargo/config.toml` `build-std` and
   hits E0152 — environment noise, not a regression. (The 14.3 incident
   recorded the wrong diagnosis; the 14.3.1 sidecar has the corrected
   account — read it.)
2. `cargo fmt` on the kernel crate reformats ~76 files — never broadly.
3. No interpreter heredocs — `printf` octal or script files.
4. sha2 keeps `force-soft`; the toolchain pin never changes.
5. Lock-order law inviolable; fail-closed over panic on
   syscall-reachable paths; never weaken/skip/delete a test.
6. `pi-inheritance`/`pi-inheritance-order` stay OFF the default profile.
7. ADR-0010 is RATIFIED-B — replies carry word0+label+caps only.
8. Kernel `default = []`: `iommu`, `iommu-smoke`, `iommu-program`,
   `iommu-program-confirm`, `virtio`, `hypervisor-*` are all OFF the
   default profile. Nothing in this phase changes that.

### Evidence/commit protocol (every step, no exceptions)

Sidecar `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
(timestamp, runner, commands, markers with line numbers, root-cause
narratives); `PLAN-PHASE15.md` sequencing ledger updated in the same
commit; message style `phase15 15.x (TRACK): …` with the
`Co-authored-by: Lelo Cinê <cinelelo@gmail.com>` trailer; push each
commit to `origin/hoplite/parion-f1e092d0`. Reporting to the
coordinator is **once at phase end** (commit list, sidecar paths, push
confirmations, and exactly which audit claims have what evidence) — the
per-step audit trail lives in the commits and sidecars, not in chat.
Exception: a STOP-and-report condition interrupts immediately — never
batched to the end.

---

## 1. Step-by-step instructions

Read `PLAN-PHASE15.md` fully first — it pins the step structure, the
DQ set, and the forbidden list.

### 15.1 (A1) — Inventory + gate-mapping audit

Produce `docs/ring0/R0_6_AMDV_I_AUDIT.md`. For each of the nine gates in
`IOMMU_STATE.md` (ownership exclusivo; domain lifecycle; map/unmap; IOTLB
invalidation; fault handling; interrupt remapping; reset/quarantine;
recovery; hardware test controlado), record
`Implemented`/`Partially`/`Missing` **with file:line evidence** — the
same discipline as the R0.5 §8 audit. Anchors to cover at minimum:
`kernel/src/iommu/{mod.rs,amd_vi.rs,amd_encoding.rs,domain.rs,fault.rs,
tables.rs,bounds.rs,selftest.rs}`, `kernel/src/acpi/ivrs.rs`,
`kernel/src/platform/iommu_wiring.rs`, the `iommu*` feature chain in
`kernel/Cargo.toml`, and the virtio DMA reality (where do queue/device
physical addresses come from today — is DMA going around any IOMMU
layer?). Every claim cites code. Name findings `F-15-x`.

### 15.2 (A2) — Design-question extraction

Answer-ready framing for DQ-1..DQ-5 from the plan (DMA capability
mediation; domain lifecycle vs §9; fault/recovery contract; interrupt
remapping boundary; Track-A prerequisites), each recorded with: the
audit evidence, the invariants that constrain the answer, and the
options on the table. The DQs live in the audit document (a section
per DQ) — they are the Phase-16 design doc's input, not decisions made
here. Do not pre-decide.

### 15.3 (A3) — Policy note skeleton + threat-model touch

`shared/src/r06_iommu_policy.rs` — skeleton only, marked UNRATIFIED in
the header: the candidate rights/lifecycle vocabulary for a DMA-domain
object family (study `shared/src/r05_vm_policy.rs` as the shape
precedent — do not copy semantics blindly; a DMA domain is not a Vm).
`docs/ring0/THREAT_MODEL.md` gains the DMA-attack-surface subsection the
audit exposed. Doc-only.

### 15.4 (D1) — Closure

`IOMMU_STATE.md` per-gate dispositions refreshed to the audited state;
`RING0_ROADMAP.md` R0.6 row → "audit complete, F-15-x gap list named,
design phase next"; the gap list handed to the architect in the step
report. Host-gated opens re-recorded verbatim. No runtime claim.

## 2. Forbidden list (binding)

- No `iommu-program*` enablement, path change, or new test path that
  programs a real IOMMU.
- No map/unmap/translation implementation; no device assignment; no
  passthrough.
- No new syscalls, capability types, or rights bits.
- No changes to the ratified R0.5 contract text or its implementation.
- No claims of hardware support or DMA protection that the sandbox
  cannot produce.

## 3. Host-gated open (owner-side, re-record verbatim in every closure)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. Real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush, cross-CPU `vmclear`,
   multi-AP §9 teardown (R0.5 §7.5).
4. Any AMD-Vi hardware programming or DMA fault evidence — everything
   IOMMU in this phase is code/doc-level.
