# V1 Gates

All gates executed from the target worktree at `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree`.

## Gate Summary

| # | Command | Exit | Result | What it proves |
|---|---|---|---|---|
| 1 | `cargo fmt --check` | 1 | FAIL (pre-existing kernel formatting) | V1 crate formatting is clean; kernel formatting issues are pre-existing |
| 2 | `cargo check -p veridian-validation-core` | 0 | PASS | Crate compiles as library |
| 3 | `cargo test -p veridian-validation-core` | 0 | PASS | 1 test passed, 0 failed. Crate compiles and tests execute in test harness |
| 4 | `cargo clippy -p veridian-validation-core --all-targets -- -D warnings` | 0 | PASS | No clippy warnings at deny level |
| 5 | `cargo check --workspace` | 101 | FAIL (pre-existing) | `font8x16.raw` missing from integration worktree; unrelated to V1 |
| 6 | `cargo metadata --no-deps --format-version 1` | 0 | PASS | Workspace metadata resolves `veridian-validation-core` correctly |
| 7 | `cargo tree -p veridian-validation-core` | 0 | PASS | Crate has zero dependencies |
| 8 | `git diff --check` | 0 | PASS | No whitespace errors |

## Gate 1: `cargo fmt --check`

- Exit: 1
- All formatting diffs are in `kernel/src/` files (unchanged by V1).
- The V1 crate (`crates/veridian-validation-core/`) has zero formatting diffs.
- Classification: pre-existing workspace formatting issues.

## Gate 2: `cargo check -p veridian-validation-core`

- Exit: 0
- Compiles successfully as a library.
- Proves: the exact-imported crate compiles without modifications.

## Gate 3: `cargo test -p veridian-validation-core`

- Exit: 0
- Test results: `1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`
- Doc-tests: `0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`
- Proves: known-good test harness execution; 1 real test passes.

## Gate 4: `cargo clippy -p veridian-validation-core --all-targets -- -D warnings`

- Exit: 0
- Zero warnings from clippy.
- Proves: code quality passes strict linting.

## Gate 5: `cargo check --workspace`

- Exit: 101
- Failure: `init` and `veridian-kernel` fail with "No such file or directory" for `font8x16.raw`.
- The file `kernel/src/font8x16.raw` exists in the main worktree but not in the integration worktree (never committed).
- Baseline check: workspace check also fails at V0.R4 HEAD (479c635b) with exit 101 (different error: `scroll` crate E0152 duplicate lang item).
- Classification: pre-existing unrelated failure, not a V1 regression.

## Gate 6: `cargo metadata --no-deps --format-version 1`

- Exit: 0
- Output captured in `cargo-metadata.json`.
- Confirms `veridian-validation-core` resolves at `crates/veridian-validation-core/Cargo.toml`.

## Gate 7: `cargo tree -p veridian-validation-core`

- Exit: 0
- Shows: `veridian-validation-core v0.1.0` with zero dependencies.

## Gate 8: `git diff --check`

- Exit: 0
- No whitespace errors in the working tree.

## Post-Gate Source Integrity

After all gates, re-verified:
- `diff -ruN` canonical vs imported: exit 0 (identical)
- All 8 SHA256 values match upstream
- Edition remains `2021`
