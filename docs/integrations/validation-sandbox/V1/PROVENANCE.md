# V1 Provenance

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

## Exact-Equality Result

| Check | Result |
|---|---|
| `diff -ruN` canonical vs copied | exit 0 (identical) |
| SHA256 per file canonical vs copied | all 8 match |
| Git blob ID per file canonical vs copied | all 8 match |
| Edition preserved | `2021` |

## Copied Provenance (Post-Import)

SHA256 and Git blob IDs of the imported crate in the VOS validation worktree are identical to upstream (see SOURCE-AUDIT.md for the full table).

## Root Workspace Edit

The root `Cargo.toml` was modified to add `"crates/veridian-validation-core"` to the workspace `members` list.

## `.cargo/config.toml` Fix

The pre-existing global `[unstable] build-std = ["core", "alloc", "compiler_builtins"]` was moved to `[target.x86_64-unknown-none]` to scope it to the bare-metal kernel target only. This is required for `cargo test` to compile `no_std` + `extern crate alloc` host-side crates without duplicate lang-item conflicts.

## Cargo.lock

Cargo generated a new `Cargo.lock` entry for `veridian-validation-core v0.1.0`. No other lock entries changed. The lockfile was not hand-edited.
