# VFS-1D Dependency Closure

## Crate dependencies: none

The canonical crate manifest declares **no dependencies** and
`default = []` features. Verified:

- `cargo metadata --no-deps --format-version 1` (clean-room log
  `v1d-cr-metadata`, target log `v1d-tg-metadata`): the
  `veridian-vfs-proto` package has an empty `dependencies` array.
- `cargo tree -p veridian-vfs-proto` (clean-room log `v1d-cr-tree`, target
  log `v1d-tg-tree`): the tree is the single package node
  `veridian-vfs-proto v0.1.0` with no children.
- `PACKAGE-SET-COMPARISON.json`:
  `selected_package_deps_empty_both_sides: true`.

All references inside the crate are intra-crate (`crate::…`), including the
new `inprocess_transport` module, which consumes `crate::server`,
`crate::client`, `crate::memory`, `crate::mock_transport`, `crate::ipc`,
`crate::error`, `crate::types` — all canonical modules already present.

## Root workspace manifests: unchanged

Root `Cargo.toml` and `Cargo.lock` are byte-identical between baseline
f2c7e7b and candidate a7da5b5:

- root Cargo.toml sha256 `142a3e4e363df659750e92d2826d04715faa87e310bcb205c11c8745af8dab0d` (blob `fc625b1d…`, equal on both matrix worktrees — MATRIX-WORKTREE-PROVENANCE.tsv);
- root Cargo.lock sha256 `2f7fd7c11df85df6d4017756a882e96644726f1011c9e55bd5de53f93c0ba360` (blob `54dae316…`, equal on both sides);
- `PACKAGE-SET-COMPARISON.json`: `root_manifest_delta: none`,
  `root_lockfile_delta: none`.

No workspace-member or lockfile delta was introduced. Because the canonical
manifest adds no dependencies, cargo never needed to touch the lockfile.

## What the in-process transport is (and is not)

`InProcessVfsTransport` is a canonical test/in-process transport that
connects a `VfsClient` directly to a `VfsServer` inside one address space,
validating request/reply envelopes against `MockUserMemory`. It is NOT:

- a real VeridianOS IPC transport,
- a kernel IPC adapter,
- a service startup integration,
- a libveridian transport adapter.

Those remain separately gated future phases (see HARDENING-BOUNDARY.md,
D1-CHECKPOINT.md, PLANE-B-REAUDIT-HANDOFF.md).
