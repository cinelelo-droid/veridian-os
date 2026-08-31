//! Schema V2 source-level manifest declaration (CM-4B).
//!
//! Schema V2 extends Schema V1 with two optional source declarations:
//!
//! - `provided_services`
//! - `required_dependencies`
//!
//! captured by the bounded [`ServiceDependencyDeclarations`] model from CM-4A.
//!
//! **Schema V2 source declarations are source data, not resolved dependencies.**
//! This module performs only the structural checks shared with V1 (schema
//! version exactly `2.0`, backend/entrypoint compatibility). It does **not**
//! deduplicate, reject self-dependencies, canonicalize, hash, or resolve — those
//! are validation (CM-4A) and later-phase concerns.
//!
//! Schema V2 declarations do **not** alter Canonical Binary V1 or Fingerprint V1;
//! canonical/binary/fingerprint V2 are unimplemented.

use super::display_name::DisplayName;
use super::entrypoint::SourceEntrypoint;
use super::limits::{ByteCount, MilliCores, OptionalLimit};
use super::service_dependency::ServiceDependencyDeclarations;
use super::SourceManifest;
use super::{
    Architecture, ComponentId, ComponentVersion, ExecutionBackend, ManifestVersion,
    SourceManifestV3,
};

/// Structural construction error for [`SourceManifestV2`].
///
/// Covers only the structural checks shared with V1. Semantic validation of the
/// declarations (duplicates, self-dependency) is **not** performed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceManifestV2Error {
    /// `manifest_version` is not exactly `2.0`.
    UnsupportedManifestVersion,
    /// Backend and entrypoint kinds are incompatible.
    BackendEntrypointMismatch,
}

/// Bundle of fields used to assemble a [`SourceManifestV2`] via
/// [`SourceManifestV2::try_from_parts`].
#[derive(Debug, Clone)]
pub struct SourceManifestV2Parts {
    /// Schema version (must be `2.0`).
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
    /// Provided services + required dependencies (order/duplicates preserved).
    pub service_dependencies: ServiceDependencyDeclarations,
}

/// Parsed Schema V2 source declaration after local structural checks.
///
/// Does **not** represent approval, grants, canonical form, or resolved
/// dependencies. Public construction is only via [`Self::try_from_parts`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceManifestV2 {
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
}

impl SourceManifestV2 {
    /// Fallible construction enforcing schema `2.0` and backend–entrypoint
    /// compatibility. This is the **only** public constructor.
    ///
    /// Duplicates and self-dependencies inside `service_dependencies` are
    /// permitted here and rejected only by the CM-4A validator.
    pub fn try_from_parts(parts: SourceManifestV2Parts) -> Result<Self, SourceManifestV2Error> {
        if parts.manifest_version.major() != 2 || parts.manifest_version.minor() != 0 {
            return Err(SourceManifestV2Error::UnsupportedManifestVersion);
        }
        if !parts.entrypoint.compatible_with(parts.execution_backend) {
            return Err(SourceManifestV2Error::BackendEntrypointMismatch);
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
        })
    }

    /// Schema version (`2.0`).
    pub const fn manifest_version(&self) -> ManifestVersion {
        self.manifest_version
    }
    /// Component identity.
    pub const fn component_id(&self) -> ComponentId {
        self.component_id
    }
    /// Optional display name (non-authoritative).
    pub const fn display_name(&self) -> Option<DisplayName> {
        self.display_name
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
    /// Declared entrypoint.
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
    /// Provided services + required dependencies (order/duplicates preserved,
    /// not semantically validated).
    pub const fn service_dependencies(&self) -> &ServiceDependencyDeclarations {
        &self.service_dependencies
    }
}

/// A version-dispatched parsed source manifest.
///
/// The version is explicit and never hidden: callers must branch on V1, V2,
/// or V3. Adding V3 expands this public enum and requires explicit caller
/// handling; no API discards version-specific declarations.
// V2 is much larger than V1 because it carries the bounded declaration arrays;
// boxing would require `alloc`, which is forbidden, so the size difference is
// intentional and acceptable for this stack-only, no-alloc type.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedSourceManifest {
    /// Schema V1 (`manifest_version = "1.0"`).
    V1(SourceManifest),
    /// Schema V2 (`manifest_version = "2.0"`).
    V2(SourceManifestV2),
    /// Schema V3 (`manifest_version = "3.0"`).
    V3(SourceManifestV3),
}

impl ParsedSourceManifest {
    /// The manifest schema version of whichever variant is held.
    pub fn manifest_version(&self) -> ManifestVersion {
        match self {
            ParsedSourceManifest::V1(m) => m.manifest_version(),
            ParsedSourceManifest::V2(m) => m.manifest_version(),
            ParsedSourceManifest::V3(m) => m.manifest_version(),
        }
    }

    /// Borrow the V1 manifest if this is V1, else `None`.
    pub const fn as_v1(&self) -> Option<&SourceManifest> {
        match self {
            ParsedSourceManifest::V1(m) => Some(m),
            ParsedSourceManifest::V2(_) | ParsedSourceManifest::V3(_) => None,
        }
    }

    /// Borrow the V2 manifest if this is V2, else `None`.
    pub const fn as_v2(&self) -> Option<&SourceManifestV2> {
        match self {
            ParsedSourceManifest::V2(m) => Some(m),
            ParsedSourceManifest::V1(_) | ParsedSourceManifest::V3(_) => None,
        }
    }

    /// Borrow the V3 manifest if this is V3, else `None`.
    pub const fn as_v3(&self) -> Option<&SourceManifestV3> {
        match self {
            ParsedSourceManifest::V3(m) => Some(m),
            ParsedSourceManifest::V1(_) | ParsedSourceManifest::V2(_) => None,
        }
    }

    /// Consume into the V1 manifest if this is V1, else `None`.
    pub fn into_v1(self) -> Option<SourceManifest> {
        match self {
            ParsedSourceManifest::V1(m) => Some(m),
            ParsedSourceManifest::V2(_) | ParsedSourceManifest::V3(_) => None,
        }
    }

    /// Consume into the V2 manifest if this is V2, else `None`.
    pub fn into_v2(self) -> Option<SourceManifestV2> {
        match self {
            ParsedSourceManifest::V2(m) => Some(m),
            ParsedSourceManifest::V1(_) | ParsedSourceManifest::V3(_) => None,
        }
    }

    /// Consume into the V3 manifest if this is V3, else `None`.
    pub fn into_v3(self) -> Option<SourceManifestV3> {
        match self {
            ParsedSourceManifest::V3(m) => Some(m),
            ParsedSourceManifest::V1(_) | ParsedSourceManifest::V2(_) => None,
        }
    }
}

#[cfg(test)]
mod tests;
