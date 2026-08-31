//! Policy-neutral projection of validated Schema V3 intent (CM-5C).
//!
//! `ValidatedComponentRequestV1` is a bounded copy of policy-relevant,
//! already-validated declaration data. It contains no display metadata,
//! source spelling, raw declarations, canonical/binary/fingerprint data,
//! policy result, grant, handle, provider, or authorization state.

// ported: no_std inherited from kernel crate
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use crate::component::types::{
    Architecture, ByteCount, CapabilityRequest, ComponentId, ComponentVersion, DependencyId,
    ExecutionBackend, MilliCores, OptionalLimit, ServiceId, SourceEntrypoint,
    MAX_CAPABILITY_REQUESTS, MAX_PROVIDED_SERVICES, MAX_REQUIRED_DEPENDENCIES,
};
use crate::component::validate::ValidatedManifestV3;

/// A versioned, policy-neutral copy of validated component intent.
///
/// `display_name` is deliberately absent: it is presentational metadata and
/// must not affect a future policy decision. Every retained field is copied
/// into bounded storage; no validated or canonical manifest is retained.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedComponentRequestV1 {
    source_manifest_version: crate::component::types::ManifestVersion,
    component_id: ComponentId,
    component_version: ComponentVersion,
    architecture: Architecture,
    execution_backend: ExecutionBackend,
    entrypoint: SourceEntrypoint,
    memory_limit: OptionalLimit<ByteCount>,
    cpu_limit: OptionalLimit<MilliCores>,
    storage_limit: OptionalLimit<ByteCount>,
    provided_services: [Option<ServiceId>; MAX_PROVIDED_SERVICES as usize],
    provided_len: u8,
    required_dependencies: [Option<DependencyId>; MAX_REQUIRED_DEPENDENCIES as usize],
    required_len: u8,
    capability_requests: [Option<CapabilityRequest>; MAX_CAPABILITY_REQUESTS as usize],
    capability_len: u8,
}

impl ValidatedComponentRequestV1 {
    /// Validated source manifest schema version.
    pub const fn source_manifest_version(&self) -> crate::component::types::ManifestVersion {
        self.source_manifest_version
    }

    /// Component identity.
    pub const fn component_id(&self) -> ComponentId {
        self.component_id
    }

    /// Component release version.
    pub const fn component_version(&self) -> ComponentVersion {
        self.component_version
    }

    /// Declared architecture.
    pub const fn architecture(&self) -> Architecture {
        self.architecture
    }

    /// Declared execution backend.
    pub const fn execution_backend(&self) -> ExecutionBackend {
        self.execution_backend
    }

    /// Validated entrypoint declaration.
    pub const fn entrypoint(&self) -> SourceEntrypoint {
        self.entrypoint
    }

    /// Requested memory ceiling.
    pub const fn memory_limit(&self) -> OptionalLimit<ByteCount> {
        self.memory_limit
    }

    /// Requested CPU ceiling.
    pub const fn cpu_limit(&self) -> OptionalLimit<MilliCores> {
        self.cpu_limit
    }

    /// Requested storage ceiling.
    pub const fn storage_limit(&self) -> OptionalLimit<ByteCount> {
        self.storage_limit
    }

    /// Number of copied provided services.
    pub const fn provided_service_count(&self) -> u8 {
        self.provided_len
    }

    /// Copied provided service at `index`.
    pub const fn provided_service_at(&self, index: u8) -> Option<ServiceId> {
        if (index as usize) < self.provided_len as usize {
            self.provided_services[index as usize]
        } else {
            None
        }
    }

    /// Number of copied required dependencies.
    pub const fn required_dependency_count(&self) -> u8 {
        self.required_len
    }

    /// Copied required dependency at `index`.
    pub const fn required_dependency_at(&self, index: u8) -> Option<DependencyId> {
        if (index as usize) < self.required_len as usize {
            self.required_dependencies[index as usize]
        } else {
            None
        }
    }

    /// Number of copied capability requests.
    pub const fn capability_request_count(&self) -> u8 {
        self.capability_len
    }

    /// Copied capability request at `index`.
    pub const fn capability_request_at(&self, index: u8) -> Option<CapabilityRequest> {
        if (index as usize) < self.capability_len as usize {
            self.capability_requests[index as usize]
        } else {
            None
        }
    }

    /// Iterate over copied provided services in validated canonical order.
    pub fn provided_services(&self) -> impl Iterator<Item = ServiceId> + '_ {
        self.provided_services[..self.provided_len as usize]
            .iter()
            .filter_map(|entry| *entry)
    }

    /// Iterate over copied required dependencies in validated canonical order.
    pub fn required_dependencies(&self) -> impl Iterator<Item = DependencyId> + '_ {
        self.required_dependencies[..self.required_len as usize]
            .iter()
            .filter_map(|entry| *entry)
    }

    /// Iterate over copied capability requests in validated canonical order.
    pub fn capability_requests(&self) -> impl Iterator<Item = CapabilityRequest> + '_ {
        self.capability_requests[..self.capability_len as usize]
            .iter()
            .filter_map(|entry| *entry)
    }
}

/// Project a validated Schema V3 manifest into a bounded policy-neutral copy.
///
/// The function is infallible because `ValidatedManifestV3` already proves all
/// structural and local semantic bounds. It does not canonicalize, encode,
/// fingerprint, authorize, select providers, resolve dependencies, or grant
/// anything.
pub fn project_validated_component_request_v1(
    manifest: &ValidatedManifestV3,
) -> ValidatedComponentRequestV1 {
    let service_dependencies = manifest.service_dependencies();
    let mut provided_services = [None; MAX_PROVIDED_SERVICES as usize];
    let provided_len = service_dependencies.provided_len();
    let mut index = 0u8;
    while index < provided_len {
        provided_services[index as usize] = service_dependencies.provided_at(index);
        index += 1;
    }

    let mut required_dependencies = [None; MAX_REQUIRED_DEPENDENCIES as usize];
    let required_len = service_dependencies.required_len();
    let mut index = 0u8;
    while index < required_len {
        required_dependencies[index as usize] = service_dependencies.required_at(index);
        index += 1;
    }

    let capability_source = manifest.capability_requests();
    let mut capability_requests = [None; MAX_CAPABILITY_REQUESTS as usize];
    let capability_len = capability_source.len();
    let mut index = 0u8;
    while index < capability_len {
        capability_requests[index as usize] = capability_source.get(index);
        index += 1;
    }

    ValidatedComponentRequestV1 {
        source_manifest_version: manifest.manifest_version(),
        component_id: manifest.component_id(),
        component_version: manifest.component_version(),
        architecture: manifest.architecture(),
        execution_backend: manifest.execution_backend(),
        entrypoint: manifest.entrypoint(),
        memory_limit: manifest.memory_limit(),
        cpu_limit: manifest.cpu_limit(),
        storage_limit: manifest.storage_limit(),
        provided_services,
        provided_len,
        required_dependencies,
        required_len,
        capability_requests,
        capability_len,
    }
}
