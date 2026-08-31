use super::*;
use super::super::{
    Architecture, CapabilityRequest, CapabilityRequestDeclarations, ComponentId, ComponentVersion,
    ComputeAccess, ComputeCapabilityRequest, ExecutionBackend, FilesystemAccess,
    FilesystemCapabilityRequest, FilesystemScope, ManifestVersion, NativeSymbol, OptionalLimit,
    ServiceDependencyDeclarations, ServiceId, ServiceOperation, SourceEntrypoint,
};

fn base(version: ManifestVersion) -> SourceManifestV3Parts {
    SourceManifestV3Parts {
        manifest_version: version,
        component_id: ComponentId::new("org.example.app").unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 2, 3).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(
            super::super::ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            super::super::RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&[]).unwrap(),
    }
}

#[test]
fn minimal_and_full_v3_are_structural_only() {
    let minimal =
        SourceManifestV3::try_from_parts(base(ManifestVersion::new(3, 0).unwrap())).unwrap();
    assert_eq!(
        minimal.manifest_version(),
        ManifestVersion::new(3, 0).unwrap()
    );
    assert!(minimal.capability_requests().is_empty());

    let service = ServiceId::new("org.example.logging").unwrap();
    let request = CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
        FilesystemScope::SharedData,
        FilesystemAccess::ReadWrite,
    ));
    let mut parts = base(ManifestVersion::new(3, 0).unwrap());
    parts.capability_requests = CapabilityRequestDeclarations::try_from_slice(&[
        request,
        CapabilityRequest::Service(super::super::ServiceCapabilityRequest::new(
            service,
            ServiceOperation::Invoke,
        )),
        request,
        CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            super::super::AcceleratorClass::Gpu,
            ComputeAccess::Shared,
        )),
    ])
    .unwrap();
    let full = SourceManifestV3::try_from_parts(parts).unwrap();
    assert_eq!(full.capability_requests().len(), 4);
    assert_eq!(full.capability_requests().get(0), Some(request));
    assert_eq!(full.capability_requests().get(2), Some(request));
}

#[test]
fn only_version_3_0_is_accepted() {
    for version in [
        ManifestVersion::new(1, 0).unwrap(),
        ManifestVersion::new(2, 0).unwrap(),
        ManifestVersion::new(3, 1).unwrap(),
    ] {
        assert_eq!(
            SourceManifestV3::try_from_parts(base(version)),
            Err(SourceManifestV3Error::UnsupportedManifestVersion)
        );
    }
}

#[test]
fn backend_mismatch_is_structural_error() {
    let mut parts = base(ManifestVersion::new(3, 0).unwrap());
    parts.execution_backend = ExecutionBackend::LinuxGuest;
    assert_eq!(
        SourceManifestV3::try_from_parts(parts),
        Err(SourceManifestV3Error::BackendEntrypointMismatch)
    );
}
