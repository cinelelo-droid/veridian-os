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
    ValidatedCapabilityRequests, ValidatedServiceDependencies,
};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::vec::Vec;

const CASES: usize = 25_000;

struct DeterminismCase {
    required_services: Vec<ServiceId>,
    requests: Vec<CapabilityRequest>,
}

fn service(seed: usize) -> ServiceId {
    ServiceId::new(&format!("org.example.service.determinism{seed}.target")).unwrap()
}

fn dependencies(required_services: &[ServiceId]) -> ValidatedServiceDependencies {
    let provided = ProvidedServiceDeclarations::try_from_slice(&[]).unwrap();
    let required: Vec<_> = required_services
        .iter()
        .copied()
        .map(DependencyId::from_service)
        .collect();
    let required = RequiredDependencyDeclarations::try_from_slice(&required).unwrap();
    validate_service_dependencies(
        crate::component_manifest_types::ComponentId::new("org.example.component.determinism").unwrap(),
        ServiceDependencyDeclarations::new(provided, required),
    )
    .unwrap()
}

fn validate_case(
    case: &DeterminismCase,
    dependencies: &ValidatedServiceDependencies,
) -> Result<ValidatedCapabilityRequests, CapabilityRequestValidationError> {
    let declarations = CapabilityRequestDeclarations::try_from_slice(&case.requests).unwrap();
    validate_capability_requests(dependencies, declarations)
}

fn valid_case(seed: usize) -> DeterminismCase {
    let service_id = service(seed);
    DeterminismCase {
        required_services: vec![service_id],
        requests: vec![
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )),
            CapabilityRequest::Network(NetworkCapabilityRequest::new(
                NetworkScope::Loopback,
                NetworkProtocol::Tcp,
                NetworkOperation::Connect,
            )),
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Display,
                DeviceAccess::Shared,
            )),
            CapabilityRequest::Service(ServiceCapabilityRequest::new(
                service_id,
                ServiceOperation::Invoke,
            )),
            CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Gpu,
                ComputeAccess::Shared,
            )),
        ],
    }
}

fn maximum_valid_case(seed: usize) -> DeterminismCase {
    let service_id = service(seed);
    let mut requests = vec![
        CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentData,
            FilesystemAccess::ReadOnly,
        )),
        CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentCache,
            FilesystemAccess::ReadWrite,
        )),
        CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::Temporary,
            FilesystemAccess::ReadOnly,
        )),
        CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::SharedData,
            FilesystemAccess::ReadWrite,
        )),
    ];
    for scope in [
        NetworkScope::Loopback,
        NetworkScope::LocalNetwork,
        NetworkScope::Internet,
    ] {
        for protocol in [NetworkProtocol::Tcp, NetworkProtocol::Udp] {
            for operation in [NetworkOperation::Connect, NetworkOperation::Listen] {
                requests.push(CapabilityRequest::Network(NetworkCapabilityRequest::new(
                    scope, protocol, operation,
                )));
            }
        }
    }
    for class in [
        DeviceClass::Display,
        DeviceClass::HumanInput,
        DeviceClass::AudioInput,
        DeviceClass::AudioOutput,
        DeviceClass::Camera,
        DeviceClass::RemovableStorage,
    ] {
        requests.push(CapabilityRequest::Device(DeviceCapabilityRequest::new(
            class,
            DeviceAccess::Shared,
        )));
    }
    let service_ids = [
        service_id,
        service(seed + 100_000),
        service(seed + 200_000),
        service(seed + 300_000),
        service(seed + 400_000),
        service(seed + 500_000),
        service(seed + 600_000),
    ];
    for &name in &service_ids {
        requests.push(CapabilityRequest::Service(ServiceCapabilityRequest::new(
            name,
            ServiceOperation::Invoke,
        )));
    }
    for class in [
        AcceleratorClass::Gpu,
        AcceleratorClass::Npu,
        AcceleratorClass::Dsp,
    ] {
        requests.push(CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            class,
            ComputeAccess::Shared,
        )));
    }
    assert_eq!(requests.len(), 32);
    DeterminismCase {
        required_services: service_ids.to_vec(),
        requests,
    }
}

fn case(seed: usize) -> DeterminismCase {
    if seed % 31 == 0 {
        return maximum_valid_case(seed);
    }
    match seed % 7 {
        0 => valid_case(seed),
        1 => {
            let duplicate = CapabilityRequest::Network(NetworkCapabilityRequest::new(
                NetworkScope::Loopback,
                NetworkProtocol::Tcp,
                NetworkOperation::Connect,
            ));
            let service_id = service(seed);
            DeterminismCase {
                required_services: vec![service_id],
                requests: vec![
                    duplicate,
                    CapabilityRequest::Service(ServiceCapabilityRequest::new(
                        service_id,
                        ServiceOperation::Invoke,
                    )),
                    duplicate,
                ],
            }
        }
        2 => DeterminismCase {
            required_services: vec![],
            requests: vec![
                CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                    FilesystemScope::ComponentData,
                    FilesystemAccess::ReadOnly,
                )),
                CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                    FilesystemScope::ComponentData,
                    FilesystemAccess::ReadWrite,
                )),
            ],
        },
        3 => DeterminismCase {
            required_services: vec![],
            requests: vec![
                CapabilityRequest::Device(DeviceCapabilityRequest::new(
                    DeviceClass::Display,
                    DeviceAccess::Shared,
                )),
                CapabilityRequest::Device(DeviceCapabilityRequest::new(
                    DeviceClass::Display,
                    DeviceAccess::Exclusive,
                )),
            ],
        },
        4 => DeterminismCase {
            required_services: vec![],
            requests: vec![
                CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                    AcceleratorClass::Gpu,
                    ComputeAccess::Shared,
                )),
                CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                    AcceleratorClass::Gpu,
                    ComputeAccess::Exclusive,
                )),
            ],
        },
        5 => {
            let missing = service(seed);
            DeterminismCase {
                required_services: vec![],
                requests: vec![
                    CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                        FilesystemScope::Temporary,
                        FilesystemAccess::ReadOnly,
                    )),
                    CapabilityRequest::Service(ServiceCapabilityRequest::new(
                        missing,
                        ServiceOperation::Subscribe,
                    )),
                ],
            }
        }
        _ => {
            let duplicate = CapabilityRequest::Network(NetworkCapabilityRequest::new(
                NetworkScope::Internet,
                NetworkProtocol::Udp,
                NetworkOperation::Listen,
            ));
            DeterminismCase {
                required_services: vec![],
                requests: vec![
                    duplicate,
                    CapabilityRequest::Device(DeviceCapabilityRequest::new(
                        DeviceClass::Camera,
                        DeviceAccess::Shared,
                    )),
                    CapabilityRequest::Device(DeviceCapabilityRequest::new(
                        DeviceClass::Camera,
                        DeviceAccess::Exclusive,
                    )),
                    duplicate,
                ],
            }
        }
    }
}

#[test]
fn determinism_and_panic_freedom_25000_bounded_cases() {
    let mut panics = 0usize;
    let mut nondeterminism = 0usize;
    for iteration in 0..CASES {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let case = case(iteration);
            let dependencies = dependencies(&case.required_services);
            let first = validate_case(&case, &dependencies);
            let second = validate_case(&case, &dependencies);
            if first != second {
                nondeterminism += 1;
                eprintln!(
                    "seed={iteration} iteration={iteration} dependencies={:?} declarations={:?} expected={first:?} observed={second:?}",
                    case.required_services, case.requests
                );
            }
            assert_eq!(first, second);
            assert!(case.requests.len() <= 32);
        }));
        if result.is_err() {
            panics += 1;
            eprintln!("seed={iteration} iteration={iteration} determinism campaign panicked");
        }
    }
    assert_eq!(panics, 0);
    assert_eq!(nondeterminism, 0);
    println!("determinism cases={CASES} panics={panics} nondeterminism={nondeterminism}");
}
