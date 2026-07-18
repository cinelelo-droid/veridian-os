# V2A.R2 Deterministic Workspace Diagnostic Comparison (Authoritative)

## R2 Summary (Occurrence vs Unique Set)

| Metric | Baseline | Candidate |
|---|---|---|
| Diagnostic occurrences per log | 7 | 7 |
| Unique diagnostic records per set | 6 | 6 |
| Common unique records | — | 6 |
| Baseline-only unique records | 0 | — |
| Candidate-only unique records | — | **0** |

**Interpretation:** Each log contains 7 diagnostic occurrences (some errors appear on multiple lines or include context lines matched by the diagnostic parser). Both sets contain exactly 6 unique diagnostic records, and the 6 unique records are identical between baseline and candidate. There are 0 candidate-only unique records.

## Classification

**PASS**: No candidate-only unique compile errors detected. All workspace failures are pre-existing and unchanged from V1F (ebda265d).

## Primary Common Errors

- `E0152`: duplicate lang item in crate `core` (which `scroll` depends on): `sized`
- File-not-found errors for `font8x16.raw` (kernel build dependency)

## R1 Note (Historical, Superseded)

V2A.R1 comparison is superseded. R1 used non-deterministic workspace check runs with different `CARGO_TARGET_DIR` sharing that produced different primary error surfaces (font8x16.raw in baseline, E0152 in candidate). R2 deterministic comparison is authoritative.
