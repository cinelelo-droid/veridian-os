//! Canonical Schema V2 semantic model (CM-4C).
//!
//! V2 canonicalization accepts only [`ValidatedManifestV2`]. The service and
//! dependency arrays are copied from the already validated form into private
//! fixed-capacity arrays. Source declaration order is therefore absent from
//! this model, while service/component dependency kinds remain explicit.

use crate::component::types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DependencyId, DisplayName,
    ExecutionBackend, ManifestVersion, MilliCores, OptionalLimit, SourceEntrypoint,
    MAX_PROVIDED_SERVICES, MAX_REQUIRED_DEPENDENCIES,
};
use crate::component::validate::ValidatedManifestV2;

use super::CanonicalEntrypoint;

/// Canonical bounded service and dependency sets.
///
/// Fields are private and copied only from [`ValidatedManifestV2`]. No source
/// declaration aggregate is retained. Provided services are ordered by service
/// identifier bytes. Required dependencies are ordered by kind (`Service`
/// before `Component`) and then by identifier bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalServiceDependencies {
    provided: [Option<crate::component::types::ServiceId>; MAX_PROVIDED_SERVICES as usize],
    provided_len: u8,
    required: [Option<DependencyId>; MAX_REQUIRED_DEPENDENCIES as usize],
    required_len: u8,
}

impl CanonicalServiceDependencies {
    pub(crate) fn from_validated(
        source: &crate::component::validate::ValidatedServiceDependencies,
    ) -> Self {
        let mut provided = [None; MAX_PROVIDED_SERVICES as usize];
        let provided_len = source.provided_len();
        let mut provided_index = 0u8;
        while provided_index < provided_len {
            provided[provided_index as usize] = source.provided_at(provided_index);
            provided_index += 1;
        }

        let mut required = [None; MAX_REQUIRED_DEPENDENCIES as usize];
        let required_len = source.required_len();
        let mut required_index = 0u8;
        while required_index < required_len {
            required[required_index as usize] = source.required_at(required_index);
            required_index += 1;
        }

        Self {
            provided,
            provided_len,
            required,
            required_len,
        }
    }

    /// Number of canonical provided services.
    pub const fn provided_len(&self) -> u8 {
        self.provided_len
    }

    /// Canonical provided service at `index`, or `None` out of range.
    pub const fn provided_at(&self, index: u8) -> Option<crate::component::types::ServiceId> {
        if (index as usize) < (self.provided_len as usize) {
            self.provided[index as usize]
        } else {
            None
        }
    }

    /// Read-only canonical iterator over provided services.
    pub fn provided_iter(&self) -> impl Iterator<Item = crate::component::types::ServiceId> + '_ {
        self.provided[..self.provided_len as usize]
            .iter()
            .filter_map(|value| *value)
    }

    /// Number of canonical required dependencies.
    pub const fn required_len(&self) -> u8 {
        self.required_len
    }

    /// Canonical required dependency at `index`, or `None` out of range.
    pub const fn required_at(&self, index: u8) -> Option<DependencyId> {
        if (index as usize) < (self.required_len as usize) {
            self.required[index as usize]
        } else {
            None
        }
    }

    /// Read-only canonical iterator over required dependencies.
    pub fn required_iter(&self) -> impl Iterator<Item = DependencyId> + '_ {
        self.required[..self.required_len as usize]
            .iter()
            .filter_map(|value| *value)
    }
}

/// Canonical resource limit presence and values for Schema V2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalResourceLimitsV2 {
    memory: OptionalLimit<ByteCount>,
    cpu: OptionalLimit<MilliCores>,
    storage: OptionalLimit<ByteCount>,
}

impl CanonicalResourceLimitsV2 {
    /// Memory ceiling, preserving unspecified versus limited.
    pub const fn memory(&self) -> OptionalLimit<ByteCount> {
        self.memory
    }

    /// CPU ceiling, preserving unspecified versus limited.
    pub const fn cpu(&self) -> OptionalLimit<MilliCores> {
        self.cpu
    }

    /// Storage ceiling, preserving unspecified versus limited.
    pub const fn storage(&self) -> OptionalLimit<ByteCount> {
        self.storage
    }
}

/// Presentation-free canonical semantic model for Schema V2.
///
/// This is declaration data only. It contains no provider selection,
/// capability, grant, authorization, or policy state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalManifestV2 {
    manifest_version: ManifestVersion,
    component_id: ComponentId,
    component_version: ComponentVersion,
    display_name: Option<DisplayName>,
    architecture: Architecture,
    execution_backend: ExecutionBackend,
    resource_limits: CanonicalResourceLimitsV2,
    entrypoint: CanonicalEntrypoint,
    service_dependencies: CanonicalServiceDependencies,
}

impl CanonicalManifestV2 {
    /// Schema version, always `2.0` in this model.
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

    /// Declared target architecture.
    pub const fn architecture(&self) -> Architecture {
        self.architecture
    }

    /// Declared execution backend.
    pub const fn execution_backend(&self) -> ExecutionBackend {
        self.execution_backend
    }

    /// Resource limits with explicit presence states.
    pub const fn resource_limits(&self) -> &CanonicalResourceLimitsV2 {
        &self.resource_limits
    }

    /// Canonical typed entrypoint.
    pub const fn entrypoint(&self) -> CanonicalEntrypoint {
        self.entrypoint
    }

    /// Canonical service and dependency sets.
    pub const fn service_dependencies(&self) -> &CanonicalServiceDependencies {
        &self.service_dependencies
    }
}

/// Canonicalize a validated Schema V2 manifest.
///
/// The function is infallible, deterministic, allocation-free, and contains
/// no resolution or policy projection. The input's validated ordering is the
/// canonical ordering required by CM-4C; source spelling and declaration order
/// cannot enter the result.
pub fn canonicalize_v2(source: &ValidatedManifestV2) -> CanonicalManifestV2 {
    let entrypoint = match source.entrypoint() {
        SourceEntrypoint::Native(symbol) => CanonicalEntrypoint::Native(symbol),
        SourceEntrypoint::Linux(path) => CanonicalEntrypoint::LinuxGuest(path),
    };

    let validated_dependencies = source.service_dependencies();
    let mut provided = [None; MAX_PROVIDED_SERVICES as usize];
    let provided_len = validated_dependencies.provided_len();
    let mut provided_index = 0u8;
    while provided_index < provided_len {
        provided[provided_index as usize] = validated_dependencies.provided_at(provided_index);
        provided_index += 1;
    }

    let mut required = [None; MAX_REQUIRED_DEPENDENCIES as usize];
    let required_len = validated_dependencies.required_len();
    let mut required_index = 0u8;
    while required_index < required_len {
        required[required_index as usize] = validated_dependencies.required_at(required_index);
        required_index += 1;
    }

    CanonicalManifestV2 {
        manifest_version: source.manifest_version(),
        component_id: source.component_id(),
        component_version: source.component_version(),
        display_name: source.display_name(),
        architecture: source.architecture(),
        execution_backend: source.execution_backend(),
        resource_limits: CanonicalResourceLimitsV2 {
            memory: source.memory_limit(),
            cpu: source.cpu_limit(),
            storage: source.storage_limit(),
        },
        entrypoint,
        service_dependencies: CanonicalServiceDependencies {
            provided,
            provided_len,
            required,
            required_len,
        },
    }
}
