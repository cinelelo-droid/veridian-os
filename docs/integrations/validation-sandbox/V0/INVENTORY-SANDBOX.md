# Validation Sandbox — Inventory

> Snapshot of the canonical Validation Sandbox at
> `validation-v7.3r7-final @ e2cf8307c5d952d06d2a2f751511cf4a827b1779`,
> plus a structural catalogue of the V8-adapter-sdk reference branch at
> `validation-v8-adapter-sdk @ 4a058aa`. Neither branch is **imported** in
> V0 — every entry below is descriptive only.

Every V8-only component below records **nine** attributes per locked
decision D: path, introducing commit, purpose, dependency on V7.3R7,
implementation state, gate state, independently reusable, blocked, and
recommended later phase.

---

## 1. Three-class provenance schema

| Class | Ref | Status in V0 |
|---|---|---|
| **canonical** | `validation-v7.3r7-final @ e2cf830` | frozen; sole authoritative source for any future reference. |
| **reference** | `validation-v8-adapter-sdk @ 4a058aa` | informational; never imported, never claimed ready. |
| **rejected** | `c9b88a7` (dirty detached); `master @ 3aee093`; `validation-v8-r2-lock-check @ 1cf1595`; `validation-integration @ 629b0af` (separate product) | never read, never cited. |

---

## 2. Canonical (V7.3R7) — top-level layout

```
Cargo.toml                       # workspace, 8 members
Cargo.lock                       # locked dev-dependencies of sandbox
ARCHITECTURE.md
INVARIANTS.md                    # 15 invariants VFS-I001..VFS-I015
PHASE_STATUS.md
README.md
RELEASE_NOTES.md
FINAL_GATES.txt                  # full gate transcript (425 lines at @ e2cf830)
LOCKED_TESTS.sha256              # three sha256 digests (see §6.1)
src/lib.rs                       # root stub
tests/                           # six integration tests (adversarial, determinism, fault_rollback, replay, shrinking, vfs_properties)
tools/run-final-gates.ps1        # self-checking gate runner PowerShell
docs/                            # DESIGN_PRINCIPLES, FAULT_INJECTION, INTEGRATION_PLAN, MODEL_LIMITATIONS, TRACE_FORMAT, VFS_EVIDENCE_MATRIX
.crates/                         # 8 microcrates (see §3)
```

---

## 3. Canonical — eight crates

| Crate | Edition | Purpose | Direct deps | `unsafe` | `no_std` |
|---|---|---|---|---|---|
| `veridian-validation-core` | 2021 | id/invariant/report/system/violation base types | — | forbidden | yes |
| `veridian-state-machine` | 2021 | action-trace generator, model, runner | `veridian-validation-core` | forbidden | yes |
| `veridian-fault-injection` | 2021 | `FaultPhase`, `FaultPointId`, `InjectedFault` | `veridian-validation-core` | forbidden | yes |
| `veridian-trace` | 2021 | trace io + JSON schema + digest | core, serde(derive), serde_json | forbidden | — |
| `veridian-vfs-model` | 2021 | entities, invariants, operations, reference, state, SUT model | core, state-machine, fault-injection, serde(derive) | forbidden | yes |
| `veridian-abi-check` | 2021 | generic ABI check (skeleton) | vfs-model, toml, serde(derive) (`build-deps` defined) | forbidden | — |
| `veridian-validation-cli` | 2021 | DTO helpers + binary target for ops/snapshot JSON normalisation | core, state-machine, vfs-model, trace, clap, serde(derive), serde_json | — | — |
| `veridian-adapters` | 2021 | `SystemAdapter` trait; `RealVfsAdapter`, `KernelCapabilityAdapter` stubs | core | forbidden | yes |

All crates report `version = 0.1.0`. The validation core is the universal
dependency; the vfs-model is the heaviest consumer.

---

## 4. Canonical — six integration tests

| File | Lines | Purpose |
|---|---|---|
| `tests/adversarial.rs`       | 321 | `DefectiveSut` exercising `observe_diff` against a Reference-model assertion. |
| `tests/determinism.rs`       |  31 | Two-run equality on `StateMachineRunner` output. |
| `tests/fault_rollback.rs`     | 304 | System state rollback after `InjectedFault`. |
| `tests/replay.rs`            | 734 | Trace replay, digest-based state-equality checks. |
| `tests/shrinking.rs`         | 378 | Canonical shrink helpers + `DefectiveForTest`. |
| `tests/vfs_properties.rs`    | 824 | VFS offer/claim/revoke property tests + handle delivery. |

Of these six, three are **cryptographically locked** in the canonical
`LOCKED_TESTS.sha256` manifest at commit `e2cf830`; see §6.1.

---

## 5. Reference (V8-adapter-sdk @ 4a058aa) — additive components

V8-only diff statistics against V7.3R7: **114 files added, +36,138 / -564
lines**, distributed as **41 top-level / 49 crates / 14 docs / 10 tools**.

### 5.1 V8 design docs (`docs/v8/`)

| Path | Introducing commit | Purpose | Dep on V7.3R7 | State | Gate | Independent? | Blocked? | Phase |
|---|---|---|---|---|---|---|---|---|
| `docs/v8/V8A_ADAPTER_SDK.md` | `5cc5a95` 2026-07-14 *phase V8A: add generic adapter SDK and versioned backend contracts* | Generic deterministic fallible Adapter SDK | Replaces `veridian-adapters` shape in V7 | Designed; partially implemented | none | No | Yes — VFS not implemented | V2 |
| `docs/v8/V8A_BACKEND_CONTRACTS.md` | `5cc5a95` 2026-07-14 *phase V8A: add generic adapter SDK and versioned backend contracts* | Versioned backend metadata + capabilities | Sits on top of V7 `KernelCapabilityAdapter` | Designed | none | Partial | Yes — capability enforcement missing | V3 |
| `docs/v8/V8A_CONTRACT_DRIFT.md` | `5cc5a95` 2026-07-14 *phase V8A: add generic adapter SDK and versioned backend contracts* | Algorithm for drift classification | Reads V7 trace digests | Designed | none | No | Yes — backend matrix missing | V3 |
| `docs/v8/V8A_LIMITATIONS.md` | `5cc5a95` 2026-07-14 *phase V8A: add generic adapter SDK and versioned backend contracts* | Catalogue of V8A gaps | N/A (informational) | Reference | none | Yes (or ref) | — | V1/V2 |
| `docs/v8/V8A_VFS_MOVING_CHECKPOINT.md` | `5cc5a95` 2026-07-14 *phase V8A: add generic adapter SDK and versioned backend contracts* | Reference snapshot of VFS prototype state before V8A | Comparison to V7 vfs-model | Informational | none | Yes (or ref) | — | V1 |
| `docs/v8/V8B_BACKEND_MATRIX.md` | `a3a2da0` 2026-07-16 *test-lock V8B.1: encode deterministic campaign and matrix contracts* | Backend matrix across versions/models | Reads V7 model outputs | Designed | none | No | Yes — host-side parity missing | V4 |
| `docs/v8/V8B_CAMPAIGN_ARCHITECTURE.md` | `a3a2da0` 2026-07-16 *test-lock V8B.1: encode deterministic campaign and matrix contracts* | Deterministic differential campaign runner | Reads V7 runs | Implemented (Rust) | none | No | Yes — VFS integration gap | V4 |
| `docs/v8/V8B_LIMITATIONS.md` | `a3a2da0` 2026-07-16 *test-lock V8B.1: encode deterministic campaign and matrix contracts* | Content of V8B scope exclusions | N/A (informational) | Reference | none | Yes (or ref) | — | V1 |
| `docs/v8/V8B_RESUME_AND_SHARDING.md` | `a3a2da0` 2026-07-16 *test-lock V8B.1: encode deterministic campaign and matrix contracts* | Determinism + shard resume mechanics | Timestamp-free resume | Designed + partial | none | No | Yes — corpus persistence missing | V5 |
| `docs/v8/V8B2_OPERATIONAL_CLI.md` | `58669a2` 2026-07-17 *B-C-DOC — document V8B.2.R2B.R1 operational CLI semantics* | CLI semantics for run/shard/resume/inspect | Sits above V7 validation-cli | Implemented | some PS runners; no canonical transcript for all | No | Yes — completion-report semantics partial | V5 |
| `docs/v8/V8B2_ORCHESTRATION_AND_EVIDENCE.md` | `9b662d0` 2026-07-16 *B — implement V8B.2.R1 orchestration evidence* | Campaign-core / VFS-model boundary + evidence | Reads V7 vfs-model | Implemented | partial | No | Yes — VFS not implemented | V5 |
| `docs/v8/V8B2_PERSISTED_EVIDENCE_FORMAT_V1.md` | `d35d907` 2026-07-17 *B — implement V8B.2.R2A canonical artifact verification* | Canonical JSON for plans + evidence JSON | Reads V7 dto; uses serde_json | Designed + tooled | none | Yes (format spec) | Partial (no provenance crypto) | V5 |
| `docs/v8/V8B2_VFS_CAMPAIGN_BRIDGE.md` | `df3de35` 2026-07-16 *B — implement V8B.2.R2P VFS campaign type bridge* | `no_std` bridge wrapping VFS ops/outcomes/snapshots | Decouples V8 core from V7 vfs-model | Designed | none | Yes (or ref) | Yes — VFS integration gap | V4 |

(A `V8B_ADAPTER_SDK.md` referenced elsewhere is **absent** in `docs/v8/`
at the `validation-v8-adapter-sdk` tip.)

### 5.2 V8 new crates & modules

| Path | Introducing commit | Purpose | Dep on V7.3R7 | State | Gate | Independent? | Blocked? | Phase |
|---|---|---|---|---|---|---|---|---|
| `crates/veridian-campaign/` (19 files: `Cargo.toml`, `budget`, `case`, `cursor`, `error`, `evidence`, `executor`, `lib`, `matrix`, `operation`, `orchestrator`, `plan`, `report`, `shard`; tests: `v8b_campaign_contracts`, `v8b_r1_backend_and_plan_contracts`, `v8b_r2_validated_execution_contracts`, `v8b2_r1_orchestration_evidence_contracts`, `v8b2_r1r_evidence_integrity_contracts`) | hero `a3a2da0` 2026-07-16 *test-lock V8B.1: encode deterministic campaign and matrix contracts*; follow-ups `9b662d0` (orchestrator+evidence), `c7c5a51` (operation enforced plans), `1e4daab` (validated-execution tests), `1bddc75` (orchestration-evidence tests), `f47335c` (evidence-integrity tests) | Deterministic differential campaign runner | Reads V7 model outputs | Implemented | none (campaigns not yet wired into any V7 gate) | No (depends on V8B backend matrix) | Yes — full VFS integration | V4 |
| `crates/veridian-vfs-campaign/` (5 files: `Cargo.toml`, `lib`, `error`, `evidence_value`, `operation`) | `df3de35` 2026-07-16 *B — implement V8B.2.R2P VFS campaign type bridge* | VFS-side evidence + op-wrapper | Reads V7 vfs-model | Implemented | none | No (depends on real VFS) | Yes — VFS integration gap | V4 |
| `crates/veridian-adapters/src/{backend,contract,diff,error,id_map,lib,tests}.rs` (V8 src additions) | `5cc5a95` 2026-07-14 *phase V8A: add generic adapter SDK and versioned backend contracts* | Re-architects adapter SDK | Replaces V7 adapter shape | Implemented | none | Partial (interface only) | Yes — capability enforcement + serialization | V2/V3 |
| `crates/veridian-adapters/tests/{v8a_semantic_contracts,v8a_r2_provenance,v8a_r3_mandatory_contract}.rs` | `132128b`, `7e5f279`, `e6916bc` (2026-07-14/15) | V8A semantic + provenance + mandatory-checkpoint contract tests | Anchor on V7 adapter surface | Implemented | tests inside crate; not externalised | No (depends on V8 SDK) | Yes — same as SDK | V3 |
| `crates/veridian-validation-cli/Cargo.toml` | `df3de35` 2026-07-16 *(VFS campaign bridge)* | Crate manifest for VOS re-use path | Sits above V7 validation-cli | Scaffolded | none | No | Yes — VFS integration gap | V5 |
| `crates/veridian-validation-cli/src/{campaign_artifact,campaign_artifact_io,campaign_artifact_schema,lib}.rs` | `d35d907` 2026-07-17 *B — implement V8B.2.R2A canonical artifact verification* | V8B.2.R2A artifact + I/O + schema | Reads V7 dto | Implemented | none | Partial | Yes — same as campaign | V5 |
| `crates/veridian-validation-cli/src/{campaign_cli,campaign_output,campaign_runtime,main}.rs` | `19b59ac` 2026-07-17 *B-R2B — implement V8B.2.R2B operational campaign CLI* | CLI runtime + output | Reads V7 dto | Implemented | partial PS runners per round | No | Yes — completion-report partial | V5 |
| `crates/veridian-validation-cli/tests/v8b2_{r2a_campaign_artifact,r2a_r1_artifact_hardening,r2a_r2_shard_a rtifact,r2b_operational_cli,r2b_r1_semantic_consistency,r2p_vfs_campaign_bridge}_contracts.rs` | introducers `c223ed8` 2026-07-16, `72c93e4` 2026-07-17, `e69abfa` 2026-07-17, `b9dd7be` 2026-07-17, `b6bb9bf` 2026-07-17, `1a3dac5` 2026-07-16 | V8B.2 round contract tests | Anchor on V7 dto | Implemented | tests inside crate | No | Yes — same as above | V5 |

### 5.3 V8-only PowerShell runners (`tools/`)

| Path | Introducing commit | Purpose | Dep on V7.3R7 | State | Gate | Independent? | Blocked? | Phase |
|---|---|---|---|---|---|---|---|---|
| `tools/run-v8a-gates.ps1` | `6154bc8` 2026-07-14 *V8A.R1: add run-v8a-gates.ps1 runner script* | V8A round-1 gate runner | Reads V7 final-gate transcript | Per-gate; some `Lock_failures` reported | Per-run transcript | No | Yes — drift exists | V3 |
| `tools/run-v8b-gates.ps1` | `a3a2da0` 2026-07-16 *(test-lock V8B.1: encode deterministic campaign and matrix contracts)* | V8B gate runner | Reads V7 final-gate transcript | Partial (per-run transcript style) | Partial transcript | No | Yes — V8B limitations | V4 |
| `tools/run-v8b2-r1-gates.ps1` | `775ab96` 2026-07-16 *C — add authentic V8B.2.R1 gate runner* | V8B.2.R1 gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — orch. evidence partial | V5 |
| `tools/run-v8b2-r1r-gates.ps1` | `b725ee4` 2026-07-16 *C — add authentic V8B.2.R1R gate runner* | V8B.2.R1R gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — integrity partial | V5 |
| `tools/run-v8b2-r2a-gates.ps1` | `7f5c50f` 2026-07-17 *C — add authentic V8B.2.R2A gate runner* | V8B.2.R2A gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — artifact partial | V5 |
| `tools/run-v8b2-r2a-r1-gates.ps1` | `e976e24` 2026-07-17 *C-H — add authentic V8B.2.R2A.R1 gate runner* | V8B.2.R2A.R1 hardening gate | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — hardening partial | V5 |
| `tools/run-v8b2-r2b-gates.ps1` | `3332c66` 2026-07-17 *C-R2B — add authentic V8B.2.R2B gate runner* | V8B.2.R2B gate runner | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — completion-report partial | V5 |
| `tools/run-v8b2-r2b-r1-gates.ps1` | `526dc5c` 2026-07-17 *C-C — add authentic V8B.2.R2B.R1 gate runner* | V8B.2.R2B.R1 semantic-consistency gate | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — semantic partial | V5 |
| `tools/run-v8b2-r2p-gates.ps1` | `f1ef928` 2026-07-16 *C — add authentic V8B.2.R2P gate runner* | V8B.2.R2P VFS-campaign-bridge gate | Reads V7 final-gate transcript | Partial | Partial transcript | No | Yes — bridge partial | V5 |
| `tools/run-workspace-baseline.ps1` | `d189b83` 2026-07-15 *phase V8A.R3C: record truthful workspace toolchain status* | Workspace baseline recorder | Reads V7 final-gate transcript | Implemented but not pinned to a single transcript | Partial transcript | No | Partial — needs canonical transcript | V6 |

None of these scripts are imported in V0. Each is recorded by path
(introducing commit included) so that later phases can either (a) replace
them with an in-tree runner that emits `PROVENANCE.json`-style evidence, or
(b) reject them outright.

### 5.4 V8 top-level gate & lock artefacts (full 9-attribute form)

| Path | Introducing commit | Purpose | Dep on V7.3R7 | Implementation state | Gate state | Independent? | Blocked? | Phase |
|---|---|---|---|---|---|---|---|---|
| `FINAL_GATES.txt` | `517e57e` 2026-07-14 *V8A: record adapter SDK validation gates* | V8A anchor transcript for V8A gates | Reads V7 final-gate transcript + V8A.R1 contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V3 |
| `V8A_GATES.txt` | `331e214` 2026-07-14 *V8A.R1: gate transcripts* | V8A.R1 transcript | Reads V7 final-gate transcript + V8A.R1 contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V3 |
| `V8A_LOCKED_TESTS.sha256` | `132128b` 2026-07-14 *(test-lock V8A.R1: encode adapter semantic contracts)* | V8A.R1 lock manifest | Reads V7 final-gate transcript + V8A.R1 contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V3 |
| `V8A_R2_LOCKED_TESTS.sha256` | `7e5f279` 2026-07-14 *(test-relock V8A.R2: encode exact checkpoint and error provenance)* | V8A.R2 lock manifest | Reads V7 + V8A.R2 contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V3 |
| `V8A_R3_LOCKED_TESTS.sha256` | `e6916bc` 2026-07-15 *(test-relock V8A.R3: require mandatory checkpoints and lossless errors)* | V8A.R3 lock manifest | Reads V7 + V8A.R3 contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V3 |
| `V8B_GATES.txt` | `c9b88a7` 2026-07-16 *phase V8B.1: add authentic campaign gate runner* | V8B anchor transcript | Reads V7 final-gate transcript + V8B.1 contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V4 |
| `V8B_LOCKED_TESTS.sha256` | `a3a2da0` 2026-07-16 *(test-lock V8B.1: encode deterministic campaign and matrix contracts)* | V8B lock manifest | Reads V7 + V8B.1 contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V4 |
| `V8B_R1A_LOCKED_TESTS.sha256` | `ecf3bc5` 2026-07-16 *(preserve attached V8B.1.R1 provenance artifacts)* | V8B.1.R1 lock manifest | Reads V7 + V8B.1.R1 contract | Pinned manifest only | Implemented (locks pass for the relock set) | Reference | — | V4 |
| `V8B_R1A_LOCK_FAILURES.txt` | `ecf3bc5` 2026-07-16 *(preserve attached V8B.1.R1 provenance artifacts)* | V8B.1.R1 failure record | Reads V7 + V8B.1.R1 contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V4 |
| `V8B_R1_LOCKED_TESTS.sha256` | `ecf3bc5` 2026-07-16 *(preserve attached V8B.1.R1 provenance artifacts)* | V8B.1.R1 lock manifest | Reads V7 + V8B.1.R1 contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V4 |
| `V8B_R2_LOCKED_TESTS.sha256` | `1e4daab` 2026-07-16 *(test-relock V8B.1.R2: require validated plans and truthful campaign reports)* | V8B.1.R2 lock manifest | Reads V7 + V8B.1.R2 contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V4 |
| `V8B_R2_LOCK_FAILURES.txt` | `c7c5a51` 2026-07-16 *(phase V8B.1.R2: enforce validated plans and checked campaign evidence)* | V8B.1.R2 failure record | Reads V7 + V8B.1.R2 contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V4 |
| `V8B2_R1_GATES.txt` | `482f7e6` 2026-07-16 *D — record provenance-verified V8B.2.R1 gates* | V8B.2.R1 transcript | Reads V7 + V8B.2.R1 contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V5 |
| `V8B2_R1_LOCKED_TESTS.sha256` | `1bddc75` 2026-07-16 *A — lock V8B.2.R1 orchestration evidence contracts* | V8B.2.R1 lock manifest | Reads V7 + V8B.2.R1 contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V5 |
| `V8B2_R1_LOCK_FAILURES.txt` | `1bddc75` 2026-07-16 *(same)* | V8B.2.R1 failure record | Reads V7 + V8B.2.R1 contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V5 |
| `V8B2_R1R_GATES.txt` | `f3908de` 2026-07-16 *D — record provenance-verified V8B.2.R1R gates* | V8B.2.R1R transcript | Reads V7 + V8B.2.R1R contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V5 |
| `V8B2_R1R_LOCKED_TESTS.sha256` | `f47335c` 2026-07-16 *A — lock V8B.2.R1R evidence integrity contracts* | V8B.2.R1R lock manifest | Reads V7 + V8B.2.R1R contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V5 |
| `V8B2_R1R_LOCK_FAILURES.txt` | `f47335c` 2026-07-16 *(same)* | V8B.2.R1R failure record | Reads V7 + V8B.2.R1R contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V5 |
| `V8B2_R2A_GATES.txt` | `cfa4c4a` 2026-07-17 *D — record provenance-verified V8B.2.R2A gates* | V8B.2.R2A transcript | Reads V7 + V8B.2.R2A contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V5 |
| `V8B2_R2A_LOCKED_TESTS.sha256` | `c223ed8` 2026-07-16 *A — lock V8B.2.R2A persisted artifact contracts* | V8B.2.R2A lock manifest | Reads V7 + V8B.2.R2A contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V5 |
| `V8B2_R2A_LOCK_FAILURES.txt` | `c223ed8` 2026-07-16 *(same)* | V8B.2.R2A failure record | Reads V7 + V8B.2.R2A contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V5 |
| `V8B2_R2A_R1_GATES.txt` | `c0a41e5` 2026-07-17 *D-H — record provenance-verified V8B.2.R2A.R1 gates* | V8B.2.R2A.R1 transcript | Reads V7 + V8B.2.R2A.R1 hardening contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V5 |
| `V8B2_R2A_R1_LOCKED_TESTS.sha256` | `72c93e4` 2026-07-17 *A-H — lock V8B.2.R2A.R1 artifact hardening contracts* | V8B.2.R2A.R1 lock manifest | Reads V7 + V8B.2.R2A.R1 hardening contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V5 |
| `V8B2_R2A_R1_LOCK_FAILURES.txt` | `72c93e4` 2026-07-17 *(same)* | V8B.2.R2A.R1 failure record | Reads V7 + V8B.2.R2A.R1 hardening contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V5 |
| `V8B2_R2A_R2_LOCKED_TESTS.sha256` | `e69abfa` 2026-07-17 *A-S — lock V8B.2.R2A.R2 shard artifact contracts* | V8B.2.R2A.R2 shard lock manifest | Reads V7 + V8B.2.R2A.R2 shard contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V5 |
| `V8B2_R2A_R2_LOCK_FAILURES.txt` | `e69abfa` 2026-07-17 *(same)* | V8B.2.R2A.R2 shard failure record | Reads V7 + V8B.2.R2A.R2 shard contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V5 |
| `V8B2_R2B_GATES.txt` | `8f3040f` 2026-07-17 *D-R2B — record provenance-verified V8B.2.R2B gates* | V8B.2.R2B transcript | Reads V7 + V8B.2.R2B contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V5 |
| `V8B2_R2B_LOCKED_TESTS.sha256` | `b9dd7be` 2026-07-17 *A-R2B — lock V8B.2.R2B operational CLI contracts* | V8B.2.R2B lock manifest | Reads V7 + V8B.2.R2B operational CLI contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V5 |
| `V8B2_R2B_LOCK_FAILURES.txt` | `b9dd7be` 2026-07-17 *(same)* | V8B.2.R2B failure record | Reads V7 + V8B.2.R2B operational CLI contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V5 |
| `V8B2_R2B_R1_GATES.txt` | `7dd25ac` 2026-07-17 *D-C — record provenance-verified V8B.2.R2B.R1 gates* | V8B.2.R2B.R1 semantic-consistency transcript | Reads V7 + V8B.2.R2B.R1 semantic-consistency contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript | V5 |
| `V8B2_R2B_R1_LOCKED_TESTS.sha256` | `b6bb9bf` 2026-07-17 *A-C — lock V8B.2.R2B.R1 semantic consistency contracts* | V8B.2.R2B.R1 lock manifest | Reads V7 + V8B.2.R2B.R1 semantic-consistency contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V5 |
| `V8B2_R2B_R1_LOCK_FAILURES.txt` | `b6bb9bf` 2026-07-17 *(same)* | V8B.2.R2B.R1 failure record | Reads V7 + V8B.2.R2B.R1 semantic-consistency contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V5 |
| `V8B2_R2P_GATES.txt` | `ed60aed` 2026-07-16 *D — record provenance-verified V8B.2.R2P gates* | V8B.2.R2P VFS-bridge transcript | Reads V7 + V8B.2.R2P VFS-bridge contract | Transcript-only | Per-run transcription | Reference | Yes — partial transcript; upstream declares **"VFS integration: Not started"** | V5 |
| `V8B2_R2P_LOCKED_TESTS.sha256` | `1a3dac5` 2026-07-16 *A — lock V8B.2.R2P VFS campaign bridge contracts* | V8B.2.R2P VFS-bridge lock manifest | Reads V7 + V8B.2.R2P VFS-bridge contract | Pinned manifest only | Implemented (locks pass) | Reference | — | V5 |
| `V8B2_R2P_LOCK_FAILURES.txt` | `1a3dac5` 2026-07-16 *(same)* | V8B.2.R2P VFS-bridge failure record | Reads V7 + V8B.2.R2P VFS-bridge contract | Recorded | Failures present (deliberately recorded, not blocking) | Reference | — | V5 |

Every V8 lock artefact is **reference-only**: it lives on a branch whose
declared VFS integration is "Not started"; importing its hashes ahead of
the real VFS integration would constitute a fake-evidence path and **is forbidden**.

---

## 6. Canonical corpus & manifests

### 6.1 Locked-tests manifest (byte-equal transcription)

Upstream `LOCKED_TESTS.sha256` at commit
**`e2cf8307c5d952d06d2a2f751511cf4a827b1779`** contains **three**
sha256 digests. Cumulative file SHA-256 of the manifest itself:
`55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac`.

The upstream manifest begins with a UTF-8 BOM (`\xef\xbb\xbf`, U+FEFF)
on **line 1 only**; lines 2 and 3 have no BOM. The transcription
preserves the hash content byte-for-byte. The BOM and the single-space
separator between each path and its hash are preserved by re-fetching
the file from the upstream source worktree; both are unchanged if a
future reproducer asks to re-hash the manifest.

Byte-equal transcription (fenced; downstream renderers do not preserve
BOM on save — that is the renderer's behaviour, not a V0 deviation):

```text
tests/replay.rs: A62C627B1D007DE70A05AF791099FA2D4462FBA4C93E35D377984AF6364EB3D5
tests/shrinking.rs: 3E4CA2D281A3C72009E349DAD8A76E7B7C0A446E5E4A712646D0A9A755117CF7
tests/fault_rollback.rs: D58C5446B256B7403772EA9D15E114952CAA3AF0612BD73A782E57C0F1A12180
```

The remaining three test files (`tests/adversarial.rs`,
`tests/determinism.rs`, `tests/vfs_properties.rs`) are **not** in the
locked manifest at `e2cf830`. Reason (hypothesis drawn from
`INVARIANTS.md`, `PHASE_STATUS.md` and `docs/INTEGRATION_PLAN.md`): the
canonical locked-tests manifest protects **property- and replay-related
invariant assertions** (where a cryptographic digest is the cheapest
unforgeable ground truth) rather than deterministic harnesses
(`determinism.rs`) or model-vs-SUT property suites
(`vfs_properties.rs`, `adversarial.rs`). Locking a harness yields no
additional guarantee; locking a property suite would require snapshotting
the SUT model *and* the witness — out of scope for the V7.3R7 baseline.
Hypothesis is recorded; the upstream doesn't authoritatively state the
three-versus-six split. **V0 does not invent the three locked digests;
the manifest itself enumerates them.**

### 6.2 Final-gates transcript (verbatim excerpts)

Upstream `FINAL_GATES.txt` at commit `e2cf830` contains a 425-line
transcript produced by `tools/run-final-gates.ps1`. The cumulative
SHA-256 of the upstream file is:

```
339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836
```

Verbatim excerpts (clipped for noise; **each clip is byte-identical to its
upstream line**):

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

Each gate is binary: an `EXIT CODE: 0` is a pass; an `EXIT CODE: 1` is
a non-fatal detection that the runner recorded as required boundary
behaviour (e.g., `rg-forbidden` returns 1 **when no forbidden pattern is
present**, which is the verification's success signal). The trailing
`FINAL RESULT: PASS` is the gate-runner's aggregate verdict; it is
*not* asserted by V0 — V0 records the upstream verdict verbatim. V0 does
not re-run `tools/run-final-gates.ps1` and does not amend the upstream
transcript; any re-run belongs to V6, where it must emit
`<subrun>.provenance.json` per `ARCHITECTURE-TARGET.md` Layer 5.

### 6.3 Phase status

`PHASE_STATUS.md` (canonical) marks V7.3A → V7.3G **CONCLUÍDO**, with V7.3R7
executed by a single verified process runner. Items explicitly marked
**Blocked** at the V7.3R7 final state:

- **VFS-I012** Generation observability (blocked by minimal epoch support).
- Faulted trace reinjection.
- Independent actor / operation authentication.
- Specific external Phase 4I evidence.

These limits are propagated into `RISKS-AND-BLOCKERS.md`.

---

## 7. Items NOT integrated at any point

| Path / class | Why excluded |
|---|---|
| `validation-integration` directory (`/mnt/c/Users/leo1l/veridian-validation-integration`) | A separate product (model-based framework), not VeridianOS. |
| Dirty detached `c9b88a7` working tree of `veridian-validation-sandbox` | Unpinned, contains uncommitted deletions. |
| `master @ 3aee093` (V7.3R6) | Superseded. |
| Anything in `validation-v8-r2-lock-check @ 1cf1595` | Sandbox scratch, not a source of truth. |
| Anything in `veridian-vfs-stage7b/7f/7g-*` audit directories | Pre-V0 ephemera; not the sandbox. |
| Any V8 PowerShell script in `tools/run-v8*` | Captured (introducing commit included) in §5.3, but not imported. |
| `cargo run -p veridian-validation-cli --` from `veridian-validation-cli` binary | Adapted to in-tree CLI in V5/V6 via the new `tools/run-validation-integration-gates.{sh,ps1}` runner. |
