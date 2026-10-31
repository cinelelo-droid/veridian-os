use super::*;
use crate::component::types::{
    Architecture, CapabilityRequest, CapabilityRequestDeclarations, ComponentId, ComponentVersion,
    ComputeAccess, ComputeCapabilityRequest, DependencyId, ExecutionBackend, ManifestVersion,
    NativeSymbol, OptionalLimit, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceCapabilityRequest, ServiceDependencyDeclarations, ServiceId, ServiceOperation,
    SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};

fn source(required: &[DependencyId], requests: &[CapabilityRequest]) -> SourceManifestV3 {
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new("org.example.app").unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(requests).unwrap(),
    })
    .unwrap()
}

#[test]
fn validates_empty_and_copies_all_base_fields() {
    let source = source(&[], &[]);
    let validated = validate_manifest_v3(&source).unwrap();
    assert_eq!(
        validated.manifest_version(),
        ManifestVersion::new(3, 0).unwrap()
    );
    assert_eq!(validated.component_id(), source.component_id());
    assert_eq!(validated.component_version(), source.component_version());
    assert_eq!(validated.architecture(), source.architecture());
    assert_eq!(validated.execution_backend(), source.execution_backend());
    assert_eq!(validated.entrypoint(), source.entrypoint());
    assert_eq!(validated.capability_requests().len(), 0);
}

#[test]
fn validates_service_request_only_when_dependency_is_required() {
    let service = ServiceId::new("org.example.logging").unwrap();
    let request = CapabilityRequest::Service(ServiceCapabilityRequest::new(
        service,
        ServiceOperation::Invoke,
    ));
    let missing = validate_manifest_v3(&source(&[], &[request])).unwrap_err();
    assert!(matches!(
        missing,
        ManifestV3ValidationError::CapabilityRequests(
            CapabilityRequestValidationError::ServiceRequestWithoutDependency { .. }
        )
    ));
    let valid =
        validate_manifest_v3(&source(&[DependencyId::from_service(service)], &[request])).unwrap();
    assert_eq!(valid.capability_requests().len(), 1);
}

#[test]
fn service_dependency_error_dominates_capability_error() {
    let service = ServiceId::new("org.example.logging").unwrap();
    let request = CapabilityRequest::Service(ServiceCapabilityRequest::new(
        service,
        ServiceOperation::Subscribe,
    ));
    let duplicate = [
        DependencyId::from_service(service),
        DependencyId::from_service(service),
    ];
    let error = validate_manifest_v3(&source(&duplicate, &[request])).unwrap_err();
    assert!(matches!(
        error,
        ManifestV3ValidationError::ServiceDependencies(_)
    ));
}

#[test]
fn capability_validation_reuses_cm5a_semantics_and_is_permutation_invariant() {
    let shared = CapabilityRequest::Compute(ComputeCapabilityRequest::new(
        crate::component::types::AcceleratorClass::Gpu,
        ComputeAccess::Shared,
    ));
    let exclusive = CapabilityRequest::Compute(ComputeCapabilityRequest::new(
        crate::component::types::AcceleratorClass::Gpu,
        ComputeAccess::Exclusive,
    ));
    assert!(matches!(
        validate_manifest_v3(&source(&[], &[shared, exclusive])),
        Err(ManifestV3ValidationError::CapabilityRequests(
            CapabilityRequestValidationError::ConflictingComputeAccess { .. }
        ))
    ));
    let first = source(
        &[],
        &[
            shared,
            CapabilityRequest::Filesystem(
                crate::component::types::FilesystemCapabilityRequest::new(
                    crate::component::types::FilesystemScope::Temporary,
                    crate::component::types::FilesystemAccess::ReadOnly,
                ),
            ),
        ],
    );
    let second = source(
        &[],
        &[
            CapabilityRequest::Filesystem(
                crate::component::types::FilesystemCapabilityRequest::new(
                    crate::component::types::FilesystemScope::Temporary,
                    crate::component::types::FilesystemAccess::ReadOnly,
                ),
            ),
            shared,
        ],
    );
    assert_eq!(
        validate_manifest_v3(&first).unwrap(),
        validate_manifest_v3(&second).unwrap()
    );
}
