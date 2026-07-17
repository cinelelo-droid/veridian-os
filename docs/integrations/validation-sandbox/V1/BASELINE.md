# V1 Baseline

## Target

| Item | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os` |
| Integration worktree | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-validation-worktree` |
| Branch | `validation-integration` |
| HEAD before V1 | `479c635beb440632be585aa197e2301365812575` (V0.R4) |
| HEAD^ | `43e55ed1e47502ca47fbc44735d18e9100636866` (V0.R3) |
| Parent chain | `479c635b → 43e55ed1 → d72e6deb → 0127c9df → e14bff2f → c63927e9` |
| Pre-V1 status | clean |

## Canonical Source

| Item | Value |
|---|---|
| Repository | `/mnt/c/Users/leo1l/veridian-validation-sandbox` |
| Read-only worktree | `/mnt/c/Users/leo1l/veridian-validation-v7.3r7-authoritative` |
| Branch | `validation-v7.3r7-final` (detached) |
| HEAD | `e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| Crate path | `crates/veridian-validation-core` |

## Secondary V8 Reference (not imported)

| Item | Value |
|---|---|
| Branch | `validation-v8-adapter-sdk` |
| HEAD | `4a058aa` |

## V0 Package Artefacts

| Artefact | SHA256 | Expected |
|---|---|---|
| `validation-integration-v0-final-cumulative.patch` | `90d8b4fe1ac76d1a6ee7603060865475e45f90dc941de940273ea058fcc3adde` | ✓ |
| `final-gates-e2cf830.bin` | `339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836` | ✓ |
| FINAL_GATES shape | 422 lines / 15,603 bytes | ✓ |

## Main VeridianOS Worktree Dirt (pre-existing, unmodified by V1)

```
 M .cargo/config.toml
 M docs/ring0/RING0_ROADMAP.md
?? docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md
?? docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md
```

## Allowed Paths (V1)

- `Cargo.toml`
- `Cargo.lock` (only if Cargo-generated)
- `crates/veridian-validation-core/**`
- `docs/integrations/validation-sandbox/V1/**`
- `.cargo/config.toml` (minimal justified fix: build-std scoped to `x86_64-unknown-none`)

## Excluded Paths (untouched)

- `kernel/`, `bootloader/`, `src/`, `tools/`, `scripts/`, `tests/`, `.github/`
- `docs/ring0/`
- All SMP/hardening code
- VFS model, root tests, V8 code
