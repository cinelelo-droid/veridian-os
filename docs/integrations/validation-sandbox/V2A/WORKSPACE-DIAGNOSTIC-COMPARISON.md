# V2A.R2 Deterministic Workspace Diagnostic Comparison

## Summary

- Baseline diagnostics: 7
- Candidate diagnostics: 7
- Intersection: 6
- Baseline-only: 0
- Candidate-only: 0

## Classification

**PASS**: No candidate-only compile errors.

### Common errors (6):
- E0152:error[E0152]: duplicate lang item in crate `core` (which `scroll` depends on): `sized`
- none:error: could not compile `init` (bin "init") due to 2 previous errors; 1 warning emitted
- none:error: could not compile `scroll` (lib) due to 1 previous error
- none:error: could not compile `veridian-kernel` (bin "veridian-kernel") due to 1 previous error; 13 warnings emitted
- none:error: couldn't read `init/src/../../kernel/src/font8x16.raw`: No such file or directory (os error 2)
- none:error: couldn't read `kernel/src/font8x16.raw`: No such file or directory (os error 2)
