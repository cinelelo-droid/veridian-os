# V3A Source Inventory (R3 Final)

## Canonical veridian-vfs-model (audited, not imported)

### Boundary

```
#![no_std]
extern crate alloc
edition 2021
```

### Files, BOMs and modes

| File | Git Blob | BOM | Git Mode |
|---|---|---|---|
| Cargo.toml | e50de2520ecfeb7231853c17449eb940084e0999 | none | 100644 |
| src/entities.rs | 44873691c86a524936c9f83774b63c50fe5b47bf | none | 100644 |
| src/invariants.rs | 5a3850f45ee0b867496d63e447453ee29e3d5ed9 | none | 100644 |
| src/lib.rs | e2559197289e48f161687738cb34565a8c04490e | utf8-bom | 100644 |
| src/operations.rs | e0ab5d25538f42895c9041be61788c293bb8c340 | utf8-bom | 100644 |
| src/reference.rs | 3c72c4704112e1ef1fae0b70697fa5fa744ae323 | none | 100644 |
| src/state.rs | fe9ea799a28b20506281093c473ca354e29c324f | utf8-bom | 100644 |
| src/sut_model.rs | 0fb0881f7251f9a9d6b2d862eefa2b944e20a353 | none | 100644 |

BOM locations: src/lib.rs, src/operations.rs, src/state.rs (three files).

### Test truth

```
1 unit test
tests::test_vfs_model_runner
2 assertion-expression sites
```

## Locked tests

Canonical locked-test manifest:

```
LOCKED_TESTS.sha256

Git blob =
c93c2ab160c914e892f170723e99dad274d22420

SHA256 =
55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac
```

This SHA256 is the hash of the canonical manifest bytes; all three manifest
rows verify against the canonical test files.

Locked files: fault_rollback.rs, replay.rs, shrinking.rs.

## Root tests (6 files / 52 #[test] functions)

| File | Git Blob | Locked | #[test] |
|---|---|---|---|
| adversarial.rs | b59155c9b14cf29de5b7b291daffb92814d9c372 | No | 6 |
| determinism.rs | 50e3e7a0fa9c6eb4247c11417e1e4061fbdec52e | No | 1 |
| fault_rollback.rs | b79c2868a85a40280d004eb64d55c09c31d4561e | Yes | 5 |
| replay.rs | d897d94af025d36ec8a2f981acbf6aea838a7625 | Yes | 15 |
| shrinking.rs | 76bde16533080982a47049178a8a5a6cfdcabce8 | Yes | 2 |
| vfs_properties.rs | 64d25ca807e0609d5c52f68141baa683c0ee4e63 | No | 23 |

Full provenance: VFS-MODEL-METADATA.tsv, ROOT-TEST-INVENTORY.tsv,
LOCKED-TESTS-MANIFEST-METADATA.tsv.
