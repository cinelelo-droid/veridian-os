//! Integration tests for singular cardinality and MultipleParentsForbidden (P1-R2B).
//!
//! Covers all acceptance cases from Implementar.md section 12.
//! These tests must remain green; cardinality must not regress other behaviors.

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::error::PlatformError;
use crate::platform::node::PlatformNode;
use crate::platform::provenance::Provenance;
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::GraphId;

/// Minimal provenance for tests.
fn p() -> Provenance {
    Provenance::synthetic(0, 0)
}

fn make_cpu(variant: u64) -> PlatformNode {
    PlatformNode::Cpu(crate::platform::node::CpuNode::new(
        0,
        variant,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p(),
    ))
}

fn make_numa(variant: u32) -> PlatformNode {
    PlatformNode::Numa(crate::platform::node::NumaNode {
        domain_id: variant,
        enabled: EnabledState::Enabled,
        provenance: p(),
    })
}

fn make_device(variant: u32) -> PlatformNode {
    PlatformNode::Device(crate::platform::node::DeviceNode::new(
        DeviceClass::Network,
        DeviceLocator::Virtual {
            transport: 1,
            identifier: variant as u64,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    ))
}

fn make_bus(variant: u32) -> PlatformNode {
    PlatformNode::Bus(crate::platform::node::BusNode {
        bus_id: variant,
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: false,
        provenance: p(),
    })
}

fn make_firmware(variant: u32) -> PlatformNode {
    PlatformNode::Firmware(crate::platform::node::FirmwareNode {
        source: crate::platform::provenance::FirmwareSource::Acpi,
        source_instance: 0,
        source_object: variant as u64,
        object_tag: 0x41435049, // 'ACPI'
        provenance: p(),
    })
}

fn make_iommu(variant: u32) -> PlatformNode {
    PlatformNode::Iommu(crate::platform::node::IommuUnitNode {
        unit_id: variant,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: false,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    })
}

fn make_memory(variant: u32) -> PlatformNode {
    PlatformNode::MemoryRegion(crate::platform::node::MemoryRegionNode::new(
        (variant as u64) * 0x1000,
        0x1000,
        MemoryKind::Usable,
        MemoryAttributes::empty(),
        p(),
    ))
}

fn make_interrupt_domain(variant: u32) -> PlatformNode {
    PlatformNode::InterruptDomain(crate::platform::node::InterruptDomainNode {
        domain_id: variant,
        class: InterruptDomainClass::Global,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: true,
        msi_capable: true,
        provenance: p(),
    })
}

fn g() -> GraphId {
    GraphId::new(42)
}

fn builder() -> PlatformGraphBuilder<16, 32> {
    PlatformGraphBuilder::try_new(g()).unwrap()
}

// -----------------------------------------------------------------------------
// 12.1 NUMA singular
// -----------------------------------------------------------------------------

#[test]
fn numa_singular_cpu_one_parent_ok() {
    let mut b = builder();
    let cpu = b.add_node(make_cpu(1)).unwrap();
    let numa1 = b.add_node(make_numa(1)).unwrap();

    // Via BelongsToNuma
    let r = Relation::new(RelationKind::BelongsToNuma, cpu, numa1);
    assert!(b.add_relation(r).is_ok());
    assert_eq!(b.relation_count(), 1);
}

#[test]
fn numa_singular_second_parent_forbidden() {
    let mut b = builder();
    let cpu = b.add_node(make_cpu(1)).unwrap();
    let numa1 = b.add_node(make_numa(1)).unwrap();
    let numa2 = b.add_node(make_numa(2)).unwrap();

    b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, numa1))
        .unwrap();

    let err = b
        .add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, numa2))
        .unwrap_err();
    assert_eq!(err, PlatformError::MultipleParentsForbidden);
    assert_eq!(b.relation_count(), 1);
}

// Cross syntaxes for NUMA
#[test]
fn numa_cross_syntaxes_duplicate_and_multi() {
    let mut b = builder();
    let cpu = b.add_node(make_cpu(10)).unwrap();
    let numa1 = b.add_node(make_numa(1)).unwrap();
    let numa2 = b.add_node(make_numa(2)).unwrap();

    // First via BelongsToNuma
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, numa1))
        .unwrap();

    // Equivalent via Contains (Numa Contains Cpu) -> same binding -> Duplicate
    let dup = b
        .add_relation(Relation::new(RelationKind::Contains, numa1, cpu))
        .unwrap_err();
    assert_eq!(dup, PlatformError::DuplicateRelation);

    // Different authority via ChildOf -> Multiple
    let multi = b
        .add_relation(Relation::new(RelationKind::ChildOf, cpu, numa2))
        .unwrap_err();
    assert_eq!(multi, PlatformError::MultipleParentsForbidden);

    assert_eq!(b.relation_count(), 1);
}

// Also for MemoryRegion, Device, Iommu subjects (spot check one more)
#[test]
fn numa_singular_memory_and_device() {
    let mut b = builder();
    let mem = b.add_node(make_memory(1)).unwrap();
    let dev = b.add_node(make_device(1)).unwrap();
    let numa = b.add_node(make_numa(7)).unwrap();

    b.add_relation(Relation::new(RelationKind::BelongsToNuma, mem, numa))
        .unwrap();
    // Different subject (dev) can attach to same numa (fan-in allowed)
    assert!(b
        .add_relation(Relation::new(RelationKind::BelongsToNuma, dev, numa))
        .is_ok());
    assert_eq!(b.relation_count(), 2);

    // Second attachment for *mem* via different syntax is Duplicate
    let err2 = b
        .add_relation(Relation::new(RelationKind::ChildOf, mem, numa))
        .unwrap_err();
    assert_eq!(err2, PlatformError::DuplicateRelation);
}

// -----------------------------------------------------------------------------
// 12.2 Bus singular (Device and subordinate Bus)
// -----------------------------------------------------------------------------

#[test]
fn bus_singular_device_ok_then_multi_forbidden() {
    let mut b = builder();
    let dev = b.add_node(make_device(20)).unwrap();
    let bus1 = b.add_node(make_bus(1)).unwrap();
    let bus2 = b.add_node(make_bus(2)).unwrap();

    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus1))
        .unwrap();

    // Cross via Contains (bus contains dev)
    let dup = b
        .add_relation(Relation::new(RelationKind::Contains, bus1, dev))
        .unwrap_err();
    assert_eq!(dup, PlatformError::DuplicateRelation);

    let multi = b
        .add_relation(Relation::new(RelationKind::ChildOf, dev, bus2))
        .unwrap_err();
    assert_eq!(multi, PlatformError::MultipleParentsForbidden);
}

#[test]
fn bus_singular_sub_bus() {
    let mut b = builder();
    let child = b.add_node(make_bus(10)).unwrap();
    let parent1 = b.add_node(make_bus(1)).unwrap();
    let parent2 = b.add_node(make_bus(2)).unwrap();

    b.add_relation(Relation::new(RelationKind::AttachedToBus, child, parent1))
        .unwrap();

    let multi = b
        .add_relation(Relation::new(RelationKind::ChildOf, child, parent2))
        .unwrap_err();
    assert_eq!(multi, PlatformError::MultipleParentsForbidden);
}

// -----------------------------------------------------------------------------
// 12.3 Firmware singular
// -----------------------------------------------------------------------------

#[test]
fn firmware_singular_ok_and_reject_second() {
    let mut b = builder();
    let parent1 = b.add_node(make_firmware(1)).unwrap();
    let parent2 = b.add_node(make_firmware(2)).unwrap();
    let child = b.add_node(make_firmware(99)).unwrap();

    b.add_relation(Relation::new(RelationKind::Contains, parent1, child))
        .unwrap();

    let dup = b
        .add_relation(Relation::new(RelationKind::ChildOf, child, parent1))
        .unwrap_err();
    assert_eq!(dup, PlatformError::DuplicateRelation);

    let multi = b
        .add_relation(Relation::new(RelationKind::Contains, parent2, child))
        .unwrap_err();
    assert_eq!(multi, PlatformError::MultipleParentsForbidden);
}

// -----------------------------------------------------------------------------
// 12.4 IOMMU singular (Device + Bus)
// -----------------------------------------------------------------------------

#[test]
fn iommu_singular_device_and_bus() {
    let mut b = builder();
    let dev = b.add_node(make_device(30)).unwrap();
    let bus = b.add_node(make_bus(5)).unwrap();
    let iommu1 = b.add_node(make_iommu(1)).unwrap();
    let iommu2 = b.add_node(make_iommu(2)).unwrap();

    b.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu1))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::ManagedByIommu, bus, iommu1))
        .unwrap();

    let multi_dev = b
        .add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu2))
        .unwrap_err();
    assert_eq!(multi_dev, PlatformError::MultipleParentsForbidden);

    let multi_bus = b
        .add_relation(Relation::new(RelationKind::ManagedByIommu, bus, iommu2))
        .unwrap_err();
    assert_eq!(multi_bus, PlatformError::MultipleParentsForbidden);
}

// -----------------------------------------------------------------------------
// 12.5 Duplicados semânticos
// -----------------------------------------------------------------------------

#[test]
fn semantic_duplicates_numa_bus_firmware() {
    let mut b = builder();
    let cpu = b.add_node(make_cpu(100)).unwrap();
    let numa = b.add_node(make_numa(9)).unwrap();
    let dev = b.add_node(make_device(100)).unwrap();
    let bus = b.add_node(make_bus(9)).unwrap();
    let fw_p = b.add_node(make_firmware(1)).unwrap();
    let fw_c = b.add_node(make_firmware(2)).unwrap();

    // NUMA
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, numa))
        .unwrap();
    assert_eq!(
        b.add_relation(Relation::new(RelationKind::Contains, numa, cpu))
            .unwrap_err(),
        PlatformError::DuplicateRelation
    );

    // Bus
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus))
        .unwrap();
    assert_eq!(
        b.add_relation(Relation::new(RelationKind::ChildOf, dev, bus))
            .unwrap_err(),
        PlatformError::DuplicateRelation
    );

    // Firmware
    b.add_relation(Relation::new(RelationKind::Contains, fw_p, fw_c))
        .unwrap();
    assert_eq!(
        b.add_relation(Relation::new(RelationKind::ChildOf, fw_c, fw_p))
            .unwrap_err(),
        PlatformError::DuplicateRelation
    );
}

// -----------------------------------------------------------------------------
// 12.6 Famílias independentes — same subject can have Numa + Bus + Iommu
// -----------------------------------------------------------------------------

#[test]
fn independent_families_same_subject_allowed() {
    let mut b = builder();
    let dev = b.add_node(make_device(200)).unwrap();
    let numa = b.add_node(make_numa(10)).unwrap();
    let bus = b.add_node(make_bus(10)).unwrap();
    let iom = b.add_node(make_iommu(10)).unwrap();

    b.add_relation(Relation::new(RelationKind::BelongsToNuma, dev, numa))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iom))
        .unwrap();

    assert_eq!(b.relation_count(), 3);
    // finalize must succeed
    let g = b.finalize().unwrap();
    assert_eq!(g.relation_count(), 3);
}

// -----------------------------------------------------------------------------
// 12.7 All multivalued (non-singular) relations allow multiple targets
// -----------------------------------------------------------------------------

#[test]
fn all_multivalued_relation_kinds_allow_multiple_targets() {
    let mut b = builder();
    let dev = b.add_node(make_device(300)).unwrap();
    let id1 = b.add_node(make_interrupt_domain(1)).unwrap();
    let id2 = b.add_node(make_interrupt_domain(2)).unwrap();

    // ServedByInterruptDomain (Device -> multiple InterruptDomains)
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        dev,
        id1,
    ))
    .unwrap();
    b.add_relation(Relation::new(
        RelationKind::ServedByInterruptDomain,
        dev,
        id2,
    ))
    .unwrap();
    assert_eq!(b.relation_count(), 2);

    // BackedByMemory
    let m1 = b.add_node(make_memory(1)).unwrap();
    let m2 = b.add_node(make_memory(2)).unwrap();
    let dev_m = b.add_node(make_device(310)).unwrap();
    b.add_relation(Relation::new(RelationKind::BackedByMemory, dev_m, m1))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::BackedByMemory, dev_m, m2))
        .unwrap();
    assert_eq!(b.relation_count(), 4);

    // DescribedByFirmware
    let fw1 = b.add_node(make_firmware(11)).unwrap();
    let fw2 = b.add_node(make_firmware(12)).unwrap();
    let dev_f = b.add_node(make_device(311)).unwrap();
    b.add_relation(Relation::new(RelationKind::DescribedByFirmware, dev_f, fw1))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::DescribedByFirmware, dev_f, fw2))
        .unwrap();
    assert_eq!(b.relation_count(), 6);

    // AliasOf (distinct same-kind devices)
    let da = b.add_node(make_device(400)).unwrap();
    let db = b.add_node(make_device(401)).unwrap();
    let dc = b.add_node(make_device(402)).unwrap();
    b.add_relation(Relation::new(RelationKind::AliasOf, da, db))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AliasOf, da, dc))
        .unwrap();
    assert_eq!(b.relation_count(), 8);

    // None of these should be treated as singular families (no cardinality error)
    let g = b.finalize().unwrap();
    assert_eq!(g.relation_count(), 8);
    assert!(g.is_finalized());
}

// -----------------------------------------------------------------------------
// 12.8 Fan-out do parent (one parent many subjects OK)
// -----------------------------------------------------------------------------

#[test]
fn bus_parent_allows_four_or_more_children() {
    let mut b = builder();
    let numa = b.add_node(make_numa(50)).unwrap();
    let cpu1 = b.add_node(make_cpu(1)).unwrap();
    let cpu2 = b.add_node(make_cpu(2)).unwrap();
    let mem = b.add_node(make_memory(50)).unwrap();
    let dev = b.add_node(make_device(50)).unwrap();

    b.add_relation(Relation::new(RelationKind::Contains, numa, cpu1))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, numa, cpu2))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, numa, mem))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, numa, dev))
        .unwrap();

    let bus = b.add_node(make_bus(50)).unwrap();
    let d1 = b.add_node(make_device(51)).unwrap();
    let d2 = b.add_node(make_device(52)).unwrap();
    let sub = b.add_node(make_bus(51)).unwrap();

    b.add_relation(Relation::new(RelationKind::Contains, bus, d1))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, bus, d2))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, bus, sub))
        .unwrap();

    // Explicit fourth child for Bus
    let d3 = b.add_node(make_device(53)).unwrap();
    b.add_relation(Relation::new(RelationKind::Contains, bus, d3))
        .unwrap();

    // Finalize and verify exact expected fan-out counts (NUMA 4 subjects, Bus 4 children)
    let g = b.finalize().unwrap();
    // Relations: 4 for NUMA (cpu1,cpu2,mem,dev), 4 for Bus (d1,d2,sub,d3)
    assert_eq!(g.relation_count(), 4 + 4);
    assert!(g.is_finalized());
}

// -----------------------------------------------------------------------------
// 12.9 Atomicidade — on error, counts and prior relations unchanged
// -----------------------------------------------------------------------------

#[test]
fn cardinality_errors_are_atomic() {
    let mut b = builder();
    let cpu = b.add_node(make_cpu(400)).unwrap();
    let numa1 = b.add_node(make_numa(1)).unwrap();
    let numa2 = b.add_node(make_numa(2)).unwrap();

    let original_rel = Relation::new(RelationKind::BelongsToNuma, cpu, numa1);
    b.add_relation(original_rel).unwrap();
    let before = b.relation_count();

    // MultipleParentsForbidden
    let res = b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, numa2));
    assert_eq!(res, Err(PlatformError::MultipleParentsForbidden));
    assert_eq!(b.relation_count(), before);
    // Original relation still present (via count and that we can continue)
    // Builder remains usable for valid additions

    // DuplicateRelation (semantic)
    let res2 = b.add_relation(Relation::new(RelationKind::Contains, numa1, cpu));
    assert_eq!(res2, Err(PlatformError::DuplicateRelation));
    assert_eq!(b.relation_count(), before);

    // Valid later addition still works
    let dev = b.add_node(make_device(400)).unwrap();
    assert!(b
        .add_relation(Relation::new(RelationKind::BelongsToNuma, dev, numa1))
        .is_ok());
    assert_eq!(b.relation_count(), before + 1);

    // Finalize the successful state; no invalid relations leaked
    let g = b.finalize().unwrap();
    assert_eq!(g.relation_count(), before + 1);
    assert!(g.is_finalized());
}

// -----------------------------------------------------------------------------
// 12.10 Ordem de inserção — error is always Multiple, independent of order
// -----------------------------------------------------------------------------

#[test]
fn multiple_parents_error_independent_of_insertion_order() {
    // Order 1: first Numa1 then attempt Numa2
    let mut b1 = builder();
    let cpu = b1.add_node(make_cpu(500)).unwrap();
    let n1 = b1.add_node(make_numa(1)).unwrap();
    let n2 = b1.add_node(make_numa(2)).unwrap();

    b1.add_relation(Relation::new(RelationKind::ChildOf, cpu, n1))
        .unwrap();
    let e1 = b1
        .add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, n2))
        .unwrap_err();
    assert_eq!(e1, PlatformError::MultipleParentsForbidden);

    // Order 2: reverse
    let mut b2 = builder();
    let cpu2 = b2.add_node(make_cpu(501)).unwrap();
    let n2b = b2.add_node(make_numa(2)).unwrap();
    let n1b = b2.add_node(make_numa(1)).unwrap();

    b2.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu2, n2b))
        .unwrap();
    let e2 = b2
        .add_relation(Relation::new(RelationKind::ChildOf, cpu2, n1b))
        .unwrap_err();
    assert_eq!(e2, PlatformError::MultipleParentsForbidden);
}

// -----------------------------------------------------------------------------
// Additional: finalize succeeds with valid mixed cardinalities
// -----------------------------------------------------------------------------

#[test]
fn finalize_with_valid_cardinalities_succeeds() {
    let mut b: PlatformGraphBuilder<16, 32> = builder();
    let cpu = b.add_node(make_cpu(600)).unwrap();
    let numa = b.add_node(make_numa(20)).unwrap();
    let dev = b.add_node(make_device(600)).unwrap();
    let bus = b.add_node(make_bus(20)).unwrap();
    let iom = b.add_node(make_iommu(20)).unwrap();

    b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, numa))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iom))
        .unwrap();

    let g = b.finalize().unwrap();
    assert!(g.is_finalized());
    assert_eq!(g.relation_count(), 3);
}
