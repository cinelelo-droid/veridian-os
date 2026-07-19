# V2B Clean-Room

## Environment

| Field | Value |
|---|---|
| Worktree | `/mnt/c/Users/leo1l/veridian-validation-v2b-clean-room` |
| Commit | `b2028ec11e5ae876e20c026e2702c533b28efc8d` (V2B-B) |
| Target dir | `/mnt/c/Users/leo1l/veridian-validation-v2b-target-clean-room` |
| Toolchain | rustc 1.98.0-nightly (c397dae80 2026-07-02) |
| Host | x86_64-unknown-linux-gnu |

## Targeted Gates (neutral directory)

| Gate | Command | Exit | Classification |
|---|---|---|---|
| fmt | `cargo fmt -p veridian-fault-injection -- --check` | 0 | PASS |
| check | `cargo check -p veridian-fault-injection` | 0 | PASS |
| test | `cargo test -p veridian-fault-injection` | 0 | PASS (1 test) |
| clippy | `cargo clippy -p veridian-fault-injection --all-targets -- -D warnings` | 0 | PASS |
| metadata | `cargo metadata --no-deps --format-version 1` | 0 | PASS |
| tree | `cargo tree -p veridian-fault-injection` | 0 | PASS |

## Global Gates (from clean-room)

| Gate | Exit | Classification |
|---|---|---|
| `cargo fmt --check` | 1 | Pre-existing FAIL |
| `cargo check --workspace --keep-going -j1` | 101 | Pre-existing FAIL (matches primary diagnostic set) |

## Repository Integrity

| Gate | Exit | Classification |
|---|---|---|
| `git diff --check` | 0 | PASS |
| `git status --short` | 0 | Clean |

## Source Integrity

| Check | Exit | Result |
|---|---|---|
| diff validation-core vs `e2cf830` | 0 | Byte-identical ✓ |
| diff state-machine vs `e2cf830` | 0 | Byte-identical ✓ |
| diff fault-injection vs `e2cf830` | 0 | Byte-identical ✓ |
| Blob `Cargo.toml` | — | `11e2acf...` ✓ |
| Blob `src/lib.rs` | — | `cedd7b4d...` ✓ |
| BOM | — | `ef bb bf` ✓ |
| SHA256 both files | — | Match canonical ✓ |
| Edition | — | 2021 ✓ |

## Evidence Files

All clean-room evidence files committed under `V2B/logs/` with prefix `clean-room-*`. LOG_HASHES.sha256 provides SHA256 verification for all 68 tracked log files.
