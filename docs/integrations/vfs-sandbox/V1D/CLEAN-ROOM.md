# VFS-1D Clean-Room

Clean-room directory: `/mnt/c/Users/leo1l/veridian-vfs-v1d-clean-room`
(standalone copy of the actual target crate, WITHOUT the workspace
`.cargo` configuration — the workspace config sets `build-std` for
`x86_64-unknown-none` without `std`, so host builds must not inherit it).

## Contents

Exactly the canonical 17 files, copied from the actual target crate at
VFS-1D-A:

- `Cargo.toml` (canonical manifest)
- `examples/sizes.rs` (canonical example)
- 15 × `src/*.rs`: client, error, fd_table, fs_mock, inprocess_transport,
  ipc, lib, memory, mock_transport, mount, namespace, path, security,
  server, types

## Byte-identity proofs

- clean-room vs actual target crate: **17/17 cmp identical**;
- clean-room vs source-freeze `c04034e` (extracted via `git show`):
  **17/17 cmp identical**;
- no `.cargo` present in the clean-room.

## Gates (fresh target dir `/home/leo1l/v1d-work/target-cleanroom`, RUST_MIN_STACK=16777216)

| gate | exit | log |
|---|---|---|
| cargo fmt --check | 0 | v1d-cr-fmt |
| cargo check --all-targets | 0 | v1d-cr-check |
| cargo test | 0 | v1d-cr-test |
| cargo clippy --all-targets -- -D warnings | 0 | v1d-cr-clippy |
| cargo metadata --no-deps --format-version 1 | 0 | v1d-cr-metadata |
| cargo tree | 0 | v1d-cr-tree |
| cargo run --example sizes | 0 | v1d-cr-example |

## Test truth (`logs/v1d-cr-test.raw.log`)

```
test result: ok. 1169 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out  (Doc-tests veridian_vfs_proto)
```

**1,169 unit tests passed, 1 doctest passed, 0 failed, 0 ignored.** This is
the expected final test truth: VFS-1C staged total 1,082 + 87 new
inprocess_transport tests = 1,169, plus the canonical lib.rs doctest.

## Example truth (`logs/v1d-cr-example.raw.log`)

```
veridian-vfs-proto sizes check (placeholder)
```

Exact expected output.

No source edit or lint suppression was introduced. The independently
runnable clean-room is packaged as `veridian-vfs-v1d-clean-room.zip` with a
source-copy manifest and these gate results.
