# Crate Boundary Audit (V0.R3)

## Question

Can the live VFS source be imported as TWO crates — a `veridian-vfs-protocol`
(wire/identity/types/errors) crate plus a separate `veridian-vfs-server`
(delivery-state + server + security) crate — while preserving byte-exact source?

## Answer: NO. The separate protocol/server split is INVALID for byte-exact import.

`src/security.rs` defines four handle-delivery items with `pub(crate)`
(crate-private) visibility. `src/server.rs` consumes all four. In Rust,
`pub(crate)` is visible only within the SAME crate; it cannot cross a crate
boundary. Splitting security.rs (protocol crate) from server.rs (server crate)
would require EDITING the source to raise those items to `pub` — which breaks
byte-exactness. Therefore the byte-exact live source is ONE crate.

## Crate-private definitions (frozen source c04034e, src/security.rs)

```
157:pub(crate) const VFS_MAX_HANDLE_DELIVERIES: usize = 128;
160:pub(crate) enum HandleDeliveryMode {
166:pub(crate) enum HandleDeliveryState {
173:pub(crate) struct HandleDeliveryRecord {
```

Re-export check in src/lib.rs (are these public API?):
```
(none — not re-exported)
```
These four items are NOT re-exported by lib.rs — they are genuinely
crate-internal, only reachable from sibling modules in the same crate.

## Consumer sites in src/server.rs (same crate)

| symbol | consumer references in server.rs | first site |
|---|---|---|
| VFS_MAX_HANDLE_DELIVERIES | 7 | server.rs:1701 |
| HandleDeliveryMode | 28 | server.rs:1752 |
| HandleDeliveryState | 56 | server.rs:1749 |
| HandleDeliveryRecord | 26 | server.rs:1701 |
| **total** | **115** | — |

## Why `#![allow(dead_code)]` is NOT evidence of a valid cross-crate boundary

A blanket `#![allow(dead_code)]` only silences the "unused" lint while server.rs
is absent from a slice; it does NOT change visibility and does NOT make
`pub(crate)` reachable across a crate boundary. Using it to argue that a
separate protocol/server crate is valid is a category error: the lint is about
dead code within one crate, not about cross-crate linkage. The correct, minimal
device (Candidate B stage 1) is a MODULE-scoped `#[allow(dead_code)] pub mod
security;`, removed the moment server.rs joins the SAME crate.

## Conclusion

- The byte-exact canonical crate is a SINGLE crate (directory
  `crates/veridian-vfs-core`, package name `veridian-vfs-proto`).
- The separate `veridian-vfs-protocol` + `veridian-vfs-server` split is
  REJECTED for byte-exact import (would require source edits to visibility).
- Raising visibility to enable the split is a Candidate C semantic refactor and
  is NOT authorized in V0.
- See CRATE-PRIVATE-USAGE.tsv for the machine-readable evidence table.
