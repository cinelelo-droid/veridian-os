#![allow(clippy::err_expect)]
//! ACPI MADT semantic decoding tests (P2-R4).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AcpiSignature, AcpiSubtableIter, AdapterError,
    AdapterInput, AdapterRelationKind, FragmentId, InterruptTimerMode, IommuSemanticAuthorityMap,
    PciDmaMode, Result, SemanticSourceObjectOrigin, decode_acpi_semantics, discover_acpi_tables,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::{ArchitectureClass, EnabledState};
use crate::platform::{FirmwareSource, PlatformNode};

// ---------------------------------------------------------------------------
// Catalogue helpers
// ---------------------------------------------------------------------------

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
    // Local Interrupt Controller Address + Flags
    let mut b = Vec::new();
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b
}

fn local_apic(uid: u8, apic_id: u8, flags: u32) -> Vec<u8> {
    let mut e = vec![0u8; 8];
    e[0] = 0; // type
    e[1] = 8; // length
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

fn unknown_madt(ty: u8, len: u8) -> Vec<u8> {
    let mut e = vec![0u8; len as usize];
    e[0] = ty;
    e[1] = len;
    e
}

macro_rules! decode_x86_boot {
    ($madt_body:expr, $boot:expr) => {{
        let madt_body = $madt_body;
        let facp = make_table(b"FACP", &[0x01]);
        let madt = make_table(b"APIC", &madt_body);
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
        let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &rsdp);
        let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
        let config = AcpiSemanticConfig::try_new(
            ArchitectureClass::X86_64,
            $boot,
            InterruptTimerMode::Disabled,
            PciDmaMode::Disabled,
        )
        .unwrap();
        decode_acpi_semantics::<8, 64, 128, 64, 16, 16, 16, 16, 16, 16>(
            FragmentId::new(1),
            &catalogue,
            config,
            &empty_iommu_authority(),
        )
    }};
}

macro_rules! decode_x86 {
    ($madt_body:expr) => {
        decode_x86_boot!($madt_body, 0)
    };
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn x86_local_apic_basic() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1)); // enabled, boot
    body.extend(local_apic(1, 1, 1));
    let out = decode_x86!(body).unwrap();
    let report = out.decoder_report();
    assert_eq!(report.cpus_emitted, 2);
    assert_eq!(report.cpu_candidates, 2);
    let frag = out.adapter().fragment();
    let mut cpus = 0u32;
    for (_, n) in frag.iter_nodes() {
        if let PlatformNode::Cpu(c) = n {
            cpus += 1;
            if c.hardware_id == 0 {
                assert!(c.is_boot_cpu);
                assert_eq!(c.logical_index, 0);
            }
            if c.hardware_id == 1 {
                assert!(!c.is_boot_cpu);
                assert_eq!(c.logical_index, 1);
            }
            assert_eq!(c.architecture, ArchitectureClass::X86_64);
            assert_eq!(c.enabled, EnabledState::Enabled);
            assert!(c.package_id.is_none());
        }
    }
    assert_eq!(cpus, 2);
}

#[test]
fn x86_x2apic() {
    let mut body = madt_header();
    body.extend(x2apic(5, 1, 10));
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        5,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let out = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(2),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .unwrap();
    assert_eq!(out.decoder_report().cpus_emitted, 1);
    let cpu = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Cpu(c) => Some(*c),
            _ => None,
        })
        .unwrap();
    assert_eq!(cpu.hardware_id, 5);
    assert!(cpu.is_boot_cpu);
}

#[test]
fn apic_and_x2apic_sorted_by_hardware_id() {
    let mut body = madt_header();
    // Emit higher id first in MADT order; logical index must sort by hardware_id.
    body.extend(local_apic(0, 7, 1));
    body.extend(x2apic(2, 1, 1));
    body.extend(local_apic(1, 3, 1));
    let out = decode_x86_boot!(body, 2).unwrap();
    let mut ids = Vec::new();
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::Cpu(c) = n {
            ids.push((c.logical_index, c.hardware_id));
        }
    }
    ids.sort_by_key(|t| t.0);
    assert_eq!(ids, vec![(0, 2), (1, 3), (2, 7)]);
}

#[test]
fn aarch64_gicc() {
    let mut body = madt_header();
    body.extend(gicc(0, 1, 0x8000_0000));
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0x8000_0000,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let out = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(3),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .unwrap();
    let cpu = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Cpu(c) => Some(*c),
            _ => None,
        })
        .unwrap();
    assert_eq!(cpu.hardware_id, 0x8000_0000);
    assert_eq!(cpu.architecture, ArchitectureClass::Aarch64);
}

#[test]
fn riscv_rintc() {
    let mut body = madt_header();
    body.extend(rintc(1, 0x42, 7));
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::RiscV64,
        0x42,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let out = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(4),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .unwrap();
    let cpu = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Cpu(c) => Some(*c),
            _ => None,
        })
        .unwrap();
    assert_eq!(cpu.hardware_id, 0x42);
    assert_eq!(cpu.architecture, ArchitectureClass::RiscV64);
}

#[test]
fn online_capable_cpu() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1)); // boot enabled
    body.extend(local_apic(1, 1, 2)); // online capable only
    let out = decode_x86!(body).unwrap();
    assert_eq!(out.decoder_report().cpus_emitted, 2);
    assert_eq!(out.decoder_report().cpus_present_unavailable, 1);
    let present = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Cpu(c) if c.hardware_id == 1 => Some(c.enabled),
            _ => None,
        })
        .unwrap();
    assert_eq!(present, EnabledState::PresentButUnavailable);
}

#[test]
fn skipped_disabled_cpu() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(local_apic(1, 1, 0)); // both flags clear
    let out = decode_x86!(body).unwrap();
    assert_eq!(out.decoder_report().cpus_emitted, 1);
    assert_eq!(out.decoder_report().cpu_entries_skipped, 1);
    // Firmware node for skipped entry still present
    assert!(out.decoder_report().firmware_nodes >= 3); // MADT + 2 subtables
}

#[test]
fn boot_cpu_missing() {
    let mut body = madt_header();
    body.extend(local_apic(0, 1, 1)); // only hw id 1
    let err = decode_x86_boot!(body, 0).err().expect("expected error");
    assert_eq!(err, AdapterError::BootCpuNotFound { hardware_id: 0 });
}

#[test]
fn duplicate_hardware_id() {
    let mut body = madt_header();
    body.extend(local_apic(0, 3, 1));
    body.extend(local_apic(1, 3, 1));
    let err = decode_x86_boot!(body, 3).err().expect("expected error");
    assert_eq!(
        err,
        AdapterError::DuplicateAcpiCpuHardwareId {
            architecture: ArchitectureClass::X86_64,
            hardware_id: 3,
        }
    );
}

#[test]
fn architecture_mismatch() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let err = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("expected error");
    assert_eq!(
        err,
        AdapterError::AcpiCpuArchitectureMismatch {
            expected: ArchitectureClass::Aarch64,
            structure_type: 0,
        }
    );
}

#[test]
fn missing_madt() {
    let facp = make_table(b"FACP", &[0x01]);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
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
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let err = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("expected error");
    assert_eq!(err, AdapterError::MissingAcpiMadt);
}

#[test]
fn duplicate_madt() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    let facp = make_table(b"FACP", &[0x01]);
    let madt1 = make_table(b"APIC", &body);
    let madt2 = make_table(b"APIC", &body);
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
                bytes: &madt1,
            },
            Region {
                base: 0x4000,
                bytes: &madt2,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let err = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("expected error");
    assert_eq!(err, AdapterError::DuplicateAcpiMadt);
}

#[test]
fn duplicate_srat() {
    let mut madt_body = madt_header();
    madt_body.extend(local_apic(0, 0, 1));
    let srat_body = vec![0u8; 12];
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_body);
    let srat1 = make_table(b"SRAT", &srat_body);
    let srat2 = make_table(b"SRAT", &srat_body);
    let mut rsdt_body = Vec::new();
    for addr in [0x2000u32, 0x3000, 0x4000, 0x5000] {
        rsdt_body.extend_from_slice(&addr.to_le_bytes());
    }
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
                bytes: &srat1,
            },
            Region {
                base: 0x5000,
                bytes: &srat2,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let err = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("expected error");
    assert_eq!(err, AdapterError::DuplicateAcpiSrat);
}

#[test]
fn malformed_madt_header() {
    let body = vec![0u8; 4]; // < 8
    let err = decode_x86!(body).err().expect("expected error");
    assert!(matches!(err, AdapterError::TruncatedInput { .. }));
}

#[test]
fn malformed_subtable_length() {
    let mut body = madt_header();
    body.extend_from_slice(&[0, 1]); // length < 2 effectively length=1
    let err = decode_x86!(body).err().expect("expected error");
    assert_eq!(err, AdapterError::InvalidLength);
}

#[test]
fn unknown_madt_preserved() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(unknown_madt(0x7F, 4));
    let out = decode_x86!(body).unwrap();
    assert_eq!(out.decoder_report().unknown_madt_structures, 1);
    assert_eq!(out.decoder_report().cpus_emitted, 1);
    // firmware for MADT + 2 subtables
    assert!(out.decoder_report().firmware_nodes >= 3);
}

#[test]
fn subtable_iterator_fused_after_error() {
    // Use a synthetic body: length claims more than remaining.
    let table_id = {
        let mut body = madt_header();
        body.extend(local_apic(0, 0, 1));
        let facp = make_table(b"FACP", &[0x01]);
        let madt = make_table(b"APIC", &body);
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
        let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
        let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
        catalogue
            .tables_with_signature(AcpiSignature::MADT)
            .next()
            .unwrap()
            .object_id()
    };
    let bad = [0u8, 10u8, 0u8]; // type 0, length 10, only 3 bytes total
    let mut iter = AcpiSubtableIter::new(table_id, &bad, 44);
    assert!(iter.next().unwrap().is_err());
    assert!(iter.next().is_none());
    assert!(iter.next().is_none());
}

#[test]
fn firmware_parent_and_described_by() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    let out = decode_x86!(body).unwrap();
    let frag = out.adapter().fragment();
    let mut has_fw_parent = false;
    let mut has_described = false;
    for rel in frag.iter_relations() {
        match rel.kind {
            AdapterRelationKind::FirmwareParent => has_fw_parent = true,
            AdapterRelationKind::DescribedByFirmware => has_described = true,
            _ => {}
        }
    }
    assert!(has_fw_parent);
    assert!(has_described);
}

#[test]
fn deterministic_source_object_ids() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    let out = decode_x86!(body).unwrap();
    let objs = out.source_objects();
    assert!(!objs.is_empty());
    // First id is 1 (MADT table).
    let first = objs.iter().next().unwrap();
    assert_eq!(first.id().value(), 1);
    match first.origin() {
        SemanticSourceObjectOrigin::AcpiTable(_) => {}
        other => panic!("expected table origin, got {other:?}"),
    }
    // Every node provenance is in the registry.
    for (_, n) in out.adapter().fragment().iter_nodes() {
        let id = n.provenance().source_object;
        assert!(
            objs.find_by_id(crate::platform::adapters::SemanticSourceObjectId::invalid())
                .is_err()
        );
        let binding = objs
            .iter()
            .find(|b| b.id().value() == id)
            .expect("provenance in registry");
        assert_eq!(binding.id().value(), id);
    }
}

#[test]
fn atomic_capacity_failure() {
    let mut body = madt_header();
    body.extend(local_apic(0, 0, 1));
    body.extend(local_apic(1, 1, 1));
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    // MAX_OBJECTS = 1: only MADT table can be interned; first subtable fails.
    let err = decode_acpi_semantics::<8, 64, 128, 1, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("expected error");
    assert_eq!(err, AdapterError::SemanticSourceObjectCapacityExceeded);
}

#[test]
fn unsupported_config_architecture() {
    let err = AcpiSemanticConfig::try_new(
        ArchitectureClass::Synthetic,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .err()
    .expect("expected error");
    assert_eq!(
        err,
        AdapterError::UnsupportedSemanticArchitecture {
            architecture: ArchitectureClass::Synthetic,
        }
    );
}

#[test]
fn madt_srat_signature_constants() {
    assert_eq!(AcpiSignature::MADT.bytes(), *b"APIC");
    assert_eq!(AcpiSignature::SRAT.bytes(), *b"SRAT");
}

#[test]
fn duplicate_gicc_uid_with_distinct_mpidr_is_rejected() {
    // Same ACPI Processor UID, distinct MPIDR → hardware IDs differ, but
    // affinity locator (UID) is ambiguous. Must fail even without SRAT.
    let mut body = madt_header();
    body.extend(gicc(7, 1, 0x100));
    body.extend(gicc(7, 1, 0x200));
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0x100,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let err = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(70),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("duplicate GICC UID must fail");
    assert_eq!(
        err,
        AdapterError::DuplicateAcpiCpuAffinityLocator {
            structure_type: 0x0B,
            identifier: 7,
        }
    );
}

#[test]
fn duplicate_rintc_uid_with_distinct_hart_ids_is_rejected() {
    let mut body = madt_header();
    body.extend(rintc(1, 100, 9));
    body.extend(rintc(1, 200, 9));
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &body);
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
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::RiscV64,
        100,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let err = decode_acpi_semantics::<8, 32, 64, 32, 8, 16, 16, 16, 16, 16>(
        FragmentId::new(71),
        &catalogue,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("duplicate RINTC UID must fail");
    assert_eq!(
        err,
        AdapterError::DuplicateAcpiCpuAffinityLocator {
            structure_type: 0x18,
            identifier: 9,
        }
    );
}
