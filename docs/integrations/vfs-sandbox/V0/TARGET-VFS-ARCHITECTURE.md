# Target VFS Architecture Audit

Target: `vfs-integration` worktree @ `7f9bbbd075eebc2c3d5e519f984312399469d6ac`.

## Workspace packages

```
shared, kernel, bootloader, init, read_elf, libveridian, registry,
llm_agent, vision_agent,
crates/microtensor-kv-cache, crates/microtensor-core,
crates/veridian-validation-core, crates/veridian-state-machine,
crates/veridian-fault-injection, crates/veridian-trace
```

## Live VFS status

```
no live VFS implementation currently exists
```

(Re-confirms V3A: no VfsServer/VfsClient/OfferHandle symbols in
kernel/, crates/, shared/, libveridian/.)

## Existing relevant facilities

| Area | Target facility | Location |
|---|---|---|
| IPC | IpcEndpoint, MessageInfo, MessageRegisters, PendingIpc | kernel/src/ipc/ |
| Capabilities/rights | CapRights(u32), CapType, Capability, CapabilitySpace, CapDerivationTree | kernel/src/cap/ |
| Process/actor identity | (kernel TCB / pid) | kernel/src/sched/ |
| Wire transport | kernel IPC message passing | kernel/src/ipc/ |
| Bounded collections | kernel heapless/bounded structures | kernel/ |
| User/kernel boundary | syscall / IPC boundary | kernel/ |

## Gap

The target has IPC + capability primitives but no VFS server, no VFS client
library, no VFS wire protocol, and no fd/handle table for a userland VFS.
