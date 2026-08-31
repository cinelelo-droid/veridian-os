# PLAN — Campaign C1: phase5-platform-adapters

**Worktree:** `veridian-c1-adapters-wt`  **Branch:** `phase5-platform-adapters`
**Source (SEALED):** `platform-model-sandbox` branch `platform-adapters-p2` @ `db689b9`
(seal parent = `e00a0e6`; code identical at seal and drift — see §1)
**Target kernel repo:** `veridian-r02bi3af0-clean` (WSL, canonical per architect),
base branch `phase5-reconciled` @ `bfe2b2f` (architect owns the merge).

> **STATUS: AUTHORIZED — Step-0 pack committed, port in progress.**
> Architect answered Q1–Q4 (2026-08-29): branch from `phase5-reconciled` @ `bfe2b2f`;
> canonical repo `veridian-r02bi3af0-clean`; port from seal `e00a0e6` code;
> `pci-program` feature approved. Step-0 pack committed in this worktree.

## Architect decisions (Q1–Q4, 2026-08-29)

| Q | Decision |
|---|---|
| Q1 | Branch from `phase5-reconciled` @ `bfe2b2f` (not `phase4-user-space-sandboxing`). |
| Q2 | Canonical repo = `veridian-r02bi3af0-clean` (WSL, published). Any repo with `phase5-reconciled` + resolved seals + `frozen/phase4-inflight` acceptable; document which. **Using: `veridian-r02bi3af0-clean`** (confirmed: `phase5-reconciled`@`bfe2b2f`, `frozen/phase4-inflight`@`0956f72`, seals `refs/seals/r02b-i3ar2-evidence`@`552c5e7` + `refs/seals/r02b-i3b-head`@`4d69764`). |
| Q3 | Port from seal `e00a0e6` code (code-identical to `db689b9`). Docs-only drift noted in ledger SANDBOX-DRIFT-1: "docs-only, not ported". |
| Q4 | `pci-program` cargo feature approved. Features ≠ deps; C-6 = Cargo.lock, C-11 = gated symbol audit. **Note: `pci-program` already exists in `kernel/Cargo.toml` (`= ["pci", "virtio", "iommu-program"]`) — no manifest change needed.** |

## Gating decision (deviation — for architect review)

The source crate has deep coupling between non-PCI modules (`error.rs` ~30 refs,
`semantic.rs` ~8 refs, `acpi_semantic.rs`, `dtb_semantic.rs`) and PCI types
(`PciLocation`, `PciConfigLayout`, `PciBarKind`, `IommuPhysicalLocator`, etc.)
in public type definitions (struct fields, enum variants). Cleanly gating only
the 12 PCI modules would require invasive conditional compilation of individual
fields/variants — not a mechanical port.

**Decision:** Gate the **entire** `adapters` module behind `#[cfg(feature = "pci-program")]`.
This is the cleanest mechanical port (no conditional compilation within adapter
files) and satisfies C-11 (PCI symbols absent from default, present with
`pci-program`). For `wiring.rs`, use conditional compilation: adapter-based
`freeze_from_madt` with `pci-program`, preserve existing direct-construction
path without it (zero regressions for existing `r02b-i1-logical-topology` tests).

If the architect later wants the non-PCI framework available without PCI, a
decoupling refactor can split the PCI types from `error.rs`/`semantic.rs`.

---

## 1. SANDBOX-DRIFT-1 inspection (R4)

| item | value |
|---|---|
| Seal (parent) | `e00a0e6` |
| Drift commit (+1) | `db689b9` "docs: reconcile exact final P2 inventory" |
| Files changed | `P2_FINAL_MANIFEST.sha256`, `PHASE_STATUS.md`, `README.md`, `RELEASE_NOTES.md`, `docs/P2_FINAL_ACCEPTANCE.md`, `docs/P2_TEST_INVENTORY.md` |
| Code files changed | **0** (no `.rs`, no `Cargo.toml`, no build scripts) |
| **Classification** | **EVIDENCE-ONLY** |
| Disposition | REPORTED. NOT adopted unilaterally. Source code is identical at the seal `e00a0e6`; no code from `db689b9` is required for the port. Architect decides whether to carry the doc reconciliation forward. |

Evidence: `step0_pack/drift_inspection.txt`.

---

## 2. Source / target inventory

### Source (`platform-adapters-p2@db689b9`, crate `veridian-platform-adapters`)
- `#![no_std]` `#![forbid(unsafe_code)]` `#![deny(missing_docs)]`
- Sole dependency: `veridian-platform-model` (path `../..`) — the P1 model crate.
- **27 src files** (lib.rs + 26 modules):
  `acpi, acpi_pci_device_routing, acpi_pci_dma, acpi_pci_msi, acpi_semantic,
  address_space, composition, contract, cursor, dtb, dtb_pci_device_routing,
  dtb_pci_dma, dtb_pci_msi, dtb_semantic, error, fragment, input, merge,
  pci_config, pci_device_routing, pci_dma, pci_enumeration,
  pci_extended_capabilities, pci_msi, semantic, demo`
- **86 test files** (`crates/platform-adapters/tests/*.rs`) — to be mounted
  host-only via `#[path]` (no kernel-image impact).
- **25 example files** — host-only, not ported into the kernel image.
- Framework chain: `AdapterFragment` (`fragment.rs`) → `merge_fragment`
  (`merge.rs`) → `compose_fragments` (`composition.rs`) →
  `PlatformGraphBuilder` (from the P1 model).

### Target (`phase4-user-space-sandboxing`, `kernel/src/platform/`)
- P1 model already ported: `attributes, builder, canonical, device_tree, error,
  graph, id, interrupt, iommu_wiring, memory, node, provenance, query,
  relation, topology, validation` + `broker/`.
- `wiring.rs`: current Phase 2 wiring — `freeze_from_madt()` builds a
  `PlatformGraphBuilder` **directly** from `acpi::madt::PlatformTopology` and
  freezes it into `Phase2PlatformState`. This is the file to refactor so it
  consumes the P2 adapter framework instead.
- `mod.rs`: module root, `#![forbid(unsafe_code)]`; **no `adapters` mod yet**.

Evidence: `step0_pack/source_inventory.txt` (git blob + SHA-256 per file),
`step0_pack/target_inventory.txt`.

### Re-root mapping (mechanical)
| source reference | becomes |
|---|---|
| `crate::<mod>` (inside platform-adapters) | `crate::platform::adapters::<mod>` |
| `veridian_platform_model::<X>` | `crate::platform::<X>` |
| `crate::error::{AdapterError, Result}` | `crate::platform::adapters::error::{...}` |

---

## 3. Scope (from campaign brief)

- Port `crates/platform-adapters/src/` → `kernel/src/platform/adapters/`
  (mechanical re-root `crate::` → `crate::platform::adapters::`).
- Refactor `wiring.rs` to consume the P2 adapter framework:
  `AdapterFragment` → `merge_fragment` → `compose_fragments` →
  `PlatformGraphBuilder`.
- PCI host/IOMMU topology + read-only PCI enumeration **behind `pci-program`
  feature gate**.
- Mount the 86 sandbox test files host-only via `#[path]`.

**OUT of scope:** real DTB firmware wiring; MSI-X; dma-domain; other campaigns.

---

## 4. Gates (must all pass before requesting PHASE5_C1_VERIFIED)

| id | gate | how verified |
|---|---|---|
| G1 | host suite +86 files, zero regressions | `cargo test` host harness with `#[path]`-mounted sandbox tests |
| G2 | WS4-CANON-1 23/23 on branch | WS4-CANON-1 validator, native bash + PowerShell 5.1 |
| G3 | golden-vector: `PlatformManifest` byte-identical to pre-P2 wiring output | manifest byte-compare harness (freeze_from_madt equivalence) |
| G4 | NEW libfuzzer harness `platform_adapter_fuzz` ≥1M runs / 300s, 0 crashes | `cargo fuzz run platform_adapter_fuzz` (WSL) |
| G5 | ≥5 fail-closed negative tests (malformed ACPI/DTB, dup PCI IDs, bad envelope lengths) | dedicated negative-test module, all return `Err` |
| G6 | C-6: `Cargo.lock` unchanged | `git diff --exit-code Cargo.lock` |
| G7 | C-11-style audit: PCI symbols absent from default build, present with `pci-program` | symbol-audit script on default vs `--features pci-program` artifacts |

---

## 5. Step-by-step plan (one commit per step, R7)

> Each step's commit message cites gate results + rule compliance. Raw logs
> committed under `kernel/logs/phase5/platform-adapters/`; docs under
> `kernel/docs/phase5/platform-adapters/` (R9). Validators are campaign-local:
> `tools/validate_phase5_platform_adapters.sh` / `.ps1` (R10).

### Step 0 — Read-only prep (THIS phase; pre-GREEN)
- Drift inspection, source/target inventories, this PLAN in neutral dir.
- **No commits.** Output: `step0_pack/`, `PLAN.md`.
- Rule compliance: R4 (drift reported, not adopted), WAIT RULE (no kernel
  commits), R9 (artifacts in neutral dir, not shared files).

### Step 1 — Create worktree + branch (only AFTER architect GREEN)
- `git worktree add veridian-c1-adapters-wt -b phase5-platform-adapters`
  from `phase5-reconciled` (architect-announced base).
- Verify `Cargo.lock` baseline hash (G6 reference).
- Commit: worktree bootstrap only (no code).

### Step 2 — Mechanical port of non-PCI adapter modules
- Copy the 19 non-PCI src files into `kernel/src/platform/adapters/`:
  `acpi, acpi_semantic, address_space, composition, contract, cursor, dtb,
  dtb_semantic, error, fragment, input, merge, semantic, demo, lib` (+`mod`
  declaration in `platform/mod.rs`).
- Re-root `crate::` → `crate::platform::adapters::` and
  `veridian_platform_model::` → `crate::platform::`.
- Add `pub mod adapters;` to `kernel/src/platform/mod.rs`.
- Gate: `cargo build` (default features) clean; G6 Cargo.lock unchanged.
- Commit: "port platform-adapters non-PCI modules (re-root)".

### Step 3 — PCI modules behind `pci-program` feature gate
- Port the 11 PCI src files (`pci_config, pci_device_routing, pci_dma,
  pci_enumeration, pci_extended_capabilities, pci_msi, acpi_pci_*×3,
  dtb_pci_*×3`) under `#[cfg(feature = "pci-program")]` in `adapters/mod.rs`.
- Add `pci-program` cargo feature (default off) to the kernel crate manifest
  **without adding any new dependency** (R11/C-6).
- Gates: G7 (PCI symbols absent default / present with feature), G6, build clean.
- Commit: "port PCI adapter modules behind pci-program gate".

### Step 4 — Refactor `wiring.rs` to consume the P2 framework
- Replace direct `PlatformGraphBuilder` construction in `freeze_from_madt` with
  the adapter path: build `AdapterFragment`(s) from MADT topology →
  `merge_fragment` / `compose_fragments` → `PlatformGraphBuilder`.
- Preserve the `Phase2PlatformState` public API and `PHASE2_STATE`/`PHASE2_BROKER`
  statics (broker ownership semantics unchanged).
- Gate: G3 golden-vector — `PlatformManifest` byte-identical to pre-P2 output.
- Commit: "refactor wiring.rs to consume P2 adapter framework (golden-vector)".

### Step 5 — Mount 86 sandbox tests host-only via `#[path]`
- Add a host-only test target that includes the 86 sandbox test files via
  `#[path = "..."]` (no kernel-image impact; tests run on host).
- Re-root references inside the mounted tests as needed.
- Gate: G1 host suite +86 files, zero regressions.
- Commit: "mount 86 sandbox tests host-only via #[path]".

### Step 6 — Fuzz harness + negative tests
- Add libfuzzer target `platform_adapter_fuzz` (exercises
  fragment/merge/compose + envelope parsing).
- Add ≥5 fail-closed negative tests: malformed ACPI, malformed DTB, duplicate
  PCI IDs, bad envelope lengths, overflow cursor.
- Gates: G4 (≥1M runs/300s, 0 crashes), G5 (≥5 negatives all `Err`).
- Commit: "add platform_adapter_fuzz harness + fail-closed negatives".

### Step 7 — WS4-CANON-1 + full gate sweep + evidence
- Run WS4-CANON-1 (23/23) native bash AND PowerShell 5.1 (R8).
- Run full gate matrix G1–G7; capture raw logs + SHA-256 (`sha256sum -c` 100%).
- Write campaign ledger `kernel/docs/phase5/platform-adapters/LEDGER.md` and
  final report (per-step table, condition compliance, deviations).
- Commit: "evidence + ledger for phase5-platform-adapters gates".

### Step 8 — Submit report and STOP (R6)
- Produce final report (format per brief). Explicit statement:
  "did NOT self-close; PHASE5_C1_VERIFIED requested".
- **No `*_VERIFIED` marker written.** Architect decides.

---

## 6. Rule compliance checklist (binding)

- R1: one worktree `veridian-c1-adapters-wt`, one branch `phase5-platform-adapters`.
- R2: no edits to `refs/seals/*`, `frozen/phase4-inflight`, `master`,
  `phase4-user-space-sandboxing`, or other campaigns' branches.
- R3: no merges; produce clean branch, architect merges into `phase5-reconciled`.
- R4: drift `db689b9` reported evidence-only, not adopted unilaterally.
- R5: stop-on-red; session-interrupted runs re-run whole.
- R6: no self-close, no `*_VERIFIED` marker.
- R7: one commit per step, message cites gates + rules.
- R8: raw logs committed; SHA-256 full-length; `sha256sum -c` 100%; validators
  run native bash AND PowerShell 5.1.
- R9: artifacts under `kernel/logs/phase5/platform-adapters/` and
  `kernel/docs/phase5/platform-adapters/`; no shared-file edits.
- R10: campaign-local validators `tools/validate_phase5_platform_adapters.{sh,ps1}`.
- R11: `Cargo.lock` unchanged; no new dependencies (any need → stop, ask architect).
- R12: git/build/QEMU/fuzz from WSL; durable run-root on Windows fs; host tests
  from neutral cwd.
- R13: markers data-verified; no unconditional PASS prints.
- WAIT RULE: no kernel code commits until architect announces
  `phase5-reconciled` GREEN.

---

## 7. Open questions — RESOLVED (architect, 2026-08-29)

All four questions answered. See "Architect decisions (Q1–Q4)" near the top of
this PLAN. No open questions remain. Port authorized.

## 8. Deviations from brief (for architect review)

1. **Gating scope:** Brief says "PCI host/IOMMU topology + read-only PCI
   enumeration behind pci-program gate". Due to deep coupling between non-PCI
   modules (`error.rs`, `semantic.rs`, `acpi_semantic.rs`, `dtb_semantic.rs`)
   and PCI types in public type definitions, the **entire** `adapters` module
   is gated behind `pci-program` (not just the 12 PCI modules). This preserves
   the mechanical-port constraint and satisfies C-11. A future decoupling
   refactor can split non-PCI framework availability if desired.
2. **wiring.rs:** The refactored adapter-based `freeze_from_madt` is behind
   `#[cfg(feature = "pci-program")]`; the existing direct-construction path is
   preserved behind `#[cfg(not(feature = "pci-program"))]` to guarantee zero
   regressions for existing `r02b-i1-logical-topology` tests. The golden-vector
   test (G3) runs with `pci-program` enabled.
