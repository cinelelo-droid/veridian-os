#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::field_reassign_with_default)]
#![allow(clippy::too_many_arguments)]
#![allow(dead_code)]
#![allow(unused_assignments)]
#![allow(unused_mut)]
#![allow(unused_variables)]
//! Device Tree per-device PCI IOMMU routing tests (P2-R8-A).

use crate::platform::adapters::{
    AdapterError, AdapterInput, AdapterRelationKind, DtbMemoryAuthority, DtbPciDeviceRoutingConfig,
    DtbPciDomainPolicy, DtbSemanticConfig, DtbSemanticPropertyKind, FragmentId, InterruptTimerMode,
    IommuPhysicalLocator, IommuSemanticAuthorityMap, IommuSemanticDescriptor, PciConfigLayout,
    PciDeviceRoutingMode, PciDmaMode, PciLocation, TimerFrequencyPolicy, decode_dtb_semantics,
    parse_dtb_envelope, pci_host_bus_id, resolve_dtb_pci_device_iommu,
};
use crate::platform::attributes::{
    ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass,
};
use crate::platform::node::{BusNode, DeviceNode};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

// ---------------------------------------------------------------------------
// DTB builder (from dtb_pci_iommu fixtures)
// ---------------------------------------------------------------------------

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
    fn prop_u32_pair(&mut self, name: &[u8], a: u32, b: u32) {
        let mut v = Vec::new();
        v.extend_from_slice(&a.to_be_bytes());
        v.extend_from_slice(&b.to_be_bytes());
        self.prop(name, &v);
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

// ---------------------------------------------------------------------------
// Fixture options
// ---------------------------------------------------------------------------

struct MapOpts {
    rid_base: u32,
    ph: u32,
    iommu_base: u32,
    length: u32,
    mask: Option<u32>,
    use_linux_ph: bool,
    both_phandles: Option<(u32, u32)>, // (phandle, linux,phandle)
    smmu_cells: Option<u32>,           // None = omit #iommu-cells
    smmu_base: u64,
    bus_end: u8,
    domain: Option<u32>,
    include_domain: bool,
    dma_coherent: bool,
    nest_depth: usize, // extra ignored nesting under root (depth chain)
    extra_sibling_nodes: usize,
}

impl Default for MapOpts {
    fn default() -> Self {
        Self {
            rid_base: 0,
            ph: 0x10,
            iommu_base: 0,
            length: 0x100, // full bus 0 RIDs
            mask: None,
            use_linux_ph: false,
            both_phandles: None,
            smmu_cells: Some(1),
            smmu_base: 0x9000_0000,
            bus_end: 0,
            domain: Some(0),
            include_domain: true,
            dma_coherent: true,
            nest_depth: 0,
            extra_sibling_nodes: 0,
        }
    }
}

fn append_pcie_host(
    b: &mut DtbBuilder,
    opts: &MapOpts,
    name: &[u8],
    reg_base: u64,
    domain: u32,
    bus_end: u8,
    map: &[u8],
    mask: Option<u32>,
) {
    b.begin_node(name);
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u32(b"#address-cells", 3);
    b.prop_u32(b"#size-cells", 2);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&(bus_end as u32).to_be_bytes());
    b.prop(b"bus-range", &br);
    if opts.include_domain {
        b.prop_u32(b"linux,pci-domain", domain);
    }
    b.prop_u64_pair(b"reg", reg_base, 0x10_0000);
    let mut ranges = Vec::new();
    for x in [0x0200_0000u32, 0, 0, 0, 0x4000_0000, 0, 0x1000_0000] {
        ranges.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"ranges", &ranges);
    b.prop(b"iommu-map", map);
    if let Some(m) = mask {
        b.prop_u32(b"iommu-map-mask", m);
    }
    b.end_node();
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

    // Optional nested ignored chain under root for depth/capacity tests.
    for i in 1..=opts.nest_depth {
        let name = format!("ignored-{i}");
        b.begin_node(name.as_bytes());
    }
    for _ in 0..opts.nest_depth {
        b.end_node();
    }

    for i in 0..opts.extra_sibling_nodes {
        let name = format!("extra-{i}");
        b.begin_node(name.as_bytes());
        b.end_node();
    }

    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_u64_pair(b"reg", opts.smmu_base, 0x2_0000);
    if let Some(cells) = opts.smmu_cells {
        b.prop_u32(b"#iommu-cells", cells);
    }
    if opts.dma_coherent {
        b.prop_empty(b"dma-coherent");
    }
    match opts.both_phandles {
        Some((ph, linux_ph)) => {
            b.prop_u32(b"phandle", ph);
            b.prop_u32(b"linux,phandle", linux_ph);
        }
        None if opts.use_linux_ph => {
            b.prop_u32(b"linux,phandle", opts.ph);
        }
        None => {
            b.prop_u32(b"phandle", opts.ph);
        }
    }
    b.end_node();

    let mut map = map_tuple(opts.rid_base, opts.ph, opts.iommu_base, opts.length);
    for e in extra_maps {
        map.extend_from_slice(e);
    }
    let domain = opts.domain.unwrap_or(0);
    append_pcie_host(
        &mut b,
        &opts,
        b"pcie@e0000000",
        0xE000_0000,
        domain,
        opts.bus_end,
        &map,
        opts.mask,
    );

    b.end_node();
    b.finish()
}

/// Valid baseline used when the resolve envelope must fail independently of R6.
fn good_blob() -> Vec<u8> {
    build(MapOpts::default(), &[])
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

fn auth_with_coherency(base: u64, coherent: bool) -> IommuSemanticAuthorityMap<16> {
    let mut m = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    m.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::ArmSmmuV3 {
                register_base: base,
            },
            1,
            48,
            48,
            coherent,
            false,
            1 << 12,
        )
        .unwrap(),
    )
    .unwrap();
    m
}

type R6Out = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::DtbSemanticReport,
>;

fn decode(
    blob: &[u8],
    authority: &IommuSemanticAuthorityMap<16>,
    domain_policy: DtbPciDomainPolicy,
) -> core::result::Result<R6Out, AdapterError> {
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, blob);
    let env = parse_dtb_envelope(input)?;
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Foundational,
        domain_policy,
    )
    .unwrap();
    decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        authority,
    )
}

fn empty_base() -> PlatformGraph<256, 512> {
    PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(1))
        .unwrap()
        .finalize()
        .unwrap()
}

fn base_with_devices(locs: &[PciLocation]) -> PlatformGraph<32, 64> {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(2)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap(),
        class: BusClass::Pci,
        addressing_domain: locs.first().map(|l| l.segment()).unwrap_or(0),
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::DeviceTree,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    for (i, loc) in locs.iter().enumerate() {
        b.add_node(PlatformNode::Device(DeviceNode {
            class: DeviceClass::Network,
            vendor_id: Some(0x8086),
            device_id: Some(0x1000),
            revision: Some(0),
            locator: loc.locator(),
            capabilities: DeviceCapabilities::from_bits(0),
            provenance: Provenance {
                source: FirmwareSource::PciEnumeration,
                source_instance: 1,
                source_object: (i as u64) + 2,
            },
        }))
        .unwrap();
    }
    b.finalize().unwrap()
}

fn base_with(loc: PciLocation) -> PlatformGraph<32, 64> {
    base_with_devices(&[loc])
}

fn default_loc() -> PciLocation {
    // RID = (0 << 8) | (1 << 3) | 0 = 0x0008
    PciLocation::try_new(0, 0, 1, 0).unwrap()
}

fn routing_config(mode: PciDeviceRoutingMode) -> DtbPciDeviceRoutingConfig {
    DtbPciDeviceRoutingConfig::new(
        ArchitectureClass::Aarch64,
        mode,
        DtbPciDomainPolicy::RequireExplicit,
    )
}

/// Compose R6 fragment + DeviceNodes so external endpoints exist on the base.
fn base_from_r6_with_devices(r6: &R6Out, locs: &[PciLocation]) -> PlatformGraph<256, 512> {
    use crate::platform::adapters::{AdapterFragmentBuilder, merge_fragment};
    let empty = PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(1))
        .unwrap()
        .finalize()
        .unwrap();
    let r6_merged = merge_fragment::<256, 512, 256, 512, 256, 512>(
        &empty,
        r6.adapter().fragment(),
        GraphId::new(2),
    )
    .unwrap();
    let mut dev_b = AdapterFragmentBuilder::<32, 4>::try_new(
        FragmentId::new(50),
        FirmwareSource::PciEnumeration,
        1,
    )
    .unwrap();
    for (i, loc) in locs.iter().enumerate() {
        dev_b
            .add_node(PlatformNode::Device(DeviceNode {
                class: DeviceClass::Network,
                vendor_id: Some(0x8086),
                device_id: Some(0x1000),
                revision: Some(0),
                locator: loc.locator(),
                capabilities: DeviceCapabilities::from_bits(0),
                provenance: Provenance {
                    source: FirmwareSource::PciEnumeration,
                    source_instance: 1,
                    source_object: (i as u64) + 2,
                },
            }))
            .unwrap();
    }
    let dev_frag = dev_b.finalize().unwrap();
    merge_fragment::<256, 512, 32, 4, 256, 512>(r6_merged.graph(), &dev_frag, GraphId::new(3))
        .unwrap()
        .graph()
        .clone()
}

fn resolve_default(
    blob: &[u8],
    base: &PlatformGraph<256, 512>,
    r6: &R6Out,
    authority: &IommuSemanticAuthorityMap<16>,
    mode: PciDeviceRoutingMode,
) -> core::result::Result<crate::platform::adapters::PciDeviceRoutingOutput<32>, AdapterError> {
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, blob);
    let env = parse_dtb_envelope(input).unwrap();
    resolve_dtb_pci_device_iommu::<256, 512, 256, 512, 256, 64, 8, 8, 16, 32, 16, 16>(
        FragmentId::new(2),
        base,
        &env,
        r6,
        authority,
        routing_config(mode),
    )
}

fn run_ok(blob: &[u8], loc: PciLocation) -> crate::platform::adapters::PciDeviceRoutingOutput<32> {
    let a = auth(0x9000_0000);
    let r6 = decode(blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let base = base_from_r6_with_devices(&r6, &[loc]);
    resolve_default(
        blob,
        &base,
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    )
    .unwrap()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn mode_disabled() {
    let blob = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let out = resolve_default(
        &blob,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::Disabled,
    )
    .unwrap();
    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.adapter().fragment().relation_count(), 0);
    assert_eq!(out.source_objects().len(), 0);
    assert_eq!(*out.decoder_report(), Default::default());
}

#[test]
fn zero_devices() {
    let blob = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let out = resolve_default(
        &blob,
        &empty_base(),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    )
    .unwrap();
    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.adapter().fragment().relation_count(), 0);
    assert_eq!(out.source_objects().len(), 0);
    assert_eq!(out.decoder_report().pci_devices_considered, 0);
}

#[test]
fn identity_map_resolves() {
    let blob = build(MapOpts::default(), &[]);
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert_eq!(out.decoder_report().devices_unmapped, 0);
    assert_eq!(out.decoder_report().devices_deferred, 0);
    assert!(out.decoder_report().iommu_relations_emitted >= 1);
}

#[test]
fn translated_map_resolves() {
    let mut o = MapOpts::default();
    o.iommu_base = 0x1000;
    let blob = build(o, &[]);
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn default_mask() {
    // Absent iommu-map-mask defaults to 0xFFFF.
    let blob = build(MapOpts::default(), &[]);
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
    assert_eq!(out.decoder_report().routing_records_observed, 1);
    assert_eq!(out.decoder_report().routing_records_supported, 1);
}

#[test]
fn explicit_mask() {
    let mut o = MapOpts::default();
    o.mask = Some(0xFFFF);
    let blob = build(o, &[]);
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn first_rid() {
    // Map covers only RID 0; device at 0:0.0.0.
    let mut o = MapOpts::default();
    o.rid_base = 0;
    o.length = 1;
    let blob = build(o, &[]);
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let out = run_ok(&blob, loc);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn last_rid() {
    // Map covers full bus 0; last RID is 0x00FF (dev31, fn7).
    let blob = build(MapOpts::default(), &[]);
    let loc = PciLocation::try_new(0, 0, 31, 7).unwrap();
    let out = run_ok(&blob, loc);
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn map_gap_unmapped() {
    // Map only RID 0; device RID 8 is unmapped (not deferred).
    let mut o = MapOpts::default();
    o.rid_base = 0;
    o.length = 1;
    let blob = build(o, &[]);
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert_eq!(out.decoder_report().devices_unmapped, 1);
    assert_eq!(out.decoder_report().devices_deferred, 0);
}

#[test]
fn ambiguous_tuples_error() {
    // Two full-coverage tuples both hit RID 8 → AmbiguousDtbIommuMap.
    // R6 rejects this blob; use good R6 + bad envelope (source identity only).
    let extra = map_tuple(0, 0x10, 0, 0x100);
    let bad = build(MapOpts::default(), &[extra]);
    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let err = match resolve_default(
        &bad,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected AmbiguousDtbIommuMap"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::AmbiguousDtbIommuMap { .. }));
}

#[test]
fn phandle_only() {
    let blob = build(MapOpts::default(), &[]);
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn linux_phandle_only() {
    let mut o = MapOpts::default();
    o.use_linux_ph = true;
    let blob = build(o, &[]);
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn conflicting_phandles_error() {
    let mut o = MapOpts::default();
    o.both_phandles = Some((0x10, 0x20));
    let bad = build(o, &[]);
    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let err = match resolve_default(
        &bad,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected ConflictingDtbNodePhandles"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::ConflictingDtbNodePhandles { .. }
    ));
}

#[test]
fn duplicate_phandle_error() {
    // Two nodes share effective phandle 0x10 (also referenced by iommu-map).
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
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_u64_pair(b"reg", 0x9000_0000, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.prop_empty(b"dma-coherent");
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    let opts = MapOpts::default();
    append_pcie_host(
        &mut b,
        &opts,
        b"pcie@e0000000",
        0xE000_0000,
        0,
        0,
        &map_tuple(0, 0x10, 0, 0x100),
        None,
    );
    b.end_node();
    let bad = b.finish();

    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let err = match resolve_default(
        &bad,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected DuplicateDtbPhandle"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::DuplicateDtbPhandle { .. }));
}

/// Helper blob: valid PCI/SMMU map with two extra nodes that may claim phandles.
fn blob_with_extra_nodes(
    node_a_ph: Option<(bool, u32)>, // (use_linux_phandle, value)
    node_b_ph: Option<(bool, u32)>,
) -> Vec<u8> {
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
    // Unreferenced nodes that only carry phandle claims.
    if let Some((linux, ph)) = node_a_ph {
        b.begin_node(b"unused-a");
        if linux {
            b.prop_u32(b"linux,phandle", ph);
        } else {
            b.prop_u32(b"phandle", ph);
        }
        b.end_node();
    }
    if let Some((linux, ph)) = node_b_ph {
        b.begin_node(b"unused-b");
        if linux {
            b.prop_u32(b"linux,phandle", ph);
        } else {
            b.prop_u32(b"phandle", ph);
        }
        b.end_node();
    }
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_u64_pair(b"reg", 0x9000_0000, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.prop_empty(b"dma-coherent");
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    let opts = MapOpts::default();
    append_pcie_host(
        &mut b,
        &opts,
        b"pcie@e0000000",
        0xE000_0000,
        0,
        0,
        &map_tuple(0, 0x10, 0, 0x100),
        None,
    );
    b.end_node();
    b.finish()
}

fn expect_duplicate_phandle(blob: &[u8]) {
    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let err = match resolve_default(
        blob,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected DuplicateDtbPhandle"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::DuplicateDtbPhandle { .. }));
}

#[test]
fn unused_duplicate_phandle_is_rejected() {
    // Two unused nodes share phandle 0x55; neither is an iommu-map target.
    let bad = blob_with_extra_nodes(Some((false, 0x55)), Some((false, 0x55)));
    expect_duplicate_phandle(&bad);
}

#[test]
fn unused_duplicate_linux_phandle_is_rejected() {
    let bad = blob_with_extra_nodes(Some((true, 0x66)), Some((true, 0x66)));
    expect_duplicate_phandle(&bad);
}

#[test]
fn unused_cross_property_duplicate_is_rejected() {
    // One node uses `phandle`, another uses `linux,phandle` with the same value.
    let bad = blob_with_extra_nodes(Some((false, 0x77)), Some((true, 0x77)));
    expect_duplicate_phandle(&bad);
}

#[test]
fn unique_unreferenced_phandles_are_valid() {
    // Distinct unused phandles must not fail the scan.
    let blob = blob_with_extra_nodes(Some((false, 0x81)), Some((true, 0x82)));
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

/// Build a valid PCI/SMMU topology whose SMMU node carries the given phandle props.
///
/// `props` is an ordered list of (`phandle` | `linux,phandle`, value) so lexical
/// property order in the DTB can be controlled independently of validation precedence.
fn blob_with_smmu_phandle_props(props: &[(&[u8], u32)]) -> Vec<u8> {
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
    for (name, value) in props {
        b.prop_u32(name, *value);
    }
    b.end_node();
    let opts = MapOpts::default();
    // Map targets a non-zero phandle that may or may not match the SMMU props;
    // zero-declaration validation must fail before resolve.
    append_pcie_host(
        &mut b,
        &opts,
        b"pcie@e0000000",
        0xE000_0000,
        0,
        0,
        &map_tuple(0, 0x10, 0, 0x100),
        None,
    );
    b.end_node();
    b.finish()
}

fn expect_invalid_phandle(blob: &[u8], property: DtbSemanticPropertyKind) {
    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let err = match resolve_default(
        blob,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected InvalidDtbPhandleValue for {property:?}"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err,
            AdapterError::InvalidDtbPhandleValue {
                property: p,
                value: 0,
                ..
            } if p == property
        ),
        "unexpected error: {err:?}"
    );
}

#[test]
fn zero_phandle_is_invalid() {
    let ph_first = blob_with_smmu_phandle_props(&[(b"phandle", 0)]);
    let linux_then_ph = blob_with_smmu_phandle_props(&[(b"linux,phandle", 0x10), (b"phandle", 0)]);
    // Order of sibling properties must not change the error kind.
    expect_invalid_phandle(&ph_first, DtbSemanticPropertyKind::Phandle);
    expect_invalid_phandle(&linux_then_ph, DtbSemanticPropertyKind::Phandle);
}

#[test]
fn zero_linux_phandle_is_invalid() {
    let linux_only = blob_with_smmu_phandle_props(&[(b"linux,phandle", 0)]);
    let ph_then_linux_zero =
        blob_with_smmu_phandle_props(&[(b"phandle", 0x10), (b"linux,phandle", 0)]);
    let linux_zero_then_ph =
        blob_with_smmu_phandle_props(&[(b"linux,phandle", 0), (b"phandle", 0x10)]);
    expect_invalid_phandle(&linux_only, DtbSemanticPropertyKind::LinuxPhandle);
    // Zero linux,phandle with valid phandle: still InvalidDtbPhandleValue(LinuxPhandle),
    // independent of lexical order.
    expect_invalid_phandle(&ph_then_linux_zero, DtbSemanticPropertyKind::LinuxPhandle);
    expect_invalid_phandle(&linux_zero_then_ph, DtbSemanticPropertyKind::LinuxPhandle);
}

#[test]
fn both_zero_phandles_report_phandle() {
    // Precedence: phandle zero wins even when both are zero, regardless of order.
    let ph_first = blob_with_smmu_phandle_props(&[(b"phandle", 0), (b"linux,phandle", 0)]);
    let linux_first = blob_with_smmu_phandle_props(&[(b"linux,phandle", 0), (b"phandle", 0)]);
    expect_invalid_phandle(&ph_first, DtbSemanticPropertyKind::Phandle);
    expect_invalid_phandle(&linux_first, DtbSemanticPropertyKind::Phandle);
}

#[test]
fn zero_phandle_precedes_phandle_conflict() {
    // phandle=0 and linux,phandle=5 would also be a conflict if zero were ignored;
    // zero on `phandle` must win.
    let a = blob_with_smmu_phandle_props(&[(b"phandle", 0), (b"linux,phandle", 5)]);
    let b = blob_with_smmu_phandle_props(&[(b"linux,phandle", 5), (b"phandle", 0)]);
    expect_invalid_phandle(&a, DtbSemanticPropertyKind::Phandle);
    expect_invalid_phandle(&b, DtbSemanticPropertyKind::Phandle);
}

#[test]
fn zero_linux_phandle_precedes_phandle_conflict_when_phandle_valid() {
    // phandle=5 and linux,phandle=0: not a conflict report — zero linux,phandle first.
    let a = blob_with_smmu_phandle_props(&[(b"phandle", 5), (b"linux,phandle", 0)]);
    let b = blob_with_smmu_phandle_props(&[(b"linux,phandle", 0), (b"phandle", 5)]);
    expect_invalid_phandle(&a, DtbSemanticPropertyKind::LinuxPhandle);
    expect_invalid_phandle(&b, DtbSemanticPropertyKind::LinuxPhandle);
}

#[test]
fn unresolved_target_error() {
    // Map points at phandle 0x99 which does not exist.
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
    let opts = MapOpts::default();
    append_pcie_host(
        &mut b,
        &opts,
        b"pcie@e0000000",
        0xE000_0000,
        0,
        0,
        &map_tuple(0, 0x99, 0, 0x100),
        None,
    );
    b.end_node();
    let bad = b.finish();

    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let err = match resolve_default(
        &bad,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected UnresolvedDtbPhandle"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::UnresolvedDtbPhandle { .. }));
}

#[test]
fn unsupported_target_deferred() {
    // Phandle resolves to cpu node (not SMMUv3) → device deferred.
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
    // Still include an SMMU so R6/topology can stage other pieces if needed,
    // but map targets the cpu phandle.
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_u64_pair(b"reg", 0x9000_0000, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.prop_empty(b"dma-coherent");
    b.prop_u32(b"phandle", 0x20);
    b.end_node();
    let opts = MapOpts::default();
    append_pcie_host(
        &mut b,
        &opts,
        b"pcie@e0000000",
        0xE000_0000,
        0,
        0,
        &map_tuple(0, 0x10, 0, 0x100),
        None,
    );
    b.end_node();
    let blob = b.finish();

    // R6 succeeds with deferred whole-host DMA; resolve uses same blob.
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let out = resolve_default(
        &blob,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_resolved, 0);
    assert_eq!(out.decoder_report().devices_deferred, 1);
    assert_eq!(out.decoder_report().routing_records_deferred, 1);
}

#[test]
fn missing_iommu_cells_error() {
    let mut o = MapOpts::default();
    o.smmu_cells = None;
    let bad = build(o, &[]);
    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let err = match resolve_default(
        &bad,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected MissingDtbIommuCells"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::MissingDtbIommuCells { .. }));
}

#[test]
fn invalid_iommu_cells_error() {
    let mut o = MapOpts::default();
    o.smmu_cells = Some(2);
    let bad = build(o, &[]);
    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let err = match resolve_default(
        &bad,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected InvalidDtbIommuCells"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::InvalidDtbIommuCells { .. }));
}

#[test]
fn authority_missing_error() {
    let blob = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let empty = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    let err = match resolve_default(
        &blob,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &empty,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected MissingIommuSemanticAuthority"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::MissingIommuSemanticAuthority { .. }
    ));
}

#[test]
fn coherency_mismatch_error() {
    let blob = good_blob();
    let a_ok = auth_with_coherency(0x9000_0000, true);
    let r6 = decode(&blob, &a_ok, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let a_bad = auth_with_coherency(0x9000_0000, false);
    let err = match resolve_default(
        &blob,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a_bad,
        PciDeviceRoutingMode::ResolveKnownDevices,
    ) {
        Ok(_) => panic!("expected IommuAuthorityMismatch"),
        Err(e) => e,
    };
    assert!(matches!(err, AdapterError::IommuAuthorityMismatch { .. }));
}

#[test]
fn multiple_pci_hosts() {
    // Two hosts, domains 0 and 1; device lives on domain 0.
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
    let opts = MapOpts::default();
    append_pcie_host(
        &mut b,
        &opts,
        b"pcie@e0000000",
        0xE000_0000,
        0,
        0,
        &map_tuple(0, 0x10, 0, 0x100),
        None,
    );
    append_pcie_host(
        &mut b,
        &opts,
        b"pcie@f0000000",
        0xF000_0000,
        1,
        0,
        &map_tuple(0, 0x10, 0, 0x100),
        None,
    );
    b.end_node();
    let blob = b.finish();

    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
    // Both hosts contribute one map tuple each.
    assert_eq!(out.decoder_report().routing_records_observed, 2);
}

#[test]
fn explicit_domain() {
    let mut o = MapOpts::default();
    o.domain = Some(0);
    o.include_domain = true;
    let blob = build(o, &[]);
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let out = resolve_default(
        &blob,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn dt_routing_accepts_depth_65() {
    // root + 64 nested ignored → event depth 65; plus siblings for topology.
    let mut o = MapOpts::default();
    o.nest_depth = 64;
    let blob = build(o, &[]);
    let a = auth(0x9000_0000);
    // R6 needs larger MAX_DT_NODES for the nested chain.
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
    let r6 = decode_dtb_semantics::<256, 512, 256, 128, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        &a,
    )
    .unwrap();
    let out = resolve_dtb_pci_device_iommu::<256, 512, 256, 512, 256, 128, 8, 8, 16, 32, 16, 16>(
        FragmentId::new(2),
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &env,
        &r6,
        &a,
        routing_config(PciDeviceRoutingMode::ResolveKnownDevices),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn dt_routing_accepts_depth_128() {
    let mut o = MapOpts::default();
    o.nest_depth = 127;
    let blob = build(o, &[]);
    let a = auth(0x9000_0000);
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
    let r6 = decode_dtb_semantics::<256, 512, 256, 256, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        &a,
    )
    .unwrap();
    let out = resolve_dtb_pci_device_iommu::<256, 512, 256, 512, 256, 256, 8, 8, 16, 32, 16, 16>(
        FragmentId::new(2),
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &env,
        &r6,
        &a,
        routing_config(PciDeviceRoutingMode::ResolveKnownDevices),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn dt_routing_exact_node_capacity() {
    // Default fixture: root, cpus, cpu@0, memory@0, smmu, pcie = 6 nodes.
    let blob = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let out = resolve_dtb_pci_device_iommu::<256, 512, 256, 512, 256, 6, 8, 8, 16, 32, 16, 16>(
        FragmentId::new(2),
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &env,
        &r6,
        &a,
        routing_config(PciDeviceRoutingMode::ResolveKnownDevices),
    )
    .unwrap();
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn dt_routing_node_capacity_exceeded() {
    let blob = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let err = match resolve_dtb_pci_device_iommu::<256, 512, 256, 512, 256, 5, 8, 8, 16, 32, 16, 16>(
        FragmentId::new(2),
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &env,
        &r6,
        &a,
        routing_config(PciDeviceRoutingMode::ResolveKnownDevices),
    ) {
        Ok(_) => panic!("expected DtbSemanticNodeCapacityExceeded"),
        Err(e) => e,
    };
    assert_eq!(err, AdapterError::DtbSemanticNodeCapacityExceeded);
}

#[test]
fn mapping_capacity_exceeded() {
    // Two non-overlapping tuples so R6 succeeds; resolve with MAX_DMA_MAPPINGS=1 fails.
    let mut o = MapOpts::default();
    o.length = 0x80;
    let extra = map_tuple(0x80, 0x10, 0x80, 0x80);
    let blob = build(o, &[extra]);
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let err = match resolve_dtb_pci_device_iommu::<256, 512, 256, 512, 256, 64, 8, 8, 16, 32, 16, 1>(
        FragmentId::new(2),
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &env,
        &r6,
        &a,
        routing_config(PciDeviceRoutingMode::ResolveKnownDevices),
    ) {
        Ok(_) => panic!("expected DmaMappingCandidateCapacityExceeded"),
        Err(e) => e,
    };
    assert_eq!(err, AdapterError::DmaMappingCandidateCapacityExceeded);
}

#[test]
fn relation_only_zero_nodes() {
    let blob = good_blob();
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.source_objects().len(), 0);
    assert!(out.adapter().fragment().relation_count() >= 1);
}

#[test]
fn evidence_relation_emitted() {
    let blob = good_blob();
    let out = run_ok(&blob, default_loc());
    assert!(out.decoder_report().firmware_evidence_relations_emitted >= 1);
    let n = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::DescribedByFirmware)
        .count();
    assert!(n >= 1);
    let m = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::IommuManager)
        .count();
    assert_eq!(m, 1);
}

#[test]
fn records_independent_of_device_count() {
    let blob = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();

    let one = resolve_default(
        &blob,
        &base_from_r6_with_devices(&r6, &[default_loc()]),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    )
    .unwrap();

    let locs = [
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        PciLocation::try_new(0, 0, 2, 0).unwrap(),
        PciLocation::try_new(0, 0, 3, 0).unwrap(),
    ];
    let many = resolve_default(
        &blob,
        &base_from_r6_with_devices(&r6, &locs),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    )
    .unwrap();

    assert_eq!(
        one.decoder_report().routing_records_observed,
        many.decoder_report().routing_records_observed
    );
    assert_eq!(one.decoder_report().routing_records_observed, 1);
    assert_eq!(many.decoder_report().pci_devices_considered, 3);
    assert_eq!(many.decoder_report().devices_resolved, 3);
}

// ---- P2-R8E exact report-counter contracts ----

fn assert_report_contract(r: &crate::platform::adapters::PciDeviceRoutingReport) {
    assert_eq!(
        r.routing_records_observed,
        r.routing_records_supported + r.routing_records_deferred
    );
    assert!(r.routing_candidates_staged <= r.routing_records_supported);
    assert_eq!(
        r.devices_resolved + r.devices_unmapped + r.devices_deferred,
        r.pci_devices_considered
    );
    assert_eq!(
        r.device_route_evaluations,
        r.pci_devices_considered * r.routing_candidates_staged
    );
}

#[test]
fn dt_iommu_map_record_counts() {
    let blob = good_blob();
    let out = run_ok(&blob, default_loc());
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 1);
    assert_eq!(r.routing_records_deferred, 0);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.device_route_evaluations, 1);
    assert_eq!(r.devices_resolved, 1);
    assert_report_contract(r);
}

#[test]
fn dt_evaluations_scale_with_devices() {
    let blob = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let locs = [
        PciLocation::try_new(0, 0, 1, 0).unwrap(),
        PciLocation::try_new(0, 0, 2, 0).unwrap(),
        PciLocation::try_new(0, 0, 3, 0).unwrap(),
        PciLocation::try_new(0, 0, 4, 0).unwrap(),
    ];
    let out = resolve_default(
        &blob,
        &base_from_r6_with_devices(&r6, &locs),
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    )
    .unwrap();
    let r = out.decoder_report();
    assert_eq!(r.routing_records_observed, 1);
    assert_eq!(r.routing_records_supported, 1);
    assert_eq!(r.routing_candidates_staged, 1);
    assert_eq!(r.pci_devices_considered, 4);
    assert_eq!(r.device_route_evaluations, 4);
    assert_eq!(r.devices_resolved, 4);
    assert_report_contract(r);
}

#[test]
fn atomic_failure() {
    // Conflicting phandles fail before any fragment is returned.
    let mut o = MapOpts::default();
    o.both_phandles = Some((0x10, 0x11));
    let bad = build(o, &[]);
    let good = good_blob();
    let a = auth(0x9000_0000);
    let r6 = decode(&good, &a, DtbPciDomainPolicy::RequireExplicit).unwrap();
    let base = base_from_r6_with_devices(&r6, &[default_loc()]);
    let nodes_before = base.node_count();
    let err = resolve_default(
        &bad,
        &base,
        &r6,
        &a,
        PciDeviceRoutingMode::ResolveKnownDevices,
    );
    assert!(err.is_err());
    // Base graph remains intact (resolver does not mutate it).
    assert_eq!(base.node_count(), nodes_before);
}

fn minimal_root_with_cpus(b: &mut DtbBuilder) {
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
}

#[test]
fn nested_smmu_uses_parent_cell_counts() {
    // Root cells = 2/2, intermediate /soc uses 1/1; SMMU reg must decode with parent 1/1.
    let mut b = DtbBuilder::new();
    minimal_root_with_cpus(&mut b);
    b.begin_node(b"soc");
    b.prop_u32(b"#address-cells", 1);
    b.prop_u32(b"#size-cells", 1);
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    // parent cells 1/1 → 8-byte reg (base u32 + size u32)
    b.prop_u32_pair(b"reg", 0x9000_0000, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.prop_u32(b"phandle", 0x10);
    b.prop_empty(b"dma-coherent");
    b.end_node();
    b.begin_node(b"pci@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u32(b"#address-cells", 3);
    b.prop_u32(b"#size-cells", 2);
    b.prop_u32(b"linux,pci-domain", 0);
    b.prop_u32_pair(b"bus-range", 0, 0);
    b.prop_u32_pair(b"reg", 0xE000_0000, 0x10_0000);
    let mut ranges = Vec::new();
    for x in [0x0200_0000u32, 0, 0, 0, 0x4000_0000, 0, 0x1000_0000] {
        ranges.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"ranges", &ranges);
    let mut map = Vec::new();
    for x in [0u32, 0x10, 0, 0x100] {
        map.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"iommu-map", &map);
    b.end_node();
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let out = run_ok(&blob, default_loc());
    assert_eq!(out.decoder_report().devices_resolved, 1);
}

#[test]
fn nested_smmu_different_from_root_cells() {
    // If root cells were wrongly used (2/2), a 1/1 reg would fail length checks.
    // Success proves parent cells (1/1) were used instead of root (2/2).
    nested_smmu_uses_parent_cell_counts();
}

#[test]
fn missing_parent_address_cells_rejected() {
    let mut b = DtbBuilder::new();
    minimal_root_with_cpus(&mut b);
    b.begin_node(b"soc");
    // intentionally no #address-cells / #size-cells on parent of SMMU
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_u64_pair(b"reg", 0x9000_0000, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.prop_u32(b"phandle", 0x10);
    b.prop_empty(b"dma-coherent");
    b.end_node();
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let a = auth(0x9000_0000);
    let err = match decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit) {
        Ok(_) => panic!("expected decode error"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err,
            AdapterError::MissingDtbPciAddressCells { .. }
                | AdapterError::MissingDtbPciSizeCells { .. }
                | AdapterError::InvalidDtbIommuReg { .. }
        ),
        "unexpected {err:?}"
    );
}

#[test]
fn missing_parent_size_cells_rejected() {
    let mut b = DtbBuilder::new();
    minimal_root_with_cpus(&mut b);
    b.begin_node(b"soc");
    b.prop_u32(b"#address-cells", 1);
    // missing #size-cells
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_u32_pair(b"reg", 0x9000_0000, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.prop_u32(b"phandle", 0x10);
    b.prop_empty(b"dma-coherent");
    b.end_node();
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let a = auth(0x9000_0000);
    let err = match decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit) {
        Ok(_) => panic!("expected decode error"),
        Err(e) => e,
    };
    assert!(
        matches!(err, AdapterError::MissingDtbPciSizeCells { .. }),
        "unexpected {err:?}"
    );
}

#[test]
fn duplicate_compatible_rejected_by_common_scanner() {
    let mut b = DtbBuilder::new();
    b.begin_node(b"");
    b.prop_u32(b"#address-cells", 2);
    b.prop_u32(b"#size-cells", 2);
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_compat(&[b"arm,smmu-v3"]); // duplicate
    b.prop_u64_pair(b"reg", 0x9000_0000, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let a = auth(0x9000_0000);
    let err = match decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit) {
        Ok(_) => panic!("expected decode error"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::DuplicateDtbSemanticProperty { .. }
    ));
}

#[test]
fn status_without_nul_rejected() {
    let mut b = DtbBuilder::new();
    b.begin_node(b"");
    b.prop_u32(b"#address-cells", 2);
    b.prop_u32(b"#size-cells", 2);
    b.begin_node(b"smmu@90000000");
    b.prop_compat(&[b"arm,smmu-v3"]);
    // raw status without trailing NUL
    b.prop(b"status", b"okay");
    b.prop_u64_pair(b"reg", 0x9000_0000, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let a = auth(0x9000_0000);
    let err = match decode(&blob, &a, DtbPciDomainPolicy::RequireExplicit) {
        Ok(_) => panic!("expected decode error"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::InvalidDtbSemanticString { .. }
            | AdapterError::DuplicateDtbSemanticProperty { .. }
    ));
}
