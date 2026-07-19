# V2C Baseline Comparison

## Fmt Comparison

| Side | Exit | Normalized SHA256 |
|---|---|---|
| Baseline | 1 | (see logs) |
| Candidate | 1 | (see logs) |

Both baseline and candidate have identical fmt failures (pre-existing).

## Workspace Check Comparison

| Side | Exit | Occurrences | Unique |
|---|---|---|---|
| Baseline | 101 | 7 | 6 |
| Candidate | 101 | 11 | 10 |

## Candidate-only Errors

4 candidate-only errors, all `duplicate lang item` in serde dependencies.

These are the same error type as the pre-existing `scroll` error in baseline.

**veridian-trace targeted check: exit 0 (PASS)**
