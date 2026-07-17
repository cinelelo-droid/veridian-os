# V2A Provenance

## Canonical Source

| Item | Value |
|---|---|
| Commit | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate | `crates/veridian-state-machine` |
| Edition | `2021` |

## Upstream Provenance Artefacts

| Artefact | SHA256 |
|---|---|
| `validation-state-machine-upstream.sha256` | `9b49913b695f73c55d992e341426f5fb39da95c3f5bf273230092c96686967af` |
| `validation-state-machine-upstream-path-blobs.txt` | `bc734c2a9acd08e602620fe5a8007fae5a64efba71182dc90ec9463109cf9a08` |

## Exact-Equality Result

| Check | Result |
|---|---|
| `diff -ruN` canonical vs copied | exit 0 (identical) |
| 5 blob IDs vs upstream | all match |
| 5 SHA256 vs upstream | all match |
| UTF-8 BOM | preserved (`ef bb bf`) |
| Edition | `2021` |

## Root Workspace Edit

`Cargo.toml` members += `"crates/veridian-state-machine"`

## Cargo.lock

Cargo added `veridian-state-machine v0.1.0`. No unrelated churn.

## V2A Commits

| Commit | Hash |
|---|---|
| V2A-A | `f498a96c158138bf54c8780375b3fa5bdca74d9f` |
| V2A-B | (this commit) |
