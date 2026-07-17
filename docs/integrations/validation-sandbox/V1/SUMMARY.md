# V1.R2 — Raw Gate Evidence

> V1.R2 closes raw gate evidence with authenticated exit codes, fresh
> worktree captures, normalized log comparison, and V2 test-count policy
> correction. Functional V1 state unchanged from V1D.

## V1 Commit Chain

| Commit | Hash | Description |
|---|---|---|
| V1E | (this commit) | docs(validation): close V1 raw evidence and V2 audit policy |
| V1D | `95934bcf1fb7b337e317cae1707a40f1717fb159` | docs(validation): reconcile V1 evidence and test inventory |
| V1C | `4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368` | fix(validation): restore kernel Cargo configuration |
| V1B | `e8b5c93342d66cc228b50bce59bf911373f34372` | docs(validation): record V1 exact-import evidence |
| V1A | `28257680d567604588c4054c9638b54b20544d50` | feat(validation): import canonical validation core |

## Functional V1 State (unchanged from V1D)

- `.cargo/config.toml` restored to V0.R4 blob `cc81971` — no delta
- 8 crate files byte-exact vs `e2cf830`, edition `2021`
- 1 canonical test: `test_core_abstractions`, 3 assertions
- Targeted gates pass from neutral directory

## Raw Gate Evidence (V1.R2 fresh worktrees)

### Worktrees

| Role | Commit | Path |
|---|---|---|
| Baseline | `479c635b` (V0.R4) | `/mnt/c/Users/leo1l/veridian-validation-v1-r2-baseline-audit` |
| Candidate | `95934bcf` (V1D) | `/mnt/c/Users/leo1l/veridian-validation-v1-r2-candidate-audit` |

### Gate Results

| Gate | Baseline exit | Candidate exit | Classification |
|---|---|---|---|
| `cargo fmt --check` | 1 | 1 | Pre-existing unchanged |
| `cargo check --workspace` | 101 | 101 | Pre-existing (E0152 in `scroll`) |
| Candidate targeted fmt | — | 0 | PASS |
| Candidate targeted check | — | 0 | PASS |
| Candidate targeted test | — | 0 | PASS (1 test) |
| Candidate targeted clippy | — | 0 | PASS |
| `git diff --check` | — | 0 | PASS |
| `git status --short` | — | clean | PASS |

### Raw Log Evidence

All raw logs, exit files, and normalized logs committed under
`docs/integrations/validation-sandbox/V1/logs/`:

- `baseline-fmt.raw.log` (423 lines, exit 1)
- `baseline-workspace-check.raw.log` (38 lines, exit 101)
- `candidate-fmt.raw.log` (423 lines, exit 1)
- `candidate-workspace-check.raw.log` (38 lines, exit 101)
- `candidate-targeted-{fmt,check,test,clippy}.raw.log` (all exit 0)
- `candidate-metadata.raw.log`, `candidate-tree.raw.log` (exit 0)
- `candidate-diff-check.raw.log`, `candidate-status.raw.log` (exit 0)
- Normalized logs for fmt and workspace check pairs
- `LOG_HASHES.sha256` covering all raw, exit, and normalized files

### Normalized Comparison

| Pair | Normalized hash match? | Primary error |
|---|---|---|
| fmt | ✓ identical (`6218920f...`) | — |
| workspace check | ✗ (nondeterministic Compiling order) | Both: `E0152` in `scroll` crate, identical error text |

Baseline and candidate workspace checks share the same error signature:
`error[E0152]: duplicate lang item in crate core (which scroll depends on): sized`

## V2 Test-Count Policy (V1.R2 corrected)

V2 crate test counts are no longer assumed to be 0. Each V2 crate
must be individually audited before import. The canonical test count
recorded in V0 planning docs for the three unaudited V2 crates is now:
**unknown pending V2 source audit**.

## What V1 Delivers

| Category | Status |
|---|---|
| Exact source import | ✓ byte-identical to e2cf830 |
| Targeted gates | ✓ all PASS (neutral directory) |
| Raw gate evidence | ✓ committed logs with exit codes |
| Baseline comparison | ✓ reproducible, error signature match |
| V2 test policy | ✓ corrected (no assumptions) |
| .cargo/config.toml | ✓ V0.R4 blob, no delta |
| No VFS/V8/hardening | ✓ |
| V2 | not started |
