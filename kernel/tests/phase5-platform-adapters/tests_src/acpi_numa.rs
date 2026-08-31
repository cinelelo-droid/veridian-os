#![allow(clippy::err_expect)]
//! ACPI SRAT NUMA affinity semantic tests (P2-R4).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, AdapterRelationKind,
    FragmentId, InterruptTimerMode, IommuSemanticAuthorityMap, PciDmaMode, Result,
    decode_acpi_semantics, discover_acpi_tables,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::{ArchitectureClass, EnabledState};
use crate::platform::{FirmwareSource, PlatformNode};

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

fn madt_header() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b
}

fn local_apic(uid: u8, apic_id: u8, flags: u32) -> Vec<u8> {
    let mut e = vec![0u8; 8];
    e[0] = 0;
    e[1] = 8;
    e[2] = uid;
    e[3] = apic_id;
    e[4..8].copy_from_slice(&flags.to_le_bytes());
    e
}

fn x2apic(x2id: u32, flags: u32, uid: u32) -> Vec<u8> {
    let mut e = vec![0u8; 16];
    e[0] = 9;
    e[1] = 16;
    e[4..8].copy_from_slice(&x2id.to_le_bytes());
    e[8..12].copy_from_slice(&flags.to_le_bytes());
    e[12..16].copy_from_slice(&uid.to_le_bytes());
    e
}

fn gicc(uid: u32, flags: u32, mpidr: u64) -> Vec<u8> {
    let mut e = vec![0u8; 76];
    e[0] = 0x0B;
    e[1] = 76;
    e[8..12].copy_from_slice(&uid.to_le_bytes());
    e[12..16].copy_from_slice(&flags.to_le_bytes());
    e[68..76].copy_from_slice(&mpidr.to_le_bytes());
    e
}

fn rintc(flags: u32, hart: u64, uid: u32) -> Vec<u8> {
    let mut e = vec![0u8; 36];
    e[0] = 0x18;
    e[1] = 36;
    e[4..8].copy_from_slice(&flags.to_le_bytes());
    e[8..16].copy_from_slice(&hart.to_le_bytes());
    e[16..20].copy_from_slice(&uid.to_le_bytes());
    e
}

fn srat_header() -> Vec<u8> {
    vec![0u8; 12]
}

/// Local APIC/SAPIC Affinity (type 0, length 16).
fn srat_local_apic(domain: u32, apic_id: u8, flags: u32) -> Vec<u8> {
    let mut e = vec![0u8; 16];
    e[0] = 0;
    e[1] = 16;
    e[2] = (domain & 0xFF) as u8;
    e[3] = apic_id;
    e[4..8].copy_from_slice(&flags.to_le_bytes());
    // high 24 bits of proximity domain in bytes 9..11
    let hi = domain >> 8;
    e[9] = (hi & 0xFF) as u8;
    e[10] = ((hi >> 8) & 0xFF) as u8;
    e[11] = ((hi >> 16) & 0xFF) as u8;
    e
}

fn srat_x2apic(domain: u32, x2id: u32, flags: u32) -> Vec<u8> {
    let mut e = vec![0u8; 24];
    e[0] = 2;
    e[1] = 24;
    e[4..8].copy_from_slice(&domain.to_le_bytes());
    e[8..12].copy_from_slice(&x2id.to_le_bytes());
    e[12..16].copy_from_slice(&flags.to_le_bytes());
    e
}

fn srat_gicc(domain: u32, uid: u32, flags: u32) -> Vec<u8> {
    let mut e = vec![0u8; 18];
    e[0] = 3;
    e[1] = 18;
    e[2..6].copy_from_slice(&domain.to_le_bytes());
    e[6..10].copy_from_slice(&uid.to_le_bytes());
    e[10..14].copy_from_slice(&flags.to_le_bytes());
    e
}

fn srat_rintc(domain: u32, uid: u32, flags: u32) -> Vec<u8> {
    let mut e = vec![0u8; 20];
    e[0] = 7;
    e[1] = 20;
    e[4..8].copy_from_slice(&domain.to_le_bytes());
    e[8..12].copy_from_slice(&uid.to_le_bytes());
    e[12..16].copy_from_slice(&flags.to_le_bytes());
    e
}

fn srat_memory(domain: u32, base: u64, length: u64, flags: u32) -> Vec<u8> {
    let mut e = vec![0u8; 40];
    e[0] = 1;
    e[1] = 40;
    e[2..6].copy_from_slice(&domain.to_le_bytes());
    e[8..12].copy_from_slice(&(base as u32).to_le_bytes());
    e[12..16].copy_from_slice(&((base >> 32) as u32).to_le_bytes());
    e[16..20].copy_from_slice(&(length as u32).to_le_bytes());
    e[20..24].copy_from_slice(&((length >> 32) as u32).to_le_bytes());
    e[28..32].copy_from_slice(&flags.to_le_bytes());
    e
}

fn decode_with(
    madt_body: &[u8],
    srat_body: Option<&[u8]>,
    arch: ArchitectureClass,
    boot: u64,
) -> core::result::Result<
    crate::platform::adapters::SemanticAdapterOutput<
        64,
        128,
        64,
        crate::platform::adapters::AcpiSemanticReport,
    >,
    AdapterError,
> {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", madt_body);
    let srat = srat_body.map(|b| make_table(b"SRAT", b));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    if srat.is_some() {
        rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
    }
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
    // Build regions dynamically via fixed max slots.
    if let Some(ref s) = srat {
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
                    bytes: s,
                },
            ],
        };
        let input = AdapterInput::new(FirmwareSource::Acpi, 2, 0x22, &rsdp);
        let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
        let config = AcpiSemanticConfig::try_new(
            arch,
            boot,
            InterruptTimerMode::Disabled,
            PciDmaMode::Disabled,
        )
        .unwrap();
        decode_acpi_semantics::<8, 64, 128, 64, 16, 16, 16, 16, 16, 16>(
            FragmentId::new(10),
            &catalogue,
            config,
            &empty_iommu_authority(),
        )
    } else {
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
            ],
        };
        let input = AdapterInput::new(FirmwareSource::Acpi, 2, 0x22, &rsdp);
        let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
        let config = AcpiSemanticConfig::try_new(
            arch,
            boot,
            InterruptTimerMode::Disabled,
            PciDmaMode::Disabled,
        )
        .unwrap();
        decode_acpi_semantics::<8, 64, 128, 64, 16, 16, 16, 16, 16, 16>(
            FragmentId::new(10),
            &catalogue,
            config,
            &empty_iommu_authority(),
        )
    }
}

#[test]
fn local_apic_affinity() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    madt.extend(local_apic(1, 1, 1));
    let mut srat = srat_header();
    srat.extend(srat_local_apic(0, 0, 1));
    srat.extend(srat_local_apic(0, 1, 1));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0).unwrap();
    assert_eq!(out.decoder_report().numa_domains_emitted, 1);
    assert_eq!(out.decoder_report().cpu_affinities_applied, 2);
    let frag = out.adapter().fragment();
    let numa_count = frag
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Numa(_)))
        .count();
    assert_eq!(numa_count, 1);
    let numa_parents = frag
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::NumaParent)
        .count();
    assert_eq!(numa_parents, 2);
}

#[test]
fn x2apic_affinity() {
    let mut madt = madt_header();
    madt.extend(x2apic(10, 1, 1));
    let mut srat = srat_header();
    srat.extend(srat_x2apic(3, 10, 1));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 10).unwrap();
    assert_eq!(out.decoder_report().numa_domains_emitted, 1);
    let domain = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Numa(n) => Some(n.domain_id),
            _ => None,
        })
        .unwrap();
    assert_eq!(domain, 3);
}

#[test]
fn gicc_affinity() {
    let mut madt = madt_header();
    madt.extend(gicc(5, 1, 0x100));
    let mut srat = srat_header();
    srat.extend(srat_gicc(1, 5, 1));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::Aarch64, 0x100).unwrap();
    assert_eq!(out.decoder_report().cpu_affinities_applied, 1);
}

#[test]
fn rintc_affinity() {
    let mut madt = madt_header();
    madt.extend(rintc(1, 0x7, 9));
    let mut srat = srat_header();
    srat.extend(srat_rintc(2, 9, 1));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::RiscV64, 0x7).unwrap();
    assert_eq!(out.decoder_report().cpu_affinities_applied, 1);
    let domain = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Numa(n) => Some(n.domain_id),
            _ => None,
        })
        .unwrap();
    assert_eq!(domain, 2);
}

#[test]
fn proximity_domain_above_255() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    let mut srat = srat_header();
    srat.extend(srat_local_apic(0x12345, 0, 1));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0).unwrap();
    let domain = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Numa(n) => Some(n.domain_id),
            _ => None,
        })
        .unwrap();
    assert_eq!(domain, 0x12345);
}

#[test]
fn domain_reuse() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    madt.extend(local_apic(1, 1, 1));
    let mut srat = srat_header();
    srat.extend(srat_local_apic(7, 0, 1));
    srat.extend(srat_local_apic(7, 1, 1));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0).unwrap();
    assert_eq!(out.decoder_report().numa_domains_emitted, 1);
}

#[test]
fn multiple_domains() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    madt.extend(local_apic(1, 1, 1));
    let mut srat = srat_header();
    srat.extend(srat_local_apic(0, 0, 1));
    srat.extend(srat_local_apic(1, 1, 1));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0).unwrap();
    assert_eq!(out.decoder_report().numa_domains_emitted, 2);
}

#[test]
fn cpu_two_domains_rejected() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    let mut srat = srat_header();
    srat.extend(srat_local_apic(0, 0, 1));
    srat.extend(srat_local_apic(1, 0, 1)); // same CPU, different domain
    let err = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0)
        .err()
        .expect("error");
    assert_eq!(err, AdapterError::MultipleFragmentParents);
}

#[test]
fn enabled_affinity_missing_target() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    let mut srat = srat_header();
    srat.extend(srat_local_apic(0, 9, 1)); // apic 9 not in MADT
    let err = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0)
        .err()
        .expect("error");
    assert_eq!(
        err,
        AdapterError::UnresolvedAcpiCpuAffinity {
            structure_type: 0,
            identifier: 9,
        }
    );
}

#[test]
fn disabled_affinity_missing_target_ok() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    let mut srat = srat_header();
    srat.extend(srat_local_apic(0, 9, 0)); // disabled, missing target allowed
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0).unwrap();
    assert_eq!(out.decoder_report().disabled_cpu_affinities, 1);
    assert_eq!(out.decoder_report().cpu_affinities_applied, 0);
}

#[test]
fn memory_affinity_observed_not_emitted() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    let mut srat = srat_header();
    srat.extend(srat_memory(0, 0x1000, 0x2000, 1));
    srat.extend(srat_memory(0, 0x8000, 0x1000, 0));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0).unwrap();
    assert_eq!(out.decoder_report().enabled_memory_affinities, 1);
    assert_eq!(out.decoder_report().disabled_memory_affinities, 1);
    let mem = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::MemoryRegion(_)))
        .count();
    assert_eq!(mem, 0);
}

#[test]
fn unknown_srat_preserved() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    let mut srat = srat_header();
    srat.extend_from_slice(&[0x55, 4, 0, 0]); // unknown type 0x55 length 4
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0).unwrap();
    assert_eq!(out.decoder_report().unknown_srat_structures, 1);
}

#[test]
fn numa_provenance_and_described_by() {
    let mut madt = madt_header();
    madt.extend(local_apic(0, 0, 1));
    let mut srat = srat_header();
    srat.extend(srat_local_apic(4, 0, 1));
    let out = decode_with(&madt, Some(&srat), ArchitectureClass::X86_64, 0).unwrap();
    let numa = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Numa(n) => Some(*n),
            _ => None,
        })
        .unwrap();
    assert_eq!(numa.domain_id, 4);
    assert_eq!(numa.enabled, EnabledState::Enabled);
    assert_eq!(numa.provenance.source, FirmwareSource::Acpi);
    // reverse lookup works
    let id = crate::platform::adapters::SemanticSourceObjectId::invalid();
    let _ = id;
    let binding = out
        .source_objects()
        .iter()
        .find(|b| b.id().value() == numa.provenance.source_object)
        .expect("numa provenance in registry");
    assert!(!binding.id().is_invalid());

    let described = out
        .adapter()
        .fragment()
        .iter_relations()
        .any(|r| r.kind == AdapterRelationKind::DescribedByFirmware);
    assert!(described);
    let parent = out
        .adapter()
        .fragment()
        .iter_relations()
        .any(|r| r.kind == AdapterRelationKind::NumaParent);
    assert!(parent);
}

/// Defensive: ambiguous GICC UIDs are rejected during candidate validation,
/// before any SRAT affinity can silently select "the first" matching candidate.
#[test]
fn ambiguous_gicc_uid_never_reaches_srat_affinity_selection() {
    let mut madt = madt_header();
    madt.extend(gicc(7, 1, 0x100));
    madt.extend(gicc(7, 1, 0x200));
    let mut srat = srat_header();
    srat.extend(srat_gicc(0, 7, 1)); // would be ambiguous if candidates were emitted
    let err = decode_with(&madt, Some(&srat), ArchitectureClass::Aarch64, 0x100)
        .err()
        .expect("must fail before SRAT application");
    assert_eq!(
        err,
        AdapterError::DuplicateAcpiCpuAffinityLocator {
            structure_type: 0x0B,
            identifier: 7,
        }
    );
}

/// Defensive: ambiguous RINTC UIDs are rejected before SRAT affinity selection.
#[test]
fn ambiguous_rintc_uid_never_reaches_srat_affinity_selection() {
    let mut madt = madt_header();
    madt.extend(rintc(1, 100, 9));
    madt.extend(rintc(1, 200, 9));
    let mut srat = srat_header();
    srat.extend(srat_rintc(0, 9, 1));
    let err = decode_with(&madt, Some(&srat), ArchitectureClass::RiscV64, 100)
        .err()
        .expect("must fail before SRAT application");
    assert_eq!(
        err,
        AdapterError::DuplicateAcpiCpuAffinityLocator {
            structure_type: 0x18,
            identifier: 9,
        }
    );
}
