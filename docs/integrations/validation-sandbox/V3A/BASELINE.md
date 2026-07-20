# V3A Baseline (R2 Reconciled)

## Phase Commit Chain

| Phase | Full Hash |
|---|---|
| V2 phase base | bece5be55848ad61d590262ca10c0a5bb18eaa72 |
| V3A initial | 6385b843cacfe3c6b2ea0804e56da12a6f3eb1ce |
| V3A-R1A | 8e15f5acc0b5d1c4066ab60c2a4a76898abfb177 |
| V3A-R2 self-hash | external |

## Target

| Field | Value |
|---|---|
| Worktree | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree` |
| Branch | `validation-integration` |
| HEAD (R2 start) | `8e15f5acc0b5d1c4066ab60c2a4a76898abfb177` |
| Status | clean |

## Canonical Source

| Field | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
| HEAD | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |

## Frozen State (R2 reconfirmed)

| Check | Result |
|---|---|
| `.cargo/config.toml` delta | empty |
| validation-core diff | exit 0 |
| state-machine diff | exit 0 |
| fault-injection diff | exit 0 |
| trace diff | exit 0 |

## V2 Cumulative Hash (R2 corrected)

```
39a8f9ef0e9ded01cc08e391d21f1328704b69da1e98c9d943efbc88e4c3eb0f  validation-integration-v2c-r2-final-cumulative.patch
```

R1 capture accidentally stored the entire patch; R2 supersedes it with the actual sha256sum output. See SUPERSEDED-EVIDENCE.md.
