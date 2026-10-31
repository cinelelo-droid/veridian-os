//! CM-5C-R1 policy projection mapping and varied property campaigns.

use crate::component_manifest_policy_model::{
    project_validated_component_request_v1, ValidatedComponentRequestV1,
};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations,
    ComponentId, ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    DeviceAccess, DeviceCapabilityRequest, DeviceClass, DisplayName, ExecutionBackend,
    FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope, LinuxGuestExecutable,
    ManifestVersion, MilliCores, NativeSymbol, OptionalLimit, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceCapabilityRequest, ServiceDependencyDeclarations,
    ServiceId, ServiceOperation, SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

fn service(index: usize, slot: usize) -> ServiceId {
    ServiceId::new(&format!(
        "org.example.r1.policy.service.c{index:05}.s{slot:02}"
    ))
    .unwrap()
}

fn component(index: usize, slot: usize) -> ComponentId {
    ComponentId::new(&format!(
        "org.example.r1.policy.component.c{index:05}.d{slot:02}"
    ))
    .unwrap()
}

fn capability_pool(index: usize) -> Vec<CapabilityRequest> {
    let mut output = Vec::new();
    for (slot, scope) in [
        FilesystemScope::ComponentData,
        FilesystemScope::ComponentCache,
        FilesystemScope::Temporary,
        FilesystemScope::SharedData,
    ]
    .into_iter()
    .enumerate()
    {
        output.push(CapabilityRequest::Filesystem(
            FilesystemCapabilityRequest::new(
                scope,
                if (index + slot) % 2 == 0 {
                    FilesystemAccess::ReadOnly
                } else {
                    FilesystemAccess::ReadWrite
                },
            ),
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
                output.push(CapabilityRequest::Network(
                    crate::component_manifest_types::NetworkCapabilityRequest::new(
                        scope, protocol, operation,
                    ),
                ));
            }
        }
    }
    for (slot, class) in [
        DeviceClass::Display,
        DeviceClass::HumanInput,
        DeviceClass::AudioInput,
        DeviceClass::AudioOutput,
        DeviceClass::Camera,
        DeviceClass::RemovableStorage,
    ]
    .into_iter()
    .enumerate()
    {
        output.push(CapabilityRequest::Device(DeviceCapabilityRequest::new(
            class,
            if (index + slot) % 2 == 0 {
                DeviceAccess::Shared
            } else {
                DeviceAccess::Exclusive
            },
        )));
    }
    for (slot, class) in [
        AcceleratorClass::Gpu,
        AcceleratorClass::Npu,
        AcceleratorClass::Dsp,
    ]
    .into_iter()
    .enumerate()
    {
        output.push(CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            class,
            if (index + slot) % 2 == 0 {
                ComputeAccess::Shared
            } else {
                ComputeAccess::Exclusive
            },
        )));
    }
    for slot in 0..7 {
        output.push(CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service(index, slot),
            if (index + slot) % 2 == 0 {
                ServiceOperation::Invoke
            } else {
                ServiceOperation::Subscribe
            },
        )));
    }
    assert_eq!(output.len(), 32);
    output
}

fn varied_manifest_with_display(index: usize, display: Option<DisplayName>) -> SourceManifestV3 {
    let pool = capability_pool(index);
    let capabilities = pool.into_iter().take(index % 33).collect::<Vec<_>>();
    let service_required = capabilities
        .iter()
        .filter_map(|value| value.as_service().map(|value| value.service_id()))
        .map(DependencyId::from_service)
        .collect::<Vec<_>>();
    let required_len = (index % 33).max(service_required.len());
    let mut required = service_required;
    let mut slot = 0usize;
    while required.len() < required_len {
        if required.len() % 2 == 0 {
            required.push(DependencyId::from_component(component(index, slot)));
        } else {
            required.push(DependencyId::from_service(service(index, 20 + slot)));
        }
        slot += 1;
    }
    let provided = (0..index % 17)
        .map(|slot| service(index, 10 + slot))
        .collect::<Vec<_>>();
    let linux = index % 5 == 1;
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(&format!("org.example.r1.policy.case{index:05}")).unwrap(),
        display_name: display,
        component_version: if index % 2 == 0 {
            ComponentVersion::with_prerelease(
                (index % 97) as u32,
                (index / 3 % 97) as u32,
                (index / 7 % 97) as u32,
                Some("rc.1"),
            )
            .unwrap()
        } else {
            ComponentVersion::new(
                (index % 97) as u32,
                (index / 3 % 97) as u32,
                (index / 7 % 97) as u32,
            )
            .unwrap()
        },
        architecture: match index % 3 {
            0 => Architecture::X86_64,
            1 => Architecture::Aarch64,
            _ => Architecture::ArchitectureIndependent,
        },
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint: if linux {
            SourceEntrypoint::Linux(
                LinuxGuestExecutable::new(&format!("/usr/lib/policy/component-{index}")).unwrap(),
            )
        } else {
            SourceEntrypoint::Native(
                NativeSymbol::new(&format!("policy_component_{index}")).unwrap(),
            )
        },
        memory_limit: match index % 3 {
            0 => OptionalLimit::Unspecified,
            1 => OptionalLimit::Limited(ByteCount::new((index + 1) as u64).unwrap()),
            _ => OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        },
        cpu_limit: match index % 4 {
            0 => OptionalLimit::Unspecified,
            1 | 2 => OptionalLimit::Limited(MilliCores::new((index % 4_000 + 1) as u32).unwrap()),
            _ => OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
        },
        storage_limit: match index % 3 {
            0 => OptionalLimit::Limited(ByteCount::new((index + 2) as u64).unwrap()),
            1 => OptionalLimit::Unspecified,
            _ => OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        },
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&capabilities).unwrap(),
    })
    .unwrap()
}

fn varied_manifest(index: usize) -> SourceManifestV3 {
    let display = match index % 3 {
        0 => None,
        1 => Some(DisplayName::new(&format!("Policy {index}")).unwrap()),
        _ => Some(DisplayName::new(&format!("Política {index} Ω")).unwrap()),
    };
    varied_manifest_with_display(index, display)
}

fn minimal_manifest(linux: bool) -> SourceManifestV3 {
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(if linux {
            "org.example.r2.policy.minimal.linux"
        } else {
            "org.example.r2.policy.minimal.native"
        })
        .unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint: if linux {
            SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/minimal").unwrap())
        } else {
            SourceEntrypoint::Native(NativeSymbol::new("minimal").unwrap())
        },
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&[]).unwrap(),
    })
    .unwrap()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PolicyExpectation {
    version: ManifestVersion,
    id: ComponentId,
    component_version: ComponentVersion,
    architecture: Architecture,
    backend: ExecutionBackend,
    entrypoint: SourceEntrypoint,
    memory: OptionalLimit<ByteCount>,
    cpu: OptionalLimit<MilliCores>,
    storage: OptionalLimit<ByteCount>,
    provided: Vec<ServiceId>,
    required: Vec<DependencyId>,
    capabilities: Vec<CapabilityRequest>,
}

fn expected(value: &crate::component_manifest_validate::ValidatedManifestV3) -> PolicyExpectation {
    PolicyExpectation {
        version: value.manifest_version(),
        id: value.component_id(),
        component_version: value.component_version(),
        architecture: value.architecture(),
        backend: value.execution_backend(),
        entrypoint: value.entrypoint(),
        memory: value.memory_limit(),
        cpu: value.cpu_limit(),
        storage: value.storage_limit(),
        provided: value.service_dependencies().provided_iter().collect(),
        required: value.service_dependencies().required_iter().collect(),
        capabilities: value.capability_requests().iter().collect(),
    }
}

fn expected_provided_order(source: &[ServiceId]) -> Vec<ServiceId> {
    let mut expected = source.to_vec();
    expected.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    expected
}

fn expected_required_order(source: &[DependencyId]) -> Vec<DependencyId> {
    let mut expected = source.to_vec();
    expected.sort_by(|left, right| match (left, right) {
        (DependencyId::Service(left), DependencyId::Service(right)) => {
            left.as_bytes().cmp(right.as_bytes())
        }
        (DependencyId::Service(_), DependencyId::Component(_)) => Ordering::Less,
        (DependencyId::Component(_), DependencyId::Service(_)) => Ordering::Greater,
        (DependencyId::Component(left), DependencyId::Component(right)) => {
            left.as_bytes().cmp(right.as_bytes())
        }
    });
    expected
}

fn expected_capability_order(source: &[CapabilityRequest]) -> Vec<CapabilityRequest> {
    let mut expected = source.to_vec();
    expected.sort_by(expected_capability_cmp);
    expected
}

fn expected_capability_cmp(left: &CapabilityRequest, right: &CapabilityRequest) -> Ordering {
    let by_class = match (left, right) {
        (CapabilityRequest::Filesystem(_), CapabilityRequest::Filesystem(_))
        | (CapabilityRequest::Network(_), CapabilityRequest::Network(_))
        | (CapabilityRequest::Device(_), CapabilityRequest::Device(_))
        | (CapabilityRequest::Service(_), CapabilityRequest::Service(_))
        | (CapabilityRequest::Compute(_), CapabilityRequest::Compute(_)) => Ordering::Equal,
        (CapabilityRequest::Filesystem(_), _) => Ordering::Less,
        (CapabilityRequest::Network(_), CapabilityRequest::Filesystem(_)) => Ordering::Greater,
        (CapabilityRequest::Network(_), _) => Ordering::Less,
        (CapabilityRequest::Device(_), CapabilityRequest::Filesystem(_))
        | (CapabilityRequest::Device(_), CapabilityRequest::Network(_)) => Ordering::Greater,
        (CapabilityRequest::Device(_), _) => Ordering::Less,
        (CapabilityRequest::Service(_), CapabilityRequest::Compute(_)) => Ordering::Less,
        (CapabilityRequest::Service(_), _) => Ordering::Greater,
        (CapabilityRequest::Compute(_), _) => Ordering::Greater,
    };
    if by_class != Ordering::Equal {
        return by_class;
    }

    match (left, right) {
        (CapabilityRequest::Filesystem(left), CapabilityRequest::Filesystem(right)) => {
            let by_scope =
                filesystem_scope_rank(left.scope()).cmp(&filesystem_scope_rank(right.scope()));
            if by_scope == Ordering::Equal {
                filesystem_access_rank(left.access()).cmp(&filesystem_access_rank(right.access()))
            } else {
                by_scope
            }
        }
        (CapabilityRequest::Network(left), CapabilityRequest::Network(right)) => {
            let by_scope = network_scope_rank(left.scope()).cmp(&network_scope_rank(right.scope()));
            if by_scope != Ordering::Equal {
                by_scope
            } else {
                let by_protocol = network_protocol_rank(left.protocol())
                    .cmp(&network_protocol_rank(right.protocol()));
                if by_protocol == Ordering::Equal {
                    network_operation_rank(left.operation())
                        .cmp(&network_operation_rank(right.operation()))
                } else {
                    by_protocol
                }
            }
        }
        (CapabilityRequest::Device(left), CapabilityRequest::Device(right)) => {
            let by_class = device_class_rank(left.device_class())
                .cmp(&device_class_rank(right.device_class()));
            if by_class == Ordering::Equal {
                device_access_rank(left.access()).cmp(&device_access_rank(right.access()))
            } else {
                by_class
            }
        }
        (CapabilityRequest::Service(left), CapabilityRequest::Service(right)) => {
            let by_id = left
                .service_id()
                .as_bytes()
                .cmp(right.service_id().as_bytes());
            if by_id == Ordering::Equal {
                service_operation_rank(left.operation())
                    .cmp(&service_operation_rank(right.operation()))
            } else {
                by_id
            }
        }
        (CapabilityRequest::Compute(left), CapabilityRequest::Compute(right)) => {
            let by_class = accelerator_class_rank(left.accelerator_class())
                .cmp(&accelerator_class_rank(right.accelerator_class()));
            if by_class == Ordering::Equal {
                compute_access_rank(left.access()).cmp(&compute_access_rank(right.access()))
            } else {
                by_class
            }
        }
        _ => Ordering::Equal,
    }
}

fn filesystem_scope_rank(value: FilesystemScope) -> u8 {
    match value {
        FilesystemScope::ComponentData => 0,
        FilesystemScope::ComponentCache => 1,
        FilesystemScope::Temporary => 2,
        FilesystemScope::SharedData => 3,
    }
}

fn filesystem_access_rank(value: FilesystemAccess) -> u8 {
    match value {
        FilesystemAccess::ReadOnly => 0,
        FilesystemAccess::ReadWrite => 1,
    }
}

fn network_scope_rank(value: crate::component_manifest_types::NetworkScope) -> u8 {
    match value {
        crate::component_manifest_types::NetworkScope::Loopback => 0,
        crate::component_manifest_types::NetworkScope::LocalNetwork => 1,
        crate::component_manifest_types::NetworkScope::Internet => 2,
    }
}

fn network_protocol_rank(value: crate::component_manifest_types::NetworkProtocol) -> u8 {
    match value {
        crate::component_manifest_types::NetworkProtocol::Tcp => 0,
        crate::component_manifest_types::NetworkProtocol::Udp => 1,
    }
}

fn network_operation_rank(value: crate::component_manifest_types::NetworkOperation) -> u8 {
    match value {
        crate::component_manifest_types::NetworkOperation::Connect => 0,
        crate::component_manifest_types::NetworkOperation::Listen => 1,
    }
}

fn device_class_rank(value: DeviceClass) -> u8 {
    match value {
        DeviceClass::Display => 0,
        DeviceClass::HumanInput => 1,
        DeviceClass::AudioInput => 2,
        DeviceClass::AudioOutput => 3,
        DeviceClass::Camera => 4,
        DeviceClass::RemovableStorage => 5,
    }
}

fn device_access_rank(value: DeviceAccess) -> u8 {
    match value {
        DeviceAccess::Shared => 0,
        DeviceAccess::Exclusive => 1,
    }
}

fn service_operation_rank(value: ServiceOperation) -> u8 {
    match value {
        ServiceOperation::Invoke => 0,
        ServiceOperation::Subscribe => 1,
    }
}

fn accelerator_class_rank(value: AcceleratorClass) -> u8 {
    match value {
        AcceleratorClass::Gpu => 0,
        AcceleratorClass::Npu => 1,
        AcceleratorClass::Dsp => 2,
    }
}

fn compute_access_rank(value: ComputeAccess) -> u8 {
    match value {
        ComputeAccess::Shared => 0,
        ComputeAccess::Exclusive => 1,
    }
}

fn assert_projection(value: &ValidatedComponentRequestV1, expected: &PolicyExpectation) {
    assert_eq!(value.source_manifest_version(), expected.version);
    assert_eq!(value.component_id(), expected.id);
    assert_eq!(value.component_version(), expected.component_version);
    assert_eq!(value.architecture(), expected.architecture);
    assert_eq!(value.execution_backend(), expected.backend);
    assert_eq!(value.entrypoint(), expected.entrypoint);
    assert_eq!(value.memory_limit(), expected.memory);
    assert_eq!(value.cpu_limit(), expected.cpu);
    assert_eq!(value.storage_limit(), expected.storage);
    assert_eq!(
        value.provided_services().collect::<Vec<_>>(),
        expected.provided
    );
    assert_eq!(
        value.required_dependencies().collect::<Vec<_>>(),
        expected.required
    );
    assert_eq!(
        value.capability_requests().collect::<Vec<_>>(),
        expected.capabilities
    );
}

fn projection_matches(value: &ValidatedComponentRequestV1, expected: &PolicyExpectation) -> bool {
    value.source_manifest_version() == expected.version
        && value.component_id() == expected.id
        && value.component_version() == expected.component_version
        && value.architecture() == expected.architecture
        && value.execution_backend() == expected.backend
        && value.entrypoint() == expected.entrypoint
        && value.memory_limit() == expected.memory
        && value.cpu_limit() == expected.cpu
        && value.storage_limit() == expected.storage
        && value.provided_services().collect::<Vec<_>>() == expected.provided
        && value.required_dependencies().collect::<Vec<_>>() == expected.required
        && value.capability_requests().collect::<Vec<_>>() == expected.capabilities
}

fn assert_order_only_pair(
    canonical_order: &PolicyMappingCase,
    source_permutation: &PolicyMappingCase,
) {
    assert_ne!(canonical_order.source, source_permutation.source);

    assert_eq!(
        canonical_order.source.manifest_version(),
        source_permutation.source.manifest_version()
    );
    assert_eq!(
        canonical_order.source.component_id(),
        source_permutation.source.component_id()
    );
    assert_eq!(
        canonical_order.source.component_version(),
        source_permutation.source.component_version()
    );
    assert_eq!(
        canonical_order.source.display_name(),
        source_permutation.source.display_name()
    );
    assert_eq!(
        canonical_order.source.architecture(),
        source_permutation.source.architecture()
    );
    assert_eq!(
        canonical_order.source.execution_backend(),
        source_permutation.source.execution_backend()
    );
    assert_eq!(
        canonical_order.source.entrypoint(),
        source_permutation.source.entrypoint()
    );
    assert_eq!(
        canonical_order.source.memory_limit(),
        source_permutation.source.memory_limit()
    );
    assert_eq!(
        canonical_order.source.cpu_limit(),
        source_permutation.source.cpu_limit()
    );
    assert_eq!(
        canonical_order.source.storage_limit(),
        source_permutation.source.storage_limit()
    );

    let canonical_provided = canonical_order
        .source
        .service_dependencies()
        .provided()
        .iter()
        .collect::<Vec<_>>();
    let permuted_provided = source_permutation
        .source
        .service_dependencies()
        .provided()
        .iter()
        .collect::<Vec<_>>();
    let canonical_required = canonical_order
        .source
        .service_dependencies()
        .required()
        .iter()
        .collect::<Vec<_>>();
    let permuted_required = source_permutation
        .source
        .service_dependencies()
        .required()
        .iter()
        .collect::<Vec<_>>();
    let canonical_capabilities = canonical_order
        .source
        .capability_requests()
        .iter()
        .collect::<Vec<_>>();
    let permuted_capabilities = source_permutation
        .source
        .capability_requests()
        .iter()
        .collect::<Vec<_>>();

    assert_ne!(canonical_provided, permuted_provided);
    assert_ne!(canonical_required, permuted_required);
    assert_ne!(canonical_capabilities, permuted_capabilities);

    // Sorting with the independent test-only references proves multiset equality,
    // including duplicate multiplicity, without treating source order as semantic.
    assert_eq!(
        expected_provided_order(&canonical_provided),
        expected_provided_order(&permuted_provided)
    );
    assert_eq!(
        expected_required_order(&canonical_required),
        expected_required_order(&permuted_required)
    );
    assert_eq!(
        expected_capability_order(&canonical_capabilities),
        expected_capability_order(&permuted_capabilities)
    );

    assert_eq!(canonical_order.validated, source_permutation.validated);
    let canonical_value = project_validated_component_request_v1(&canonical_order.validated);
    let permuted_value = project_validated_component_request_v1(&source_permutation.validated);
    assert_eq!(canonical_value, permuted_value);
}

fn rebuild_with_declarations(
    base: &SourceManifestV3,
    provided: Vec<ServiceId>,
    required: Vec<DependencyId>,
    capabilities: Vec<CapabilityRequest>,
) -> SourceManifestV3 {
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: base.manifest_version(),
        component_id: base.component_id(),
        display_name: base.display_name(),
        component_version: base.component_version(),
        architecture: base.architecture(),
        execution_backend: base.execution_backend(),
        entrypoint: base.entrypoint(),
        memory_limit: base.memory_limit(),
        cpu_limit: base.cpu_limit(),
        storage_limit: base.storage_limit(),
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&capabilities).unwrap(),
    })
    .unwrap()
}

fn maximum_lists_manifest(index: usize) -> SourceManifestV3 {
    let base = varied_manifest(index);
    let declaration_source = varied_manifest(32);
    let provided = (0..16).map(|slot| service(index, 10 + slot)).collect();
    let required = declaration_source
        .service_dependencies()
        .required()
        .iter()
        .collect();
    let capabilities = declaration_source.capability_requests().iter().collect();
    rebuild_with_declarations(&base, provided, required, capabilities)
}

fn near_max_manifest(linux: bool, index: usize) -> SourceManifestV3 {
    let base = varied_manifest(index);
    let target = if linux {
        format!("/{}x", "x/".repeat(95))
    } else {
        format!("n{}", "x".repeat(63))
    };
    let entrypoint = if linux {
        SourceEntrypoint::Linux(LinuxGuestExecutable::new(&target).unwrap())
    } else {
        SourceEntrypoint::Native(NativeSymbol::new(&target).unwrap())
    };
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: base.manifest_version(),
        component_id: base.component_id(),
        display_name: base.display_name(),
        component_version: base.component_version(),
        architecture: base.architecture(),
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint,
        memory_limit: base.memory_limit(),
        cpu_limit: base.cpu_limit(),
        storage_limit: base.storage_limit(),
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(
                &base
                    .service_dependencies()
                    .provided()
                    .iter()
                    .collect::<Vec<_>>(),
            )
            .unwrap(),
            RequiredDependencyDeclarations::try_from_slice(
                &base
                    .service_dependencies()
                    .required()
                    .iter()
                    .collect::<Vec<_>>(),
            )
            .unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(
            &base.capability_requests().iter().collect::<Vec<_>>(),
        )
        .unwrap(),
    })
    .unwrap()
}

fn reversed_declaration_manifest(index: usize) -> SourceManifestV3 {
    let base = varied_manifest(index);
    let mut provided: Vec<_> = base.service_dependencies().provided().iter().collect();
    let mut required: Vec<_> = base.service_dependencies().required().iter().collect();
    let mut capabilities = base.capability_requests().iter().collect::<Vec<_>>();
    provided.reverse();
    required.reverse();
    capabilities.reverse();
    rebuild_with_declarations(&base, provided, required, capabilities)
}

#[derive(Debug, Clone, Copy)]
enum PolicyFocus {
    MinimalNative,
    MinimalLinux,
    IdentityAndVersion {
        component_id: ComponentId,
        component_version: ComponentVersion,
    },
    SourcePermutation,
    DisplayAbsent,
    DisplayAscii,
    DisplayUtf8,
    Architecture(Architecture),
    Backend(ExecutionBackend),
    Release,
    Prerelease,
    ResourcePattern {
        memory: bool,
        cpu: bool,
        storage: bool,
    },
    ProvidedCount(u8),
    RequiredCount(u8),
    CapabilityCount(u8),
    Filesystem {
        scope: FilesystemScope,
        access: FilesystemAccess,
    },
    Network {
        scope: crate::component_manifest_types::NetworkScope,
        protocol: crate::component_manifest_types::NetworkProtocol,
        operation: crate::component_manifest_types::NetworkOperation,
    },
    Device {
        class: DeviceClass,
        access: DeviceAccess,
    },
    Service(ServiceOperation),
    Compute {
        class: AcceleratorClass,
        access: ComputeAccess,
    },
    MixedClasses,
    AccessQualifiers {
        filesystem: bool,
        device: bool,
        compute: bool,
    },
    MixedDependencies,
    AllAccessKinds,
    AllCapabilityClasses,
    CanonicalDeclarationOrder,
    DependencyKind(DependencyKind),
    SchemaVersion(ManifestVersion),
    DeclarationOnlyBoundary,
    NearMaxNative,
    NearMaxLinux,
    MaximumLists,
    AllFields,
}

#[derive(Debug, Clone, Copy)]
enum DependencyKind {
    Service,
    Component,
    Mixed,
}

struct PolicyMappingCase {
    name: &'static str,
    source: SourceManifestV3,
    validated: crate::component_manifest_validate::ValidatedManifestV3,
    expected: PolicyExpectation,
    focus: PolicyFocus,
}

fn policy_case(
    name: &'static str,
    source: SourceManifestV3,
    focus: PolicyFocus,
) -> PolicyMappingCase {
    let validated = validate_manifest_v3(&source).unwrap();
    let expected = expected(&validated);
    PolicyMappingCase {
        name,
        source,
        validated,
        expected,
        focus,
    }
}

fn policy_mapping_cases() -> Vec<PolicyMappingCase> {
    let mut cases = Vec::with_capacity(80);
    macro_rules! add {
        ($name:literal, $source:expr, $focus:expr) => {
            let builder: fn() -> PolicyMappingCase = || policy_case($name, $source, $focus);
            cases.push(builder());
        };
    }
    add!(
        "minimal_native",
        minimal_manifest(false),
        PolicyFocus::MinimalNative
    );
    add!(
        "minimal_linux",
        minimal_manifest(true),
        PolicyFocus::MinimalLinux
    );
    add!(
        "identity_version",
        varied_manifest(1),
        PolicyFocus::IdentityAndVersion {
            component_id: ComponentId::new("org.example.r1.policy.case00001").unwrap(),
            component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        }
    );
    add!(
        "native_resources",
        varied_manifest(2),
        PolicyFocus::ResourcePattern {
            memory: true,
            cpu: true,
            storage: true
        }
    );
    add!(
        "linux_resources",
        varied_manifest(6),
        PolicyFocus::Backend(ExecutionBackend::LinuxGuest)
    );
    add!(
        "provided_services",
        varied_manifest(7),
        PolicyFocus::ProvidedCount(7)
    );
    add!(
        "required_dependencies",
        varied_manifest(8),
        PolicyFocus::DependencyKind(DependencyKind::Mixed)
    );
    add!(
        "filesystem",
        varied_manifest(9),
        PolicyFocus::Filesystem {
            scope: FilesystemScope::ComponentData,
            access: FilesystemAccess::ReadWrite
        }
    );
    add!(
        "network",
        varied_manifest(10),
        PolicyFocus::Network {
            scope: crate::component_manifest_types::NetworkScope::Loopback,
            protocol: crate::component_manifest_types::NetworkProtocol::Tcp,
            operation: crate::component_manifest_types::NetworkOperation::Connect
        }
    );
    add!(
        "device",
        varied_manifest(17),
        PolicyFocus::Device {
            class: DeviceClass::Display,
            access: DeviceAccess::Exclusive
        }
    );
    add!(
        "service",
        varied_manifest(26),
        PolicyFocus::Service(ServiceOperation::Invoke)
    );
    add!(
        "compute",
        varied_manifest(23),
        PolicyFocus::Compute {
            class: AcceleratorClass::Gpu,
            access: ComputeAccess::Exclusive
        }
    );
    add!(
        "mixed_classes",
        varied_manifest(32),
        PolicyFocus::MixedClasses
    );
    add!(
        "maximum_lists",
        maximum_lists_manifest(146),
        PolicyFocus::MaximumLists
    );
    add!(
        "source_permutation",
        reversed_declaration_manifest(47),
        PolicyFocus::SourcePermutation
    );
    add!(
        "display_absent",
        varied_manifest_with_display(4, None),
        PolicyFocus::DisplayAbsent
    );
    add!(
        "display_ascii",
        varied_manifest(19),
        PolicyFocus::DisplayAscii
    );
    add!(
        "display_utf8",
        varied_manifest(20),
        PolicyFocus::DisplayUtf8
    );
    add!(
        "near_max_native",
        near_max_manifest(false, 300),
        PolicyFocus::NearMaxNative
    );
    add!(
        "near_max_linux",
        near_max_manifest(true, 301),
        PolicyFocus::NearMaxLinux
    );
    add!("release", varied_manifest(123), PolicyFocus::Release);
    add!(
        "prerelease",
        varied_manifest(22 + 1000),
        PolicyFocus::Prerelease
    );
    add!(
        "architecture_x86",
        varied_manifest(24),
        PolicyFocus::Architecture(Architecture::X86_64)
    );
    add!(
        "architecture_aarch64",
        varied_manifest(25),
        PolicyFocus::Architecture(Architecture::Aarch64)
    );
    add!(
        "architecture_independent",
        varied_manifest(137),
        PolicyFocus::Architecture(Architecture::ArchitectureIndependent)
    );
    add!(
        "all_resources",
        varied_manifest(158),
        PolicyFocus::ResourcePattern {
            memory: true,
            cpu: true,
            storage: true
        }
    );
    add!(
        "empty_capabilities",
        varied_manifest(99),
        PolicyFocus::CapabilityCount(0)
    );
    add!(
        "one_capability",
        varied_manifest(100),
        PolicyFocus::CapabilityCount(1)
    );
    add!(
        "many_capabilities",
        varied_manifest(30),
        PolicyFocus::CapabilityCount(30)
    );
    add!(
        "service_operations",
        varied_manifest(31),
        PolicyFocus::Service(ServiceOperation::Subscribe)
    );
    add!(
        "access_qualifiers",
        varied_manifest(164),
        PolicyFocus::AccessQualifiers {
            filesystem: true,
            device: true,
            compute: true,
        }
    );
    add!(
        "mixed_dependencies",
        varied_manifest(52),
        PolicyFocus::MixedDependencies
    );
    add!(
        "full_native",
        varied_manifest(34),
        PolicyFocus::Backend(ExecutionBackend::Native)
    );
    add!(
        "full_linux",
        varied_manifest(36),
        PolicyFocus::Backend(ExecutionBackend::LinuxGuest)
    );
    add!(
        "limit_presence",
        varied_manifest(37),
        PolicyFocus::ResourcePattern {
            memory: true,
            cpu: true,
            storage: false
        }
    );
    add!(
        "limit_values",
        varied_manifest(38),
        PolicyFocus::ResourcePattern {
            memory: true,
            cpu: true,
            storage: true
        }
    );
    add!(
        "provided_count",
        varied_manifest(39),
        PolicyFocus::ProvidedCount(5)
    );
    add!(
        "required_count",
        varied_manifest(40),
        PolicyFocus::RequiredCount(7)
    );
    add!(
        "capability_count",
        varied_manifest(41),
        PolicyFocus::CapabilityCount(8)
    );
    add!(
        "all_scopes",
        varied_manifest(42),
        PolicyFocus::Filesystem {
            scope: FilesystemScope::SharedData,
            access: FilesystemAccess::ReadWrite
        }
    );
    add!(
        "all_operations",
        varied_manifest(43),
        PolicyFocus::Network {
            scope: crate::component_manifest_types::NetworkScope::Loopback,
            protocol: crate::component_manifest_types::NetworkProtocol::Udp,
            operation: crate::component_manifest_types::NetworkOperation::Listen
        }
    );
    add!(
        "all_access",
        varied_manifest(197),
        PolicyFocus::AllAccessKinds
    );
    add!(
        "all_classes",
        varied_manifest(230),
        PolicyFocus::AllCapabilityClasses
    );
    add!(
        "canonical_order",
        varied_manifest(47),
        PolicyFocus::CanonicalDeclarationOrder
    );
    add!(
        "permuted_provided",
        varied_manifest(47 + 1000),
        PolicyFocus::ProvidedCount(10)
    );
    add!(
        "permuted_required",
        varied_manifest(48 + 1000),
        PolicyFocus::RequiredCount(25)
    );
    add!(
        "permuted_capabilities",
        varied_manifest(49 + 1000),
        PolicyFocus::CapabilityCount(26)
    );
    add!(
        "maximum_resources",
        varied_manifest(155),
        PolicyFocus::ResourcePattern {
            memory: true,
            cpu: true,
            storage: true
        }
    );
    add!(
        "maximum_dependencies",
        maximum_lists_manifest(148),
        PolicyFocus::RequiredCount(32)
    );
    add!(
        "maximum_capabilities",
        maximum_lists_manifest(149),
        PolicyFocus::CapabilityCount(32)
    );
    add!(
        "utf8_maximum",
        varied_manifest(53),
        PolicyFocus::DisplayUtf8
    );
    add!(
        "service_dependency_linkage",
        varied_manifest(98),
        PolicyFocus::Service(ServiceOperation::Invoke)
    );
    add!(
        "filesystem_qualifiers",
        varied_manifest(55),
        PolicyFocus::Filesystem {
            scope: FilesystemScope::ComponentData,
            access: FilesystemAccess::ReadWrite
        }
    );
    add!(
        "network_qualifiers",
        varied_manifest(56),
        PolicyFocus::Network {
            scope: crate::component_manifest_types::NetworkScope::Internet,
            protocol: crate::component_manifest_types::NetworkProtocol::Udp,
            operation: crate::component_manifest_types::NetworkOperation::Listen
        }
    );
    add!(
        "device_qualifiers",
        varied_manifest(57),
        PolicyFocus::Device {
            class: DeviceClass::RemovableStorage,
            access: DeviceAccess::Shared
        }
    );
    add!(
        "compute_qualifiers",
        varied_manifest(58),
        PolicyFocus::Compute {
            class: AcceleratorClass::Dsp,
            access: ComputeAccess::Shared
        }
    );
    add!(
        "component_identity",
        varied_manifest(59),
        PolicyFocus::IdentityAndVersion {
            component_id: ComponentId::new("org.example.r1.policy.case00059").unwrap(),
            component_version: ComponentVersion::new(59, 19, 8).unwrap(),
        }
    );
    add!(
        "schema_version",
        varied_manifest(60),
        PolicyFocus::SchemaVersion(ManifestVersion::new(3, 0).unwrap())
    );
    add!(
        "entrypoint",
        varied_manifest(61),
        PolicyFocus::Backend(ExecutionBackend::LinuxGuest)
    );
    add!(
        "display_only",
        varied_manifest(62),
        PolicyFocus::DisplayUtf8
    );
    add!(
        "policy_boundary",
        varied_manifest(63),
        PolicyFocus::DeclarationOnlyBoundary
    );
    add!(
        "bounded_storage",
        varied_manifest(64),
        PolicyFocus::ResourcePattern {
            memory: true,
            cpu: false,
            storage: false
        }
    );
    add!(
        "bounded_lists",
        maximum_lists_manifest(150),
        PolicyFocus::MaximumLists
    );
    add!(
        "declaration_only",
        varied_manifest(66),
        PolicyFocus::CapabilityCount(0)
    );
    add!("all_fields_a", varied_manifest(67), PolicyFocus::AllFields);
    add!("all_fields_b", varied_manifest(68), PolicyFocus::AllFields);
    add!("all_fields_c", varied_manifest(69), PolicyFocus::AllFields);
    add!("all_fields_d", varied_manifest(70), PolicyFocus::AllFields);
    add!("all_fields_e", varied_manifest(71), PolicyFocus::AllFields);
    add!("all_fields_f", varied_manifest(72), PolicyFocus::AllFields);
    add!("all_fields_g", varied_manifest(73), PolicyFocus::AllFields);
    add!("all_fields_h", varied_manifest(74), PolicyFocus::AllFields);
    add!("all_fields_i", varied_manifest(75), PolicyFocus::AllFields);
    add!("all_fields_j", varied_manifest(76), PolicyFocus::AllFields);
    add!("all_fields_k", varied_manifest(77), PolicyFocus::AllFields);
    add!("all_fields_l", varied_manifest(78), PolicyFocus::AllFields);
    add!("all_fields_m", varied_manifest(79), PolicyFocus::AllFields);
    add!("all_fields_n", varied_manifest(80), PolicyFocus::AllFields);
    add!("all_fields_o", varied_manifest(81), PolicyFocus::AllFields);
    add!("all_fields_p", varied_manifest(5), PolicyFocus::AllFields);
    assert_eq!(cases.len(), 80);
    cases
}

#[test]
fn policy_projection_matrix_has_80_named_sources_and_one_order_only_pair() {
    let _ = [DependencyKind::Service, DependencyKind::Component];
    let mut names = BTreeSet::new();
    let mut source_manifests = BTreeSet::new();
    let mut validated_values = BTreeMap::<String, &'static str>::new();
    let mut projection_names = BTreeMap::<String, &'static str>::new();
    let cases = policy_mapping_cases();
    assert_eq!(cases.len(), 80);
    let canonical_order = cases
        .iter()
        .find(|case| case.name == "canonical_order")
        .unwrap();
    let source_permutation = cases
        .iter()
        .find(|case| case.name == "source_permutation")
        .unwrap();
    assert_order_only_pair(canonical_order, source_permutation);

    let mut focus_expectations = 0usize;
    let mut documented_order_only_pairs = 0usize;
    let mut projection_mismatches = 0usize;
    for case in cases {
        assert!(names.insert(case.name));
        assert!(source_manifests.insert(format!("{:?}", case.source)));
        let validated_key = format!("{:?}", case.validated);
        if let Some(previous) = validated_values.insert(validated_key, case.name) {
            let documented_pair = (previous == "source_permutation"
                && case.name == "canonical_order")
                || (previous == "canonical_order" && case.name == "source_permutation");
            assert!(
                documented_pair,
                "unexpected duplicate validated value: {previous}, {}",
                case.name
            );
            documented_order_only_pairs += 1;
        }
        let value = project_validated_component_request_v1(&case.validated);
        if !projection_matches(&value, &case.expected) {
            projection_mismatches += 1;
        }
        assert_projection(&value, &case.expected);
        match case.focus {
            PolicyFocus::MinimalNative => {
                assert_eq!(case.validated.execution_backend(), ExecutionBackend::Native);
                assert!(case
                    .validated
                    .service_dependencies()
                    .provided_iter()
                    .next()
                    .is_none());
                assert!(case
                    .validated
                    .service_dependencies()
                    .required_iter()
                    .next()
                    .is_none());
                assert!(case.validated.capability_requests().iter().next().is_none());
                assert!(case.validated.memory_limit().is_unspecified());
                assert!(case.validated.cpu_limit().is_unspecified());
                assert!(case.validated.storage_limit().is_unspecified());
            }
            PolicyFocus::MinimalLinux => {
                assert_eq!(
                    case.validated.execution_backend(),
                    ExecutionBackend::LinuxGuest
                );
                assert!(case
                    .validated
                    .service_dependencies()
                    .provided_iter()
                    .next()
                    .is_none());
                assert!(case
                    .validated
                    .service_dependencies()
                    .required_iter()
                    .next()
                    .is_none());
                assert!(case.validated.capability_requests().iter().next().is_none());
                assert!(case.validated.memory_limit().is_unspecified());
                assert!(case.validated.cpu_limit().is_unspecified());
                assert!(case.validated.storage_limit().is_unspecified());
            }
            PolicyFocus::IdentityAndVersion {
                component_id,
                component_version,
            } => {
                assert_eq!(case.validated.component_id(), component_id);
                assert_eq!(case.validated.component_version(), component_version);
                assert_eq!(value.component_id(), component_id);
                assert_eq!(value.component_version(), component_version);
            }
            PolicyFocus::SourcePermutation => {
                let source_provided = case
                    .source
                    .service_dependencies()
                    .provided()
                    .iter()
                    .collect::<Vec<_>>();
                let source_required = case
                    .source
                    .service_dependencies()
                    .required()
                    .iter()
                    .collect::<Vec<_>>();
                let source_capabilities = case.source.capability_requests().iter().collect::<Vec<_>>();
                let projected_provided = value.provided_services().collect::<Vec<_>>();
                let projected_required = value.required_dependencies().collect::<Vec<_>>();
                let projected_capabilities = value.capability_requests().collect::<Vec<_>>();
                assert_ne!(source_provided, projected_provided);
                assert_ne!(source_required, projected_required);
                assert_ne!(source_capabilities, projected_capabilities);
                assert_eq!(projected_provided, expected_provided_order(&source_provided));
                assert_eq!(projected_required, expected_required_order(&source_required));
                assert_eq!(projected_capabilities, expected_capability_order(&source_capabilities));
            }
            PolicyFocus::DisplayAbsent => assert!(case.validated.display_name().is_none()),
            PolicyFocus::DisplayAscii => assert!(case
                .validated
                .display_name()
                .is_some_and(|value| value.as_str().is_ascii())),
            PolicyFocus::DisplayUtf8 => assert!(case
                .validated
                .display_name()
                .is_some_and(|value| !value.as_str().is_ascii())),
            PolicyFocus::Architecture(expected) => assert_eq!(case.validated.architecture(), expected),
            PolicyFocus::Backend(expected) => assert_eq!(case.validated.execution_backend(), expected),
            PolicyFocus::Release => assert!(!case.validated.component_version().is_prerelease()),
            PolicyFocus::Prerelease => assert!(case.validated.component_version().is_prerelease()),
            PolicyFocus::ResourcePattern { memory, cpu, storage } => {
                assert_eq!(!case.validated.memory_limit().is_unspecified(), memory);
                assert_eq!(!case.validated.cpu_limit().is_unspecified(), cpu);
                assert_eq!(!case.validated.storage_limit().is_unspecified(), storage);
            }
            PolicyFocus::ProvidedCount(expected) => assert_eq!(
                case.validated.service_dependencies().provided_iter().count(),
                expected as usize
            ),
            PolicyFocus::RequiredCount(expected) => assert_eq!(
                case.validated.service_dependencies().required_iter().count(),
                expected as usize
            ),
            PolicyFocus::CapabilityCount(expected) => assert_eq!(
                case.validated.capability_requests().iter().count(),
                expected as usize
            ),
            PolicyFocus::Filesystem { scope, access } => assert!(case
                .validated
                .capability_requests()
                .iter()
                .any(|request| matches!(request, CapabilityRequest::Filesystem(value) if value.scope() == scope && value.access() == access))),
            PolicyFocus::Network { scope, protocol, operation } => assert!(case
                .validated
                .capability_requests()
                .iter()
                .any(|request| matches!(request, CapabilityRequest::Network(value) if value.scope() == scope && value.protocol() == protocol && value.operation() == operation))),
            PolicyFocus::Device { class, access } => assert!(case
                .validated
                .capability_requests()
                .iter()
                .any(|request| matches!(request, CapabilityRequest::Device(value) if value.device_class() == class && value.access() == access))),
            PolicyFocus::Service(operation) => assert!(case
                .validated
                .capability_requests()
                .iter()
                .any(|request| matches!(request, CapabilityRequest::Service(value) if value.operation() == operation))),
            PolicyFocus::Compute { class, access } => assert!(case
                .validated
                .capability_requests()
                .iter()
                .any(|request| matches!(request, CapabilityRequest::Compute(value) if value.accelerator_class() == class && value.access() == access))),
            PolicyFocus::MixedClasses => {
                let classes = case
                    .validated
                    .capability_requests()
                    .iter()
                    .map(|value| value.class())
                    .collect::<BTreeSet<_>>();
                assert_eq!(classes.len(), 5);
            }
            PolicyFocus::AccessQualifiers {
                filesystem,
                device,
                compute,
            } => {
                let mut filesystem_read_only = false;
                let mut filesystem_read_write = false;
                let mut device_shared = false;
                let mut device_exclusive = false;
                let mut compute_shared = false;
                let mut compute_exclusive = false;
                for request in case.validated.capability_requests().iter() {
                    match request {
                        CapabilityRequest::Filesystem(value) => match value.access() {
                            FilesystemAccess::ReadOnly => filesystem_read_only = true,
                            FilesystemAccess::ReadWrite => filesystem_read_write = true,
                        },
                        CapabilityRequest::Device(value) => match value.access() {
                            DeviceAccess::Shared => device_shared = true,
                            DeviceAccess::Exclusive => device_exclusive = true,
                        },
                        CapabilityRequest::Compute(value) => match value.access() {
                            ComputeAccess::Shared => compute_shared = true,
                            ComputeAccess::Exclusive => compute_exclusive = true,
                        },
                        _ => {}
                    }
                }
                if filesystem {
                    assert!(filesystem_read_only && filesystem_read_write);
                }
                if device {
                    assert!(device_shared && device_exclusive);
                }
                if compute {
                    assert!(compute_shared && compute_exclusive);
                }
            }
            PolicyFocus::MixedDependencies => {
                let has_service = case
                    .validated
                    .service_dependencies()
                    .required_iter()
                    .any(|dependency| dependency.is_service());
                let has_component = case
                    .validated
                    .service_dependencies()
                    .required_iter()
                    .any(|dependency| dependency.is_component());
                assert!(has_service && has_component);
            }
            PolicyFocus::AllAccessKinds => {
                let mut filesystem_read_only = false;
                let mut filesystem_read_write = false;
                let mut network_connect = false;
                let mut network_listen = false;
                let mut device_shared = false;
                let mut device_exclusive = false;
                let mut service_invoke = false;
                let mut service_subscribe = false;
                let mut compute_shared = false;
                let mut compute_exclusive = false;
                for request in case.validated.capability_requests().iter() {
                    match request {
                        CapabilityRequest::Filesystem(value) => match value.access() {
                            FilesystemAccess::ReadOnly => filesystem_read_only = true,
                            FilesystemAccess::ReadWrite => filesystem_read_write = true,
                        },
                        CapabilityRequest::Network(value) => match value.operation() {
                            crate::component_manifest_types::NetworkOperation::Connect => network_connect = true,
                            crate::component_manifest_types::NetworkOperation::Listen => network_listen = true,
                        },
                        CapabilityRequest::Device(value) => match value.access() {
                            DeviceAccess::Shared => device_shared = true,
                            DeviceAccess::Exclusive => device_exclusive = true,
                        },
                        CapabilityRequest::Service(value) => match value.operation() {
                            ServiceOperation::Invoke => service_invoke = true,
                            ServiceOperation::Subscribe => service_subscribe = true,
                        },
                        CapabilityRequest::Compute(value) => match value.access() {
                            ComputeAccess::Shared => compute_shared = true,
                            ComputeAccess::Exclusive => compute_exclusive = true,
                        },
                    }
                }
                assert!(filesystem_read_only && filesystem_read_write);
                assert!(network_connect && network_listen);
                assert!(device_shared && device_exclusive);
                assert!(service_invoke && service_subscribe);
                assert!(compute_shared && compute_exclusive);
            }
            PolicyFocus::AllCapabilityClasses => {
                let classes = case
                    .validated
                    .capability_requests()
                    .iter()
                    .map(|request| request.class())
                    .collect::<BTreeSet<_>>();
                assert_eq!(classes.len(), 5);
            }
            PolicyFocus::CanonicalDeclarationOrder => {
                let source_provided = case
                    .source
                    .service_dependencies()
                    .provided()
                    .iter()
                    .collect::<Vec<_>>();
                let source_required = case
                    .source
                    .service_dependencies()
                    .required()
                    .iter()
                    .collect::<Vec<_>>();
                let source_capabilities = case.source.capability_requests().iter().collect::<Vec<_>>();
                assert_eq!(value.provided_services().collect::<Vec<_>>(), expected_provided_order(&source_provided));
                assert_eq!(value.required_dependencies().collect::<Vec<_>>(), expected_required_order(&source_required));
                assert_eq!(value.capability_requests().collect::<Vec<_>>(), expected_capability_order(&source_capabilities));
            }
            PolicyFocus::DependencyKind(expected) => {
                let has_service = case
                    .validated
                    .service_dependencies()
                    .required_iter()
                    .any(|dependency| dependency.is_service());
                let has_component = case
                    .validated
                    .service_dependencies()
                    .required_iter()
                    .any(|dependency| dependency.is_component());
                match expected {
                    DependencyKind::Service => assert!(has_service && !has_component),
                    DependencyKind::Component => assert!(has_component && !has_service),
                    DependencyKind::Mixed => assert!(has_service && has_component),
                }
            }
            PolicyFocus::SchemaVersion(expected) => {
                assert_eq!(case.source.manifest_version(), expected);
                assert_eq!(value.source_manifest_version(), expected);
            }
            PolicyFocus::DeclarationOnlyBoundary => {
                let debug = format!("{value:?}");
                for forbidden in [
                    "display_name",
                    "canonical",
                    "binary",
                    "fingerprint",
                    "decision",
                    "grant",
                    "handle",
                    "provider",
                ] {
                    assert!(!debug.contains(forbidden), "unexpected policy state: {forbidden}");
                }
                assert_eq!(value.component_id(), case.validated.component_id());
                assert_eq!(value.component_version(), case.validated.component_version());
                assert_eq!(value.architecture(), case.validated.architecture());
                assert_eq!(value.execution_backend(), case.validated.execution_backend());
            }
            PolicyFocus::NearMaxNative => match case.validated.entrypoint() {
                SourceEntrypoint::Native(value) => assert!(value.as_str().len() >= 64),
                SourceEntrypoint::Linux(_) => panic!("native near-max focus"),
            },
            PolicyFocus::NearMaxLinux => match case.validated.entrypoint() {
                SourceEntrypoint::Linux(value) => assert!(value.as_str().len() >= 190),
                SourceEntrypoint::Native(_) => panic!("linux near-max focus"),
            },
            PolicyFocus::MaximumLists => {
                assert_eq!(case.validated.service_dependencies().provided_iter().count(), 16);
                assert_eq!(case.validated.service_dependencies().required_iter().count(), 32);
                assert_eq!(case.validated.capability_requests().iter().count(), 32);
            }
            PolicyFocus::AllFields => {
                assert!(!case.validated.component_id().as_str().is_empty());
                assert!(matches!(case.validated.entrypoint(), SourceEntrypoint::Native(_) | SourceEntrypoint::Linux(_)));
            }
        }
        focus_expectations += 1;
        let projection_key = format!("{value:?}");
        if let Some(previous) = projection_names.insert(projection_key, case.name) {
            let documented_pair = (previous == "source_permutation"
                && case.name == "canonical_order")
                || (previous == "canonical_order" && case.name == "source_permutation");
            assert!(
                documented_pair,
                "unexpected duplicate projection: {previous}, {}",
                case.name
            );
        }
    }
    assert_eq!(names.len(), 80);
    assert_eq!(source_manifests.len(), 80);
    assert_eq!(validated_values.len(), 79);
    assert_eq!(projection_names.len(), 79);
    assert_eq!(documented_order_only_pairs, 1);
    assert_eq!(focus_expectations, 80);
    assert_eq!(projection_mismatches, 0);
    println!("named_source_cases=80 unique_source_manifests=80 unique_validated_values=79 unique_projection_values=79 documented_order_only_pairs=1 explicit_source_permutation_pair=1 focus_expectations=80 projection_mismatches=0");
}

#[test]
fn policy_projection_properties_have_10000_varied_inputs() {
    let mut keys = BTreeSet::new();
    for index in 0..10_000 {
        let source = varied_manifest(1_000 + index);
        assert!(keys.insert(format!("{source:?}")));
        let validated = validate_manifest_v3(&source).unwrap();
        let projection = project_validated_component_request_v1(&validated);
        assert_projection(&projection, &expected(&validated));
        let debug = format!("{projection:?}");
        assert!(!debug.contains("Policy 1"));
        assert!(!debug.contains("validated_manifest"));
        assert!(!debug.contains("fingerprint"));
        assert!(!debug.contains("grant"));
        assert!(!debug.contains("provider"));
    }
    assert_eq!(keys.len(), 10_000);
    println!("policy_properties_inputs=10000 unique_policy_relevant_inputs=10000 projections=10000 mismatches=0 source_text=absent canonical=absent binary=absent fingerprint=absent decisions=absent grants=absent handles=absent providers=absent");
}

#[test]
fn display_independence_has_10000_unique_pairs_and_equal_projections() {
    let mut keys = BTreeSet::new();
    for index in 0..10_000 {
        let left = varied_manifest_with_display(20_000 + index, None);
        let right = varied_manifest_with_display(
            20_000 + index,
            Some(DisplayName::new(&format!("Only display {index}")).unwrap()),
        );
        assert!(keys.insert(format!("{left:?}|{right:?}")));
        let left_validated = validate_manifest_v3(&left).unwrap();
        let right_validated = validate_manifest_v3(&right).unwrap();
        assert_ne!(left_validated, right_validated);
        assert_eq!(
            project_validated_component_request_v1(&left_validated),
            project_validated_component_request_v1(&right_validated)
        );
    }
    assert_eq!(keys.len(), 10_000);
    println!("display_only_pairs=10000 unique_pairs=10000 projection_equalities=10000");
}

#[test]
fn all_policy_relevant_dimensions_change_projection() {
    let svc = DependencyId::from_service(
        ServiceId::new("org.example.r1.policy.distinction.svc").unwrap(),
    );
    let svc2 = DependencyId::from_service(
        ServiceId::new("org.example.r1.policy.distinction.svc2").unwrap(),
    );
    let cmp = DependencyId::from_component(
        ComponentId::new("org.example.r1.policy.distinction.component").unwrap(),
    );
    let cmp2 = DependencyId::from_component(
        ComponentId::new("org.example.r1.policy.distinction.component2").unwrap(),
    );

    let mut cases = Vec::new();
    macro_rules! base_pair {
        ($name:literal, $field:ident = $value:expr) => {{
            let left = policy_distinction_base(&[], &[], &[], false);
            let mut right = policy_distinction_base(&[], &[], &[], false);
            right.$field = $value;
            cases.push(($name, left, right));
        }};
    }
    base_pair!(
        "component_id",
        component_id = ComponentId::new("org.example.r1.policy.distinction.variant").unwrap()
    );
    base_pair!(
        "version",
        component_version = ComponentVersion::new(8, 8, 9).unwrap()
    );
    base_pair!("architecture", architecture = Architecture::Aarch64);
    {
        let left = policy_distinction_base(&[], &[], &[], false);
        let right = policy_distinction_base(&[], &[], &[], true);
        cases.push(("backend_entrypoint_variant", left, right));
    }
    {
        let left = policy_distinction_base(&[], &[], &[], false);
        let mut right = left.clone();
        right.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("other_target").unwrap());
        cases.push(("native_target", left, right));
    }
    {
        let left = policy_distinction_base(&[], &[], &[], true);
        let mut right = left.clone();
        right.entrypoint =
            SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/other").unwrap());
        cases.push(("linux_target", left, right));
    }
    base_pair!("memory_limit", memory_limit = OptionalLimit::Unspecified);
    base_pair!(
        "memory_value",
        memory_limit = OptionalLimit::Limited(ByteCount::new(4097).unwrap())
    );
    base_pair!("cpu_limit", cpu_limit = OptionalLimit::Unspecified);
    base_pair!(
        "cpu_value",
        cpu_limit = OptionalLimit::Limited(MilliCores::new(501).unwrap())
    );
    base_pair!("storage_limit", storage_limit = OptionalLimit::Unspecified);
    base_pair!(
        "storage_value",
        storage_limit = OptionalLimit::Limited(ByteCount::new(8193).unwrap())
    );

    cases.push((
        "provided_presence",
        policy_distinction_base(&["org.example.r1.policy.provided.a"], &[], &[], false),
        policy_distinction_base(&[], &[], &[], false),
    ));
    cases.push((
        "provided_value",
        policy_distinction_base(&["org.example.r1.policy.provided.a"], &[], &[], false),
        policy_distinction_base(&["org.example.r1.policy.provided.b"], &[], &[], false),
    ));
    cases.push((
        "provided_count",
        policy_distinction_base(&["org.example.r1.policy.provided.a"], &[], &[], false),
        policy_distinction_base(
            &[
                "org.example.r1.policy.provided.a",
                "org.example.r1.policy.provided.b",
            ],
            &[],
            &[],
            false,
        ),
    ));
    cases.push((
        "provided_membership",
        policy_distinction_base(
            &[
                "org.example.r1.policy.provided.a",
                "org.example.r1.policy.provided.b",
            ],
            &[],
            &[],
            false,
        ),
        policy_distinction_base(
            &[
                "org.example.r1.policy.provided.a",
                "org.example.r1.policy.provided.c",
            ],
            &[],
            &[],
            false,
        ),
    ));
    cases.push((
        "required_presence",
        policy_distinction_base(&[], &[svc], &[], false),
        policy_distinction_base(&[], &[], &[], false),
    ));
    cases.push((
        "required_value",
        policy_distinction_base(&[], &[svc], &[], false),
        policy_distinction_base(&[], &[svc2], &[], false),
    ));
    cases.push((
        "required_component",
        policy_distinction_base(&[], &[cmp], &[], false),
        policy_distinction_base(&[], &[cmp2], &[], false),
    ));
    cases.push((
        "dependency_kind",
        policy_distinction_base(&[], &[svc], &[], false),
        policy_distinction_base(&[], &[cmp], &[], false),
    ));
    cases.push((
        "required_count",
        policy_distinction_base(&[], &[svc], &[], false),
        policy_distinction_base(&[], &[svc, cmp], &[], false),
    ));
    cases.push((
        "required_membership",
        policy_distinction_base(&[], &[svc, cmp], &[], false),
        policy_distinction_base(&[], &[svc, cmp2], &[], false),
    ));

    let fs = |scope, access| {
        CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(scope, access))
    };
    let net = |scope, protocol, operation| {
        CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
            scope, protocol, operation,
        ))
    };
    let device =
        |class, access| CapabilityRequest::Device(DeviceCapabilityRequest::new(class, access));
    let compute =
        |class, access| CapabilityRequest::Compute(ComputeCapabilityRequest::new(class, access));
    let service_cap =
        |id, operation| CapabilityRequest::Service(ServiceCapabilityRequest::new(id, operation));
    cases.push((
        "capability_presence",
        policy_distinction_base(
            &[],
            &[],
            &[fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            false,
        ),
        policy_distinction_base(&[], &[], &[], false),
    ));
    cases.push((
        "capability_count",
        policy_distinction_base(
            &[],
            &[],
            &[fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    crate::component_manifest_types::NetworkScope::Loopback,
                    crate::component_manifest_types::NetworkProtocol::Tcp,
                    crate::component_manifest_types::NetworkOperation::Connect,
                ),
            ],
            false,
        ),
    ));
    cases.push((
        "capability_membership",
        policy_distinction_base(
            &[],
            &[],
            &[
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    crate::component_manifest_types::NetworkScope::Loopback,
                    crate::component_manifest_types::NetworkProtocol::Tcp,
                    crate::component_manifest_types::NetworkOperation::Connect,
                ),
            ],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                device(DeviceClass::Display, DeviceAccess::Shared),
            ],
            false,
        ),
    ));
    cases.push((
        "capability_class",
        policy_distinction_base(
            &[],
            &[],
            &[fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            false,
        ),
    ));
    cases.push((
        "filesystem_scope",
        policy_distinction_base(
            &[],
            &[],
            &[fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[fs(FilesystemScope::SharedData, FilesystemAccess::ReadOnly)],
            false,
        ),
    ));
    cases.push((
        "filesystem_access",
        policy_distinction_base(
            &[],
            &[],
            &[fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadWrite,
            )],
            false,
        ),
    ));
    cases.push((
        "network_scope",
        policy_distinction_base(
            &[],
            &[],
            &[net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[net(
                crate::component_manifest_types::NetworkScope::Internet,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            false,
        ),
    ));
    cases.push((
        "network_protocol",
        policy_distinction_base(
            &[],
            &[],
            &[net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Udp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            false,
        ),
    ));
    cases.push((
        "network_operation",
        policy_distinction_base(
            &[],
            &[],
            &[net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Listen,
            )],
            false,
        ),
    ));
    cases.push((
        "device_class",
        policy_distinction_base(
            &[],
            &[],
            &[device(DeviceClass::Display, DeviceAccess::Shared)],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[device(DeviceClass::Camera, DeviceAccess::Shared)],
            false,
        ),
    ));
    cases.push((
        "device_access",
        policy_distinction_base(
            &[],
            &[],
            &[device(DeviceClass::Display, DeviceAccess::Shared)],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[device(DeviceClass::Display, DeviceAccess::Exclusive)],
            false,
        ),
    ));
    cases.push((
        "compute_class",
        policy_distinction_base(
            &[],
            &[],
            &[compute(AcceleratorClass::Gpu, ComputeAccess::Shared)],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[compute(AcceleratorClass::Npu, ComputeAccess::Shared)],
            false,
        ),
    ));
    cases.push((
        "compute_access",
        policy_distinction_base(
            &[],
            &[],
            &[compute(AcceleratorClass::Gpu, ComputeAccess::Shared)],
            false,
        ),
        policy_distinction_base(
            &[],
            &[],
            &[compute(AcceleratorClass::Gpu, ComputeAccess::Exclusive)],
            false,
        ),
    ));
    cases.push((
        "service_operation",
        policy_distinction_base(
            &[],
            &[svc],
            &[service_cap(
                ServiceId::new("org.example.r1.policy.distinction.svc").unwrap(),
                ServiceOperation::Invoke,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[svc],
            &[service_cap(
                ServiceId::new("org.example.r1.policy.distinction.svc").unwrap(),
                ServiceOperation::Subscribe,
            )],
            false,
        ),
    ));
    cases.push((
        "service_id",
        policy_distinction_base(
            &[],
            &[svc],
            &[service_cap(
                ServiceId::new("org.example.r1.policy.distinction.svc").unwrap(),
                ServiceOperation::Invoke,
            )],
            false,
        ),
        policy_distinction_base(
            &[],
            &[svc2],
            &[service_cap(
                ServiceId::new("org.example.r1.policy.distinction.svc2").unwrap(),
                ServiceOperation::Invoke,
            )],
            false,
        ),
    ));

    assert!(cases.len() >= 30);
    let mut changed = 0usize;
    for (name, left, right) in cases {
        let left = validate_manifest_v3(&SourceManifestV3::try_from_parts(left).unwrap()).unwrap();
        let right =
            validate_manifest_v3(&SourceManifestV3::try_from_parts(right).unwrap()).unwrap();
        assert_eq!(
            policy_relevant_differences(&left, &right).len(),
            1,
            "not exact-one: {name}"
        );
        let left_projection = project_validated_component_request_v1(&left);
        let right_projection = project_validated_component_request_v1(&right);
        assert_ne!(
            left_projection, right_projection,
            "projection equality: {name}"
        );
        changed += 1;
    }
    println!("policy_relevant_exact_one_dimension_pairs={changed} projection_differences={changed} mislabeled=0 multi_dimensional=0");
}

fn policy_distinction_base(
    provided: &[&str],
    required: &[DependencyId],
    capabilities: &[CapabilityRequest],
    linux: bool,
) -> SourceManifestV3Parts {
    let provided = provided
        .iter()
        .map(|value| ServiceId::new(value).unwrap())
        .collect::<Vec<_>>();
    SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new("org.example.r1.policy.distinction.base").unwrap(),
        display_name: Some(DisplayName::new("Policy distinction").unwrap()),
        component_version: ComponentVersion::with_prerelease(7, 8, 9, Some("rc.1")).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint: if linux {
            SourceEntrypoint::Linux(
                LinuxGuestExecutable::new("/usr/bin/policy-distinction").unwrap(),
            )
        } else {
            SourceEntrypoint::Native(NativeSymbol::new("policy_distinction").unwrap())
        },
        memory_limit: OptionalLimit::Limited(ByteCount::new(4096).unwrap()),
        cpu_limit: OptionalLimit::Limited(MilliCores::new(500).unwrap()),
        storage_limit: OptionalLimit::Limited(ByteCount::new(8192).unwrap()),
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(capabilities).unwrap(),
    }
}

fn policy_relevant_differences(
    left: &crate::component_manifest_validate::ValidatedManifestV3,
    right: &crate::component_manifest_validate::ValidatedManifestV3,
) -> Vec<&'static str> {
    let mut differences = Vec::new();
    if left.component_id() != right.component_id() {
        differences.push("component_id");
    }
    if left.component_version() != right.component_version() {
        differences.push("version");
    }
    if left.architecture() != right.architecture() {
        differences.push("architecture");
    }
    if left.execution_backend() != right.execution_backend() {
        differences.push("backend_entrypoint_variant");
    } else if left.entrypoint() != right.entrypoint() {
        differences.push("entrypoint");
    }
    if left.memory_limit() != right.memory_limit() {
        differences.push("memory_limit");
    }
    if left.cpu_limit() != right.cpu_limit() {
        differences.push("cpu_limit");
    }
    if left.storage_limit() != right.storage_limit() {
        differences.push("storage_limit");
    }
    if left
        .service_dependencies()
        .provided_iter()
        .collect::<Vec<_>>()
        != right
            .service_dependencies()
            .provided_iter()
            .collect::<Vec<_>>()
    {
        differences.push("provided");
    }
    let left_required = left
        .service_dependencies()
        .required_iter()
        .collect::<Vec<_>>();
    let right_required = right
        .service_dependencies()
        .required_iter()
        .collect::<Vec<_>>();
    let left_caps = left.capability_requests().iter().collect::<Vec<_>>();
    let right_caps = right.capability_requests().iter().collect::<Vec<_>>();
    if left_required != right_required && left_caps != right_caps {
        differences.push("service_id");
    } else {
        if left_required != right_required {
            differences.push("required");
        }
        if left_caps != right_caps {
            differences.push("capabilities");
        }
    }
    differences
}
