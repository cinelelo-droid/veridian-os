//! Fuzz library for Phase 5: platform adapter parsing entry points.
//!
//! Includes the kernel platform model + adapter modules by #[path] so fuzz
//! targets exercise the exact ported code.

#![no_std]

#[macro_export]
macro_rules! serial_println {
    ($($arg:tt)*) => {{}};
}

// Directory-level #[path] (resolved from this crate's src/ to
// kernel/src/platform/; the nested inline `adapters` module then maps to
// kernel/src/platform/adapters/). The previous per-file paths
// (`../../../src/platform/X.rs` inside `mod platform`) were resolved against
// the non-existent src/platform/ and pointed one level short
// (kernel/tests/src/...), so this facade did not compile.
#[path = "../../../src/platform"]
pub mod platform {
    #![allow(dead_code)]
    #![allow(unused_imports)]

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

    pub const DEFAULT_MAX_NODES: usize = 512;
    pub const DEFAULT_MAX_RELATIONS: usize = 2048;

    pub mod adapters {
        #![forbid(unsafe_code)]
        #![allow(dead_code)]
        #![allow(unused_imports)]
        #![allow(clippy::all)]

        pub mod acpi;
        pub mod acpi_pci_device_routing;
        pub mod acpi_pci_dma;
        pub mod acpi_pci_msi;
        pub mod acpi_semantic;
        pub mod address_space;
        pub mod composition;
        pub mod contract;
        pub mod cursor;
        pub mod dtb;
        pub mod dtb_pci_device_routing;
        pub mod dtb_pci_dma;
        pub mod dtb_pci_msi;
        pub mod dtb_semantic;
        pub mod error;
        pub mod fragment;
        pub mod input;
        pub mod merge;
        pub mod pci_config;
        pub mod pci_device_routing;
        pub mod pci_dma;
        pub mod pci_enumeration;
        pub mod pci_extended_capabilities;
        pub mod pci_msi;
        pub mod semantic;
        pub mod demo;

        pub use crate::platform::adapters::acpi::*;
        pub use crate::platform::adapters::acpi_pci_device_routing::*;
        pub use crate::platform::adapters::acpi_pci_dma::*;
        pub use crate::platform::adapters::acpi_pci_msi::*;
        pub use crate::platform::adapters::acpi_semantic::*;
        pub use crate::platform::adapters::address_space::*;
        pub use crate::platform::adapters::composition::*;
        pub use crate::platform::adapters::contract::*;
        pub use crate::platform::adapters::cursor::*;
        pub use crate::platform::adapters::dtb::*;
        pub use crate::platform::adapters::dtb_pci_device_routing::*;
        pub use crate::platform::adapters::dtb_pci_dma::*;
        pub use crate::platform::adapters::dtb_pci_msi::*;
        pub use crate::platform::adapters::dtb_semantic::*;
        pub use crate::platform::adapters::error::*;
        pub use crate::platform::adapters::fragment::*;
        pub use crate::platform::adapters::input::*;
        pub use crate::platform::adapters::merge::*;
        pub use crate::platform::adapters::pci_config::*;
        pub use crate::platform::adapters::pci_device_routing::*;
        pub use crate::platform::adapters::pci_dma::*;
        pub use crate::platform::adapters::pci_enumeration::*;
        pub use crate::platform::adapters::pci_extended_capabilities::*;
        pub use crate::platform::adapters::pci_msi::*;
        pub use crate::platform::adapters::semantic::*;
    }
}
