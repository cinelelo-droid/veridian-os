#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
//! PCI function header / DeviceNode emission (P2-R7).

use crate::platform::adapters::{
    AdapterError, FragmentId, PCI_HOST_BUS_ID_BASE, PciBarEvidenceMode, PciCapabilityDiscovery,
    PciClassCode, PciConfigAccess, PciConfigLayout, PciConfigRequest, PciEnumerationConfig,
    PciEnumerationMode, PciExtendedCapabilityDiscovery, PciIommuInheritance, PciLocation,
    enumerate_pci_semantics, pci_host_bus_id,
};
use crate::platform::attributes::{
    BusClass, DeviceCapabilities, DeviceClass, DeviceLocator,
};
use crate::platform::node::BusNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

// ---------------------------------------------------------------------------
// Synthetic config space
// ---------------------------------------------------------------------------

struct Synth<const N: usize> {
    entries: [(PciLocation, [u8; 256]); N],
    count: usize,
    mutate_header: bool,
    target: Option<PciLocation>,
}

impl<const N: usize> Synth<N> {
    fn new() -> Self {
        Self {
            entries: [(PciLocation::try_new(0, 0, 0, 0).unwrap(), [0xFF; 256]); N],
            count: 0,
            mutate_header: false,
            target: None,
        }
    }

    fn put(&mut self, loc: PciLocation, page: [u8; 256]) {
        assert!(self.count < N);
        self.entries[self.count] = (loc, page);
        self.count += 1;
    }
}

impl<const N: usize> PciConfigAccess for Synth<N> {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<(), AdapterError> {
        let off = request.offset() as usize;
        let end = off + buffer.len();
        if end > 256 {
            return Err(AdapterError::InvalidPciConfigOffset {
                offset: request.offset(),
                length: buffer.len() as u16,
                layout: request.layout(),
            });
        }
        for i in 0..self.count {
            if self.entries[i].0 == request.location() {
                buffer.copy_from_slice(&self.entries[i].1[off..end]);
                // Snapshot recheck reads 16 bytes at offset 0 — flip vendor on that path.
                if self.mutate_header
                    && self.target == Some(request.location())
                    && off == 0
                    && buffer.len() == 16
                {
                    buffer[0] = buffer[0].wrapping_add(1);
                }
                return Ok(());
            }
        }
        buffer.fill(0xFF);
        Ok(())
    }
}

fn page_endpoint(vendor: u16, device: u16, rev: u8, base: u8, sub: u8, pi: u8) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&vendor.to_le_bytes());
    p[2..4].copy_from_slice(&device.to_le_bytes());
    p[4..6].copy_from_slice(&0u16.to_le_bytes()); // command
    p[6..8].copy_from_slice(&0u16.to_le_bytes()); // status
    p[8] = rev;
    p[9] = pi;
    p[10] = sub;
    p[11] = base;
    p[0x0E] = 0x00; // header type ordinary, single-function
    p[0x3C] = 0;
    p[0x3D] = 0;
    p
}

fn page_bridge(vendor: u16, device: u16, primary: u8, secondary: u8, subordinate: u8) -> [u8; 256] {
    let mut p = page_endpoint(vendor, device, 0, 0x06, 0x04, 0);
    p[0x0E] = 0x01; // bridge header
    p[0x18] = primary;
    p[0x19] = secondary;
    p[0x1A] = subordinate;
    p
}

fn cfg_full() -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::AssignedOnly,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::WholeHostOnly,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap()
}

fn cfg_no_bar_cap() -> PciEnumerationConfig {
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

fn base_host(segment: u16, bus_start: u8, bus_end: u8) -> PlatformGraph<16, 32> {
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(1)).unwrap();
    let bus_id = pci_host_bus_id(PciConfigLayout::Ecam, bus_start, bus_end).unwrap();
    assert_ne!(bus_id & PCI_HOST_BUS_ID_BASE, 0);
    let node = PlatformNode::Bus(BusNode {
        bus_id,
        class: BusClass::Pci,
        addressing_domain: segment,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: 1,
        },
    });
    b.add_node(node).unwrap();
    b.finalize().unwrap()
}

type Out = crate::platform::adapters::SemanticAdapterOutput<
    64,
    128,
    64,
    crate::platform::adapters::PciEnumerationReport,
>;

fn enum_pci<const N: usize>(
    base: &PlatformGraph<16, 32>,
    access: &Synth<N>,
    config: PciEnumerationConfig,
) -> Result<Out, AdapterError> {
    enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 16, 32, 32, 32, 0, _>(
        FragmentId::new(7),
        base,
        access,
        config,
    )
}

fn devices(out: &Out) -> Vec<&crate::platform::node::DeviceNode> {
    out.adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(_, n)| match n {
            PlatformNode::Device(d) => Some(d),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn simple_endpoint() {
    let base = base_host(0, 0, 0);
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut space = Synth::<4>::new();
    space.put(loc, page_endpoint(0x8086, 0x1234, 0x10, 0x02, 0x00, 0x00));
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    let devs = devices(&out);
    assert_eq!(devs.len(), 1);
    assert_eq!(devs[0].vendor_id, Some(0x8086));
    assert_eq!(devs[0].device_id, Some(0x1234));
    assert_eq!(devs[0].revision, Some(0x10));
    assert_eq!(devs[0].class, DeviceClass::Network);
    assert_eq!(
        devs[0].locator,
        DeviceLocator::Pci {
            segment: 0,
            bus: 0,
            device: 1,
            function: 0
        }
    );
    assert_eq!(out.decoder_report().functions_present, 1);
    assert_eq!(out.decoder_report().devices_emitted, 1);
}

#[test]
fn function_absent() {
    let base = base_host(0, 0, 0);
    let space = Synth::<1>::new(); // all 0xFF
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    assert_eq!(devices(&out).len(), 0);
    assert_eq!(out.decoder_report().functions_present, 0);
}

#[test]
fn vendor_zero_rejected() {
    let base = base_host(0, 0, 0);
    let loc = PciLocation::try_new(0, 0, 2, 0).unwrap();
    let mut space = Synth::<2>::new();
    space.put(loc, page_endpoint(0x0000, 0x1111, 0, 0x01, 0, 0));
    match enum_pci(&base, &space, cfg_no_bar_cap()) {
        Ok(_) => panic!("expected vendor zero rejection"),
        Err(err) => assert!(matches!(
            err,
            AdapterError::InvalidPciVendorId { vendor_id: 0, .. }
        )),
    }
}

#[test]
fn single_function_device() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<8>::new();
    // Only function 0 present; multifunction bit clear.
    space.put(
        PciLocation::try_new(0, 0, 3, 0).unwrap(),
        page_endpoint(0x10EC, 0x8168, 1, 0x02, 0, 0),
    );
    // Even if we installed function 1, scan must not read it when multifunction clear.
    // (backend would return it, but probe never called)
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    assert_eq!(devices(&out).len(), 1);
    assert_eq!(out.decoder_report().additional_function_probes, 0);
    assert_eq!(out.decoder_report().multifunction_devices, 0);
}

#[test]
fn multifunction_device() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<8>::new();
    let mut f0 = page_endpoint(0x8086, 0x1000, 0, 0x02, 0, 0);
    f0[0x0E] = 0x80; // multifunction
    space.put(PciLocation::try_new(0, 0, 4, 0).unwrap(), f0);
    space.put(
        PciLocation::try_new(0, 0, 4, 1).unwrap(),
        page_endpoint(0x8086, 0x1001, 0, 0x02, 0, 0),
    );
    space.put(
        PciLocation::try_new(0, 0, 4, 3).unwrap(),
        page_endpoint(0x8086, 0x1003, 0, 0x02, 0, 0),
    );
    // f2,f4.. absent (0xFF)
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    assert_eq!(devices(&out).len(), 3);
    assert_eq!(out.decoder_report().multifunction_devices, 1);
    assert_eq!(out.decoder_report().additional_function_probes, 7);
}

#[test]
fn header_type_0_and_1() {
    let base = base_host(0, 0, 1);
    let mut space = Synth::<4>::new();
    space.put(
        PciLocation::try_new(0, 0, 0, 0).unwrap(),
        page_endpoint(0x1AF4, 0x1001, 0, 0x01, 0, 0),
    );
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        page_bridge(0x8086, 0x244E, 0, 1, 1),
    );
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    assert_eq!(out.decoder_report().bridges_present, 1);
    assert_eq!(out.decoder_report().configured_bridges, 1);
    assert!(devices(&out).iter().any(|d| d.device_id == Some(0x244E)));
}

#[test]
fn cardbus_deferred() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<2>::new();
    let mut p = page_endpoint(0x104C, 0xAC50, 0, 0x06, 0x07, 0);
    p[0x0E] = 0x02; // CardBus
    space.put(PciLocation::try_new(0, 0, 5, 0).unwrap(), p);
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    assert_eq!(devices(&out).len(), 1);
    assert_eq!(out.decoder_report().unsupported_header_types, 1);
}

#[test]
fn reserved_header_deferred() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<2>::new();
    let mut p = page_endpoint(0x1234, 0x5678, 0, 0xFF, 0, 0);
    p[0x0E] = 0x7F;
    space.put(PciLocation::try_new(0, 0, 6, 0).unwrap(), p);
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    assert_eq!(devices(&out).len(), 1);
    assert_eq!(out.decoder_report().unsupported_header_types, 1);
}

#[test]
fn bridge_header_class_mismatch() {
    let base = base_host(0, 0, 1);
    let mut space = Synth::<2>::new();
    // header type bridge but class not 06/04
    let mut p = page_endpoint(0x8086, 0x1234, 0, 0x02, 0, 0);
    p[0x0E] = 0x01;
    p[0x18] = 0;
    p[0x19] = 1;
    p[0x1A] = 1;
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    match enum_pci(&base, &space, cfg_no_bar_cap()) {
        Ok(_) => panic!("expected bridge class mismatch"),
        Err(err) => assert!(matches!(
            err,
            AdapterError::PciBridgeHeaderClassMismatch { .. }
        )),
    }
}

#[test]
fn class_mapping_matrix() {
    assert_eq!(
        PciClassCode::new(0x01, 0, 0).device_class(),
        DeviceClass::Storage
    );
    assert_eq!(
        PciClassCode::new(0x02, 0, 0).device_class(),
        DeviceClass::Network
    );
    assert_eq!(
        PciClassCode::new(0x03, 0, 0).device_class(),
        DeviceClass::Graphics
    );
    assert_eq!(
        PciClassCode::new(0x09, 0, 0).device_class(),
        DeviceClass::Input
    );
    assert_eq!(
        PciClassCode::new(0x08, 0x00, 0).device_class(),
        DeviceClass::InterruptController
    );
    assert_eq!(
        PciClassCode::new(0x08, 0x02, 0).device_class(),
        DeviceClass::Timer
    );
    assert_eq!(
        PciClassCode::new(0x08, 0x03, 0).device_class(),
        DeviceClass::Timer
    );
    assert_eq!(
        PciClassCode::new(0x05, 0, 0).device_class(),
        DeviceClass::Platform
    );
    assert_eq!(
        PciClassCode::new(0x06, 0, 0).device_class(),
        DeviceClass::Platform
    );
    assert_eq!(
        PciClassCode::new(0x0C, 0, 0).device_class(),
        DeviceClass::Platform
    );
    // Multimedia (0x04) is not Graphics
    assert_eq!(
        PciClassCode::new(0x04, 0, 0).device_class(),
        DeviceClass::Unknown
    );
    assert_eq!(
        PciClassCode::new(0xFF, 0, 0).device_class(),
        DeviceClass::Unknown
    );
}

#[test]
fn class_storage_network_graphics_input_platform() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<8>::new();
    let classes = [
        (1, 0x01, 0x00, DeviceClass::Storage),
        (2, 0x02, 0x00, DeviceClass::Network),
        (3, 0x03, 0x00, DeviceClass::Graphics),
        (4, 0x09, 0x00, DeviceClass::Input),
        (5, 0x08, 0x00, DeviceClass::InterruptController),
        (6, 0x08, 0x02, DeviceClass::Timer),
        (7, 0x0C, 0x03, DeviceClass::Platform),
    ];
    for (dev, base_c, sub, _) in classes {
        space.put(
            PciLocation::try_new(0, 0, dev, 0).unwrap(),
            page_endpoint(0x1000 + u16::from(dev), 0x0001, 0, base_c, sub, 0),
        );
    }
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    let devs = devices(&out);
    assert_eq!(devs.len(), 7);
    for (dev, _, _, expected) in classes {
        let d = devs
            .iter()
            .find(|d| {
                matches!(
                    d.locator,
                    DeviceLocator::Pci {
                        device,
                        function: 0,
                        ..
                    } if device == dev
                )
            })
            .unwrap();
        assert_eq!(d.class, expected);
    }
}

#[test]
fn deterministic_bdf_order() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<8>::new();
    // Insert in reverse BDF order
    for dev in [5u8, 1, 3] {
        space.put(
            PciLocation::try_new(0, 0, dev, 0).unwrap(),
            page_endpoint(0x1000, u16::from(dev), 0, 0x02, 0, 0),
        );
    }
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    let devs = devices(&out);
    let order: Vec<u8> = devs
        .iter()
        .map(|d| match d.locator {
            DeviceLocator::Pci { device, .. } => device,
            _ => 255,
        })
        .collect();
    assert_eq!(order, vec![1, 3, 5]);
}

#[test]
fn exact_function_capacity() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<4>::new();
    for dev in 0u8..2 {
        space.put(
            PciLocation::try_new(0, 0, dev, 0).unwrap(),
            page_endpoint(0x1000, u16::from(dev), 0, 0x02, 0, 0),
        );
    }
    // MAX_FUNCTIONS = 2 via specialized call
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 16, 2, 8, 8, 0, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg_no_bar_cap(),
    )
    .unwrap();
    assert_eq!(out.decoder_report().functions_present, 2);
}

#[test]
fn function_capacity_exceeded() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<4>::new();
    for dev in 0u8..3 {
        space.put(
            PciLocation::try_new(0, 0, dev, 0).unwrap(),
            page_endpoint(0x1000, u16::from(dev), 0, 0x02, 0, 0),
        );
    }
    match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 16, 2, 8, 8, 0, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg_no_bar_cap(),
    ) {
        Ok(_) => panic!("expected capacity exceeded"),
        Err(err) => assert_eq!(err, AdapterError::PciEnumerationFunctionCapacityExceeded),
    }
}

#[test]
fn snapshot_changed() {
    let base = base_host(0, 0, 0);
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut space = Synth::<2>::new();
    space.put(loc, page_endpoint(0x8086, 0x1000, 0, 0x02, 0, 0));
    space.mutate_header = true;
    space.target = Some(loc);
    match enum_pci(&base, &space, cfg_full()) {
        Ok(_) => panic!("expected snapshot change"),
        Err(err) => assert!(matches!(err, AdapterError::PciConfigSnapshotChanged { .. })),
    }
}

#[test]
fn atomic_failure_discards_partial() {
    // Capacity exceeded after first success path: error, no partial return type.
    let base = base_host(0, 0, 0);
    let mut space = Synth::<4>::new();
    for dev in 0u8..3 {
        space.put(
            PciLocation::try_new(0, 0, dev, 0).unwrap(),
            page_endpoint(0x1000, 1, 0, 0x02, 0, 0),
        );
    }
    let err = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 16, 2, 8, 8, 0, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg_no_bar_cap(),
    );
    assert!(err.is_err());
}

#[test]
fn disabled_mode_empty() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        page_endpoint(0x8086, 1, 0, 0x02, 0, 0),
    );
    let config = PciEnumerationConfig::try_new(
        9,
        PciEnumerationMode::Disabled,
        PciBarEvidenceMode::AssignedOnly,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::WholeHostOnly,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap();
    let out = enum_pci(&base, &space, config).unwrap();
    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.adapter().fragment().relation_count(), 0);
    assert_eq!(out.source_objects().len(), 0);
    assert_eq!(*out.decoder_report(), Default::default());
}

#[test]
fn zero_hosts_empty() {
    let base = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(2))
        .unwrap()
        .finalize()
        .unwrap();
    let space = Synth::<1>::new();
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    assert_eq!(out.adapter().fragment().node_count(), 0);
}

#[test]
fn ordinary_pci_bus_not_host() {
    // Fabric bus id must not be selected as host.
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(3)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: 0x4000_0005, // fabric-like, not host marker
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
    let base = b.finalize().unwrap();
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 5, 0, 0).unwrap(),
        page_endpoint(0x8086, 1, 0, 0x02, 0, 0),
    );
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    assert_eq!(out.adapter().fragment().node_count(), 0);
}

#[test]
fn device_capabilities_empty_by_default() {
    let base = base_host(0, 0, 0);
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        page_endpoint(0x8086, 1, 0, 0x02, 0, 0),
    );
    let out = enum_pci(&base, &space, cfg_no_bar_cap()).unwrap();
    let d = devices(&out)[0];
    assert_eq!(d.capabilities.bits(), 0);
    assert!(!d.capabilities.contains(DeviceCapabilities::DMA));
    assert!(!d.capabilities.contains(DeviceCapabilities::HOTPLUG));
}
