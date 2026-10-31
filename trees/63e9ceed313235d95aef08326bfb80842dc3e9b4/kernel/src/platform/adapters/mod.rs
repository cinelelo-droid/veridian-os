//! # veridian-platform-adapters
//!
//! Firmware and discovery adapter boundaries for the Veridian platform model.
//!
//! ## Scope
//!
//! This crate defines:
//! - borrowed firmware input boundaries ([`AdapterInput`]);
//! - a safe endian-aware binary cursor ([`ByteCursor`]);
//! - fixed-capacity, heap-free adapter fragments
//!   ([`AdapterFragmentBuilder`] / [`AdapterFragment`]);
//! - fragment ownership via [`FragmentId`] / [`FragmentNodeId`];
//! - normalized relation intent that inherits the P1 matrix via
//!   [`AdapterRelationKind::accepts`];
//! - the static-dispatch adapter contract ([`PlatformDescriptionAdapter`])
//!   returning atomic [`AdapterOutput`];
//! - transactional fragment merge ([`merge_fragment`]) that copies a finalized
//!   base graph, applies a fragment, and returns a new finalized graph only on
//!   full success ([`FragmentMergeOutput`]);
//! - atomic multi-fragment composition ([`compose_fragments`]) with explicit
//!   deterministic source order and cross-fragment conflict arbitration
//!   ([`FragmentCompositionOutput`]);
//! - validated zero-copy ACPI table envelopes and catalogue discovery
//!   ([`acpi`], [`address_space`]);
//! - validated zero-copy DTB envelope/event parsing ([`dtb`]);
//! - selected semantic decoding of ACPI MADT/SRAT/GTDT/HPET/MCFG/IORT/DMAR/IVRS
//!   and foundational DT CPU/memory/interrupt/timer/PCI/IOMMU nodes
//!   ([`semantic`], [`acpi_semantic`], [`dtb_semantic`], [`pci_dma`]) with
//!   reverse-lookup source-object provenance;
//! - read-only PCI configuration snapshot enumeration
//!   ([`pci_config`], [`pci_enumeration`]) producing DeviceNodes, fabric buses,
//!   assigned-BAR evidence, standard capability evidence, and whole-host IOMMU
//!   inheritance from an R6 base graph;
//! - per-device PCI IOMMU route resolution as relation-only fragments
//!   ([`pci_device_routing`]) over R6/R7 evidence (P2-R8-A);
//! - PCI MSI/MSI-X routing authority contracts
//!   ([`pci_msi`]) for MSI domain locators, authority maps, and reports (P2-R9).
//!
//! ## Non-goals (this block)
//!
//! - No AML / DSDT / `_STA` / `_CRS` / `_MAT` decoding
//! - No PCI configuration writes, BAR sizing, or bus-number assignment
//! - No IOMMU configuration, page tables, invalidation queues, or VF enable
//! - No ATS / PRI / PASID / SR-IOV / ACS / ARI enable or programming
//! - No MSI/MSI-X enable, Message Address/Data programming, ITS/IMSIC/x86 IR table programming
//! - No direct PlatformNode emission from envelope parsers
//! - UEFI parsers
//! - In-place merge into a caller-owned builder
//! - Heap, `alloc`, `std` in production `src/`
//! - `unsafe` code

#![forbid(unsafe_code)]

/// Zero-copy ACPI RSDP and table catalogue discovery.
pub mod acpi;
/// ACPI per-device PCI IOMMU route resolution (P2-R8-A).
pub mod acpi_pci_device_routing;
/// ACPI MCFG / IORT / DMAR / IVRS PCI and IOMMU topology decoding (P2-R6).
pub mod acpi_pci_dma;
/// ACPI PCI MSI routing topology decoding (P2-R9).
pub mod acpi_pci_msi;
/// Selected ACPI MADT/SRAT/GTDT/HPET semantic decoding (CPU + NUMA + R5).
pub mod acpi_semantic;
/// Physical address-space provider for ACPI table mapping.
pub mod address_space;
/// Atomic multi-fragment composition with explicit deterministic source order.
pub mod composition;
/// Static-dispatch adapter contract and emission report.
pub mod contract;
/// Safe, endian-aware binary cursor over borrowed bytes.
pub mod cursor;
/// Zero-copy flattened Device Tree (DTB) envelope validation.
pub mod dtb;
/// Device Tree per-device PCI IOMMU route resolution (P2-R8-A).
pub mod dtb_pci_device_routing;
/// Device Tree PCI host / SMMUv3 / iommu-map topology decoding (P2-R6).
pub mod dtb_pci_dma;
/// Device Tree PCI MSI routing topology decoding (P2-R9).
pub mod dtb_pci_msi;
/// Foundational Device Tree CPU, memory, interrupt and timer semantic decoding.
pub mod dtb_semantic;
/// Explicit adapter and fragment error types.
pub mod error;
/// Fixed-capacity fragment builder, endpoints, and normalized relations.
pub mod fragment;
/// Borrowed firmware / discovery input boundary.
pub mod input;
/// Transactional merge of an immutable fragment into a new finalized graph.
pub mod merge;
/// Read-only PCI configuration space access contracts (P2-R7).
pub mod pci_config;
/// Per-device PCI IOMMU routing contracts (P2-R8-A).
pub mod pci_device_routing;
/// Stable PCI host and IOMMU semantic identity / authority map (P2-R6).
pub mod pci_dma;
/// Read-only PCI function enumeration and fabric hierarchy (P2-R7).
pub mod pci_enumeration;
/// Selected PCIe Extended Capability evidence (P2-R8-B).
pub mod pci_extended_capabilities;
/// Stable PCI MSI/MSI-X routing authority contracts (P2-R9).
pub mod pci_msi;
/// Traceable semantic source-object registry and adapter output.
pub mod semantic;

/// Contract demonstration adapter only — not a firmware format.
///
/// The `VPA0` byte layout used here is a test fixture for
/// [`contract::PlatformDescriptionAdapter`]. It is not ACPI, DTB, UEFI,
/// or any future stable ABI.
pub mod demo;

pub use acpi::{
    ACPI_DESCRIPTION_HEADER_LENGTH, ACPI_RSDP_V1_LENGTH, ACPI_RSDP_V2_MIN_LENGTH,
    AcpiDescriptionHeader, AcpiObjectId, AcpiRootKind, AcpiRsdp, AcpiSignature, AcpiTableCatalogue,
    AcpiTableEnvelope, discover_acpi_tables, parse_acpi_description_header, parse_acpi_rsdp,
};
pub use acpi_pci_device_routing::{
    AcpiPciDeviceRoutingConfig, MAX_DMAR_PATH_HOPS, PciFunctionKind, PciPathHop,
    classify_pci_function_from_r7, resolve_acpi_pci_device_iommu,
};
pub use acpi_pci_dma::{
    AcpiDmarStructure, AcpiDmarStructureIter, AcpiIortIdMapping, AcpiIortNode, AcpiIortNodeIter,
    AcpiIvrsStructure, AcpiIvrsStructureIter, iort_input_range,
};
pub use acpi_pci_msi::{AcpiPciMsiConfig, decode_acpi_pci_msi_semantics};
pub use acpi_semantic::{
    AcpiGtdtPlatformTimer, AcpiGtdtPlatformTimerIter, AcpiSemanticConfig, AcpiSemanticReport,
    AcpiSubtable, AcpiSubtableIter, decode_acpi_semantics,
};
pub use address_space::AcpiAddressSpace;
pub use composition::{
    CompositionConflictPolicy, CompositionReport, FragmentCompositionEntry,
    FragmentCompositionIndex, FragmentCompositionInput, FragmentCompositionOutput,
    FragmentCompositionStats, SourceOrderKey, compose_fragments,
};
pub use contract::{AdapterOutput, AdapterReport, PlatformDescriptionAdapter};
pub use cursor::ByteCursor;
pub use dtb::{
    DTB_HEADER_LENGTH, DTB_MAGIC, DtbDiscoveryReport, DtbEnvelope, DtbEvent, DtbEventIter,
    DtbHeader, DtbMemoryReservation, DtbMemoryReservationIter, DtbNode, DtbObjectId, DtbObjectKind,
    DtbProperty, FDT_BEGIN_NODE, FDT_END, FDT_END_NODE, FDT_NOP, FDT_PROP, parse_dtb_envelope,
};
pub use dtb_pci_device_routing::{DtbPciDeviceRoutingConfig, resolve_dtb_pci_device_iommu};
pub use dtb_pci_dma::DtbPciDomainPolicy;
pub use dtb_pci_msi::{DtbPciMsiConfig, decode_dtb_pci_msi_semantics};
pub use dtb_semantic::{
    DtbDecodedStatus, DtbInterruptEncodingKind, DtbMemoryAuthority, DtbSemanticConfig,
    DtbSemanticPropertyKind, DtbSemanticReport, decode_dtb_semantics,
};
pub use error::{AdapterError, Result};
pub use fragment::{
    AdapterFragment, AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId,
    FragmentNodeId, FragmentRelation, MAX_FRAGMENT_NODE_SLOTS, fragment_capacity_is_representable,
};
pub use input::AdapterInput;
pub use merge::{
    FragmentMergeOutput, FragmentNodeBinding, FragmentNodeMap, MergeReport, merge_fragment,
};
pub use pci_config::{PciBarKind, PciConfigAccess, PciConfigRequest, PciLocation};
pub use pci_device_routing::{
    PciDeviceRoutingMode, PciDeviceRoutingOutput, PciDeviceRoutingReport, PciRequesterId,
    PciRoutingEndpointKind, PciRoutingEvidenceRef, empty_routing_output,
    routing_output_from_fragment, validate_route_external_endpoint,
};
pub use pci_dma::{
    ACPI_STRUCTURE_DMAR_DEVICE_SCOPE, ACPI_STRUCTURE_DMAR_STRUCTURE,
    ACPI_STRUCTURE_IORT_ID_MAPPING, ACPI_STRUCTURE_IORT_NODE, ACPI_STRUCTURE_IVRS_DEVICE_ENTRY,
    ACPI_STRUCTURE_IVRS_STRUCTURE, ACPI_STRUCTURE_MCFG_ALLOCATION, ACPI_TAG_DMAR, ACPI_TAG_IORT,
    ACPI_TAG_IVRS, ACPI_TAG_MCFG, IommuAuthorityField, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, PCI_HOST_BUS_ID_BASE, PciConfigLayout,
    PciDmaMode, pci_host_bus_id, pci_host_bus_range,
};
pub use pci_enumeration::{
    PCI_FABRIC_BUS_ID_BASE, PCI_TAG_BAR_BASE, PCI_TAG_BUS, PCI_TAG_CAPABILITY_BASE,
    PCI_TAG_FUNCTION, PCI_TAG_HOST, PCI_TAG_IMPORTED_IOMMU, PciBarEvidenceMode,
    PciCapabilityDiscovery, PciClassCode, PciEnumerationConfig, PciEnumerationMode,
    PciEnumerationReport, PciIommuInheritance, empty_pci_enumeration_output,
    enumerate_pci_semantics, pci_fabric_bus_id, pci_fabric_bus_number,
};
pub use pci_extended_capabilities::{
    PCI_TAG_EXTENDED_CAPABILITY_BASE, PCI_TAG_RESIZABLE_BAR_ENTRY_BASE,
    PciExtendedCapabilityDiscovery, PciExtendedCapabilityHeader, PciExtendedCapabilitySnapshot,
    PciExtendedCapabilityVersionDisposition, PciResizableBarEntrySnapshot,
    classify_extended_capability_version,
};
pub use pci_msi::{
    ARM_MSI_DOMAIN_ID_BASE, MsiDomainPhysicalLocator, MsiDomainSemanticAuthorityMap,
    MsiDomainSemanticDescriptor, PciMsiRoutingMode, PciMsiSemanticOutput, PciMsiSemanticReport,
    RISCV_MSI_DOMAIN_ID_BASE, X86_MSI_DOMAIN_ID_BASE, compose_pci_msi_fragments,
    try_seed_source_object_map,
};
pub use semantic::{
    ACPI_TAG_GTDT, ACPI_TAG_HPET, ACPI_TAG_MADT, ACPI_TAG_SRAT, ACPI_TAG_SUBTABLE_BASE,
    DT_TAG_ANCESTOR, DT_TAG_CPU, DT_TAG_CPUS, DT_TAG_INTERRUPT_CONTROLLER, DT_TAG_MEMORY,
    DT_TAG_ROOT, DT_TAG_TIMER, INTERRUPT_DOMAIN_ARM_GIC_GLOBAL, INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
    INTERRUPT_DOMAIN_RISCV_LOCAL_BASE, INTERRUPT_DOMAIN_X86_IOAPIC_BASE,
    INTERRUPT_DOMAIN_X86_LOCAL_BASE, InterruptTimerMode, LOCAL_INTERRUPT_DOMAIN_INDEX_MAX,
    SemanticAdapterOutput, SemanticSourceObjectBinding, SemanticSourceObjectId,
    SemanticSourceObjectMap, SemanticSourceObjectOrigin, TIMER_ID_ARM_HYP_PHYSICAL,
    TIMER_ID_ARM_HYP_VIRTUAL, TIMER_ID_ARM_NONSECURE_PHYSICAL, TIMER_ID_ARM_SECURE_PHYSICAL,
    TIMER_ID_ARM_VIRTUAL, TIMER_ID_HPET_BASE, TIMER_ID_RISCV_SUPERVISOR, TimerFrequencyPolicy,
};
