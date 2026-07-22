# VFS-1B Gate Results

All gates: fresh target directories, self-describing captures
(`logs/<id>.{command,cwd,environment,raw.log,exit}`).

## Clean-room host gates (Section 11)

Clean-room: `/mnt/c/Users/leo1l/veridian-vfs-v1b-clean-room` — crate
Cargo.toml + generated VFS-1B lib.rs + the four VFS-1A sources + the six new
VFS-1B sources (12 files total), ALL proven byte-identical to the actual
target crate (12/12 cmp); no workspace `.cargo` copied. Target dir
`/home/leo1l/v1b-work/target-cleanroom` (fresh).

| gate | command | exit | evidence |
|---|---|---|---|
| fmt | cargo fmt --check | 0 | logs/v1b-cr-fmt.* |
| check | cargo check | 0 | logs/v1b-cr-check.* |
| test | cargo test | 0 | logs/v1b-cr-test.* |
| clippy | cargo clippy --all-targets -- -D warnings | 0 | logs/v1b-cr-clippy.* |
| metadata | cargo metadata --no-deps --format-version 1 | 0 | logs/v1b-cr-metadata.* |
| tree | cargo tree | 0 | logs/v1b-cr-tree.* |

Test truth (`logs/v1b-cr-test.raw.log`):

```
test result: ok. 546 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 0 passed; 0 failed; 0 ignored  (doc-tests)
```

**546 passed, 0 failed, 0 ignored, 0 doctests.** No source edits were made
to satisfy any gate (the only shell correction was the user-approved
generated lib.rs allowance — see GENERATED-SHELL-CONTRACT.md; canonical
sources untouched).

## Target workspace selected-package gates (Section 12)

From the actual target workspace at VFS-1B-A; target dir
`/home/leo1l/v1b-work/target-actual` (fresh).

| gate | command | exit | evidence |
|---|---|---|---|
| check (bare-metal) | cargo check -p veridian-vfs-proto --target x86_64-unknown-none | 0 | logs/v1b-tg-check.* |
| clippy (bare-metal) | cargo clippy -p veridian-vfs-proto --target x86_64-unknown-none -- -D warnings | 0 | logs/v1b-tg-clippy.* |
| metadata | cargo metadata --no-deps --format-version 1 | 0 | logs/v1b-tg-metadata.* |
| tree | cargo tree -p veridian-vfs-proto | 0 — dependency tree = selected package ONLY | logs/v1b-tg-tree.* |
