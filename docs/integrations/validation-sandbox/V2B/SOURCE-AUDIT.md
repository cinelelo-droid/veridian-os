# V2B Source Audit

## Canonical Source

`e2cf8307c5d952d06d2a2f751511cf4a827b1779`

## Files

```
crates/veridian-fault-injection/Cargo.toml  (7 lines, 163 bytes)
crates/veridian-fault-injection/src/lib.rs  (282 lines, 9136 bytes)
```

## Manifest

```toml
[package]
name = "veridian-fault-injection"
version = "0.1.0"
edition = "2021"

[dependencies]
veridian-validation-core = { path = "../veridian-validation-core" }
```

## Blob & SHA256 Identities

| File | Git Blob | SHA256 |
|---|---|---|
| `Cargo.toml` | `11e2acf5c51c887666f92d3d56fa417a2807b7bc` | `56226ef86c4b3c6062f402c9b1238e03066d5f8325d3e26bd42a56d7c86eb93e` |
| `src/lib.rs` | `cedd7b4d0b871df2d6ffb53a96a1dfaf55cac4b4` | `14416ea6b72107553b84d9d3f3123530afb9be921e447958effdb442456fb489` |

## Policy

| Field | Value |
|---|---|
| no_std | yes |
| alloc | yes (`extern crate alloc`) |
| unsafe | `#![forbid(unsafe_code)]` |
| BOM | `ef bb bf` on `src/lib.rs` |
| Edition | 2021 |
| Crate type | lib |

## Public API

- `FaultPhase` (enum)
- `FaultPointId` (struct)
- `InjectedFault` (struct)
- `FaultDecision` (enum)
- `FaultConfig` (enum)
- `FaultController` (struct)
- `RollbackCheck<S>` (trait)
- `FaultCampaign<SUT>` (struct)
- `CampaignReport` (struct)
- `FaultInjectableSystem` (trait)

## Tests

| Metric | Value |
|---|---|
| Canonical unit-test count | 1 |
| Test name | `tests::test_fault_controller` |
| `assert_eq!` sites | 5 |
| Ignored tests | 0 |
| Doctests | 0 |
| `todo!` / `unimplemented!` / `panic!` | 0 |

## Dependencies

- `veridian-validation-core` (path dependency to already-imported V1 crate)
