# VFS-1A Clean-Room (Neutral Host Gates)

The repository's global `.cargo/config.toml` sets
`unstable.build-std = ["core","alloc","compiler_builtins"]` without `std`
(mixed-target workspace property; host builds fail E0152 in-workspace).
Host gates were therefore run in a NEUTRAL clean-room standalone crate.

## Location and content

`/mnt/c/Users/leo1l/veridian-vfs-v1a-clean-room` — copied ONLY:

```
Cargo.toml
src/lib.rs
src/error.rs
src/types.rs
src/security.rs
src/ipc.rs
```

No workspace `.cargo` configuration was copied; no other file was copied.

## Byte-identity proof vs the actual target crate

Each of the 6 files was sha256-compared against
`crates/veridian-vfs-core/<file>` in the actual target worktree at
VFS-1A-A: all 6 IDENTICAL (see `GATES.md` evidence captures; the comparison
was run immediately before the gate sequence).

## Gates and results

Fresh target directory `/home/leo1l/v1a-work/target-cleanroom` (empty at
start). All six gates exit 0; test truth = 326 passed / 0 failed / 0 ignored
/ 0 doctests. No source modification of any kind was performed to satisfy a
gate (fmt was only ever run with `--check`).

## Reproducibility

The clean-room crate is also shipped as `veridian-vfs-v1a-clean-room.zip`
with a `SOURCE-COPY-MANIFEST.tsv`; canonical source copies in the ZIP match
the actual target crate byte-for-byte (verified after extraction).
