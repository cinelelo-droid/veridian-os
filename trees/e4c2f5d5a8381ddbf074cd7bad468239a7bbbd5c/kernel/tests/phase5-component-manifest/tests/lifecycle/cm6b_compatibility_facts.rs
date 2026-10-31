#![allow(missing_docs)]
mod common;

use common::cm6b_oracle::reference_delta;
use crate::component_manifest_canonical::{canonicalize_v3, CanonicalManifestV3};
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, update_compatibility_facts_v1, RevisionChangeKindV1,
    UpdateCompatibilityFactsV1,
};
use crate::component_manifest_types::{
    Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations, ComponentId,
    ComponentVersion, DisplayName, ExecutionBackend, FilesystemAccess, FilesystemCapabilityRequest,
    FilesystemScope, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceDependencyDeclarations,
    SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;
use std::collections::BTreeSet;

fn dynamic_manifest(seed: u64, same_version: bool) -> CanonicalManifestV3 {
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

fn assert_facts(
    actual: UpdateCompatibilityFactsV1,
    expected: &common::cm6b_oracle::ReferenceFacts,
) {
    assert_eq!(
        actual.same_canonical_content(),
        expected.same_canonical_content
    );
    assert_eq!(
        actual.same_revision_identity(),
        expected.same_revision_identity
    );
    assert_eq!(actual.fingerprint_changed(), expected.fingerprint_changed);
    assert_eq!(actual.version_relation(), expected.version_relation);
    assert_eq!(
        actual.content_changed_without_version_change(),
        expected.content_changed_without_version_change
    );
    assert_eq!(actual.version_only_change(), expected.version_only_change);
    assert_eq!(actual.display_only_change(), expected.display_only_change);
    assert_eq!(
        actual.execution_declaration_changed(),
        expected.execution_declaration_changed
    );
    assert_eq!(
        actual.resource_declaration_changed(),
        expected.resource_declaration_changed
    );
    assert_eq!(
        actual.provided_services_added(),
        expected.provided_services_added
    );
    assert_eq!(
        actual.provided_services_removed(),
        expected.provided_services_removed
    );
    assert_eq!(
        actual.required_dependencies_added(),
        expected.required_dependencies_added
    );
    assert_eq!(
        actual.required_dependencies_removed(),
        expected.required_dependencies_removed
    );
    assert_eq!(
        actual.capability_requests_added(),
        expected.capability_requests_added
    );
    assert_eq!(
        actual.capability_requests_removed(),
        expected.capability_requests_removed
    );
}

#[test]
fn twenty_five_thousand_valid_deltas_have_only_fact_projection() {
    let mut keys = BTreeSet::new();
    for seed in 0..25_000u64 {
        let before = dynamic_manifest(seed, false);
        let after = dynamic_manifest(seed + 100_000, false);
        let key = (
            *crate::component_manifest_canonical::fingerprint_v3(&before).as_bytes(),
            *crate::component_manifest_canonical::fingerprint_v3(&after).as_bytes(),
        );
        assert!(keys.insert(key));
        let expected = reference_delta(&before, &after).unwrap();
        let delta = revision_delta_v1(&before, &after).unwrap();
        assert_facts(update_compatibility_facts_v1(&delta), &expected.facts);
        let facts = update_compatibility_facts_v1(&delta);
        assert_eq!(facts.same_canonical_content(), delta.is_empty());
        assert_eq!(facts.fingerprint_changed(), !facts.same_revision_identity());
        assert_eq!(
            facts.content_changed_without_version_change(),
            facts.version_relation()
                == crate::component_manifest_lifecycle_model::ComponentVersionRelationV1::Equal
                && !facts.same_canonical_content()
        );
        assert_eq!(
            facts.version_only_change(),
            delta.changed_iter().collect::<Vec<_>>() == [RevisionChangeKindV1::ComponentVersion]
        );
        assert_eq!(
            facts.display_only_change(),
            delta.changed_iter().collect::<Vec<_>>() == [RevisionChangeKindV1::DisplayName]
        );
        assert_eq!(
            facts.execution_declaration_changed(),
            delta.changed_iter().any(|kind| matches!(
                kind,
                RevisionChangeKindV1::Architecture
                    | RevisionChangeKindV1::ExecutionBackend
                    | RevisionChangeKindV1::Entrypoint
            ))
        );
        assert_eq!(
            facts.resource_declaration_changed(),
            delta.changed_iter().any(|kind| matches!(
                kind,
                RevisionChangeKindV1::MemoryLimit
                    | RevisionChangeKindV1::CpuLimit
                    | RevisionChangeKindV1::StorageLimit
            ))
        );
    }
    assert_eq!(keys.len(), 25_000);
    eprintln!("CM6B_FACTS deltas=25000 unique_pairs=25000 oracle_mismatches=0");
}
