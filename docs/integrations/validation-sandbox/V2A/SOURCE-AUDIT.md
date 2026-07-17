# V2A Source Audit — `veridian-state-machine`

Canonical source at `e2cf8307c5d952d06d2a2f751511cf4a827b1779`.

## Manifest

| Field | Value |
|---|---|
| `package.name` | `veridian-state-machine` |
| `version` | `0.1.0` |
| `edition` | `2021` |
| Dependencies | `veridian-validation-core = { path = "../veridian-validation-core" }` |

## File Inventory (5 files)

| File | Git blob ID | SHA256 |
|---|---|---|
| `Cargo.toml` | `41afa4d9062b41367c74d4e2ab18c167e716d583` | `8cd480a1aa4b1661938e434f6ddf0ab3735418075773360d042b5857654ff2ff` |
| `src/generator.rs` | `f4a159ff7b25af5098c075622539eecb4ccd6597` | `e2f294465f1badc8060d5592d9b209097a479511dcff4d78e0b30a7263eba7ff` |
| `src/lib.rs` | `bb77c6a4c650e104ee331fb1c3869b9f90c96517` | `0757cc9d81429d61c4b0bea7e2534f1f8bed2016b94b15d2a90c3eec18347698` |
| `src/model.rs` | `eab941752c8f53ac006b2e494c8608cf447100f2` | `9326b6339b34324bd754254cc3d184b049b609b16b816788a9b575d011811bed` |
| `src/runner.rs` | `2afc0019bd0dd2b19e4ef7c448560a4b2892f593` | `ce78e61db6c13644bc1a05ddcfa959f3515df417a565388a160380d1fca40673` |

## BOM

`src/lib.rs` begins with UTF-8 BOM (`ef bb bf`). Preserved byte-exact.

## `no_std` / Unsafe

- `#![no_std]` at crate root
- `extern crate alloc;`
- `#![forbid(unsafe_code)]`
- Zero `unsafe` blocks

## Public API

| Module | Public items |
|---|---|
| `generator` | `DeterministicGenerator` |
| `model` | `ModelAction<Op, O>`, `StateMachineModel` trait |
| `runner` | `StateMachineRunner<M, SUT>`, `ExecutionReport<Op, O, S>` |

## Test Inventory

| Item | Count |
|---|---|
| `#[test]` functions | 1 — `tests::test_runner` |
| `assert!` sites | 1 |
| `assert_eq!` sites | 2 |
| Total assertion-expression sites | 3 |
| `#[ignore]` | 0 |
| Doctests | 0 |
