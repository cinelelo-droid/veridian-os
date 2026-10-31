#![allow(clippy::err_expect)]
//! Real R6 → PCI enumeration reconciliation evidence (P2-R7C).
//!
//! Pipeline:
//! ```text
//! ACPI R6 fragment + DT R6 fragment
//!         ↓ compose_fragments
//! R6 base graph
//!         ↓ enumerate_pci_semantics
//! PCI Enumeration fragment
//!         ↓ compose_fragments
//! final graph
//! ```

use crate::common;

use crate::platform::adapters::{
    AdapterError, CompositionConflictPolicy, FragmentCompositionInput, FragmentId,
    PciBarEvidenceMode, PciCapabilityDiscovery, PciConfigAccess, PciConfigLayout, PciConfigRequest,
    PciEnumerationConfig, PciEnumerationMode, PciExtendedCapabilityDiscovery, PciIommuInheritance,
    PciLocation, SourceOrderKey, compose_fragments, enumerate_pci_semantics, merge_fragment,
    pci_fabric_bus_id, pci_host_bus_id,
};
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::{FirmwareSource, GraphId, PlatformGraph, PlatformNode, RelationKind};

// ---------------------------------------------------------------------------
// Synthetic ECAM config space
// ---------------------------------------------------------------------------

struct SynthSpace {
    entries: Vec<(PciLocation, [u8; 256])>,
}

impl SynthSpace {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
    fn put(&mut self, loc: PciLocation, page: [u8; 256]) {
        self.entries.push((loc, page));
    }
}

impl PciConfigAccess for SynthSpace {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<(), AdapterError> {
        let off = request.offset() as usize;
        let end = off + buffer.len();
        for (loc, page) in &self.entries {
            if *loc == request.location() {
                buffer.copy_from_slice(&page[off..end]);
                return Ok(());
            }
        }
        buffer.fill(0xFF);
        Ok(())
    }
}

fn endpoint(vendor: u16, device: u16, bar: Option<u32>, msi: bool) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&vendor.to_le_bytes());
    p[2..4].copy_from_slice(&device.to_le_bytes());
    p[0x0E] = 0x00;
    p[11] = 0x02; // network class
    if let Some(base) = bar {
        p[0x10..0x14].copy_from_slice(&base.to_le_bytes());
    }
    if msi {
        p[6..8].copy_from_slice(&(1u16 << 4).to_le_bytes());
        p[0x34] = 0x40;
        p[0x40] = 0x05; // MSI
        p[0x41] = 0;
    }
    p
}

fn bridge(vendor: u16, device: u16, pri: u8, sec: u8, sub: u8) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&vendor.to_le_bytes());
    p[2..4].copy_from_slice(&device.to_le_bytes());
    p[0x0E] = 0x01;
    p[10] = 0x04;
    p[11] = 0x06;
    p[0x18] = pri;
    p[0x19] = sec;
    p[0x1A] = sub;
    p
}

/// Root endpoint + configured bridge + secondary endpoint (BAR + MSI).
fn full_hierarchy_space() -> SynthSpace {
    let mut space = SynthSpace::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        endpoint(0x8086, 0x1000, Some(0xF000_0000), true),
    );
    space.put(
        PciLocation::try_new(0, 0, 2, 0).unwrap(),
        bridge(0x8086, 0x1901, 0, 1, 1),
    );
    space.put(
        PciLocation::try_new(0, 1, 0, 0).unwrap(),
        endpoint(0x10EC, 0x8168, Some(0xE000_0000), true),
    );
    space
}

fn pci_config(source_instance: u32) -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        source_instance,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::AssignedOnly,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::WholeHostOnly,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap()
}

type PciOut = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::PciEnumerationReport,
>;

fn enumerate_on_r6(base: &PlatformGraph<256, 512>, space: &SynthSpace, instance: u32) -> PciOut {
    enumerate_pci_semantics::<256, 512, 256, 512, 256, 4, 32, 64, 64, 64, 0, _>(
        FragmentId::new(20),
        base,
        space,
        pci_config(instance),
    )
    .expect("PCI enumeration")
}

fn compose_pci(
    r6: &PlatformGraph<256, 512>,
    pci: &PciOut,
    pci_order: SourceOrderKey,
    graph_id: u32,
    policy: CompositionConflictPolicy,
) -> crate::platform::adapters::FragmentCompositionOutput<512, 1024, 1, 256> {
    let inputs = [FragmentCompositionInput::new(
        pci_order,
        pci.adapter().fragment(),
    )];
    compose_fragments::<256, 512, 256, 512, 512, 1024, 1>(
        r6,
        &inputs,
        GraphId::new(graph_id),
        policy,
    )
    .expect("PCI composition")
}

fn r6_graph(
    acpi_key: SourceOrderKey,
    dt_key: SourceOrderKey,
    slice_acpi_first: bool,
    graph_id: u32,
) -> PlatformGraph<256, 512> {
    let auth = common::authority();
    let acpi = common::decode_acpi(&auth);
    let dt = common::decode_dt(&auth);
    let (g, _) = common::compose_r6(
        &acpi,
        &dt,
        acpi_key,
        dt_key,
        slice_acpi_first,
        graph_id,
        CompositionConflictPolicy::PreferEarlier,
    );
    g
}

fn firmware_sources_for<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    subject: crate::platform::NodeId,
) -> Vec<FirmwareSource> {
    let mut sources = Vec::new();
    for r in g.iter_relations() {
        if r.kind == RelationKind::DescribedByFirmware
            && r.source == subject
            && let Ok(PlatformNode::Firmware(f)) = g.get_node(r.target)
        {
            sources.push(f.provenance.source);
        }
    }
    sources.sort_by_key(|s| match s {
        FirmwareSource::Acpi => 0u8,
        FirmwareSource::DeviceTree => 1,
        FirmwareSource::PciEnumeration => 2,
        _ => 9,
    });
    sources.dedup();
    sources
}

fn host_bus_id() -> u32 {
    pci_host_bus_id(PciConfigLayout::Ecam, 0, 0xFF).unwrap()
}

fn find_host_id<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
) -> crate::platform::NodeId {
    let id = host_bus_id();
    g.iter_nodes()
        .find_map(|(nid, n)| match n {
            PlatformNode::Bus(b) if b.bus_id == id => Some(nid),
            _ => None,
        })
        .expect("PCI host bus")
}

fn find_iommu_id<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
) -> crate::platform::NodeId {
    g.iter_nodes()
        .find_map(|(nid, n)| match n {
            PlatformNode::Iommu(_) => Some(nid),
            _ => None,
        })
        .expect("IOMMU")
}

// ---------------------------------------------------------------------------
// Real pipeline
// ---------------------------------------------------------------------------

#[test]
fn real_acpi_dt_pci_pipeline() {
    let r6 = r6_graph(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        100,
    );

    // R6 composition: bus/IOMMU/ManagedByIommu reuse + dual firmware evidence.
    assert_eq!(
        r6.iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::Bus(_)))
            .count(),
        1
    );
    assert_eq!(
        r6.iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::Iommu(_)))
            .count(),
        1
    );
    assert_eq!(
        r6.iter_relations()
            .filter(|r| r.kind == RelationKind::ManagedByIommu)
            .count(),
        1
    );

    let space = full_hierarchy_space();
    let pci = enumerate_on_r6(&r6, &space, 9);
    let r = pci.decoder_report();
    assert_eq!(r.hosts_selected, 1);
    assert_eq!(r.hosts_with_whole_iommu, 1);
    assert!(r.configured_bridges >= 1);
    assert!(r.secondary_buses_discovered >= 1);
    assert!(r.devices_emitted >= 3);
    assert!(r.bar_objects_emitted >= 1);
    assert!(r.msi_devices >= 1);
    assert!(r.bus_iommu_relations >= 1);
    assert!(r.device_iommu_relations >= 1);

    let final_out = compose_pci(
        &r6,
        &pci,
        SourceOrderKey::new(2, 0),
        101,
        CompositionConflictPolicy::PreferEarlier,
    );
    let g = final_out.graph();

    // Host reused (still one semantic host bus id).
    assert_eq!(
        g.iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::Bus(b) if b.bus_id == host_bus_id()))
            .count(),
        1
    );
    // IOMMU reused.
    assert_eq!(
        g.iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::Iommu(_)))
            .count(),
        1
    );
    // Fabric buses inserted (root + secondary).
    let fabric: Vec<_> = g
        .iter_nodes()
        .filter_map(|(_, n)| match n {
            PlatformNode::Bus(b) if b.bus_id & 0x4000_0000 == 0x4000_0000 => {
                Some(pci_fabric_bus_id((b.bus_id & 0xFF) as u8))
            }
            _ => None,
        })
        .collect();
    assert!(fabric.contains(&pci_fabric_bus_id(0)));
    assert!(fabric.contains(&pci_fabric_bus_id(1)));
    // DeviceNodes inserted.
    assert!(
        g.iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::Device(_)))
            .count()
            >= 3
    );
    // PCI firmware evidence present; ACPI/DT firmware preserved.
    assert!(g.iter_nodes().any(|(_, n)| matches!(
        n,
        PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::PciEnumeration
    )));
    assert!(g.iter_nodes().any(|(_, n)| matches!(
        n,
        PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::Acpi
    )));
    assert!(g.iter_nodes().any(|(_, n)| matches!(
        n,
        PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::DeviceTree
    )));
}

// ---------------------------------------------------------------------------
// SourceOrderKey
// ---------------------------------------------------------------------------

#[test]
fn acpi_dt_before_pci_preserves_firmware_provenance() {
    let r6 = r6_graph(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        110,
    );
    let space = full_hierarchy_space();
    let pci = enumerate_on_r6(&r6, &space, 9);
    let final_out = compose_pci(
        &r6,
        &pci,
        SourceOrderKey::new(2, 0),
        111,
        CompositionConflictPolicy::PreferEarlier,
    );
    let g = final_out.graph();

    let host_src = g
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Bus(b) if b.bus_id == host_bus_id() => Some(b.provenance.source),
            _ => None,
        })
        .unwrap();
    assert_eq!(host_src, FirmwareSource::Acpi);

    let iommu_src = g
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(i) => Some(i.provenance.source),
            _ => None,
        })
        .unwrap();
    // ACPI key earlier than DT → ACPI wins under PreferEarlier.
    assert_eq!(iommu_src, FirmwareSource::Acpi);

    for (_, n) in g.iter_nodes() {
        if let PlatformNode::Device(d) = n {
            assert_eq!(d.provenance.source, FirmwareSource::PciEnumeration);
        }
        if let PlatformNode::Bus(b) = n
            && b.bus_id & 0x4000_0000 == 0x4000_0000
        {
            assert_eq!(b.provenance.source, FirmwareSource::PciEnumeration);
        }
    }
}

#[test]
fn dt_first_r6_then_pci_changes_host_iommu_winner() {
    let r6 = r6_graph(
        SourceOrderKey::new(1, 0),
        SourceOrderKey::new(0, 0),
        false,
        120,
    );
    let space = full_hierarchy_space();
    let pci = enumerate_on_r6(&r6, &space, 9);
    let final_out = compose_pci(
        &r6,
        &pci,
        SourceOrderKey::new(2, 0),
        121,
        CompositionConflictPolicy::PreferEarlier,
    );
    let g = final_out.graph();

    let host_src = g
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Bus(b) if b.bus_id == host_bus_id() => Some(b.provenance.source),
            _ => None,
        })
        .unwrap();
    assert_eq!(host_src, FirmwareSource::DeviceTree);

    let iommu_src = g
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(i) => Some(i.provenance.source),
            _ => None,
        })
        .unwrap();
    assert_eq!(iommu_src, FirmwareSource::DeviceTree);

    // Device / fabric remain PCI regardless of R6 order.
    for (_, n) in g.iter_nodes() {
        if let PlatformNode::Device(d) = n {
            assert_eq!(d.provenance.source, FirmwareSource::PciEnumeration);
        }
        if let PlatformNode::Bus(b) = n
            && b.bus_id & 0x4000_0000 == 0x4000_0000
        {
            assert_eq!(b.provenance.source, FirmwareSource::PciEnumeration);
        }
    }
}

// ---------------------------------------------------------------------------
// Slice-order independence
// ---------------------------------------------------------------------------

#[test]
fn r6_slice_order_independence_then_same_pci() {
    let r6_a = r6_graph(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        130,
    );
    let r6_b = r6_graph(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        false, // physical slice DT then ACPI; keys still ACPI-first
        131,
    );

    let snap_a = CanonicalSnapshot::from_graph(&r6_a).unwrap();
    let snap_b = CanonicalSnapshot::from_graph(&r6_b).unwrap();
    assert_eq!(snap_a, snap_b);
    assert_eq!(r6_a.node_count(), r6_b.node_count());
    assert_eq!(r6_a.relation_count(), r6_b.relation_count());

    let space = full_hierarchy_space();
    let pci_a = enumerate_on_r6(&r6_a, &space, 9);
    let pci_b = enumerate_on_r6(&r6_b, &space, 9);
    assert_eq!(pci_a.decoder_report(), pci_b.decoder_report());

    let final_a = compose_pci(
        &r6_a,
        &pci_a,
        SourceOrderKey::new(2, 0),
        132,
        CompositionConflictPolicy::PreferEarlier,
    );
    let final_b = compose_pci(
        &r6_b,
        &pci_b,
        SourceOrderKey::new(2, 0),
        133,
        CompositionConflictPolicy::PreferEarlier,
    );
    assert_eq!(
        CanonicalSnapshot::from_graph(final_a.graph()).unwrap(),
        CanonicalSnapshot::from_graph(final_b.graph()).unwrap()
    );
    assert_eq!(final_a.report(), final_b.report());
}

// ---------------------------------------------------------------------------
// Dual evidence
// ---------------------------------------------------------------------------

#[test]
fn dual_evidence_host_and_iommu_three_sources() {
    let r6 = r6_graph(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        140,
    );
    let space = full_hierarchy_space();
    let pci = enumerate_on_r6(&r6, &space, 9);
    let final_out = compose_pci(
        &r6,
        &pci,
        SourceOrderKey::new(2, 0),
        141,
        CompositionConflictPolicy::PreferEarlier,
    );
    let g = final_out.graph();

    let host_id = find_host_id(g);
    let host_sources = firmware_sources_for(g, host_id);
    assert!(
        host_sources.contains(&FirmwareSource::Acpi),
        "host missing ACPI evidence: {host_sources:?}"
    );
    assert!(
        host_sources.contains(&FirmwareSource::DeviceTree),
        "host missing DT evidence: {host_sources:?}"
    );
    assert!(
        host_sources.contains(&FirmwareSource::PciEnumeration),
        "host missing PCI evidence: {host_sources:?}"
    );

    let iommu_id = find_iommu_id(g);
    let iommu_sources = firmware_sources_for(g, iommu_id);
    assert!(
        iommu_sources.contains(&FirmwareSource::Acpi),
        "IOMMU missing ACPI evidence: {iommu_sources:?}"
    );
    assert!(
        iommu_sources.contains(&FirmwareSource::DeviceTree),
        "IOMMU missing DT evidence: {iommu_sources:?}"
    );
    // PCI imports IOMMU with its own firmware evidence node.
    assert!(
        iommu_sources.contains(&FirmwareSource::PciEnumeration),
        "IOMMU missing PCI evidence: {iommu_sources:?}"
    );
}

// ---------------------------------------------------------------------------
// Atomic conflict
// ---------------------------------------------------------------------------

#[test]
fn conflicting_pci_snapshot_is_atomic() {
    let r6 = r6_graph(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        150,
    );
    let r6_before = CanonicalSnapshot::from_graph(&r6).unwrap();
    let space = full_hierarchy_space();
    let pci1 = enumerate_on_r6(&r6, &space, 9);
    let pci1_nodes = pci1.adapter().fragment().node_count();
    let pci1_rels = pci1.adapter().fragment().iter_relations().count();

    // Second fragment: same source_instance + BDF, different device id.
    let mut space2 = SynthSpace::new();
    space2.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        endpoint(0x8086, 0xDEAD, Some(0xF000_0000), true),
    );
    space2.put(
        PciLocation::try_new(0, 0, 2, 0).unwrap(),
        bridge(0x8086, 0x1901, 0, 1, 1),
    );
    space2.put(
        PciLocation::try_new(0, 1, 0, 0).unwrap(),
        endpoint(0x10EC, 0x8168, Some(0xE000_0000), true),
    );
    // Distinct fragment id so both can be composed in one Reject batch.
    let pci2 = enumerate_pci_semantics::<256, 512, 256, 512, 256, 4, 32, 64, 64, 64, 0, _>(
        FragmentId::new(21),
        &r6,
        &space2,
        pci_config(9),
    )
    .expect("PCI enumeration challenger");
    let pci2_nodes = pci2.adapter().fragment().node_count();
    let pci2_rels = pci2.adapter().fragment().iter_relations().count();

    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(2, 0), pci1.adapter().fragment()),
        FragmentCompositionInput::new(SourceOrderKey::new(2, 1), pci2.adapter().fragment()),
    ];
    match compose_fragments::<256, 512, 256, 512, 512, 1024, 2>(
        &r6,
        &inputs,
        GraphId::new(152),
        CompositionConflictPolicy::Reject,
    ) {
        Ok(_) => panic!("expected CrossFragmentNodeConflict"),
        Err(AdapterError::CrossFragmentNodeConflict { .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }

    assert_eq!(CanonicalSnapshot::from_graph(&r6).unwrap(), r6_before);
    assert_eq!(pci1.adapter().fragment().node_count(), pci1_nodes);
    assert_eq!(
        pci1.adapter().fragment().iter_relations().count(),
        pci1_rels
    );
    assert_eq!(pci2.adapter().fragment().node_count(), pci2_nodes);
    assert_eq!(
        pci2.adapter().fragment().iter_relations().count(),
        pci2_rels
    );
}

// ---------------------------------------------------------------------------
// Strong idempotence
// ---------------------------------------------------------------------------

#[test]
fn strong_idempotent_pci_reapplication() {
    let r6 = r6_graph(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        160,
    );
    let space = full_hierarchy_space();
    let pci = enumerate_on_r6(&r6, &space, 9);

    let once = merge_fragment::<256, 512, 256, 512, 512, 1024>(
        &r6,
        pci.adapter().fragment(),
        GraphId::new(161),
    )
    .unwrap();
    let twice = merge_fragment::<512, 1024, 256, 512, 512, 1024>(
        once.graph(),
        pci.adapter().fragment(),
        GraphId::new(162),
    )
    .unwrap();

    assert_eq!(twice.report().fragment_nodes_inserted, 0);
    assert_eq!(twice.report().fragment_relations_inserted, 0);
    assert!(twice.report().fragment_nodes_reused > 0);
    assert!(twice.report().fragment_relations_reused > 0);

    // Firmware / BAR / capability objects reuse; host/IOMMU evidence preserved.
    assert!(once.graph().iter_nodes().any(|(_, n)| matches!(
        n,
        PlatformNode::Firmware(f)
            if f.provenance.source == FirmwareSource::PciEnumeration
    )));
    assert_eq!(
        CanonicalSnapshot::from_graph(once.graph()).unwrap(),
        CanonicalSnapshot::from_graph(twice.graph()).unwrap()
    );
    assert_eq!(once.graph().node_count(), twice.graph().node_count());
    assert_eq!(
        once.graph().relation_count(),
        twice.graph().relation_count()
    );

    // ACPI/DT evidence still present after reapplication.
    assert!(twice.graph().iter_nodes().any(|(_, n)| matches!(
        n,
        PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::Acpi
    )));
    assert!(twice.graph().iter_nodes().any(|(_, n)| matches!(
        n,
        PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::DeviceTree
    )));
}

// ---------------------------------------------------------------------------
// Legacy-compatible smoke (kept for inventory continuity)
// ---------------------------------------------------------------------------

#[test]
fn base_and_fragment_immutable() {
    let r6 = r6_graph(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        170,
    );
    let base_nodes = r6.node_count();
    let space = full_hierarchy_space();
    let pci = enumerate_on_r6(&r6, &space, 9);
    let frag_nodes = pci.adapter().fragment().node_count();
    let _ = merge_fragment::<256, 512, 256, 512, 512, 1024>(
        &r6,
        pci.adapter().fragment(),
        GraphId::new(171),
    )
    .unwrap();
    assert_eq!(r6.node_count(), base_nodes);
    assert_eq!(pci.adapter().fragment().node_count(), frag_nodes);
}
