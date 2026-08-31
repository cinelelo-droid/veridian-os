//! Shared R6 PCI/IOMMU fixture helpers for cross-suite reconciliation tests.
//!
//! Layout matches the proven `pci_iommu_reconciliation` platform:
//! ACPI MCFG + IORT SMMUv3 and DT `pci-host-ecam-generic` + `arm,smmu-v3`
//! with full RID coverage under a single authority map entry.

#![allow(dead_code)]
#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiSemanticConfig, AdapterError, AdapterInput, CompositionConflictPolicy,
    CompositionReport, DtbMemoryAuthority, DtbPciDomainPolicy, DtbSemanticConfig,
    FragmentCompositionInput, FragmentId, InterruptTimerMode, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, PciBarEvidenceMode, PciCapabilityDiscovery,
    PciConfigAccess, PciConfigLayout, PciConfigRequest, PciDmaMode, PciEnumerationConfig,
    PciEnumerationMode, PciExtendedCapabilityDiscovery, PciIommuInheritance, PciLocation, Result,
    SourceOrderKey, TimerFrequencyPolicy, compose_fragments, decode_acpi_semantics,
    decode_dtb_semantics, discover_acpi_tables, enumerate_pci_semantics, parse_dtb_envelope,
    pci_host_bus_id,
};
use crate::platform::attributes::{ArchitectureClass, BusClass};
use crate::platform::node::BusNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

pub const SMMU_BASE: u64 = 0x9000_0000;
pub const ECAM_BASE: u64 = 0xE000_0000;

pub type OutAcpi = crate::platform::adapters::SemanticAdapterOutput<
    128,
    256,
    128,
    crate::platform::adapters::AcpiSemanticReport,
>;
pub type OutDtb = crate::platform::adapters::SemanticAdapterOutput<
    128,
    256,
    128,
    crate::platform::adapters::DtbSemanticReport,
>;

pub fn authority() -> IommuSemanticAuthorityMap<16> {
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

/// Decode the shared ACPI R6 fragment (MCFG host + IORT SMMUv3 whole-host).
pub fn decode_acpi(auth: &IommuSemanticAuthorityMap<16>) -> OutAcpi {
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
        AdapterInput::new(
            crate::platform::FirmwareSource::Acpi,
            1,
            0x11,
            &rsdp,
        ),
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

/// Decode the shared Device Tree R6 fragment (generic ECAM host + SMMUv3).
pub fn decode_dt(auth: &IommuSemanticAuthorityMap<16>) -> OutDtb {
    let blob = dtb_blob();
    let env = parse_dtb_envelope(AdapterInput::new(
        crate::platform::FirmwareSource::DeviceTree,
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

pub fn empty_base(gid: u32) -> PlatformGraph<256, 512> {
    PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(gid))
        .unwrap()
        .finalize()
        .unwrap()
}

/// Compose ACPI + DT R6 fragments under explicit `SourceOrderKey`s.
pub fn compose_r6(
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
    .expect("R6 composition");
    (composed.graph().clone(), *composed.report())
}

// ---------------------------------------------------------------------------
// Corpus PCI config backend (host tests only — not production)
// ---------------------------------------------------------------------------

/// Read-only synthetic PCI config space backed by a corpus page.
pub struct CorpusPciConfigSpace<'a> {
    /// Function location served by this page.
    pub location: PciLocation,
    /// CAM (256) or ECAM (up to 4096) layout.
    pub layout: PciConfigLayout,
    /// Immutable configuration bytes.
    pub bytes: &'a [u8],
}

impl<'a> CorpusPciConfigSpace<'a> {
    /// Builds a CAM-oriented page view (standard 256-byte configuration space).
    pub fn cam(location: PciLocation, bytes: &'a [u8]) -> Self {
        Self {
            location,
            layout: PciConfigLayout::Cam,
            bytes,
        }
    }

    /// Builds an ECAM-oriented page view (extended configuration space).
    pub fn ecam(location: PciLocation, bytes: &'a [u8]) -> Self {
        Self {
            location,
            layout: PciConfigLayout::Ecam,
            bytes,
        }
    }
}

impl PciConfigAccess for CorpusPciConfigSpace<'_> {
    fn read(
        &self,
        request: PciConfigRequest,
        buffer: &mut [u8],
    ) -> core::result::Result<(), AdapterError> {
        if request.location() != self.location {
            buffer.fill(0xFF);
            return Ok(());
        }
        let off = request.offset() as usize;
        let end = off
            .checked_add(buffer.len())
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        if end > self.bytes.len() {
            return Err(AdapterError::UnmappedPhysicalRange {
                address: off as u64,
                length: buffer.len() as u64,
            });
        }
        buffer.copy_from_slice(&self.bytes[off..end]);
        Ok(())
    }
}

/// Single R6-valid PCI host graph (segment 0, bus range 0..=255 for ECAM, 0..=0 for CAM).
pub fn single_pci_host_graph(
    layout: PciConfigLayout,
    bus_end: u8,
    gid: u32,
) -> PlatformGraph<32, 64> {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(gid)).unwrap();
    b.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(layout, 0, bus_end).unwrap(),
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    b.finalize().unwrap()
}

/// Default corpus endpoint location `0000:00:01.0`.
pub fn corpus_endpoint_loc() -> PciLocation {
    PciLocation::try_new(0, 0, 1, 0).unwrap()
}

/// Standard-capability enumeration config (no extended discovery).
pub fn corpus_std_enum_config() -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::AssignedOnly,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::Disabled,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap()
}

/// Extended-capability enumeration config (ECAM selected evidence).
pub fn corpus_ext_enum_config() -> PciEnumerationConfig {
    PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::AssignedOnly,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::Disabled,
        PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence,
    )
    .unwrap()
}

/// Runs standard-page enumeration against a CAM host + corpus bytes.
pub fn enumerate_corpus_std(
    bytes: &[u8],
) -> core::result::Result<
    crate::platform::adapters::SemanticAdapterOutput<
        64,
        128,
        64,
        crate::platform::adapters::PciEnumerationReport,
    >,
    AdapterError,
> {
    let base = single_pci_host_graph(PciConfigLayout::Cam, 0, 1);
    let loc = corpus_endpoint_loc();
    let space = CorpusPciConfigSpace::cam(loc, bytes);
    enumerate_pci_semantics::<32, 64, 64, 128, 64, 2, 8, 16, 16, 16, 8, _>(
        FragmentId::new(7),
        &base,
        &space,
        corpus_std_enum_config(),
    )
}

/// Runs extended-page enumeration against an ECAM host + corpus bytes.
pub fn enumerate_corpus_ext(
    bytes: &[u8],
) -> core::result::Result<
    crate::platform::adapters::SemanticAdapterOutput<
        64,
        128,
        64,
        crate::platform::adapters::PciEnumerationReport,
    >,
    AdapterError,
> {
    let base = single_pci_host_graph(PciConfigLayout::Ecam, 255, 1);
    let loc = corpus_endpoint_loc();
    let space = CorpusPciConfigSpace::ecam(loc, bytes);
    enumerate_pci_semantics::<32, 64, 64, 128, 64, 2, 8, 16, 16, 16, 8, _>(
        FragmentId::new(7),
        &base,
        &space,
        corpus_ext_enum_config(),
    )
}
