# V1.R1 Gates

All targeted gates executed from a **neutral directory** (outside the
repository tree) to avoid the repository-local `build-std` configuration.
All workspace-level gates executed from within the worktree.

## Targeted Gate Summary (neutral directory)

| # | Command | Exit | Result |
|---|---|---|---|
| T1 | `cargo fmt --manifest-path $WT/Cargo.toml -p veridian-validation-core -- --check` | 0 | PASS |
| T2 | `cargo check --manifest-path $WT/Cargo.toml -p veridian-validation-core` | 0 | PASS |
| T3 | `cargo test --manifest-path $WT/Cargo.toml -p veridian-validation-core` | 0 | PASS (1 test) |
| T4 | `cargo clippy --manifest-path $WT/Cargo.toml -p veridian-validation-core --all-targets -- -D warnings` | 0 | PASS |

## Test Results

```
running 1 test
test tests::test_core_abstractions ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Doc-tests veridian_validation_core
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Canonical test count = **1** (not 0 as V0 planning assumed).
The canonical source at `e2cf830` contains one real test in
`src/lib.rs` (`test_core_abstractions`, 3 substantive assertions).

## Workspace Gate Summary (within worktree)

| # | Command | Exit | Result | Classification |
|---|---|---|---|---|
| W1 | `cargo fmt --check` | 1 | FAIL | Pre-existing kernel formatting |
| W2 | `cargo check --workspace` | 101 | FAIL | Pre-existing (E0152 in `scroll` crate) |
| W3 | `cargo metadata --no-deps --format-version 1` | 0 | PASS | |
| W4 | `cargo tree -p veridian-validation-core` | 0 | PASS | Zero dependencies |
| W5 | `git diff --check` | 0 | PASS | No whitespace errors |

## Controlled Baseline Comparison

Two fresh disposable worktrees were created:
- Baseline: V0.R4 @ `479c635beb440632be585aa197e2301365812575`
- Candidate: V1C @ `4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368`

| Gate | Baseline exit | Candidate exit | Signatures |
|---|---|---|---|
| `cargo fmt --check` | 1 | 1 | Identical (423 lines each) |
| `cargo check --workspace` | 101 | 101 | Identical (`E0152` duplicate lang item in `scroll` crate) |

Both workspace failures are **pre-existing and unchanged**. No new
regression was introduced by V1.

Normalized workspace-check logs (worktree paths replaced with `<WT>`)
have identical SHA256 hashes.

## Post-Gate Source Integrity

After all gates, re-verified:
- `diff -ruN` canonical vs imported: exit 0 (identical)
- All 8 blob IDs match upstream
- Edition remains `2021`
- `.cargo/config.toml` blob ID = `cc81971` (matches V0.R4)
