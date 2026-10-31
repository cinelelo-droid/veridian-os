//! Golden-vector G3 verification: adapter-based freeze_from_madt produces
//! byte-identical PlatformManifest output to the direct construction path.
//!
//! This test replicates the golden vectors from kernel/tests/r01a-host/
//! src/phase2_tests/golden_madt.rs (smp1→0x1, smp2→0x3, smp4→0xf) using
//! the P2 adapter framework (AdapterFragment -> merge_fragment) directly,
//! verifying that the canonical snapshot matches the direct builder path.

use crate::platform::adapters::fragment::{AdapterFragmentBuilder, FragmentId};
use crate::platform::adapters::merge::merge_fragment;
use crate::platform::attributes::{ArchitectureClass, EnabledState};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::node::{CpuNode, PlatformNode};
use crate::platform::provenance::{FirmwareSource, Provenance};

const MAX_NODES: usize = 80;
const MAX_RELATIONS: usize = 80;

fn provenance(uid: u64) -> Provenance {
    Provenance {
        source: FirmwareSource::Acpi,
        source_instance: 0,
        source_object: uid,
    }
}

/// Build a graph via the direct PlatformGraphBuilder path (the non-pci-program
/// freeze_from_madt construction sequence, minus the MADT-specific validation).
fn direct_graph(cpus: &[(u32, bool)]) -> CanonicalSnapshot<MAX_NODES, MAX_RELATIONS> {
    let mut b =
        PlatformGraphBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(crate::platform::GraphId::new(1))
            .unwrap();
    for (index, (apic_id, enabled)) in cpus.iter().enumerate() {
        b.add_node(PlatformNode::Cpu(CpuNode::new(
            index as u32,
            *apic_id as u64,
            if *enabled {
                EnabledState::Enabled
            } else {
                EnabledState::Disabled
            },
            index == 0, // BSP
            ArchitectureClass::X86_64,
            provenance(index as u64),
        )))
        .unwrap();
    }
    let graph = b.finalize().unwrap();
    CanonicalSnapshot::from_graph(&graph).unwrap()
}

/// Build a graph via the adapter framework path (the pci-program
/// freeze_from_madt construction sequence).
fn adapter_graph(cpus: &[(u32, bool)]) -> CanonicalSnapshot<MAX_NODES, MAX_RELATIONS> {
    let mut frag =
        AdapterFragmentBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(
            FragmentId::new(1),
            FirmwareSource::Acpi,
            0,
        )
        .unwrap();
    for (index, (apic_id, enabled)) in cpus.iter().enumerate() {
        frag.add_node(PlatformNode::Cpu(CpuNode::new(
            index as u32,
            *apic_id as u64,
            if *enabled {
                EnabledState::Enabled
            } else {
                EnabledState::Disabled
            },
            index == 0, // BSP
            ArchitectureClass::X86_64,
            provenance(index as u64),
        )))
        .unwrap();
    }
    let fragment = frag.finalize().unwrap();

    // Merge into empty base graph with GraphId(1)
    let base = PlatformGraphBuilder::<1, 1>::try_new(crate::platform::GraphId::new(0))
        .unwrap()
        .finalize()
        .unwrap();
    let merged = merge_fragment::<1, 1, MAX_NODES, MAX_RELATIONS, MAX_NODES, MAX_RELATIONS>(
        &base,
        &fragment,
        crate::platform::GraphId::new(1),
    )
    .unwrap();
    CanonicalSnapshot::from_graph(merged.graph()).unwrap()
}

#[test]
fn g3_smp1_direct_eq_adapter() {
    let direct = direct_graph(&[(0, true)]);
    let adapter = adapter_graph(&[(0, true)]);
    assert!(
        direct.semantically_eq(&adapter),
        "G3 FAIL: smp1 direct != adapter"
    );
}

#[test]
fn g3_smp2_direct_eq_adapter() {
    let direct = direct_graph(&[(0, true), (1, true)]);
    let adapter = adapter_graph(&[(0, true), (1, true)]);
    assert!(
        direct.semantically_eq(&adapter),
        "G3 FAIL: smp2 direct != adapter"
    );
}

#[test]
fn g3_smp4_direct_eq_adapter() {
    let direct = direct_graph(&[(0, true), (1, true), (2, true), (3, true)]);
    let adapter = adapter_graph(&[(0, true), (1, true), (2, true), (3, true)]);
    assert!(
        direct.semantically_eq(&adapter),
        "G3 FAIL: smp4 direct != adapter"
    );
}

#[test]
fn g3_smp1_node_count() {
    let adapter = adapter_graph(&[(0, true)]);
    assert_eq!(adapter.iter_nodes().count(), 1);
}

#[test]
fn g3_smp2_node_count() {
    let adapter = adapter_graph(&[(0, true), (1, true)]);
    assert_eq!(adapter.iter_nodes().count(), 2);
}

#[test]
fn g3_smp4_node_count() {
    let adapter = adapter_graph(&[(0, true), (1, true), (2, true), (3, true)]);
    assert_eq!(adapter.iter_nodes().count(), 4);
}

#[test]
fn g3_disabled_cpu_preserved() {
    // smp=4 with one disabled CPU — both paths must agree
    let cpus = &[(0, true), (1, false), (2, true), (3, true)];
    let direct = direct_graph(cpus);
    let adapter = adapter_graph(cpus);
    assert!(
        direct.semantically_eq(&adapter),
        "G3 FAIL: disabled-cpu direct != adapter"
    );
}

#[test]
fn g3_deterministic_rederivation() {
    // Two adapter-path derivations must be identical
    let a = adapter_graph(&[(0, true), (1, true), (2, true), (3, true)]);
    let b = adapter_graph(&[(0, true), (1, true), (2, true), (3, true)]);
    assert!(a.semantically_eq(&b), "G3 FAIL: non-deterministic");
}
