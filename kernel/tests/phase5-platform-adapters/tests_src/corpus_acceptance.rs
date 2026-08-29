//! Corpus acceptance suite (P2-R10C): valid fixtures through real adapters;
//! malformed fixtures reject without panic and without mutating inputs.

#![allow(clippy::err_expect)]

use crate::common;

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use common::{
    CorpusPciConfigSpace, corpus_endpoint_loc, corpus_std_enum_config, enumerate_corpus_ext,
    enumerate_corpus_std, single_pci_host_graph,
};
use crate::platform::adapters::{
    AcpiAddressSpace, AdapterError, AdapterInput, DtbMemoryAuthority, DtbPciDomainPolicy,
    DtbSemanticConfig, FragmentId, InterruptTimerMode, IommuSemanticAuthorityMap, PciConfigLayout,
    PciDmaMode, Result, TimerFrequencyPolicy, decode_dtb_semantics, discover_acpi_tables,
    enumerate_pci_semantics, parse_dtb_envelope,
};
use crate::platform::attributes::{ArchitectureClass, DeviceCapabilities};
use crate::platform::{FirmwareSource, PlatformNode, RelationKind};

fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn load(rel: &str) -> Vec<u8> {
    fs::read(corpus_root().join(rel)).unwrap_or_else(|e| panic!("load {rel}: {e}"))
}

struct BlobSpace {
    base: u64,
    bytes: Vec<u8>,
}

impl AcpiAddressSpace for BlobSpace {
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
        let end = physical_address
            .checked_add(length)
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        let start = self.base;
        let stop = self
            .base
            .checked_add(self.bytes.len() as u64)
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        if physical_address >= start && end <= stop {
            let off = (physical_address - start) as usize;
            return Ok(&self.bytes[off..off + length as usize]);
        }
        Err(AdapterError::UnmappedPhysicalRange {
            address: physical_address,
            length,
        })
    }
}

fn acpi_space(blob: &[u8]) -> BlobSpace {
    BlobSpace {
        base: 0x1000,
        bytes: blob.to_vec(),
    }
}

fn parse_acpi_twice(rel: &str) {
    let blob = load(rel);
    let before = blob.clone();
    let rsdp = &blob[0..20];
    let space = acpi_space(&blob);
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, rsdp);
    let a = discover_acpi_tables::<_, 16>(input, &space).expect(rel);
    let space2 = acpi_space(&blob);
    let input2 = AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, rsdp);
    let b = discover_acpi_tables::<_, 16>(input2, &space2).expect(rel);
    assert_eq!(a.table_count(), b.table_count(), "{rel} table count");
    assert_eq!(before, blob, "{rel} input mutated");
}

fn parse_dtb_twice(rel: &str) {
    let blob = load(rel);
    let before = blob.clone();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x22, &blob);
    let a = parse_dtb_envelope(input).expect(rel);
    let input2 = AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x22, &blob);
    let b = parse_dtb_envelope(input2).expect(rel);
    assert_eq!(a.header().total_size(), b.header().total_size());
    let auth = IommuSemanticAuthorityMap::<16>::try_new().unwrap();
    let env = parse_dtb_envelope(AdapterInput::new(
        FirmwareSource::DeviceTree,
        1,
        0x22,
        &blob,
    ))
    .unwrap();
    let cfg = DtbSemanticConfig::try_new(
        ArchitectureClass::Aarch64,
        DtbMemoryAuthority::DeviceTree,
        InterruptTimerMode::Disabled,
        TimerFrequencyPolicy::PortableUnknown,
        PciDmaMode::Foundational,
        DtbPciDomainPolicy::RequireExplicit,
    )
    .unwrap();
    let d1 = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env,
        cfg,
        &auth,
    );
    let env2 = parse_dtb_envelope(AdapterInput::new(
        FirmwareSource::DeviceTree,
        1,
        0x22,
        &blob,
    ))
    .unwrap();
    let d2 = decode_dtb_semantics::<256, 512, 256, 64, 16, 16, 16, 16, 16, 16>(
        FragmentId::new(1),
        &env2,
        cfg,
        &auth,
    );
    match (d1, d2) {
        (Ok(x), Ok(y)) => {
            assert_eq!(
                x.adapter().fragment().node_count(),
                y.adapter().fragment().node_count()
            );
            assert_eq!(
                x.adapter().fragment().relation_count(),
                y.adapter().fragment().relation_count()
            );
        }
        (Err(e1), Err(e2)) => assert_eq!(format!("{e1:?}"), format!("{e2:?}")),
        _ => panic!("{rel}: decode nondeterministic success/error"),
    }
    assert_eq!(before, blob, "{rel} input mutated");
}

#[test]
fn valid_acpi_corpus_parses_deterministically() {
    for rel in [
        "acpi/x86_intel_vtd_msi.bin",
        "acpi/x86_amd_vi_msi.bin",
        "acpi/aarch64_gic_smmu_its.bin",
        "acpi/riscv_rintc_timer.bin",
    ] {
        parse_acpi_twice(rel);
        let blob = load(rel);
        let space = acpi_space(&blob);
        let cat = discover_acpi_tables::<_, 16>(
            AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &blob[0..20]),
            &space,
        )
        .unwrap();
        assert!(cat.table_count() >= 2, "{rel}");
        assert_eq!(cat.source_instance(), 1);
    }
}

#[test]
fn valid_dtb_corpus_parses_deterministically() {
    for rel in [
        "dtb/aarch64_gic_smmu_its.dtb",
        "dtb/riscv_hlic_imsic.dtb",
        "dtb/pci_ecam_iommu_msi.dtb",
        "dtb/pci_cam_minimal.dtb",
    ] {
        parse_dtb_twice(rel);
    }
}

#[test]
fn valid_pci_endpoint_msi_enumerates_through_adapter() {
    let bytes = load("pci/endpoint_msi.bin");
    let before = bytes.clone();
    let a = enumerate_corpus_std(&bytes).expect("msi endpoint");
    let b = enumerate_corpus_std(&bytes).expect("msi endpoint 2");
    assert_eq!(a.decoder_report().devices_emitted, 1);
    assert_eq!(a.decoder_report().msi_devices, 1);
    assert_eq!(a.decoder_report().functions_present, 1);
    assert_eq!(
        a.decoder_report().devices_emitted,
        b.decoder_report().devices_emitted
    );
    assert_eq!(
        a.adapter().fragment().node_count(),
        b.adapter().fragment().node_count()
    );
    let has_device = a.adapter().fragment().iter_nodes().any(|(_, n)| {
        matches!(
            n,
            PlatformNode::Device(d)
                if d.capabilities.contains(DeviceCapabilities::MSI)
                    && d.capabilities.contains(DeviceCapabilities::INTERRUPT)
        )
    });
    assert!(has_device, "MSI+INTERRUPT DeviceNode required");
    assert!(
        a.decoder_report().standard_capabilities >= 1,
        "standard capability evidence"
    );
    assert!(a.decoder_report().firmware_nodes >= 1);
    assert_eq!(before, bytes);
}

#[test]
fn valid_pci_endpoint_msix_enumerates_through_adapter() {
    let bytes = load("pci/endpoint_msix.bin");
    let a = enumerate_corpus_std(&bytes).expect("msix endpoint");
    let b = enumerate_corpus_std(&bytes).expect("msix endpoint 2");
    assert_eq!(a.decoder_report().msix_devices, 1);
    assert_eq!(
        a.decoder_report().devices_emitted,
        b.decoder_report().devices_emitted
    );
    let has = a.adapter().fragment().iter_nodes().any(|(_, n)| {
        matches!(
            n,
            PlatformNode::Device(d)
                if d.capabilities.contains(DeviceCapabilities::MSIX)
                    && d.capabilities.contains(DeviceCapabilities::INTERRUPT)
        )
    });
    assert!(has, "MSIX+INTERRUPT DeviceNode required");
}

#[test]
fn valid_pci_bridge_hierarchy_enumerates_through_adapter() {
    // Bridge needs a host that can accept secondary bus 1.
    let bytes = load("pci/bridge_hierarchy.bin");
    let base = single_pci_host_graph(PciConfigLayout::Ecam, 255, 9);
    let loc = corpus_endpoint_loc();
    let space = CorpusPciConfigSpace::ecam(loc, &bytes);
    let a = enumerate_pci_semantics::<32, 64, 64, 128, 64, 4, 8, 16, 16, 16, 8, _>(
        FragmentId::new(7),
        &base,
        &space,
        corpus_std_enum_config(),
    )
    .expect("bridge");
    let b = enumerate_pci_semantics::<32, 64, 64, 128, 64, 4, 8, 16, 16, 16, 8, _>(
        FragmentId::new(7),
        &base,
        &space,
        corpus_std_enum_config(),
    )
    .expect("bridge 2");
    assert_eq!(a.decoder_report().bridges_present, 1);
    assert!(
        a.decoder_report().configured_bridges >= 1
            || a.decoder_report().secondary_buses_discovered >= 1
    );
    assert_eq!(
        a.decoder_report().bridges_present,
        b.decoder_report().bridges_present
    );
    let bus_nodes = a
        .adapter()
        .fragment()
        .iter_nodes()
        .filter(|(_, n)| matches!(n, PlatformNode::Bus(_)))
        .count();
    assert!(
        bus_nodes >= 1 || a.decoder_report().secondary_buses_discovered >= 1,
        "secondary fabric expected"
    );
    let has_bridge_device = a
        .adapter()
        .fragment()
        .iter_nodes()
        .any(|(_, n)| matches!(n, PlatformNode::Device(_)));
    assert!(has_bridge_device);
    let _ = RelationKind::AttachedToBus;
}

#[test]
fn valid_pci_extended_capabilities_enumerates_through_adapter() {
    let bytes = load("pci/extended_capabilities.bin");
    let a = enumerate_corpus_ext(&bytes).expect("ext caps");
    let b = enumerate_corpus_ext(&bytes).expect("ext caps 2");
    assert_eq!(
        a.decoder_report().extended_capabilities,
        b.decoder_report().extended_capabilities
    );
    assert!(
        a.decoder_report().pcie_capabilities_observed >= 1
            || a.decoder_report().extended_capabilities >= 1
            || a.decoder_report().acs_capabilities >= 1,
        "selected extended evidence expected: {:?}",
        a.decoder_report()
    );
    assert_eq!(
        a.adapter().fragment().node_count(),
        b.adapter().fragment().node_count()
    );
}

fn assert_malformed_pci(rel: &str, expect: fn(&AdapterError) -> bool, use_ext: bool) {
    let bytes = load(rel);
    let before = bytes.clone();
    let base_n = single_pci_host_graph(
        if use_ext {
            PciConfigLayout::Ecam
        } else {
            PciConfigLayout::Cam
        },
        if use_ext { 255 } else { 0 },
        3,
    )
    .node_count();
    let run = || {
        if use_ext {
            enumerate_corpus_ext(&bytes)
        } else {
            enumerate_corpus_std(&bytes)
        }
    };
    let r1 = catch_unwind(AssertUnwindSafe(run));
    let r2 = catch_unwind(AssertUnwindSafe(run));
    let (e1, e2) = match (r1, r2) {
        (Ok(Err(a)), Ok(Err(b))) => (a, b),
        (Ok(Ok(_)), _) | (_, Ok(Ok(_))) => panic!("{rel}: expected error, got Ok"),
        _ => panic!("{rel}: panic during enumerate"),
    };
    assert!(expect(&e1), "{rel}: unexpected error {e1:?}");
    assert_eq!(format!("{e1:?}"), format!("{e2:?}"));
    assert_eq!(before, bytes, "{rel} input mutated");
    let base_after = single_pci_host_graph(PciConfigLayout::Cam, 0, 4).node_count();
    assert_eq!(
        base_n, base_after,
        "{rel}: base host graph node count changed"
    );
    // Base construction is pure; re-build and ensure same node count.
    assert_eq!(
        single_pci_host_graph(PciConfigLayout::Cam, 0, 5).node_count(),
        1
    );
    let _ = bytes[0]; // keep mut for potential future corruption tests
}

#[test]
fn malformed_pci_capability_cycle_rejects() {
    assert_malformed_pci(
        "malformed/pci_capability_cycle.bin",
        |e| matches!(e, AdapterError::PciCapabilityCycle { .. }),
        false,
    );
}

#[test]
fn malformed_pci_extended_capability_cycle_rejects() {
    assert_malformed_pci(
        "malformed/pci_extended_capability_cycle.bin",
        |e| matches!(e, AdapterError::PciExtendedCapabilityCycle { .. }),
        true,
    );
}

#[test]
fn malformed_pci_truncated_64bit_bar_rejects() {
    assert_malformed_pci(
        "malformed/pci_truncated_64bit_bar.bin",
        |e| matches!(e, AdapterError::TruncatedPci64BitBar { .. }),
        false,
    );
}

#[test]
fn malformed_acpi_rejects_without_panic_or_mutation() {
    for rel in [
        "malformed/acpi_bad_rsdp_checksum.bin",
        "malformed/acpi_truncated_root.bin",
        "malformed/acpi_table_length_overflow.bin",
    ] {
        let mut blob = load(rel);
        let before = blob.clone();
        let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &blob);
        let space = BlobSpace {
            base: 0,
            bytes: blob.clone(),
        };
        let err = discover_acpi_tables::<_, 8>(input, &space).unwrap_err();
        let _ = format!("{err}");
        assert_eq!(before, blob, "{rel} mutated");
        let err2 = discover_acpi_tables::<_, 8>(
            AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &blob),
            &BlobSpace {
                base: 0,
                bytes: blob.clone(),
            },
        )
        .unwrap_err();
        assert_eq!(format!("{err:?}"), format!("{err2:?}"));
        blob[0] ^= 0x5A;
        let _ = discover_acpi_tables::<_, 8>(
            AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &blob),
            &BlobSpace {
                base: 0,
                bytes: blob.clone(),
            },
        );
    }
}

#[test]
fn malformed_dtb_rejects_without_panic_or_mutation() {
    for rel in [
        "malformed/dtb_truncated_header.dtb",
        "malformed/dtb_bad_structure_token.dtb",
        "malformed/dtb_duplicate_phandle.dtb",
        "malformed/dtb_bad_msi_map.dtb",
    ] {
        let blob = load(rel);
        let before = blob.clone();
        let r1 = parse_dtb_envelope(AdapterInput::new(
            FirmwareSource::DeviceTree,
            1,
            0x22,
            &blob,
        ));
        let r2 = parse_dtb_envelope(AdapterInput::new(
            FirmwareSource::DeviceTree,
            1,
            0x22,
            &blob,
        ));
        match (r1, r2) {
            (Err(e1), Err(e2)) => {
                assert_eq!(format!("{e1:?}"), format!("{e2:?}"), "{rel}");
            }
            (Ok(_), Ok(_)) => {
                let auth = IommuSemanticAuthorityMap::<8>::try_new().unwrap();
                let env = parse_dtb_envelope(AdapterInput::new(
                    FirmwareSource::DeviceTree,
                    1,
                    0x22,
                    &blob,
                ))
                .unwrap();
                let cfg = DtbSemanticConfig::try_new(
                    ArchitectureClass::Aarch64,
                    DtbMemoryAuthority::DeviceTree,
                    InterruptTimerMode::Disabled,
                    TimerFrequencyPolicy::PortableUnknown,
                    PciDmaMode::Foundational,
                    DtbPciDomainPolicy::RequireExplicit,
                )
                .unwrap();
                let e1 = decode_dtb_semantics::<128, 256, 128, 32, 8, 8, 8, 8, 8, 16>(
                    FragmentId::new(1),
                    &env,
                    cfg,
                    &auth,
                );
                assert!(e1.is_err(), "{rel} expected semantic rejection");
            }
            _ => panic!("{rel}: nondeterministic parse"),
        }
        assert_eq!(before, blob, "{rel} mutated");
    }
}
