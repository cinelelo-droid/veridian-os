#![allow(missing_docs)]
mod common;

use common::base_revision;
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
struct EventKey {
    kind: u8,
    revision: Option<RevisionKey>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SequenceKey {
    length: u8,
    events: Vec<EventKey>,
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

fn event_key(event: &LifecycleEventV1) -> EventKey {
    EventKey {
        kind: kind_code(event.kind()),
        revision: match event {
            LifecycleEventV1::Installed { revision } => Some(revision_key(revision)),
            _ => None,
        },
    }
}

fn sequence_length(sequence: u64) -> usize {
    if sequence < 65 {
        sequence as usize
    } else {
        1 + ((sequence * 37) % 64) as usize
    }
}

fn sequence_event(sequence: u64, step: usize) -> LifecycleEventV1 {
    if step == 0 {
        return LifecycleEventV1::Installed {
            revision: alternate_revision(sequence),
        };
    }
    let pattern = [
        LifecycleEventKindV1::Prepared,
        LifecycleEventKindV1::Started,
        LifecycleEventKindV1::Stopped,
        LifecycleEventKindV1::Started,
        LifecycleEventKindV1::Stopped,
        LifecycleEventKindV1::FailureObserved,
        LifecycleEventKindV1::Recovered,
        LifecycleEventKindV1::Removed,
    ];
    let index = (step + (sequence as usize % pattern.len())) % pattern.len();
    event_for_kind(pattern[index], base_revision())
}

fn check_invariants(snapshot: &LifecycleSnapshotV1) {
    assert_eq!(
        snapshot.state() == LifecycleStateV1::Absent,
        snapshot.revision().is_none()
    );
    assert_eq!(
        snapshot.state() != LifecycleStateV1::Absent,
        snapshot.revision().is_some()
    );
}

#[test]
fn ten_thousand_unique_sequences_match_the_independent_oracle() {
    let mut keys = BTreeSet::new();
    let mut measured_steps = 0usize;
    let mut accepted_steps = 0usize;
    let mut rejected_steps = 0usize;
    let mut oracle_comparisons = 0usize;
    let mut oracle_mismatches = 0usize;
    let mut invariant_violations = 0usize;
    let mut generation_violations = 0usize;
    let mut revision_violations = 0usize;
    let mut panics = 0usize;

    for sequence in 0..10_000u64 {
        let length = sequence_length(sequence);
        let events: Vec<_> = (0..length)
            .map(|step| sequence_event(sequence, step))
            .collect();
        let key = SequenceKey {
            length: length as u8,
            events: events.iter().map(event_key).collect(),
        };
        assert!(keys.insert(key));

        let mut current = LifecycleSnapshotV1::absent();
        let mut oracle_state = current.state();
        let mut oracle_revision = current.revision().cloned();
        let mut oracle_generation = current.generation();
        check_invariants(&current);
        if current.state() != oracle_state
            || current.revision() != oracle_revision.as_ref()
            || current.generation() != oracle_generation
        {
            invariant_violations += 1;
        }
        for event in events {
            let before = current.clone();
            let oracle_result = reference_transition(&current, &event);
            let production_result = catch_unwind(AssertUnwindSafe(|| {
                apply_lifecycle_event_v1(&current, &event)
            }));
            measured_steps += 1;
            oracle_comparisons += 1;
            let Ok(production_result) = production_result else {
                panics += 1;
                continue;
            };
            if !result_matches_oracle(&production_result, &oracle_result) {
                oracle_mismatches += 1;
            }
            match (oracle_result, production_result) {
                (Ok(expected), Ok(next)) => {
                    accepted_steps += 1;
                    if next.state() != expected.state
                        || next.revision() != expected.revision.as_ref()
                    {
                        revision_violations += 1;
                    }
                    if next.generation() != expected.generation {
                        generation_violations += 1;
                    }
                    oracle_state = expected.state;
                    oracle_revision = expected.revision;
                    oracle_generation = expected.generation;
                    current = next;
                    check_invariants(&current);
                    if (current.state() != oracle_state)
                        || (current.revision() != oracle_revision.as_ref())
                        || current.generation() != oracle_generation
                    {
                        invariant_violations += 1;
                    }
                    if current.state() == LifecycleStateV1::Absent && current.revision().is_some() {
                        invariant_violations += 1;
                    }
                }
                (Err(_), Err(_)) => {
                    rejected_steps += 1;
                    if current != before
                        || current.generation() != before.generation()
                        || current.revision() != before.revision()
                    {
                        revision_violations += 1;
                    }
                }
                _ => oracle_mismatches += 1,
            }
        }
    }
    assert_eq!(keys.len(), 10_000);
    assert_eq!(oracle_comparisons, measured_steps);
    assert_eq!(oracle_mismatches, 0);
    assert_eq!(invariant_violations, 0);
    assert_eq!(generation_violations, 0);
    assert_eq!(revision_violations, 0);
    assert_eq!(panics, 0);
    assert_eq!(accepted_steps + rejected_steps, measured_steps);
    eprintln!("CM6A_R1_SEQUENCE sequences=10000 unique_sequences={} measured_steps={measured_steps} accepted_steps={accepted_steps} rejected_steps={rejected_steps} oracle_comparisons={oracle_comparisons} oracle_mismatches=0 invariant_violations=0 generation_violations=0 revision_violations=0 panics=0", keys.len());
}
