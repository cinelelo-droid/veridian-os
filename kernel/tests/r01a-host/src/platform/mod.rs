//! Host-test mirror of the kernel Platform Model port (Phase 2, S4).
//!
//! Includes the PRODUCTION kernel sources by `#[path]` (same discipline as the
//! existing cap/acpi includes in this harness) so host tests exercise the exact
//! code compiled into the kernel image. The kernel module root
//! (`kernel/src/platform/mod.rs`) keeps `#![forbid(unsafe_code)]`; that
//! attribute is restated here so the constraint binds in this compilation too.
//!
//! The sandbox `synthetic` adapters are test-only and therefore live HERE (not
//! in the kernel image): `synthetic/` below is the sed-adapted copy of the
//! sealed sandbox `src/synthetic/` @ 9ebc6700944e100526195cfb71a94268105a908d.

#![forbid(unsafe_code)]
#![allow(dead_code)]

#[path = "../../../../src/platform/attributes.rs"]
pub mod attributes;
#[path = "../../../../src/platform/builder.rs"]
pub mod builder;
#[path = "../../../../src/platform/canonical.rs"]
pub mod canonical;
#[path = "../../../../src/platform/device_tree.rs"]
pub mod device_tree;
#[path = "../../../../src/platform/error.rs"]
pub mod error;
#[path = "../../../../src/platform/graph.rs"]
pub mod graph;
#[path = "../../../../src/platform/id.rs"]
pub mod id;
#[path = "../../../../src/platform/interrupt.rs"]
pub mod interrupt;
#[path = "../../../../src/platform/iommu_wiring.rs"]
pub mod iommu_wiring;
#[path = "../../../../src/platform/memory.rs"]
pub mod memory;
#[path = "../../../../src/platform/node.rs"]
pub mod node;
/// R0.8 Phase 24.1/24.2: device-ownership + cap-binding storage.
#[path = "../../../../src/platform/ownership.rs"]
pub mod ownership;
/// SEC-02: the single definition of the declared reserved/MMIO window,
/// consumed by the slot-20 carve and by the §1.3 retype ownership gate.
#[path = "../../../../src/platform/reserved_window.rs"]
pub mod reserved_window;
#[path = "../../../../src/platform/provenance.rs"]
pub mod provenance;
#[path = "../../../../src/platform/query.rs"]
pub mod query;
#[path = "../../../../src/platform/relation.rs"]
pub mod relation;
/// Sandbox synthetic adapters (test-only; not part of the kernel image).
pub mod synthetic;
#[path = "../../../../src/platform/topology.rs"]
pub mod topology;
#[path = "../../../../src/platform/validation.rs"]
pub mod validation;

// Re-export surface identical to kernel/src/platform/mod.rs
pub use builder::PlatformGraphBuilder;
pub use canonical::{CanonicalNode, CanonicalRelation, CanonicalRelationKind, CanonicalSnapshot};
pub use device_tree::{
    AuthorityGrantClass, AuthorityRecord, DeviceId, DeviceResources, DeviceScope, DeviceTree,
    DeviceType, IommuIrState, IommuUnit, IommuUnitId, IrAttachDeny, MmioWindow, PlatformDevice,
};
pub use error::{PlatformError, Result};
pub use graph::{NodeIter, PlatformGraph, RelationIter};
pub use id::{node_capacity_is_representable, GraphId, NodeId, MAX_REPRESENTABLE_NODE_SLOTS};
pub use interrupt::{InterruptRouter, InterruptSource, PciBdf, Route, Vector};
pub use node::{NodeKind, PlatformNode, SemanticKey, SemanticNode};
pub use ownership::OwnershipRecord;
pub use provenance::{FirmwareSource, Provenance};
pub use query::FinalizedGraphView;
pub use relation::{Relation, RelationKind};
pub use topology::{CpuTopology, LogicalProcessor};

/// See kernel/src/platform/mod.rs (same alias).
pub type PlatformManifest<const MAX_NODES: usize, const MAX_RELATIONS: usize> =
    CanonicalSnapshot<MAX_NODES, MAX_RELATIONS>;

/// Same values as kernel/src/platform/mod.rs ( consts live in the kernel module
/// root, which is not itself path-included here).
pub const SANDBOX_PROVENANCE: &str =
    "veridian-platform-model@9ebc6700944e100526195cfb71a94268105a908d";
/// Default compile-time node capacity (see kernel/src/platform/mod.rs).
pub const DEFAULT_MAX_NODES: usize = 512;
/// Default compile-time relation capacity (see kernel/src/platform/mod.rs).
pub const DEFAULT_MAX_RELATIONS: usize = 2048;

/// Device broker mirror (production sources by #[path]; sandbox tests mounted as child).
pub mod broker;

/// Phase 2 S7: real-MADT wiring (production sources by #[path]).
#[path = "../../../../src/platform/wiring.rs"]
pub mod wiring;
