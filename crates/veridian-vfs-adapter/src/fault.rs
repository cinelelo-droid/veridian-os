//! Canonical fault-point catalogue — `VFS-FAULT-POINTS.tsv`
//! (`FP-VFS-001..005`, RAC-FLT-01: the exhaustive catalogue; no other
//! fault points exist).
//!
//! Phase 1 materializes the type surface and the frozen point attributes
//! (implementability, rollback obligation, terminal classification, event
//! classification per RAC-FLT-02/03). Injection scheduling and campaign
//! observation are harness/Phase-2 concerns.

/// The five canonical fault points (RAC-FLT-01 exhaustive catalogue).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaultPoint {
    /// FP-VFS-001 — after request construction, before the request reaches
    /// the live entry point (adapter layer; implementable today).
    BeforeRequest,
    /// FP-VFS-002 — after live admission checks genuinely passed, before
    /// the first mutation (REQUIRES-INSTRUMENTATION; MUST NOT simulate a
    /// natural admission failure — C16 invariant, RAC-FLT-03).
    AfterAdmissionBeforeMutation,
    /// FP-VFS-003 — after the first state write, before the commit point
    /// (REQUIRES-INSTRUMENTATION; rollback MANDATORY).
    AfterFirstMutationBeforeCommit,
    /// FP-VFS-004 — after commit, before the response is delivered
    /// (REQUIRES-INSTRUMENTATION for wire opcodes; collapses into
    /// FP-VFS-005 for synchronous administrative calls).
    AfterCommitBeforeResponse,
    /// FP-VFS-005 — after the response, before the post-operation snapshot
    /// (adapter layer; implementable today).
    AfterResponseBeforeSnapshot,
}

/// Implementability status per VFS-FAULT-POINTS `implementable` column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultImplementability {
    /// Adapter-owned point; no live instrumentation needed (FP-VFS-001,
    /// FP-VFS-005).
    AdapterLayer,
    /// No live hook exists today; not testable until the named future
    /// surface exists (FP-VFS-002/003/004).
    RequiresInstrumentation,
}

/// The fault phase taxonomy (mirrors the canonical `FaultPhase` of
/// `veridian-fault-injection`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultPhase {
    BeforeRequest,
    AfterAdmissionBeforeMutation,
    PreCommitRollbackRequired,
    PostCommitStateCommitted,
    AfterResponseBeforeSnapshot,
}

/// Event classification for an injection at a fault point
/// (RAC-FLT-02/03).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultEventClassification {
    /// FP-VFS-001: the adapter aborts the send; the model action is not
    /// applied and the event is recorded before the operation.
    AbortedBeforeSend,
    /// FP-VFS-002: INJECTED-FAULT-NO-MUTATION — never a natural admission
    /// failure; compared as fault-controller metadata (RAC-FLT-03).
    InjectedFaultNoMutation,
    /// FP-VFS-003: rollback is MANDATORY; after successful rollback and
    /// the single retry the normal mapped outcome applies.
    MandatoryRollback,
    /// FP-VFS-004: the committed outcome stands; reconciliation via
    /// snapshot observation (D3-IF-007) and the deterministic request id
    /// (D4-IF-007), never blind replay (RAC-RB-03).
    PostCommitReconciliation,
    /// FP-VFS-005: only the observation step remains; a fault may postpone
    /// the digest, never alter it.
    SnapshotObservationDelay,
}

impl FaultPoint {
    /// The frozen fault point id.
    pub const fn id_str(self) -> &'static str {
        match self {
            Self::BeforeRequest => "FP-VFS-001",
            Self::AfterAdmissionBeforeMutation => "FP-VFS-002",
            Self::AfterFirstMutationBeforeCommit => "FP-VFS-003",
            Self::AfterCommitBeforeResponse => "FP-VFS-004",
            Self::AfterResponseBeforeSnapshot => "FP-VFS-005",
        }
    }

    /// The canonical point name (VFS-FAULT-POINTS `canonical_point`).
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::BeforeRequest => "BEFORE_REQUEST",
            Self::AfterAdmissionBeforeMutation => "AFTER_ADMISSION_BEFORE_MUTATION",
            Self::AfterFirstMutationBeforeCommit => "AFTER_FIRST_MUTATION_BEFORE_COMMIT",
            Self::AfterCommitBeforeResponse => "AFTER_COMMIT_BEFORE_RESPONSE",
            Self::AfterResponseBeforeSnapshot => "AFTER_RESPONSE_BEFORE_SNAPSHOT",
        }
    }

    /// Implementability per the frozen table.
    pub const fn implementable(self) -> FaultImplementability {
        match self {
            Self::BeforeRequest | Self::AfterResponseBeforeSnapshot => {
                FaultImplementability::AdapterLayer
            }
            Self::AfterAdmissionBeforeMutation
            | Self::AfterFirstMutationBeforeCommit
            | Self::AfterCommitBeforeResponse => FaultImplementability::RequiresInstrumentation,
        }
    }

    /// Rollback obligation: MANDATORY only at FP-VFS-003
    /// (ROLLBACK-COMMIT-POINTS / RAC-RB-02 category 2).
    pub const fn rollback_required(self) -> bool {
        matches!(self, Self::AfterFirstMutationBeforeCommit)
    }

    /// Terminal classification per the frozen table.
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::AfterCommitBeforeResponse | Self::AfterResponseBeforeSnapshot
        )
    }

    /// The canonical phase of this point.
    pub const fn phase(self) -> FaultPhase {
        match self {
            Self::BeforeRequest => FaultPhase::BeforeRequest,
            Self::AfterAdmissionBeforeMutation => FaultPhase::AfterAdmissionBeforeMutation,
            Self::AfterFirstMutationBeforeCommit => FaultPhase::PreCommitRollbackRequired,
            Self::AfterCommitBeforeResponse => FaultPhase::PostCommitStateCommitted,
            Self::AfterResponseBeforeSnapshot => FaultPhase::AfterResponseBeforeSnapshot,
        }
    }

    /// Event classification per RAC-FLT-02/03.
    pub const fn event_classification(self) -> FaultEventClassification {
        match self {
            Self::BeforeRequest => FaultEventClassification::AbortedBeforeSend,
            Self::AfterAdmissionBeforeMutation => FaultEventClassification::InjectedFaultNoMutation,
            Self::AfterFirstMutationBeforeCommit => FaultEventClassification::MandatoryRollback,
            Self::AfterCommitBeforeResponse => FaultEventClassification::PostCommitReconciliation,
            Self::AfterResponseBeforeSnapshot => FaultEventClassification::SnapshotObservationDelay,
        }
    }
}

/// An injected-fault record as maintained by the verification harness
/// (SSC-033: harness state, never VFS state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InjectedFaultRecord {
    pub point: FaultPoint,
    /// The occurrence index under `FaultConfig::FailAtOccurrence`
    /// semantics.
    pub occurrence: u64,
    pub phase: FaultPhase,
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_POINTS: [FaultPoint; 5] = [
        FaultPoint::BeforeRequest,
        FaultPoint::AfterAdmissionBeforeMutation,
        FaultPoint::AfterFirstMutationBeforeCommit,
        FaultPoint::AfterCommitBeforeResponse,
        FaultPoint::AfterResponseBeforeSnapshot,
    ];

    #[test]
    fn catalogue_has_exactly_five_points() {
        assert_eq!(ALL_POINTS.len(), 5);
        for (i, point) in ALL_POINTS.iter().enumerate() {
            assert_eq!(
                point.id_str(),
                [
                    "FP-VFS-001",
                    "FP-VFS-002",
                    "FP-VFS-003",
                    "FP-VFS-004",
                    "FP-VFS-005"
                ][i]
            );
        }
    }

    #[test]
    fn implementability_follows_the_frozen_table() {
        use FaultImplementability::*;
        assert_eq!(FaultPoint::BeforeRequest.implementable(), AdapterLayer);
        assert_eq!(
            FaultPoint::AfterAdmissionBeforeMutation.implementable(),
            RequiresInstrumentation
        );
        assert_eq!(
            FaultPoint::AfterFirstMutationBeforeCommit.implementable(),
            RequiresInstrumentation
        );
        assert_eq!(
            FaultPoint::AfterCommitBeforeResponse.implementable(),
            RequiresInstrumentation
        );
        assert_eq!(
            FaultPoint::AfterResponseBeforeSnapshot.implementable(),
            AdapterLayer
        );
    }

    #[test]
    fn rollback_is_mandatory_only_at_fp_vfs_003() {
        for point in ALL_POINTS {
            assert_eq!(
                point.rollback_required(),
                point == FaultPoint::AfterFirstMutationBeforeCommit
            );
        }
    }

    #[test]
    fn fp_vfs_002_is_never_a_natural_admission_failure() {
        // RAC-FLT-03: the classification is INJECTED-FAULT-NO-MUTATION,
        // never a natural rejection.
        assert_eq!(
            FaultPoint::AfterAdmissionBeforeMutation.event_classification(),
            FaultEventClassification::InjectedFaultNoMutation
        );
    }

    #[test]
    fn phases_and_terminal_classes() {
        assert_eq!(
            FaultPoint::AfterFirstMutationBeforeCommit.phase(),
            FaultPhase::PreCommitRollbackRequired
        );
        assert_eq!(
            FaultPoint::AfterCommitBeforeResponse.phase(),
            FaultPhase::PostCommitStateCommitted
        );
        assert!(FaultPoint::AfterCommitBeforeResponse.is_terminal());
        assert!(FaultPoint::AfterResponseBeforeSnapshot.is_terminal());
        assert!(!FaultPoint::BeforeRequest.is_terminal());
    }
}
