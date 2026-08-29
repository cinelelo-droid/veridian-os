//! Unit tests for the CM-4A declaration model (types crate).

use super::*;
use super::super::id::ComponentId;

fn svc(s: &str) -> ServiceId {
    ServiceId::new(s).unwrap()
}

fn dep_svc(s: &str) -> DependencyId {
    DependencyId::from_service(svc(s))
}

fn dep_cmp(s: &str) -> DependencyId {
    DependencyId::from_component(ComponentId::new(s).unwrap())
}

// ── Provided services ───────────────────────────────────────────────────────

#[test]
fn provided_empty() {
    let p = ProvidedServiceDeclarations::try_from_slice(&[]).unwrap();
    assert_eq!(p.len(), 0);
    assert!(p.is_empty());
    assert_eq!(p.get(0), None);
    assert_eq!(p.iter().count(), 0);
}

#[test]
fn provided_one() {
    let p = ProvidedServiceDeclarations::try_from_slice(&[svc("org.example.a")]).unwrap();
    assert_eq!(p.len(), 1);
    assert!(!p.is_empty());
    assert_eq!(p.get(0), Some(svc("org.example.a")));
    assert_eq!(p.get(1), None);
}

#[test]
fn provided_max_exact() {
    let ids: [ServiceId; MAX_PROVIDED_SERVICES as usize] = [
        svc("org.example.s00"),
        svc("org.example.s01"),
        svc("org.example.s02"),
        svc("org.example.s03"),
        svc("org.example.s04"),
        svc("org.example.s05"),
        svc("org.example.s06"),
        svc("org.example.s07"),
        svc("org.example.s08"),
        svc("org.example.s09"),
        svc("org.example.s10"),
        svc("org.example.s11"),
        svc("org.example.s12"),
        svc("org.example.s13"),
        svc("org.example.s14"),
        svc("org.example.s15"),
    ];
    let p = ProvidedServiceDeclarations::try_from_slice(&ids).unwrap();
    assert_eq!(p.len(), MAX_PROVIDED_SERVICES);
    assert_eq!(p.get(0), Some(ids[0]));
    assert_eq!(p.get(MAX_PROVIDED_SERVICES - 1), Some(ids[15]));
    assert_eq!(p.get(MAX_PROVIDED_SERVICES), None);
}

#[test]
fn provided_max_plus_one() {
    // 17 identical ids: construction checks only length, not duplicates.
    let ids = [svc("org.example.x"); MAX_PROVIDED_SERVICES as usize + 1];
    let err = ProvidedServiceDeclarations::try_from_slice(&ids).unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyBuildError::TooManyProvidedServices {
            observed: 17,
            observed_saturated: false,
            max: MAX_PROVIDED_SERVICES,
        }
    );
}

#[test]
fn provided_order_preserved() {
    let p = ProvidedServiceDeclarations::try_from_slice(&[
        svc("org.example.z"),
        svc("org.example.a"),
        svc("org.example.m"),
    ])
    .unwrap();
    let got: [ServiceId; 3] = [p.get(0).unwrap(), p.get(1).unwrap(), p.get(2).unwrap()];
    assert_eq!(
        got,
        [
            svc("org.example.z"),
            svc("org.example.a"),
            svc("org.example.m")
        ]
    );
}

#[test]
fn provided_duplicates_preserved() {
    let p =
        ProvidedServiceDeclarations::try_from_slice(&[svc("org.example.a"), svc("org.example.a")])
            .unwrap();
    assert_eq!(p.len(), 2);
    assert_eq!(p.get(0), p.get(1));
}

#[test]
fn provided_clone_equality() {
    let p = ProvidedServiceDeclarations::try_from_slice(&[svc("org.example.a")]).unwrap();
    let q = p.clone();
    assert_eq!(p, q);
}

// ── Required dependencies ───────────────────────────────────────────────────

#[test]
fn required_empty() {
    let r = RequiredDependencyDeclarations::try_from_slice(&[]).unwrap();
    assert_eq!(r.len(), 0);
    assert!(r.is_empty());
    assert_eq!(r.get(0), None);
}

#[test]
fn required_one_service_one_component() {
    let r = RequiredDependencyDeclarations::try_from_slice(&[
        dep_svc("org.example.svc"),
        dep_cmp("org.example.cmp"),
    ])
    .unwrap();
    assert_eq!(r.len(), 2);
    assert!(r.get(0).unwrap().is_service());
    assert!(r.get(1).unwrap().is_component());
}

#[test]
fn required_max_exact() {
    let ids = [dep_cmp("org.example.c"); MAX_REQUIRED_DEPENDENCIES as usize];
    let r = RequiredDependencyDeclarations::try_from_slice(&ids).unwrap();
    assert_eq!(r.len(), MAX_REQUIRED_DEPENDENCIES);
    assert_eq!(r.get(0), Some(ids[0]));
    assert_eq!(r.get(MAX_REQUIRED_DEPENDENCIES - 1), Some(ids[31]));
    assert_eq!(r.get(MAX_REQUIRED_DEPENDENCIES), None);
}

#[test]
fn required_max_plus_one() {
    // 33 identical deps: construction checks only length, not duplicates.
    let ids = [dep_cmp("org.example.c"); MAX_REQUIRED_DEPENDENCIES as usize + 1];
    let err = RequiredDependencyDeclarations::try_from_slice(&ids).unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyBuildError::TooManyRequiredDependencies {
            observed: 33,
            observed_saturated: false,
            max: MAX_REQUIRED_DEPENDENCIES,
        }
    );
}

#[test]
fn required_service_component_kinds_distinct() {
    // Same text, different kind → distinct dependencies, both preserved.
    let r = RequiredDependencyDeclarations::try_from_slice(&[
        dep_svc("org.example.same"),
        dep_cmp("org.example.same"),
    ])
    .unwrap();
    assert_eq!(r.len(), 2);
    assert_ne!(r.get(0), r.get(1));
    assert!(r.get(0).unwrap().is_service());
    assert!(r.get(1).unwrap().is_component());
}

#[test]
fn required_order_and_duplicates_preserved() {
    let r = RequiredDependencyDeclarations::try_from_slice(&[
        dep_cmp("org.example.b"),
        dep_cmp("org.example.a"),
        dep_cmp("org.example.b"),
    ])
    .unwrap();
    assert_eq!(r.len(), 3);
    assert_eq!(r.get(0), r.get(2));
}

#[test]
fn required_clone_equality() {
    let r = RequiredDependencyDeclarations::try_from_slice(&[dep_svc("org.example.a")]).unwrap();
    assert_eq!(r, r.clone());
}

// ── Aggregate ───────────────────────────────────────────────────────────────

#[test]
fn aggregate_new_and_getters() {
    let p = ProvidedServiceDeclarations::try_from_slice(&[svc("org.example.p")]).unwrap();
    let r = RequiredDependencyDeclarations::try_from_slice(&[dep_svc("org.example.r")]).unwrap();
    let agg = ServiceDependencyDeclarations::new(p.clone(), r.clone());
    assert_eq!(agg.provided(), &p);
    assert_eq!(agg.required(), &r);
    let (p2, r2) = agg.into_parts();
    assert_eq!(p2, p);
    assert_eq!(r2, r);
}
