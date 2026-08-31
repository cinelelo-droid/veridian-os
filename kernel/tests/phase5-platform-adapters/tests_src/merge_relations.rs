//! Relation materialization, mapping, and reuse under fragment merge (P2-R1).

use crate::platform::adapters::{
    AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId, FragmentMergeOutput,
    FragmentRelation, merge_fragment,
};
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
    MemoryRegionNode, NumaNode,
};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraphBuilder, PlatformNode, Provenance, Relation,
    RelationKind, SemanticKey,
};

fn p(object: u64) -> Provenance {
    Provenance {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: object,
    }
}

#[test]
fn all_eight_kinds_map_via_model_relation_kind() {
    // Mapping authority is AdapterRelationKind::model_relation_kind only.
    let expected = [
        (AdapterRelationKind::NumaParent, RelationKind::BelongsToNuma),
        (AdapterRelationKind::BusParent, RelationKind::AttachedToBus),
        (AdapterRelationKind::FirmwareParent, RelationKind::ChildOf),
        (
            AdapterRelationKind::IommuManager,
            RelationKind::ManagedByIommu,
        ),
        (
            AdapterRelationKind::ServedByInterruptDomain,
            RelationKind::ServedByInterruptDomain,
        ),
        (
            AdapterRelationKind::BackedByMemory,
            RelationKind::BackedByMemory,
        ),
        (
            AdapterRelationKind::DescribedByFirmware,
            RelationKind::DescribedByFirmware,
        ),
        (AdapterRelationKind::AliasOf, RelationKind::AliasOf),
    ];
    for (adapter, model) in expected {
        assert_eq!(adapter.model_relation_kind(), model);
    }

    let base = PlatformGraphBuilder::<32, 32>::try_new(GraphId::new(1))
        .unwrap()
        .finalize()
        .unwrap();

    let mut fb =
        AdapterFragmentBuilder::<16, 16>::try_new(FragmentId::new(2), FirmwareSource::Synthetic, 0)
            .unwrap();

    let numa = fb
        .add_node(PlatformNode::Numa(NumaNode {
            domain_id: 0,
            enabled: EnabledState::Enabled,
            provenance: p(1),
        }))
        .unwrap();
    let bus = fb
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(2),
        }))
        .unwrap();
    let fw = fb
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: 1,
            object_tag: 0,
            provenance: p(3),
        }))
        .unwrap();
    let fw_child = fb
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: 2,
            object_tag: 1,
            provenance: p(4),
        }))
        .unwrap();
    let iommu = fb
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 0,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: false,
            page_size_mask: 1 << 12,
            provenance: p(5),
        }))
        .unwrap();
    let irq = fb
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: 0,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: false,
            provenance: p(6),
        }))
        .unwrap();
    let mem = fb
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x2000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::from_bits(0),
            p(7),
        )))
        .unwrap();
    let dev = fb
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(8),
        )))
        .unwrap();
    let alias = fb
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 2,
            },
            DeviceCapabilities::from_bits(0),
            p(9),
        )))
        .unwrap();
    let cpu = fb
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            p(10),
        )))
        .unwrap();

    let edges = [
        (
            AdapterRelationKind::NumaParent,
            FragmentEndpoint::Local(cpu),
            FragmentEndpoint::Local(numa),
        ),
        (
            AdapterRelationKind::BusParent,
            FragmentEndpoint::Local(dev),
            FragmentEndpoint::Local(bus),
        ),
        (
            AdapterRelationKind::FirmwareParent,
            FragmentEndpoint::Local(fw_child),
            FragmentEndpoint::Local(fw),
        ),
        (
            AdapterRelationKind::IommuManager,
            FragmentEndpoint::Local(dev),
            FragmentEndpoint::Local(iommu),
        ),
        (
            AdapterRelationKind::ServedByInterruptDomain,
            FragmentEndpoint::Local(dev),
            FragmentEndpoint::Local(irq),
        ),
        (
            AdapterRelationKind::BackedByMemory,
            FragmentEndpoint::Local(dev),
            FragmentEndpoint::Local(mem),
        ),
        (
            AdapterRelationKind::DescribedByFirmware,
            FragmentEndpoint::Local(dev),
            FragmentEndpoint::Local(fw),
        ),
        (
            AdapterRelationKind::AliasOf,
            FragmentEndpoint::Local(alias),
            FragmentEndpoint::Local(dev),
        ),
    ];
    for (kind, source, target) in edges {
        fb.add_relation(FragmentRelation {
            kind,
            source,
            target,
        })
        .unwrap();
    }
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<32, 32, 16> =
        merge_fragment(&base, &fragment, GraphId::new(3)).unwrap();

    assert_eq!(out.report().fragment_relations_inserted, 8);
    let mut seen = [false; 8];
    for rel in out.graph().iter_relations() {
        assert_eq!(rel.flags, 0);
        match rel.kind {
            RelationKind::BelongsToNuma => seen[0] = true,
            RelationKind::AttachedToBus => seen[1] = true,
            RelationKind::ChildOf => seen[2] = true,
            RelationKind::ManagedByIommu => seen[3] = true,
            RelationKind::ServedByInterruptDomain => seen[4] = true,
            RelationKind::BackedByMemory => seen[5] = true,
            RelationKind::DescribedByFirmware => seen[6] = true,
            RelationKind::AliasOf => seen[7] = true,
            other => panic!("unexpected relation kind {other:?}"),
        }
    }
    assert!(seen.iter().all(|&s| s));
}

#[test]
fn alias_of_is_directional_not_reuse() {
    let mut b = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(10)).unwrap();
    b.add_node(PlatformNode::Device(DeviceNode::new(
        DeviceClass::Network,
        DeviceLocator::Virtual {
            transport: 0,
            identifier: 1,
        },
        DeviceCapabilities::from_bits(0),
        p(1),
    )))
    .unwrap();
    let base = b.finalize().unwrap();

    let a_key = SemanticKey::Device {
        class: DeviceClass::Network,
        locator: DeviceLocator::Virtual {
            transport: 0,
            identifier: 1,
        },
    };

    // B AliasOf A
    let mut fb =
        AdapterFragmentBuilder::<2, 2>::try_new(FragmentId::new(11), FirmwareSource::Synthetic, 0)
            .unwrap();
    let b_node = fb
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 2,
            },
            DeviceCapabilities::from_bits(0),
            p(2),
        )))
        .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::AliasOf,
        source: FragmentEndpoint::Local(b_node),
        target: FragmentEndpoint::External(a_key),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<8, 8, 2> =
        merge_fragment(&base, &fragment, GraphId::new(12)).unwrap();
    assert_eq!(out.report().fragment_relations_inserted, 1);
    assert_eq!(out.graph().relation_count(), 1);

    // Reverse direction A AliasOf B is a different relation — not reuse.
    let mut b2 = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(13)).unwrap();
    let a = b2
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(3),
        )))
        .unwrap();
    let bdev = b2
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 2,
            },
            DeviceCapabilities::from_bits(0),
            p(4),
        )))
        .unwrap();
    b2.add_relation(Relation::new(RelationKind::AliasOf, bdev, a))
        .unwrap();
    let base2 = b2.finalize().unwrap();

    let mut fb2 =
        AdapterFragmentBuilder::<0, 2>::try_new(FragmentId::new(14), FirmwareSource::Synthetic, 0)
            .unwrap();
    let b_key = SemanticKey::Device {
        class: DeviceClass::Network,
        locator: DeviceLocator::Virtual {
            transport: 0,
            identifier: 2,
        },
    };
    fb2.add_relation(FragmentRelation {
        kind: AdapterRelationKind::AliasOf,
        source: FragmentEndpoint::External(a_key),
        target: FragmentEndpoint::External(b_key),
    })
    .unwrap();
    let fragment2 = fb2.finalize().unwrap();

    let out2: FragmentMergeOutput<8, 8, 0> =
        merge_fragment(&base2, &fragment2, GraphId::new(15)).unwrap();
    // Reverse is a new directed edge, not a semantic duplicate of B→A.
    assert_eq!(out2.report().fragment_relations_inserted, 1);
    assert_eq!(out2.report().fragment_relations_reused, 0);
    assert_eq!(out2.graph().relation_count(), 2);
}

#[test]
fn cross_syntax_contains_reused_as_bus_parent() {
    let mut b = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(20)).unwrap();
    let bus = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(1),
        }))
        .unwrap();
    let dev = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Input,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(2),
        )))
        .unwrap();
    // Base stores Contains(Bus, Device) — dual of AttachedToBus / BusParent.
    b.add_relation(Relation::new(RelationKind::Contains, bus, dev))
        .unwrap();
    let base = b.finalize().unwrap();

    let bus_key = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 0,
    };
    let dev_key = SemanticKey::Device {
        class: DeviceClass::Input,
        locator: DeviceLocator::Virtual {
            transport: 0,
            identifier: 1,
        },
    };

    let mut fb =
        AdapterFragmentBuilder::<0, 2>::try_new(FragmentId::new(21), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::External(dev_key),
        target: FragmentEndpoint::External(bus_key),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<8, 8, 0> =
        merge_fragment(&base, &fragment, GraphId::new(22)).unwrap();

    assert_eq!(out.report().fragment_relations_inserted, 0);
    assert_eq!(out.report().fragment_relations_reused, 1);
    assert_eq!(out.graph().relation_count(), 1);
    // Storage form of the base edge is preserved (Contains), not rewritten.
    let stored = out.graph().iter_relations().next().unwrap();
    assert_eq!(stored.kind, RelationKind::Contains);
    assert_eq!(stored.flags, 0);
}

#[test]
fn relation_flags_always_zero_after_merge() {
    let mut b = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(30)).unwrap();
    let bus = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(1),
        }))
        .unwrap();
    let dev = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(2),
        )))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus))
        .unwrap();
    let base = b.finalize().unwrap();

    let mut fb =
        AdapterFragmentBuilder::<2, 2>::try_new(FragmentId::new(31), FirmwareSource::Synthetic, 0)
            .unwrap();
    let cpu = fb
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            9,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            p(3),
        )))
        .unwrap();
    let numa = fb
        .add_node(PlatformNode::Numa(NumaNode {
            domain_id: 0,
            enabled: EnabledState::Enabled,
            provenance: p(4),
        }))
        .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::NumaParent,
        source: FragmentEndpoint::Local(cpu),
        target: FragmentEndpoint::Local(numa),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<8, 8, 2> =
        merge_fragment(&base, &fragment, GraphId::new(32)).unwrap();
    for rel in out.graph().iter_relations() {
        assert_eq!(rel.flags, 0);
    }
}
