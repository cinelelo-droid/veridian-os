#![allow(dead_code)]
//! Shared CM-6C test construction helpers.
//!
//! These build `CanonicalManifestV3` values through the real source -> validate
//! -> canonical pipeline, exactly as the CM-6B suites do. They never call the
//! CM-6C encoder, length, fingerprint, or inspector.

pub mod dynamic;
pub mod expect;
pub mod golden_cases;
pub mod inspector;

use crate::component_manifest_canonical::{canonicalize_v3, CanonicalManifestV3};
use crate::component_manifest_lifecycle_model::{component_revision_v1, ComponentRevisionV1};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations,
    ComponentId, ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    DeviceAccess, DeviceCapabilityRequest, DeviceClass, DisplayName, ExecutionBackend,
    FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope, LinuxGuestExecutable,
    ManifestVersion, MilliCores, NativeSymbol, NetworkCapabilityRequest, NetworkOperation,
    NetworkProtocol, NetworkScope, OptionalLimit, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceCapabilityRequest, ServiceDependencyDeclarations,
    ServiceId, ServiceOperation, SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;

#[derive(Clone, Copy)]
pub struct ManifestParts<'a> {
    pub id: &'a str,
    pub version: (u32, u32, u32, Option<&'a str>),
    pub display: Option<&'a str>,
    pub architecture: Architecture,
    pub backend: ExecutionBackend,
    pub entrypoint: SourceEntrypoint,
    pub memory: OptionalLimit<ByteCount>,
    pub cpu: OptionalLimit<MilliCores>,
    pub storage: OptionalLimit<ByteCount>,
    pub provided: &'a [ServiceId],
    pub required: &'a [DependencyId],
    pub capabilities: &'a [CapabilityRequest],
}

pub fn base_parts() -> ManifestParts<'static> {
    ManifestParts {
        id: "org.example.cm6c",
        version: (1, 0, 0, None),
        display: None,
        architecture: Architecture::X86_64,
        backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("cm6c_entry").unwrap()),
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

pub fn service(id: &str) -> ServiceId {
    ServiceId::new(id).unwrap()
}

pub fn service_dependency(id: &str) -> DependencyId {
    DependencyId::from_service(service(id))
}

pub fn component_dependency(id: &str) -> DependencyId {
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

pub fn compute_request(class: AcceleratorClass, access: ComputeAccess) -> CapabilityRequest {
    CapabilityRequest::Compute(ComputeCapabilityRequest::new(class, access))
}

pub fn native_entry(symbol: &str) -> SourceEntrypoint {
    SourceEntrypoint::Native(NativeSymbol::new(symbol).unwrap())
}

pub fn linux_entry(path: &str) -> SourceEntrypoint {
    SourceEntrypoint::Linux(LinuxGuestExecutable::new(path).unwrap())
}

pub fn mem(value: u64) -> OptionalLimit<ByteCount> {
    OptionalLimit::Limited(ByteCount::new(value).unwrap())
}

pub fn cpu(value: u32) -> OptionalLimit<MilliCores> {
    OptionalLimit::Limited(MilliCores::new(value).unwrap())
}

/// Build a valid identifier of exactly 128 bytes.
///
/// Layout: `org` (3) + `.` + 60-byte segment + `.` + 63-byte segment = 128.
/// Every segment respects the 63-byte bound and the lowercase grammar.
pub fn id_128(kind: &str, index: u32) -> String {
    let mut seg1 = format!("cm6c-{kind}-{:06}", index % 1_000_000);
    while seg1.len() < 60 {
        seg1.push('m');
    }
    seg1.truncate(60);
    let mut seg2 = format!("s{:08}", index);
    while seg2.len() < 63 {
        seg2.push('n');
    }
    seg2.truncate(63);
    let out = format!("org.{seg1}.{seg2}");
    assert_eq!(out.len(), 128);
    out
}

/// A valid 128-byte service identifier.
pub fn service_id_128(kind: &str, index: u32) -> ServiceId {
    ServiceId::new(&id_128(kind, index)).unwrap()
}

/// A valid 128-byte component identifier.
pub fn component_id_128(kind: &str, index: u32) -> ComponentId {
    ComponentId::new(&id_128(kind, index)).unwrap()
}

/// A valid 192-byte Linux guest path.
pub fn linux_path_192(kind: &str, index: u32) -> String {
    let mut out = format!("/opt/cm6c/{kind}/exec{:06}", index % 1_000_000);
    while out.len() < 192 {
        out.push('p');
    }
    out.truncate(192);
    assert_eq!(out.len(), 192);
    LinuxGuestExecutable::new(&out).unwrap();
    out
}

/// A valid 64-byte native symbol.
pub fn native_symbol_64(kind: &str, index: u32) -> String {
    let mut out = format!("cm6c_{kind}_{:06}", index % 1_000_000);
    while out.len() < 64 {
        out.push('s');
    }
    out.truncate(64);
    assert_eq!(out.len(), 64);
    NativeSymbol::new(&out).unwrap();
    out
}

/// A valid 96-byte ASCII display name.
pub fn display_96(kind: &str, index: u32) -> String {
    let mut out = format!("CM6C Display {kind} {:06}", index % 1_000_000);
    while out.len() < 96 {
        out.push('D');
    }
    out.truncate(96);
    assert_eq!(out.len(), 96);
    DisplayName::new(&out).unwrap();
    out
}

/// A valid 32-byte prerelease identifier.
pub fn prerelease_32(kind: &str, index: u32) -> String {
    let mut out = format!("pre.{kind}.{:06}", index % 1_000_000);
    while out.len() < 32 {
        out.push('r');
    }
    out.truncate(32);
    assert_eq!(out.len(), 32);
    out
}
