//! R0.5 capability-rights policy note (Phase 12 step 12.4 / B3).
//!
//! **Doc-level only.** This module contains no constants, no capability
//! types, no syscall numbers, and no mint paths — per the phase-12
//! boundaries, none may exist before the architect ratifies R0.5. It
//! records the *intended* creation-rights model for `Vm` / `Vcpu` /
//! `GuestMemory` so the ratification checklist item "capability-mediated
//! creation rights defined in veridian-shared or a policy note" has a
//! written, reviewable target.
//!
//! # Rights vocabulary
//!
//! The policy is expressed over the existing `CapRights` vocabulary
//! (kernel `cap/capability.rs`: `READ`, `WRITE`, `EXECUTE`, `GRANT`,
//! `REVOKE`; mint is rights-masking only — a child never exceeds the
//! parent, enforced by `Capability::mint`). No new rights bits are
//! proposed.
//!
//! # Object → rights intent
//!
//! | Object | `READ` | `WRITE` | `GRANT` | `REVOKE` |
//! |---|---|---|---|---|
//! | `Vm` | inspect config/exit stats | create vCPUs, set intercept policy, inject interrupts | delegate Vm control to a sub-component (nested VMM) | destroy the VM (§1.5 ordering) |
//! | `Vcpu` | read register frame after exit | run/pause the vCPU, write entry state | delegate a single vCPU to a device-model thread | destroy the vCPU (before its Vm) |
//! | `GuestMemory` | enumerate mappings | map/unmap guest-physical ranges | grant a guest-physical window to a sub-component | unmap-all + free backing |
//!
//! `EXECUTE` carries no meaning for these objects (they are not
//! executable caps); a mint must not set it — the implementation phase
//! binds a per-type legal-rights mask (`Vm`/`Vcpu`/`GuestMemory` legal
//! set = `READ|WRITE|GRANT|REVOKE`).
//!
//! # Creation rights (who may create what)
//!
//! - `Vm::create` requires a capability to a **virtualization-authority
//!   source**: the intended parent is a `DmaDomain`/`Device`-family grant
//!   naming the virtualization feature (ADR-0005 least-privilege — the
//!   VMM component presents exactly the grant it was configured with).
//!   CPUID probing stays free (it reveals already-public feature bits);
//!   object creation is the gated step.
//! - `Vcpu::create` requires `WRITE` on the parent `Vm` cap.
//! - `GuestMemory::map` requires `WRITE` on the `Vm`'s memory object AND
//!   `WRITE` on every backing `Frame` cap — a VMM can only map memory it
//!   already owns; the guest gains no access to host pages it was not
//!   granted (composes with the ADR-0005 grant discipline).
//! - Interrupt injection (`Vm::inject_interrupt`) requires `WRITE` on the
//!   `Vm` — injection is a control-plane operation, not a data read.
//!
//! # Composition with existing law
//!
//! - Revocation is CDT-mediated and free-first-ordering is forbidden:
//!   minted Vm-family children die with their parent's subtree — a
//!   delegated vCPU cannot outlive the `Vm` it was minted from.
//! - The §1.5 teardown ordering law (vCPUs → VM → memory) is enforced by
//!   the object-free order, not by rights; see the R0_5 §8.4 composition
//!   audit for where the current `destroy_cspace`/`SYS_PROCESS_EXIT`/
//!   `PENDING_EXIT_VSPACES` path can and cannot express it.
//!
//! **Status: UNRATIFIED policy note** — the rights model above is a
//! design target for the architect's ratification verdict, not an
//! implemented surface.
