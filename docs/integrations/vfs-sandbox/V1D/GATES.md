# VFS-1D Gate Results

All gates: fresh target directories, self-describing captures
(`logs/<id>.{command,cwd,environment,raw.log,exit}`); environments record
RUSTC, CARGO, RUSTFLAGS, CARGO_TARGET_DIR, RUST_MIN_STACK, active
toolchain and target lane.

## Target workspace selected-package gates (Section 12)

From the actual target workspace at VFS-1D-A (`a7da5b5…`); target dir
`/home/leo1l/v1d-work/target-actual` (fresh). The canonical `sizes` example
is host-only, so the bare-metal gate is explicitly `--lib`; a std example
not building under `x86_64-unknown-none` is NOT a package-library failure.

| gate | command | exit | evidence |
|---|---|---|---|
| check (bare-metal, lib) | cargo check -p veridian-vfs-proto --lib --target x86_64-unknown-none | 0 | logs/v1d-tg-check.* |
| clippy (bare-metal, lib) | cargo clippy -p veridian-vfs-proto --lib --target x86_64-unknown-none -- -D warnings | 0 | logs/v1d-tg-clippy.* |
| metadata | cargo metadata --no-deps --format-version 1 | 0 | logs/v1d-tg-metadata.* |
| tree | cargo tree -p veridian-vfs-proto | 0 — dependency tree = selected package ONLY | logs/v1d-tg-tree.* |

## Clean-room host gates (Section 11) — see CLEAN-ROOM.md

Clean-room: `/mnt/c/Users/leo1l/veridian-vfs-v1d-clean-room` — all 17
canonical files, proven byte-identical to both the actual target crate and
the source freeze (17/17 + 17/17 cmp); no workspace `.cargo` copied.

| gate | command | exit | evidence |
|---|---|---|---|
| fmt | cargo fmt --check | 0 | logs/v1d-cr-fmt.* |
| check | cargo check --all-targets | 0 | logs/v1d-cr-check.* |
| test | cargo test | 0 | logs/v1d-cr-test.* |
| clippy | cargo clippy --all-targets -- -D warnings | 0 | logs/v1d-cr-clippy.* |
| metadata | cargo metadata --no-deps --format-version 1 | 0 | logs/v1d-cr-metadata.* |
| tree | cargo tree | 0 | logs/v1d-cr-tree.* |
| example | cargo run --example sizes | 0 | logs/v1d-cr-example.* |

No source edit or lint suppression was introduced to satisfy any gate.

## Matrix normalization

Committed path-independent normalizer `tools/normalize-matrix.py`
(TOOLS_HASHES.sha256), with lane planning from `tools/matrix-plan.py` and
package extraction from `tools/packages-json.py` / `tools/compare-packages.py`.
The matrix was run on fresh authenticated worktrees at f2c7e7b/a7da5b5
(logs `v1d-mx-*`, `v1d-provenance-*`, `v1d-meta-*`). Verdict PASS —
see FULL-WORKSPACE-MATRIX.md.
