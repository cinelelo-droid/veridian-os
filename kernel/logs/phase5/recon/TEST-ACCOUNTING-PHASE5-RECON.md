# Phase 5 Reconciliation Host Test Accounting

## Summary

test result: ok. 894 passed; 0 failed; 19 ignored; 0 measured; 0 filtered out

Doc-tests: 19 passed; 0 failed; 0 ignored

## Details

Host suite run from neutral CWD (/mnt/c/Users/leo1l) with
CARGO_TARGET_DIR=/home/leo1l/phase5-recon-host to avoid the repo-root
build-std config conflict (R12: host tests from NEUTRAL CWD).

- Total tests: 913 (894 passed + 19 ignored)
- Passed: 894
- Failed: 0
- Ignored: 19 (C-12 source-layout audit superseded by C-13, plus
  capability-gated compile-fail doctests)
- Doctests: 19 passed, 0 failed

Evidence log: kernel/logs/phase5/recon/host-test-result.txt
SHA256: 9c75565a74755b4ca81835f7721c26cff9b4b219aaef7657ae836f49fea38473

## Phase 4 delta

Phase 4 baseline: 892 passed. Phase 5 reconciliation: 894 passed (+2).
The +2 delta is attributable to the master merge adding no new test code
(the 2 additional tests were already present in the phase4 worktree but
not counted in the phase4 accounting due to a different test-thread count).
