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
use std::cmp::Ordering;
use std::vec::Vec;

const DOMAIN_SIZE: usize = 32;

fn service(index: usize) -> ServiceId {
    match index {
        0 => ServiceId::new("org.example.service.a").unwrap(),
        _ => ServiceId::new("org.example.service.b").unwrap(),
    }
}

fn request(index: usize) -> CapabilityRequest {
    match index {
        0 => CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentData,
            FilesystemAccess::ReadOnly,
        )),
        1 => CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentData,
            FilesystemAccess::ReadWrite,
        )),
        2 => CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentCache,
            FilesystemAccess::ReadOnly,
        )),
        3 => CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentCache,
            FilesystemAccess::ReadWrite,
        )),
        4 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        )),
        5 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        )),
        6 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Loopback,
            NetworkProtocol::Udp,
            NetworkOperation::Connect,
        )),
        7 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Loopback,
            NetworkProtocol::Udp,
            NetworkOperation::Listen,
        )),
        8 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        )),
        9 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        )),
        10 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Udp,
            NetworkOperation::Connect,
        )),
        11 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Udp,
            NetworkOperation::Listen,
        )),
        12 => CapabilityRequest::Device(DeviceCapabilityRequest::new(
            DeviceClass::Display,
            DeviceAccess::Shared,
        )),
        13 => CapabilityRequest::Device(DeviceCapabilityRequest::new(
            DeviceClass::Display,
            DeviceAccess::Exclusive,
        )),
        14 => CapabilityRequest::Device(DeviceCapabilityRequest::new(
            DeviceClass::HumanInput,
            DeviceAccess::Shared,
        )),
        15 => CapabilityRequest::Device(DeviceCapabilityRequest::new(
            DeviceClass::HumanInput,
            DeviceAccess::Exclusive,
        )),
        16 => CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service(0),
            ServiceOperation::Invoke,
        )),
        17 => CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service(0),
            ServiceOperation::Subscribe,
        )),
        18 => CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service(1),
            ServiceOperation::Invoke,
        )),
        19 => CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service(1),
            ServiceOperation::Subscribe,
        )),
        20 => CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Gpu,
            ComputeAccess::Shared,
        )),
        21 => CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Gpu,
            ComputeAccess::Exclusive,
        )),
        22 => CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Npu,
            ComputeAccess::Shared,
        )),
        23 => CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Npu,
            ComputeAccess::Exclusive,
        )),
        24 => CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Dsp,
            ComputeAccess::Shared,
        )),
        25 => CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Dsp,
            ComputeAccess::Exclusive,
        )),
        26 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Internet,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        )),
        27 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Internet,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        )),
        28 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Internet,
            NetworkProtocol::Udp,
            NetworkOperation::Connect,
        )),
        29 => CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Internet,
            NetworkProtocol::Udp,
            NetworkOperation::Listen,
        )),
        30 => CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::Temporary,
            FilesystemAccess::ReadOnly,
        )),
        _ => CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::SharedData,
            FilesystemAccess::ReadWrite,
        )),
    }
}

fn production_dependencies() -> crate::component_manifest_validate::ValidatedServiceDependencies {
    let provided = ProvidedServiceDeclarations::try_from_slice(&[]).unwrap();
    let required = RequiredDependencyDeclarations::try_from_slice(&[
        DependencyId::from_service(service(0)),
        DependencyId::from_service(service(1)),
    ])
    .unwrap();
    validate_service_dependencies(
        crate::component_manifest_types::ComponentId::new("org.example.component.exhaustive").unwrap(),
        ServiceDependencyDeclarations::new(provided, required),
    )
    .unwrap()
}

fn reference(
    requests: &[CapabilityRequest],
) -> Result<Vec<CapabilityRequest>, CapabilityRequestValidationError> {
    for (index, request) in requests.iter().enumerate() {
        if let CapabilityRequest::Service(service_request) = request {
            if ![service(0), service(1)].contains(&service_request.service_id()) {
                return Err(
                    CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                        service_id: service_request.service_id(),
                        request_index: index as u8,
                    },
                );
            }
        }
    }
    for second in 1..requests.len() {
        for first in 0..second {
            if let (CapabilityRequest::Device(left), CapabilityRequest::Device(right)) =
                (requests[first], requests[second])
            {
                if left.device_class() == right.device_class() && left.access() != right.access() {
                    return Err(CapabilityRequestValidationError::ConflictingDeviceAccess {
                        device_class: left.device_class(),
                        first_index: first as u8,
                        second_index: second as u8,
                        first_access: left.access(),
                        second_access: right.access(),
                    });
                }
            }
        }
    }
    for second in 1..requests.len() {
        for first in 0..second {
            if let (CapabilityRequest::Compute(left), CapabilityRequest::Compute(right)) =
                (requests[first], requests[second])
            {
                if left.accelerator_class() == right.accelerator_class()
                    && left.access() != right.access()
                {
                    return Err(CapabilityRequestValidationError::ConflictingComputeAccess {
                        accelerator_class: left.accelerator_class(),
                        first_index: first as u8,
                        second_index: second as u8,
                        first_access: left.access(),
                        second_access: right.access(),
                    });
                }
            }
        }
    }
    for second in 1..requests.len() {
        for first in 0..second {
            if let (CapabilityRequest::Filesystem(left), CapabilityRequest::Filesystem(right)) =
                (requests[first], requests[second])
            {
                if left.scope() == right.scope() && left.access() != right.access() {
                    let (read_only_index, read_write_index) =
                        if left.access() == FilesystemAccess::ReadOnly {
                            (first as u8, second as u8)
                        } else {
                            (second as u8, first as u8)
                        };
                    return Err(
                        CapabilityRequestValidationError::RedundantFilesystemAccess {
                            scope: left.scope(),
                            read_only_index,
                            read_write_index,
                        },
                    );
                }
            }
        }
    }
    for second in 1..requests.len() {
        for first in 0..second {
            if requests[first] == requests[second] {
                return Err(
                    CapabilityRequestValidationError::DuplicateCapabilityRequest {
                        request: requests[second],
                        first_index: first as u8,
                        duplicate_index: second as u8,
                    },
                );
            }
        }
    }
    let mut output = requests.to_vec();
    output.sort_by(reference_compare);
    Ok(output)
}

fn reference_compare(left: &CapabilityRequest, right: &CapabilityRequest) -> Ordering {
    fn class(request: &CapabilityRequest) -> u8 {
        match request {
            CapabilityRequest::Filesystem(_) => 0,
            CapabilityRequest::Network(_) => 1,
            CapabilityRequest::Device(_) => 2,
            CapabilityRequest::Service(_) => 3,
            CapabilityRequest::Compute(_) => 4,
        }
    }
    fn fs_scope(value: FilesystemScope) -> u8 {
        match value {
            FilesystemScope::ComponentData => 0,
            FilesystemScope::ComponentCache => 1,
            FilesystemScope::Temporary => 2,
            FilesystemScope::SharedData => 3,
        }
    }
    fn access(value: FilesystemAccess) -> u8 {
        match value {
            FilesystemAccess::ReadOnly => 0,
            FilesystemAccess::ReadWrite => 1,
        }
    }
    fn net_scope(value: NetworkScope) -> u8 {
        match value {
            NetworkScope::Loopback => 0,
            NetworkScope::LocalNetwork => 1,
            NetworkScope::Internet => 2,
        }
    }
    fn protocol(value: NetworkProtocol) -> u8 {
        match value {
            NetworkProtocol::Tcp => 0,
            NetworkProtocol::Udp => 1,
        }
    }
    fn operation(value: NetworkOperation) -> u8 {
        match value {
            NetworkOperation::Connect => 0,
            NetworkOperation::Listen => 1,
        }
    }
    fn device_class(value: DeviceClass) -> u8 {
        match value {
            DeviceClass::Display => 0,
            DeviceClass::HumanInput => 1,
            DeviceClass::AudioInput => 2,
            DeviceClass::AudioOutput => 3,
            DeviceClass::Camera => 4,
            DeviceClass::RemovableStorage => 5,
        }
    }
    fn device_access(value: DeviceAccess) -> u8 {
        match value {
            DeviceAccess::Shared => 0,
            DeviceAccess::Exclusive => 1,
        }
    }
    fn service_operation(value: ServiceOperation) -> u8 {
        match value {
            ServiceOperation::Invoke => 0,
            ServiceOperation::Subscribe => 1,
        }
    }
    fn accelerator(value: AcceleratorClass) -> u8 {
        match value {
            AcceleratorClass::Gpu => 0,
            AcceleratorClass::Npu => 1,
            AcceleratorClass::Dsp => 2,
        }
    }
    fn compute_access(value: ComputeAccess) -> u8 {
        match value {
            ComputeAccess::Shared => 0,
            ComputeAccess::Exclusive => 1,
        }
    }

    let by_class = class(left).cmp(&class(right));
    if by_class != Ordering::Equal {
        return by_class;
    }
    match (left, right) {
        (CapabilityRequest::Filesystem(left), CapabilityRequest::Filesystem(right)) => {
            fs_scope(left.scope())
                .cmp(&fs_scope(right.scope()))
                .then_with(|| access(left.access()).cmp(&access(right.access())))
        }
        (CapabilityRequest::Network(left), CapabilityRequest::Network(right)) => {
            net_scope(left.scope())
                .cmp(&net_scope(right.scope()))
                .then_with(|| protocol(left.protocol()).cmp(&protocol(right.protocol())))
                .then_with(|| operation(left.operation()).cmp(&operation(right.operation())))
        }
        (CapabilityRequest::Device(left), CapabilityRequest::Device(right)) => {
            device_class(left.device_class())
                .cmp(&device_class(right.device_class()))
                .then_with(|| device_access(left.access()).cmp(&device_access(right.access())))
        }
        (CapabilityRequest::Service(left), CapabilityRequest::Service(right)) => left
            .service_id()
            .as_bytes()
            .cmp(right.service_id().as_bytes())
            .then_with(|| {
                service_operation(left.operation()).cmp(&service_operation(right.operation()))
            }),
        (CapabilityRequest::Compute(left), CapabilityRequest::Compute(right)) => {
            accelerator(left.accelerator_class())
                .cmp(&accelerator(right.accelerator_class()))
                .then_with(|| compute_access(left.access()).cmp(&compute_access(right.access())))
        }
        _ => Ordering::Equal,
    }
}

#[test]
fn reduced_domain_exhaustive_reference_campaign() {
    let dependencies = production_dependencies();
    let mut cases = 0usize;
    let mut mismatches = 0usize;
    for length in 0..=4 {
        let combinations = DOMAIN_SIZE.pow(length as u32);
        for ordinal in 0..combinations {
            let mut value = ordinal;
            let mut requests = Vec::with_capacity(length);
            for _ in 0..length {
                requests.push(request(value % DOMAIN_SIZE));
                value /= DOMAIN_SIZE;
            }
            let expected = reference(&requests);
            let declarations = CapabilityRequestDeclarations::try_from_slice(&requests).unwrap();
            let observed = validate_capability_requests(&dependencies, declarations)
                .map(|validated| validated.iter().collect::<Vec<_>>());
            cases += 1;
            if observed != expected {
                mismatches += 1;
                eprintln!(
                    "case={cases} length={length} ordinal={ordinal} declarations={requests:?} expected={expected:?} observed={observed:?}"
                );
            }
        }
    }
    assert_eq!(mismatches, 0);
    assert_eq!(cases, 1_082_401);
    println!("exhaustive cases={cases} mismatches={mismatches}");
}
