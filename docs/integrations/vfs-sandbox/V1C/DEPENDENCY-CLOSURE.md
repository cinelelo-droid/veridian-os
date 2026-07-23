# VFS-1C Dependency Closure

The three-file slice is dependency-closed over the existing VFS-1A/VFS-1B
source, verified from the canonical bytes (unedited):

## server.rs

Production dependencies (intra-crate):

```
error  fs_mock  ipc  mount  namespace  path  security  types
```

plus fd_table internal state — 188 `crate::security::` references
(HandleDeliveryId / HandleDeliveryRecord / SecurityEpoch / VfsRights /
VFS_MAX_HANDLE_DELIVERIES) and FileDescriptorTable API consumption
(`open_files.open_count` ×62, `next_handle` ×30, `get` ×24, `get_mut` ×7,
`entries` ×5, `close` ×4, `prepare_delivery_activation` ×3,
`has_any_handle_for_context` ×3, `allocate` ×3, `prepare_allocation` ×2,
`prepare_pending_delivery_removal` ×1, plus the server-side
`impl FileDescriptorTable` extension methods operating on fd_table's
crate-private FdSlot state).

All-target test dependencies additionally require `client` and
`mock_transport` (server tests drive the full client↔server loop over the
mock transport) — this is why the three-file closure is required.

## client.rs

```
error  fd_table  ipc  mock_transport (VfsTransport)  security  types
```

`use crate::mock_transport::VfsTransport;` (@34) — the client is generic
over the `VfsTransport` trait defined in mock_transport.rs.

## mock_transport.rs

```
ipc  security  types
```

Defines `VfsTransport` (the abstract transport trait) and `MockVfsTransport`
(the in-crate mock). This is NOT the real VeridianOS IPC transport and NOT
`inprocess_transport.rs` (which remains absent until VFS-1D).

## Consequences

- NO external crate dependency added — `cargo tree -p veridian-vfs-proto`
  shows the package alone (log `v1c-tg-tree`).
- NO manifest/lockfile change: root Cargo.toml sha256 `142a3e4e…`, root
  Cargo.lock sha256 `2f7fd7c1…`, crate Cargo.toml sha256 `867a36c6…` — all
  byte-identical before/after (blobs fc625b1d/54dae316/e4f0606b both sides),
  re-verified under plain `cargo check -p veridian-vfs-proto
  --target x86_64-unknown-none`.
- `inprocess_transport.rs` is not required for this closure and remains
  ABSENT (verified by `git cat-file -e` at VFS-1C-A).
