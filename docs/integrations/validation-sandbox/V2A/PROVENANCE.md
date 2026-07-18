# V2A.R1 Provenance

## V2A Commit Chain

| Role | Commit | Description |
|---|---|---|
| V2A-A | `f498a96c158138bf54c8780375b3fa5bdca74d9f` | feat(validation): import canonical state machine |
| V2A-B | `a6e5d8676eba7fd659cc58fdca2d57614c8b5dbf` | docs(validation): record V2A state-machine evidence |
| V2A-C | (this commit, hash external) | docs(validation): close V2A raw evidence and clean-room |

## Canonical Source

| Item | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
| Commit | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate | `crates/veridian-state-machine` |

## Source File Identities (byte-exact from e2cf830)

| File | Git blob ID | SHA256 |
|---|---|---|
| `Cargo.toml` | `41afa4d9062b41367c74d4e2ab18c167e716d583` | `8cd480a1aa4b1661938e434f6ddf0ab3735418075773360d042b5857654ff2ff` |
| `src/generator.rs` | `f4a159ff7b25af5098c075622539eecb4ccd6597` | `e2f294465f1badc8060d5592d9b209097a479511dcff4d78e0b30a7263eba7ff` |
| `src/lib.rs` | `bb77c6a4c650e104ee331fb1c3869b9f90c96517` | `0757cc9d81429d61c4b0bea7e2534f1f8bed2016b94b15d2a90c3eec18347698` |
| `src/model.rs` | `eab941752c8f53ac006b2e494c8608cf447100f2` | `9326b6339b34324bd754254cc3d184b049b609b16b816788a9b575d011811bed` |
| `src/runner.rs` | `2afc0019bd0dd2b19e4ef7c448560a4b2892f593` | `ce78e61db6c13644bc1a05ddcfa959f3515df417a565388a160380d1fca40673` |

`src/lib.rs` begins with UTF-8 BOM `ef bb bf` — preserved byte-exact.

## Upstream Provenance Artefacts

- `/mnt/c/Users/leo1l/validation-state-machine-upstream.sha256`
- `/mnt/c/Users/leo1l/validation-state-machine-upstream-path-blobs.txt`

## V1 Prerequisites (verified)

- V1 cumulative SHA256: `c112c89534ff79595b7cfbf86a56ad81aa382276e7ea669f0d313f69549634ff`
- V0 cumulative SHA256: `90d8b4fe1ac76d1a6ee7603060865475e45f90dc941de940273ea058fcc3adde`
- FINAL_GATES: `339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836` (422 lines, 15603 bytes)
- `.cargo/config.toml` delta vs V0.R4: empty
- `veridian-validation-core` diff vs `e2cf830`: exit 0
