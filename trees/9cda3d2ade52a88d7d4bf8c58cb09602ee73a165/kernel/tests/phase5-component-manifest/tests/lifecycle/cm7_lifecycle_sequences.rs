//! CM-7 lifecycle event-sequence campaign (50,000 sequences, CM-INV-049).
//!
//! Every sequence starts from `LifecycleSnapshotV1::absent()` and applies a
//! deterministic pseudo-random event stream. Each application is checked
//! against an independently restated closed transition table:
//!
//! - legal pairs advance to the exact next state and increment the generation
//!   by exactly one (checked arithmetic, never wrapping);
//! - illegal pairs are rejected with `InvalidTransition` carrying the exact
//!   state and event kind at the point of rejection;
//! - revision binding: only `Installed` from `Absent` binds the event's
//!   revision, `Removed` clears it, and `state == Absent` iff no revision.
//!
//! Generation exhaustion at `u64::MAX` is covered by the in-crate unit tests
//! (the snapshot's generation field is private to the production crate).

mod common;

use common::cm6b_dynamic::dynamic_manifest;
use crate::component_manifest_lifecycle_model::{
    apply_lifecycle_event_v1, component_revision_v1, ComponentRevisionV1, LifecycleEventKindV1,
    LifecycleEventV1, LifecycleSnapshotV1, LifecycleStateV1, LifecycleTransitionErrorV1,
};
use std::panic::AssertUnwindSafe;

/// Local deterministic SplitMix64 (this crate has no test-support dev-dep).
#[derive(Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn gen_range(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        (self.next_u64() as usize) % bound
    }
}

const SEQUENCES: u64 = 50_000;
const SEED: u64 = 0x00C7_11FE_0000_0001;

const KINDS: [LifecycleEventKindV1; 7] = [
    LifecycleEventKindV1::Installed,
    LifecycleEventKindV1::Prepared,
    LifecycleEventKindV1::Started,
    LifecycleEventKindV1::Stopped,
    LifecycleEventKindV1::FailureObserved,
    LifecycleEventKindV1::Recovered,
    LifecycleEventKindV1::Removed,
];

/// Independent restatement of the closed transition table: legal next state.
fn oracle_next(state: LifecycleStateV1, kind: LifecycleEventKindV1) -> Option<LifecycleStateV1> {
    use LifecycleEventKindV1 as K;
    use LifecycleStateV1 as S;
    match (state, kind) {
        (S::Absent, K::Installed) => Some(S::Installed),
        (S::Installed, K::Prepared) => Some(S::Ready),
        (S::Ready, K::Started) | (S::Stopped, K::Started) => Some(S::Running),
        (S::Running, K::Stopped) => Some(S::Stopped),
        (S::Installed | S::Ready | S::Running | S::Stopped, K::FailureObserved) => Some(S::Failed),
        (S::Failed, K::Recovered) => Some(S::Installed),
        (S::Installed | S::Ready | S::Stopped | S::Failed, K::Removed) => Some(S::Absent),
        _ => None,
    }
}

fn event_for(kind: LifecycleEventKindV1, revision: &ComponentRevisionV1) -> LifecycleEventV1 {
    match kind {
        LifecycleEventKindV1::Installed => LifecycleEventV1::Installed {
            revision: revision.clone(),
        },
        LifecycleEventKindV1::Prepared => LifecycleEventV1::Prepared,
        LifecycleEventKindV1::Started => LifecycleEventV1::Started,
        LifecycleEventKindV1::Stopped => LifecycleEventV1::Stopped,
        LifecycleEventKindV1::FailureObserved => LifecycleEventV1::FailureObserved,
        LifecycleEventKindV1::Recovered => LifecycleEventV1::Recovered,
        LifecycleEventKindV1::Removed => LifecycleEventV1::Removed,
    }
}

#[test]
fn cm7_lifecycle_sequences_match_closed_table_50k() {
    let mut rng = SplitMix64::new(SEED);
    let mut sequences = 0u64;
    let mut events = 0u64;
    let mut accepted = 0u64;
    let mut rejected = 0u64;
    let mut generation_checks = 0u64;
    let mut revision_checks = 0u64;
    let mut panicked = 0u64;

    for _ in 0..SEQUENCES {
        let length = (1 + rng.gen_range(24)) as u64;
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let mut snapshot = LifecycleSnapshotV1::absent();
            let mut accepted_events = 0u64;
            let mut local_accepted = 0u64;
            let mut local_rejected = 0u64;
            let mut local_generation = 0u64;
            let mut local_revision = 0u64;
            for _ in 0..length {
                let kind = KINDS[rng.gen_range(KINDS.len())];
                let install_revision =
                    component_revision_v1(&dynamic_manifest(rng.next_u64() % 100_000, true));
                let event = event_for(kind, &install_revision);
                let before_state = snapshot.state();
                let before_generation = snapshot.generation();
                match apply_lifecycle_event_v1(&snapshot, &event) {
                    Ok(next) => {
                        let expected = oracle_next(before_state, kind)
                            .expect("accepted transition missing from oracle");
                        assert_eq!(next.state(), expected, "next state mismatch");
                        assert_eq!(
                            next.generation(),
                            before_generation + 1,
                            "generation must advance by exactly one (checked, non-wrapping)"
                        );
                        // Revision binding rules.
                        match expected {
                            LifecycleStateV1::Absent => assert!(next.revision().is_none()),
                            LifecycleStateV1::Installed
                                if before_state == LifecycleStateV1::Absent =>
                            {
                                assert_eq!(next.revision(), Some(&install_revision));
                            }
                            _ => assert_eq!(next.revision(), snapshot.revision()),
                        }
                        assert_eq!(
                            next.revision().is_none(),
                            next.state() == LifecycleStateV1::Absent,
                            "Absent iff no revision"
                        );
                        snapshot = next;
                        accepted_events += 1;
                        local_accepted += 1;
                        local_generation += 1;
                        local_revision += 1;
                    }
                    Err(error) => {
                        assert!(
                            oracle_next(before_state, kind).is_none(),
                            "oracle-legal transition rejected"
                        );
                        match error {
                            LifecycleTransitionErrorV1::InvalidTransition { state, event } => {
                                assert_eq!(state, before_state);
                                assert_eq!(event, kind);
                            }
                            LifecycleTransitionErrorV1::GenerationExhausted => {
                                panic!("generation exhausted mid-campaign (impossible range)")
                            }
                        }
                        local_rejected += 1;
                    }
                }
                // Generation equals the accepted-event count from absent.
                assert_eq!(snapshot.generation(), accepted_events);
            }
            (
                local_accepted,
                local_rejected,
                local_generation,
                local_revision,
            )
        }));
        match result {
            Ok((a, r, g, rv)) => {
                accepted += a;
                rejected += r;
                generation_checks += g;
                revision_checks += rv;
            }
            Err(_) => panicked += 1,
        }
        sequences += 1;
        events += length;
    }

    assert_eq!(panicked, 0, "lifecycle sequence sequences panicked");
    assert_eq!(sequences, SEQUENCES);
    assert!(accepted > 0);
    assert!(rejected > 0);
    assert_eq!(generation_checks, accepted);
    assert_eq!(revision_checks, accepted);
    println!(
        "CM-7 lifecycle sequences: sequences={sequences} events={events} accepted={accepted} \
         rejected={rejected} generation_checks={generation_checks} revision_checks={revision_checks} panics=0"
    );
}
