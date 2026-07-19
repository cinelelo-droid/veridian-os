# V2B Baseline

## Target

| Field | Value |
|---|---|
| Worktree | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree` |
| Branch | `validation-integration` |
| HEAD before V2B | `bed212b5800c8b10eb475e8689cb7785dd3c7423` (V2A-E) |
| Status before | clean |

## Parent Chain

```
bed212b  V2A-E
9044c5a  V2A-D
6a9ab14  V2A-C
a6e5d86  V2A-B
f498a96  V2A-A
ebda265  V1F
```

## Canonical Source

| Field | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
| HEAD | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate | `crates/veridian-fault-injection` |

## Prerequisites (Frozen)

- `.cargo/config.toml` delta vs V0.R4: empty ✓
- `validation-core` diff vs `e2cf830`: exit 0 ✓
- `state-machine` diff vs `e2cf830`: exit 0 ✓

## Imported Crate

| Field | Value |
|---|---|
| Package | `veridian-fault-injection` |
| Files | 2 (Cargo.toml, src/lib.rs) |
| Edition | 2021 |
| Blobs | `11e2acf` (Cargo.toml), `cedd7b4` (src/lib.rs) |
| BOM | `ef bb bf` |
| Canonical test | `test_fault_controller` (5 `assert_eq!` sites) |
| Unsafe | `#![forbid(unsafe_code)]` |
| no_std | yes |
| Dependency | `veridian-validation-core` (path) |
