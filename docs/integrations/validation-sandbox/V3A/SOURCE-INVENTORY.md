# V3A Source Inventory (R1 Corrected)

## Canonical veridian-vfs-model (audited, not imported)

### Boundary Classification (CORRECTED)

```
#![no_std]
extern crate alloc
edition 2021
serde dependency with derive and canonical default-feature behavior
```

**veridian-vfs-model is a no_std + alloc crate, NOT a std crate.**

### Files (8)

| File | Git Blob | SHA256 | Bytes | Lines | BOM |
|---|---|---|---|---|---|
| Cargo.toml | e50de252 | (see VFS-MODEL-METADATA.tsv) | - | - | none |
| src/entities.rs | 44873691 | (see VFS-MODEL-METADATA.tsv) | - | - | none |
| src/invariants.rs | 5a3850f4 | (see VFS-MODEL-METADATA.tsv) | - | - | none |
| src/lib.rs | e2559197 | (see VFS-MODEL-METADATA.tsv) | - | - | utf8-bom |
| src/operations.rs | e0ab5d25 | (see VFS-MODEL-METADATA.tsv) | - | - | none |
| src/reference.rs | 3c72c470 | (see VFS-MODEL-METADATA.tsv) | - | - | none |
| src/state.rs | fe9ea799 | (see VFS-MODEL-METADATA.tsv) | - | - | none |
| src/sut_model.rs | 0fb0881f | (see VFS-MODEL-METADATA.tsv) | - | - | none |

Full provenance: VFS-MODEL-FILES.sha256, VFS-MODEL-GIT-BLOBS.txt, VFS-MODEL-METADATA.tsv

### Test Truth

```
unit test count = 1
test = tests::test_vfs_model_runner
assertion-expression sites = 2
```

### Dependencies

```toml
veridian-validation-core = { path = "../veridian-validation-core" }
veridian-state-machine = { path = "../veridian-state-machine" }
veridian-fault-injection = { path = "../veridian-fault-injection" }
serde = { version = "1.0", features = ["derive"] }
```

## Root Tests (audited, not imported)

### Summary (CORRECTED)

```
6 root test files
52 root #[test] functions
```

### Inventory

| File | Git Blob | Locked | #[test] Count | Imports |
|---|---|---|---|---|
| adversarial.rs | b59155c9 | No | 6 | vfs-model, validation-core |
| determinism.rs | 50e3e7a0 | No | 1 | vfs-model, state-machine |
| fault_rollback.rs | b79c2868 | **Yes** | 5 | vfs-model, fault-injection, validation-core |
| replay.rs | d897d94a | **Yes** | 15 | vfs-model, trace, validation-cli |
| shrinking.rs | 76bde165 | **Yes** | 2 | vfs-model, trace, validation-cli |
| vfs_properties.rs | 64d25ca8 | No | 23 | vfs-model, validation-core |

**Total: 6 files, 52 #[test] functions**

Full provenance: ROOT-TESTS.sha256, ROOT-TESTS-GIT-BLOBS.txt, ROOT-TEST-INVENTORY.tsv

### Locked Tests (immutable provenance references)

- fault_rollback.rs
- replay.rs
- shrinking.rs

Locked-test cumulative SHA256 (concatenated): 6c5122cfafcbe5d6a6ea640e0c034695c6291a34e9b1e2bcf0b5ae66dca61d5d

### Additional Dependencies Required by Root Tests

- `veridian_validation_cli` (replay.rs, shrinking.rs) — not yet imported
