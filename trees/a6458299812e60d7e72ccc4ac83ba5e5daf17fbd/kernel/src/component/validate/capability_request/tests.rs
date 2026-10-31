use super::*;
use super::super::validate_service_dependencies;
use crate::component::types::{
    CapabilityRequestBuildError, ComponentId, ComputeCapabilityRequest, DeviceCapabilityRequest,
    FilesystemCapabilityRequest, NetworkCapabilityRequest, NetworkProtocol, NetworkScope,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceCapabilityRequest,
    ServiceDependencyDeclarations, ServiceId,
};
use std::vec::Vec;

fn component() -> ComponentId {
    ComponentId::new("org.example.component.client").unwrap()
}

fn service(value: &str) -> ServiceId {
    ServiceId::new(value).unwrap()
}

fn dependencies(required: &[DependencyId]) -> ValidatedServiceDependencies {
    let provided = ProvidedServiceDeclarations::try_from_slice(&[]).unwrap();
    let required = RequiredDependencyDeclarations::try_from_slice(required).unwrap();
    validate_service_dependencies(
        component(),
        ServiceDependencyDeclarations::new(provided, required),
    )
    .unwrap()
}

fn declarations(requests: &[CapabilityRequest]) -> CapabilityRequestDeclarations {
    CapabilityRequestDeclarations::try_from_slice(requests).unwrap()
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

#[test]
fn empty_and_one_per_class_are_valid() {
    let empty = validate_capability_requests(&dependencies(&[]), declarations(&[])).unwrap();
    assert!(empty.is_empty());

    let requests = [
        fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
        net(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
        dev(DeviceClass::Display, DeviceAccess::Shared),
        svc("org.example.service.audio", ServiceOperation::Invoke),
        cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
    ];
    let result = validate_capability_requests(
        &dependencies(&[DependencyId::from_service(service(
            "org.example.service.audio",
        ))]),
        declarations(&requests),
    )
    .unwrap();
    assert_eq!(result.len(), 5);
    assert_eq!(result.get(0), Some(requests[0]));
    assert_eq!(result.get(1), Some(requests[1]));
    assert_eq!(result.get(2), Some(requests[2]));
    assert_eq!(result.get(3), Some(requests[3]));
    assert_eq!(result.get(4), Some(requests[4]));
}

#[test]
fn missing_service_dependency_has_exact_error() {
    let request = svc("org.example.service.audio", ServiceOperation::Invoke);
    let error =
        validate_capability_requests(&dependencies(&[]), declarations(&[request])).unwrap_err();
    assert_eq!(
        error,
        CapabilityRequestValidationError::ServiceRequestWithoutDependency {
            service_id: service("org.example.service.audio"),
            request_index: 0,
        }
    );
}

#[test]
fn device_compute_and_filesystem_rules_are_distinct() {
    let device_error = validate_capability_requests(
        &dependencies(&[]),
        declarations(&[
            dev(DeviceClass::Display, DeviceAccess::Shared),
            dev(DeviceClass::Display, DeviceAccess::Exclusive),
        ]),
    )
    .unwrap_err();
    assert!(matches!(
        device_error,
        CapabilityRequestValidationError::ConflictingDeviceAccess {
            device_class: DeviceClass::Display,
            first_index: 0,
            second_index: 1,
            first_access: DeviceAccess::Shared,
            second_access: DeviceAccess::Exclusive,
        }
    ));

    let compute_error = validate_capability_requests(
        &dependencies(&[]),
        declarations(&[
            cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
            cmp(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
        ]),
    )
    .unwrap_err();
    assert!(matches!(
        compute_error,
        CapabilityRequestValidationError::ConflictingComputeAccess {
            accelerator_class: AcceleratorClass::Gpu,
            first_index: 0,
            second_index: 1,
            first_access: ComputeAccess::Shared,
            second_access: ComputeAccess::Exclusive,
        }
    ));

    let filesystem_error = validate_capability_requests(
        &dependencies(&[]),
        declarations(&[
            fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
            fs(FilesystemScope::ComponentData, FilesystemAccess::ReadWrite),
        ]),
    )
    .unwrap_err();
    assert!(matches!(
        filesystem_error,
        CapabilityRequestValidationError::RedundantFilesystemAccess {
            scope: FilesystemScope::ComponentData,
            read_only_index: 0,
            read_write_index: 1,
        }
    ));
}

#[test]
fn exact_duplicates_are_rejected_for_every_class() {
    let requests = [
        fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
        net(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
        dev(DeviceClass::Display, DeviceAccess::Shared),
        svc("org.example.service.audio", ServiceOperation::Invoke),
        cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
    ];
    for request in requests {
        let error = validate_capability_requests(
            &dependencies(&[DependencyId::from_service(service(
                "org.example.service.audio",
            ))]),
            declarations(&[request, request]),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            CapabilityRequestValidationError::DuplicateCapabilityRequest {
                first_index: 0,
                duplicate_index: 1,
                ..
            }
        ));
    }
}

#[test]
fn error_precedence_is_service_device_compute_filesystem_duplicate() {
    let service_request = svc("org.example.service.missing", ServiceOperation::Invoke);
    let duplicate = net(
        NetworkScope::Loopback,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    );
    let requests = [
        duplicate,
        duplicate,
        dev(DeviceClass::Display, DeviceAccess::Shared),
        dev(DeviceClass::Display, DeviceAccess::Exclusive),
        cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
        cmp(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
        fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
        fs(FilesystemScope::ComponentData, FilesystemAccess::ReadWrite),
        service_request,
    ];
    assert!(matches!(
        validate_capability_requests(&dependencies(&[]), declarations(&requests)).unwrap_err(),
        CapabilityRequestValidationError::ServiceRequestWithoutDependency {
            request_index: 8,
            ..
        }
    ));

    let without_service = &requests[..8];
    assert!(matches!(
        validate_capability_requests(&dependencies(&[]), declarations(without_service))
            .unwrap_err(),
        CapabilityRequestValidationError::ConflictingDeviceAccess { .. }
    ));
}

#[test]
fn canonical_order_is_explicit_and_input_order_independent() {
    let required = [DependencyId::from_service(service(
        "org.example.service.audio",
    ))];
    let ordered = [
        fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
        fs(FilesystemScope::SharedData, FilesystemAccess::ReadWrite),
        net(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
        net(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        ),
        dev(DeviceClass::Display, DeviceAccess::Shared),
        svc("org.example.service.audio", ServiceOperation::Invoke),
        svc("org.example.service.audio", ServiceOperation::Subscribe),
        cmp(AcceleratorClass::Gpu, ComputeAccess::Shared),
    ];
    let reversed: Vec<_> = ordered.iter().rev().copied().collect();
    let a = validate_capability_requests(&dependencies(&required), declarations(&ordered)).unwrap();
    let b =
        validate_capability_requests(&dependencies(&required), declarations(&reversed)).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.iter().collect::<Vec<_>>(), ordered);
}

#[test]
fn service_invoke_subscribe_and_network_connect_listen_coexist() {
    let service_id = service("org.example.service.audio");
    let requests = [
        svc(service_id.as_str(), ServiceOperation::Invoke),
        svc(service_id.as_str(), ServiceOperation::Subscribe),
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
    ];
    let result = validate_capability_requests(
        &dependencies(&[DependencyId::from_service(service_id)]),
        declarations(&requests),
    )
    .unwrap();
    assert_eq!(result.len(), 4);
}

#[test]
fn validated_model_has_no_public_constructor_or_mutation_path() {
    let result = validate_capability_requests(
        &dependencies(&[]),
        declarations(&[cmp(AcceleratorClass::Dsp, ComputeAccess::Exclusive)]),
    )
    .unwrap();
    assert_eq!(
        result.get(0),
        Some(cmp(AcceleratorClass::Dsp, ComputeAccess::Exclusive))
    );
    assert_eq!(result.get(1), None);
}

#[test]
fn build_error_remains_structural_and_validation_owns_semantics() {
    let request = fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly);
    let declarations = declarations(&[request, request]);
    assert_eq!(declarations.len(), 2);
    let requests = [request; MAX_CAPABILITY_REQUESTS as usize + 1];
    let overflow = CapabilityRequestDeclarations::try_from_slice(&requests).unwrap_err();
    assert_eq!(
        overflow,
        CapabilityRequestBuildError::TooManyCapabilityRequests {
            observed: 33,
            observed_saturated: false,
            max: MAX_CAPABILITY_REQUESTS,
        }
    );
}
