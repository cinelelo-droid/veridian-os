#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(dead_code)]
//! Device Tree generic PCI host decoding tests (P2-R6).

use crate::platform::adapters::IommuSemanticAuthorityMap;
use crate::platform::adapters::{
    AdapterError, AdapterInput, DtbMemoryAuthority, DtbPciDomainPolicy, DtbSemanticConfig,
    FragmentId, InterruptTimerMode, PciDmaMode, TimerFrequencyPolicy, decode_dtb_semantics,
    parse_dtb_envelope,
};
use crate::platform::attributes::{ArchitectureClass, BusClass};
use crate::platform::{FirmwareSource, PlatformNode};

fn empty_auth() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().expect("empty")
}

/// Minimal DTB builder for PCI host tests.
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
        self.structs.extend_from_slice(&1u32.to_be_bytes()); // FDT_BEGIN_NODE
        self.structs.extend_from_slice(name);
        self.structs.push(0);
        while self.structs.len() % 4 != 0 {
            self.structs.push(0);
        }
    }

    fn end_node(&mut self) {
        self.structs.extend_from_slice(&2u32.to_be_bytes()); // FDT_END_NODE
    }

    fn prop(&mut self, name: &[u8], value: &[u8]) {
        let nameoff = self.intern(name);
        self.structs.extend_from_slice(&3u32.to_be_bytes()); // FDT_PROP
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

    fn prop_empty(&mut self, name: &[u8]) {
        self.prop(name, &[]);
    }

    fn prop_str(&mut self, name: &[u8], s: &[u8]) {
        let mut v = s.to_vec();
        v.push(0);
        self.prop(name, &v);
    }

    fn prop_compat(&mut self, entries: &[&[u8]]) {
        let mut v = Vec::new();
        for e in entries {
            v.extend_from_slice(e);
            v.push(0);
        }
        self.prop(b"compatible", &v);
    }

    fn finish(mut self, boot_cpuid: u32) -> Vec<u8> {
        self.structs.extend_from_slice(&9u32.to_be_bytes()); // FDT_END
        // Header + memrsv (empty terminator) + struct + strings
        let header_len = 40u32;
        let rsv_off = header_len;
        let rsv_len = 16u32; // one zero terminator
        let struct_off = rsv_off + rsv_len;
        let struct_len = self.structs.len() as u32;
        // align strings
        let mut pad = 0u32;
        while (struct_off + struct_len + pad) % 4 != 0 {
            pad += 1;
        }
        let strings_off = struct_off + struct_len + pad;
        let strings_len = self.strings.len() as u32;
        let total = strings_off + strings_len;

        let mut blob = vec![0u8; total as usize];
        // magic
        blob[0..4].copy_from_slice(&0xD00DFEEDu32.to_be_bytes());
        blob[4..8].copy_from_slice(&total.to_be_bytes());
        blob[8..12].copy_from_slice(&struct_off.to_be_bytes());
        blob[12..16].copy_from_slice(&strings_off.to_be_bytes());
        blob[16..20].copy_from_slice(&rsv_off.to_be_bytes());
        blob[20..24].copy_from_slice(&17u32.to_be_bytes()); // version
        blob[24..28].copy_from_slice(&16u32.to_be_bytes()); // last_comp
        blob[28..32].copy_from_slice(&boot_cpuid.to_be_bytes());
        blob[32..36].copy_from_slice(&strings_len.to_be_bytes());
        blob[36..40].copy_from_slice(&struct_len.to_be_bytes());
        // rsv terminator already zero
        blob[struct_off as usize..struct_off as usize + self.structs.len()]
            .copy_from_slice(&self.structs);
        blob[strings_off as usize..strings_off as usize + self.strings.len()]
            .copy_from_slice(&self.strings);
        blob
    }
}

fn base_tree(pci: bool, domain: Option<u32>, ecam: bool) -> Vec<u8> {
    let mut b = DtbBuilder::new();
    b.begin_node(b"");
    b.prop_u32(b"#address-cells", 2);
    b.prop_u32(b"#size-cells", 2);

    // /cpus
    b.begin_node(b"cpus");
    b.prop_u32(b"#address-cells", 1);
    b.prop_u32(b"#size-cells", 0);
    b.begin_node(b"cpu@0");
    b.prop_str(b"device_type", b"cpu");
    b.prop_u32(b"reg", 0);
    b.end_node();
    b.end_node();

    // /memory
    b.begin_node(b"memory@0");
    b.prop_str(b"device_type", b"memory");
    b.prop_u64_pair(b"reg", 0, 0x1000_0000);
    b.end_node();

    if pci {
        b.begin_node(b"pcie@e0000000");
        if ecam {
            b.prop_compat(&[b"pci-host-ecam-generic"]);
        } else {
            b.prop_compat(&[b"pci-host-cam-generic"]);
        }
        b.prop_str(b"device_type", b"pci");
        b.prop_u32(b"#address-cells", 3);
        b.prop_u32(b"#size-cells", 2);
        // bus-range 0..0
        let mut br = Vec::new();
        br.extend_from_slice(&0u32.to_be_bytes());
        br.extend_from_slice(&0u32.to_be_bytes());
        b.prop(b"bus-range", &br);
        if let Some(d) = domain {
            b.prop_u32(b"linux,pci-domain", d);
        }
        // reg: parent cells 2+2 → base + size, ECAM min 1MiB for 1 bus
        let base = 0xE000_0000u64;
        let size = if ecam { 0x10_0000u64 } else { 0x1_0000u64 };
        b.prop_u64_pair(b"reg", base, size);
        // ranges: one empty-ish valid tuple: child 3 cells + parent 2 + size 2 = 7 cells = 28 bytes
        let mut ranges = Vec::new();
        // child phys (3 cells)
        ranges.extend_from_slice(&0x0200_0000u32.to_be_bytes());
        ranges.extend_from_slice(&0u32.to_be_bytes());
        ranges.extend_from_slice(&0u32.to_be_bytes());
        // parent (2 cells)
        ranges.extend_from_slice(&0u32.to_be_bytes());
        ranges.extend_from_slice(&0x4000_0000u32.to_be_bytes());
        // size (2 cells)
        ranges.extend_from_slice(&0u32.to_be_bytes());
        ranges.extend_from_slice(&0x1000_0000u32.to_be_bytes());
        b.prop(b"ranges", &ranges);
        b.end_node();
    }

    b.end_node();
    b.finish(0)
}

fn decode(
    blob: &[u8],
    mode: PciDmaMode,
    domain_policy: DtbPciDomainPolicy,
) -> core::result::Result<
    crate::platform::adapters::SemanticAdapterOutput<
        128,
        256,
        128,
        crate::platform::adapters::DtbSemanticReport,
    >,
    AdapterError,
> {
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x33, blob);
    let env = parse_dtb_envelope(input)?;
    let config = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        mode,
        domain_policy,
    )
    .unwrap();
    let auth = empty_auth();
    decode_dtb_semantics::<128, 256, 128, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        &auth,
    )
}

#[test]
fn generic_ecam_host() {
    let blob = base_tree(true, Some(0), true);
    let out = decode(
        &blob,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    assert_eq!(out.decoder_report().pci_hosts_emitted, 1);
    let bus = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Bus(b) => Some(b),
            _ => None,
        })
        .unwrap();
    assert_eq!(bus.class, BusClass::Pci);
    assert_eq!(bus.addressing_domain, 0);
    assert!(bus.dma_capable);
    assert!(!bus.hotplug_capable);
}

#[test]
fn generic_cam_host() {
    let blob = base_tree(true, Some(0), false);
    let out = decode(
        &blob,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    assert_eq!(out.decoder_report().pci_hosts_emitted, 1);
}

#[test]
fn single_host_domain_zero_policy() {
    let blob = base_tree(true, None, true);
    let out = decode(
        &blob,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::SingleHostDefaultsToZero,
    )
    .unwrap();
    assert_eq!(out.decoder_report().pci_hosts_emitted, 1);
}

#[test]
fn missing_domain_require_explicit() {
    let blob = base_tree(true, None, true);
    let err = decode(
        &blob,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::MissingDtbPciDomain { .. }));
}

#[test]
fn disabled_mode_no_pci() {
    let blob = base_tree(true, Some(0), true);
    let out = decode(
        &blob,
        PciDmaMode::Disabled,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    assert_eq!(out.decoder_report().pci_hosts_emitted, 0);
}

#[test]
fn no_device_nodes() {
    let blob = base_tree(true, Some(0), true);
    let out = decode(
        &blob,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let devices = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .count();
    assert_eq!(devices, 0);
}
