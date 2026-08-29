#![allow(missing_docs)]
mod common;

use common::oracle::{
    alternate_revision, event_for_kind, reference_transition, result_matches_oracle,
};
use crate::component_manifest_lifecycle_model::{
    apply_lifecycle_event_v1, ComponentRevisionV1, LifecycleEventKindV1, LifecycleEventV1,
    LifecycleSnapshotV1, LifecycleStateV1,
};
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RevisionKey {
    id: Vec<u8>,
    version: (u32, u32, u32, Vec<u8>),
    fingerprint: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PairKey {
    state: u8,
    generation: u64,
    current_revision: Option<RevisionKey>,
    event_kind: u8,
    installed_revision: Option<RevisionKey>,
}

fn revision_key(revision: &ComponentRevisionV1) -> RevisionKey {
    let version = revision.component_version();
    RevisionKey {
        id: revision.component_id().as_bytes().to_vec(),
        version: (
            version.major(),
            version.minor(),
            version.patch(),
            version.prerelease_bytes().to_vec(),
        ),
        fingerprint: *revision.fingerprint().as_bytes(),
    }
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

fn event_revision(event: &LifecycleEventV1) -> Option<RevisionKey> {
    match event {
        LifecycleEventV1::Installed { revision } => Some(revision_key(revision)),
        _ => None,
    }
}

fn reachable_snapshot(state: LifecycleStateV1, seed: u64) -> LifecycleSnapshotV1 {
    let mut current = LifecycleSnapshotV1::absent();
    let cycles = if state == LifecycleStateV1::Absent {
        seed
    } else {
        seed % 17
    };
    let revision = alternate_revision(seed + 1_000);
    for _ in 0..cycles {
        current = apply_lifecycle_event_v1(
            &current,
            &LifecycleEventV1::Installed {
                revision: revision.clone(),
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
            revision: alternate_revision(seed + 50_000),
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

fn event_for_pair(n: u64) -> LifecycleEventV1 {
    let kind = match n % 7 {
        0 => LifecycleEventKindV1::Installed,
        1 => LifecycleEventKindV1::Prepared,
        2 => LifecycleEventKindV1::Started,
        3 => LifecycleEventKindV1::Stopped,
        4 => LifecycleEventKindV1::FailureObserved,
        5 => LifecycleEventKindV1::Recovered,
        _ => LifecycleEventKindV1::Removed,
    };
    event_for_kind(kind, alternate_revision(n + 100_000))
}

#[test]
fn twenty_five_thousand_unique_reachable_pairs_match_oracle_twice() {
    let states = [
        LifecycleStateV1::Absent,
        LifecycleStateV1::Installed,
        LifecycleStateV1::Ready,
        LifecycleStateV1::Running,
        LifecycleStateV1::Stopped,
        LifecycleStateV1::Failed,
    ];
    let mut keys = BTreeSet::new();
    let mut oracle_mismatches = 0;
    let mut nondeterminism = 0;
    let mut panics = 0;
    for n in 0..25_000u64 {
        let current = reachable_snapshot(states[(n % 6) as usize], n);
        let event = event_for_pair(n);
        let key = PairKey {
            state: state_code(current.state()),
            generation: current.generation(),
            current_revision: current.revision().map(revision_key),
            event_kind: kind_code(event.kind()),
            installed_revision: event_revision(&event),
        };
        assert!(keys.insert(key));
        let expected = reference_transition(&current, &event);
        let first = catch_unwind(AssertUnwindSafe(|| {
            apply_lifecycle_event_v1(&current, &event)
        }));
        let second = catch_unwind(AssertUnwindSafe(|| {
            apply_lifecycle_event_v1(&current, &event)
        }));
        let (Ok(first), Ok(second)) = (first, second) else {
            panics += 1;
            continue;
        };
        if first != second {
            nondeterminism += 1;
        }
        if !result_matches_oracle(&first, &expected) {
            oracle_mismatches += 1;
        }
    }
    assert_eq!(keys.len(), 25_000);
    assert_eq!(oracle_mismatches, 0);
    assert_eq!(nondeterminism, 0);
    assert_eq!(panics, 0);
    eprintln!("CM6A_R1_DETERMINISM pairs=25000 unique_pairs={} oracle_mismatches=0 nondeterminism=0 panics=0", keys.len());
}
