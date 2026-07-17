# Plan V0–V7 — V0.R3

> V0.R3 reconciliation on top of V0.R2 commit
> `d72e6deb3385d1fb2443255f3d0eb234e2fd7409` (which sits on top of
> V0.R1 `0127c9df3d61235914b99dfadfaab4ec63f5d423`, V0
> `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`, master baseline
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R3 closes two plan-leaks:
> 1. The opening corrector-prose paragraph no longer carries the
>    phrase "crate shells" (replaced with a paraphrase);
> 2. A new **V1 provenance procedure** (§8 below) freezes the
>    exact-import-first policy: pre-copy `git hash-object` + `sha256sum`
>    of upstream files; post-copy exact-equality gate on the
>    workspace manifest; explicit list of allowed V1 paths; six
>    mandatory cargo/git subruns; recording of `canonical test count =
>    0`, `executed test count = 0`, `cargo test exit = 0`, and
>    `behavioural coverage = none`.

---

## Locked rules in force

- Do NOT copy crates / scripts / runners / fixtures / tests as a single batch.
- Do NOT modify `Cargo.toml`, `Cargo.lock`, `.cargo/`, `.github/`, `src/`,
  `crates/`, `kernel/`, `bootloader/`, `tools/`, `scripts/`, `tests/`, or
  HM hardening docs outside `docs/integrations/validation-sandbox/V0/`.
- Do NOT run mutation campaigns before V4.
- Do NOT start the next phase until the current phase's exit criterion passes
  on real workspace state, not on a synthetic placeholder.
- The upstream `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` at `e2cf830`
  remain immutable provenance references. VOS may produce separate
  VOS-side manifests and transcripts that never replace or impersonate
  the upstream artefacts.
- Any VFS-coupled root test (per `RISKS-AND-BLOCKERS.md §B_root_test`)
  cannot be `integrate`d in V1/V2 even when SHA-locked. SHA locking is
  orthogonal to VFS coupling.

---

## V0 — Baseline & inventory (committed at `e14bff2f`)

Status: ✅ committed; covered by `BASELINE.md`, `INVENTORY-SANDBOX.md`,
`INVENTORY-VERIDIANOS.md`, `DECISIONS-PER-COMPONENT.md`, `CONTRACTS.md`,
`COLLISIONS.md`, `ARCHITECTURE-TARGET.md`, `PLAN-V0-V7.md`,
`RISKS-AND-BLOCKERS.md`, `DECLARATION.md`.

V0.R1 (commit `0127c9d`), V0.R2 (`d72e6de`), and V0.R3 (this commit)
are reconciliation steps. V1 NOT started.

The opening paragraph of this file in earlier reconciliation commits
referred to a V0 *crude scaffold* artefact that V1 would have built.
That artefact category is removed; V1 is described below as a real,
compiling, test-running integration with explicit provenance, zero
honesty, and no shell placeholders.

---

## V1 — Authentic minimum slice (NO empty artefacts, NO zero-test masking)

> The V1 implementation is described as a **real, compiling,
> test-running** integration of `veridian-validation-core` into
> VeridianOS. `veridian-validation-core` is a pure types crate and
> ships with `canonical unit/integration test count = 0` by design;
> `cargo test` exits 0 as compile/test-harness evidence only, not
> behavioural coverage. See §8 below for the exact-import provenance
> procedure.

### What V1 integrates

- **`veridian-validation-core` ONLY** in V1.

### V1 edition policy (V0.R3 hard rule: exact-import first)

V1 preserves the upstream canonical edition on import. The edition
is **NOT** bumped to `2024` in the bringup commit.

```text
1. copy veridian-validation-core Cargo.toml and source bytes exactly from
   e2cf830;
2. preserve edition = 2021 for the initial import;
3. record upstream Git blob IDs and SHA-256 values;
4. add only crates/veridian-validation-core to the VOS workspace members;
5. allow Cargo.lock to change only if Cargo actually updates it;
6. do not alter source bytes;
7. an edition bump requires a separate, explicitly justified adaptation
   commit after the exact import gates pass.
```

Mixed Cargo editions are allowed (i.e. `crates/veridian-validation-core`
keeps `edition = "2021"`; the rest of the VOS workspace stays at
`edition = "2024"`). If an actual VOS repository policy mandates
`2024` for the imported crate, V1 must quote the exact policy path
and execute the change as a distinct commit. V1 does not assume such
a policy.

The same default (exact-import first, adaptation second) applies to
the other three Generic Foundation crates when they reach V2.

### V1 steps (with provenance)

1. **Source audit gate.** Before any cargo activity, complete the audit
   fields listed in `DECISIONS-PER-COMPONENT.md §1.1` for
   `veridian-validation-core`.
2. **Pre-copy provenance capture (§8 below).**
3. **Adaptation.** Carry the source tree into the VeridianOS `crates/`
   tree under a new `crates/veridian-validation-core/` subdirectory.
   Bytes are unchanged in V1.
4. **Post-copy exact-equality gate (§8 below).**
5. **Workspace register.** Edit the VOS root `Cargo.toml [workspace.members]`
   to add `crates/veridian-validation-core`. **Four absent VOS deps:**
   `serde`, `serde_json`, `clap`, `toml` — none of them are needed for
   `veridian-validation-core` (verbatim from sandbox `Cargo.toml`); do
   NOT add any of them in V1.
6. **Run real gates (six subruns, see §8 below).**
7. **Test count declaration (V0.R2 hard rule kept).** Record in
   `docs/integrations/validation-sandbox/V1/SUMMARY.md`:
   > canonical unit/integration test count = 0;
   > executed test count = 0;
   > cargo test exit = 0;
   > behavioural coverage = none.
8. **Stop conditions.** Stop V1 if the audit gate in step 1 fails; if
   the post-copy exact-equality gate fails; if any subrun of step 6
   fails; or if step 7 is not honoured. Failure must be reported in
   `RISKS-AND-BLOCKERS.md §F` before any V2 work.

### V1 allowed paths

```
Cargo.toml
Cargo.lock                       (only if generated by Cargo)
crates/veridian-validation-core/Cargo.toml
crates/veridian-validation-core/src/**
docs/integrations/validation-sandbox/V1/**
```

No other paths. V1 does not modify `kernel/`, `bootloader/`, `tools/`,
`scripts/`, VOS root `tests/`, or ring0 docs.

### Truth table at V1 end

| State | Allowed? |
|---|---|
| A new VOS-shipped `crates/veridian-validation-core/` directory exists with the exact byte-equal adapted source tree | yes |
| The VOS workspace compiles (`cargo check --workspace` exit 0) | yes |
| `cargo test -p veridian-validation-core` exits 0 (compile/harness evidence only) | yes |
| `docs/integrations/validation-sandbox/V1/SUMMARY.md` declares `canonical unit/integration test count = 0`, `executed test count = 0`, `cargo test exit = 0`, `behavioural coverage = none` | **required** |
| Any source byte in `crates/veridian-validation-core/**` modified at V1 import | **no** — bytes must be an exact copy until a separately justified adaptation commit lands |
| An edition bump in the bringup commit | **no** — edition stays `= 2021` until a separate, explicitly justified adaptation commit |
| Any of `crates/veridian-validation-core/src/lib.rs` containing only a comment | **no** — the file must contain the actual adapted source |
| Any runner script under `tools/` that prints a header and exits 0 | **no** — every runner must call real commands |
| Workspace crates whose only contents are placeholder comments | **no** |
| An adapter for VFS, IPC, or platform | **no — out of V1 scope** |

### V1 exit criterion

> The real imported `veridian-validation-core` compiles **and**
> `cargo test -p veridian-validation-core` exits 0 (compile/test-harness
> evidence only); pre-copy and post-copy hash equality verified; no
> source-byte mutation in the bringup commit; no edition bump in the
> bringup commit; no no-op runner exists; the audit gate cleared; no
> subrun gate was bypassed; the zero-test declaration is recorded in
> `V1/SUMMARY.md`.

---

## §8 — V1 source provenance procedure (NEW in V0.R3; hard rule)

### 8.1 Before copy (in the canonical source worktree)

```bash
git -C /mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative \
  hash-object \
  crates/veridian-validation-core/Cargo.toml \
  crates/veridian-validation-core/src/lib.rs

sha256sum \
  crates/veridian-validation-core/Cargo.toml \
  crates/veridian-validation-core/src/lib.rs
```

Record: `(git_blob_sha1, sha256(path))` for each of the two files.
Append the records to `docs/integrations/validation-sandbox/V1/SUMMARY.md`.

### 8.2 Copy

Carry the upstream bytes for `crates/veridian-validation-core/` into
the VOS integration worktree at `<repo>/crates/veridian-validation-core/`.
Bytes must be unchanged in V1.

### 8.3 After copy (in the VOS integration worktree)

```bash
sha256sum \
  crates/veridian-validation-core/Cargo.toml \
  crates/veridian-validation-core/src/lib.rs
```

**Require exact equality** with the upstream `sha256(path)` recorded
in §8.1 before the VOS root workspace manifest is edited. If equality
fails, abort V1 and report in `RISKS-AND-BLOCKERS.md §F`.

### 8.4 Six mandatory V1 subruns

```bash
cargo fmt --check
cargo check -p veridian-validation-core
cargo test  -p veridian-validation-core
cargo clippy -p veridian-validation-core --all-targets -- -D warnings
cargo check --workspace
git   diff --check
```

Each subrun must propagate its exit code to the phase summary. No
gate may be bypassed by a script that prints success without invoking
the actual command.

### 8.5 Mandatory reporting in `V1/SUMMARY.md`

```text
canonical test count      = 0
executed test count       = 0
cargo test exit           = 0
behavioural coverage      = none
```

Formally honest. If V1 later adds a real test, this block is
overridden by a V1.<subphase> document; the canonical count moves to the
real number.

---

## V2 — Generic Foundation: one component per commit

V2's only job is to bring the **other three** pure crates of the Generic
Foundation into the VeridianOS workspace, **one per commit**, each
subject to the V1 audit gate AND the V1 provenance procedure in §8.

### Sequence (locked here; reordered only by audit findings)

1. **`veridian-state-machine`** (no_std; depends on `veridian-validation-core`)
2. **`veridian-fault-injection`** (no_std; depends on `veridian-validation-core`)
3. **`veridian-trace`** (std; depends on `veridian-validation-core`, `serde` (derive), `serde_json`)

For each: apply the V1 audit gate (verbatim), add the workspace member
with **exact-bytes import first, edition bump second** (§8 above and
the edition policy), carry tests into that member's
`#[cfg(test)] mod tests`, run the six mandatory subruns from §8.4. None
of the four absent VOS deps is added before its specific first use.

### VFS-specific subphase (single state, kept from V0.R2)

`veridian-vfs-model` and `tests/vfs_properties.rs` are **not** ported in
V2. Plane B has a single state:

> `veridian-vfs-model` is not added to the VeridianOS workspace before
> all four live-VFS unblock conditions are satisfied.

The same single state applies to the **five other root integration
tests** (V0.R3 §B_root_test): each one of `tests/adversarial.rs`,
`tests/determinism.rs`, `tests/fault_rollback.rs`, `tests/replay.rs`,
`tests/shrinking.rs`, `tests/vfs_properties.rs` has a direct
`veridian_vfs_model::` import and therefore cannot be ported until
Plane B unblocks. SHA locking on three of them is orthogonal.

V3 integration gates are **not activated** until each subrun's gating
subsystem is actually imported into VeridianOS.

### V2 exit criterion

> All four pure Generic Foundation crates are present, adapted (bytes
> copied exactly then any future edition bump with explicit justification),
> and each `cargo test -p <crate>` exits 0 (compile/harness evidence
> or real coverage, with the zero-test declaration honoured where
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
   `CONTRACTS.md`. New contract rows are recorded in V0.R3 or later.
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
7. **No root test in `integrate` until Plane B unblocks.** All six
   root integration tests have direct `veridian_vfs_model::` imports;
   SHA locking is orthogonal. See `RISKS-AND-BLOCKERS.md §B_root_test`.
8. **Exact-import first, adaptation second.** Any edition bump,
   `unsafe` change, or dependency introduction in a grafted crate
   requires a separate, explicitly justified adaptation commit
   after the exact import gates pass.