//! CM-5C-R1 exact-one-dimension semantic distinction matrix.

mod common;

use crate::component_manifest_canonical::{canonicalize_v3, encode_v3_into, fingerprint_v3};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations,
    ComponentId, ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    DeviceAccess, DeviceCapabilityRequest, DeviceClass, DisplayName, ExecutionBackend,
    FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope, LinuxGuestExecutable,
    ManifestVersion, MilliCores, NativeSymbol, OptionalLimit, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceCapabilityRequest, ServiceDependencyDeclarations,
    ServiceId, ServiceOperation, SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::{validate_manifest_v3, ValidatedManifestV3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SemanticDimension {
    ComponentId,
    VersionMajor,
    VersionMinor,
    VersionPatch,
    PrereleasePresence,
    PrereleaseValue,
    DisplayPresence,
    DisplayValue,
    Architecture,
    BackendEntrypointVariant,
    NativeTarget,
    LinuxTarget,
    MemoryPresence,
    MemoryValue,
    CpuPresence,
    CpuValue,
    StoragePresence,
    StorageValue,
    ProvidedPresence,
    ProvidedValue,
    ProvidedCount,
    ProvidedMembership,
    RequiredServicePresence,
    RequiredServiceValue,
    RequiredComponentPresence,
    RequiredComponentValue,
    DependencyKind,
    RequiredCount,
    RequiredMembership,
    CapabilityPresence,
    CapabilityCount,
    CapabilityMembership,
    CapabilityClass,
    FilesystemScope,
    FilesystemAccess,
    NetworkScope,
    NetworkProtocol,
    NetworkOperation,
    DeviceClass,
    DeviceAccess,
    ServiceOperation,
    ServiceId,
    AcceleratorClass,
    AcceleratorAccess,
}

struct DistinctionCase {
    name: &'static str,
    left: SourceManifestV3,
    right: SourceManifestV3,
    expected_dimension: SemanticDimension,
}

fn list_parts(
    provided: &[&str],
    required: &[DependencyId],
    capabilities: &[CapabilityRequest],
) -> (ServiceDependencyDeclarations, CapabilityRequestDeclarations) {
    let provided = provided
        .iter()
        .map(|value| ServiceId::new(value).unwrap())
        .collect::<Vec<_>>();
    (
        ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(required).unwrap(),
        ),
        CapabilityRequestDeclarations::try_from_slice(capabilities).unwrap(),
    )
}

fn base_parts(
    provided: &[&str],
    required: &[DependencyId],
    capabilities: &[CapabilityRequest],
    linux: bool,
) -> SourceManifestV3Parts {
    let (service_dependencies, capability_requests) = list_parts(provided, required, capabilities);
    SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new("org.example.r1.distinction.base").unwrap(),
        display_name: Some(DisplayName::new("Distinction").unwrap()),
        component_version: ComponentVersion::with_prerelease(7, 8, 9, Some("rc.1")).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint: if linux {
            SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/r1-distinction").unwrap())
        } else {
            SourceEntrypoint::Native(NativeSymbol::new("r1_distinction").unwrap())
        },
        memory_limit: OptionalLimit::Limited(ByteCount::new(4096).unwrap()),
        cpu_limit: OptionalLimit::Limited(MilliCores::new(500).unwrap()),
        storage_limit: OptionalLimit::Limited(ByteCount::new(8192).unwrap()),
        service_dependencies,
        capability_requests,
    }
}

fn source(parts: SourceManifestV3Parts) -> SourceManifestV3 {
    SourceManifestV3::try_from_parts(parts).unwrap()
}

fn fs(scope: FilesystemScope, access: FilesystemAccess) -> CapabilityRequest {
    CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(scope, access))
}

fn net(
    scope: crate::component_manifest_types::NetworkScope,
    protocol: crate::component_manifest_types::NetworkProtocol,
    operation: crate::component_manifest_types::NetworkOperation,
) -> CapabilityRequest {
    CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
        scope, protocol, operation,
    ))
}

fn device(class: DeviceClass, access: DeviceAccess) -> CapabilityRequest {
    CapabilityRequest::Device(DeviceCapabilityRequest::new(class, access))
}

fn service(id: &str, operation: ServiceOperation) -> CapabilityRequest {
    CapabilityRequest::Service(ServiceCapabilityRequest::new(
        ServiceId::new(id).unwrap(),
        operation,
    ))
}

fn compute(class: AcceleratorClass, access: ComputeAccess) -> CapabilityRequest {
    CapabilityRequest::Compute(ComputeCapabilityRequest::new(class, access))
}

fn pair(
    name: &'static str,
    left: SourceManifestV3Parts,
    right: SourceManifestV3Parts,
    dimension: SemanticDimension,
) -> DistinctionCase {
    DistinctionCase {
        name,
        left: source(left),
        right: source(right),
        expected_dimension: dimension,
    }
}

fn cases() -> Vec<DistinctionCase> {
    let svc = DependencyId::from_service(ServiceId::new("org.example.r1.distinction.svc").unwrap());
    let svc2 =
        DependencyId::from_service(ServiceId::new("org.example.r1.distinction.svc2").unwrap());
    let cmp = DependencyId::from_component(
        ComponentId::new("org.example.r1.distinction.component").unwrap(),
    );
    let cmp2 = DependencyId::from_component(
        ComponentId::new("org.example.r1.distinction.component2").unwrap(),
    );
    let mut output = Vec::new();

    macro_rules! base_pair {
        ($name:literal, $dimension:ident, $field:ident = $value:expr) => {{
            let left = base_parts(&[], &[], &[], false);
            let mut right = base_parts(&[], &[], &[], false);
            right.$field = $value;
            output.push(pair($name, left, right, SemanticDimension::$dimension));
        }};
    }
    base_pair!(
        "component_id",
        ComponentId,
        component_id = ComponentId::new("org.example.r1.distinction.variant").unwrap()
    );
    base_pair!(
        "version_major",
        VersionMajor,
        component_version = ComponentVersion::with_prerelease(8, 8, 9, Some("rc.1")).unwrap()
    );
    base_pair!(
        "version_minor",
        VersionMinor,
        component_version = ComponentVersion::with_prerelease(7, 9, 9, Some("rc.1")).unwrap()
    );
    base_pair!(
        "version_patch",
        VersionPatch,
        component_version = ComponentVersion::with_prerelease(7, 8, 10, Some("rc.1")).unwrap()
    );
    base_pair!(
        "prerelease_presence",
        PrereleasePresence,
        component_version = ComponentVersion::new(7, 8, 9).unwrap()
    );
    base_pair!(
        "prerelease_value",
        PrereleaseValue,
        component_version = ComponentVersion::with_prerelease(7, 8, 9, Some("rc.2")).unwrap()
    );
    base_pair!("display_presence", DisplayPresence, display_name = None);
    base_pair!(
        "display_value",
        DisplayValue,
        display_name = Some(DisplayName::new("Other display").unwrap())
    );
    base_pair!(
        "architecture",
        Architecture,
        architecture = Architecture::Aarch64
    );
    {
        let left = base_parts(&[], &[], &[], false);
        let right = base_parts(&[], &[], &[], true);
        output.push(pair(
            "backend_entrypoint_variant",
            left,
            right,
            SemanticDimension::BackendEntrypointVariant,
        ));
    }
    {
        let left = base_parts(&[], &[], &[], false);
        let mut right = left.clone();
        right.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("other_target").unwrap());
        output.push(pair(
            "native_target",
            left,
            right,
            SemanticDimension::NativeTarget,
        ));
    }
    {
        let left = base_parts(&[], &[], &[], true);
        let mut right = left.clone();
        right.entrypoint =
            SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/other").unwrap());
        output.push(pair(
            "linux_target",
            left,
            right,
            SemanticDimension::LinuxTarget,
        ));
    }
    base_pair!(
        "memory_presence",
        MemoryPresence,
        memory_limit = OptionalLimit::Unspecified
    );
    base_pair!(
        "memory_value",
        MemoryValue,
        memory_limit = OptionalLimit::Limited(ByteCount::new(4097).unwrap())
    );
    base_pair!(
        "cpu_presence",
        CpuPresence,
        cpu_limit = OptionalLimit::Unspecified
    );
    base_pair!(
        "cpu_value",
        CpuValue,
        cpu_limit = OptionalLimit::Limited(MilliCores::new(501).unwrap())
    );
    base_pair!(
        "storage_presence",
        StoragePresence,
        storage_limit = OptionalLimit::Unspecified
    );
    base_pair!(
        "storage_value",
        StorageValue,
        storage_limit = OptionalLimit::Limited(ByteCount::new(8193).unwrap())
    );

    {
        let left = base_parts(&["org.example.r1.provided.a"], &[], &[], false);
        let right = base_parts(&[], &[], &[], false);
        output.push(pair(
            "provided_presence",
            left,
            right,
            SemanticDimension::ProvidedPresence,
        ));
    }
    {
        let left = base_parts(&["org.example.r1.provided.a"], &[], &[], false);
        let right = base_parts(&["org.example.r1.provided.b"], &[], &[], false);
        output.push(pair(
            "provided_value",
            left,
            right,
            SemanticDimension::ProvidedValue,
        ));
    }
    {
        let left = base_parts(&["org.example.r1.provided.a"], &[], &[], false);
        let right = base_parts(
            &["org.example.r1.provided.a", "org.example.r1.provided.b"],
            &[],
            &[],
            false,
        );
        output.push(pair(
            "provided_count",
            left,
            right,
            SemanticDimension::ProvidedCount,
        ));
    }
    {
        let left = base_parts(
            &["org.example.r1.provided.a", "org.example.r1.provided.b"],
            &[],
            &[],
            false,
        );
        let right = base_parts(
            &["org.example.r1.provided.a", "org.example.r1.provided.c"],
            &[],
            &[],
            false,
        );
        output.push(pair(
            "provided_membership",
            left,
            right,
            SemanticDimension::ProvidedMembership,
        ));
    }
    {
        let left = base_parts(&[], &[svc], &[], false);
        let right = base_parts(&[], &[], &[], false);
        output.push(pair(
            "required_service_presence",
            left,
            right,
            SemanticDimension::RequiredServicePresence,
        ));
    }
    {
        let left = base_parts(&[], &[svc], &[], false);
        let right = base_parts(&[], &[svc2], &[], false);
        output.push(pair(
            "required_service_value",
            left,
            right,
            SemanticDimension::RequiredServiceValue,
        ));
    }
    {
        let left = base_parts(&[], &[cmp], &[], false);
        let right = base_parts(&[], &[], &[], false);
        output.push(pair(
            "required_component_presence",
            left,
            right,
            SemanticDimension::RequiredComponentPresence,
        ));
    }
    {
        let left = base_parts(&[], &[cmp], &[], false);
        let right = base_parts(&[], &[cmp2], &[], false);
        output.push(pair(
            "required_component_value",
            left,
            right,
            SemanticDimension::RequiredComponentValue,
        ));
    }
    {
        let left = base_parts(&[], &[svc], &[], false);
        let right = base_parts(&[], &[cmp], &[], false);
        output.push(pair(
            "dependency_kind",
            left,
            right,
            SemanticDimension::DependencyKind,
        ));
    }
    {
        let left = base_parts(&[], &[svc], &[], false);
        let right = base_parts(&[], &[svc, cmp], &[], false);
        output.push(pair(
            "required_count",
            left,
            right,
            SemanticDimension::RequiredCount,
        ));
    }
    {
        let left = base_parts(&[], &[svc, cmp], &[], false);
        let right = base_parts(&[], &[svc, cmp2], &[], false);
        output.push(pair(
            "required_membership",
            left,
            right,
            SemanticDimension::RequiredMembership,
        ));
    }

    let cap_cases = [
        (
            "capability_presence",
            SemanticDimension::CapabilityPresence,
            vec![fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            vec![],
        ),
        (
            "capability_count",
            SemanticDimension::CapabilityCount,
            vec![fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    crate::component_manifest_types::NetworkScope::Loopback,
                    crate::component_manifest_types::NetworkProtocol::Tcp,
                    crate::component_manifest_types::NetworkOperation::Connect,
                ),
            ],
        ),
        (
            "capability_membership",
            SemanticDimension::CapabilityMembership,
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                net(
                    crate::component_manifest_types::NetworkScope::Loopback,
                    crate::component_manifest_types::NetworkProtocol::Tcp,
                    crate::component_manifest_types::NetworkOperation::Connect,
                ),
            ],
            vec![
                fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
                device(DeviceClass::Display, DeviceAccess::Shared),
            ],
        ),
        (
            "capability_class",
            SemanticDimension::CapabilityClass,
            vec![fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            vec![net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
        ),
        (
            "filesystem_scope",
            SemanticDimension::FilesystemScope,
            vec![fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            vec![fs(FilesystemScope::SharedData, FilesystemAccess::ReadOnly)],
        ),
        (
            "filesystem_access",
            SemanticDimension::FilesystemAccess,
            vec![fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )],
            vec![fs(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadWrite,
            )],
        ),
        (
            "network_scope",
            SemanticDimension::NetworkScope,
            vec![net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            vec![net(
                crate::component_manifest_types::NetworkScope::Internet,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
        ),
        (
            "network_protocol",
            SemanticDimension::NetworkProtocol,
            vec![net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            vec![net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Udp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
        ),
        (
            "network_operation",
            SemanticDimension::NetworkOperation,
            vec![net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )],
            vec![net(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Listen,
            )],
        ),
        (
            "device_class",
            SemanticDimension::DeviceClass,
            vec![device(DeviceClass::Display, DeviceAccess::Shared)],
            vec![device(DeviceClass::Camera, DeviceAccess::Shared)],
        ),
        (
            "device_access",
            SemanticDimension::DeviceAccess,
            vec![device(DeviceClass::Display, DeviceAccess::Shared)],
            vec![device(DeviceClass::Display, DeviceAccess::Exclusive)],
        ),
        (
            "service_operation",
            SemanticDimension::ServiceOperation,
            vec![service(
                "org.example.r1.distinction.svc",
                ServiceOperation::Invoke,
            )],
            vec![service(
                "org.example.r1.distinction.svc",
                ServiceOperation::Subscribe,
            )],
        ),
        (
            "accelerator_class",
            SemanticDimension::AcceleratorClass,
            vec![compute(AcceleratorClass::Gpu, ComputeAccess::Shared)],
            vec![compute(AcceleratorClass::Npu, ComputeAccess::Shared)],
        ),
        (
            "accelerator_access",
            SemanticDimension::AcceleratorAccess,
            vec![compute(AcceleratorClass::Gpu, ComputeAccess::Shared)],
            vec![compute(AcceleratorClass::Gpu, ComputeAccess::Exclusive)],
        ),
    ];
    for (name, dimension, left_caps, right_caps) in cap_cases {
        let required = if left_caps.iter().any(|value| value.as_service().is_some())
            || right_caps.iter().any(|value| value.as_service().is_some())
        {
            vec![svc]
        } else {
            vec![]
        };
        output.push(pair(
            name,
            base_parts(&[], &required, &left_caps, false),
            base_parts(&[], &required, &right_caps, false),
            dimension,
        ));
    }
    {
        let left_caps = vec![service(
            "org.example.r1.distinction.svc",
            ServiceOperation::Invoke,
        )];
        let right_caps = vec![service(
            "org.example.r1.distinction.svc2",
            ServiceOperation::Invoke,
        )];
        output.push(pair(
            "service_id",
            base_parts(&[], &[svc], &left_caps, false),
            base_parts(&[], &[svc2], &right_caps, false),
            SemanticDimension::ServiceId,
        ));
    }
    assert!(output.len() >= 40);
    output
}

fn semantic_differences(
    left: &ValidatedManifestV3,
    right: &ValidatedManifestV3,
) -> Vec<SemanticDimension> {
    let mut differences = Vec::new();
    if left.component_id() != right.component_id() {
        differences.push(SemanticDimension::ComponentId);
    }
    if left.component_version().major() != right.component_version().major() {
        differences.push(SemanticDimension::VersionMajor);
    }
    if left.component_version().minor() != right.component_version().minor() {
        differences.push(SemanticDimension::VersionMinor);
    }
    if left.component_version().patch() != right.component_version().patch() {
        differences.push(SemanticDimension::VersionPatch);
    }
    if left.component_version().is_prerelease() != right.component_version().is_prerelease() {
        differences.push(SemanticDimension::PrereleasePresence);
    }
    if left.component_version().prerelease_str() != right.component_version().prerelease_str()
        && left.component_version().is_prerelease()
        && right.component_version().is_prerelease()
    {
        differences.push(SemanticDimension::PrereleaseValue);
    }
    if left.display_name().is_some() != right.display_name().is_some() {
        differences.push(SemanticDimension::DisplayPresence);
    }
    if left.display_name() != right.display_name()
        && left.display_name().is_some()
        && right.display_name().is_some()
    {
        differences.push(SemanticDimension::DisplayValue);
    }
    if left.architecture() != right.architecture() {
        differences.push(SemanticDimension::Architecture);
    }
    if left.execution_backend() != right.execution_backend() {
        differences.push(SemanticDimension::BackendEntrypointVariant);
    }
    if left.entrypoint() != right.entrypoint() {
        match (left.entrypoint(), right.entrypoint()) {
            (SourceEntrypoint::Native(_), SourceEntrypoint::Native(_)) => {
                differences.push(SemanticDimension::NativeTarget)
            }
            (SourceEntrypoint::Linux(_), SourceEntrypoint::Linux(_)) => {
                differences.push(SemanticDimension::LinuxTarget)
            }
            _ => {}
        }
    }
    if left.memory_limit() != right.memory_limit() {
        differences.push(
            if left.memory_limit().is_unspecified() || right.memory_limit().is_unspecified() {
                SemanticDimension::MemoryPresence
            } else {
                SemanticDimension::MemoryValue
            },
        );
    }
    if left.cpu_limit() != right.cpu_limit() {
        differences.push(
            if left.cpu_limit().is_unspecified() || right.cpu_limit().is_unspecified() {
                SemanticDimension::CpuPresence
            } else {
                SemanticDimension::CpuValue
            },
        );
    }
    if left.storage_limit() != right.storage_limit() {
        differences.push(
            if left.storage_limit().is_unspecified() || right.storage_limit().is_unspecified() {
                SemanticDimension::StoragePresence
            } else {
                SemanticDimension::StorageValue
            },
        );
    }
    let lp = left
        .service_dependencies()
        .provided_iter()
        .collect::<Vec<_>>();
    let rp = right
        .service_dependencies()
        .provided_iter()
        .collect::<Vec<_>>();
    if lp.len() != rp.len() {
        differences.push(if lp.is_empty() || rp.is_empty() {
            SemanticDimension::ProvidedPresence
        } else {
            SemanticDimension::ProvidedCount
        });
    } else if lp != rp {
        differences.push(if lp.len() == 1 {
            SemanticDimension::ProvidedValue
        } else {
            SemanticDimension::ProvidedMembership
        });
    }
    let lreq = left
        .service_dependencies()
        .required_iter()
        .collect::<Vec<_>>();
    let rreq = right
        .service_dependencies()
        .required_iter()
        .collect::<Vec<_>>();
    let lc = left.capability_requests().iter().collect::<Vec<_>>();
    let rc = right.capability_requests().iter().collect::<Vec<_>>();
    let linked_service_id = lreq.len() == rreq.len()
        && lc.len() == rc.len()
        && lc.len() == 1
        && matches!(
            (lc[0], rc[0]),
            (CapabilityRequest::Service(_), CapabilityRequest::Service(_))
        )
        && lreq != rreq;
    if lreq.len() != rreq.len() {
        differences.push(if lreq.is_empty() || rreq.is_empty() {
            if lreq.iter().any(DependencyId::is_service)
                || rreq.iter().any(DependencyId::is_service)
            {
                SemanticDimension::RequiredServicePresence
            } else {
                SemanticDimension::RequiredComponentPresence
            }
        } else {
            SemanticDimension::RequiredCount
        });
    } else if lreq != rreq && !linked_service_id {
        differences.push(if lreq.len() == 1 {
            match (lreq[0], rreq[0]) {
                (DependencyId::Service(_), DependencyId::Service(_)) => {
                    SemanticDimension::RequiredServiceValue
                }
                (DependencyId::Component(_), DependencyId::Component(_)) => {
                    SemanticDimension::RequiredComponentValue
                }
                _ => SemanticDimension::DependencyKind,
            }
        } else {
            SemanticDimension::RequiredMembership
        });
    }
    if linked_service_id {
        differences.push(SemanticDimension::ServiceId);
    }
    if lc.len() != rc.len() {
        differences.push(if lc.is_empty() || rc.is_empty() {
            SemanticDimension::CapabilityPresence
        } else {
            SemanticDimension::CapabilityCount
        });
    } else if lc != rc && !linked_service_id {
        if lc.len() == 1 && lc[0].class() != rc[0].class() {
            differences.push(SemanticDimension::CapabilityClass);
        } else if lc.len() == 1 {
            differences.push(match (lc[0], rc[0]) {
                (CapabilityRequest::Filesystem(a), CapabilityRequest::Filesystem(b))
                    if a.scope() != b.scope() =>
                {
                    SemanticDimension::FilesystemScope
                }
                (CapabilityRequest::Filesystem(a), CapabilityRequest::Filesystem(b))
                    if a.access() != b.access() =>
                {
                    SemanticDimension::FilesystemAccess
                }
                (CapabilityRequest::Network(a), CapabilityRequest::Network(b))
                    if a.scope() != b.scope() =>
                {
                    SemanticDimension::NetworkScope
                }
                (CapabilityRequest::Network(a), CapabilityRequest::Network(b))
                    if a.protocol() != b.protocol() =>
                {
                    SemanticDimension::NetworkProtocol
                }
                (CapabilityRequest::Network(a), CapabilityRequest::Network(b))
                    if a.operation() != b.operation() =>
                {
                    SemanticDimension::NetworkOperation
                }
                (CapabilityRequest::Device(a), CapabilityRequest::Device(b))
                    if a.device_class() != b.device_class() =>
                {
                    SemanticDimension::DeviceClass
                }
                (CapabilityRequest::Device(a), CapabilityRequest::Device(b))
                    if a.access() != b.access() =>
                {
                    SemanticDimension::DeviceAccess
                }
                (CapabilityRequest::Service(a), CapabilityRequest::Service(b))
                    if a.service_id() != b.service_id() =>
                {
                    SemanticDimension::ServiceId
                }
                (CapabilityRequest::Service(a), CapabilityRequest::Service(b))
                    if a.operation() != b.operation() =>
                {
                    SemanticDimension::ServiceOperation
                }
                (CapabilityRequest::Compute(a), CapabilityRequest::Compute(b))
                    if a.accelerator_class() != b.accelerator_class() =>
                {
                    SemanticDimension::AcceleratorClass
                }
                (CapabilityRequest::Compute(a), CapabilityRequest::Compute(b))
                    if a.access() != b.access() =>
                {
                    SemanticDimension::AcceleratorAccess
                }
                _ => SemanticDimension::CapabilityMembership,
            });
        } else {
            differences.push(SemanticDimension::CapabilityMembership);
        }
    }
    differences
}

#[test]
fn all_distinction_cases_change_exactly_one_semantic_dimension() {
    let cases = cases();
    assert!(cases.len() >= 40);
    for case in &cases {
        let left = validate_manifest_v3(&case.left).unwrap();
        let right = validate_manifest_v3(&case.right).unwrap();
        assert_eq!(
            semantic_differences(&left, &right),
            vec![case.expected_dimension],
            "{}",
            case.name
        );
        let left_canonical = canonicalize_v3(&left);
        let right_canonical = canonicalize_v3(&right);
        assert_ne!(
            left_canonical, right_canonical,
            "canonical equality for {}",
            case.name
        );
        let mut left_frame =
            vec![0; crate::component_manifest_canonical::encoded_len_v3(&left_canonical) as usize];
        let mut right_frame =
            vec![0; crate::component_manifest_canonical::encoded_len_v3(&right_canonical) as usize];
        let left_frame = encode_v3_into(&left_canonical, &mut left_frame).unwrap();
        let right_frame = encode_v3_into(&right_canonical, &mut right_frame).unwrap();
        assert_ne!(left_frame, right_frame, "frame equality for {}", case.name);
        assert_ne!(
            fingerprint_v3(&left_canonical),
            fingerprint_v3(&right_canonical),
            "fingerprint equality for {}",
            case.name
        );
    }
    println!(
        "exact_one_dimension_cases={} mislabeled=0 multi_dimensional=0",
        cases.len()
    );
}
