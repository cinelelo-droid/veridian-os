#![allow(clippy::err_expect)]
//! End-to-end PCI enumeration snapshot (P2-R7).

use crate::platform::adapters::{
    AdapterError, FragmentId, PciBarEvidenceMode, PciBarKind, PciCapabilityDiscovery,
    PciConfigAccess, PciConfigLayout, PciConfigRequest, PciEnumerationConfig, PciEnumerationMode,
    PciExtendedCapabilityDiscovery, PciIommuInheritance, PciLocation, SemanticSourceObjectOrigin,
    enumerate_pci_semantics, pci_host_bus_id,
};
use crate::platform::attributes::{BusClass, DeviceClass, DeviceLocator};
use crate::platform::node::{BusNode, IommuUnitNode};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraphBuilder, PlatformNode, Provenance, Relation, RelationKind,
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
        for i in 0..self.count {
            if self.entries[i].0 == request.location() {
                buffer.copy_from_slice(&self.entries[i].1[off..off + buffer.len()]);
                return Ok(());
            }
        }
        buffer.fill(0xFF);
        Ok(())
    }
}

fn set_u16(p: &mut [u8], off: usize, v: u16) {
    p[off..off + 2].copy_from_slice(&v.to_le_bytes());
}
fn set_u32(p: &mut [u8], off: usize, v: u32) {
    p[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn endpoint(
    vendor: u16,
    device: u16,
    class_base: u8,
    bars: &[(u8, u32)],
    caps: &[(u8, u8, u8)],
) -> [u8; 256] {
    let mut p = [0u8; 256];
    set_u16(&mut p, 0, vendor);
    set_u16(&mut p, 2, device);
    set_u16(&mut p, 4, 1 << 2); // BME
    p[11] = class_base;
    p[0x0E] = 0x00;
    p[0x3D] = 1;
    for &(idx, raw) in bars {
        set_u32(&mut p, 0x10 + (idx as usize) * 4, raw);
    }
    if !caps.is_empty() {
        set_u16(&mut p, 6, 1 << 4);
        p[0x34] = caps[0].0;
        for &(off, id, next) in caps {
            p[off as usize] = id;
            p[off as usize + 1] = next;
        }
    }
    p
}

fn bridge(vendor: u16, device: u16, pri: u8, sec: u8, sub: u8) -> [u8; 256] {
    let mut p = [0u8; 256];
    set_u16(&mut p, 0, vendor);
    set_u16(&mut p, 2, device);
    p[10] = 0x04;
    p[11] = 0x06;
    p[0x0E] = 0x01;
    p[0x18] = pri;
    p[0x19] = sec;
    p[0x1A] = sub;
    p
}

fn multifunction_root() -> [u8; 256] {
    let mut p = endpoint(
        0x8086,
        0x100E,
        0x02,
        &[(0, 0xF000_0000)],
        &[(0x40, 0x05, 0)],
    );
    p[0x0E] = 0x80;
    p
}

#[test]
fn end_to_end_topology() {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let host = b
        .add_node(PlatformNode::Bus(BusNode {
            bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, 1).unwrap(),
            class: BusClass::Pci,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 10,
            },
        }))
        .unwrap();
    let iommu = b
        .add_node(PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 48,
            output_address_width: 48,
            coherency: true,
            interrupt_remapping: true,
            page_size_mask: 1 << 12,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 11,
            },
        }))
        .unwrap();
    b.add_relation(Relation {
        kind: RelationKind::ManagedByIommu,
        source: host,
        target: iommu,
        flags: 0,
    })
    .unwrap();
    let base = b.finalize().unwrap();

    let mut space = Synth::<16>::new();
    // root endpoint storage
    space.put(
        PciLocation::try_new(0, 0, 0, 0).unwrap(),
        endpoint(
            0x1AF4,
            0x1001,
            0x01,
            &[(0, 0xA000_0000), (1, 0x0000_0004), (2, 0x0000_0001)],
            &[(0x40, 0x11, 0)],
        ),
    );
    // multifunction network
    space.put(
        PciLocation::try_new(0, 0, 2, 0).unwrap(),
        multifunction_root(),
    );
    space.put(
        PciLocation::try_new(0, 0, 2, 1).unwrap(),
        endpoint(
            0x8086,
            0x100F,
            0x02,
            &[],
            &[(0x40, 0x05, 0x50), (0x50, 0x10, 0)],
        ),
    );
    // bridge + graphics behind
    space.put(
        PciLocation::try_new(0, 0, 3, 0).unwrap(),
        bridge(0x8086, 0x244E, 0, 1, 1),
    );
    space.put(
        PciLocation::try_new(0, 1, 0, 0).unwrap(),
        endpoint(0x10DE, 0x1C82, 0x03, &[(0, 0xC000_0000)], &[]),
    );

    let config = PciEnumerationConfig::try_new(
        42,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::AssignedOnly,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::WholeHostOnly,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap();

    let out = enumerate_pci_semantics::<32, 64, 128, 256, 128, 4, 16, 32, 32, 32, 0, _>(
        FragmentId::new(7),
        &base,
        &space,
        config,
    )
    .unwrap();

    let r = out.decoder_report();
    assert_eq!(r.hosts_selected, 1);
    assert_eq!(r.hosts_with_whole_iommu, 1);
    assert_eq!(r.buses_emitted, 2);
    assert_eq!(r.functions_present, 5);
    assert_eq!(r.devices_emitted, 5);
    assert_eq!(r.configured_bridges, 1);
    assert_eq!(r.secondary_buses_discovered, 1);
    assert!(r.bar_objects_emitted >= 3);
    assert!(r.standard_capabilities >= 3);
    assert_eq!(r.imported_iommu_units, 1);
    assert!(r.device_iommu_relations >= 5);
    assert!(r.msi_devices >= 1);
    assert!(r.msix_devices >= 1);

    // Host semantic form reused (bus_id)
    let host_bus = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Bus(b)
                if b.bus_id == pci_host_bus_id(PciConfigLayout::Ecam, 0, 1).unwrap() =>
            {
                Some(b)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(host_bus.provenance.source, FirmwareSource::PciEnumeration);
    assert_eq!(host_bus.provenance.source_instance, 42);

    // Device classes present
    let classes: Vec<_> = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(_, n)| match n {
            PlatformNode::Device(d) => Some(d.class),
            _ => None,
        })
        .collect();
    assert!(classes.contains(&DeviceClass::Storage));
    assert!(classes.contains(&DeviceClass::Network));
    assert!(classes.contains(&DeviceClass::Graphics));
    assert!(classes.contains(&DeviceClass::Platform)); // bridge

    // Graphics BDF
    assert!(out.adapter().fragment().iter_nodes().any(|(_, n)| {
        matches!(
            n,
            PlatformNode::Device(d) if d.locator
                == DeviceLocator::Pci {
                    segment: 0,
                    bus: 1,
                    device: 0,
                    function: 0
                } && d.vendor_id == Some(0x10DE)
        )
    }));

    // BAR 64-bit present
    assert!(out.source_objects().iter().any(|b| matches!(
        b.origin(),
        SemanticSourceObjectOrigin::PciBar {
            kind: PciBarKind::Memory64,
            ..
        }
    )));

    // Deterministic re-run equal report
    let out2 = enumerate_pci_semantics::<32, 64, 128, 256, 128, 4, 16, 32, 32, 32, 0, _>(
        FragmentId::new(7),
        &base,
        &space,
        config,
    )
    .unwrap();
    assert_eq!(out.decoder_report(), out2.decoder_report());
    assert_eq!(
        out.adapter().fragment().node_count(),
        out2.adapter().fragment().node_count()
    );
}
