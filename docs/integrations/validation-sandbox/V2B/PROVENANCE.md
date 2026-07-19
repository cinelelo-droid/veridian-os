# V2B Provenance

## Commits

| Role | Commit | Description |
|---|---|---|
| V2B-A | `7e089a5d60822f31a552013a60b85174fc47d7ad` | feat(validation): import canonical fault injection |
| V2B-B | `b2028ec11e5ae876e20c026e2702c533b28efc8d` | docs(validation): record V2B fault-injection evidence |
| V2B-C | external | docs(validation): close V2B clean-room evidence |

## Canonical Source

| Field | Value |
|---|---|
| Repository | `veridian-validation-v7.3r7-authoritative` |
| Commit | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate path | `crates/veridian-fault-injection` |

## Copied Identities (V2B-A)

| File | Git Blob (upstream) | Git Blob (copy) | SHA256 | Match |
|---|---|---|---|---|
| `Cargo.toml` | `11e2acf...` | `11e2acf...` | `56226ef8...` | ✓ |
| `src/lib.rs` | `cedd7b4d...` | `cedd7b4d...` | `14416ea6...` | ✓ |

## Workspace Integration

- Root `Cargo.toml`: added `crates/veridian-fault-injection` to workspace members
- `Cargo.lock`: Cargo-generated single new package entry `veridian-fault-injection 0.1.0`
- Dependency: resolves to existing `crates/veridian-validation-core`

## Upstream Provenance Files

- `UPSTREAM_FILES.sha256` — canonical SHA256
- `UPSTREAM_GIT_BLOBS.txt` — canonical Git blob IDs with paths
