#![allow(clippy::err_expect)]
//! ACPI MCFG PCI host decoding tests (P2-R6).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, FragmentId,
    InterruptTimerMode, IommuSemanticAuthorityMap, PciDmaMode, Result, decode_acpi_semantics,
    discover_acpi_tables,
};
use crate::platform::attributes::{ArchitectureClass, BusClass};
use crate::platform::{FirmwareSource, PlatformNode};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}

fn fix_table_checksum(buf: &mut [u8]) {
    if buf.len() < 36 {
        return;
    }
    buf[9] = 0;
    let mut sum: u8 = 0;
    for &b in buf.iter() {
        sum = sum.wrapping_add(b);
    }
    buf[9] = sum.wrapping_neg();
}

fn make_table(sig: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let length = 36 + body.len();
    let mut buf = vec![0u8; length];
    buf[0..4].copy_from_slice(sig);
    buf[4..8].copy_from_slice(&(length as u32).to_le_bytes());
    buf[8] = 1;
    buf[10..16].copy_from_slice(b"OEMID!");
    buf[16..24].copy_from_slice(b"OEMTABLE");
    buf[24..28].copy_from_slice(&1u32.to_le_bytes());
    buf[28..32].copy_from_slice(b"CRTR");
    buf[32..36].copy_from_slice(&1u32.to_le_bytes());
    buf[36..].copy_from_slice(body);
    fix_table_checksum(&mut buf);
    buf
}

fn make_rsdp_v0(rsdt: u32) -> [u8; 20] {
    let mut buf = [0u8; 20];
    buf[0..8].copy_from_slice(b"RSD PTR ");
    buf[9..15].copy_from_slice(b"OEMID1");
    buf[15] = 0;
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
    buf[8] = 0;
    let mut sum: u8 = 0;
    for &b in &buf[0..20] {
        sum = sum.wrapping_add(b);
    }
    buf[8] = sum.wrapping_neg();
    buf
}

struct Region<'a> {
    base: u64,
    bytes: &'a [u8],
}

struct Space<'a, const N: usize> {
    regions: [Region<'a>; N],
}

impl<'a, const N: usize> AcpiAddressSpace for Space<'a, N> {
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
        let end = physical_address
            .checked_add(length)
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        for region in &self.regions {
            let region_end = region
                .base
                .checked_add(region.bytes.len() as u64)
                .ok_or(AdapterError::PhysicalAddressOverflow)?;
            if physical_address >= region.base && end <= region_end {
                let start = (physical_address - region.base) as usize;
                return Ok(&region.bytes[start..start + length as usize]);
            }
        }
        Err(AdapterError::UnmappedPhysicalRange {
            address: physical_address,
            length,
        })
    }
}

fn madt_local_apic() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut e = vec![0u8; 8];
    e[0] = 0;
    e[1] = 8;
    e[2] = 0;
    e[3] = 0;
    e[4..8].copy_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&e);
    body
}

fn mcfg_alloc(base: u64, segment: u16, start: u8, end: u8) -> [u8; 16] {
    let mut a = [0u8; 16];
    a[0..8].copy_from_slice(&base.to_le_bytes());
    a[8..10].copy_from_slice(&segment.to_le_bytes());
    a[10] = start;
    a[11] = end;
    a
}

fn mcfg_body(allocs: &[[u8; 16]]) -> Vec<u8> {
    let mut b = vec![0u8; 8]; // reserved
    for a in allocs {
        b.extend_from_slice(a);
    }
    b
}

fn decode_with_mcfg(
    mcfg_body: Option<&[u8]>,
    mode: PciDmaMode,
    max_hosts: usize,
) -> core::result::Result<
    crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::AcpiSemanticReport,
    >,
    AdapterError,
> {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_local_apic());
    let mcfg = mcfg_body.map(|b| make_table(b"MCFG", b));

    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    if mcfg.is_some() {
        rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
    }
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);

    // Build space with optional mcfg — use max 4 regions
    let mcfg_bytes = mcfg.unwrap_or_default();
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: &rsdt,
            },
            Region {
                base: 0x2000,
                bytes: &facp,
            },
            Region {
                base: 0x3000,
                bytes: &madt,
            },
            Region {
                base: 0x4000,
                bytes: if mcfg_body.is_some() {
                    &mcfg_bytes
                } else {
                    &[]
                },
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space)?;
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        mode,
    )
    .unwrap();
    let auth = empty_iommu_authority();
    match max_hosts {
        0 => decode_acpi_semantics::<8, 128, 256, 128, 16, 16, 16, 0, 16, 16>(
            FragmentId::new(1),
            &catalogue,
            config,
            &auth,
        ),
        1 => decode_acpi_semantics::<8, 128, 256, 128, 16, 16, 16, 1, 16, 16>(
            FragmentId::new(1),
            &catalogue,
            config,
            &auth,
        ),
        _ => decode_acpi_semantics::<8, 128, 256, 128, 16, 16, 16, 16, 16, 16>(
            FragmentId::new(1),
            &catalogue,
            config,
            &auth,
        ),
    }
}

fn count_buses(
    out: &crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::AcpiSemanticReport,
    >,
) -> usize {
    out.adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Bus(_)))
        .count()
}

#[test]
fn no_mcfg_allowed() {
    let out = decode_with_mcfg(None, PciDmaMode::Foundational, 16).unwrap();
    assert_eq!(out.decoder_report().pci_hosts_emitted, 0);
    assert_eq!(count_buses(&out), 0);
}

#[test]
fn disabled_mode_ignores_mcfg() {
    let body = mcfg_body(&[mcfg_alloc(0xE000_0000, 0, 0, 255)]);
    let out = decode_with_mcfg(Some(&body), PciDmaMode::Disabled, 16).unwrap();
    assert_eq!(out.decoder_report().pci_hosts_emitted, 0);
    assert_eq!(out.decoder_report().mcfg_allocations, 0);
    assert_eq!(count_buses(&out), 0);
}

#[test]
fn one_allocation() {
    let body = mcfg_body(&[mcfg_alloc(0xE000_0000, 0, 0, 255)]);
    let out = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16).unwrap();
    assert_eq!(out.decoder_report().mcfg_allocations, 1);
    assert_eq!(out.decoder_report().pci_hosts_emitted, 1);
    assert_eq!(count_buses(&out), 1);
    let bus = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Bus(b) => Some(b),
            _ => None,
        })
        .unwrap();
    assert_eq!(bus.class, BusClass::Pci);
    assert_eq!(bus.addressing_domain, 0);
    assert!(!bus.hotplug_capable);
    assert!(bus.dma_capable);
}

#[test]
fn multiple_segments() {
    let body = mcfg_body(&[
        mcfg_alloc(0xE000_0000, 0, 0, 127),
        mcfg_alloc(0xF000_0000, 1, 0, 127),
    ]);
    let out = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16).unwrap();
    assert_eq!(out.decoder_report().pci_hosts_emitted, 2);
}

#[test]
fn address_above_4gib() {
    let body = mcfg_body(&[mcfg_alloc(0x1_0000_0000, 0, 0, 0)]);
    let out = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16).unwrap();
    assert_eq!(out.decoder_report().pci_hosts_emitted, 1);
}

#[test]
fn base_zero_rejected() {
    let body = mcfg_body(&[mcfg_alloc(0, 0, 0, 0)]);
    let err = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiMcfgAllocation { ordinal: 0 }
    ));
}

#[test]
fn base_misaligned_rejected() {
    let body = mcfg_body(&[mcfg_alloc(0xE000_1000, 0, 0, 0)]);
    let err = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiMcfgAllocation { .. }
    ));
}

#[test]
fn start_gt_end_rejected() {
    let body = mcfg_body(&[mcfg_alloc(0xE000_0000, 0, 5, 4)]);
    let err = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidPciBusRange { .. }));
}

#[test]
fn overlapping_bus_ranges_rejected() {
    let body = mcfg_body(&[
        mcfg_alloc(0xE000_0000, 0, 0, 10),
        mcfg_alloc(0xF000_0000, 0, 5, 20),
    ]);
    let err = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::OverlappingPciBusRanges { segment: 0 }
    ));
}

#[test]
fn capacity_exceeded() {
    let body = mcfg_body(&[
        mcfg_alloc(0xE000_0000, 0, 0, 0),
        mcfg_alloc(0xE010_0000, 0, 1, 1),
    ]);
    let err = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 1)
        .map(|_| ())
        .unwrap_err();
    assert_eq!(err, AdapterError::PciHostCandidateCapacityExceeded);
}

#[test]
fn no_device_nodes() {
    let body = mcfg_body(&[mcfg_alloc(0xE000_0000, 0, 0, 255)]);
    let out = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16).unwrap();
    let devices = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .count();
    assert_eq!(devices, 0);
}

#[test]
fn described_by_firmware_present() {
    let body = mcfg_body(&[mcfg_alloc(0xE000_0000, 0, 0, 0)]);
    let out = decode_with_mcfg(Some(&body), PciDmaMode::Foundational, 16).unwrap();
    let rels = out.adapter().fragment().relation_count();
    assert!(rels > 0);
}
