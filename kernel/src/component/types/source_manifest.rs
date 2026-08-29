//! Source-level manifest declaration (not authorized, not canonical).

use super::display_name::DisplayName;
use super::entrypoint::SourceEntrypoint;
use super::error::SourceManifestError;
use super::limits::{ByteCount, MilliCores, OptionalLimit};
use super::{Architecture, ComponentId, ComponentVersion, ExecutionBackend, ManifestVersion};

/// Bundle of fields used to assemble a [`SourceManifest`] via [`SourceManifest::try_from_parts`].
#[derive(Debug, Clone)]
pub struct SourceManifestParts {
    /// Schema version.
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
}

/// Parsed / validated source declaration after local structural checks.
///
/// Does **not** represent approval, grants, or canonical form.
///
/// Public construction is only via [`Self::try_from_parts`] (or the strict parser,
/// which uses that path). Invalid schema or backend/entrypoint pairs cannot be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceManifest {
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
}

impl SourceManifest {
    /// Fallible construction enforcing schema `1.0` and backend–entrypoint compatibility.
    ///
    /// This is the **only** public constructor. There is no unchecked path.
    pub fn try_from_parts(parts: SourceManifestParts) -> Result<Self, SourceManifestError> {
        if parts.manifest_version.major() != 1 || parts.manifest_version.minor() != 0 {
            return Err(SourceManifestError::UnsupportedManifestVersion);
        }
        if !parts.entrypoint.compatible_with(parts.execution_backend) {
            return Err(SourceManifestError::BackendEntrypointMismatch);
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
        })
    }

    /// Schema version.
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::entrypoint::{LinuxGuestExecutable, NativeSymbol, SourceEntrypoint};
    use super::super::{Architecture, ComponentId, ComponentVersion, ExecutionBackend, ManifestVersion};

    fn valid_parts() -> SourceManifestParts {
        SourceManifestParts {
            manifest_version: ManifestVersion::new(1, 0).unwrap(),
            component_id: ComponentId::new("org.example.app").unwrap(),
            display_name: None,
            component_version: ComponentVersion::new(1, 0, 0).unwrap(),
            architecture: Architecture::X86_64,
            execution_backend: ExecutionBackend::Native,
            entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
        }
    }

    #[test]
    fn rejects_schema_2() {
        let mut p = valid_parts();
        p.manifest_version = ManifestVersion::new(2, 0).unwrap();
        assert_eq!(
            SourceManifest::try_from_parts(p),
            Err(SourceManifestError::UnsupportedManifestVersion)
        );
    }

    #[test]
    fn rejects_native_with_linux_entrypoint() {
        let mut p = valid_parts();
        p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/x").unwrap());
        assert_eq!(
            SourceManifest::try_from_parts(p),
            Err(SourceManifestError::BackendEntrypointMismatch)
        );
    }

    #[test]
    fn rejects_linux_with_native_entrypoint() {
        let mut p = valid_parts();
        p.execution_backend = ExecutionBackend::LinuxGuest;
        assert_eq!(
            SourceManifest::try_from_parts(p),
            Err(SourceManifestError::BackendEntrypointMismatch)
        );
    }

    #[test]
    fn accepts_valid() {
        assert!(SourceManifest::try_from_parts(valid_parts()).is_ok());
    }
}
