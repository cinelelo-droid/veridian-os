# Validation Sandbox — Inventory (V0.R2)

> V0.R2 reconciliation on top of V0.R1 commit
> `0127c9df3d61235914b99dfadfaab4ec63f5d423` (which sits on top of V0
> commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`).
>
> Canonical upstream at `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative/`
> (read-only), pinned at `validation-v7.3r7-final @
> e2cf8307c5d952d06d2a2f751511cf4a827b1779`.
>
> V8 reference-only at `validation-v8-adapter-sdk @ 4a058aa`.
>
> V0.R2 adds an explicit **6-root-test dependency closure** table
> (§4.1) recording for each test the direct use/extern imports, the
> helper modules used, the SUT / model constructor, the transitive
> closure, the `veridian-vfs-model` requirement, the locked status, and
> the integration decision. Until a real compilation proof exists in a
> VOS-controlled test workspace, every decision is recorded as
> `reference` or `blocked`; "does not directly import `veridian-vfs-model`"
> alone is not accepted as independence proof.

Every V8-only component below records the nine attributes per locked decision D.
None of the items below is **imported** in V0.

---

## 1. Three-class provenance schema

| Class | Ref | Status in V0.R2 |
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

**Manifest adaptation needed for any future VeridianOS graft**:
- Sandbox `edition = "2021"` × VeridianOS `edition = "2024"` — must be re-editioned before integration.
- Sandbox `proto`/`clap` choices must be reconciled to the four dependencies
  that VeridianOS **does not** currently have at `c63927e`:
  `serde`, `serde_json`, `clap`, `toml` — none present in the VeridianOS workspace.
- Some sandbox members are `no_std`; VeridianOS graft must respect `no_std`
  boundaries (see `ARCHITECTURE-TARGET.md` Plane A).

---

## 4. Canonical — six root integration tests (verbatim from `tests/`)

### 4.0 Test file summary

| File | Lines | Purpose | In `LOCKED_TESTS.sha256`? |
|---|---|---|---|
| `tests/adversarial.rs` | 321 | `DefectiveSut` adversarial scenarios (wrong errors, premature source removal, target-activation, rights escalation, leaked delivery, snapshot-only defect) | no |
| `tests/determinism.rs` | 31 | Two-run equality on `StateMachineRunner` reports (`test_determinism`) | no |
| `tests/fault_rollback.rs` | 304 | Fault-injected rollback scenarios (`setup_fault_base`, `fault_after_reservation_rolls_back`, `fault_after_target_insert_rolls_back`, `fault_after_move_source_mutation_rolls_back`, `after_commit_fault_vs_baseline`, `fault_controller_disabled_matches_normal_wrong_pid_real_did`) | **yes** |
| `tests/replay.rs` | 734 | Replay equality, digest-based state comparison, invalid-algorithm rejection (`test_replay`, `replay_rejects_unknown_digest_algorithm`, `generated_trace_replays`, `valid_trace`, `replay_detects_*` family) | **yes** |
| `tests/shrinking.rs` | 378 | Canonical shrink helpers + `DefectiveForTest` (`test_shrinking`, `strict_real_shrink_replay`) | **yes** |
| `tests/vfs_properties.rs` | 824 | VFS property suite: copy/move semantics, claim delivery, capacity, security context, process cleanup (`test_copy_preserves_source`, `test_move_removes_source`, `test_rollback_move`, `test_claim_correct`, `test_double_claim`, `test_wrong_pid`, `test_capacity`, `test_security_context_busy`, `test_process_cleanup_cancels_deliveries`, etc.) | no |

### 4.1 Six-root-test dependency closure (V0.R2 — explicit, per-test)

The table below records, for each root integration test, the
dependency surface as it exists at canonical `e2cf830`. **Compiles-when-
`veridian-vfs-model`-is-removed-from-workspace?** is recorded as
`not proven` until a real compilation test exists in a VOS-controlled
test workspace; **no test row is declared "integrate" on the strength
of "does not directly import `veridian-vfs-model`" alone.**

| Attribute | `tests/adversarial.rs` | `tests/determinism.rs` | `tests/fault_rollback.rs` | `tests/replay.rs` | `tests/shrinking.rs` | `tests/vfs_properties.rs` |
|---|---|---|---|---|---|---|
| Direct use / extern imports | `veridian_validation_core`, `veridian_vfs_model` | `veridian_state_machine`, `veridian_vfs_model` | `veridian_fault_injection`, `veridian_validation_core`, `veridian_vfs_model` | `veridian_trace`, `veridian_validation_core`, `veridian_vfs_model`, `veridian_validation_cli` | `veridian_trace`, `veridian_validation_core`, `veridian_vfs_model`, `veridian_validation_cli` | `veridian_validation_core`, `veridian_vfs_model` |
| `path` modules (verbatim) | none | none | none | none | none | none |
| Workspace packages referenced | `veridian-validation`, `veridian-vfs-model` (via `veridian_vfs_model`) | `veridian-validation`, `veridian-vfs-model` (via `veridian_vfs_model`) | `veridian-validation`, `veridian-fault-injection`, `veridian-vfs-model` (via `veridian_vfs_model`) | `veridian-validation`, `veridian-trace`, `veridian-vfs-model` (via `veridian_vfs_model`), `veridian-validation-cli` | `veridian-validation`, `veridian-trace`, `veridian-vfs-model` (via `veridian_vfs_model`), `veridian-validation-cli` | `veridian-validation`, `veridian-vfs-model` (via `veridian_vfs_model`) |
| Helper modules / functions used | `DefectiveSut`, `check_defect`, adversarial scenario helpers | `StateMachineRunner`, `test_determinism` | `FaultPhase`, `InjectedFault`, `FaultPointId`, fault controller | `Trace` IO, `digest` computation, replay equality helpers | shrinking helpers, `DefectiveForTest` | `VfsModelSystem`, `vfs_invariants`, property-test fns |
| SUT / model constructor used | `DefectiveSut` (constructed in-test) | `StateMachineRunner` | `veridian_vfs_model::VfsOperation`, `SecurityContextId`, `VfsOutcome` | `veridian_vfs_model` types + trace replay equality harness | `veridian_vfs_model` types + shrinking harness | `VfsModelSystem` and direct `vfs_invariants::*` calls |
| Transitive dependency closure | `veridian-validation-core` ← `veridian-vfs-model` | `veridian-validation-core` ← `veridian-vfs-model`, `veridian-state-machine` | `veridian-validation-core` ← `veridian-vfs-model`, `veridian-fault-injection` | `veridian-validation-core` ← `veridian-vfs-model`, `veridian-trace`, `veridian-validation-cli` | `veridian-validation-core` ← `veridian-vfs-model`, `veridian-trace`, `veridian-validation-cli` | `veridian-validation-core` ← `veridian-vfs-model` |
| Requires `veridian-vfs-model`? | **yes** | **yes** | **yes** | **yes** | **yes** | **yes** |
| Compiles when `veridian-vfs-model` is removed from workspace? | **not proven** | **not proven** | **not proven** | **not proven** | **not proven** | **not proven** |
| Locked? | no | no | **yes** | **yes** | **yes** | no |
| Decision (V0.R2) | **reference** (pending real compilation proof; `veridian-vfs-model` dep makes it VFS-coupled) | **reference** (pending real compilation proof; `veridian-vfs-model` dep makes it VFS-coupled) | **reference** (locked, but `veridian-vfs-model` dep makes it VFS-coupled) | **reference** (locked, but `veridian-vfs-model` dep makes it VFS-coupled) | **reference** (locked, but `veridian-vfs-model` dep makes it VFS-coupled) | **blocked** (direct VFS-model import; Plane B single state) |

### 4.2 Self-test vs real-VFS evidence

The six tests are **self-tests of the reference validation framework**.
They are not evidence that VeridianOS's live VFS implements the same
invariants. The `veridian-vfs-model` transitive closure on every test
means that even the unlocked tests are VFS-coupled and cannot be
ported until Plane B unblocks (see `RISKS-AND-BLOCKERS.md §D`).

---

## 5. Reference (V8-adapter-sdk @ 4a058aa) — additive components

V8 adds **114 files / +36,138 / -564 lines** vs `e2cf830`; distribution
**41 top-level / 49 crates / 14 docs / 10 tools**. Every V8-only row records
the 9 attributes (path, introducing commit, purpose, dependency, state, gate,
reusable, blocked, later phase).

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

(V8B_ADAPTER_SDK.md referenced elsewhere is **absent** at `4a058aa`.)

### 5.2 V8 new crates & modules

| Path | Introducing commit | Purpose | Dep on V7.3R7 | State | Gate | Independent? | Blocked? | Phase |
|---|---|---|---|---|---|---|---|---|
| `crates/veridian-campaign/` (19 files: Cargo.toml, budget, case, cursor, error, evidence, executor, lib, matrix, operation, orchestrator, plan, report, shard; tests: `v8b_campaign_contracts`, `v8b_r1_backend_and_plan_contracts`, `v8b_r2_validated_execution_contracts`, `v8b2_r1_orchestration_evidence_contracts`, `v8b2_r1r_evidence_integrity_contracts`) | hero `a3a2da0` 2026-07-16; follow-ups `9b662d0` (orchestrator+evidence), `c7c5a51` (operation enforced plans), `1e4daab` (validated-execution tests), `1bddc75` (orchestration-evidence tests), `f47335c` (evidence-integrity tests) | Deterministic differential campaign runner | Reads V7 model outputs | Implemented | none (campaigns not yet wired into any V7 gate) | No | Yes — full live VFS integration | V4 |
| `crates/veridian-vfs-campaign/` (5 files: Cargo.toml, lib, error, evidence_value, operation) | `df3de35` 2026-07-16 | Live-VFS-side evidence + op-wrapper | Reads V7 vfs-model | Implemented | none | No | Yes — live VFS integration gap | V4 |
| `crates/veridian-adapters/src/{backend,contract,diff,error,id_map,lib,tests}.rs` (V8 src additions) | `5cc5a95` 2026-07-14 | Re-architects adapter SDK | Replaces V7 adapter shape | Implemented | none | Partial (interface only) | Yes — capability enforcement + serialization | V2/V3 |
| `crates/veridian-adapters/tests/{v8a_semantic_contracts,v8a_r2_provenance,v8a_r3_mandatory_contract}.rs` | `132128b`, `7e5f279`, `e6916bc` (2026-07-14/15) | V8A semantic + provenance + mandatory-checkpoint contract tests | Anchor on V7 adapter surface | Implemented | tests inside crate; not externalised | No | Yes — same as SDK | V3 |
| `crates/veridian-validation-cli/Cargo.toml` | `df3de35` 2026-07-16 | Crate manifest | Sits above V7 validation-cli | Scaffolded | none | No | Yes — live VFS integration gap | V5 |
| `crates/veridian-validation-cli/src/{campaign_artifact,campaign_artifact_io,campaign_artifact_schema,lib}.rs` | `d35d907` 2026-07-17 | V8B.2.R2A artifact + I/O + schema | Reads V7 dto | Implemented | none | Partial | Yes — same as campaign | V5 |
| `crates/veridian-validation-cli/src/{campaign_cli,campaign_output,campaign_runtime,main}.rs` | `19b59ac` 2026-07-17 | CLI runtime + output | Reads V7 dto | Implemented | partial PS runners per round | No | Yes — completion-report partial | V5 |
| `crates/veridian-validation-cli/tests/v8b2_*` (6 round-contract tests) | introducers `c223ed8` 2026-07-16, `72c93e4` 2026-07-17, `e69abfa` 2026-07-17, `b9dd7be` 2026-07-17, `b6bb9bf` 2026-07-17, `1a3dac5` 2026-07-16 | V8B.2 round contract tests | Anchor on V7 dto | Implemented | tests inside crate | No | Yes — same as above | V5 |

### 5.3 V8-only PowerShell runners (`tools/`)

Each row records the introducing commit and the *real* upstream V8A/V8B/V8B.2
limitations quoted verbatim in `RISKS-AND-BLOCKERS.md` C1–C7.

| Path | Introducing commit | Purpose | Dep on V7.3R7 | State | Gate | Independent? | Blocked? | Phase |
|---|---|---|---|---|---|---|---|---|
| `tools/run-v8a-gates.ps1` | `6154bc8` 2026-07-14 | V8A round-1 gate runner | Reads V7 final-gate transcript | Per-gate; some `Lock_failures` reported | Per-run transcript | No | Yes — drift exists | V3 |
| `tools/run-v8b-gates.ps1` | `a3a2da0` 2026-07-16 | V8B gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — V8B limitations | V4 |
| `tools/run-v8b2-r1-gates.ps1` | `775ab96` 2026-07-16 | V8B.2.R1 gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — orch. evidence partial | V5 |
| `tools/run-v8b2-r1r-gates.ps1` | `b725ee4` 2026-07-16 | V8B.2.R1R gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — integrity partial | V5 |
| `tools/run-v8b2-r2a-gates.ps1` | `7f5c50f` 2026-07-17 | V8B.2.R2A gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — artifact partial | V5 |
| `tools/run-v8b2-r2a-r1-gates.ps1` | `e976e24` 2026-07-17 | V8B.2.R2A.R1 hardening gate | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — hardening partial | V5 |
| `tools/run-v8b2-r2b-gates.ps1` | `3332c66` 2026-07-17 | V8B.2.R2B gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — completion-report partial | V5 |
| `tools/run-v8b2-r2b-r1-gates.ps1` | `526dc5c` 2026-07-17 | V8B.2.R2B.R1 semantic-consistency gate | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — semantic partial | V5 |
| `tools/run-v8b2-r2p-gates.ps1` | `f1ef928` 2026-07-16 | V8B.2.R2P VFS-campaign-bridge gate | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — bridge partial | V5 |
| `tools/run-workspace-baseline.ps1` | `d189b83` 2026-07-15 | Workspace baseline recorder | Reads V7 final-gate transcript | Implemented but not pinned | Partial transcript | No | Partial — needs canonical transcript | V6 |

### 5.4 V8 top-level gate & lock artefacts (9-attribute form)

(Each row records all 9 attributes per locked decision D; see upstream
introducing commits listed in §5.4 rows.)

| Path | Introducing commit | Purpose | Dep on V7.3R7 | State | Gate | Independent? | Blocked? | Phase |
|---|---|---|---|---|---|---|---|---|
| `FINAL_GATES.txt` | `517e57e` 2026-07-14 | V8A anchor transcript | Reads V7 final-gate transcript + V8A.R1 contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V3 |
| `V8A_GATES.txt`, `V8A_LOCKED_TESTS.sha256`, `V8A_R2_LOCKED_TESTS.sha256`, `V8A_R3_LOCKED_TESTS.sha256` | `331e214`, `132128b`, `7e5f279`, `e6916bc` (2026-07-14/15) | V8A round transcripts + locks | Reads V7 + V8A contracts | Transcript-only / Pinned manifest only | Per-run transcription / Implemented (locks pass) | Reference | partial failures recorded | V3 |
| `V8B_GATES.txt`, `V8B_LOCKED_TESTS.sha256`, `V8B_R1A_LOCKED_TESTS.sha256`, `V8B_R1A_LOCK_FAILURES.txt`, `V8B_R1_LOCKED_TESTS.sha256`, `V8B_R2_LOCKED_TESTS.sha256`, `V8B_R2_LOCK_FAILURES.txt` | `c9b88a7`, `a3a2da0`, `ecf3bc5`, `ecf3bc5`, `ecf3bc5`, `1e4daab`, `c7c5a51` (2026-07-16) | V8B round artefacts | Reads V7 + V8B contracts | Mixed | Per-run transcription / Implemented (locks pass) / Failures present | Reference | partial failures recorded | V4 |
| `V8B2_R1_GATES.txt`, `V8B2_R1_LOCKED_TESTS.sha256`, `V8B2_R1_LOCK_FAILURES.txt`, `V8B2_R1R_GATES.txt`, `V8B2_R1R_LOCKED_TESTS.sha256`, `V8B2_R1R_LOCK_FAILURES.txt`, `V8B2_R2A_GATES.txt`, `V8B2_R2A_LOCKED_TESTS.sha256`, `V8B2_R2A_LOCK_FAILURES.txt`, `V8B2_R2A_R1_GATES.txt`, `V8B2_R2A_R1_LOCKED_TESTS.sha256`, `V8B2_R2A_R1_LOCK_FAILURES.txt`, `V8B2_R2A_R2_LOCKED_TESTS.sha256`, `V8B2_R2A_R2_LOCK_FAILURES.txt`, `V8B2_R2B_GATES.txt`, `V8B2_R2B_LOCKED_TESTS.sha256`, `V8B2_R2B_LOCK_FAILURES.txt`, `V8B2_R2B_R1_GATES.txt`, `V8B2_R2B_R1_LOCKED_TESTS.sha256`, `V8B2_R2B_R1_LOCK_FAILURES.txt`, `V8B2_R2P_GATES.txt`, `V8B2_R2P_LOCKED_TESTS.sha256`, `V8B2_R2P_LOCK_FAILURES.txt` | per upstream `git log --reverse e2cf830..4a058aa` between `482f7e6` and `1a3dac5` (2026-07-16/17) | V8B.2 round artefacts | Reads V7 + V8B.2 contracts | Mixed | Mixed | Reference | partial failures recorded; upstream `RELEASE_NOTES.md` declares **"VFS integration: Not started"** for V8 | V5 |

---

## 6. Canonical corpus & manifests

### 6.1 Locked-tests manifest (immutable upstream provenance)

Upstream `LOCKED_TESTS.sha256` at `e2cf830` locks **exactly three**
files of the six root integration tests. Cumulative file SHA-256 of the
manifest itself: `55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac`.

The upstream manifest begins with a UTF-8 BOM (`\xef\xbb\xbf`, U+FEFF)
on **line 1 only**; lines 2 and 3 have no BOM. The transcription
preserves the hash content byte-for-byte; the BOM and the single-space
separator between path and hash live in the upstream file.

Byte-equal transcription:

```text
tests/replay.rs: A62C627B1D007DE70A05AF791099FA2D4462FBA4C93E35D377984AF6364EB3D5
tests/shrinking.rs: 3E4CA2D281A3C72009E349DAD8A76E7B7C0A446E5E4A712646D0A9A755117CF7
tests/fault_rollback.rs: D58C5446B256B7403772EA9D15E114952CAA3AF0612BD73A782E57C0F1A12180
```

Six root integration tests exist (`tests/adversarial.rs`,
`tests/determinism.rs`, `tests/fault_rollback.rs`, `tests/replay.rs`,
`tests/shrinking.rs`, `tests/vfs_properties.rs`). Only three are covered
by the canonical SHA-256 manifest.

The authoritative source does not state the reason for the three-versus-six split.

The upstream `LOCKED_TESTS.sha256` remains an immutable, commit-pinned
provenance reference at `e2cf830`. VOS may create separate
adapted-source hash manifests; these never replace or impersonate the
upstream manifest.

### 6.2 Final-gates transcript (immutable upstream provenance)

Upstream `FINAL_GATES.txt` at `e2cf830` is a **422-line, 15,603-byte**
transcript produced by `tools/run-final-gates.ps1`. Cumulative file
SHA-256 of the upstream file:

```
339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836
```

> Documentation Note (V0.R2 only). Earlier integration checklist text
> listed the byte count as `15,665`. The authoritative measurement at
> `e2cf830` yields **15,603 bytes**. The ground-truth value (15,603)
> supersedes the prior list-of-watch-points; this is the value carried
> forward. No other byte count is canonical.

Verbatim transcript excerpts (each clip is byte-identical to its
upstream line):

```text
HEAD=90fe1eef9c56a0fe14193d9a248c4652f32076b5
WORKTREE_BEFORE=
SCRIPT_WORKTREE_BLOB=c2b073bdb9b9e4017b9b358ef701d85e732b0435
SCRIPT_HEAD_BLOB=c2b073bdb9b9e4017b9b358ef701d85e732b0435

=== fmt ===
COMMAND: C:\Users\leo1l\.cargo\bin\cargo.exe fmt -- --check
EXIT CODE: 0

=== check ===
COMMAND: C:\Users\leo1l\.cargo\bin\cargo.exe check --workspace --locked
EXIT CODE: 0

=== check-all-features ===
COMMAND: C:\Users\leo1l\.cargo\bin\cargo.exe check --workspace --all-features --locked
EXIT CODE: 0

=== clippy ===
COMMAND: C:\Users\leo1l\.cargo\bin\cargo.exe clippy --workspace --all-targets --all-features --locked -- -D warnings
EXIT CODE: 0

=== diffcheck ===
COMMAND: C:\Program Files\Git\cmd\git.exe diff --check
EXIT CODE: 0

=== locked-tests-diff ===
COMMAND: C:\Program Files\Git\cmd\git.exe diff --exit-code 0939310f3d15b64d99902fc9f42f63629eb9a2f0 -- tests/replay.rs tests/shrinking.rs tests/fault_rollback.rs LOCKED_TESTS.sha256
EXIT CODE: 0

=== locked-hashes ===
replay.rs: A62C627B1D007DE70A05AF791099FA2D4462FBA4C93E35D377984AF6364EB3D5
shrinking.rs: 3E4CA2D281A3C72009E349DAD8A76E7B7C0A446E5E4A712646D0A9A755117CF7
fault_rollback.rs: D58C5446B256B7403772EA9D15E114952CAA3AF0612BD73A782E57C0F1A12180
LOCKED content:
tests/replay.rs: A62C627B1D007DE70A05AF791099FA2D4462FBA4C93E35D377984AF6364EB3D5
tests/shrinking.rs: 3E4CA2D281A3C72009E349DAD8A76E7B7C0A446E5E4A712646D0A9A755117CF7
tests/fault_rollback.rs: D58C5446B256B7403772EA9D15E114952CAA3AF0612BD73A782E57C0F1A12180
RESULT: MATCH

=== rg-forbidden ===
COMMAND: rg -n --glob !FINAL_GATES.txt --glob !tools/** --glob !*.ps1 --glob !tests/** "( ... )" .
EXIT CODE: 1

=== rg-no-panic-in-crates ===
COMMAND: rg -n \.(unwrap|expect)\s*\(|panic!|todo!|unimplemented! crates --glob !**/tests/**
EXIT CODE: 1

WORKTREE_AFTER=
FINAL RESULT: PASS
```

`EXIT CODE: 1` from `rg-forbidden` and `rg-no-panic-in-crates` is the
upstream-verified success signal (no forbidden pattern matched).

The upstream `FINAL_GATES.txt` remains an immutable, commit-pinned
provenance reference at `e2cf830`. VOS may create separate per-run
transcripts; these never replace or impersonate the upstream file.
A V0.R2-produced external copy exists at
`/mnt/c/Users/leo1l/final-gates-e2cf830.bin` (422 lines, 15,603 bytes,
sha256 `339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836`;
binary-identical to the upstream file at `e2cf830:FINAL_GATES.txt`).

### 6.3 Phase status (verbatim from upstream `PHASE_STATUS.md` at `e2cf830`)

Sub-phases V7.3A through V7.3G are marked **CONCLUÍDO**. V7.3R7 established
strict gate scripts, a UTF-8 transcript, and honest documentation. Known
blocked capabilities from upstream:

- VFS-I012 generation observability (Blocked; minimal epoch support).
- Faulted trace reinjection.
- Independent actor / operation authentication.
- Specific external Phase 4I evidence (`docs/VFS_EVIDENCE_MATRIX.md` marks 12 property rows as `Blocked`).

---

## 7. Items NOT integrated at any point

| Path | Why excluded |
|---|---|
| `/mnt/c/Users/leo1l/veridian-validation-integration/` | Separate product (model-based validation framework), not the target. |
| Dirty detached `c9b88a7` worktree of `veridian-validation-sandbox` | Unpinned; contains uncommitted deletions. |
| `master @ 3aee093` (V7.3R6) | Superseded by V7.3R7. |
| `validation-v8-r2-lock-check @ 1cf1595` | Sandbox scratch. |
| `veridian-vfs-stage7*` audit dirs | Pre-V0 ephemera. |
| All V8 PowerShell `tools/run-v8*` scripts | Recorded (introducing commit included) for traceability; not imported. |
| `veridian-validation-cli --` binary CLI | Replaced in V6 by an in-tree runner that emits provenance (see `ARCHITECTURE-TARGET.md` Plane C). |