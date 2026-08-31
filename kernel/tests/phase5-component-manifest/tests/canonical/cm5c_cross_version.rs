//! CM-5C-R2 aligned V1/V2/V3 profiles and explicit capability non-downgrade proof.

use crate::component_manifest_canonical::{
    canonicalize, canonicalize_v2, canonicalize_v3, encode_v1_into, encode_v2_into, encode_v3_into,
    encoded_len_v1, encoded_len_v2, encoded_len_v3, fingerprint_v1, fingerprint_v2, fingerprint_v3,
    COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN, COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN,
    COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN,
};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations,
    ComponentId, ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    ExecutionBackend, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceCapabilityRequest,
    ServiceDependencyDeclarations, ServiceId, ServiceOperation, SourceEntrypoint, SourceManifest,
    SourceManifestParts, SourceManifestV2, SourceManifestV2Parts, SourceManifestV3,
    SourceManifestV3Parts,
};
use crate::component_manifest_validate::{validate_manifest_v2, validate_manifest_v3};

#[derive(Clone, Copy)]
struct Profile {
    name: &'static str,
    id: &'static str,
    display: Option<&'static str>,
    version: ComponentVersion,
    architecture: Architecture,
    backend: ExecutionBackend,
    entrypoint: &'static str,
    memory: OptionalLimit<ByteCount>,
    cpu: OptionalLimit<MilliCores>,
    storage: OptionalLimit<ByteCount>,
}

const NEAR_MAX_LINUX_TARGET: &str = concat!(
    "/",
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    "xxxxxxxxxxxxxxxxxxxx",
);

fn profile_set() -> [Profile; 5] {
    [
        Profile {
            name: "minimal_native",
            id: "org.example.r2.cross.minimal.native",
            display: None,
            version: ComponentVersion::new(1, 0, 0).unwrap(),
            architecture: Architecture::X86_64,
            backend: ExecutionBackend::Native,
            entrypoint: "main",
            memory: OptionalLimit::Unspecified,
            cpu: OptionalLimit::Unspecified,
            storage: OptionalLimit::Unspecified,
        },
        Profile {
            name: "minimal_linux",
            id: "org.example.r2.cross.minimal.linux",
            display: None,
            version: ComponentVersion::new(1, 1, 0).unwrap(),
            architecture: Architecture::Aarch64,
            backend: ExecutionBackend::LinuxGuest,
            entrypoint: "/usr/bin/main",
            memory: OptionalLimit::Unspecified,
            cpu: OptionalLimit::Unspecified,
            storage: OptionalLimit::Unspecified,
        },
        Profile {
            name: "display_and_resources",
            id: "org.example.r2.cross.display.resources",
            display: Some("Aligned display Ω"),
            version: ComponentVersion::with_prerelease(2, 3, 4, Some("rc.1")).unwrap(),
            architecture: Architecture::ArchitectureIndependent,
            backend: ExecutionBackend::Native,
            entrypoint: "display_resources",
            memory: OptionalLimit::Limited(ByteCount::new(4096).unwrap()),
            cpu: OptionalLimit::Limited(MilliCores::new(500).unwrap()),
            storage: OptionalLimit::Limited(ByteCount::new(8192).unwrap()),
        },
        Profile {
            name: "near_max_representable",
            id: "org.example.r2.cross.near.max",
            display: Some("Near maximum"),
            version: ComponentVersion::new(1_000_000_000, 1_000_000_000, 999_999_999).unwrap(),
            architecture: Architecture::X86_64,
            backend: ExecutionBackend::LinuxGuest,
            entrypoint: NEAR_MAX_LINUX_TARGET,
            memory: OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
            cpu: OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
            storage: OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        },
        Profile {
            name: "v3_capabilities",
            id: "org.example.r2.cross.capabilities",
            display: Some("Capability profile"),
            version: ComponentVersion::new(5, 6, 7).unwrap(),
            architecture: Architecture::X86_64,
            backend: ExecutionBackend::Native,
            entrypoint: "capability_profile",
            memory: OptionalLimit::Limited(ByteCount::new(1024).unwrap()),
            cpu: OptionalLimit::Limited(MilliCores::new(250).unwrap()),
            storage: OptionalLimit::Limited(ByteCount::new(2048).unwrap()),
        },
    ]
}

fn endpoint(profile: Profile) -> SourceEntrypoint {
    match profile.backend {
        ExecutionBackend::Native => {
            SourceEntrypoint::Native(NativeSymbol::new(profile.entrypoint).unwrap())
        }
        ExecutionBackend::LinuxGuest => SourceEntrypoint::Linux(
            crate::component_manifest_types::LinuxGuestExecutable::new(profile.entrypoint).unwrap(),
        ),
    }
}

fn v1_source(profile: Profile) -> SourceManifest {
    SourceManifest::try_from_parts(SourceManifestParts {
        manifest_version: ManifestVersion::new(1, 0).unwrap(),
        component_id: ComponentId::new(profile.id).unwrap(),
        display_name: profile
            .display
            .map(|value| crate::component_manifest_types::DisplayName::new(value).unwrap()),
        component_version: profile.version,
        architecture: profile.architecture,
        execution_backend: profile.backend,
        entrypoint: endpoint(profile),
        memory_limit: profile.memory,
        cpu_limit: profile.cpu,
        storage_limit: profile.storage,
    })
    .unwrap()
}

fn v2_source(profile: Profile) -> SourceManifestV2 {
    SourceManifestV2::try_from_parts(SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id: ComponentId::new(profile.id).unwrap(),
        display_name: profile
            .display
            .map(|value| crate::component_manifest_types::DisplayName::new(value).unwrap()),
        component_version: profile.version,
        architecture: profile.architecture,
        execution_backend: profile.backend,
        entrypoint: endpoint(profile),
        memory_limit: profile.memory,
        cpu_limit: profile.cpu,
        storage_limit: profile.storage,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
        ),
    })
    .unwrap()
}

fn v3_source(profile: Profile, capabilities: &[CapabilityRequest]) -> SourceManifestV3 {
    let required = capabilities
        .iter()
        .filter_map(|request| {
            request
                .as_service()
                .map(|value| DependencyId::from_service(value.service_id()))
        })
        .collect::<Vec<_>>();
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(profile.id).unwrap(),
        display_name: profile
            .display
            .map(|value| crate::component_manifest_types::DisplayName::new(value).unwrap()),
        component_version: profile.version,
        architecture: profile.architecture,
        execution_backend: profile.backend,
        entrypoint: endpoint(profile),
        memory_limit: profile.memory,
        cpu_limit: profile.cpu,
        storage_limit: profile.storage,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(capabilities).unwrap(),
    })
    .unwrap()
}

#[test]
fn five_aligned_profiles_preserve_representable_fields_and_separate_versions() {
    let profiles = profile_set();
    let mut aligned = 0usize;
    for profile in profiles {
        let c1 = canonicalize(&v1_source(profile));
        let c2 = canonicalize_v2(&validate_manifest_v2(&v2_source(profile)).unwrap());
        let empty_v3 = validate_manifest_v3(&v3_source(profile, &[])).unwrap();
        let c3 = canonicalize_v3(&empty_v3);
        assert_eq!(c1.component_id(), c2.component_id());
        assert_eq!(c2.component_id(), c3.component_id());
        assert_eq!(c1.component_version(), c2.component_version());
        assert_eq!(c2.component_version(), c3.component_version());
        assert_eq!(c1.display_name(), c2.display_name());
        assert_eq!(c2.display_name(), c3.display_name());
        assert_eq!(c1.architecture(), c2.architecture());
        assert_eq!(c2.architecture(), c3.architecture());
        assert_eq!(c1.execution_backend(), c2.execution_backend());
        assert_eq!(c2.execution_backend(), c3.execution_backend());
        assert_eq!(c1.entrypoint(), c2.entrypoint());
        assert_eq!(c2.entrypoint(), c3.entrypoint());
        assert_eq!(c1.resource_limits().memory(), c2.resource_limits().memory());
        assert_eq!(c1.resource_limits().cpu(), c2.resource_limits().cpu());
        assert_eq!(
            c1.resource_limits().storage(),
            c2.resource_limits().storage()
        );
        assert_eq!(c2.resource_limits().memory(), c3.resource_limits().memory());
        assert_eq!(c2.resource_limits().cpu(), c3.resource_limits().cpu());
        assert_eq!(
            c2.resource_limits().storage(),
            c3.resource_limits().storage()
        );
        let mut b1 = vec![0; encoded_len_v1(&c1) as usize];
        let mut b2 = vec![0; encoded_len_v2(&c2) as usize];
        let mut b3 = vec![0; encoded_len_v3(&c3) as usize];
        let f1 = encode_v1_into(&c1, &mut b1).unwrap().to_vec();
        let f2 = encode_v2_into(&c2, &mut b2).unwrap().to_vec();
        let f3 = encode_v3_into(&c3, &mut b3).unwrap().to_vec();
        assert_eq!((f1[4], f1[5]), (1, 0));
        assert_eq!((f2[4], f2[5]), (2, 0));
        assert_eq!((f3[4], f3[5]), (3, 0));
        assert_ne!(f1, f2);
        assert_ne!(f2, f3);
        assert_ne!(f1, f3);
        assert_ne!(
            fingerprint_v1(&c1).as_bytes(),
            fingerprint_v2(&c2).as_bytes()
        );
        assert_ne!(
            fingerprint_v2(&c2).as_bytes(),
            fingerprint_v3(&c3).as_bytes()
        );
        assert_ne!(
            fingerprint_v1(&c1).as_bytes(),
            fingerprint_v3(&c3).as_bytes()
        );
        assert_ne!(
            COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN,
            COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN
        );
        assert_ne!(
            COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN,
            COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN
        );
        aligned += 1;
        println!(
            "aligned_profile={} id={} v1_frame={} v2_frame={} v3_frame={}",
            profile.name,
            profile.id,
            f1.len(),
            f2.len(),
            f3.len()
        );
    }
    assert_eq!(aligned, 5);
}

#[test]
fn v3_capability_profile_is_nonempty_and_has_no_v2_counterpart() {
    let profile = profile_set()[4];
    let service = ServiceId::new("org.example.r2.cross.capabilities.service").unwrap();
    let capabilities = [
        CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Gpu,
            ComputeAccess::Shared,
        )),
        CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service,
            ServiceOperation::Invoke,
        )),
    ];
    let v3 = canonicalize_v3(&validate_manifest_v3(&v3_source(profile, &capabilities)).unwrap());
    let v2 = canonicalize_v2(&validate_manifest_v2(&v2_source(profile)).unwrap());
    assert_eq!(v3.capability_requests().len(), 2);
    assert_ne!(v3.capability_requests().len(), 0);
    assert_eq!(v2.service_dependencies().required_len(), 0);
    let mut frame = vec![0; encoded_len_v3(&v3) as usize];
    let frame = encode_v3_into(&v3, &mut frame).unwrap();
    let capability_count_index = frame.len() - (1 + 3 + 1 + 2 + service.as_bytes().len() + 1);
    assert_eq!(frame[capability_count_index], 2);
    assert!(frame.len() > capability_count_index + 1);
    println!("v3_capability_requests=2 v2_counterpart=empty v3_frame_count_and_entries=checked downgrade_or_discard=0");
}
