# Integration Boundary Decision

## Decision

Place the live VFS as **user-space components**, not inside the kernel:

```
crates/veridian-vfs-protocol   (no_std)  shared wire/identity types (VfsOpcode,
                                          headers, ProcessId, rights, errors)
crates/veridian-vfs-server     (no_std)  bounded VFS server core (fd table,
                                          namespaces, security, mock fs driver)
libveridian                    (user)    VFS client library binding
kernel/src/ipc                 (kernel)  transport adapter over existing IPC
                                          (no VFS policy in kernel)
```

## Rationale

- The recovered source is already a no_std userland protocol crate; keeping it
  out of the kernel preserves microkernel policy and the user-space service
  boundary.
- The kernel provides only transport (IPC message passing) and capability
  primitives; VFS policy stays in user space.
- Bounded/no_std requirements are preserved by reusing the source's FsPool /
  bounded tables.
- The design stays portable (no hardware assumptions) and keeps existing
  IPC/capability semantics intact.
- Future RealVfsAdapter integration is preserved by keeping the client/server
  API surface stable and transport-abstract.

## Rejected alternative

Placing the whole mini-project inside the kernel for convenience — rejected
because it would violate microkernel policy and the user-space service
boundary.
