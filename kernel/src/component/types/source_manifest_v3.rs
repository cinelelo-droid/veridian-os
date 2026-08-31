//! Schema V3 source-level manifest declaration (CM-5B).
//!
//! Schema V3 extends Schema V2 with one bounded capability-request
//! declaration list. Construction performs only structural checks: version
//! `3.0` and backend/entrypoint compatibility. Duplicate, conflicting,
//! redundant, and dependency-missing requests remain source data and are
//! rejected only by the validation crate.

use super::capability_request::CapabilityRequestDeclarations;
use super::display_name::DisplayName;
use super::entrypoint::SourceEntrypoint;
use super::limits::{ByteCount, MilliCores, OptionalLimit};
use super::service_dependency::ServiceDependencyDeclarations;
use super::{Architecture, ComponentId, ComponentVersion, ExecutionBackend, ManifestVersion};

/// Structural construction error for [`SourceManifestV3`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceManifestV3Error {
    /// The supplied manifest version is not exactly `3.0`.
    UnsupportedManifestVersion,
    /// The backend and entrypoint kinds are incompatible.
    BackendEntrypointMismatch,
}

/// Bundle of fields used to assemble a [`SourceManifestV3`].
#[derive(Debug, Clone)]
pub struct SourceManifestV3Parts {
    /// Schema version (must be `3.0`).
    pub manifest_version: ManifestVersion,
    /// Component identity.
    pub component_id: ComponentId,
    /// Optional display name.
    pub display_name: Option<DisplayName>,
    /// Component release version.
    pub component_version: ComponentVersion,
    /// Architecture declaration.
    pub architecture: Architecture,
    /// Backend declaration.
    pub execution_backend: ExecutionBackend,
    /// Entrypoint declaration.
    pub entrypoint: SourceEntrypoint,
    /// Memory request.
    pub memory_limit: OptionalLimit<ByteCount>,
    /// CPU request.
    pub cpu_limit: OptionalLimit<MilliCores>,
    /// Storage request.
    pub storage_limit: OptionalLimit<ByteCount>,
    /// Provided services and required dependencies, in source order.
    pub service_dependencies: ServiceDependencyDeclarations,
    /// Capability requests, in source order.
    pub capability_requests: CapabilityRequestDeclarations,
}

/// Parsed Schema V3 source declaration after structural checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceManifestV3 {
    manifest_version: ManifestVersion,
    component_id: ComponentId,
    display_name: Option<DisplayName>,
    component_version: ComponentVersion,
    architecture: Architecture,
    execution_backend: ExecutionBackend,
    entrypoint: SourceEntrypoint,
    memory_limit: OptionalLimit<ByteCount>,
    cpu_limit: OptionalLimit<MilliCores>,
    storage_limit: OptionalLimit<ByteCount>,
    service_dependencies: ServiceDependencyDeclarations,
    capability_requests: CapabilityRequestDeclarations,
}

impl SourceManifestV3 {
    /// Construct a V3 source declaration with only structural checks.
    pub fn try_from_parts(parts: SourceManifestV3Parts) -> Result<Self, SourceManifestV3Error> {
        if parts.manifest_version.major() != 3 || parts.manifest_version.minor() != 0 {
            return Err(SourceManifestV3Error::UnsupportedManifestVersion);
        }
        if !parts.entrypoint.compatible_with(parts.execution_backend) {
            return Err(SourceManifestV3Error::BackendEntrypointMismatch);
        }
        Ok(Self {
            manifest_version: parts.manifest_version,
            component_id: parts.component_id,
            display_name: parts.display_name,
            component_version: parts.component_version,
            architecture: parts.architecture,
            execution_backend: parts.execution_backend,
            entrypoint: parts.entrypoint,
            memory_limit: parts.memory_limit,
            cpu_limit: parts.cpu_limit,
            storage_limit: parts.storage_limit,
            service_dependencies: parts.service_dependencies,
            capability_requests: parts.capability_requests,
        })
    }

    /// Schema version, always `3.0` for this type.
    pub const fn manifest_version(&self) -> ManifestVersion {
        self.manifest_version
    }
    /// Component identity.
    pub const fn component_id(&self) -> ComponentId {
        self.component_id
    }
    /// Optional display name.
    pub const fn display_name(&self) -> Option<DisplayName> {
        self.display_name
    }
    /// Component release version.
    pub const fn component_version(&self) -> ComponentVersion {
        self.component_version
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
    /// Raw service/dependency declarations, in source order.
    pub const fn service_dependencies(&self) -> &ServiceDependencyDeclarations {
        &self.service_dependencies
    }
    /// Raw capability requests, in source order.
    pub const fn capability_requests(&self) -> &CapabilityRequestDeclarations {
        &self.capability_requests
    }
}

#[cfg(test)]
mod tests;
