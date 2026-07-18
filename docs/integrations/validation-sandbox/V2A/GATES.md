# V2A.R1 Gates

## V2A.R1 Evidence Round

V2A.R1 closes evidence for the V2A functional import (`veridian-state-machine` from `e2cf830`). No functional change. Only V2A docs and logs may change.

## Targeted Gates (neutral directory, V2A-B commit `a6e5d867`)

| Gate | Exit | Result |
|---|---|---|
| `cargo fmt --check -p veridian-state-machine` | 0 | PASS |
| `cargo check -p veridian-state-machine` | 0 | PASS |
| `cargo test -p veridian-state-machine` | 0 | PASS (1 test) |
| `cargo clippy --all-targets -- -D warnings -p veridian-state-machine` | 0 | PASS |
| `cargo metadata --no-deps --format-version 1` | 0 | PASS |
| `cargo tree -p veridian-state-machine` | 0 | PASS |

## Global Baseline Comparison

| Gate | Baseline (V1F `ebda265d`) | Candidate (V2A-B `a6e5d867`) | Classification |
|---|---|---|---|
| `cargo fmt --check` | exit 1 | exit 1 | Pre-existing (identical normalized) |
| `cargo check --workspace` | exit 101 | exit 101 | Pre-existing (candidate: E0152 scroll) |

## Candidate Integrity

| Gate | Exit | Result |
|---|---|---|
| `git diff --check` | 0 | PASS |
| `git status --short` | 0 | Clean |

## Clean-Room (V2A-B `a6e5d867`)

| Gate | Exit | Result |
|---|---|---|
| `cargo fmt --check -p veridian-state-machine` | 0 | PASS |
| `cargo check -p veridian-state-machine` | 0 | PASS |
| `cargo test -p veridian-state-machine` | 0 | PASS |
| `cargo clippy --all-targets -- -D warnings -p veridian-state-machine` | 0 | PASS |
| `git diff --check` | 0 | PASS |

## Data Integrity

| Check | Result |
|---|---|
| `veridian-validation-core` diff vs `e2cf830` | exit 0 |
| `veridian-state-machine` diff vs `e2cf830` | exit 0 |
| BOM on `src/lib.rs` | Preserved |
| `.cargo/config.toml` delta vs V0.R4 | empty |
| `LOG_HASHES.sha256` verify | All 29 files OK |

Global gates remain FAIL with pre-existing kernel formatting (fmt exit 1) and E0152 scroll (workspace check exit 101). Targeted gates all PASS. No new regression introduced.
