# V1.R1 Provenance

## Canonical Source Identity

| Item | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/veridian-validation-sandbox` |
| Branch | `validation-v7.3r7-final` |
| Commit | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate path | `crates/veridian-validation-core` |
| Crate edition | `2021` |

## Upstream Provenance Artefacts

| Artefact | Path | SHA256 |
|---|---|---|
| SHA256 manifest | `/mnt/c/Users/leo1l/validation-core-upstream.sha256` | `2a60b901ed5d55a937ac707a614b4577918e52cfa3426047107a63eb80a04094` |
| Git blob list | `/mnt/c/Users/leo1l/validation-core-upstream.git-blobs` | `ff57aa6211aee1a0ad9a006f20db9ebcbe2f00adf028616ddc6d82c0924bd64c` |
| Path-to-blob map | `/mnt/c/Users/leo1l/validation-core-upstream-path-blobs.txt` | `dbeeba541af7839bf802ce0353d6bda6829084198807fb6c3ec95c942aa2742d` |

## Exact-Equality Result (reconfirmed post-V1C)

| Check | Result |
|---|---|
| `diff -ruN` canonical vs copied | exit 0 (identical) |
| SHA256 per file canonical vs copied | all 8 match |
| Git blob ID per file canonical vs copied | all 8 match |
| Edition preserved | `2021` |

## Copied Blob IDs (8 files, byte-exact)

| File | Git blob ID |
|---|---|
| `.gitignore` | `ea8c4bf7f35f6f77f75d92ad8ce8349f6e81ddba` |
| `Cargo.toml` | `9a24c1607819436879c751f1890725f08e6e67e2` |
| `src/id.rs` | `ef2e1ba2c4d30f5ef0a1a9e05cf9cd7a6d6574e5` |
| `src/invariant.rs` | `10b64b6e9a7124857f6d11b1f63a31ba3c1b6f94` |
| `src/lib.rs` | `15520dc15fcb4e6a937cad64e77c96c24cc590f8` |
| `src/report.rs` | `d60920525982e3f6b39d6a1fc9ee4df5eab6b175` |
| `src/system.rs` | `c607339c278d9ce4cb0e056d5988dd2bf8cb13c3` |
| `src/violation.rs` | `2e6d89aa98854ab88c87c8e9b5b1d198c858fd49` |

## Root Workspace Edit

The root `Cargo.toml` was modified to add `"crates/veridian-validation-core"` to the workspace `members` list (V1A).

## Cargo.lock

Cargo generated a new `Cargo.lock` entry for `veridian-validation-core v0.1.0` (V1A). No other lock entries changed. The lockfile was not hand-edited.

## .cargo/config.toml — V1C restoration

V1A introduced an unauthorized delta: `build-std` was scoped from global
`[unstable]` to `[target.x86_64-unknown-none]`. V1C
(`4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368`) restored the exact V0.R4
blob (`cc81971122b39d0e44dd8a8be0c94c81865952b9`).

The final cumulative V1 contains **no** `.cargo/config.toml` delta.

Host-side targeted gates are executed from a **neutral directory**
(outside the repository tree). This avoids the global `build-std`
conflict without modifying any tracked repository file.

# V1.R3 Provenance

## V1 Commits

| Commit | Hash | Description |
|---|---|---|
| V1A | `28257680d567604588c4054c9638b54b20544d50` | feat(validation): import canonical validation core |
| V1B | `e8b5c93342d66cc228b50bce59bf911373f34372` | docs(validation): record V1 exact-import evidence |
| V1C | `4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368` | fix(validation): restore kernel Cargo configuration |
| V1D | `95934bcf1fb7b337e317cae1707a40f1717fb159` | docs(validation): reconcile V1 evidence and test inventory |
| V1E | `6a5ee55dae75ce43b240e7d34b6f9704f424d587` | docs(validation): close V1 raw evidence and V2 audit policy |
| V1F | (this commit) | docs(validation): commit V1 raw evidence and close package |
