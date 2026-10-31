//! Public API surface tests (ensure we don't accidentally export too much).

use crate::platform as m;
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
};
use crate::platform::node::{BusNode, CpuNode, DeviceNode, PlatformNode};
use crate::platform::provenance::Provenance;
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::{
    FinalizedGraphView, GraphId, NodeId, NodeIter, PlatformError, PlatformGraphBuilder,
    RelationIter,
};

#[test]
fn public_types_exist() {
    let _ = core::any::type_name::<m::PlatformError>();
    let _ = core::any::type_name::<m::NodeId>();
    let _ = core::any::type_name::<m::PlatformNode>();
    let _ = core::any::type_name::<m::PlatformGraphBuilder<4, 4>>();
    let _ = core::any::type_name::<FinalizedGraphView<'_, 4, 4>>();
    let _ = core::any::type_name::<NodeIter<'_, 4, 4>>();
    let _ = core::any::type_name::<RelationIter<'_, 4, 4>>();
    let _ = PlatformError::UnexpectedNodeKind;
}

#[test]
fn public_query_api_methods_compile() {
    let mut b: PlatformGraphBuilder<8, 16> =
        PlatformGraphBuilder::try_new(GraphId::new(1)).unwrap();
    let p = Provenance::synthetic(0, 0);
    let cpu = b
        .add_node(PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            p,
        )))
        .unwrap();
    let numa = b
        .add_node(PlatformNode::Numa(
            crate::platform::node::NumaNode {
                domain_id: 0,
                enabled: EnabledState::Enabled,
                provenance: p,
            },
        ))
        .unwrap();
    let bus = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p,
        }))
        .unwrap();
    let dev = b
        .add_node(PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Platform {
                namespace: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p,
        )))
        .unwrap();
    let iommu = b
        .add_node(PlatformNode::Iommu(
            crate::platform::node::IommuUnitNode {
                unit_id: 0,
                input_address_width: 48,
                output_address_width: 48,
                coherency: false,
                interrupt_remapping: false,
                page_size_mask: 1 << 12,
                provenance: p,
            },
        ))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::BelongsToNuma, cpu, numa))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::AttachedToBus, dev, bus))
        .unwrap();
    b.add_relation(Relation::new(RelationKind::ManagedByIommu, dev, iommu))
        .unwrap();
    let g = b.finalize().unwrap();

    // Named base iterators are public.
    let mut nodes: NodeIter<'_, 8, 16> = g.iter_nodes();
    assert!(nodes.next().is_some());
    let mut rels: RelationIter<'_, 8, 16> = g.iter_relations();
    assert!(rels.next().is_some());

    // query_view and FinalizedGraphView methods.
    let view: FinalizedGraphView<'_, 8, 16> = g.query_view().unwrap();
    assert_eq!(view.graph_id(), g.graph_id());
    let _ = view.nodes_of_kind(m::NodeKind::Cpu).count();
    let _ = view.find_by_semantic_key(&g.get_node(cpu).unwrap().semantic_key());
    let _ = view
        .nodes_from_provenance_source(m::FirmwareSource::Synthetic)
        .count();
    let _ = view.relations_of_kind(RelationKind::AttachedToBus).count();
    let _ = view.relations_from(cpu).unwrap().count();
    let _ = view.relations_to(numa).unwrap().count();
    let _ = view.devices_on_bus(bus).unwrap().count();
    let _ = view.cpus_in_numa(numa).unwrap().count();
    let _ = view.devices_managed_by_iommu(iommu).unwrap().count();

    // Invalid id path remains precise.
    assert_eq!(
        view.relations_from(NodeId::INVALID).err(),
        Some(PlatformError::InvalidNodeId)
    );
}
