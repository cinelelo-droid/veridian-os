//! R0.6 IOMMU / DMA-domain policy note (Phase 15 step 15.3 / A3).
//!
//! **UNRATIFIED.** This module contains no constants, no capability types, no
//! syscall numbers, no rights bits, and no runtime paths. It records the
//! *intended* rights and lifecycle vocabulary for a future `DmaDomain`-family
//! object, so the Phase-16 design document has a written, reviewable target.
//! All concrete decisions (new cap type, syscall numbers, rights masks,
//! teardown rank) are deferred to the architect and are NOT ratified here.
//!
//! See `docs/ring0/R0_6_AMDV_I_AUDIT.md` for the evidence that motivates each
//! option, and `docs/ring0/THREAT_MODEL.md` for the DMA attack-surface
//! subsection added in Phase 15.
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
//! # Candidate rights vocabulary (for the design phase)
//!
//! | Object | `READ` | `WRITE` | `GRANT` | `REVOKE` |
//! |---|---|---|---|---|
//! | `DmaDomain` (proposed) | inspect mappings / fault log | map/unmap authorized IOVA ranges, attach device | delegate a sub-range or a device window | destroy the domain, unmap all, quiesce and quarantine |
//! | `DmaBuffer` (proposed) | read backing range | write backing range | grant a sub-range to a domain | revoke pinning |
//!
//! `EXECUTE` carries no meaning for these objects; a mint must not set it.
//! The implementation phase would bind a per-type legal-rights mask, as was
//! done for the R0.5 `Vm` family.
//!
//! # Creation rights (candidate, not ratified)
//!
//! - `DmaDomain::create` (or the equivalent syscall) should require a
//!   capability to a device-family or virtualization-authority source: either
//!   the existing `CapType::VirtioDevice` grant or a future dedicated
//!   `DmaDomain` cap. The R0.5 principle (ADR-0005) is that CPUID-style
//!   discovery is free, but object creation is gated.
//! - `DmaMapping::map` would require `WRITE` on the `DmaDomain` and `WRITE` on
//!   every backing `Frame` cap, so a driver can only map memory it already owns.
//! - `DmaMapping::unmap` would require `WRITE` on the `DmaDomain`.
//! - Device attach would require a broker-issued `DmaDomainAuthority` or an
//!   equivalent platform ownership check (see DQ-5 in the audit document).
//!
//! # Lifecycle rules for a future DMA domain (candidate)
//!
//! These are the policy half of the questions the audit leaves open. They
//! mirror the language of `r05_vm_policy.rs` but are explicitly **not**
//! ratified.
//!
//! - **Delegation never pins.** A delegated `DmaDomain` cap is a CDT child of
//!   the delegating cap; teardown revokes the whole subtree in one phase. The
//!   delegate's authority dies in-scope.
//! - **Who outlives whom.** A `DmaDomain` object outlives a cap only until its
//!   last valid CDT reference is gone. The kernel-owned `IommuManager` entry is
//!   an object index, not a CPtr.
//! - **In-flight drain.** A device mid-DMA is live bus state, not a cap. Before
//!   the domain can be freed, the implementation must quiesce the device (e.g.,
//!   disable bus-mastering or complete in-flight transactions) and flush the
//!   IOTLB. This is the DMA analogue of the R0.5 §9.4 park gate.
//! - **Fail-closed on hardware teardown failure.** If IOTLB flush or device
//!   detachment fails, the domain must move to a quarantined state rather than
//!   be reclaimed. This mirrors R0.5 §9.6.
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
//! The Phase-16 design doc must decide whether `DmaDomain` is a separate typed
//! object with its own §9 rank, a broker-internal resource attached to a
//! `Vm`/`VirtioDevice`, or both.
//!
//! **Status: UNRATIFIED policy skeleton** — the rights and lifecycle model
//! above is an input to the architect's Phase-16 design, not an implemented
//! surface.

// Intentionally no runtime code. This module exists only to carry the
// UNRATIFIED design vocabulary.
