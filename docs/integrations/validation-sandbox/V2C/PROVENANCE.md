# V2C Provenance

## Commits

| Role | Commit | Description |
|---|---|---|
| V2C-A | `481accc533a89c6e8d85fd68f5cfbfa3f85a4120` | feat(validation): import canonical trace |
| V2C-B | `b87943f8ab42159215b6ef5adad38b7e92154384` | docs(validation): record V2C trace evidence |
| V2C-C | `e9ad6a3b2982c1f3a579960719fb11bc8559aedd` | docs(validation): close V2C clean-room and V2 |

## Canonical Source

| Field | Value |
|---|---|
| Repository | `veridian-validation-v7.3r7-authoritative` |
| Commit | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate path | `crates/veridian-trace` |

## Copied Identities (V2C-A)

| File | Git Blob (upstream) | Git Blob (copy) | SHA256 | Match |
|---|---|---|---|---|
| Cargo.toml | 89388aa0 | 89388aa0 | 16fe4204... | ✓ |
| src/io.rs | 526decc5 | 526decc5 | 6aeba1e3... | ✓ |
| src/lib.rs | 26a75c6d | 26a75c6d | 7fc3c8ad... | ✓ |
| src/schema.rs | 328bd4d3 | 328bd4d3 | 130edff7... | ✓ |

## Workspace Integration

- Root `Cargo.toml`: added `crates/veridian-trace` to workspace members
- `Cargo.lock`: Cargo-generated 9 new package entries (all trace-reachable)
- Dependencies: veridian-validation-core (path), serde 1.0, serde_json 1.0

## Upstream Provenance Files

- `UPSTREAM_FILES.sha256` — canonical SHA256
- `UPSTREAM_GIT_BLOBS.txt` — canonical Git blob IDs with paths
- `UPSTREAM_FILE_METADATA.txt` — full file metadata
