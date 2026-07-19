# V2B Gates

## Primary Targeted Gates (V2B-A, neutral directory)

| Gate | Command | Exit | Classification |
|---|---|---|---|
| fmt | `cargo fmt -p veridian-fault-injection -- --check` | 0 | PASS |
| check | `cargo check -p veridian-fault-injection` | 0 | PASS |
| test | `cargo test -p veridian-fault-injection` | 0 | PASS |
| clippy | `cargo clippy -p veridian-fault-injection --all-targets -- -D warnings` | 0 | PASS |
| metadata | `cargo metadata --no-deps --format-version 1` | 0 | PASS |
| tree | `cargo tree -p veridian-fault-injection` | 0 | PASS |
| diff-check | `git diff --check` | 0 | PASS |
| status | `git status --short` | 0 | PASS (clean) |

## Test Truth

| Metric | Value |
|---|---|
| Test executed | `tests::test_fault_controller` |
| Passed | 1 |
| Failed | 0 |
| Ignored | 0 |
| Doctests | 0 |

## Deterministic Global Comparison

| Gate | Baseline (bed212b) | Candidate (V2B-A) | Classification |
|---|---|---|---|
| `cargo fmt --check` | exit 1 | exit 1 | Pre-existing identical (normalized SHA256 match) |
| `cargo check --workspace --keep-going -j1` | exit 101 | exit 101 | Pre-existing (7 occurrences, 6 unique, matching) |

## Diagnostic Set

| Metric | Baseline | Candidate |
|---|---|---|
| Occurrences | 7 | 7 |
| Unique records | 6 | 6 |
| Intersection | 6 | 6 |
| Candidate-only | 0 | — |
| Baseline-only | 0 | — |

**Candidate-only compile errors: 0** ✓
