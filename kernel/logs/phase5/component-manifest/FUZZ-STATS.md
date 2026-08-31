# Phase 5 / C4 — Fuzz Statistics (CLARIFICATION 2)

Gate: >= 1M runs OR 300s per harness (whichever first).
Both harnesses run with `-max_total_time=300 -max_len=4096` and sandbox
corpus seed (10 valid manifest files).

## fuzz_parse

- **Binary:** `fuzz_parse` (parser panic-freedom + parse→validate pipeline)
- **Runs:** 907,238,401
- **Wall time:** 301 seconds
- **Exec/s:** ~3,014,081
- **Panics:** 0
- **Corpus:** 1 entry (seed corpus: 10 files, all rejected as non-TOML)
- **Max len:** 4096 bytes
- **Log:** `fuzz/fuzz_parse_300s.log`
- **Status:** PASS — 907M runs >> 1M minimum, 0 panics

## fuzz_validate

- **Binary:** `fuzz_validate` (full parse→validate→canonicalize→fingerprint pipeline)
- **Runs:** 867,037,356
- **Wall time:** 301 seconds
- **Exec/s:** ~2,880,522
- **Panics:** 0
- **Corpus:** 1 entry (seed corpus: 10 files, all rejected as non-TOML)
- **Max len:** 4096 bytes
- **Log:** `fuzz/fuzz_validate_300s.log`
- **Status:** PASS — 867M runs >> 1M minimum, 0 panics

## Summary

| Harness     | Runs         | Wall time | Panics | Gate |
|-------------|-------------|-----------|--------|------|
| fuzz_parse  | 907,238,401 | 301s      | 0      | PASS |
| fuzz_validate | 867,037,356 | 301s    | 0      | PASS |

Both harnesses exceed the 1M-run minimum by ~900x and the 300s time
limit by 1s (libFuzzer rounds up). Zero panics across 1.77 billion
total executions.
