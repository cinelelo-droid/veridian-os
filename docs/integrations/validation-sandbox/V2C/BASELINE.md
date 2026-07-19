# V2C Baseline

## Target

| Field | Value |
|---|---|
| Worktree | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree` |
| Branch | `validation-integration` |
| HEAD before V2C | `0abc8ba8f6b83ae973f5988c55bdf650828baa21` (V2B-C) |
| Status before | clean |

## Parent Chain

```
0abc8ba  V2B-C
b2028ec  V2B-B
7e089a5  V2B-A
bed212b  V2A-E
9044c5a  V2A-D
```

## Canonical Source

| Field | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
| HEAD | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate | `crates/veridian-trace` |

## Prerequisites (Frozen)

- V2B cumulative SHA256: `33eb66ec73d410a0eb0cfa3747c372afc51decb181fe07d7a0b154b71c6bf515` ✓
- `.cargo/config.toml` delta vs V0.R4: empty ✓
- `validation-core` diff vs `e2cf830`: exit 0 ✓
- `state-machine` diff vs `e2cf830`: exit 0 ✓
- `fault-injection` diff vs `e2cf830`: exit 0 ✓

## Imported Crate

| Field | Value |
|---|---|
| Package | `veridian-trace` |
| Files | 4 (Cargo.toml, src/lib.rs, src/schema.rs, src/io.rs) |
| Edition | 2021 |
| BOM | `ef bb bf` in schema.rs only |
| Dependencies | veridian-validation-core (path), serde 1.0, serde_json 1.0 |
| std/no_std | host-side std crate |
| Tests | 0 unit tests, 0 doctests |
| Unsafe | none |
