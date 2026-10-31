#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::useless_vec)]
//! ACPI GTDT / HPET timer semantic decoding tests (P2-R5).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, AdapterRelationKind,
    FragmentId, InterruptTimerMode, IommuSemanticAuthorityMap, PciDmaMode, Result,
    TIMER_ID_ARM_HYP_PHYSICAL, TIMER_ID_ARM_HYP_VIRTUAL, TIMER_ID_ARM_NONSECURE_PHYSICAL,
    TIMER_ID_ARM_SECURE_PHYSICAL, TIMER_ID_ARM_VIRTUAL, TIMER_ID_HPET_BASE, decode_acpi_semantics,
    discover_acpi_tables,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::ArchitectureClass;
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

/// Build a GTDT table body starting at byte 36 of the full table.
/// Full table offsets: Secure GSI@48 → body offset 12, etc.
fn gtdt_body(
    sec: (u32, u32),
    ns: (u32, u32),
    virt: (u32, u32),
    hyp: (u32, u32),
    hyp_virt: Option<(u32, u32)>,
    platform: &[(u8, u16, &[u8])],
) -> Vec<u8> {
    // Full table length target: 104 minimum with Virtual EL2, else 96.
    let base_len = if hyp_virt.is_some() { 104 } else { 96 };
    let mut full = vec![0u8; base_len];
    // Header filled by make_table — we only build the tail past 36.
    // Work on full-table coordinates then strip header later.
    full[48..52].copy_from_slice(&sec.0.to_le_bytes());
    full[52..56].copy_from_slice(&sec.1.to_le_bytes());
    full[56..60].copy_from_slice(&ns.0.to_le_bytes());
    full[60..64].copy_from_slice(&ns.1.to_le_bytes());
    full[64..68].copy_from_slice(&virt.0.to_le_bytes());
    full[68..72].copy_from_slice(&virt.1.to_le_bytes());
    full[72..76].copy_from_slice(&hyp.0.to_le_bytes());
    full[76..80].copy_from_slice(&hyp.1.to_le_bytes());

    let mut platform_bytes = Vec::new();
    for &(ty, len, extra) in platform {
        let mut e = vec![0u8; len as usize];
        e[0] = ty;
        e[1..3].copy_from_slice(&len.to_le_bytes());
        if extra.len() + 3 <= e.len() {
            e[3..3 + extra.len()].copy_from_slice(extra);
        }
        platform_bytes.extend_from_slice(&e);
    }
    let platform_offset = base_len as u32;
    let platform_count = platform.len() as u32;
    full[88..92].copy_from_slice(&platform_count.to_le_bytes());
    full[92..96].copy_from_slice(&platform_offset.to_le_bytes());
    if let Some((gsi, flags)) = hyp_virt {
        full[96..100].copy_from_slice(&gsi.to_le_bytes());
        full[100..104].copy_from_slice(&flags.to_le_bytes());
    }
    full.extend_from_slice(&platform_bytes);
    // Return body only (past 36-byte header).
    full[36..].to_vec()
}

fn hpet_body(sequence: u8, address: u64, space_id: u8) -> Vec<u8> {
    // Full table 56 bytes → body 20 bytes past header... actually fields at 36+.
    let mut full = vec![0u8; 56];
    full[36..40].copy_from_slice(&0x8086_A201u32.to_le_bytes()); // block id
    full[40] = space_id;
    full[41] = 64; // bit width
    full[42] = 0;
    full[43] = 0;
    full[44..52].copy_from_slice(&address.to_le_bytes());
    full[52] = sequence;
    full[53..55].copy_from_slice(&0u16.to_le_bytes());
    full[55] = 0;
    full[36..].to_vec()
}

fn decode_arm(
    madt_body: &[u8],
    gtdt_body: Option<&[u8]>,
    mode: InterruptTimerMode,
    max_timers: usize,
) -> Result<
    crate::platform::adapters::SemanticAdapterOutput<
        256,
        512,
        256,
        crate::platform::adapters::AcpiSemanticReport,
    >,
> {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", madt_body);
    let gtdt = gtdt_body.map(|b| make_table(b"GTDT", b));
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    if gtdt.is_some() {
        rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
    }
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
    let gtdt_store = gtdt.unwrap_or_default();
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
                bytes: &gtdt_store,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x30, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config =
        AcpiSemanticConfig::try_new(ArchitectureClass::Aarch64, 0, mode, PciDmaMode::Disabled)
            .unwrap();
    match max_timers {
        0 => decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 0, 16, 16, 16>(
            FragmentId::new(2),
            &catalogue,
            config,
            &empty_iommu_authority(),
        ),
        2 => decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 2, 16, 16, 16>(
            FragmentId::new(2),
            &catalogue,
            config,
            &empty_iommu_authority(),
        ),
        _ => decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 64, 16, 16, 16>(
            FragmentId::new(2),
            &catalogue,
            config,
            &empty_iommu_authority(),
        ),
    }
}

fn decode_x86(
    madt_body: &[u8],
    hpet_bodies: &[&[u8]],
    mode: InterruptTimerMode,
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
    let hpets: Vec<Vec<u8>> = hpet_bodies.iter().map(|b| make_table(b"HPET", b)).collect();
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    for i in 0..hpets.len() {
        let addr = 0x4000u32 + (i as u32) * 0x1000;
        rsdt_body.extend_from_slice(&addr.to_le_bytes());
    }
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
    // Support up to 2 HPETs in fixed region array.
    let h0 = hpets.first().map(|v| v.as_slice()).unwrap_or(&[]);
    let h1 = hpets.get(1).map(|v| v.as_slice()).unwrap_or(&[]);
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
                bytes: h0,
            },
            Region {
                base: 0x5000,
                bytes: h1,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x31, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config =
        AcpiSemanticConfig::try_new(ArchitectureClass::X86_64, 0, mode, PciDmaMode::Disabled)
            .unwrap();
    decode_acpi_semantics::<8, 128, 256, 128, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(3),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
}

fn arm_madt_two_cpu() -> Vec<u8> {
    let mut body = madt_header();
    body.extend(gicc(0, 1, 0));
    body.extend(gicc(1, 1, 1));
    body.extend(gicd(0, 0x800_0000, 3));
    body
}

#[test]
fn gtdt_timer_kinds_and_per_cpu_expansion() {
    let gtdt = gtdt_body(
        (29, 0), // secure, level high
        (30, 1), // ns, edge high
        (27, 2), // virt, level low
        (26, 0), // hyp
        Some((28, 0)),
        &[],
    );
    let out = decode_arm(
        &arm_madt_two_cpu(),
        Some(&gtdt),
        InterruptTimerMode::Foundational,
        64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().gtdt_tables, 1);
    assert_eq!(out.decoder_report().gtdt_timer_kinds_present, 5);
    // 5 kinds × 2 CPUs
    assert_eq!(out.decoder_report().timers_emitted, 10);
    assert_eq!(out.decoder_report().per_cpu_timers, 10);

    let mut ids = Vec::new();
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::Timer(t) = n {
            assert!(t.monotonic);
            assert!(!t.periodic);
            assert!(t.per_cpu);
            assert!(t.frequency_hz.is_none());
            assert!(t.scope >= 1);
            ids.push((t.timer_id, t.scope));
        }
    }
    assert!(
        ids.iter()
            .any(|(id, _)| *id == TIMER_ID_ARM_SECURE_PHYSICAL)
    );
    assert!(
        ids.iter()
            .any(|(id, _)| *id == TIMER_ID_ARM_NONSECURE_PHYSICAL)
    );
    assert!(ids.iter().any(|(id, _)| *id == TIMER_ID_ARM_VIRTUAL));
    assert!(ids.iter().any(|(id, _)| *id == TIMER_ID_ARM_HYP_PHYSICAL));
    assert!(ids.iter().any(|(id, _)| *id == TIMER_ID_ARM_HYP_VIRTUAL));

    let served = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::ServedByInterruptDomain)
        .count();
    // 2 CPU local + 10 timers
    assert_eq!(served, 12);
}

#[test]
fn gtdt_gsi_zero_absent_and_reserved_flags() {
    let gtdt = gtdt_body((0, 0), (30, 0), (0, 0), (0, 0), None, &[]);
    let out = decode_arm(
        &arm_madt_two_cpu(),
        Some(&gtdt),
        InterruptTimerMode::Foundational,
        64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().gtdt_timer_kinds_present, 1);
    assert_eq!(out.decoder_report().timers_emitted, 2); // one kind × 2 cpus

    let gtdt = gtdt_body((30, 0x8), (0, 0), (0, 0), (0, 0), None, &[]);
    let err = decode_arm(
        &arm_madt_two_cpu(),
        Some(&gtdt),
        InterruptTimerMode::Foundational,
        64,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidAcpiTimerFlags {
            timer_id: TIMER_ID_ARM_SECURE_PHYSICAL,
            flags: 0x8
        }
    ));
}

#[test]
fn gtdt_platform_structures_deferred() {
    let extra = [0u8; 5];
    let gtdt = gtdt_body((0, 0), (30, 0), (0, 0), (0, 0), None, &[(0xFF, 8, &extra)]);
    let out = decode_arm(
        &arm_madt_two_cpu(),
        Some(&gtdt),
        InterruptTimerMode::Foundational,
        64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().gtdt_platform_structures_deferred, 1);
    // No extra timer nodes for platform structures.
    assert_eq!(out.decoder_report().timers_emitted, 2);
}

#[test]
fn gtdt_duplicate_and_arch_mismatch() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    let gtdt = gtdt_body((0, 0), (30, 0), (0, 0), (0, 0), None, &[]);
    // x86 with GTDT → mismatch
    let err = decode_x86_with_gtdt(&body, &gtdt).map(|_| ()).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::AcpiTimerArchitectureMismatch { .. }
    ));
}

fn decode_x86_with_gtdt(madt_body: &[u8], gtdt_body: &[u8]) -> Result<()> {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", madt_body);
    let gtdt = make_table(b"GTDT", gtdt_body);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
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
            Region {
                base: 0x4000,
                bytes: &gtdt,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x32, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Foundational,
        PciDmaMode::Disabled,
    )
    .unwrap();
    decode_acpi_semantics::<8, 128, 256, 128, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(4),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .map(|_| ())
}

#[test]
fn hpet_basic_and_multiple_sequences() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    let h0 = hpet_body(0, 0xFED0_0000, 0);
    let h1 = hpet_body(1, 0xFED0_1000, 0);
    let out = decode_x86(&body, &[&h0, &h1], InterruptTimerMode::Foundational).unwrap();
    assert_eq!(out.decoder_report().hpet_tables, 2);
    assert_eq!(out.decoder_report().hpet_blocks_emitted, 2);
    assert_eq!(out.decoder_report().timers_emitted, 2);
    assert_eq!(out.decoder_report().global_timers, 2);

    let mut ids = Vec::new();
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::Timer(t) = n {
            assert_eq!(t.scope, 0);
            assert!(t.monotonic);
            assert!(!t.periodic);
            assert!(!t.per_cpu);
            assert!(t.frequency_hz.is_none());
            ids.push(t.timer_id);
        }
    }
    ids.sort();
    assert_eq!(ids, vec![TIMER_ID_HPET_BASE, TIMER_ID_HPET_BASE + 1]);

    // No ServedBy for HPET.
    let timer_served = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::ServedByInterruptDomain)
        .count();
    // Only CPU→local domain
    assert_eq!(timer_served, 1);
}

#[test]
fn hpet_duplicate_sequence_and_invalid_gas() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    let h0 = hpet_body(3, 0xFED0_0000, 0);
    let h1 = hpet_body(3, 0xFED0_1000, 0);
    let err = decode_x86(&body, &[&h0, &h1], InterruptTimerMode::Foundational)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::DuplicateAcpiHpetSequence { sequence: 3 }
    ));

    let bad = hpet_body(0, 0, 0);
    let err = decode_x86(&body, &[&bad], InterruptTimerMode::Foundational)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidLength));

    let bad_space = hpet_body(0, 0xFED0_0000, 1);
    let err = decode_x86(&body, &[&bad_space], InterruptTimerMode::Foundational)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidLength));
}

#[test]
fn timer_candidate_capacity_atomic() {
    let gtdt = gtdt_body((29, 0), (30, 0), (27, 0), (0, 0), None, &[]);
    let err = decode_arm(
        &arm_madt_two_cpu(),
        Some(&gtdt),
        InterruptTimerMode::Foundational,
        2, // too small for 3 kinds × 2 cpus
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::TimerCandidateCapacityExceeded));
}

#[test]
fn zero_gtdt_allowed() {
    let out = decode_arm(
        &arm_madt_two_cpu(),
        None,
        InterruptTimerMode::Foundational,
        64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().gtdt_tables, 0);
    assert_eq!(out.decoder_report().timers_emitted, 0);
    assert_eq!(out.decoder_report().local_interrupt_domains, 2);
}

#[test]
fn disabled_mode_ignores_gtdt_presence() {
    // Even with no GTDT, disabled must not require GICD when using x86 path —
    // for arm disabled, GICD not required.
    let mut body = madt_header();
    body.extend(gicc(0, 1, 0));
    let out = decode_arm(&body, None, InterruptTimerMode::Disabled, 64).unwrap();
    assert_eq!(out.decoder_report().timers_emitted, 0);
    assert_eq!(out.decoder_report().interrupt_domains_emitted, 0);
    assert_eq!(out.decoder_report().cpus_emitted, 1);
}
