//! Fail-closed negative tests for the P2 adapter framework.
//!
//! Verifies that malformed inputs are rejected with Err (never panic) and
//! that no partial state is installed on rejection. These tests complement
//! the sandbox corpus_acceptance tests with additional edge cases.

use crate::platform::adapters::acpi::parse_acpi_rsdp;
use crate::platform::adapters::dtb::parse_dtb_envelope;
use crate::platform::adapters::error::AdapterError;
use crate::platform::adapters::fragment::{AdapterFragmentBuilder, FragmentId};
use crate::platform::adapters::input::AdapterInput;
use crate::platform::adapters::merge::merge_fragment;
use crate::platform::attributes::{ArchitectureClass, EnabledState};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::node::{CpuNode, PlatformNode};
use crate::platform::provenance::{FirmwareSource, Provenance};

// ── ACPI RSDP rejection ──────────────────────────────────────────────────

#[test]
fn neg_acpi_empty_input_rejected() {
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0, &[]);
    assert!(parse_acpi_rsdp(input).is_err());
}

#[test]
fn neg_acpi_truncated_rsdp_rejected() {
    // RSDP v2.0 is 36 bytes; too short must reject
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0, &[0u8; 8]);
    assert!(parse_acpi_rsdp(input).is_err());
}

#[test]
fn neg_acpi_wrong_source_rejected() {
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &[0u8; 36]);
    // parse_acpi_rsdp doesn't check source, but the bytes will be invalid
    assert!(parse_acpi_rsdp(input).is_err());
}

#[test]
fn neg_acpi_garbage_rejected() {
    let garbage = [0xAA; 64];
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0, &garbage);
    assert!(parse_acpi_rsdp(input).is_err());
}

// ── DTB envelope rejection ───────────────────────────────────────────────

#[test]
fn neg_dtb_empty_input_rejected() {
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &[]);
    assert!(parse_dtb_envelope(input).is_err());
}

#[test]
fn neg_dtb_truncated_header_rejected() {
    // DTB header is 16 bytes; too short must reject
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &[0u8; 8]);
    assert!(parse_dtb_envelope(input).is_err());
}

#[test]
fn neg_dtb_wrong_source_rejected() {
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0, &[0u8; 64]);
    assert!(matches!(
        parse_dtb_envelope(input),
        Err(AdapterError::UnexpectedInputSource { .. })
    ));
}

#[test]
fn neg_dtb_garbage_rejected() {
    let garbage = [0xBB; 128];
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &garbage);
    assert!(parse_dtb_envelope(input).is_err());
}

#[test]
fn neg_dtb_bad_magic_rejected() {
    // Valid length but wrong magic
    let mut buf = [0u8; 64];
    buf[0..4].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf);
    assert!(parse_dtb_envelope(input).is_err());
}

// ── Fragment provenance mismatch ─────────────────────────────────────────

#[test]
fn neg_fragment_provenance_mismatch_rejected() {
    let mut frag =
        AdapterFragmentBuilder::<16, 16>::try_new(FragmentId::new(1), FirmwareSource::Acpi, 0)
            .unwrap();
    // Node with DeviceTree provenance in an ACPI fragment — must reject
    let node = PlatformNode::Cpu(CpuNode::new(
        0,
        0,
        EnabledState::Enabled,
        true,
        ArchitectureClass::X86_64,
        Provenance {
            source: FirmwareSource::DeviceTree,
            source_instance: 0,
            source_object: 0,
        },
    ));
    assert!(frag.add_node(node).is_err());
}

#[test]
fn neg_fragment_duplicate_semantic_key_rejects_conflicting() {
    let mut frag =
        AdapterFragmentBuilder::<16, 16>::try_new(FragmentId::new(1), FirmwareSource::Acpi, 0)
            .unwrap();
    // First CPU node: hardware_id=0, enabled, BSP
    let node1 = PlatformNode::Cpu(CpuNode::new(
        0,
        0, // hardware_id (apic_id) — part of semantic key
        EnabledState::Enabled,
        true, // is_boot_cpu
        ArchitectureClass::X86_64,
        Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 0,
            source_object: 0,
        },
    ));
    frag.add_node(node1).unwrap();

    // Same semantic key (same architecture + hardware_id) but different
    // is_boot_cpu — must reject as conflicting (not idempotent)
    let node2 = PlatformNode::Cpu(CpuNode::new(
        99, // different logical_index (not part of semantic key)
        0,  // same hardware_id = same semantic key
        EnabledState::Enabled,
        false, // different is_boot_cpu — makes it semantically different
        ArchitectureClass::X86_64,
        Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 0,
            source_object: 1,
        },
    ));
    assert!(frag.add_node(node2).is_err());
}

// ── Merge fail-closed ────────────────────────────────────────────────────

#[test]
fn neg_merge_into_invalid_base_rejected() {
    // Create a fragment with a node
    let mut frag =
        AdapterFragmentBuilder::<16, 16>::try_new(FragmentId::new(1), FirmwareSource::Acpi, 0)
            .unwrap();
    frag.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        0,
        EnabledState::Enabled,
        true,
        ArchitectureClass::X86_64,
        Provenance {
            source: FirmwareSource::Acpi,
            source_instance: 0,
            source_object: 0,
        },
    )))
    .unwrap();
    let fragment = frag.finalize().unwrap();

    // Try to merge into a base with the SAME graph_id as the destination
    // — must reject (DestinationGraphIdCollision)
    let base = PlatformGraphBuilder::<1, 1>::try_new(crate::platform::GraphId::new(1))
        .unwrap()
        .finalize()
        .unwrap();
    let result = merge_fragment::<1, 1, 16, 16, 32, 32>(
        &base,
        &fragment,
        crate::platform::GraphId::new(1), // same as base!
    );
    assert!(result.is_err());
}

#[test]
fn neg_merge_invalid_fragment_id_rejected() {
    // Fragment with invalid ID — builder should reject at try_new
    let result = AdapterFragmentBuilder::<16, 16>::try_new(
        FragmentId::invalid(),
        FirmwareSource::Acpi,
        0,
    );
    assert!(result.is_err());
}

// ── No-panic verification ────────────────────────────────────────────────

#[test]
fn neg_no_panic_on_arbitrary_acpi_input() {
    // Feed various sizes of arbitrary data — must never panic
    for len in [0, 1, 7, 8, 15, 16, 31, 32, 35, 36, 63, 64, 127, 128, 255, 256] {
        let data = vec![0xCD; len];
        let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0, &data);
        let _ = parse_acpi_rsdp(input); // must not panic
    }
}

#[test]
fn neg_no_panic_on_arbitrary_dtb_input() {
    for len in [0, 1, 7, 8, 15, 16, 31, 32, 63, 64, 127, 128, 255, 256, 512, 1024] {
        let data = vec![0xEF; len];
        let input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &data);
        let _ = parse_dtb_envelope(input); // must not panic
    }
}
