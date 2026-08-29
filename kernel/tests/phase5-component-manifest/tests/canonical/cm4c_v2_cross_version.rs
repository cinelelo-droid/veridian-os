//! CM-4C-R1 complete V1/V2 separation matrix.

use crate::component_manifest_canonical::{
    canonicalize, canonicalize_v2, encode_v1_into, encode_v2_into, fingerprint_v1, fingerprint_v2,
    COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN, COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN,
};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DependencyId, DisplayName,
    ExecutionBackend, LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol,
    OptionalLimit, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId, SourceEntrypoint, SourceManifest,
    SourceManifestParts, SourceManifestV2, SourceManifestV2Parts,
};
use crate::component_manifest_validate::validate_manifest_v2;

fn profile(index: usize) -> SourceManifestV2Parts {
    let (backend, entrypoint) = if index == 1 || index == 3 {
        (
            ExecutionBackend::LinuxGuest,
            SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/app").unwrap()),
        )
    } else {
        (
            ExecutionBackend::Native,
            SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        )
    };
    let (display_name, memory, cpu, storage) = if index == 2 {
        (
            Some(DisplayName::new("Complete resources Ω").unwrap()),
            OptionalLimit::Limited(ByteCount::new(4096).unwrap()),
            OptionalLimit::Limited(MilliCores::new(750).unwrap()),
            OptionalLimit::Limited(ByteCount::new(8192).unwrap()),
        )
    } else if index == 3 {
        (
            Some(DisplayName::new(&"N".repeat(96)).unwrap()),
            OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
            OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
            OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        )
    } else {
        (
            None,
            OptionalLimit::Unspecified,
            OptionalLimit::Unspecified,
            OptionalLimit::Unspecified,
        )
    };
    let dependencies = if index >= 2 {
        ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[
                ServiceId::new("org.example.service.alpha").unwrap(),
                ServiceId::new("org.example.service.beta").unwrap(),
            ])
            .unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&[
                DependencyId::from_service(ServiceId::new("org.example.service.logging").unwrap()),
                DependencyId::from_component(ComponentId::new("org.example.helper").unwrap()),
            ])
            .unwrap(),
        )
    } else {
        ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
        )
    };
    SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id: if index == 3 {
            ComponentId::new("org.example.crossversionnearmax").unwrap()
        } else {
            ComponentId::new("org.example.app").unwrap()
        },
        display_name,
        component_version: if index == 3 {
            ComponentVersion::with_prerelease(999_999_999, 999_999_999, 999_999_999, Some("p.32"))
                .unwrap()
        } else {
            ComponentVersion::new(1, 0, 0).unwrap()
        },
        architecture: match index {
            1 => Architecture::Aarch64,
            3 => Architecture::ArchitectureIndependent,
            _ => Architecture::X86_64,
        },
        execution_backend: backend,
        entrypoint,
        memory_limit: memory,
        cpu_limit: cpu,
        storage_limit: storage,
        service_dependencies: dependencies,
    }
}

fn v1_source(parts: &SourceManifestV2Parts) -> SourceManifest {
    SourceManifest::try_from_parts(SourceManifestParts {
        manifest_version: ManifestVersion::new(1, 0).unwrap(),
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
    .unwrap()
}

#[test]
fn four_v1_v2_profiles_are_separated_at_version_domain_frame_and_digest() {
    for index in 0..4 {
        let parts = profile(index);
        let source_v1 = v1_source(&parts);
        let source_v2 = SourceManifestV2::try_from_parts(parts).unwrap();
        let canonical_v1 = canonicalize(&source_v1);
        let canonical_v2 = canonicalize_v2(&validate_manifest_v2(&source_v2).unwrap());
        let mut v1_buffer = [0u8; 506];
        let mut v2_buffer = [0u8; 6780];
        let v1 = encode_v1_into(&canonical_v1, &mut v1_buffer).unwrap();
        let v2 = encode_v2_into(&canonical_v2, &mut v2_buffer).unwrap();
        assert_eq!(v1[4], 1, "V1 major profile={index}");
        assert_eq!(v2[4], 2, "V2 major profile={index}");
        assert_ne!(
            COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN,
            COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN
        );
        assert_ne!(v1, v2, "frame profile={index}");
        assert_ne!(
            fingerprint_v1(&canonical_v1).as_bytes(),
            fingerprint_v2(&canonical_v2).as_bytes(),
            "fingerprint profile={index}"
        );
    }
}
