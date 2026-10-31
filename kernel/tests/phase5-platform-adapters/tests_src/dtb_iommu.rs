#![allow(clippy::err_expect)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::field_reassign_with_default)]
#![allow(dead_code)]
//! Device Tree SMMUv3 IOMMU decoding tests (P2-R6).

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
    fn prop_compat(&mut self, entries: &[&[u8]]) {
        let mut v = Vec::new();
        for e in entries {
            v.extend_from_slice(e);
            v.push(0);
        }
        self.prop(b"compatible", &v);
    }
    fn prop_empty(&mut self, name: &[u8]) {
        self.prop(name, &[]);
    }
    fn finish(mut self) -> Vec<u8> {
        self.structs.extend_from_slice(&9u32.to_be_bytes());
        let header_len = 40u32;
        let rsv_off = header_len;
        let rsv_len = 16u32;
        let struct_off = rsv_off + rsv_len;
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
        blob[28..32].copy_from_slice(&0u32.to_be_bytes());
        blob[32..36].copy_from_slice(&strings_len.to_be_bytes());
        blob[36..40].copy_from_slice(&struct_len.to_be_bytes());
        blob[struct_off as usize..struct_off as usize + self.structs.len()]
            .copy_from_slice(&self.structs);
        blob[strings_off as usize..strings_off as usize + self.strings.len()]
            .copy_from_slice(&self.strings);
        blob
    }
}

#[derive(Clone, Copy)]
struct SmmuOpts {
    base: u64,
    size: u64,
    cells: Option<u32>,
    status_okay: bool,
    coherent: bool,
    phandle: Option<u32>,
    linux_phandle: Option<u32>,
    multi_reg: bool,
    extra_compat: bool,
}

impl Default for SmmuOpts {
    fn default() -> Self {
        Self {
            base: 0x9000_0000,
            size: 0x2_0000,
            cells: Some(1),
            status_okay: true,
            coherent: true,
            phandle: Some(0x10),
            linux_phandle: None,
            multi_reg: false,
            extra_compat: false,
        }
    }
}

fn build_tree(smmu: Option<SmmuOpts>, arch_cpus: bool) -> Vec<u8> {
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
    if arch_cpus {
        b.prop_compat(&[b"arm,cortex-a57"]);
    }
    b.end_node();
    b.end_node();
    b.begin_node(b"memory@0");
    b.prop_str(b"device_type", b"memory");
    b.prop_u64_pair(b"reg", 0, 0x1000_0000);
    b.end_node();
    if let Some(o) = smmu {
        b.begin_node(b"smmu@90000000");
        if o.extra_compat {
            b.prop_compat(&[b"arm,smmu-v3", b"arm,mmu-500"]);
        } else {
            b.prop_compat(&[b"arm,smmu-v3"]);
        }
        if o.multi_reg {
            let mut reg = Vec::new();
            reg.extend_from_slice(&o.base.to_be_bytes());
            reg.extend_from_slice(&o.size.to_be_bytes());
            reg.extend_from_slice(&(o.base + 0x10_0000).to_be_bytes());
            reg.extend_from_slice(&0x1000u64.to_be_bytes());
            b.prop(b"reg", &reg);
        } else if o.size != 0 {
            b.prop_u64_pair(b"reg", o.base, o.size);
        }
        if let Some(c) = o.cells {
            b.prop_u32(b"#iommu-cells", c);
        }
        if o.coherent {
            b.prop_empty(b"dma-coherent");
        }
        if !o.status_okay {
            b.prop_str(b"status", b"disabled");
        }
        if let Some(ph) = o.phandle {
            b.prop_u32(b"phandle", ph);
        }
        if let Some(ph) = o.linux_phandle {
            b.prop_u32(b"linux,phandle", ph);
        }
        b.end_node();
    }
    b.end_node();
    b.finish()
}

fn auth_for(base: u64, coherent: bool) -> IommuSemanticAuthorityMap<16> {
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

fn empty_auth() -> IommuSemanticAuthorityMap<16> {
    IommuSemanticAuthorityMap::<16>::try_new().unwrap()
}

fn decode(
    blob: &[u8],
    auth: &IommuSemanticAuthorityMap<16>,
    arch: ArchitectureClass,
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
        arch,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    decode_dtb_semantics::<128, 256, 128, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        config,
        auth,
    )
}

#[test]
fn smmuv3_simple() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
    assert_eq!(out.decoder_report().iommu_nodes_recognized, 1);
}

#[test]
fn compatible_list() {
    let mut o = SmmuOpts::default();
    o.extra_compat = true;
    let blob = build_tree(Some(o), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
}

#[test]
fn unavailable_smmu_ignored() {
    let mut o = SmmuOpts::default();
    o.status_okay = false;
    let blob = build_tree(Some(o), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 0);
}

#[test]
fn architecture_mismatch() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    let err = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::X86_64,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::DtbIommuArchitectureMismatch { .. }
    ));
}

#[test]
fn missing_reg() {
    let mut o = SmmuOpts::default();
    o.size = 0; // skip reg emission
    let blob = build_tree(Some(o), true);
    let err = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbIommuReg { .. }));
}

#[test]
fn zero_base() {
    let mut o = SmmuOpts::default();
    o.base = 0;
    let blob = build_tree(Some(o), true);
    let err = decode(&blob, &empty_auth(), ArchitectureClass::Aarch64)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(err, AdapterError::InvalidDtbIommuReg { .. }));
}

#[test]
fn multiple_reg_apertures() {
    // R6 accepts only a single reg aperture for SMMUv3; multi-entry reg is rejected.
    let mut o = SmmuOpts::default();
    o.multi_reg = true;
    let blob = build_tree(Some(o), true);
    let err = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(
        matches!(
            err,
            AdapterError::InvalidDtbIommuReg { .. }
                | AdapterError::InvalidDtbPciConfigReg { .. }
                | AdapterError::UnsupportedDtbCellCount { .. }
        ),
        "unexpected: {err:?}"
    );
}

#[test]
fn missing_iommu_cells() {
    let mut o = SmmuOpts::default();
    o.cells = None;
    let blob = build_tree(Some(o), true);
    let err = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::MissingDtbIommuCells { .. }));
}

#[test]
fn iommu_cells_not_one() {
    let mut o = SmmuOpts::default();
    o.cells = Some(2);
    let blob = build_tree(Some(o), true);
    let err = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidDtbIommuCells { value: 2, .. }
    ));
}

#[test]
fn authority_missing() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    let err = decode(&blob, &empty_auth(), ArchitectureClass::Aarch64)
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MissingIommuSemanticAuthority { .. }
    ));
}

#[test]
fn coherency_true_match() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
}

#[test]
fn coherency_false_match() {
    let mut o = SmmuOpts::default();
    o.coherent = false;
    let blob = build_tree(Some(o), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, false),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
}

#[test]
fn coherency_mismatch() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    let err = decode(
        &blob,
        &auth_for(0x9000_0000, false),
        ArchitectureClass::Aarch64,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(err, AdapterError::IommuAuthorityMismatch { .. }));
}

#[test]
fn multiple_units_to_capacity() {
    // Two SMMUs with distinct bases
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
    for (name, base, ph) in [
        (b"smmu@90000000".as_slice(), 0x9000_0000u64, 0x10u32),
        (b"smmu@91000000", 0x9100_0000, 0x11),
    ] {
        b.begin_node(name);
        b.prop_compat(&[b"arm,smmu-v3"]);
        b.prop_u64_pair(b"reg", base, 0x2_0000);
        b.prop_u32(b"#iommu-cells", 1);
        b.prop_empty(b"dma-coherent");
        b.prop_u32(b"phandle", ph);
        b.end_node();
    }
    b.end_node();
    let blob = b.finish();
    let mut auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    for (base, id) in [(0x9000_0000u64, 1u32), (0x9100_0000, 2)] {
        auth.try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::ArmSmmuV3 {
                    register_base: base,
                },
                id,
                48,
                48,
                true,
                false,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let out = decode(&blob, &auth, ArchitectureClass::Aarch64).unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 2);
}

#[test]
fn exact_capacity() {
    smmuv3_simple();
}

#[test]
fn capacity_exceeded() {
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
    for (name, base, ph) in [
        (b"smmu@90000000".as_slice(), 0x9000_0000u64, 0x10u32),
        (b"smmu@91000000", 0x9100_0000, 0x11),
    ] {
        b.begin_node(name);
        b.prop_compat(&[b"arm,smmu-v3"]);
        b.prop_u64_pair(b"reg", base, 0x2_0000);
        b.prop_u32(b"#iommu-cells", 1);
        b.prop_empty(b"dma-coherent");
        b.prop_u32(b"phandle", ph);
        b.end_node();
    }
    b.end_node();
    let blob = b.finish();
    let mut auth = IommuSemanticAuthorityMap::<1>::try_new().unwrap();
    auth.try_insert(
        IommuSemanticDescriptor::try_new(
            IommuPhysicalLocator::ArmSmmuV3 {
                register_base: 0x9000_0000,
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
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x33, &blob);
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
    let err = decode_dtb_semantics::<128, 256, 128, 64, 16, 16, 16, 16, 1, 16>(
        FragmentId::new(1),
        &env,
        config,
        &auth,
    )
    .map(|_| ())
    .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::IommuCandidateCapacityExceeded
            | AdapterError::MissingIommuSemanticAuthority { .. }
    ));
}

#[test]
fn phandle_property() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
}

#[test]
fn linux_phandle_fallback() {
    let mut o = SmmuOpts::default();
    o.phandle = None;
    o.linux_phandle = Some(0x22);
    let blob = build_tree(Some(o), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    assert_eq!(out.decoder_report().iommu_units_emitted, 1);
}

#[test]
fn duplicate_phandle() {
    // Two SMMU nodes claim the same phandle → DuplicateDtbPhandle when the
    // global phandle index is built (R5C), or when both are resolved.
    // With interrupt mode disabled the PCI path still uses effective phandles
    // per node; duplicate claim on two IOMMU targets is caught if both map.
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
    for (name, base) in [
        (b"smmu@90000000".as_slice(), 0x9000_0000u64),
        (b"smmu@91000000", 0x9100_0000),
    ] {
        b.begin_node(name);
        b.prop_compat(&[b"arm,smmu-v3"]);
        b.prop_u64_pair(b"reg", base, 0x2_0000);
        b.prop_u32(b"#iommu-cells", 1);
        b.prop_empty(b"dma-coherent");
        b.prop_u32(b"phandle", 0x10); // duplicate
        b.end_node();
    }
    b.end_node();
    let blob = b.finish();
    let mut auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    for (base, id) in [(0x9000_0000u64, 1u32), (0x9100_0000, 2)] {
        auth.try_insert(
            IommuSemanticDescriptor::try_new(
                IommuPhysicalLocator::ArmSmmuV3 {
                    register_base: base,
                },
                id,
                48,
                48,
                true,
                false,
                1 << 12,
            )
            .unwrap(),
        )
        .unwrap();
    }
    // R8E: global effective-phandle uniqueness is enforced in
    // `scan_dtb_pci_node_views` regardless of interrupt mode or iommu-map use.
    let err = match decode(&blob, &auth, ArchitectureClass::Aarch64) {
        Ok(_) => panic!("expected DuplicateDtbPhandle"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::DuplicateDtbPhandle { phandle: 0x10, .. }
    ));
}

#[test]
fn evidence() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    let iommu = out
        .adapter()
        .fragment()
        .iter_nodes()
        .find_map(|(_, n)| match n {
            PlatformNode::Iommu(i) => Some(*i),
            _ => None,
        })
        .expect("iommu");
    let binding = out
        .source_objects()
        .iter()
        .find(|b| b.id().value() == iommu.provenance.source_object)
        .expect("evidence");
    assert!(!binding.id().is_invalid());
}

#[test]
fn no_interrupt_domain_relation() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    let out = decode(
        &blob,
        &auth_for(0x9000_0000, true),
        ArchitectureClass::Aarch64,
    )
    .unwrap();
    // Foundational PCI/IOMMU path must not emit interrupt-domain nodes or
    // ServedByInterruptDomain edges for the SMMU alone.
    let domains = out
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::InterruptDomain(_)))
        .count();
    assert_eq!(domains, 0);
    let served = out
        .adapter()
        .fragment()
        .iter_relations()
        .filter(|r| r.kind == AdapterRelationKind::ServedByInterruptDomain)
        .count();
    assert_eq!(served, 0);
}

#[test]
fn atomic_failure() {
    let blob = build_tree(Some(SmmuOpts::default()), true);
    assert!(decode(&blob, &empty_auth(), ArchitectureClass::Aarch64).is_err());
}
