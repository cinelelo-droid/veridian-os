//! CM-4A explicit validation matrix (≥40 named vectors).
//!
//! Each vector validates a declaration set against `component_id` and checks the
//! integral result (full ordered output) or the exact error tuple.

use crate::component_manifest_types::{
    ComponentId, DependencyId, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId,
};
use crate::component_manifest_validate::{
    validate_service_dependencies, ServiceDependencyValidationError,
};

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

enum Expected {
    Ok {
        provided: Vec<ServiceId>,
        required: Vec<DependencyId>,
    },
    Err(ServiceDependencyValidationError),
}

struct Case {
    name: &'static str,
    self_id: &'static str,
    provided: Vec<ServiceId>,
    required: Vec<DependencyId>,
    expected: Expected,
}

fn ok(provided: &[&str], required: &[DependencyId]) -> Expected {
    Expected::Ok {
        provided: provided.iter().map(|s| svc(s)).collect(),
        required: required.to_vec(),
    }
}

fn cases() -> Vec<Case> {
    let self_id = "org.example.self";
    let mut v: Vec<Case> = Vec::new();
    let mut add = |name: &'static str,
                   self_id: &'static str,
                   provided: Vec<ServiceId>,
                   required: Vec<DependencyId>,
                   expected: Expected| {
        v.push(Case {
            name,
            self_id,
            provided,
            required,
            expected,
        });
    };

    // ── valid ──
    add("valid_empty", self_id, vec![], vec![], ok(&[], &[]));
    add(
        "valid_provided_only",
        self_id,
        vec![svc("org.example.a")],
        vec![],
        ok(&["org.example.a"], &[]),
    );
    add(
        "valid_required_service_only",
        self_id,
        vec![],
        vec![ds("org.example.s")],
        ok(&[], &[ds("org.example.s")]),
    );
    add(
        "valid_required_component_only",
        self_id,
        vec![],
        vec![dc("org.example.c")],
        ok(&[], &[dc("org.example.c")]),
    );
    add(
        "valid_mixed",
        self_id,
        vec![svc("org.example.p1"), svc("org.example.p2")],
        vec![ds("org.example.s"), dc("org.example.c")],
        ok(
            &["org.example.p1", "org.example.p2"],
            &[ds("org.example.s"), dc("org.example.c")],
        ),
    );
    add(
        "valid_provided_sorted",
        self_id,
        vec![
            svc("org.example.z"),
            svc("org.example.a"),
            svc("org.example.m"),
        ],
        vec![],
        ok(&["org.example.a", "org.example.m", "org.example.z"], &[]),
    );
    add(
        "valid_required_service_before_component",
        self_id,
        vec![],
        vec![dc("org.example.aaa"), ds("org.example.zzz")],
        ok(&[], &[ds("org.example.zzz"), dc("org.example.aaa")]),
    );
    add(
        "valid_required_sorted_within_kind",
        self_id,
        vec![],
        vec![
            ds("org.example.z"),
            ds("org.example.a"),
            dc("org.example.y"),
            dc("org.example.b"),
        ],
        ok(
            &[],
            &[
                ds("org.example.a"),
                ds("org.example.z"),
                dc("org.example.b"),
                dc("org.example.y"),
            ],
        ),
    );
    add(
        "valid_same_text_service_and_component",
        self_id,
        vec![svc("org.example.same")],
        vec![dc("org.example.same")],
        ok(&["org.example.same"], &[dc("org.example.same")]),
    );
    add(
        "valid_provided_and_required_same_service",
        self_id,
        vec![svc("org.example.s")],
        vec![ds("org.example.s")],
        ok(&["org.example.s"], &[ds("org.example.s")]),
    );
    add(
        "valid_two_provided_services",
        self_id,
        vec![svc("org.example.a"), svc("org.example.b")],
        vec![],
        ok(&["org.example.a", "org.example.b"], &[]),
    );
    add(
        "valid_two_component_deps",
        self_id,
        vec![],
        vec![dc("org.example.c1"), dc("org.example.c2")],
        ok(&[], &[dc("org.example.c1"), dc("org.example.c2")]),
    );
    add(
        "valid_dependency_on_future_provider_service",
        self_id,
        vec![],
        vec![ds("org.example.future-service")],
        ok(&[], &[ds("org.example.future-service")]),
    );
    add(
        "valid_self_service_dependency_allowed",
        self_id,
        vec![],
        // depending on a *service* whose text equals self component id text is allowed
        vec![ds("org.example.self")],
        ok(&[], &[ds("org.example.self")]),
    );
    // max-size valid lists
    {
        let mut provided = Vec::new();
        for i in 0..16u8 {
            provided.push(svc(&std::format!("org.example.p{i:02}")));
        }
        let mut expected_provided: Vec<&str> = Vec::new();
        // sorted lexicographically: p00..p15 already in order
        for i in 0..16u8 {
            expected_provided.push(match i {
                0 => "org.example.p00",
                1 => "org.example.p01",
                2 => "org.example.p02",
                3 => "org.example.p03",
                4 => "org.example.p04",
                5 => "org.example.p05",
                6 => "org.example.p06",
                7 => "org.example.p07",
                8 => "org.example.p08",
                9 => "org.example.p09",
                10 => "org.example.p10",
                11 => "org.example.p11",
                12 => "org.example.p12",
                13 => "org.example.p13",
                14 => "org.example.p14",
                _ => "org.example.p15",
            });
        }
        add(
            "valid_max_provided",
            self_id,
            provided,
            vec![],
            ok(&expected_provided, &[]),
        );
    }
    {
        let mut required = Vec::new();
        for i in 0..32u8 {
            required.push(dc(&std::format!("org.example.c{i:02}")));
        }
        add(
            "valid_max_required",
            self_id,
            vec![],
            required.clone(),
            Expected::Ok {
                provided: vec![],
                required,
            },
        );
    }

    // ── invalid: self dependency ──
    add(
        "invalid_self_dependency",
        self_id,
        vec![],
        vec![dc(self_id)],
        Expected::Err(ServiceDependencyValidationError::SelfComponentDependency {
            component_id: cmp(self_id),
            index: 0,
        }),
    );
    add(
        "invalid_self_dependency_at_index_2",
        self_id,
        vec![],
        vec![ds("org.example.a"), ds("org.example.b"), dc(self_id)],
        Expected::Err(ServiceDependencyValidationError::SelfComponentDependency {
            component_id: cmp(self_id),
            index: 2,
        }),
    );

    // ── invalid: duplicate provided ──
    add(
        "invalid_duplicate_provided_adjacent",
        self_id,
        vec![svc("org.example.a"), svc("org.example.a")],
        vec![],
        Expected::Err(ServiceDependencyValidationError::DuplicateProvidedService {
            service_id: svc("org.example.a"),
            first_index: 0,
            duplicate_index: 1,
        }),
    );
    add(
        "invalid_duplicate_provided_non_adjacent",
        self_id,
        vec![
            svc("org.example.a"),
            svc("org.example.b"),
            svc("org.example.a"),
        ],
        vec![],
        Expected::Err(ServiceDependencyValidationError::DuplicateProvidedService {
            service_id: svc("org.example.a"),
            first_index: 0,
            duplicate_index: 2,
        }),
    );
    add(
        "invalid_duplicate_provided_first_last",
        self_id,
        vec![
            svc("org.example.x"),
            svc("org.example.y"),
            svc("org.example.z"),
            svc("org.example.x"),
        ],
        vec![],
        Expected::Err(ServiceDependencyValidationError::DuplicateProvidedService {
            service_id: svc("org.example.x"),
            first_index: 0,
            duplicate_index: 3,
        }),
    );

    // ── invalid: duplicate required service ──
    add(
        "invalid_duplicate_required_service",
        self_id,
        vec![],
        vec![ds("org.example.s"), ds("org.example.s")],
        Expected::Err(
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id: ds("org.example.s"),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
    );
    // ── invalid: duplicate required component ──
    add(
        "invalid_duplicate_required_component",
        self_id,
        vec![],
        vec![dc("org.example.c"), dc("org.example.c")],
        Expected::Err(
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id: dc("org.example.c"),
                first_index: 0,
                duplicate_index: 1,
            },
        ),
    );
    add(
        "invalid_duplicate_required_first_last",
        self_id,
        vec![],
        vec![
            dc("org.example.a"),
            dc("org.example.b"),
            dc("org.example.c"),
            dc("org.example.a"),
        ],
        Expected::Err(
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id: dc("org.example.a"),
                first_index: 0,
                duplicate_index: 3,
            },
        ),
    );

    // ── error precedence ──
    add(
        "precedence_self_over_dup_provided",
        self_id,
        vec![svc("org.example.a"), svc("org.example.a")],
        vec![dc(self_id)],
        Expected::Err(ServiceDependencyValidationError::SelfComponentDependency {
            component_id: cmp(self_id),
            index: 0,
        }),
    );
    add(
        "precedence_self_over_dup_required",
        self_id,
        vec![],
        vec![ds("org.example.s"), ds("org.example.s"), dc(self_id)],
        Expected::Err(ServiceDependencyValidationError::SelfComponentDependency {
            component_id: cmp(self_id),
            index: 2,
        }),
    );
    add(
        "precedence_dup_provided_over_dup_required",
        self_id,
        vec![svc("org.example.a"), svc("org.example.a")],
        vec![ds("org.example.s"), ds("org.example.s")],
        Expected::Err(ServiceDependencyValidationError::DuplicateProvidedService {
            service_id: svc("org.example.a"),
            first_index: 0,
            duplicate_index: 1,
        }),
    );
    add(
        "precedence_dup_required_smallest_index",
        self_id,
        vec![],
        vec![
            ds("org.example.a"),
            ds("org.example.b"),
            ds("org.example.a"),
            ds("org.example.b"),
        ],
        Expected::Err(
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id: ds("org.example.a"),
                first_index: 0,
                duplicate_index: 2,
            },
        ),
    );
    add(
        "precedence_dup_provided_smallest_duplicate_index",
        self_id,
        vec![
            svc("org.example.a"),
            svc("org.example.b"),
            svc("org.example.b"),
            svc("org.example.a"),
        ],
        vec![],
        // smallest duplicate_index is 2 (b at 1,2), first_index 1
        Expected::Err(ServiceDependencyValidationError::DuplicateProvidedService {
            service_id: svc("org.example.b"),
            first_index: 1,
            duplicate_index: 2,
        }),
    );

    // ── kind distinction is not a duplicate ──
    add(
        "valid_service_and_component_same_text_required",
        self_id,
        vec![],
        vec![ds("org.example.same"), dc("org.example.same")],
        ok(&[], &[ds("org.example.same"), dc("org.example.same")]),
    );

    // ── reordered equivalents (validated equality across permutations) ──
    add(
        "valid_reordered_provided_a",
        self_id,
        vec![svc("org.example.b"), svc("org.example.a")],
        vec![],
        ok(&["org.example.a", "org.example.b"], &[]),
    );
    add(
        "valid_reordered_provided_b",
        self_id,
        vec![svc("org.example.a"), svc("org.example.b")],
        vec![],
        ok(&["org.example.a", "org.example.b"], &[]),
    );

    // ── multiple valid provided + required ──
    add(
        "valid_many_mixed",
        self_id,
        vec![
            svc("org.example.p2"),
            svc("org.example.p1"),
            svc("org.example.p3"),
        ],
        vec![
            dc("org.example.c2"),
            ds("org.example.s1"),
            dc("org.example.c1"),
            ds("org.example.s2"),
        ],
        ok(
            &["org.example.p1", "org.example.p2", "org.example.p3"],
            &[
                ds("org.example.s1"),
                ds("org.example.s2"),
                dc("org.example.c1"),
                dc("org.example.c2"),
            ],
        ),
    );

    // ── single-element edge getters ──
    add(
        "valid_single_provided_get_bounds",
        self_id,
        vec![svc("org.example.only")],
        vec![],
        ok(&["org.example.only"], &[]),
    );

    // ── component dependency on a different component is fine ──
    add(
        "valid_component_dep_other",
        self_id,
        vec![],
        vec![dc("org.example.other-component")],
        ok(&[], &[dc("org.example.other-component")]),
    );

    // ── duplicate required service vs component distinct kinds not duplicate ──
    add(
        "valid_dup_text_different_kind_required",
        self_id,
        vec![],
        vec![
            ds("org.example.k"),
            dc("org.example.k"),
            ds("org.example.k2"),
        ],
        ok(
            &[],
            &[
                ds("org.example.k"),
                ds("org.example.k2"),
                dc("org.example.k"),
            ],
        ),
    );

    // ── self-dependency precedence even with duplicate provided earlier in list ──
    add(
        "precedence_self_first_even_with_provided_dup",
        self_id,
        vec![svc("org.example.a"), svc("org.example.a")],
        vec![dc(self_id), ds("org.example.s"), ds("org.example.s")],
        Expected::Err(ServiceDependencyValidationError::SelfComponentDependency {
            component_id: cmp(self_id),
            index: 0,
        }),
    );

    // ── additional coverage to exceed 40 vectors ──
    add(
        "valid_three_provided_reverse_sorted",
        self_id,
        vec![
            svc("org.example.c"),
            svc("org.example.b"),
            svc("org.example.a"),
        ],
        vec![],
        ok(&["org.example.a", "org.example.b", "org.example.c"], &[]),
    );
    add(
        "valid_required_all_services_sorted",
        self_id,
        vec![],
        vec![
            ds("org.example.s3"),
            ds("org.example.s1"),
            ds("org.example.s2"),
        ],
        ok(
            &[],
            &[
                ds("org.example.s1"),
                ds("org.example.s2"),
                ds("org.example.s3"),
            ],
        ),
    );
    add(
        "valid_required_all_components_sorted",
        self_id,
        vec![],
        vec![
            dc("org.example.c3"),
            dc("org.example.c1"),
            dc("org.example.c2"),
        ],
        ok(
            &[],
            &[
                dc("org.example.c1"),
                dc("org.example.c2"),
                dc("org.example.c3"),
            ],
        ),
    );
    add(
        "invalid_duplicate_provided_middle",
        self_id,
        vec![
            svc("org.example.a"),
            svc("org.example.b"),
            svc("org.example.b"),
            svc("org.example.c"),
        ],
        vec![],
        Expected::Err(ServiceDependencyValidationError::DuplicateProvidedService {
            service_id: svc("org.example.b"),
            first_index: 1,
            duplicate_index: 2,
        }),
    );
    add(
        "invalid_duplicate_required_middle",
        self_id,
        vec![],
        vec![
            dc("org.example.a"),
            dc("org.example.b"),
            dc("org.example.b"),
            dc("org.example.c"),
        ],
        Expected::Err(
            ServiceDependencyValidationError::DuplicateRequiredDependency {
                dependency_id: dc("org.example.b"),
                first_index: 1,
                duplicate_index: 2,
            },
        ),
    );
    add(
        "valid_provided_and_required_disjoint",
        self_id,
        vec![svc("org.example.provided")],
        vec![ds("org.example.required")],
        ok(&["org.example.provided"], &[ds("org.example.required")]),
    );

    v
}

#[test]
fn validation_matrix() {
    let cases = cases();
    assert!(
        cases.len() >= 40,
        "expected at least 40 named vectors, got {}",
        cases.len()
    );

    for case in cases {
        let result =
            validate_service_dependencies(cmp(case.self_id), decl(&case.provided, &case.required));
        match case.expected {
            Expected::Ok { provided, required } => {
                let v =
                    result.unwrap_or_else(|e| panic!("[{}] expected Ok, got Err {e:?}", case.name));
                assert_eq!(
                    v.provided_len() as usize,
                    provided.len(),
                    "[{}] provided_len",
                    case.name
                );
                assert_eq!(
                    v.required_len() as usize,
                    required.len(),
                    "[{}] required_len",
                    case.name
                );
                for (i, want) in provided.iter().enumerate() {
                    assert_eq!(
                        v.provided_at(i as u8),
                        Some(*want),
                        "[{}] provided_at({i})",
                        case.name
                    );
                }
                for (i, want) in required.iter().enumerate() {
                    assert_eq!(
                        v.required_at(i as u8),
                        Some(*want),
                        "[{}] required_at({i})",
                        case.name
                    );
                }
                // out-of-bounds getters
                assert_eq!(
                    v.provided_at(v.provided_len()),
                    None,
                    "[{}] oob provided",
                    case.name
                );
                assert_eq!(
                    v.required_at(v.required_len()),
                    None,
                    "[{}] oob required",
                    case.name
                );
            }
            Expected::Err(want) => {
                let got = result
                    .err()
                    .unwrap_or_else(|| panic!("[{}] expected Err, got Ok", case.name));
                assert_eq!(got, want, "[{}] error tuple mismatch", case.name);
            }
        }
    }
}
