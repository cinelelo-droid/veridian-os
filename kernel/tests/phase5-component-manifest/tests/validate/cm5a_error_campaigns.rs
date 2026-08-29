#![allow(missing_docs)]
#![allow(clippy::result_large_err)]

use crate::component_manifest_types::{
    AcceleratorClass, CapabilityRequest, CapabilityRequestDeclarations, ComputeAccess,
    ComputeCapabilityRequest, DependencyId, DeviceAccess, DeviceCapabilityRequest, DeviceClass,
    FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope, NetworkCapabilityRequest,
    NetworkOperation, NetworkProtocol, NetworkScope, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceCapabilityRequest, ServiceDependencyDeclarations,
    ServiceId, ServiceOperation,
};
use crate::component_manifest_validate::{
    validate_capability_requests, validate_service_dependencies, CapabilityRequestValidationError,
};
use std::vec::Vec;

const CASES_PER_CATEGORY: usize = 100;

fn service(prefix: &str, seed: usize) -> ServiceId {
    ServiceId::new(&format!("org.example.service.{prefix}{seed}.target")).unwrap()
}

fn component() -> crate::component_manifest_types::ComponentId {
    crate::component_manifest_types::ComponentId::new("org.example.component.errors").unwrap()
}

fn deps(
    required_service: Option<ServiceId>,
) -> crate::component_manifest_validate::ValidatedServiceDependencies {
    let provided = ProvidedServiceDeclarations::try_from_slice(&[]).unwrap();
    let required = required_service
        .map(|id| vec![DependencyId::from_service(id)])
        .unwrap_or_default();
    let required = RequiredDependencyDeclarations::try_from_slice(&required).unwrap();
    validate_service_dependencies(
        component(),
        ServiceDependencyDeclarations::new(provided, required),
    )
    .unwrap()
}

fn fs(seed: usize) -> CapabilityRequest {
    let scope = match seed % 4 {
        0 => FilesystemScope::ComponentData,
        1 => FilesystemScope::ComponentCache,
        2 => FilesystemScope::Temporary,
        _ => FilesystemScope::SharedData,
    };
    let access = if seed % 2 == 0 {
        FilesystemAccess::ReadOnly
    } else {
        FilesystemAccess::ReadWrite
    };
    CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(scope, access))
}

fn network(seed: usize) -> CapabilityRequest {
    let scope = match seed % 3 {
        0 => NetworkScope::Loopback,
        1 => NetworkScope::LocalNetwork,
        _ => NetworkScope::Internet,
    };
    let protocol = if seed % 2 == 0 {
        NetworkProtocol::Tcp
    } else {
        NetworkProtocol::Udp
    };
    let operation = if seed % 3 == 0 {
        NetworkOperation::Connect
    } else {
        NetworkOperation::Listen
    };
    CapabilityRequest::Network(NetworkCapabilityRequest::new(scope, protocol, operation))
}

fn device(seed: usize, access: DeviceAccess) -> CapabilityRequest {
    let class = match seed % 6 {
        0 => DeviceClass::Display,
        1 => DeviceClass::HumanInput,
        2 => DeviceClass::AudioInput,
        3 => DeviceClass::AudioOutput,
        4 => DeviceClass::Camera,
        _ => DeviceClass::RemovableStorage,
    };
    CapabilityRequest::Device(DeviceCapabilityRequest::new(class, access))
}

fn compute(seed: usize, access: ComputeAccess) -> CapabilityRequest {
    let class = match seed % 3 {
        0 => AcceleratorClass::Gpu,
        1 => AcceleratorClass::Npu,
        _ => AcceleratorClass::Dsp,
    };
    CapabilityRequest::Compute(ComputeCapabilityRequest::new(class, access))
}

fn service_request(id: ServiceId, seed: usize) -> CapabilityRequest {
    CapabilityRequest::Service(ServiceCapabilityRequest::new(
        id,
        if seed % 2 == 0 {
            ServiceOperation::Invoke
        } else {
            ServiceOperation::Subscribe
        },
    ))
}

fn validate(
    required_service: Option<ServiceId>,
    requests: Vec<CapabilityRequest>,
) -> Result<
    crate::component_manifest_validate::ValidatedCapabilityRequests,
    CapabilityRequestValidationError,
> {
    let declarations = CapabilityRequestDeclarations::try_from_slice(&requests).unwrap();
    validate_capability_requests(&deps(required_service), declarations)
}

#[test]
fn error_campaigns_cover_100_distinct_cases_per_category() {
    let mut service_cases = 0usize;
    let mut device_cases = 0usize;
    let mut compute_cases = 0usize;
    let mut filesystem_cases = 0usize;
    let mut duplicate_cases = 0usize;

    for seed in 0..CASES_PER_CATEGORY {
        let missing = service("missing", seed);
        let position = seed % 3;
        let mut requests = vec![fs(seed), network(seed)];
        requests.insert(position, service_request(missing, seed));
        let observed = validate(None, requests).unwrap_err();
        assert_eq!(
            observed,
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: missing,
                request_index: position as u8,
            }
        );
        service_cases += 1;

        let required_device = service("device", seed);
        let device_start = if seed % 2 == 0 { 1usize } else { 2usize };
        let mut requests = vec![service_request(required_device, seed)];
        if device_start == 2 {
            requests.push(network(seed));
        }
        let first_access = if seed % 2 == 0 {
            DeviceAccess::Shared
        } else {
            DeviceAccess::Exclusive
        };
        let second_access = if first_access == DeviceAccess::Shared {
            DeviceAccess::Exclusive
        } else {
            DeviceAccess::Shared
        };
        let device_class = match seed % 6 {
            0 => DeviceClass::Display,
            1 => DeviceClass::HumanInput,
            2 => DeviceClass::AudioInput,
            3 => DeviceClass::AudioOutput,
            4 => DeviceClass::Camera,
            _ => DeviceClass::RemovableStorage,
        };
        let first_index = device_start as u8;
        let second_index = first_index + 1;
        requests.push(device(seed, first_access));
        requests.push(device(seed, second_access));
        let observed = validate(Some(required_device), requests).unwrap_err();
        assert_eq!(
            observed,
            CapabilityRequestValidationError::ConflictingDeviceAccess {
                device_class,
                first_index,
                second_index,
                first_access,
                second_access,
            }
        );
        device_cases += 1;

        let required_compute = service("compute", seed);
        let compute_start = if seed % 2 == 0 { 1usize } else { 2usize };
        let mut requests = vec![service_request(required_compute, seed)];
        if compute_start == 2 {
            requests.push(fs(seed));
        }
        let first_access = if seed % 2 == 0 {
            ComputeAccess::Shared
        } else {
            ComputeAccess::Exclusive
        };
        let second_access = if first_access == ComputeAccess::Shared {
            ComputeAccess::Exclusive
        } else {
            ComputeAccess::Shared
        };
        let accelerator_class = match seed % 3 {
            0 => AcceleratorClass::Gpu,
            1 => AcceleratorClass::Npu,
            _ => AcceleratorClass::Dsp,
        };
        let first_index = compute_start as u8;
        let second_index = first_index + 1;
        requests.push(compute(seed, first_access));
        requests.push(compute(seed, second_access));
        let observed = validate(Some(required_compute), requests).unwrap_err();
        assert_eq!(
            observed,
            CapabilityRequestValidationError::ConflictingComputeAccess {
                accelerator_class,
                first_index,
                second_index,
                first_access,
                second_access,
            }
        );
        compute_cases += 1;

        let redundant_scope = match seed % 4 {
            0 => FilesystemScope::ComponentData,
            1 => FilesystemScope::ComponentCache,
            2 => FilesystemScope::Temporary,
            _ => FilesystemScope::SharedData,
        };
        let required_filesystem = service("filesystem", seed);
        let first_index = if seed % 2 == 0 { 0usize } else { 1usize };
        let mut requests = Vec::new();
        if first_index == 1 {
            requests.push(network(seed));
        }
        requests.push(CapabilityRequest::Filesystem(
            FilesystemCapabilityRequest::new(redundant_scope, FilesystemAccess::ReadOnly),
        ));
        requests.push(CapabilityRequest::Filesystem(
            FilesystemCapabilityRequest::new(redundant_scope, FilesystemAccess::ReadWrite),
        ));
        let observed = validate(Some(required_filesystem), requests).unwrap_err();
        assert_eq!(
            observed,
            CapabilityRequestValidationError::RedundantFilesystemAccess {
                scope: redundant_scope,
                read_only_index: first_index as u8,
                read_write_index: first_index as u8 + 1,
            }
        );
        filesystem_cases += 1;

        let required_duplicate = service("duplicate", seed);
        let duplicate = network(seed + 17);
        let requests = vec![
            duplicate,
            service_request(required_duplicate, seed),
            duplicate,
        ];
        let observed = validate(Some(required_duplicate), requests).unwrap_err();
        assert_eq!(
            observed,
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: duplicate,
                first_index: 0,
                duplicate_index: 2,
            }
        );
        duplicate_cases += 1;
    }

    assert_eq!(service_cases, 100);
    assert_eq!(device_cases, 100);
    assert_eq!(compute_cases, 100);
    assert_eq!(filesystem_cases, 100);
    assert_eq!(duplicate_cases, 100);
    println!(
        "error cases by category: service request without dependency={service_cases}, device conflict={device_cases}, compute conflict={compute_cases}, filesystem redundancy={filesystem_cases}, duplicate={duplicate_cases}, total={}",
        service_cases + device_cases + compute_cases + filesystem_cases + duplicate_cases
    );
}
