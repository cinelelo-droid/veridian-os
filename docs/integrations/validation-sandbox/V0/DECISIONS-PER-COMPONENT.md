# Decisions per Component — V0.R3

> V0.R3 reconciliation on top of V0.R2 commit
> `d72e6deb3385d1fb2443255f3d0eb234e2fd7409` (which sits on top of
> V0.R1 `0127c9df3d61235914b99dfadfaab4ec63f5d423`, V0
> `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`, master baseline
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R3 closes two remaining blockers:
> 1. **§1.1 audit-gate column** — phrase `edition 2021 → 2024` is
>    removed; replaced with the V0.R3 edition policy (exact-import
>    first; `edition = 2021` preserved; edition bump requires a
>    separate, explicitly justified adaptation commit).
> 2. **§3 counts** — split into **four separate reproducible tables**
>    (A canonical component rows; B contract rows; C always-excluded
>    path/ref rows; D V8 informational rows). Categories are kept
>    distinct and never summed.

---

## Decision taxonomy (V0.R3)

> **integrate** = portable **now**, with no blocked VFS dependency.
> **reference** = preserved, not ported (every VFS-coupled root test).
> **blocked** = cannot be ported until the named blocker clears.
> **future-adapt** = descriptive forward note, **not** a current
> decision state.
>
> V0.R3 explicitly forbids using "integrate (V2)", "integrate (V2,
> locked leg)", "integrate (locked)", or "integrate V2" for any root
> test in V0. Root tests are VFS-coupled (`use veridian_vfs_model::…`
> at top of each file) and stay `reference` (5) or `blocked` (1) until
> Plane B unblocks.
>
> **Generic Foundation policy (V0.R3):** the four pure crates
> (`veridian-validation-core`, `veridian-state-machine`,
> `veridian-fault-injection`, `veridian-trace`) are held as
> `reference until source-audit clears`. No "integrate directly" before
> the audit gate clears.
>
> **VFS-specific policy (V0.R3):** `veridian-vfs-model` and the six
> root integration tests are classified individually by **dependency
> closure on the live VFS / direct `veridian_vfs_model::…` import**.
> Per-test decisions are below.
>
> **V8 adapters policy (V0.R3):** the V0 reworded phrasing about V8
> adapters is replaced; the actual upstream V8A/V8B/V8B.2 limitations
> are quoted in `RISKS-AND-BLOCKERS.md §C1–§C7`.

---

## §0 — V0 row-by-row preservation

The V0 commit's row-by-row classifications are preserved verbatim in
`git show e14bff2f:DECISIONS-PER-COMPONENT.md` for the audit trail.
V0.R3 adds the V0.R3 4-table count split below (§3) and the V0.R3
edition policy (§1.1).

---

## 1. Sandbox canonical (V7.3R7 at `e2cf830`)

### 1.1 Generic Foundation (4 pure crates) — **all marked `reference` pending audit**

| Crate | Actual deps (verbatim) | `no_std`/`std` | `unsafe` policy | Canonical test count | V0.R3 edition policy | Manifest adaptation needed (after exact import) | Decision |
|---|---|---|---|---|---|---|---|
| `veridian-validation-core` | — | `no_std` (`#![no_std]` in `src/lib.rs`) | `forbid(unsafe_code)` | **0** (pure types; no `#[cfg(test)] mod tests`) | `edition = 2021` preserved on import; mixed editions allowed; bump requires separate justified commit | edition bump only if VOS policy mandates, recorded as distinct commit | **reference** until source audit clears (V1) |
| `veridian-state-machine` | `veridian-validation-core` | `no_std` | `forbid(unsafe_code)` | **0** | `edition = 2021` preserved; bump requires separate justified commit | edition bump only if VOS policy mandates | **reference** until source audit clears (V2) |
| `veridian-fault-injection` | `veridian-validation-core` | `no_std` | `forbid(unsafe_code)` | **0** | `edition = 2021` preserved; bump requires separate justified commit | edition bump only if VOS policy mandates | **reference** until source audit clears (V2) |
| `veridian-trace` | `veridian-validation-core`, `serde` (derive), `serde_json` | `std` (uses `std::io`) | `forbid(unsafe_code)` | **0** | `edition = 2021` preserved; bump requires separate justified commit | edition bump only if VOS policy mandates; **add `serde` and `serde_json` as VOS workspace deps** | **reference** until source audit clears (V2) |

Audit gate (V1, generic-foundation subphase): for each of these four
crates, the VOS-side adaptation must include the actual dependency
closure, `no_std`/`std` boundary preservation, `unsafe` policy preserved,
hash-equality gate per `PLAN-V0-V7.md` §8, and (post-import) any
manifest adaptation under the four-absent-deps rule in
`INVENTORY-VERIDIANOS.md §2`. **No "integrate directly" without this
audit gate clearing.** V1 must additionally record `canonical
unit/integration test count = 0` in its summary; `cargo test` exit 0 is
compile/test-harness evidence only, not behavioural coverage.

### 1.2 Generic non-VFS — VFS-independent traced components

| Crate or file | Actual deps | Source-audit gate | Decision |
|---|---|---|---|
| `crates/veridian-abi-check` | `veridian-vfs-model` (even though a "skeleton") | **does have a `veridian-vfs-model` dependency**; gated by Plane B | **reference** until source audit + VFS re-anchor |
| `crates/veridian-validation-cli` | `veridian-validation-core`, `veridian-state-machine`, `veridian-vfs-model`, `veridian-trace`, `clap` (derive), `serde` (derive), `serde_json` | depends on `veridian-vfs-model` + four absent VOS deps | **reference** until source audit + VFS re-anchor |

### 1.3 VFS-specific components — classified individually by **direct-import analysis**

Per-test dependency closure is recorded in full in `INVENTORY-SANDBOX.md §4.1`.
Every one of the six root integration tests imports `veridian_vfs_model::…`
directly at top-level (verified at `e2cf830`). Five tests therefore are
`reference` with the exact reason *"direct VFS-model dependency; external
provenance reference only"*; `tests/vfs_properties.rs` is `blocked` per
Plane B single state. **None of the six root tests is `integrate` in
V0.R3**, regardless of SHA-locked status.

| Component | Listed imports (verbatim from sandbox) | Direct `use veridian_vfs_model::…`? | Decision (V0.R3) |
|---|---|---|---|
| `crates/veridian-vfs-model` | (self) | self | **blocked** until live VFS import/checkpoint exists in VeridianOS |
| `tests/adversarial.rs` | `veridian_validation_core`, `veridian_vfs_model` | **yes** (line 3 `use veridian_vfs_model::*;`) | **reference** (direct VFS-model dependency; external provenance reference only) |
| `tests/determinism.rs` | `veridian_state_machine`, `veridian_vfs_model` | **yes** (line 2 `use veridian_vfs_model::{vfs_invariants, VfsModelSystem, VfsStateMachineModel};`) | **reference** (direct VFS-model dependency; external provenance reference only) |
| `tests/fault_rollback.rs` | `veridian_fault_injection`, `veridian_validation_core`, `veridian_vfs_model` | **yes** (line 3 + qualified paths) | **reference** (direct VFS-model dependency; external provenance reference only); SHA-locked but SHA locking does not promote to `integrate` |
| `tests/replay.rs` | `veridian_trace`, `veridian_validation_core`, `veridian_vfs_model`, `veridian_validation_cli` | **yes** (line 6) | **reference** (direct VFS-model dependency; external provenance reference only); SHA-locked but SHA locking does not promote to `integrate` |
| `tests/shrinking.rs` | `veridian_trace`, `veridian_validation_core`, `veridian_vfs_model`, `veridian_validation_cli` | **yes** (line 6) | **reference** (direct VFS-model dependency; external provenance reference only); SHA-locked but SHA locking does not promote to `integrate` |
| `tests/vfs_properties.rs` | `veridian_validation_core`, `veridian_vfs_model` | **yes** (line 2 + qualified paths) | **blocked** until live VFS import/checkpoint exists in VeridianOS |

Execution rules:

- `tests/vfs_properties.rs` is a **VFS-specific test**. Until the live
  VeridianOS VFS is imported into a VeridianOS workspace member, this
  test is **blocked** (otherwise it would run against the upstream
  sandbox model — a self-test of the reference validation framework,
  *not* evidence of the real VeridianOS VFS).
- The other five root integration tests are **self-tests of the
  reference validation framework**, but each one has a *direct*
  `use veridian_vfs_model::…` at top-level (per `INVENTORY-SANDBOX.md §4.1`
  and verified at `e2cf830`). They cannot be ported as standalone
  tests in VOS until Plane B unblocks (see `RISKS-AND-BLOCKERS.md §D`).
- V0.R3 forward note (NOT current decision state): the six root tests
  are *future adaptation candidates after Plane B unblocks*. Until
  that time, every row's decision is `reference` or `blocked` only.

### 1.4 Sandbox canonicalized small files

| Component | Class | Why | When |
|---|---|---|---|
| `Cargo.toml` workspace (Sandbox) | **reference** | Edition 2021 vs VOS 2024; member paths differ; V0.R3 keeps `edition = 2021` on grafted members until a justified bump commit | after audit |
| `Cargo.lock` | **reference** | dev-deps only; not imported as VOS locks | after audit |
| `src/lib.rs` (root stub) | **reference** | one-line `// root` placeholder | after audit |
| `tools/run-final-gates.ps1` | **reference** | replaced by V5/V6 in-tree runner with provenance | V6 |
| Root canonical docs (`README.md`, `ARCHITECTURE.md`, `INVARIANTS.md`, `PHASE_STATUS.md`, `RELEASE_NOTES.md`) | **reference** | kept for traceability; never imported as VOS docs | V1 |
| `docs/DESIGN_PRINCIPLES.md`, `FAULT_INJECTION.md`, `INTEGRATION_PLAN.md`, `MODEL_LIMITATIONS.md`, `TRACE_FORMAT.md`, `VFS_EVIDENCE_MATRIX.md` | **reference** | same | V1 |
| `FINAL_GATES.txt`, `LOCKED_TESTS.sha256` | **reference (immutable upstream provenance)** | upstream transcript + lock manifest; never replaced or impersonated by VOS | V1 |

### 1.5 Decisions per VFS-I contract (mapping the contract catalog)

Self-test vs. real-VFS evidence: see `CONTRACTS.md §1.3` for the
V0.R3 decision taxonomy. The mapping for each VFS-I is recorded in
`CONTRACTS.md §1.2`. **None of the locked legs in `CONTRACTS.md §2.1`
port to V1 or V2**, because the hosting root tests are VFS-coupled.

---

## 2. VOS workspace member decisions (target side, `c63927e`)

| # | `package.name` | `manifest_path` | `edition` | `features` | Decision |
|---|---|---|---|---|---|
| 1 | `veridian-shared` | `<repo>/shared/Cargo.toml` | `2024` | (none) | **reference** (untouched; carrier of ring0/shared types) |
| 2 | `kernel` | `<repo>/kernel/Cargo.toml` | `2024` | (none) | **reference** (host-side tests in `kernel/tests/r01a-host`; no VOS root `tests/`) |
| 3 | `bootloader` | `<repo>/bootloader/Cargo.toml` | `2024` | (none) | **reference** (untouched; out of V0/V1 scope) |
| 4 | `init` | `<repo>/init/Cargo.toml` | `2024` | (none) | **reference** (untouched; out of V0/V1 scope) |
| 5 | `read_elf` | `<repo>/read_elf/Cargo.toml` | `2024` | (none) | **reference** (untouched; out of V0/V1 scope) |
| 6 | `libveridian` | `<repo>/libveridian/Cargo.toml` | `2024` | (none) | **reference** (untouched; shared library) |
| 7 | `registry` | `<repo>/registry/Cargo.toml` | `2024` | (none) | **reference** (untouched; depends on `libveridian`) |
| 8 | `llm_agent` | `<repo>/llm_agent/Cargo.toml` | `2024` | (none) | **reference** (untouched; depends on `libveridian`, `microtensor-kv-cache`, `microtensor-core`) |
| 9 | `vision_agent` | `<repo>/vision_agent/Cargo.toml` | `2024` | (none) | **reference** (untouched; depends on `libveridian`) |
| 10 | `microtensor-kv-cache` | `<repo>/crates/microtensor-kv-cache/Cargo.toml` | `2024` | (none) | **reference** (untouched; no external dependencies) |
| 11 | `microtensor-core` | `<repo>/crates/microtensor-core/Cargo.toml` | `2024` | (none) | **reference** (untouched; no mandatory dependencies; `no_std` + `alloc`) |

No VOS member is `integrate`d, `adapt`ed, or modified by V0/V0.R1/V0.R2/V0.R3 — all remain `reference`.

---

## 3. Decision counts (V0.R3 — four separate non-summing tables)

The V0.R3 §G split replaces the V0.R1 mixed total. Each table reports
its own row count and the decision distribution for that category.
Categories are kept distinct and **never summed**.

### §3.A — Canonical component rows (`§1.1` + `§1.2` + `§1.3` of this file)

Each row is one canonical sandbox component (crate or root test).

| Group | Row count | `integrate` | `adapt` | `reference` | `blocked` | `exclude` |
|---|---|---|---|---|---|---|
| Generic Foundation crates (§1.1) | 4 | 0 | 0 | 4 | 0 | 0 |
| Generic non-VFS crates (§1.2) | 2 | 0 | 0 | 2 | 0 | 0 |
| VFS-specific crate (`veridian-vfs-model`) | 1 | 0 | 0 | 0 | 1 | 0 |
| Root integration tests (§1.3) | 6 | 0 | 0 | 5 | 1 | 0 |
| **Subtotal §3.A** | **13** | **0** | **0** | **11** | **2** | **0** |

### §3.B — Contract rows (canonical table in `RISKS-AND-BLOCKERS.md §G.B`)

Contract-row counts live in `RISKS-AND-BLOCKERS.md §G.B` (the canonical
sandbox-catalog totals live in the four-table breakdown in that file).
`CONTRACTS.md §5` is a forward-reference pointer that defers to
`RISKS-AND-BLOCKERS.md §G` and does not itself carry the row table.
The canonical sandbox-catalog total for §3.B = **21** (15 VFS-I + 5
trace/state + 1 manifest). Distribution: `integrate` = 0,
`adapt` = 4, `reference` = 7, `blocked` = 3, `not_started` = 1
(invariant-level; not test-level). Test-level decisions for hosting
root tests live in §3.A.

### §3.C — Always-excluded path/ref rows (`§4` + `INVENTORY-SANDBOX.md §7` + `BASELINE.md §5`)

| Group | Row count | `exclude` |
|---|---|---|
| Sandbox reject-class refs (dirty `c9b88a7`; `master @ 3aee093`; `validation-v8-r2-lock-check @ 1cf1595`) | 3 | 3 |
| Separate product (`validation-integration @ 629b0af`) | 1 | 1 |
| Other pre-V0 ephemera (`veridian-vfs-stage7*_final_freeze.md` audits, separate-product dirs) | 4 | 4 |
| **Subtotal §3.C** | **8** | **8** |

### §3.D — V8 informational rows (`§1.5` of this file + `INVENTORY-SANDBOX.md §5`)

| Group | Row count | `reference` | `adapt` |
|---|---|---|---|
| V8 design docs (`docs/v8/*`) | 13 | 13 | 0 |
| V8 new crates/modules (`crates/veridian-campaign`, `crates/veridian-vfs-campaign`, `crates/veridian-adapters` V8 src, `validation-cli` V8src) | 4 | 4 | 0 |
| V8-only PowerShell runners (`tools/run-v8*`, `tools/run-workspace-baseline.ps1`) | 10 | 10 | 0 |
| V8 top-level gate & lock artefacts (`V8A_*`, `V8B_*`, `V8B2_*`) | 36 | 36 | 0 |
| **Subtotal §3.D** | **63** | **63** | **0** |

### §3 totals — NEVER SUMMED

| Subtotal | Row count |
|---|---|
| §3.A canonical component rows | 13 |
| §3.B contract rows (canonical sandbox catalog) | 21 |
| §3.C always-excluded path/ref rows | 8 |
| §3.D V8 informational rows | 63 |

**The four subtotals are kept distinct.** The V0.R1 catalog total of
"33" was the result of summing unrelated categories; V0.R3 abandons
that aggregation by reporting each category on its own.

---

## 4. Out-of-scope items (always-excluded)

| Path / class | Class always | Why |
|---|---|---|
| `/mnt/c/Users/leo1l/veridian-validation-integration/` | **exclude** | Separate product, not the target. |
| Dirty detached sandbox `c9b88a7` worktree | **exclude** | Unpinned; deletions. |
| `master @ 3aee093` of sandbox | **exclude** | Superseded. |
| `validation-v8-r2-lock-check @ 1cf1595` of sandbox | **exclude** | Sandbox scratch. |
| `veridian-vfs-stage7*` audit dirs | **exclude** | Pre-V0 ephemera. |
| All V8 PowerShell `tools/run-v8*` scripts | **exclude** | Recorded for traceability only; not imported. |
| Upstream `FINAL_GATES.txt`, `LOCKED_TESTS.sha256` | **exclude (immutable)** | immutable provenance; never replaced or impersonated by VOS |