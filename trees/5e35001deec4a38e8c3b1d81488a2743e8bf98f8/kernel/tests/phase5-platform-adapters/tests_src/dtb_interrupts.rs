#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::useless_vec)]
//! Device Tree interrupt-domain semantic tests (P2-R5).

use crate::platform::adapters::{
    AdapterError, AdapterInput, AdapterRelationKind, DTB_MAGIC, DtbMemoryAuthority,
    DtbPciDomainPolicy, DtbSemanticConfig, FDT_BEGIN_NODE, FDT_END, FDT_END_NODE, FDT_PROP,
    FragmentId, INTERRUPT_DOMAIN_ARM_GIC_GLOBAL, INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
    INTERRUPT_DOMAIN_RISCV_LOCAL_BASE, InterruptTimerMode, IommuSemanticAuthorityMap, PciDmaMode,
    TimerFrequencyPolicy, decode_dtb_semantics, parse_dtb_envelope,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::{ArchitectureClass, InterruptDomainClass};
use crate::platform::{FirmwareSource, PlatformNode};

fn be32(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}
fn u32_be(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}

struct Strings {
    buf: Vec<u8>,
}
impl Strings {
    fn new() -> Self {
        Strings { buf: Vec::new() }
    }
    fn add(&mut self, s: &[u8]) -> u32 {
        let off = self.buf.len() as u32;
        self.buf.extend_from_slice(s);
        if !s.ends_with(&[0]) {
            self.buf.push(0);
        }
        off
    }
}

fn begin(s: &mut Vec<u8>, name: &[u8]) {
    s.extend_from_slice(&be32(FDT_BEGIN_NODE));
    s.extend_from_slice(name);
    s.push(0);
    while s.len() % 4 != 0 {
        s.push(0);
    }
}
fn end_node(s: &mut Vec<u8>) {
    s.extend_from_slice(&be32(FDT_END_NODE));
}
fn end_struct(s: &mut Vec<u8>) {
    s.extend_from_slice(&be32(FDT_END));
}
fn prop(s: &mut Vec<u8>, nameoff: u32, value: &[u8]) {
    s.extend_from_slice(&be32(FDT_PROP));
    s.extend_from_slice(&be32(value.len() as u32));
    s.extend_from_slice(&be32(nameoff));
    s.extend_from_slice(value);
    while s.len() % 4 != 0 {
        s.push(0);
    }
}

fn build_dtb(structure: &[u8], strings: &[u8], boot_cpuid: u32) -> Vec<u8> {
    let structure_offset = 0x38u32;
    let structure_size = structure.len() as u32;
    let strings_offset = structure_offset + structure_size;
    let total = strings_offset as usize + strings.len();
    let mut buf = vec![0u8; total];
    buf[0..4].copy_from_slice(&be32(DTB_MAGIC));
    buf[4..8].copy_from_slice(&be32(total as u32));
    buf[8..12].copy_from_slice(&be32(structure_offset));
    buf[12..16].copy_from_slice(&be32(strings_offset));
    buf[16..20].copy_from_slice(&be32(0x28));
    buf[20..24].copy_from_slice(&be32(17));
    buf[24..28].copy_from_slice(&be32(16));
    buf[28..32].copy_from_slice(&be32(boot_cpuid));
    buf[32..36].copy_from_slice(&be32(strings.len() as u32));
    buf[36..40].copy_from_slice(&be32(structure_size));
    buf[structure_offset as usize..structure_offset as usize + structure.len()]
        .copy_from_slice(structure);
    buf[strings_offset as usize..strings_offset as usize + strings.len()].copy_from_slice(strings);
    buf
}

fn decode(
    buf: &[u8],
    arch: ArchitectureClass,
    mode: InterruptTimerMode,
) -> Result<
    crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::DtbSemanticReport,
    >,
    AdapterError,
> {
    let env = parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x60, buf))?;
    let config = DtbSemanticConfig::try_new(
        arch,
        DtbMemoryAuthority::DeviceTree,
        mode,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )?;
    decode_dtb_semantics::<128, 256, 128, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        &empty_iommu_authority(),
    )
}

/// Minimal AArch64 platform with GIC + 2 CPUs + memory.
fn aarch64_gic_platform(gic_compat: &[u8], with_gic: bool, cells: u32) -> Vec<u8> {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");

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
    end_node(&mut s);
    end_node(&mut s);

    begin(&mut s, b"memory@0");
    prop(&mut s, off_dtype, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&u32_be(0x8000_0000));
    reg.extend_from_slice(&u32_be(0x1000_0000));
    prop(&mut s, off_reg, &reg);
    end_node(&mut s);

    if with_gic {
        begin(&mut s, b"intc@8000000");
        prop(&mut s, off_compat, gic_compat);
        prop(&mut s, off_intc, &[]);
        prop(&mut s, off_icells, &u32_be(cells));
        let mut greg = Vec::new();
        greg.extend_from_slice(&u32_be(0x0800_0000));
        greg.extend_from_slice(&u32_be(0x10000));
        prop(&mut s, off_reg, &greg);
        end_node(&mut s);
    }

    end_node(&mut s);
    end_struct(&mut s);
    build_dtb(&s, &strs.buf, 0)
}

fn riscv_hlic_platform(with_hlic: bool, multi_hart: bool, timebase: Option<u32>) -> Vec<u8> {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_tb = strs.add(b"timebase-frequency");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));

    begin(&mut s, b"cpus");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(0));
    if let Some(tb) = timebase {
        prop(&mut s, off_tb, &u32_be(tb));
    }

    begin(&mut s, b"cpu@0");
    prop(&mut s, off_dtype, b"cpu\0");
    if multi_hart {
        let mut reg = Vec::new();
        reg.extend_from_slice(&u32_be(0));
        reg.extend_from_slice(&u32_be(1));
        prop(&mut s, off_reg, &reg);
    } else {
        prop(&mut s, off_reg, &u32_be(0));
    }
    if with_hlic {
        begin(&mut s, b"interrupt-controller");
        prop(&mut s, off_compat, b"riscv,cpu-intc\0");
        prop(&mut s, off_intc, &[]);
        prop(&mut s, off_icells, &u32_be(1));
        end_node(&mut s);
    }
    end_node(&mut s);

    if !multi_hart {
        begin(&mut s, b"cpu@1");
        prop(&mut s, off_dtype, b"cpu\0");
        prop(&mut s, off_reg, &u32_be(1));
        if with_hlic {
            begin(&mut s, b"interrupt-controller");
            prop(&mut s, off_compat, b"riscv,cpu-intc\0");
            prop(&mut s, off_intc, &[]);
            prop(&mut s, off_icells, &u32_be(1));
            end_node(&mut s);
        }
        end_node(&mut s);
    }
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
    build_dtb(&s, &strs.buf, 0)
}

#[test]
fn aarch64_gicv3_local_and_global() {
    let buf = aarch64_gic_platform(b"arm,gic-v3\0", true, 3);
    let out = decode(
        &buf,
        ArchitectureClass::Aarch64,
        InterruptTimerMode::Foundational,
    )
    .unwrap();
    assert_eq!(out.decoder_report().local_interrupt_domains, 2);
    assert_eq!(out.decoder_report().global_interrupt_domains, 1);
    assert_eq!(out.decoder_report().interrupt_domains_emitted, 3);

    let mut saw_global = false;
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::InterruptDomain(d) = n {
            if d.class == InterruptDomainClass::Global {
                assert_eq!(d.domain_id, INTERRUPT_DOMAIN_ARM_GIC_GLOBAL);
                saw_global = true;
            } else {
                assert!(d.domain_id >= INTERRUPT_DOMAIN_ARM_LOCAL_BASE);
            }
        }
    }
    assert!(saw_global);
    let served = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::ServedByInterruptDomain)
        .count();
    assert_eq!(served, 2);
}

#[test]
fn gic_v2_compatible_and_fallback_list() {
    let buf = aarch64_gic_platform(b"arm,cortex-a15-gic\0arm,gic-400\0", true, 3);
    let out = decode(
        &buf,
        ArchitectureClass::Aarch64,
        InterruptTimerMode::Foundational,
    )
    .unwrap();
    assert_eq!(out.decoder_report().global_interrupt_domains, 1);
}

#[test]
fn missing_and_duplicate_gic() {
    let buf = aarch64_gic_platform(b"arm,gic-v3\0", false, 3);
    let err = decode(
        &buf,
        ArchitectureClass::Aarch64,
        InterruptTimerMode::Foundational,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::MissingDtbGicController));

    // Two GIC nodes
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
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
    for name in [b"intc@1".as_slice(), b"intc@2".as_slice()] {
        begin(&mut s, name);
        prop(&mut s, off_compat, b"arm,gic-v3\0");
        prop(&mut s, off_intc, &[]);
        prop(&mut s, off_icells, &u32_be(3));
        prop(&mut s, off_reg, &u32_be(0x1000));
        end_node(&mut s);
    }
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode(
        &buf,
        ArchitectureClass::Aarch64,
        InterruptTimerMode::Foundational,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::DuplicateDtbGicController));
}

#[test]
fn malformed_compatible_list() {
    let buf = aarch64_gic_platform(b"arm,gic-v3", true, 3); // missing trailing NUL
    let err = decode(
        &buf,
        ArchitectureClass::Aarch64,
        InterruptTimerMode::Foundational,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbCompatibleList { .. }));
}

#[test]
fn invalid_interrupt_cells() {
    let buf = aarch64_gic_platform(b"arm,gic-v3\0", true, 2);
    let err = decode(
        &buf,
        ArchitectureClass::Aarch64,
        InterruptTimerMode::Foundational,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbGicInterruptCells {
            gic_kind: 3,
            value: 2,
            ..
        }
    ));
}

#[test]
fn riscv_hlic_local_domains() {
    let buf = riscv_hlic_platform(true, false, Some(10_000_000));
    let out = decode(
        &buf,
        ArchitectureClass::RiscV64,
        InterruptTimerMode::Foundational,
    )
    .unwrap();
    assert_eq!(out.decoder_report().local_interrupt_domains, 2);
    assert_eq!(out.decoder_report().global_interrupt_domains, 0);
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::InterruptDomain(d) = n {
            assert!(d.domain_id >= INTERRUPT_DOMAIN_RISCV_LOCAL_BASE);
            assert!(!d.supports_edge);
            assert!(d.supports_level);
        }
    }
}

#[test]
fn riscv_hlic_missing_and_multi_hart() {
    let buf = riscv_hlic_platform(false, false, Some(10_000_000));
    let err = decode(
        &buf,
        ArchitectureClass::RiscV64,
        InterruptTimerMode::Foundational,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingDtbRiscvCpuInterruptController { .. }
    ));

    let buf = riscv_hlic_platform(true, true, Some(10_000_000));
    let err = decode(
        &buf,
        ArchitectureClass::RiscV64,
        InterruptTimerMode::Foundational,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::UnsupportedDtbRiscvMultiHartCpuNode { .. }
    ));
}

#[test]
fn x86_foundational_rejected() {
    let buf = aarch64_gic_platform(b"arm,gic-v3\0", true, 3);
    // Build a simple x86-capable DT (same shape works for CPU decode)
    let err = decode(
        &buf,
        ArchitectureClass::X86_64,
        InterruptTimerMode::Foundational,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::UnsupportedDtbInterruptTimerArchitecture {
            architecture: ArchitectureClass::X86_64
        }
    ));
}

#[test]
fn disabled_mode_no_domains_even_with_gic() {
    let buf = aarch64_gic_platform(b"arm,gic-v3\0", true, 3);
    let out = decode(
        &buf,
        ArchitectureClass::Aarch64,
        InterruptTimerMode::Disabled,
    )
    .unwrap();
    assert_eq!(out.decoder_report().interrupt_domains_emitted, 0);
    assert_eq!(out.decoder_report().cpus_emitted, 2);
}
