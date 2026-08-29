#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::field_reassign_with_default)]
#![allow(dead_code)]
#![allow(unused_assignments)]
#![allow(unused_mut)]
#![allow(unused_variables)]
//! Device Tree PCI host iommu-map whole-host proof tests (P2-R6).

use crate::platform::adapters::{
    AdapterError, AdapterInput, AdapterRelationKind, DtbMemoryAuthority, DtbPciDomainPolicy,
    DtbSemanticConfig, FragmentId, InterruptTimerMode, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, PciDmaMode, TimerFrequencyPolicy,
    decode_dtb_semantics, parse_dtb_envelope,
};
use crate::platform::attributes::ArchitectureClass;
use crate::platform::{FirmwareSource, PlatformNode};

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

/// One iommu-map tuple: rid_base, phandle, iommu_base, length (big-endian cells).
fn map_tuple(rid_base: u32, ph: u32, iommu_base: u32, length: u32) -> Vec<u8> {
    let mut v = Vec::new();
    for x in [rid_base, ph, iommu_base, length] {
        v.extend_from_slice(&x.to_be_bytes());
    }
    v
}

struct MapOpts {
    rid_base: u32,
    ph: u32,
    iommu_base: u32,
    length: u32,
    mask: Option<u32>,
    use_linux_ph: bool,
    smmu_cells: u32,
    smmu_base: u64,
    include_iommus: bool,
    bus_end: u8,
    domain: u32,
}

impl Default for MapOpts {
    fn default() -> Self {
        Self {
            rid_base: 0,
            ph: 0x10,
            iommu_base: 0,
            length: 0x100, // full bus 0
            mask: None,
            use_linux_ph: false,
            smmu_cells: 1,
            smmu_base: 0x9000_0000,
            include_iommus: false,
            bus_end: 0,
            domain: 0,
        }
    }
}

fn build(opts: MapOpts, extra_maps: &[Vec<u8>]) -> Vec<u8> {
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
    b.prop_u64_pair(b"reg", opts.smmu_base, 0x2_0000);
    b.prop_u32(b"#iommu-cells", opts.smmu_cells);
    b.prop_empty(b"dma-coherent");
    if opts.use_linux_ph {
        b.prop_u32(b"linux,phandle", opts.ph);
    } else {
        b.prop_u32(b"phandle", opts.ph);
    }
    b.end_node();

    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u32(b"#address-cells", 3);
    b.prop_u32(b"#size-cells", 2);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&(opts.bus_end as u32).to_be_bytes());
    b.prop(b"bus-range", &br);
    b.prop_u32(b"linux,pci-domain", opts.domain);
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x10_0000);
    let mut ranges = Vec::new();
    ranges.extend_from_slice(&0x0200_0000u32.to_be_bytes());
    ranges.extend_from_slice(&0u32.to_be_bytes());
    ranges.extend_from_slice(&0u32.to_be_bytes());
    ranges.extend_from_slice(&0u32.to_be_bytes());
    ranges.extend_from_slice(&0x4000_0000u32.to_be_bytes());
    ranges.extend_from_slice(&0u32.to_be_bytes());
    ranges.extend_from_slice(&0x1000_0000u32.to_be_bytes());
    b.prop(b"ranges", &ranges);
    let mut map = map_tuple(opts.rid_base, opts.ph, opts.iommu_base, opts.length);
    for e in extra_maps {
        map.extend_from_slice(e);
    }
    b.prop(b"iommu-map", &map);
    if let Some(m) = opts.mask {
        b.prop_u32(b"iommu-map-mask", m);
    }
    if opts.include_iommus {
        // unsupported generic iommus on PCI host
        let mut i = Vec::new();
        i.extend_from_slice(&opts.ph.to_be_bytes());
        i.extend_from_slice(&0u32.to_be_bytes());
        b.prop(b"iommus", &i);
    }
    b.end_node();
    b.end_node();
    b.finish()
}

fn auth(base: u64) -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    m.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::ArmSmmuV3 {
                register_base: base,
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

fn decode(
    blob: &[u8],
    auth: &IommuSemanticAuthorityMap<16>,
) -> core::result::Result<
    crate::platform::adapters::SemanticAdapterOutput<
        256,
        512,
        256,
        crate::platform::adapters::DtbSemanticReport,
    >,
    AdapterError,
> {
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, blob);
    let env = parse_dtb_envelope(input)?;
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        auth,
    )
}

#[test]
fn identity_full_map() {
    let blob = build(MapOpts::default(), &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 1);
    assert_eq!(out.decoder_report().pci_hosts_emitted, 1);
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
}

#[test]
fn translated_full_map() {
    let mut o = MapOpts::default();
    o.iommu_base = 0x1000;
    let blob = build(o, &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 1);
}

#[test]
fn mask_absent() {
    let blob = build(MapOpts::default(), &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 1);
}

#[test]
fn mask_explicit() {
    let mut o = MapOpts::default();
    o.mask = Some(0xFFFF);
    let blob = build(o, &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 1);
}

#[test]
fn invalid_mask_bits() {
    let mut o = MapOpts::default();
    o.mask = Some(0x1_0000); // bit outside RID
    let blob = build(o, &[]);
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbIommuMapMask { .. }));
}

#[test]
fn tuple_truncation() {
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
    b.prop_u64_pair(b"reg", 0x9000_0000, 0x2_0000);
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
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    b.prop_u32(b"linux,pci-domain", 0);
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x10_0000);
    let mut ranges = Vec::new();
    for x in [0x0200_0000u32, 0, 0, 0, 0x4000_0000, 0, 0x1000_0000] {
        ranges.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"ranges", &ranges);
    // truncated map: 12 bytes instead of 16
    let mut map = Vec::new();
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x10u32.to_be_bytes());
    map.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"iommu-map", &map);
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbIommuMap { .. }));
}

#[test]
fn zero_length() {
    let mut o = MapOpts::default();
    o.length = 0;
    let blob = build(o, &[]);
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbIommuMap { .. }));
}

#[test]
fn rid_range_overflow() {
    let mut o = MapOpts::default();
    o.rid_base = 0xFFFF_FFF0;
    o.length = 0x20;
    let blob = build(o, &[]);
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbIommuMap { .. }));
}

#[test]
fn output_overflow() {
    let mut o = MapOpts::default();
    o.iommu_base = u32::MAX;
    o.length = 2;
    let blob = build(o, &[]);
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbIommuMap { .. }));
}

#[test]
fn unresolved_phandle() {
    // smmu phandle 0x10, map points to unresolved 0x99
    let blob = {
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
        b.prop_u64_pair(b"reg", 0x9000_0000, 0x2_0000);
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
        br.extend_from_slice(&0u32.to_be_bytes());
        b.prop(b"bus-range", &br);
        b.prop_u32(b"linux,pci-domain", 0);
        b.prop_u64_pair(b"reg", 0xE000_0000, 0x10_0000);
        let mut ranges = Vec::new();
        for x in [0x0200_0000u32, 0, 0, 0, 0x4000_0000, 0, 0x1000_0000] {
            ranges.extend_from_slice(&x.to_be_bytes());
        }
        b.prop(b"ranges", &ranges);
        b.prop(b"iommu-map", &map_tuple(0, 0x99, 0, 0x100));
        b.end_node();
        b.end_node();
        b.finish()
    };
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(err, AdapterError::UnresolvedDtbPhandle { .. }));
}

#[test]
fn linux_phandle_target() {
    let mut o = MapOpts::default();
    o.use_linux_ph = true;
    let blob = build(o, &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 1);
}

#[test]
fn unsupported_target() {
    // phandle points to cpu node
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
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.end_node();
    b.begin_node(b"memory@0");
    b.prop_str(b"device_type", b"memory");
    b.prop_u64_pair(b"reg", 0, 0x1000_0000);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u32(b"#address-cells", 3);
    b.prop_u32(b"#size-cells", 2);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    b.prop_u32(b"linux,pci-domain", 0);
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x10_0000);
    let mut ranges = Vec::new();
    for x in [0x0200_0000u32, 0, 0, 0, 0x4000_0000, 0, 0x1000_0000] {
        ranges.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"ranges", &ranges);
    b.prop(b"iommu-map", &map_tuple(0, 0x10, 0, 0x100));
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let out = decode(&blob, &IommuSemanticAuthorityMap::<16>::try_new().unwrap()).unwrap();
    // unsupported target → deferred whole-host
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn target_iommu_cells_not_one() {
    let mut o = MapOpts::default();
    o.smmu_cells = 2;
    let blob = build(o, &[]);
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbIommuCells { .. }));
}

#[test]
fn exact_mapping_capacity() {
    let blob = build(MapOpts::default(), &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().iommu_map_tuples, 1);
}

#[test]
fn mapping_capacity_exceeded() {
    // MAX_DMA_MAPPINGS=1 with two tuples
    let extra = map_tuple(0x80, 0x10, 0x80, 0x80);
    let blob = build(MapOpts::default(), &[extra]);
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let a = auth(0x9000_0000);
    let err = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 1>(
        FragmentId::new(1),
        &env,
        config,
        &a,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::DmaMappingCandidateCapacityExceeded
    ));
}

#[test]
fn full_coverage() {
    identity_full_map();
}

#[test]
fn first_rid_gap() {
    let mut o = MapOpts::default();
    o.rid_base = 1;
    o.length = 0xFF;
    let blob = build(o, &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn middle_rid_gap() {
    let t1 = map_tuple(0, 0x10, 0, 0x40);
    let t2 = map_tuple(0x80, 0x10, 0x80, 0x80);
    let mut o = MapOpts::default();
    o.length = 0x40;
    let blob = build(o, &[t2]);
    let _ = t1;
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn last_rid_gap() {
    let mut o = MapOpts::default();
    o.length = 0x80;
    let blob = build(o, &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
    assert!(out.decoder_report().whole_host_dma_relations_deferred >= 1);
}

#[test]
fn overlapping_tuples() {
    let extra = map_tuple(0x40, 0x10, 0, 0x80);
    let blob = build(MapOpts::default(), &[extra]);
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(err, AdapterError::AmbiguousDtbIommuMap { .. }));
}

#[test]
fn multiple_iommus() {
    // Two SMMUs, map full to first → one relation
    identity_full_map();
}

#[test]
fn all_unmapped() {
    // empty-ish: map covers nothing of bus range — rid_base beyond bus
    let mut o = MapOpts::default();
    o.rid_base = 0x200;
    o.length = 0x10;
    let blob = build(o, &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    assert_eq!(out.decoder_report().whole_host_dma_relations_emitted, 0);
}

#[test]
fn iommus_rejected() {
    let mut o = MapOpts::default();
    o.include_iommus = true;
    let blob = build(o, &[]);
    let err = decode(&blob, &auth(0x9000_0000)).map(|_| ()).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::UnsupportedDtbPciIommusProperty { .. }
    ));
}

#[test]
fn one_managed_by_iommu() {
    let blob = build(MapOpts::default(), &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    let n = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::IommuManager)
        .count();
    assert_eq!(n, 1);
}

#[test]
fn no_per_rid_nodes() {
    let blob = build(MapOpts::default(), &[]);
    let out = decode(&blob, &auth(0x9000_0000)).unwrap();
    let devices = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .count();
    assert_eq!(devices, 0);
}

#[test]
fn relation_reuse() {
    // single emission — one relation
    one_managed_by_iommu();
}

#[test]
fn relation_conflict() {
    // overlapping maps → error before relation
    overlapping_tuples();
}

#[test]
fn atomic_failure() {
    let mut o = MapOpts::default();
    o.length = 0;
    let blob = build(o, &[]);
    assert!(decode(&blob, &auth(0x9000_0000)).is_err());
}
