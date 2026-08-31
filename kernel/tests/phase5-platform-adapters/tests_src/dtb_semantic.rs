#![allow(clippy::err_expect)]
//! Device Tree semantic decoding tests (P2-R4).

use crate::platform::adapters::{
    AdapterError, AdapterInput, AdapterRelationKind, DTB_MAGIC, DtbMemoryAuthority,
    DtbPciDomainPolicy, DtbSemanticConfig, FDT_BEGIN_NODE, FDT_END, FDT_END_NODE, FDT_PROP,
    FragmentId, InterruptTimerMode, IommuSemanticAuthorityMap, PciDmaMode, TimerFrequencyPolicy,
    decode_dtb_semantics, parse_dtb_envelope,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::{ArchitectureClass, EnabledState, MemoryKind};
use crate::platform::{FirmwareSource, PlatformNode};

fn be32(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}

fn pad4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn build_dtb(structure: &[u8], strings: &[u8], boot_cpu: u32) -> Vec<u8> {
    let reservation_offset = 40u32;
    let structure_offset = 56u32;
    let structure_size = structure.len() as u32;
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
    buf[28..32].copy_from_slice(&be32(boot_cpu));
    buf[32..36].copy_from_slice(&be32(strings_size));
    buf[36..40].copy_from_slice(&be32(structure_size));
    let so = structure_offset as usize;
    buf[so..so + structure.len()].copy_from_slice(structure);
    let sto = strings_offset as usize;
    if !strings.is_empty() {
        buf[sto..sto + strings.len()].copy_from_slice(strings);
    }
    buf
}

/// String block builder: returns (nameoff map via sequential append).
struct Strings {
    buf: Vec<u8>,
}

impl Strings {
    fn new() -> Self {
        Self { buf: Vec::new() }
    }
    fn add(&mut self, name: &[u8]) -> u32 {
        let off = self.buf.len() as u32;
        self.buf.extend_from_slice(name);
        self.buf.push(0);
        off
    }
}

fn prop(s: &mut Vec<u8>, nameoff: u32, value: &[u8]) {
    s.extend_from_slice(&be32(FDT_PROP));
    s.extend_from_slice(&be32(value.len() as u32));
    s.extend_from_slice(&be32(nameoff));
    s.extend_from_slice(value);
    pad4(s);
}

fn begin(s: &mut Vec<u8>, name: &[u8]) {
    s.extend_from_slice(&be32(FDT_BEGIN_NODE));
    s.extend_from_slice(name);
    s.push(0);
    pad4(s);
}

fn end_node(s: &mut Vec<u8>) {
    s.extend_from_slice(&be32(FDT_END_NODE));
}

fn end_struct(s: &mut Vec<u8>) {
    s.extend_from_slice(&be32(FDT_END));
}

fn u32_be(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}

fn u64_be(v: u64) -> [u8; 8] {
    v.to_be_bytes()
}

/// Minimal valid platform: root cells, /cpus with one cpu@0, memory@0.
fn minimal_platform(
    arch: ArchitectureClass,
    boot: u32,
) -> crate::platform::adapters::SemanticAdapterOutput<
    64,
    128,
    64,
    crate::platform::adapters::DtbSemanticReport,
> {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_unknown = strs.add(b"vendor,unknown-prop"); // ignored (not a recognized semantic prop)

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    prop(&mut s, off_unknown, b"x\0");

    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);

    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0x8000_0000));
    reg.extend_from_slice(&u32_be(0x1000_0000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);

    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, boot);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x99, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        arch,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .unwrap()
}

#[test]
fn aarch64_simple() {
    let out = minimal_platform(ArchitectureClass::Aarch64, 0);
    assert_eq!(out.decoder_report().cpus_emitted, 1);
    assert_eq!(out.decoder_report().memory_regions_emitted, 1);
    let cpu = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Cpu(c) => Some(*c),
            _ => None,
        })
        .unwrap();
    assert_eq!(cpu.architecture, ArchitectureClass::Aarch64);
    assert!(cpu.is_boot_cpu);
    assert_eq!(cpu.logical_index, 0);
}

#[test]
fn riscv_simple() {
    let out = minimal_platform(ArchitectureClass::RiscV64, 0);
    let cpu = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Cpu(c) => Some(c.architecture),
            _ => None,
        })
        .unwrap();
    assert_eq!(cpu, ArchitectureClass::RiscV64);
}

#[test]
fn x86_simple() {
    let out = minimal_platform(ArchitectureClass::X86_64, 0);
    let cpu = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Cpu(c) => Some(c.architecture),
            _ => None,
        })
        .unwrap();
    assert_eq!(cpu, ArchitectureClass::X86_64);
}

#[test]
fn address_cells_2_cpu_and_memory() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(2));
    prop(&mut s, off_size, &u32_be(2));

    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(2));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@1");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u64_be(1));
    end_node(&mut s);
    end_node(&mut s);

    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u64_be(0x1_0000_0000)); // >4GiB
    reg.extend_from_slice(&u64_be(0x4000_0000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 1);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(2),
        &env,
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
    assert_eq!(cpu.hardware_id, 1);
    let mem = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::MemoryRegion(m) => Some(*m),
            _ => None,
        })
        .unwrap();
    assert_eq!(mem.base, 0x1_0000_0000);
    assert_eq!(mem.length, 0x4000_0000);
    assert_eq!(mem.kind, MemoryKind::Usable);
    assert_eq!(mem.attributes.bits(), 0);
}

#[test]
fn multiple_cpus_sorted_logical_index() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    // DT order: cpu@5 then cpu@1 then cpu@3 — logical by hardware id.
    for id in [5u32, 1, 3] {
        begin(&mut s, format!("cpu@{id}").as_bytes());
        prop(&mut s, off_dtype, b"cpu\0");
        prop(&mut s, off_reg, &u32_be(id));
        end_node(&mut s);
    }
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 1);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::X86_64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(3),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .unwrap();
    let mut cpus: Vec<_> = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(_, n)| match n {
            PlatformNode::Cpu(c) => Some((c.logical_index, c.hardware_id, c.is_boot_cpu)),
            _ => None,
        })
        .collect();
    cpus.sort_by_key(|t| t.0);
    assert_eq!(cpus, vec![(0, 1, true), (1, 3, false), (2, 5, false)]);
}

#[test]
fn multi_thread_reg() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(1));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut mreg = Vec::new();
    mreg.extend_from_slice(&u32_be(0));
    mreg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &mreg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(4),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .unwrap();
    assert_eq!(out.decoder_report().cpu_candidates, 2);
    assert_eq!(out.decoder_report().cpus_emitted, 2);
    // Both DescribedByFirmware same CPU firmware node — 2 relations.
    let described = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::DescribedByFirmware)
        .count();
    assert!(described >= 2);
}

#[test]
fn boot_cpu_missing() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@1");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(1));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0); // boot id 0 not present
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(5),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert_eq!(err, AdapterError::BootCpuNotFound { hardware_id: 0 });
}

#[test]
fn duplicate_hardware_id() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    begin(&mut s, b"cpu@1");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0)); // duplicate
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(6),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert_eq!(
        err,
        AdapterError::DuplicateDtbCpuHardwareId { hardware_id: 0 }
    );
}

#[test]
fn cpu_disabled_present_unavailable() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_status = strs.add(b"status");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    begin(&mut s, b"cpu@1");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(1));
    prop(&mut s, off_status, b"disabled\0");
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(7),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .unwrap();
    assert_eq!(out.decoder_report().cpus_emitted, 2);
    assert_eq!(out.decoder_report().cpus_present_unavailable, 1);
    let disabled = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Cpu(c) if c.hardware_id == 1 => Some(c.enabled),
            _ => None,
        })
        .unwrap();
    assert_eq!(disabled, EnabledState::PresentButUnavailable);
}

#[test]
fn cpu_failed_skipped() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_status = strs.add(b"status");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    begin(&mut s, b"cpu@1");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(1));
    prop(&mut s, off_status, b"fail\0");
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(8),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .unwrap();
    assert_eq!(out.decoder_report().cpus_emitted, 1);
    assert_eq!(out.decoder_report().cpu_nodes_skipped, 1);
}

#[test]
fn missing_cpus() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(9),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert_eq!(err, AdapterError::MissingDtbCpusNode);
}

#[test]
fn cpus_size_cells_nonzero() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1)); // invalid
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(10),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert_eq!(err, AdapterError::InvalidDtbCpusSizeCells { value: 1 });
}

#[test]
fn missing_memory() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(11),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert_eq!(err, AdapterError::MissingDtbMemoryNode);
}

#[test]
fn memory_zero_length() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0x1000));
    reg.extend_from_slice(&u32_be(0)); // zero length
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(12),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert!(matches!(
        err,
        AdapterError::ZeroLengthDtbMemoryRange { base: 0x1000, .. }
    ));
}

#[test]
fn root_cells_missing() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    // no root cells
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(13),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert_eq!(err, AdapterError::MissingDtbRootAddressCells);
}

#[test]
fn duplicate_property() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_addr, &u32_be(1)); // duplicate
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(14),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert!(matches!(
        err,
        AdapterError::DuplicateDtbSemanticProperty {
            property: crate::platform::adapters::DtbSemanticPropertyKind::AddressCells,
            ..
        }
    ));
}

#[test]
fn firmware_hierarchy_and_source_lookup() {
    let out = minimal_platform(ArchitectureClass::Aarch64, 0);
    let frag = out.adapter().fragment();
    assert!(
        frag.iter_relations()
            .any(|r| r.kind == AdapterRelationKind::FirmwareParent)
    );
    assert!(
        frag.iter_relations()
            .any(|r| r.kind == AdapterRelationKind::DescribedByFirmware)
    );
    for (_, n) in frag.iter_nodes() {
        let id = n.provenance().source_object;
        assert!(out.source_objects().iter().any(|b| b.id().value() == id));
    }
}

#[test]
fn atomic_capacity_failure() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    // MAX_DT_NODES = 0 must fail for any valid DTB
    let err = decode_dtb_semantics::<64, 128, 64, 0, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(15),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("err");
    assert_eq!(err, AdapterError::DtbSemanticNodeCapacityExceeded);
}

#[test]
fn ignored_unknown_properties() {
    let out = minimal_platform(ArchitectureClass::Aarch64, 0);
    assert!(out.decoder_report().ignored_properties >= 1); // vendor,unknown-prop
}

/// Builds a valid platform with a nested ignored chain of `ignored_depth` nodes
/// under root (`ignored-1` … `ignored-N`). Total event depth of the deepest
/// ignored node is `1 + ignored_depth` (root = 1).
fn platform_with_ignored_depth(ignored_depth: usize, boot: u32) -> Vec<u8> {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));

    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);

    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0x8000_0000));
    reg.extend_from_slice(&u32_be(0x1000_0000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);

    // Nested ignored chain: root → ignored-1 → … → ignored-N
    for i in 1..=ignored_depth {
        let name = format!("ignored-{i}");
        begin(&mut s, name.as_bytes());
    }
    for _ in 0..ignored_depth {
        end_node(&mut s);
    }

    end_node(&mut s);
    end_struct(&mut s);
    build_dtb(&s, &strs.buf, boot)
}

#[test]
fn semantic_decoder_accepts_depth_65() {
    // root(1) + ignored-1..ignored-64 → deepest event depth 65
    let buf = platform_with_ignored_depth(64, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 1, &buf)).unwrap();
    // envelope parse must succeed at depth 65
    let events: Result<Vec<_>, _> = env.events().collect();
    events.expect("envelope events at depth 65");

    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    // nodes: root + cpus + cpu + memory + 64 ignored = 68
    let out = decode_dtb_semantics::<128, 256, 128, 128, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(65),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .expect("semantic decode at depth 65");
    assert_eq!(out.decoder_report().cpus_emitted, 1);
    assert_eq!(out.decoder_report().memory_regions_emitted, 1);
    assert!(out.decoder_report().nodes_scanned >= 68);
}

#[test]
fn semantic_decoder_accepts_depth_128() {
    // root(1) + ignored-1..ignored-127 → deepest event depth 128
    let buf = platform_with_ignored_depth(127, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 2, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    // nodes: root + cpus + cpu + memory + 127 ignored = 131; MAX_DT_NODES large enough
    let out = decode_dtb_semantics::<256, 512, 256, 256, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(128),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .expect("semantic decode at depth 128");
    assert_eq!(out.decoder_report().cpus_emitted, 1);
    assert_eq!(out.decoder_report().memory_regions_emitted, 1);
}

#[test]
fn semantic_decoder_accepts_exact_max_dt_nodes() {
    // Minimal platform has exactly 4 structure nodes: root, cpus, cpu@0, memory@0
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 3, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let out = decode_dtb_semantics::<64, 128, 64, 4, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(40),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .expect("exact MAX_DT_NODES capacity must pass");
    assert_eq!(out.decoder_report().nodes_scanned, 4);
}

#[test]
fn semantic_decoder_rejects_max_dt_nodes_exceeded() {
    // 5 nodes into MAX_DT_NODES = 4
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0));
    reg.extend_from_slice(&u32_be(0x1000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    begin(&mut s, b"extra");
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 4, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 4, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(41),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("capacity exceeded");
    assert_eq!(err, AdapterError::DtbSemanticNodeCapacityExceeded);
}

#[test]
fn semantic_decoder_max_dt_nodes_zero_is_capacity_error() {
    let buf = platform_with_ignored_depth(0, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 5, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let err = decode_dtb_semantics::<64, 128, 64, 0, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(42),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .err()
    .expect("MAX_DT_NODES=0 must fail");
    assert_eq!(err, AdapterError::DtbSemanticNodeCapacityExceeded);
}

#[test]
fn device_tree_memory_authority_emits_usable_regions() {
    let out = minimal_platform(ArchitectureClass::Aarch64, 0);
    assert!(out.decoder_report().memory_regions_emitted > 0);
    assert_eq!(out.decoder_report().memory_ranges_deferred, 0);
    assert_eq!(
        out.decoder_report().memory_ranges_observed,
        out.decoder_report().memory_regions_emitted
    );
    let mem = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::MemoryRegion(m) => Some(*m),
            _ => None,
        })
        .expect("MemoryRegionNode present");
    assert_eq!(mem.kind, MemoryKind::Usable);
}

#[test]
fn external_memory_authority_defers_all_ranges() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    prop(&mut s, off_reg, &u32_be(0));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0x8000_0000));
    reg.extend_from_slice(&u32_be(0x1000_0000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);

    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x50, &buf)).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::ExternalSystemMap,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let out = decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(50),
        &env,
        config,
        &empty_iommu_authority(),
    )
    .expect("external authority decode");

    let mem_regions = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::MemoryRegion(_)))
        .count();
    assert_eq!(mem_regions, 0, "zero MemoryRegionNode");

    let mem_fw = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Firmware(_)))
        .count();
    assert!(mem_fw >= 3, "root + cpus + memory firmware preserved");

    let has_memory_fw_parent = out
        .adapter()
        .fragment()
        .iter_relations()
        .any(|r| r.kind == AdapterRelationKind::FirmwareParent);
    assert!(has_memory_fw_parent, "FirmwareParent preserved");

    assert_eq!(out.decoder_report().memory_regions_emitted, 0);
    assert_eq!(
        out.decoder_report().memory_ranges_deferred,
        out.decoder_report().memory_ranges_observed
    );
    assert!(out.decoder_report().memory_ranges_observed >= 1);
    assert_eq!(out.decoder_report().memory_nodes_deferred, 1);
    assert_eq!(out.decoder_report().cpus_emitted, 1);
}

#[test]
fn external_memory_authority_prevents_duplicate_memory_model() {
    use crate::platform::adapters::{
        CompositionConflictPolicy, FragmentCompositionInput, SourceOrderKey, compose_fragments,
    };
    use crate::platform::attributes::MemoryAttributes;
    use crate::platform::node::MemoryRegionNode;
    use crate::platform::{GraphId, PlatformGraphBuilder, Provenance};

    // Base graph already holds external (UEFI-like) memory authority.
    let mut base_b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    let external_mem = PlatformNode::MemoryRegion(MemoryRegionNode::new(
        0x1000,
        0x2000,
        MemoryKind::Usable,
        MemoryAttributes::empty(),
        Provenance {
            source: FirmwareSource::Uefi,
            source_instance: 0,
            source_object: 1,
        },
    ));
    base_b.add_node(external_mem).unwrap();
    let base = base_b.finalize().unwrap();
    assert_eq!(
        base.iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::MemoryRegion(_)))
            .count(),
        1
    );

    let out = {
        let mut strs = Strings::new();
        let off_addr = strs.add(b"#address-cells");
        let off_size = strs.add(b"#size-cells");
        let off_dtype = strs.add(b"device_type");
        let off_reg = strs.add(b"reg");
        let mut s = Vec::new();
        begin(&mut s, b"");
        prop(&mut s, off_addr, &u32_be(1));
        prop(&mut s, off_size, &u32_be(1));
        begin(&mut s, b"cpus");
        prop(&mut s, off_addr, &u32_be(1));
        prop(&mut s, off_size, &u32_be(0));
        begin(&mut s, b"cpu@0");
        prop(&mut s, off_dtype, b"cpu\0");
        prop(&mut s, off_reg, &u32_be(0));
        end_node(&mut s);
        end_node(&mut s);
        begin(&mut s, b"memory@0");
        prop(&mut s, off_dtype, b"memory\0");
        let mut reg = Vec::new();
        reg.extend_from_slice(&u32_be(0x8000_0000));
        reg.extend_from_slice(&u32_be(0x1000_0000));
        prop(&mut s, off_reg, &reg);
        end_node(&mut s);
        end_node(&mut s);
        end_struct(&mut s);
        let buf = build_dtb(&s, &strs.buf, 0);
        let env = parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x51, &buf))
            .unwrap();
        let config = DtbSemanticConfig::try_new(
            ArchitectureClass::Aarch64,
            DtbMemoryAuthority::ExternalSystemMap,
            InterruptTimerMode::Disabled,
            TimerFrequencyPolicy::PortableUnknown,
            PciDmaMode::Disabled,
            DtbPciDomainPolicy::RequireExplicit,
        )
        .unwrap();
        decode_dtb_semantics::<64, 128, 64, 32, 16, 16, 16, 16, 16, 16>(
            FragmentId::new(51),
            &env,
            config,
            &empty_iommu_authority(),
        )
        .unwrap()
    };

    let dt_frag = out.adapter().fragment();
    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        dt_frag,
    )];
    let composed = compose_fragments::<32, 64, 64, 128, 128, 256, 1>(
        &base,
        &inputs,
        GraphId::new(2),
        CompositionConflictPolicy::Reject,
    )
    .expect("no memory conflict with external authority");

    let graph = composed.graph();
    let mem_count = graph
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::MemoryRegion(_)))
        .count();
    assert_eq!(
        mem_count, 1,
        "base memory remains the only memory authority"
    );

    let cpu_count = graph
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Cpu(_)))
        .count();
    assert_eq!(cpu_count, 1, "DT CPUs preserved");

    let dt_fw = graph
        .iter_nodes()
        .filter(|(_, n)| match n {
            PlatformNode::Firmware(f) => f.provenance.source == FirmwareSource::DeviceTree,
            _ => false,
        })
        .count();
    assert!(dt_fw >= 1, "DT firmware preserved");
}
