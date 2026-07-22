# VFS-1B Dependency Closure

The six-file slice is closed over the existing VFS-1A crate. Verified by
extraction of `use crate::…` / `crate::…` paths from each imported file
(canonical bytes, unedited):

| module | intra-crate code dependencies | notes |
|---|---|---|
| fd_table.rs | error, security, types | as specified |
| path.rs | error, types | as specified |
| memory.rs | error, path, types | as specified |
| mount.rs | error, path | as specified; `crate::namespace` occurs only inside a rustdoc intra-doc link (`/// [`NamespaceView`](crate::namespace::NamespaceView)`), not as a code dependency |
| namespace.rs | error, mount, path | as specified (mount ↔ namespace doc/link pairing only) |
| fs_mock.rs | error, path, security, types, **ipc** | spec listed error+path+security+types; the code additionally consumes `crate::ipc::VfsDirEntry` and `crate::ipc::VFS_DIRENT_NAME_MAX` (readdir entry ABI, ipc.rs @468/@…). `ipc` is a VFS-1A module already present in the crate, so the closure remains fully intra-crate |

## Consequences

- NO external crate dependency is added (cargo tree -p veridian-vfs-proto
  shows the package alone — log `v1b-tg-tree`).
- NO root `Cargo.lock` change: sha256 `2f7fd7c1…` identical before and after
  (blob `54dae316…` both sides; re-verified under a plain
  `cargo check -p veridian-vfs-proto --target x86_64-unknown-none`).
- NO root `Cargo.toml` change: sha256 `142a3e4e…` identical (blob
  `fc625b1d…` both sides).
- NO crate `Cargo.toml` change: sha256 `867a36c6…` (blob `e4f0606b…`).
