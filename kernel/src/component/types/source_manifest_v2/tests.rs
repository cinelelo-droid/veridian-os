//! Unit tests for the Schema V2 source model (CM-4B).

use super::*;
use super::super::entrypoint::{LinuxGuestExecutable, NativeSymbol};
use super::super::service_dependency::{
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceDependencyBuildError,
    MAX_PROVIDED_SERVICES, MAX_REQUIRED_DEPENDENCIES,
};
use super::super::{DependencyId, ServiceId, MAX_ID_LEN};

fn svc(s: &str) -> ServiceId {
    ServiceId::new(s).unwrap()
}
fn cmp(s: &str) -> ComponentId {
    ComponentId::new(s).unwrap()
}
fn ds(s: &str) -> DependencyId {
    DependencyId::from_service(svc(s))
}
fn dc(s: &str) -> DependencyId {
    DependencyId::from_component(cmp(s))
}

fn empty_decls() -> ServiceDependencyDeclarations {
    ServiceDependencyDeclarations::new(
        ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
        RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
    )
}

fn decls(provided: &[ServiceId], required: &[DependencyId]) -> ServiceDependencyDeclarations {
    ServiceDependencyDeclarations::new(
        ProvidedServiceDeclarations::try_from_slice(provided).unwrap(),
        RequiredDependencyDeclarations::try_from_slice(required).unwrap(),
    )
}

fn v2_parts(deps: ServiceDependencyDeclarations) -> SourceManifestV2Parts {
    SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id: cmp("org.example.app"),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
        service_dependencies: deps,
    }
}

#[test]
fn valid_minimal() {
    let v2 = SourceManifestV2::try_from_parts(v2_parts(empty_decls())).unwrap();
    assert_eq!(v2.manifest_version().major(), 2);
    assert_eq!(v2.manifest_version().minor(), 0);
    assert_eq!(v2.component_id(), cmp("org.example.app"));
    assert_eq!(v2.service_dependencies().provided().len(), 0);
    assert_eq!(v2.service_dependencies().required().len(), 0);
}

#[test]
fn valid_full_declarations() {
    let deps = decls(
        &[svc("org.example.s1"), svc("org.example.s2")],
        &[ds("org.example.req-s"), dc("org.example.req-c")],
    );
    let v2 = SourceManifestV2::try_from_parts(v2_parts(deps)).unwrap();
    assert_eq!(v2.service_dependencies().provided().len(), 2);
    assert_eq!(v2.service_dependencies().required().len(), 2);
    assert_eq!(
        v2.service_dependencies().provided().get(0),
        Some(svc("org.example.s1"))
    );
    assert!(v2
        .service_dependencies()
        .required()
        .get(0)
        .unwrap()
        .is_service());
    assert!(v2
        .service_dependencies()
        .required()
        .get(1)
        .unwrap()
        .is_component());
}

#[test]
fn rejects_version_1_0() {
    let mut p = v2_parts(empty_decls());
    p.manifest_version = ManifestVersion::new(1, 0).unwrap();
    assert_eq!(
        SourceManifestV2::try_from_parts(p),
        Err(SourceManifestV2Error::UnsupportedManifestVersion)
    );
}

#[test]
fn rejects_unsupported_version() {
    let mut p = v2_parts(empty_decls());
    p.manifest_version = ManifestVersion::new(3, 0).unwrap();
    assert_eq!(
        SourceManifestV2::try_from_parts(p),
        Err(SourceManifestV2Error::UnsupportedManifestVersion)
    );
    let mut p2 = v2_parts(empty_decls());
    p2.manifest_version = ManifestVersion::new(2, 1).unwrap();
    assert_eq!(
        SourceManifestV2::try_from_parts(p2),
        Err(SourceManifestV2Error::UnsupportedManifestVersion)
    );
}

#[test]
fn rejects_backend_mismatch() {
    let mut p = v2_parts(empty_decls());
    // Native backend with a Linux entrypoint.
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/app").unwrap());
    assert_eq!(
        SourceManifestV2::try_from_parts(p),
        Err(SourceManifestV2Error::BackendEntrypointMismatch)
    );
}

#[test]
fn duplicates_preserved_in_source_model() {
    // Duplicates are allowed at the source level (rejected later by CM-4A).
    let deps = decls(&[svc("org.example.dup"), svc("org.example.dup")], &[]);
    let v2 = SourceManifestV2::try_from_parts(v2_parts(deps)).unwrap();
    assert_eq!(v2.service_dependencies().provided().len(), 2);
}

#[test]
fn self_dependency_preserved_in_source_model() {
    // Self-dependency is allowed at the source level (rejected later by CM-4A).
    let deps = decls(&[], &[dc("org.example.app")]);
    let v2 = SourceManifestV2::try_from_parts(v2_parts(deps)).unwrap();
    assert_eq!(v2.service_dependencies().required().len(), 1);
}

#[test]
fn order_preserved() {
    let deps = decls(
        &[svc("org.example.z"), svc("org.example.a")],
        &[dc("org.example.y"), ds("org.example.b")],
    );
    let v2 = SourceManifestV2::try_from_parts(v2_parts(deps)).unwrap();
    assert_eq!(
        v2.service_dependencies().provided().get(0),
        Some(svc("org.example.z"))
    );
    assert_eq!(
        v2.service_dependencies().provided().get(1),
        Some(svc("org.example.a"))
    );
    assert!(v2
        .service_dependencies()
        .required()
        .get(0)
        .unwrap()
        .is_component());
    assert!(v2
        .service_dependencies()
        .required()
        .get(1)
        .unwrap()
        .is_service());
}

#[test]
fn max_declarations() {
    let mut provided = [svc("org.example.s"); MAX_PROVIDED_SERVICES as usize];
    for (i, slot) in provided.iter_mut().enumerate() {
        *slot = svc(&std::format!("org.example.s{i:02}"));
    }
    let mut required = [dc("org.example.c"); MAX_REQUIRED_DEPENDENCIES as usize];
    for (i, slot) in required.iter_mut().enumerate() {
        *slot = dc(&std::format!("org.example.c{i:02}"));
    }
    let deps = decls(&provided, &required);
    let v2 = SourceManifestV2::try_from_parts(v2_parts(deps)).unwrap();
    assert_eq!(
        v2.service_dependencies().provided().len(),
        MAX_PROVIDED_SERVICES
    );
    assert_eq!(
        v2.service_dependencies().required().len(),
        MAX_REQUIRED_DEPENDENCIES
    );
}

#[test]
fn clone_equality() {
    let deps = decls(&[svc("org.example.s")], &[ds("org.example.r")]);
    let v2 = SourceManifestV2::try_from_parts(v2_parts(deps)).unwrap();
    let v2b = v2.clone();
    assert_eq!(v2, v2b);
}

#[test]
fn exact_iter_constructors() {
    let provided = ProvidedServiceDeclarations::try_from_exact_iter(
        [svc("org.example.a"), svc("org.example.b")].into_iter(),
    )
    .unwrap();
    assert_eq!(provided.len(), 2);
    assert_eq!(provided.get(0), Some(svc("org.example.a")));
    assert_eq!(provided.get(1), Some(svc("org.example.b")));

    let required = RequiredDependencyDeclarations::try_from_exact_iter(
        [ds("org.example.s"), dc("org.example.c")].into_iter(),
    )
    .unwrap();
    assert_eq!(required.len(), 2);
    assert!(required.get(0).unwrap().is_service());
    assert!(required.get(1).unwrap().is_component());
}

#[test]
fn exact_iter_overflow() {
    let too_many = [svc("org.example.x"); MAX_PROVIDED_SERVICES as usize + 1];
    let err = ProvidedServiceDeclarations::try_from_exact_iter(too_many.into_iter()).unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyBuildError::TooManyProvidedServices {
            observed: 17,
            observed_saturated: false,
            max: MAX_PROVIDED_SERVICES,
        }
    );

    let too_many_req = [dc("org.example.x"); MAX_REQUIRED_DEPENDENCIES as usize + 1];
    let err2 =
        RequiredDependencyDeclarations::try_from_exact_iter(too_many_req.into_iter()).unwrap_err();
    assert_eq!(
        err2,
        ServiceDependencyBuildError::TooManyRequiredDependencies {
            observed: 33,
            observed_saturated: false,
            max: MAX_REQUIRED_DEPENDENCIES,
        }
    );
}

#[test]
fn service_component_kind_preservation() {
    let required = RequiredDependencyDeclarations::try_from_slice(&[
        ds("org.example.same"),
        dc("org.example.same"),
    ])
    .unwrap();
    assert_eq!(required.len(), 2);
    assert_ne!(required.get(0), required.get(1));
    assert!(required.get(0).unwrap().is_service());
    assert!(required.get(1).unwrap().is_component());
}

#[test]
fn max_len_id_boundary() {
    // A valid ComponentId at exactly MAX_ID_LEN bytes (multi-segment, each ≤ 63).
    // 3 (org) + 1(.) + 62 (a) + 1(.) + 58 (b) + 1(.) + 2 (c) = 128 = MAX_ID_LEN.
    let s = std::format!(
        "org.{}.{}.{}",
        "a".repeat(62),
        "b".repeat(58),
        "c".repeat(2)
    );
    assert_eq!(s.len(), MAX_ID_LEN as usize);
    let id = cmp(&s); // must not panic
    assert_eq!(id.as_str().len(), MAX_ID_LEN as usize);
}
