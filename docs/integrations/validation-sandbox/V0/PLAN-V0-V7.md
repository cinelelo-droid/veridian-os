# Plan V0–V7 — V0.R2

> V0.R2 reconciliation on top of V0.R1 commit
> `0127c9df3d61235914b99dfadfaab4ec63f5d423` (which sits on top of V0
> commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`).
>
> V0.R2 closes three remaining blockers:
> 1. Plane A timeline pinned to **V1–V2**;
> 2. Plane B reduced to a **single state** (no feature-disabled add);
> 3. V1 test evidence explicitly declared as **canonical
>    unit/integration test count = 0** for `veridian-validation-core`,
>    with **`cargo test` still required to execute and exit 0** as
>    compile/test-harness evidence, not behavioural coverage.

---

## Locked rules in force

- Do NOT copy crates / scripts / runners / fixtures / tests as a single batch.
- Do NOT modify `Cargo.toml`, `Cargo.lock`, `.cargo/`, `.github/`, `src/`,
  `crates/`, `kernel/`, `bootloader/`, `tools/`, `scripts/`, `tests/`, or
  HM hardening docs outside `docs/integrations/validation-sandbox/V0/`.
- Do NOT run mutation campaigns before V4.
- Do NOT start the next phase until the current phase's exit criterion passes
  on real workspace state, not on a synthetic "scaffold" placeholder.
- The upstream `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` at `e2cf830`
  remain immutable provenance references. VOS may produce separate
  VOS-side manifests and transcripts that never replace or impersonate
  the upstream artefacts.

---

## V0 — Baseline & inventory (committed at `e14bff2f`)

Status: ✅ committed; covered by `BASELINE.md`, `INVENTORY-SANDBOX.md`,
`INVENTORY-VERIDIANOS.md`, `DECISIONS-PER-COMPONENT.md`, `CONTRACTS.md`,
`COLLISIONS.md`, `ARCHITECTURE-TARGET.md`, `PLAN-V0-V7.md`,
`RISKS-AND-BLOCKERS.md`, `DECLARATION.md`.

V0.R1 (commit `0127c9d`) and V0.R2 (this commit) are reconciliation
steps. V1 NOT started.

---

## V1 — Authentic minimum slice (NO empty artefacts, NO zero-test masking)

> V0.R2 closes the loophole that V1 would either (a) introduce empty
> crate shells, or (b) claim "its real tests pass" while the imported
> crate ships zero tests. V1 is described as a **real, compiling,
> test-running** integration of `veridian-validation-core` into
> VeridianOS, with **canonical unit/integration test count = 0** for
> `veridian-validation-core` (which is a pure types crate), and a
> **`cargo test` execution that must still succeed and exit 0** as
> compile/test-harness evidence, not behavioural contract coverage.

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
5. **Test count declaration (V0.R2 hard requirement).** Record in
   `docs/integrations/validation-sandbox/V1/SUMMARY.md`:
   > canonical unit/integration test count = 0;
   > `cargo test` must still execute and exit 0;
   > this is compile/test-harness evidence, not behavioural contract coverage.
   The exit criterion below is conditional on this honest declaration.
6. **Stop conditions.** Stop V1 if the audit gate in step 1 fails; or
   if any subrun of step 4 fails; or if step 5 is not honoured. Failure
   must be reported in `RISKS-AND-BLOCKERS.md §F` (V0.R2 keeps this V1
   debt ledger section) before any V2 work.

### Truth table at V1 end

| State | Allowed? |
|---|---|
| A new VOS-shipped `crates/veridian-validation-core/` directory exists with the adapted source tree | yes |
| The VOS workspace compiles (`cargo check --workspace` exit 0) | yes |
| `cargo test -p veridian-validation-core` exits 0 (compile/harness evidence only) | yes |
| `docs/integrations/validation-sandbox/V1/SUMMARY.md` declares `canonical unit/integration test count = 0` for `veridian-validation-core` | **required** |
| A document `docs/integrations/validation-sandbox/V1/SUMMARY.md` is added recording commits, gates, exit codes, and the zero-test declaration | yes |
| Any of `crates/veridian-validation-core/src/lib.rs` containing only a comment | **no** — the file must contain the actual adapted source |
| Any runner script under `tools/` that prints a header and exits 0 | **no** — every runner must call real commands |
| Workspace crates whose only contents are placeholder comments | **no** |
| An adapter for VFS, IPC, or platform | **no — out of V1 scope** |
| Phrase "its real tests pass" used to mask a 0-test scenario | **no** — the zero-test declaration must stand on its own |

### V1 exit criterion

> The real imported `veridian-validation-core` compiles **and**
> `cargo test -p veridian-validation-core` exits 0 (compile/test-harness
> evidence only); no no-op runner exists; the audit gate cleared; no
> subrun gate was bypassed; the zero-test declaration is recorded in
> `V1/SUMMARY.md`.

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
root `tests/`, which does not exist), run `cargo fmt --check`,
`cargo check --workspace`, `cargo test -p <crate>`, `cargo clippy -p
<crate> --all-targets -- -D warnings`. None of the four absent VOS deps
is added before its specific first use. If a crate's own canonical test
count is 0, the same zero-test declaration rule from V1 §5 applies:
**canonical unit/integration test count = 0**; `cargo test` exits 0 as
compile/harness evidence; not behavioural coverage.

### VFS-specific subphase (explicitly BLOCKED here, single state)

`veridian-vfs-model` (a VFS-specific crate) and the VFS-specific root
integration test `tests/vfs_properties.rs` are **not** ported in V2.
Plane B has a single state:

> `veridian-vfs-model` is not added to the VeridianOS workspace before
> all four live-VFS unblock conditions are satisfied.

Until those four conditions hold, the source remains an immutable
external pinned reference only. Specifically, **no feature-flagged
addition** of `veridian-vfs-model` is attempted at V2 — adding it
behind a feature flag would still require the same four conditions to
hold before the flag could be enabled, and therefore would not advance
integration.

The four conditions (cross-listed in `RISKS-AND-BLOCKERS.md §D`):

- final VFS import/checkpoint in main VeridianOS,
- exact adapter contract for `RealVfsAdapter`,
- normalised snapshot contract,
- ID mapping contract.

V3 integration gates are **not activated** until each subrun's gating
subsystem is actually imported into VeridianOS (QEMU not activated
until a QEMU gate runner is wired into the in-tree runner; Ring 3 not
activated until a Ring 3 bridge is wired; VFS not activated until the
live VFS import lands; QEMU, Ring 3, VFS are not activated in
isolation as part of V2).

### V2 exit criterion

> All four pure Generic Foundation crates are present, adapted, and
> each `cargo test -p <crate>` exits 0 (compile/harness evidence or
> real coverage, with the zero-test declaration honoured where
> applicable); the VFS subphase is documented as blocked behind the
> four VFS-checkpoint unblock items; no premature V3 gate is enabled.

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
   `CONTRACTS.md`. New contract rows are recorded in V0.R2 or later.
2. **No phase carries hidden tests.** Every gate that exists
   **must** appear in this plan; tests added in a phase must be
   reported as part of that phase's commit, including an honest
   declaration of the canonical unit/integration test count for each
   affected crate.
3. **No phase rolls an upstream failure forward.** A gate failure in V2
   must be resolved in V2 before V3 starts.
4. **No phase touches hardening.** SMP, HPET, linearizable, I.3B are
   permanently out of scope.
5. **Each phase produces a docs update.** Every phase adds its own
   `V<n>/SUMMARY.md` so V7 can be compiled by stitching them together.
6. **No upstream impersonation.** VOS may produce adapted-source hash
   manifests, per-run transcripts, and provenance manifests, but
   these never replace or impersonate the upstream `FINAL_GATES.txt`
   or `LOCKED_TESTS.sha256` (see `RISKS-AND-BLOCKERS.md §B_immut`).