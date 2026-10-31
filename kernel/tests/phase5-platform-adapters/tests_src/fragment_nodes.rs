//! Fragment node insertion, capacity, provenance, ownership, and atomicity.

use crate::platform::adapters::{
    AdapterError, AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId,
    FragmentRelation, MAX_FRAGMENT_NODE_SLOTS, fragment_capacity_is_representable,
};
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    InterruptDomainClass, MemoryAttributes, MemoryKind,
};
use crate::platform::node::{
    BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
    MemoryRegionNode, NumaNode, TimerSourceNode,
};
use crate::platform::{FirmwareSource, PlatformError, PlatformNode, Provenance};

fn fid(v: u32) -> FragmentId {
    FragmentId::new(v)
}

fn prov(source: FirmwareSource, instance: u32, object: u64) -> Provenance {
    Provenance {
        source,
        source_instance: instance,
        source_object: object,
    }
}

fn cpu(hw: u64, p: Provenance) -> PlatformNode {
    PlatformNode::Cpu(CpuNode::new(
        0,
        hw,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ))
}

#[test]
fn capacity_authority_bounds() {
    assert_eq!(MAX_FRAGMENT_NODE_SLOTS, 65_536);
    assert!(fragment_capacity_is_representable(0));
    assert!(fragment_capacity_is_representable(1));
    assert!(fragment_capacity_is_representable(65_536));
    assert!(!fragment_capacity_is_representable(65_537));
    assert!(!fragment_capacity_is_representable(usize::MAX));
}

#[test]
fn invalid_fragment_id_rejected() {
    match AdapterFragmentBuilder::<4, 0>::try_new(
        FragmentId::invalid(),
        FirmwareSource::Synthetic,
        0,
    ) {
        Err(err) => assert_eq!(err, AdapterError::InvalidFragmentId),
        Ok(_) => panic!("invalid FragmentId must be rejected"),
    }
}

#[test]
fn zero_and_one_capacity() {
    let mut b0: AdapterFragmentBuilder<0, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let err = b0
        .add_node(cpu(1, prov(FirmwareSource::Synthetic, 0, 0)))
        .unwrap_err();
    assert_eq!(err, AdapterError::FragmentNodeCapacityExceeded);
    assert_eq!(b0.node_count(), 0);
    let f0 = b0.finalize().unwrap();
    assert_eq!(f0.node_count(), 0);
    assert_eq!(f0.fragment_id(), fid(1));

    let mut b1: AdapterFragmentBuilder<1, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let id = b1
        .add_node(cpu(1, prov(FirmwareSource::Synthetic, 0, 0)))
        .unwrap();
    assert_eq!(id.fragment_id(), fid(1));
    assert_eq!(b1.node_count(), 1);
    let err = b1
        .add_node(cpu(2, prov(FirmwareSource::Synthetic, 0, 1)))
        .unwrap_err();
    assert_eq!(err, AdapterError::FragmentNodeCapacityExceeded);
    assert_eq!(b1.node_count(), 1);
    let f = b1.finalize().unwrap();
    assert_eq!(f.node_count(), 1);
    assert!(f.get_node(id).is_ok());
}

#[test]
fn oversized_capacity_rejected_without_giant_arrays() {
    // Pure numeric authority (no monomorphized giant storage).
    assert!(!fragment_capacity_is_representable(65_537));

    // Direct constructor rejection with oversized stack reservation, matching
    // the model capacity_contract approach — rejects before storing nodes.
    const TEST_STACK: usize = 256 * 1024 * 1024;
    let handle = std::thread::Builder::new()
        .name("oversized-fragment-capacity".into())
        .stack_size(TEST_STACK)
        .spawn(|| {
            match AdapterFragmentBuilder::<65_537, 0>::try_new(fid(1), FirmwareSource::Synthetic, 0)
            {
                Err(AdapterError::UnsupportedFragmentCapacity) => {}
                Err(other) => panic!("unexpected error: {other:?}"),
                Ok(_) => panic!("oversized fragment capacity was accepted"),
            }
        })
        .expect("thread");
    handle.join().expect("join");
}

#[test]
fn all_nine_node_kinds() {
    let p = prov(FirmwareSource::Synthetic, 1, 0);
    let mut b: AdapterFragmentBuilder<16, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 1).unwrap();

    let nodes = [
        PlatformNode::Cpu(CpuNode::new(
            0,
            10,
            EnabledState::Enabled,
            true,
            ArchitectureClass::Synthetic,
            p,
        )),
        PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::from_bits(0),
            p,
        )),
        PlatformNode::Numa(NumaNode {
            domain_id: 0,
            enabled: EnabledState::Enabled,
            provenance: p,
        }),
        PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id: 0,
            class: InterruptDomainClass::Global,
            supports_edge: true,
            supports_level: true,
            supports_active_high: true,
            supports_active_low: true,
            msi_capable: true,
            provenance: p,
        }),
        PlatformNode::Timer(TimerSourceNode {
            timer_id: 0,
            scope: 0,
            frequency_hz: Some(1_000_000),
            monotonic: true,
            periodic: true,
            per_cpu: false,
            provenance: p,
        }),
        PlatformNode::Bus(BusNode {
            bus_id: 0,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: p,
        }),
        PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p,
        )),
        PlatformNode::Iommu(IommuUnitNode {
            unit_id: 0,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: false,
            page_size_mask: 1 << 12,
            provenance: p,
        }),
        PlatformNode::Firmware(FirmwareNode {
            source: FirmwareSource::Synthetic,
            source_instance: 1,
            source_object: 99,
            object_tag: 0,
            provenance: p,
        }),
    ];

    for n in nodes {
        b.add_node(n).unwrap();
    }
    assert_eq!(b.node_count(), 9);
    let f = b.finalize().unwrap();
    assert_eq!(f.node_count(), 9);
    assert_eq!(f.iter_nodes().count(), 9);
    for (id, _) in f.iter_nodes() {
        assert_eq!(id.fragment_id(), fid(1));
    }
}

#[test]
fn validate_local_propagated() {
    let mut b: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let bad = PlatformNode::MemoryRegion(MemoryRegionNode {
        base: 0,
        length: 0,
        kind: MemoryKind::Usable,
        attributes: MemoryAttributes::from_bits(0),
        provenance: prov(FirmwareSource::Synthetic, 0, 0),
    });
    let err = b.add_node(bad).unwrap_err();
    assert_eq!(err, AdapterError::Model(PlatformError::EmptyInterval));
    assert_eq!(b.node_count(), 0);
}

#[test]
fn provenance_source_and_instance_mismatch() {
    let mut b: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 3).unwrap();

    let wrong_source = cpu(1, prov(FirmwareSource::Acpi, 3, 0));
    assert_eq!(
        b.add_node(wrong_source).unwrap_err(),
        AdapterError::ProvenanceMismatch
    );
    assert_eq!(b.node_count(), 0);

    let wrong_instance = cpu(2, prov(FirmwareSource::Synthetic, 9, 0));
    assert_eq!(
        b.add_node(wrong_instance).unwrap_err(),
        AdapterError::ProvenanceMismatch
    );
    assert_eq!(b.node_count(), 0);
}

#[test]
fn duplicate_semantic_reuses_handle() {
    let mut b: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let p0 = prov(FirmwareSource::Synthetic, 0, 0);
    let p1 = prov(FirmwareSource::Synthetic, 0, 99); // different provenance object
    let n1 = cpu(42, p0);
    let n2 = cpu(42, p1); // same semantic key + form
    let id1 = b.add_node(n1).unwrap();
    let id2 = b.add_node(n2).unwrap();
    assert_eq!(id1, id2);
    assert_eq!(b.node_count(), 1);
}

#[test]
fn conflicting_payload_rejected_atomically() {
    let mut b: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let p = prov(FirmwareSource::Synthetic, 0, 0);
    // Same hardware_id key, different enabled state → conflict
    let a = PlatformNode::Cpu(CpuNode::new(
        0,
        7,
        EnabledState::Enabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ));
    let c = PlatformNode::Cpu(CpuNode::new(
        0,
        7,
        EnabledState::Disabled,
        false,
        ArchitectureClass::Synthetic,
        p,
    ));
    b.add_node(a).unwrap();
    let err = b.add_node(c).unwrap_err();
    assert_eq!(err, AdapterError::Model(PlatformError::ConflictingNode));
    assert_eq!(b.node_count(), 1);
}

#[test]
fn capacity_full_is_atomic() {
    let mut b: AdapterFragmentBuilder<2, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    b.add_node(cpu(1, prov(FirmwareSource::Synthetic, 0, 0)))
        .unwrap();
    b.add_node(cpu(2, prov(FirmwareSource::Synthetic, 0, 1)))
        .unwrap();
    let err = b
        .add_node(cpu(3, prov(FirmwareSource::Synthetic, 0, 2)))
        .unwrap_err();
    assert_eq!(err, AdapterError::FragmentNodeCapacityExceeded);
    assert_eq!(b.node_count(), 2);
}

#[test]
fn mutation_after_finalize_fragment_is_immutable() {
    let mut b: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    b.add_node(cpu(1, prov(FirmwareSource::Synthetic, 0, 0)))
        .unwrap();
    let f = b.finalize().unwrap();
    assert_eq!(f.node_count(), 1);
    assert_eq!(f.source(), FirmwareSource::Synthetic);
    assert_eq!(f.source_instance(), 0);
    // Fragment exposes no mutation API; builder was consumed by finalize.
    assert_eq!(f.iter_nodes().count(), 1);
    assert_eq!(f.relation_count(), 0);
}

#[test]
fn foreign_handle_rejected_on_relation_even_when_slot_occupied() {
    // 9.1: two fragments both occupy slot zero; A's id must not work in B.
    let mut a: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let mut b: AdapterFragmentBuilder<4, 4> =
        AdapterFragmentBuilder::try_new(fid(2), FirmwareSource::Synthetic, 0).unwrap();

    let id_a = a
        .add_node(cpu(1, prov(FirmwareSource::Synthetic, 0, 0)))
        .unwrap();
    let id_b = b
        .add_node(cpu(2, prov(FirmwareSource::Synthetic, 0, 1)))
        .unwrap();
    assert_eq!(id_a.fragment_id(), fid(1));
    assert_eq!(id_b.fragment_id(), fid(2));

    let err = b
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::AliasOf,
            source: FragmentEndpoint::Local(id_a),
            target: FragmentEndpoint::Local(id_b),
        })
        .unwrap_err();
    assert_eq!(err, AdapterError::ForeignFragmentNodeId);
    assert_eq!(b.relation_count(), 0);
}

#[test]
fn foreign_handle_lookup_on_wrong_fragment() {
    // 9.2: finalized fragments reject foreign ids even when slot zero is occupied.
    let mut a: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let mut b: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(2), FirmwareSource::Synthetic, 0).unwrap();
    let id_a = a
        .add_node(cpu(1, prov(FirmwareSource::Synthetic, 0, 0)))
        .unwrap();
    b.add_node(cpu(2, prov(FirmwareSource::Synthetic, 0, 1)))
        .unwrap();
    let fragment_a = a.finalize().unwrap();
    let fragment_b = b.finalize().unwrap();

    assert!(fragment_a.get_node(id_a).is_ok());
    assert_eq!(
        fragment_b.get_node(id_a).unwrap_err(),
        AdapterError::ForeignFragmentNodeId
    );
}

#[test]
fn same_fragment_handles_remain_valid_and_distinct_by_slot() {
    // 9.4
    let mut b: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(7), FirmwareSource::Synthetic, 0).unwrap();
    let id0 = b
        .add_node(cpu(1, prov(FirmwareSource::Synthetic, 0, 0)))
        .unwrap();
    let id1 = b
        .add_node(cpu(2, prov(FirmwareSource::Synthetic, 0, 1)))
        .unwrap();
    assert_ne!(id0, id1);
    assert_eq!(id0.fragment_id(), fid(7));
    assert_eq!(id1.fragment_id(), fid(7));
    let f = b.finalize().unwrap();
    assert!(f.get_node(id0).is_ok());
    assert!(f.get_node(id1).is_ok());
    assert_ne!(
        f.get_node(id0).unwrap().semantic_key(),
        f.get_node(id1).unwrap().semantic_key()
    );
}

#[test]
fn invalid_slot_same_fragment_is_invalid_fragment_node_id() {
    let mut b: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let id0 = b
        .add_node(cpu(1, prov(FirmwareSource::Synthetic, 0, 0)))
        .unwrap();
    let f = b.finalize().unwrap();
    // Only one node: a second-slot handle cannot be fabricated publicly.
    // Empty builder of same id with the first fragment's handle after zero nodes:
    let empty: AdapterFragmentBuilder<4, 0> =
        AdapterFragmentBuilder::try_new(fid(1), FirmwareSource::Synthetic, 0).unwrap();
    let empty_f = empty.finalize().unwrap();
    assert_eq!(
        empty_f.get_node(id0).unwrap_err(),
        AdapterError::InvalidFragmentNodeId
    );
    assert!(f.get_node(id0).is_ok());
}
