//! Exhaustive relation compatibility matrix tests.
//!
//! This test file is the independent specification of the allowed
//! RelationKind × NodeKind × NodeKind combinations per Fase.md (P1-R2A).
//!
//! It verifies:
//! - 9 × 9 × 9 = 729 combinations are classified exactly as the explicit
//!   expected_compatibility table (the source of truth in the test).
//! - Contains and ChildOf are exact inverses.
//! - Self-edges are rejected by the builder (even when same-kind would allow AliasOf).

use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::error::PlatformError;
use crate::platform::node::NodeKind;
use crate::platform::provenance::Provenance;
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::{GraphId, PlatformNode};

const ALL_NODE_KINDS: [NodeKind; 9] = [
    NodeKind::Cpu,
    NodeKind::MemoryRegion,
    NodeKind::Numa,
    NodeKind::InterruptDomain,
    NodeKind::Timer,
    NodeKind::Bus,
    NodeKind::Device,
    NodeKind::Iommu,
    NodeKind::Firmware,
];

const ALL_RELATION_KINDS: [RelationKind; 9] = [
    RelationKind::Contains,
    RelationKind::ChildOf,
    RelationKind::AttachedToBus,
    RelationKind::BelongsToNuma,
    RelationKind::ServedByInterruptDomain,
    RelationKind::ManagedByIommu,
    RelationKind::BackedByMemory,
    RelationKind::DescribedByFirmware,
    RelationKind::AliasOf,
];

/// Independent authority for the expected matrix (the test spec).
///
/// This must match the implementation in RelationKind::accepts exactly.
/// Deliberate duplication here is required so the test can catch drift.
const fn expected_compatibility(
    relation: RelationKind,
    source: NodeKind,
    target: NodeKind,
) -> bool {
    match relation {
        RelationKind::AttachedToBus => matches!(
            (source, target),
            (NodeKind::Device, NodeKind::Bus) | (NodeKind::Bus, NodeKind::Bus)
        ),
        RelationKind::BelongsToNuma => matches!(
            (source, target),
            (NodeKind::Cpu, NodeKind::Numa)
                | (NodeKind::MemoryRegion, NodeKind::Numa)
                | (NodeKind::Device, NodeKind::Numa)
                | (NodeKind::Iommu, NodeKind::Numa)
        ),
        RelationKind::ServedByInterruptDomain => matches!(
            (source, target),
            (NodeKind::Cpu, NodeKind::InterruptDomain)
                | (NodeKind::Device, NodeKind::InterruptDomain)
                | (NodeKind::Timer, NodeKind::InterruptDomain)
                | (NodeKind::Bus, NodeKind::InterruptDomain)
                | (NodeKind::Iommu, NodeKind::InterruptDomain)
        ),
        RelationKind::ManagedByIommu => matches!(
            (source, target),
            (NodeKind::Device, NodeKind::Iommu) | (NodeKind::Bus, NodeKind::Iommu)
        ),
        RelationKind::BackedByMemory => matches!(
            (source, target),
            (NodeKind::Device, NodeKind::MemoryRegion)
                | (NodeKind::Firmware, NodeKind::MemoryRegion)
        ),
        RelationKind::DescribedByFirmware => {
            // Firmware -> Firmware explicitly rejected for P1
            if matches!((source, target), (NodeKind::Firmware, NodeKind::Firmware)) {
                false
            } else {
                matches!(target, NodeKind::Firmware)
            }
        }
        RelationKind::AliasOf => {
            // Same kind only. Self-edges are rejected at a higher level (builder).
            matches!(
                (source, target),
                (NodeKind::Cpu, NodeKind::Cpu)
                    | (NodeKind::MemoryRegion, NodeKind::MemoryRegion)
                    | (NodeKind::Numa, NodeKind::Numa)
                    | (NodeKind::InterruptDomain, NodeKind::InterruptDomain)
                    | (NodeKind::Timer, NodeKind::Timer)
                    | (NodeKind::Bus, NodeKind::Bus)
                    | (NodeKind::Device, NodeKind::Device)
                    | (NodeKind::Iommu, NodeKind::Iommu)
                    | (NodeKind::Firmware, NodeKind::Firmware)
            )
        }
        RelationKind::Contains => matches!(
            (source, target),
            (NodeKind::Numa, NodeKind::Cpu)
                | (NodeKind::Numa, NodeKind::MemoryRegion)
                | (NodeKind::Numa, NodeKind::Device)
                | (NodeKind::Numa, NodeKind::Iommu)
                | (NodeKind::Bus, NodeKind::Bus)
                | (NodeKind::Bus, NodeKind::Device)
                | (NodeKind::Firmware, NodeKind::Firmware)
        ),
        RelationKind::ChildOf => matches!(
            (source, target),
            (NodeKind::Cpu, NodeKind::Numa)
                | (NodeKind::MemoryRegion, NodeKind::Numa)
                | (NodeKind::Device, NodeKind::Numa)
                | (NodeKind::Iommu, NodeKind::Numa)
                | (NodeKind::Bus, NodeKind::Bus)
                | (NodeKind::Device, NodeKind::Bus)
                | (NodeKind::Firmware, NodeKind::Firmware)
        ),
    }
}

#[test]
fn relation_matrix_matches_explicit_contract_for_all_combinations() {
    let mut total = 0usize;
    let mut allowed = 0usize;

    for &relation in &ALL_RELATION_KINDS {
        for &source in &ALL_NODE_KINDS {
            for &target in &ALL_NODE_KINDS {
                let actual = relation.accepts(source, target);
                let expected = expected_compatibility(relation, source, target);

                assert_eq!(
                    actual, expected,
                    "unexpected compatibility for {:?}: {:?} -> {:?}",
                    relation, source, target
                );

                total += 1;
                if actual {
                    allowed += 1;
                }
            }
        }
    }

    // Sanity: we exercised the full cartesian product.
    assert_eq!(total, 9 * 9 * 9);
    // We don't hardcode the exact allowed count here; the per-cell assertions are the spec.
    // But ensure we have a non-trivial number of allowed combinations.
    assert!(allowed > 10, "too few allowed combinations: {}", allowed);
}

#[test]
fn contains_and_child_of_are_exact_inverses() {
    for &parent in &ALL_NODE_KINDS {
        for &child in &ALL_NODE_KINDS {
            let contains_ok = RelationKind::Contains.accepts(parent, child);
            let childof_ok = RelationKind::ChildOf.accepts(child, parent);
            assert_eq!(
                contains_ok, childof_ok,
                "Contains({:?}, {:?}) != ChildOf({:?}, {:?})",
                parent, child, child, parent
            );
        }
    }
}

/// Helper to synthesize a minimal provenance.
fn p() -> Provenance {
    Provenance::synthetic(0, 0)
}

/// Build a node of the requested kind (minimal valid fields, variant 0).
fn make_node(kind: NodeKind) -> PlatformNode {
    make_node_variant(kind, 0)
}

/// Build a node of the requested kind, using `variant` to ensure distinct
/// semantic keys when testing same-kind combinations (e.g. AliasOf, Bus-Bus).
/// The variant mutates only the identity key field for that kind.
fn make_node_variant(kind: NodeKind, variant: u32) -> PlatformNode {
    match kind {
        NodeKind::Cpu => PlatformNode::Cpu(crate::platform::node::CpuNode::new(
            0,
            0x1000 + variant as u64,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            p(),
        )),
        NodeKind::MemoryRegion => {
            PlatformNode::MemoryRegion(crate::platform::node::MemoryRegionNode::new(
                0x1000 + (variant as u64) * 0x1000,
                0x1000,
                MemoryKind::Usable,
                MemoryAttributes::empty(),
                p(),
            ))
        }
        NodeKind::Numa => PlatformNode::Numa(crate::platform::node::NumaNode {
            domain_id: variant,
            enabled: EnabledState::Enabled,
            provenance: p(),
        }),
        NodeKind::InterruptDomain => {
            PlatformNode::InterruptDomain(crate::platform::node::InterruptDomainNode {
                domain_id: variant,
                class: InterruptDomainClass::Global,
                supports_edge: true,
                supports_level: true,
                supports_active_high: true,
                supports_active_low: true,
                msi_capable: false,
                provenance: p(),
            })
        }
        NodeKind::Timer => PlatformNode::Timer(crate::platform::node::TimerSourceNode {
            timer_id: variant,
            scope: 0,
            frequency_hz: Some(1_000_000),
            monotonic: true,
            periodic: true,
            per_cpu: false,
            provenance: p(),
        }),
        NodeKind::Bus => PlatformNode::Bus(crate::platform::node::BusNode {
            bus_id: variant,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: false,
            provenance: p(),
        }),
        NodeKind::Device => PlatformNode::Device(crate::platform::node::DeviceNode::new(
            DeviceClass::Virtual,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1u64 + (variant as u64),
            },
            DeviceCapabilities::from_bits(0),
            p(),
        )),
        NodeKind::Iommu => PlatformNode::Iommu(crate::platform::node::IommuUnitNode {
            unit_id: variant,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: false,
            page_size_mask: 1u32 << 12,
            provenance: p(),
        }),
        NodeKind::Firmware => PlatformNode::Firmware(crate::platform::node::FirmwareNode {
            source: crate::platform::provenance::FirmwareSource::Acpi,
            source_instance: 0,
            source_object: variant as u64,
            object_tag: 0x41435049, // 'ACPI'
            provenance: p(),
        }),
    }
}

#[test]
fn builder_enforces_relation_matrix_for_all_729_combinations() {
    // Exhaustive evidence through the real builder (not just the enum method).
    // For every RelationKind x source_kind x target_kind we:
    // - create a fresh builder
    // - synthesize two nodes (different semantic keys when kinds match)
    // - use expected_compatibility(...) as the independent authority
    // - assert success/failure + exact atomicity on relation_count
    //
    // Self-edges are excluded here (they are identity invariant, tested separately).
    let mut total = 0usize;
    let mut allowed = 0usize;
    let mut rejected = 0usize;

    for &relation in &ALL_RELATION_KINDS {
        for &source_kind in &ALL_NODE_KINDS {
            for &target_kind in &ALL_NODE_KINDS {
                let mut b: PlatformGraphBuilder<4, 4> =
                    PlatformGraphBuilder::try_new(GraphId::new(2000)).unwrap();

                let src_node = make_node_variant(source_kind, 0);
                // When kinds are identical we must use distinct keys to avoid ConflictingNode.
                let tgt_node = if source_kind == target_kind {
                    make_node_variant(target_kind, 1)
                } else {
                    make_node_variant(target_kind, 0)
                };

                let src_id = b.add_node(src_node).expect("add source node");
                let tgt_id = b.add_node(tgt_node).expect("add target node");
                // Guard: we are testing matrix cells, not self-edges.
                assert_ne!(src_id, tgt_id, "must not produce self id for matrix test");

                let before = b.relation_count();
                assert_eq!(before, 0);

                let rel = Relation::new(relation, src_id, tgt_id);
                let result = b.add_relation(rel);

                let expected = expected_compatibility(relation, source_kind, target_kind);
                total += 1;

                if expected {
                    assert!(
                        result.is_ok(),
                        "expected allowed relation {:?} {:?} -> {:?} to succeed, got {:?}",
                        relation,
                        source_kind,
                        target_kind,
                        result
                    );
                    assert_eq!(
                        b.relation_count(),
                        1,
                        "allowed relation must increase count from 0 to 1 atomically"
                    );
                    allowed += 1;
                } else {
                    assert_eq!(
                        result,
                        Err(PlatformError::IncompatibleRelation),
                        "expected incompatible relation {:?} {:?} -> {:?}",
                        relation,
                        source_kind,
                        target_kind
                    );
                    assert_eq!(
                        b.relation_count(),
                        0,
                        "rejected relation must leave count at 0 (atomic)"
                    );
                    rejected += 1;
                }
            }
        }
    }

    assert_eq!(
        total,
        9 * 9 * 9,
        "must exercise all 729 combinations via builder"
    );
    assert!(allowed > 10, "too few allowed: {}", allowed);
    assert!(rejected > 500, "too few rejected: {}", rejected);
}

#[test]
fn builder_rejects_incompatible_relation_shapes_transactionally() {
    let mut b: PlatformGraphBuilder<32, 64> =
        PlatformGraphBuilder::try_new(GraphId::new(101)).unwrap();

    let cpu = b.add_node(make_node(NodeKind::Cpu)).unwrap();
    let mem = b.add_node(make_node(NodeKind::MemoryRegion)).unwrap();
    let numa = b.add_node(make_node(NodeKind::Numa)).unwrap();
    let numa2 = b
        .add_node(PlatformNode::Numa(
            crate::platform::node::NumaNode {
                domain_id: 99,
                enabled: EnabledState::Enabled,
                provenance: p(),
            },
        ))
        .unwrap();
    let fw = b.add_node(make_node(NodeKind::Firmware)).unwrap();
    let dev = b.add_node(make_node(NodeKind::Device)).unwrap();
    let dev2_node = crate::platform::node::DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Virtual {
            transport: 3,
            identifier: 42,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    );
    let dev2 = b.add_node(PlatformNode::Device(dev2_node)).unwrap();
    let _bus = b.add_node(make_node(NodeKind::Bus)).unwrap();

    let before = b.relation_count();

    // Clearly invalid per matrix (use distinct ids; self-edges are tested separately).
    // The error must be IncompatibleRelation (not Self).
    let bad_cases = [
        Relation::new(RelationKind::AttachedToBus, mem, cpu), // wrong kinds
        Relation::new(RelationKind::ManagedByIommu, numa, numa2), // Numa source not allowed
        Relation::new(RelationKind::BelongsToNuma, fw, numa),
        Relation::new(RelationKind::DescribedByFirmware, dev, dev2), // target must be Firmware
        Relation::new(RelationKind::AliasOf, cpu, dev),              // cross kind
        Relation::new(RelationKind::ServedByInterruptDomain, mem, numa),
        Relation::new(RelationKind::BackedByMemory, mem, cpu),
        Relation::new(RelationKind::AttachedToBus, fw, dev),
    ];

    for bad in bad_cases {
        let res = b.add_relation(bad);
        assert_eq!(res, Err(PlatformError::IncompatibleRelation));
        // Transactional: count unchanged
        assert_eq!(b.relation_count(), before);
    }
}

#[test]
fn self_relations_are_rejected_transactionally() {
    let mut b: PlatformGraphBuilder<16, 32> =
        PlatformGraphBuilder::try_new(GraphId::new(102)).unwrap();

    let dev = b.add_node(make_node(NodeKind::Device)).unwrap();
    let bus = b.add_node(make_node(NodeKind::Bus)).unwrap();

    let before = b.relation_count();

    let self_cases = [
        Relation::new(RelationKind::AliasOf, dev, dev),
        Relation::new(RelationKind::Contains, bus, bus),
        Relation::new(RelationKind::ServedByInterruptDomain, dev, dev),
        Relation::new(RelationKind::ChildOf, dev, dev),
    ];

    for r in self_cases {
        let res = b.add_relation(r);
        assert_eq!(res, Err(PlatformError::SelfRelationForbidden));
        assert_eq!(
            b.relation_count(),
            before,
            "self-edge must not mutate count"
        );
    }
}

#[test]
fn platform_node_kind_roundtrips_for_all_variants() {
    for &k in &ALL_NODE_KINDS {
        let n = make_node(k);
        assert_eq!(n.kind(), k);
    }
}
