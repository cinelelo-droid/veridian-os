# V1.R1 Summary

> V1.R1 reconciliatory round: restores `.cargo/config.toml` to V0.R4,
> executes targeted gates from a neutral directory, and corrects the
> canonical test inventory from 0 to 1 (discovered by V1 source audit).

## V1 Commit Chain

| Commit | Hash | Description |
|---|---|---|
| V1A | `28257680d567604588c4054c9638b54b20544d50` | feat(validation): import canonical validation core |
| V1B | `e8b5c93342d66cc228b50bce59bf911373f34372` | docs(validation): record V1 exact-import evidence |
| V1C | `4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368` | fix(validation): restore kernel Cargo configuration |
| V1D | (this commit) | docs(validation): reconcile V1 evidence and test inventory |

## Exact Import

`veridian-validation-core` imported byte-exact from canonical commit
`e2cf8307c5d952d06d2a2f751511cf4a827b1779` (`validation-v7.3r7-final`).

Eight files, all blob IDs match upstream.

## Test Truth

```
canonical test count      = 1
executed test count       = 1
cargo test exit           = 0
behavioural coverage      = minimal (1 integration-style test, 3 assertions)
```

**V0 documentation correction:** V0 documents stated `canonical unit/integration
test count = 0`. The canonical source at `e2cf830` contains 1 real unit test
(`test_core_abstractions` in `src/lib.rs`, 3 substantive assertions). This test
is substantive — it exercises all public abstractions and verifies real
invariant behavior. V0 factual addendum applied to four V0 planning documents.

## .cargo/config.toml Status

| Item | Value |
|---|---|
| V0.R4 blob ID | `cc81971122b39d0e44dd8a8be0c94c81865952b9` |
| Current blob ID | `cc81971122b39d0e44dd8a8be0c94c81865952b9` |
| V1C restored | Yes (commit `4e22ba2c`) |
| Final cumulative delta | None |

Host-side targeted gates are executed from a neutral directory.

## What V1 Delivers

| Category | Status |
|---|---|
| Exact source import | ✓ byte-identical to e2cf830 |
| Workspace integration | ✓ member of VOS workspace |
| Compile evidence | ✓ `cargo check` passes |
| Test-harness evidence | ✓ `cargo test` passes with 1 real test |
| Behavioural validation | ✓ 1 test covers core abstractions |
| Edition preservation | ✓ `edition = 2021` |
| Kernel config restoration | ✓ `.cargo/config.toml` = V0.R4 blob |
| Controlled baseline comparison | ✓ identical pre-existing failures |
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
