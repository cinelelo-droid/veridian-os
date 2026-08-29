#![allow(missing_docs)]

mod common;

use common::assert_error_location_consistent;
use crate::component_manifest_parse::{
    parse_manifest_document_default, ParseErrorDetail, ParseErrorKind, SourceField,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const V3_VALID_EXPECTED: &[&str] = &[
    "minimal.toml",
    "empty_requests.toml",
    "filesystem_component_data.toml",
    "filesystem_component_cache.toml",
    "filesystem_temporary.toml",
    "filesystem_shared_data.toml",
    "network_loopback.toml",
    "network_local_udp.toml",
    "network_internet_tcp.toml",
    "device_display.toml",
    "device_human_input.toml",
    "device_audio_input.toml",
    "device_audio_output.toml",
    "device_camera.toml",
    "device_removable_storage.toml",
    "service_invoke.toml",
    "service_subscribe.toml",
    "compute_gpu.toml",
    "compute_npu.toml",
    "compute_dsp.toml",
    "mixed_requests.toml",
    "duplicate_requests.toml",
    "filesystem_redundancy.toml",
    "device_conflict.toml",
    "compute_conflict.toml",
    "missing_service_dependency.toml",
    "service_with_dependency.toml",
    "multiline_comments.toml",
    "root_order_variant.toml",
    "linux_backend.toml",
    "max_32_requests.toml",
];

const V3_INVALID_EXPECTED: &[&str] = &[
    "unknown_class_01.toml",
    "unknown_class_02.toml",
    "unknown_class_03.toml",
    "unknown_class_04.toml",
    "unknown_class_05.toml",
    "unknown_class_06.toml",
    "unknown_class_07.toml",
    "unknown_class_08.toml",
    "unknown_class_09.toml",
    "unknown_class_10.toml",
    "unknown_filesystem_scope_01.toml",
    "unknown_filesystem_scope_02.toml",
    "unknown_filesystem_scope_03.toml",
    "unknown_filesystem_scope_04.toml",
    "unknown_filesystem_scope_05.toml",
    "unknown_filesystem_scope_06.toml",
    "unknown_filesystem_scope_07.toml",
    "unknown_filesystem_scope_08.toml",
    "unknown_filesystem_access_01.toml",
    "unknown_filesystem_access_02.toml",
    "unknown_filesystem_access_03.toml",
    "unknown_filesystem_access_04.toml",
    "unknown_filesystem_access_05.toml",
    "unknown_filesystem_access_06.toml",
    "unknown_filesystem_access_07.toml",
    "unknown_filesystem_access_08.toml",
    "unknown_network_scope_01.toml",
    "unknown_network_scope_02.toml",
    "unknown_network_scope_03.toml",
    "unknown_network_scope_04.toml",
    "unknown_network_scope_05.toml",
    "unknown_network_scope_06.toml",
    "unknown_network_protocol_01.toml",
    "unknown_network_protocol_02.toml",
    "unknown_network_protocol_03.toml",
    "unknown_network_protocol_04.toml",
    "unknown_network_protocol_05.toml",
    "unknown_network_protocol_06.toml",
    "unknown_network_operation_01.toml",
    "unknown_network_operation_02.toml",
    "unknown_network_operation_03.toml",
    "unknown_network_operation_04.toml",
    "unknown_network_operation_05.toml",
    "unknown_network_operation_06.toml",
    "unknown_device_class_01.toml",
    "unknown_device_class_02.toml",
    "unknown_device_class_03.toml",
    "unknown_device_class_04.toml",
    "unknown_device_class_05.toml",
    "unknown_device_class_06.toml",
    "unknown_device_class_07.toml",
    "unknown_device_class_08.toml",
    "unknown_device_class_09.toml",
    "unknown_device_class_10.toml",
    "unknown_device_class_11.toml",
    "unknown_device_class_12.toml",
    "unknown_device_access_01.toml",
    "unknown_device_access_02.toml",
    "unknown_device_access_03.toml",
    "unknown_device_access_04.toml",
    "unknown_device_access_05.toml",
    "unknown_device_access_06.toml",
    "invalid_service_id_01.toml",
    "invalid_service_id_02.toml",
    "invalid_service_id_03.toml",
    "invalid_service_id_04.toml",
    "invalid_service_id_05.toml",
    "invalid_service_id_06.toml",
    "invalid_service_id_07.toml",
    "invalid_service_id_08.toml",
    "invalid_service_id_09.toml",
    "invalid_service_id_10.toml",
    "invalid_service_id_11.toml",
    "unknown_service_operation_01.toml",
    "unknown_service_operation_02.toml",
    "unknown_service_operation_03.toml",
    "unknown_service_operation_04.toml",
    "unknown_service_operation_05.toml",
    "unknown_service_operation_06.toml",
    "unknown_accelerator_01.toml",
    "unknown_accelerator_02.toml",
    "unknown_accelerator_03.toml",
    "unknown_accelerator_04.toml",
    "unknown_accelerator_05.toml",
    "unknown_accelerator_06.toml",
    "unknown_compute_access_01.toml",
    "unknown_compute_access_02.toml",
    "unknown_compute_access_03.toml",
    "unknown_compute_access_04.toml",
    "unknown_compute_access_05.toml",
    "unknown_compute_access_06.toml",
    "missing_segment_01.toml",
    "missing_segment_02.toml",
    "missing_segment_03.toml",
    "missing_segment_04.toml",
    "missing_segment_05.toml",
    "missing_segment_06.toml",
    "missing_segment_07.toml",
    "missing_segment_08.toml",
    "missing_segment_09.toml",
    "missing_segment_10.toml",
    "missing_segment_11.toml",
    "missing_segment_12.toml",
    "missing_segment_13.toml",
    "missing_segment_14.toml",
    "missing_segment_15.toml",
    "extra_segment_01.toml",
    "extra_segment_02.toml",
    "extra_segment_03.toml",
    "extra_segment_04.toml",
    "extra_segment_05.toml",
    "extra_segment_06.toml",
    "extra_segment_07.toml",
    "extra_segment_08.toml",
    "extra_segment_09.toml",
    "extra_segment_10.toml",
    "extra_segment_11.toml",
    "extra_segment_12.toml",
    "extra_segment_13.toml",
    "extra_segment_14.toml",
    "extra_segment_15.toml",
    "array_syntax_01.toml",
    "array_syntax_02.toml",
    "array_syntax_03.toml",
    "array_syntax_04.toml",
    "array_syntax_05.toml",
    "array_syntax_06.toml",
    "array_syntax_07.toml",
    "array_syntax_08.toml",
    "array_syntax_09.toml",
    "array_syntax_10.toml",
    "array_syntax_11.toml",
    "array_syntax_12.toml",
    "array_syntax_13.toml",
    "array_syntax_14.toml",
    "array_syntax_15.toml",
    "array_syntax_16.toml",
    "array_syntax_17.toml",
    "array_syntax_18.toml",
    "array_syntax_19.toml",
    "version_and_field_01.toml",
    "version_and_field_02.toml",
    "version_and_field_03.toml",
    "version_and_field_04.toml",
    "version_and_field_05.toml",
    "version_and_field_06.toml",
    "version_and_field_07.toml",
    "version_and_field_08.toml",
    "version_and_field_09.toml",
    "version_and_field_10.toml",
];

fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("v3")
}

fn strict_inventory(dir: &Path, expected: &[&str]) {
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_str().unwrap().to_owned();
        assert!(!name.contains('/') && !name.contains('\\'));
        let kind = entry.file_type().unwrap();
        assert!(kind.is_file(), "corpus entry is not a regular file: {name}");
        found.insert(name);
    }
    let expected = expected
        .iter()
        .map(|s| (*s).to_string())
        .collect::<BTreeSet<_>>();
    assert_eq!(found, expected);
}

fn read(dir: &Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).unwrap()
}

#[test]
fn v3_valid_inventory_is_exact_and_every_fixture_parses_as_v3() {
    let dir = corpus_root().join("valid");
    strict_inventory(&dir, V3_VALID_EXPECTED);
    assert_eq!(V3_VALID_EXPECTED.len(), 31);
    for name in V3_VALID_EXPECTED {
        let bytes = read(&dir, name);
        let parsed = parse_manifest_document_default(&bytes)
            .unwrap_or_else(|error| panic!("valid fixture {name}: {error:?}"));
        assert!(
            parsed.as_v3().is_some(),
            "fixture {name} did not dispatch to V3"
        );
    }
}

#[test]
fn v3_invalid_inventory_is_exact_and_every_fixture_rejects() {
    let dir = corpus_root().join("invalid");
    strict_inventory(&dir, V3_INVALID_EXPECTED);
    assert_eq!(V3_INVALID_EXPECTED.len(), 150);
    for name in V3_INVALID_EXPECTED {
        let bytes = read(&dir, name);
        match parse_manifest_document_default(&bytes) {
            Ok(parsed) => panic!("invalid fixture {name} unexpectedly parsed: {parsed:?}"),
            Err(error) => assert_error_location_consistent(&bytes, &error),
        }
    }
}

fn capability_text(bytes: &[u8]) -> &str {
    let source = core::str::from_utf8(bytes).unwrap();
    let marker = "capability_requests = [\"";
    let start = source.find(marker).unwrap() + marker.len();
    let end = source[start..].find('"').unwrap() + start;
    &source[start..end]
}

fn segment_start(text: &str, index: usize) -> usize {
    let mut segment = 0usize;
    for (offset, byte) in text.bytes().enumerate() {
        if segment == index {
            return offset;
        }
        if byte == b':' {
            segment += 1;
        }
    }
    text.len()
}

fn capability_detail(name: &str) -> ParseErrorDetail {
    if name.starts_with("unknown_class_") {
        return if name == "unknown_class_10.toml" {
            ParseErrorDetail::UnknownAcceleratorClass
        } else {
            ParseErrorDetail::UnknownCapabilityClass
        };
    }
    if name.starts_with("unknown_filesystem_scope_") {
        return ParseErrorDetail::UnknownFilesystemScope;
    }
    if name.starts_with("unknown_filesystem_access_") {
        return ParseErrorDetail::UnknownFilesystemAccess;
    }
    if name.starts_with("unknown_network_scope_") {
        return ParseErrorDetail::UnknownNetworkScope;
    }
    if name.starts_with("unknown_network_protocol_") {
        return ParseErrorDetail::UnknownNetworkProtocol;
    }
    if name.starts_with("unknown_network_operation_") {
        return ParseErrorDetail::UnknownNetworkOperation;
    }
    if name.starts_with("unknown_device_class_") {
        return ParseErrorDetail::UnknownDeviceClass;
    }
    if name.starts_with("unknown_device_access_") {
        return ParseErrorDetail::UnknownDeviceAccess;
    }
    if name.starts_with("invalid_service_id_") {
        return ParseErrorDetail::InvalidCapabilityServiceId;
    }
    if name.starts_with("unknown_service_operation_") {
        return ParseErrorDetail::UnknownServiceOperation;
    }
    if name.starts_with("unknown_accelerator_") {
        return ParseErrorDetail::UnknownAcceleratorClass;
    }
    if name.starts_with("unknown_compute_access_") {
        return ParseErrorDetail::UnknownComputeAccess;
    }
    if name.starts_with("extra_segment_") {
        return ParseErrorDetail::CapabilitySegmentCountMismatch;
    }
    if name == "missing_segment_12.toml" {
        return ParseErrorDetail::UnknownFilesystemAccess;
    }
    if name == "missing_segment_13.toml" {
        return ParseErrorDetail::UnknownNetworkOperation;
    }
    if name == "missing_segment_14.toml" {
        return ParseErrorDetail::UnknownDeviceAccess;
    }
    if name == "missing_segment_15.toml" {
        return ParseErrorDetail::InvalidCapabilityServiceId;
    }
    ParseErrorDetail::CapabilitySegmentCountMismatch
}

fn capability_relative_offset(name: &str, text: &str) -> usize {
    if name.starts_with("unknown_accelerator_") {
        return segment_start(text, 1);
    }
    if name.starts_with("unknown_class_") {
        return if name == "unknown_class_10.toml" {
            segment_start(text, 1)
        } else {
            0
        };
    }
    if name == "missing_segment_15.toml" {
        return segment_start(text, 1);
    }
    if name.starts_with("unknown_filesystem_scope_") {
        return segment_start(text, 1);
    }
    if name.starts_with("unknown_filesystem_access_") {
        return segment_start(text, 2);
    }
    if name.starts_with("unknown_network_scope_") {
        return segment_start(text, 1);
    }
    if name.starts_with("unknown_network_protocol_") {
        return segment_start(text, 2);
    }
    if name.starts_with("unknown_network_operation_") {
        return segment_start(text, 3);
    }
    if name.starts_with("unknown_device_class_") {
        return segment_start(text, 1);
    }
    if name.starts_with("unknown_device_access_") {
        return segment_start(text, 2);
    }
    if name.starts_with("unknown_service_operation_") {
        return segment_start(text, 2);
    }
    if name.starts_with("unknown_compute_access_") {
        return segment_start(text, 2);
    }
    if name.starts_with("invalid_service_id_") {
        return match name {
            "invalid_service_id_01.toml" => 12,
            "invalid_service_id_02.toml"
            | "invalid_service_id_03.toml"
            | "invalid_service_id_09.toml"
            | "invalid_service_id_10.toml"
            | "invalid_service_id_11.toml" => 8,
            "invalid_service_id_04.toml" => 28,
            "invalid_service_id_07.toml" | "invalid_service_id_08.toml" => 27,
            "invalid_service_id_05.toml" => 20,
            _ => 11,
        };
    }
    let count = text.split(':').count();
    let expected = match text.split(':').next().unwrap() {
        "network" => 4,
        _ => 3,
    };
    if count < expected {
        text.len()
    } else {
        segment_start(text, expected)
    }
}

#[test]
fn v3_invalid_corpus_has_150_expected_full_diagnostic_tuples() {
    let dir = corpus_root().join("invalid");
    let array_offsets = [
        187usize, 187, 166, 166, 166, 166, 166, 175, 167, 188, 190, 168, 168, 168, 192, 190, 199,
        166, 166,
    ];
    for (index, name) in V3_INVALID_EXPECTED.iter().enumerate() {
        let bytes = read(&dir, name);
        let observed = parse_manifest_document_default(&bytes).unwrap_err();
        let (kind, field, detail, offset) = if name.starts_with("array_syntax_") {
            (
                match *name {
                    "array_syntax_17.toml" => ParseErrorKind::DuplicateField,
                    "array_syntax_19.toml" => ParseErrorKind::InvalidString,
                    _ => ParseErrorKind::UnexpectedSyntax,
                },
                Some(SourceField::CapabilityRequests),
                match *name {
                    "array_syntax_01.toml" => ParseErrorDetail::ArrayTrailingCommaSingleLine,
                    "array_syntax_02.toml" | "array_syntax_10.toml" => {
                        ParseErrorDetail::ArrayCommaRequired
                    }
                    "array_syntax_03.toml"
                    | "array_syntax_04.toml"
                    | "array_syntax_05.toml"
                    | "array_syntax_06.toml"
                    | "array_syntax_07.toml" => ParseErrorDetail::ArrayElementExpected,
                    "array_syntax_08.toml" => ParseErrorDetail::EscapeNotAllowed,
                    "array_syntax_09.toml" | "array_syntax_12.toml" | "array_syntax_14.toml" => {
                        ParseErrorDetail::ArrayTableInside
                    }
                    "array_syntax_11.toml" | "array_syntax_15.toml" | "array_syntax_16.toml" => {
                        ParseErrorDetail::TrailingGarbage
                    }
                    "array_syntax_13.toml" => ParseErrorDetail::ArrayAssignmentInside,
                    "array_syntax_17.toml" => ParseErrorDetail::None,
                    "array_syntax_18.toml" => ParseErrorDetail::MultilineString,
                    _ => ParseErrorDetail::UnterminatedString,
                },
                array_offsets[index - 121],
            )
        } else if name.starts_with("version_and_field_") {
            (
                ParseErrorKind::DuplicateField,
                Some(SourceField::ManifestVersion),
                ParseErrorDetail::None,
                143,
            )
        } else {
            let text = capability_text(&bytes);
            (
                ParseErrorKind::InvalidFieldValue,
                Some(SourceField::CapabilityRequests),
                capability_detail(name),
                167 + capability_relative_offset(name, text),
            )
        };
        let expected = crate::component_manifest_parse::ParseError::new(
            kind,
            common::expected_location(&bytes, offset),
            field,
            detail,
        );
        assert_eq!(observed, expected, "full diagnostic tuple mismatch: {name}");
    }
    assert_eq!(V3_INVALID_EXPECTED.len(), 150);
}
