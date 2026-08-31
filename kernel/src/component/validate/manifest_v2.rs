//! Validated Schema V2 manifest boundary (CM-4C).
//!
//! This boundary copies the bounded source fields and replaces raw service and
//! dependency declarations with [`ValidatedServiceDependencies`]. It performs
//! local semantic validation only: it does not resolve dependencies, choose
//! providers, grant capabilities, or apply policy.

use crate::component::types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    ManifestVersion, MilliCores, OptionalLimit, SourceEntrypoint, SourceManifestV2,
};

use super::{
    validate_service_dependencies, ServiceDependencyValidationError, ValidatedServiceDependencies,
};

/// Schema V2 manifest after local semantic validation.
///
/// The fields are private and this type has no public constructor, unchecked
/// conversion, setter, or raw-declaration accessor. The only production path
/// is [`validate_manifest_v2`]. This type is still declaration data, not an
/// authorization result or a resolved dependency graph.
///
/// Invariants:
///
/// - `manifest_version` is exactly `2.0`;
/// - the entrypoint is compatible with the execution backend;
/// - provided services and required dependencies are unique and canonically
///   ordered;
/// - direct self-dependencies are absent;
/// - service and component dependency kinds remain distinct;
/// - no source text, formatting, provider choice, capability, grant, or policy
///   state is retained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedManifestV2 {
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
}

impl ValidatedManifestV2 {
    /// Schema version, always `2.0` for this type.
    pub const fn manifest_version(&self) -> ManifestVersion {
        self.manifest_version
    }

    /// Component identity.
    pub const fn component_id(&self) -> ComponentId {
        self.component_id
    }

    /// Component release version, including its prerelease component.
    pub const fn component_version(&self) -> ComponentVersion {
        self.component_version
    }

    /// Optional display name declaration.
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

    /// Structurally compatible source entrypoint.
    pub const fn entrypoint(&self) -> SourceEntrypoint {
        self.entrypoint
    }

    /// Optional memory ceiling declaration.
    pub const fn memory_limit(&self) -> OptionalLimit<ByteCount> {
        self.memory_limit
    }

    /// Optional CPU ceiling declaration.
    pub const fn cpu_limit(&self) -> OptionalLimit<MilliCores> {
        self.cpu_limit
    }

    /// Optional storage ceiling declaration.
    pub const fn storage_limit(&self) -> OptionalLimit<ByteCount> {
        self.storage_limit
    }

    /// Validated, bounded, canonically ordered service/dependency declarations.
    pub const fn service_dependencies(&self) -> &ValidatedServiceDependencies {
        &self.service_dependencies
    }
}

/// Validate a Schema V2 source manifest and produce the closed validated form.
///
/// All scalar and bounded base fields are copied exactly. The source
/// declaration aggregate is cloned only to transfer ownership into the
/// existing CM-4A validator; no raw declaration aggregate is retained in the
/// result. This operation is deterministic, bounded, allocation-free, and
/// policy-free.
#[allow(clippy::result_large_err)]
pub fn validate_manifest_v2(
    source: &SourceManifestV2,
) -> Result<ValidatedManifestV2, ServiceDependencyValidationError> {
    let service_dependencies = validate_service_dependencies(
        source.component_id(),
        source.service_dependencies().clone(),
    )?;

    Ok(ValidatedManifestV2 {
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::types::{
        Architecture, ComponentVersion, DependencyId, ExecutionBackend,
        ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceDependencyDeclarations,
        ServiceId, SourceManifestV2Parts,
    };

    fn source(
        component_id: &str,
        provided: &[&str],
        required: &[DependencyId],
    ) -> SourceManifestV2 {
        let provided_ids = provided
            .iter()
            .map(|id| ServiceId::new(id).unwrap())
            .collect::<std::vec::Vec<_>>();
        let provided = ProvidedServiceDeclarations::try_from_slice(&provided_ids).unwrap();
        let required = RequiredDependencyDeclarations::try_from_slice(required).unwrap();
        SourceManifestV2::try_from_parts(SourceManifestV2Parts {
            manifest_version: ManifestVersion::new(2, 0).unwrap(),
            component_id: ComponentId::new(component_id).unwrap(),
            display_name: None,
            component_version: ComponentVersion::new(1, 2, 3).unwrap(),
            architecture: Architecture::X86_64,
            execution_backend: ExecutionBackend::Native,
            entrypoint: SourceEntrypoint::Native(
                crate::component::types::NativeSymbol::new("main").unwrap(),
            ),
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
            service_dependencies: ServiceDependencyDeclarations::new(provided, required),
        })
        .unwrap()
    }

    #[test]
    fn copies_base_fields_and_closes_dependencies() {
        let component = ComponentId::new("org.example.app").unwrap();
        let service = ServiceId::new("org.example.service.audio").unwrap();
        let manifest = source(
            "org.example.app",
            &["org.example.service.audio"],
            &[DependencyId::from_component(
                ComponentId::new("org.example.helper").unwrap(),
            )],
        );
        let validated = validate_manifest_v2(&manifest).unwrap();
        assert_eq!(
            validated.manifest_version(),
            ManifestVersion::new(2, 0).unwrap()
        );
        assert_eq!(validated.component_id(), component);
        assert_eq!(
            validated.component_version(),
            ComponentVersion::new(1, 2, 3).unwrap()
        );
        assert_eq!(validated.architecture(), Architecture::X86_64);
        assert_eq!(validated.execution_backend(), ExecutionBackend::Native);
        assert_eq!(validated.service_dependencies().provided_len(), 1);
        assert_eq!(
            validated.service_dependencies().provided_at(0),
            Some(service)
        );
        assert_eq!(validated.service_dependencies().required_len(), 1);
    }

    #[test]
    fn canonicalizes_each_collection_without_source_order() {
        let first = source(
            "org.example.app",
            &["org.example.service.z", "org.example.service.a"],
            &[
                DependencyId::from_component(ComponentId::new("org.example.component.z").unwrap()),
                DependencyId::from_service(ServiceId::new("org.example.service.a").unwrap()),
            ],
        );
        let second = source(
            "org.example.app",
            &["org.example.service.a", "org.example.service.z"],
            &[
                DependencyId::from_service(ServiceId::new("org.example.service.a").unwrap()),
                DependencyId::from_component(ComponentId::new("org.example.component.z").unwrap()),
            ],
        );
        let first = validate_manifest_v2(&first).unwrap();
        let second = validate_manifest_v2(&second).unwrap();
        assert_eq!(first, second);
        assert_eq!(
            first
                .service_dependencies()
                .provided_at(0)
                .unwrap()
                .as_str(),
            "org.example.service.a"
        );
        assert!(matches!(
            first.service_dependencies().required_at(0),
            Some(DependencyId::Service(_))
        ));
    }

    #[test]
    fn rejects_duplicate_provided_service() {
        let duplicate_provided_source = source(
            "org.example.app",
            &["org.example.service.audio", "org.example.service.audio"],
            &[],
        );
        assert!(matches!(
            validate_manifest_v2(&duplicate_provided_source),
            Err(ServiceDependencyValidationError::DuplicateProvidedService {
                first_index: 0,
                duplicate_index: 1,
                ..
            })
        ));
    }

    #[test]
    fn rejects_duplicate_required_service_and_component_by_kind() {
        let service = ServiceId::new("org.example.service.audio").unwrap();
        let component = ComponentId::new("org.example.helper").unwrap();
        let duplicate_service_source = source(
            "org.example.app",
            &[],
            &[
                DependencyId::from_service(service),
                DependencyId::from_service(service),
            ],
        );
        assert!(matches!(
            validate_manifest_v2(&duplicate_service_source),
            Err(ServiceDependencyValidationError::DuplicateRequiredDependency { .. })
        ));
        let duplicate_component_source = source(
            "org.example.app",
            &[],
            &[
                DependencyId::from_component(component),
                DependencyId::from_component(component),
            ],
        );
        assert!(matches!(
            validate_manifest_v2(&duplicate_component_source),
            Err(ServiceDependencyValidationError::DuplicateRequiredDependency { .. })
        ));
    }

    #[test]
    fn rejects_direct_self_component_dependency() {
        let self_id = ComponentId::new("org.example.app").unwrap();
        let source = source(
            "org.example.app",
            &[],
            &[DependencyId::from_component(self_id)],
        );
        assert!(matches!(
            validate_manifest_v2(&source),
            Err(ServiceDependencyValidationError::SelfComponentDependency { index: 0, .. })
        ));
    }

    #[test]
    fn preserves_service_and_component_kind_distinction() {
        let service = ServiceId::new("org.example.target").unwrap();
        let component = ComponentId::new("org.example.target").unwrap();
        let source = source(
            "org.example.app",
            &[],
            &[
                DependencyId::from_component(component),
                DependencyId::from_service(service),
            ],
        );
        let validated = validate_manifest_v2(&source).unwrap();
        assert_eq!(validated.service_dependencies().required_len(), 2);
        assert_ne!(
            validated.service_dependencies().required_at(0),
            validated.service_dependencies().required_at(1)
        );
    }
}
