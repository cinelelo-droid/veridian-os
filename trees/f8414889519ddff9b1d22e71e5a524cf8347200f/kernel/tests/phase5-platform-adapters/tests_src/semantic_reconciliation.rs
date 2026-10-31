#![allow(clippy::err_expect)]
//! Cross-source CPU semantic reconciliation (ACPI MADT + Device Tree).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, AdapterRelationKind,
    CompositionConflictPolicy, DTB_MAGIC, DtbMemoryAuthority, DtbPciDomainPolicy,
    DtbSemanticConfig, FDT_BEGIN_NODE, FDT_END, FDT_END_NODE, FDT_PROP, FragmentCompositionInput,
    FragmentId, InterruptTimerMode, IommuSemanticAuthorityMap, PciDmaMode, Result, SourceOrderKey,
    TimerFrequencyPolicy, compose_fragments, decode_acpi_semantics, decode_dtb_semantics,
    discover_acpi_tables, parse_dtb_envelope,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::ArchitectureClass;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraphBuilder, PlatformNode, SemanticNode,
};

// --- ACPI helpers ---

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

fn madt_two_cpus() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    for (uid, apic) in [(0u8, 0u8), (1u8, 1u8)] {
        let mut e = vec![0u8; 8];
        e[0] = 0;
        e[1] = 8;
        e[2] = uid;
        e[3] = apic;
        e[4..8].copy_from_slice(&1u32.to_le_bytes());
        body.extend(e);
    }
    body
}

// --- DTB helpers ---

fn be32(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}
fn pad4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn build_dtb_two_cpus() -> Vec<u8> {
    let mut strings = Vec::new();
    let mut offs = std::collections::HashMap::new();
    for name in [
        b"#address-cells".as_slice(),
        b"#size-cells",
        b"device_type",
        b"reg",
    ] {
        offs.insert(name, strings.len() as u32);
        strings.extend_from_slice(name);
        strings.push(0);
    }

    let mut s = Vec::new();
    s.extend_from_slice(&be32(FDT_BEGIN_NODE));
    s.push(0);
    pad4(&mut s);
    // root cells
    for (name, val) in [(b"#address-cells".as_slice(), 1u32), (b"#size-cells", 1)] {
        s.extend_from_slice(&be32(FDT_PROP));
        s.extend_from_slice(&be32(4));
        s.extend_from_slice(&be32(offs[name]));
        s.extend_from_slice(&be32(val));
    }
    // cpus
    s.extend_from_slice(&be32(FDT_BEGIN_NODE));
    s.extend_from_slice(b"cpus\0");
    pad4(&mut s);
    for (name, val) in [(b"#address-cells".as_slice(), 1u32), (b"#size-cells", 0)] {
        s.extend_from_slice(&be32(FDT_PROP));
        s.extend_from_slice(&be32(4));
        s.extend_from_slice(&be32(offs[name]));
        s.extend_from_slice(&be32(val));
    }
    for id in [0u32, 1] {
        s.extend_from_slice(&be32(FDT_BEGIN_NODE));
        let name = format!("cpu@{id}");
        s.extend_from_slice(name.as_bytes());
        s.push(0);
        pad4(&mut s);
        s.extend_from_slice(&be32(FDT_PROP));
        s.extend_from_slice(&be32(4));
        s.extend_from_slice(&be32(offs[b"device_type".as_slice()]));
        s.extend_from_slice(b"cpu\0");
        pad4(&mut s);
        s.extend_from_slice(&be32(FDT_PROP));
        s.extend_from_slice(&be32(4));
        s.extend_from_slice(&be32(offs[b"reg".as_slice()]));
        s.extend_from_slice(&be32(id));
        s.extend_from_slice(&be32(FDT_END_NODE));
    }
    s.extend_from_slice(&be32(FDT_END_NODE));
    // memory
    s.extend_from_slice(&be32(FDT_BEGIN_NODE));
    s.extend_from_slice(b"memory@0\0");
    pad4(&mut s);
    s.extend_from_slice(&be32(FDT_PROP));
    s.extend_from_slice(&be32(7));
    s.extend_from_slice(&be32(offs[b"device_type".as_slice()]));
    s.extend_from_slice(b"memory\0");
    pad4(&mut s);
    s.extend_from_slice(&be32(FDT_PROP));
    s.extend_from_slice(&be32(8));
    s.extend_from_slice(&be32(offs[b"reg".as_slice()]));
    s.extend_from_slice(&be32(0));
    s.extend_from_slice(&be32(0x1000));
    s.extend_from_slice(&be32(FDT_END_NODE));
    s.extend_from_slice(&be32(FDT_END_NODE));
    s.extend_from_slice(&be32(FDT_END));

    let reservation_offset = 40u32;
    let structure_offset = 56u32;
    let structure_size = s.len() as u32;
    let mut strings_offset = structure_offset + structure_size;
    strings_offset = (strings_offset + 3) & !3;
    let strings_size = strings.len() as u32;
    let total_size = strings_offset + strings_size;
    let mut buf = vec![0u8; total_size as usize];
    buf[0..4].copy_from_slice(&be32(DTB_MAGIC));
    buf[4..8].copy_from_slice(&be32(total_size));
    buf[8..12].copy_from_slice(&be32(structure_offset));
    buf[12..16].copy_from_slice(&be32(strings_offset));
    buf[16..20].copy_from_slice(&be32(reservation_offset));
    buf[20..24].copy_from_slice(&be32(17));
    buf[24..28].copy_from_slice(&be32(16));
    buf[28..32].copy_from_slice(&be32(0)); // boot_cpuid_phys = 0
    buf[32..36].copy_from_slice(&be32(strings_size));
    buf[36..40].copy_from_slice(&be32(structure_size));
    buf[structure_offset as usize..structure_offset as usize + s.len()].copy_from_slice(&s);
    buf[strings_offset as usize..strings_offset as usize + strings.len()].copy_from_slice(&strings);
    buf
}

fn cpu_semantic(n: &PlatformNode) -> Option<SemanticNode> {
    match n {
        PlatformNode::Cpu(c) => Some(SemanticNode::Cpu {
            logical_index: c.logical_index,
            hardware_id: c.hardware_id,
            enabled: c.enabled,
            is_boot_cpu: c.is_boot_cpu,
            architecture: c.architecture,
            package_id: c.package_id,
            core_id: c.core_id,
            thread_id: c.thread_id,
        }),
        _ => None,
    }
}

#[test]
fn acpi_and_dt_same_cpu_semantics() {
    // ACPI
    let madt_body = madt_two_cpus();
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
    let acpi_input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(acpi_input, &space).unwrap();
    let acpi_cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let acpi_out = decode_acpi_semantics::<8, 64, 128, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        acpi_cfg,
        &empty_iommu_authority(),
    )
    .unwrap();

    // DT
    let dtb = build_dtb_two_cpus();
    let dt_input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 2, &dtb);
    let envelope = parse_dtb_envelope(dt_input).unwrap();
    let dt_cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let dt_out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(2),
        &envelope,
        dt_cfg,
        &empty_iommu_authority(),
    )
    .unwrap();

    let mut acpi_cpus: Vec<_> = acpi_out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(_, n)| cpu_semantic(n))
        .collect();
    let mut dt_cpus: Vec<_> = dt_out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(_, n)| cpu_semantic(n))
        .collect();
    acpi_cpus.sort_by_key(|c| match c {
        SemanticNode::Cpu { hardware_id, .. } => *hardware_id,
        _ => 0,
    });
    dt_cpus.sort_by_key(|c| match c {
        SemanticNode::Cpu { hardware_id, .. } => *hardware_id,
        _ => 0,
    });
    assert_eq!(acpi_cpus, dt_cpus);
    assert_eq!(acpi_cpus.len(), 2);
    match &acpi_cpus[0] {
        SemanticNode::Cpu {
            logical_index,
            hardware_id,
            is_boot_cpu,
            ..
        } => {
            assert_eq!(*logical_index, 0);
            assert_eq!(*hardware_id, 0);
            assert!(*is_boot_cpu);
        }
        _ => panic!(),
    }
    match &acpi_cpus[1] {
        SemanticNode::Cpu {
            logical_index,
            hardware_id,
            ..
        } => {
            assert_eq!(*logical_index, 1);
            assert_eq!(*hardware_id, 1);
        }
        _ => panic!(),
    }
}

#[test]
fn compose_reject_reuses_cpus_preserves_firmware() {
    let madt_body = madt_two_cpus();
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
    let acpi_input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(acpi_input, &space).unwrap();
    let acpi_cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let acpi_out = decode_acpi_semantics::<8, 64, 128, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        acpi_cfg,
        &empty_iommu_authority(),
    )
    .unwrap();

    let dtb = build_dtb_two_cpus();
    let dt_input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 2, &dtb);
    let envelope = parse_dtb_envelope(dt_input).unwrap();
    let dt_cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let dt_out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(2),
        &envelope,
        dt_cfg,
        &empty_iommu_authority(),
    )
    .unwrap();

    let acpi_frag = acpi_out.adapter().fragment();
    let dt_frag = dt_out.adapter().fragment();

    let base = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(1))
        .unwrap()
        .finalize()
        .unwrap();
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi_frag),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt_frag),
    ];
    let composed = compose_fragments::<8, 8, 64, 128, 128, 256, 2>(
        &base,
        &inputs,
        GraphId::new(2),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    let graph = composed.graph();
    let cpu_count = graph
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Cpu(_)))
        .count();
    assert_eq!(cpu_count, 2, "one CPU per hardware id");

    let fw_acpi = graph
        .iter_nodes()
        .filter(|(_, n)| match n {
            PlatformNode::Firmware(f) => f.provenance.source == FirmwareSource::Acpi,
            _ => false,
        })
        .count();
    let fw_dt = graph
        .iter_nodes()
        .filter(|(_, n)| match n {
            PlatformNode::Firmware(f) => f.provenance.source == FirmwareSource::DeviceTree,
            _ => false,
        })
        .count();
    assert!(fw_acpi >= 1);
    assert!(fw_dt >= 1);

    // DescribedByFirmware from both sources preserved in graph relations.
    let described = graph
        .iter_relations()
        .filter(|r| r.kind == crate::platform::RelationKind::DescribedByFirmware)
        .count();
    assert!(described >= 2);

    let _ = AdapterRelationKind::DescribedByFirmware;
}

#[test]
fn source_order_controls_provenance_winner() {
    let madt_body = madt_two_cpus();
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
    let acpi_input = AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(acpi_input, &space).unwrap();
    let acpi_cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Disabled,
    )
    .unwrap();
    let acpi_out = decode_acpi_semantics::<8, 64, 128, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &catalogue,
        acpi_cfg,
        &empty_iommu_authority(),
    )
    .unwrap();

    let dtb = build_dtb_two_cpus();
    let dt_input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 2, &dtb);
    let envelope = parse_dtb_envelope(dt_input).unwrap();
    let dt_cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let dt_out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(2),
        &envelope,
        dt_cfg,
        &empty_iommu_authority(),
    )
    .unwrap();

    let acpi_frag = acpi_out.adapter().fragment();
    let dt_frag = dt_out.adapter().fragment();
    let base = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(10))
        .unwrap()
        .finalize()
        .unwrap();

    // ACPI earlier → ACPI provenance wins for CPUs.
    let inputs_acpi_first = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi_frag),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt_frag),
    ];
    let composed_acpi = compose_fragments::<8, 8, 64, 128, 128, 256, 2>(
        &base,
        &inputs_acpi_first,
        GraphId::new(11),
        CompositionConflictPolicy::PreferEarlier,
    )
    .unwrap();
    for (_, n) in composed_acpi.graph().iter_nodes() {
        if let PlatformNode::Cpu(c) = n {
            assert_eq!(c.provenance.source, FirmwareSource::Acpi);
        }
    }

    // DT earlier → DT provenance wins.
    let inputs_dt_first = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), dt_frag),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), acpi_frag),
    ];
    let composed_dt = compose_fragments::<8, 8, 64, 128, 128, 256, 2>(
        &base,
        &inputs_dt_first,
        GraphId::new(12),
        CompositionConflictPolicy::PreferEarlier,
    )
    .unwrap();
    for (_, n) in composed_dt.graph().iter_nodes() {
        if let PlatformNode::Cpu(c) = n {
            assert_eq!(c.provenance.source, FirmwareSource::DeviceTree);
        }
    }
}
