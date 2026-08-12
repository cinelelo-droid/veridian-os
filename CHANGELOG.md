# Changelog

## [R0.2] - 2026-08-05

### Security Hardening

- **V-001 [HIGH] — Eliminated undefined behavior in interrupt handlers**
  - Removed `&` → `*mut InterruptFrame` cast used for usercopy RIP recovery.
  - Replaced with a single, well-scoped `unsafe { &mut *frame }` at the FFI
    boundary in `idt.rs`, with a validated SAFETY comment documenting CPU
    exclusivity (interrupts disabled until `iretq`; IST isolates #DF/#NMI/#MC).
  - Handlers now receive `&mut InterruptFrame` and assign `frame.rip` directly.
  - Added permanent regression test T-V001: `SYS_PRINT` spanning an unmapped
    page boundary recovers cleanly, returns `u64::MAX`, no double fault.

- **V-002 [MEDIUM] — SyscallFrame pointer validity formalized**
  - Added `syscall_generation` and `syscall_frame_gen` fields to TCB.
  - Generation counter incremented at every syscall entry (dispatch and
    fastpath).
  - All stored-frame dereferences now gated by generation check under the
    owning TCB lock; mismatches fall back to slowpath with a diagnostic counter.
  - Formalized as INV-013 in `KERNEL_INVARIANTS.md`.
  - Added permanent test T-IPC-STRESS: 10k ping-pong messages, verifies
    zero generation mismatches in normal operation and exercises fallback path.

- **V-003 [MEDIUM] — Result handoff uses formal memory ordering**
  - Replaced all `read_volatile(&frame.rax)` patterns with `Acquire` loads
    and `Release` stores via `AtomicU64::from_ptr`.
  - `SyscallFrame` layout preserved (`#[repr(C)]`, asm offsets intact).
  - Formalized as INV-014 in `KERNEL_INVARIANTS.md`.

- **V-006 [LOW] — Diagnostic stack dumps gated behind feature flag**
  - Wrapped raw stack-dump dereferences in interrupt handlers behind
    `#[cfg(feature = "diag")]`.
  - `diag` feature is default-OFF; default builds exclude diagnostic paths.

- **V-005 [LOW] — Known limitation documented**
  - Serial output may interleave under concurrent NMI (cosmetic, no security
    impact). Documented in `docs/ring0/KNOWN_LIMITATIONS.md` as accepted as-is.

### Scheduler SMP (INV-009 Closure)

The previously UNVERIFIED scheduler state consistency invariant is now PRESERVED:

- Decentralized per-core `CoreQueue` with `Mutex` protection.
- Lock-free MPMC `PUSH_MAILBOXES` for inter-core handoff; lock-free
  `PULL_REQUESTS` for work stealing.
- Migration uses `MigrationMessage` with identity, sequence, and checksum
  validation under TCB lock.
- Bounded timeout rollback with monotonic `MIGRATION_EPOCH` +
  `MIGRATION_TIMEOUT_TICKS`.
- Duplicate wakeup containment via `last_wake_event` rejection.
- `SmpOwnershipModel` with 9-state placement state machine, host-tested.
- Lock ordering documented and consistent (per-slot TCB locks before ready
  queue mutation).

### New Permanent Tests

All tests committed under `kernel/tests/` with runner wiring in `tools/`:

| Test | Coverage |
|---|---|
| `T-V001` | Cross-page usercopy fault recovery (SYS_PRINT → unmapped page) |
| `T-ADV` | Adversarial syscall matrix: null, non-canonical, kernel-half, misaligned, overflow, huge length across SEND/RECV/PRINT/FRAME_MAP/TCB_SET_FAULT_HANDLER |
| `T-IPC-STRESS` | 10k endpoint messages with sequence integrity + generation counter check |
| `T-SMP-STRESS` | 4-CPU concurrent alloc/free + IPC + migration-request churn; verifies no deadlock, no panic, all TLB ACKs received |
| `r01b` | Ring 3 IPC with usercopy (now permanent) |
| `r01c` | SMP migration with feature gate (now permanent) |
| `r01d` | TLB shootdown with 4 CPUs (now permanent) |

### Documentation

- `docs/ring0/UNSAFE_INVENTORY.md`: UNSAFE-SYSCALL-001 marked RESOLVED with
  V-001/V-002/V-003 establishing sites.
- `docs/ring0/KERNEL_INVARIANTS.md`: INV-013 (generation counter) and
  INV-014 (Release/Acquire handoff) added with file:line evidence.
- `docs/ring0/KNOWN_LIMITATIONS.md`: created with V-005 NMI serial interleave.

### Build Verification

Kernel builds cleanly under:

- `--no-default-features`
- `--features r01c2-smp-migration` (SMP)
- `--features audit-tests`
- `--features diag`

All 28 host harness finite-model tests pass. All QEMU/KVM runtime tests pass.

### Residual Risks

None identified. All changes are defensive and additive. The IPC fastpath
remains lock-free. The `diag` and `audit-tests` features are default-OFF and
run only at BSP bringup or explicit invocation.

---

**Audit verdict: `[PASS]`**
