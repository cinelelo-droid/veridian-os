# V1.R2 — Clean-Room Verification

Fresh detached audit worktree created at V1D HEAD
(`95934bcf1fb7b337e317cae1707a40f1717fb159`).

Worktree path: `/mnt/c/Users/leo1l/veridian-validation-v1-r2-candidate-audit`

## Neutral-Directory Targeted Gates

| Gate | Exit | Raw log |
|---|---|---|
| `cargo fmt --check` (targeted) | 0 | `logs/candidate-targeted-fmt.raw.log` |
| `cargo check` (targeted) | 0 | `logs/candidate-targeted-check.raw.log` |
| `cargo test` (targeted) | 0 | `logs/candidate-targeted-test.raw.log` |
| `cargo clippy -D warnings` (targeted) | 0 | `logs/candidate-targeted-clippy.raw.log` |
| `cargo metadata` | 0 | `logs/candidate-metadata.raw.log` |
| `cargo tree` | 0 | `logs/candidate-tree.raw.log` |

## Workspace Gates

| Gate | Exit | Raw log | Classification |
|---|---|---|---|
| `cargo fmt --check` | 1 | `logs/candidate-fmt.raw.log` | Pre-existing |
| `cargo check --workspace` | 101 | `logs/candidate-workspace-check.raw.log` | Pre-existing (E0152 scroll) |
| `git diff --check` | 0 | `logs/candidate-diff-check.raw.log` | PASS |
| `git status --short` | 0 | `logs/candidate-status.raw.log` | Clean |

## Source Integrity

| Check | Result |
|---|---|
| `diff -ruN` canonical vs imported | exit 0 |
| All 8 blob IDs vs upstream | match |
| Edition | `2021` |
| `.cargo/config.toml` blob ID | `cc81971` (V0.R4) |

## Cleanliness

Candidate worktree status is clean. No Cargo command modified any tracked file.
All raw logs, exit files, and normalized logs committed.
