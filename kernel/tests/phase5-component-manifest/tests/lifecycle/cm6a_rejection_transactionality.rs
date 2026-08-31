#![allow(missing_docs)]
mod common;

use common::oracle::{
    alternate_revision, event_for_kind, reference_transition, result_matches_oracle,
};
use crate::component_manifest_lifecycle_model::{
    apply_lifecycle_event_v1, LifecycleEventKindV1, LifecycleEventV1, LifecycleSnapshotV1,
    LifecycleStateV1, LifecycleTransitionErrorV1,
};
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct InvalidKey {
    state: u8,
    generation: u64,
    current_fingerprint: Option<[u8; 32]>,
    event_kind: u8,
    installed_fingerprint: Option<[u8; 32]>,
}

fn state_code(state: LifecycleStateV1) -> u8 {
    match state {
        LifecycleStateV1::Absent => 0,
        LifecycleStateV1::Installed => 1,
        LifecycleStateV1::Ready => 2,
        LifecycleStateV1::Running => 3,
        LifecycleStateV1::Stopped => 4,
        LifecycleStateV1::Failed => 5,
    }
}

fn kind_code(kind: LifecycleEventKindV1) -> u8 {
    match kind {
        LifecycleEventKindV1::Installed => 0,
        LifecycleEventKindV1::Prepared => 1,
        LifecycleEventKindV1::Started => 2,
        LifecycleEventKindV1::Stopped => 3,
        LifecycleEventKindV1::FailureObserved => 4,
        LifecycleEventKindV1::Recovered => 5,
        LifecycleEventKindV1::Removed => 6,
    }
}

fn reachable_snapshot(state: LifecycleStateV1, seed: u64) -> LifecycleSnapshotV1 {
    let mut current = LifecycleSnapshotV1::absent();
    let cycles = if state == LifecycleStateV1::Absent {
        seed
    } else {
        seed % 17
    };
    let cycle_revision = alternate_revision(seed + 200_000);
    for _ in 0..cycles {
        current = apply_lifecycle_event_v1(
            &current,
            &LifecycleEventV1::Installed {
                revision: cycle_revision.clone(),
            },
        )
        .unwrap();
        current = apply_lifecycle_event_v1(&current, &LifecycleEventV1::Prepared).unwrap();
        current = apply_lifecycle_event_v1(&current, &LifecycleEventV1::Started).unwrap();
        current = apply_lifecycle_event_v1(&current, &LifecycleEventV1::Stopped).unwrap();
        current = apply_lifecycle_event_v1(&current, &LifecycleEventV1::Removed).unwrap();
    }
    if state == LifecycleStateV1::Absent {
        return current;
    }
    current = apply_lifecycle_event_v1(
        &current,
        &LifecycleEventV1::Installed {
            revision: alternate_revision(seed + 300_000),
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
    current = apply_lifecycle_event_v1(&current, &LifecycleEventV1::Started).unwrap();
    if state == LifecycleStateV1::Running {
        return current;
    }
    if state == LifecycleStateV1::Stopped {
        return apply_lifecycle_event_v1(&current, &LifecycleEventV1::Stopped).unwrap();
    }
    apply_lifecycle_event_v1(&current, &LifecycleEventV1::FailureObserved).unwrap()
}

fn illegal_kinds(state: LifecycleStateV1) -> &'static [LifecycleEventKindV1] {
    match state {
        LifecycleStateV1::Absent => &[
            LifecycleEventKindV1::Prepared,
            LifecycleEventKindV1::Started,
            LifecycleEventKindV1::Stopped,
            LifecycleEventKindV1::FailureObserved,
            LifecycleEventKindV1::Recovered,
            LifecycleEventKindV1::Removed,
        ],
        LifecycleStateV1::Installed => &[
            LifecycleEventKindV1::Installed,
            LifecycleEventKindV1::Started,
            LifecycleEventKindV1::Stopped,
            LifecycleEventKindV1::Recovered,
        ],
        LifecycleStateV1::Ready => &[
            LifecycleEventKindV1::Installed,
            LifecycleEventKindV1::Prepared,
            LifecycleEventKindV1::Stopped,
            LifecycleEventKindV1::Recovered,
        ],
        LifecycleStateV1::Running => &[
            LifecycleEventKindV1::Installed,
            LifecycleEventKindV1::Prepared,
            LifecycleEventKindV1::Started,
            LifecycleEventKindV1::Recovered,
            LifecycleEventKindV1::Removed,
        ],
        LifecycleStateV1::Stopped => &[
            LifecycleEventKindV1::Installed,
            LifecycleEventKindV1::Prepared,
            LifecycleEventKindV1::Stopped,
            LifecycleEventKindV1::Recovered,
        ],
        LifecycleStateV1::Failed => &[
            LifecycleEventKindV1::Installed,
            LifecycleEventKindV1::Prepared,
            LifecycleEventKindV1::Started,
            LifecycleEventKindV1::Stopped,
            LifecycleEventKindV1::FailureObserved,
        ],
    }
}

#[test]
fn exactly_five_thousand_unique_invalid_reachable_pairs_are_transactional() {
    let states = [
        LifecycleStateV1::Absent,
        LifecycleStateV1::Installed,
        LifecycleStateV1::Ready,
        LifecycleStateV1::Running,
        LifecycleStateV1::Stopped,
        LifecycleStateV1::Failed,
    ];
    let mut keys = BTreeSet::new();
    let mut invalid_transition = 0;
    let mut accepted = 0;
    let mut generation_exhausted = 0;
    let mut mutations = 0;
    let mut oracle_mismatches = 0;
    for n in 0..5_000u64 {
        let state = states[(n % 6) as usize];
        let current = reachable_snapshot(state, n);
        let kinds = illegal_kinds(state);
        let kind = kinds[(n as usize / 6) % kinds.len()];
        let event = event_for_kind(kind, alternate_revision(n + 400_000));
        let key = InvalidKey {
            state: state_code(state),
            generation: current.generation(),
            current_fingerprint: current.revision().map(|r| *r.fingerprint().as_bytes()),
            event_kind: kind_code(event.kind()),
            installed_fingerprint: match &event {
                LifecycleEventV1::Installed { revision } => {
                    Some(*revision.fingerprint().as_bytes())
                }
                _ => None,
            },
        };
        assert!(keys.insert(key));
        let before = current.clone();
        let expected = reference_transition(&current, &event);
        let actual = catch_unwind(AssertUnwindSafe(|| {
            apply_lifecycle_event_v1(&current, &event)
        }))
        .unwrap();
        if !result_matches_oracle(&actual, &expected) {
            oracle_mismatches += 1;
        }
        match actual {
            Err(LifecycleTransitionErrorV1::InvalidTransition { .. }) => invalid_transition += 1,
            Err(LifecycleTransitionErrorV1::GenerationExhausted) => generation_exhausted += 1,
            Ok(_) => accepted += 1,
        }
        if current != before
            || current.generation() != before.generation()
            || current.revision() != before.revision()
        {
            mutations += 1;
        }
    }
    assert_eq!(keys.len(), 5_000);
    assert_eq!(invalid_transition, 5_000);
    assert_eq!(accepted, 0);
    assert_eq!(generation_exhausted, 0);
    assert_eq!(mutations, 0);
    assert_eq!(oracle_mismatches, 0);
    eprintln!("CM6A_R1_REJECTION generated=5000 unique_invalid_pairs=5000 invalid_transition=5000 accepted=0 generation_exhausted=0 mutations=0 oracle_mismatches=0");
}
