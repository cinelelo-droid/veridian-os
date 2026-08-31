#![allow(clippy::err_expect)]
//! Selected PCIe Extended Capability evidence tests (P2-R8-B).

use core::sync::atomic::{AtomicU32, Ordering};

use crate::platform::adapters::{
    AdapterError, FragmentId, PciBarEvidenceMode, PciCapabilityDiscovery, PciConfigAccess,
    PciConfigLayout, PciConfigRequest, PciEnumerationConfig, PciEnumerationMode,
    PciExtendedCapabilityDiscovery, PciExtendedCapabilityHeader, PciExtendedCapabilitySnapshot,
    PciIommuInheritance, PciLocation, Result, SemanticSourceObjectOrigin, enumerate_pci_semantics,
    pci_host_bus_id,
};
use crate::platform::attributes::BusClass;
use crate::platform::node::BusNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

/// ECAM-sized synthetic function page (4 KiB).
struct EcamSynth {
    loc: PciLocation,
    page: [u8; 4096],
}

impl PciConfigAccess for EcamSynth {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<()> {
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

fn base_page() -> [u8; 4096] {
    let mut p = [0u8; 4096];
    // Vendor/Device
    p[0..2].copy_from_slice(&0x8086u16.to_le_bytes());
    p[2..4].copy_from_slice(&0x1000u16.to_le_bytes());
    // Status: capabilities list
    p[6..8].copy_from_slice(&(1u16 << 4).to_le_bytes());
    p[11] = 0x02; // network class
    p[0x0E] = 0x00; // header type 0
    // Standard PCIe capability at 0x40
    p[0x34] = 0x40;
    p[0x40] = 0x10; // PCIe cap id
    p[0x41] = 0x00; // next = 0
    p
}

fn put_ext_header(p: &mut [u8; 4096], offset: usize, cap_id: u16, version: u8, next: u16) {
    let raw = u32::from(cap_id) | (u32::from(version) << 16) | (u32::from(next) << 20);
    p[offset..offset + 4].copy_from_slice(&raw.to_le_bytes());
}

fn cfg(mode: PciExtendedCapabilityDiscovery) -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::Disabled,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::Disabled,
        mode,
    )
    .unwrap()
}

#[test]
fn extended_header_decode() {
    let h = PciExtendedCapabilityHeader::from_raw(0xABC1_000D);
    assert_eq!(h.capability_id(), 0x000D);
    assert_eq!(h.version(), 1);
    assert_eq!(h.next_offset(), 0xABC);
}

#[test]
fn mode_disabled_defers_on_pcie() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let space = EcamSynth {
        loc,
        page: base_page(),
    };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::Disabled),
    )
    .unwrap();
    assert_eq!(
        out.decoder_report().extended_capability_discovery_deferred,
        1
    );
    assert_eq!(out.decoder_report().extended_capabilities, 0);
}

#[test]
fn empty_header_zero() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let page = base_page();
    // 0x100 already zero
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().extended_capabilities, 0);
    assert_eq!(
        out.decoder_report().extended_capability_discovery_deferred,
        0
    );
}

#[test]
fn empty_header_all_ones() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    page[0x100..0x104].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().extended_capabilities, 0);
}

#[test]
fn one_acs_capability_capacity_zero_errors() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 1, 0);
    // ACS cap/control sentinels
    page[0x104..0x106].copy_from_slice(&0xA5A5u16.to_le_bytes());
    page[0x106..0x108].copy_from_slice(&0x5A5Au16.to_le_bytes());
    let space = EcamSynth { loc, page };
    // MAX_EXTENDED=0 → capacity exceeded when a capability is found
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected capacity error"),
        Err(e) => e,
    };
    assert_eq!(
        err,
        AdapterError::PciExtendedCapabilityEvidenceCapacityExceeded
    );
}

#[test]
fn cam_does_not_scan_extended() {
    // CAM host — extended space unavailable.
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(2)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Cam, 0, 0).unwrap(),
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

    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    // CAM access only 256 bytes — use a wrapper that rejects >0xFF
    struct CamOnly {
        loc: PciLocation,
        page: [u8; 256],
    }
    impl PciConfigAccess for CamOnly {
        fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<()> {
            if request.layout() != PciConfigLayout::Cam {
                return Err(AdapterError::InvalidPciConfigOffset {
                    offset: request.offset(),
                    length: 0,
                    layout: request.layout(),
                });
            }
            if request.location() != self.loc {
                buffer.fill(0xFF);
                return Ok(());
            }
            let off = request.offset() as usize;
            buffer.copy_from_slice(&self.page[off..off + buffer.len()]);
            Ok(())
        }
    }
    let mut page = [0u8; 256];
    page[0..2].copy_from_slice(&0x8086u16.to_le_bytes());
    page[2..4].copy_from_slice(&0x1000u16.to_le_bytes());
    page[6..8].copy_from_slice(&(1u16 << 4).to_le_bytes());
    page[11] = 0x02;
    page[0x34] = 0x40;
    page[0x40] = 0x10;
    let space = CamOnly { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(
        out.decoder_report().extended_capability_space_unavailable,
        1
    );
    assert_eq!(out.decoder_report().extended_capabilities, 0);
}

#[test]
fn ecam_without_pcie_not_applicable() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    // Remove PCIe standard capability
    page[0x40] = 0x05; // MSI instead
    page[0x41] = 0x00;
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(
        out.decoder_report().extended_capability_scan_not_applicable,
        1
    );
}

#[test]
fn self_cycle_rejected() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0001, 1, 0x100); // next points to self
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 4, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected cycle"),
        Err(e) => e,
    };
    match err {
        AdapterError::PciExtendedCapabilityCycle { pointer, .. } => {
            assert_eq!(pointer, 0x100);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn unaligned_next_rejected() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0001, 1, 0x102); // unaligned
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 4, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected invalid pointer"),
        Err(e) => e,
    };
    match err {
        AdapterError::InvalidPciExtendedCapabilityPointer { pointer, .. } => {
            assert_eq!(pointer, 0x102);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn id_zero_intermediate_rejected() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0001, 1, 0x110);
    put_ext_header(&mut page, 0x110, 0x0000, 1, 0); // id zero
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 4, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected invalid id"),
        Err(e) => e,
    };
    match err {
        AdapterError::InvalidPciExtendedCapabilityId {
            capability_id: 0, ..
        } => {}
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn rbar_one_entry() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0015, 1, 0);
    // Capability reg: supported sizes bit 20 (1MB) set in bits 31:4 ? size bit 20 ? value 1<<20 in mask field after >>4 is bit 16 of mask...
    // supported_size_mask = cap_reg >> 4. Bit N in mask means size encoding N.
    // Set size encoding 0 supported: cap_reg = 1 << 4.
    page[0x104..0x108].copy_from_slice(&(1u32 << 4).to_le_bytes());
    // Control: BAR index 0 in bits 2:0, NBAR-1 = 0 in bits 7:5, current size encoding 0 in bits 13:8.
    let ctrl = 0u32; // bar=0, nbar_m1=0 ? 1 entry, size=0
    page[0x108..0x10C].copy_from_slice(&ctrl.to_le_bytes());
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().resizable_bar_capabilities, 1);
    assert_eq!(out.decoder_report().resizable_bar_entries, 1);
    assert!(out.decoder_report().firmware_nodes >= 1);
    assert!(out.decoder_report().extended_capability_snapshot_rechecks >= 1);
}

#[test]
fn rbar_two_entries() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0015, 1, 0);
    // Entry 0: sizes bit0, bar0, nbar_m1=1 (2 entries), current size 0
    page[0x104..0x108].copy_from_slice(&(1u32 << 4).to_le_bytes());
    let ctrl0 = 1u32 << 5; // nbar_m1 = 1
    page[0x108..0x10C].copy_from_slice(&ctrl0.to_le_bytes());
    // Entry 1: sizes bit0, bar1, current 0
    page[0x10C..0x110].copy_from_slice(&(1u32 << 4).to_le_bytes());
    let ctrl1 = 1u32; // bar index 1
    page[0x110..0x114].copy_from_slice(&ctrl1.to_le_bytes());
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().resizable_bar_entries, 2);
}

#[test]
fn rbar_declared_count_truncated() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    // next at 0x110 leaves room for only one 8-byte entry after header
    put_ext_header(&mut page, 0x100, 0x0015, 1, 0x110);
    page[0x104..0x108].copy_from_slice(&(1u32 << 4).to_le_bytes());
    // Claim 2 entries (nbar_m1=1) but only 12 bytes until next
    let ctrl0 = 1u32 << 5;
    page[0x108..0x10C].copy_from_slice(&ctrl0.to_le_bytes());
    put_ext_header(&mut page, 0x110, 0x0001, 1, 0);
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected truncated rbar"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidPciResizableBarEntry { .. }
    ));
}

#[test]
fn rbar_duplicate_bar_index() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0015, 1, 0);
    page[0x104..0x108].copy_from_slice(&(1u32 << 4).to_le_bytes());
    let ctrl0 = 1u32 << 5; // 2 entries, bar 0
    page[0x108..0x10C].copy_from_slice(&ctrl0.to_le_bytes());
    page[0x10C..0x110].copy_from_slice(&(1u32 << 4).to_le_bytes());
    page[0x110..0x114].copy_from_slice(&0u32.to_le_bytes()); // bar 0 again
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected duplicate bar"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::ConflictingPciResizableBarEntry { bar_index: 0, .. }
    ));
}

#[test]
fn rbar_current_size_unsupported() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0015, 1, 0);
    // Only size encoding 0 supported
    page[0x104..0x108].copy_from_slice(&(1u32 << 4).to_le_bytes());
    // current size encoding = 1 (bit 8), not in mask
    let ctrl = 1u32 << 8;
    page[0x108..0x10C].copy_from_slice(&ctrl.to_le_bytes());
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected unsupported size"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidPciResizableBarEntry { .. }
    ));
}

#[test]
fn acs_firmware_hierarchy_emitted() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 1, 0);
    page[0x104..0x106].copy_from_slice(&0xA5A5u16.to_le_bytes());
    page[0x106..0x108].copy_from_slice(&0x5A5Au16.to_le_bytes());
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().acs_capabilities, 1);
    assert_eq!(out.decoder_report().extended_capabilities, 1);
    assert!(out.decoder_report().firmware_nodes >= 2); // function + ext cap
    assert!(out.decoder_report().extended_capability_snapshot_rechecks >= 1);
    // Zero local extended-only: fragment has firmware nodes
    assert!(out.adapter().fragment().node_count() >= 2);
}

#[test]
fn classify_version_typed_supported() {
    use crate::platform::adapters::{
        PciExtendedCapabilityVersionDisposition, classify_extended_capability_version,
    };
    assert_eq!(
        classify_extended_capability_version(0x000D, 1),
        PciExtendedCapabilityVersionDisposition::TypedSupported
    );
}

#[test]
fn classify_version_zero_invalid() {
    use crate::platform::adapters::{
        PciExtendedCapabilityVersionDisposition, classify_extended_capability_version,
    };
    assert_eq!(
        classify_extended_capability_version(0x000D, 0),
        PciExtendedCapabilityVersionDisposition::Invalid
    );
}

#[test]
fn classify_version_unknown_generic() {
    use crate::platform::adapters::{
        PciExtendedCapabilityVersionDisposition, classify_extended_capability_version,
    };
    assert_eq!(
        classify_extended_capability_version(0x00FF, 1),
        PciExtendedCapabilityVersionDisposition::GenericEvidenceOnly
    );
}

#[test]
fn unsupported_known_capability_version_is_generic() {
    let mut page = base_page();
    // ACS at 0x100 with version 2 → generic Other evidence, no typed fields.
    put_ext_header(&mut page, 0x100, 0x000D, 2, 0);
    // Plant typed body that must not be interpreted as ACS fields under v2.
    page[0x104..0x106].copy_from_slice(&0xAAAAu16.to_le_bytes());
    page[0x106..0x108].copy_from_slice(&0xBBBBu16.to_le_bytes());
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let access = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(7),
        &host(),
        &access,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert!(
        out.decoder_report().unknown_extended_capabilities >= 1
            || out.decoder_report().extended_capabilities >= 1
    );
    // No ACS typed counter when version is unsupported.
    assert_eq!(out.decoder_report().acs_capabilities, 0);
}

#[test]
fn invalid_version_zero_errors() {
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 0, 0);
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let access = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(7),
        &host(),
        &access,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected invalid version error"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidPciExtendedCapabilityId { .. }
    ));
}

// ---------------------------------------------------------------------------
// Typed field sentinels + multi-host layout recheck (P2-R8D)
// ---------------------------------------------------------------------------

/// Multi-function ECAM pages keyed by BDF.
struct MultiEcam {
    entries: Vec<(PciLocation, [u8; 4096])>,
    reads: AtomicU32,
    /// When set, mutates the first returned byte on the Nth and later reads of
    /// [`Self::flip_offset`] (1-based). Choose N after all discovery-time reads
    /// of that offset so only recheck observes the mutation.
    flip_on_nth_offset_read: Option<u32>,
    flip_offset: Option<u16>,
    /// Additive delta applied to `buffer[0]` when flipping (default 1).
    flip_delta: u8,
    flip_offset_reads: AtomicU32,
}

impl MultiEcam {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            reads: AtomicU32::new(0),
            flip_on_nth_offset_read: None,
            flip_offset: None,
            flip_delta: 1,
            flip_offset_reads: AtomicU32::new(0),
        }
    }

    fn put(&mut self, loc: PciLocation, page: [u8; 4096]) {
        self.entries.push((loc, page));
    }

    fn reads(&self) -> u32 {
        self.reads.load(Ordering::Relaxed)
    }
}

impl PciConfigAccess for MultiEcam {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<()> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        let off = request.offset() as usize;
        for (loc, page) in &self.entries {
            if *loc == request.location() {
                let end = off + buffer.len();
                if end > page.len() {
                    return Err(AdapterError::InvalidPciConfigOffset {
                        offset: request.offset(),
                        length: buffer.len() as u16,
                        layout: request.layout(),
                    });
                }
                buffer.copy_from_slice(&page[off..end]);
                if let (Some(nth), Some(fo)) = (self.flip_on_nth_offset_read, self.flip_offset)
                    && request.offset() == fo
                {
                    let n = self.flip_offset_reads.fetch_add(1, Ordering::Relaxed) + 1;
                    if n >= nth && !buffer.is_empty() {
                        buffer[0] = buffer[0].wrapping_add(self.flip_delta);
                    }
                }
                return Ok(());
            }
        }
        buffer.fill(0xFF);
        Ok(())
    }
}

fn pcie_page_with_ext(cap_id: u16, version: u8, body: &[(u16, &[u8])]) -> [u8; 4096] {
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, cap_id, version, 0);
    for (off, bytes) in body {
        let o = *off as usize;
        page[o..o + bytes.len()].copy_from_slice(bytes);
    }
    page
}

fn dual_host_graph(
    first_layout: PciConfigLayout,
    second_layout: PciConfigLayout,
) -> PlatformGraph<16, 32> {
    let mut b = PlatformGraphBuilder::<16, 32>::try_new(GraphId::new(1)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(first_layout, 0, 0).unwrap(),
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
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(second_layout, 1, 1).unwrap(),
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: 2,
        },
    }))
    .unwrap();
    b.finalize().unwrap()
}

fn two_ecam_hosts() -> PlatformGraph<16, 32> {
    dual_host_graph(PciConfigLayout::Ecam, PciConfigLayout::Ecam)
}

fn find_ext_snapshots(
    out: &crate::platform::adapters::SemanticAdapterOutput<
        64,
        128,
        64,
        crate::platform::adapters::PciEnumerationReport,
    >,
) -> Vec<PciExtendedCapabilitySnapshot> {
    let mut snaps = Vec::new();
    for binding in out.source_objects().iter() {
        if let SemanticSourceObjectOrigin::PciExtendedCapability { snapshot, .. } = binding.origin()
        {
            snaps.push(snapshot);
        }
    }
    snaps
}

#[test]
fn aer_presence() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let page = pcie_page_with_ext(0x0001, 1, &[]);
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().aer_capabilities, 1);
    assert!(
        find_ext_snapshots(&out)
            .iter()
            .any(|s| matches!(s, PciExtendedCapabilitySnapshot::AerPresence))
    );
}

#[test]
fn acs_fields() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let page = pcie_page_with_ext(
        0x000D,
        1,
        &[
            (0x104, &0xA5A5u16.to_le_bytes()),
            (0x106, &0x5A5Au16.to_le_bytes()),
        ],
    );
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().acs_capabilities, 1);
    assert!(find_ext_snapshots(&out).iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Acs {
                capability: 0xA5A5,
                control: 0x5A5A
            }
        )
    }));
}

#[test]
fn ari_fields() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let page = pcie_page_with_ext(
        0x000E,
        1,
        &[
            (0x104, &0x1111u16.to_le_bytes()),
            (0x106, &0x2222u16.to_le_bytes()),
        ],
    );
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().ari_capabilities, 1);
    assert!(find_ext_snapshots(&out).iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Ari {
                capability: 0x1111,
                control: 0x2222
            }
        )
    }));
}

#[test]
fn ats_fields() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let page = pcie_page_with_ext(
        0x000F,
        1,
        &[
            (0x104, &0x3333u16.to_le_bytes()),
            (0x106, &0x4444u16.to_le_bytes()),
        ],
    );
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().ats_capabilities, 1);
    assert!(find_ext_snapshots(&out).iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Ats {
                capability: 0x3333,
                control: 0x4444
            }
        )
    }));
}

#[test]
fn pri_fields() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let page = pcie_page_with_ext(
        0x0013,
        1,
        &[
            (0x104, &0xDEAD_BEEFu32.to_le_bytes()),
            (0x108, &0xCAFE_u16.to_le_bytes()),
        ],
    );
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().pri_capabilities, 1);
    assert!(find_ext_snapshots(&out).iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Pri {
                capability: 0xDEAD_BEEF,
                control: 0xCAFE
            }
        )
    }));
}

#[test]
fn pasid_fields() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let page = pcie_page_with_ext(
        0x001B,
        1,
        &[
            (0x104, &0xABCDu16.to_le_bytes()),
            (0x106, &0xEF01u16.to_le_bytes()),
        ],
    );
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().pasid_capabilities, 1);
    assert!(find_ext_snapshots(&out).iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Pasid {
                capability: 0xABCD,
                control: 0xEF01
            }
        )
    }));
}

#[test]
fn sriov_fields() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0010, 1, 0);
    // Capabilities @+4, Control @+8, InitialVFs @+0x0C, TotalVFs @+0x0E, NumVFs @+0x10,
    // FirstVFOffset @+0x14, VFStride @+0x16, VFDeviceID @+0x1A, SupportedPageSizes @+0x1C,
    // SystemPageSize @+0x20.
    page[0x104..0x108].copy_from_slice(&0x0000_0001u32.to_le_bytes());
    page[0x108..0x10A].copy_from_slice(&0x0002u16.to_le_bytes());
    page[0x10C..0x10E].copy_from_slice(&2u16.to_le_bytes()); // initial
    page[0x10E..0x110].copy_from_slice(&4u16.to_le_bytes()); // total
    page[0x110..0x112].copy_from_slice(&2u16.to_le_bytes()); // num
    page[0x114..0x116].copy_from_slice(&0x40u16.to_le_bytes()); // first vf offset
    page[0x116..0x118].copy_from_slice(&1u16.to_le_bytes()); // stride
    page[0x11A..0x11C].copy_from_slice(&0x1234u16.to_le_bytes());
    page[0x11C..0x120].copy_from_slice(&0x0000_0010u32.to_le_bytes());
    page[0x120..0x124].copy_from_slice(&0x0000_0010u32.to_le_bytes());
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().sriov_capabilities, 1);
    assert!(find_ext_snapshots(&out).iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Sriov {
                total_vfs: 4,
                num_vfs: 2,
                first_vf_offset: 0x40,
                vf_stride: 1,
                vf_device_id: 0x1234,
                ..
            }
        )
    }));
}

#[test]
fn sriov_num_vfs_gt_total_vfs() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0010, 1, 0);
    page[0x10E..0x110].copy_from_slice(&2u16.to_le_bytes()); // total
    page[0x110..0x112].copy_from_slice(&3u16.to_le_bytes()); // num > total
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected InvalidPciSriovVfCount"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidPciSriovVfCount {
            num_vfs: 3,
            total_vfs: 2,
            ..
        }
    ));
}

#[test]
fn sriov_arithmetic_overflow() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0010, 1, 0);
    page[0x10E..0x110].copy_from_slice(&0xFFFFu16.to_le_bytes()); // total
    page[0x110..0x112].copy_from_slice(&0xFFFFu16.to_le_bytes()); // num
    page[0x114..0x116].copy_from_slice(&0xFFFFu16.to_le_bytes()); // first offset
    page[0x116..0x118].copy_from_slice(&0xFFFFu16.to_le_bytes()); // stride → overflow
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected OffsetOverflow from VF arithmetic"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::OffsetOverflow));
}

#[test]
fn unknown_capability_evidence() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let page = pcie_page_with_ext(0x00FE, 1, &[]);
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert!(out.decoder_report().unknown_extended_capabilities >= 1);
    assert!(find_ext_snapshots(&out).iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Other {
                capability_id: 0x00FE
            }
        )
    }));
}

#[test]
fn two_entry_cycle() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    // Two-entry cycle: 0x100 → 0x110 → 0x100. Backward `next` is rejected
    // (pointer/body bounds or explicit cycle) — never silently followed.
    put_ext_header(&mut page, 0x100, 0x0001, 1, 0x110); // AER presence-only
    put_ext_header(&mut page, 0x110, 0x0001, 1, 0x100);
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected cycle rejection"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err,
            AdapterError::PciExtendedCapabilityCycle { .. }
                | AdapterError::InvalidPciExtendedCapabilityPointer { .. }
        ),
        "unexpected: {err:?}"
    );
}

#[test]
fn body_truncated_by_next_pointer() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    // ACS next points to 0x104 — no room for Cap/Control body.
    put_ext_header(&mut page, 0x100, 0x000D, 1, 0x104);
    put_ext_header(&mut page, 0x104, 0x0001, 1, 0);
    let space = EcamSynth { loc, page };
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected truncated body"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidPciExtendedCapabilityPointer { .. }
    ));
}

#[test]
fn snapshot_header_changed() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 1, 0);
    page[0x104..0x106].copy_from_slice(&0x1111u16.to_le_bytes());
    page[0x106..0x108].copy_from_slice(&0x2222u16.to_le_bytes());
    let mut space = MultiEcam::new();
    space.put(loc, page);
    // Walk reads 0x100 twice (empty-probe + entry); recheck is the 3rd read.
    space.flip_on_nth_offset_read = Some(3);
    space.flip_offset = Some(0x100);
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected snapshot header change"),
        Err(e) => e,
    };
    assert!(
        matches!(err, AdapterError::PciConfigSnapshotChanged { .. }),
        "unexpected: {err:?}"
    );
}

#[test]
fn snapshot_selected_field_changed() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 1, 0);
    page[0x104..0x106].copy_from_slice(&0x1111u16.to_le_bytes());
    page[0x106..0x108].copy_from_slice(&0x2222u16.to_le_bytes());
    let mut space = MultiEcam::new();
    space.put(loc, page);
    // Leave header stable; flip ACS capability field on recheck.
    space.flip_on_nth_offset_read = Some(2);
    space.flip_offset = Some(0x104);
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected selected field change"),
        Err(e) => e,
    };
    assert!(
        matches!(err, AdapterError::PciConfigSnapshotChanged { .. }),
        "unexpected: {err:?}"
    );
}

#[test]
fn rbar_control_changed() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0015, 1, 0);
    page[0x104..0x108].copy_from_slice(&(1u32 << 4).to_le_bytes());
    page[0x108..0x10C].copy_from_slice(&0u32.to_le_bytes());
    let mut space = MultiEcam::new();
    space.put(loc, page);
    // Discovery reads control twice (NBAR + entry); recheck starts at the 3rd.
    space.flip_on_nth_offset_read = Some(3);
    space.flip_offset = Some(0x108);
    space.flip_delta = 1; // bar index 0 → 1
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected rbar control change"),
        Err(e) => e,
    };
    assert!(
        matches!(err, AdapterError::PciConfigSnapshotChanged { .. }),
        "unexpected: {err:?}"
    );
}

#[test]
fn rbar_declared_count_changed() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x0015, 1, 0);
    page[0x104..0x108].copy_from_slice(&(1u32 << 4).to_le_bytes());
    // nbar_m1 = 0 → 1 entry
    page[0x108..0x10C].copy_from_slice(&0u32.to_le_bytes());
    let mut space = MultiEcam::new();
    space.put(loc, page);
    // Bump NBAR field (bits 7:5) by +0x20 on recheck → declared count 2.
    space.flip_on_nth_offset_read = Some(3);
    space.flip_offset = Some(0x108);
    space.flip_delta = 0x20;
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected rbar declared count change"),
        Err(e) => e,
    };
    assert!(
        matches!(err, AdapterError::PciConfigSnapshotChanged { .. }),
        "unexpected: {err:?}"
    );
}

#[test]
fn cam_host_before_ecam_host_rechecks_ecam_correctly() {
    // CAM sorts first (bus 0); ECAM device on bus 1 must recheck with ECAM layout.
    let base = dual_host_graph(PciConfigLayout::Cam, PciConfigLayout::Ecam);
    let cam_loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let ecam_loc = PciLocation::try_new(0, 1, 1, 0).unwrap();
    let mut cam_page = [0u8; 4096];
    cam_page[0..2].copy_from_slice(&0x8086u16.to_le_bytes());
    cam_page[2..4].copy_from_slice(&0x1001u16.to_le_bytes());
    cam_page[6..8].copy_from_slice(&(1u16 << 4).to_le_bytes());
    cam_page[11] = 0x02;
    cam_page[0x0E] = 0x00;
    cam_page[0x34] = 0x40;
    cam_page[0x40] = 0x10;
    let mut ecam_page = base_page();
    put_ext_header(&mut ecam_page, 0x100, 0x000D, 1, 0);
    ecam_page[0x104..0x106].copy_from_slice(&0xA5A5u16.to_le_bytes());
    ecam_page[0x106..0x108].copy_from_slice(&0x5A5Au16.to_le_bytes());
    let mut space = MultiEcam::new();
    space.put(cam_loc, cam_page);
    space.put(ecam_loc, ecam_page);
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().acs_capabilities, 1);
    assert!(out.decoder_report().extended_capability_snapshot_rechecks >= 1);
    assert!(out.decoder_report().extended_capability_space_unavailable >= 1);
}

#[test]
fn ecam_host_before_cam_host_rechecks_ecam_correctly() {
    let base = dual_host_graph(PciConfigLayout::Ecam, PciConfigLayout::Cam);
    let ecam_loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let cam_loc = PciLocation::try_new(0, 1, 1, 0).unwrap();
    let mut ecam_page = base_page();
    put_ext_header(&mut ecam_page, 0x100, 0x000D, 1, 0);
    ecam_page[0x104..0x106].copy_from_slice(&0xAAAAu16.to_le_bytes());
    ecam_page[0x106..0x108].copy_from_slice(&0xBBBBu16.to_le_bytes());
    let mut cam_page = [0u8; 4096];
    cam_page[0..2].copy_from_slice(&0x8086u16.to_le_bytes());
    cam_page[2..4].copy_from_slice(&0x1002u16.to_le_bytes());
    cam_page[6..8].copy_from_slice(&(1u16 << 4).to_le_bytes());
    cam_page[11] = 0x02;
    cam_page[0x0E] = 0x00;
    cam_page[0x34] = 0x40;
    cam_page[0x40] = 0x10;
    let mut space = MultiEcam::new();
    space.put(ecam_loc, ecam_page);
    space.put(cam_loc, cam_page);
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().acs_capabilities, 1);
    assert!(out.decoder_report().extended_capability_snapshot_rechecks >= 1);
}

#[test]
fn multiple_ecam_hosts_recheck_independently() {
    let base = two_ecam_hosts();
    let loc0 = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let loc1 = PciLocation::try_new(0, 1, 1, 0).unwrap();
    let mut p0 = base_page();
    put_ext_header(&mut p0, 0x100, 0x000D, 1, 0);
    p0[0x104..0x106].copy_from_slice(&0x1001u16.to_le_bytes());
    p0[0x106..0x108].copy_from_slice(&0x2002u16.to_le_bytes());
    let mut p1 = base_page();
    put_ext_header(&mut p1, 0x100, 0x000E, 1, 0);
    p1[0x104..0x106].copy_from_slice(&0x3003u16.to_le_bytes());
    p1[0x106..0x108].copy_from_slice(&0x4004u16.to_le_bytes());
    let mut space = MultiEcam::new();
    space.put(loc0, p0);
    space.put(loc1, p1);
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().acs_capabilities, 1);
    assert_eq!(out.decoder_report().ari_capabilities, 1);
    assert!(out.decoder_report().extended_capability_snapshot_rechecks >= 2);
    let snaps = find_ext_snapshots(&out);
    assert!(snaps.iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Acs {
                capability: 0x1001,
                control: 0x2002
            }
        )
    }));
    assert!(snaps.iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Ari {
                capability: 0x3003,
                control: 0x4004
            }
        )
    }));
}

#[test]
fn mixed_cam_ecam_host_order() {
    // Same coverage as cam-before-ecam with explicit mixed order name.
    cam_host_before_ecam_host_rechecks_ecam_correctly();
}

#[test]
fn reverse_lookup_for_every_selected_variant() {
    // Chain AER → ACS → ARI → ATS → PRI → PASID → SR-IOV → unknown.
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    let chain = [
        (0x100u16, 0x0001u16, 0x110u16),
        (0x110, 0x000D, 0x120),
        (0x120, 0x000E, 0x130),
        (0x130, 0x000F, 0x140),
        (0x140, 0x0013, 0x150),
        (0x150, 0x001B, 0x160),
        (0x160, 0x0010, 0x190),
        (0x190, 0x00AB, 0),
    ];
    for (off, id, next) in chain {
        put_ext_header(&mut page, off as usize, id, 1, next);
    }
    page[0x114..0x116].copy_from_slice(&1u16.to_le_bytes());
    page[0x116..0x118].copy_from_slice(&2u16.to_le_bytes());
    page[0x124..0x126].copy_from_slice(&3u16.to_le_bytes());
    page[0x126..0x128].copy_from_slice(&4u16.to_le_bytes());
    page[0x134..0x136].copy_from_slice(&5u16.to_le_bytes());
    page[0x136..0x138].copy_from_slice(&6u16.to_le_bytes());
    page[0x144..0x148].copy_from_slice(&7u32.to_le_bytes());
    page[0x148..0x14A].copy_from_slice(&8u16.to_le_bytes());
    page[0x154..0x156].copy_from_slice(&9u16.to_le_bytes());
    page[0x156..0x158].copy_from_slice(&10u16.to_le_bytes());
    // SR-IOV minimal valid
    page[0x16E..0x170].copy_from_slice(&1u16.to_le_bytes());
    page[0x170..0x172].copy_from_slice(&0u16.to_le_bytes());
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 16, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    let snaps = find_ext_snapshots(&out);
    assert!(
        snaps
            .iter()
            .any(|s| matches!(s, PciExtendedCapabilitySnapshot::AerPresence))
    );
    assert!(
        snaps
            .iter()
            .any(|s| matches!(s, PciExtendedCapabilitySnapshot::Acs { .. }))
    );
    assert!(
        snaps
            .iter()
            .any(|s| matches!(s, PciExtendedCapabilitySnapshot::Ari { .. }))
    );
    assert!(
        snaps
            .iter()
            .any(|s| matches!(s, PciExtendedCapabilitySnapshot::Ats { .. }))
    );
    assert!(
        snaps
            .iter()
            .any(|s| matches!(s, PciExtendedCapabilitySnapshot::Pri { .. }))
    );
    assert!(
        snaps
            .iter()
            .any(|s| matches!(s, PciExtendedCapabilitySnapshot::Pasid { .. }))
    );
    assert!(
        snaps
            .iter()
            .any(|s| matches!(s, PciExtendedCapabilitySnapshot::Sriov { .. }))
    );
    assert!(snaps.iter().any(|s| {
        matches!(
            s,
            PciExtendedCapabilitySnapshot::Other {
                capability_id: 0x00AB
            }
        )
    }));
}

#[test]
fn no_writes() {
    // PciConfigAccess is read-only; enumeration must only issue reads.
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 1, 0);
    page[0x104..0x106].copy_from_slice(&1u16.to_le_bytes());
    page[0x106..0x108].copy_from_slice(&2u16.to_le_bytes());
    let mut space = MultiEcam::new();
    space.put(loc, page);
    let before = space.reads();
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert!(space.reads() > before);
    assert_eq!(out.decoder_report().acs_capabilities, 1);
}

#[test]
fn atomic_failure() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 1, 0);
    page[0x104..0x106].copy_from_slice(&1u16.to_le_bytes());
    page[0x106..0x108].copy_from_slice(&2u16.to_le_bytes());
    let space = EcamSynth { loc, page };
    let base = host();
    let nodes_before = base.node_count();
    // Capacity zero for extended objects forces failure after discovery of ACS.
    let err = match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 0, _>(
        FragmentId::new(1),
        &base,
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    ) {
        Ok(_) => panic!("expected capacity failure"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err,
            AdapterError::PciExtendedCapabilityEvidenceCapacityExceeded
                | AdapterError::FragmentNodeCapacityExceeded
                | AdapterError::SemanticSourceObjectCapacityExceeded
        ),
        "unexpected error: {err:?}"
    );
    // Base graph remains immutable.
    assert_eq!(base.node_count(), nodes_before);
}

// ---------------------------------------------------------------------------
// P2-R8E: version-safe body reads + header-only generic evidence
// ---------------------------------------------------------------------------

/// Read-trace backend: records every config-space read as (offset, length).
struct TraceEcam {
    loc: PciLocation,
    page: [u8; 4096],
    traces: core::cell::RefCell<Vec<(u16, u16)>>,
}

impl TraceEcam {
    fn new(loc: PciLocation, page: [u8; 4096]) -> Self {
        Self {
            loc,
            page,
            traces: core::cell::RefCell::new(Vec::new()),
        }
    }

    fn traces(&self) -> Vec<(u16, u16)> {
        self.traces.borrow().clone()
    }

    fn any_read_overlapping(&self, start: u16, end_exclusive: u16) -> bool {
        self.traces().iter().any(|&(off, len)| {
            let read_end = off.saturating_add(len);
            off < end_exclusive && read_end > start
        })
    }

    fn all_ext_body_reads_within_header(&self, header_offset: u16) -> bool {
        // Any read that touches the extended config region for this capability
        // beyond the 4-byte header is a body read.
        let body_start = header_offset.saturating_add(4);
        !self.any_read_overlapping(body_start, 0x1000)
    }
}

impl PciConfigAccess for TraceEcam {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<()> {
        let len = u16::try_from(buffer.len()).map_err(|_| AdapterError::OffsetOverflow)?;
        self.traces.borrow_mut().push((request.offset(), len));
        if request.location() != self.loc {
            buffer.fill(0xFF);
            return Ok(());
        }
        let off = request.offset() as usize;
        buffer.copy_from_slice(&self.page[off..off + buffer.len()]);
        Ok(())
    }
}

#[test]
fn known_future_version_accepts_header_only_span() {
    // ACS v2 with next = current + 4 is a valid generic header-only span.
    // Typed minimum_length for ACS is 8; that must not apply to GenericEvidenceOnly.
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 2, 0x104);
    // Plant a second generic unknown cap at 0x104 so the chain ends cleanly.
    put_ext_header(&mut page, 0x104, 0x00FE, 1, 0);
    let space = EcamSynth { loc, page };
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().extended_capabilities, 2);
    assert_eq!(out.decoder_report().acs_capabilities, 0);
    assert!(out.decoder_report().unknown_extended_capabilities >= 2);
    assert_eq!(out.decoder_report().resizable_bar_capabilities, 0);
}

#[test]
fn known_future_version_does_not_read_old_body() {
    // ACS v2 and SR-IOV v2 must read only the 4-byte header, never v1 body fields.
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    // ACS v2 at 0x100, next SR-IOV v2 at 0x110, then terminate.
    put_ext_header(&mut page, 0x100, 0x000D, 2, 0x110);
    put_ext_header(&mut page, 0x110, 0x0010, 2, 0);
    // Plant body bytes that would be misinterpreted if typed layout were applied.
    page[0x104..0x108].fill(0xAA);
    page[0x114..0x134].fill(0xBB);

    let space = TraceEcam::new(loc, page);
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().acs_capabilities, 0);
    assert_eq!(out.decoder_report().sriov_capabilities, 0);
    assert!(out.decoder_report().unknown_extended_capabilities >= 2);
    assert_eq!(out.decoder_report().extended_capabilities, 2);

    // No body-field reads for ACS (0x104+) or SR-IOV (0x114+).
    assert!(
        !space.any_read_overlapping(0x104, 0x110),
        "ACS v2 must not read body past header: {:?}",
        space.traces()
    );
    assert!(
        !space.any_read_overlapping(0x114, 0x1000),
        "SR-IOV v2 must not read v1 fields: {:?}",
        space.traces()
    );
    // Headers themselves must be read.
    assert!(space.any_read_overlapping(0x100, 0x104));
    assert!(space.any_read_overlapping(0x110, 0x114));
}

#[test]
fn rbar_future_version_does_not_parse_entries() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    // RBAR v2: generic evidence only; plant Capability/Control pairs that must
    // not be walked.
    put_ext_header(&mut page, 0x100, 0x0015, 2, 0);
    page[0x104..0x108].copy_from_slice(&0x0000_0010u32.to_le_bytes()); // cap
    page[0x108..0x10C].copy_from_slice(&0x0000_0000u32.to_le_bytes()); // ctrl NBAR=0

    let space = TraceEcam::new(loc, page);
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().extended_capabilities, 1);
    assert!(out.decoder_report().unknown_extended_capabilities >= 1);
    assert_eq!(out.decoder_report().resizable_bar_capabilities, 0);
    assert_eq!(out.decoder_report().resizable_bar_entries, 0);
    assert!(
        !space.any_read_overlapping(0x104, 0x1000),
        "RBAR v2 must not read Capability/Control pairs: {:?}",
        space.traces()
    );
}

#[test]
fn generic_version_recheck_reads_header_only() {
    // After discovery, recheck of a generic future-version capability must not
    // re-read body fields.
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x000D, 2, 0);
    page[0x104..0x108].fill(0xCC);

    let space = TraceEcam::new(loc, page);
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().acs_capabilities, 0);
    assert!(out.decoder_report().extended_capability_snapshot_rechecks >= 1);
    assert!(
        space.all_ext_body_reads_within_header(0x100) || !space.any_read_overlapping(0x104, 0x1000),
        "generic recheck must not touch body: {:?}",
        space.traces()
    );
}

#[test]
fn unknown_id_reads_header_only() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut page = base_page();
    put_ext_header(&mut page, 0x100, 0x00AB, 1, 0);
    page[0x104..0x110].fill(0xDD);
    let space = TraceEcam::new(loc, page);
    let out = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 8, 8, 8, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence),
    )
    .unwrap();
    assert_eq!(out.decoder_report().extended_capabilities, 1);
    assert!(out.decoder_report().unknown_extended_capabilities >= 1);
    assert!(
        !space.any_read_overlapping(0x104, 0x1000),
        "unknown ID must read header only: {:?}",
        space.traces()
    );
}
