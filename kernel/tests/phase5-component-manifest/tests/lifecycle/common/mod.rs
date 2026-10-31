#![allow(dead_code)]

pub mod cm6b_dynamic;
pub mod cm6b_max;
pub mod cm6b_oracle;
pub mod oracle;

use crate::component_manifest_canonical::{canonicalize_v3, CanonicalManifestV3};
use crate::component_manifest_lifecycle_model::{component_revision_v1, ComponentRevisionV1};
use crate::component_manifest_types::{
    Architecture, CapabilityRequest, CapabilityRequestDeclarations, ComponentId, ComponentVersion,
    ComputeAccess, ComputeCapabilityRequest, DependencyId, DeviceAccess, DeviceCapabilityRequest,
    DeviceClass, DisplayName, ExecutionBackend, FilesystemAccess, FilesystemCapabilityRequest,
    FilesystemScope, ManifestVersion, MilliCores, NativeSymbol, NetworkCapabilityRequest,
    NetworkOperation, NetworkProtocol, NetworkScope, OptionalLimit, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceCapabilityRequest, ServiceDependencyDeclarations,
    ServiceId, ServiceOperation, SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;

#[derive(Clone, Copy)]
pub struct ManifestParts<'a> {
    pub id: &'static str,
    pub version: (u32, u32, u32, Option<&'static str>),
    pub display: Option<&'static str>,
    pub architecture: Architecture,
    pub backend: ExecutionBackend,
    pub entrypoint: SourceEntrypoint,
    pub memory: OptionalLimit<crate::component_manifest_types::ByteCount>,
    pub cpu: OptionalLimit<MilliCores>,
    pub storage: OptionalLimit<crate::component_manifest_types::ByteCount>,
    pub provided: &'a [ServiceId],
    pub required: &'a [DependencyId],
    pub capabilities: &'a [CapabilityRequest],
}

pub fn base_parts() -> ManifestParts<'static> {
    ManifestParts {
        id: "org.example.cm6a",
        version: (1, 0, 0, None),
        display: None,
        architecture: Architecture::X86_64,
        backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("cm6a_entry").unwrap()),
        memory: OptionalLimit::Unspecified,
        cpu: OptionalLimit::Unspecified,
        storage: OptionalLimit::Unspecified,
        provided: &[],
        required: &[],
        capabilities: &[],
    }
}

pub fn source(parts: ManifestParts<'_>) -> SourceManifestV3 {
    let component_id = ComponentId::new(parts.id).unwrap();
    let component_version = ComponentVersion::with_prerelease(
        parts.version.0,
        parts.version.1,
        parts.version.2,
        parts.version.3,
    )
    .unwrap();
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id,
        display_name: parts.display.map(|value| DisplayName::new(value).unwrap()),
        component_version,
        architecture: parts.architecture,
        execution_backend: parts.backend,
        entrypoint: parts.entrypoint,
        memory_limit: parts.memory,
        cpu_limit: parts.cpu,
        storage_limit: parts.storage,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(parts.provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(parts.required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(parts.capabilities)
            .unwrap(),
    })
    .unwrap()
}

pub fn canonical(parts: ManifestParts<'_>) -> CanonicalManifestV3 {
    let manifest = source(parts);
    canonicalize_v3(&validate_manifest_v3(&manifest).unwrap())
}

pub fn revision(parts: ManifestParts<'_>) -> ComponentRevisionV1 {
    component_revision_v1(&canonical(parts))
}

pub fn base_revision() -> ComponentRevisionV1 {
    revision(base_parts())
}

pub fn manifest_with_revision(seed: u64) -> ManifestParts<'static> {
    let mut parts = base_parts();
    parts.id = match seed % 4 {
        0 => "org.example.cm6a.zero",
        1 => "org.example.cm6a.one",
        2 => "org.example.cm6a.two",
        _ => "org.example.cm6a.three",
    };
    parts.version = (
        (seed as u32 % 1_000_000) + 1,
        (seed as u32 / 1_000_000) % 1_000,
        0,
        None,
    );
    parts
}

pub fn same_component_parts(seed: u64) -> ManifestParts<'static> {
    let mut parts = base_parts();
    parts.version = (
        (seed as u32 % 1_000_000) + 1,
        (seed as u32 / 1_000_000) % 1_000,
        (seed as u32 / 1_000_000_000) % 1_000,
        if seed % 5 == 0 { Some("alpha") } else { None },
    );
    parts
}

pub fn service(id: &'static str) -> ServiceId {
    ServiceId::new(id).unwrap()
}

pub fn service_dependency(id: &'static str) -> DependencyId {
    DependencyId::from_service(service(id))
}

pub fn component_dependency(id: &'static str) -> DependencyId {
    DependencyId::from_component(ComponentId::new(id).unwrap())
}

pub fn filesystem_request(scope: FilesystemScope, access: FilesystemAccess) -> CapabilityRequest {
    CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(scope, access))
}

pub fn network_request(
    scope: NetworkScope,
    protocol: NetworkProtocol,
    operation: NetworkOperation,
) -> CapabilityRequest {
    CapabilityRequest::Network(NetworkCapabilityRequest::new(scope, protocol, operation))
}

pub fn device_request(class: DeviceClass, access: DeviceAccess) -> CapabilityRequest {
    CapabilityRequest::Device(DeviceCapabilityRequest::new(class, access))
}

pub fn service_request(id: ServiceId, operation: ServiceOperation) -> CapabilityRequest {
    CapabilityRequest::Service(ServiceCapabilityRequest::new(id, operation))
}

pub fn compute_request(
    class: crate::component_manifest_types::AcceleratorClass,
    access: ComputeAccess,
) -> CapabilityRequest {
    CapabilityRequest::Compute(ComputeCapabilityRequest::new(class, access))
}
