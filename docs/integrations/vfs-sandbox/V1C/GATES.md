# VFS-1C Gate Results

All gates: fresh target directories, self-describing captures
(`logs/<id>.{command,cwd,environment,raw.log,exit}`).

## Clean-room host gates (Section 12)

Clean-room: `/mnt/c/Users/leo1l/veridian-vfs-v1c-clean-room` — crate
Cargo.toml + generated VFS-1C lib.rs + all 13 imported canonical source
files (15 files total), ALL proven byte-identical to the actual target crate
(15/15 cmp); no workspace `.cargo` copied. Target dir
`/home/leo1l/v1c-work/target-cleanroom` (fresh).

| gate | command | exit | evidence |
|---|---|---|---|
| fmt | cargo fmt --check | 0 | logs/v1c-cr-fmt.* |
| check | cargo check | 0 | logs/v1c-cr-check.* |
| test | cargo test | 0 | logs/v1c-cr-test.* |
| clippy | cargo clippy --all-targets -- -D warnings | 0 | logs/v1c-cr-clippy.* |
| metadata | cargo metadata --no-deps --format-version 1 | 0 | logs/v1c-cr-metadata.* |
| tree | cargo tree | 0 | logs/v1c-cr-tree.* |

Test truth (`logs/v1c-cr-test.raw.log`):

```
test result: ok. 1082 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 0 passed; 0 failed; 0 ignored  (doc-tests)
```

**1,082 passed, 0 failed, 0 ignored, 0 doctests.** No source edit or lint
suppression was introduced to satisfy any gate.

## Target workspace selected-package gates (Section 13)

From the actual target workspace at VFS-1C-A; target dir
`/home/leo1l/v1c-work/target-actual` (fresh).

| gate | command | exit | evidence |
|---|---|---|---|
| check (bare-metal) | cargo check -p veridian-vfs-proto --target x86_64-unknown-none | 0 | logs/v1c-tg-check.* |
| clippy (bare-metal) | cargo clippy -p veridian-vfs-proto --target x86_64-unknown-none -- -D warnings | 0 | logs/v1c-tg-clippy.* |
| metadata | cargo metadata --no-deps --format-version 1 | 0 | logs/v1c-tg-metadata.* |
| tree | cargo tree -p veridian-vfs-proto | 0 — dependency tree = selected package ONLY | logs/v1c-tg-tree.* |

## Matrix normalization (VFS-1C.R1 — authoritative)

Committed PATH-INDEPENDENT normalizer `tools/normalize-matrix.py` (sha256
`3266256568ba30f9aeb8c35b99a2a43473f1def9185f8031f29f09b2352d3490`,
TOOLS_HASHES.sha256; CLI: `--logs --provenance --packages-json
--baseline-commit --candidate-commit --prefix --baseline-output
--candidate-output --comparison-output`; validates commits against
MATRIX-WORKTREE-PROVENANCE.tsv; wrong commits rejected, exit 1 — negative
control in `logs/v1c-r1-normalize.raw.log`). Regeneration captured in
`logs/v1c-r1-normalize.*` (exit 0). The matrix itself was rerun on fresh
authenticated worktrees at 90c3523/5077710 (logs `v1c-r1-mx-*`,
`v1c-r1-provenance-*`). The ORIGINAL matrix logs (`v1c-mx-*`, `v1c-meta-*`,
`v1c-normalize`) are SUPERSEDED history (SUPERSEDED-MATRIX-EVIDENCE.md).
See FULL-WORKSPACE-MATRIX.md.
