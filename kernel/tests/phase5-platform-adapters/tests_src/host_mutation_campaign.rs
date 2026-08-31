//! Host-only shared deterministic mutation campaign (tests + example).
#![allow(dead_code)]
#![allow(clippy::err_expect)]

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use crate::platform::adapters::{
    AcpiAddressSpace, AdapterError, AdapterInput, FragmentId, PciBarEvidenceMode,
    PciCapabilityDiscovery, PciConfigAccess, PciConfigLayout, PciConfigRequest,
    PciEnumerationConfig, PciEnumerationMode, PciExtendedCapabilityDiscovery, PciIommuInheritance,
    PciLocation, Result, discover_acpi_tables, enumerate_pci_semantics, parse_dtb_envelope,
    pci_host_bus_id,
};
use crate::platform::attributes::BusClass;
use crate::platform::node::BusNode;
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
};

pub const SEED: u64 = 0x5645_5249_4449_414E;
pub const MUTATIONS_PER_FAMILY: u32 = 4096;

struct XorShift64Star {
    state: u64,
}

impl XorShift64Star {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }
    fn gen_range(&mut self, max: usize) -> usize {
        if max == 0 {
            0
        } else {
            (self.next_u32() as usize) % max
        }
    }
}

fn corpus(rel: &str) -> Vec<u8> {
    let candidates = [
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/corpus")
            .join(rel),
        PathBuf::from("crates/platform-adapters/tests/corpus").join(rel),
        PathBuf::from("tests/corpus").join(rel),
    ];
    for p in &candidates {
        if let Ok(b) = fs::read(p) {
            return b;
        }
    }
    panic!("corpus fixture missing: {rel}");
}

struct Space {
    base: u64,
    bytes: Vec<u8>,
}
impl AcpiAddressSpace for Space {
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
        let end = physical_address
            .checked_add(length)
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        let stop = self.base + self.bytes.len() as u64;
        if physical_address >= self.base && end <= stop {
            let off = (physical_address - self.base) as usize;
            Ok(&self.bytes[off..off + length as usize])
        } else {
            Err(AdapterError::UnmappedPhysicalRange {
                address: physical_address,
                length,
            })
        }
    }
}

struct CorpusPci<'a> {
    location: PciLocation,
    bytes: &'a [u8],
}
impl PciConfigAccess for CorpusPci<'_> {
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

fn host(layout: PciConfigLayout, bus_end: u8) -> PlatformGraph<32, 64> {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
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

fn loc() -> PciLocation {
    PciLocation::try_new(0, 0, 1, 0).unwrap()
}

fn enum_std(bytes: &[u8]) -> core::result::Result<String, String> {
    let base = host(PciConfigLayout::Cam, 0);
    let space = CorpusPci {
        location: loc(),
        bytes,
    };
    let cfg = PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::AssignedOnly,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::Disabled,
        PciExtendedCapabilityDiscovery::Disabled,
    )
    .unwrap();
    match enumerate_pci_semantics::<32, 64, 64, 128, 64, 2, 8, 16, 16, 16, 8, _>(
        FragmentId::new(7),
        &base,
        &space,
        cfg,
    ) {
        Ok(out) => {
            let r = out.decoder_report();
            Ok(format!(
                "ok:n={}/d={}/m={}/sc={}",
                out.adapter().fragment().node_count(),
                r.devices_emitted,
                r.msi_devices,
                r.standard_capabilities
            ))
        }
        Err(e) => Err(format!("{e:?}")),
    }
}

fn enum_ext(bytes: &[u8]) -> core::result::Result<String, String> {
    let base = host(PciConfigLayout::Ecam, 255);
    let space = CorpusPci {
        location: loc(),
        bytes,
    };
    let cfg = PciEnumerationConfig::try_new(
        1,
        PciEnumerationMode::ReadOnlyConfiguredSnapshot,
        PciBarEvidenceMode::AssignedOnly,
        PciCapabilityDiscovery::StandardLinkedList,
        PciIommuInheritance::Disabled,
        PciExtendedCapabilityDiscovery::SelectedReadOnlyEvidence,
    )
    .unwrap();
    match enumerate_pci_semantics::<32, 64, 64, 128, 64, 2, 8, 16, 16, 16, 8, _>(
        FragmentId::new(7),
        &base,
        &space,
        cfg,
    ) {
        Ok(out) => {
            let r = out.decoder_report();
            Ok(format!(
                "ok:n={}/d={}/ec={}/acs={}",
                out.adapter().fragment().node_count(),
                r.devices_emitted,
                r.extended_capabilities,
                r.acs_capabilities
            ))
        }
        Err(e) => Err(format!("{e:?}")),
    }
}

fn mutate(base: &[u8], rng: &mut XorShift64Star) -> Vec<u8> {
    let mut out = base.to_vec();
    if out.is_empty() {
        out.push(0);
        return out;
    }
    match rng.gen_range(12) {
        0 => out.truncate(rng.gen_range(out.len() + 1)),
        1 => {
            let a = rng.gen_range(out.len());
            let b = (a + rng.gen_range((out.len() - a).min(64) + 1)).min(out.len());
            out.drain(a..b);
        }
        2 => {
            let a = rng.gen_range(out.len());
            let len = rng.gen_range((out.len() - a).min(32) + 1);
            let slice = out[a..a + len].to_vec();
            let at = rng.gen_range(out.len() + 1);
            out.splice(at..at, slice);
        }
        3 => {
            let i = rng.gen_range(out.len());
            out[i] ^= 1 << (rng.gen_range(8) as u8);
        }
        4 => {
            let i = rng.gen_range(out.len());
            out[i] = rng.next_u32() as u8;
        }
        5 if out.len() >= 8 => {
            let i = rng.gen_range(out.len() - 3);
            out[i..i + 4].copy_from_slice(&0u32.to_le_bytes());
        }
        6 if out.len() >= 8 => {
            let i = rng.gen_range(out.len() - 3);
            out[i..i + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        }
        7 => {
            if out.len() > 10 {
                out[9] = out[9].wrapping_add(1);
            } else {
                out[0] ^= 0xFF;
            }
        }
        8 if out.len() >= 16 => {
            let i = rng.gen_range(out.len() - 3);
            out[i..i + 4].copy_from_slice(&rng.next_u32().to_le_bytes());
        }
        9 if out.len() >= 0x42 => {
            out[0x40] = 0x05;
            out[0x41] = 0x40;
        }
        10 if out.len() >= 12 => {
            let i = rng.gen_range(out.len() - 3);
            let v = u32::from_le_bytes(out[i..i + 4].try_into().unwrap()).wrapping_add(1);
            out[i..i + 4].copy_from_slice(&v.to_le_bytes());
        }
        _ if out.len() >= 8 => {
            let i = rng.gen_range(out.len() - 7);
            out[i] = out[i].wrapping_add(1);
        }
        _ => out[0] ^= 1,
    }
    out
}

#[derive(Default, Clone, Copy, Debug)]
pub struct CampaignStats {
    pub attempted: u32,
    pub successes: u32,
    pub rejections: u32,
    pub panics: u32,
    pub nondeterministic: u32,
}

fn campaign<F>(base: &[u8], seed_mix: u64, mut run: F) -> CampaignStats
where
    F: FnMut(&[u8]) -> core::result::Result<String, String>,
{
    let mut rng = XorShift64Star::new(SEED ^ seed_mix);
    let mut stats = CampaignStats::default();
    let original = base.to_vec();
    for _ in 0..MUTATIONS_PER_FAMILY {
        stats.attempted += 1;
        let mutated = mutate(base, &mut rng);
        assert_eq!(original, base);
        let r1 = catch_unwind(AssertUnwindSafe(|| run(&mutated)));
        let r2 = catch_unwind(AssertUnwindSafe(|| run(&mutated)));
        match (r1, r2) {
            (Ok(a), Ok(b)) => {
                if format!("{a:?}") != format!("{b:?}") {
                    stats.nondeterministic += 1;
                } else if a.is_ok() {
                    stats.successes += 1;
                } else {
                    stats.rejections += 1;
                }
            }
            _ => stats.panics += 1,
        }
    }
    stats
}

fn run_acpi(blob: &[u8]) -> core::result::Result<String, String> {
    let rsdp_len = blob.len().min(20);
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 0x11, &blob[..rsdp_len]);
    let space = Space {
        base: 0x1000,
        bytes: blob.to_vec(),
    };
    match discover_acpi_tables::<_, 16>(input, &space) {
        Ok(c) => Ok(format!("ok:{}", c.table_count())),
        Err(e) => Err(format!("{e:?}")),
    }
}

fn run_dtb(blob: &[u8]) -> core::result::Result<String, String> {
    match parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x22, blob)) {
        Ok(e) => Ok(format!("ok:{}", e.header().total_size())),
        Err(e) => Err(format!("{e:?}")),
    }
}

/// Full measured campaign: 4096 × 4 real parser/adapter executions.
pub fn run_full_campaign() -> CampaignStats {
    let acpi = corpus("acpi/aarch64_gic_smmu_its.bin");
    let dtb = corpus("dtb/aarch64_gic_smmu_its.dtb");
    let pci = corpus("pci/endpoint_msi.bin");
    let pci_ext = corpus("pci/extended_capabilities.bin");
    let s1 = campaign(&acpi, 0xA, run_acpi);
    let s2 = campaign(&dtb, 0xB, run_dtb);
    let s3 = campaign(&pci, 0xC, enum_std);
    let s4 = campaign(&pci_ext, 0xD, enum_ext);
    CampaignStats {
        attempted: s1.attempted + s2.attempted + s3.attempted + s4.attempted,
        successes: s1.successes + s2.successes + s3.successes + s4.successes,
        rejections: s1.rejections + s2.rejections + s3.rejections + s4.rejections,
        panics: s1.panics + s2.panics + s3.panics + s4.panics,
        nondeterministic: s1.nondeterministic
            + s2.nondeterministic
            + s3.nondeterministic
            + s4.nondeterministic,
    }
}
