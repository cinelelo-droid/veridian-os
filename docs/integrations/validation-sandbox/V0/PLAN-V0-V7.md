# V0–V7 Plan

> Phase-by-phase roadmap for the Validation Sandbox integration into
> VeridianOS. Each phase has its own gate, commit discipline, and exit
> criterion. Phases are written **sequentially**, with smaller phases
> allowed to roll up if and only if all of their gates pass. No phase is
> allowed to exceed its declared scope.

Each phase produces a single commit (or a small set of well-explained
commits) and contributes to the running
`docs/integrations/validation-sandbox/V[0-7]/` directory of the target
worktree.

The locked decision set in force throughout:

- Do not copy crates / scripts / runners / fixtures / tests in V0.
- Do not modify `Cargo.toml`, `Cargo.lock`, `.cargo/`, `.github/`, `src/`,
  `crates/`, `kernel/`, `bootloader/`, `tools/`, `scripts/`, `tests/`, or
  hardening docs in V0.
- Do not run mutation campaigns in V0.
- Do not start V1 before V0 is committed.

---

## Phase V0 — Baseline & inventory (CURRENT)

### Purpose
Frozen audit-only dump of the current state of both repositories,
including the gates and contracts that may be inherited or supplanted.

### Allowed writes
- `docs/integrations/validation-sandbox/V0/*.md` (10 documents)

### Commits
- One commit only: `docs(validation): record V0 baseline and integration audit`

### Gates (must pass before commit)

| Gate | Command | Pass criterion |
|---|---|---|
| `worktree-clean` | `git -C <wt> status --short` | empty output |
| `scope-strict` | `git -C <wt> diff --name-only --cached` | only paths matching `docs/integrations/validation-sandbox/V0/.*\.md$` |
| `syntaxish` | `git -C <wt> diff --check` | no whitespace / line-ending errors |
| `no-source-leak` | manual review | no Rust source, `.rs`, `Cargo.toml`, `Cargo.lock` changes |

### Exit criterion
A single commit on `validation-integration` containing 10 docs with the
file list summarized in `INVENTORY-SANDBOX.md` and decisions in
`DECISIONS-PER-COMPONENT.md`.

---

## Phase V1 — Structure base

### Purpose
Add a minimal **manifest-only** footprint: an empty workspace member
declaration (`crates/veridian-validation-{core,state-machine,fault-injection,trace,vfs-model,abi-check,validation-cli,adapters}`)
is **NOT** created in V1. V1 only adds the **directory layout** and a
single shared manifest `Cargo.toml` **fragment** that is *not yet enabled*
in the parent manifest. V1 also produces the runner template
`tools/run-validation-integration-gates.{sh,ps1}` as a script that does
nothing more than print a header and exit 0, so that V2+ can replace it
without altering anyone else's runner.

### Allowed writes
- Empty crates under `crates/veridian-validation*/` (just `Cargo.toml`,
  `src/lib.rs = "// scaffolded in V1, populated in V2+"`).
- `tools/run-validation-integration-gates.{sh,ps1}` — empty template.
- `docs/integrations/validation-sandbox/V1/` — a written record of what
  V1 did.

### Commits (suggested)
- `chore(validation): V1 scaffold crates and runner template`
- `docs(validation): record V1 scaffolding plan`

### Gates

| Gate | Command | Pass criterion |
|---|---|---|
| `cargo check` | `cargo check --workspace --all-targets` | exit 0 |
| `cargo check --all-features` | (same) | exit 0 |
| `cargo fmt --check` | — | clean |
| `cargo clippy -D warnings` | — | clean |
| `run-validation-integration-gates.{sh,ps1}` | `LASTEXITCODE=$?` | exit 0 |

### Exit criterion
The empty integrated workspace compiles. The template runner exits 0.
No actual contract logic is added.

---

## Phase V2 — Local tests and contracts

### Purpose
Integrate the four pure crates `veridian-validation-core`,
`veridian-state-machine`, `veridian-fault-injection`, `veridian-trace`
into the VOS workspace as real workspace members. Carry the
canonical `LOCKED_TESTS.sha256` digest set for the six integration
tests, and reproduce the VFS-I015 determinism test and the determinism
test from V7.3R7 in the VOS workspace.

### Allowed writes
- Population of crates scaffolded in V1 with the relevant Sandbox
  sources (one crate at a time, one commit each).
- Drop-in of the six `tests/*.rs` files under VeridianOS `tests/`.
- Re-anchor `veridian-vfs-model` to VeridianOS VFS stubs **only** where the
  kernel side has a partial hook; otherwise the crate remains a model-only crate.

### Commits (suggested)
- `feat(validation): integrate veridian-validation-core`
- `feat(validation): integrate veridian-state-machine`
- `feat(validation): integrate veridian-fault-injection`
- `feat(validation): integrate veridian-trace`
- `feat(validation): integrate veridian-vfs-model (model-only adapter)`
- `test(validation): port adversarial / determinism / fault_rollback / replay / shrinking`
- `test(validation): port vfs_properties (VOS-anchored)`
- `docs(validation): update LOCKED_TESTS.sha256 for VOS test paths`

### Gates

| Gate | Command | Pass criterion |
|---|---|---|
| `cargo test -p veridian-validation-core` | exit 0 |
| `cargo test -p veridian-state-machine` | exit 0 |
| `cargo test -p veridian-fault-injection` | exit 0 |
| `cargo test -p veridian-trace` | exit 0 |
| `cargo test -p veridian-vfs-model` | exit 0 |
| `cargo test --test determinism` | exit 0 |
| `cargo test --test adversarial` | exit 0 |
| `cargo test --test fault_rollback` | exit 0 |
| `cargo test --test replay` | exit 0 |
| `cargo test --test shrinking` | exit 0 |
| `cargo test --test vfs_properties --no-default-features` | exit 0 |
| `cargo fmt --check` | clean |
| `cargo clippy -D warnings` | clean |
| `git diff --check` | clean |

### Exit criterion
The Sandbox "Layer 1" set of crates and tests passes locally inside the
VOS workspace, with deterministic exit codes.

---

## Phase V3 — Integration gates

### Purpose
Add Layer 2 / Layer 3 acceptance-style gates that span
kernel ↔ userland (Ring 3), platform adapter ↔ drivers, VFS ↔ storage
(when VFS becomes live), and IPC ↔ capabilities.

### Allowed writes
- A new workspace member per contract (one per row in `CONTRACTS.md` §1).
- An updated `tools/run-validation-integration-gates.sh` that invokes
  each new subrun, captures the exit code, and writes a `transcript.txt`.

### Commits (suggested)
- `feat(validation): add integration gate for VFS-I001`
- `feat(validation): add integration gate for VFS-I005`
- `feat(validation): add integration gate for capability derivation`
- `feat(validation): extend runner for Layer 2/3 subruns`

### Gates

| Gate | Pass criterion |
|---|---|
| `cargo test --workspace` | exit 0 |
| `bash tools/run-validation-integration-gates.sh` | exit 0; each subrun exit collected |
| `LASTEXITCODE` from `tools/run-validation-integration-gates.ps1` | exit 0 |
| `git diff --check` | clean |
| `cargo fmt --check` | clean |
| `cargo clippy -D warnings` | clean |
| exit-code audit: every subrun produces an explicit exit code | yes |

### Exit criterion
Each cross-subsystem contract has a reproducer that fails when its
assertion is broken, and succeeds when it is intact. The runner
collects every exit code.

### Hard blocks
- VFS-I012 (generation observability) is **still blocked**. V3 must
  not fabricate it.
- Anything that requires Ring 0 SMP fixes remains blocked.

---

## Phase V4 — Campaigns and mutation

### Purpose
Introduce `crates/veridian-campaign/` and `crates/veridian-vfs-campaign/`
adapted from V8-adapter-sdk (NOT imported; reimplemented against VOS
types). Each campaign runs a deterministic differential session across
the Layer 2/3 gates.

### Allowed writes
- New workspace members, with hard feature flags `campaign`, `campaign-vfs`.
- A mutator binary at `crates/veridian-mutator` (reimplemented, not
  imported) with explicit operator list.

### Commits (suggested)
- `feat(validation): reimplement campaign crate against VOS types`
- `feat(validation): reimplement vfs-campaign crate gated by feature = campaign-vfs`
- `feat(validation): add canonical mutator operators`
- `test(validation): prove that gate failures are detected by mutators`

### Gates

| Gate | Pass criterion |
|---|---|
| `cargo test -p veridian-campaign` | exit 0 |
| `cargo test -p veridian-vfs-campaign` | exit 0 (under feature flag) |
| mutation campaigns run on each Layer 2 contract | each mutation produces a `survivors.json` |
| surviving mutations must be justified | yes (else regression) |
| `cargo fmt --check`; `cargo clippy -D warnings` | clean |

### Exit criterion
Each mutation operator applied to a contract provokes the contract's
gate to fail in a deterministic, recorded way. Any survivor that is not
justified is added to `RISKS-AND-BLOCKERS.md`.

### Hard blocks
- VFS-bound campaigns remain conditional on `feature = campaign-vfs`,
  off by default, until live VFS binding is available.

---

## Phase V5 — Provenance and runners

### Purpose
Replace `tools/run-final-gates.ps1`-style transcripts with a single
provenance-emitting runner. Each subrun writes
`<subrun>.transcript.txt` plus `<subrun>.provenance.json` with the
schema defined in `ARCHITECTURE-TARGET.md` Layer 5.

### Allowed writes
- `tools/run-validation-integration-gates.{sh,ps1}` extension.
- A small `crates/veridian-provenance` workspace member for the
  manifest schema and the single-write helper.

### Commits (suggested)
- `feat(validation): provenance schema and writer`
- `chore(validation): rewrite runner to emit per-subrun provenance`
- `docs(validation): update provenance-and-evidence spec`

### Gates

| Gate | Pass criterion |
|---|---|
| runner exits with the manifest schema populated | yes |
| every subrun's exit code is in the manifest | yes |
| manifest is round-trippable through `serde_json` | yes |
| absence of secret-bearing env vars | yes |
| `cargo fmt --check`; `cargo clippy -D warnings` | clean |
| `git diff --check` | clean |

### Exit criterion
A single runner exists that produces audit-grade provenance for every
gate result and every campaign run. The old `FINAL_GATES.txt` and
`LOCKED_TESTS.sha256` are replaced by per-run artefacts.

---

## Phase V6 — CI and documentation

### Purpose
Add a single CI workflow that invokes the integrated runner and
publishes the per-commit manifest as evidence.

### Allowed writes
- A new `.github/workflows/validation.yml` that **only** invokes
  `cargo` and `bash tools/run-validation-integration-gates.sh`, and
  uploads the produced `manifest.json` as a workflow artefact.

### Commits (suggested)
- `ci(validation): add validation-integration workflow`
- `docs(validation): update Phase Status with runner location and
  invocation pattern`

### Gates

| Gate | Pass criterion |
|---|---|
| workflow dry-run on a test branch | exit 0 |
| manifest artefact produced per run | yes |
| `cargo fmt --check`; `cargo clippy -D warnings` | clean |
| `git diff --check` | clean |

### Exit criterion
CI runs the integrated runner and archives its provenance.

### Hard blocks
V6 must not introduce competing runners; it must run **only** the
existing integrated runner.

---

## Phase V7 — Final audit

### Purpose
Diff the final integrated tree against the canonical V7.3R7 baseline
(`e2cf830`) to record what was added, what was adapted, what was
kept as reference, what was excluded, what is still blocked. This is
the final lock-in.

### Allowed writes
- `docs/integrations/validation-sandbox/V7/` — final audit report.

### Commits (suggested)
- `docs(validation): V7 final audit report`

### Gates

| Gate | Pass criterion |
|---|---|
| `cargo test --workspace` | exit 0 |
| `cargo fmt --check`; `cargo clippy -D warnings` | clean |
| `git diff --check` | clean |
| `bash tools/run-validation-integration-gates.sh` | exit 0 |
| `LASTEXITCODE` from the pwsh runner | exit 0 |
| `git diff <integration-hash>..<v7-tip>` | exactly the listed intended diffs |

### Exit criterion
The integration is locked. The branch may be merged only by an
authorised user; the commit (`docs(validation): V7 final audit
report`) is the merge marker.

---

## 8. Cross-phase rules

These rules apply to every phase:

1. **No source mutation without a contract row.** A Rust file may be
   edited only if the corresponding contract is recorded in
   `CONTRACTS.md`. If the edit does not match a recorded contract, the
   edit is recorded in `RISKS-AND-BLOCKERS.md` as a debt entry and
   blocked until the contract is added.
2. **No phase carries hidden tests.** Every gate that exists **must**
   appear in this plan; tests added in a phase must be reported as part
   of that phase's commit.
3. **No phase rolls an upstream failure forward.** A gate failure in V2
   must be resolved in V2 before V3 starts.
4. **No phase touches hardening.** SMP, HPET, linearizable, I.3B are
   permanently out of scope for the validation integration.
5. **Each phase produces a docs update.** Every phase adds its own
   `V<n>/SUMMARY.md` so V7 can be compiled by stitching them together.
