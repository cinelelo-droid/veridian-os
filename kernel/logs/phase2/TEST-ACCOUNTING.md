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

## S9 final accounting (C-3 + C-7 + C-8)

Invocation (identical to sealed Phase 1 baseline): CWD outside the worktree,
`cargo test --manifest-path <WT>/kernel/tests/r01a-host/Cargo.toml -- --test-threads=1`.

| Suite state | passed | failed | ignored |
|---|---|---|---|
| Phase 1 sealed baseline | 226 | 0 | 0 |
| + S4 sandbox PM suite | 494 | 0 | 0 |
| + S5 immutability proofs (5) | 499 | 0 | 0 |
| + S6 broker suite (3 run) | 502 | 0 | 1 |
| + S7 golden/negative (12) | 514 | 0 | 1 |
| + S7a-4 PMM reservation synthetic (1) | 515 | 0 | 1 |
| + S8 ownership proofs (4) | 519 | 0 | 1 |
| + S9 C-7 reserved-ranges fail-closed (4) | **523** | **0** | **1** |

**523 = 226 baseline + 297 new; zero deletions, zero renames** (import-only
rewrites on ported sandbox tests, diff-proven in adaptation-diffs/).
The single ignored test is the intentionally-aborting broker negative
baseline (C-2 disposition above; authentic --ignored abort captured at
kernel/logs/phase2/s6/).

### C-8 records (mirrored in s8/OWNERSHIP-AUDIT.md)

- IOMMU units: hardware unit set EMPTY at Phase 2 (no DMAR/IVRS parsing);
  directive 5.1 satisfied vacuously + type-level authority via fail-closed
  authority.rs adapters; Phase 3 MUST re-prove 5.1 with real units before
  any realization.
- spin::Once one-shot install: single-threaded pre-SMP justification
  (install callers exist only in the BSP boot hook before AP bringup);
  post-init usage is get()-only (grep-proven; no call_once path after init).
