// ported: no_std inherited from kernel crate
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(clippy::large_enum_variant)]

//! CM-6A's bounded, declarative revision identity and lifecycle state model,
//! plus CM-6B's borrowed revision-delta and fact projection model.
//!
//! This crate records a revision derived from a canonical manifest and applies
//! a closed, deterministic transition table. It does not grant authority,
//! select providers, load binaries, start processes, or perform I/O.

use crate::component::canonical::{
    fingerprint_v3, CanonicalManifestFingerprintV3, CanonicalManifestV3,
};
use crate::component::types::{ComponentId, ComponentVersion};

/// Identity of one canonical manifest revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentRevisionV1 {
    component_id: ComponentId,
    component_version: ComponentVersion,
    fingerprint: CanonicalManifestFingerprintV3,
}

/// Construct a revision only from canonical V3 content.
pub fn component_revision_v1(manifest: &CanonicalManifestV3) -> ComponentRevisionV1 {
    ComponentRevisionV1 {
        component_id: manifest.component_id(),
        component_version: manifest.component_version(),
        fingerprint: fingerprint_v3(manifest),
    }
}

mod revision_delta;

pub use revision_delta::{
    revision_delta_v1, update_compatibility_facts_v1, CapabilityRequestDeltaV1,
    ComponentVersionRelationV1, ProvidedServiceDeltaV1, RequiredDependencyDeltaV1,
    ResourceLimitRelationV1, RevisionChangeKindV1, RevisionDeltaErrorV1, RevisionDeltaV1,
    UpdateCompatibilityFactsV1,
};

impl ComponentRevisionV1 {
    /// Component identity.
    pub const fn component_id(&self) -> &ComponentId {
        &self.component_id
    }
    /// Component release version.
    pub const fn component_version(&self) -> &ComponentVersion {
        &self.component_version
    }
    /// Canonical manifest fingerprint.
    pub const fn fingerprint(&self) -> &CanonicalManifestFingerprintV3 {
        &self.fingerprint
    }
}

/// Declarative lifecycle state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleStateV1 {
    /// No revision is present.
    Absent,
    /// A revision is present but not prepared.
    Installed,
    /// A revision is prepared.
    Ready,
    /// The declarative model observes running state.
    Running,
    /// The declarative model observes stopped state.
    Stopped,
    /// A failure was observed.
    Failed,
}

/// Diagnostic kind of a lifecycle event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleEventKindV1 {
    /// A revision was installed.
    Installed,
    /// Preparation was observed.
    Prepared,
    /// Start was observed.
    Started,
    /// Stop was observed.
    Stopped,
    /// Failure was observed.
    FailureObserved,
    /// Recovery was observed.
    Recovered,
    /// Removal was observed.
    Removed,
}

/// A lifecycle observation or declaration event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleEventV1 {
    /// Install a revision into an absent snapshot.
    Installed {
        /// Canonical revision being installed.
        revision: ComponentRevisionV1,
    },
    /// Prepare an installed revision.
    Prepared,
    /// Start a ready or stopped revision.
    Started,
    /// Stop a running revision.
    Stopped,
    /// Record an observed failure.
    FailureObserved,
    /// Recover a failed revision.
    Recovered,
    /// Remove a non-running revision.
    Removed,
}

impl LifecycleEventV1 {
    /// Return the event's diagnostic kind.
    pub const fn kind(&self) -> LifecycleEventKindV1 {
        match self {
            Self::Installed { .. } => LifecycleEventKindV1::Installed,
            Self::Prepared => LifecycleEventKindV1::Prepared,
            Self::Started => LifecycleEventKindV1::Started,
            Self::Stopped => LifecycleEventKindV1::Stopped,
            Self::FailureObserved => LifecycleEventKindV1::FailureObserved,
            Self::Recovered => LifecycleEventKindV1::Recovered,
            Self::Removed => LifecycleEventKindV1::Removed,
        }
    }
}

/// Immutable lifecycle snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LifecycleSnapshotV1 {
    state: LifecycleStateV1,
    revision: Option<ComponentRevisionV1>,
    generation: u64,
}

impl LifecycleSnapshotV1 {
    /// Construct the only initial state.
    pub const fn absent() -> Self {
        Self {
            state: LifecycleStateV1::Absent,
            revision: None,
            generation: 0,
        }
    }
    /// Current state.
    pub const fn state(&self) -> LifecycleStateV1 {
        self.state
    }
    /// Current revision, when present.
    pub const fn revision(&self) -> Option<&ComponentRevisionV1> {
        self.revision.as_ref()
    }
    /// Accepted-event generation.
    pub const fn generation(&self) -> u64 {
        self.generation
    }
}

/// Rejection returned when an event cannot advance a snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleTransitionErrorV1 {
    /// The state/event pair is not in the closed transition table.
    InvalidTransition {
        /// State at the point of rejection.
        state: LifecycleStateV1,
        /// Event kind at the point of rejection.
        event: LifecycleEventKindV1,
    },
    /// The transition is legal but the generation cannot advance.
    GenerationExhausted,
}

fn legal_next(
    state: LifecycleStateV1,
    event: &LifecycleEventV1,
) -> Option<(LifecycleStateV1, Option<&ComponentRevisionV1>)> {
    match (state, event) {
        (LifecycleStateV1::Absent, LifecycleEventV1::Installed { revision }) => {
            Some((LifecycleStateV1::Installed, Some(revision)))
        }
        (LifecycleStateV1::Installed, LifecycleEventV1::Prepared) => {
            Some((LifecycleStateV1::Ready, None))
        }
        (LifecycleStateV1::Ready, LifecycleEventV1::Started)
        | (LifecycleStateV1::Stopped, LifecycleEventV1::Started) => {
            Some((LifecycleStateV1::Running, None))
        }
        (LifecycleStateV1::Running, LifecycleEventV1::Stopped) => {
            Some((LifecycleStateV1::Stopped, None))
        }
        (LifecycleStateV1::Installed, LifecycleEventV1::FailureObserved)
        | (LifecycleStateV1::Ready, LifecycleEventV1::FailureObserved)
        | (LifecycleStateV1::Running, LifecycleEventV1::FailureObserved)
        | (LifecycleStateV1::Stopped, LifecycleEventV1::FailureObserved) => {
            Some((LifecycleStateV1::Failed, None))
        }
        (LifecycleStateV1::Failed, LifecycleEventV1::Recovered) => {
            Some((LifecycleStateV1::Installed, None))
        }
        (LifecycleStateV1::Installed, LifecycleEventV1::Removed)
        | (LifecycleStateV1::Ready, LifecycleEventV1::Removed)
        | (LifecycleStateV1::Stopped, LifecycleEventV1::Removed)
        | (LifecycleStateV1::Failed, LifecycleEventV1::Removed) => {
            Some((LifecycleStateV1::Absent, None))
        }
        _ => None,
    }
}

/// Apply one event without mutation, allocation, I/O, or policy evaluation.
pub fn apply_lifecycle_event_v1(
    current: &LifecycleSnapshotV1,
    event: &LifecycleEventV1,
) -> Result<LifecycleSnapshotV1, LifecycleTransitionErrorV1> {
    let (state, event_revision) =
        legal_next(current.state, event).ok_or(LifecycleTransitionErrorV1::InvalidTransition {
            state: current.state,
            event: event.kind(),
        })?;
    let generation = current
        .generation
        .checked_add(1)
        .ok_or(LifecycleTransitionErrorV1::GenerationExhausted)?;
    let revision = match state {
        LifecycleStateV1::Absent => None,
        LifecycleStateV1::Installed if current.state == LifecycleStateV1::Absent => {
            event_revision.cloned()
        }
        _ => current.revision.clone(),
    };
    Ok(LifecycleSnapshotV1 {
        state,
        revision,
        generation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn revision() -> ComponentRevisionV1 {
        ComponentRevisionV1 {
            component_id: ComponentId::new("org.example.cm6a").unwrap(),
            component_version: ComponentVersion::new(1, 0, 0).unwrap(),
            fingerprint: CanonicalManifestFingerprintV3::from_bytes([0; 32]),
        }
    }

    #[test]
    fn overflow_is_checked_for_all_fourteen_legal_and_twenty_eight_illegal_pairs() {
        let states = [
            LifecycleStateV1::Absent,
            LifecycleStateV1::Installed,
            LifecycleStateV1::Ready,
            LifecycleStateV1::Running,
            LifecycleStateV1::Stopped,
            LifecycleStateV1::Failed,
        ];
        let kinds = [
            LifecycleEventKindV1::Installed,
            LifecycleEventKindV1::Prepared,
            LifecycleEventKindV1::Started,
            LifecycleEventKindV1::Stopped,
            LifecycleEventKindV1::FailureObserved,
            LifecycleEventKindV1::Recovered,
            LifecycleEventKindV1::Removed,
        ];
        let mut legal = 0;
        let mut illegal = 0;
        for state in states {
            for kind in kinds {
                let current = LifecycleSnapshotV1 {
                    state,
                    revision: if state == LifecycleStateV1::Absent {
                        None
                    } else {
                        Some(revision())
                    },
                    generation: u64::MAX,
                };
                let event = match kind {
                    LifecycleEventKindV1::Installed => LifecycleEventV1::Installed {
                        revision: revision(),
                    },
                    LifecycleEventKindV1::Prepared => LifecycleEventV1::Prepared,
                    LifecycleEventKindV1::Started => LifecycleEventV1::Started,
                    LifecycleEventKindV1::Stopped => LifecycleEventV1::Stopped,
                    LifecycleEventKindV1::FailureObserved => LifecycleEventV1::FailureObserved,
                    LifecycleEventKindV1::Recovered => LifecycleEventV1::Recovered,
                    LifecycleEventKindV1::Removed => LifecycleEventV1::Removed,
                };
                let result = apply_lifecycle_event_v1(&current, &event);
                let legal_pair = matches!(
                    (state, kind),
                    (LifecycleStateV1::Absent, LifecycleEventKindV1::Installed)
                        | (LifecycleStateV1::Installed, LifecycleEventKindV1::Prepared)
                        | (
                            LifecycleStateV1::Ready | LifecycleStateV1::Stopped,
                            LifecycleEventKindV1::Started
                        )
                        | (LifecycleStateV1::Running, LifecycleEventKindV1::Stopped)
                        | (
                            LifecycleStateV1::Installed
                                | LifecycleStateV1::Ready
                                | LifecycleStateV1::Running
                                | LifecycleStateV1::Stopped,
                            LifecycleEventKindV1::FailureObserved
                        )
                        | (LifecycleStateV1::Failed, LifecycleEventKindV1::Recovered)
                        | (
                            LifecycleStateV1::Installed
                                | LifecycleStateV1::Ready
                                | LifecycleStateV1::Stopped
                                | LifecycleStateV1::Failed,
                            LifecycleEventKindV1::Removed
                        )
                );
                if legal_pair {
                    legal += 1;
                    assert_eq!(result, Err(LifecycleTransitionErrorV1::GenerationExhausted));
                } else {
                    illegal += 1;
                    assert_eq!(
                        result,
                        Err(LifecycleTransitionErrorV1::InvalidTransition { state, event: kind })
                    );
                }
            }
        }
        assert_eq!((legal, illegal), (14, 28));
    }

    #[test]
    fn legal_event_reaches_max_without_wrapping() {
        let current = LifecycleSnapshotV1 {
            state: LifecycleStateV1::Absent,
            revision: None,
            generation: u64::MAX - 1,
        };
        let next = apply_lifecycle_event_v1(
            &current,
            &LifecycleEventV1::Installed {
                revision: revision(),
            },
        )
        .unwrap();
        assert_eq!(next.generation(), u64::MAX);
    }
}
