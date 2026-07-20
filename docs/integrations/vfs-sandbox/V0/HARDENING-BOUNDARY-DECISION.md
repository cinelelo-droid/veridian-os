# Hardening Boundary Decision

## The contradiction (from V0)

V0 proposed a `kernel/src/ipc` transport adapter while also claiming
"no hardening path needs modification = PASS". These are contradictory: a
kernel IPC change IS a kernel/hardening-path change.

## Resolution

The authorized first slice (VFS-1A) is the final wire/identity/protocol import
as a no_std crate. It requires NO transport and NO kernel change, so
"no hardening path modified" holds for the authorized slice.

The transport (binding the VFS client/server to the kernel IPC) is a LATER
phase. Whether it can be done purely via existing libveridian/syscall/user-space
IPC APIs — with zero kernel source change — has NOT yet been proven. Therefore:

```
VFS-1A (wire/identity/protocol, no-kernel) = AUTHORIZED
transport phase                            = SEPARATELY GATED
```

If the transport cannot be implemented without kernel IPC changes, a separate
kernel-IPC hardening review phase is required; it is NOT authorized here.
