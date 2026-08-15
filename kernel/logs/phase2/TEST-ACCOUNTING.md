# TEST-ACCOUNTING — Phase 2 (running table; finalized at S9)

Baseline invocation (C-3, frozen): CWD OUTSIDE the worktree +
`cargo test --manifest-path <WT>/kernel/tests/r01a-host/Cargo.toml -- --test-threads=1`
(sealed Phase 1 form; see verdict s05 block).

| Step | Suite total | Delta | Detail |
|---|---|---|---|
| Phase 1 baseline (sealed) | 226 passed / 0 failed | — | s05-host-tests.log |
| S4 + sandbox PM suite | 494 / 0 | +268 | 21 sandbox test files (186 tests) + inline module tests (82), bodies unchanged (import-only diffs) |
| S5 + immutability proofs | 499 / 0 | +5 | manifest_immutability (consumption, shared-ref accessors, determinism, clone isolation, Send+Sync) |
| S6 + broker suite | 502 / 0, **1 ignored** | +3 run, +1 ignored | sandbox inline tests: lifecycle, bootstrap+rollback, drop-bomb catch_unwind |
| — broker negative baseline | (not in suite run) | — | `dropping_unrevoked_session_panics` — see below |

## Ignored-test disposition (C-2)

`phase2_tests::broker_negative_baseline::dropping_unrevoked_session_panics` is
`#[ignore]`d BY DESIGN, mirroring the sealed sandbox
(`device-broker-core/tests/negative_baseline.rs`, ignore reason: "intentionally
panics: run with --ignored to capture the negative baseline").

- **Reason**: the test asserts the DriverSession Drop bomb ABORTS on unrevoked
  drop; running it in the normal suite would abort the harness. It is a
  negative control, not skipped coverage.
- **Risk**: none — the same behavior is positively covered by
  `broker::tests::test_drop_bomb_panics_on_unrevoked_drop` (catch_unwind).
- **Evidence**: explicit --ignored run captured at
  kernel/logs/phase2/s6/DB-NEGATIVE-BASELINE-PHASE2.stderr: rc=101, FAILED at
  session.rs:41 with the Drop-bomb panic (authentic abort, matches sealed
  sandbox DB-NEGATIVE-BASELINE.stderr semantics).

Zero deletions, zero renames of any baseline test (C-3; re-proven at S9).
