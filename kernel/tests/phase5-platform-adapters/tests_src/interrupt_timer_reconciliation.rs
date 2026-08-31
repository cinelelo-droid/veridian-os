#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::useless_vec)]
//! Cross-source interrupt/timer reconciliation (ACPI + DT) for P2-R5 / P2-R5E.

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, AdapterRelationKind,
    CompositionConflictPolicy, CompositionReport, DTB_MAGIC, DtbMemoryAuthority,
    DtbPciDomainPolicy, DtbSemanticConfig, FDT_BEGIN_NODE, FDT_END, FDT_END_NODE, FDT_PROP,
    FragmentCompositionInput, FragmentId, InterruptTimerMode, IommuSemanticAuthorityMap,
    PciDmaMode, Result, SourceOrderKey, TimerFrequencyPolicy, compose_fragments,
    decode_acpi_semantics, decode_dtb_semantics, discover_acpi_tables, parse_dtb_envelope,
};

fn empty_iommu_authority() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty authority")
}
use crate::platform::attributes::{ArchitectureClass, InterruptDomainClass};
use crate::platform::{
    CanonicalSnapshot, FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode,
    RelationKind, SemanticNode,
};

// ---------------------------------------------------------------------------
// ACPI binary helpers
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
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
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

fn rintc(flags: u32, hart: u64, uid: u32) -> Vec<u8> {
    let mut e = vec![0u8; 36];
    e[0] = 0x18;
    e[1] = 36;
    e[4..8].copy_from_slice(&flags.to_le_bytes());
    e[8..16].copy_from_slice(&hart.to_le_bytes());
    e[16..20].copy_from_slice(&uid.to_le_bytes());
    e
}

// ---------------------------------------------------------------------------
// DTB binary helpers
// ---------------------------------------------------------------------------

fn be32(v: u32) -> [u8; 4] {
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

fn build_dtb(structure: &[u8], strings: &[u8], boot: u32) -> Vec<u8> {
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
    buf[28..32].copy_from_slice(&be32(boot));
    buf[32..36].copy_from_slice(&be32(strings.len() as u32));
    buf[36..40].copy_from_slice(&be32(structure_size));
    buf[structure_offset as usize..structure_offset as usize + structure.len()]
        .copy_from_slice(structure);
    buf[strings_offset as usize..].copy_from_slice(strings);
    buf
}

// ---------------------------------------------------------------------------
// Semantic collection helpers
// ---------------------------------------------------------------------------

type SemanticOutAcpi = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::AcpiSemanticReport,
>;
type SemanticOutDtb = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::DtbSemanticReport,
>;

fn empty_base(gid: u32) -> PlatformGraph<512, 1024> {
    PlatformGraphBuilder::<512, 1024>::try_new(GraphId::new(gid))
        .unwrap()
        .finalize()
        .unwrap()
}

fn count_kinds<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
) -> (u32, u32, u32, u32, u32) {
    let mut cpus = 0u32;
    let mut domains = 0u32;
    let mut timers = 0u32;
    let mut fw = 0u32;
    let mut mem = 0u32;
    for (_, n) in g.iter_nodes() {
        match n {
            PlatformNode::Cpu(_) => cpus += 1,
            PlatformNode::InterruptDomain(_) => domains += 1,
            PlatformNode::Timer(_) => timers += 1,
            PlatformNode::Firmware(_) => fw += 1,
            PlatformNode::MemoryRegion(_) => mem += 1,
            _ => {}
        }
    }
    (cpus, domains, timers, fw, mem)
}

type SemanticNodeList = Vec<SemanticNode>;
type SemanticRelationList = Vec<(RelationKind, SemanticNode, SemanticNode)>;
type CollectedSemanticForms = (
    SemanticNodeList,
    SemanticNodeList,
    SemanticNodeList,
    SemanticRelationList,
);

fn collect_semantic_forms<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
) -> CollectedSemanticForms {
    let mut cpus = Vec::new();
    let mut domains = Vec::new();
    let mut timers = Vec::new();
    for (_, n) in g.iter_nodes() {
        match n {
            PlatformNode::Cpu(_) => cpus.push(n.semantic_form()),
            PlatformNode::InterruptDomain(_) => domains.push(n.semantic_form()),
            PlatformNode::Timer(_) => timers.push(n.semantic_form()),
            _ => {}
        }
    }
    cpus.sort_by_key(|s| match s {
        SemanticNode::Cpu { hardware_id, .. } => *hardware_id,
        _ => 0,
    });
    domains.sort_by_key(|s| match s {
        SemanticNode::InterruptDomain { domain_id, .. } => *domain_id,
        _ => 0,
    });
    timers.sort_by_key(|s| match s {
        SemanticNode::Timer {
            timer_id, scope, ..
        } => (*timer_id, *scope),
        _ => (0, 0),
    });

    let mut relations = Vec::new();
    for r in g.iter_relations() {
        let src = g.get_node(r.source).unwrap().semantic_form();
        let tgt = g.get_node(r.target).unwrap().semantic_form();
        relations.push((r.kind, src, tgt));
    }
    relations.sort_by(|a, b| {
        (
            format!("{:?}", a.0),
            format!("{:?}", a.1),
            format!("{:?}", a.2),
        )
            .cmp(&(
                format!("{:?}", b.0),
                format!("{:?}", b.1),
                format!("{:?}", b.2),
            ))
    });
    (cpus, domains, timers, relations)
}

fn local_domain_forms_from_adapter_nodes<'a, I>(nodes: I) -> Vec<SemanticNode>
where
    I: Iterator<Item = &'a PlatformNode>,
{
    let mut forms: Vec<_> = nodes
        .filter_map(|n| match n {
            PlatformNode::InterruptDomain(d) if d.class == InterruptDomainClass::Local => {
                Some(n.semantic_form())
            }
            _ => None,
        })
        .collect();
    forms.sort_by_key(|s| match s {
        SemanticNode::InterruptDomain { domain_id, .. } => *domain_id,
        _ => 0,
    });
    forms
}

fn firmware_evidence_sources<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    subject: crate::platform::NodeId,
) -> Vec<FirmwareSource> {
    let mut sources = Vec::new();
    for r in g.iter_relations() {
        if r.kind == RelationKind::DescribedByFirmware
            && r.source == subject
            && let Ok(PlatformNode::Firmware(f)) = g.get_node(r.target)
        {
            sources.push(f.provenance.source);
        }
    }
    sources.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    sources.dedup();
    sources
}

fn fragment_node_snapshot(
    frag: &crate::platform::adapters::AdapterFragment<256, 512>,
) -> Vec<PlatformNode> {
    frag.iter_nodes().map(|(_, n)| *n).collect()
}

fn fragment_relation_count(frag: &crate::platform::adapters::AdapterFragment<256, 512>) -> usize {
    frag.iter_relations().count()
}

// ---------------------------------------------------------------------------
// AArch64 fixtures
// ---------------------------------------------------------------------------

fn aarch64_acpi() -> SemanticOutAcpi {
    let mut madt = Vec::new();
    madt.extend_from_slice(&0u32.to_le_bytes());
    madt.extend_from_slice(&0u32.to_le_bytes());
    // GICC 0
    let mut g0 = vec![0u8; 76];
    g0[0] = 0x0B;
    g0[1] = 76;
    g0[12..16].copy_from_slice(&1u32.to_le_bytes());
    g0[68..76].copy_from_slice(&0u64.to_le_bytes());
    madt.extend_from_slice(&g0);
    // GICC 1
    let mut g1 = vec![0u8; 76];
    g1[0] = 0x0B;
    g1[1] = 76;
    g1[8..12].copy_from_slice(&1u32.to_le_bytes());
    g1[12..16].copy_from_slice(&1u32.to_le_bytes());
    g1[68..76].copy_from_slice(&1u64.to_le_bytes());
    madt.extend_from_slice(&g1);
    // GICD
    let mut gd = vec![0u8; 24];
    gd[0] = 0x0C;
    gd[1] = 24;
    gd[8..16].copy_from_slice(&0x0800_0000u64.to_le_bytes());
    gd[20] = 3;
    madt.extend_from_slice(&gd);

    // GTDT: ns physical + virtual
    let mut gtdt_full = vec![0u8; 96];
    gtdt_full[56..60].copy_from_slice(&30u32.to_le_bytes()); // ns gsi
    gtdt_full[60..64].copy_from_slice(&0u32.to_le_bytes());
    gtdt_full[64..68].copy_from_slice(&27u32.to_le_bytes()); // virt
    gtdt_full[68..72].copy_from_slice(&0u32.to_le_bytes());
    let gtdt_body = gtdt_full[36..].to_vec();

    let facp = make_table(b"FACP", &[1]);
    let madt_t = make_table(b"APIC", &madt);
    let gtdt_t = make_table(b"GTDT", &gtdt_body);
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
                bytes: &madt_t,
            },
            Region {
                base: 0x4000,
                bytes: &gtdt_t,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0x80, &rsdp);
    let cat = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Foundational,
        PciDmaMode::Disabled,
    )
    .unwrap();
    decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 64, 16, 16, 16>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_authority(),
    )
    .unwrap()
}

fn aarch64_dt(
    clock: Option<u32>,
    freq_policy: TimerFrequencyPolicy,
    source_instance: u32,
) -> SemanticOutDtb {
    let mut strs = Strings::new();
    let a = strs.add(b"#address-cells");
    let z = strs.add(b"#size-cells");
    let d = strs.add(b"device_type");
    let r = strs.add(b"reg");
    let c = strs.add(b"compatible");
    let ic = strs.add(b"interrupt-controller");
    let cells = strs.add(b"#interrupt-cells");
    let irqs = strs.add(b"interrupts");
    let clk = strs.add(b"clock-frequency");
    let ph = strs.add(b"phandle");
    let ip = strs.add(b"interrupt-parent");
    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, a, &be32(1));
    prop(&mut s, z, &be32(1));
    begin(&mut s, b"cpus");
    prop(&mut s, a, &be32(1));
    prop(&mut s, z, &be32(0));
    begin(&mut s, b"cpu@0");
    prop(&mut s, d, b"cpu\0");
    prop(&mut s, r, &be32(0));
    end_node(&mut s);
    begin(&mut s, b"cpu@1");
    prop(&mut s, d, b"cpu\0");
    prop(&mut s, r, &be32(1));
    end_node(&mut s);
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, d, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&be32(0x8000_0000));
    reg.extend_from_slice(&be32(0x1000_0000));
    prop(&mut s, r, &reg);
    end_node(&mut s);
    begin(&mut s, b"intc@8000000");
    prop(&mut s, c, b"arm,gic-v3\0");
    prop(&mut s, ic, &[]);
    prop(&mut s, cells, &be32(3));
    prop(&mut s, ph, &be32(1));
    let mut gr = Vec::new();
    gr.extend_from_slice(&be32(0x0800_0000));
    gr.extend_from_slice(&be32(0x10000));
    prop(&mut s, r, &gr);
    end_node(&mut s);
    begin(&mut s, b"timer");
    prop(&mut s, c, b"arm,armv8-timer\0");
    prop(&mut s, ip, &be32(1));
    // 2 interrupts: ns phys + virt (valid PPI numbers 0..15)
    let mut irq = Vec::new();
    for i in [13u32, 14] {
        irq.extend_from_slice(&be32(1));
        irq.extend_from_slice(&be32(i));
        irq.extend_from_slice(&be32(4));
    }
    prop(&mut s, irqs, &irq);
    if let Some(f) = clock {
        prop(&mut s, clk, &be32(f));
    }
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let env = parse_dtb_envelope(AdapterInput::new(
        FirmwareSource::DeviceTree,
        source_instance,
        0x81,
        &buf,
    ))
    .unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::ExternalSystemMap,
        InterruptTimerMode::Foundational,
        freq_policy,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 64, 16, 16, 16>(
        FragmentId::new(2),
        &env,
        cfg,
        &empty_iommu_authority(),
    )
    .unwrap()
}

// ---------------------------------------------------------------------------
// RISC-V fixtures
// ---------------------------------------------------------------------------

fn riscv_acpi() -> SemanticOutAcpi {
    let mut madt = Vec::new();
    madt.extend_from_slice(&0u32.to_le_bytes());
    madt.extend_from_slice(&0u32.to_le_bytes());
    // hart 0, ACPI Processor UID 0, Enabled
    madt.extend(rintc(1, 0, 0));
    // hart 1, ACPI Processor UID 1, Enabled
    madt.extend(rintc(1, 1, 1));

    let facp = make_table(b"FACP", &[1]);
    let madt_t = make_table(b"APIC", &madt);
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
                bytes: &madt_t,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0x90, &rsdp);
    let cat = discover_acpi_tables::<_, 8>(input, &space).unwrap();
    let cfg = AcpiSemanticConfig::try_new(
        ArchitectureClass::RiscV64,
        0,
        InterruptTimerMode::Foundational,
        PciDmaMode::Disabled,
    )
    .unwrap();
    decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 64, 16, 16, 16>(
        FragmentId::new(1),
        &cat,
        cfg,
        &empty_iommu_authority(),
    )
    .unwrap()
}

fn riscv_dt() -> SemanticOutDtb {
    let mut strs = Strings::new();
    let a = strs.add(b"#address-cells");
    let z = strs.add(b"#size-cells");
    let d = strs.add(b"device_type");
    let r = strs.add(b"reg");
    let c = strs.add(b"compatible");
    let ic = strs.add(b"interrupt-controller");
    let cells = strs.add(b"#interrupt-cells");
    let tb = strs.add(b"timebase-frequency");
    let mut s = Vec::new();
    begin(&mut s, b"");
    prop(&mut s, a, &be32(1));
    prop(&mut s, z, &be32(1));
    begin(&mut s, b"cpus");
    prop(&mut s, a, &be32(1));
    prop(&mut s, z, &be32(0));
    prop(&mut s, tb, &be32(10_000_000));
    for hart in [0u32, 1] {
        let name = format!("cpu@{hart}");
        begin(&mut s, name.as_bytes());
        prop(&mut s, d, b"cpu\0");
        prop(&mut s, r, &be32(hart));
        begin(&mut s, b"interrupt-controller");
        prop(&mut s, c, b"riscv,cpu-intc\0");
        prop(&mut s, ic, &[]);
        prop(&mut s, cells, &be32(1));
        end_node(&mut s);
        end_node(&mut s);
    }
    end_node(&mut s);
    begin(&mut s, b"memory@0");
    prop(&mut s, d, b"memory\0");
    let mut reg = Vec::new();
    reg.extend_from_slice(&be32(0x8000_0000));
    reg.extend_from_slice(&be32(0x1000_0000));
    prop(&mut s, r, &reg);
    end_node(&mut s);
    end_node(&mut s);
    end_struct(&mut s);
    let buf = build_dtb(&s, &strs.buf, 0);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0x91, &buf)).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::RiscV64,
        DtbMemoryAuthority::ExternalSystemMap,
        InterruptTimerMode::Foundational,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 64, 16, 16, 16>(
        FragmentId::new(2),
        &env,
        cfg,
        &empty_iommu_authority(),
    )
    .unwrap()
}

// ---------------------------------------------------------------------------
// Fixture self-checks + local domain semantic equality
// ---------------------------------------------------------------------------

#[test]
fn riscv_fixtures_emit_matching_local_domain_semantics() {
    let acpi = riscv_acpi();
    let dt = riscv_dt();

    assert_eq!(acpi.decoder_report().cpus_emitted, 2);
    assert_eq!(acpi.decoder_report().local_interrupt_domains, 2);
    assert_eq!(acpi.decoder_report().global_interrupt_domains, 0);
    assert_eq!(acpi.decoder_report().timers_emitted, 0);

    assert_eq!(dt.decoder_report().cpus_emitted, 2);
    assert_eq!(dt.decoder_report().local_interrupt_domains, 2);
    assert_eq!(dt.decoder_report().global_interrupt_domains, 0);
    assert_eq!(dt.decoder_report().timers_emitted, 2);

    let acpi_cpus: Vec<_> = acpi
        .adapter()
        .fragment()
        .iter_nodes()
        .filter_map(|(_, n)| match n {
            PlatformNode::Cpu(c) => Some((
                c.hardware_id,
                c.logical_index,
                c.is_boot_cpu,
                c.architecture,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        acpi_cpus,
        vec![
            (0, 0, true, ArchitectureClass::RiscV64),
            (1, 1, false, ArchitectureClass::RiscV64),
        ]
    );

    let dt_mem = dt
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::MemoryRegion(_)))
        .count();
    // ExternalSystemMap: DT must not emit memory regions.
    assert_eq!(dt_mem, 0);

    let acpi_local = local_domain_forms_from_adapter_nodes(
        acpi.adapter().fragment().iter_nodes().map(|(_, n)| n),
    );
    let dt_local =
        local_domain_forms_from_adapter_nodes(dt.adapter().fragment().iter_nodes().map(|(_, n)| n));
    assert_eq!(acpi_local.len(), 2);
    assert_eq!(dt_local.len(), 2);
    assert_eq!(
        acpi_local, dt_local,
        "RISC-V local interrupt domains must share exact semantic form across ACPI RINTC and DT HLIC"
    );
    for form in &acpi_local {
        match form {
            SemanticNode::InterruptDomain {
                class,
                supports_edge,
                supports_level,
                supports_active_high,
                supports_active_low,
                msi_capable,
                ..
            } => {
                assert_eq!(*class, InterruptDomainClass::Local);
                assert!(!*supports_edge);
                assert!(*supports_level);
                assert!(*supports_active_high);
                assert!(!*supports_active_low);
                assert!(!*msi_capable);
            }
            other => panic!("expected local domain, got {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// RISC-V reconciliation + dual evidence
// ---------------------------------------------------------------------------

#[test]
fn riscv_acpi_dt_reuses_cpus_and_local_domains() {
    let acpi = riscv_acpi();
    let dt = riscv_dt();
    let base = empty_base(1);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let acpi_nodes = fragment_node_snapshot(acpi.adapter().fragment());
    let dt_nodes = fragment_node_snapshot(dt.adapter().fragment());
    let acpi_rel = fragment_relation_count(acpi.adapter().fragment());
    let dt_rel = fragment_relation_count(dt.adapter().fragment());

    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi.adapter().fragment()),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt.adapter().fragment()),
    ];
    let composed = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &inputs,
        GraphId::new(2),
        CompositionConflictPolicy::Reject,
    )
    .expect("RISC-V ACPI+DT composition must succeed");

    let g = composed.graph();
    let (cpus, domains, timers, _, mem) = count_kinds(g);
    assert_eq!(cpus, 2);
    assert_eq!(domains, 2, "only local domains; no global RISC-V domain");
    assert_eq!(timers, 2, "timers exclusively from DT");
    assert_eq!(mem, 0);

    let report = composed.report();
    assert!(report.fragment_nodes_reused > 0);
    // CPUs + local domains reused from second fragment.
    assert!(report.fragment_nodes_reused >= 4);
    assert_eq!(report.fragment_nodes_suppressed, 0);

    // Immutability of inputs.
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(
        fragment_node_snapshot(acpi.adapter().fragment()),
        acpi_nodes
    );
    assert_eq!(fragment_node_snapshot(dt.adapter().fragment()), dt_nodes);
    assert_eq!(fragment_relation_count(acpi.adapter().fragment()), acpi_rel);
    assert_eq!(fragment_relation_count(dt.adapter().fragment()), dt_rel);
}

#[test]
fn riscv_dual_firmware_evidence_is_preserved() {
    let acpi = riscv_acpi();
    let dt = riscv_dt();
    let base = empty_base(10);
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi.adapter().fragment()),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt.adapter().fragment()),
    ];
    let composed = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &inputs,
        GraphId::new(11),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let g = composed.graph();

    let fw_acpi = g
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::Acpi))
        .count();
    let fw_dt = g
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::DeviceTree))
        .count();
    assert!(fw_acpi >= 1, "ACPI FirmwareNodes must remain");
    assert!(fw_dt >= 1, "DT FirmwareNodes must remain");

    for (id, n) in g.iter_nodes() {
        match n {
            PlatformNode::Cpu(_) => {
                let sources = firmware_evidence_sources(g, id);
                assert!(
                    sources.contains(&FirmwareSource::Acpi),
                    "CPU must retain ACPI DescribedByFirmware"
                );
                assert!(
                    sources.contains(&FirmwareSource::DeviceTree),
                    "CPU must retain DT DescribedByFirmware"
                );
            }
            PlatformNode::InterruptDomain(d) if d.class == InterruptDomainClass::Local => {
                let sources = firmware_evidence_sources(g, id);
                assert!(
                    sources.contains(&FirmwareSource::Acpi),
                    "local domain must retain RINTC ACPI evidence"
                );
                assert!(
                    sources.contains(&FirmwareSource::DeviceTree),
                    "local domain must retain HLIC DT evidence"
                );
            }
            PlatformNode::Timer(_) => {
                let sources = firmware_evidence_sources(g, id);
                assert!(
                    sources.contains(&FirmwareSource::DeviceTree),
                    "timer evidence is DT (/cpus + HLIC)"
                );
                assert!(
                    !sources.contains(&FirmwareSource::Acpi),
                    "R5 does not emit ACPI RISC-V timers"
                );
            }
            _ => {}
        }
    }
    let _ = AdapterRelationKind::DescribedByFirmware;
}

// ---------------------------------------------------------------------------
// AArch64 portable reconciliation (existing contract)
// ---------------------------------------------------------------------------

#[test]
fn aarch64_acpi_dt_portable_reuses_domains_and_timers() {
    let acpi = aarch64_acpi();
    let dt = aarch64_dt(Some(100_000_000), TimerFrequencyPolicy::PortableUnknown, 0);
    assert_eq!(acpi.decoder_report().local_interrupt_domains, 2);
    assert_eq!(dt.decoder_report().local_interrupt_domains, 2);
    assert_eq!(acpi.decoder_report().global_interrupt_domains, 1);
    assert_eq!(dt.decoder_report().global_interrupt_domains, 1);
    // 2 kinds × 2 cpus
    assert_eq!(acpi.decoder_report().timers_emitted, 4);
    assert_eq!(dt.decoder_report().timers_emitted, 4);

    let base = empty_base(1);
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi.adapter().fragment()),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt.adapter().fragment()),
    ];
    let composed = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &inputs,
        GraphId::new(2),
        CompositionConflictPolicy::Reject,
    )
    .expect("portable composition must succeed");

    let g = composed.graph();
    let (cpus, domains, timers, _, _) = count_kinds(g);
    assert_eq!(cpus, 2);
    assert_eq!(domains, 3); // 2 local + 1 global reused
    assert_eq!(timers, 4); // reused
    assert!(composed.report().fragment_nodes_reused > 0);
}

// ---------------------------------------------------------------------------
// PreserveKnown conflict + atomicity
// ---------------------------------------------------------------------------

#[test]
fn preserve_known_frequency_conflicts() {
    let acpi = aarch64_acpi();
    let dt = aarch64_dt(Some(100_000_000), TimerFrequencyPolicy::PreserveKnown, 0);

    let base = empty_base(1);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let acpi_nodes = fragment_node_snapshot(acpi.adapter().fragment());
    let dt_nodes = fragment_node_snapshot(dt.adapter().fragment());
    let acpi_rel = fragment_relation_count(acpi.adapter().fragment());
    let dt_rel = fragment_relation_count(dt.adapter().fragment());

    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi.adapter().fragment()),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt.adapter().fragment()),
    ];
    let err = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &inputs,
        GraphId::new(2),
        CompositionConflictPolicy::Reject,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::CrossFragmentNodeConflict { .. }
    ));

    // Atomicity: base and fragments unchanged; no partial output returned.
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(
        fragment_node_snapshot(acpi.adapter().fragment()),
        acpi_nodes
    );
    assert_eq!(fragment_node_snapshot(dt.adapter().fragment()), dt_nodes);
    assert_eq!(fragment_relation_count(acpi.adapter().fragment()), acpi_rel);
    assert_eq!(fragment_relation_count(dt.adapter().fragment()), dt_rel);
}

// ---------------------------------------------------------------------------
// Dual firmware evidence (AArch64)
// ---------------------------------------------------------------------------

#[test]
fn described_by_firmware_from_both_sources_preserved() {
    let acpi = aarch64_acpi();
    let dt = aarch64_dt(None, TimerFrequencyPolicy::PortableUnknown, 0);
    let base = empty_base(1);
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi.adapter().fragment()),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt.adapter().fragment()),
    ];
    let composed = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &inputs,
        GraphId::new(3),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let described = composed
        .graph()
        .iter_relations()
        .filter(|r| r.kind == RelationKind::DescribedByFirmware)
        .count();
    assert!(described >= 4);
    let fw_acpi = composed
        .graph()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::Acpi))
        .count();
    let fw_dt = composed
        .graph()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::DeviceTree))
        .count();
    assert!(fw_acpi >= 1);
    assert!(fw_dt >= 1);
    let _ = AdapterRelationKind::DescribedByFirmware;
}

// ---------------------------------------------------------------------------
// SourceOrderKey provenance winner (AArch64)
// ---------------------------------------------------------------------------

fn compose_aarch64(
    acpi_order: SourceOrderKey,
    dt_order: SourceOrderKey,
    slice_acpi_first: bool,
    graph_id: u32,
) -> (
    PlatformGraph<512, 1024>,
    CompositionReport,
    SemanticOutAcpi,
    SemanticOutDtb,
) {
    let acpi = aarch64_acpi();
    let dt = aarch64_dt(None, TimerFrequencyPolicy::PortableUnknown, 0);
    let base = empty_base(graph_id.saturating_sub(1).max(1));
    let inputs = if slice_acpi_first {
        [
            FragmentCompositionInput::new(acpi_order, acpi.adapter().fragment()),
            FragmentCompositionInput::new(dt_order, dt.adapter().fragment()),
        ]
    } else {
        [
            FragmentCompositionInput::new(dt_order, dt.adapter().fragment()),
            FragmentCompositionInput::new(acpi_order, acpi.adapter().fragment()),
        ]
    };
    let composed = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &inputs,
        GraphId::new(graph_id),
        CompositionConflictPolicy::Reject,
    )
    .expect("AArch64 portable composition must succeed");
    (composed.graph().clone(), *composed.report(), acpi, dt)
}

fn assert_reused_semantic_provenance(
    g: &PlatformGraph<512, 1024>,
    expected_source: FirmwareSource,
    expected_instance: u32,
) {
    // Locate by semantic identity and check winner provenance on reused kinds.
    for (_, n) in g.iter_nodes() {
        match n {
            PlatformNode::Cpu(c) if c.hardware_id == 0 || c.hardware_id == 1 => {
                assert_eq!(c.provenance.source, expected_source);
                assert_eq!(c.provenance.source_instance, expected_instance);
            }
            PlatformNode::InterruptDomain(d) => {
                // Local domains 0/1 and global GIC are reused.
                assert_eq!(d.provenance.source, expected_source);
                assert_eq!(d.provenance.source_instance, expected_instance);
            }
            PlatformNode::Timer(t) => {
                // Non-secure physical + virtual (×2 CPUs).
                assert_eq!(t.provenance.source, expected_source);
                assert_eq!(t.provenance.source_instance, expected_instance);
            }
            _ => {}
        }
    }
}

#[test]
fn aarch64_acpi_first_controls_semantic_provenance() {
    let (g, report, acpi, dt) = compose_aarch64(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        20,
    );
    let (cpus, domains, timers, _, _) = count_kinds(&g);
    assert_eq!(cpus, 2);
    assert_eq!(domains, 3);
    assert_eq!(timers, 4);
    assert!(report.fragment_nodes_reused > 0);

    // ACPI AdapterInput source_instance = 0.
    assert_reused_semantic_provenance(&g, FirmwareSource::Acpi, 0);

    // DT firmware nodes + evidence still present.
    let fw_dt = g
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::DeviceTree))
        .count();
    assert!(fw_dt >= 1);
    let described_dt = g
        .iter_relations()
        .filter(|r| {
            r.kind == RelationKind::DescribedByFirmware
                && matches!(
                    g.get_node(r.target),
                    Ok(PlatformNode::Firmware(f)) if f.provenance.source == FirmwareSource::DeviceTree
                )
        })
        .count();
    assert!(described_dt >= 1);
    let _ = (acpi, dt);
}

#[test]
fn aarch64_dt_first_controls_semantic_provenance() {
    let (g_acpi_first, report_a, _, _) = compose_aarch64(
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        30,
    );
    let (g_dt_first, report_d, _, _) = compose_aarch64(
        SourceOrderKey::new(1, 0),
        SourceOrderKey::new(0, 0),
        true,
        31,
    );

    let (c1, d1, t1, _, _) = count_kinds(&g_acpi_first);
    let (c2, d2, t2, _, _) = count_kinds(&g_dt_first);
    assert_eq!((c1, d1, t1), (c2, d2, t2));
    assert_eq!((c2, d2, t2), (2, 3, 4));

    assert_reused_semantic_provenance(&g_dt_first, FirmwareSource::DeviceTree, 0);

    // ACPI evidence relations preserved under DT winner.
    let described_acpi = g_dt_first
        .iter_relations()
        .filter(|r| {
            r.kind == RelationKind::DescribedByFirmware
                && matches!(
                    g_dt_first.get_node(r.target),
                    Ok(PlatformNode::Firmware(f)) if f.provenance.source == FirmwareSource::Acpi
                )
        })
        .count();
    assert!(described_acpi >= 1);

    // Semantic equality ignoring provenance; reuse reports equivalent.
    let (cpus_a, dom_a, tim_a, rel_a) = collect_semantic_forms(&g_acpi_first);
    let (cpus_d, dom_d, tim_d, rel_d) = collect_semantic_forms(&g_dt_first);
    assert_eq!(cpus_a, cpus_d);
    assert_eq!(dom_a, dom_d);
    assert_eq!(tim_a, tim_d);
    assert_eq!(rel_a, rel_d);
    assert_eq!(
        report_a.fragment_nodes_reused,
        report_d.fragment_nodes_reused
    );
    assert_eq!(
        report_a.fragment_relations_reused,
        report_d.fragment_relations_reused
    );

    // Global dual firmware presence.
    for g in [&g_acpi_first, &g_dt_first] {
        let fw_acpi = g
            .iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::Acpi))
            .count();
        let fw_dt = g
            .iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::Firmware(f) if f.provenance.source == FirmwareSource::DeviceTree))
            .count();
        assert!(fw_acpi >= 1 && fw_dt >= 1);
    }
}

// ---------------------------------------------------------------------------
// Slice order independence of SourceOrderKey
// ---------------------------------------------------------------------------

#[test]
fn source_order_is_independent_of_input_slice_order() {
    let acpi = aarch64_acpi();
    let dt = aarch64_dt(None, TimerFrequencyPolicy::PortableUnknown, 0);
    let base = empty_base(40);

    let acpi_key = SourceOrderKey::new(0, 0);
    let dt_key = SourceOrderKey::new(1, 0);

    let slice_acpi_first = [
        FragmentCompositionInput::new(acpi_key, acpi.adapter().fragment()),
        FragmentCompositionInput::new(dt_key, dt.adapter().fragment()),
    ];
    let slice_dt_first = [
        FragmentCompositionInput::new(dt_key, dt.adapter().fragment()),
        FragmentCompositionInput::new(acpi_key, acpi.adapter().fragment()),
    ];

    let out_a = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &slice_acpi_first,
        GraphId::new(41),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let out_b = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &slice_dt_first,
        GraphId::new(42),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    // Same SourceOrderKey → same winner (ACPI), independent of slice order.
    assert_reused_semantic_provenance(out_a.graph(), FirmwareSource::Acpi, 0);
    assert_reused_semantic_provenance(out_b.graph(), FirmwareSource::Acpi, 0);

    // Same storage order of semantic forms.
    let forms_a: Vec<_> = out_a
        .graph()
        .iter_nodes()
        .map(|(_, n)| n.semantic_form())
        .collect();
    let forms_b: Vec<_> = out_b
        .graph()
        .iter_nodes()
        .map(|(_, n)| n.semantic_form())
        .collect();
    assert_eq!(forms_a, forms_b);

    // Same composition report.
    assert_eq!(out_a.report(), out_b.report());

    // Canonical semantic equality (ignores NodeId / GraphId).
    let snap_a = CanonicalSnapshot::from_graph(out_a.graph()).unwrap();
    let snap_b = CanonicalSnapshot::from_graph(out_b.graph()).unwrap();
    assert!(snap_a.semantically_eq(&snap_b));

    // Index entry order follows SourceOrderKey, not slice order.
    let ids_a: Vec<_> = out_a.fragments().iter().map(|e| e.order()).collect();
    let ids_b: Vec<_> = out_b.fragments().iter().map(|e| e.order()).collect();
    assert_eq!(ids_a, vec![acpi_key, dt_key]);
    assert_eq!(ids_b, vec![acpi_key, dt_key]);
}

// ---------------------------------------------------------------------------
// Idempotent reapplication
// ---------------------------------------------------------------------------

#[test]
fn interrupt_timer_composition_is_idempotent() {
    let acpi = aarch64_acpi();
    let dt = aarch64_dt(None, TimerFrequencyPolicy::PortableUnknown, 0);
    let base = empty_base(50);
    let base_before = CanonicalSnapshot::from_graph(&base).unwrap();
    let acpi_nodes = fragment_node_snapshot(acpi.adapter().fragment());
    let dt_nodes = fragment_node_snapshot(dt.adapter().fragment());
    let acpi_rel = fragment_relation_count(acpi.adapter().fragment());
    let dt_rel = fragment_relation_count(dt.adapter().fragment());

    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi.adapter().fragment()),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt.adapter().fragment()),
    ];

    // empty base + ACPI + DT → graph1
    let out1 = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        &base,
        &inputs,
        GraphId::new(51),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let graph1 = out1.graph();
    let graph1_before = CanonicalSnapshot::from_graph(graph1).unwrap();
    let (c1, d1, t1, f1, _) = count_kinds(graph1);

    // graph1 + same fragments → graph2 (distinct GraphId)
    let out2 = compose_fragments::<512, 1024, 256, 512, 512, 1024, 2>(
        graph1,
        &inputs,
        GraphId::new(52),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let report2 = out2.report();

    assert_eq!(
        report2.fragment_nodes_inserted, 0,
        "second application must insert zero semantic nodes"
    );
    assert_eq!(
        report2.fragment_relations_inserted, 0,
        "second application must insert zero relations"
    );
    assert!(report2.fragment_nodes_reused > 0);
    assert!(report2.fragment_relations_reused > 0);

    let (c2, d2, t2, f2, _) = count_kinds(out2.graph());
    assert_eq!((c1, d1, t1, f1), (c2, d2, t2, f2));

    let snap1 = CanonicalSnapshot::from_graph(graph1).unwrap();
    let snap2 = CanonicalSnapshot::from_graph(out2.graph()).unwrap();
    assert!(
        snap1.semantically_eq(&snap2),
        "idempotent reapplication must preserve semantic snapshot"
    );
    // graph1 itself unchanged by the second compose.
    assert_eq!(
        CanonicalSnapshot::from_graph(graph1).unwrap(),
        graph1_before
    );
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_before);
    assert_eq!(
        fragment_node_snapshot(acpi.adapter().fragment()),
        acpi_nodes
    );
    assert_eq!(fragment_node_snapshot(dt.adapter().fragment()), dt_nodes);
    assert_eq!(fragment_relation_count(acpi.adapter().fragment()), acpi_rel);
    assert_eq!(fragment_relation_count(dt.adapter().fragment()), dt_rel);

    // Distinct GraphIds.
    assert_ne!(out1.graph().graph_id(), out2.graph().graph_id());
}
