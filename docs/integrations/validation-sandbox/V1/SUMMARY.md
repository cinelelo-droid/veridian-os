# V1 Summary

## V1A Commit

`28257680d567604588c4054c9638b54b20544d50` — feat(validation): import canonical validation core

## Exact Import

`veridian-validation-core` imported byte-exact from canonical commit `e2cf8307c5d952d06d2a2f751511cf4a827b1779` (`validation-v7.3r7-final`).

## Test Truth

```
canonical test count      = 1
executed test count       = 1
cargo test exit           = 0
behavioural coverage      = minimal (1 integration-style test, 3 assertions)
```

**V0 documentation correction:** V0 documents stated `canonical unit/integration test count = 0`. The canonical source at `e2cf830` contains 1 real unit test (`test_core_abstractions` in `src/lib.rs`). This test is substantive — it exercises all public abstractions and verifies real invariant behavior.

## What V1 Delivers

| Category | Status |
|---|---|
| Exact source import | ✓ byte-identical to e2cf830 |
| Workspace integration | ✓ member of VOS workspace |
| Compile evidence | ✓ `cargo check` passes |
| Test-harness evidence | ✓ `cargo test` passes with 1 real test |
| Behavioural validation | ✓ 1 test covers core abstractions (not yet comprehensive) |
| Edition preservation | ✓ `edition = 2021` |
| No VFS import | ✓ |
| No V8 import | ✓ |
| No root test import | ✓ |
| Hardening untouched | ✓ |

## What V1 Does NOT Deliver

- Comprehensive behavioural coverage (1 test is minimal)
- Property tests, fuzz targets, or mutation operators
- VFS model integration (blocked by Plane B)
- Any runner or gate script
- Any of the six root integration tests
