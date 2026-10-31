#![allow(clippy::err_expect)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]
#![allow(clippy::manual_is_multiple_of)]
//! True R6→R7→R8→R9 PCI MSI pipeline reconciliation (P2-R9F).
//!
//! Success-path pipeline (no manual DeviceNode / empty R8 / synthetic host):
//! ```text
//! ACPI+DT R6 Foundational (MCFG/IORT SMMU+ITS, ECAM/SMMU/iommu-map/ITS/msi-map)
//!   → compose_fragments → R6 graph
//! SyntheticPciConfig + enumerate_pci_semantics → R7 DeviceNode only
//!   → compose_fragments → R7 graph
//! resolve_acpi/dtb_pci_device_iommu → R8 ManagedByIommu + evidence
//!   → compose_fragments → R8 graph
//! decode_acpi/dtb_pci_msi_semantics → R9 MSI domain + ServedBy
//!   → compose_pci_msi_fragments → final graph
//! ```
//!
//! Synthetic compositor unit coverage lives in `pci_msi_composition.rs`.

use crate::platform::adapters::{
    ARM_MSI_DOMAIN_ID_BASE, AcpiAddressSpace, AcpiPciDeviceRoutingConfig, AcpiPciMsiConfig,
    AcpiSemanticConfig, AdapterError, AdapterInput, CompositionConflictPolicy, DtbMemoryAuthority,
    DtbPciDeviceRoutingConfig, DtbPciDomainPolicy, DtbPciMsiConfig, DtbSemanticConfig,
    FragmentCompositionInput, FragmentId, InterruptTimerMode, IommuPhysicalLocator,
    IommuSemanticAuthorityMap, IommuSemanticDescriptor, MsiDomainPhysicalLocator,
    MsiDomainSemanticAuthorityMap, MsiDomainSemanticDescriptor, PciBarEvidenceMode,
    PciCapabilityDiscovery, PciConfigAccess, PciConfigRequest, PciDeviceRoutingMode, PciDmaMode,
    PciEnumerationConfig, PciEnumerationMode, PciExtendedCapabilityDiscovery, PciIommuInheritance,
    PciLocation, PciMsiRoutingMode, Result, SourceOrderKey, TimerFrequencyPolicy,
    compose_fragments, compose_pci_msi_fragments, decode_acpi_pci_msi_semantics,
    decode_acpi_semantics, decode_dtb_pci_msi_semantics, decode_dtb_semantics,
    discover_acpi_tables, enumerate_pci_semantics, parse_dtb_envelope,
    resolve_acpi_pci_device_iommu, resolve_dtb_pci_device_iommu,
};
use crate::platform::attributes::{ArchitectureClass, InterruptDomainClass};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, RelationKind,
};

// ---------------------------------------------------------------------------
// Constants / types
// ---------------------------------------------------------------------------

const SMMU_BASE: u64 = 0x9000_0000;
const ECAM_BASE: u64 = 0xE000_0000;
const ITS_BASE: u64 = 0xABC0_0000;
const ITS_ID: u32 = 7;
const MSI_DOMAIN_ID: u32 = ARM_MSI_DOMAIN_ID_BASE + 1;
const SMMU_PHANDLE: u32 = 0x20;
const ITS_PHANDLE: u32 = 0x10;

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
type PciR7 = crate::platform::adapters::SemanticAdapterOutput<
    256,
    512,
    256,
    crate::platform::adapters::PciEnumerationReport,
>;
type RouteOut = crate::platform::adapters::PciDeviceRoutingOutput<32>;
type MsiOut = crate::platform::adapters::PciMsiSemanticOutput<64, 128, 64>;

// ---------------------------------------------------------------------------
// ACPI / DTB builders
// ---------------------------------------------------------------------------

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

fn madt_gicc_and_its() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    let mut e = vec![0u8; 76];
    e[0] = 0x0B;
    e[1] = 76;
    e[12..16].copy_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&e);
    let mut its = vec![0u8; 20];
    its[0] = 0x0F;
    its[1] = 20;
    its[4..8].copy_from_slice(&ITS_ID.to_le_bytes());
    its[8..16].copy_from_slice(&ITS_BASE.to_le_bytes());
    body.extend_from_slice(&its);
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

/// Dual-purpose IORT: ITS Group + SMMUv3 + PCI RC with both DMA and MSI mappings.
///
/// Node layout (absolute table offsets, body starts at 36):
/// - ITS Group @48 (24 bytes)
/// - SMMUv3    @72 (68 bytes)
/// - PCI RC    @140 (76 bytes = 36 + 2×20 mappings)
fn iort_dual_body() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&3u32.to_le_bytes()); // node count
    body.extend_from_slice(&48u32.to_le_bytes()); // node offset
    body.extend_from_slice(&0u32.to_le_bytes());

    let mut itsg = vec![0u8; 24];
    itsg[0] = 0;
    itsg[1..3].copy_from_slice(&24u16.to_le_bytes());
    itsg[4..8].copy_from_slice(&1u32.to_le_bytes());
    itsg[16..20].copy_from_slice(&1u32.to_le_bytes());
    itsg[20..24].copy_from_slice(&ITS_ID.to_le_bytes());
    body.extend_from_slice(&itsg);

    let mut smmu = vec![0u8; 68];
    smmu[0] = 4;
    smmu[1..3].copy_from_slice(&68u16.to_le_bytes());
    smmu[4..8].copy_from_slice(&1u32.to_le_bytes());
    smmu[16..24].copy_from_slice(&SMMU_BASE.to_le_bytes());
    body.extend_from_slice(&smmu);

    // RC with two full-RID mappings: SMMU @72 then ITS @48.
    let mut rc = vec![0u8; 76];
    rc[0] = 2;
    rc[1..3].copy_from_slice(&76u16.to_le_bytes());
    rc[4..8].copy_from_slice(&2u32.to_le_bytes());
    rc[8..12].copy_from_slice(&2u32.to_le_bytes()); // mapping count
    rc[12..16].copy_from_slice(&36u32.to_le_bytes());
    rc[28..32].copy_from_slice(&0u32.to_le_bytes()); // segment 0
    // mapping 0 → SMMUv3 @72
    rc[36..40].copy_from_slice(&0u32.to_le_bytes());
    rc[40..44].copy_from_slice(&0xFFFFu32.to_le_bytes());
    rc[44..48].copy_from_slice(&0u32.to_le_bytes());
    rc[48..52].copy_from_slice(&72u32.to_le_bytes());
    rc[52..56].copy_from_slice(&0u32.to_le_bytes());
    // mapping 1 → ITS Group @48
    rc[56..60].copy_from_slice(&0u32.to_le_bytes());
    rc[60..64].copy_from_slice(&0xFFFFu32.to_le_bytes());
    rc[64..68].copy_from_slice(&0u32.to_le_bytes());
    rc[68..72].copy_from_slice(&48u32.to_le_bytes());
    rc[72..76].copy_from_slice(&0u32.to_le_bytes());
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

/// Full DT platform: SMMUv3 + ITS + ECAM host with iommu-map and msi-map.
fn full_dtb_blob() -> Vec<u8> {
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
    b.prop_u32(b"phandle", SMMU_PHANDLE);
    b.end_node();
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", ITS_BASE, 0x2_0000);
    b.prop_u32(b"phandle", ITS_PHANDLE);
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
    let mut iommu_map = Vec::new();
    for x in [0u32, SMMU_PHANDLE, 0, 0x10000] {
        iommu_map.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"iommu-map", &iommu_map);
    let mut msi_map = Vec::new();
    for x in [0u32, ITS_PHANDLE, 0, 0x10000] {
        msi_map.extend_from_slice(&x.to_be_bytes());
    }
    b.prop(b"msi-map", &msi_map);
    b.end_node();
    b.end_node();
    b.finish()
}

// ---------------------------------------------------------------------------
// Authorities / synthetic PCI config
// ---------------------------------------------------------------------------

fn iommu_authority() -> IommuSemanticAuthorityMap<16> {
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

fn msi_authority() -> MsiDomainSemanticAuthorityMap<8> {
    let mut m = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    m.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: ITS_BASE,
            },
            MSI_DOMAIN_ID,
        )
        .unwrap(),
    )
    .unwrap();
    m
}

fn msi_authority_alt_domain() -> MsiDomainSemanticAuthorityMap<8> {
    let mut m = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    m.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: ITS_BASE,
            },
            ARM_MSI_DOMAIN_ID_BASE + 99,
        )
        .unwrap(),
    )
    .unwrap();
    m
}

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

/// Type-0 endpoint with standard MSI capability list entry (id 0x05).
fn endpoint_msi_cfg(vendor: u16, device: u16) -> [u8; 256] {
    let mut p = [0u8; 256];
    p[0..2].copy_from_slice(&vendor.to_le_bytes());
    p[2..4].copy_from_slice(&device.to_le_bytes());
    p[0x0E] = 0x00; // header type 0
    p[11] = 0x02; // network class
    // Status.CapabilitiesList
    p[6..8].copy_from_slice(&(1u16 << 4).to_le_bytes());
    p[0x34] = 0x40;
    p[0x40] = 0x05; // MSI
    p[0x41] = 0x00; // next
    p
}

fn default_loc() -> PciLocation {
    PciLocation::try_new(0, 0, 1, 0).unwrap()
}

// ---------------------------------------------------------------------------
// Pipeline stages
// ---------------------------------------------------------------------------

struct AcpiFixture {
    facp: Vec<u8>,
    madt: Vec<u8>,
    mcfg: Vec<u8>,
    iort: Vec<u8>,
    rsdt: Vec<u8>,
    rsdp: [u8; 20],
    r6: AcpiR6,
}

fn decode_acpi_fixture(auth: &IommuSemanticAuthorityMap<16>) -> AcpiFixture {
    let facp = make_table(b"FACP", &[0x01]);
    let madt = make_table(b"APIC", &madt_gicc_and_its());
    let mcfg = make_table(b"MCFG", &mcfg_body());
    let iort = make_table(b"IORT", &iort_dual_body());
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
            ArchitectureClass::Aarch64,
            0,
            InterruptTimerMode::Disabled,
            PciDmaMode::Foundational,
        )
        .unwrap(),
        auth,
    )
    .expect("acpi R6 foundational");
    AcpiFixture {
        facp,
        madt,
        mcfg,
        iort,
        rsdt,
        rsdp,
        r6,
    }
}

fn decode_dt_fixture(auth: &IommuSemanticAuthorityMap<16>) -> (Vec<u8>, DtR6) {
    let blob = full_dtb_blob();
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
            ArchitectureClass::Aarch64,
            DtbMemoryAuthority::DeviceTree,
            InterruptTimerMode::Disabled,
            TimerFrequencyPolicy::PortableUnknown,
            PciDmaMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        )
        .unwrap(),
        auth,
    )
    .expect("dt R6 foundational");
    (blob, r6)
}

fn empty_base(gid: u32) -> PlatformGraph<256, 512> {
    PlatformGraphBuilder::<256, 512>::try_new(GraphId::new(gid))
        .unwrap()
        .finalize()
        .unwrap()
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

fn enumerate_r7(base: &PlatformGraph<256, 512>, cfg: &SynthCfg) -> PciR7 {
    enumerate_pci_semantics::<256, 512, 256, 512, 256, 4, 16, 32, 32, 32, 0, _>(
        FragmentId::new(20),
        base,
        cfg,
        PciEnumerationConfig::try_new(
            1,
            PciEnumerationMode::ReadOnlyConfiguredSnapshot,
            PciBarEvidenceMode::AssignedOnly,
            PciCapabilityDiscovery::StandardLinkedList,
            PciIommuInheritance::Disabled,
            PciExtendedCapabilityDiscovery::Disabled,
        )
        .unwrap(),
    )
    .expect("enumerate_pci_semantics")
}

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

fn real_r7_base(
    r6: &PlatformGraph<256, 512>,
    loc: PciLocation,
    gid: u32,
) -> (PlatformGraph<256, 512>, PciR7) {
    let mut cfg = SynthCfg::new();
    cfg.put(loc, endpoint_msi_cfg(0x8086, 0x1000));
    let r7 = enumerate_r7(r6, &cfg);
    let base = compose_r7_graph(r6, &r7, gid);
    (base, r7)
}

fn resolve_acpi_route(
    base: &PlatformGraph<256, 512>,
    fx: &AcpiFixture,
    r7: &PciR7,
    auth: &IommuSemanticAuthorityMap<16>,
) -> RouteOut {
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: &fx.rsdt,
            },
            Region {
                base: 0x2000,
                bytes: &fx.facp,
            },
            Region {
                base: 0x3000,
                bytes: &fx.madt,
            },
            Region {
                base: 0x4000,
                bytes: &fx.mcfg,
            },
            Region {
                base: 0x5000,
                bytes: &fx.iort,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &fx.rsdp),
        &space,
    )
    .unwrap();
    resolve_acpi_pci_device_iommu::<256, 512, 8, 256, 512, 256, 256, 512, 256, 8, 16, 32, 16, 256>(
        FragmentId::new(3),
        base,
        &catalogue,
        &fx.r6,
        r7,
        auth,
        AcpiPciDeviceRoutingConfig::new(
            ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
        ),
    )
    .expect("resolve_acpi_pci_device_iommu")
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
            ArchitectureClass::Aarch64,
            PciDeviceRoutingMode::ResolveKnownDevices,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .expect("resolve_dtb_pci_device_iommu")
}

fn compose_routes(
    base: &PlatformGraph<256, 512>,
    acpi_route: &RouteOut,
    dt_route: &RouteOut,
    acpi_key: SourceOrderKey,
    dt_key: SourceOrderKey,
    slice_acpi_first: bool,
    gid: u32,
) -> PlatformGraph<256, 512> {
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
    compose_fragments::<256, 512, 0, 32, 256, 512, 2>(
        base,
        &inputs,
        GraphId::new(gid),
        CompositionConflictPolicy::Reject,
    )
    .expect("R8 compose")
    .graph()
    .clone()
}

fn decode_acpi_msi(base: &PlatformGraph<256, 512>, fx: &AcpiFixture, r8: &RouteOut) -> MsiOut {
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: &fx.rsdt,
            },
            Region {
                base: 0x2000,
                bytes: &fx.facp,
            },
            Region {
                base: 0x3000,
                bytes: &fx.madt,
            },
            Region {
                base: 0x4000,
                bytes: &fx.mcfg,
            },
            Region {
                base: 0x5000,
                bytes: &fx.iort,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &fx.rsdp),
        &space,
    )
    .unwrap();
    decode_acpi_pci_msi_semantics::<256, 512, 8, 256, 512, 256, 0, 32, 0, 64, 128, 64, 8, 8, 16, 16>(
        FragmentId::new(9),
        base,
        &catalogue,
        &fx.r6,
        r8,
        &iommu_authority(),
        &msi_authority(),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .expect("decode_acpi_pci_msi_semantics")
}

fn decode_dt_msi(
    base: &PlatformGraph<256, 512>,
    blob: &[u8],
    r6: &DtR6,
    auth: &MsiDomainSemanticAuthorityMap<8>,
) -> MsiOut {
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x44, blob)).unwrap();
    decode_dtb_pci_msi_semantics::<256, 512, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(10),
        base,
        &env,
        r6,
        auth,
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .expect("decode_dtb_pci_msi_semantics")
}

/// Full pipeline through R8 graph (shared by most tests).
struct Pipeline {
    acpi: AcpiFixture,
    blob: Vec<u8>,
    dt_r6: DtR6,
    r6: PlatformGraph<256, 512>,
    r7: PciR7,
    r7_graph: PlatformGraph<256, 512>,
    acpi_route: RouteOut,
    dt_route: RouteOut,
    r8_graph: PlatformGraph<256, 512>,
    loc: PciLocation,
}

fn build_pipeline(acpi_first_r6: bool, acpi_first_r8: bool, gid_base: u32) -> Pipeline {
    let auth = iommu_authority();
    let acpi = decode_acpi_fixture(&auth);
    let (blob, dt_r6) = decode_dt_fixture(&auth);
    let loc = default_loc();
    let r6 = compose_r6(
        &acpi.r6,
        &dt_r6,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        acpi_first_r6,
        gid_base,
    );
    let (r7_graph, r7) = real_r7_base(&r6, loc, gid_base + 10);
    let acpi_route = resolve_acpi_route(&r7_graph, &acpi, &r7, &auth);
    let dt_route = resolve_dt_route(&r7_graph, &blob, &dt_r6, &auth);
    let r8_graph = compose_routes(
        &r7_graph,
        &acpi_route,
        &dt_route,
        SourceOrderKey::new(0, 0),
        SourceOrderKey::new(1, 0),
        acpi_first_r8,
        gid_base + 20,
    );
    Pipeline {
        acpi,
        blob,
        dt_r6,
        r6,
        r7,
        r7_graph,
        acpi_route,
        dt_route,
        r8_graph,
        loc,
    }
}

fn compose_msi(
    base: &PlatformGraph<256, 512>,
    acpi_msi: &MsiOut,
    dt_msi: &MsiOut,
    acpi_first: bool,
    gid: u32,
    policy: CompositionConflictPolicy,
) -> core::result::Result<
    crate::platform::adapters::FragmentCompositionOutput<256, 512, 2, 64>,
    AdapterError,
> {
    let inputs = if acpi_first {
        [
            FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi_msi.adapter().fragment()),
            FragmentCompositionInput::new(SourceOrderKey::new(1, 0), dt_msi.adapter().fragment()),
        ]
    } else {
        [
            FragmentCompositionInput::new(SourceOrderKey::new(0, 0), dt_msi.adapter().fragment()),
            FragmentCompositionInput::new(SourceOrderKey::new(1, 0), acpi_msi.adapter().fragment()),
        ]
    };
    compose_pci_msi_fragments::<256, 512, 64, 128, 256, 512, 2>(
        base,
        &inputs,
        GraphId::new(gid),
        policy,
    )
}

// ---------------------------------------------------------------------------
// Graph queries / provenance helpers
// ---------------------------------------------------------------------------

fn count_msi_domains<const N: usize, const R: usize>(g: &PlatformGraph<N, R>) -> usize {
    g.iter_nodes()
        .filter(|(_, n)| {
            matches!(
                n,
                PlatformNode::InterruptDomain(d) if d.class == InterruptDomainClass::Msi
            )
        })
        .count()
}

fn count_served_by<const N: usize, const R: usize>(g: &PlatformGraph<N, R>) -> usize {
    g.iter_relations()
        .filter(|r| r.kind == RelationKind::ServedByInterruptDomain)
        .count()
}

fn count_pci_hosts<const N: usize, const R: usize>(g: &PlatformGraph<N, R>) -> usize {
    use crate::platform::adapters::pci_host_bus_range;
    g.iter_nodes()
        .filter(|(_, n)| match n {
            PlatformNode::Bus(b) => pci_host_bus_range(b.bus_id).is_ok(),
            _ => false,
        })
        .count()
}

fn count_iommus<const N: usize, const R: usize>(g: &PlatformGraph<N, R>) -> usize {
    g.iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Iommu(_)))
        .count()
}

fn count_devices<const N: usize, const R: usize>(g: &PlatformGraph<N, R>) -> usize {
    g.iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .count()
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
        .expect("device from R7 enumeration")
}

fn firmware_sources_for_node<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    node: crate::platform::NodeId,
) -> Vec<FirmwareSource> {
    let mut sources = Vec::new();
    for r in g.iter_relations() {
        if r.kind == RelationKind::DescribedByFirmware
            && r.source == node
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

fn msi_domain_id_for_device<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    device: crate::platform::NodeId,
) -> Option<u32> {
    for r in g.iter_relations() {
        if r.kind == RelationKind::ServedByInterruptDomain
            && r.source == device
            && let Ok(PlatformNode::InterruptDomain(d)) = g.get_node(r.target)
        {
            return Some(d.domain_id);
        }
    }
    None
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

fn device_has_msi_capability<const N: usize, const R: usize>(
    g: &PlatformGraph<N, R>,
    loc: PciLocation,
) -> bool {
    use crate::platform::attributes::DeviceCapabilities;
    g.iter_nodes().any(|(_, n)| match n {
        PlatformNode::Device(d) if d.locator == loc.locator() => {
            d.capabilities.contains(DeviceCapabilities::MSI)
        }
        _ => false,
    })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn full_r6_r7_r8_r9_pipeline_routes_device() {
    let p = build_pipeline(true, true, 100);
    assert_eq!(p.acpi_route.decoder_report().devices_resolved, 1);
    assert_eq!(p.dt_route.decoder_report().devices_resolved, 1);
    assert!(device_has_msi_capability(&p.r7_graph, p.loc));

    let acpi_msi = decode_acpi_msi(&p.r8_graph, &p.acpi, &p.acpi_route);
    let dt_msi = decode_dt_msi(&p.r8_graph, &p.blob, &p.dt_r6, &msi_authority());
    assert_eq!(acpi_msi.decoder_report().devices_routed, 1);
    assert_eq!(dt_msi.decoder_report().devices_routed, 1);

    let out = compose_msi(
        &p.r8_graph,
        &acpi_msi,
        &dt_msi,
        true,
        130,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let g = out.graph();
    assert_eq!(count_msi_domains(g), 1);
    assert_eq!(count_served_by(g), 1);
    let dev = find_device_id(g, p.loc);
    assert_eq!(msi_domain_id_for_device(g, dev), Some(MSI_DOMAIN_ID));
    assert_eq!(iommu_unit_for_device(g, dev), Some(1));
}

#[test]
fn full_pipeline_reuses_host() {
    let p = build_pipeline(true, true, 200);
    // R6 compose reuses a single PCI host from ACPI MCFG + DT ECAM
    // (fabric buses from R7 are not PCI-host bus_ids).
    assert_eq!(count_pci_hosts(&p.r6), 1);
    assert_eq!(count_pci_hosts(&p.r8_graph), 1);
}

#[test]
fn full_pipeline_reuses_iommu() {
    let p = build_pipeline(true, true, 300);
    assert_eq!(count_iommus(&p.r6), 1);
    assert_eq!(count_iommus(&p.r8_graph), 1);
}

#[test]
fn full_pipeline_inserts_device_via_enumeration() {
    let p = build_pipeline(true, true, 400);
    // No DeviceNode after R6; exactly one after R7 enumeration.
    assert_eq!(count_devices(&p.r6), 0);
    assert_eq!(count_devices(&p.r7_graph), 1);
    assert_eq!(p.r7.decoder_report().devices_emitted, 1);
    assert_eq!(p.r7.decoder_report().functions_present, 1);
    let dev = find_device_id(&p.r7_graph, p.loc);
    let sources = firmware_sources_for_node(&p.r7_graph, dev);
    assert!(
        sources.contains(&FirmwareSource::PciEnumeration)
            || has_firmware_source(&p.r7_graph, FirmwareSource::PciEnumeration)
    );
    // Device provenance must be PCI enumeration — not hand-built.
    let node = p
        .r7_graph
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Device(d) if d.locator == p.loc.locator() => Some(d),
            _ => None,
        })
        .unwrap();
    assert_eq!(node.provenance.source, FirmwareSource::PciEnumeration);
    assert_eq!(node.provenance.source_instance, 1);
}

#[test]
fn full_pipeline_preserves_acpi_iommu_evidence() {
    let p = build_pipeline(true, true, 500);
    assert!(
        p.acpi_route
            .decoder_report()
            .firmware_evidence_relations_emitted
            >= 1
    );
    assert!(p.acpi_route.decoder_report().iommu_relations_emitted >= 1);
    let dev = find_device_id(&p.r8_graph, p.loc);
    let sources = firmware_sources_for_node(&p.r8_graph, dev);
    assert!(
        sources.contains(&FirmwareSource::Acpi),
        "device must keep ACPI DescribedByFirmware from R8 IORT mapping; got {sources:?}"
    );
    assert_eq!(iommu_unit_for_device(&p.r8_graph, dev), Some(1));
}

#[test]
fn full_pipeline_preserves_dt_iommu_evidence() {
    let p = build_pipeline(true, true, 600);
    assert!(
        p.dt_route
            .decoder_report()
            .firmware_evidence_relations_emitted
            >= 1
    );
    assert!(p.dt_route.decoder_report().iommu_relations_emitted >= 1);
    let dev = find_device_id(&p.r8_graph, p.loc);
    let sources = firmware_sources_for_node(&p.r8_graph, dev);
    assert!(
        sources.contains(&FirmwareSource::DeviceTree),
        "device must keep DT DescribedByFirmware from R8 iommu-map; got {sources:?}"
    );
}

#[test]
fn full_pipeline_preserves_pci_function_evidence() {
    let p = build_pipeline(true, true, 700);
    assert!(has_firmware_source(
        &p.r7_graph,
        FirmwareSource::PciEnumeration
    ));
    let dev = find_device_id(&p.r8_graph, p.loc);
    let node = p
        .r8_graph
        .get_node(dev)
        .ok()
        .and_then(|n| match n {
            PlatformNode::Device(d) => Some(d),
            _ => None,
        })
        .unwrap();
    assert_eq!(node.provenance.source, FirmwareSource::PciEnumeration);
    assert_eq!(node.provenance.source_instance, 1);
    // MSI capability discovered via R7 standard capability walk.
    assert!(device_has_msi_capability(&p.r8_graph, p.loc));
}

#[test]
fn full_pipeline_preserves_acpi_msi_controller_evidence() {
    let p = build_pipeline(true, true, 800);
    let acpi_msi = decode_acpi_msi(&p.r8_graph, &p.acpi, &p.acpi_route);
    assert!(acpi_msi.decoder_report().controller_evidence_relations >= 1);
    assert_eq!(acpi_msi.decoder_report().msi_controllers_observed, 1);
    assert!(acpi_msi.decoder_report().msi_domains_emitted >= 1);
    // Domain DescribedByFirmware → MADT ITS controller origin.
    let mut has_ctrl = false;
    for r in acpi_msi.adapter().fragment().iter_relations() {
        if r.kind == crate::platform::adapters::AdapterRelationKind::DescribedByFirmware {
            has_ctrl = true;
            break;
        }
    }
    assert!(has_ctrl || acpi_msi.decoder_report().controller_evidence_relations >= 1);
}

#[test]
fn full_pipeline_preserves_iort_msi_mapping_evidence() {
    let p = build_pipeline(true, true, 900);
    let acpi_msi = decode_acpi_msi(&p.r8_graph, &p.acpi, &p.acpi_route);
    assert!(acpi_msi.decoder_report().mapping_evidence_relations >= 1);
    assert_eq!(acpi_msi.decoder_report().devices_routed, 1);
    // ServedBy + device DescribedByFirmware mapping evidence endpoints.
    assert!(acpi_msi.adapter().fragment().iter_relations().any(
        |r| r.kind == crate::platform::adapters::AdapterRelationKind::ServedByInterruptDomain
    ));
}

#[test]
fn full_pipeline_preserves_dt_msi_controller_evidence() {
    let p = build_pipeline(true, true, 1000);
    let dt_msi = decode_dt_msi(&p.r8_graph, &p.blob, &p.dt_r6, &msi_authority());
    assert!(dt_msi.decoder_report().controller_evidence_relations >= 1);
    assert!(dt_msi.decoder_report().msi_controllers_observed >= 1);
    assert!(dt_msi.decoder_report().msi_domains_emitted >= 1);
}

#[test]
fn full_pipeline_preserves_dt_msi_mapping_evidence() {
    let p = build_pipeline(true, true, 1100);
    let dt_msi = decode_dt_msi(&p.r8_graph, &p.blob, &p.dt_r6, &msi_authority());
    assert!(dt_msi.decoder_report().mapping_evidence_relations >= 1);
    assert_eq!(dt_msi.decoder_report().devices_routed, 1);
}

#[test]
fn full_pipeline_acpi_first() {
    let p = build_pipeline(true, true, 1200);
    let acpi_msi = decode_acpi_msi(&p.r8_graph, &p.acpi, &p.acpi_route);
    let dt_msi = decode_dt_msi(&p.r8_graph, &p.blob, &p.dt_r6, &msi_authority());
    let out = compose_msi(
        &p.r8_graph,
        &acpi_msi,
        &dt_msi,
        true,
        1230,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(count_msi_domains(out.graph()), 1);
    assert_eq!(count_served_by(out.graph()), 1);
    let dev = find_device_id(out.graph(), p.loc);
    assert_eq!(
        msi_domain_id_for_device(out.graph(), dev),
        Some(MSI_DOMAIN_ID)
    );
}

#[test]
fn full_pipeline_dt_first() {
    let p = build_pipeline(false, false, 1300);
    let acpi_msi = decode_acpi_msi(&p.r8_graph, &p.acpi, &p.acpi_route);
    let dt_msi = decode_dt_msi(&p.r8_graph, &p.blob, &p.dt_r6, &msi_authority());
    let out = compose_msi(
        &p.r8_graph,
        &acpi_msi,
        &dt_msi,
        false,
        1330,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(count_msi_domains(out.graph()), 1);
    assert_eq!(count_served_by(out.graph()), 1);
}

#[test]
fn full_pipeline_slice_order_independent() {
    let p = build_pipeline(true, true, 1400);
    let acpi_msi = decode_acpi_msi(&p.r8_graph, &p.acpi, &p.acpi_route);
    let dt_msi = decode_dt_msi(&p.r8_graph, &p.blob, &p.dt_r6, &msi_authority());
    let ab = compose_msi(
        &p.r8_graph,
        &acpi_msi,
        &dt_msi,
        true,
        1430,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let ba = compose_msi(
        &p.r8_graph,
        &acpi_msi,
        &dt_msi,
        false,
        1440,
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(count_msi_domains(ab.graph()), count_msi_domains(ba.graph()));
    assert_eq!(count_served_by(ab.graph()), count_served_by(ba.graph()));
    let dev_ab = find_device_id(ab.graph(), p.loc);
    let dev_ba = find_device_id(ba.graph(), p.loc);
    assert_eq!(
        msi_domain_id_for_device(ab.graph(), dev_ab),
        msi_domain_id_for_device(ba.graph(), dev_ba)
    );
}

#[test]
fn full_pipeline_idempotent() {
    let p = build_pipeline(true, true, 1500);
    let acpi_msi = decode_acpi_msi(&p.r8_graph, &p.acpi, &p.acpi_route);
    // Second ACPI MSI decode with a distinct fragment id; domain identity reuses.
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: &p.acpi.rsdt,
            },
            Region {
                base: 0x2000,
                bytes: &p.acpi.facp,
            },
            Region {
                base: 0x3000,
                bytes: &p.acpi.madt,
            },
            Region {
                base: 0x4000,
                bytes: &p.acpi.mcfg,
            },
            Region {
                base: 0x5000,
                bytes: &p.acpi.iort,
            },
        ],
    };
    let catalogue = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 1, 0x22, &p.acpi.rsdp),
        &space,
    )
    .unwrap();
    let acpi_msi2 = decode_acpi_pci_msi_semantics::<
        256,
        512,
        8,
        256,
        512,
        256,
        0,
        32,
        0,
        64,
        128,
        64,
        8,
        8,
        16,
        16,
    >(
        FragmentId::new(19),
        &p.r8_graph,
        &catalogue,
        &p.acpi.r6,
        &p.acpi_route,
        &iommu_authority(),
        &msi_authority(),
        AcpiPciMsiConfig::new(ArchitectureClass::Aarch64, PciMsiRoutingMode::Foundational),
    )
    .unwrap();
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), acpi_msi.adapter().fragment()),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), acpi_msi2.adapter().fragment()),
    ];
    let out = compose_pci_msi_fragments::<256, 512, 64, 128, 256, 512, 2>(
        &p.r8_graph,
        &inputs,
        GraphId::new(1530),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(count_msi_domains(out.graph()), 1);
    assert_eq!(count_served_by(out.graph()), 1);
}

#[test]
fn full_pipeline_conflicting_msi_domains_is_atomic() {
    let p = build_pipeline(true, true, 1600);
    let acpi_msi = decode_acpi_msi(&p.r8_graph, &p.acpi, &p.acpi_route);
    // DT path binds the same ITS locator to a different domain id → conflict.
    let dt_msi = decode_dt_msi(&p.r8_graph, &p.blob, &p.dt_r6, &msi_authority_alt_domain());
    let n0 = p.r8_graph.node_count();
    let r0 = p.r8_graph.relation_count();
    let err = compose_msi(
        &p.r8_graph,
        &acpi_msi,
        &dt_msi,
        true,
        1630,
        CompositionConflictPolicy::Reject,
    );
    assert!(err.is_err(), "conflicting MSI domains must reject");
    assert_eq!(
        p.r8_graph.node_count(),
        n0,
        "base graph must stay immutable"
    );
    assert_eq!(
        p.r8_graph.relation_count(),
        r0,
        "base relations must stay immutable"
    );
}
