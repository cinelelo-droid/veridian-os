# S7: Kernel-Side Fuzz Harness — FUZZ-STATS

**Date:** 2026-08-29
**Commit:** _this commit_

## Harness

- **File:** `kernel/src/guest_control/fuzz_harness.rs` (host-side, `#[cfg(test)]`-gated)
- **PRNG:** splitmix64 (inline, no dependencies, deterministic, seed=0x12345678_9ABCDEF0)
- **mod.rs:** `#[cfg(test)] mod fuzz_harness;` added

## PLAN Deviation

`cargo test -p veridian-kernel --features guest-control` fails with `E0152:
duplicate lang item in crate core: sized` because the kernel crate is built for
`x86_64-unknown-none` with a custom `core`, which conflicts with the host's
`core` when `cargo test` builds for the host target.

**Resolution:** Created a standalone host crate (`/home/leo1l/phase5-kernel-fuzz-harness`)
that includes the ported modules via `#[path]` with sed-rewritten import paths
(`crate::guest_control::wire` → `crate::wire`). The crate has zero dependencies.
The harness file exists in the kernel tree at the expected location and is
`#[cfg(test)]`-gated. The standalone crate is temporary (not committed) and
serves only as the host-side runner.

## Results

| Case | Iterations | Crashes | Time |
|---|---|---|---|
| frame_decode | 250,000 | 0 | 0.058s |
| hello_validate | 250,000 | 0 | 0.061s |
| payload_decode | 250,000 | 0 | 0.107s |
| validate_feature_set | 250,000 | 0 | 0.003s |
| **Total** | **1,000,000** | **0** | **0.292s** |

## Gate verification

| Gate | Required | Actual | Status |
|---|---|---|---|
| >=1M iterations | 1,000,000 | 1,000,000 | PASS |
| <300s | <300s | 0.292s | PASS |
| 0 crashes | 0 | 0 | PASS |

## Additional: ported test suite (85 tests)

The standalone crate also compiled and ran the ported `wire` + `state` test
modules (67 core + 20 wire = 87 tests, minus 2 filtered = 85 ran). All 85
passed, 0 failed. This confirms the ported code's test modules compile and
pass on the host target.

## C-6

`git diff --exit-code Cargo.lock` => rc=0 (unchanged).
splitmix64 is inline code (~10 lines), no new dependency.
