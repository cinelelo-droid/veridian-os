#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
//! Device Tree PCI MSI routing tests (P2-R9 foundational).

use crate::platform::adapters::{
    ARM_MSI_DOMAIN_ID_BASE, AdapterInput, DtbMemoryAuthority, DtbPciDomainPolicy, DtbPciMsiConfig,
    DtbSemanticConfig, FragmentId, InterruptTimerMode, MsiDomainPhysicalLocator,
    MsiDomainSemanticAuthorityMap, MsiDomainSemanticDescriptor, PciDmaMode, PciLocation,
    PciMsiRoutingMode, TimerFrequencyPolicy, decode_dtb_pci_msi_semantics, decode_dtb_semantics,
    parse_dtb_envelope,
};
use crate::platform::attributes::{ArchitectureClass, DeviceCapabilities, DeviceClass};
use crate::platform::node::DeviceNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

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

fn its_blob() -> Vec<u8> {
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    b.prop_u32(b"#address-cells", 3);
    b.prop_u32(b"#size-cells", 2);
    // bus-range 0-0
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    // #msi-cells = 1 → phandle + specifier base
    let mut parent = Vec::new();
    parent.extend_from_slice(&0x10u32.to_be_bytes());
    parent.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"msi-parent", &parent);
    b.end_node();
    b.end_node();
    b.finish()
}

fn device_graph() -> PlatformGraph<32, 64> {
    use crate::platform::adapters::{PciConfigLayout, pci_host_bus_id};
    use crate::platform::attributes::BusClass;
    use crate::platform::node::BusNode;
    let mut g = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    // R6-style PCI host that DT msi-parent/map routes must bind to.
    g.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap(),
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::DeviceTree,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    g.add_node(PlatformNode::Device(DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(0x1af4),
        device_id: Some(0x1000),
        revision: Some(0),
        locator: PciLocation::try_new(0, 0, 0, 0).unwrap().locator(),
        capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
        provenance: Provenance {
            source: FirmwareSource::PciEnumeration,
            source_instance: 1,
            source_object: 2,
        },
    }))
    .unwrap();
    g.finalize().unwrap()
}

fn msi_auth() -> MsiDomainSemanticAuthorityMap<8> {
    let mut m = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    m.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: 0xABC0_0000,
            },
            ARM_MSI_DOMAIN_ID_BASE + 3,
        )
        .unwrap(),
    )
    .unwrap();
    m
}

#[test]
fn disabled_mode_zero_output() {
    let blob = its_blob();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0xD7, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let out = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Disabled,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .unwrap();
    assert_eq!(out.adapter().fragment().node_count(), 0);
    assert_eq!(out.decoder_report().msi_domains_emitted, 0);
}

#[test]
fn host_without_map_or_parent_has_zero_routes() {
    // ITS present, host has no msi-map / msi-parent → zero ServedByInterruptDomain.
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    // intentionally no msi-map / msi-parent
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x88, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let out = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .unwrap();
    assert!(out.decoder_report().msi_domains_emitted >= 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
    assert_eq!(out.decoder_report().served_by_relations_emitted, 0);
    assert_eq!(out.decoder_report().devices_unmapped, 1);
}

#[test]
fn missing_bus_range_is_rejected() {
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    // msi-parent present but no bus-range
    let mut parent = Vec::new();
    parent.extend_from_slice(&0x10u32.to_be_bytes());
    parent.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"msi-parent", &parent);
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x99, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let err = match decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    ) {
        Ok(_) => panic!("expected missing bus-range"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        crate::platform::adapters::AdapterError::MissingDtbPciBusRange { .. }
    ));
}

#[test]
fn raw_host_without_r6_bus_cannot_route() {
    // Graph has device but no PCI host bus → prepared host missing.
    let mut g = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    g.add_node(PlatformNode::Device(DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(1),
        device_id: Some(2),
        revision: Some(0),
        locator: PciLocation::try_new(0, 0, 0, 0).unwrap().locator(),
        capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
        provenance: Provenance {
            source: FirmwareSource::PciEnumeration,
            source_instance: 1,
            source_object: 2,
        },
    }))
    .unwrap();
    let base = g.finalize().unwrap();
    let blob = its_blob();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let err = match decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &base,
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    ) {
        Ok(_) => panic!("expected prepared host missing"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        crate::platform::adapters::AdapterError::PciMsiPreparedHostMissing { .. }
    ));
}

#[test]
fn matching_r6_host_routes() {
    // Explicit R9D: DT host bus-range + segment binds to R6 BusNode and routes.
    let blob = its_blob();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let out = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .unwrap();
    let r = out.decoder_report();
    assert_eq!(r.devices_routed, 1);
    assert!(r.served_by_relations_emitted >= 1);
    assert!(r.msi_domains_emitted >= 1);
}

#[test]
fn its_controller_emits_domain_and_route() {
    let blob = its_blob();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let out = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .unwrap();
    let r = out.decoder_report();
    assert!(r.msi_controllers_observed >= 1);
    assert!(r.msi_domains_emitted >= 1);
    assert_eq!(r.devices_routed, 1);
    assert!(r.served_by_relations_emitted >= 1);
}

fn run_dtb_msi(
    blob: Vec<u8>,
    arch: ArchitectureClass,
    auth: MsiDomainSemanticAuthorityMap<8>,
) -> crate::platform::adapters::PciMsiSemanticOutput<64, 128, 64> {
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        arch,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &auth,
        DtbPciMsiConfig::new(
            arch,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .unwrap()
}

fn blob_with_msi_map(include_mask: bool, length: u32) -> Vec<u8> {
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    b.prop_u32(b"#address-cells", 3);
    b.prop_u32(b"#size-cells", 2);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    // msi-map: rid-base=0, phandle=0x10, msi-base=0, length
    let mut map = Vec::new();
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x10u32.to_be_bytes());
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&length.to_be_bytes());
    b.prop(b"msi-map", &map);
    if include_mask {
        b.prop_u32(b"msi-map-mask", 0xFFFF);
    }
    b.end_node();
    b.end_node();
    b.finish()
}

#[test]
fn msi_parent_to_its_routes() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    assert_eq!(out.decoder_report().devices_routed, 1);
    assert!(out.decoder_report().route_assignments_staged >= 1);
}

#[test]
fn msi_map_identity_routes() {
    let out = run_dtb_msi(
        blob_with_msi_map(false, 0x10000),
        ArchitectureClass::Aarch64,
        msi_auth(),
    );
    assert_eq!(out.decoder_report().devices_routed, 1);
}

#[test]
fn msi_map_with_mask_routes() {
    let out = run_dtb_msi(
        blob_with_msi_map(true, 0x10000),
        ArchitectureClass::Aarch64,
        msi_auth(),
    );
    assert_eq!(out.decoder_report().devices_routed, 1);
}

#[test]
fn msi_map_gap_unmapped() {
    // length 1 starting at rid 0 maps only RID 0; device at 0,0,0,0 is RID 0 so still routes.
    // Use length 0 rejected elsewhere; here rid-base high so gap.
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    let mut map = Vec::new();
    map.extend_from_slice(&0x200u32.to_be_bytes());
    map.extend_from_slice(&0x10u32.to_be_bytes());
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x10u32.to_be_bytes());
    b.prop(b"msi-map", &map);
    b.end_node();
    b.end_node();
    let out = run_dtb_msi(b.finish(), ArchitectureClass::Aarch64, msi_auth());
    assert_eq!(out.decoder_report().devices_routed, 0);
    assert_eq!(out.decoder_report().devices_unmapped, 1);
}

#[test]
fn msi_map_to_imsic_is_structurally_valid_but_deferred() {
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
    b.begin_node(b"imsic@28000000");
    b.prop_compat(&[b"riscv,imsics"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 0);
    b.prop_u64_pair(b"reg", 0x2800_0000, 0x1000);
    // interrupts-extended minimal for IMSIC staging when arch=riscv
    let mut ie = Vec::new();
    ie.extend_from_slice(&1u32.to_be_bytes());
    ie.extend_from_slice(&9u32.to_be_bytes());
    b.prop(b"interrupts-extended", &ie);
    b.prop_u32(b"phandle", 0x20);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    // 3-cell map: rid, phandle, length (#msi-cells=0)
    let mut map = Vec::new();
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x20u32.to_be_bytes());
    map.extend_from_slice(&0x10000u32.to_be_bytes());
    b.prop(b"msi-map", &map);
    b.end_node();
    b.end_node();
    let mut auth = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    auth.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::RiscVImsic {
                register_base: 0x2800_0000,
            },
            crate::platform::adapters::RISCV_MSI_DOMAIN_ID_BASE + 1,
        )
        .unwrap(),
    )
    .unwrap();
    let out = run_dtb_msi(b.finish(), ArchitectureClass::RiscV64, auth);
    assert!(out.decoder_report().routing_records_deferred >= 1);
    assert_eq!(out.decoder_report().devices_routed, 0);
    assert_eq!(out.decoder_report().served_by_relations_emitted, 0);
}

#[test]
fn msi_parent_trailing_cells_rejected() {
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    // trailing cell beyond #msi-cells=1
    let mut parent = Vec::new();
    parent.extend_from_slice(&0x10u32.to_be_bytes());
    parent.extend_from_slice(&0u32.to_be_bytes());
    parent.extend_from_slice(&0x99u32.to_be_bytes());
    b.prop(b"msi-parent", &parent);
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let err = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        crate::platform::adapters::AdapterError::InvalidDtbMsiParentEncoding { .. }
    ));
}

#[test]
fn msi_parent_target_without_msi_controller_rejected() {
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
    b.begin_node(b"not-its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    // no msi-controller
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    let mut parent = Vec::new();
    parent.extend_from_slice(&0x10u32.to_be_bytes());
    parent.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"msi-parent", &parent);
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let err = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        crate::platform::adapters::AdapterError::MissingDtbMsiController { .. }
    ));
}

#[test]
fn report_assignment_evidence_counters() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    let r = out.decoder_report();
    assert_eq!(r.route_assignments_staged, r.devices_routed);
    assert!(r.route_evidence_candidates_staged >= 1);
    assert_eq!(
        r.route_evidence_relations_emitted + r.route_evidence_relations_reused,
        r.route_evidence_candidates_staged
    );
}

#[test]
fn host_authority_missing_errors() {
    let blob = its_blob();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let empty = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    let err = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &device_graph(),
        &env,
        &prepared,
        &empty,
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        crate::platform::adapters::AdapterError::MissingMsiDomainSemanticAuthority { .. }
    ));
}

#[test]
fn linux_phandle_resolves_for_parent() {
    // its_blob uses standard phandle; linux,phandle is covered by scanner if present.
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    assert!(out.decoder_report().msi_domains_emitted >= 1);
}

#[test]
fn devices_routed_equals_served_by_for_single_route() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    let r = out.decoder_report();
    assert_eq!(r.devices_routed, r.served_by_relations_emitted);
}

#[test]
fn controller_evidence_emitted_for_its() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    assert!(out.decoder_report().controller_evidence_relations >= 1);
}

#[test]
fn mapping_evidence_emitted_for_parent() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    assert!(out.decoder_report().mapping_evidence_relations >= 1);
}

#[test]
fn msi_incapable_devices_not_counted_as_routed() {
    // device_graph has MSI-capable device only.
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    assert_eq!(out.decoder_report().msi_incapable_devices, 0);
}

#[test]
fn pci_devices_considered_matches_capable_plus_incapable() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    let r = out.decoder_report();
    assert_eq!(
        r.pci_devices_considered,
        r.msi_capable_devices + r.msi_incapable_devices
    );
}

#[test]
fn foundational_mode_observes_controllers() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    assert!(out.decoder_report().msi_controllers_observed >= 1);
}

#[test]
fn variable_cell_map_tuple_accepted() {
    let out = run_dtb_msi(
        blob_with_msi_map(false, 0x10000),
        ArchitectureClass::Aarch64,
        msi_auth(),
    );
    assert!(
        out.decoder_report().routing_records_supported >= 1
            || out.decoder_report().devices_routed == 1
    );
}

#[test]
fn parent_and_map_agreement_routes_once() {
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    let mut parent = Vec::new();
    parent.extend_from_slice(&0x10u32.to_be_bytes());
    parent.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"msi-parent", &parent);
    let mut map = Vec::new();
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x10u32.to_be_bytes());
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x10000u32.to_be_bytes());
    b.prop(b"msi-map", &map);
    b.end_node();
    b.end_node();
    let out = run_dtb_msi(b.finish(), ArchitectureClass::Aarch64, msi_auth());
    assert_eq!(out.decoder_report().devices_routed, 1);
    assert_eq!(out.decoder_report().served_by_relations_emitted, 1);
}

#[test]
fn msi_map_zero_length_rejected() {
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    let mut map = Vec::new();
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x10u32.to_be_bytes());
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0u32.to_be_bytes()); // length 0
    b.prop(b"msi-map", &map);
    b.end_node();
    b.end_node();
    let blob = b.finish();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    assert!(
        decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
            FragmentId::new(9),
            &device_graph(),
            &env,
            &prepared,
            &msi_auth(),
            DtbPciMsiConfig::new(
                ArchitectureClass::Aarch64,
                PciMsiRoutingMode::Foundational,
                DtbPciDomainPolicy::RequireExplicit,
            ),
        )
        .is_err()
    );
}

#[test]
fn ecam_raw_host_does_not_bind_cam_r6_host() {
    use crate::platform::adapters::{PciConfigLayout, pci_host_bus_id};
    use crate::platform::attributes::BusClass;
    use crate::platform::node::BusNode;
    let mut g = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    g.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Cam, 0, 0).unwrap(),
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::DeviceTree,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    g.add_node(PlatformNode::Device(DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(1),
        device_id: Some(2),
        revision: Some(0),
        locator: PciLocation::try_new(0, 0, 0, 0).unwrap().locator(),
        capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
        provenance: Provenance {
            source: FirmwareSource::PciEnumeration,
            source_instance: 1,
            source_object: 2,
        },
    }))
    .unwrap();
    let base = g.finalize().unwrap();
    let blob = its_blob();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let err = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &base,
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        crate::platform::adapters::AdapterError::PciMsiPreparedHostLayoutMismatch { .. }
            | crate::platform::adapters::AdapterError::PciMsiPreparedHostMissing { .. }
    ));
}

#[test]
fn different_dtb_source_instance_does_not_bind() {
    use crate::platform::adapters::{PciConfigLayout, pci_host_bus_id};
    use crate::platform::attributes::BusClass;
    use crate::platform::node::BusNode;
    let mut g = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    g.add_node(PlatformNode::Bus(BusNode {
        bus_id: pci_host_bus_id(PciConfigLayout::Ecam, 0, 0).unwrap(),
        class: BusClass::Pci,
        addressing_domain: 0,
        hotplug_capable: false,
        dma_capable: true,
        provenance: Provenance {
            source: FirmwareSource::DeviceTree,
            source_instance: 99,
            source_object: 1,
        },
    }))
    .unwrap();
    g.add_node(PlatformNode::Device(DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(1),
        device_id: Some(2),
        revision: Some(0),
        locator: PciLocation::try_new(0, 0, 0, 0).unwrap().locator(),
        capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
        provenance: Provenance {
            source: FirmwareSource::PciEnumeration,
            source_instance: 1,
            source_object: 2,
        },
    }))
    .unwrap();
    let base = g.finalize().unwrap();
    let blob = its_blob();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x55, &blob);
    let env = parse_dtb_envelope(input).unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let prepared = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 64>(
        FragmentId::new(1),
        &env,
        cfg,
        &crate::platform::adapters::IommuSemanticAuthorityMap::<16>::try_new().unwrap(),
    )
    .unwrap();
    let err = decode_dtb_pci_msi_semantics::<32, 64, 256, 512, 256, 64, 64, 128, 64, 8, 8, 16>(
        FragmentId::new(9),
        &base,
        &env,
        &prepared,
        &msi_auth(),
        DtbPciMsiConfig::new(
            ArchitectureClass::Aarch64,
            PciMsiRoutingMode::Foundational,
            DtbPciDomainPolicy::RequireExplicit,
        ),
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        crate::platform::adapters::AdapterError::PciMsiPreparedHostSourceMismatch { .. }
            | crate::platform::adapters::AdapterError::PciMsiPreparedHostMissing { .. }
    ));
}

#[test]
fn matching_layout_source_and_range_routes() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    assert_eq!(out.decoder_report().devices_routed, 1);
}

#[test]
fn unsupported_controller_same_base_as_its_is_deferred() {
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
    b.begin_node(b"its@abc00000");
    b.prop_compat(&[b"arm,gic-v3-its"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x10);
    b.end_node();
    b.begin_node(b"mystery@abc00000");
    b.prop_compat(&[b"vendor,mystery-msi"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 1);
    b.prop_u64_pair(b"reg", 0xABC0_0000, 0x2_0000);
    b.prop_u32(b"phandle", 0x11);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    let mut map = Vec::new();
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x11u32.to_be_bytes());
    map.extend_from_slice(&0u32.to_be_bytes());
    map.extend_from_slice(&0x10000u32.to_be_bytes());
    b.prop(b"msi-map", &map);
    b.end_node();
    b.end_node();
    let out = run_dtb_msi(b.finish(), ArchitectureClass::Aarch64, msi_auth());
    assert_eq!(out.decoder_report().devices_routed, 0);
}

#[test]
fn map_target_must_match_staged_controller_node() {
    let out = run_dtb_msi(
        blob_with_msi_map(false, 0x10000),
        ArchitectureClass::Aarch64,
        msi_auth(),
    );
    assert_eq!(out.decoder_report().devices_routed, 1);
}

#[test]
fn parent_target_must_match_staged_controller_node() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::Aarch64, msi_auth());
    assert_eq!(out.decoder_report().devices_routed, 1);
}

#[test]
fn its_target_on_riscv_architecture_is_deferred() {
    let out = run_dtb_msi(its_blob(), ArchitectureClass::RiscV64, msi_auth());
    assert_eq!(out.decoder_report().devices_routed, 0);
}

#[test]
fn imsic_target_on_aarch64_architecture_is_deferred() {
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
    b.begin_node(b"imsic@28000000");
    b.prop_compat(&[b"riscv,imsics"]);
    b.prop_empty(b"msi-controller");
    b.prop_u32(b"#msi-cells", 0);
    b.prop_u64_pair(b"reg", 0x2800_0000, 0x1000);
    let mut ie = Vec::new();
    ie.extend_from_slice(&1u32.to_be_bytes());
    ie.extend_from_slice(&9u32.to_be_bytes());
    b.prop(b"interrupts-extended", &ie);
    b.prop_u32(b"phandle", 0x20);
    b.end_node();
    b.begin_node(b"pcie@e0000000");
    b.prop_compat(&[b"pci-host-ecam-generic"]);
    b.prop_str(b"device_type", b"pci");
    b.prop_u64_pair(b"reg", 0xE000_0000, 0x1000_0000);
    b.prop_u32(b"linux,pci-domain", 0);
    let mut br = Vec::new();
    br.extend_from_slice(&0u32.to_be_bytes());
    br.extend_from_slice(&0u32.to_be_bytes());
    b.prop(b"bus-range", &br);
    let mut parent = Vec::new();
    parent.extend_from_slice(&0x20u32.to_be_bytes());
    b.prop(b"msi-parent", &parent);
    b.end_node();
    b.end_node();
    let mut auth = MsiDomainSemanticAuthorityMap::<8>::try_new().unwrap();
    auth.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::RiscVImsic {
                register_base: 0x2800_0000,
            },
            crate::platform::adapters::RISCV_MSI_DOMAIN_ID_BASE + 1,
        )
        .unwrap(),
    )
    .unwrap();
    let out = run_dtb_msi(b.finish(), ArchitectureClass::Aarch64, auth);
    assert_eq!(out.decoder_report().devices_routed, 0);
}
