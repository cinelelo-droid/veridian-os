# S9: Host Suite Accounting — Phase 5 Guest-Control

**Date:** 2026-08-29
**Commit:** _this commit_

## Execution

- **CWD:** `/mnt/c/Users/leo1l` (neutral, per R12)
- **CARGO_TARGET_DIR:** `/home/leo1l/phase5-guestctl-host-tests` (isolated)
- **Command:** `cargo test --workspace` (from sandbox root)
- **RC:** 0

## Accounting

| Crate | Passed | Failed | Ignored | Measured | Filtered | Time |
|---|---|---|---|---|---|---|
| guest-control-core | 67 | 0 | 0 | 0 | 0 | 0.02s |
| guest-control-fuzz | 7 | 0 | 0 | 0 | 0 | 0.08s |
| guest-control-inprocess | 28 | 0 | 0 | 0 | 0 | 0.01s |
| guest-control-test-support | 0 | 0 | 0 | 0 | 0 | 0.00s |
| guest-control-transport | 0 | 0 | 0 | 0 | 0 | 0.00s |
| guest-control-wire | 20 | 0 | 0 | 0 | 0 | 0.00s |
| Doc-tests (6 crates) | 0 | 0 | 0 | 0 | 0 | 0.00s |
| **TOTAL** | **122** | **0** | **0** | **0** | **0** | **0.11s** |

## Ported subset (wire + core)

The ported no_std subset (wire.rs + state.rs) corresponds to:
- guest-control-wire: 20 tests (all pass)
- guest-control-core: 67 tests (all pass)
- **Ported total: 87 passed, 0 failed**

## Userland crates (not ported, run for completeness)

- guest-control-fuzz: 7 tests (proptest harness, 10th fuzz harness)
- guest-control-inprocess: 28 tests (std transport, userland)
- guest-control-test-support: 0 tests
- guest-control-transport: 0 tests
- **Userland total: 35 passed, 0 failed**

## Summary line (for validator grep)

host-suite-accounting: 122 passed; 0 failed; 0 ignored

## C-6

`git diff --exit-code Cargo.lock` => rc=0 (unchanged).

## Raw log

`kernel/logs/phase5/guest-control/host-test-result.txt`
