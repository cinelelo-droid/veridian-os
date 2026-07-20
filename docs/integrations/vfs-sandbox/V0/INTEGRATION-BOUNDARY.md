# Integration Boundary (V0.R3 — REPLACES V0.R1)

Live VFS is placed as a SINGLE user-space crate; the kernel provides only
transport (a later, separately gated phase).

```
crates/veridian-vfs-core (no_std)   ONE canonical crate, package "veridian-vfs-proto"
                                    wire/identity/types/errors + delivery-state
                                    + server + security in the SAME crate
libveridian              (user)     VFS client binding (transport phase, gated)
kernel/src/ipc           (kernel)   transport adapter — GATED, not authorized
```

## Why ONE crate (separate protocol/server split REJECTED)

`src/security.rs` defines four handle-delivery items as `pub(crate)`
(VFS_MAX_HANDLE_DELIVERIES, HandleDeliveryMode, HandleDeliveryState,
HandleDeliveryRecord) that `src/server.rs` consumes at 115 sites. `pub(crate)`
cannot cross a crate boundary, so a separate `veridian-vfs-protocol` +
`veridian-vfs-server` split would require EDITING the source to raise
visibility — breaking byte-exactness. The byte-exact live source is therefore
ONE crate. See CRATE-BOUNDARY-AUDIT.md / CRATE-PRIVATE-USAGE.tsv.

The whole mini-project is NOT placed inside the kernel. Microkernel policy, the
user-space service boundary, bounded/no_std requirements, portability, existing
IPC/capability semantics, and future RealVfsAdapter integration are preserved.
