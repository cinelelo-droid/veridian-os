# Decisions per Component

> For every Validation Sandbox artefact worth mentioning in the integration
> discussion, the table below classifies the **integration decision** as one
> of: **integrate**, **adapt**, **reimplement**, **reference**,
> **exclude**, **blocked**. The "blocked" class explicitly names the
> precondition that's missing, so that V1+ unblockers know what to track.

The classifications are derived from the inventory in `INVENTORY-SANDBOX.md`
(`validation-v7.3r7-final @ e2cf830` for canonical, `@ 4a058aa` for
reference) and the existing-VeridianOS gates in `INVENTORY-VERIDIANOS.md`.

Every V8-only entry below records the introducing commit (per locked
decision D).

---

## 1. Sandbox canonical components (V7.3R7)

| Component | Class | Why | When |
|---|---|---|---|
| `Cargo.toml` workspace | **adapt** | Edition 2021 vs VeridianOS 2024; member paths differ. | V1 |
| `Cargo.lock` | **reference** | Read for hints; not imported (dev-deps only). | V1 |
| `src/lib.rs` (root stub) | **reference** | Empty; serves only as anchor for tests. | V1 |
| `crates/veridian-validation-core` | **integrate** (gated) | Provides pure types used by everything else; no platform deps. | V1 |
| `crates/veridian-state-machine` | **integrate** (gated) | Deterministic action-trace engine; no platform deps. | V1 |
| `crates/veridian-fault-injection` | **integrate** (gated) | Fault declarations; cross-crate pure. | V1 |
| `crates/veridian-trace` | **integrate** (gated, with serde) | serde_json-compatible trace format is portable. | V1 |
| `crates/veridian-vfs-model` | **adapt** | Will be re-anchored to the real VeridianOS VFS; SUT-model wiring changes. | V2/V3 |
| `crates/veridian-abi-check` | **reference** | Still a skeleton in V7.3R7; not adopted yet. | V2 |
| `crates/veridian-validation-cli` | **adapt** | clap-derived CLI; must be rehosted to use workspace-wide `clap` if any. | V5 |
| `crates/veridian-adapters` | **adapt** | Adapter traits are useful but the V7 stubs (`RealVfsAdapter`, `KernelCapabilityAdapter`) need reimplementation in OS context. | V2/V3 |
| `tests/adversarial.rs` | **integrate** (canonical-line-count + 321 lines) | Pure SUT-vs-model check; importable into VOS workspace root. | V2 |
| `tests/determinism.rs` | **integrate** (canonical-line-count + 31 lines) | Replay-equality pure test. | V2 |
| `tests/fault_rollback.rs` | **integrate** (canonical sha256 — see INVENTORY-SANDBOX §6.1) | Pure rollback test. | V2 |
| `tests/replay.rs` | **integrate** (canonical sha256 — see INVENTORY-SANDBOX §6.1) | Pure replay test, relies on `veridian-trace`. | V2 |
| `tests/shrinking.rs` | **integrate** (canonical sha256 — see INVENTORY-SANDBOX §6.1) | Pure shrink test. | V2 |
| `tests/vfs_properties.rs` | **adapt** | Property tests are good but require vfs-model rewrite. | V2/V3 |
| `tools/run-final-gates.ps1` | **adapt** | Substitute with an in-tree PowerShell runner that emits `PROVENANCE.json` so exit codes propagate. | V6 |
| Root canonical docs (`README.md`, `ARCHITECTURE.md`, `INVARIANTS.md`, `PHASE_STATUS.md`, `RELEASE_NOTES.md`) | **reference** | Kept alongside integration, never imported as VOS docs. | V1 |
| `docs/DESIGN_PRINCIPLES.md`, `FAULT_INJECTION.md`, `INTEGRATION_PLAN.md`, `MODEL_LIMITATIONS.md`, `TRACE_FORMAT.md`, `VFS_EVIDENCE_MATRIX.md` | **reference** | Same. | V1 |
| `FINAL_GATES.txt` | **reference** | Read as evidence only; new gates are produced by VOS runners. Recorded verbatim excerpt in INVENTORY-SANDBOX §6.2. | V1 |
| `LOCKED_TESTS.sha256` | **reference** | Digest set is meaningful only against V7 test sources; VOS produces its own. Recorded verbatim in INVENTORY-SANDBOX §6.1. | V1 |

---

## 2. V8-adapter-sdk reference components (`@ 4a058aa`)

For every V8-only artefact, the class is recorded along with the explicit
"what is blocking" reason. The tables mirror `INVENTORY-SANDBOX.md §5` and
respect decision D ("Do not classify a V8 component as ready merely
because it is newer"). Each row carries the introducing commit.

### 2.1 V8 design docs (`docs/v8/`)

| Component | Introducing commit | Class | Blocked by | Phase |
|---|---|---|---|---|
| `docs/v8/V8A_ADAPTER_SDK.md` | `5cc5a95` 2026-07-14 *phase V8A: add generic adapter SDK and versioned backend contracts* | **reference** | real VFS integration missing | V2 |
| `docs/v8/V8A_BACKEND_CONTRACTS.md` | `5cc5a95` 2026-07-14 *(phase V8A)* | **reference** | capability enforcement missing | V3 |
| `docs/v8/V8A_CONTRACT_DRIFT.md` | `5cc5a95` 2026-07-14 *(phase V8A)* | **reference** | backend matrix missing | V3 |
| `docs/v8/V8A_LIMITATIONS.md` | `5cc5a95` 2026-07-14 *(phase V8A)* | **integrate** (informational) | N/A — limitation catalogue is required input | V1 |
| `docs/v8/V8A_VFS_MOVING_CHECKPOINT.md` | `5cc5a95` 2026-07-14 *(phase V8A)* | **reference** | moving checkpoint; VFS still "Not started" | V3 |
| `docs/v8/V8B_BACKEND_MATRIX.md` | `a3a2da0` 2026-07-16 *(test-lock V8B.1: encode deterministic campaign and matrix contracts)* | **reference** | host-side parity / VFS gap | V4 |
| `docs/v8/V8B_CAMPAIGN_ARCHITECTURE.md` | `a3a2da0` 2026-07-16 *(test-lock V8B.1)* | **reference** | VFS gap | V4 |
| `docs/v8/V8B_LIMITATIONS.md` | `a3a2da0` 2026-07-16 *(test-lock V8B.1)* | **integrate** (informational) | N/A — limitation catalogue | V1 |
| `docs/v8/V8B_RESUME_AND_SHARDING.md` | `a3a2da0` 2026-07-16 *(test-lock V8B.1)* | **reference** | corpus persistence missing | V5 |
| `docs/v8/V8B2_OPERATIONAL_CLI.md` | `58669a2` 2026-07-17 *(B-C-DOC — document V8B.2.R2B.R1 operational CLI semantics)* | **reference** | completion-report semantics partial | V5 |
| `docs/v8/V8B2_ORCHESTRATION_AND_EVIDENCE.md` | `9b662d0` 2026-07-16 *(B — implement V8B.2.R1 orchestration evidence)* | **reference** | VFS integration gap | V5 |
| `docs/v8/V8B2_PERSISTED_EVIDENCE_FORMAT_V1.md` | `d35d907` 2026-07-17 *(B — implement V8B.2.R2A canonical artifact verification)* | **adapt** | spec can be borrowed; format needs OS-flavoured extension for crypto provenance | V5 |
| `docs/v8/V8B2_VFS_CAMPAIGN_BRIDGE.md` | `df3de35` 2026-07-16 *(B — implement V8B.2.R2P VFS campaign type bridge)* | **reference** | VFS integration gap | V4 |

(Informational `integrate` here means: keep the doc verbatim in
`docs/integrations/validation-sandbox/V0/` as a limitation read; do not
import into the VeridianOS source tree.)

### 2.2 V8 new crates & modules

| Component | Introducing commit | Class | Blocked by | Phase |
|---|---|---|---|---|
| `crates/veridian-campaign/` (19 files: Cargo.toml, lib.rs + budget/case/cursor/error/evidence/executor/matrix/operation/orchestrator/plan/report/shard; tests incl. `v8b_campaign_contracts`) | hero `a3a2da0` 2026-07-16 *(test-lock V8B.1: encode deterministic campaign and matrix contracts)*; follow-ups `9b662d0` (orchestrator+evidence 2026-07-16), `c7c5a51` (operation 2026-07-16), `1e4daab` (validated-execution tests 2026-07-16), `1bddc75` (orchestration-evidence tests 2026-07-16), `f47335c` (evidence-integrity tests 2026-07-16) | **reference** + **blocked** | full VFS integration; depends on V8B backend matrix | V4 |
| `crates/veridian-vfs-campaign/` (5 files: Cargo.toml, lib.rs, error.rs, evidence_value.rs, operation.rs) | `df3de35` 2026-07-16 *(B — implement V8B.2.R2P VFS campaign type bridge)* | **reference** + **blocked** | VFS integration gap | V4 |
| `crates/veridian-adapters/` V8 src (backend.rs, contract.rs, diff.rs, error.rs, id_map.rs) | `5cc5a95` 2026-07-14 *(phase V8A: add generic adapter SDK and versioned backend contracts)* | **adapt** | re-architecting is required to drop `unsafe`, integrate with OS context | V2/V3 |
| `crates/veridian-adapters/` V8 tests (`v8a_semantic_contracts.rs`, `v8a_r2_provenance.rs`, `v8a_r3_mandatory_contract.rs`) | `132128b`, `7e5f279`, `e6916bc` (2026-07-14/15) | **reference** | same as above | V3 |
| `crates/veridian-validation-cli/Cargo.toml` | `df3de35` 2026-07-16 *VFS campaign bridge commit* | **reference** | depends on campaign crate | V5 |
| `crates/veridian-validation-cli/src/{campaign_artifact*, lib}.rs` | `d35d907` 2026-07-17 *V8B.2.R2A canonical artifact verification* | **reference** | depends on campaign crate | V5 |
| `crates/veridian-validation-cli/src/{campaign_cli, campaign_output, campaign_runtime, main}.rs` | `19b59ac` 2026-07-17 *V8B.2.R2B operational campaign CLI* | **reference** | depends on campaign crate | V5 |
| `crates/veridian-validation-cli/tests/v8b2_*.rs` (6 round-contract tests) | introducers `c223ed8`, `72c93e4`, `e69abfa`, `b9dd7be`, `b6bb9bf`, `1a3dac5` (2026-07-16/17) | **reference** | depends on campaign + VFS bridges | V5 |

### 2.3 V8 PowerShell runners (`tools/`)

| Component | Introducing commit | Class | Blocked by | Phase |
|---|---|---|---|---|
| `tools/run-v8a-gates.ps1` | `6154bc8` 2026-07-14 *V8A.R1: add run-v8a-gates.ps1 runner script* | **reference** | drift + V8A limitation list | V3 |
| `tools/run-v8b-gates.ps1` | `a3a2da0` 2026-07-16 *(test-lock V8B.1: encode deterministic campaign and matrix contracts)* | **reference** | V8B limitations | V4 |
| `tools/run-v8b2-r1-gates.ps1` | `775ab96` 2026-07-16 *C — add authentic V8B.2.R1 gate runner* | **reference** | orchestration-evidence partial | V5 |
| `tools/run-v8b2-r1r-gates.ps1` | `b725ee4` 2026-07-16 *C — add authentic V8B.2.R1R gate runner* | **reference** | integrity partial | V5 |
| `tools/run-v8b2-r2a-gates.ps1` | `7f5c50f` 2026-07-17 *C — add authentic V8B.2.R2A gate runner* | **reference** | artifact partial | V5 |
| `tools/run-v8b2-r2a-r1-gates.ps1` | `e976e24` 2026-07-17 *C-H — add authentic V8B.2.R2A.R1 gate runner* | **reference** | hardening partial | V5 |
| `tools/run-v8b2-r2b-gates.ps1` | `3332c66` 2026-07-17 *C-R2B — add authentic V8B.2.R2B gate runner* | **reference** | completion-report partial | V5 |
| `tools/run-v8b2-r2b-r1-gates.ps1` | `526dc5c` 2026-07-17 *C-C — add authentic V8B.2.R2B.R1 gate runner* | **reference** | semantic partial | V5 |
| `tools/run-v8b2-r2p-gates.ps1` | `f1ef928` 2026-07-16 *C — add authentic V8B.2.R2P gate runner* | **reference** | bridge partial | V5 |
| `tools/run-workspace-baseline.ps1` | `d189b83` 2026-07-15 *phase V8A.R3C: record truthful workspace toolchain status* | **adapt** | rewrite to emit `PROVENANCE.json` aligned with VOS workspace | V6 |

### 2.4 V8 lock & gate artefacts

| Component | Introducing commit | Class | Blocked by | Phase |
|---|---|---|---|---|
| `FINAL_GATES.txt` (V8 anchor) | `517e57e` 2026-07-14 *V8A: record adapter SDK validation gates* | **reference** | partial | V3 |
| `V8A_GATES.txt`, `V8A_{LOCKED_TESTS,R2_LOCKED_TESTS,R3_LOCKED_TESTS}.sha256` | `331e214`/`132128b`/`7e5f279`/`e6916bc` (2026-07-14/15) | **reference** | failures recorded; not a clean source | V3 |
| `V8B_GATES.txt`, `V8B_{LOCKED_TESTS,R1A_LOCKED_TESTS,R1_LOCKED_TESTS,R2_LOCKED_TESTS}.sha256`, `V8B_R2_LOCK_FAILURES.txt`, `V8B_R1A_LOCK_FAILURES.txt` | `c9b88a7`/`a3a2da0`/`ecf3bc5`/`ecf3bc5`/`1e4daab`/`c7c5a51`/`ecf3bc5` (2026-07-16) | **reference** | failures recorded | V4 |
| `V8B2_{R1_GATES,R1_LOCKED_TESTS,R1_LOCK_FAILURES,R1R_GATES,R1R_LOCKED_TESTS,R1R_LOCK_FAILURES,R2A_GATES,R2A_LOCKED_TESTS,R2A_LOCK_FAILURES,R2A_R1_GATES,R2A_R1_LOCKED_TESTS,R2A_R1_LOCK_FAILURES,R2A_R2_LOCKED_TESTS,R2A_R2_LOCK_FAILURES,R2B_GATES,R2B_LOCKED_TESTS,R2B_LOCK_FAILURES,R2B_R1_GATES,R2B_R1_LOCKED_TESTS,R2B_R1_LOCK_FAILURES,R2P_GATES,R2P_LOCKED_TESTS,R2P_LOCK_FAILURES}.txt` | introducers `482f7e6`/`1bddc75`/`1bddc75`/`f3908de`/`f47335c`/`f47335c`/`cfa4c4a`/`c223ed8`/`c223ed8`/`c0a41e5`/`72c93e4`/`72c93e4`/`e69abfa`/`e69abfa`/`8f3040f`/`b9dd7be`/`b9dd7be`/`7dd25ac`/`b6bb9bf`/`b6bb9bf`/`ed60aed`/`1a3dac5`/`1a3dac5` (2026-07-16/17) | **reference** | failures recorded; **"VFS integration: Not started"** declared by upstream | V5 |

> **Rule**: V8 lock artefacts are never adopted as VOS locks. Their hashes
> cover V8 branch sources; using them in VOS would constitute fake provenance.

---

## 3. Out-of-scope items (always-excluded)

| Path / class | Class always | Why |
|---|---|---|
| `/mnt/c/Users/leo1l/veridian-validation-integration/` (separate product) | **exclude** | Not the target. |
| Dirty detached sandbox `c9b88a7` worktree | **exclude** | Unpinned; deletions; not authoritative. |
| `master @ 3aee093` of sandbox | **exclude** | Superseded by V7.3R7. |
| `validation-v8-r2-lock-check @ 1cf1595` | **exclude** | Sandbox scratch. |
| Any other `veridian-vfs-stage7*` audit dir | **exclude** | Pre-V0 ephemera. |
| Any rejected/scratch VeridianOS branch (`r02bi3af0w-clean`, `r02bi3af-reviewed`) | **exclude** | Hardening rejected/paused. |

---

## 4. Decision counts (high level)

| Class | Canonical (V7.3R7) | Reference (V8) | Total |
|---|---|---|---|
| integrate | 7 | 2 (informational docs) | 9 |
| adapt | 5 | 4 (incl. `veridian-validation-cli` partials) | 9 |
| reference | 11 | 25 | 36 |
| reimplement | 0 | 0 | 0 |
| exclude | (matched against the always-excluded list) | — | ≥6 |
| blocked | 0 (V7.3R7 is closed) | ≥19 (every V8 code crate + several docs) | ≥19 |

The breakdown is approximate; the actual per-component table is in §1 and §2.
