//! # Platform Model (kernel port)
//!
//! Canonical, architecture-independent Platform Model for VeridianOS.
//!
//! Ported by adaptation (Path A) from the sealed sandbox crate
//! `veridian-platform-model` @ 9ebc6700944e100526195cfb71a94268105a908d
//! (PHASE2_SANDBOX_BASELINE). Per-file adaptation diffs live in
//! `kernel/logs/phase2/adaptation-diffs/`.
//!
//! ## Key properties (non-negotiable, preserved from the sandbox)
//!
//! - `#![forbid(unsafe_code)]` at this module root (kernel crate is no_std)
//! - Zero heap usage in production
//! - Fixed capacity at compile time
//! - Fully deterministic canonicalization
//! - Explicit error types, no panics on normal paths
//! - Portable identifiers (no `usize` in public data model)
//! - Typed handles (`NodeId`) with generation for stale detection
//!
//! The model is independent of ACPI, Device Tree, PCI, APIC/GIC, etc.
//! Adapters feed it. The sandbox `synthetic` adapters are test-only and are
//! NOT part of the kernel image (host harness mirrors them via `#[path]`).

#![forbid(unsafe_code)]

/// Capability bitflags and local property types (architecture class, device capabilities).
pub mod attributes;
/// Incremental construction of a validated [`PlatformGraph`].
pub mod builder;
/// Deterministic canonical snapshot of a finalized graph (semantic form, stable order).
pub mod canonical;
/// Strongly typed devices, IOMMU scopes, and the bounded static device tree.
pub mod device_tree;
/// Explicit error types for construction, validation, and query failures.
pub mod error;
/// Fixed-capacity platform graph storage and ownership of [`NodeId`]s.
pub mod graph;
/// Portable identifiers: [`GraphId`], [`NodeId`], and representable capacity bounds.
pub mod id;
/// Strongly typed interrupt sources, routes, and the bounded interrupt router.
pub mod interrupt;
/// Phase 3: deterministic materialization of firmware IOMMU units into the
/// model (all declared scopes expressed — R0.7 25.6 lifted the single-scope
/// reduction).
pub mod iommu_wiring;
mod memory;
/// Typed platform nodes (CPU, memory, device, interrupt controller) and semantic keys.
pub mod node;
/// R0.8 Phase 24.1: device-ownership storage (`owns(DeviceId, gen) -> OwningRoot`).
pub mod ownership;
/// Provenance metadata attached to nodes (firmware source, not part of semantic form).
pub mod provenance;
/// Read-only query view over a finalized graph.
pub mod query;
/// Typed relations between nodes and the compatibility matrix.
pub mod relation;
/// Fixed-capacity logical processor topology used by platform routing policy.
pub mod topology;
/// Structural validation, cycles, cardinality, memory overlap, and local properties.
pub mod validation;

// Re-exports for the public API (keep deliberately small)
pub use builder::PlatformGraphBuilder;
pub use canonical::{CanonicalNode, CanonicalRelation, CanonicalRelationKind, CanonicalSnapshot};
pub use device_tree::{
    AuthorityGrantClass, AuthorityRecord, DeclaredInterruptSource, DeviceId, DeviceResources,
    DeviceScope, DeviceTree, DeviceType, IommuIrState, IommuUnit, IommuUnitId, IrAttachDeny,
    MAX_PHYS_DENY_WINDOWS, MmioWindow, PciMsiCapabilityEvidence, PhysDenyWindow, PlatformDevice,
};
pub use ownership::OwnershipRecord;
pub use error::{PlatformError, Result};
pub use graph::{NodeIter, PlatformGraph, RelationIter};
pub use id::{GraphId, MAX_REPRESENTABLE_NODE_SLOTS, NodeId, node_capacity_is_representable};
pub use interrupt::{InterruptRouter, InterruptSource, PciBdf, Route, Vector};
pub use node::NodeKind;
pub use node::PlatformNode;
pub use node::SemanticKey;
pub use node::SemanticNode;
pub use provenance::{FirmwareSource, Provenance};
pub use query::FinalizedGraphView;
pub use relation::{Relation, RelationKind};
pub use topology::{CpuTopology, LogicalProcessor};

/// Kernel-facing alias: the deterministic, immutable canonical form produced by
/// consuming a finalized [`PlatformGraphBuilder`]. Phase 2 manifest type.
pub type PlatformManifest<const MAX_NODES: usize, const MAX_RELATIONS: usize> =
    CanonicalSnapshot<MAX_NODES, MAX_RELATIONS>;

/// Sandbox provenance for diagnostics (not part of model identity).
pub const SANDBOX_PROVENANCE: &str =
    "veridian-platform-model@9ebc6700944e100526195cfb71a94268105a908d";

/// Default compile-time node capacity used in documentation, examples, and fixtures.
pub const DEFAULT_MAX_NODES: usize = 512;

/// Default compile-time relation capacity used in documentation, examples, and fixtures.
pub const DEFAULT_MAX_RELATIONS: usize = 2048;

// Phase 2 S6: device broker (sandbox port)
pub mod broker;

/// SEC-02: the single definition of the declared reserved/MMIO window,
/// consumed by both the slot-20 carve and the §1.3 retype ownership
/// gate. Unconditional (no feature gate) so the default profile and the
/// host suite compile the same code.
pub mod reserved_window;

// Phase 2 S7: real ACPI/MADT wiring (new code, MERGE-MAP M3/M7).
#[cfg(feature = "r02b-i1-logical-topology")]
pub mod wiring;

// Phase 5 C1: platform adapter framework — firmware/discovery adapter boundaries
// (AdapterFragment -> merge_fragment -> compose_fragments -> PlatformGraphBuilder).
// Gated behind pci-program per C-11 (PCI symbols absent from default build).
// See kernel/docs/phase5/platform-adapters/PLAN.md for the gating rationale.
#[cfg(feature = "pci-program")]
pub mod adapters;
