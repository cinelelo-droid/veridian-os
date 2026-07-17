# Plan V0–V7 — V0.R4

> V0.R4 reconciliation on top of V0.R3 commit
> `43e55ed1e47502ca47fbc44735d18e9100636866` (which sits on top of
> V0.R2 `d72e6deb`, V0.R1 `0127c9df`, V0 `e14bff2f`, master
> `c63927e9c89fafd6459b513454129693ce4eff02`).
>
> V0.R4 corrects the Generic Foundation description, tightens the
> V2 exact-import language, and ensures consistent six-root-test
> wording.

---

## Locked rules in force

- Do NOT copy crates / scripts / runners / fixtures / tests as a single batch.
- Do NOT modify `Cargo.toml`, `Cargo.lock`, `.cargo/`, `.github/`, `src/`,
  `crates/`, `kernel/`, `bootloader/`, `tools/`, `scripts/`, `tests/`, or
  HM hardening docs outside `docs/integrations/validation-sandbox/V0/`.
- Do NOT run mutation campaigns before V4.
- The upstream `FINAL_GATES.txt` and `LOCKED_TESTS.sha256` at `e2cf830`
  remain immutable provenance references.
- Any VFS-coupled root test (per `RISKS-AND-BLOCKERS.md §B_root_test`)
  cannot be `integrate`d in V1/V2. SHA locking is orthogonal.

---

## V0 — Baseline & inventory (committed at `e14bff2f`)

Status: ✅ committed. V0.R1 (commit `0127c9d`), V0.R2 (`d72e6de`),
V0.R3 (`43e55ed1`), and V0.R4 (this commit) are reconciliation steps.
V1 NOT started.

---

## V1 — Authentic minimum slice (NO empty artefacts, NO zero-test masking)

> The V1 implementation is described as a **real, compiling,
> test-running** integration of `veridian-validation-core` into
> VeridianOS. V1 imports the crate byte-exact from `e2cf830`.
> **V1.R1 source audit fact:** the canonical crate at `e2cf830`
> contains **1 real unit test** (`test_core_abstractions` in
> `src/lib.rs`, 3 substantive assertions), not 0 as V0 planning
> assumed. This test exercises all public abstractions and verifies
> real invariant behaviour. `cargo test` exits 0 with 1 test
> passed. Behavioural coverage is minimal, not comprehensive.
>
> V0.R4 stated `canonical unit/integration test count = 0`; this
> was corrected by the V1 source audit.

### V1 edition policy (V0.R4 — carried from V0.R3, unchanged)

```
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

Mixed Cargo editions are allowed. Same default applies to V2.

### V1 steps (with provenance)

1. **Source audit gate.**
2. **Pre-copy provenance capture (§8 below).**
3. **Adaptation.** Carry the source tree byte-for-byte.
4. **Post-copy exact-equality gate (§8 below).**
5. **Workspace register.**
6. **Six mandatory subruns (§8.4 below).**
7. **Test count declaration (V1.R1 corrected).** Record in `V1/SUMMARY.md`:
   > canonical test count = 1; executed test count = 1;
   > `cargo test` exit = 0; 1 test passed; 3 assertions;
   > behavioural coverage = minimal.
   >
   > V0 planning assumed 0 tests; V1 source audit discovered 1 real test.
8. **Stop conditions.** Stop if any gate fails.

### V1 exit criterion

> `veridian-validation-core` compiles **and** `cargo test -p
> veridian-validation-core` exits 0 with **1 real test passed**
> (not 0 as V0 assumed); pre/post-copy hash equality verified;
> no source-byte mutation; no edition bump in the bringup commit;
> no no-op runner; the test count is recorded in `V1/SUMMARY.md`.
>
> V1.R1 source audit correction: canonical test count = 1 (not 0).

---

## §8 — V1 source provenance procedure (from V0.R3, preserved)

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

### 8.2 Copy

Carry upstream bytes unchanged.

### 8.3 After copy (in the VOS integration worktree)

```bash
sha256sum \
  crates/veridian-validation-core/Cargo.toml \
  crates/veridian-validation-core/src/lib.rs
```

Require exact equality before editing the root workspace manifest.

### 8.4 Six mandatory V1 subruns

```bash
cargo fmt --check
cargo check  -p veridian-validation-core
cargo test   -p veridian-validation-core
cargo clippy -p veridian-validation-core --all-targets -- -D warnings
cargo check  --workspace
git   diff   --check
```

### 8.5 Mandatory reporting in `V1/SUMMARY.md` (V1.R1 corrected)

```text
canonical test count      = 1
executed test count       = 1
cargo test exit           = 0
1 test passed; 3 assertions
behavioural coverage      = minimal

V0 planning assumed 0 tests; V1 source audit discovered 1 real test.
```

---

## V2 — Three remaining Generic Foundation crates: one per commit

V2's only job is to bring the **three remaining Generic Foundation
crates** into the VeridianOS workspace, **one per commit**, each
subject to the V1 audit gate AND the V1 provenance procedure in §8.
The four crates together are three `no_std` crates and one `std`
trace crate:

- `veridian-validation-core` — `no_std` (already imported in V1)
- `veridian-state-machine` — `no_std`
- `veridian-fault-injection` — `no_std`
- `veridian-trace` — `std` (`serde`, `serde_json`)

### V2 exact-import rule (V1.R2 corrected)

For each of the three V2 crates (state-machine, fault-injection, trace):

1. copy the canonical source bytes unchanged from `e2cf830`
2. preserve `edition = 2021`
3. **V2 source audit determines the canonical test count independently
   for each crate before copy.** The exact discovered count must be
   recorded and preserved.
   - If count = 0: `cargo test` exit 0 is compile/harness evidence only.
   - If count > 0: record the test names, assertions/coverage limits and
     real execution count.
4. run `cargo test -p <crate>` and record the real executed count
5. classify `cargo test` exit 0 as:
   - compile/harness evidence only, when canonical test count = 0
   - behavioural evidence, when canonical test count > 0
6. record `behavioural coverage` as `none` (0 tests) or the real count with test names

Each V2 crate requires a **separate exact-import commit**. Any new
test requires a later adaptation commit, a named contract row,
substantive assertions, updated test counts, and no empty/fake tests.

**V1.R2 correction:** V0.R4 assumed canonical test count = 0 for all
V2 crates. V1 source audit discovered `veridian-validation-core` has
1 real test (not 0). V2 crates must be individually audited — do not
assume zero tests.

For `veridian-trace`: preserve its canonical `Cargo.toml` dependency
declarations on exact import; allow `Cargo.lock` to update through
Cargo; do **not** rewrite `serde`/`serde_json` as root workspace
dependencies unless the canonical manifest itself uses workspace
dependencies or a later justified adaptation explicitly does so.

### VFS-specific subphase (blocked until Plane B unblocks)

All six root integration tests (`tests/adversarial.rs`,
`tests/determinism.rs`, `tests/fault_rollback.rs`, `tests/replay.rs`,
`tests/shrinking.rs`, `tests/vfs_properties.rs`) have a direct
`veridian_vfs_model::…` import at top-level. They remain `reference`
(5) or `blocked` (1) until Plane B's four live-VFS unblock
conditions hold. No root test enters V2.

### V2 exit criterion

> All three remaining Generic Foundation crates are present, adapted
> as byte-exact imports (preserving edition = 2021, canonical test
> count = 0, `cargo test` exit 0 as compile/harness evidence only);
> the VFS subphase is documented as blocked behind the four
> VFS-checkpoint unblock items; no premature V3 gate is enabled.

---

## V3–V7 — Integration gates through final audit (placeholders)

(V3–V7 unchanged from V0.R3.)

---

## Cross-phase rules (V0.R4)

1. **No source mutation without a contract row.**
2. **No phase carries hidden tests.** Every gate appears in this plan.
3. **No phase rolls an upstream failure forward.**
4. **No phase touches hardening.**
5. **Each phase produces a docs update (`V<n>/SUMMARY.md`).**
6. **No upstream impersonation.**
7. **No root test in `integrate` until Plane B unblocks.**
8. **Exact-import first, adaptation second.** Edition bump, `unsafe`
   change, or dependency introduction in a grafted crate requires a
   separate, explicitly justified adaptation commit.
9. **V2 exact-import rule (V1.R3).** Each V2 crate's initial commit copies
   canonical source bytes unchanged; canonical test count is
   source-audited (not assumed); `cargo test` exit 0 meaning depends
   on discovered count; any new test requires a later adaptation
   commit with a named contract.