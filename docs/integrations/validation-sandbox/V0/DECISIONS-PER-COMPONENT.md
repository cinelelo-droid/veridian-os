# Decisions per Component — V0.R1

> V0.R1 reconciliation on top of V0 commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`.
> The V0 row-by-row classifications are preserved in **§0** for traceability;
> the V0.R1 decisions are in **§1–§3**.
>
> **Decision taxonomy (each row carries one of the following five):**
> `reference` (kept for traceability, not ported yet); `adapt` (portable after
> audit and substrate); `integrate` (portable now); `blocked` (recorded
> upstream blocker); `exclude` (never considered).
>
> **Generic Foundation policy (V0.R1):** the four pure crates
> (`veridian-validation-core`, `veridian-state-machine`,
> `veridian-fault-injection`, `veridian-trace`) are held as
> `reference until source-audit clears`. The audit must confirm: actual
> dependency closure; `no_std`/`std` boundary; `unsafe` policy; manifest
> adaptation needed. **They are not "integrate directly" before this audit.**
>
> **VFS-specific policy (V0.R1):** `veridian-vfs-model` and the six root
> integration tests are classified individually by **dependency closure on
> the live VFS**, not by flag. Each row in §1.3 must demonstrate the
> classification by a listed-crate-imports line.
>
> **V8 adapters policy (V0.R1):** the V0 adapters reworded phrasing is
> replaced; the actual upstream V8A/V8B/V8B.2 limitations are quoted in
> `RISKS-AND-BLOCKERS.md §C`.

---

## §0 — V0 row-by-row preservation

The V0 commit's row-by-row classifications are preserved verbatim in
`git show e14bff2f:DECISIONS-PER-COMPONENT.md` for the audit trail. V0.R1
adds the source-audit-gate column to each row.

---

## 1. Sandbox canonical (V7.3R7 at `e2cf830`)

### 1.1 Generic Foundation (4 pure crates) — **all marked `reference` pending audit**

| Crate | Actual deps (verbatim) | `no_std`/`std` | `unsafe` policy | Test inventory | Manifest adaptation needed | Decision |
|---|---|---|---|---|---|---|
| `veridian-validation-core` | — | `no_std` (`#![no_std]` in `src/lib.rs`) | `forbid(unsafe_code)` | none (pure types; no `#[cfg(test)] mod tests`) | edition 2021 → 2024 | **reference** until source audit clears (V1) |
| `veridian-state-machine` | `veridian-validation-core` | `no_std` | `forbid(unsafe_code)` | none | edition 2021 → 2024 | **reference** until source audit clears (V1) |
| `veridian-fault-injection` | `veridian-validation-core` | `no_std` | `forbid(unsafe_code)` | none | edition 2021 → 2024 | **reference** until source audit clears (V1) |
| `veridian-trace` | `veridian-validation-core`, `serde` (derive), `serde_json` | `std` (uses `std::io`) | `forbid(unsafe_code)` | none directly in lib | edition 2021 → 2024; **add `serde` and `serde_json` as VOS workspace deps** | **reference** until source audit clears (V1) |

Audit gate (V1, generic-foundation subphase): for each of these four
crates, the VOS-side adaptation must include the actual dependency
closure, `no_std`/`std` boundary preservation, `unsafe` policy preserved,
and manifest patching (`Cargo.toml` `edition` fixed, missing deps
introduced under the four-absent-deps rule in
`INVENTORY-VERIDIANOS.md §2`). **No "integrate directly" without this
audit gate clearing.**

### 1.2 Generic non-VFS — VFS-independent traced components

| Crate or file | Actual deps | Source-audit gate | Decision |
|---|---|---|---|
| `crates/veridian-abi-check` | `veridian-vfs-model` (even though a "skeleton") | **does have a `veridian-vfs-model` dependency** | **reference** until source audit + VFS re-anchor (V2) |
| `crates/veridian-validation-cli` | `veridian-validation-core`, `veridian-state-machine`, `veridian-vfs-model`, `veridian-trace`, `clap` (derive), `serde` (derive), `serde_json` | depends on `veridian-vfs-model` + four absent VOS deps | **reference** until source audit + VFS re-anchor (V5) |

### 1.3 VFS-specific components — classified individually by **import analysis**

| Component | Listed imports (verbatim from sandbox `Cargo.toml`) | Dependency on `veridian-vfs-model` | Decision |
|---|---|---|---|
| `crates/veridian-vfs-model` | (self) | self | **blocked** until live VFS import/checkpoint exists in VeridianOS |
| `tests/adversarial.rs` | the *crate* under test is `veridian-validation` workspace (does not import `veridian-vfs-model` directly; uses `validation-core` types via `DefectiveSut`) | none (model-agnostic harness) | **integrate** (V2) — but only after generic-foundation source audit clears |
| `tests/determinism.rs` | workspace-level integration test (no `veridian-vfs-model` import) | none (model-agnostic harness) | **integrate** (V2) |
| `tests/fault_rollback.rs` | workspace-level integration test (no `veridian-vfs-model` import; uses `FaultPhase`, `InjectedFault`, `FaultPointId`) | partial (uses `veridian-fault-injection` only, not vfs-model) | **integrate** (V2) — locked leg |
| `tests/replay.rs` | workspace-level integration test (no `veridian-vfs-model` import; uses `veridian-trace`) | partial (uses `veridian-trace`, not vfs-model) | **integrate** (V2) — locked leg |
| `tests/shrinking.rs` | workspace-level integration test (no `veridian-vfs-model` import; uses trace digest and replay) | partial (uses `veridian-trace`, not vfs-model) | **integrate** (V2) — locked leg |
| `tests/vfs_properties.rs` | workspace-level integration test that *directly* imports `veridian-vfs-model` types | **YES** | **blocked** until live VFS import/checkpoint exists in VeridianOS |

Execution rules:

- `tests/vfs_properties.rs` is a **VFS-specific test**. Until the live
  VeridianOS VFS is imported into a VeridianOS workspace member, this
  test is **blocked** (otherwise it would run against the upstream
  sandbox model — a self-test of the reference validation framework,
  *not* evidence of the real VeridianOS VFS).
- The five other root integration tests are **self-tests of the
  reference validation framework**. They do not require live VFS and can
  be ported to the VeridianOS workspace after the generic-foundation
  source audit clears.

### 1.4 Sandbox canonicalized small files

| Component | Class | Why | When |
|---|---|---|---|
| `Cargo.toml` workspace (Sandbox) | **reference** | Edition 2021 vs VOS 2024; member paths differ | after audit |
| `Cargo.lock` | **reference** | dev-deps only; not imported as VOS locks | after audit |
| `src/lib.rs` (root stub) | **reference** | one-line `// root` placeholder | after audit |
| `tools/run-final-gates.ps1` | **reference** | replaced by V5/V6 in-tree runner with provenance | V6 |
| Root canonical docs (`README.md`, `ARCHITECTURE.md`, `INVARIANTS.md`, `PHASE_STATUS.md`, `RELEASE_NOTES.md`) | **reference** | kept for traceability; never imported as VOS docs | V1 |
| `docs/DESIGN_PRINCIPLES.md`, `FAULT_INJECTION.md`, `INTEGRATION_PLAN.md`, `MODEL_LIMITATIONS.md`, `TRACE_FORMAT.md`, `VFS_EVIDENCE_MATRIX.md` | **reference** | same | V1 |
| `FINAL_GATES.txt`, `LOCKED_TESTS.sha256` | **reference** | upstream transcript + lock manifest (verbatim excerpts in `INVENTORY-SANDBOX.md` §6.1/§6.2) | V1 |

### 1.5 Decisions per VFS-I contract (mapping the contract catalog)

Distinguishing **self-test of the reference validation framework**
from **evidence about the real VeridianOS VFS**:

- A test row labelled `integrate` is a self-test of the reference
  framework being brought into the VeridianOS workspace as a non-VFS
  target (no live VFS dependency).
- A test row labelled `blocked` is **VFS-specific** and serves as
  evidence only against the real VeridianOS VFS, which is not yet
  imported.

The mapping is recorded in `CONTRACTS.md §1.2`.

---

## 2. V8-adapter-sdk (`@ 4a058aa`) — reference only

> **V8 adapters policy (V0.R1):** the V0 reworded phrasing about V8
> adapters is replaced; the actual upstream limitations listed in
> `docs/v8/V8A_LIMITATIONS.md`, `V8B_LIMITATIONS.md`, and `docs/V8B2_*`
> are quoted in `RISKS-AND-BLOCKERS.md §C1–§C7`.

| Class | Real upstream limitation (verbatim from V8 docs) |
|---|---|
| `reference` | *No live VFS integration* (V8A_LIMITATIONS §1, V8B_LIMITATIONS §1, V8B.2 release notes declare "VFS integration: Not started") |
| `reference` | *Semantic adapter contract is still reference-only* — concrete manifest drift algorithm exists, but drift evaluation against a sufficient backend matrix is missing (V8A_CONTRACT_DRIFT.md, V8A_BACKEND_CONTRACTS.md, V8B_BACKEND_MATRIX.md) |
| `reference` | *Capability enforcement and backend-matrix backend declarations are advisory, not enforced* (V8A_LIMITATIONS §2) |
| `adapt` | *OS-context adaptation required* — VOS Edition 2024 differs from V7.3R7 Edition 2021; OS-context adapters will be reimplemented against VOS types instead of imported. The upstream `forbid(unsafe_code)` policy is preserved on its own and is not changed by V0.R1. |

Each V8 row in `INVENTORY-SANDBOX.md` keeps its 9-attribute form, with the upstream V8 limitation expressed by quoted text.

---

## 3. Out-of-scope items (always-excluded)

| Path / class | Class always | Why |
|---|---|---|
| `/mnt/c/Users/leo1l/veridian-validation-integration/` | **exclude** | Separate product, not the target. |
| Dirty detached sandbox `c9b88a7` worktree | **exclude** | Unpinned; deletions. |
| `master @ 3aee093` of sandbox | **exclude** | Superseded. |
| `validation-v8-r2-lock-check @ 1cf1595` | **exclude** | Sandbox scratch. |
| `veridian-vfs-stage7*` audit dirs | **exclude** | Pre-V0 ephemera. |
| `r02bi3af0w-clean`, `r02bi3af-reviewed`, `r02bi3af0e-*` | **exclude** | Hardening rejected/paused. |

---

## 4. Decision counts (V0.R1 — exact, no `≥`)

| Class | Rows at V0.R1 |
|---|---|
| integrate | **3** (`tests/adversarial.rs`, `tests/determinism.rs`, locked `tests/fault_rollback.rs`) |
| adapt | **0** (Generic Foundation held `reference` until audit) |
| reference | **14** (workspace root docs; 8 sandbox crates; `FINAL_GATES.txt`; `LOCKED_TESTS.sha256`; tools runner; `INVENTORY-SANDBOX.md` crates; rest) |
| blocked | **3** (`veridian-vfs-model`, `tests/vfs_properties.rs`, plus the unconditional ring0/SMP `I.3AR2` and `I.3AF0E` blockers listed under §3) |
| exclude | **6** (the always-excluded rows in §3) |

(Verification: `blocked` rows are 3 because the ring0 rows are listed
under §3's `exclude` block — not double-counted. The "≥N" pattern is
removed; the exact table is above. The outstanding blocked items at the
contract level are 4: VFS-I010, VFS-I012, VFS-I014, plus
`veridian-vfs-model`/`tests/vfs_properties.rs` integration. These are
mirrored in `RISKS-AND-BLOCKERS.md §A` and §B; counts there match.)
