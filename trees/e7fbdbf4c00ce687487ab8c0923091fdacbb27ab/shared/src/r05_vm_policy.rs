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
//! # Lifecycle rules for delegated objects (Phase 13 step 13.2)
//!
//! These rules complete the ordering law across CSpace boundaries; they
//! are the policy half of R0_5 §9.8 and cite ADR-0001 and ADR-0002.
//!
//! - **Delegation never pins.** A delegated Vm-family cap (minted into a
//!   sub-component's CSpace via `GRANT`) is always a CDT child of the
//!   delegating cap; the delegator's teardown revokes the whole subtree
//!   in one phase — the delegate's authority dies in-scope, with no
//!   foreign cooperation. A delegated cap does not extend the object's
//!   life.
//! - **Who outlives whom.** An object outlives a cap only until its last
//!   *valid* reference is gone: for Vm-family objects the reference
//!   predicate counts only caps whose CDT node is still valid
//!   (`CDT::is_valid`). A revoked-but-unswept slot in a delegate's CSpace
//!   is dead weight — it neither pins nor delays reclamation.
//! - **In-flight drain.** A delegate thread mid-`Vcpu::run()` is live CPU
//!   state, not a slot: revocation kills re-entry (the §9.4 entry
//!   contract revalidates the CDT node), the in-flight cycle is
//!   guaranteed to return on the guest's next exit — the runner is
//!   undeletable for the whole in-flight span (its TCB's `active_vcpu`
//!   trips the §9.4 delete-refusal whether the thread is on-CPU or
//!   preempted to `Ready`; R-13-1) — and the delegating teardown's
//!   park-gate refusal succeeds on retry. A `Vm` is therefore never
//!   freed while one of its vCPUs is `Entered`, regardless of which
//!   CSpace the runner's cap came from.
//! - **ADR-0001 consistency.** The lifecycle is tracked by `object_ref`
//!   and CDT node, never by CPtr — a CPtr is a slot address, not an
//!   object identity (ADR-0001). Persistent internal references
//!   (`vcpu_table` entries) are object indices, honoring ADR-0001's
//!   index-plus-generation rule; slot reuse in a delegate's CSpace after
//!   revocation is ordinary namespace semantics.
//! - **ADR-0002 consistency.** Revoking a delegated `GuestMemory` cap
//!   prevents future operations through it but does not unmap what was
//!   installed — the ADR-0002 boundary verbatim. Unlike the SharedFrame
//!   question ADR-0002 left open, guest-physical mappings are properties
//!   of the `GuestMemory` object's kernel-owned EPT/NPT tables, never
//!   materialized in the delegate's VSpace — so no per-mapping
//!   delegate-side unwind exists; reclamation is wholesale at
//!   `GuestMemory` free, which cannot run while any valid delegated cap
//!   references it.
//!
//! **Status: RATIFIED-AMENDED policy note** — the rights model above is
//! ratified by the architect's final verdict
//! (`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` §7.4, 2026-09-08,
//! including binding amendments A-13-1..3), not an implemented surface.
