# V2A.R3 Clean-Room Evidence

## Fresh Worktree

| Item | Value |
|---|---|
| Path | `/mnt/c/Users/leo1l/veridian-validation-v2a-r3-clean-room` |
| Commit | `9044c5a2e9e81cad98a5761b33f7f68dc6c6d2ef` (V2A-D) |
| Target dir | `/mnt/c/Users/leo1l/veridian-validation-v2a-r3-target-clean-room` (empty) |
| rustc | 1.98.0-nightly (c397dae80 2026-07-02) |
| cargo | 1.98.0-nightly (a335d47ff 2026-06-26) |
| host | x86_64-unknown-linux-gnu |

## Targeted Gates (neutral directory)

| Gate | Command | Raw log | Exit file | Exit | Classification |
|---|---|---|---|---|---|
| fmt | `cargo fmt -p veridian-state-machine -- --check` | `logs/r3-clean-room-targeted-fmt.raw.log` | `logs/r3-clean-room-targeted-fmt.exit` | 0 | PASS |
| check | `cargo check -p veridian-state-machine` | `logs/r3-clean-room-targeted-check.raw.log` | `logs/r3-clean-room-targeted-check.exit` | 0 | PASS |
| test | `cargo test -p veridian-state-machine` | `logs/r3-clean-room-targeted-test.raw.log` | `logs/r3-clean-room-targeted-test.exit` | 0 | PASS (1 test) |
| clippy | `cargo clippy -p veridian-state-machine --all-targets -- -D warnings` | `logs/r3-clean-room-targeted-clippy.raw.log` | `logs/r3-clean-room-targeted-clippy.exit` | 0 | PASS |
| metadata | `cargo metadata --no-deps --format-version 1` | `logs/r3-clean-room-metadata.raw.log` | `logs/r3-clean-room-metadata.exit` | 0 | PASS |
| tree | `cargo tree -p veridian-state-machine` | `logs/r3-clean-room-tree.raw.log` | `logs/r3-clean-room-tree.exit` | 0 | PASS |

## Global Gates (inside clean-room)

| Gate | Exit | Classification |
|---|---|---|
| `cargo fmt --check` | 1 | Pre-existing FAIL (kernel formatting) |
| `cargo check --workspace --keep-going -j1` | 101 | Pre-existing FAIL (matches R2 diagnostic set) |

## Repository Integrity

| Gate | Exit | Classification |
|---|---|---|
| `git diff --check` | 0 | PASS |
| `git status --short` | 0 | Clean |

## Source Integrity

| Check | Exit | Result |
|---|---|---|
| `diff validation-core vs e2cf830` | 0 | Byte-identical |
| `diff state-machine vs e2cf830` | 0 | Byte-identical |
| 8 validation-core blob IDs | — | All match e2cf830 |
| 5 state-machine blob IDs | — | All match e2cf830 |
| BOM on `src/lib.rs` | — | `ef bb bf` preserved |
| Edition | — | `2021` |

All clean-room evidence files are tracked under `V2A/logs/` with prefix `r3-clean-room-`. Raw logs and exit files committed for all gates. SHA-256 hashes in LOG_HASHES.sha256.
