# V2A.R2 Provenance

## V2A Commit Chain

| Role | Commit | Description |
|---|---|---|
| V2A-A | `f498a96c158138bf54c8780375b3fa5bdca74d9f` | feat(validation): import canonical state machine |
| V2A-B | `a6e5d8676eba7fd659cc58fdca2d57614c8b5dbf` | docs(validation): record V2A state-machine evidence |
| V2A-C | `6a9ab14b3769f13962c88987266179c867380737` | docs(validation): close V2A raw evidence and clean-room |
| V2A-D | (this commit, hash external) | docs(validation): close V2A deterministic comparison |

## Canonical Source

| Item | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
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

All 5 blobs match `e2cf830`. All 8 validation-core blobs match `e2cf830`.

## Toolchain

| Item | Value |
|---|---|
| rustc | 1.98.0-nightly (c397dae80 2026-07-02) |
| cargo | 1.98.0-nightly (a335d47ff 2026-06-26) |
| host | x86_64-unknown-linux-gnu |

## V1 Prerequisites (verified)

- `.cargo/config.toml` delta vs V0.R4: empty
- `veridian-validation-core` diff vs `e2cf830`: exit 0
- V1 cumulative SHA256: `c112c895...`
- V0 cumulative SHA256: `90d8b4fe...`
- FINAL_GATES: `339759c0...` (422 lines, 15603 bytes)
