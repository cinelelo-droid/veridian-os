#![allow(dead_code)]

use super::base_revision;
use crate::component_manifest_lifecycle_model::{
    apply_lifecycle_event_v1, ComponentRevisionV1, LifecycleEventKindV1, LifecycleEventV1,
    LifecycleSnapshotV1, LifecycleStateV1, LifecycleTransitionErrorV1,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LifecycleExpectation {
    pub state: LifecycleStateV1,
    pub revision: Option<ComponentRevisionV1>,
    pub generation: u64,
}

pub fn reference_transition(
    current: &LifecycleSnapshotV1,
    event: &LifecycleEventV1,
) -> Result<LifecycleExpectation, LifecycleTransitionErrorV1> {
    let next = match (current.state(), event) {
        (LifecycleStateV1::Absent, LifecycleEventV1::Installed { revision }) => {
            Some((LifecycleStateV1::Installed, Some(revision.clone())))
        }
        (LifecycleStateV1::Installed, LifecycleEventV1::Prepared) => {
            Some((LifecycleStateV1::Ready, current.revision().cloned()))
        }
        (LifecycleStateV1::Ready, LifecycleEventV1::Started)
        | (LifecycleStateV1::Stopped, LifecycleEventV1::Started) => {
            Some((LifecycleStateV1::Running, current.revision().cloned()))
        }
        (LifecycleStateV1::Running, LifecycleEventV1::Stopped) => {
            Some((LifecycleStateV1::Stopped, current.revision().cloned()))
        }
        (LifecycleStateV1::Installed, LifecycleEventV1::FailureObserved)
        | (LifecycleStateV1::Ready, LifecycleEventV1::FailureObserved)
        | (LifecycleStateV1::Running, LifecycleEventV1::FailureObserved)
        | (LifecycleStateV1::Stopped, LifecycleEventV1::FailureObserved) => {
            Some((LifecycleStateV1::Failed, current.revision().cloned()))
        }
        (LifecycleStateV1::Failed, LifecycleEventV1::Recovered) => {
            Some((LifecycleStateV1::Installed, current.revision().cloned()))
        }
        (LifecycleStateV1::Installed, LifecycleEventV1::Removed)
        | (LifecycleStateV1::Ready, LifecycleEventV1::Removed)
        | (LifecycleStateV1::Stopped, LifecycleEventV1::Removed)
        | (LifecycleStateV1::Failed, LifecycleEventV1::Removed) => {
            Some((LifecycleStateV1::Absent, None))
        }
        _ => None,
    };
    let Some((state, revision)) = next else {
        return Err(LifecycleTransitionErrorV1::InvalidTransition {
            state: current.state(),
            event: event.kind(),
        });
    };
    let generation = current
        .generation()
        .checked_add(1)
        .ok_or(LifecycleTransitionErrorV1::GenerationExhausted)?;
    Ok(LifecycleExpectation {
        state,
        revision,
        generation,
    })
}

pub fn assert_matches_oracle(current: &LifecycleSnapshotV1, event: &LifecycleEventV1) {
    let expected = reference_transition(current, event);
    let actual = apply_lifecycle_event_v1(current, event);
    assert!(
        result_matches_oracle(&actual, &expected),
        "oracle result mismatch for {:?}: actual={actual:?} expected={expected:?}",
        event.kind()
    );
}

pub fn result_matches_oracle(
    actual: &Result<LifecycleSnapshotV1, LifecycleTransitionErrorV1>,
    expected: &Result<LifecycleExpectation, LifecycleTransitionErrorV1>,
) -> bool {
    match (actual, expected) {
        (Ok(actual), Ok(expected)) => {
            actual.state() == expected.state
                && actual.generation() == expected.generation
                && actual.revision() == expected.revision.as_ref()
                && match (actual.revision(), expected.revision.as_ref()) {
                    (Some(actual), Some(expected)) => {
                        actual.component_id() == expected.component_id()
                            && actual.component_version() == expected.component_version()
                            && actual.fingerprint() == expected.fingerprint()
                    }
                    (None, None) => true,
                    _ => false,
                }
        }
        (Err(actual), Err(expected)) => actual == expected,
        _ => false,
    }
}

pub fn event_for_kind(
    kind: LifecycleEventKindV1,
    revision: ComponentRevisionV1,
) -> LifecycleEventV1 {
    match kind {
        LifecycleEventKindV1::Installed => LifecycleEventV1::Installed { revision },
        LifecycleEventKindV1::Prepared => LifecycleEventV1::Prepared,
        LifecycleEventKindV1::Started => LifecycleEventV1::Started,
        LifecycleEventKindV1::Stopped => LifecycleEventV1::Stopped,
        LifecycleEventKindV1::FailureObserved => LifecycleEventV1::FailureObserved,
        LifecycleEventKindV1::Recovered => LifecycleEventV1::Recovered,
        LifecycleEventKindV1::Removed => LifecycleEventV1::Removed,
    }
}

pub fn alternate_revision(seed: u64) -> ComponentRevisionV1 {
    super::revision(super::manifest_with_revision(seed))
}

pub fn base_event_revision() -> ComponentRevisionV1 {
    base_revision()
}
