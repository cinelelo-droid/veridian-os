//! Fuzz-facing lib for Phase 2: includes the PRODUCTION kernel platform
//! model + device broker by `#[path]` (same discipline as
//! kernel/tests/r01a-host and the sealed r02bi3ar2-fuzz harness — no copied
//! or rewritten logic). The `wiring` module (ACPI-dependent, needs the
//! kernel acpi tree) and the test-only `synthetic` adapters are not part of
//! the fuzz surface and are excluded here.

#![allow(dead_code)]

// ---------------------------------------------------------------------------
// Crate-root modules the mounted broker reaches since 2591d498a (phase19
// 19.17: `broker.rs::issue_dma_attachment(&crate::dma_domain::DmaDomainObject)`).
// The REAL kernel/src/dma_domain.rs and cap/capability.rs are mounted; only
// the two `crate::syscall` DMA error constants are restated, pinned against
// kernel/src/syscall/abi.rs by `syscall_shim_matches_abi`. Same shape as
// kernel/tests/phase5-platform-adapters.
// ---------------------------------------------------------------------------

#[path = "../../../src/dma_domain.rs"]
pub mod dma_domain;

#[path = "../../../src/cap"]
pub mod cap {
    pub mod capability;
}

pub mod syscall {
    pub const SYS_ERR_DMA_UNSUPPORTED: u64 = u64::MAX - 6;
    pub const SYS_ERR_DMA_DENIED: u64 = u64::MAX - 7;

    #[cfg(test)]
    mod tests {
        #[test]
        fn syscall_shim_matches_abi() {
            let abi = include_str!("../../../src/syscall/abi.rs");
            assert!(abi.contains("pub const SYS_ERR_DMA_UNSUPPORTED: u64 = u64::MAX - 6;"));
            assert!(abi.contains("pub const SYS_ERR_DMA_DENIED: u64 = u64::MAX - 7;"));
            assert_eq!(super::SYS_ERR_DMA_UNSUPPORTED, u64::MAX - 6);
            assert_eq!(super::SYS_ERR_DMA_DENIED, u64::MAX - 7);
        }
    }
}

// Directory-level #[path]: rustc resolves an inline module's per-file
// #[path] relative to the (non-existent) src/platform/ dir, which only
// worked on Windows or while the harness-local src/platform/broker/ existed.
#[path = "../../../src/platform"]
pub mod platform {
    #![forbid(unsafe_code)]
    #![allow(dead_code)]

    pub mod attributes;
    pub mod builder;
    pub mod canonical;
    pub mod device_tree;
    pub mod error;
    pub mod graph;
    pub mod id;
    pub mod interrupt;
    pub mod iommu_wiring;
    pub mod memory;
    pub mod node;
    pub mod provenance;
    pub mod query;
    pub mod relation;
    pub mod topology;
    pub mod validation;

    // Mount the PRODUCTION kernel/src/platform/broker/mod.rs itself, so its
    // child set (incl. `policy`, added by 9a7f03fe6 phase17) and re-exports
    // track the kernel exactly; the old harness-local mod.rs listed the
    // children by hand and went stale.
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
