#![allow(dead_code)]

use crate::component_manifest_canonical::{canonicalize_v3, CanonicalManifestV3};
use crate::component_manifest_types::{
    Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations, ComponentId,
    ComponentVersion, DisplayName, ExecutionBackend, FilesystemAccess, FilesystemCapabilityRequest,
    FilesystemScope, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceDependencyDeclarations,
    SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;

pub fn dynamic_manifest(seed: u64, same_version: bool) -> CanonicalManifestV3 {
    let display = format!("fact-label-{seed}");
    let component_version = if same_version {
        ComponentVersion::new(1, 0, 0).unwrap()
    } else {
        ComponentVersion::new((seed as u32) + 1, (seed % 997) as u32, (seed % 89) as u32).unwrap()
    };
    let (architecture, execution_backend, entrypoint) = if seed % 2 == 0 {
        (
            Architecture::X86_64,
            ExecutionBackend::Native,
            SourceEntrypoint::Native(NativeSymbol::new(&format!("entry_{seed}")).unwrap()),
        )
    } else {
        (
            Architecture::Aarch64,
            ExecutionBackend::LinuxGuest,
            SourceEntrypoint::Linux(
                crate::component_manifest_types::LinuxGuestExecutable::new(&format!("/bin/app{seed}"))
                    .unwrap(),
            ),
        )
    };
    let provided = [crate::component_manifest_types::ServiceId::new("org.example.fact.service").unwrap()];
    let required = [crate::component_manifest_types::DependencyId::from_service(
        provided[0],
    )];
    let capabilities = [CapabilityRequest::Filesystem(
        FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentData,
            if seed % 2 == 0 {
                FilesystemAccess::ReadOnly
            } else {
                FilesystemAccess::ReadWrite
            },
        ),
    )];
    let source = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new("org.example.cm6b.facts").unwrap(),
        display_name: Some(DisplayName::new(&display).unwrap()),
        component_version,
        architecture,
        execution_backend,
        entrypoint,
        memory_limit: if seed % 3 == 0 {
            OptionalLimit::Limited(ByteCount::new((seed % 4096) + 1).unwrap())
        } else {
            OptionalLimit::Unspecified
        },
        cpu_limit: if seed % 5 == 0 {
            OptionalLimit::Limited(MilliCores::new((seed % 4000) as u32 + 1).unwrap())
        } else {
            OptionalLimit::Unspecified
        },
        storage_limit: if seed % 7 == 0 {
            OptionalLimit::Limited(ByteCount::new((seed % 8192) + 1).unwrap())
        } else {
            OptionalLimit::Unspecified
        },
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(if seed % 2 == 0 {
            &capabilities
        } else {
            &[]
        })
        .unwrap(),
    })
    .unwrap();
    canonicalize_v3(&validate_manifest_v3(&source).unwrap())
}
