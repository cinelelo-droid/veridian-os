# Hardening Boundary Decision (V0.R3)

## The contradiction (from V0)

V0 proposed a `kernel/src/ipc` transport adapter while also claiming
"no hardening path needs modification = PASS". These are contradictory: a
kernel IPC change IS a kernel/hardening-path change.

## Resolution

The authorized first slice (VFS-1A) is the staged first exact slice
{error, types, security, ipc} imported as ONE no_std crate
(`crates/veridian-vfs-core`, package `veridian-vfs-proto`). It requires NO
transport and NO kernel change, so "no hardening path modified" holds for the
authorized slice.

The transport (binding the VFS client/server to the kernel IPC) is a LATER
phase. Whether it can be done purely via existing libveridian/syscall/user-space
IPC APIs — with zero kernel source change — has NOT yet been proven. Therefore:

```
VFS-1A (staged first exact slice, one crate, no-kernel) = AUTHORIZED
transport phase                                         = SEPARATELY GATED
```

If the transport cannot be implemented without kernel IPC changes, a separate
kernel-IPC hardening review phase is required; it is NOT authorized here.
