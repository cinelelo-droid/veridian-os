#![allow(clippy::err_expect)]
//! DeviceCapabilities mapping from PCI configuration (P2-R7).

use crate::platform::adapters::{
    AdapterError, FragmentId, PciBarEvidenceMode, PciCapabilityDiscovery, PciConfigAccess,
    PciConfigLayout, PciConfigRequest, PciEnumerationConfig, PciEnumerationMode,
    PciExtendedCapabilityDiscovery, PciIommuInheritance, PciLocation, enumerate_pci_semantics,
    pci_host_bus_id,
};
use crate::platform::attributes::{BusClass, DeviceCapabilities};
use crate::platform::node::BusNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

struct Synth {
    page: [u8; 256],
    loc: PciLocation,
}

impl PciConfigAccess for Synth {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<(), AdapterError> {
        if request.location() != self.loc {
            buffer.fill(0xFF);
            return Ok(());
        }
        let off = request.offset() as usize;
        buffer.copy_from_slice(&self.page[off..off + buffer.len()]);
        Ok(())
    }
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

fn page(command: u16, pin: u8, msi: bool, msix: bool) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&0x8086u16.to_le_bytes());
    p[2..4].copy_from_slice(&0x1000u16.to_le_bytes());
    p[4..6].copy_from_slice(&command.to_le_bytes());
    p[11] = 0x02;
    p[0x0E] = 0x00;
    p[0x3D] = pin;
    if msi || msix {
        p[6..8].copy_from_slice(&(1u16 << 4).to_le_bytes());
        p[0x34] = 0x40;
        if msi && msix {
            p[0x40] = 0x05;
            p[0x41] = 0x50;
            p[0x50] = 0x11;
            p[0x51] = 0;
        } else if msi {
            p[0x40] = 0x05;
            p[0x41] = 0;
        } else {
            p[0x40] = 0x11;
            p[0x41] = 0;
        }
    }
    p
}

fn cfg() -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::Disabled,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::Disabled,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap()
}

fn caps_of(page: [u8; 256]) -> DeviceCapabilities {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let space = Synth { page, loc };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(),
    )
    .unwrap();
    out.adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Device(d) => Some(d.capabilities),
            _ => None,
        })
        .unwrap()
}

#[test]
fn bme_set_dma() {
    let c = caps_of(page(1 << 2, 0, false, false));
    assert!(c.contains(DeviceCapabilities::DMA));
}

#[test]
fn bme_clear_dma_unknown() {
    let c = caps_of(page(0, 0, false, false));
    assert!(!c.contains(DeviceCapabilities::DMA));
}

#[test]
fn interrupt_pin_0() {
    let c = caps_of(page(0, 0, false, false));
    assert!(!c.contains(DeviceCapabilities::INTERRUPT));
}

#[test]
fn interrupt_pin_1_to_4() {
    for pin in 1u8..=4 {
        let c = caps_of(page(0, pin, false, false));
        assert!(c.contains(DeviceCapabilities::INTERRUPT), "pin {pin}");
    }
}

#[test]
fn interrupt_pin_gt_4() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let space = Synth {
        page: page(0, 5, false, false),
        loc,
    };
    match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(),
    ) {
        Ok(_) => panic!("expected pin error"),
        Err(AdapterError::InvalidPciInterruptPin { pin: 5, .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn msi_implies_interrupt() {
    let c = caps_of(page(0, 0, true, false));
    assert!(c.contains(DeviceCapabilities::MSI));
    assert!(c.contains(DeviceCapabilities::INTERRUPT));
}

#[test]
fn msix_implies_interrupt() {
    let c = caps_of(page(0, 0, false, true));
    assert!(c.contains(DeviceCapabilities::MSIX));
    assert!(c.contains(DeviceCapabilities::INTERRUPT));
}

#[test]
fn no_hotplug_inference() {
    let c = caps_of(page(0xFFFF, 4, true, true));
    assert!(!c.contains(DeviceCapabilities::HOTPLUG));
}

#[test]
fn exact_capability_bits() {
    let c = caps_of(page(1 << 2, 1, true, false));
    let expected =
        DeviceCapabilities::DMA | DeviceCapabilities::INTERRUPT | DeviceCapabilities::MSI;
    assert_eq!(c.bits(), expected);
    // no unknown bits
    assert_eq!(c.bits() & !0x1F, 0);
}
