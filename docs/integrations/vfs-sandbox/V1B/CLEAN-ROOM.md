# VFS-1B Clean-Room (Neutral Host Gates)

The repository's global `.cargo/config.toml` sets
`unstable.build-std = ["core","alloc","compiler_builtins"]` without `std`
(mixed-target workspace property; in-workspace host builds fail E0152).
Host gates therefore ran in a neutral clean-room standalone crate.

## Location and content

`/mnt/c/Users/leo1l/veridian-vfs-v1b-clean-room` — copied ONLY:

```
Cargo.toml            (crate manifest, unchanged from VFS-1A, sha256 867a36c6…)
src/lib.rs            (generated VFS-1B shell, sha256 23006a9d…)
src/error.rs          (VFS-1A canonical)
src/types.rs          (VFS-1A canonical)
src/security.rs       (VFS-1A canonical)
src/ipc.rs            (VFS-1A canonical)
src/fd_table.rs       (VFS-1B canonical)
src/path.rs           (VFS-1B canonical)
src/memory.rs         (VFS-1B canonical)
src/mount.rs          (VFS-1B canonical)
src/namespace.rs      (VFS-1B canonical)
src/fs_mock.rs        (VFS-1B canonical)
```

No workspace `.cargo` configuration was copied; nothing else was copied.

## Byte-identity proof

Every one of the 12 files was `cmp`-compared against
`crates/veridian-vfs-core/<file>` in the actual target worktree at
VFS-1B-A: **12/12 identical**.

## Results

Fresh target directory (empty at start). All six gates exit 0; test truth
546/0/0/0-doctests. No source modification was performed to satisfy a gate.

## Reproducibility

Shipped as `veridian-vfs-v1b-clean-room.zip` with `SOURCE-COPY-MANIFEST.tsv`;
canonical copies in the ZIP match the actual target crate byte-for-byte
(verified after extraction).
