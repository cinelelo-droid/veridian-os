# V1.R2 — Baseline vs Final Comparison

Two fresh disposable worktrees created for V1.R2.

## Worktrees

| Role | Commit | Path |
|---|---|---|
| Baseline | `479c635beb440632be585aa197e2301365812575` (V0.R4) | `/mnt/c/Users/leo1l/veridian-validation-v1-r2-baseline-audit` |
| Candidate | `95934bcf1fb7b337e317cae1707a40f1717fb159` (V1D) | `/mnt/c/Users/leo1l/veridian-validation-v1-r2-candidate-audit` |

## `cargo fmt --check`

| Metric | Baseline | Candidate |
|---|---|---|
| Exit code | 1 | 1 |
| Raw log lines | 423 | 423 |
| Normalized log SHA256 | `6218920fdc7cee9cfc1aa6e571e1d2398f9bf5b4141ceaf6bf68025210f3a594` | `6218920fdc7cee9cfc1aa6e571e1d2398f9bf5b4141ceaf6bf68025210f3a594` |
| Normalized match? | ✓ identical | ✓ identical |
| Affected files | `kernel/src/` only | `kernel/src/` only |

## `cargo check --workspace`

| Metric | Baseline | Candidate |
|---|---|---|
| Exit code | 101 | 101 |
| Raw log lines | 38 | 38 |
| Primary error | `E0152` duplicate lang item in `scroll` | `E0152` duplicate lang item in `scroll` |
| Error text | `duplicate lang item in crate 'core' (which 'scroll' depends on): 'sized'` | `duplicate lang item in crate 'core' (which 'scroll' depends on): 'sized'` |
| Normalized log SHA256 | `41d0fdd99ed0192d0dd56b4cef3b36d39b6cac068538f05f6132dcfd323e4cdc` | `1d148815d24a70a620c75ea99bd61700bb89f4ebb6b36518fa676915291b760e` |
| Normalized match? | ✗ (nondeterministic Compiling order) | ✗ |

Normalized hashes differ because `cargo` parallelizes compilation and
the `Compiling`/`Checking` message order is nondeterministic. The error
signature (exit 101, E0152 in `scroll`, identical error text) is the
same.

## Classification

| Failure | Exit | Classification |
|---|---|---|
| `cargo fmt --check` | 1 | Pre-existing and unchanged (byte-identical normalized logs) |
| `cargo check --workspace` | 101 | Pre-existing, same error signature (identical E0152 scroll error; nondeterministic Compiling order) |

No new regression introduced.

## Full Hashes

All raw logs, exit files, and normalized logs are committed under
`docs/integrations/validation-sandbox/V1/logs/`. SHA256 hashes are
recorded in `LOG_HASHES.sha256` in the same directory.
