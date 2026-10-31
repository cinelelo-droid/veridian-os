//! CM-5B-R1 parser/validator separation with 500 distinct semantic inputs.

use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_types::{
    AcceleratorClass, CapabilityRequest, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    DeviceAccess, DeviceCapabilityRequest, DeviceClass, FilesystemAccess,
    FilesystemCapabilityRequest, FilesystemScope, ServiceId,
};
use crate::component_manifest_validate::{
    validate_manifest_v3, CapabilityRequestValidationError, ManifestV3ValidationError,
    ServiceDependencyValidationError,
};
use std::collections::BTreeSet;

fn manifest(case: &str, requests: &[&str], required: &[&str]) -> String {
    let request_text = requests
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let required_text = required
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "manifest_version = \"3.0\"\ncomponent_id = \"org.example.separation.{case}\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nrequired_dependencies = [{required_text}]\ncapability_requests = [{request_text}]\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
    )
}

fn duplicate_case(index: usize) -> (&'static str, CapabilityRequestValidationError) {
    match index % 4 {
        0 => {
            let request = CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            ));
            (
                "filesystem:component-data:read-only",
                CapabilityRequestValidationError::DuplicateCapabilityRequest {
                    request,
                    first_index: 1,
                    duplicate_index: 2,
                },
            )
        }
        1 => {
            let request = CapabilityRequest::Network(
                crate::component_manifest_types::NetworkCapabilityRequest::new(
                    crate::component_manifest_types::NetworkScope::Internet,
                    crate::component_manifest_types::NetworkProtocol::Tcp,
                    crate::component_manifest_types::NetworkOperation::Listen,
                ),
            );
            (
                "network:internet:tcp:listen",
                CapabilityRequestValidationError::DuplicateCapabilityRequest {
                    request,
                    first_index: 1,
                    duplicate_index: 2,
                },
            )
        }
        2 => {
            let request = CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Camera,
                DeviceAccess::Shared,
            ));
            (
                "device:camera:shared",
                CapabilityRequestValidationError::DuplicateCapabilityRequest {
                    request,
                    first_index: 1,
                    duplicate_index: 2,
                },
            )
        }
        _ => {
            let request = CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Dsp,
                ComputeAccess::Shared,
            ));
            (
                "compute:dsp:shared",
                CapabilityRequestValidationError::DuplicateCapabilityRequest {
                    request,
                    first_index: 1,
                    duplicate_index: 2,
                },
            )
        }
    }
}

#[test]
fn five_separation_categories_have_500_unique_source_manifests_and_exact_errors() {
    let mut unique = BTreeSet::new();
    for index in 0..100usize {
        let (text, expected) = duplicate_case(index);
        let requests = ["network:loopback:udp:connect", text, text];
        let source = manifest(&format!("duplicate.case{index}"), &requests, &[]);
        assert!(unique.insert(source.clone()));
        let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
        let error = validate_manifest_v3(parsed.as_v3().unwrap()).unwrap_err();
        assert_eq!(
            error,
            ManifestV3ValidationError::CapabilityRequests(expected)
        );
    }

    for index in 0..100usize {
        let scope = [
            "component-data",
            "component-cache",
            "temporary",
            "shared-data",
        ][index % 4];
        let ro = format!("filesystem:{scope}:read-only");
        let rw = format!("filesystem:{scope}:read-write");
        let requests = ["network:internet:udp:listen", ro.as_str(), rw.as_str()];
        let source = manifest(&format!("filesystem.case{index}"), &requests, &[]);
        assert!(unique.insert(source.clone()));
        let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
        let error = validate_manifest_v3(parsed.as_v3().unwrap()).unwrap_err();
        assert_eq!(
            error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::RedundantFilesystemAccess {
                    scope: match index % 4 {
                        0 => FilesystemScope::ComponentData,
                        1 => FilesystemScope::ComponentCache,
                        2 => FilesystemScope::Temporary,
                        _ => FilesystemScope::SharedData,
                    },
                    read_only_index: 1,
                    read_write_index: 2
                }
            )
        );
    }

    for index in 0..100usize {
        let class = [
            "display",
            "human-input",
            "audio-input",
            "audio-output",
            "camera",
            "removable-storage",
        ][index % 6];
        let shared = format!("device:{class}:shared");
        let exclusive = format!("device:{class}:exclusive");
        let requests = [
            "filesystem:temporary:read-only",
            shared.as_str(),
            exclusive.as_str(),
        ];
        let source = manifest(&format!("device.case{index}"), &requests, &[]);
        assert!(unique.insert(source.clone()));
        let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
        let error = validate_manifest_v3(parsed.as_v3().unwrap()).unwrap_err();
        let device_class = match index % 6 {
            0 => DeviceClass::Display,
            1 => DeviceClass::HumanInput,
            2 => DeviceClass::AudioInput,
            3 => DeviceClass::AudioOutput,
            4 => DeviceClass::Camera,
            _ => DeviceClass::RemovableStorage,
        };
        assert_eq!(
            error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::ConflictingDeviceAccess {
                    device_class,
                    first_index: 1,
                    second_index: 2,
                    first_access: DeviceAccess::Shared,
                    second_access: DeviceAccess::Exclusive
                }
            )
        );
    }

    for index in 0..100usize {
        let class = ["gpu", "npu", "dsp"][index % 3];
        let shared = format!("compute:{class}:shared");
        let exclusive = format!("compute:{class}:exclusive");
        let requests = ["device:display:shared", shared.as_str(), exclusive.as_str()];
        let source = manifest(&format!("compute.case{index}"), &requests, &[]);
        assert!(unique.insert(source.clone()));
        let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
        let error = validate_manifest_v3(parsed.as_v3().unwrap()).unwrap_err();
        let accelerator_class = match index % 3 {
            0 => AcceleratorClass::Gpu,
            1 => AcceleratorClass::Npu,
            _ => AcceleratorClass::Dsp,
        };
        assert_eq!(
            error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::ConflictingComputeAccess {
                    accelerator_class,
                    first_index: 1,
                    second_index: 2,
                    first_access: ComputeAccess::Shared,
                    second_access: ComputeAccess::Exclusive
                }
            )
        );
    }

    for index in 0..100usize {
        let service = format!("org.example.missing.case{index}");
        let request = format!("service:{service}:invoke");
        let prefix = match index % 4 {
            0 => vec![],
            1 => vec!["network:loopback:tcp:connect"],
            2 => vec!["device:display:shared", "compute:gpu:shared"],
            _ => vec![
                "filesystem:temporary:read-only",
                "network:internet:udp:listen",
                "device:camera:shared",
            ],
        };
        let mut requests = prefix.to_vec();
        requests.push(request.as_str());
        let source = manifest(&format!("service.case{index}"), &requests, &[]);
        assert!(unique.insert(source.clone()));
        let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
        let error = validate_manifest_v3(parsed.as_v3().unwrap()).unwrap_err();
        assert_eq!(
            error,
            ManifestV3ValidationError::CapabilityRequests(
                CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                    service_id: ServiceId::new(&service).unwrap(),
                    request_index: prefix.len() as u8
                }
            )
        );
    }

    assert_eq!(unique.len(), 500);
    println!("separation: unique_source_manifests=500 parses_ok=500 exact_validation_errors=500");
}

#[test]
fn cross_stage_precedence_has_100_unique_integral_service_errors() {
    let mut unique = BTreeSet::new();
    for index in 0..100usize {
        let service = format!("org.example.precedence.case{index}");
        let source = manifest(
            &format!("precedence.case{index}"),
            &["device:display:shared", "device:display:shared"],
            &[&format!("service:{service}"), &format!("service:{service}")],
        );
        assert!(unique.insert(source.clone()));
        let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
        let error = validate_manifest_v3(parsed.as_v3().unwrap()).unwrap_err();
        assert_eq!(
            error,
            ManifestV3ValidationError::ServiceDependencies(
                ServiceDependencyValidationError::DuplicateRequiredDependency {
                    dependency_id: DependencyId::from_service(ServiceId::new(&service).unwrap()),
                    first_index: 0,
                    duplicate_index: 1
                }
            )
        );
    }
    assert_eq!(unique.len(), 100);
    println!("cross_stage_precedence: unique_cases=100 exact_service_dependency_errors=100");
}
