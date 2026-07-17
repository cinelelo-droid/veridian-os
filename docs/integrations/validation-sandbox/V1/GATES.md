# V1.R2 Gates

All gates executed from V1.R2 fresh worktrees with raw capture.
Targeted gates from a neutral directory.

## Targeted Gate Summary (neutral directory, V1.R2 candidate)

| # | Command | Exit | Raw log |
|---|---|---|---|
| T1 | `cargo fmt --manifest-path ... -p veridian-validation-core -- --check` | 0 | `logs/candidate-targeted-fmt.raw.log` |
| T2 | `cargo check --manifest-path ... -p veridian-validation-core` | 0 | `logs/candidate-targeted-check.raw.log` |
| T3 | `cargo test --manifest-path ... -p veridian-validation-core` | 0 | `logs/candidate-targeted-test.raw.log` |
| T4 | `cargo clippy --manifest-path ... -p veridian-validation-core --all-targets -- -D warnings` | 0 | `logs/candidate-targeted-clippy.raw.log` |

## Test Results (from raw log)

1 test passed, 0 failed, 0 ignored, 0 filtered out. 0 doctests.

## Workspace Gate Summary (V1.R2 candidate worktree)

| # | Command | Exit | Raw log | Classification |
|---|---|---|---|---|
| W1 | `cargo fmt --check` | 1 | `logs/candidate-fmt.raw.log` | Pre-existing |
| W2 | `cargo check --workspace` | 101 | `logs/candidate-workspace-check.raw.log` | Pre-existing (E0152 scroll) |
| W3 | `cargo metadata --no-deps --format-version 1` | 0 | `logs/candidate-metadata.raw.log` | PASS |
| W4 | `cargo tree -p veridian-validation-core` | 0 | `logs/candidate-tree.raw.log` | PASS |
| W5 | `git diff --check` | 0 | `logs/candidate-diff-check.raw.log` | PASS |
| W6 | `git status --short` | 0 | `logs/candidate-status.raw.log` | Clean |

## Controlled Baseline Comparison

| Gate | Baseline exit | Candidate exit | Primary error | Normalized fmt identical? |
|---|---|---|---|---|
| `cargo fmt --check` | 1 | 1 | — | ✓ |
| `cargo check --workspace` | 101 | 101 | E0152 scroll | Error text identical; Compiling order nondeterministic |

Raw logs, exit files, normalized logs, and `LOG_HASHES.sha256` committed
under `docs/integrations/validation-sandbox/V1/logs/`.

## Post-Gate Source Integrity

- `diff -ruN` canonical vs imported: exit 0
- All 8 blob IDs match upstream
- Edition `2021`
- `.cargo/config.toml` blob `cc81971` (V0.R4)
