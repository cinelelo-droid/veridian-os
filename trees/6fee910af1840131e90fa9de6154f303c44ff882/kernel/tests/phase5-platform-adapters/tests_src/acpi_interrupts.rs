#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::useless_vec)]
#![allow(clippy::collapsible_if)]
//! ACPI interrupt-domain semantic decoding tests (P2-R5).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, AdapterRelationKind,
    FragmentId, INTERRUPT_DOMAIN_ARM_GIC_GLOBAL, INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
    INTERRUPT_DOMAIN_RISCV_LOCAL_BASE, INTERRUPT_DOMAIN_X86_IOAPIC_BASE,
    INTERRUPT_DOMAIN_X86_LOCAL_BASE, InterruptTimerMode, IommuSemanticAuthorityMap, PciDmaMode,
    Result, decode_acpi_semantics, discover_acpi_tables,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::{ArchitectureClass, InterruptDomainClass};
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

fn ioapic(id: u8, address: u32, gsi_base: u32) -> Vec<u8> {
    let mut e = vec![0u8; 12];
    e[0] = 1;
    e[1] = 12;
    e[2] = id;
    e[4..8].copy_from_slice(&address.to_le_bytes());
    e[8..12].copy_from_slice(&gsi_base.to_le_bytes());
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

fn gicd(gic_id: u32, base: u64, version: u8) -> Vec<u8> {
    let mut e = vec![0u8; 24];
    e[0] = 0x0C;
    e[1] = 24;
    e[4..8].copy_from_slice(&gic_id.to_le_bytes());
    e[8..16].copy_from_slice(&base.to_le_bytes());
    e[20] = version;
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

fn decode_tables(
    madt_body: &[u8],
    arch: ArchitectureClass,
    boot: u64,
    mode: InterruptTimerMode,
    max_domains: usize,
) -> Result<
    crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::AcpiSemanticReport,
    >,
> {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", madt_body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x20, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(arch, boot, mode, PciDmaMode::Disabled).unwrap();
    match max_domains {
        16 => decode_acpi_semantics::<8, 128, 256, 128, 16, 16, 16, 16, 16, 16>(
            FragmentId::new(1),
            &catalogue,
            config,
            &empty_iommu_authority(),
        ),
        1 => decode_acpi_semantics::<8, 128, 256, 128, 16, 1, 16, 16, 16, 16>(
            FragmentId::new(1),
            &catalogue,
            config,
            &empty_iommu_authority(),
        ),
        0 => decode_acpi_semantics::<8, 128, 256, 128, 16, 0, 16, 16, 16, 16>(
            FragmentId::new(1),
            &catalogue,
            config,
            &empty_iommu_authority(),
        ),
        _ => decode_acpi_semantics::<8, 128, 256, 128, 16, 16, 16, 16, 16, 16>(
            FragmentId::new(1),
            &catalogue,
            config,
            &empty_iommu_authority(),
        ),
    }
}

fn count_domains(
    out: &crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::AcpiSemanticReport,
    >,
) -> (u32, u32, u32) {
    let mut local = 0u32;
    let mut global = 0u32;
    let mut total = 0u32;
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::InterruptDomain(d) = n {
            total += 1;
            match d.class {
                InterruptDomainClass::Local => local += 1,
                InterruptDomainClass::Global => global += 1,
                _ => {}
            }
        }
    }
    (total, local, global)
}

fn count_served_by(
    out: &crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::AcpiSemanticReport,
    >,
) -> usize {
    out.adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::ServedByInterruptDomain)
        .count()
}

#[test]
fn x86_local_domains_and_served_by() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(local_apic(1, 1, 1));
    let out = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .unwrap();
    let (total, local, global) = count_domains(&out);
    assert_eq!(total, 2);
    assert_eq!(local, 2);
    assert_eq!(global, 0);
    assert_eq!(out.decoder_report().local_interrupt_domains, 2);
    assert_eq!(count_served_by(&out), 2);

    let mut ids = Vec::new();
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::InterruptDomain(d) = n {
            ids.push(d.domain_id);
            assert_eq!(d.class, InterruptDomainClass::Local);
            assert!(d.supports_edge && d.supports_level);
        }
    }
    ids.sort();
    assert_eq!(
        ids,
        vec![
            INTERRUPT_DOMAIN_X86_LOCAL_BASE,
            INTERRUPT_DOMAIN_X86_LOCAL_BASE + 1
        ]
    );
}

#[test]
fn x86_ioapic_simple_and_ordered() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    // Out of order: higher GSI first
    body.extend(ioapic(2, 0xFEC1_0000, 24));
    body.extend(ioapic(1, 0xFEC0_0000, 0));
    let out = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .unwrap();
    assert_eq!(out.decoder_report().ioapic_structures, 2);
    assert_eq!(out.decoder_report().global_interrupt_domains, 2);
    assert_eq!(out.decoder_report().local_interrupt_domains, 1);

    let mut globals = Vec::new();
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::InterruptDomain(d) = n {
            if d.class == InterruptDomainClass::Global {
                globals.push(d.domain_id);
            }
        }
    }
    // Emission order: locals first, then globals by GSI base / id / address.
    assert_eq!(
        globals,
        vec![
            INTERRUPT_DOMAIN_X86_IOAPIC_BASE + 1,
            INTERRUPT_DOMAIN_X86_IOAPIC_BASE + 2
        ]
    );

    // No CPU→IOAPIC ServedBy (only local).
    assert_eq!(count_served_by(&out), 1);
}

#[test]
fn duplicate_ioapic_id_and_address() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(ioapic(1, 0xFEC0_0000, 0));
    body.extend(ioapic(1, 0xFEC1_0000, 24));
    let err = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::DuplicateAcpiIoApicId { id: 1 }));

    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(ioapic(1, 0xFEC0_0000, 0));
    body.extend(ioapic(2, 0xFEC0_0000, 24));
    let err = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::DuplicateAcpiIoApicAddress {
            address: 0xFEC0_0000
        }
    ));
}

#[test]
fn ioapic_architecture_mismatch() {
    let mut body = madt_header();
    body.extend(gicc(0, 1, 0));
    body.extend(gicd(0, 0x800_0000, 3));
    body.extend(ioapic(1, 0xFEC0_0000, 0));
    let err = decode_tables(
        &body,
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::AcpiInterruptArchitectureMismatch {
            structure_type: 1,
            ..
        }
    ));
}

#[test]
fn aarch64_local_and_gicd_global() {
    let mut body = madt_header();
    body.extend(gicc(0, 1, 0x8000_0000));
    body.extend(gicc(1, 1, 0x8000_0001));
    body.extend(gicd(0, 0x800_0000, 3));
    let out = decode_tables(
        &body,
        ArchitectureClass::Aarch64,
        0x8000_0000,
        InterruptTimerMode::Foundational,
        16,
    )
    .unwrap();
    let (total, local, global) = count_domains(&out);
    assert_eq!(local, 2);
    assert_eq!(global, 1);
    assert_eq!(total, 3);
    assert_eq!(out.decoder_report().gicd_structures, 1);

    let mut saw_global = false;
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::InterruptDomain(d) = n {
            if d.class == InterruptDomainClass::Global {
                assert_eq!(d.domain_id, INTERRUPT_DOMAIN_ARM_GIC_GLOBAL);
                assert!(d.supports_edge && d.supports_level);
                assert!(d.supports_active_high);
                assert!(!d.supports_active_low);
                assert!(!d.msi_capable);
                saw_global = true;
            } else {
                assert!(d.domain_id >= INTERRUPT_DOMAIN_ARM_LOCAL_BASE);
            }
        }
    }
    assert!(saw_global);
    assert_eq!(count_served_by(&out), 2);
}

#[test]
fn missing_and_duplicate_gicd() {
    let mut body = madt_header();
    body.extend(gicc(0, 1, 0));
    let err = decode_tables(
        &body,
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::MissingAcpiGicDistributor));

    let mut body = madt_header();
    body.extend(gicc(0, 1, 0));
    body.extend(gicd(0, 0x800_0000, 3));
    body.extend(gicd(1, 0x900_0000, 3));
    let err = decode_tables(
        &body,
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::DuplicateAcpiGicDistributor));
}

#[test]
fn gicd_architecture_mismatch() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(gicd(0, 0x800_0000, 3));
    let err = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::AcpiInterruptArchitectureMismatch {
            structure_type: 0x0C,
            ..
        }
    ));
}

#[test]
fn riscv_local_domains_only() {
    let mut body = madt_header();
    body.extend(rintc(1, 0x10, 1));
    body.extend(rintc(1, 0x11, 2));
    let out = decode_tables(
        &body,
        ArchitectureClass::RiscV64,
        0x10,
        InterruptTimerMode::Foundational,
        16,
    )
    .unwrap();
    let (total, local, global) = count_domains(&out);
    assert_eq!(total, 2);
    assert_eq!(local, 2);
    assert_eq!(global, 0);
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::InterruptDomain(d) = n {
            assert!(d.domain_id >= INTERRUPT_DOMAIN_RISCV_LOCAL_BASE);
            assert!(!d.supports_edge);
            assert!(d.supports_level);
            assert!(d.supports_active_high);
            assert!(!d.supports_active_low);
        }
    }
}

#[test]
fn disabled_mode_no_domains() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(ioapic(1, 0xFEC0_0000, 0));
    let out = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        16,
    )
    .unwrap();
    let (total, _, _) = count_domains(&out);
    assert_eq!(total, 0);
    assert_eq!(out.decoder_report().interrupt_domains_emitted, 0);
    assert_eq!(count_served_by(&out), 0);
    assert_eq!(out.decoder_report().cpus_emitted, 1);
}

#[test]
fn domain_candidate_capacity_atomic() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(local_apic(1, 1, 1));
    let err = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        1,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InterruptDomainCandidateCapacityExceeded
    ));
}

#[test]
fn skipped_cpu_has_no_local_domain() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1)); // boot
    body.extend(local_apic(1, 1, 0)); // both flags clear → skipped
    let out = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .unwrap();
    assert_eq!(out.decoder_report().cpus_emitted, 1);
    assert_eq!(out.decoder_report().local_interrupt_domains, 1);
}

#[test]
fn evidence_described_by_firmware_present() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(ioapic(1, 0xFEC0_0000, 0));
    let out = decode_tables(
        &body,
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        16,
    )
    .unwrap();
    let described = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::DescribedByFirmware)
        .count();
    assert!(described >= 2); // cpu + domain(s)
}
