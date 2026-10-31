# VeridianOS Architecture

## 1. System Overview
VeridianOS is a capability-based microkernel written in `#![no_std]` Rust for `x86_64` hardware. Its design follows seL4 principles of formal capability derivation, user-managed address spaces, and minimal Ring 0 mechanism, while leveraging modern Rust type safety and bounded deterministic data structures.

## 2. Core Subsystems & Boundaries

### 2.1 Capability System (`kernel/src/cap`)
- **Capability Space (CSpace)**: Directed tree of capability nodes (`CNode`), where capabilities represent unforgeable authorization tokens for kernel objects.
- **Derivation Tree (CDT)**: Tracks lineage and derivations across capability copies. Revocation recursively traverses descendants and clears CNode slots under `CAP_SPACE.lock()`.
- **Capability Types**: Untyped Memory, CNode, Thread Control Block (TCB), Virtual Address Space (VSpace), Endpoints, Notifications, and Device / DMA Authorities.

### 2.2 Memory Management (`kernel/src/mm`)
- **Physical Memory Manager (PMM)**: Frame bitmap allocator for usable RAM discovered via ACPI/boot info.
- **Virtual Memory Manager (VMM)**: 4-level paging (`PML4` -> `PDPT` -> `PD` -> `PT`) on `x86_64`.
- **CR3 & TLB Invariants**: CR3 requires low 12 bits zero; bit 63 (`NOFLUSH`) is forbidden. User address space switches reload CR3 to flush non-global TLB entries unconditionally. Multiprocessor invalidation uses explicit SMP shootdown IPIs.

### 2.3 Scheduler & Threads (`kernel/src/sched`)
- Fixed-priority preemptive scheduling with deterministic time slicing.
- Thread context (`Tcb`) manages architectural registers (`CpuContext`), kernel stack, user stack, and capability root.
- User registers on thread resume (`SYS_TCB_FAULT_REPLY`) are strictly validated against canonical user addresses and privilege masks.

### 2.4 Syscall ABI & Entry (`kernel/src/arch/x86_64/syscall.rs`)
- Fast syscall path via `SYSCALL` / `SYSRETQ` instructions.
- Privilege transitions use `swapgs` to toggle between user GS and kernel per-CPU data (`CPU_LOCAL`).
- Syscall exit preserves dispatcher return value in `RAX` via stack pointer adjustment (`add rsp, 8`).

### 2.5 Component Model (`kernel/src/component`)
- **Manifests**: Schema-validated declarative definitions of component identities, dependencies, and capability requests.
- **Consumer**: Validates component archives, checks authorization boundaries, and constructs bounded boot specifications (`BootSpec`).
- **F-16 Invariant**: Declared capability grants are strictly validated to be subsets of parent rights at declaration time (fail-closed), while runtime delegation preserves masking as defense-in-depth.

## 3. Core Architectural Invariants
1. **INV-MEM-PMM-EXCLUSIVE**: A physical memory frame is allocated to at most one kernel or user object at any time.
2. **INV-CAP-REVOKE-SYNCHRONOUS**: Capability revocation takes effect immediately across all CNode slots before the revocation syscall completes.
3. **INV-NO-UNSAFE-COMPONENT**: Component manifest parsing and consumption enforce `#![forbid(unsafe_code)]`.
4. **INV-BOUNDED-RESOURCES**: All boot and component collections use fixed-capacity storage (`heapless::Vec`) to guarantee zero dynamic allocation failures during initialization.
