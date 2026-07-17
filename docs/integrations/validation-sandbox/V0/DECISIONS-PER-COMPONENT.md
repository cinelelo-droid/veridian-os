# Decisions per Component — V0.R4

> V0.R4 reconciliation on top of V0.R3 commit
> `43e55ed1e47502ca47fbc44735d18e9100636866` (which sits on top of
> V0.R2 `d72e6deb`, V0.R1 `0127c9df`, V0 `e14bff2f`, master
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R4 introduces a **two-dimensional decision taxonomy** and
> recalculates the 21-contract matrix. Changes:
> 1. `adapt` is no longer a current-decision value. The four
>    formerly-adapt VFS-I contracts (VFS-I004, VFS-I005, VFS-I007,
>    VFS-I008) become `reference` with future action `adapt after
>    Plane B`. Same for the five trace/state contracts in §2.1.
> 2. Generic Foundation wording: "four Generic Foundation crates"
>    (three `no_std` crates and one `std` trace crate).
> 3. §G.B contract-row distribution recalculated to `integrate=0,
>    reference=17, blocked=3, not_started=1, exclude=0` — all
>    columns sum to 21.

---

## Decision taxonomy (V0.R4)

| Dimension | Allowed values |
|---|---|
| **Current decision** | `integrate`, `reference`, `blocked`, `not_started`, `exclude` |
| **Future action** | `none`, `adapt after Plane B`, `re-audit in V<n>` |

- **Current decision** is the state **now**.
- **Future action** is an advisory forward note; it does **not** alter
  the current decision and cannot itself be a portable state.
- `adapt` is **no longer a current-decision value**.
- `future-adapt` ceases to appear as if it were a classification.

---

## §0 — V0 row-by-row preservation

The V0 commit's row-by-row classifications are preserved verbatim in
`git show e14bff2f:DECISIONS-PER-COMPONENT.md` for the audit trail.

---

## 1. Sandbox canonical (V7.3R7 at `e2cf830`)

### 1.1 Four Generic Foundation crates (three `no_std` crates and one `std` trace crate)

All marked `reference` pending source audit. No `integrate directly`
before the audit gate clears.

| Crate | `no_std`/`std` | `unsafe` policy | Canonical test count | Current decision | Future action |
|---|---|---|---|---|---|
| `veridian-validation-core` | `no_std` (`#![no_std]`) | `forbid(unsafe_code)` | **1** (V1.R1 source audit: `test_core_abstractions` in `src/lib.rs`, 3 assertions) | **reference** | `re-audit in V1` |
| `veridian-state-machine` | `no_std` | `forbid(unsafe_code)` | **0** (V0 plan; audit at import time) | **reference** | `re-audit in V2` |
| `veridian-fault-injection` | `no_std` | `forbid(unsafe_code)` | **0** (V0 plan; audit at import time) | **reference** | `re-audit in V2` |
| `veridian-trace` | `std` (uses `std::io`) | `forbid(unsafe_code)` | **0** (V0 plan; audit at import time) | **reference** | `re-audit in V2` |

V0.R4 edition policy (carried from V0.R3, unchanged):
- exact-byte import: preserve upstream `edition = 2021` on import
- mixed Cargo editions allowed
- edition bump requires a separate, explicitly justified adaptation commit

For `veridian-trace`: preserve its canonical `Cargo.toml` dependency
declarations on exact import; allow `Cargo.lock` to update through
Cargo; do **not** rewrite `serde`/`serde_json` as root workspace
dependencies unless the canonical manifest itself uses workspace
dependencies or a later justified adaptation explicitly does so.

### 1.2 Generic non-VFS crates

| Crate or file | Current decision | Future action |
|---|---|---|
| `crates/veridian-abi-check` | **reference** | `re-audit in V2` |
| `crates/veridian-validation-cli` | **reference** | `re-audit in V5` |

### 1.3 VFS-specific components

All six root integration tests have a direct `use veridian_vfs_model::…`
import at top-level (verified at `e2cf830`). SHA locking is
orthogonal to VFS coupling. No root test is `integrate`d in V0.R4.

| Component | Direct `use veridian_vfs_model::…`? | Locked? | Current decision | Future action |
|---|---|---|---|---|
| `crates/veridian-vfs-model` | self | n/a | **blocked** | `adapt after Plane B` |
| `tests/adversarial.rs` | yes (line 3) | no | **reference** | `adapt after Plane B` |
| `tests/determinism.rs` | yes (line 2) | no | **reference** | `adapt after Plane B` |
| `tests/fault_rollback.rs` | yes (line 3) | **yes** | **reference** | `adapt after Plane B` |
| `tests/replay.rs` | yes (line 6) | **yes** | **reference** | `adapt after Plane B` |
| `tests/shrinking.rs` | yes (line 6) | **yes** | **reference** | `adapt after Plane B` |
| `tests/vfs_properties.rs` | yes (line 2) | no | **blocked** | `adapt after Plane B` |

### 1.4 Sandbox canonicalized small files

| Component | Current decision | Future action |
|---|---|---|
| `Cargo.toml` workspace (Sandbox) | **reference** | `re-audit in V1` |
| `Cargo.lock` | **reference** | `none` |
| `src/lib.rs` (root stub) | **reference** | `none` |
| `tools/run-final-gates.ps1` | **reference** | `re-audit in V6` |
| Root canonical docs (`README.md`, `ARCHITECTURE.md`, `INVARIANTS.md`, `PHASE_STATUS.md`, `RELEASE_NOTES.md`) | **reference** | `none` |
| `docs/DESIGN_PRINCIPLES.md`, `FAULT_INJECTION.md`, `INTEGRATION_PLAN.md`, `MODEL_LIMITATIONS.md`, `TRACE_FORMAT.md`, `VFS_EVIDENCE_MATRIX.md` | **reference** | `none` |
| `FINAL_GATES.txt`, `LOCKED_TESTS.sha256` | **reference (immutable upstream provenance)** | `none` |

---

## 2. VOS workspace member decisions (target side, `c63927e`)

| # | `package.name` | `manifest_path` | `edition` | `features` | Current decision | Future action |
|---|---|---|---|---|---|---|
| 1 | `veridian-shared` | `<repo>/shared/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 2 | `kernel` | `<repo>/kernel/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 3 | `bootloader` | `<repo>/bootloader/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 4 | `init` | `<repo>/init/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 5 | `read_elf` | `<repo>/read_elf/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 6 | `libveridian` | `<repo>/libveridian/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 7 | `registry` | `<repo>/registry/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 8 | `llm_agent` | `<repo>/llm_agent/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 9 | `vision_agent` | `<repo>/vision_agent/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 10 | `microtensor-kv-cache` | `<repo>/crates/microtensor-kv-cache/Cargo.toml` | `2024` | (none) | **reference** | `none` |
| 11 | `microtensor-core` | `<repo>/crates/microtensor-core/Cargo.toml` | `2024` | (none) | **reference** | `none` |

---

## 3. Decision counts (V0.R4 — four separate non-summing tables)

### §3.A — Canonical component rows

| Group | Row count | `integrate` | `reference` | `blocked` | `exclude` |
|---|---|---|---|---|---|
| Four Generic Foundation crates (§1.1) | 4 | 0 | 4 | 0 | 0 |
| Generic non-VFS crates (§1.2) | 2 | 0 | 2 | 0 | 0 |
| VFS-specific crate (`veridian-vfs-model`) | 1 | 0 | 0 | 1 | 0 |
| Root integration tests (§1.3) | 6 | 0 | 5 | 1 | 0 |
| Canonicalized small files (§1.4) | 7 | 0 | 7 | 0 | 0 |
| **Subtotal §3.A** | **20** | **0** | **18** | **2** | **0** |

### §3.B — Contract rows (21-contract matrix, closed)

Contract-row counts live in `RISKS-AND-BLOCKERS.md §G.B`. The canonical
sandbox-catalog total = **21**. Distribution:

| Current decision | Count |
|---|---|
| `integrate` | 0 |
| `reference` | 17 |
| `blocked` | 3 |
| `not_started` | 1 |
| `exclude` | 0 |
| **Total** | **21** |

Mathematical closure: 0 + 17 + 3 + 1 + 0 = 21 ✓

### §3.C — Always-excluded path/ref rows

| Group | Row count | `exclude` |
|---|---|---|
| Sandbox reject-class refs | 3 | 3 |
| Separate product | 1 | 1 |
| Other pre-V0 ephemera | 4 | 4 |
| **Subtotal §3.C** | **8** | **8** |

### §3.D — V8 informational rows

No V8 component is authorized for direct import by V0. Each component
remains reference-only until a component-level re-audit in its named
future phase. V8 transcripts, locks and closure claims remain
non-canonical for VOS.

| Group | Row count | Current decision | Future action |
|---|---|---|---|
| V8 design docs (`docs/v8/*`) | 13 | `reference` | `re-audit in V<n>` (per component) |
| V8 new crates/modules | 4 | `reference` | campaign re-audit V4; provenance re-audit V5; runner/CI re-audit V6; adapter only after target subsystem exists |
| V8-only PowerShell runners | 10 | `reference` | `re-audit in V6` |
| V8 top-level gate & lock artefacts | 36 | `reference` | `none` (non-canonical for VOS) |
| **Subtotal §3.D** | **63** | **63 reference** | per component |

### §3 totals — NEVER SUMMED

| Subtotal | Row count |
|---|---|
| §3.A canonical component rows | 20 |
| §3.B contract rows (21-contract matrix) | 21 |
| §3.C always-excluded path/ref rows | 8 |
| §3.D V8 informational rows | 63 |

---

## 4. Out-of-scope items (always-excluded)

| Path / class | Current decision |
|---|---|
| `/mnt/c/Users/leo1l/veridian-validation-integration/` | **exclude** |
| Dirty detached sandbox `c9b88a7` worktree | **exclude** |
| `master @ 3aee093` of sandbox | **exclude** |
| `validation-v8-r2-lock-check @ 1cf1595` of sandbox | **exclude** |
| `veridian-vfs-stage7*` audit dirs | **exclude** |
| All V8 PowerShell `tools/run-v8*` scripts | **exclude** |
| Upstream `FINAL_GATES.txt`, `LOCKED_TESTS.sha256` | **exclude (immutable)** |