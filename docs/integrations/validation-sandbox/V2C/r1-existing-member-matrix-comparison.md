# V2C.R1 Existing-Member Matrix Comparison

## Method

For every package in the baseline workspace (14 packages), ran:

```
cargo check -p <PACKAGE> --keep-going -j1
```

from a neutral directory with `--manifest-path` pointing to each side's worktree.
Separate fresh target directories used per side.

## Results

| Package | Baseline Exit | Candidate Exit | Regression |
|---|---|---|---|
| init | 101 | 101 | None (pre-existing E0152) |
| libveridian | 0 | 0 | None |
| llm_agent | 0 | 0 | None |
| microtensor-core | 0 | 0 | None |
| microtensor-kv-cache | 0 | 0 | None |
| read_elf | 0 | 0 | None |
| registry | 0 | 0 | None |
| veridian-bootloader | 0 | 0 | None |
| veridian-fault-injection | 0 | 0 | None |
| veridian-kernel | 101 | 101 | None (pre-existing E0152) |
| veridian-shared | 0 | 0 | None |
| veridian-state-machine | 0 | 0 | None |
| veridian-validation-core | 0 | 0 | None |
| vision_agent | 0 | 0 | None |

## Acceptance

```
candidate-only errors for every pre-existing package = 0
candidate has no worse exit classification for any pre-existing package
```

**PASS**: All 14 pre-existing packages have identical exit codes in baseline and candidate.

## Pre-existing Failures

- `init` (exit 101): duplicate lang item E0152 — pre-existing in baseline
- `veridian-kernel` (exit 101): duplicate lang item E0152 + missing font file — pre-existing in baseline

These failures exist identically in both baseline and candidate and are unrelated to veridian-trace.
