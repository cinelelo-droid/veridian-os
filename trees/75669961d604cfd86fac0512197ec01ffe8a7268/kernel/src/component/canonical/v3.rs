//! Canonical Schema V3 semantic model (CM-5C).
//!
//! Canonicalization accepts only `ValidatedManifestV3`. It copies the already
//! validated, canonically ordered declaration values into private bounded
//! storage and performs no second validation or policy operation.

use crate::component::types::{
    Architecture, CapabilityRequest, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    ManifestVersion, SourceEntrypoint, MAX_CAPABILITY_REQUESTS,
};
use crate::component::validate::ValidatedManifestV3;

use super::{CanonicalEntrypoint, CanonicalResourceLimits, CanonicalServiceDependencies};

/// Canonically ordered, bounded capability requests.
///
/// The values are copied only from `ValidatedCapabilityRequests`; therefore
/// duplicates, conflicts, redundancy, missing service dependencies, and source
/// order cannot enter this model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalCapabilityRequests {
    entries: [Option<CapabilityRequest>; MAX_CAPABILITY_REQUESTS as usize],
    len: u8,
}

impl CanonicalCapabilityRequests {
    /// Number of canonical capability requests.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// Whether the canonical request set is empty.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Return the canonical request at `index`, or `None` when out of range.
    pub const fn get(&self, index: u8) -> Option<CapabilityRequest> {
        if (index as usize) < self.len as usize {
            self.entries[index as usize]
        } else {
            None
        }
    }

    /// Iterate over canonical requests in CM-5A order.
    pub fn iter(&self) -> impl Iterator<Item = CapabilityRequest> + '_ {
        self.entries[..self.len as usize]
            .iter()
            .filter_map(|entry| *entry)
    }
}

/// Canonical semantic model for a validated Schema V3 manifest.
///
/// All fields are private and the only constructor is [`canonicalize_v3`].
/// This is canonical declaration content, not a grant, policy result,
/// provider selection, resource allocation, or lifecycle state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalManifestV3 {
    manifest_version: ManifestVersion,
    component_id: ComponentId,
    component_version: ComponentVersion,
    display_name: Option<DisplayName>,
    architecture: Architecture,
    execution_backend: ExecutionBackend,
    resource_limits: CanonicalResourceLimits,
    entrypoint: CanonicalEntrypoint,
    service_dependencies: CanonicalServiceDependencies,
    capability_requests: CanonicalCapabilityRequests,
}

impl CanonicalManifestV3 {
    /// Schema version, always `3.0`.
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

    /// Optional display name, preserved as canonical content.
    pub const fn display_name(&self) -> Option<DisplayName> {
        self.display_name
    }

    /// Declared architecture.
    pub const fn architecture(&self) -> Architecture {
        self.architecture
    }

    /// Declared execution backend.
    pub const fn execution_backend(&self) -> ExecutionBackend {
        self.execution_backend
    }

    /// Canonical resource requests.
    pub const fn resource_limits(&self) -> &CanonicalResourceLimits {
        &self.resource_limits
    }

    /// Canonical entrypoint mapping.
    pub const fn entrypoint(&self) -> CanonicalEntrypoint {
        self.entrypoint
    }

    /// Canonical provided services and required dependencies.
    pub const fn service_dependencies(&self) -> &CanonicalServiceDependencies {
        &self.service_dependencies
    }

    /// Canonical capability requests.
    pub const fn capability_requests(&self) -> &CanonicalCapabilityRequests {
        &self.capability_requests
    }
}

/// Canonicalize a validated Schema V3 manifest without revalidation.
pub fn canonicalize_v3(validated: &ValidatedManifestV3) -> CanonicalManifestV3 {
    let entrypoint = match validated.entrypoint() {
        SourceEntrypoint::Native(symbol) => CanonicalEntrypoint::Native(symbol),
        SourceEntrypoint::Linux(path) => CanonicalEntrypoint::LinuxGuest(path),
    };

    let mut entries = [None; MAX_CAPABILITY_REQUESTS as usize];
    let requests = validated.capability_requests();
    let len = requests.len();
    let mut index = 0u8;
    while index < len {
        entries[index as usize] = requests.get(index);
        index += 1;
    }

    CanonicalManifestV3 {
        manifest_version: validated.manifest_version(),
        component_id: validated.component_id(),
        component_version: validated.component_version(),
        display_name: validated.display_name(),
        architecture: validated.architecture(),
        execution_backend: validated.execution_backend(),
        resource_limits: CanonicalResourceLimits {
            memory: validated.memory_limit(),
            cpu: validated.cpu_limit(),
            storage: validated.storage_limit(),
        },
        entrypoint,
        service_dependencies: CanonicalServiceDependencies::from_validated(
            validated.service_dependencies(),
        ),
        capability_requests: CanonicalCapabilityRequests { entries, len },
    }
}
