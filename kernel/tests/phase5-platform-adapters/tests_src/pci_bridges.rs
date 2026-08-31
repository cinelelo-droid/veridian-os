#![allow(clippy::err_expect)]
//! PCI bridge hierarchy and fabric buses (P2-R7).

use crate::platform::adapters::{
    AdapterError, AdapterRelationKind, FragmentId, PciBarEvidenceMode, PciCapabilityDiscovery,
    PciConfigAccess, PciConfigLayout, PciConfigRequest, PciEnumerationConfig, PciEnumerationMode,
    PciExtendedCapabilityDiscovery, PciIommuInheritance, PciLocation, enumerate_pci_semantics,
    pci_fabric_bus_id, pci_host_bus_id,
};
use crate::platform::attributes::BusClass;
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::node::BusNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

struct Synth<const N: usize> {
    entries: [(PciLocation, [u8; 256]); N],
    count: usize,
}

impl<const N: usize> Synth<N> {
    fn new() -> Self {
        Self {
            entries: [(PciLocation::try_new(0, 0, 0, 0).unwrap(), [0xFF; 256]); N],
            count: 0,
        }
    }
    fn put(&mut self, loc: PciLocation, page: [u8; 256]) {
        self.entries[self.count] = (loc, page);
        self.count += 1;
    }
}

impl<const N: usize> PciConfigAccess for Synth<N> {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<(), AdapterError> {
        let off = request.offset() as usize;
        let end = off + buffer.len();
        for i in 0..self.count {
            if self.entries[i].0 == request.location() {
                buffer.copy_from_slice(&self.entries[i].1[off..end]);
                return Ok(());
            }
        }
        buffer.fill(0xFF);
        Ok(())
    }
}

fn ep(vendor: u16, device: u16) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&vendor.to_le_bytes());
    p[2..4].copy_from_slice(&device.to_le_bytes());
    p[0x0E] = 0x00;
    p[11] = 0x02;
    p
}

fn br(vendor: u16, device: u16, pri: u8, sec: u8, sub: u8) -> [u8; 256] {
    let mut p = ep(vendor, device);
    p[0x0E] = 0x01;
    p[10] = 0x04;
    p[11] = 0x06;
    p[0x18] = pri;
    p[0x19] = sec;
    p[0x1A] = sub;
    p
}

fn cfg() -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::Disabled,
        PciCapabilityDiscovery::Disabled,
        PciIommuInheritance::Disabled,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap()
}

fn host_graph(end: u8) -> PlatformGraph<16, 32> {
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(1)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, end).unwrap(),
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    b.finalize().unwrap()
}

fn run<const N: usize>(
    base: &PlatformGraph<16, 32>,
    space: &Synth<N>,
) -> Result<
    crate::platform::adapters::SemanticAdapterOutput<
        64,
        128,
        64,
        crate::platform::adapters::PciEnumerationReport,
    >,
    AdapterError,
> {
    enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 16, 32, 16, 16, 0, _>(
        FragmentId::new(1),
        base,
        space,
        cfg(),
    )
}

fn fabric_buses(
    out: &crate::platform::adapters::SemanticAdapterOutput<
        64,
        128,
        64,
        crate::platform::adapters::PciEnumerationReport,
    >,
) -> Vec<u8> {
    let mut buses = Vec::new();
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::Bus(b) = n
            && b.bus_id & 0x4000_0000 == 0x4000_0000
        {
            buses.push((b.bus_id & 0xFF) as u8);
        }
    }
    buses.sort();
    buses
}

#[test]
fn root_bus_attached_to_host() {
    let base = host_graph(0);
    let space = Synth::<1>::new();
    let out = run(&base, &space).unwrap();
    assert_eq!(fabric_buses(&out), vec![0]);
    // relation: fabric AttachedToBus host
    let frag = out.adapter().fragment();
    assert!(
        frag.iter_relations()
            .any(|r| { r.kind == AdapterRelationKind::BusParent })
    );
    assert_eq!(out.decoder_report().buses_emitted, 1);
}

#[test]
fn one_configured_bridge_and_endpoint() {
    let base = host_graph(1);
    let mut space = Synth::<4>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 0x1901, 0, 1, 1),
    );
    space.put(
        PciLocation::try_new(0, 1, 0, 0).unwrap(),
        ep(0x10EC, 0x8168),
    );
    let out = run(&base, &space).unwrap();
    assert_eq!(fabric_buses(&out), vec![0, 1]);
    assert_eq!(out.decoder_report().configured_bridges, 1);
    assert_eq!(out.decoder_report().secondary_buses_discovered, 1);
    assert_eq!(out.decoder_report().devices_emitted, 2);
}

#[test]
fn two_bridge_levels() {
    let base = host_graph(2);
    let mut space = Synth::<8>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 1, 2),
    );
    space.put(
        PciLocation::try_new(0, 1, 0, 0).unwrap(),
        br(0x8086, 2, 1, 2, 2),
    );
    space.put(
        PciLocation::try_new(0, 2, 0, 0).unwrap(),
        ep(0x1234, 0x5678),
    );
    let out = run(&base, &space).unwrap();
    assert_eq!(fabric_buses(&out), vec![0, 1, 2]);
    assert_eq!(out.decoder_report().configured_bridges, 2);
}

#[test]
fn sibling_bridges() {
    let base = host_graph(3);
    let mut space = Synth::<8>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 1, 1),
    );
    space.put(
        PciLocation::try_new(0, 0, 2, 0).unwrap(),
        br(0x8086, 2, 0, 2, 2),
    );
    space.put(PciLocation::try_new(0, 1, 0, 0).unwrap(), ep(0x1111, 1));
    space.put(PciLocation::try_new(0, 2, 0, 0).unwrap(), ep(0x2222, 2));
    let out = run(&base, &space).unwrap();
    assert_eq!(fabric_buses(&out), vec![0, 1, 2]);
}

#[test]
fn unconfigured_secondary_zero() {
    let base = host_graph(1);
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 0, 0),
    );
    let out = run(&base, &space).unwrap();
    assert_eq!(out.decoder_report().unconfigured_bridges, 1);
    assert_eq!(out.decoder_report().secondary_buses_discovered, 0);
    assert_eq!(fabric_buses(&out), vec![0]);
}

#[test]
fn subordinate_below_secondary() {
    let base = host_graph(2);
    let mut space = Synth::<2>::new();
    // secondary=2, subordinate=1 → unconfigured
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 2, 1),
    );
    let out = run(&base, &space).unwrap();
    assert_eq!(out.decoder_report().unconfigured_bridges, 1);
}

#[test]
fn primary_mismatch() {
    let base = host_graph(1);
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 5, 1, 1),
    );
    match run(&base, &space) {
        Ok(_) => panic!("expected primary mismatch"),
        Err(AdapterError::PciBridgePrimaryBusMismatch {
            expected: 0,
            observed: 5,
            ..
        }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn secondary_equals_primary() {
    let base = host_graph(1);
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 0, 0),
    );
    // secondary 0 is unconfigured path, not InvalidPciBridgeBusRange
    let out = run(&base, &space).unwrap();
    assert_eq!(out.decoder_report().unconfigured_bridges, 1);
}

#[test]
fn secondary_outside_host() {
    let base = host_graph(1);
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 2, 2),
    );
    match run(&base, &space) {
        Ok(_) => panic!("expected outside host"),
        Err(AdapterError::PciBridgeBusOutsideHost { secondary: 2, .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn bus_cycle() {
    let base = host_graph(1);
    let mut space = Synth::<4>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 1, 1),
    );
    // secondary == primary → invalid configured range (would cycle onto self)
    space.put(
        PciLocation::try_new(0, 1, 0, 0).unwrap(),
        br(0x8086, 2, 1, 1, 1),
    );
    match run(&base, &space) {
        Ok(_) => panic!("expected cycle or invalid range"),
        Err(AdapterError::InvalidPciBridgeBusRange { .. })
        | Err(AdapterError::PciBridgeBusCycle { .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn bridge_to_root_bus_is_rejected() {
    let base = host_graph(1);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let mut space = Synth::<4>::new();
    let page0 = br(0x8086, 1, 0, 1, 1);
    let page1 = br(0x8086, 2, 1, 0, 0);
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), page0);
    space.put(PciLocation::try_new(0, 1, 0, 0).unwrap(), page1);
    let space_before = space.entries;
    match run(&base, &space) {
        Ok(_) => panic!("expected root cycle"),
        Err(AdapterError::PciBridgeBusCycle { segment: 0, bus: 0 }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(space.entries, space_before);
    assert_eq!(space.count, 2);
}

#[test]
fn bridge_to_direct_ancestor_is_rejected() {
    let base = host_graph(2);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let mut space = Synth::<8>::new();
    let p0 = br(0x8086, 1, 0, 1, 2);
    let p1 = br(0x8086, 2, 1, 2, 2);
    let p2 = br(0x8086, 3, 2, 1, 1);
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p0);
    space.put(PciLocation::try_new(0, 1, 0, 0).unwrap(), p1);
    space.put(PciLocation::try_new(0, 2, 0, 0).unwrap(), p2);
    let space_before = space.entries;
    match run(&base, &space) {
        Ok(_) => panic!("expected direct ancestor cycle"),
        Err(AdapterError::PciBridgeBusCycle { segment: 0, bus: 1 }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(space.entries, space_before);
}

#[test]
fn bridge_to_root_ancestor_is_rejected() {
    let base = host_graph(2);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let mut space = Synth::<8>::new();
    let p0 = br(0x8086, 1, 0, 1, 2);
    let p1 = br(0x8086, 2, 1, 2, 2);
    let p2 = br(0x8086, 3, 2, 0, 0);
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p0);
    space.put(PciLocation::try_new(0, 1, 0, 0).unwrap(), p1);
    space.put(PciLocation::try_new(0, 2, 0, 0).unwrap(), p2);
    let space_before = space.entries;
    match run(&base, &space) {
        Ok(_) => panic!("expected root ancestor cycle"),
        Err(AdapterError::PciBridgeBusCycle { segment: 0, bus: 0 }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(space.entries, space_before);
}

#[test]
fn same_bridge_same_secondary_is_reusable() {
    // Multifunction bridge: function 0 and function 1 are distinct BDFs.
    // Reuse requires the exact same PciLocation; exercise via capacity-safe
    // re-enumeration of the same synthetic snapshot (idempotent observation).
    let base = host_graph(1);
    let mut space = Synth::<4>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 1, 1),
    );
    space.put(PciLocation::try_new(0, 1, 0, 0).unwrap(), ep(0x10EC, 1));
    let out1 = run(&base, &space).unwrap();
    let out2 = run(&base, &space).unwrap();
    assert_eq!(fabric_buses(&out1), vec![0, 1]);
    assert_eq!(fabric_buses(&out2), vec![0, 1]);
    assert_eq!(
        out1.decoder_report().secondary_buses_discovered,
        out2.decoder_report().secondary_buses_discovered
    );
    assert_eq!(out1.decoder_report().configured_bridges, 1);
}

#[test]
fn different_bridges_same_parent_same_secondary_are_rejected() {
    let base = host_graph(1);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let mut space = Synth::<4>::new();
    let first = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let second = PciLocation::try_new(0, 0, 2, 0).unwrap();
    space.put(first, br(0x8086, 1, 0, 1, 1));
    space.put(second, br(0x8086, 2, 0, 1, 1));
    let space_before = space.entries;
    match run(&base, &space) {
        Ok(_) => panic!("expected conflicting bridge claim"),
        Err(AdapterError::ConflictingPciBridgeBusClaim {
            segment: 0,
            bus: 1,
            first_bridge,
            second_bridge,
            first_parent: 0,
            second_parent: 0,
        }) => {
            assert_eq!(first_bridge, first);
            assert_eq!(second_bridge, second);
        }
        Err(e) => panic!("unexpected {e:?}"),
    }
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(space.entries, space_before);
}

#[test]
fn different_bridges_different_parents_same_secondary_are_rejected() {
    let base = host_graph(2);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let mut space = Synth::<8>::new();
    // 0 → 1 via 00:01.0; from bus 1 claim secondary 2 via 01:00.0;
    // also from bus 0 claim secondary 2 via 00:02.0 (different parent).
    let a = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let b = PciLocation::try_new(0, 0, 2, 0).unwrap();
    let c = PciLocation::try_new(0, 1, 0, 0).unwrap();
    space.put(a, br(0x8086, 1, 0, 1, 2));
    space.put(b, br(0x8086, 2, 0, 2, 2));
    space.put(c, br(0x8086, 3, 1, 2, 2));
    let space_before = space.entries;
    match run(&base, &space) {
        Ok(_) => panic!("expected conflicting bridge claim"),
        Err(AdapterError::ConflictingPciBridgeBusClaim {
            segment: 0,
            bus: 2,
            first_bridge,
            second_bridge,
            first_parent,
            second_parent,
        }) => {
            // Discovery order: scan bus 0 device order → 00:01.0 then 00:02.0
            // introduces secondary 2 first from parent 0; later bus 1 also claims 2.
            assert!(
                (first_bridge == b
                    && second_bridge == c
                    && first_parent == 0
                    && second_parent == 1)
                    || (first_bridge == c
                        && second_bridge == b
                        && first_parent == 1
                        && second_parent == 0)
            );
        }
        Err(e) => panic!("unexpected {e:?}"),
    }
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(space.entries, space_before);
}

#[test]
fn exact_bus_capacity() {
    let base = host_graph(0);
    let space = Synth::<1>::new();
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 1, 8, 8, 8, 0, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg(),
    )
    .unwrap();
    assert_eq!(out.decoder_report().buses_emitted, 1);
}

#[test]
fn bus_capacity_exceeded() {
    let base = host_graph(1);
    let mut space = Synth::<4>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 1, 1),
    );
    match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 1, 8, 8, 8, 0, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg(),
    ) {
        Ok(_) => panic!("expected bus capacity"),
        Err(AdapterError::PciEnumerationBusCapacityExceeded) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn deterministic_bus_ordering() {
    let base = host_graph(3);
    let mut space = Synth::<8>::new();
    space.put(
        PciLocation::try_new(0, 0, 2, 0).unwrap(),
        br(0x8086, 2, 0, 2, 2),
    );
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 1, 1),
    );
    let out = run(&base, &space).unwrap();
    assert_eq!(fabric_buses(&out), vec![0, 1, 2]);
}

#[test]
fn no_direct_bus_to_device_parent() {
    let base = host_graph(1);
    let mut space = Synth::<4>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        br(0x8086, 1, 0, 1, 1),
    );
    space.put(PciLocation::try_new(0, 1, 0, 0).unwrap(), ep(0x10EC, 1));
    let out = run(&base, &space).unwrap();
    // No relation with Device as parent of Bus
    for r in out.adapter().fragment().iter_relations() {
        if r.kind == AdapterRelationKind::BusParent {
            // target should be bus, source device or bus — never device as target of AttachedToBus from bus?
            // AttachedToBus: source attaches TO bus target.
            // Bus AttachedToBus Bus is OK; Device AttachedToBus Bus OK.
            // Bus AttachedToBus Device is forbidden by model and must not appear.
            let target = match r.target {
                crate::platform::adapters::FragmentEndpoint::Local(id) => {
                    out.adapter().fragment().get_node(id).unwrap()
                }
                _ => continue,
            };
            assert!(!matches!(target, PlatformNode::Device(_)));
        }
    }
}

#[test]
fn fabric_bus_id_helpers() {
    assert_eq!(pci_fabric_bus_id(5), 0x4000_0005);
    assert_eq!(
        crate::platform::adapters::pci_fabric_bus_number(0x4000_0005).unwrap(),
        5
    );
    assert!(crate::platform::adapters::pci_fabric_bus_number(0x8000_0000).is_err());
}
