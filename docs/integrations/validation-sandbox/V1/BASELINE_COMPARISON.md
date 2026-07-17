# V1.R1 — Baseline vs Final Comparison

Two fresh disposable worktrees created from the same repository,
toolchain, and environment.

## Worktrees

| Role | Commit | Path |
|---|---|---|
| Baseline | `479c635beb440632be585aa197e2301365812575` (V0.R4) | `/tmp/v1r1-baseline-worktree` |
| Candidate | `4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368` (V1C) | `/tmp/v1r1-candidate-worktree` |

## `cargo fmt --check`

| Metric | Baseline | Candidate |
|---|---|---|
| Exit code | 1 | 1 |
| Output lines | 423 | 423 |
| Affected files | `kernel/src/` only | `kernel/src/` only |
| V1 crate formatting | n/a (not yet present) | clean |

## `cargo check --workspace`

| Metric | Baseline | Candidate |
|---|---|---|
| Exit code | 101 | 101 |
| Primary error | `E0152` duplicate lang item in `scroll` crate | `E0152` duplicate lang item in `scroll` crate |
| Error signature | `duplicate lang item in crate 'core' (which 'scroll' depends on): 'sized'` | `duplicate lang item in crate 'core' (which 'scroll' depends on): 'sized'` |
| Normalized log SHA256 | Identical to candidate | Identical to baseline |

Both raw logs with worktree paths replaced by `<WT>` produce identical
SHA256 hashes, confirming identical diagnostic output.

## Classification

| Failure | Classification |
|---|---|
| `cargo fmt --check` exit 1 | Pre-existing and unchanged |
| `cargo check --workspace` exit 101 | Pre-existing and unchanged (identical error signature) |

No new regression was introduced by V1.
