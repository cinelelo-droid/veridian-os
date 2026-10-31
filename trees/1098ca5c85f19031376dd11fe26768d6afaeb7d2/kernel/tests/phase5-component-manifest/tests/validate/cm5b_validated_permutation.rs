//! CM-5B-R1 validation campaign: 10 000 distinct semantic sets, four orders.

use crate::component_manifest_types::{
    AcceleratorClass, Architecture, CapabilityRequest, CapabilityRequestDeclarations, ComponentId,
    ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId, DeviceAccess,
    DeviceCapabilityRequest, DeviceClass, ExecutionBackend, FilesystemAccess,
    FilesystemCapabilityRequest, FilesystemScope, ManifestVersion, NativeSymbol,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceCapabilityRequest,
    ServiceDependencyDeclarations, ServiceId, ServiceOperation, SourceEntrypoint, SourceManifestV3,
    SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;
use std::collections::BTreeSet;

fn fixed_pool() -> Vec<CapabilityRequest> {
    let mut out = Vec::new();
    for scope in [
        FilesystemScope::ComponentData,
        FilesystemScope::ComponentCache,
        FilesystemScope::Temporary,
        FilesystemScope::SharedData,
    ] {
        out.push(CapabilityRequest::Filesystem(
            FilesystemCapabilityRequest::new(scope, FilesystemAccess::ReadOnly),
        ));
    }
    for scope in [
        crate::component_manifest_types::NetworkScope::Loopback,
        crate::component_manifest_types::NetworkScope::LocalNetwork,
        crate::component_manifest_types::NetworkScope::Internet,
    ] {
        for protocol in [
            crate::component_manifest_types::NetworkProtocol::Tcp,
            crate::component_manifest_types::NetworkProtocol::Udp,
        ] {
            for operation in [
                crate::component_manifest_types::NetworkOperation::Connect,
                crate::component_manifest_types::NetworkOperation::Listen,
            ] {
                out.push(CapabilityRequest::Network(
                    crate::component_manifest_types::NetworkCapabilityRequest::new(
                        scope, protocol, operation,
                    ),
                ));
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
        out.push(CapabilityRequest::Device(DeviceCapabilityRequest::new(
            class,
            DeviceAccess::Shared,
        )));
    }
    for class in [
        AcceleratorClass::Gpu,
        AcceleratorClass::Npu,
        AcceleratorClass::Dsp,
    ] {
        out.push(CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            class,
            ComputeAccess::Shared,
        )));
    }
    assert_eq!(out.len(), 25);
    out
}

fn requests(case: usize, length: usize) -> Vec<CapabilityRequest> {
    let pool = fixed_pool();
    let mut out = Vec::with_capacity(length);
    for position in 0..length {
        if position < pool.len() {
            out.push(pool[(position + case * 7) % pool.len()]);
        } else {
            let id = ServiceId::new(&format!(
                "org.example.permutation.case{case}.service{position}"
            ))
            .unwrap();
            out.push(CapabilityRequest::Service(ServiceCapabilityRequest::new(
                id,
                if position % 2 == 0 {
                    ServiceOperation::Invoke
                } else {
                    ServiceOperation::Subscribe
                },
            )));
        }
    }
    out
}

fn source(case: usize, requests: &[CapabilityRequest]) -> SourceManifestV3 {
    let required = requests
        .iter()
        .filter_map(|request| {
            request
                .as_service()
                .map(|service| DependencyId::from_service(service.service_id()))
        })
        .collect::<Vec<_>>();
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(&format!("org.example.permutation.case{case}")).unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, case as u32).unwrap(),
        architecture: match case % 3 {
            0 => Architecture::X86_64,
            1 => Architecture::Aarch64,
            _ => Architecture::ArchitectureIndependent,
        },
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: crate::component_manifest_types::OptionalLimit::Unspecified,
        cpu_limit: crate::component_manifest_types::OptionalLimit::Unspecified,
        storage_limit: crate::component_manifest_types::OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(requests).unwrap(),
    })
    .unwrap()
}

fn orders(requests: &[CapabilityRequest], case: usize) -> [Vec<CapabilityRequest>; 4] {
    let mut reverse = requests.to_vec();
    reverse.reverse();
    let mut rotation = requests.to_vec();
    if !rotation.is_empty() {
        let offset = case % rotation.len();
        rotation.rotate_left(offset);
    }
    let mut shuffle = requests.to_vec();
    for index in 0..shuffle.len() {
        let target = (case.wrapping_mul(31) + index.wrapping_mul(17)) % shuffle.len();
        shuffle.swap(index, target);
    }
    [requests.to_vec(), reverse, rotation, shuffle]
}

#[test]
fn validated_v3_four_orders_have_40_000_executions_and_unique_sets() {
    let lengths = [0usize, 1, 5, 16, 31, 32];
    let mut semantic_sets = BTreeSet::new();
    let mut executions = 0usize;
    let mut length_counts = [0usize; 6];
    for case in 0..10_000usize {
        let length_index = case % lengths.len();
        let length = lengths[length_index];
        let original = requests(case, length);
        let manifest = source(case, &original);
        assert!(
            semantic_sets.insert(format!("{manifest:?}")),
            "duplicate semantic set at case {case}"
        );
        for (order_index, ordered) in orders(&original, case).into_iter().enumerate() {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                validate_manifest_v3(&source(case, &ordered))
            }))
            .unwrap_or_else(|_| panic!("validation panic case={case} order={order_index}"));
            let validated = result.unwrap_or_else(|error| {
                panic!("valid case={case} order={order_index} rejected: {error:?}")
            });
            if order_index == 0 {
                // The same semantic set is used as the reference for the three
                // other source orders below.
                assert_eq!(validated, validate_manifest_v3(&manifest).unwrap());
            } else {
                assert_eq!(
                    validated,
                    validate_manifest_v3(&manifest).unwrap(),
                    "order changed validated meaning case={case} order={order_index}"
                );
            }
            executions += 1;
        }
        length_counts[length_index] += 1;
    }
    assert_eq!(semantic_sets.len(), 10_000);
    assert_eq!(executions, 40_000);
    for (index, count) in length_counts.iter().enumerate() {
        assert!(*count > 0, "length class {} not exercised", lengths[index]);
    }
    println!("validated_permutations: unique_semantic_sets=10000 validation_executions=40000 length_counts={length_counts:?} mismatches=0 panics=0");
}
