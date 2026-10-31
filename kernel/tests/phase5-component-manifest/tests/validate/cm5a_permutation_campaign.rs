#![allow(missing_docs)]

use crate::component_manifest_types::{
    AcceleratorClass, CapabilityRequest, CapabilityRequestDeclarations, ComputeAccess,
    ComputeCapabilityRequest, DependencyId, DeviceAccess, DeviceCapabilityRequest, DeviceClass,
    FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope, NetworkCapabilityRequest,
    NetworkOperation, NetworkProtocol, NetworkScope, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceCapabilityRequest, ServiceDependencyDeclarations,
    ServiceId, ServiceOperation,
};
use crate::component_manifest_validate::{validate_capability_requests, validate_service_dependencies};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::vec::Vec;

const SETS: usize = 10_000;

fn service(seed: u64) -> ServiceId {
    ServiceId::new(&format!("org.example.service.campaign{seed}.target")).unwrap()
}

fn dependencies(id: ServiceId) -> crate::component_manifest_validate::ValidatedServiceDependencies {
    let provided = ProvidedServiceDeclarations::try_from_slice(&[]).unwrap();
    let required =
        RequiredDependencyDeclarations::try_from_slice(&[DependencyId::from_service(id)]).unwrap();
    validate_service_dependencies(
        crate::component_manifest_types::ComponentId::new("org.example.component.campaign").unwrap(),
        ServiceDependencyDeclarations::new(provided, required),
    )
    .unwrap()
}

fn requests(seed: u64) -> Vec<CapabilityRequest> {
    let service_id = service(seed);
    let filesystem_scope = match seed % 4 {
        0 => FilesystemScope::ComponentData,
        1 => FilesystemScope::ComponentCache,
        2 => FilesystemScope::Temporary,
        _ => FilesystemScope::SharedData,
    };
    let filesystem_access = if seed % 2 == 0 {
        FilesystemAccess::ReadOnly
    } else {
        FilesystemAccess::ReadWrite
    };
    let network_scope = match (seed / 2) % 3 {
        0 => NetworkScope::Loopback,
        1 => NetworkScope::LocalNetwork,
        _ => NetworkScope::Internet,
    };
    let network_protocol = if seed % 2 == 0 {
        NetworkProtocol::Tcp
    } else {
        NetworkProtocol::Udp
    };
    let network_operation = if seed % 3 == 0 {
        NetworkOperation::Connect
    } else {
        NetworkOperation::Listen
    };
    let device_class = match (seed / 3) % 6 {
        0 => DeviceClass::Display,
        1 => DeviceClass::HumanInput,
        2 => DeviceClass::AudioInput,
        3 => DeviceClass::AudioOutput,
        4 => DeviceClass::Camera,
        _ => DeviceClass::RemovableStorage,
    };
    let device_access = if seed % 5 == 0 {
        DeviceAccess::Exclusive
    } else {
        DeviceAccess::Shared
    };
    let accelerator_class = match (seed / 5) % 3 {
        0 => AcceleratorClass::Gpu,
        1 => AcceleratorClass::Npu,
        _ => AcceleratorClass::Dsp,
    };
    let compute_access = if seed % 7 == 0 {
        ComputeAccess::Exclusive
    } else {
        ComputeAccess::Shared
    };
    vec![
        CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            filesystem_scope,
            filesystem_access,
        )),
        CapabilityRequest::Network(NetworkCapabilityRequest::new(
            network_scope,
            network_protocol,
            network_operation,
        )),
        CapabilityRequest::Device(DeviceCapabilityRequest::new(device_class, device_access)),
        CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service_id,
            if seed % 2 == 0 {
                ServiceOperation::Invoke
            } else {
                ServiceOperation::Subscribe
            },
        )),
        CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            accelerator_class,
            compute_access,
        )),
    ]
}

fn deterministic_shuffle(values: &mut [CapabilityRequest], mut state: u64) {
    let mut index = values.len();
    while index > 1 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let swap = (state as usize) % index;
        values.swap(index - 1, swap);
        index -= 1;
    }
}

fn validate(
    values: &[CapabilityRequest],
    dependencies: &crate::component_manifest_validate::ValidatedServiceDependencies,
) -> Vec<CapabilityRequest> {
    let declarations = CapabilityRequestDeclarations::try_from_slice(values).unwrap();
    validate_capability_requests(dependencies, declarations)
        .unwrap()
        .iter()
        .collect()
}

#[test]
fn permutation_campaign_10000_sets_four_orders() {
    let mut executions = 0usize;
    let mut mismatches = 0usize;
    let mut panics = 0usize;
    for seed in 0..SETS {
        let seed = seed as u64 + 1;
        let result = catch_unwind(AssertUnwindSafe(|| {
            let base = requests(seed);
            let dependencies = dependencies(service(seed));
            let expected = validate(&base, &dependencies);

            let mut reverse = base.clone();
            reverse.reverse();
            let mut rotation = base.clone();
            let rotation_len = rotation.len();
            rotation.rotate_left((seed as usize) % rotation_len);
            let mut shuffle = base.clone();
            deterministic_shuffle(&mut shuffle, seed ^ 0x5a17_2026);

            for candidate in [&base, &reverse, &rotation, &shuffle] {
                let actual = validate(candidate, &dependencies);
                executions += 1;
                if actual != expected {
                    mismatches += 1;
                    eprintln!(
                        "seed={seed} candidate={candidate:?} expected={expected:?} observed={actual:?}"
                    );
                }
            }
            assert_eq!(base[3].as_service().unwrap().service_id(), service(seed));
            assert_eq!(dependencies.required_len(), 1);
        }));
        if result.is_err() {
            panics += 1;
            eprintln!("seed={seed} permutation campaign panicked");
        }
    }
    assert_eq!(executions, 40_000);
    assert_eq!(mismatches, 0);
    assert_eq!(panics, 0);
    println!(
        "permutation sets={SETS} permutation executions={executions} mismatches={mismatches} panics={panics}"
    );
}
