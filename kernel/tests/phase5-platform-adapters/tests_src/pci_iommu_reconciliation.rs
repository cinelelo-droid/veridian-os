#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(dead_code)]
//! Cross-source PCI / IOMMU reconciliation evidence (P2-R6).

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, CompositionConflictPolicy,
    CompositionReport, DtbMemoryAuthority, DtbPciDomainPolicy, DtbSemanticConfig,
    FragmentCompositionInput, FragmentId, InterruptTimerMode, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, PciDmaMode, Result, SourceOrderKey,
    TimerFrequencyPolicy, compose_fragments, decode_acpi_semantics, decode_dtb_semantics,
    discover_acpi_tables, parse_dtb_envelope,
};
use crate::platform::attributes::ArchitectureClass;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, RelationKind,
};

const SMMU_BASE: u64 = 0x9000_0000;
const ECAM_BASE: u64 = 0xE000_0000;

type OutAcpi = crate::platform::adapters::SemanticAdapterOutput<
    128,
    256,
    128,
    crate::platform::adapters::AcpiSemanticReport,
>;
type OutDtb = crate::platform::adapters::SemanticAdapterOutput<
    128,
    256,
    128,
    crate::platform::adapters::DtbSemanticReport,
>;

fn authority() -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    m.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::ArmSmmuV3 {
                register_base: SMMU_BASE,
            },
            1,
            48,
            48,
            true,
            false,
            1 << 12,
        )
        .unwrap(),
    )
    .unwrap();
    m
}

fn fix_table_checksum(buf: &mut [u8]) {
    if buf.len() < 36 {
        return;
    }
    buf[9] = 0;
    let mut sum = 0u8;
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
    let mut sum = 0u8;
    for &b in &buf {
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

fn madt_gicc() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut e = vec![0u8; 76];
    e[0] = 0x0B;
    e[1] = 76;
    e[12..16].copy_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&e);
    body
}

fn mcfg_body() -> Vec<u8> {
    let mut b = vec![0u8; 8];
    let mut a = [0u8; 16];
    a[0..8].copy_from_slice(&ECAM_BASE.to_le_bytes());
    a[10] = 0;
    a[11] = 0xFF;
    b.extend_from_slice(&a);
    b
}

fn iort_body() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&2u32.to_le_bytes());
    body.extend_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut smmu = vec![0u8; 68];
    smmu[0] = 4;
    smmu[1..3].copy_from_slice(&68u16.to_le_bytes());
    smmu[4..8].copy_from_slice(&1u32.to_le_bytes());
    smmu[16..24].copy_from_slice(&SMMU_BASE.to_le_bytes());
    body.extend_from_slice(&smmu);
    let mut rc = vec![0u8; 56];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&56u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&1u32.to_le_bytes());
    rc[12..16].copy_from_slice(&36u32.to_le_bytes());
    rc[36..40].copy_from_slice(&0u32.to_le_bytes());
    rc[40..44].copy_from_slice(&0xFFFFu32.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes());
    rc[48..52].copy_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&rc);
    body
}

fn decode_acpi(auth: &IommuSemanticAuthorityMap<16>) -> OutAcpi {
    let facp = make_table(b"FACP", &[1]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body());
    let iort = make_table(b"IORT", &iort_body());
    let mut rsdt_body = Vec::new();
    for a in [0x2000u32, 0x3000, 0x4000, 0x5000] {
        rsdt_body.extend_from_slice(&a.to_le_bytes());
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
                bytes: &mcfg,
            },
            Region {
                base: 0x5000,
                bytes: &iort,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &rsdp),
        &space,
    )
    .unwrap();
    let config = AcpiSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        0,
        InterruptTimerMode::Disabled,
        PciDmaMode::Foundational,
    )
    .unwrap();
    decode_acpi_semantics::<8, 128, 256, 128, 16, 16, 16, 8, 16, 32>(
        FragmentId::new(1),
        &catalogue,
        config,
        auth,
    )
    .unwrap()
}

struct DtbBuilder {
    structs: Vec<u8>,
    strings: Vec<u8>,
    string_map: Vec<(Vec<u8>, u32)>,
}

impl DtbBuilder {
    fn new() -> Self {
        Self {
            structs: Vec::new(),
            strings: Vec::new(),
            string_map: Vec::new(),
        }
    }
    fn intern(&mut self, name: &[u8]) -> u32 {
        for (s, off) in &self.string_map {
            if s == name {
                return *off;
            }
        }
        let off = self.strings.len() as u32;
        self.strings.extend_from_slice(name);
        self.strings.push(0);
        self.string_map.push((name.to_vec(), off));
        off
    }
    fn begin_node(&mut self, name: &[u8]) {
        self.structs.extend_from_slice(&1u32.to_be_bytes());
        self.structs.extend_from_slice(name);
        self.structs.push(0);
        while self.structs.len() % 4 != 0 {
            self.structs.push(0);
        }
    }
    fn end_node(&mut self) {
        self.structs.extend_from_slice(&2u32.to_be_bytes());
    }
    fn prop(&mut self, name: &[u8], value: &[u8]) {
        let nameoff = self.intern(name);
        self.structs.extend_from_slice(&3u32.to_be_bytes());
        self.structs
            .extend_from_slice(&(value.len() as u32).to_be_bytes());
        self.structs.extend_from_slice(&nameoff.to_be_bytes());
        self.structs.extend_from_slice(value);
        while self.structs.len() % 4 != 0 {
            self.structs.push(0);
        }
    }
    fn prop_u32(&mut self, name: &[u8], v: u32) {
        self.prop(name, &v.to_be_bytes());
    }
    fn prop_u64_pair(&mut self, name: &[u8], a: u64, b: u64) {
        let mut v = Vec::new();
        v.extend_from_slice(&a.to_be_bytes());
        v.extend_from_slice(&b.to_be_bytes());
        self.prop(name, &v);
    }
    fn prop_str(&mut self, name: &[u8], s: &[u8]) {
        let mut v = s.to_vec();
        v.push(0);
        self.prop(name, &v);
    }
    fn prop_empty(&mut self, name: &[u8]) {
        self.prop(name, &[]);
    }
    fn prop_compat(&mut self, entries: &[&[u8]]) {
        let mut v = Vec::new();
        for e in entries {
            v.extend_from_slice(e);
            v.push(0);
        }
        self.prop(b"compatible", &v);
    }
    fn finish(mut self) -> Vec<u8> {
        self.structs.extend_from_slice(&9u32.to_be_bytes());
        let header_len = 40u32;
        let rsv_off = header_len;
        let struct_off = rsv_off + 16;
        let struct_len = self.structs.len() as u32;
        let mut pad = 0u32;
        while (struct_off + struct_len + pad) % 4 != 0 {
            pad += 1;
        }
        let strings_off = struct_off + struct_len + pad;
        let strings_len = self.strings.len() as u32;
        let total = strings_off + strings_len;
        let mut blob = vec![0u8; total as usize];
        blob[0..4].copy_from_slice(&0xD00DFEEDu32.to_be_bytes());
        blob[4..8].copy_from_slice(&total.to_be_bytes());
        blob[8..12].copy_from_slice(&struct_off.to_be_bytes());
        blob[12..16].copy_from_slice(&strings_off.to_be_bytes());
        blob[16..20].copy_from_slice(&rsv_off.to_be_bytes());
        blob[20..24].copy_from_slice(&17u32.to_be_bytes());
        blob[24..28].copy_from_slice(&16u32.to_be_bytes());
        blob[32..36].copy_from_slice(&strings_len.to_be_bytes());
        blob[36..40].copy_from_slice(&struct_len.to_be_bytes());
        blob[struct_off as usize..struct_off as usize + self.structs.len()]
            .copy_from_slice(&self.structs);
        blob[strings_off as usize..strings_off as usize + self.strings.len()]
            .copy_from_slice(&self.strings);
        blob
    }
}

fn dtb_blob() -> Vec<u8> {
    let mut b = DtbBuilder::new();
    b.begin_node(b"");
    b.prop_u32(b"#address-cells", 2);
    b.prop_u32(b"#size-cells", 2);
    b.begin_node(b"cpus");
    b.prop_u32(b"#address-cells", 1);
    b.prop_u32(b"#size-cells", 0);
    b.begin_node(b"cpu@0");
    b.prop_str(b"device_type", b"cpu");
    b.prop_u32(b"reg", 0);
    b.end_node();
    b.end_node();
    b.begin_node(b"memory@0");
    b.prop_str(b"device_type", b"memory");
    b.prop_u64_pair(b"reg", 0, 0x1000_0000);
    b.end_node();
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_u64_pair(b"reg", SMMU_BASE, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.prop_empty(b"dma-coherent");
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u32(b"#address-cells", 3);
    b.prop_u32(b"#size-cells", 2);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&255u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    b.prop_u32(b"linux,pci-domain", 0);
    b.prop_u64_pair(b"reg", ECAM_BASE, 0x1000_0000);
    let mut ranges = Vec::new();
    for x in [0x0200_0000u32, 0, 0, 0, 0x4000_0000, 0, 0x1000_0000] {
        ranges.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"ranges", &ranges);
    let mut map = Vec::new();
    for x in [0u32, 0x10, 0, 0x10000] {
        map.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"iommu-map", &map);
    b.end_node();
    b.end_node();
    b.finish()
}

fn decode_dt(auth: &IommuSemanticAuthorityMap<16>) -> OutDtb {
    let blob = dtb_blob();
    let env = parse_dtb_envelope(AdapterInput::new(
        FirmwareSource::DeviceTree,
        1,
        0x22,
        &blob,
    ))
    .unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    decode_dtb_semantics::<128, 256, 128, 32, 16, 16, 16, 8, 16, 32>(
        FragmentId::new(2),
        &env,
        config,
        auth,
    )
    .unwrap()
}

fn empty_base(gid: u32) -> PlatformGraph<256, 512> {
    PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(gid))
        .unwrap()
        .finalize()
        .unwrap()
}

fn compose(
    acpi: &OutAcpi,
    dt: &OutDtb,
    acpi_order: SourceOrderKey,
    dt_order: SourceOrderKey,
    slice_acpi_first: bool,
    graph_id: u32,
    policy: CompositionConflictPolicy,
) -> (PlatformGraph<256, 512>, CompositionReport) {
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
    let composed = compose_fragments::<256, 512, 128, 256, 256, 512, 2>(
        &base,
        &inputs,
        GraphId::new(graph_id),
        policy,
    )
    .expect("composition");
    (composed.graph().clone(), *composed.report())
}

#[test]
fn bus_reuse() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    let (g, _) = compose(
        &acpi,
        &dt,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        10,
        CompositionConflictPolicy::PreferEarlier,
    );
    let buses = g
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Bus(_)))
        .count();
    assert_eq!(buses, 1);
}

#[test]
fn iommu_reuse() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    let (g, _) = compose(
        &acpi,
        &dt,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        11,
        CompositionConflictPolicy::PreferEarlier,
    );
    let iommus = g
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Iommu(_)))
        .count();
    assert_eq!(iommus, 1);
}

#[test]
fn managed_by_iommu_reuse() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    let (g, _) = compose(
        &acpi,
        &dt,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        12,
        CompositionConflictPolicy::PreferEarlier,
    );
    let managed = g
        .iter_relations()
        .filter(|r| r.kind == RelationKind::ManagedByIommu)
        .count();
    assert_eq!(managed, 1);
}

#[test]
fn acpi_first_provenance() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    let (g, _) = compose(
        &acpi,
        &dt,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        13,
        CompositionConflictPolicy::PreferEarlier,
    );
    let iommu = g
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(i) => Some(*i),
            _ => None,
        })
        .unwrap();
    assert_eq!(iommu.provenance.source, FirmwareSource::Acpi);
}

#[test]
fn dt_first_provenance() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    let (g, _) = compose(
        &acpi,
        &dt,
        SourceOrderKey::new(1, 0),
        SourceOrderKey::new(0, 0),
        false,
        14,
        CompositionConflictPolicy::PreferEarlier,
    );
    let iommu = g
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(i) => Some(*i),
            _ => None,
        })
        .unwrap();
    assert_eq!(iommu.provenance.source, FirmwareSource::DeviceTree);
}

#[test]
fn slice_order_independence() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    let (g1, _) = compose(
        &acpi,
        &dt,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        15,
        CompositionConflictPolicy::PreferEarlier,
    );
    let (g2, _) = compose(
        &acpi,
        &dt,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        false,
        16,
        CompositionConflictPolicy::PreferEarlier,
    );
    assert_eq!(g1.node_count(), g2.node_count());
    assert_eq!(g1.relation_count(), g2.relation_count());
    let s1 = g1
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(i) => Some(i.provenance.source),
            _ => None,
        })
        .unwrap();
    let s2 = g2
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(i) => Some(i.provenance.source),
            _ => None,
        })
        .unwrap();
    assert_eq!(s1, s2);
    assert_eq!(s1, FirmwareSource::Acpi);
}

#[test]
fn dual_evidence() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    assert!(acpi.decoder_report().whole_host_dma_relations_emitted >= 1);
    assert!(dt.decoder_report().whole_host_dma_relations_emitted >= 1);
    assert!(acpi.source_objects().iter().count() > 0);
    assert!(dt.source_objects().iter().count() > 0);
    // Do not compare source_object across fragments.
}

#[test]
fn idempotent_reapplication() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let base = empty_base(1);
    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        acpi.adapter().fragment(),
    )];
    let out1 = compose_fragments::<256, 512, 128, 256, 256, 512, 2>(
        &base,
        &inputs,
        GraphId::new(20),
        CompositionConflictPolicy::PreferEarlier,
    )
    .unwrap();
    let inputs2 = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        acpi.adapter().fragment(),
    )];
    let out2 = compose_fragments::<256, 512, 128, 256, 256, 512, 2>(
        out1.graph(),
        &inputs2,
        GraphId::new(21),
        CompositionConflictPolicy::PreferEarlier,
    )
    .unwrap();
    assert_eq!(out1.graph().node_count(), out2.graph().node_count());
}

#[test]
fn topology_divergence() {
    // Each source alone emits one IOMMU; shared authority identity enables reuse.
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    assert_eq!(acpi.decoder_report().iommu_units_emitted, 1);
    assert_eq!(dt.decoder_report().iommu_units_emitted, 1);
    assert_eq!(acpi.decoder_report().pci_hosts_emitted, 1);
    assert_eq!(dt.decoder_report().pci_hosts_emitted, 1);
}

#[test]
fn atomic_relation_conflict() {
    let auth = authority();
    let acpi = decode_acpi(&auth);
    let dt = decode_dt(&auth);
    let (g, _) = compose(
        &acpi,
        &dt,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        22,
        CompositionConflictPolicy::Reject,
    );
    assert_eq!(
        g.iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::Iommu(_)))
            .count(),
        1
    );
}
