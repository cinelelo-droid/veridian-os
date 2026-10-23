//! Host-test mirror of the kernel Platform Model + adapters (Phase 5 C1).
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::all)]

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
#[path = "../../../../src/platform/provenance.rs"]
pub mod provenance;
#[path = "../../../../src/platform/query.rs"]
pub mod query;
#[path = "../../../../src/platform/relation.rs"]
pub mod relation;
#[path = "../../../../src/platform/topology.rs"]
pub mod topology;
#[path = "../../../../src/platform/validation.rs"]
pub mod validation;

// Broker: mount the PRODUCTION kernel/src/platform/broker/mod.rs itself, so
// its children (authority, broker, error, lifecycle, policy, registry,
// resource, session) are a single copy resolved exactly as in the kernel.
// The previous harness-local broker/mod.rs mounted each child *and* the
// production mod.rs as `broker_root`, which gave two distinct `authority`
// modules; since 2591d498a (phase19 19.17) `broker.rs` hands tokens to
// `crate::dma_domain`, which names the other copy, so it no longer typechecked.
#[path = "../../../../src/platform/broker/mod.rs"]
pub mod broker;

pub use builder::PlatformGraphBuilder;
pub use canonical::{CanonicalNode, CanonicalRelation, CanonicalRelationKind, CanonicalSnapshot};
pub use device_tree::{DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnit, IommuUnitId, PlatformDevice};
pub use error::{PlatformError, Result};
pub use graph::{NodeIter, PlatformGraph, RelationIter};
pub use id::{GraphId, MAX_REPRESENTABLE_NODE_SLOTS, NodeId, node_capacity_is_representable};
pub use interrupt::{InterruptRouter, InterruptSource, PciBdf, Route, Vector};
pub use node::{NodeKind, PlatformNode, SemanticKey, SemanticNode};
pub use provenance::{FirmwareSource, Provenance};
pub use query::FinalizedGraphView;
pub use relation::{Relation, RelationKind};
pub use topology::{CpuTopology, LogicalProcessor};

pub type PlatformManifest<const MAX_NODES: usize, const MAX_RELATIONS: usize> =
    CanonicalSnapshot<MAX_NODES, MAX_RELATIONS>;

/// Default max nodes (matches kernel/src/platform/mod.rs).
pub const DEFAULT_MAX_NODES: usize = 512;
/// Default max relations (matches kernel/src/platform/mod.rs).
pub const DEFAULT_MAX_RELATIONS: usize = 2048;

// Adapters module (always compiled in test harness — no feature gate)
pub mod adapters;
