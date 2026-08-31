#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::useless_vec)]
//! Device Tree timer semantic tests (P2-R5).

use crate::platform::adapters::{
    AdapterError, AdapterInput, AdapterRelationKind, DTB_MAGIC, DtbInterruptEncodingKind,
    DtbMemoryAuthority, DtbPciDomainPolicy, DtbSemanticConfig, FDT_BEGIN_NODE, FDT_END,
    FDT_END_NODE, FDT_PROP, FragmentId, InterruptTimerMode, IommuSemanticAuthorityMap, PciDmaMode,
    TIMER_ID_ARM_HYP_PHYSICAL, TIMER_ID_ARM_HYP_VIRTUAL, TIMER_ID_ARM_NONSECURE_PHYSICAL,
    TIMER_ID_ARM_SECURE_PHYSICAL, TIMER_ID_ARM_VIRTUAL, TIMER_ID_RISCV_SUPERVISOR,
    TimerFrequencyPolicy, decode_dtb_semantics, parse_dtb_envelope,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::ArchitectureClass;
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

fn arm_platform(
    irq_count: usize,
    names: Option<&[u8]>,
    clock_freq: Option<u32>,
    use_extended: bool,
) -> Vec<u8> {
    arm_platform_ex(
        irq_count,
        names,
        clock_freq,
        use_extended,
        false, // also_interrupts when extended
        b"arm,gic-v3\0",
        3,
        true,  // explicit interrupt-parent on timer
        false, // linux,phandle instead of phandle
        None,  // custom irq builder
    )
}

#[allow(clippy::too_many_arguments)]
fn arm_platform_ex(
    irq_count: usize,
    names: Option<&[u8]>,
    clock_freq: Option<u32>,
    use_extended: bool,
    also_interrupts_with_extended: bool,
    gic_compat: &[u8],
    interrupt_cells: u32,
    explicit_timer_parent: bool,
    linux_phandle_only: bool,
    custom_irqs: Option<&[u8]>,
) -> Vec<u8> {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_irqe = strs.add(b"interrupts-extended");
    let off_names = strs.add(b"interrupt-names");
    let off_clk = strs.add(b"clock-frequency");
    let off_phandle = strs.add(b"phandle");
    let off_linux_phandle = strs.add(b"linux,phandle");
    let off_iparent = strs.add(b"interrupt-parent");

    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, off_addr, &u32_be(1));
    prop(&mut s, off_size, &u32_be(1));
    if !explicit_timer_parent {
        // Inherit interrupt-parent from root.
        prop(&mut s, off_iparent, &u32_be(1));
    }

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

    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, gic_compat);
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(interrupt_cells));
    if linux_phandle_only {
        prop(&mut s, off_linux_phandle, &u32_be(1));
    } else {
        prop(&mut s, off_phandle, &u32_be(1));
    }
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);

    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    if explicit_timer_parent {
        prop(&mut s, off_iparent, &u32_be(1));
    }
    if use_extended {
        prop(&mut s, off_irqe, &[0u8; 12]);
        if also_interrupts_with_extended {
            // Valid interrupts payload that must NOT be used as fallback.
            let mut irqs = Vec::new();
            for i in 0..irq_count {
                irqs.extend_from_slice(&u32_be(1));
                irqs.extend_from_slice(&u32_be(10 + i as u32));
                irqs.extend_from_slice(&u32_be(0x4));
            }
            prop(&mut s, off_irqs, &irqs);
        }
    } else if let Some(raw) = custom_irqs {
        prop(&mut s, off_irqs, raw);
    } else {
        // each entry: interrupt_cells cells; PPI numbers stay in 0..15
        let mut irqs = Vec::new();
        for i in 0..irq_count {
            irqs.extend_from_slice(&u32_be(1)); // PPI
            irqs.extend_from_slice(&u32_be(10 + i as u32));
            irqs.extend_from_slice(&u32_be(0x4)); // level
            if interrupt_cells == 4 {
                irqs.extend_from_slice(&u32_be(0)); // partition
            }
        }
        prop(&mut s, off_irqs, &irqs);
    }
    if let Some(n) = names {
        prop(&mut s, off_names, n);
    }
    if let Some(f) = clock_freq {
        prop(&mut s, off_clk, &u32_be(f));
    }
    end_node(&mut s);

    end_node(&mut s);
    end_struct(&mut s);
    build_dtb(&s, &strs.buf, 0)
}

fn riscv_platform(timebase: Option<u32>) -> Vec<u8> {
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
    for hart in [0u32, 1] {
        let name = format!("cpu@{hart}");
        begin(&mut s, name.as_bytes());
        prop(&mut s, off_dtype, b"cpu\0");
        prop(&mut s, off_reg, &u32_be(hart));
        begin(&mut s, b"interrupt-controller");
        prop(&mut s, off_compat, b"riscv,cpu-intc\0");
        prop(&mut s, off_intc, &[]);
        prop(&mut s, off_icells, &u32_be(1));
        end_node(&mut s);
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

fn decode_arm(
    buf: &[u8],
    policy: TimerFrequencyPolicy,
) -> Result<
    crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::DtbSemanticReport,
    >,
    AdapterError,
> {
    let env = parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x70, buf))?;
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Foundational,
        policy,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )?;
    decode_dtb_semantics::<128, 256, 128, 64, 16, 16, 32, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        &empty_iommu_authority(),
    )
}

fn decode_riscv(
    buf: &[u8],
    policy: TimerFrequencyPolicy,
) -> Result<
    crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::DtbSemanticReport,
    >,
    AdapterError,
> {
    let env = parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x71, buf))?;
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::RiscV64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Foundational,
        policy,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )?;
    decode_dtb_semantics::<128, 256, 128, 64, 16, 16, 32, 16, 16, 16>(
        FragmentId::new(2),
        &env,
        config,
        &empty_iommu_authority(),
    )
}

#[test]
fn arm_timer_two_interrupts_portable() {
    let buf = arm_platform(2, None, Some(100_000_000), false);
    let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    assert_eq!(out.decoder_report().timer_nodes_recognized, 1);
    assert_eq!(out.decoder_report().timers_emitted, 4); // 2 kinds × 2 cpus
    assert_eq!(out.decoder_report().timer_frequency_values_observed, 1);
    assert_eq!(out.decoder_report().timer_frequency_values_preserved, 0);
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::Timer(t) = n {
            assert!(t.frequency_hz.is_none());
            assert!(t.per_cpu && t.monotonic && !t.periodic);
            assert!(
                t.timer_id == TIMER_ID_ARM_NONSECURE_PHYSICAL || t.timer_id == TIMER_ID_ARM_VIRTUAL
            );
        }
    }
    let served = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::ServedByInterruptDomain)
        .count();
    // 2 CPU local + 4 timers
    assert_eq!(served, 6);
}

#[test]
fn arm_timer_preserve_known_frequency() {
    let buf = arm_platform(2, None, Some(100_000_000), false);
    let out = decode_arm(&buf, TimerFrequencyPolicy::PreserveKnown).unwrap();
    assert_eq!(out.decoder_report().timer_frequency_values_preserved, 1);
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::Timer(t) = n {
            assert_eq!(t.frequency_hz, Some(100_000_000));
        }
    }
}

#[test]
fn arm_timer_interrupt_names_and_extended() {
    let names = b"phys\0virt\0";
    let buf = arm_platform(2, Some(names), None, false);
    let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    assert_eq!(out.decoder_report().timers_emitted, 4);

    let bad = b"phys\0phys\0";
    let buf = arm_platform(2, Some(bad), None, false);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbTimerInterruptNames { .. }
    ));

    let buf = arm_platform(2, None, None, true);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::UnsupportedDtbInterruptEncoding {
            encoding: DtbInterruptEncodingKind::InterruptsExtended,
            ..
        }
    ));
}

#[test]
fn arm_timer_counts_3_4_5() {
    for count in [3usize, 4, 5] {
        let buf = arm_platform(count, None, None, false);
        let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
        assert_eq!(out.decoder_report().timers_emitted, (count * 2) as u32);
    }
}

// --- P2-R5C: interrupts-extended precedence ---

#[test]
fn interrupts_extended_is_rejected() {
    let buf = arm_platform(2, None, None, true);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::UnsupportedDtbInterruptEncoding {
            encoding: DtbInterruptEncodingKind::InterruptsExtended,
            ..
        }
    ));
}

#[test]
fn interrupts_extended_overrides_interrupts() {
    let buf = arm_platform_ex(
        2,
        None,
        None,
        true,
        true, // valid interrupts present alongside extended
        b"arm,gic-v3\0",
        3,
        true,
        false,
        None,
    );
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::UnsupportedDtbInterruptEncoding {
            encoding: DtbInterruptEncodingKind::InterruptsExtended,
            ..
        }
    ));
}

// --- P2-R5C: phandle resolution ---

#[test]
fn timer_explicit_interrupt_parent_resolves_gic() {
    let buf = arm_platform(2, None, None, false);
    let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    assert_eq!(out.decoder_report().timers_emitted, 4);
    assert_eq!(out.decoder_report().global_interrupt_domains, 1);
}

#[test]
fn timer_parent_inherited_through_ancestor_resolves_gic() {
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        false, // parent on root, not timer
        false,
        None,
    );
    let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    assert_eq!(out.decoder_report().timers_emitted, 4);
}

#[test]
fn linux_phandle_is_supported_as_fallback() {
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        true, // linux,phandle only
        None,
    );
    let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    assert_eq!(out.decoder_report().timers_emitted, 4);
}

#[test]
fn matching_phandle_and_linux_phandle_is_valid() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
    let off_lph = strs.add(b"linux,phandle");
    let off_ip = strs.add(b"interrupt-parent");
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
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(1));
    prop(&mut s, off_lph, &u32_be(1));
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    prop(&mut s, off_ip, &u32_be(1));
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    assert_eq!(out.decoder_report().timers_emitted, 2);
}

#[test]
fn conflicting_node_phandles_are_rejected() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
    let off_lph = strs.add(b"linux,phandle");
    let off_ip = strs.add(b"interrupt-parent");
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
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(1));
    prop(&mut s, off_lph, &u32_be(2)); // conflict
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    prop(&mut s, off_ip, &u32_be(1));
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::ConflictingDtbNodePhandles {
            phandle: 1,
            linux_phandle: 2,
            ..
        }
    ));
}

#[test]
fn duplicate_phandle_is_rejected() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
    let off_ip = strs.add(b"interrupt-parent");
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
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(1));
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    begin(&mut s, b"other@1");
    prop(&mut s, off_ph, &u32_be(1)); // duplicate
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    prop(&mut s, off_ip, &u32_be(1));
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::DuplicateDtbPhandle { phandle: 1, .. }
    ));
}

#[test]
fn zero_phandle_is_rejected() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
    let off_ip = strs.add(b"interrupt-parent");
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
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(0)); // zero
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    prop(&mut s, off_ip, &u32_be(1));
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbPhandleValue { value: 0, .. }
    ));
}

#[test]
fn unresolved_interrupt_parent_is_rejected() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
    let off_ip = strs.add(b"interrupt-parent");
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
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(1));
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    prop(&mut s, off_ip, &u32_be(99)); // unresolved
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::UnresolvedDtbPhandle { phandle: 99 }
    ));
}

#[test]
fn interrupt_parent_cycle_is_rejected() {
    // Node A interrupt-parent → B, B interrupt-parent → A; neither is controller.
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
    let off_ip = strs.add(b"interrupt-parent");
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
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(1));
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    begin(&mut s, b"bridge-a");
    prop(&mut s, off_ph, &u32_be(2));
    prop(&mut s, off_ip, &u32_be(3));
    end_node(&mut s);
    begin(&mut s, b"bridge-b");
    prop(&mut s, off_ph, &u32_be(3));
    prop(&mut s, off_ip, &u32_be(2));
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    prop(&mut s, off_ip, &u32_be(2));
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::DtbInterruptParentCycle { .. }));
}

// --- P2-R5C: controller authority ---

#[test]
fn timer_parent_must_match_selected_gic() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
    let off_ip = strs.add(b"interrupt-parent");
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
    // Selected GIC A (first recognized — only one GIC-compatible)
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(1));
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    // Other interrupt controller B (not a selected GIC compatible)
    begin(&mut s, b"other-intc@9000000");
    prop(&mut s, off_compat, b"vendor,other-intc\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(2));
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    prop(&mut s, off_ip, &u32_be(2)); // points at B
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::DtbTimerInterruptParentMismatch { .. }
    ));
}

#[test]
fn timer_without_effective_interrupt_parent_is_rejected() {
    // No interrupt-parent anywhere and GIC is not an ancestor of timer.
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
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
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(1));
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    // no interrupt-parent
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingDtbInterruptParent { .. }
    ));
}

#[test]
fn interrupt_nexus_is_rejected() {
    let mut strs = Strings::new();
    let off_addr = strs.add(b"#address-cells");
    let off_size = strs.add(b"#size-cells");
    let off_dtype = strs.add(b"device_type");
    let off_reg = strs.add(b"reg");
    let off_compat = strs.add(b"compatible");
    let off_intc = strs.add(b"interrupt-controller");
    let off_icells = strs.add(b"#interrupt-cells");
    let off_irqs = strs.add(b"interrupts");
    let off_ph = strs.add(b"phandle");
    let off_ip = strs.add(b"interrupt-parent");
    let off_map = strs.add(b"interrupt-map");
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
    begin(&mut s, b"intc@8000000");
    prop(&mut s, off_compat, b"arm,gic-v3\0");
    prop(&mut s, off_intc, &[]);
    prop(&mut s, off_icells, &u32_be(3));
    prop(&mut s, off_ph, &u32_be(1));
    let mut greg = Vec::new();
    greg.extend_from_slice(&u32_be(0x0800_0000));
    greg.extend_from_slice(&u32_be(0x10000));
    prop(&mut s, off_reg, &greg);
    end_node(&mut s);
    // Nexus node between timer and GIC
    begin(&mut s, b"nexus");
    prop(&mut s, off_ph, &u32_be(2));
    prop(&mut s, off_map, &[0u8; 16]);
    prop(&mut s, off_ip, &u32_be(1));
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, off_compat, b"arm,armv8-timer\0");
    prop(&mut s, off_ip, &u32_be(2));
    let mut irqs = Vec::new();
    for n in [10u32, 11] {
        irqs.extend_from_slice(&u32_be(1));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(4));
    }
    prop(&mut s, off_irqs, &irqs);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::UnsupportedDtbInterruptNexus { .. }
    ));
}

// --- P2-R5C: GICv2 / GICv3 specifier validation ---

fn make_irq_cells(entries: &[(u32, u32, u32)], fourth: Option<u32>) -> Vec<u8> {
    let mut irqs = Vec::new();
    for &(t, n, f) in entries {
        irqs.extend_from_slice(&u32_be(t));
        irqs.extend_from_slice(&u32_be(n));
        irqs.extend_from_slice(&u32_be(f));
        if let Some(p) = fourth {
            irqs.extend_from_slice(&u32_be(p));
        }
    }
    irqs
}

#[test]
fn gicv2_ppi_flag_variants_accepted() {
    for flags in [1u32, 2, 4, 8, 0x0104] {
        // 0x0104 = level + CPU mask in bits 15..8
        let irqs = make_irq_cells(&[(1, 13, flags), (1, 14, flags)], None);
        let buf = arm_platform_ex(
            2,
            None,
            None,
            false,
            false,
            b"arm,gic-400\0",
            3,
            true,
            false,
            Some(&irqs),
        );
        let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
        assert_eq!(out.decoder_report().timers_emitted, 4);
    }
    let irqs = make_irq_cells(&[(1, 13, 4), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,cortex-a15-gic\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).is_ok());
}

#[test]
fn gicv2_rejects_spi_bad_number_flags_and_cells() {
    // SPI
    let irqs = make_irq_cells(&[(0, 13, 4), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-400\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbArmTimerInterruptType {
            interrupt_type: 0,
            ..
        }
    ));

    // PPI number > 15
    let irqs = make_irq_cells(&[(1, 16, 4), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-400\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbArmTimerInterruptNumber {
            interrupt_number: 16,
            ..
        }
    ));

    // invalid flags (combined trigger bits)
    let irqs = make_irq_cells(&[(1, 13, 5), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-400\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbArmTimerInterruptFlags { flags: 5, .. }
    ));

    // reserved flag bits in low nibble area (bit 4)
    let irqs = make_irq_cells(&[(1, 13, 0x14), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-400\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbArmTimerInterruptFlags { .. }
    ));

    // #interrupt-cells != 3
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-400\0",
        4,
        true,
        false,
        None,
    );
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbGicInterruptCells {
            gic_kind: 2,
            value: 4,
            ..
        }
    ));
}

#[test]
fn gicv3_ppi_eppi_and_partition() {
    // valid PPI
    let irqs = make_irq_cells(&[(1, 15, 4), (1, 14, 1)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).is_ok());

    // valid EPPI
    let irqs = make_irq_cells(&[(3, 63, 4), (3, 0, 1)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).is_ok());

    // 4 cells, partition zero
    let irqs = make_irq_cells(&[(1, 13, 4), (1, 14, 4)], Some(0));
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        4,
        true,
        false,
        Some(&irqs),
    );
    assert!(decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).is_ok());

    // SPI rejected
    let irqs = make_irq_cells(&[(0, 13, 4), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(matches!(
        decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
            .map(|_| ())
            .unwrap_err(),
        AdapterError::InvalidDtbArmTimerInterruptType {
            interrupt_type: 0,
            ..
        }
    ));

    // ESPI rejected
    let irqs = make_irq_cells(&[(2, 13, 4), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(matches!(
        decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
            .map(|_| ())
            .unwrap_err(),
        AdapterError::InvalidDtbArmTimerInterruptType {
            interrupt_type: 2,
            ..
        }
    ));

    // PPI 16 rejected
    let irqs = make_irq_cells(&[(1, 16, 4), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(matches!(
        decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
            .map(|_| ())
            .unwrap_err(),
        AdapterError::InvalidDtbArmTimerInterruptNumber {
            interrupt_number: 16,
            ..
        }
    ));

    // EPPI 64 rejected
    let irqs = make_irq_cells(&[(3, 64, 4), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(matches!(
        decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
            .map(|_| ())
            .unwrap_err(),
        AdapterError::InvalidDtbArmTimerInterruptNumber {
            interrupt_number: 64,
            ..
        }
    ));

    // invalid flags
    let irqs = make_irq_cells(&[(1, 13, 2), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(matches!(
        decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
            .map(|_| ())
            .unwrap_err(),
        AdapterError::InvalidDtbArmTimerInterruptFlags { flags: 2, .. }
    ));

    // reserved flag bits
    let irqs = make_irq_cells(&[(1, 13, 0x14), (1, 14, 4)], None);
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        3,
        true,
        false,
        Some(&irqs),
    );
    assert!(matches!(
        decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
            .map(|_| ())
            .unwrap_err(),
        AdapterError::InvalidDtbArmTimerInterruptFlags { .. }
    ));

    // nonzero partition
    let irqs = make_irq_cells(&[(1, 13, 4), (1, 14, 4)], Some(7));
    let buf = arm_platform_ex(
        2,
        None,
        None,
        false,
        false,
        b"arm,gic-v3\0",
        4,
        true,
        false,
        Some(&irqs),
    );
    assert!(matches!(
        decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
            .map(|_| ())
            .unwrap_err(),
        AdapterError::UnsupportedDtbPpiPartition { phandle: 7, .. }
    ));
}

// --- P2-R5C: interrupt-names exact sequences ---

#[test]
fn interrupt_names_valid_sequences() {
    let cases: &[(&[u8], usize)] = &[
        (b"phys\0virt\0", 2),
        (b"phys\0virt\0hyp-phys\0", 3),
        (b"phys\0virt\0hyp-phys\0hyp-virt\0", 4),
        (b"sec-phys\0phys\0virt\0", 3),
        (b"sec-phys\0phys\0virt\0hyp-phys\0", 4),
        (b"sec-phys\0phys\0virt\0hyp-phys\0hyp-virt\0", 5),
    ];
    for &(names, count) in cases {
        let buf = arm_platform(count, Some(names), None, false);
        let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
        assert_eq!(out.decoder_report().timers_emitted, (count * 2) as u32);
    }
}

#[test]
fn interrupt_names_invalid_order_and_count() {
    for names in [
        &b"virt\0phys\0"[..],
        &b"phys\0sec-phys\0virt\0"[..],
        &b"phys\0hyp-phys\0"[..],
        &b"sec-phys\0virt\0phys\0"[..],
    ] {
        let count = names.iter().filter(|&&b| b == 0).count();
        let buf = arm_platform(count, Some(names), None, false);
        let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
            .map(|_| ())
            .unwrap_err();
        assert!(
            matches!(err, AdapterError::InvalidDtbTimerInterruptNames { .. }),
            "names should be rejected: {names:?}"
        );
    }
    // valid order but count != interrupt entries
    let buf = arm_platform(3, Some(b"phys\0virt\0"), None, false);
    let err = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbTimerInterruptNames { .. }
    ));
}

#[test]
fn interrupt_names_positional_ids() {
    let buf = arm_platform(4, Some(b"phys\0virt\0hyp-phys\0hyp-virt\0"), None, false);
    let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    let mut ids: Vec<u32> = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(_, n)| match n {
            crate::platform::PlatformNode::Timer(t) => Some(t.timer_id),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(
        ids,
        vec![
            TIMER_ID_ARM_NONSECURE_PHYSICAL,
            TIMER_ID_ARM_VIRTUAL,
            TIMER_ID_ARM_HYP_PHYSICAL,
            TIMER_ID_ARM_HYP_VIRTUAL,
        ]
    );

    let buf = arm_platform(3, Some(b"sec-phys\0phys\0virt\0"), None, false);
    let out = decode_arm(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    let mut ids: Vec<u32> = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(_, n)| match n {
            crate::platform::PlatformNode::Timer(t) => Some(t.timer_id),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(
        ids,
        vec![
            TIMER_ID_ARM_SECURE_PHYSICAL,
            TIMER_ID_ARM_NONSECURE_PHYSICAL,
            TIMER_ID_ARM_VIRTUAL,
        ]
    );
}

#[test]
fn riscv_timebase_and_timers() {
    let buf = riscv_platform(Some(10_000_000));
    let out = decode_riscv(&buf, TimerFrequencyPolicy::PortableUnknown).unwrap();
    assert_eq!(out.decoder_report().timers_emitted, 2);
    assert_eq!(out.decoder_report().timer_frequency_values_observed, 1);
    assert_eq!(out.decoder_report().timer_frequency_values_preserved, 0);
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::Timer(t) = n {
            assert_eq!(t.timer_id, TIMER_ID_RISCV_SUPERVISOR);
            assert!(t.frequency_hz.is_none());
            assert!(t.per_cpu && !t.periodic);
        }
    }

    let out = decode_riscv(&buf, TimerFrequencyPolicy::PreserveKnown).unwrap();
    for (_, n) in out.adapter().fragment().iter_nodes() {
        if let PlatformNode::Timer(t) = n {
            assert_eq!(t.frequency_hz, Some(10_000_000));
        }
    }
}

#[test]
fn riscv_timebase_missing_and_zero() {
    let buf = riscv_platform(None);
    let err = decode_riscv(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingDtbRiscvTimebaseFrequency
    ));

    let buf = riscv_platform(Some(0));
    let err = decode_riscv(&buf, TimerFrequencyPolicy::PortableUnknown)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbRiscvTimebaseFrequency
    ));
}
