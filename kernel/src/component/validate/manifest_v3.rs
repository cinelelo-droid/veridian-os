//! Validated Schema V3 manifest boundary (CM-5B).
//!
//! This boundary validates service dependencies first and then capability
//! requests using the existing CM-4A and CM-5A validators. It produces local,
//! policy-neutral declaration data only: no provider, grant, authorization,
//! hardware, mount, socket, or lifecycle state is created.

use crate::component::types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    ManifestVersion, MilliCores, OptionalLimit, SourceEntrypoint, SourceManifestV3,
};

use super::{
    validate_capability_requests, validate_service_dependencies, CapabilityRequestValidationError,
    ServiceDependencyValidationError, ValidatedCapabilityRequests, ValidatedServiceDependencies,
};

/// Validation failure for a Schema V3 source manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestV3ValidationError {
    /// The CM-4A service/dependency declaration failed first-stage validation.
    ServiceDependencies(ServiceDependencyValidationError),
    /// The CM-5A capability-request declaration failed second-stage validation.
    CapabilityRequests(CapabilityRequestValidationError),
}

/// Schema V3 manifest after local semantic validation.
///
/// The type has private fields and no public constructor. It retains only the
/// validated fixed-capacity service/dependency and capability-request models;
/// it is not authorization, policy approval, resolution, or a grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedManifestV3 {
    manifest_version: ManifestVersion,
    component_id: ComponentId,
    component_version: ComponentVersion,
    display_name: Option<DisplayName>,
    architecture: Architecture,
    execution_backend: ExecutionBackend,
    entrypoint: SourceEntrypoint,
    memory_limit: OptionalLimit<ByteCount>,
    cpu_limit: OptionalLimit<MilliCores>,
    storage_limit: OptionalLimit<ByteCount>,
    service_dependencies: ValidatedServiceDependencies,
    capability_requests: ValidatedCapabilityRequests,
}

impl ValidatedManifestV3 {
    /// Schema version, always `3.0` for this type.
    pub const fn manifest_version(&self) -> ManifestVersion {
        self.manifest_version
    }
    /// Component identity.
    pub const fn component_id(&self) -> ComponentId {
        self.component_id
    }
    /// Component release version.
    pub const fn component_version(&self) -> ComponentVersion {
        self.component_version
    }
    /// Optional display name.
    pub const fn display_name(&self) -> Option<DisplayName> {
        self.display_name
    }
    /// Architecture declaration.
    pub const fn architecture(&self) -> Architecture {
        self.architecture
    }
    /// Backend declaration.
    pub const fn execution_backend(&self) -> ExecutionBackend {
        self.execution_backend
    }
    /// Structurally compatible entrypoint.
    pub const fn entrypoint(&self) -> SourceEntrypoint {
        self.entrypoint
    }
    /// Optional memory limit request.
    pub const fn memory_limit(&self) -> OptionalLimit<ByteCount> {
        self.memory_limit
    }
    /// Optional CPU limit request.
    pub const fn cpu_limit(&self) -> OptionalLimit<MilliCores> {
        self.cpu_limit
    }
    /// Optional storage limit request.
    pub const fn storage_limit(&self) -> OptionalLimit<ByteCount> {
        self.storage_limit
    }
    /// Validated, canonically ordered service/dependency declarations.
    pub const fn service_dependencies(&self) -> &ValidatedServiceDependencies {
        &self.service_dependencies
    }
    /// Validated, canonically ordered capability requests.
    pub const fn capability_requests(&self) -> &ValidatedCapabilityRequests {
        &self.capability_requests
    }
}

/// Validate a Schema V3 source manifest in the required two-stage order.
#[allow(clippy::result_large_err)]
pub fn validate_manifest_v3(
    source: &SourceManifestV3,
) -> Result<ValidatedManifestV3, ManifestV3ValidationError> {
    let service_dependencies =
        validate_service_dependencies(source.component_id(), source.service_dependencies().clone())
            .map_err(ManifestV3ValidationError::ServiceDependencies)?;
    let capability_requests =
        validate_capability_requests(&service_dependencies, source.capability_requests().clone())
            .map_err(ManifestV3ValidationError::CapabilityRequests)?;

    Ok(ValidatedManifestV3 {
        manifest_version: source.manifest_version(),
        component_id: source.component_id(),
        component_version: source.component_version(),
        display_name: source.display_name(),
        architecture: source.architecture(),
        execution_backend: source.execution_backend(),
        entrypoint: source.entrypoint(),
        memory_limit: source.memory_limit(),
        cpu_limit: source.cpu_limit(),
        storage_limit: source.storage_limit(),
        service_dependencies,
        capability_requests,
    })
}

#[cfg(test)]
mod tests;
