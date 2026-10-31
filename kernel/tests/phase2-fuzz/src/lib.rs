//! Fuzz-facing lib for Phase 2: includes the PRODUCTION kernel platform
//! model + device broker by `#[path]` (same discipline as
//! kernel/tests/r01a-host and the sealed r02bi3ar2-fuzz harness — no copied
//! or rewritten logic). The `wiring` module (ACPI-dependent, needs the
//! kernel acpi tree) and the test-only `synthetic` adapters are not part of
//! the fuzz surface and are excluded here.

#![allow(dead_code)]

pub mod platform {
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

    pub mod broker;

    // Re-export surface identical to kernel/src/platform/mod.rs (minus
    // wiring/synthetic, which are not fuzzed).
    pub use builder::PlatformGraphBuilder;
    pub use canonical::{CanonicalNode, CanonicalRelation, CanonicalRelationKind, CanonicalSnapshot};
    pub use device_tree::{
        DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnit, IommuUnitId, PlatformDevice,
    };
    pub use error::{PlatformError, Result};
    pub use graph::{NodeIter, PlatformGraph, RelationIter};
    pub use id::{node_capacity_is_representable, GraphId, NodeId, MAX_REPRESENTABLE_NODE_SLOTS};
    pub use interrupt::{InterruptRouter, InterruptSource, PciBdf, Route, Vector};
    pub use node::{NodeKind, PlatformNode, SemanticKey, SemanticNode};
    pub use provenance::{FirmwareSource, Provenance};
    pub use query::FinalizedGraphView;
    pub use relation::{Relation, RelationKind};
    pub use topology::{CpuTopology, LogicalProcessor};

    /// Same alias as kernel/src/platform/mod.rs.
    pub type PlatformManifest<const MAX_NODES: usize, const MAX_RELATIONS: usize> =
        CanonicalSnapshot<MAX_NODES, MAX_RELATIONS>;

    /// Same values as kernel/src/platform/mod.rs.
    pub const DEFAULT_MAX_NODES: usize = 512;
    pub const DEFAULT_MAX_RELATIONS: usize = 2048;
}
