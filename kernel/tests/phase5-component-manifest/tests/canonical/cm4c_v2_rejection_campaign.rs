//! CM-4C-R1 unique rejection-before-canonicalization campaigns.

use crate::component_manifest_canonical::canonicalize_v2;
use crate::component_manifest_types::{
    Architecture, ComponentId, ComponentVersion, DependencyId, ExecutionBackend, ManifestVersion,
    NativeSymbol, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId, SourceEntrypoint, SourceManifestV2,
    SourceManifestV2Parts,
};
use crate::component_manifest_validate::{validate_manifest_v2, ServiceDependencyValidationError};

fn source(
    component_id: ComponentId,
    provided: &[ServiceId],
    required: &[DependencyId],
) -> SourceManifestV2 {
    SourceManifestV2::try_from_parts(SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id,
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: crate::component_manifest_types::OptionalLimit::Unspecified,
        cpu_limit: crate::component_manifest_types::OptionalLimit::Unspecified,
        storage_limit: crate::component_manifest_types::OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(required).unwrap(),
        ),
    })
    .unwrap()
}

fn provided_id(seed: usize, index: usize) -> ServiceId {
    ServiceId::new(&format!("org.example.service.p{seed}x{index}")).unwrap()
}

fn required_service(seed: usize, index: usize) -> DependencyId {
    DependencyId::from_service(
        ServiceId::new(&format!("org.example.service.r{seed}x{index}")).unwrap(),
    )
}

fn required_component(seed: usize, index: usize) -> DependencyId {
    DependencyId::from_component(
        ComponentId::new(&format!("org.example.dep{seed}x{index}")).unwrap(),
    )
}

fn assert_error(
    source: SourceManifestV2,
    expected: ServiceDependencyValidationError,
    category: &str,
    seed: usize,
) {
    let result = validate_manifest_v2(&source);
    assert_eq!(result, Err(expected), "category={category} seed={seed}");
    assert!(
        result.is_err(),
        "invalid source unexpectedly validated: {category} seed={seed}"
    );
    if let Ok(validated) = result {
        let _ = canonicalize_v2(&validated);
        panic!("canonical manifest was produced for {category} seed={seed}");
    }
}

#[test]
fn rejects_100_distinct_duplicate_provided_services_with_exact_errors() {
    for seed in 0..100 {
        let length = 4 + seed % 8;
        let first_index = seed % 3;
        let duplicate_index = first_index + 1 + seed % (length - first_index - 1);
        let duplicated = provided_id(seed, 99);
        let mut values = (0..length)
            .map(|index| provided_id(seed, index))
            .collect::<Vec<_>>();
        values[first_index] = duplicated;
        values[duplicate_index] = duplicated;
        let component = ComponentId::new(&format!("org.example.app{seed}")).unwrap();
        assert_error(
            source(component, &values, &[]),
            ServiceDependencyValidationError::DuplicateProvidedService {
                service_id: duplicated,
                first_index: first_index as u8,
                duplicate_index: duplicate_index as u8,
            },
            "duplicate provided",
            seed,
        );
    }
}

#[test]
fn rejects_100_distinct_duplicate_required_services_with_exact_errors() {
    for seed in 0..100 {
        let length = 4 + seed % 8;
        let first_index = seed % 3;
        let duplicate_index = first_index + 1 + seed % (length - first_index - 1);
        let duplicated = required_service(seed, 99);
        let mut values = (0..length)
            .map(|index| required_service(seed, index))
            .collect::<Vec<_>>();
        values[first_index] = duplicated;
        values[duplicate_index] = duplicated;
        let component = ComponentId::new(&format!("org.example.app{seed}")).unwrap();
        assert_error(
            source(component, &[], &values),
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id: duplicated,
                first_index: first_index as u8,
                duplicate_index: duplicate_index as u8,
            },
            "duplicate required service",
            seed,
        );
    }
}

#[test]
fn rejects_100_distinct_duplicate_required_components_with_exact_errors() {
    for seed in 0..100 {
        let length = 4 + seed % 8;
        let first_index = seed % 3;
        let duplicate_index = first_index + 1 + seed % (length - first_index - 1);
        let duplicated = required_component(seed, 99);
        let mut values = (0..length)
            .map(|index| required_component(seed, index))
            .collect::<Vec<_>>();
        values[first_index] = duplicated;
        values[duplicate_index] = duplicated;
        let component = ComponentId::new(&format!("org.example.app{seed}")).unwrap();
        assert_error(
            source(component, &[], &values),
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id: duplicated,
                first_index: first_index as u8,
                duplicate_index: duplicate_index as u8,
            },
            "duplicate required component",
            seed,
        );
    }
}

#[test]
fn rejects_100_distinct_direct_self_components_with_exact_errors() {
    for seed in 0..100 {
        let component = ComponentId::new(&format!("org.example.app{seed}")).unwrap();
        let index = seed % 8;
        let mut values = Vec::new();
        for entry in 0..(index + 1) {
            values.push(required_component(seed + 1, entry));
        }
        values[index] = DependencyId::from_component(component);
        for entry in 0..(seed % 5) {
            values.push(if entry % 2 == 0 {
                required_service(seed, entry + 50)
            } else {
                required_component(seed + 2, entry + 50)
            });
        }
        assert_error(
            source(component, &[], &values),
            ServiceDependencyValidationError::SelfComponentDependency {
                component_id: component,
                index: index as u8,
            },
            "self component",
            seed,
        );
    }
}
