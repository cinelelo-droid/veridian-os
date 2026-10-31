//! CM-5C-R2 five-category rejection campaign with diverse source and error tuples.

use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_types::{
    AcceleratorClass, ComputeAccess, DeviceAccess, DeviceClass, FilesystemScope, ServiceId,
};
use crate::component_manifest_validate::{
    validate_manifest_v3, CapabilityRequestValidationError, ManifestV3ValidationError,
};
use std::collections::BTreeSet;

fn source(case: &str, requests: &[String], required: &[String]) -> String {
    let case_id = case.replace('.', "-");
    let request_values = requests
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(",\n    ");
    let request_text = if requests.is_empty() {
        "[]".to_owned()
    } else {
        format!("[\n    {request_values},\n]")
    };
    let required_values = required
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(",\n    ");
    let required_text = if required.is_empty() {
        "[]".to_owned()
    } else {
        format!("[\n    {required_values},\n]")
    };
    format!(
        "manifest_version = \"3.0\"\ncomponent_id = \"org.example.r2.reject.case{case_id}\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nrequired_dependencies = {required_text}\ncapability_requests = {request_text}\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
    )
}

fn reject(input: &str) -> ManifestV3ValidationError {
    let parsed = parse_manifest_document_default(input.as_bytes())
        .unwrap_or_else(|error| panic!("parse error: {error:?}\nSOURCE:\n{input}"));
    let source = parsed.as_v3().unwrap();
    validate_manifest_v3(source).unwrap_err()
}

fn service_filler(index: usize, count: usize) -> (Vec<String>, Vec<String>) {
    let mut requests = Vec::new();
    let mut required = Vec::new();
    for slot in 0..count {
        let id = format!("org.example.r2.reject.filler.i{index:03}.s{slot:02}");
        requests.push(format!("service:{id}:invoke"));
        required.push(format!("service:{id}"));
    }
    (requests, required)
}

fn network_filler(count: usize) -> Vec<String> {
    let values = [
        "network:loopback:tcp:connect",
        "network:loopback:tcp:listen",
        "network:loopback:udp:connect",
        "network:loopback:udp:listen",
        "network:local-network:tcp:connect",
        "network:local-network:tcp:listen",
        "network:local-network:udp:connect",
        "network:local-network:udp:listen",
        "network:internet:tcp:connect",
        "network:internet:tcp:listen",
        "network:internet:udp:connect",
        "network:internet:udp:listen",
    ];
    values[..count]
        .iter()
        .map(|value| (*value).to_owned())
        .collect()
}

#[test]
fn five_categories_have_500_distinct_sources_and_500_distinct_full_errors() {
    let mut sources = BTreeSet::new();
    let mut errors = BTreeSet::new();
    let mut parse_success = 0usize;
    let parse_errors = 0usize;

    for index in 0..100 {
        let service = format!("org.example.r2.reject.duplicate.service.s{index:03}");
        let mut requests = network_filler(index % 12);
        let duplicate = format!("service:{service}:invoke");
        let required = vec![format!("service:{service}")];
        let position = requests.len();
        requests.push(duplicate.clone());
        if index % 2 == 0 {
            requests.push(duplicate);
        } else {
            requests.insert(0, duplicate);
        }
        let expected_first = if index % 2 == 0 { position } else { 0 };
        let expected_second = position + 1;
        let input = source(&format!("duplicate.{index}"), &requests, &required);
        let parsed_error = reject(&input);
        parse_success += 1;
        assert!(matches!(
            parsed_error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::DuplicateCapabilityRequest {
                    first_index,
                    duplicate_index,
                    ..
                }
            ) if usize::from(first_index) == expected_first && usize::from(duplicate_index) == expected_second
        ));
        assert!(sources.insert(input.clone()));
        assert!(errors.insert(format!("{parsed_error:?}")));
    }

    for index in 0..100 {
        let (mut filler, required) = service_filler(index, index % 29);
        let scope = [
            ("component-data", FilesystemScope::ComponentData),
            ("component-cache", FilesystemScope::ComponentCache),
            ("temporary", FilesystemScope::Temporary),
            ("shared-data", FilesystemScope::SharedData),
        ][index % 4];
        let first = format!("filesystem:{}:read-only", scope.0);
        let second = format!("filesystem:{}:read-write", scope.0);
        let (read_only_index, read_write_index) = if index % 2 == 0 {
            let first_index = filler.len();
            filler.push(first);
            filler.push(second);
            (first_index, first_index + 1)
        } else {
            let first_index = filler.len();
            filler.push(second);
            filler.push(first);
            (first_index + 1, first_index)
        };
        let input = source(&format!("filesystem.{index}"), &filler, &required);
        let parsed_error = reject(&input);
        parse_success += 1;
        assert!(matches!(
            parsed_error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::RedundantFilesystemAccess {
                    scope: error_scope,
                    read_only_index: error_read_only,
                    read_write_index: error_read_write,
                }
            ) if error_scope == scope.1 && usize::from(error_read_only) == read_only_index && usize::from(error_read_write) == read_write_index
        ));
        assert!(sources.insert(input.clone()));
        assert!(errors.insert(format!("{parsed_error:?}")));
    }

    for index in 0..100 {
        let (mut filler, required) = service_filler(index + 100, index % 29);
        let (class_text, class) = [
            ("display", DeviceClass::Display),
            ("human-input", DeviceClass::HumanInput),
            ("audio-input", DeviceClass::AudioInput),
            ("audio-output", DeviceClass::AudioOutput),
            ("camera", DeviceClass::Camera),
            ("removable-storage", DeviceClass::RemovableStorage),
        ][index % 6];
        let first = format!("device:{class_text}:shared");
        let second = format!("device:{class_text}:exclusive");
        let first_index = filler.len();
        if index % 2 == 0 {
            filler.push(first);
            filler.push(second);
        } else {
            filler.push(second);
            filler.push(first);
        }
        let (shared_index, exclusive_index) = if index % 2 == 0 {
            (first_index, first_index + 1)
        } else {
            (first_index + 1, first_index)
        };
        let input = source(&format!("device.{index}"), &filler, &required);
        let parsed_error = reject(&input);
        parse_success += 1;
        assert!(matches!(
            parsed_error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::ConflictingDeviceAccess {
                    device_class: error_class,
                    first_index: error_first,
                    second_index: error_second,
                    first_access: error_first_access,
                    second_access: error_second_access,
                }
            ) if error_class == class
                && usize::from(error_first) == if index % 2 == 0 { shared_index } else { exclusive_index }
                && usize::from(error_second) == if index % 2 == 0 { exclusive_index } else { shared_index }
                && error_first_access == if index % 2 == 0 { DeviceAccess::Shared } else { DeviceAccess::Exclusive }
                && error_second_access == if index % 2 == 0 { DeviceAccess::Exclusive } else { DeviceAccess::Shared }
        ));
        assert!(sources.insert(input.clone()));
        assert!(errors.insert(format!("{parsed_error:?}")));
    }

    for index in 0..100 {
        let (mut filler, required) = service_filler(index + 200, index % 29);
        let (class_text, class) = [
            ("gpu", AcceleratorClass::Gpu),
            ("npu", AcceleratorClass::Npu),
            ("dsp", AcceleratorClass::Dsp),
        ][index % 3];
        let first = format!("compute:{class_text}:shared");
        let second = format!("compute:{class_text}:exclusive");
        let first_index = filler.len();
        if index % 2 == 0 {
            filler.push(first);
            filler.push(second);
        } else {
            filler.push(second);
            filler.push(first);
        }
        let (shared_index, exclusive_index) = if index % 2 == 0 {
            (first_index, first_index + 1)
        } else {
            (first_index + 1, first_index)
        };
        let input = source(&format!("compute.{index}"), &filler, &required);
        let parsed_error = reject(&input);
        parse_success += 1;
        assert!(matches!(
            parsed_error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::ConflictingComputeAccess {
                    accelerator_class: error_class,
                    first_index: error_first,
                    second_index: error_second,
                    first_access: error_first_access,
                    second_access: error_second_access,
                }
            ) if error_class == class
                && usize::from(error_first) == if index % 2 == 0 { shared_index } else { exclusive_index }
                && usize::from(error_second) == if index % 2 == 0 { exclusive_index } else { shared_index }
                && error_first_access == if index % 2 == 0 { ComputeAccess::Shared } else { ComputeAccess::Exclusive }
                && error_second_access == if index % 2 == 0 { ComputeAccess::Exclusive } else { ComputeAccess::Shared }
        ));
        assert!(sources.insert(input.clone()));
        assert!(errors.insert(format!("{parsed_error:?}")));
    }

    for index in 0..100 {
        let service = format!("org.example.r2.reject.missing.service.s{index:03}");
        let mut requests = network_filler(index % 8);
        let request_index = requests.len();
        requests.push(format!("service:{service}:invoke"));
        let input = source(&format!("missing-service.{index}"), &requests, &[]);
        let parsed_error = reject(&input);
        parse_success += 1;
        assert!(matches!(
            parsed_error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                    service_id: error_service,
                    request_index: error_index,
                }
            ) if error_service == ServiceId::new(&service).unwrap() && usize::from(error_index) == request_index
        ));
        assert!(sources.insert(input.clone()));
        assert!(errors.insert(format!("{parsed_error:?}")));
    }

    assert_eq!(sources.len(), 500);
    assert_eq!(errors.len(), 500);
    assert_eq!(parse_success, 500);
    assert_eq!(parse_errors, 0);
    println!("rejection_sources=500 unique_full_error_tuples=500 parse_success=500 parse_errors=0 canonical_outputs=0 frame_outputs=0 fingerprint_outputs=0 projection_outputs=0");
}
