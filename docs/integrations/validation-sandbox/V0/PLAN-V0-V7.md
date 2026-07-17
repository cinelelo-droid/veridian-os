# Plan V0–V7 — V0.R1

> V0.R1 reconciliation on top of V0 commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`.
> V0 listed *"empty crate shells"*, *"src/lib.rs containing only a scaffold
> comment"*, and *"runner that prints a header and exits 0"* for V1. V0
> also declared a single collective import of the six root tests. V0.R1
> removes all three phrasings and rephases V1 and V2 to be authentic
> minimum slices, one component per commit.

---

## Locked rules in force

- Do NOT copy crates / scripts / runners / fixtures / tests as a single batch.
- Do NOT modify `Cargo.toml`, `Cargo.lock`, `.cargo/`, `.github/`, `src/`,
  `crates/`, `kernel/`, `bootloader/`, `tools/`, `scripts/`, `tests/`, or
  HM hardening docs outside `docs/integrations/validation-sandbox/V0/`.
- Do NOT run mutation campaigns before V4.
- Do NOT start the next phase until the current phase's exit criterion passes
  on real workspace state, not on a synthetic "scaffold" placeholder.

---

## V0 — Baseline & inventory (committed at `e14bff2f`)

Status: ✅ committed; covered by `BASELINE.md`, `INVENTORY-SANDBOX.md`,
`INVENTORY-VERIDIANOS.md`, `DECISIONS-PER-COMPONENT.md`, `CONTRACTS.md`,
`COLLISIONS.md`, `ARCHITECTURE-TARGET.md`, `PLAN-V0-V7.md`,
`RISKS-AND-BLOCKERS.md`, `DECLARATION.md`.

V0.R1 (this commit) is the V0 reconciliation step and is committed on
top of `e14bff2f`. V1 NOT started.

---

## V1 — Authentic minimum slice (NO empty artefacts)

> V0.R1 closes the V0 loophole that V1 would "scaffold empty crate
> shells" or "do nothing runner". V1 is described as a
> **real, compiling, test-passing** integration of one sandbox crate
> into VeridianOS.

### What V1 integrates

- **`veridian-validation-core` ONLY** in V1.

### Steps

1. **Source audit gate.** Before any cargo activity, complete the audit
   fields listed in `DECISIONS-PER-COMPONENT.md §1.1` for
   `veridian-validation-core`:
   - actual dependency closure (verbatim from sandbox `Cargo.toml`);
   - `no_std`/`std` boundary (`#![no_std]` literally in
     `crates/veridian-validation-core/src/lib.rs`);
   - `unsafe` policy (`forbid(unsafe_code)` literally in
     `crates/veridian-validation-core/src/lib.rs`);
   - manifest adaptation (edition `2021` → `2024`;
     `Cargo.toml [workspace.members]` add
     `crates/veridian-validation-core`; no other deps).
2. **Adaptation.** Carry the source tree into the VeridianOS `crates/`
   tree under a new `crates/veridian-validation-core/` subdirectory.
   Apply the edition bump at this step.
3. **Workspace register.** Edit the VOS root `Cargo.toml [workspace.members]`
   to add `crates/veridian-validation-core`. **Four absent VOS deps:**
   `serde`, `serde_json`, `clap`, `toml` — none of them are needed for
   `veridian-validation-core` (verbatim from sandbox `Cargo.toml`); do
   NOT add any of them in V1.
4. **Run real gates.** `cargo fmt --check`, `cargo check --workspace`,
   `cargo test -p veridian-validation-core`, `cargo clippy -p
   veridian-validation-core --all-targets -- -D warnings`. Each gate's
   exit code propagates; no gate is bypassed by a stub.
5. **Stop conditions.** Stop V1 if the audit gate in step 1 fails; or
   if any subrun of step 4 fails. Failure must be reported in
   `RISKS-AND-BLOCKERS.md §F` (V0.R1 introduces this V1 debt ledger
   section) before any V2 work.

### Truth table at V1 end

| State | Allowed? |
|---|---|
| A new VOS-shipped `crates/veridian-validation-core/` directory exists with the adapted source tree | yes |
| The VOS workspace compiles (`cargo check --workspace` exit 0) | yes |
| The VOS workspace's `veridian-validation-core` test runs and passes (`cargo test -p veridian-validation-core` exit 0) | yes |
| A document `docs/integrations/validation-sandbox/V1/SUMMARY.md` is added recording commits, gates, exit codes | yes |
| Any of `crates/veridian-validation-core/src/lib.rs` containing only a comment | **no** — the file must contain the actual adapted source |
| Any runner script under `tools/` that prints a header and exits 0 | **no** — every runner must call real commands |
| Workspace crates whose only contents are placeholder comments | **no** |
| An adapter for VFS, IPC, or platform | **no — out of V1 scope** |

### V1 exit criterion

> The real imported `veridian-validation-core` compiles **and** its real
> tests pass; no no-op runner exists; the audit gate cleared; no subrun
> gate was bypassed.

---

## V2 — Generic Foundation: one component per commit

V2's only job is to bring the **other three** pure crates of the Generic
Foundation into the VeridianOS workspace, **one per commit**, each
subject to the same V1 audit gate.

### Sequence (locked here; reordered only by audit findings)

1. **`veridian-state-machine`** (no_std; depends on `veridian-validation-core`)
2. **`veridian-fault-injection`** (no_std; depends on `veridian-validation-core`)
3. **`veridian-trace`** (std; depends on `veridian-validation-core`, `serde` (derive), `serde_json`)

For each: apply the V1 audit gate (verbatim), add the workspace member,
carry tests into that member's `#[cfg(test)] mod tests` (not into VOS
root `tests/`), run `cargo fmt --check`, `cargo check --workspace`,
`cargo test -p <crate>`, `cargo clippy -p <crate> --all-targets --
-D warnings`. None of the four absent VOS deps is added before its
specific first use.

### VFS-specific subphase (explicitly BLOCKED here)

`veridian-vfs-model` (a VFS-specific crate) and the VFS-specific test
`tests/vfs_properties.rs` are **not** ported in V2. They are blocked
behind the **live VFS import/checkpoint** in VeridianOS:

- final VFS import/checkpoint in main VeridianOS,
- exact adapter contract for `RealVfsAdapter`,
- normalised snapshot contract,
- ID mapping contract.

Each blocker has an unblock checklist item in `RISKS-AND-BLOCKERS.md §B`.

When the VFS checkpoint is ready (unblocked), `veridian-vfs-model`
becomes a separate V3/V4 phase and each of the six root integration
tests is **classified per test** by listed-crate-imports (see
`DECISIONS-PER-COMPONENT.md §1.3`):

- the five tests that do not directly import `veridian-vfs-model`
  (`tests/adversarial.rs`, `tests/determinism.rs`, `tests/fault_rollback.rs`,
  `tests/replay.rs`, `tests/shrinking.rs`) become Plane A/V2 candidates
  on a single per-test audit;
- `tests/vfs_properties.rs` (which directly imports
  `veridian-vfs-model`) is Plane B and stays inside
  `veridian-vfs-model`'s own crate, not the VOS root `tests/`.

V3 integration gates are **not activated** until each subrun's gating
subsystem is actually imported into VeridianOS (QEMU not activated
until a QEMU gate runner is wired into the in-tree runner; Ring 3 not
activated until a Ring 3 bridge is wired; VFS not activated until the
live VFS import lands; QEMU, Ring 3, VFS are not activated in
isolation as part of V2).

### V2 exit criterion

> All four pure Generic Foundation crates are present, adapted, and
> pass their per-crate cargo test; the VFS subphase is documented as
> blocked behind the four VFS-checkpoint unblock items; no premature
> V3 gate is enabled.

---

## V3 — Integration gates (placeholder only)

> V3 is **not** activated until V2 exit criterion passes. This section
> is informational and will be expanded in V3 itself.

The acceptance gates from `INVENTORY-VERIDIANOS.md §5` (existing QEMU
and log verifiers) **remain authoritative** throughout V3. A new
in-tree `tools/run-validation-integration-gates.{sh,ps1}` is added at
V6 and is the *only* additional acceptance vehicle. V3 does not
introduce competing acceptance runners.

## V4 — Campaigns (placeholder, depends on live VFS + capability enforcement)

> V4 is blocked until VFS-import-checkpoint + capability enforcement
> are present. `RISKS-AND-BLOCKERS.md §C` lists the upstream V8
> limitations that justify this block.

## V5 — Provenance (placeholder, Layer 5 schema from `ARCHITECTURE-TARGET.md`)

> V5 brings the provenance-and-evidence layer, with the schema verbatim
> from `ARCHITECTURE-TARGET.md`. Implementation of the schema script
> happens at V5, not before.

## V6 — CI (placeholder)

> V6 introduces the in-tree runner
> `tools/run-validation-integration-gates.{sh,ps1}`. **No parallel
> acceptance runner.** The runner writes per-subrun `transcript.txt`
> and per-subrun provenance manifest.

## V7 — Final audit (placeholder)

> V7 lists the final per-crate / per-test integration decisions, file
> diffs between the integration worktree and `master`, the integration
> commits per round, and the final lock surface.

---

## Cross-phase rules

These rules apply to every phase V1..V7:

1. **No source mutation without a contract row.** A Rust file may
   be edited only if the corresponding gate is recorded in
   `CONTRACTS.md`. New contract rows are recorded in V0.R1 or later.
2. **No phase carries hidden tests.** Every gate that exists
   **must** appear in this plan; tests added in a phase must be
   reported as part of that phase's commit.
3. **No phase rolls an upstream failure forward.** A gate failure in V2
   must be resolved in V2 before V3 starts.
4. **No phase touches hardening.** SMP, HPET, linearizable, I.3B are
   permanently out of scope.
5. **Each phase produces a docs update.** Every phase adds its own
   `V<n>/SUMMARY.md` so V7 can be compiled by stitching them together.
