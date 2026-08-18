# FUZZ-STATS-PHASE3 — Phase 3 fuzz campaign (G3)

Date: 2026-08-18. Harness: kernel/tests/phase3-fuzz (libFuzzer, ASan + sancov),
runner: tools/fuzz-phase3.sh. Bounded `-max_total_time=300` per harness (C-4).

| harness | runs | wall time | crash/timeout/leak files |
|---|---|---|---|
| dmar_ivrs_fuzz | 51,834,312 | 301 s | zero crash/timeout/leak |
| domain_authority_fuzz | 54,308,582 | 301 s | zero crash/timeout/leak |

Both harnesses exceed the 1M-run / 300s bound (51.8M and 54.3M recorded runs,
`stat::number_of_executed_units`). 0 crashes, 0 timeouts, 0 leak/oom artifacts
(artifact prefix `kernel/logs/phase3/fuzz/` is empty of `crash-*`/`timeout-*`/
`leak-*`). Production parsers/authority are exercised via `#[path]` inclusion —
no rewritten copy.

- dmar_ivrs_fuzz: feeds both the production DMAR and IVRS parsers (wrapped in a
  36-byte SDT header), covering structure/scope/block decode on arbitrary bytes.
- domain_authority_fuzz: drives the production `DmaDomainAuthority`
  add_range/authorize with fail-closed invariant assertions (self-authorize,
  broaden-denied, zero-length/overflow rejected).
