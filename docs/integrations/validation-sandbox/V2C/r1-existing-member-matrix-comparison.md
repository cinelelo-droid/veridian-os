# V2C.R1/R2 Existing-Member Matrix Comparison

## Method

For every package in the baseline workspace (14 packages), ran:

```
cargo check -p <PACKAGE> --keep-going -j1
```

from a neutral directory with `--manifest-path` pointing to each side's worktree.

## Results (R2 corrected from raw logs)

| Package | Baseline Exit | Candidate Exit | E0152 in Log | Regression |
|---|---|---|---|---|
| init | 101 | 101 | No | None |
| libveridian | 0 | 0 | No | None |
| llm_agent | 0 | 0 | No | None |
| microtensor-core | 0 | 0 | No | None |
| microtensor-kv-cache | 0 | 0 | No | None |
| read_elf | 0 | 0 | No | None |
| registry | 0 | 0 | No | None |
| veridian-bootloader | 0 | 0 | No | None |
| veridian-fault-injection | 0 | 0 | No | None |
| veridian-kernel | 101 | 101 | No | None |
| veridian-shared | 0 | 0 | No | None |
| veridian-state-machine | 0 | 0 | No | None |
| veridian-validation-core | 0 | 0 | No | None |
| vision_agent | 0 | 0 | No | None |

## Error Truth (corrected)

- **init**: font8x16.raw read errors, derived compile failure. **No E0152 in per-package log.**
- **veridian-kernel**: font8x16.raw read error, derived compile failure. **No E0152 in per-package log.**

The E0152 errors appear only in the monolithic `--workspace` build due to build-std conflicts,
not in individual package builds.

## Acceptance

```
candidate-only errors for every pre-existing package = 0
```

**PASS**: All 14 pre-existing packages have identical exit codes in baseline and candidate.
