#![allow(missing_docs)]
mod common;

use crate::component_manifest_canonical::{canonicalize_v3, fingerprint_v3};
use crate::component_manifest_lifecycle_model::{
    component_revision_v1, revision_delta_v1, update_compatibility_facts_v1,
};
use crate::component_manifest_policy_model::project_validated_component_request_v1;
use crate::component_manifest_types::{
    AcceleratorClass, CapabilityRequest, CapabilityRequestDeclarations, ComponentId,
    ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId, DeviceAccess,
    DeviceCapabilityRequest, DeviceClass, DisplayName, ExecutionBackend, FilesystemAccess,
    FilesystemCapabilityRequest, FilesystemScope, LinuxGuestExecutable, ManifestVersion,
    MilliCores, NativeSymbol, NetworkCapabilityRequest, NetworkOperation, NetworkProtocol,
    NetworkScope, OptionalLimit, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceCapabilityRequest, ServiceDependencyDeclarations, ServiceId, ServiceOperation,
    SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;
use std::collections::BTreeSet;

fn manifest(seed: u32, display: &str) -> SourceManifestV3 {
    let service = ServiceId::new(&format!("org.example.display.service.s{seed}")).unwrap();
    let provided: [ServiceId; 3] = std::array::from_fn(|index| {
        ServiceId::new(&format!("org.example.display.provided.s{seed}.p{index}")).unwrap()
    });
    let required = [
        DependencyId::from_service(service),
        DependencyId::from_component(
            ComponentId::new(&format!("org.example.display.component.s{seed}")).unwrap(),
        ),
    ];
    let capabilities = [
        CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentData,
            FilesystemAccess::ReadOnly,
        )),
        CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        )),
        CapabilityRequest::Device(DeviceCapabilityRequest::new(
            DeviceClass::Display,
            DeviceAccess::Shared,
        )),
        CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Gpu,
            ComputeAccess::Shared,
        )),
        CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service,
            ServiceOperation::Invoke,
        )),
    ];
    let entrypoint = if seed % 2 == 0 {
        SourceEntrypoint::Native(NativeSymbol::new("display_boundary_entry").unwrap())
    } else {
        SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/display-boundary").unwrap())
    };
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(&format!("org.example.display.component.root.s{seed}"))
            .unwrap(),
        display_name: Some(DisplayName::new(display).unwrap()),
        component_version: ComponentVersion::new(1 + seed % 5, seed % 17, seed % 29).unwrap(),
        architecture: if seed % 3 == 0 {
            crate::component_manifest_types::Architecture::X86_64
        } else if seed % 3 == 1 {
            crate::component_manifest_types::Architecture::Aarch64
        } else {
            crate::component_manifest_types::Architecture::ArchitectureIndependent
        },
        execution_backend: if seed % 2 == 0 {
            ExecutionBackend::Native
        } else {
            ExecutionBackend::LinuxGuest
        },
        entrypoint,
        memory_limit: OptionalLimit::Limited(
            crate::component_manifest_types::ByteCount::new(4096 + seed as u64).unwrap(),
        ),
        cpu_limit: OptionalLimit::Limited(MilliCores::new(100 + seed % 900).unwrap()),
        storage_limit: OptionalLimit::Limited(
            crate::component_manifest_types::ByteCount::new(8192 + seed as u64).unwrap(),
        ),
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&capabilities).unwrap(),
    })
    .unwrap()
}

#[test]
fn ten_thousand_unique_display_only_pairs_preserve_policy_projection() {
    let mut display_pairs = BTreeSet::new();
    for seed in 0..10_000u32 {
        let before_display = format!("Presentation before {seed}");
        let after_display = format!("Presentation after {seed}");
        assert!(display_pairs.insert((before_display.clone(), after_display.clone())));
        let before_source = manifest(seed, &before_display);
        let after_source = manifest(seed, &after_display);
        let before_validated = validate_manifest_v3(&before_source).unwrap();
        let after_validated = validate_manifest_v3(&after_source).unwrap();
        let before_projection = project_validated_component_request_v1(&before_validated);
        let after_projection = project_validated_component_request_v1(&after_validated);
        assert_eq!(before_projection, after_projection);
        let before = canonicalize_v3(&before_validated);
        let after = canonicalize_v3(&after_validated);
        let delta = revision_delta_v1(&before, &after).unwrap();
        let facts = update_compatibility_facts_v1(&delta);
        assert!(facts.display_only_change());
        assert!(!facts.same_canonical_content());
        assert!(facts.fingerprint_changed());
        assert!(!facts.same_revision_identity());
        assert_eq!(delta.changed_len(), 1);
        assert_eq!(
            delta.changed_iter().next(),
            Some(crate::component_manifest_lifecycle_model::RevisionChangeKindV1::DisplayName)
        );
        assert_ne!(fingerprint_v3(&before), fingerprint_v3(&after));
        assert_ne!(
            component_revision_v1(&before),
            component_revision_v1(&after)
        );
    }
    assert_eq!(display_pairs.len(), 10_000);
    eprintln!("CM6B_R1_DISPLAY_POLICY_BOUNDARY pairs=10000 unique_display_pairs=10000 policy_equal=true display_only=true fingerprint_changed=true identity_equal=false");
}
