# A-SEC01-IRQ11 — internal INTx mask commit serialization

Record-class correction for F-IRQ-11. This records watched implementation
drift; it allocates no syscall, error, capability type or register/wire field.
The existing success and refusal alphabets and authority checks are unchanged.

The four post-reap callers delegate their INTx mask to one helper. It excludes
local interrupts and holds BOUND_INTERRUPTS across both the unbound decision
and the IOAPIC write. The ordering is the existing BIND ordering: registry
before IOAPIC; neither the helper nor its callback takes CAP_SPACE or CDT.
The dead-notification drain uses the same commit. Surviving shared bindings
suppress the mask; out-of-range/MSI numbers keep their separate path.

The optional sec01-irq11-selftest profile is boot diagnostics only. It uses a
temporary registry fixture, reads the actual IOAPIC mask bit and restores the
original RTE before halting. It does not change the served syscall profile.

## Surface touched

- `kernel/src/syscall/mod.rs`: body SYS_CNODE_REVOKE, body SYS_INTERRUPT_BIND,
  body SYS_INTERRUPT_MSI_BIND, body SYS_IRQ_CONTROL. Only the caller-side
  post-reap mask implementation changes; args, results and rights stay fixed.
- `kernel/src/syscall/abi.rs`: fn mask_unbound_irq_line (pub(crate), bare-metal
  only) and fn irq11_native_self_test (pub(crate), diagnostic feature only).
  Internal helpers, with no Ring 3 entry or public data layout.
