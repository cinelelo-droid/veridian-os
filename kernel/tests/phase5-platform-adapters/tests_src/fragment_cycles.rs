//! Local hierarchical cycle detection for fragment BusParent / FirmwareParent.

use crate::platform::adapters::{
    AdapterError, AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentId,
    FragmentNodeId, FragmentRelation,
};
use crate::platform::attributes::BusClass;
use crate::platform::node::{BusNode, FirmwareNode};
use crate::platform::{FirmwareSource, PlatformNode, Provenance, SemanticKey};

fn prov(object: u64) -> Provenance {
    Provenance {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: object,
    }
}

fn bus(id: u32) -> PlatformNode {
    PlatformNode::Bus(BusNode {
        bus_id: id,
        class: BusClass::Platform,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: prov(u64::from(id)),
    })
}

fn firmware(object: u64) -> PlatformNode {
    PlatformNode::Firmware(FirmwareNode {
        source: FirmwareSource::Synthetic,
        source_instance: 0,
        source_object: object,
        object_tag: object as u32,
        provenance: prov(object + 10_000),
    })
}

fn bus_parent(subject: FragmentNodeId, authority: FragmentNodeId) -> FragmentRelation {
    FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(subject),
        target: FragmentEndpoint::Local(authority),
    }
}

fn fw_parent(subject: FragmentNodeId, authority: FragmentNodeId) -> FragmentRelation {
    FragmentRelation {
        kind: AdapterRelationKind::FirmwareParent,
        source: FragmentEndpoint::Local(subject),
        target: FragmentEndpoint::Local(authority),
    }
}

#[test]
fn bus_parent_valid_chain_over_64() {
    const N: usize = 80;
    let mut b: AdapterFragmentBuilder<N, N> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let mut prev = b.add_node(bus(0)).unwrap();
    for i in 1..N {
        let id = b.add_node(bus(i as u32)).unwrap();
        b.add_relation(bus_parent(id, prev)).unwrap();
        prev = id;
    }
    let f = b.finalize().unwrap();
    assert_eq!(f.node_count(), N);
    assert_eq!(f.relation_count(), N - 1);
}

#[test]
fn bus_parent_cycle_of_two() {
    let mut b: AdapterFragmentBuilder<8, 8> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let a = b.add_node(bus(1)).unwrap();
    let c = b.add_node(bus(2)).unwrap();
    b.add_relation(bus_parent(a, c)).unwrap();
    b.add_relation(bus_parent(c, a)).unwrap();
    match b.finalize() {
        Err(AdapterError::FragmentHierarchyCycle) => {}
        Ok(_) => panic!("expected cycle"),
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn bus_parent_deep_cycle() {
    const N: usize = 40;
    let mut b: AdapterFragmentBuilder<N, N> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let mut ids = [None; N];
    for (i, slot) in ids.iter_mut().enumerate() {
        *slot = Some(b.add_node(bus(i as u32)).unwrap());
    }
    for i in 0..(N - 1) {
        b.add_relation(bus_parent(ids[i + 1].unwrap(), ids[i].unwrap()))
            .unwrap();
    }
    // Close the cycle: first under last
    b.add_relation(bus_parent(ids[0].unwrap(), ids[N - 1].unwrap()))
        .unwrap();
    match b.finalize() {
        Err(AdapterError::FragmentHierarchyCycle) => {}
        Ok(_) => panic!("expected cycle"),
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn bus_parent_fan_out_over_32() {
    const CHILDREN: usize = 40;
    let mut b: AdapterFragmentBuilder<{ CHILDREN + 1 }, { CHILDREN + 1 }> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let root = b.add_node(bus(0)).unwrap();
    for i in 1..=CHILDREN {
        let child = b.add_node(bus(i as u32)).unwrap();
        b.add_relation(bus_parent(child, root)).unwrap();
    }
    let f = b.finalize().unwrap();
    assert_eq!(f.node_count(), CHILDREN + 1);
    assert_eq!(f.relation_count(), CHILDREN);
}

#[test]
fn firmware_parent_valid_chain_over_64() {
    const N: usize = 80;
    let mut b: AdapterFragmentBuilder<N, N> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let mut prev = b.add_node(firmware(0)).unwrap();
    for i in 1..N {
        let id = b.add_node(firmware(i as u64)).unwrap();
        b.add_relation(fw_parent(id, prev)).unwrap();
        prev = id;
    }
    let f = b.finalize().unwrap();
    assert_eq!(f.node_count(), N);
    assert_eq!(f.relation_count(), N - 1);
}

#[test]
fn firmware_parent_cycle_of_two() {
    let mut b: AdapterFragmentBuilder<8, 8> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let a = b.add_node(firmware(1)).unwrap();
    let c = b.add_node(firmware(2)).unwrap();
    b.add_relation(fw_parent(a, c)).unwrap();
    b.add_relation(fw_parent(c, a)).unwrap();
    match b.finalize() {
        Err(AdapterError::FragmentHierarchyCycle) => {}
        Ok(_) => panic!("expected cycle"),
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn firmware_parent_deep_cycle() {
    const N: usize = 40;
    let mut b: AdapterFragmentBuilder<N, N> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let mut ids = [None; N];
    for (i, slot) in ids.iter_mut().enumerate() {
        *slot = Some(b.add_node(firmware(i as u64)).unwrap());
    }
    for i in 0..(N - 1) {
        b.add_relation(fw_parent(ids[i + 1].unwrap(), ids[i].unwrap()))
            .unwrap();
    }
    b.add_relation(fw_parent(ids[0].unwrap(), ids[N - 1].unwrap()))
        .unwrap();
    match b.finalize() {
        Err(AdapterError::FragmentHierarchyCycle) => {}
        Ok(_) => panic!("expected cycle"),
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn external_endpoints_do_not_create_false_local_cycle() {
    // A -> external, B -> A forms no local cycle even if external could later resolve to B.
    let mut b: AdapterFragmentBuilder<8, 8> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let a = b.add_node(bus(1)).unwrap();
    let c = b.add_node(bus(2)).unwrap();
    let external = SemanticKey::Bus {
        class: BusClass::Platform,
        addressing_domain: 0,
        bus_id: 999,
    };
    b.add_relation(FragmentRelation {
        kind: AdapterRelationKind::BusParent,
        source: FragmentEndpoint::Local(a),
        target: FragmentEndpoint::External(external),
    })
    .unwrap();
    b.add_relation(bus_parent(c, a)).unwrap();
    let f = b.finalize().unwrap();
    assert_eq!(f.relation_count(), 2);
}

#[test]
fn pure_local_cycle_rejected() {
    let mut b: AdapterFragmentBuilder<8, 8> =
        AdapterFragmentBuilder::try_new(FragmentId::new(1), FirmwareSource::Synthetic, 0).unwrap();
    let a = b.add_node(bus(1)).unwrap();
    let c = b.add_node(bus(2)).unwrap();
    let d = b.add_node(bus(3)).unwrap();
    b.add_relation(bus_parent(c, a)).unwrap();
    b.add_relation(bus_parent(d, c)).unwrap();
    b.add_relation(bus_parent(a, d)).unwrap();
    match b.finalize() {
        Err(AdapterError::FragmentHierarchyCycle) => {}
        Ok(_) => panic!("expected cycle"),
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}
