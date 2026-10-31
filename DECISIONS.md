# VeridianOS Architecture Decision Records (ADR)

## ADR-0001: CPTR Identity and Slot Reuse
- **Status**: RATIFIED
- **Context**: Capability pointers (CPTR) index into a thread's CSpace. Slot reclamation must not leave dangling or ambiguous references.
- **Decision**: Capability slots are recycled only after derivations are cleared in the CDT. Removing a capability from a CNode slot replaces the entry with `None`.

## ADR-0002: SharedFrame Lifecycle
- **Status**: RATIFIED
- **Context**: Inter-process communication and shared memory mappings require explicit synchronization between page tables and capability references.
- **Decision**: SharedFrame capabilities retain an explicit reference count in their underlying kernel object. De-mapping a frame updates page tables synchronously; freeing memory requires all capability derivation references to reach zero.

## ADR-0003: MADT-Driven SMP Bootstrap
- **Status**: RATIFIED
- **Context**: Multiprocessor initialization must reliably discover all online and enabled AP cores across diverse hypervisors (KVM, QEMU) and bare metal.
- **Decision**: AP cores are discovered strictly via ACPI MADT Local APIC tables. Bootstrap proceeds via INIT-SIPI-SIPI sequences with per-core linearizable barrier handoffs.

## ARCH-DECISION-2: Component Manifest Scaffolding, F-16 Hard Gate, and INV-SYM
- **Status**: RATIFIED (architect, 2026-09-02)
- **Context**: Phase 6 introduces native multi-component wiring and replaces hardcoded boot paths.
- **Decisions**:
  1. **F-16 Hard Gate**: Enforce `validate_rights_subset(child, parent)` on the grant declaration path in `consume()` (fail-closed at declaration). `Capability::mint` retains rights masking as defense-in-depth.
  2. **C-10 cfg-split identity**: Component wiring remains opt-in under the `component-manifest` cargo feature; default binary without features maintains zero new symbols.
  3. **Multi-Component Model**: Introduce bounded `no_std` types (`Identity`, `CapGrantSet`, `RuntimeSpec`, `IsolationPolicy`, `BootSpec`) with `MAX_COMPONENTS = 32`.
  4. **INV-SYM**: Device broker provides symmetric capability interfaces for native drivers and virtualization domains.
