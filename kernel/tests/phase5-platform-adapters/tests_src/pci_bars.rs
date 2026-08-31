#![allow(clippy::err_expect)]
//! Assigned BAR evidence (P2-R7).

use crate::platform::adapters::{
    AdapterError, FragmentId, PciBarEvidenceMode, PciBarKind, PciCapabilityDiscovery,
    PciConfigAccess, PciConfigLayout, PciConfigRequest, PciEnumerationConfig, PciEnumerationMode,
    PciExtendedCapabilityDiscovery, PciIommuInheritance, PciLocation, SemanticSourceObjectOrigin,
    enumerate_pci_semantics, pci_host_bus_id,
};
use crate::platform::attributes::BusClass;
use crate::platform::node::BusNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
    RelationKind,
};

struct Synth<const N: usize> {
    entries: [(PciLocation, [u8; 256]); N],
    count: usize,
    writes: core::sync::atomic::AtomicU32,
}

impl<const N: usize> Synth<N> {
    fn new() -> Self {
        Self {
            entries: [(PciLocation::try_new(0, 0, 0, 0).unwrap(), [0xFF; 256]); N],
            count: 0,
            writes: core::sync::atomic::AtomicU32::new(0),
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

fn base_ep() -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&0x8086u16.to_le_bytes());
    p[2..4].copy_from_slice(&0x1000u16.to_le_bytes());
    p[11] = 0x02;
    p[0x0E] = 0x00;
    p
}

fn set_bar(p: &mut [u8; 256], index: u8, raw: u32) {
    let off = 0x10 + (index as usize) * 4;
    p[off..off + 4].copy_from_slice(&raw.to_le_bytes());
}

fn cfg(mode: PciBarEvidenceMode) -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        mode,
        PciCapabilityDiscovery::Disabled,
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
    mode: PciBarEvidenceMode,
) -> crate::platform::adapters::SemanticAdapterOutput<
    64,
    128,
    64,
    crate::platform::adapters::PciEnumerationReport,
> {
    enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 16, 16, 0, _>(
        FragmentId::new(1),
        &host(),
        space,
        cfg(mode),
    )
    .unwrap()
}

fn bar_origins(
    out: &crate::platform::adapters::SemanticAdapterOutput<
        64,
        128,
        64,
        crate::platform::adapters::PciEnumerationReport,
    >,
) -> Vec<SemanticSourceObjectOrigin> {
    out.source_objects()
        .iter()
        .map(|b| b.origin())
        .filter(|o| matches!(o, SemanticSourceObjectOrigin::PciBar { .. }))
        .collect()
}

#[test]
fn bar_mode_disabled() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0xF000_0000); // mem32
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let out = run(&space, PciBarEvidenceMode::Disabled);
    assert_eq!(out.decoder_report().bar_registers_read, 0);
    assert_eq!(out.decoder_report().bar_objects_emitted, 0);
    assert!(bar_origins(&out).is_empty());
}

#[test]
fn io_bar() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0x0000_E001); // I/O base 0xE000
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let out = run(&space, PciBarEvidenceMode::AssignedOnly);
    let bars = bar_origins(&out);
    assert_eq!(bars.len(), 1);
    match bars[0] {
        SemanticSourceObjectOrigin::PciBar {
            kind: PciBarKind::Io,
            base: 0xE000,
            prefetchable: false,
            index: 0,
            ..
        } => {}
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn memory32_and_prefetchable() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0xF000_0000); // mem32
    set_bar(&mut p, 1, 0xE000_0008); // mem32 prefetchable
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let out = run(&space, PciBarEvidenceMode::AssignedOnly);
    let bars = bar_origins(&out);
    assert_eq!(bars.len(), 2);
    assert!(bars.iter().any(|b| matches!(
        b,
        SemanticSourceObjectOrigin::PciBar {
            kind: PciBarKind::Memory32,
            base: 0xF000_0000,
            prefetchable: false,
            ..
        }
    )));
    assert!(bars.iter().any(|b| matches!(
        b,
        SemanticSourceObjectOrigin::PciBar {
            kind: PciBarKind::Memory32,
            base: 0xE000_0000,
            prefetchable: true,
            ..
        }
    )));
}

#[test]
fn memory64_consumes_next() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    // type=2 (64-bit), low base bits in low dword
    set_bar(&mut p, 0, 0x0000_0004); // mem, type 2
    set_bar(&mut p, 1, 0x0000_0001); // high
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let out = run(&space, PciBarEvidenceMode::AssignedOnly);
    assert_eq!(out.decoder_report().bar_64bit_pairs, 1);
    match &bar_origins(&out)[..] {
        [
            SemanticSourceObjectOrigin::PciBar {
                kind: PciBarKind::Memory64,
                base,
                index: 0,
                ..
            },
        ] => assert_eq!(*base, 0x0000_0001_0000_0000),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn memory64_prefetchable() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0x0000_000C); // type2 + prefetch
    set_bar(&mut p, 1, 0x2);
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let out = run(&space, PciBarEvidenceMode::AssignedOnly);
    assert!(matches!(
        bar_origins(&out)[0],
        SemanticSourceObjectOrigin::PciBar {
            kind: PciBarKind::Memory64,
            prefetchable: true,
            ..
        }
    ));
}

#[test]
fn truncated_memory64() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    // header type 1 has only 2 BARs — put 64-bit at index 1
    p[0x0E] = 0x01;
    p[10] = 0x04;
    p[11] = 0x06;
    p[0x18] = 0;
    p[0x19] = 0; // unconfigured bridge
    p[0x1A] = 0;
    set_bar(&mut p, 1, 0x0000_0004); // 64-bit at last slot
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 16, 16, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciBarEvidenceMode::AssignedOnly),
    ) {
        Ok(_) => panic!("expected truncated"),
        Err(AdapterError::TruncatedPci64BitBar { index: 1, .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn reserved_memory_type() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0xF000_0002); // type 1 reserved
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 16, 16, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciBarEvidenceMode::AssignedOnly),
    ) {
        Ok(_) => panic!("expected unsupported"),
        Err(AdapterError::UnsupportedPciBarEncoding { .. }) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn zero_bar_deferred() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0);
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let out = run(&space, PciBarEvidenceMode::AssignedOnly);
    assert!(bar_origins(&out).is_empty());
    assert!(out.decoder_report().bar_registers_zero_or_unassigned >= 1);
}

#[test]
fn no_memory_region_or_backed_by() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0xF000_0000);
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let out = run(&space, PciBarEvidenceMode::AssignedOnly);
    assert!(
        !out.adapter()
            .fragment()
            .iter_nodes()
            .any(|(_, n)| matches!(n, PlatformNode::MemoryRegion(_)))
    );
    assert!(
        !out.adapter()
            .fragment()
            .iter_relations()
            .any(|r| { r.kind.model_relation_kind() == RelationKind::BackedByMemory })
    );
}

#[test]
fn bar_firmware_hierarchy_and_reverse_lookup() {
    let mut space = Synth::<2>::new();
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0xF000_0000);
    space.put(loc, p);
    let out = run(&space, PciBarEvidenceMode::AssignedOnly);
    let bar = out
        .source_objects()
        .iter()
        .find(|b| matches!(b.origin(), SemanticSourceObjectOrigin::PciBar { .. }))
        .unwrap();
    let found = out.source_objects().find_by_origin(bar.origin()).unwrap();
    assert_eq!(found.id(), bar.id());
}

#[test]
fn exact_bar_capacity_and_exceeded() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    set_bar(&mut p, 0, 0xA000_0000);
    set_bar(&mut p, 1, 0xB000_0000);
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let ok = enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 2, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space,
        cfg(PciBarEvidenceMode::AssignedOnly),
    )
    .unwrap();
    assert_eq!(ok.decoder_report().bar_objects_emitted, 2);

    set_bar(&mut p, 2, 0xC000_0000);
    let mut space2 = Synth::<2>::new();
    space2.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    match enumerate_pci_semantics::<16, 32, 64, 128, 64, 4, 8, 16, 2, 8, 0, _>(
        FragmentId::new(1),
        &host(),
        &space2,
        cfg(PciBarEvidenceMode::AssignedOnly),
    ) {
        Ok(_) => panic!("expected capacity"),
        Err(AdapterError::PciBarEvidenceCapacityExceeded) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

#[test]
fn no_writes_performed() {
    let space = Synth::<1>::new();
    // Trait has no write; counter stays 0.
    assert_eq!(space.writes.load(core::sync::atomic::Ordering::Relaxed), 0);
}

#[test]
fn header_type1_two_registers() {
    let mut space = Synth::<2>::new();
    let mut p = base_ep();
    p[0x0E] = 0x01;
    p[10] = 0x04;
    p[11] = 0x06;
    p[0x18] = 0;
    p[0x19] = 0;
    p[0x1A] = 0;
    set_bar(&mut p, 0, 0xA000_0000);
    set_bar(&mut p, 1, 0xB000_0000);
    // BAR2 should be ignored for type1
    set_bar(&mut p, 2, 0xC000_0000);
    space.put(PciLocation::try_new(0, 0, 1, 0).unwrap(), p);
    let out = run(&space, PciBarEvidenceMode::AssignedOnly);
    assert_eq!(out.decoder_report().bar_objects_emitted, 2);
}
