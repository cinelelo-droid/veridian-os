# V1 Source Audit — `veridian-validation-core`

Canonical source at `e2cf8307c5d952d06d2a2f751511cf4a827b1779`.

## Manifest Facts

| Field | Value |
|---|---|
| `package.name` | `veridian-validation-core` |
| `version` | `0.1.0` |
| `edition` | `2021` |
| Crate type | library (`lib`) |
| Dependencies | none |
| Dev-dependencies | none |
| Build-dependencies | none |

## Source File Inventory

| File | Git blob ID | SHA256 |
|---|---|---|
| `.gitignore` | `ea8c4bf7f35f6f77f75d92ad8ce8349f6e81ddba` | `44c92e3a70ad3307b7056871c2bdb096d8bfa9373f5bf06a79bb6324a20ff2fb` |
| `Cargo.toml` | `9a24c1607819436879c751f1890725f08e6e67e2` | `1f9df7b8d30c844f83a63c472db9be918b49dfed3d76c0e09fc9db1be8775968` |
| `src/id.rs` | `ef2e1ba2c4d30f5ef0a1a9e05cf9cd7a6d6574e5` | `e04c804012df1f829ae9650f6bfb136af9e8fb4f8a27c381b5d91d90957a4f6f` |
| `src/invariant.rs` | `10b64b6e9a7124857f6d11b1f63a31ba3c1b6f94` | `94184bd2db05e67fca179c9849a366e35dfa3852e83db1fcb7d5bf84cb2627d4` |
| `src/lib.rs` | `15520dc15fcb4e6a937cad64e77c96c24cc590f8` | `2827fa6e3b0f79f0c35c074b26aab1a1f5aacbae3c44dfaffc5bae284b7bbbc7` |
| `src/report.rs` | `d60920525982e3f6b39d6a1fc9ee4df5eab6b175` | `3089afa6aaa8c02046882483de4a49812d40ef9a2793c85a5f660740ec33b853` |
| `src/system.rs` | `c607339c278d9ce4cb0e056d5988dd2bf8cb13c3` | `b2aec24ddba103d39b92c46b955b6629c810c923c59719d7ccb03ed5845d221d` |
| `src/violation.rs` | `2e6d89aa98854ab88c87c8e9b5b1d198c858fd49` | `5176822f2e46549026b7f8dbe56af5416a53e3cf9dfa80d0e211849354179329` |

Total: 8 files. No symlinks.

## `std` / `no_std` Boundary

- `#![no_std]` at crate root (`lib.rs`)
- `extern crate alloc;` — uses `alloc::string::String`, `alloc::vec::Vec`, `alloc::boxed::Box`
- No `std` imports anywhere

## Unsafe Policy

- `#![forbid(unsafe_code)]` at crate root
- Confirmed: zero `unsafe` blocks in any source file

## Module / API Inventory

| Module | Public items |
|---|---|
| `id` | `ActorId(pub u64)`, `InvariantId(pub String)`, `InvariantId::new()` |
| `invariant` | `StepObservation`, `InvariantSet` trait, `CompositeInvariantSet`, `CompositeInvariantSet::new()`, `CompositeInvariantSet::add()` |
| `system` | `ActionKind`, `Expectation<O>`, `SystemUnderTest` trait |
| `report` | `StepReport<Op, O, S>`, `StepReport::is_valid()` |
| `violation` | `ViolationCategory`, `ViolationContext`, `Violation`, `Violation::new()`, `Violation::with_actor()` |
| `lib` (root) | Re-exports all of the above |

## Test Inventory

| Item | Count |
|---|---|
| `#[test]` functions | **1** — `tests::test_core_abstractions` in `src/lib.rs` |
| `assert!` / `assert_eq!` / `assert_ne!` | 3 substantive assertions |
| `#[ignore]` | 0 |
| `#[cfg(test)]` modules | 1 — `mod tests` in `src/lib.rs` |
| Doctests | 0 |
| Empty/fake tests | 0 |

**V0 documentation discrepancy:** V0 stated `canonical unit/integration test count = 0`. The canonical source at `e2cf830` contains **1 real unit test** with substantive assertions. V0 docs will be updated in a subsequent documentation round.

## Dependencies

None. The crate is fully self-contained.

## Limitations

- `no_std` + `extern crate alloc` — requires allocator; compiled with `build-std` scoped to bare-metal target only
- Test coverage is minimal (1 integration-style test exercising all public APIs at once)
- No property tests, fuzz targets, or mutation operators
