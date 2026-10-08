# A-SYS2-1: VSpace creation and anonymous-map failure atomicity

- Date: 2026-10-08
- Status: RECORDED, ABI-FREEZE-1.0 section 8 implementation-body amendment.
- Corrective: independently filed F-SYS2-3, F-SYS2-4 and F-SYS2-6.
- Branch base: wave1/integration at b911d7f1.

## Context

Registry saturation after allocation leaked private VSpace page tables.
The user-reachable telemetry install panicked on allocation failure.
Anonymous-map error handling could free its data frame despite an
unacknowledged rollback invalidation, allowing stale translations to
refer to reused physical memory. The correction preserves the existing
wire while making allocation, publication and reclaim failure-safe.

## Surface touched

- `kernel/src/syscall/mod.rs`: `body SYS_VSPACE_CREATE`. Call the
  atomic create-and-register helper; reject registry saturation before
  allocation and return the physical root only after complete creation.
- `kernel/src/syscall/mod.rs`: `body SYS_VSPACE_MAP_ANON`. Inspect the
  internal typed map result before reclaiming the newly allocated frame;
  retain it when rollback invalidation remains unproven.
- `conformance/abi-freeze-1.0.manifest.txt`: these two body hashes and
  this decision file's content hash in the decisions section. Regenerate
  through `tools/freeze_manifest.py --amend` in the same content commit.

## Referenced rows

| Row | External contract | Internal correction |
| --- | --- | --- |
| `SYS_VSPACE_CREATE` | Existing no-argument door, physical root on success, u64::MAX on refusal, caller CSpace ownership | Capacity before allocation; birth generation published with root and owner; telemetry OOM unwinds privately |
| `SYS_VSPACE_MAP_ANON` | Existing feature gate, arguments, flag alphabet, caller-VSpace targeting, return and refusal values | Data-frame reuse only after rollback invalidation acknowledgment; failed invalidation retains data and temporary tables |

No number, register allocation, capability right, wire type, flag or
return/error value is added or changed. This record covers implementation
body hashes, not a new externally negotiated ABI window.

## Validation and bounds

Eleven host scenarios compile the production creation, map and journal
bodies with allocator/CR3/TLB adapters. They cover registry exhaustion,
each creation allocation failing, concurrent admission, shared telemetry
permissions, partial map OOM and acknowledged/unacknowledged rollback.
Kernel checks include the vspace-map-anon and bringup-self-tests paths.
Evidence is in kernel/logs/w25-sys2-vspace-safety/ and the lane sidecar.

Remote CPU invalidation delivery has not been executed here. Unproven
invalidation retains allocations; automatic deferred recovery, the
last-binder/configure race F-SYS2-2, IPC findings F-SYS2-1/F-SYS2-5,
and huge/MMIO rollback protocols remain separate successor work.
