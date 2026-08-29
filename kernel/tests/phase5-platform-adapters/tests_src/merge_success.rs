//! Successful transactional fragment merge paths (P2-R1).

use crate::platform::adapters::{
    AdapterError, AdapterFragment, AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint,
    FragmentId, FragmentMergeOutput, FragmentNodeId, FragmentRelation, merge_fragment,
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
    CanonicalSnapshot, FirmwareSource, GraphId, PlatformError, PlatformGraph, PlatformGraphBuilder,
    PlatformNode, Provenance, Relation, RelationKind, SemanticKey,
};

fn p(object: u64) -> Provenance {
    Provenance {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: object,
    }
}

fn p_src(source: FirmwareSource, instance: u32, object: u64) -> Provenance {
    Provenance {
        source,
        source_instance: instance,
        source_object: object,
    }
}

fn cpu(hw: u64, object: u64) -> PlatformNode {
    PlatformNode::Cpu(CpuNode::new(
        0,
        hw,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p(object),
    ))
}

fn cpu_with_prov(hw: u64, prov: Provenance) -> PlatformNode {
    PlatformNode::Cpu(CpuNode::new(
        0,
        hw,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        prov,
    ))
}

fn empty_graph<const N: usize, const R: usize>(gid: u32) -> PlatformGraph<N, R> {
    PlatformGraphBuilder::<N, R>::try_new(GraphId::new(gid))
        .unwrap()
        .finalize()
        .unwrap()
}

fn finalize_builder<const N: usize, const R: usize>(
    b: PlatformGraphBuilder<N, R>,
) -> PlatformGraph<N, R> {
    b.finalize().unwrap()
}

fn fragment_snapshot<const N: usize, const R: usize>(
    f: &AdapterFragment<N, R>,
) -> (
    FragmentId,
    usize,
    usize,
    Vec<PlatformNode>,
    Vec<FragmentRelation>,
) {
    let nodes: Vec<PlatformNode> = f.iter_nodes().map(|(_, n)| *n).collect();
    let rels: Vec<FragmentRelation> = f.iter_relations().copied().collect();
    (
        f.fragment_id(),
        f.node_count(),
        f.relation_count(),
        nodes,
        rels,
    )
}

#[test]
fn empty_base_two_cpus() {
    let base = empty_graph::<16, 16>(1);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let mut fb =
        AdapterFragmentBuilder::<4, 0>::try_new(FragmentId::new(10), FirmwareSource::Synthetic, 0)
            .unwrap();
    let a = fb.add_node(cpu(1, 1)).unwrap();
    let b = fb.add_node(cpu(2, 2)).unwrap();
    let fragment = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&fragment);

    let out: FragmentMergeOutput<16, 16, 4> =
        merge_fragment(&base, &fragment, GraphId::new(200)).unwrap();

    assert_eq!(out.graph().graph_id(), GraphId::new(200));
    assert!(out.graph().is_finalized());
    assert!(out.graph().query_view().is_ok());
    assert!(CanonicalSnapshot::from_graph(out.graph()).is_ok());
    assert_eq!(out.graph().node_count(), 2);
    assert_eq!(out.report().base_nodes_copied, 0);
    assert_eq!(out.report().base_relations_copied, 0);
    assert_eq!(out.report().fragment_nodes_inserted, 2);
    assert_eq!(out.report().fragment_nodes_reused, 0);
    assert_eq!(out.node_map().len(), 2);
    assert_eq!(
        out.node_map().resolve(a).unwrap().graph_id(),
        GraphId::new(200)
    );
    assert_eq!(
        out.node_map().resolve(b).unwrap().graph_id(),
        GraphId::new(200)
    );

    // Base and fragment unchanged.
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(base.node_count(), 0);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn no_op_empty_fragment_on_nonempty_base() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(11)).unwrap();
    b.add_node(cpu(7, 1)).unwrap();
    b.add_node(cpu(8, 2)).unwrap();
    let base = finalize_builder(b);
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();
    let base_nc = base.node_count();
    let base_rc = base.relation_count();

    let fragment =
        AdapterFragmentBuilder::<0, 0>::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap();

    let out: FragmentMergeOutput<8, 8, 0> =
        merge_fragment(&base, &fragment, GraphId::new(99)).unwrap();

    assert_eq!(out.report().base_nodes_copied as usize, base_nc);
    assert_eq!(out.report().base_relations_copied as usize, base_rc);
    assert_eq!(out.report().fragment_nodes_inserted, 0);
    assert_eq!(out.report().fragment_nodes_reused, 0);
    assert_eq!(out.report().fragment_relations_inserted, 0);
    assert_eq!(out.report().fragment_relations_reused, 0);
    assert_ne!(out.graph().graph_id(), base.graph_id());

    let out_snap = CanonicalSnapshot::from_graph(out.graph()).unwrap();
    assert!(base_snap.semantically_eq(&out_snap));
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
}

#[test]
fn node_reuse_same_semantic_different_provenance() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(20)).unwrap();
    let old_id = b
        .add_node(cpu_with_prov(42, p_src(FirmwareSource::Synthetic, 0, 100)))
        .unwrap();
    let base = finalize_builder(b);
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();

    // Same semantic CPU (hw_id 42), different provenance.
    let mut fb =
        AdapterFragmentBuilder::<2, 0>::try_new(FragmentId::new(30), FirmwareSource::Acpi, 1)
            .unwrap();
    let local = fb
        .add_node(cpu_with_prov(42, p_src(FirmwareSource::Acpi, 1, 999)))
        .unwrap();
    let fragment = fb.finalize().unwrap();
    let frag_before = fragment_snapshot(&fragment);

    let out: FragmentMergeOutput<8, 8, 2> =
        merge_fragment(&base, &fragment, GraphId::new(21)).unwrap();

    assert_eq!(out.report().fragment_nodes_inserted, 0);
    assert_eq!(out.report().fragment_nodes_reused, 1);
    assert_eq!(out.graph().node_count(), 1);

    let mapped = out.node_map().resolve(local).unwrap();
    assert_eq!(mapped.graph_id(), GraphId::new(21));
    // Old base NodeId is foreign on the output graph.
    assert_eq!(
        out.graph().get_node(old_id).err(),
        Some(PlatformError::ForeignNodeId)
    );
    assert!(out.graph().get_node(mapped).is_ok());
    // Base NodeIds remain valid on the base.
    assert!(base.get_node(old_id).is_ok());
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(fragment_snapshot(&fragment), frag_before);
}

#[test]
fn external_resolution_against_base() {
    let mut b: PlatformGraphBuilder<32, 32> =
        PlatformGraphBuilder::try_new(GraphId::new(40)).unwrap();
    let numa = b
        .add_node(PlatformNode::Numa(NumaNode {
            domain_id: 0,
            enabled: EnabledState::Enabled,
            provenance: p(1),
        }))
        .unwrap();
    let bus = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(2),
        }))
        .unwrap();
    let iommu = b
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 0,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: false,
            page_size_mask: 1 << 12,
            provenance: p(3),
        }))
        .unwrap();
    let irq = b
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: 0,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: true,
            provenance: p(4),
        }))
        .unwrap();
    let mem = b
        .add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::from_bits(0),
            p(5),
        )))
        .unwrap();
    let fw = b
        .add_node(PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: 50,
            object_tag: 0,
            provenance: p(6),
        }))
        .unwrap();
    let alias_tgt = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 7,
            },
            DeviceCapabilities::from_bits(0),
            p(7),
        )))
        .unwrap();
    let _ = (numa, bus, iommu, irq, mem, fw, alias_tgt);
    let base = finalize_builder(b);

    let mut fb =
        AdapterFragmentBuilder::<4, 16>::try_new(FragmentId::new(41), FirmwareSource::Synthetic, 0)
            .unwrap();
    let dev = fb
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Storage,
            DeviceLocator::Virtual {
                transport: 1,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(10),
        )))
        .unwrap();
    let cpu_n = fb.add_node(cpu(99, 11)).unwrap();

    let numa_key = SemanticKey::Numa { domain_id: 0 };
    let bus_key = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 0,
    };
    let iommu_key = SemanticKey::Iommu { unit_id: 0 };
    let irq_key = SemanticKey::InterruptDomain {
        domain_id: 0,
        class: InterruptDomainClass::Global,
    };
    let mem_key = SemanticKey::MemoryRegion {
        base: 0x1000,
        length: 0x1000,
        kind: MemoryKind::Usable,
    };
    let fw_key = SemanticKey::Firmware {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: 50,
    };
    let alias_key = SemanticKey::Device {
        class: DeviceClass::Network,
        locator: DeviceLocator::Virtual {
            transport: 0,
            identifier: 7,
        },
    };

    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::NumaParent,
        source: FragmentEndpoint::Local(cpu_n),
        target: FragmentEndpoint::External(numa_key),
    })
    .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::External(bus_key),
    })
    .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::IommuManager,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::External(iommu_key),
    })
    .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::ServedByInterruptDomain,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::External(irq_key),
    })
    .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BackedByMemory,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::External(mem_key),
    })
    .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::DescribedByFirmware,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::External(fw_key),
    })
    .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::AliasOf,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::External(alias_key),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<32, 32, 4> =
        merge_fragment(&base, &fragment, GraphId::new(42)).unwrap();

    assert_eq!(out.report().external_references_resolved, 7);
    assert_eq!(out.report().fragment_nodes_inserted, 2);
    assert_eq!(out.report().fragment_relations_inserted, 7);

    let mapped_dev = out.node_map().resolve(dev).unwrap();
    let mapped_cpu = out.node_map().resolve(cpu_n).unwrap();
    assert_eq!(mapped_dev.graph_id(), GraphId::new(42));
    assert_eq!(mapped_cpu.graph_id(), GraphId::new(42));

    // No relation endpoint may be a base-graph NodeId.
    for rel in out.graph().iter_relations() {
        assert_eq!(rel.source.graph_id(), GraphId::new(42));
        assert_eq!(rel.target.graph_id(), GraphId::new(42));
        assert!(out.graph().get_node(rel.source).is_ok());
        assert!(out.graph().get_node(rel.target).is_ok());
    }
}

#[test]
fn all_eight_relation_kinds_materialized() {
    let base: PlatformGraph<32, 32> = empty_graph(50);

    let mut fb = AdapterFragmentBuilder::<16, 16>::try_new(
        FragmentId::new(51),
        FirmwareSource::Synthetic,
        0,
    )
    .unwrap();
    let numa = fb
        .add_node(PlatformNode::Numa(NumaNode {
            domain_id: 1,
            enabled: EnabledState::Enabled,
            provenance: p(1),
        }))
        .unwrap();
    let bus = fb
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 1,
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
            unit_id: 1,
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
            domain_id: 1,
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
            0x8000,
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
                transport: 2,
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
                transport: 2,
                identifier: 2,
            },
            DeviceCapabilities::from_bits(0),
            p(9),
        )))
        .unwrap();
    let cpu_n = fb.add_node(cpu(55, 10)).unwrap();

    let rels = [
        (
            AdapterRelationKind::NumaParent,
            FragmentEndpoint::Local(cpu_n),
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
    for (kind, source, target) in rels {
        fb.add_relation(FragmentRelation {
            kind,
            source,
            target,
        })
        .unwrap();
    }
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<32, 32, 16> =
        merge_fragment(&base, &fragment, GraphId::new(52)).unwrap();

    assert_eq!(out.report().fragment_relations_inserted, 8);
    let expected = [
        RelationKind::BelongsToNuma,
        RelationKind::AttachedToBus,
        RelationKind::ChildOf,
        RelationKind::ManagedByIommu,
        RelationKind::ServedByInterruptDomain,
        RelationKind::BackedByMemory,
        RelationKind::DescribedByFirmware,
        RelationKind::AliasOf,
    ];
    let kinds: Vec<RelationKind> = out.graph().iter_relations().map(|r| r.kind).collect();
    assert_eq!(kinds.len(), 8);
    for k in expected {
        assert!(kinds.contains(&k), "missing {k:?}");
    }
    for r in out.graph().iter_relations() {
        assert_eq!(r.flags, 0);
    }
}

#[test]
fn relation_reuse_idempotent_and_cross_syntax() {
    // Base: Device AttachedToBus Bus
    let mut b: PlatformGraphBuilder<16, 16> =
        PlatformGraphBuilder::try_new(GraphId::new(60)).unwrap();
    let bus = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 5,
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
                identifier: 5,
            },
            DeviceCapabilities::from_bits(0),
            p(2),
        )))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus))
        .unwrap();
    let base = finalize_builder(b);

    let bus_key = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 5,
    };
    let dev_key = SemanticKey::Device {
        class: DeviceClass::Input,
        locator: DeviceLocator::Virtual {
            transport: 0,
            identifier: 5,
        },
    };

    let mut fb =
        AdapterFragmentBuilder::<0, 2>::try_new(FragmentId::new(61), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::External(dev_key),
        target: FragmentEndpoint::External(bus_key),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<16, 16, 0> =
        merge_fragment(&base, &fragment, GraphId::new(62)).unwrap();
    assert_eq!(out.report().fragment_relations_inserted, 0);
    assert_eq!(out.report().fragment_relations_reused, 1);
    assert_eq!(out.graph().relation_count(), 1);

    // Cross-syntax: base stores Contains; fragment supplies BusParent.
    let mut b2: PlatformGraphBuilder<16, 16> =
        PlatformGraphBuilder::try_new(GraphId::new(63)).unwrap();
    let bus2 = b2
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 6,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(3),
        }))
        .unwrap();
    let dev2 = b2
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Input,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 6,
            },
            DeviceCapabilities::from_bits(0),
            p(4),
        )))
        .unwrap();
    b2.add_relation(Relation::new(RelationKind::Contains, bus2, dev2))
        .unwrap();
    let base2 = finalize_builder(b2);

    let bus_key2 = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 6,
    };
    let dev_key2 = SemanticKey::Device {
        class: DeviceClass::Input,
        locator: DeviceLocator::Virtual {
            transport: 0,
            identifier: 6,
        },
    };
    let mut fb2 =
        AdapterFragmentBuilder::<0, 2>::try_new(FragmentId::new(64), FirmwareSource::Synthetic, 0)
            .unwrap();
    fb2.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::External(dev_key2),
        target: FragmentEndpoint::External(bus_key2),
    })
    .unwrap();
    let fragment2 = fb2.finalize().unwrap();

    let out2: FragmentMergeOutput<16, 16, 0> =
        merge_fragment(&base2, &fragment2, GraphId::new(65)).unwrap();
    assert_eq!(out2.report().fragment_relations_inserted, 0);
    assert_eq!(out2.report().fragment_relations_reused, 1);
    assert_eq!(out2.graph().relation_count(), 1);
}

#[test]
fn idempotent_double_merge() {
    let base0 = empty_graph::<16, 16>(70);
    let mut fb =
        AdapterFragmentBuilder::<4, 4>::try_new(FragmentId::new(71), FirmwareSource::Synthetic, 0)
            .unwrap();
    let a = fb.add_node(cpu(1, 1)).unwrap();
    let b = fb.add_node(cpu(2, 2)).unwrap();
    let bus = fb
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p(3),
        }))
        .unwrap();
    let dev = fb
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(4),
        )))
        .unwrap();
    fb.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(dev),
        target: FragmentEndpoint::Local(bus),
    })
    .unwrap();
    let fragment = fb.finalize().unwrap();
    let _ = (a, b);

    let graph1: FragmentMergeOutput<16, 16, 4> =
        merge_fragment(&base0, &fragment, GraphId::new(72)).unwrap();
    let graph1_inner = graph1.into_parts().0;

    let graph2: FragmentMergeOutput<16, 16, 4> =
        merge_fragment(&graph1_inner, &fragment, GraphId::new(73)).unwrap();

    assert_eq!(graph2.report().fragment_nodes_inserted, 0);
    assert_eq!(graph2.report().fragment_nodes_reused, 4);
    assert_eq!(graph2.report().fragment_relations_inserted, 0);
    assert_eq!(graph2.report().fragment_relations_reused, 1);

    let s1 = CanonicalSnapshot::from_graph(&graph1_inner).unwrap();
    let s2 = CanonicalSnapshot::from_graph(graph2.graph()).unwrap();
    assert!(s1.semantically_eq(&s2));
    assert_ne!(graph1_inner.graph_id(), graph2.graph().graph_id());
}

#[test]
fn node_map_handles_and_iterator() {
    let base = empty_graph::<8, 8>(80);
    let mut fb =
        AdapterFragmentBuilder::<4, 0>::try_new(FragmentId::new(81), FirmwareSource::Synthetic, 0)
            .unwrap();
    let n0 = fb.add_node(cpu(1, 1)).unwrap();
    let n1 = fb.add_node(cpu(2, 2)).unwrap();
    let n2 = fb.add_node(cpu(3, 3)).unwrap();
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<8, 8, 4> =
        merge_fragment(&base, &fragment, GraphId::new(82)).unwrap();
    let map = out.node_map();

    // Valid resolves
    assert!(map.resolve(n0).is_ok());
    assert!(map.resolve(n1).is_ok());
    assert!(map.resolve(n2).is_ok());

    // Emission order
    let order: Vec<FragmentNodeId> = map.iter().map(|b| b.fragment_node).collect();
    assert_eq!(order, vec![n0, n1, n2]);

    // Foreign fragment
    let mut other =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(999), FirmwareSource::Synthetic, 0)
            .unwrap();
    let foreign = other.add_node(cpu(9, 9)).unwrap();
    assert_eq!(
        map.resolve(foreign),
        Err(AdapterError::ForeignFragmentNodeId)
    );

    // Clone + fused iterator
    let mut it = map.iter().clone();
    assert_eq!(it.next().map(|b| b.fragment_node), Some(n0));
    assert_eq!(it.next().map(|b| b.fragment_node), Some(n1));
    assert_eq!(it.next().map(|b| b.fragment_node), Some(n2));
    assert!(it.next().is_none());
    assert!(it.next().is_none()); // fused

    // Reused handle still maps
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(83)).unwrap();
    b.add_node(cpu(1, 50)).unwrap();
    let base2 = finalize_builder(b);
    let mut fb2 =
        AdapterFragmentBuilder::<1, 0>::try_new(FragmentId::new(84), FirmwareSource::Synthetic, 0)
            .unwrap();
    let reused_local = fb2.add_node(cpu(1, 51)).unwrap();
    let frag2 = fb2.finalize().unwrap();
    let out2: FragmentMergeOutput<8, 8, 1> =
        merge_fragment(&base2, &frag2, GraphId::new(85)).unwrap();
    assert_eq!(out2.report().fragment_nodes_reused, 1);
    assert!(out2.node_map().resolve(reused_local).is_ok());
}

#[test]
fn output_order_base_then_new_fragment_nodes() {
    let mut b: PlatformGraphBuilder<8, 8> =
        PlatformGraphBuilder::try_new(GraphId::new(90)).unwrap();
    b.add_node(cpu(10, 1)).unwrap();
    b.add_node(cpu(20, 2)).unwrap();
    let base = finalize_builder(b);

    let mut fb =
        AdapterFragmentBuilder::<4, 0>::try_new(FragmentId::new(91), FirmwareSource::Synthetic, 0)
            .unwrap();
    // Reuse first base CPU, insert a new one.
    fb.add_node(cpu(10, 99)).unwrap();
    fb.add_node(cpu(30, 3)).unwrap();
    let fragment = fb.finalize().unwrap();

    let out: FragmentMergeOutput<8, 8, 4> =
        merge_fragment(&base, &fragment, GraphId::new(92)).unwrap();

    assert_eq!(out.graph().node_count(), 3); // 2 base + 1 new
    assert_eq!(out.report().fragment_nodes_reused, 1);
    assert_eq!(out.report().fragment_nodes_inserted, 1);

    let keys: Vec<SemanticKey> = out
        .graph()
        .iter_nodes()
        .map(|(_, n)| n.semantic_key())
        .collect();
    assert_eq!(
        keys,
        vec![
            SemanticKey::Cpu {
                architecture: ArchitectureClass::Synthetic,
                hardware_id: 10,
            },
            SemanticKey::Cpu {
                architecture: ArchitectureClass::Synthetic,
                hardware_id: 20,
            },
            SemanticKey::Cpu {
                architecture: ArchitectureClass::Synthetic,
                hardware_id: 30,
            },
        ]
    );
}
