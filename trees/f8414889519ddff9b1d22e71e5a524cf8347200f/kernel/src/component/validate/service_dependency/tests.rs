//! Unit tests for CM-4A local service/dependency validation.

use super::*;
use crate::component::types::{ProvidedServiceDeclarations, RequiredDependencyDeclarations};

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

fn decl(provided: &[ServiceId], required: &[DependencyId]) -> ServiceDependencyDeclarations {
    ServiceDependencyDeclarations::new(
        ProvidedServiceDeclarations::try_from_slice(provided).unwrap(),
        RequiredDependencyDeclarations::try_from_slice(required).unwrap(),
    )
}

const SELF: &str = "org.example.self";

// ── valid cases ─────────────────────────────────────────────────────────────

#[test]
fn empty_empty_valid() {
    let v = validate_service_dependencies(cmp(SELF), decl(&[], &[])).unwrap();
    assert_eq!(v.provided_len(), 0);
    assert_eq!(v.required_len(), 0);
    assert_eq!(v.provided_at(0), None);
    assert_eq!(v.required_at(0), None);
}

#[test]
fn one_provided() {
    let v = validate_service_dependencies(cmp(SELF), decl(&[svc("org.example.a")], &[])).unwrap();
    assert_eq!(v.provided_len(), 1);
    assert_eq!(v.provided_at(0), Some(svc("org.example.a")));
}

#[test]
fn one_service_dependency() {
    let v = validate_service_dependencies(cmp(SELF), decl(&[], &[ds("org.example.s")])).unwrap();
    assert_eq!(v.required_len(), 1);
    assert_eq!(v.required_at(0), Some(ds("org.example.s")));
}

#[test]
fn one_component_dependency() {
    let v = validate_service_dependencies(cmp(SELF), decl(&[], &[dc("org.example.c")])).unwrap();
    assert_eq!(v.required_at(0), Some(dc("org.example.c")));
}

#[test]
fn same_text_service_and_component_allowed() {
    // Same text as provided service and as a component dependency: distinct kinds.
    let v = validate_service_dependencies(
        cmp(SELF),
        decl(&[svc("org.example.same")], &[dc("org.example.same")]),
    )
    .unwrap();
    assert_eq!(v.provided_len(), 1);
    assert_eq!(v.required_len(), 1);
}

#[test]
fn provided_and_required_same_service_allowed() {
    // Providing S and requiring S is not a provable local cycle.
    let v = validate_service_dependencies(
        cmp(SELF),
        decl(&[svc("org.example.s")], &[ds("org.example.s")]),
    )
    .unwrap();
    assert_eq!(v.provided_at(0), Some(svc("org.example.s")));
    assert_eq!(v.required_at(0), Some(ds("org.example.s")));
}

#[test]
fn provided_sorted() {
    let v = validate_service_dependencies(
        cmp(SELF),
        decl(
            &[
                svc("org.example.z"),
                svc("org.example.a"),
                svc("org.example.m"),
            ],
            &[],
        ),
    )
    .unwrap();
    assert_eq!(v.provided_at(0), Some(svc("org.example.a")));
    assert_eq!(v.provided_at(1), Some(svc("org.example.m")));
    assert_eq!(v.provided_at(2), Some(svc("org.example.z")));
}

#[test]
fn required_sorted_service_before_component() {
    // Service(..) sorts before Component(..); then lexicographic within kind.
    let v = validate_service_dependencies(
        cmp(SELF),
        decl(
            &[],
            &[
                dc("org.example.aaa"),
                ds("org.example.zzz"),
                ds("org.example.bbb"),
            ],
        ),
    )
    .unwrap();
    assert_eq!(v.required_at(0), Some(ds("org.example.bbb")));
    assert_eq!(v.required_at(1), Some(ds("org.example.zzz")));
    assert_eq!(v.required_at(2), Some(dc("org.example.aaa")));
}

#[test]
fn permutation_equality() {
    let a = validate_service_dependencies(
        cmp(SELF),
        decl(
            &[svc("org.example.b"), svc("org.example.a")],
            &[dc("org.example.y"), ds("org.example.x")],
        ),
    )
    .unwrap();
    let b = validate_service_dependencies(
        cmp(SELF),
        decl(
            &[svc("org.example.a"), svc("org.example.b")],
            &[ds("org.example.x"), dc("org.example.y")],
        ),
    )
    .unwrap();
    assert_eq!(a, b);
}

#[test]
fn clone_equality_and_getters() {
    let v = validate_service_dependencies(
        cmp(SELF),
        decl(&[svc("org.example.a")], &[ds("org.example.s")]),
    )
    .unwrap();
    let w = v.clone();
    assert_eq!(v, w);
    let collected: [ServiceId; 1] = [v.provided_iter().next().unwrap()];
    assert_eq!(collected[0], svc("org.example.a"));
}

// ── invalid cases ───────────────────────────────────────────────────────────

#[test]
fn self_component_dependency_rejected() {
    let err = validate_service_dependencies(cmp(SELF), decl(&[], &[dc(SELF)])).unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyValidationError::SelfComponentDependency {
            component_id: cmp(SELF),
            index: 0,
        }
    );
}

#[test]
fn self_dependency_index_reported() {
    let err =
        validate_service_dependencies(cmp(SELF), decl(&[], &[ds("org.example.other"), dc(SELF)]))
            .unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyValidationError::SelfComponentDependency {
            component_id: cmp(SELF),
            index: 1,
        }
    );
}

#[test]
fn duplicate_provided_adjacent() {
    let err = validate_service_dependencies(
        cmp(SELF),
        decl(&[svc("org.example.a"), svc("org.example.a")], &[]),
    )
    .unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyValidationError::DuplicateProvidedService {
            service_id: svc("org.example.a"),
            first_index: 0,
            duplicate_index: 1,
        }
    );
}

#[test]
fn duplicate_provided_non_adjacent() {
    let err = validate_service_dependencies(
        cmp(SELF),
        decl(
            &[
                svc("org.example.a"),
                svc("org.example.b"),
                svc("org.example.a"),
            ],
            &[],
        ),
    )
    .unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyValidationError::DuplicateProvidedService {
            service_id: svc("org.example.a"),
            first_index: 0,
            duplicate_index: 2,
        }
    );
}

#[test]
fn duplicate_required_service() {
    let err = validate_service_dependencies(
        cmp(SELF),
        decl(&[], &[ds("org.example.s"), ds("org.example.s")]),
    )
    .unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyValidationError::DuplicateRequiredDependency {
            dependency_id: ds("org.example.s"),
            first_index: 0,
            duplicate_index: 1,
        }
    );
}

#[test]
fn duplicate_required_component() {
    let err = validate_service_dependencies(
        cmp(SELF),
        decl(&[], &[dc("org.example.c"), dc("org.example.c")]),
    )
    .unwrap_err();
    assert_eq!(
        err,
        ServiceDependencyValidationError::DuplicateRequiredDependency {
            dependency_id: dc("org.example.c"),
            first_index: 0,
            duplicate_index: 1,
        }
    );
}

#[test]
fn service_and_component_same_text_not_duplicate() {
    // Different kinds → not a duplicate.
    let v = validate_service_dependencies(
        cmp(SELF),
        decl(&[], &[ds("org.example.same"), dc("org.example.same")]),
    )
    .unwrap();
    assert_eq!(v.required_len(), 2);
}

// ── error precedence ────────────────────────────────────────────────────────

#[test]
fn precedence_self_before_duplicate_provided() {
    let err = validate_service_dependencies(
        cmp(SELF),
        decl(&[svc("org.example.a"), svc("org.example.a")], &[dc(SELF)]),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ServiceDependencyValidationError::SelfComponentDependency { .. }
    ));
}

#[test]
fn precedence_duplicate_provided_before_duplicate_required() {
    let err = validate_service_dependencies(
        cmp(SELF),
        decl(
            &[svc("org.example.a"), svc("org.example.a")],
            &[ds("org.example.s"), ds("org.example.s")],
        ),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ServiceDependencyValidationError::DuplicateProvidedService { .. }
    ));
}

#[test]
fn duplicate_required_reported_when_only_error() {
    let err = validate_service_dependencies(
        cmp(SELF),
        decl(
            &[svc("org.example.a")],
            &[ds("org.example.s"), ds("org.example.s")],
        ),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ServiceDependencyValidationError::DuplicateRequiredDependency { .. }
    ));
}
