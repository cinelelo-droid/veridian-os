# V3A Source Inventory

## Canonical veridian-vfs-model (audited, not imported)

| File | Git Blob | Description |
|---|---|---|
| Cargo.toml | e50de252 | Manifest |
| src/entities.rs | 44873691 | VFS entities |
| src/invariants.rs | 5a3850f4 | VFS invariants |
| src/lib.rs | e2559197 | Crate root |
| src/operations.rs | e0ab5d25 | VFS operations |
| src/reference.rs | 3c72c470 | Reference implementation |
| src/state.rs | fe9ea799 | VFS state |
| src/sut_model.rs | 0fb0881f | System-under-test model |

### Dependencies

```toml
veridian-validation-core = { path = "../veridian-validation-core" }
veridian-state-machine = { path = "../veridian-state-machine" }
veridian-fault-injection = { path = "../veridian-fault-injection" }
serde = { version = "1.0", features = ["derive"] }
```

### std/no_std Boundary

Uses serde with derive feature — host-side std crate.

## Root Tests (audited, not imported)

| Test | Git Blob | SHA256 | Locked | Imports vfs-model | Imports validation-cli |
|---|---|---|---|---|---|
| adversarial.rs | b59155c9 | 91b1874a... | No | Yes | No |
| determinism.rs | 50e3e7a0 | a7f64423... | No | Yes | No |
| fault_rollback.rs | b79c2868 | d58c5446... | **Yes** | Yes | No |
| replay.rs | d897d94a | a62c627b... | **Yes** | Yes | **Yes** |
| shrinking.rs | 76bde165 | 3e4ca2d2... | **Yes** | Yes | **Yes** |
| vfs_properties.rs | 64d25ca8 | 94df616a... | No | Yes | No |

### Locked Tests (immutable provenance references)

- fault_rollback.rs
- replay.rs
- shrinking.rs

### Additional Dependencies Required by Root Tests

- `veridian_validation_cli` (replay.rs, shrinking.rs) — not yet imported
