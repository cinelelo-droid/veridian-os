//! Fuzz library for Phase 5: platform adapter parsing entry points.
//!
//! Includes the kernel platform model + adapter modules by #[path] so fuzz
//! targets exercise the exact ported code.

#![no_std]

#[macro_export]
macro_rules! serial_println {
    ($($arg:tt)*) => {{}};
}

pub mod platform {
    #![allow(dead_code)]
    #![allow(unused_imports)]

    #[path = "../../../src/platform/attributes.rs"]
    pub mod attributes;
    #[path = "../../../src/platform/builder.rs"]
    pub mod builder;
    #[path = "../../../src/platform/canonical.rs"]
    pub mod canonical;
    #[path = "../../../src/platform/device_tree.rs"]
    pub mod device_tree;
    #[path = "../../../src/platform/error.rs"]
    pub mod error;
    #[path = "../../../src/platform/graph.rs"]
    pub mod graph;
    #[path = "../../../src/platform/id.rs"]
    pub mod id;
    #[path = "../../../src/platform/interrupt.rs"]
    pub mod interrupt;
    #[path = "../../../src/platform/iommu_wiring.rs"]
    pub mod iommu_wiring;
    #[path = "../../../src/platform/memory.rs"]
    pub mod memory;
    #[path = "../../../src/platform/node.rs"]
    pub mod node;
    #[path = "../../../src/platform/provenance.rs"]
    pub mod provenance;
    #[path = "../../../src/platform/query.rs"]
    pub mod query;
    #[path = "../../../src/platform/relation.rs"]
    pub mod relation;
    #[path = "../../../src/platform/topology.rs"]
    pub mod topology;
    #[path = "../../../src/platform/validation.rs"]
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

        #[path = "../../../../src/platform/adapters/acpi.rs"]
        pub mod acpi;
        #[path = "../../../../src/platform/adapters/acpi_pci_device_routing.rs"]
        pub mod acpi_pci_device_routing;
        #[path = "../../../../src/platform/adapters/acpi_pci_dma.rs"]
        pub mod acpi_pci_dma;
        #[path = "../../../../src/platform/adapters/acpi_pci_msi.rs"]
        pub mod acpi_pci_msi;
        #[path = "../../../../src/platform/adapters/acpi_semantic.rs"]
        pub mod acpi_semantic;
        #[path = "../../../../src/platform/adapters/address_space.rs"]
        pub mod address_space;
        #[path = "../../../../src/platform/adapters/composition.rs"]
        pub mod composition;
        #[path = "../../../../src/platform/adapters/contract.rs"]
        pub mod contract;
        #[path = "../../../../src/platform/adapters/cursor.rs"]
        pub mod cursor;
        #[path = "../../../../src/platform/adapters/dtb.rs"]
        pub mod dtb;
        #[path = "../../../../src/platform/adapters/dtb_pci_device_routing.rs"]
        pub mod dtb_pci_device_routing;
        #[path = "../../../../src/platform/adapters/dtb_pci_dma.rs"]
        pub mod dtb_pci_dma;
        #[path = "../../../../src/platform/adapters/dtb_pci_msi.rs"]
        pub mod dtb_pci_msi;
        #[path = "../../../../src/platform/adapters/dtb_semantic.rs"]
        pub mod dtb_semantic;
        #[path = "../../../../src/platform/adapters/error.rs"]
        pub mod error;
        #[path = "../../../../src/platform/adapters/fragment.rs"]
        pub mod fragment;
        #[path = "../../../../src/platform/adapters/input.rs"]
        pub mod input;
        #[path = "../../../../src/platform/adapters/merge.rs"]
        pub mod merge;
        #[path = "../../../../src/platform/adapters/pci_config.rs"]
        pub mod pci_config;
        #[path = "../../../../src/platform/adapters/pci_device_routing.rs"]
        pub mod pci_device_routing;
        #[path = "../../../../src/platform/adapters/pci_dma.rs"]
        pub mod pci_dma;
        #[path = "../../../../src/platform/adapters/pci_enumeration.rs"]
        pub mod pci_enumeration;
        #[path = "../../../../src/platform/adapters/pci_extended_capabilities.rs"]
        pub mod pci_extended_capabilities;
        #[path = "../../../../src/platform/adapters/pci_msi.rs"]
        pub mod pci_msi;
        #[path = "../../../../src/platform/adapters/semantic.rs"]
        pub mod semantic;
        #[path = "../../../../src/platform/adapters/demo.rs"]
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
