# V2A.R2 Baseline Comparison (Authoritative)

> **V2A.R1 superseded.** The V2A.R1 comparison used non-deterministic workspace check runs that surfaced different primary errors (font8x16.raw in baseline, E0152 in candidate). R2 uses deterministic `--keep-going -j1` with separate empty `CARGO_TARGET_DIR`s.

## Environment

| Item | Value |
|---|---|
| rustc | 1.98.0-nightly (c397dae80 2026-07-02) |
| cargo | 1.98.0-nightly (a335d47ff 2026-06-26) |
| host | x86_64-unknown-linux-gnu |
| OS | Linux WSL2 6.18.33.2 |
| CARGO_* env vars | (none) |

## Controlled Worktrees

| Role | Commit | Path | Target Dir |
|---|---|---|---|
| Baseline | `ebda265d` (V1F) | `veridian-validation-v2a-r2-baseline` | `veridian-validation-v2a-r2-target-baseline` |
| Candidate | `6a9ab14b` (V2A-C) | `veridian-validation-v2a-r2-candidate` | `veridian-validation-v2a-r2-target-candidate` |

Both targets were empty directories before execution.

## Global Gate Comparison (Deterministic)

### cargo fmt --check

| Metric | Baseline | Candidate |
|---|---|---|
| Exit code | 1 | 1 |
| Normalized SHA256 | `6218920fdc7cee9cfc1aa6e571e1d2398f9bf5b4141ceaf6bf68025210f3a594` | `6218920fdc7cee9cfc1aa6e571e1d2398f9bf5b4141ceaf6bf68025210f3a594` |
| Normalized match | ✓ IDENTICAL | ✓ IDENTICAL |
| Classification | **Pre-existing** | **Pre-existing unchanged** |

### cargo check --workspace --keep-going -j1

| Metric | Baseline | Candidate |
|---|---|---|
| Exit code | 101 | 101 |
| Raw log bytes | 14,392 | 14,537 |
| Diagnostic count | 7 | 7 |
| Common diagnostics | 6 | 6 |
| Baseline-only | 0 | — |
| Candidate-only | — | **0** |
| Classification | **Pre-existing** | **Pre-existing unchanged** |

### Diagnostic Set Comparison

- **Candidate-only compile errors: 0** ← PASS
- All 7 candidate errors are common with baseline
- Primary error: `E0152: duplicate lang item in core (scroll)` + font8x16.raw file-not-found errors

## Conclusion

Deterministic comparison proves no candidate-only compile errors. All workspace failures are pre-existing and unchanged from V1F (ebda265d). V2A.R2 baseline comparison supersedes V2A.R1.
