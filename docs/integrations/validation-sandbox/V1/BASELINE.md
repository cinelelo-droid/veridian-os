# V1.R1 Baseline

> V1.R1 reconciliatory round on top of V1B commit
> `e8b5c93342d66cc228b50bce59bf911373f34372`.
>
> V1.R1 restores the kernel Cargo configuration to V0.R4, runs host-side
> targeted gates from a neutral directory, and corrects the canonical
> test inventory discovered by the V1 source audit.

## Target

| Item | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os` |
| Integration worktree | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree` |
| Branch | `validation-integration` |
| HEAD before V1.R1 | `e8b5c93342d66cc228b50bce59bf911373f34372` (V1B) |

## Commit chain (V0.R4 through V1.R1)

```
e8b5c933  docs(validation): record V1 exact-import evidence          ← V1B
28257680  feat(validation): import canonical validation core          ← V1A
479c635b  docs(validation): close V0 decision matrix and exact-import ← V0.R4
43e55ed1  V0.R3
d72e6deb  V0.R2
0127c9df  V0.R1
e14bff2f  V0
c63927e9  VeridianOS master baseline
```

## Canonical Source

| Item | Value |
|---|---|
| Read-only worktree | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
| HEAD | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate path | `crates/veridian-validation-core` |

## V1 Commit Chain (at V1.R2)

```
V1E       (this commit)                              docs(validation): close V1 raw evidence and V2 audit policy
V1D       95934bcf1fb7b337e317cae1707a40f1717fb159  docs(validation): reconcile V1 evidence and test inventory
V1C       4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368  fix(validation): restore kernel Cargo configuration
V1B       e8b5c93342d66cc228b50bce59bf911373f34372  docs(validation): record V1 exact-import evidence
V1A       28257680d567604588c4054c9638b54b20544d50  feat(validation): import canonical validation core
V0.R4     479c635beb440632be585aa197e2301365812575  docs(validation): close V0 decision matrix
```

## V0 Package Artefacts

| Artefact | SHA256 | Verified |
|---|---|---|
| `validation-integration-v0-final-cumulative.patch` | `90d8b4fe1ac76d1a6ee7603060865475e45f90dc941de940273ea058fcc3adde` | ✓ |
| `final-gates-e2cf830.bin` | `339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836` | ✓ |
| FINAL_GATES shape | 422 lines / 15,603 bytes | ✓ |

## .cargo/config.toml — restoration

V1A introduced an unauthorized build-std scoping change. V1C committed
at `4e22ba2c7b57a64bab226c83ca3ebc5e5d54c368` restores the exact
V0.R4 blob:

| Field | Value |
|---|---|
| V0.R4 blob ID | `cc81971122b39d0e44dd8a8be0c94c81865952b9` |
| Restored blob ID | `cc81971122b39d0e44dd8a8be0c94c81865952b9` |
| Diff vs V0.R4 | empty |
| Final cumulative V1 | contains **no** `.cargo/config.toml` delta |

Host-side targeted gates for `veridian-validation-core` are executed
from a **neutral directory** (outside the repository tree) so Cargo
does not discover the repository-local `build-std` configuration
through the current-directory hierarchy.

## Allowed Paths (V1, final)

- `Cargo.toml`
- `Cargo.lock` (Cargo-generated from workspace membership)
- `crates/veridian-validation-core/**`
- `docs/integrations/validation-sandbox/V1/**`
- `docs/integrations/validation-sandbox/V0/` (four files: factual addendum only)

## Excluded Paths (untouched by V1)

- `.cargo/` (restored to V0.R4)
- `kernel/`, `bootloader/`, `src/`, `tools/`, `scripts/`, `tests/`, `.github/`
- `docs/ring0/`
- All SMP/hardening code
- VFS model, root tests, V8 code
- `font8x16.raw` (not copied from other worktrees)
