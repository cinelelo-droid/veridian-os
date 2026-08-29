#![allow(missing_docs)]
mod common;

use common::oracle::{
    assert_matches_oracle, event_for_kind, reference_transition, LifecycleExpectation,
};
use common::{base_revision, revision};
use crate::component_manifest_lifecycle_model::{
    apply_lifecycle_event_v1, LifecycleEventKindV1, LifecycleEventV1, LifecycleSnapshotV1,
    LifecycleStateV1, LifecycleTransitionErrorV1,
};

#[derive(Clone)]
struct TransitionCase {
    name: &'static str,
    current: LifecycleSnapshotV1,
    event: LifecycleEventV1,
    expected: Result<LifecycleExpectation, LifecycleTransitionErrorV1>,
}

fn snapshot(state: LifecycleStateV1) -> LifecycleSnapshotV1 {
    let revision = base_revision();
    let mut current = LifecycleSnapshotV1::absent();
    if state == LifecycleStateV1::Absent {
        return current;
    }
    current = apply_lifecycle_event_v1(
        &current,
        &LifecycleEventV1::Installed {
            revision: revision.clone(),
        },
    )
    .unwrap();
    if state == LifecycleStateV1::Installed {
        return current;
    }
    current = apply_lifecycle_event_v1(&current, &LifecycleEventV1::Prepared).unwrap();
    if state == LifecycleStateV1::Ready {
        return current;
    }
    if state == LifecycleStateV1::Running {
        return apply_lifecycle_event_v1(&current, &LifecycleEventV1::Started).unwrap();
    }
    if state == LifecycleStateV1::Stopped {
        let running = apply_lifecycle_event_v1(&current, &LifecycleEventV1::Started).unwrap();
        return apply_lifecycle_event_v1(&running, &LifecycleEventV1::Stopped).unwrap();
    }
    apply_lifecycle_event_v1(&current, &LifecycleEventV1::FailureObserved).unwrap()
}

fn named_cases() -> Vec<TransitionCase> {
    let states = [
        ("absent", LifecycleStateV1::Absent),
        ("installed", LifecycleStateV1::Installed),
        ("ready", LifecycleStateV1::Ready),
        ("running", LifecycleStateV1::Running),
        ("stopped", LifecycleStateV1::Stopped),
        ("failed", LifecycleStateV1::Failed),
    ];
    let kinds = [
        ("installed", LifecycleEventKindV1::Installed),
        ("prepared", LifecycleEventKindV1::Prepared),
        ("started", LifecycleEventKindV1::Started),
        ("stopped", LifecycleEventKindV1::Stopped),
        ("failure-observed", LifecycleEventKindV1::FailureObserved),
        ("recovered", LifecycleEventKindV1::Recovered),
        ("removed", LifecycleEventKindV1::Removed),
    ];
    let install_revision = revision(common::manifest_with_revision(99));
    let mut cases = Vec::with_capacity(42);
    for (state_name, state) in states {
        for (event_name, kind) in kinds {
            let current = snapshot(state);
            let event = event_for_kind(kind, install_revision.clone());
            let expected = reference_transition(&current, &event);
            let name = Box::leak(format!("{state_name}-{event_name}").into_boxed_str());
            cases.push(TransitionCase {
                name,
                current,
                event,
                expected,
            });
        }
    }
    cases
}

#[test]
fn complete_six_by_seven_matrix_has_named_integral_oracle_expectations() {
    let cases = named_cases();
    assert_eq!(cases.len(), 42);
    let mut accepted = 0;
    let mut rejected = 0;
    let mut mismatches = 0;
    for case in &cases {
        assert_matches_oracle(&case.current, &case.event);
        let actual = apply_lifecycle_event_v1(&case.current, &case.event);
        match (&case.expected, &actual) {
            (Ok(expected), Ok(actual)) => {
                accepted += 1;
                assert_eq!(actual.state(), expected.state, "{}", case.name);
                assert_eq!(
                    actual.revision(),
                    expected.revision.as_ref(),
                    "{}",
                    case.name
                );
                assert_eq!(actual.generation(), expected.generation, "{}", case.name);
            }
            (Err(expected), Err(actual)) => {
                rejected += 1;
                assert_eq!(actual, expected, "{}", case.name);
            }
            _ => mismatches += 1,
        }
    }
    assert_eq!((accepted, rejected, mismatches), (14, 28, 0));
    eprintln!("CM6A_R1_MATRIX named_cases=42 state_event_combinations=42 accepted=14 rejected=28 oracle_mismatches=0 revision_mismatches=0 generation_mismatches=0");
}
