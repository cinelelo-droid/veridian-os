#![allow(clippy::err_expect)]
//! Standard PCI capability linked-list evidence (P2-R7).

use crate::platform::adapters::{
    AdapterError, FragmentId, PciBarEvidenceMode, PciCapabilityDiscovery, PciConfigAccess,
    PciConfigLayout, PciConfigRequest, PciEnumerationConfig, PciEnumerationMode,
    PciExtendedCapabilityDiscovery, PciIommuInheritance, PciLocation, SemanticSourceObjectOrigin,
    enumerate_pci_semantics, pci_host_bus_id,
};
use crate::platform::attributes::{BusClass, DeviceCapabilities};
use crate::platform::node::BusNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

struct Synth<const N: usize> {
    entries: [(PciLocation, [u8; 256]); N],
    count: usize,
    max_offset_seen: core::sync::atomic::AtomicU16,
}

impl<const N: usize> Synth<N> {
    fn new() -> Self {
        Self {
            entries: [(PciLocation::try_new(0, 0, 0, 0).unwrap(), [0xFF; 256]); N],
            count: 0,
            max_offset_seen: core::sync::atomic::AtomicU16::new(0),
        }
    }
    fn put(&mut self, loc: PciLocation, page: [u8; 256]) {
        self.entries[self.count] = (loc, page);
        self.count += 1;
    }
}

impl<const N: usize> PciConfigAccess for Synth<N> {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<(), AdapterError> {
        let end = request.offset() + buffer.len() as u16;
        let prev = self
            .max_offset_seen
            .load(core::sync::atomic::Ordering::Relaxed);
        if end > prev {
            self.max_offset_seen
                .store(end, core::sync::atomic::Ordering::Relaxed);
        }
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

fn base_page() -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&0x8086u16.to_le_bytes());
    p[2..4].copy_from_slice(&0x1000u16.to_le_bytes());
    p[11] = 0x02;
    p[0x0E] = 0x00;
    p
}

fn with_caps(status_cap: bool, pointer: u8, entries: &[(u8, u8, u8)]) -> [u8; 256] {
    // entries: (offset, id, next)
    let mut p = base_page();
    if status_cap {
        p[6..8].copy_from_slice(&(1u16 << 4).to_le_bytes());
    }
    p[0x34] = pointer;
    for &(off, id, next) in entries {
        p[off as usize] = id;
        p[off as usize + 1] = next;
    }
    p
}

fn cfg(mode: PciCapabilityDiscovery) -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::Disabled,
        mode,
        PciIommuInheritance::Disabled,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap()
}

fn host() -> PlatformGraph<16, 32> {
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(1)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap(),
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
    space: &Synth<N>,
    mode: PciCapabilityDiscovery,
) -> Result<
    crate::platform::adapters::SemanticAdapterOutput<
        64,
        128,
        64,
        crate::platform::adapters::PciEnumerationReport,
    >,
    AdapterError,
> {
    enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 16, 16, 0, _>(
        FragmentId::new(1),
        &host(),
        space,
        cfg(mode),
    )
}

#[test]
fn capability_mode_disabled() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x40, &[(0x40, 0x05, 0)]),
    );
    let out = run(&space, PciCapabilityDiscovery::Disabled).unwrap();
    assert_eq!(out.decoder_report().standard_capabilities, 0);
    assert_eq!(out.decoder_report().msi_devices, 0);
}

#[test]
fn status_bit_clear_ignores_pointer() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(false, 0x40, &[(0x40, 0x05, 0)]),
    );
    let out = run(&space, PciCapabilityDiscovery::StandardLinkedList).unwrap();
    assert_eq!(out.decoder_report().standard_capabilities, 0);
    assert_eq!(
        out.decoder_report()
            .capability_pointer_ignored_without_status_bit,
        1
    );
}

#[test]
fn status_clear_nonzero_pointer_is_counted_and_ignored() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(false, 0x40, &[(0x40, 0x05, 0)]),
    );
    let out = run(&space, PciCapabilityDiscovery::StandardLinkedList).unwrap();
    assert_eq!(out.decoder_report().standard_capabilities, 0);
    assert_eq!(out.decoder_report().msi_devices, 0);
    assert_eq!(
        out.decoder_report()
            .capability_pointer_ignored_without_status_bit,
        1
    );
    // List must not be walked: no capability firmware objects.
    assert!(
        !out.source_objects()
            .iter()
            .any(|b| matches!(b.origin(), SemanticSourceObjectOrigin::PciCapability { .. }))
    );
}

#[test]
fn status_clear_zero_pointer_is_not_counted() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(false, 0, &[]),
    );
    let out = run(&space, PciCapabilityDiscovery::StandardLinkedList).unwrap();
    assert_eq!(out.decoder_report().standard_capabilities, 0);
    assert_eq!(
        out.decoder_report()
            .capability_pointer_ignored_without_status_bit,
        0
    );
}

#[test]
fn status_set_zero_pointer() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0, &[]),
    );
    let out = run(&space, PciCapabilityDiscovery::StandardLinkedList).unwrap();
    assert_eq!(out.decoder_report().standard_capabilities, 0);
    assert_eq!(
        out.decoder_report()
            .capability_pointer_ignored_without_status_bit,
        0
    );
}

#[test]
fn msi_msix_pcie() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(
            true,
            0x40,
            &[(0x40, 0x05, 0x50), (0x50, 0x11, 0x60), (0x60, 0x10, 0)],
        ),
    );
    let out = run(&space, PciCapabilityDiscovery::StandardLinkedList).unwrap();
    let r = out.decoder_report();
    assert_eq!(r.standard_capabilities, 3);
    assert_eq!(r.msi_devices, 1);
    assert_eq!(r.msix_devices, 1);
    assert_eq!(r.pcie_capabilities_observed, 1);
    let dev = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Device(d) => Some(d),
            _ => None,
        })
        .unwrap();
    assert!(dev.capabilities.contains(DeviceCapabilities::MSI));
    assert!(dev.capabilities.contains(DeviceCapabilities::MSIX));
    assert!(dev.capabilities.contains(DeviceCapabilities::INTERRUPT));
}

#[test]
fn unknown_capability_preserved() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x40, &[(0x40, 0x09, 0)]), // vendor specific
    );
    let out = run(&space, PciCapabilityDiscovery::StandardLinkedList).unwrap();
    assert_eq!(out.decoder_report().unknown_standard_capabilities, 1);
    assert!(out.source_objects().iter().any(|b| matches!(
        b.origin(),
        SemanticSourceObjectOrigin::PciCapability {
            capability_id: 0x09,
            ..
        }
    )));
}

#[test]
fn pointer_below_0x40() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x3C, &[]),
    );
    match run(&space, PciCapabilityDiscovery::StandardLinkedList) {
        Ok(_) => panic!("expected invalid pointer"),
        Err(AdapterError::InvalidPciCapabilityPointer { pointer: 0x3C, .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn pointer_above_0xfc() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0xFD, &[]),
    );
    match run(&space, PciCapabilityDiscovery::StandardLinkedList) {
        Ok(_) => panic!("expected invalid pointer"),
        Err(AdapterError::InvalidPciCapabilityPointer { .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn unaligned_pointer() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x41, &[]),
    );
    match run(&space, PciCapabilityDiscovery::StandardLinkedList) {
        Ok(_) => panic!("expected invalid pointer"),
        Err(AdapterError::InvalidPciCapabilityPointer { pointer: 0x41, .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn self_cycle() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x40, &[(0x40, 0x05, 0x40)]),
    );
    match run(&space, PciCapabilityDiscovery::StandardLinkedList) {
        Ok(_) => panic!("expected cycle"),
        Err(AdapterError::PciCapabilityCycle { .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn two_node_cycle() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x40, &[(0x40, 0x05, 0x50), (0x50, 0x10, 0x40)]),
    );
    match run(&space, PciCapabilityDiscovery::StandardLinkedList) {
        Ok(_) => panic!("expected cycle"),
        Err(AdapterError::PciCapabilityCycle { .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn capability_id_zero() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x40, &[(0x40, 0x00, 0)]),
    );
    match run(&space, PciCapabilityDiscovery::StandardLinkedList) {
        Ok(_) => panic!("expected zero id"),
        Err(AdapterError::InvalidPciCapabilityId {
            capability_id: 0, ..
        }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn exact_capacity_and_exceeded() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x40, &[(0x40, 0x05, 0x50), (0x50, 0x11, 0)]),
    );
    let ok = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 2, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciCapabilityDiscovery::StandardLinkedList),
    )
    .unwrap();
    assert_eq!(ok.decoder_report().standard_capabilities, 2);

    let mut space2 = Synth::<2>::new();
    space2.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(
            true,
            0x40,
            &[(0x40, 0x05, 0x50), (0x50, 0x11, 0x60), (0x60, 0x10, 0)],
        ),
    );
    match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 2, 0, _>(
        FragmentId::new(1),
        &host(),
        &space2,
        cfg(PciCapabilityDiscovery::StandardLinkedList),
    ) {
        Ok(_) => panic!("expected capacity"),
        Err(AdapterError::PciCapabilityEvidenceCapacityExceeded) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn no_extended_config_reads() {
    let mut space = Synth::<2>::new();
    space.put(
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        with_caps(true, 0x40, &[(0x40, 0x05, 0)]),
    );
    let _ = run(&space, PciCapabilityDiscovery::StandardLinkedList).unwrap();
    assert!(
        space
            .max_offset_seen
            .load(core::sync::atomic::Ordering::Relaxed)
            <= 256
    );
}

#[test]
fn reverse_source_lookup() {
    let mut space = Synth::<2>::new();
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    space.put(loc, with_caps(true, 0x40, &[(0x40, 0x05, 0)]));
    let out = run(&space, PciCapabilityDiscovery::StandardLinkedList).unwrap();
    let origin = SemanticSourceObjectOrigin::PciCapability {
        location: loc,
        offset: 0x40,
        capability_id: 0x05,
    };
    assert!(out.source_objects().find_by_origin(origin).is_some());
}
