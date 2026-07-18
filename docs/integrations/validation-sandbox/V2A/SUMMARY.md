# V2A.R2 Summary

## V2A Functional State

| Item | Value |
|---|---|
| Canonical source | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Import commit | V2A-A = `f498a96c158138bf54c8780375b3fa5bdca74d9f` |
| Evidence commit | V2A-B = `a6e5d8676eba7fd659cc58fdca2d57614c8b5dbf` |
| Evidence closure (R1) | V2A-C = `6a9ab14b3769f13962c88987266179c867380737` |
| Deterministic closure (R2) | V2A-D = (this commit, hash external) |
| Crate | `veridian-state-machine` |
| Edition | 2021 |
| no_std | yes |
| unsafe policy | `forbid(unsafe_code)` |
| Source files | 5 (all byte-exact from e2cf830) |
| BOM | `ef bb bf` on `src/lib.rs` — preserved |
| Canonical test count | 1 (`tests::test_runner`, 3 assertions) |
| Executed test count | 1 |
| cargo test exit | 0 |
| Behavioural coverage | Minimal, not comprehensive |

## Targeted Gates (neutral directory, all PASS)

| Gate | Exit | Result |
|---|---|---|
| `cargo fmt --check` | 0 | PASS |
| `cargo check` | 0 | PASS |
| `cargo test` | 0 | PASS (1 test) |
| `cargo clippy --all-targets -- -D warnings` | 0 | PASS |
| `cargo metadata` | 0 | PASS |
| `cargo tree` | 0 | PASS |

## Global Gates (Deterministic R2 Comparison)

| Gate | Baseline exit | Candidate exit | Candidate-only errors |
|---|---|---|---|
| `cargo fmt --check` | 1 | 1 | — (normalized identical) |
| `cargo check --workspace --keep-going -j1` | 101 | 101 | **0** |

All global failures are pre-existing and unchanged from V1F (ebda265d).

## Clean-Room (V2A-C `6a9ab14b`)

All targeted gates PASS. Source integrity verified (diff exit 0 vs e2cf830). BOM preserved. No tracked files changed.

## Evidence

46 log files tracked, 45 hash entries in LOG_HASHES.sha256, all relative paths, all verify. Diagnostic sets committed in JSON and text formats. R2 deterministic comparison supersedes R1.
