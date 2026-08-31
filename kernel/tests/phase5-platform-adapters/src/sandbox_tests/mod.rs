//! Sandbox test modules (re-rooted from platform-adapters-sandbox tests/).
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::all)]

#[path = "../../tests_src/acpi_catalogue.rs"]
mod acpi_catalogue;
#[path = "../../tests_src/acpi_dmar.rs"]
mod acpi_dmar;
#[path = "../../tests_src/acpi_interrupts.rs"]
mod acpi_interrupts;
#[path = "../../tests_src/acpi_iort.rs"]
mod acpi_iort;
#[path = "../../tests_src/acpi_ivrs.rs"]
mod acpi_ivrs;
#[path = "../../tests_src/acpi_mcfg.rs"]
mod acpi_mcfg;
#[path = "../../tests_src/acpi_numa.rs"]
mod acpi_numa;
#[path = "../../tests_src/acpi_pci_device_routing.rs"]
mod acpi_pci_device_routing;
#[path = "../../tests_src/acpi_pci_msi.rs"]
mod acpi_pci_msi;
#[path = "../../tests_src/acpi_rsdp.rs"]
mod acpi_rsdp;
#[path = "../../tests_src/acpi_semantic.rs"]
mod acpi_semantic;
#[path = "../../tests_src/acpi_timers.rs"]
mod acpi_timers;
#[path = "../../tests_src/adapter_contract.rs"]
mod adapter_contract;
#[path = "../../tests_src/composition_conflicts.rs"]
mod composition_conflicts;
#[path = "../../tests_src/composition_order.rs"]
mod composition_order;
#[path = "../../tests_src/composition_resolution.rs"]
mod composition_resolution;
#[path = "../../tests_src/corpus_acceptance.rs"]
mod corpus_acceptance;
#[path = "../../tests_src/cursor.rs"]
mod cursor;
#[path = "../../tests_src/deterministic_mutation.rs"]
mod deterministic_mutation;
#[path = "../../tests_src/dtb_header.rs"]
mod dtb_header;
#[path = "../../tests_src/dtb_interrupts.rs"]
mod dtb_interrupts;
#[path = "../../tests_src/dtb_iommu.rs"]
mod dtb_iommu;
#[path = "../../tests_src/dtb_pci.rs"]
mod dtb_pci;
#[path = "../../tests_src/dtb_pci_device_routing.rs"]
mod dtb_pci_device_routing;
#[path = "../../tests_src/dtb_pci_iommu.rs"]
mod dtb_pci_iommu;
#[path = "../../tests_src/dtb_pci_msi.rs"]
mod dtb_pci_msi;
#[path = "../../tests_src/dtb_reservations.rs"]
mod dtb_reservations;
#[path = "../../tests_src/dtb_semantic.rs"]
mod dtb_semantic;
#[path = "../../tests_src/dtb_structure.rs"]
mod dtb_structure;
#[path = "../../tests_src/dtb_timers.rs"]
mod dtb_timers;
#[path = "../../tests_src/final_cross_architecture_acceptance.rs"]
mod final_cross_architecture_acceptance;
#[path = "../../tests_src/fragment_cycles.rs"]
mod fragment_cycles;
#[path = "../../tests_src/fragment_nodes.rs"]
mod fragment_nodes;
#[path = "../../tests_src/fragment_relations.rs"]
mod fragment_relations;
#[path = "../../tests_src/host_mutation_campaign.rs"]
mod host_mutation_campaign;
#[path = "../../tests_src/interrupt_timer_ids.rs"]
mod interrupt_timer_ids;
#[path = "../../tests_src/interrupt_timer_reconciliation.rs"]
mod interrupt_timer_reconciliation;
#[path = "../../tests_src/iommu_authority.rs"]
mod iommu_authority;
#[path = "../../tests_src/merge_failures.rs"]
mod merge_failures;
#[path = "../../tests_src/merge_relations.rs"]
mod merge_relations;
#[path = "../../tests_src/merge_success.rs"]
mod merge_success;
#[path = "../../tests_src/msi_domain_authority.rs"]
mod msi_domain_authority;
#[path = "../../tests_src/pci_bars.rs"]
mod pci_bars;
#[path = "../../tests_src/pci_bridges.rs"]
mod pci_bridges;
#[path = "../../tests_src/pci_capabilities.rs"]
mod pci_capabilities;
#[path = "../../tests_src/pci_config_access.rs"]
mod pci_config_access;
#[path = "../../tests_src/pci_device_capabilities.rs"]
mod pci_device_capabilities;
#[path = "../../tests_src/pci_device_iommu.rs"]
mod pci_device_iommu;
#[path = "../../tests_src/pci_device_routing.rs"]
mod pci_device_routing;
#[path = "../../tests_src/pci_device_routing_reconciliation.rs"]
mod pci_device_routing_reconciliation;
#[path = "../../tests_src/pci_enumeration.rs"]
mod pci_enumeration;
#[path = "../../tests_src/pci_enumeration_reconciliation.rs"]
mod pci_enumeration_reconciliation;
#[path = "../../tests_src/pci_extended_capabilities.rs"]
mod pci_extended_capabilities;
#[path = "../../tests_src/pci_functions.rs"]
mod pci_functions;
#[path = "../../tests_src/pci_host_ids.rs"]
mod pci_host_ids;
#[path = "../../tests_src/pci_iommu_reconciliation.rs"]
mod pci_iommu_reconciliation;
#[path = "../../tests_src/pci_msi_composition.rs"]
mod pci_msi_composition;
#[path = "../../tests_src/pci_msi_reconciliation.rs"]
mod pci_msi_reconciliation;
#[path = "../../tests_src/pci_msi_routing.rs"]
mod pci_msi_routing;
#[path = "../../tests_src/public_api_freeze.rs"]
mod public_api_freeze;
#[path = "../../tests_src/semantic_reconciliation.rs"]
mod semantic_reconciliation;
#[path = "../../tests_src/semantic_source_objects.rs"]
mod semantic_source_objects;
#[path = "../../tests_src/golden_vector_g3.rs"]
mod golden_vector_g3;
#[path = "../../tests_src/fail_closed_negatives.rs"]
mod fail_closed_negatives;
