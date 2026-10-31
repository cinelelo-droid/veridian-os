# Step 11 — Synthetic verifier suite (16 assertions over 14 fixtures)

Date: 2026-08-07

## Scope

New `tools/test-verify-r02bi3ar2-log.sh`, modeled on
`tools/test-verify-r02bi3af-log.sh`, exercising `tools/verify-r02bi3ar2-log.sh`
against the corrected verifier contract. Fixtures are hand-written synthetic
logs generated in a mktemp dir (no committed source text, no broad token search,
no `|| true`).

## Fixture -> assertion map

| # | Fixture                       | Mode            | Expect  |
|---|-------------------------------|-----------------|---------|
| 1 | correct Success (smp4)        | Success         | ok      |
| 2 | wrong expected mask           | Success         | fail    |
| 3 | missing mask                  | Success         | fail    |
| 4 | contradictory mask           | Success         | fail    |
| 5 | partial mask token (0x3/0x30) | Success         | fail    |
| 6 | timeout then accepted Online  | Success         | fail    |
| 7 | timeout then rejection only   | Success         | fail    |
| 7 | timeout then rejection only   | PostInitTerminal| ok      |
| 8 | authorization without commit | Success         | fail    |
| 9 | commit without authorization | Success         | fail    |
|10 | effect before authorization  | Success         | fail    |
|11 | premature next AP             | Success         | fail    |
|12 | stale epoch                   | Success         | fail    |
|13 | terminal overwritten          | Success         | fail    |
|13 | terminal overwritten          | PostInitTerminal| fail    |
|14 | expectation text for evidence | Success         | fail    |

## Result

```
verifier self-tests: 16 passed, 0 failed     (suite exit 0)
```

## Notes

- The premature-next-AP fixture was rewritten from an initial sed-range
  reconstruction (which produced an empty/wrong log) to an explicit hand-written
  ordering: AP2 `won` before AP1 `commit`. This exposed a real verifier gap — the
  original awk only checked a won line's position relative to the trailing
  commit, not that a new attempt requires all prior APs committed. Fixed with a
  count-based `commit_count < won_count` check; the canonical Success still
  passes and the premature fixture now fails via `commit after next attempt`.
- The stale-epoch fixture originally passed because epochs were collected only
  from `won` markers; the awk now collects epochs from all four marker types and
  requires a single identical epoch.
- Authentication-without-commit was caught by a new END check that every won AP
  must reach `done` (full quadruple).
- `bash -n` clean; the only `|| true` occurrence is inside a comment.
- Step 10 canonical smp=4 Success and the Step 9 smp=1 BSP-only rejection remain
  correctly handled (no regression).