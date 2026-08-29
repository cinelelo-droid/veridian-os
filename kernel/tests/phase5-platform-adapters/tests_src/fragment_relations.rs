//! Fragment relation matrix, endpoints, cardinality, and atomicity.

use crate::platform::adapters::{
    AdapterError, AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId,
    FragmentRelation,
};
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
    MemoryRegionNode, NumaNode, TimerSourceNode,
};
use crate::platform::{FirmwareSource, NodeKind, PlatformNode, Provenance, SemanticKey};

fn p() -> Provenance {
    Provenance {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: 0,
    }
}

/// Independent expected matrix authority (must NOT call production `accepts`).
///
/// Mirrors the documented mapping into P1 `RelationKind` matrices:
/// - NumaParent → BelongsToNuma
/// - BusParent → AttachedToBus
/// - FirmwareParent → ChildOf (Contains inverse)
/// - IommuManager → ManagedByIommu
/// - remaining kinds → same-named model kinds
fn expected_compatible(kind: AdapterRelationKind, source: NodeKind, target: NodeKind) -> bool {
    match kind {
        AdapterRelationKind::NumaParent => matches!(
            (source, target),
            (NodeKind::Cpu, NodeKind::Numa)
                | (NodeKind::MemoryRegion, NodeKind::Numa)
                | (NodeKind::Device, NodeKind::Numa)
                | (NodeKind::Iommu, NodeKind::Numa)
        ),
        AdapterRelationKind::BusParent => matches!(
            (source, target),
            (NodeKind::Device, NodeKind::Bus) | (NodeKind::Bus, NodeKind::Bus)
        ),
        // ChildOf = inverse of Contains
        AdapterRelationKind::FirmwareParent => matches!(
            (source, target),
            (NodeKind::Cpu, NodeKind::Numa)
                | (NodeKind::MemoryRegion, NodeKind::Numa)
                | (NodeKind::Device, NodeKind::Numa)
                | (NodeKind::Iommu, NodeKind::Numa)
                | (NodeKind::Bus, NodeKind::Bus)
                | (NodeKind::Device, NodeKind::Bus)
                | (NodeKind::Firmware, NodeKind::Firmware)
        ),
        AdapterRelationKind::IommuManager => matches!(
            (source, target),
            (NodeKind::Device, NodeKind::Iommu) | (NodeKind::Bus, NodeKind::Iommu)
        ),
        AdapterRelationKind::ServedByInterruptDomain => matches!(
            (source, target),
            (NodeKind::Cpu, NodeKind::InterruptDomain)
                | (NodeKind::Device, NodeKind::InterruptDomain)
                | (NodeKind::Timer, NodeKind::InterruptDomain)
                | (NodeKind::Bus, NodeKind::InterruptDomain)
                | (NodeKind::Iommu, NodeKind::InterruptDomain)
        ),
        AdapterRelationKind::BackedByMemory => matches!(
            (source, target),
            (NodeKind::Device, NodeKind::MemoryRegion)
                | (NodeKind::Firmware, NodeKind::MemoryRegion)
        ),
        AdapterRelationKind::DescribedByFirmware => {
            if matches!((source, target), (NodeKind::Firmware, NodeKind::Firmware)) {
                false
            } else {
                matches!(target, NodeKind::Firmware)
            }
        }
        AdapterRelationKind::AliasOf => source == target,
    }
}

fn all_kinds() -> [NodeKind; 9] {
    [
        NodeKind::Cpu,
        NodeKind::MemoryRegion,
        NodeKind::Numa,
        NodeKind::InterruptDomain,
        NodeKind::Timer,
        NodeKind::Bus,
        NodeKind::Device,
        NodeKind::Iommu,
        NodeKind::Firmware,
    ]
}

fn all_relation_kinds() -> [AdapterRelationKind; 8] {
    [
        AdapterRelationKind::NumaParent,
        AdapterRelationKind::BusParent,
        AdapterRelationKind::FirmwareParent,
        AdapterRelationKind::IommuManager,
        AdapterRelationKind::ServedByInterruptDomain,
        AdapterRelationKind::BackedByMemory,
        AdapterRelationKind::DescribedByFirmware,
        AdapterRelationKind::AliasOf,
    ]
}

fn make_node(kind: NodeKind, tag: u32) -> PlatformNode {
    let prov = Provenance {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: u64::from(tag),
    };
    match kind {
        NodeKind::Cpu => PlatformNode::Cpu(CpuNode::new(
            tag,
            u64::from(tag) + 100,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            prov,
        )),
        NodeKind::MemoryRegion => PlatformNode::MemoryRegion(MemoryRegionNode::new(
            u64::from(tag) * 0x10_0000 + 0x1000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::from_bits(0),
            prov,
        )),
        NodeKind::Numa => PlatformNode::Numa(NumaNode {
            domain_id: tag,
            enabled: EnabledState::Enabled,
            provenance: prov,
        }),
        NodeKind::InterruptDomain => PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: tag,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: false,
            provenance: prov,
        }),
        NodeKind::Timer => PlatformNode::Timer(TimerSourceNode {
            timer_id: tag,
            scope: 0,
            frequency_hz: Some(1000),
            monotonic: true,
            periodic: false,
            per_cpu: false,
            provenance: prov,
        }),
        NodeKind::Bus => PlatformNode::Bus(BusNode {
            bus_id: tag,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: prov,
        }),
        NodeKind::Device => PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: u64::from(tag),
            },
            DeviceCapabilities::from_bits(0),
            prov,
        )),
        NodeKind::Iommu => PlatformNode::Iommu(IommuUnitNode {
            unit_id: tag,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: false,
            page_size_mask: 1 << 12,
            provenance: prov,
        }),
        NodeKind::Firmware => PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: u64::from(tag) + 50_000,
            object_tag: tag,
            provenance: prov,
        }),
    }
}

/// Exhaustive 8 × 9 × 9 = 648 combinations.
///
/// Proves: `AdapterRelationKind` mapping + `RelationKind::accepts`
/// equals the independent expected matrix (no second production matrix).
#[test]
fn relation_matrix_648_matches_independent_authority() {
    let kinds = all_kinds();
    let rels = all_relation_kinds();
    let mut checked = 0u32;

    for rel in rels {
        for &src_kind in &kinds {
            for &tgt_kind in &kinds {
                let expected = expected_compatible(rel, src_kind, tgt_kind);
                // Production authority: mapping + P1 accepts (no duplicate matrix).
                assert_eq!(
                    rel.accepts(src_kind, tgt_kind),
                    expected,
                    "mapping+accepts mismatch for {rel:?} {src_kind:?}->{tgt_kind:?}"
                );

                let mut b: AdapterFragmentBuilder<4, 4> = AdapterFragmentBuilder::try_new(
                    FragmentId::new(1),
                    FirmwareSource::Synthetic,
                    0,
                )
                .unwrap();
                let sid = b.add_node(make_node(src_kind, 1)).unwrap();
                let tid = b.add_node(make_node(tgt_kind, 2)).unwrap();

                // AliasOf / any self-edge of identical endpoints is rejected separately;
                // matrix probe always uses two distinct local endpoints.
                let result = b.add_relation(FragmentRelation {
                    kind: rel,
                    source: FragmentEndpoint::Local(sid),
                    target: FragmentEndpoint::Local(tid),
                });

                if expected {
                    assert!(
                        result.is_ok(),
                        "expected ok for {rel:?} {src_kind:?}->{tgt_kind:?}: {result:?}"
                    );
                } else {
                    assert_eq!(
                        result.unwrap_err(),
                        AdapterError::IncompatibleFragmentRelation,
                        "expected incompatible for {rel:?} {src_kind:?}->{tgt_kind:?}"
                    );
                    assert_eq!(b.relation_count(), 0);
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 648);
}

#[test]
fn invalid_local_endpoint_same_fragment_empty_slot() {
    // Same fragment id, empty builder: correct owner but no live slot.
    let mut b: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let id = b.add_node(make_node(NodeKind::Cpu, 0)).unwrap();
    let mut empty: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let err = empty
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::AliasOf,
            source: FragmentEndpoint::Local(id),
            target: FragmentEndpoint::Local(id),
        })
        .unwrap_err();
    assert_eq!(err, AdapterError::InvalidFragmentNodeId);
}

#[test]
fn foreign_endpoint_exact_error() {
    let mut a: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let mut b: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0).unwrap();
    let id_a = a.add_node(make_node(NodeKind::Cpu, 0)).unwrap();
    let id_b = b.add_node(make_node(NodeKind::Cpu, 1)).unwrap();
    let err = b
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::AliasOf,
            source: FragmentEndpoint::Local(id_a),
            target: FragmentEndpoint::Local(id_b),
        })
        .unwrap_err();
    assert_eq!(err, AdapterError::ForeignFragmentNodeId);
}

#[test]
fn external_reference_allowed_when_not_local() {
    let mut b: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let cpu = b.add_node(make_node(NodeKind::Cpu, 1)).unwrap();
    let external_numa = SemanticKey::Numa { domain_id: 99 };
    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::NumaParent,
        source: FragmentEndpoint::Local(cpu),
        target: FragmentEndpoint::External(external_numa),
    })
    .unwrap();
    assert_eq!(b.relation_count(), 1);
}

#[test]
fn external_key_shadowing_local_rejected() {
    let mut b: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let cpu = b.add_node(make_node(NodeKind::Cpu, 1)).unwrap();
    let _numa = b.add_node(make_node(NodeKind::Numa, 2)).unwrap();
    let key = make_node(NodeKind::Numa, 2).semantic_key();
    let err = b
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::NumaParent,
            source: FragmentEndpoint::Local(cpu),
            target: FragmentEndpoint::External(key),
        })
        .unwrap_err();
    assert_eq!(err, AdapterError::ExternalReferenceShadowsLocalNode);
    assert_eq!(b.relation_count(), 0);
}

#[test]
fn self_edge_local_rejected() {
    let mut b: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let cpu = b.add_node(make_node(NodeKind::Cpu, 1)).unwrap();
    let err = b
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::AliasOf,
            source: FragmentEndpoint::Local(cpu),
            target: FragmentEndpoint::Local(cpu),
        })
        .unwrap_err();
    assert_eq!(err, AdapterError::IncompatibleFragmentRelation);
    assert_eq!(b.relation_count(), 0);
}

#[test]
fn self_edge_local_external_semantic_shadows() {
    // External key matching a local node is rejected as shadow (order: resolve first).
    let mut b: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let cpu_node = make_node(NodeKind::Cpu, 1);
    let key = cpu_node.semantic_key();
    let cpu = b.add_node(cpu_node).unwrap();
    let err = b
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::AliasOf,
            source: FragmentEndpoint::Local(cpu),
            target: FragmentEndpoint::External(key),
        })
        .unwrap_err();
    assert_eq!(err, AdapterError::ExternalReferenceShadowsLocalNode);
    assert_eq!(b.relation_count(), 0);
}

#[test]
fn exact_duplicate_relation() {
    let mut b: AdapterFragmentBuilder<4, 8> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let cpu = b.add_node(make_node(NodeKind::Cpu, 1)).unwrap();
    let numa = b.add_node(make_node(NodeKind::Numa, 2)).unwrap();
    let rel = FragmentRelation {
        kind: AdapterRelationKind::NumaParent,
        source: FragmentEndpoint::Local(cpu),
        target: FragmentEndpoint::Local(numa),
    };
    b.add_relation(rel).unwrap();
    let err = b.add_relation(rel).unwrap_err();
    assert_eq!(err, AdapterError::DuplicateFragmentRelation);
    assert_eq!(b.relation_count(), 1);
}

#[test]
fn four_singular_families_and_multiple_parents() {
    let mut b: AdapterFragmentBuilder<16, 32> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let dev = b.add_node(make_node(NodeKind::Device, 1)).unwrap();
    let numa1 = b.add_node(make_node(NodeKind::Numa, 2)).unwrap();
    let numa2 = b.add_node(make_node(NodeKind::Numa, 3)).unwrap();
    let bus1 = b.add_node(make_node(NodeKind::Bus, 4)).unwrap();
    let bus2 = b.add_node(make_node(NodeKind::Bus, 5)).unwrap();
    let iommu1 = b.add_node(make_node(NodeKind::Iommu, 6)).unwrap();
    let iommu2 = b.add_node(make_node(NodeKind::Iommu, 7)).unwrap();
    let fw1 = b.add_node(make_node(NodeKind::Firmware, 8)).unwrap();
    let fw2 = b.add_node(make_node(NodeKind::Firmware, 9)).unwrap();
    let fw_child = b.add_node(make_node(NodeKind::Firmware, 10)).unwrap();

    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::NumaParent,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::Local(numa1),
    })
    .unwrap();
    assert_eq!(
        b.add_relation(FragmentRelation {
            kind: AdapterRelationKind::NumaParent,
            source: FragmentEndpoint::Local(dev),
            target: FragmentEndpoint::Local(numa2),
        })
        .unwrap_err(),
        AdapterError::MultipleFragmentParents
    );

    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::Local(bus1),
    })
    .unwrap();
    assert_eq!(
        b.add_relation(FragmentRelation {
            kind: AdapterRelationKind::BusParent,
            source: FragmentEndpoint::Local(dev),
            target: FragmentEndpoint::Local(bus2),
        })
        .unwrap_err(),
        AdapterError::MultipleFragmentParents
    );

    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::IommuManager,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::Local(iommu1),
    })
    .unwrap();
    assert_eq!(
        b.add_relation(FragmentRelation {
            kind: AdapterRelationKind::IommuManager,
            source: FragmentEndpoint::Local(dev),
            target: FragmentEndpoint::Local(iommu2),
        })
        .unwrap_err(),
        AdapterError::MultipleFragmentParents
    );

    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::FirmwareParent,
        source: FragmentEndpoint::Local(fw_child),
        target: FragmentEndpoint::Local(fw1),
    })
    .unwrap();
    assert_eq!(
        b.add_relation(FragmentRelation {
            kind: AdapterRelationKind::FirmwareParent,
            source: FragmentEndpoint::Local(fw_child),
            target: FragmentEndpoint::Local(fw2),
        })
        .unwrap_err(),
        AdapterError::MultipleFragmentParents
    );

    // Independent families coexist on the same subject.
    assert_eq!(b.relation_count(), 4);
}

#[test]
fn multivalued_relations_allowed() {
    let mut b: AdapterFragmentBuilder<8, 16> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let dev = b.add_node(make_node(NodeKind::Device, 1)).unwrap();
    let mem1 = b.add_node(make_node(NodeKind::MemoryRegion, 2)).unwrap();
    let mem2 = b.add_node(make_node(NodeKind::MemoryRegion, 3)).unwrap();
    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BackedByMemory,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::Local(mem1),
    })
    .unwrap();
    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BackedByMemory,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::Local(mem2),
    })
    .unwrap();
    assert_eq!(b.relation_count(), 2);
}

#[test]
fn alias_of_is_directional() {
    let mut b: AdapterFragmentBuilder<4, 8> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let a = b.add_node(make_node(NodeKind::Device, 1)).unwrap();
    let c = b.add_node(make_node(NodeKind::Device, 2)).unwrap();
    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::AliasOf,
        source: FragmentEndpoint::Local(a),
        target: FragmentEndpoint::Local(c),
    })
    .unwrap();
    // Reverse direction is a distinct relation (allowed; not singular).
    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::AliasOf,
        source: FragmentEndpoint::Local(c),
        target: FragmentEndpoint::Local(a),
    })
    .unwrap();
    assert_eq!(b.relation_count(), 2);
}

#[test]
fn flags_unrepresentable_by_construction() {
    // FragmentRelation has no flags field — invalid flag states cannot be built.
    let rel = FragmentRelation {
        kind: AdapterRelationKind::AliasOf,
        source: FragmentEndpoint::External(SemanticKey::Numa { domain_id: 0 }),
        target: FragmentEndpoint::External(SemanticKey::Numa { domain_id: 1 }),
    };
    let _ = rel;
    // Compile-time evidence: type has only kind/source/target.
    let FragmentRelation {
        kind: _,
        source: _,
        target: _,
    } = rel;
}

#[test]
fn relation_capacity_and_atomicity() {
    let mut b: AdapterFragmentBuilder<4, 1> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let a = b.add_node(make_node(NodeKind::Device, 1)).unwrap();
    let m1 = b.add_node(make_node(NodeKind::MemoryRegion, 2)).unwrap();
    let m2 = b.add_node(make_node(NodeKind::MemoryRegion, 3)).unwrap();
    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BackedByMemory,
        source: FragmentEndpoint::Local(a),
        target: FragmentEndpoint::Local(m1),
    })
    .unwrap();
    let err = b
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::BackedByMemory,
            source: FragmentEndpoint::Local(a),
            target: FragmentEndpoint::Local(m2),
        })
        .unwrap_err();
    assert_eq!(err, AdapterError::FragmentRelationCapacityExceeded);
    assert_eq!(b.relation_count(), 1);
    let _ = p();
}
