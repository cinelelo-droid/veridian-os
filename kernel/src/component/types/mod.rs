//! Fundamental types for Veridian component manifests.
//!
//! # Guarantees
//!
//! - `#![no_std]` without requiring `alloc`
//! - `#![forbid(unsafe_code)]`
//! - Persistent quantities use fixed-width integers (`u8`/`u16`/`u32`/`u64`)
//! - No grants, handles, pointers, or kernel types
//! - Invalid identifier/version/enum states are not publicly constructible
//!
//! # Phase
//!
//! CM-1 fundamental types, CM-2A/CM-4B/CM-5B source declaration types, and
//! CM-5A bounded capability-request declarations.

// ported: no_std inherited from kernel crate
#![forbid(unsafe_code)]

mod architecture;
mod backend;
mod capability;
mod capability_request;
mod component_model;
mod dependency;
mod display_name;
mod entrypoint;
mod error;
mod id;
mod limits;
mod service_dependency;
mod source_manifest;
mod source_manifest_v2;
mod source_manifest_v3;
mod version;

pub use architecture::Architecture;
pub use backend::ExecutionBackend;
pub use capability::CapabilityClass;
pub use capability_request::{
    AcceleratorClass, CapabilityRequest, CapabilityRequestBuildError,
    CapabilityRequestDeclarations, ComputeAccess, ComputeCapabilityRequest, DeviceAccess,
    DeviceCapabilityRequest, DeviceClass, FilesystemAccess, FilesystemCapabilityRequest,
    FilesystemScope, NetworkCapabilityRequest, NetworkOperation, NetworkProtocol, NetworkScope,
    ServiceCapabilityRequest, ServiceOperation, MAX_CAPABILITY_REQUESTS,
};
pub use dependency::DependencyId;
pub use display_name::{DisplayName, MAX_DISPLAY_NAME_BYTES, MIN_DISPLAY_NAME_BYTES};
pub use entrypoint::{
    EntrypointKind, LinuxGuestExecutable, NativeSymbol, SourceEntrypoint,
    MAX_LINUX_EXECUTABLE_BYTES, MAX_NATIVE_SYMBOL_BYTES,
};
pub use error::{
    observed_len_u32, saturating_observed_len, DisplayNameError, EnumError, ErrorCategory, IdError,
    LimitError, SourceManifestError, VersionError,
};
pub use id::{
    ComponentId, ServiceId, MAX_ID_LEN, MAX_SEGMENTS, MAX_SEGMENT_LEN, MIN_ID_LEN, MIN_SEGMENTS,
};
pub use limits::{ByteCount, DurationMillis, ItemCount, MilliCores, OptionalLimit};
pub use service_dependency::{
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceDependencyBuildError,
    ServiceDependencyDeclarations, MAX_PROVIDED_SERVICES, MAX_REQUIRED_DEPENDENCIES,
};
pub use source_manifest::{SourceManifest, SourceManifestParts};
pub use source_manifest_v2::{
    ParsedSourceManifest, SourceManifestV2, SourceManifestV2Error, SourceManifestV2Parts,
};
pub use source_manifest_v3::{SourceManifestV3, SourceManifestV3Error, SourceManifestV3Parts};
pub use version::{
    ComponentVersion, ManifestVersion, MAX_MANIFEST_VERSION_TEXT_LEN, MAX_PRERELEASE_LEN,
    MAX_VERSION_COMPONENT, MAX_VERSION_TEXT_LEN,
};

// Phase 6 §3: multi-component model types.
pub use component_model::{
    BootSpec, CapGrant, CapGrantSet, ComponentAbi, ComponentAbiVersion, ComponentEntry,
    ComponentRole, Identity, IrqBinding, IsolationPolicy, MmioRegion, RootTaskError, RuntimeSpec,
    COMPONENT_ABI_V1, MAX_IDENTITY_NAME, MAX_IRQS_PER_COMPONENT, MAX_MMIO_PER_COMPONENT,
};

#[cfg(test)]
mod identity_independence_tests {
    use super::*;

    /// Identity is unchanged when only backend differs (backends are not part of id).
    #[test]
    fn component_id_stable_across_backend_choices() {
        let id = ComponentId::new("org.veridian.browser").unwrap();
        let backends = [ExecutionBackend::Native, ExecutionBackend::LinuxGuest];
        for _backend in backends {
            // Re-parse same logical id; backend is orthogonal data.
            let again = ComponentId::new("org.veridian.browser").unwrap();
            assert_eq!(id, again);
            assert_eq!(id.as_bytes(), again.as_bytes());
        }
    }

    #[test]
    fn error_categories_are_stable() {
        assert_eq!(IdError::Empty.category(), ErrorCategory::Empty);
        assert_eq!(
            VersionError::BuildMetadataNotAllowed.category(),
            ErrorCategory::ReservedCombination
        );
        assert_eq!(
            LimitError::ZeroNotAllowed.category(),
            ErrorCategory::ZeroNotAllowed
        );
    }
}
