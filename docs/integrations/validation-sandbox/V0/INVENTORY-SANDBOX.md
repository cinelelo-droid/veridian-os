# Validation Sandbox — Inventory (V0.R3)

> V0.R3 reconciliation on top of V0.R2 commit
> `d72e6deb3385d1fb2443255f3d0eb234e2fd7409` (which sits on top of
> V0.R1 `0127c9df3d61235914b99dfadfaab4ec63f5d423`, V0
> `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`, master baseline
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> Canonical upstream at
> `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative/`
> (read-only), pinned at `validation-v7.3r7-final @
> e2cf8307c5d952d06d2a2f751511cf4a827b1779`.
>
> V8 reference-only at `validation-v8-adapter-sdk @ 4a058aa`.
>
> V0.R3 closes two §4.1 blockers:
> 1. The *Compiles when veridian-vfs-model is removed from
>    workspace?* field is **explicitly falsified** for every one of
>    the six root integration tests, on the strength of verified
>    top-level `use veridian_vfs_model::…` lines at `e2cf830`. The
>    earlier `not proven` is replaced with `"No — direct import of
>    veridian_vfs_model"`.
> 2. None of the six root tests is `integrate`d in V0.R3; SHA locking
>    does not promote a VFS-coupled test to generic.

---

## 1. Three-class provenance schema

| Class | Ref | Status in V0.R3 |
|---|---|---|
| **canonical** | `validation-v7.3r7-final @ e2cf830` | frozen; sole authoritative pin |
| **reference** | `validation-v8-adapter-sdk @ 4a058aa` | informational only; never imported |
| **rejected** | dirty `c9b88a7`; `master @ 3aee093`; `validation-v8-r2-lock-check @ 1cf1595`; `validation-integration @ 629b0af` (separate product) | never read, never cited |

---

## 2. Canonical (V7.3R7) — top-level layout at `e2cf830`

```
Cargo.toml                              # workspace, 8 members (verbatim inventory §3)
Cargo.lock                              # reference only here
ARCHITECTURE.md
INVARIANTS.md                           # 15 VFS-I001..VFS-I015 (verbatim in CONTRACTS.md §1)
PHASE_STATUS.md                         # V7.3 marked CONCLUÍDO at e2cf830
README.md
RELEASE_NOTES.md
FINAL_GATES.txt                         # 422 lines; 15,603 bytes; sha256 339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836 (§6.2); immutable upstream provenance
LOCKED_TESTS.sha256                     # locks exactly three of the six root integration tests (§6.1); immutable upstream provenance
src/lib.rs                              # root stub (one-line `// root`)
tests/                                  # six root integration tests (adversarial, determinism, fault_rollback, replay, shrinking, vfs_properties)
tools/run-final-gates.ps1               # self-checking gate runner PowerShell
docs/                                   # DESIGN_PRINCIPLES, FAULT_INJECTION, INTEGRATION_PLAN, MODEL_LIMITATIONS, TRACE_FORMAT, VFS_EVIDENCE_MATRIX
crates/                                 # eight microcrates (verbatim inventory §3)
```

---

## 3. Canonical — eight crates (verbatim from `Cargo.toml [workspace.members]` at `e2cf830`)

| Crate | Edition | Purpose | Direct deps (verbatim) | `unsafe` | `no_std` | Source audit pending? |
|---|---|---|---|---|---|---|
| `veridian-validation-core` | 2021 | id/invariant/report/system/violation base types | — | forbidden (lib.rs `forbid(unsafe_code)` / `deny(unsafe_code)`) | yes (`#![no_std]`) | yes |
| `veridian-state-machine` | 2021 | action-trace generator, model, runner | `veridian-validation-core` | forbidden | yes | yes |
| `veridian-fault-injection` | 2021 | `FaultPhase`, `FaultPointId`, `InjectedFault` types | `veridian-validation-core` | forbidden | yes | yes |
| `veridian-trace` | 2021 | trace io + JSON schema + digest | `veridian-validation-core`, `serde` (derive), `serde_json` | forbidden | no | yes |
| `veridian-vfs-model` | 2021 | entities, invariants, operations, reference, state, SUT model | `veridian-validation-core`, `veridian-state-machine`, `veridian-fault-injection`, `serde` (derive) | forbidden | yes | yes |
| `veridian-abi-check` | 2021 | generic ABI check (skeleton, still scaffolding) | `veridian-vfs-model`; build-deps: `toml`, `serde` (derive) | forbidden | no | yes |
| `veridian-validation-cli` | 2021 | DTO helpers + binary target | `veridian-validation-core`, `veridian-state-machine`, `veridian-vfs-model`, `veridian-trace`, `clap` (derive), `serde` (derive), `serde_json` | (let `unsafe` flow) | no | yes |
| `veridian-adapters` | 2021 | `SystemAdapter` trait; `RealVfsAdapter`, `KernelCapabilityAdapter` stubs | `veridian-validation-core` | forbidden | yes | yes |

All crates are workspace-version `0.1.0`.

**V0.R3 edition policy (kept here for convenience; full statement in
`PLAN-V0-V7.md` V1 edition policy):**

```text
1. copy veridian-validation-core Cargo.toml and source bytes exactly from e2cf830;
2. preserve edition = 2021 for the initial import;
3. record upstream Git blob IDs and SHA-256 values;
4. add only crates/veridian-validation-core to the VOS workspace members;
5. allow Cargo.lock to change only if Cargo actually updates it;
6. do not alter source bytes;
7. an edition bump requires a separate, explicitly justified adaptation
   commit after the exact import gates pass.
```

Mixed Cargo editions are allowed. Same default (exact-import first,
adaptation second) applies to V2.

---

## 4. Canonical — six root integration tests (verbatim from `tests/`)

### 4.0 Test file summary

| File | Lines | Purpose | In `LOCKED_TESTS.sha256`? | Top-level `use veridian_vfs_model::…`? |
|---|---|---|---|---|
| `tests/adversarial.rs` | 321 | `DefectiveSut` adversarial scenarios | no | **yes** (line 3 `use veridian_vfs_model::*;`) |
| `tests/determinism.rs` | 31 | Two-run equality on `StateMachineRunner` reports (`test_determinism`) | no | **yes** (line 2 `use veridian_vfs_model::{vfs_invariants, VfsModelSystem, VfsStateMachineModel};`) |
| `tests/fault_rollback.rs` | 304 | Fault-injected rollback scenarios (`setup_fault_base`, `fault_after_reservation_rolls_back`, …) | **yes** | **yes** (line 3 + qualified paths) |
| `tests/replay.rs` | 734 | Replay equality, digest-based state comparison | **yes** | **yes** (line 6) |
| `tests/shrinking.rs` | 378 | Canonical shrink helpers + `DefectiveForTest` | **yes** | **yes** (line 6) |
| `tests/vfs_properties.rs` | 824 | VFS property suite | no | **yes** (line 2 + qualified paths) |

### 4.1 Six-root-test dependency closure (V0.R3 — explicit, per-test)

The table below records the dependency surface as it exists at the
canonical pin `e2cf830`. The `Compiles when veridian-vfs-model is
removed from workspace?` field is explicitly fixed to `"No — direct
import of veridian_vfs_model"` for every test, on the strength of the
verified top-level `use` line.

| Attribute | `tests/adversarial.rs` | `tests/determinism.rs` | `tests/fault_rollback.rs` | `tests/replay.rs` | `tests/shrinking.rs` | `tests/vfs_properties.rs` |
|---|---|---|---|---|---|---|
| Direct use / extern imports | `veridian_validation_core`, `veridian_vfs_model` | `veridian_state_machine`, `veridian_vfs_model` | `veridian_fault_injection`, `veridian_validation_core`, `veridian_vfs_model` | `veridian_trace`, `veridian_validation_core`, `veridian_vfs_model`, `veridian_validation_cli` | `veridian_trace`, `veridian_validation_core`, `veridian_vfs_model`, `veridian_validation_cli` | `veridian_validation_core`, `veridian_vfs_model` |
| `path` modules (verbatim) | none | none | none | none | none | none |
| Workspace packages referenced | `veridian-validation`, `veridian-vfs-model` (via `veridian_vfs_model`) | `veridian-validation`, `veridian-vfs-model` (via `veridian_vfs_model`) | `veridian-validation`, `veridian-fault-injection`, `veridian-vfs-model` (via `veridian_vfs_model`) | `veridian-validation`, `veridian-trace`, `veridian-vfs-model` (via `veridian_vfs_model`), `veridian-validation-cli` | `veridian-validation`, `veridian-trace`, `veridian-vfs-model` (via `veridian_vfs_model`), `veridian-validation-cli` | `veridian-validation`, `veridian-vfs-model` (via `veridian_vfs_model`) |
| Helper modules / functions used | `DefectiveSut`, `check_defect`, adversarial scenario helpers | `StateMachineRunner`, `test_determinism` | `FaultPhase`, `InjectedFault`, `FaultPointId`, fault controller | `Trace` IO, `digest` computation, replay equality helpers | shrinking helpers, `DefectiveForTest` | `VfsModelSystem`, `vfs_invariants`, property-test fns |
| SUT / model constructor used | `DefectiveSut` (constructed in-test) | `StateMachineRunner` | `veridian_vfs_model::VfsOperation`, `SecurityContextId`, `VfsOutcome` | `veridian_vfs_model` types + trace replay equality harness | `veridian_vfs_model` types + shrinking harness | `VfsModelSystem` and direct `vfs_invariants::*` calls |
| Transitive dependency closure | `veridian-validation-core` ← `veridian-vfs-model` | `veridian-validation-core` ← `veridian-vfs-model`, `veridian-state-machine` | `veridian-validation-core` ← `veridian-vfs-model`, `veridian-fault-injection` | `veridian-validation-core` ← `veridian-vfs-model`, `veridian-trace`, `veridian-validation-cli` | `veridian-validation-core` ← `veridian-vfs-model`, `veridian-trace`, `veridian-validation-cli` | `veridian-validation-core` ← `veridian-vfs-model` |
| Requires `veridian-vfs-model`? | **yes** | **yes** | **yes** | **yes** | **yes** | **yes** |
| Compiles when `veridian-vfs-model` is removed from workspace? | **No — direct import of `veridian_vfs_model`** | **No — direct import of `veridian_vfs_model`** | **No — direct import of `veridian_vfs_model`** | **No — direct import of `veridian_vfs_model`** | **No — direct import of `veridian_vfs_model`** | **No — direct import of `veridian_vfs_model`** |
| Locked? | no | no | **yes** | **yes** | **yes** | no |
| Decision (V0.R3) | **reference** (direct VFS-model dependency; external provenance reference only) | **reference** (direct VFS-model dependency; external provenance reference only) | **reference** (direct VFS-model dependency; external provenance reference only; SHA locking does not promote to `integrate`) | **reference** (direct VFS-model dependency; external provenance reference only; SHA locking does not promote to `integrate`) | **reference** (direct VFS-model dependency; external provenance reference only; SHA locking does not promote to `integrate`) | **blocked** (direct VFS-model import; Plane B single state) |
| V0.R3 forward note (NOT current decision state) | future adaptation candidate after Plane B unblocks | future adaptation candidate after Plane B unblocks | future adaptation candidate after Plane B unblocks (locked leg preserved verbatim) | future adaptation candidate after Plane B unblocks (locked leg preserved verbatim) | future adaptation candidate after Plane B unblocks (locked leg preserved verbatim) | n/a — already `blocked` |

### 4.2 Self-test vs real-VFS evidence

The six tests are **self-tests of the reference validation framework**.
They are not evidence that VeridianOS's live VFS implements the same
invariants. The *direct* `veridian_vfs_model::…` import on every test
means that all six tests are VFS-coupled; **none can be ported to VOS
until Plane B unblocks** (see `RISKS-AND-BLOCKERS.md §D` and §B_root_test).

---

## 5. Reference (V8-adapter-sdk @ 4a058aa) — additive components

V8 adds **114 files / +36,138 / -564 lines** vs `e2cf830`; distribution
**41 top-level / 49 crates / 14 docs / 10 tools**. Every V8-only row records
the 9 attributes per locked decision D.

### 5.1 V8 design docs (`docs/v8/`)

| Path | Introducing commit | Purpose | Dep on V7.3R7 | State | Gate | Independent? | Blocked? | Phase |
|---|---|---|---|---|---|---|---|---|
| `docs/v8/V8A_ADAPTER_SDK.md` | `5cc5a95` 2026-07-14 | Generic deterministic fallible Adapter SDK | Replaces `veridian-adapters` shape in V7 | Designed; partially implemented | none | No | Yes — live VFS integration missing | V2 |
| `docs/v8/V8A_BACKEND_CONTRACTS.md` | `5cc5a95` 2026-07-14 | Versioned backend metadata + capabilities | Sits on top of V7 `KernelCapabilityAdapter` | Designed | none | Partial | Yes — capability enforcement missing | V3 |
| `docs/v8/V8A_CONTRACT_DRIFT.md` | `5cc5a95` 2026-07-14 | Algorithm for drift classification | Reads V7 trace digests | Designed | none | No | Yes — backend matrix missing | V3 |
| `docs/v8/V8A_LIMITATIONS.md` | `5cc5a95` 2026-07-14 | Catalogue of V8A gaps (verbatim in `RISKS-AND-BLOCKERS.md` C1–C3) | N/A (informational) | Reference | none | Yes (or ref) | informational only | V1/V2 |
| `docs/v8/V8A_VFS_MOVING_CHECKPOINT.md` | `5cc5a95` 2026-07-14 | Reference snapshot of VFS prototype state before V8A | Comparison to V7 vfs-model | Informational | none | Yes (or ref) | informational only | V1 |
| `docs/v8/V8B_BACKEND_MATRIX.md` | `a3a2da0` 2026-07-16 | Backend matrix across versions/models | Reads V7 model outputs | Designed | none | No | Yes — host-side parity missing | V4 |
| `docs/v8/V8B_CAMPAIGN_ARCHITECTURE.md` | `a3a2da0` 2026-07-16 | Deterministic differential campaign runner | Reads V7 runs | Implemented (Rust) | none | No | Yes — live VFS integration gap | V4 |
| `docs/v8/V8B_LIMITATIONS.md` | `a3a2da0` 2026-07-16 | Content of V8B scope exclusions (verbatim in `RISKS-AND-BLOCKERS.md` C4–C5) | N/A (informational) | Reference | none | Yes (or ref) | informational only | V1 |
| `docs/v8/V8B_RESUME_AND_SHARDING.md` | `a3a2da0` 2026-07-16 | Determinism + shard resume mechanics | Timestamp-free resume | Designed + partial | none | No | Yes — corpus persistence missing | V5 |
| `docs/v8/V8B2_OPERATIONAL_CLI.md` | `58669a2` 2026-07-17 | CLI semantics for run/shard/resume/inspect | Sits above V7 validation-cli | Implemented | some PS runners; per-run transcripts | No | Yes — completion-report semantics partial | V5 |
| `docs/v8/V8B2_ORCHESTRATION_AND_EVIDENCE.md` | `9b662d0` 2026-07-16 | Campaign-core / VFS-model boundary + evidence | Reads V7 vfs-model | Implemented | partial | No | Yes — live VFS not implemented | V5 |
| `docs/v8/V8B2_PERSISTED_EVIDENCE_FORMAT_V1.md` | `d35d907` 2026-07-17 | Canonical JSON for plans + evidence | Reads V7 dto; uses serde_json | Designed + tooled | none | Yes (format spec) | Partial (no provenance crypto per upstream V8B2.R2A.R1) | V5 |
| `docs/v8/V8B2_VFS_CAMPAIGN_BRIDGE.md` | `df3de35` 2026-07-16 | `no_std` bridge wrapping VFS ops/outcomes/snapshots | Decouples V8 core from V7 vfs-model | Designed | none | Yes (or ref) | Yes — live VFS integration gap | V4 |

### 5.2 V8 new crates & modules

(unchanged from V0.R2 §5.2)

### 5.3 V8-only PowerShell runners (`tools/`)

(unchanged from V0.R2 §5.3)

### 5.4 V8 top-level gate & lock artefacts (9-attribute form)

(unchanged from V0.R2 §5.4)

---

## 6. Canonical corpus & manifests

### 6.1 Locked-tests manifest (immutable upstream provenance)

(unchanged from V0.R2 — locks exactly three files: `tests/replay.rs`,
`tests/shrinking.rs`, `tests/fault_rollback.rs`. Cumulative file SHA-256
`55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac`. The
authoritative source does not state the reason for the three-versus-six
split. SHA locking does **not** promote a VFS-coupled test to generic;
the three locked files are VFS-coupled by direct import.)

### 6.2 Final-gates transcript (immutable upstream provenance)

(unchanged from V0.R2 — 422 lines, 15,603 bytes, sha256
`339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836`; the
15,665-vs-15,603 discrepancy is recorded as a Documentation Note in
V0.R2 §6.2 and is reproduced verbatim. The upstream file at
`/mnt/c/Users/leo1l/final-gates-e2cf830.bin` (V0.R2) is binary-identical
to `e2cf830:FINAL_GATES.txt`.)

### 6.3 Phase status (verbatim from upstream `PHASE_STATUS.md` at `e2cf830`)

(unchanged from V0.R2 §6.3 — V7.3A through V7.3G marked CONCLUÍDO; VFS-I012 still blocked.)

---

## 7. Items NOT integrated at any point

(unchanged from V0.R2 §7)