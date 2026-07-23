# VFS-1C Clean-Room (Neutral Host Gates)

The repository's global `.cargo/config.toml` sets
`unstable.build-std = ["core","alloc","compiler_builtins"]` without `std`
(mixed-target workspace property; in-workspace host builds fail E0152).
Host gates therefore ran in a neutral clean-room standalone crate.

## Location and content

`/mnt/c/Users/leo1l/veridian-vfs-v1c-clean-room` — copied ONLY:

```
Cargo.toml                 (crate manifest, unchanged since VFS-1A, sha256 867a36c6…)
src/lib.rs                 (generated VFS-1C shell, sha256 d13d396a…, blob a73792dc…)
src/error.rs               (VFS-1A canonical)
src/types.rs               (VFS-1A canonical)
src/security.rs            (VFS-1A canonical)
src/ipc.rs                 (VFS-1A canonical)
src/fd_table.rs            (VFS-1B canonical)
src/path.rs                (VFS-1B canonical)
src/memory.rs              (VFS-1B canonical)
src/mount.rs               (VFS-1B canonical)
src/namespace.rs           (VFS-1B canonical)
src/fs_mock.rs             (VFS-1B canonical)
src/server.rs              (VFS-1C canonical)
src/client.rs              (VFS-1C canonical)
src/mock_transport.rs      (VFS-1C canonical)
```

No workspace `.cargo` configuration was copied; nothing else was copied
(in particular, no `inprocess_transport.rs` — it does not exist in the
target crate either).

## Byte-identity proof

Every one of the 15 files was `cmp`-compared against
`crates/veridian-vfs-core/<file>` in the actual target worktree at
VFS-1C-A: **15/15 identical**.

## Results

Fresh target directory (empty at start). All six gates exit 0; test truth
1,082/0/0/0-doctests. No source modification or lint suppression was
performed to satisfy a gate.

## Reproducibility

Shipped as `veridian-vfs-v1c-clean-room.zip` with `SOURCE-COPY-MANIFEST.tsv`;
canonical copies in the ZIP match the actual target crate byte-for-byte
(verified after extraction).
