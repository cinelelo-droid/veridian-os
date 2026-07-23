# Allowance Retirement Proof (VFS-1C)

Both temporary module-scoped `#[allow(dead_code)]` allowances introduced by
the staged-import shells are REMOVED in VFS-1C, and strict Clippy passes
without any replacement allowance.

## 1. VFS-1B shell had both allowances

`git show 90c3523:crates/veridian-vfs-core/src/lib.rs` contains
`#[allow(dead_code)]` on lines 4 (`pub mod fd_table;`) and 18
(`pub mod security;`) — introduced in VFS-1A (security) and extended to
fd_table by the user-approved VFS-1B correction
(V1B/GENERATED-SHELL-CONTRACT.md, V1B/ORIGINAL-SHELL-CONFLICT.md).

## 2. VFS-1C shell has zero allowances

`crates/veridian-vfs-core/src/lib.rs` at VFS-1C-A: `grep -c
'allow(dead_code)'` = 0. Crate-wide scan `grep -rn 'allow(dead_code)'
crates/veridian-vfs-core/src/` = 0 occurrences in ANY file. No crate-level
`#![allow(dead_code)]` anywhere.

## 3. server.rs consumes the previously dormant crate-private state

- **security.rs items** (dormant under the VFS-1A/VFS-1B allowance):
  server.rs references `crate::security::` **188 times** —
  `HandleDeliveryId` (e.g. @1277, @1297, @1363, @1402, @1488, @1714),
  `HandleDeliveryRecord` (@1701, @1721), `VFS_MAX_HANDLE_DELIVERIES` (@1701),
  plus `SecurityEpoch`, `SecurityContextId`, `VfsRights`,
  `PendingSecurityManager` consumption throughout the handle-delivery
  lifecycle (offer/claim/cancel/observe/acknowledge handlers).
- **fd_table.rs items** (dormant under the VFS-1B allowance): server.rs
  drives `FileDescriptorTable` through the full prepared-transaction API —
  `open_files.open_count` ×62, `next_handle` ×30, `get` ×24, `get_mut` ×7,
  `entries` ×5, `close` ×4, `prepare_delivery_activation` ×3,
  `has_any_handle_for_context` ×3, `allocate` ×3, `prepare_allocation` ×2,
  `prepare_pending_delivery_removal`, plus server-side
  `impl FileDescriptorTable` extension methods operating on fd_table's
  crate-private `FdSlot` move/uncertain/resolving state.

## 4. Strict Clippy passes with no replacement allowance

| gate | command | exit | evidence |
|---|---|---|---|
| clean-room | cargo clippy --all-targets -- -D warnings | 0 | logs/v1c-cr-clippy.* |
| target workspace | cargo clippy -p veridian-vfs-proto --target x86_64-unknown-none -- -D warnings | 0 | logs/v1c-tg-clippy.* |

No lint flag was added, removed, weakened or capped (`-A`, `--cap-lints`,
`[lints]` etc. are absent). The dead-code lints that fired under the
original shell (V1B/ORIGINAL-SHELL-CONFLICT.md: exit 101) are satisfied by
actual consumption, not suppression.

Machine-readable: ALLOWANCE-RETIREMENT.tsv.
