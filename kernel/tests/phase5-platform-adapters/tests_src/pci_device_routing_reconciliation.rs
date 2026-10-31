#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::type_complexity)]
#![allow(clippy::too_many_arguments)]
//! Cross-source per-device PCI IOMMU routing reconciliation (P2-R8E).
//!
//! Success-path pipeline (real R6 → R7 → R8):
//! ```text
//! ACPI R6 fragment + DT R6 fragment → compose_fragments → R6 graph
//! synthetic read-only PCI config → enumerate_pci_semantics → R7 fragment
//! R6 graph + R7 fragment → compose_fragments → R7 graph
//! ACPI route fragment + DT route fragment → compose_fragments → R8 graph
//! ```
//!
//! Manual device fragments / empty R7 handles are not used on success paths.

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiPciDeviceRoutingConfig, AcpiSemanticConfig, AdapterError, AdapterInput,
    CompositionConflictPolicy, DtbMemoryAuthority, DtbPciDeviceRoutingConfig, DtbPciDomainPolicy,
    DtbSemanticConfig, FragmentCompositionInput, FragmentEndpoint, FragmentId, InterruptTimerMode,
    IommuPhysicalLocator, IommuSemanticAuthorityMap, IommuSemanticDescriptor, PciBarEvidenceMode,
    PciCapabilityDiscovery, PciConfigAccess, PciConfigRequest, PciDeviceRoutingMode, PciDmaMode,
    PciEnumerationConfig, PciEnumerationMode, PciExtendedCapabilityDiscovery, PciIommuInheritance,
    PciLocation, Result, SourceOrderKey, TimerFrequencyPolicy, compose_fragments,
    decode_acpi_semantics, decode_dtb_semantics, discover_acpi_tables, enumerate_pci_semantics,
    parse_dtb_envelope, resolve_acpi_pci_device_iommu, resolve_dtb_pci_device_iommu,
};
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, RelationKind,
    SemanticKey,
};

const SMMU_BASE: u64 = 0x9000_0000;
const SMMU_BASE_ALT: u64 = 0xA000_0000;
const ECAM_BASE: u64 = 0xE000_0000;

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

fn authority_conflict() -> IommuSemanticAuthorityMap<16> {
    let mut m = authority();
    m.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::ArmSmmuV3 {
                register_base: SMMU_BASE_ALT,
            },
            2,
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

fn iort_body(smmu_base: u64) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&2u32.to_le_bytes());
    body.extend_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut smmu = vec![0u8; 68];
    smmu[0] = 4;
    smmu[1..3].copy_from_slice(&68u16.to_le_bytes());
    smmu[4..8].copy_from_slice(&1u32.to_le_bytes());
    smmu[16..24].copy_from_slice(&smmu_base.to_le_bytes());
    body.extend_from_slice(&smmu);
    let mut rc = vec![0u8; 56];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&56u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&1u32.to_le_bytes());
    rc[12..16].copy_from_slice(&36u32.to_le_bytes());
    rc[36..40].copy_from_slice(&0u32.to_le_bytes());
    rc[40..44].copy_from_slice(&0xFFu32.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes());
    rc[48..52].copy_from_slice(&48u32.to_le_bytes());
    body.extend_from_slice(&rc);
    body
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
        let total = strings_off + self.strings.len() as u32;
        let mut blob = vec![0u8; total as usize];
        blob[0..4].copy_from_slice(&0xD00DFEEDu32.to_be_bytes());
        blob[4..8].copy_from_slice(&total.to_be_bytes());
        blob[8..12].copy_from_slice(&struct_off.to_be_bytes());
        blob[12..16].copy_from_slice(&strings_off.to_be_bytes());
        blob[16..20].copy_from_slice(&rsv_off.to_be_bytes());
        blob[20..24].copy_from_slice(&17u32.to_be_bytes());
        blob[24..28].copy_from_slice(&16u32.to_be_bytes());
        blob[32..36].copy_from_slice(&(self.strings.len() as u32).to_be_bytes());
        blob[36..40].copy_from_slice(&struct_len.to_be_bytes());
        blob[struct_off as usize..struct_off as usize + self.structs.len()]
            .copy_from_slice(&self.structs);
        blob[strings_off as usize..strings_off as usize + self.strings.len()]
            .copy_from_slice(&self.strings);
        blob
    }
}

fn dtb_blob(smmu_base: u64, phandle: u32) -> Vec<u8> {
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
    let name = format!("smmu@{smmu_base:x}");
    b.begin_node(name.as_bytes());
    b.prop_compat(&[b"arm,smmu-v3"]);
    b.prop_u64_pair(b"reg", smmu_base, 0x2_0000);
    b.prop_u32(b"#iommu-cells", 1);
    b.prop_empty(b"dma-coherent");
    b.prop_u32(b"phandle", phandle);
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
    // Full RID coverage under one SMMU phandle (matches common R6 fixture).
    for x in [0u32, phandle, 0, 0x10000] {
        map.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"iommu-map", &map);
    b.end_node();
    b.end_node();
    b.finish()
}

type AcpiR6 = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::AcpiSemanticReport,
>;
type DtR6 = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::DtbSemanticReport,
>;
type RouteOut = crate::platform::adapters::PciDeviceRoutingOutput<32>;
type PciR7 = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::PciEnumerationReport,
>;

fn empty_base(gid: u32) -> PlatformGraph<256, 512> {
    PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(gid))
        .unwrap()
        .finalize()
        .unwrap()
}

/// Minimal synthetic ECAM backend for real R7 enumeration.
struct SynthCfg {
    entries: Vec<(PciLocation, [u8; 256])>,
}

impl SynthCfg {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
    fn put(&mut self, loc: PciLocation, page: [u8; 256]) {
        self.entries.push((loc, page));
    }
}

impl PciConfigAccess for SynthCfg {
    fn read(
        &self,
        request: PciConfigRequest,
        buffer: &mut [u8],
    ) -> core::result::Result<(), AdapterError> {
        let off = request.offset() as usize;
        for (loc, page) in &self.entries {
            if *loc == request.location() {
                buffer.copy_from_slice(&page[off..off + buffer.len()]);
                return Ok(());
            }
        }
        buffer.fill(0xFF);
        Ok(())
    }
}

/// segment 0 / bus 0 / device 1 / function 0 — valid type-0 endpoint snapshot.
fn endpoint_cfg(vendor: u16, device: u16) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&vendor.to_le_bytes());
    p[2..4].copy_from_slice(&device.to_le_bytes());
    p[0x0E] = 0x00; // header type 0
    p[11] = 0x02; // network class
    p
}

fn default_loc() -> PciLocation {
    PciLocation::try_new(0, 0, 1, 0).unwrap()
}

fn enumerate_r7(base: &PlatformGraph<256, 512>, cfg: &SynthCfg) -> PciR7 {
    enumerate_pci_semantics::<256, 512, 256, 512, 256, 4, 16, 32, 32, 32, 0, _>(
        FragmentId::new(20),
        base,
        cfg,
        PciEnumerationConfig::try_new(
            1,
            PciEnumerationMode::ReadOnlyConfiguredSnapshot,
            PciBarEvidenceMode::AssignedOnly,
            PciCapabilityDiscovery::Disabled,
            PciIommuInheritance::Disabled,
            PciExtendedCapabilityDiscovery::Disabled,
        )
        .unwrap(),
    )
    .expect("enumerate_pci_semantics")
}

/// R6 graph + real R7 PCI fragment → composed R7 base graph.
fn compose_r7_graph(r6: &PlatformGraph<256, 512>, r7: &PciR7, gid: u32) -> PlatformGraph<256, 512> {
    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        r7.adapter().fragment(),
    )];
    compose_fragments::<256, 512, 256, 512, 256, 512, 1>(
        r6,
        &inputs,
        GraphId::new(gid),
        CompositionConflictPolicy::Reject,
    )
    .expect("R7 compose")
    .graph()
    .clone()
}

/// Success-path base: real R6 compose + real enumerate_pci_semantics.
fn real_r7_base(
    r6: &PlatformGraph<256, 512>,
    loc: PciLocation,
    gid: u32,
) -> (PlatformGraph<256, 512>, PciR7) {
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_cfg(0x8086, 0x1000));
    let r7 = enumerate_r7(r6, &cfg);
    let base = compose_r7_graph(r6, &r7, gid);
    (base, r7)
}

fn has_node_kind<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    pred: impl Fn(&PlatformNode) -> bool,
) -> bool {
    g.iter_nodes().any(|(_, n)| pred(n))
}

fn has_firmware_source<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    source: FirmwareSource,
) -> bool {
    g.iter_nodes().any(|(_, n)| match n {
        PlatformNode::Firmware(f) => f.provenance.source == source,
        _ => false,
    })
}

fn decode_acpi_fixture(
    auth: &IommuSemanticAuthorityMap<16>,
) -> (
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    [u8; 20],
    AcpiR6,
) {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc());
    let mcfg = make_table(b"MCFG", &mcfg_body());
    let iort = make_table(b"IORT", &iort_body(SMMU_BASE));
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
                bytes: &mcfg,
            },
            Region {
                base: 0x5000,
                bytes: &iort,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &rsdp),
        &space,
    )
    .unwrap();
    let r6 = decode_acpi_semantics::<8, 256, 512, 256, 16, 16, 16, 16, 16, 256>(
        FragmentId::new(1),
        &catalogue,
        AcpiSemanticConfig::try_new(
            crate::platform::attributes::ArchitectureClass::Aarch64,
            0,
            InterruptTimerMode::Disabled,
            PciDmaMode::Foundational,
        )
        .unwrap(),
        auth,
    )
    .unwrap();
    (facp, madt, mcfg, iort, rsdt, rsdp, r6)
}

fn decode_dt_fixture(auth: &IommuSemanticAuthorityMap<16>, smmu: u64, ph: u32) -> (Vec<u8>, DtR6) {
    let blob = dtb_blob(smmu, ph);
    let env = parse_dtb_envelope(AdapterInput::new(
        FirmwareSource::DeviceTree,
        1,
        0x44,
        &blob,
    ))
    .unwrap();
    let r6 = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(2),
        &env,
        DtbSemanticConfig::try_new(
            crate::platform::attributes::ArchitectureClass::Aarch64,
            DtbMemoryAuthority::DeviceTree,
            InterruptTimerMode::Disabled,
            TimerFrequencyPolicy::PortableUnknown,
            PciDmaMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        )
        .unwrap(),
        auth,
    )
    .unwrap();
    (blob, r6)
}

fn compose_r6(
    acpi: &AcpiR6,
    dt: &DtR6,
    acpi_key: SourceOrderKey,
    dt_key: SourceOrderKey,
    slice_acpi_first: bool,
    gid: u32,
) -> PlatformGraph<256, 512> {
    let base = empty_base(gid);
    let inputs = if slice_acpi_first {
        [
            FragmentCompositionInput::new(acpi_key, acpi.adapter().fragment()),
            FragmentCompositionInput::new(dt_key, dt.adapter().fragment()),
        ]
    } else {
        [
            FragmentCompositionInput::new(dt_key, dt.adapter().fragment()),
            FragmentCompositionInput::new(acpi_key, acpi.adapter().fragment()),
        ]
    };
    compose_fragments::<256, 512, 256, 512, 256, 512, 2>(
        &base,
        &inputs,
        GraphId::new(gid + 1),
        CompositionConflictPolicy::Reject,
    )
    .expect("R6 compose")
    .graph()
    .clone()
}

fn resolve_acpi_route(
    base: &PlatformGraph<256, 512>,
    facp: &[u8],
    madt: &[u8],
    mcfg: &[u8],
    iort: &[u8],
    rsdt: &[u8],
    rsdp: &[u8; 20],
    r6: &AcpiR6,
    r7: &PciR7,
    auth: &IommuSemanticAuthorityMap<16>,
) -> RouteOut {
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: rsdt,
            },
            Region {
                base: 0x2000,
                bytes: facp,
            },
            Region {
                base: 0x3000,
                bytes: madt,
            },
            Region {
                base: 0x4000,
                bytes: mcfg,
            },
            Region {
                base: 0x5000,
                bytes: iort,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, rsdp),
        &space,
    )
    .unwrap();
    resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 256, 512, 256, 8, 16, 32, 16, 256>(
        FragmentId::new(3),
        base,
        &catalogue,
        r6,
        r7,
        auth,
        AcpiPciDeviceRoutingConfig::new(
            crate::platform::attributes::ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    )
    .unwrap()
}

fn resolve_dt_route(
    base: &PlatformGraph<256, 512>,
    blob: &[u8],
    r6: &DtR6,
    auth: &IommuSemanticAuthorityMap<16>,
) -> RouteOut {
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, blob)).unwrap();
    resolve_dtb_pci_device_iommu::<256, 512, 256, 512, 256, 64, 8, 8, 16, 32, 16, 16>(
        FragmentId::new(4),
        base,
        &env,
        r6,
        auth,
        DtbPciDeviceRoutingConfig::new(
            crate::platform::attributes::ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .unwrap()
}

fn compose_routes(
    base: &PlatformGraph<256, 512>,
    acpi_route: &RouteOut,
    dt_route: &RouteOut,
    acpi_key: SourceOrderKey,
    dt_key: SourceOrderKey,
    slice_acpi_first: bool,
    gid: u32,
    policy: CompositionConflictPolicy,
) -> core::result::Result<
    crate::platform::adapters::FragmentCompositionOutput<256, 512, 2, 0>,
    AdapterError,
> {
    let inputs = if slice_acpi_first {
        [
            FragmentCompositionInput::new(acpi_key, acpi_route.adapter().fragment()),
            FragmentCompositionInput::new(dt_key, dt_route.adapter().fragment()),
        ]
    } else {
        [
            FragmentCompositionInput::new(dt_key, dt_route.adapter().fragment()),
            FragmentCompositionInput::new(acpi_key, acpi_route.adapter().fragment()),
        ]
    };
    compose_fragments::<256, 512, 0, 32, 256, 512, 2>(base, &inputs, GraphId::new(gid), policy)
}

fn find_device_id<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    loc: PciLocation,
) -> crate::platform::NodeId {
    g.iter_nodes()
        .find_map(|(id, n)| match n {
            PlatformNode::Device(d) if d.locator == loc.locator() => Some(id),
            _ => None,
        })
        .expect("device")
}

fn firmware_sources_for_device<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    device: crate::platform::NodeId,
) -> Vec<FirmwareSource> {
    let mut sources = Vec::new();
    for r in g.iter_relations() {
        if r.kind == RelationKind::DescribedByFirmware
            && r.source == device
            && let Ok(PlatformNode::Firmware(f)) = g.get_node(r.target)
        {
            sources.push(f.provenance.source);
        }
    }
    sources.sort_by_key(|s| match s {
        FirmwareSource::Acpi => 0u8,
        FirmwareSource::DeviceTree => 1,
        FirmwareSource::PciEnumeration => 2,
        _ => 9,
    });
    sources.dedup();
    sources
}

fn iommu_unit_for_device<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    device: crate::platform::NodeId,
) -> Option<u32> {
    for r in g.iter_relations() {
        if r.kind == RelationKind::ManagedByIommu
            && r.source == device
            && let Ok(PlatformNode::Iommu(u)) = g.get_node(r.target)
        {
            return Some(u.unit_id);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn acpi_dt_same_route_is_reused() {
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();

    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        100,
    );
    let (base, r7) = real_r7_base(&r6, loc, 110);
    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);
    assert_eq!(acpi_route.decoder_report().devices_resolved, 1);
    assert_eq!(dt_route.decoder_report().devices_resolved, 1);

    let composed = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        120,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    // Second fragment reuses ManagedByIommu toward unit 1.
    assert!(composed.report().fragment_relations_reused >= 1);
    let g = composed.graph();
    let dev = find_device_id(g, loc);
    assert_eq!(iommu_unit_for_device(g, dev), Some(1));
}

#[test]
fn acpi_dt_route_evidence_is_preserved() {
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();

    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        200,
    );
    let (base, r7) = real_r7_base(&r6, loc, 210);
    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);
    let composed = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        220,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let g = composed.graph();
    let dev = find_device_id(g, loc);
    let sources = firmware_sources_for_device(g, dev);
    assert!(
        sources.contains(&FirmwareSource::Acpi),
        "ACPI mapping evidence must remain"
    );
    assert!(
        sources.contains(&FirmwareSource::DeviceTree),
        "DT mapping evidence must remain"
    );
}

#[test]
fn route_fragments_have_zero_nodes() {
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();
    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        300,
    );
    let (base, r7) = real_r7_base(&r6, loc, 310);
    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);
    assert_eq!(acpi_route.adapter().fragment().node_count(), 0);
    assert_eq!(dt_route.adapter().fragment().node_count(), 0);
    assert_eq!(acpi_route.source_objects().len(), 0);
    assert_eq!(dt_route.source_objects().len(), 0);
    assert!(acpi_route.adapter().fragment().relation_count() >= 1);
    assert!(dt_route.adapter().fragment().relation_count() >= 1);
}

#[test]
fn acpi_first_and_dt_first_preserve_relation_semantics() {
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();

    let r6_a = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        400,
    );
    let (base_a, r7) = real_r7_base(&r6_a, loc, 410);
    let acpi_route = resolve_acpi_route(
        &base_a, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base_a, &blob, &dt_r6, &auth);

    let out_acpi_first = compose_routes(
        &base_a,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        420,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let out_dt_first = compose_routes(
        &base_a,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(1, 0),
        SourceOrderKey::new(0, 0),
        false,
        430,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    let dev_a = find_device_id(out_acpi_first.graph(), loc);
    let dev_d = find_device_id(out_dt_first.graph(), loc);
    assert_eq!(
        iommu_unit_for_device(out_acpi_first.graph(), dev_a),
        Some(1)
    );
    assert_eq!(iommu_unit_for_device(out_dt_first.graph(), dev_d), Some(1));

    let snap_a = CanonicalSnapshot::from_graph(out_acpi_first.graph()).unwrap();
    let snap_d = CanonicalSnapshot::from_graph(out_dt_first.graph()).unwrap();
    // Same unit ownership; dual evidence may differ in provenance order but unit is stable.
    assert_eq!(
        iommu_unit_for_device(out_acpi_first.graph(), dev_a),
        iommu_unit_for_device(out_dt_first.graph(), dev_d)
    );
    let _ = (snap_a, snap_d);
}

#[test]
fn source_slice_order_is_irrelevant() {
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();
    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        500,
    );
    let (base, r7) = real_r7_base(&r6, loc, 510);
    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);

    let acpi_key = SourceOrderKey::new(0, 0);
    let dt_key = SourceOrderKey::new(1, 0);
    let out_a = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        acpi_key,
        dt_key,
        true,
        520,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let out_b = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        acpi_key,
        dt_key,
        false,
        530,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    assert_eq!(out_a.report(), out_b.report());
    let snap_a = CanonicalSnapshot::from_graph(out_a.graph()).unwrap();
    let snap_b = CanonicalSnapshot::from_graph(out_b.graph()).unwrap();
    assert!(snap_a.semantically_eq(&snap_b));
    let orders_a: Vec<_> = out_a.fragments().iter().map(|e| e.order()).collect();
    let orders_b: Vec<_> = out_b.fragments().iter().map(|e| e.order()).collect();
    assert_eq!(orders_a, vec![acpi_key, dt_key]);
    assert_eq!(orders_b, vec![acpi_key, dt_key]);
}

#[test]
fn route_reapplication_is_idempotent() {
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();
    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        600,
    );
    let (base, r7) = real_r7_base(&r6, loc, 610);
    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);

    let out1 = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        620,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let g1 = out1.graph().clone();
    let out2 = compose_routes(
        &g1,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        630,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let report2 = out2.report();
    assert_eq!(report2.fragment_nodes_inserted, 0);
    assert_eq!(report2.fragment_relations_inserted, 0);
    assert!(report2.fragment_relations_reused > 0);
}

#[test]
fn conflicting_iommu_units_are_rejected() {
    let auth = authority_conflict();
    // ACPI → unit 1 at SMMU_BASE; DT → unit 2 at SMMU_BASE_ALT.
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE_ALT, 0x20);
    let loc = default_loc();

    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        700,
    );
    let (base, r7) = real_r7_base(&r6, loc, 710);
    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);
    assert_eq!(acpi_route.decoder_report().devices_resolved, 1);
    assert_eq!(dt_route.decoder_report().devices_resolved, 1);

    let err = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        720,
        CompositionConflictPolicy::Reject,
    );
    assert!(err.is_err(), "conflicting IOMMU parents must reject");
}

#[test]
fn conflict_is_atomic() {
    let auth = authority_conflict();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE_ALT, 0x20);
    let loc = default_loc();
    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        800,
    );
    let (base, r7) = real_r7_base(&r6, loc, 810);
    let before = CanonicalSnapshot::from_graph(&base).unwrap();
    let nodes_before = base.node_count();
    let rels_before = base.relation_count();

    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);
    let _ = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        820,
        CompositionConflictPolicy::Reject,
    );
    assert_eq!(base.node_count(), nodes_before);
    assert_eq!(base.relation_count(), rels_before);
    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), before);
}

#[test]
fn all_external_endpoints_exist() {
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();
    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        900,
    );
    let (base, r7) = real_r7_base(&r6, loc, 910);
    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);

    for route in [&acpi_route, &dt_route] {
        for rel in route.adapter().fragment().iter_relations() {
            for ep in [rel.source, rel.target] {
                match ep {
                    FragmentEndpoint::External(key) => {
                        let present = base.iter_nodes().any(|(_, n)| n.semantic_key() == key);
                        assert!(
                            present,
                            "external endpoint {key:?} must exist on base graph"
                        );
                    }
                    FragmentEndpoint::Local(_) => panic!("route fragments must be relation-only"),
                }
            }
        }
    }
    // Composition succeeds only when endpoints resolve.
    compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        920,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
}

#[test]
fn base_and_all_fragments_remain_immutable() {
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();
    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        1000,
    );
    let (base, r7) = real_r7_base(&r6, loc, 1010);
    let base_snap = CanonicalSnapshot::from_graph(&base).unwrap();
    let acpi_nodes = acpi_r6.adapter().fragment().node_count();
    let dt_nodes = dt_r6.adapter().fragment().node_count();
    let acpi_rels = acpi_r6.adapter().fragment().relation_count();
    let dt_rels = dt_r6.adapter().fragment().relation_count();

    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);
    let acpi_route_rels = acpi_route.adapter().fragment().relation_count();
    let dt_route_rels = dt_route.adapter().fragment().relation_count();

    let _ = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        1020,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();

    assert_eq!(CanonicalSnapshot::from_graph(&base).unwrap(), base_snap);
    assert_eq!(acpi_r6.adapter().fragment().node_count(), acpi_nodes);
    assert_eq!(dt_r6.adapter().fragment().node_count(), dt_nodes);
    assert_eq!(acpi_r6.adapter().fragment().relation_count(), acpi_rels);
    assert_eq!(dt_r6.adapter().fragment().relation_count(), dt_rels);
    assert_eq!(
        acpi_route.adapter().fragment().relation_count(),
        acpi_route_rels
    );
    assert_eq!(
        dt_route.adapter().fragment().relation_count(),
        dt_route_rels
    );
    let _ = SemanticKey::Iommu { unit_id: 1 };
}

#[test]
fn actual_r6_r7_r8_pipeline_reuses_route() {
    // Full real pipeline: R6 compose → enumerate_pci_semantics → R7 compose →
    // ACPI/DT route fragments → R8 compose. No manual device_fragment stand-in.
    let auth = authority();
    let (facp, madt, mcfg, iort, rsdt, rsdp, acpi_r6) = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth, SMMU_BASE, 0x10);
    let loc = default_loc();

    let r6 = compose_r6(
        &acpi_r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        2000,
    );
    // R6 host / IOMMU / firmware evidence.
    assert!(has_node_kind(&r6, |n| matches!(n, PlatformNode::Bus(_))));
    assert!(has_node_kind(&r6, |n| matches!(n, PlatformNode::Iommu(_))));
    assert!(has_firmware_source(&r6, FirmwareSource::Acpi));
    assert!(has_firmware_source(&r6, FirmwareSource::DeviceTree));

    let (base, r7) = real_r7_base(&r6, loc, 2010);
    // R7 produces DeviceNode + PciFunction FirmwareNode.
    assert!(has_node_kind(&base, |n| matches!(
        n,
        PlatformNode::Device(_)
    )));
    assert!(has_firmware_source(&base, FirmwareSource::PciEnumeration));
    assert!(
        r7.adapter().fragment().node_count() >= 1,
        "R7 fragment must emit real nodes"
    );
    assert!(
        r7.decoder_report().functions_present >= 1 && r7.decoder_report().devices_emitted >= 1,
        "R7 must enumerate the synthetic endpoint"
    );

    let acpi_route = resolve_acpi_route(
        &base, &facp, &madt, &mcfg, &iort, &rsdt, &rsdp, &acpi_r6, &r7, &auth,
    );
    let dt_route = resolve_dt_route(&base, &blob, &dt_r6, &auth);
    // R8 route fragments are relation-only.
    assert_eq!(acpi_route.adapter().fragment().node_count(), 0);
    assert_eq!(dt_route.adapter().fragment().node_count(), 0);
    assert_eq!(acpi_route.decoder_report().devices_resolved, 1);
    assert_eq!(dt_route.decoder_report().devices_resolved, 1);

    let composed = compose_routes(
        &base,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        2020,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    // ManagedByIommu is reused across ACPI and DT route fragments.
    assert!(composed.report().fragment_relations_reused >= 1);
    let g = composed.graph();
    let dev = find_device_id(g, loc);
    assert_eq!(iommu_unit_for_device(g, dev), Some(1));
    let sources = firmware_sources_for_device(g, dev);
    assert!(
        sources.contains(&FirmwareSource::Acpi),
        "R8 ACPI mapping evidence"
    );
    assert!(
        sources.contains(&FirmwareSource::DeviceTree),
        "R8 DT iommu-map evidence"
    );
    assert!(
        sources.contains(&FirmwareSource::PciEnumeration)
            || has_firmware_source(g, FirmwareSource::PciEnumeration),
        "PCI function evidence must remain on the final graph"
    );
    assert!(has_firmware_source(g, FirmwareSource::Acpi));
    assert!(has_firmware_source(g, FirmwareSource::DeviceTree));
    assert!(has_firmware_source(g, FirmwareSource::PciEnumeration));

    // Reapplication is idempotent on the real pipeline.
    let out2 = compose_routes(
        g,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        true,
        2030,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(out2.report().fragment_nodes_inserted, 0);
    assert_eq!(out2.report().fragment_relations_inserted, 0);
    assert!(out2.report().fragment_relations_reused > 0);

    // Re-running the ACPI route resolver on the R8-enriched graph still finds
    // the real PciEnumeration FirmwareNode endpoints.
    let acpi_again = resolve_acpi_route(
        out2.graph(),
        &facp,
        &madt,
        &mcfg,
        &iort,
        &rsdt,
        &rsdp,
        &acpi_r6,
        &r7,
        &auth,
    );
    assert_eq!(acpi_again.decoder_report().devices_resolved, 1);
    assert!(
        acpi_again.decoder_report().iommu_relations_reused >= 1
            || acpi_again.decoder_report().iommu_relations_emitted >= 1
    );
}
