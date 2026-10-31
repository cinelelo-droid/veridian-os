//! R0.6 IOMMU / DMA-domain policy note (Phase 16 step 16.3 / A3 sync).
//!
//! This module contains no constants, no capability types, no syscall numbers,
//! no rights bits, and no runtime paths. It records the rights and lifecycle
//! vocabulary for a future `DmaDomain`-family object, synchronized with the
//! Phase-16 design document `docs/ring0/R0_6_IOMMU_DESIGN.md`, which is
//! **RATIFIED-AMENDED** (architect verdict 2026-09-09; verdict lands clause
//! A-16-5). Ratification is at design level only: nothing here allocates ABI
//! numbers or lands runtime paths.
//!
//! See `docs/ring0/R0_6_IOMMU_DESIGN.md` for the resolved design questions
//! (DQ-1..5), the named A16-D-x decisions, and the final F-15-x disposition.
//! See `docs/ring0/R0_6_AMDV_I_AUDIT.md` for the audit evidence that motivates
//! the design, and `docs/ring0/THREAT_MODEL.md` for the DMA attack-surface.
//!
//! # Why DMA domain is not a `Vm`
//!
//! A `DmaDomain` is a kernel object that owns a second-level page-table root
//! (IOVA → HPA) and a set of device-to-domain assignments. It is *not* a guest
//! address space (the guest owns `GuestMemory` and the VMM owns the `Vm`), and
//! it is *not* a vCPU execution context. The lifecycle is therefore different
//! from `Vm`/`Vcpu`/`GuestMemory` in at least three ways:
//!
//!   1. The "in-flight" gate is not a vCPU `Entered` latch; it is a set of
//!      possible device DMA transactions in flight on the bus.
//!   2. The hardware back-pressure mechanism is an IOTLB invalidation command,
//!      not a VM-exit.
//!   3. The failure mode for a stuck translation is a DMA fault, not a guest
//!      page fault, so the recovery contract may need a Ring-3 owner or a
//!      quarantine action.
//!
//! The policy note below uses the existing `CapRights` vocabulary
//! (`READ|WRITE|GRANT|REVOKE`, `kernel/src/cap/capability.rs` and
//! `shared/src/r05_vm_policy.rs`). No new rights bits are proposed.
//!
//! # Rights vocabulary (synchronized with A16-D-4)
//!
//! | Object | `READ` | `WRITE` | `GRANT` | `REVOKE` |
//! |---|---|---|---|---|
//! | `DmaDomain` (proposed, A16-D-1) | inspect state, mappings, fault log | map/unmap authorized IOVA ranges, attach/detach device, quiesce | delegate a sub-range or a device window (A16-D-1) | destroy/quiesce the domain, unmap all, quarantine |
//! | `DmaBuffer` (proposed, A16-D-2, optional/deferred) | read backing range | write backing range | grant a sub-range to a domain | revoke pinning |
//!
//! `EXECUTE` carries no meaning for these objects; a mint must not set it.
//! The implementation phase would bind a per-type legal-rights mask, as was
//! done for the R0.5 `Vm` family.
//!
//! # Creation rights (synchronized with A16-D-3 + advisory §2.3)
//!
//! - `DmaDomain::create` (or the equivalent syscall, A16-D-1) should require a
//!   capability to a device-family or virtualization-authority source: the
//!   existing `CapType::VirtioDevice` grant or a `CapType::Vm` cap with the
//!   appropriate authority. The R0.5 principle (ADR-0005) is that CPUID-style
//!   discovery is free, but object creation is gated.
//! - Creation is not mint-once; it is bounded by the `DmaDomain` registry
//!   capacity. A `CapacityFull` error is fail-closed.
//! - Revocation of the source cap (e.g., the `VirtioDevice` or `Vm` cap)
//!   revokes every child `DmaDomain` cap via the CDT subtree.
//!
//! # Mapping rights (synchronized with A16-D-5, R-16-4)
//!
//! - `DmaMapping::map` requires `WRITE` on the `DmaDomain` and, on each
//!   backing `Frame` cap, a right that matches the requested DMA permissions:
//!   `READ` on the `Frame` for device-readable mappings, `WRITE` on the `Frame`
//!   for device-writable mappings. `GRANT` on a `Frame` authorizes delegating
//!   the *right to map* that frame, not the mapping itself.
//! - `DmaMapping::unmap` requires `WRITE` on the `DmaDomain`.
//! - Device attach requires a broker-issued `DmaDomainAuthority` or an
//!   equivalent platform ownership check (A16-D-12). See `R0_6_IOMMU_DESIGN.md`
//!   §6 for the Track-A precondition contract.
//!
//! # Lifecycle rules for a future DMA domain (synchronized with A16-D-6,7)
//!
//! These are the policy half of the R0.6 design. They mirror the language of
//! `r05_vm_policy.rs` but are explicitly **not** ratified.
//!
//! - **Delegation never pins.** A delegated `DmaDomain` cap is a CDT child of
//!   the delegating cap; teardown revokes the whole subtree in one phase. The
//!   delegate's authority dies in-scope.
//! - **Who outlives whom.** A `DmaDomain` object outlives a cap only until its
//!   last valid CDT reference is gone. The kernel-owned `IommuManager` entry is
//!   an object index, not a CPtr.
//! - **No explicit destroy syscall.** Destruction is the ratified R0.5
//!   no-destroy-verb path: a `CNode::revoke` on the `DmaDomain` cap revokes
//!   the CDT subtree and the §9-composed teardown pass reclaims the object.
//!   `SYS_DMA_DOMAIN_QUIESCE` is the explicit cooperative pre-verb.
//! - **In-flight drain (kernel-enforced).** A device mid-DMA is live bus state,
//!   not a cap. Before the domain can be freed, the kernel must quiesce the
//!   device: re-point the device DTE/context to the blocked table, issue a
//!   domain-scoped IOTLB invalidation, and poll a bounded completion. The
//!   caller's bus-master stop may cooperate but is not the gate. This is the
//!   DMA analogue of the R0.5 §9.4 park gate (A16-D-7, R-16-3).
//! - **Destroy preflight is refuse-with-zero-mutation.** The §9 teardown pass
//!   checks the domain state; if it is not `Quiesced`, the pass refuses and
//!   leaves the object unchanged. The caller must call `quiesce` and retry
//!   (R-16-1).
//! - **Fail-closed on hardware teardown failure.** If IOTLB flush or device
//!   detachment fails, the domain must move to a `Quarantined` state rather
//!   than be reclaimed. This mirrors R0.5 §9.6 and the F-14-A lesson
//!   (A16-D-8).
//! - **Fault default.** A DMA fault quarantines the domain on the first fault.
//!   The kernel first re-points the faulting device DTE/context to the blocked
//!   table, then flushes the IOTLB, then logs the fault, then clears the fault
//!   record. `Quarantined` is terminal for active use. The recovery path is
//!   revoke the cap and recreate — teardown accepts `Quiesced`, or
//!   `Quarantined` *with containment confirmed* (device re-point + IOTLB flush
//!   completed); a `Quarantined` domain without confirmed containment is kept
//!   as a bounded leak, never freed (A16-D-8, A16-D-9, A-16-5).
//! - **Invalidation scope.** IOTLB invalidation is per-domain and, where the
//!   hardware supports it, per-IOVA. Global flush is a fallback (A16-D-11).
//! - **Interrupt remapping.** Device assignment to a `DmaDomain` requires IOMMU
//!   interrupt remapping to be enabled and the device entered in the IR table.
//!   The broker-mediated G3 fixed DMA window is a documented, host-gated bypass
//!   (A16-D-10).
//! - **ADR-0001 consistency.** The lifecycle is tracked by `object_ref` and
//!   CDT node, never by CPtr.
//! - **ADR-0002 consistency.** Revoking a delegated `DmaDomain` cap prevents
//!   future operations through it; it does not by itself unmap what was
//!   installed. Reclamation is wholesale at `DmaDomain` free, which cannot run
//!   while any valid delegated cap references it.
//!
//! # Relationship to `r05_vm_policy.rs`
//!
//! The R0.5 Vm family and the proposed R0.6 DMA family are siblings under the
//! same capability fabric, not nested objects. A `Vm` may *use* a `DmaDomain`
//! for passthrough, but a `DmaDomain` is not a child of a `Vm` by construction.
//! The teardown rank proposal is `Vcpu -> Vm -> DmaDomain -> GuestMemory ->
//! residual`, placing `DmaDomain` before `GuestMemory` so that IOMMU mappings
//! are removed before a `GuestMemory` free could drop `Frame` references
//! (A16-D-6).
//!
//! **Status: policy skeleton synchronized to the RATIFIED-AMENDED R0.6
//! design** — the rights and lifecycle model above is the ratified design
//! vocabulary, not an implemented surface.

// Intentionally no runtime code. This module exists only to carry the
// ratified design vocabulary.
