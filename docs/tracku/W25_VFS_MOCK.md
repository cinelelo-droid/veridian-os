# W25-VFS-MOCK -- kernel-fix leg closing F-VFS-1..4

Kernel-fix lane closing the wave-1 audit's four P2 mock-fs
contract findings in `crates/veridian-vfs-core`
(`veridian-vfs-proto`): F-VFS-1, F-VFS-2 in `src/fs_mock.rs`
and F-VFS-3, F-VFS-4 in `src/server.rs` (F-VFS-4 pairs with
`path.rs`, which normalizes correctly and needed no edit).
Branched off `origin/wave1/integration` tip
`fe41b3c0f9125693dcbe70d6cc35260e2a3a6973`; branch
`fix/w25-vfs-mock`; ledger `docs/tracku/AUDIT_FINDINGS.md`;
fix pin `kernel/tests/r01a-host/src/r_fix_vfs_mock.rs`;
evidence `kernel/logs/w25-vfs-mock/`; sidecar
`kernel/logs/solo-integration/w25-vfs-mock.cmd.txt`.

The grant is `crates/veridian-vfs-core/src/*` ONLY inside the
cited functions: `InMemoryMockFs::rename`,
`InMemoryMockFs::write_data`, `handle_rename`, `handle_open`.
Verified: `git diff fe41b3c0f91..<LANE_HEAD> --
crates/veridian-vfs-core` changes code inside exactly those
windows.

## F-VFS-1 (P2) -- same-dir rename fails on a full directory -- CLOSED

`rename` ran `check_dir_has_room(new_parent_id)` before
removing the source entry, even when the rename stayed inside
one directory. Renaming a file within a directory that has
reached `VFS_MOCK_MAX_DIR_ENTRIES` failed `NoSpace` although
the operation removes one entry and re-adds it under the same
parent -- net entry delta zero.

Fix: `old_parent_id` is read once at the top (right after
`find_parent_and_name`), and the room check runs only under
`old_parent_id != new_parent_id`. Collision, integrity and
permission checks are untouched. Behavioral pin: same-dir
rename inside a saturated directory returns `Ok(())` and the
entry survives under the new name; a cross-directory rename
into a saturated directory still returns `NoSpace` -- the
capacity contract is only relaxed where it cannot grow the
destination.

## F-VFS-2 (P2) -- refused write leaks a data slot -- CLOSED

`write_data` called `alloc_data_slot(id)` and stamped
`node.data_idx` BEFORE the `end > VFS_MOCK_MAX_FILE_SIZE`
range check. A `FileTooLarge` refusal then left the node
pointing at a freshly-reserved slot -- real accounting state
mutated by a refused op (the pool shrank by one for a write
that never happened).

Fix: `end = offset.saturating_add(src.len() as u64)` and the
`FileTooLarge` gate are hoisted above `needs_alloc` /
`alloc_data_slot` / `node.data_idx = slot_idx`. The
invariant is pinned with a whole-fs `PartialEq` comparison:
`fs == fresh` on the reserved file's pre-write state after a
refused write -- nodes, data slots and the association are
bit-identical, and a follow-up refused write likewise leaves
the fs unchanged (`UNCHANGED2`). `saturating_add` keeps an
overflowing `offset + len` on the refused side.

## F-VFS-3 (P2) -- cross-mount gate keyed on driver, not mount -- CLOSED

`handle_rename` refused `CrossDevice` only when
`old_res.driver_id != new_res.driver_id`. Two distinct mounts
on the same driver passed the gate, so a rename silently
crossed the mount boundary. Contract ruling (integrator):
the mount -- not the driver -- is the unit of isolation.

Fix: the gate compares `old_res.mount_id != new_res.mount_id`
and refuses `VfsError::CrossDevice` (-40) unless the resolve
results prove both names land in the SAME mount id. The
following check's comment is updated to match (mount ids
already matched; the remaining per-driver arms stay
defensive). Behavioral pin: `rename` between two mounts on
one driver answers `VfsResultCode(-40)`; the identical call
under one mount answers `VfsResultCode(0)`.

## F-VFS-4 (P2) -- trailing-slash demand lost at normalization -- CLOSED

`normalize_path_bytes` (`path.rs:340-405`) strips trailing
slashes by design; `handle_open` ran all resolution on the
normalized form, so `open("/dados/ficheiro/")` on a regular
file succeeded although the trailing slash demands directory
semantics (ENOTDIR class).

Fix: `requires_directory = path_bytes.last() ==
Some(&b'/')` is captured BEFORE normalization. After
`lookup_authorized` resolves an existing node, a
non-directory resolution is refused `VfsError::NotDirectory`
(-4) -- placed after lookup but before the permission checks,
mirroring the path-resolution order where type mismatch
precedes access checks. In the CREATE arm a trailing-slash
request is refused `VfsError::NotFound` (-1): creating the
"directory" the caller named would silently materialize a
file, and auto-mkdir is out of the lane's grant. No-trailing-
slash paths are untouched (`PLAIN_FILE` still returns
`VfsResultCode(0)`); `path.rs` itself is not edited -- the
normalizer is correct, the consumer was under-informed.

## Discipline kept

- Crate bytes confined to the four cited functions; `git
  diff fe41b3c0f91..<LANE_HEAD> -- crates/veridian-vfs-core`
  is exactly those windows (pinned by `fix_scope`).
- Pins mirror the sibling fix-lane shape: `LANE_HEAD` frozen
  to the content-sha literal, `BASE` = integration tip
  `fe41b3c0f9125693dcbe70d6cc35260e2a3a6973`, window
  assertions literal. The grant forbids new tests inside the
  crate's own `mod tests`, so the behavioral legs build a
  throwaway crate under `std::env::temp_dir()` with a path
  dependency on the worktree's `veridian-vfs-core` and
  `cargo run` it -- real `cargo test` behavior on real crate
  APIs, no committed test code inside the granted surface.
- US-ASCII on every authored surface.

## Gates

- `cargo test --lib` on `veridian-vfs-proto` -- 1191 tests
  pass (run from a /tmp copy of the crate directory: the
  workspace `.cargo/config.toml` pins
  `unstable.build-std=["core","alloc","compiler_builtins"]`,
  which makes ANY in-workspace `cargo test` fail E0152
  duplicate lang item; the dispatch's
  `cargo test -p veridian-vfs-core` names the crate directory,
  the real package is `veridian-vfs-proto`).
- Paired r01a-host suite, base `fe41b3c0f91` vs lane tip --
  the comm diff isolates lane-added reds (src-carrying lanes
  trigger the sanctioned head-only scope/bookkeeping class:
  sibling pins measuring the new committed bytes).
- `bash tools/check-abi-freeze.sh` -- PASS (no abi-locked
  files touched).
- `rustfmt --check` on `fs_mock.rs` / `server.rs` /
  `r_fix_vfs_mock.rs` -- authored hunks clean; both crate
  files carry pre-existing foreign fmt hunks outside the lane
  window.
- Verbatim tails: `kernel/logs/w25-vfs-mock/` and the
  sidecar.
