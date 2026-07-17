# V2A Baseline

## Target

| Item | Value |
|---|---|
| Worktree | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree` |
| Branch | `validation-integration` |
| HEAD before V2A | `ebda265d21d000971152a08c4569b7b6d3e8120e` (V1F) |
| Status | clean |

## Canonical Source

| Item | Value |
|---|---|
| Worktree | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
| HEAD | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate | `crates/veridian-state-machine` |

## V1 Prerequisite Verification

| Check | Result |
|---|---|
| V1 cumulative SHA256 | `c112c89534ff79595b7cfbf86a56ad81aa382276e7ea669f0d313f69549634ff` |
| `.cargo/config.toml` delta vs V0.R4 | empty |
| `veridian-validation-core` diff vs `e2cf830` | exit 0 |

## Allowed Paths (V2A)

- `Cargo.toml`
- `Cargo.lock` (Cargo-generated)
- `crates/veridian-state-machine/**`
- `docs/integrations/validation-sandbox/V2A/**`

## Excluded (unchanged)

- `.cargo/`, `kernel/`, `bootloader/`, `src/`, `tools/`, `scripts/`, `tests/`, `.github/`, `docs/ring0/`
- VFS model, root tests, V8 code
