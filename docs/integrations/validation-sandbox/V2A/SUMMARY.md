# V2A.R3 Summary

## V2A Functional State

| Item | Value |
|---|---|
| Canonical source | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Import commit | V2A-A = `f498a96c158138bf54c8780375b3fa5bdca74d9f` |
| Evidence commit | V2A-B = `a6e5d8676eba7fd659cc58fdca2d57614c8b5dbf` |
| Evidence closure (R1) | V2A-C = `6a9ab14b3769f13962c88987266179c867380737` |
| Deterministic closure (R2) | V2A-D = `9044c5a2e9e81cad98a5761b33f7f68dc6c6d2ef` |
| Clean-room evidence (R3) | V2A-E = (this commit, hash external) |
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

## Clean-Room Gates (R3, V2A-D `9044c5a`)

All targeted gates PASS: fmt=0, check=0, test=0 (1 test), clippy=0, metadata=0, tree=0.
Global gates: fmt=1 (pre-existing), workspace check=101 (pre-existing, matches R2 diagnostic set).
Source integrity: both crates byte-identical to `e2cf830`, all blob IDs match, BOM preserved, edition 2021.

## R2 Diagnostic Truth (Authoritative)

7 diagnostic occurrences per log (baseline and candidate).
6 unique diagnostic records in each set.
Baseline unique set equals candidate unique set.
Candidate-only unique records: 0.

## Evidence

88 LOG_HASHES entries, 43 R3 clean-room files tracked. All raw logs, exit files, blob IDs, SHA-256 values, BOM, and edition proofs committed.
