# VFS-1A Gate Results

All gates run with fresh target directories and self-describing captures
(`logs/<id>.{command,cwd,environment,raw.log,exit}`).

## Clean-room host gates (Section 11)

Clean-room copy: `/mnt/c/Users/leo1l/veridian-vfs-v1a-clean-room` — the 6
imported files copied from the ACTUAL target crate, proven byte-identical
(sha256 per file, capture `v1a-cr-*`), WITHOUT the workspace `.cargo`
configuration; target dir `/home/leo1l/v1a-work/target-cleanroom`.

| gate | command | exit | evidence |
|---|---|---|---|
| fmt | cargo fmt --check | 0 | logs/v1a-cr-fmt.* |
| check | cargo check | 0 | logs/v1a-cr-check.* |
| test | cargo test | 0 | logs/v1a-cr-test.* |
| clippy | cargo clippy --all-targets -- -D warnings | 0 | logs/v1a-cr-clippy.* |
| metadata | cargo metadata --no-deps --format-version 1 | 0 | logs/v1a-cr-metadata.* |
| tree | cargo tree | 0 | logs/v1a-cr-tree.* |

Test truth (from `logs/v1a-cr-test.raw.log`):

```
test result: ok. 326 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 0 passed; 0 failed; 0 ignored  (doc-tests)
```

326 unit tests passed, 0 failed, 0 ignored, doctests = 0. No source change
was made to satisfy any gate.

## Target workspace selected-package gates (Section 12)

From the ACTUAL target workspace (`vfs-integration` worktree at VFS-1A-A),
target dir `/home/leo1l/v1a-work/target-actual`.

| gate | command | exit | evidence |
|---|---|---|---|
| check (bare-metal) | cargo check -p veridian-vfs-proto --target x86_64-unknown-none | 0 | logs/v1a-tg-check.* |
| clippy (bare-metal) | cargo clippy -p veridian-vfs-proto --target x86_64-unknown-none -- -D warnings | 0 | logs/v1a-tg-clippy.* |
| metadata | cargo metadata --no-deps --format-version 1 | 0 | logs/v1a-tg-metadata.* |
| tree | cargo tree -p veridian-vfs-proto | 0 (zero dependencies) | logs/v1a-tg-tree.* |

No monolithic mixed-target workspace gate was used as the acceptance gate.
