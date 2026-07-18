# V2A.R3 Provenance

## V2A Commit Chain

| Role | Commit | Description |
|---|---|---|
| V2A-A | `f498a96c158138bf54c8780375b3fa5bdca74d9f` | feat(validation): import canonical state machine |
| V2A-B | `a6e5d8676eba7fd659cc58fdca2d57614c8b5dbf` | docs(validation): record V2A state-machine evidence |
| V2A-C | `6a9ab14b3769f13962c88987266179c867380737` | docs(validation): close V2A raw evidence and clean-room |
| V2A-D | `9044c5a2e9e81cad98a5761b33f7f68dc6c6d2ef` | docs(validation): close V2A deterministic comparison |
| V2A-E | (this commit, hash external) | docs(validation): commit V2A clean-room evidence |

## R3 Clean-Room

| Item | Value |
|---|---|
| Path | `/mnt/c/Users/leo1l/veridian-validation-v2a-r3-clean-room` |
| Commit | `9044c5a2e9e81cad98a5761b33f7f68dc6c6d2ef` (V2A-D) |
| Target dir | `/mnt/c/Users/leo1l/veridian-validation-v2a-r3-target-clean-room` (empty) |

## Canonical Source

| Item | Value |
|---|---|
| Commit | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate | `crates/veridian-state-machine` |

## Source File Identities (byte-exact from e2cf830)

| File | Git blob ID |
|---|---|
| `Cargo.toml` | `41afa4d9` |
| `src/generator.rs` | `f4a159ff` |
| `src/lib.rs` | `bb77c6a4` (BOM `ef bb bf`) |
| `src/model.rs` | `eab94175` |
| `src/runner.rs` | `2afc0019` |

All 8 validation-core blobs and all 5 state-machine blobs match `e2cf830`.
SHA-256 values committed in `r3-clean-room-*-sha256.txt`.
