# Integration Boundary (V0.R1)

Live VFS is placed as user-space components; the kernel provides only transport.

```
crates/veridian-vfs-protocol (no_std)  wire/identity/types/errors (VFS-1A)
crates/veridian-vfs-server   (no_std)  delivery state core + server + security
libveridian                  (user)    VFS client binding
kernel/src/ipc               (kernel)  transport adapter — GATED, not authorized
```

The whole mini-project is NOT placed inside the kernel. Microkernel policy, the
user-space service boundary, bounded/no_std requirements, portability, existing
IPC/capability semantics, and future RealVfsAdapter integration are preserved.
