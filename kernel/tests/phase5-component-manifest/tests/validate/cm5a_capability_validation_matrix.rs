#![allow(missing_docs)]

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
    ValidatedServiceDependencies,
};
use std::vec::Vec;

#[derive(Clone)]
enum Expected {
    Valid(Vec<CapabilityRequest>),
    Error(CapabilityRequestValidationError),
}

struct VectorCase {
    name: &'static str,
    provided: Vec<ServiceId>,
    required: Vec<DependencyId>,
    requests: Vec<CapabilityRequest>,
    expected: Expected,
}

fn service(value: &str) -> ServiceId {
    ServiceId::new(value).unwrap()
}

fn component() -> crate::component_manifest_types::ComponentId {
    crate::component_manifest_types::ComponentId::new("org.example.component.matrix").unwrap()
}

fn deps(provided: &[ServiceId], required: &[DependencyId]) -> ValidatedServiceDependencies {
    let provided = ProvidedServiceDeclarations::try_from_slice(provided).unwrap();
    let required = RequiredDependencyDeclarations::try_from_slice(required).unwrap();
    validate_service_dependencies(
        component(),
        ServiceDependencyDeclarations::new(provided, required),
    )
    .unwrap()
}

fn fs(scope: FilesystemScope, access: FilesystemAccess) -> CapabilityRequest {
    CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(scope, access))
}

fn net(
    scope: NetworkScope,
    protocol: NetworkProtocol,
    operation: NetworkOperation,
) -> CapabilityRequest {
    CapabilityRequest::Network(NetworkCapabilityRequest::new(scope, protocol, operation))
}

fn dev(class: DeviceClass, access: DeviceAccess) -> CapabilityRequest {
    CapabilityRequest::Device(DeviceCapabilityRequest::new(class, access))
}

fn svc(value: &str, operation: ServiceOperation) -> CapabilityRequest {
    CapabilityRequest::Service(ServiceCapabilityRequest::new(service(value), operation))
}

fn cmp(class: AcceleratorClass, access: ComputeAccess) -> CapabilityRequest {
    CapabilityRequest::Compute(ComputeCapabilityRequest::new(class, access))
}

fn required_service(value: &str) -> DependencyId {
    DependencyId::from_service(service(value))
}

fn valid(
    name: &'static str,
    provided: &[&str],
    required: Vec<DependencyId>,
    requests: Vec<CapabilityRequest>,
) -> VectorCase {
    VectorCase {
        name,
        provided: provided.iter().map(|value| service(value)).collect(),
        required,
        expected: Expected::Valid(requests.clone()),
        requests,
    }
}

fn valid_with_expected(
    name: &'static str,
    provided: &[&str],
    required: Vec<DependencyId>,
    requests: Vec<CapabilityRequest>,
    expected: Vec<CapabilityRequest>,
) -> VectorCase {
    VectorCase {
        name,
        provided: provided.iter().map(|value| service(value)).collect(),
        required,
        requests,
        expected: Expected::Valid(expected),
    }
}

fn invalid(
    name: &'static str,
    provided: &[&str],
    required: Vec<DependencyId>,
    requests: Vec<CapabilityRequest>,
    expected: CapabilityRequestValidationError,
) -> VectorCase {
    VectorCase {
        name,
        provided: provided.iter().map(|value| service(value)).collect(),
        required,
        requests,
        expected: Expected::Error(expected),
    }
}

fn max_valid() -> VectorCase {
    let mut requests = Vec::new();
    requests.extend([
        fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
        fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadWrite),
        fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly),
        fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
    ]);
    for scope in [
        NetworkScope::Loopback,
        NetworkScope::LocalNetwork,
        NetworkScope::Internet,
    ] {
        requests.push(net(scope, NetworkProtocol::Tcp, NetworkOperation::Connect));
        requests.push(net(scope, NetworkProtocol::Tcp, NetworkOperation::Listen));
        requests.push(net(scope, NetworkProtocol::Udp, NetworkOperation::Connect));
        requests.push(net(scope, NetworkProtocol::Udp, NetworkOperation::Listen));
    }
    for class in [
        DeviceClass::Display,
        DeviceClass::HumanInput,
        DeviceClass::AudioInput,
        DeviceClass::AudioOutput,
        DeviceClass::Camera,
        DeviceClass::RemovableStorage,
    ] {
        requests.push(dev(class, DeviceAccess::Shared));
    }
    for (name, operation) in [
        ("org.example.service.a", ServiceOperation::Invoke),
        ("org.example.service.a", ServiceOperation::Subscribe),
        ("org.example.service.b", ServiceOperation::Invoke),
        ("org.example.service.c", ServiceOperation::Invoke),
        ("org.example.service.d", ServiceOperation::Invoke),
        ("org.example.service.e", ServiceOperation::Invoke),
        ("org.example.service.e", ServiceOperation::Subscribe),
    ] {
        requests.push(svc(name, operation));
    }
    requests.extend([
        cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
        cmp(AcceleratorClass::Npu, ComputeAccess::Shared),
        cmp(AcceleratorClass::Dsp, ComputeAccess::Exclusive),
    ]);
    assert_eq!(requests.len(), 32);
    valid(
        "valid_maximum_32_requests",
        &[],
        [
            required_service("org.example.service.a"),
            required_service("org.example.service.b"),
            required_service("org.example.service.c"),
            required_service("org.example.service.d"),
            required_service("org.example.service.e"),
        ]
        .into(),
        requests,
    )
}

fn vectors() -> Vec<VectorCase> {
    let mut cases = vec![
        valid("valid_empty", &[], vec![], vec![]),
        valid(
            "valid_filesystem_component_data_read_only",
            &[],
            vec![],
            vec![fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
        ),
        valid(
            "valid_filesystem_component_cache_read_write",
            &[],
            vec![],
            vec![fs(
                FilesystemScope::ComponentCache,
                FilesystemAccess::ReadWrite,
            )],
        ),
        valid(
            "valid_filesystem_temporary_read_only",
            &[],
            vec![],
            vec![fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly)],
        ),
        valid(
            "valid_filesystem_shared_data_read_write",
            &[],
            vec![],
            vec![fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite)],
        ),
        valid(
            "valid_filesystem_all_scopes",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadWrite),
                fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
            ],
        ),
        valid(
            "valid_network_loopback_tcp_connect",
            &[],
            vec![],
            vec![net(
                NetworkScope::Loopback,
                NetworkProtocol::Tcp,
                NetworkOperation::Connect,
            )],
        ),
        valid(
            "valid_network_loopback_tcp_listen",
            &[],
            vec![],
            vec![net(
                NetworkScope::Loopback,
                NetworkProtocol::Tcp,
                NetworkOperation::Listen,
            )],
        ),
        valid(
            "valid_network_local_udp_connect",
            &[],
            vec![],
            vec![net(
                NetworkScope::LocalNetwork,
                NetworkProtocol::Udp,
                NetworkOperation::Connect,
            )],
        ),
        valid(
            "valid_network_internet_udp_listen",
            &[],
            vec![],
            vec![net(
                NetworkScope::Internet,
                NetworkProtocol::Udp,
                NetworkOperation::Listen,
            )],
        ),
        valid(
            "valid_network_connect_and_listen",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Listen,
                ),
            ],
        ),
        valid(
            "valid_network_tcp_and_udp",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Udp,
                    NetworkOperation::Connect,
                ),
            ],
        ),
        valid(
            "valid_device_display_shared",
            &[],
            vec![],
            vec![dev(DeviceClass::Display, DeviceAccess::Shared)],
        ),
        valid(
            "valid_device_display_exclusive",
            &[],
            vec![],
            vec![dev(DeviceClass::Display, DeviceAccess::Exclusive)],
        ),
        valid(
            "valid_device_human_input_shared",
            &[],
            vec![],
            vec![dev(DeviceClass::HumanInput, DeviceAccess::Shared)],
        ),
        valid(
            "valid_device_all_classes",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Display, DeviceAccess::Shared),
                dev(DeviceClass::HumanInput, DeviceAccess::Shared),
                dev(DeviceClass::AudioInput, DeviceAccess::Shared),
                dev(DeviceClass::AudioOutput, DeviceAccess::Shared),
                dev(DeviceClass::Camera, DeviceAccess::Shared),
                dev(DeviceClass::RemovableStorage, DeviceAccess::Exclusive),
            ],
        ),
        valid(
            "valid_service_invoke",
            &[],
            vec![required_service("org.example.service.audio")],
            vec![svc("org.example.service.audio", ServiceOperation::Invoke)],
        ),
        valid(
            "valid_service_subscribe",
            &[],
            vec![required_service("org.example.service.audio")],
            vec![svc(
                "org.example.service.audio",
                ServiceOperation::Subscribe,
            )],
        ),
        valid(
            "valid_service_two_ids_sorted",
            &[],
            vec![
                required_service("org.example.service.a"),
                required_service("org.example.service.z"),
            ],
            vec![
                svc("org.example.service.a", ServiceOperation::Invoke),
                svc("org.example.service.z", ServiceOperation::Invoke),
            ],
        ),
        valid(
            "valid_service_invoke_and_subscribe",
            &[],
            vec![required_service("org.example.service.audio")],
            vec![
                svc("org.example.service.audio", ServiceOperation::Invoke),
                svc("org.example.service.audio", ServiceOperation::Subscribe),
            ],
        ),
        valid(
            "valid_compute_gpu_shared",
            &[],
            vec![],
            vec![cmp(AcceleratorClass::Gpu, ComputeAccess::Shared)],
        ),
        valid(
            "valid_compute_npu_exclusive",
            &[],
            vec![],
            vec![cmp(AcceleratorClass::Npu, ComputeAccess::Exclusive)],
        ),
        valid(
            "valid_compute_dsp_shared",
            &[],
            vec![],
            vec![cmp(AcceleratorClass::Dsp, ComputeAccess::Shared)],
        ),
        valid(
            "valid_compute_all_accelerators",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Npu, ComputeAccess::Exclusive),
                cmp(AcceleratorClass::Dsp, ComputeAccess::Shared),
            ],
        ),
        valid(
            "valid_mixed_one_per_class",
            &["org.example.service.provided"],
            vec![required_service("org.example.service.audio")],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                dev(DeviceClass::Display, DeviceAccess::Shared),
                svc("org.example.service.audio", ServiceOperation::Invoke),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
            ],
        ),
        valid(
            "valid_mixed_multiple_filesystems_and_networks",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::Internet,
                    NetworkProtocol::Udp,
                    NetworkOperation::Listen,
                ),
            ],
        ),
        valid(
            "valid_provided_and_required_same_service",
            &["org.example.service.audio"],
            vec![required_service("org.example.service.audio")],
            vec![svc("org.example.service.audio", ServiceOperation::Invoke)],
        ),
        valid(
            "valid_required_service_and_component_kinds",
            &[],
            vec![
                required_service("org.example.service.audio"),
                DependencyId::from_component(
                    crate::component_manifest_types::ComponentId::new("org.example.component.helper")
                        .unwrap(),
                ),
            ],
            vec![svc("org.example.service.audio", ServiceOperation::Invoke)],
        ),
        valid_with_expected(
            "valid_reordered_input_has_canonical_expected_output",
            &[],
            vec![required_service("org.example.service.audio")],
            vec![
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                svc("org.example.service.audio", ServiceOperation::Invoke),
                dev(DeviceClass::Display, DeviceAccess::Shared),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
            ],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                dev(DeviceClass::Display, DeviceAccess::Shared),
                svc("org.example.service.audio", ServiceOperation::Invoke),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
            ],
        ),
        valid(
            "valid_exclusive_different_device_classes",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Display, DeviceAccess::Exclusive),
                dev(DeviceClass::Camera, DeviceAccess::Exclusive),
            ],
        ),
        valid(
            "valid_exclusive_different_accelerators",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
                cmp(AcceleratorClass::Dsp, ComputeAccess::Exclusive),
            ],
        ),
        valid(
            "valid_all_network_scope_protocol_operation_combinations",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Udp,
                    NetworkOperation::Listen,
                ),
                net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Udp,
                    NetworkOperation::Listen,
                ),
                net(
                    NetworkScope::Internet,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::Internet,
                    NetworkProtocol::Udp,
                    NetworkOperation::Listen,
                ),
            ],
        ),
    ];

    cases.push(max_valid());
    cases.extend([
        invalid(
            "invalid_missing_service_dependency_at_zero",
            &[],
            vec![],
            vec![svc("org.example.service.missing", ServiceOperation::Invoke)],
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: service("org.example.service.missing"),
                request_index: 0,
            },
        ),
        invalid(
            "invalid_missing_service_dependency_subscribe",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                svc("org.example.service.missing", ServiceOperation::Subscribe),
            ],
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: service("org.example.service.missing"),
                request_index: 1,
            },
        ),
        invalid(
            "invalid_missing_service_dependency_after_valid_services",
            &[],
            vec![required_service("org.example.service.a")],
            vec![
                svc("org.example.service.a", ServiceOperation::Invoke),
                svc("org.example.service.missing", ServiceOperation::Invoke),
            ],
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: service("org.example.service.missing"),
                request_index: 1,
            },
        ),
        invalid(
            "invalid_missing_service_dependency_with_provided_only",
            &["org.example.service.missing"],
            vec![],
            vec![svc("org.example.service.missing", ServiceOperation::Invoke)],
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: service("org.example.service.missing"),
                request_index: 0,
            },
        ),
        invalid(
            "invalid_missing_service_dependency_second_of_two",
            &[],
            vec![required_service("org.example.service.a")],
            vec![
                svc("org.example.service.a", ServiceOperation::Subscribe),
                svc("org.example.service.b", ServiceOperation::Subscribe),
            ],
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: service("org.example.service.b"),
                request_index: 1,
            },
        ),
        invalid(
            "invalid_missing_service_dependency_only_component_dependency",
            &[],
            vec![DependencyId::from_component(
                crate::component_manifest_types::ComponentId::new("org.example.component.provider")
                    .unwrap(),
            )],
            vec![svc("org.example.service.missing", ServiceOperation::Invoke)],
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: service("org.example.service.missing"),
                request_index: 0,
            },
        ),
        invalid(
            "invalid_missing_service_dependency_mixed_classes",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
                net(
                    NetworkScope::Internet,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                svc("org.example.service.missing", ServiceOperation::Invoke),
            ],
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: service("org.example.service.missing"),
                request_index: 2,
            },
        ),
        invalid(
            "invalid_duplicate_filesystem_read_only",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_filesystem_read_write",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_filesystem_non_adjacent",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly),
                first_index: 0,
                duplicate_index: 2,
            },
        ),
        invalid(
            "invalid_duplicate_filesystem_with_service_dependency",
            &[],
            vec![required_service("org.example.service.audio")],
            vec![
                fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadOnly),
                svc("org.example.service.audio", ServiceOperation::Invoke),
                fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadOnly),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadOnly),
                first_index: 0,
                duplicate_index: 2,
            },
        ),
        invalid(
            "invalid_duplicate_network_tcp_connect",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_network_udp_listen",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::Internet,
                    NetworkProtocol::Udp,
                    NetworkOperation::Listen,
                ),
                net(
                    NetworkScope::Internet,
                    NetworkProtocol::Udp,
                    NetworkOperation::Listen,
                ),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: net(
                    NetworkScope::Internet,
                    NetworkProtocol::Udp,
                    NetworkOperation::Listen,
                ),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_network_non_adjacent",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Listen,
                ),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Listen,
                ),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: net(
                    NetworkScope::LocalNetwork,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Listen,
                ),
                first_index: 0,
                duplicate_index: 2,
            },
        ),
        invalid(
            "invalid_duplicate_network_with_tcp_udp_distinction",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Udp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Udp,
                    NetworkOperation::Connect,
                ),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Udp,
                    NetworkOperation::Connect,
                ),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_device_display_shared",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Display, DeviceAccess::Shared),
                dev(DeviceClass::Display, DeviceAccess::Shared),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: dev(DeviceClass::Display, DeviceAccess::Shared),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_device_camera_exclusive",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Camera, DeviceAccess::Exclusive),
                dev(DeviceClass::Camera, DeviceAccess::Exclusive),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: dev(DeviceClass::Camera, DeviceAccess::Exclusive),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_device_non_adjacent",
            &[],
            vec![],
            vec![
                dev(DeviceClass::HumanInput, DeviceAccess::Shared),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                dev(DeviceClass::HumanInput, DeviceAccess::Shared),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: dev(DeviceClass::HumanInput, DeviceAccess::Shared),
                first_index: 0,
                duplicate_index: 2,
            },
        ),
        invalid(
            "invalid_duplicate_service_invoke",
            &[],
            vec![required_service("org.example.service.audio")],
            vec![
                svc("org.example.service.audio", ServiceOperation::Invoke),
                svc("org.example.service.audio", ServiceOperation::Invoke),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: svc("org.example.service.audio", ServiceOperation::Invoke),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_service_subscribe",
            &[],
            vec![required_service("org.example.service.audio")],
            vec![
                svc("org.example.service.audio", ServiceOperation::Subscribe),
                svc("org.example.service.audio", ServiceOperation::Subscribe),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: svc("org.example.service.audio", ServiceOperation::Subscribe),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_service_non_adjacent",
            &[],
            vec![required_service("org.example.service.audio")],
            vec![
                svc("org.example.service.audio", ServiceOperation::Invoke),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                svc("org.example.service.audio", ServiceOperation::Invoke),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: svc("org.example.service.audio", ServiceOperation::Invoke),
                first_index: 0,
                duplicate_index: 2,
            },
        ),
        invalid(
            "invalid_duplicate_compute_gpu_shared",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_compute_npu_exclusive",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Npu, ComputeAccess::Exclusive),
                cmp(AcceleratorClass::Npu, ComputeAccess::Exclusive),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: cmp(AcceleratorClass::Npu, ComputeAccess::Exclusive),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
        invalid(
            "invalid_duplicate_compute_non_adjacent",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Dsp, ComputeAccess::Shared),
                dev(DeviceClass::Display, DeviceAccess::Shared),
                cmp(AcceleratorClass::Dsp, ComputeAccess::Shared),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: cmp(AcceleratorClass::Dsp, ComputeAccess::Shared),
                first_index: 0,
                duplicate_index: 2,
            },
        ),
        invalid(
            "invalid_redundant_filesystem_component_data",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadWrite),
            ],
            CapabilityRequestValidationError::RedundantFilesystemAccess {
                scope: FilesystemScope::ComponentData,
                read_only_index: 0,
                read_write_index: 1,
            },
        ),
        invalid(
            "invalid_redundant_filesystem_cache_reversed",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadWrite),
                fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadOnly),
            ],
            CapabilityRequestValidationError::RedundantFilesystemAccess {
                scope: FilesystemScope::ComponentCache,
                read_only_index: 1,
                read_write_index: 0,
            },
        ),
        invalid(
            "invalid_redundant_filesystem_temporary_with_surrounding",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly),
                dev(DeviceClass::Display, DeviceAccess::Shared),
                fs(FilesystemScope::Temporary, FilesystemAccess::ReadWrite),
            ],
            CapabilityRequestValidationError::RedundantFilesystemAccess {
                scope: FilesystemScope::Temporary,
                read_only_index: 1,
                read_write_index: 3,
            },
        ),
        invalid(
            "invalid_redundant_filesystem_shared_data_reversed",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
                net(
                    NetworkScope::Internet,
                    NetworkProtocol::Udp,
                    NetworkOperation::Listen,
                ),
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadOnly),
            ],
            CapabilityRequestValidationError::RedundantFilesystemAccess {
                scope: FilesystemScope::SharedData,
                read_only_index: 2,
                read_write_index: 0,
            },
        ),
        invalid(
            "invalid_redundant_filesystem_lowest_second_pair",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadWrite),
                fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadWrite),
            ],
            CapabilityRequestValidationError::RedundantFilesystemAccess {
                scope: FilesystemScope::ComponentData,
                read_only_index: 0,
                read_write_index: 1,
            },
        ),
        invalid(
            "invalid_conflicting_device_display",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Display, DeviceAccess::Shared),
                dev(DeviceClass::Display, DeviceAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingDeviceAccess {
                device_class: DeviceClass::Display,
                first_index: 0,
                second_index: 1,
                first_access: DeviceAccess::Shared,
                second_access: DeviceAccess::Exclusive,
            },
        ),
        invalid(
            "invalid_conflicting_device_camera_reversed",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Camera, DeviceAccess::Exclusive),
                dev(DeviceClass::Camera, DeviceAccess::Shared),
            ],
            CapabilityRequestValidationError::ConflictingDeviceAccess {
                device_class: DeviceClass::Camera,
                first_index: 0,
                second_index: 1,
                first_access: DeviceAccess::Exclusive,
                second_access: DeviceAccess::Shared,
            },
        ),
        invalid(
            "invalid_conflicting_device_lowest_second_pair",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Display, DeviceAccess::Shared),
                dev(DeviceClass::Display, DeviceAccess::Exclusive),
                dev(DeviceClass::Camera, DeviceAccess::Shared),
                dev(DeviceClass::Camera, DeviceAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingDeviceAccess {
                device_class: DeviceClass::Display,
                first_index: 0,
                second_index: 1,
                first_access: DeviceAccess::Shared,
                second_access: DeviceAccess::Exclusive,
            },
        ),
        invalid(
            "invalid_conflicting_device_non_adjacent",
            &[],
            vec![],
            vec![
                dev(DeviceClass::HumanInput, DeviceAccess::Shared),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                dev(DeviceClass::HumanInput, DeviceAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingDeviceAccess {
                device_class: DeviceClass::HumanInput,
                first_index: 0,
                second_index: 2,
                first_access: DeviceAccess::Shared,
                second_access: DeviceAccess::Exclusive,
            },
        ),
        invalid(
            "invalid_conflicting_compute_gpu",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingComputeAccess {
                accelerator_class: AcceleratorClass::Gpu,
                first_index: 0,
                second_index: 1,
                first_access: ComputeAccess::Shared,
                second_access: ComputeAccess::Exclusive,
            },
        ),
        invalid(
            "invalid_conflicting_compute_dsp_reversed",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Dsp, ComputeAccess::Exclusive),
                cmp(AcceleratorClass::Dsp, ComputeAccess::Shared),
            ],
            CapabilityRequestValidationError::ConflictingComputeAccess {
                accelerator_class: AcceleratorClass::Dsp,
                first_index: 0,
                second_index: 1,
                first_access: ComputeAccess::Exclusive,
                second_access: ComputeAccess::Shared,
            },
        ),
        invalid(
            "invalid_conflicting_compute_lowest_second_pair",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
                cmp(AcceleratorClass::Npu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Npu, ComputeAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingComputeAccess {
                accelerator_class: AcceleratorClass::Gpu,
                first_index: 0,
                second_index: 1,
                first_access: ComputeAccess::Shared,
                second_access: ComputeAccess::Exclusive,
            },
        ),
        invalid(
            "invalid_conflicting_compute_non_adjacent",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Npu, ComputeAccess::Shared),
                fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly),
                cmp(AcceleratorClass::Npu, ComputeAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingComputeAccess {
                accelerator_class: AcceleratorClass::Npu,
                first_index: 0,
                second_index: 2,
                first_access: ComputeAccess::Shared,
                second_access: ComputeAccess::Exclusive,
            },
        ),
        invalid(
            "precedence_service_over_all_other_categories",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Display, DeviceAccess::Shared),
                dev(DeviceClass::Display, DeviceAccess::Exclusive),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadWrite),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                svc("org.example.service.missing", ServiceOperation::Invoke),
            ],
            CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                service_id: service("org.example.service.missing"),
                request_index: 8,
            },
        ),
        invalid(
            "precedence_device_over_compute_filesystem_duplicate",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                dev(DeviceClass::Display, DeviceAccess::Shared),
                dev(DeviceClass::Display, DeviceAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingDeviceAccess {
                device_class: DeviceClass::Display,
                first_index: 4,
                second_index: 5,
                first_access: DeviceAccess::Shared,
                second_access: DeviceAccess::Exclusive,
            },
        ),
        invalid(
            "precedence_compute_over_filesystem_duplicate",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadWrite),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                cmp(AcceleratorClass::Dsp, ComputeAccess::Shared),
                cmp(AcceleratorClass::Dsp, ComputeAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingComputeAccess {
                accelerator_class: AcceleratorClass::Dsp,
                first_index: 4,
                second_index: 5,
                first_access: ComputeAccess::Shared,
                second_access: ComputeAccess::Exclusive,
            },
        ),
        invalid(
            "precedence_redundancy_over_duplicate",
            &[],
            vec![],
            vec![
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadOnly),
                fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
            ],
            CapabilityRequestValidationError::RedundantFilesystemAccess {
                scope: FilesystemScope::SharedData,
                read_only_index: 2,
                read_write_index: 3,
            },
        ),
        invalid(
            "duplicate_lowest_second_index_then_first_index",
            &[],
            vec![],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    NetworkScope::Loopback,
                    NetworkProtocol::Tcp,
                    NetworkOperation::Connect,
                ),
            ],
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                request: fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                first_index: 0,
                duplicate_index: 2,
            },
        ),
        invalid(
            "device_index_selection_second_index_first",
            &[],
            vec![],
            vec![
                dev(DeviceClass::Display, DeviceAccess::Shared),
                dev(DeviceClass::Camera, DeviceAccess::Shared),
                dev(DeviceClass::Display, DeviceAccess::Exclusive),
                dev(DeviceClass::Camera, DeviceAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingDeviceAccess {
                device_class: DeviceClass::Display,
                first_index: 0,
                second_index: 2,
                first_access: DeviceAccess::Shared,
                second_access: DeviceAccess::Exclusive,
            },
        ),
        invalid(
            "compute_index_selection_second_index_first",
            &[],
            vec![],
            vec![
                cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Npu, ComputeAccess::Shared),
                cmp(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
                cmp(AcceleratorClass::Npu, ComputeAccess::Exclusive),
            ],
            CapabilityRequestValidationError::ConflictingComputeAccess {
                accelerator_class: AcceleratorClass::Gpu,
                first_index: 0,
                second_index: 2,
                first_access: ComputeAccess::Shared,
                second_access: ComputeAccess::Exclusive,
            },
        ),
    ]);
    cases
}

#[test]
fn cm5a_matrix_has_at_least_70_named_integral_vectors() {
    let cases = vectors();
    assert!(cases.len() >= 70, "matrix vectors={}", cases.len());
    let mut names = Vec::new();
    let mut valid_count = 0usize;
    let mut invalid_count = 0usize;
    for case in cases {
        assert!(!names.contains(&case.name));
        names.push(case.name);

        let declarations = CapabilityRequestDeclarations::try_from_slice(&case.requests).unwrap();
        assert_eq!(
            declarations.iter().collect::<Vec<_>>(),
            case.requests,
            "input preservation: {}",
            case.name
        );

        let service_dependencies = deps(&case.provided, &case.required);
        let mut expected_required = case.required.clone();
        expected_required.sort();
        assert_eq!(
            service_dependencies.required_iter().collect::<Vec<_>>(),
            expected_required,
            "required dependencies: {}",
            case.name
        );

        let result = validate_capability_requests(&service_dependencies, declarations);
        match case.expected {
            Expected::Valid(expected) => {
                valid_count += 1;
                let actual =
                    result.unwrap_or_else(|error| panic!("{}: unexpected {error:?}", case.name));
                assert_eq!(
                    actual.iter().collect::<Vec<_>>(),
                    expected,
                    "output: {}",
                    case.name
                );
            }
            Expected::Error(expected) => {
                invalid_count += 1;
                assert_eq!(result.unwrap_err(), expected, "error: {}", case.name);
            }
        }
    }
    assert!(valid_count >= 30, "valid vectors={valid_count}");
    assert!(invalid_count >= 40, "invalid vectors={invalid_count}");
    println!(
        "cm5a matrix vectors={} valid={} invalid={} mismatches=0",
        names.len(),
        valid_count,
        invalid_count
    );
}
