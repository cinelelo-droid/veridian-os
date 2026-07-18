# V2A.R2 Gates

## R2 Deterministic Evidence Round

V2A.R2 provides deterministic baseline/candidate comparison using `--keep-going -j1` with separate empty `CARGO_TARGET_DIR`s. No functional change from V2A-C.

## Environment

| Item | Value |
|---|---|
| rustc | 1.98.0-nightly (c397dae80 2026-07-02) |
| cargo | 1.98.0-nightly (a335d47ff 2026-06-26) |
| host | x86_64-unknown-linux-gnu |

## Targeted Gates (neutral directory, V2A-C `6a9ab14b`)

| Gate | Exit | Result |
|---|---|---|
| `cargo fmt --check -p veridian-state-machine` | 0 | PASS |
| `cargo check -p veridian-state-machine` | 0 | PASS |
| `cargo test -p veridian-state-machine` | 0 | PASS (1 test) |
| `cargo clippy --all-targets -- -D warnings -p veridian-state-machine` | 0 | PASS |

## Deterministic Global Comparison (R2)

| Gate | Baseline exit | Candidate exit | Normalized fmt | Candidate-only errors |
|---|---|---|---|---|
| `cargo fmt --check` | 1 | 1 | IDENTICAL | — |
| `cargo check --workspace --keep-going -j1` | 101 | 101 | Different (compilation order) | **0** |

Diagnostic set comparison: 7 baseline, 7 candidate, 6 common, 0 baseline-only, **0 candidate-only**.

## Clean-Room (V2A-C `6a9ab14b`)

| Gate | Exit | Result |
|---|---|---|
| `cargo fmt --check -p veridian-state-machine` | 0 | PASS |
| `cargo check -p veridian-state-machine` | 0 | PASS |
| `cargo test -p veridian-state-machine` | 0 | PASS |
| `cargo clippy -D warnings -p veridian-state-machine` | 0 | PASS |
| `cargo metadata --no-deps` | 0 | PASS |
| `diff state-machine vs e2cf830` | 0 | PASS |
| `diff validation-core vs e2cf830` | 0 | PASS |
| BOM `ef bb bf` | — | Preserved |
| `git diff --check` | 0 | PASS |

## Data Integrity

| Check | Result |
|---|---|
| LOG_HASHES.sha256 entries | 45 |
| sha256sum -c | All OK |
| Absolute paths in LOG_HASHES | None |
| Tracked log files | 46 |

Global gates remain FAIL with pre-existing kernel formatting and E0152 scroll errors. No candidate-only compile errors detected.
