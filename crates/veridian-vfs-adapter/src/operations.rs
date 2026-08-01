//! Model operation and outcome vocabulary mandated by the D2 contract
//! (`REAL-VFS-ADAPTER-CONTRACT.tsv`, rules `RAC-*`).
//!
//! Phase 1 materializes the type surface only:
//!
//! - [`VfsModelOperation`] — the twelve model operations (RAC-OP-01..12);
//! - [`VfsModelOutcome`] — the twelve model outcome variants
//!   (RAC-OUT-01/02); `Unsupported` is contracted as never produced
//!   (test UUS-2);
//! - [`classify_live_error`] — the exhaustive classification of all 40 live
//!   `VfsError` variants into the five RAC-OUT-01 classes, mirroring the
//!   frozen `OUTCOME-ERROR-MAPPING.tsv` exactly once per variant, with no
//!   catch-all;
//! - [`commit_classification`] — the C1/C2/C3 commit-point classification of
//!   every operation per `ROLLBACK-COMMIT-POINTS.tsv` (RAC-RB-01).

use veridian_vfs_proto::error::VfsError;
use veridian_vfs_proto::security::VfsRights;

use crate::identity::{
    MappedDeliveryId, ModelContextLabel, ModelHandleKey, ModelObjectId, ModelProcessId,
};

/// The twelve model operations mapped by the adapter (RAC-OP-01..12).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VfsModelOperation {
    /// RAC-OP-01 — administrative, idempotent rebind, Success only.
    SetupProcess { pid: ModelProcessId },
    /// RAC-OP-02 — always `Ok(CleanupReport)`; no-op Success for unknown
    /// pids.
    CleanupProcess { pid: ModelProcessId },
    /// RAC-OP-03 — records the live-allocated id under the model label.
    SetupSecurityContext { label: ModelContextLabel },
    /// RAC-OP-04 — `Busy` is a model outcome here.
    RemoveSecurityContext { label: ModelContextLabel },
    /// RAC-OP-05 — frozen as a future production-compiled fixture
    /// transaction (BLOCKED-ON-LIVE-SURFACE).
    InsertHandle {
        pid: ModelProcessId,
        object: ModelObjectId,
        rights: VfsRights,
    },
    /// RAC-OP-06 — delivery_mode = Copy.
    OfferCopy {
        source_pid: ModelProcessId,
        target_pid: ModelProcessId,
        source_handle: ModelHandleKey,
        rights: VfsRights,
    },
    /// RAC-OP-07 — delivery_mode = Move, includes the AlreadyExists
    /// conflicting-move outcome.
    OfferMove {
        source_pid: ModelProcessId,
        target_pid: ModelProcessId,
        source_handle: ModelHandleKey,
        rights: VfsRights,
    },
    /// RAC-OP-08 — terminal Claimed replays are idempotent for the correct
    /// target.
    ClaimDelivery {
        target_pid: ModelProcessId,
        delivery: MappedDeliveryId,
    },
    /// RAC-OP-09 — separate Copy/Move transaction rows.
    CancelDelivery {
        source_pid: ModelProcessId,
        delivery: MappedDeliveryId,
    },
    /// RAC-OP-10 — composed precheck/write operation.
    BindProcessContext {
        pid: ModelProcessId,
        label: ModelContextLabel,
    },
    /// RAC-OP-11 — context-scoped credentials; aliased pids observe the
    /// update.
    SetProcessCreds {
        pid: ModelProcessId,
        rights: VfsRights,
    },
    /// RAC-OP-12 — epoch equality asserted through D4-IF-003.
    RevokeContextEpoch { label: ModelContextLabel },
}

impl VfsModelOperation {
    /// The RAC operation rule id governing this operation.
    pub const fn rac_rule_id(&self) -> &'static str {
        match self {
            Self::SetupProcess { .. } => "RAC-OP-01",
            Self::CleanupProcess { .. } => "RAC-OP-02",
            Self::SetupSecurityContext { .. } => "RAC-OP-03",
            Self::RemoveSecurityContext { .. } => "RAC-OP-04",
            Self::InsertHandle { .. } => "RAC-OP-05",
            Self::OfferCopy { .. } => "RAC-OP-06",
            Self::OfferMove { .. } => "RAC-OP-07",
            Self::ClaimDelivery { .. } => "RAC-OP-08",
            Self::CancelDelivery { .. } => "RAC-OP-09",
            Self::BindProcessContext { .. } => "RAC-OP-10",
            Self::SetProcessCreds { .. } => "RAC-OP-11",
            Self::RevokeContextEpoch { .. } => "RAC-OP-12",
        }
    }
}

/// The twelve model outcome variants (RAC-OUT-01/02, frozen
/// OUTCOME-ERROR-MAPPING `model_outcome` column).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VfsModelOutcome {
    /// Administrative `Ok(())` / `Ok(CleanupReport)` / `Ok(SecurityEpoch)`
    /// and header-only ok replies.
    Success,
    /// `OfferHandleResponse{delivery_id}` for OfferCopy/OfferMove; the
    /// delivery id is mapped through D4-IF-005.
    DeliveryCreated(MappedDeliveryId),
    /// `ClaimHandleResponse` for ClaimDelivery, including idempotent
    /// terminal replay.
    HandleClaimed(ModelHandleKey),
    NotFound,
    PermissionDenied,
    AlreadyExists,
    BadHandle,
    TooManyOpenFilesGlobal,
    /// A model outcome only at RemoveSecurityContext; a CONTRACT-VIOLATION
    /// at delivery two-phase collisions (RAC-OUT-05).
    Busy,
    Revoked,
    InternalError,
    /// Contracted as never produced by the reference model
    /// (RAC-OUT-02, test UUS-2).
    Unsupported,
}

impl VfsModelOutcome {
    /// Success-form outcomes (used by the Generic Foundation
    /// `SystemUnderTest::is_success` bridge).
    pub const fn is_success_form(&self) -> bool {
        matches!(
            self,
            Self::Success | Self::DeliveryCreated(_) | Self::HandleClaimed(_)
        )
    }

    /// Witness for the RAC-OUT-02 obligation: `Unsupported` is asserted
    /// never to appear in differential comparison (test UUS-2).
    pub const fn is_contractually_never_produced(&self) -> bool {
        matches!(self, Self::Unsupported)
    }
}

/// The five RAC-OUT-01 classification classes for live results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveResultClassification {
    /// Maps to a model outcome and is compared semantically.
    ModelOutcome,
    /// Adapter defect or frozen-contract violation: the run fails, never
    /// compared as a semantic result.
    ContractViolation,
    /// Transport-level nondeterminism: excluded from semantic comparison
    /// and asserted never to occur under the in-process transport
    /// (RAC-OUT-03).
    IgnoredNondeterministicTransport,
    /// Cannot appear under the mapped opcode set; asserted never to occur.
    Unreachable,
    /// Infrastructure failure: the run aborts, never compared.
    FatalInfrastructure,
}

/// Classifies a live `VfsError` variant exactly per the frozen
/// `OUTCOME-ERROR-MAPPING.tsv` (RAC-OUT-01: 40 unique rows, each variant
/// classified exactly once, no catch-all).
///
/// The match is exhaustive over the live error domain, so any future change
/// to the canonical `VfsError` enum is a compile-time breach of this
/// classification obligation (VAL-INV-009).
pub const fn classify_live_error(err: &VfsError) -> LiveResultClassification {
    use LiveResultClassification::*;
    match err {
        // -- MODEL-OUTCOME rows ------------------------------------------
        VfsError::NotFound => ModelOutcome,
        VfsError::PermissionDenied => ModelOutcome,
        VfsError::AlreadyExists => ModelOutcome,
        VfsError::BadHandle => ModelOutcome,
        VfsError::TooManyOpenFilesGlobal => ModelOutcome,
        VfsError::Busy => ModelOutcome,
        VfsError::Revoked => ModelOutcome,
        VfsError::InternalError => ModelOutcome,
        // -- IGNORED-NONDETERMINISTIC-TRANSPORT rows (RAC-OUT-03) --------
        VfsError::BrokenPipe => IgnoredNondeterministicTransport,
        VfsError::Interrupted => IgnoredNondeterministicTransport,
        VfsError::WouldBlock => IgnoredNondeterministicTransport,
        // -- UNREACHABLE rows (file opcodes forbidden / fixture-only) ----
        VfsError::NotDirectory => Unreachable,
        VfsError::IsDirectory => Unreachable,
        VfsError::IoError => Unreachable,
        VfsError::FileTooLarge => Unreachable,
        VfsError::NoSpace => Unreachable,
        VfsError::ReadOnly => Unreachable,
        VfsError::InvalidPath => Unreachable,
        VfsError::InvalidBuffer => Unreachable,
        VfsError::CrossDevice => Unreachable,
        VfsError::DirectoryNotEmpty => Unreachable,
        VfsError::TooManyMounts => Unreachable,
        VfsError::MountNotFound => Unreachable,
        VfsError::InvalidMount => Unreachable,
        VfsError::TooManyDrivers => Unreachable,
        VfsError::DriverNotFound => Unreachable,
        VfsError::ProcessNotBound => Unreachable,
        // -- CONTRACT-VIOLATION rows (adapter defect) --------------------
        VfsError::InvalidInput => ContractViolation,
        VfsError::Unsupported => ContractViolation,
        VfsError::InvalidFd => ContractViolation,
        VfsError::TooManyOpenFiles => ContractViolation,
        VfsError::InvalidOpcode => ContractViolation,
        VfsError::InvalidMessageSize => ContractViolation,
        VfsError::InvalidAbiVersion => ContractViolation,
        VfsError::InvalidReservedField => ContractViolation,
        VfsError::InvalidFlags => ContractViolation,
        VfsError::NamespaceNotFound => ContractViolation,
        VfsError::InvalidNamespace => ContractViolation,
        // -- FATAL-INFRASTRUCTURE rows ------------------------------------
        VfsError::InvalidResultCode => FatalInfrastructure,
        VfsError::TooManyNamespaces => FatalInfrastructure,
    }
}

/// Commit-point classification per `ROLLBACK-COMMIT-POINTS.tsv`
/// (RAC-RB-01 / RAC-TX-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitPointClass {
    /// Single-mutation atomic (rollback scope: the single cell; some rows
    /// carry rollback REQUIRES-INSTRUMENTATION).
    C1SingleMutationAtomic,
    /// Multi-mutation commit-at-return (CleanupProcess: the failure-barrier
    /// partial window is covered by report comparison, RAC-CLN-01).
    C2MultiMutationCommitAtReturn,
    /// Paired/multi-resource mutation with pre-commit rollback
    /// (REQUIRES-INSTRUMENTATION where no live primitive exists).
    C3PairedMutationWithRollback,
}

/// The commit-point class of a model operation per ROLLBACK-COMMIT-POINTS.
pub const fn commit_classification(op: &VfsModelOperation) -> CommitPointClass {
    use CommitPointClass::*;
    match op {
        VfsModelOperation::SetupProcess { .. } => C1SingleMutationAtomic,
        VfsModelOperation::CleanupProcess { .. } => C2MultiMutationCommitAtReturn,
        VfsModelOperation::SetupSecurityContext { .. } => C3PairedMutationWithRollback,
        VfsModelOperation::RemoveSecurityContext { .. } => C1SingleMutationAtomic,
        VfsModelOperation::InsertHandle { .. } => C3PairedMutationWithRollback,
        VfsModelOperation::OfferCopy { .. } => C3PairedMutationWithRollback,
        VfsModelOperation::OfferMove { .. } => C3PairedMutationWithRollback,
        VfsModelOperation::ClaimDelivery { .. } => C3PairedMutationWithRollback,
        VfsModelOperation::CancelDelivery { .. } => C3PairedMutationWithRollback,
        VfsModelOperation::BindProcessContext { .. } => C3PairedMutationWithRollback,
        VfsModelOperation::SetProcessCreds { .. } => C1SingleMutationAtomic,
        VfsModelOperation::RevokeContextEpoch { .. } => C1SingleMutationAtomic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    /// All 40 live error variants, exactly once — the RAC-OUT-01 domain.
    fn all_live_errors() -> Vec<VfsError> {
        alloc::vec![
            VfsError::NotFound,
            VfsError::PermissionDenied,
            VfsError::AlreadyExists,
            VfsError::NotDirectory,
            VfsError::IsDirectory,
            VfsError::InvalidInput,
            VfsError::IoError,
            VfsError::Unsupported,
            VfsError::FileTooLarge,
            VfsError::NoSpace,
            VfsError::ReadOnly,
            VfsError::BrokenPipe,
            VfsError::Interrupted,
            VfsError::WouldBlock,
            VfsError::InvalidFd,
            VfsError::TooManyOpenFiles,
            VfsError::BadHandle,
            VfsError::InvalidPath,
            VfsError::InvalidBuffer,
            VfsError::InvalidOpcode,
            VfsError::InvalidMessageSize,
            VfsError::InvalidAbiVersion,
            VfsError::InvalidResultCode,
            VfsError::InvalidReservedField,
            VfsError::InvalidFlags,
            VfsError::TooManyMounts,
            VfsError::MountNotFound,
            VfsError::InvalidMount,
            VfsError::TooManyNamespaces,
            VfsError::NamespaceNotFound,
            VfsError::InvalidNamespace,
            VfsError::TooManyDrivers,
            VfsError::DriverNotFound,
            VfsError::TooManyOpenFilesGlobal,
            VfsError::ProcessNotBound,
            VfsError::CrossDevice,
            VfsError::DirectoryNotEmpty,
            VfsError::Busy,
            VfsError::Revoked,
            VfsError::InternalError,
        ]
    }

    #[test]
    fn classification_covers_40_variants_exactly_once() {
        let errors = all_live_errors();
        assert_eq!(errors.len(), crate::LIVE_ERROR_VARIANT_COUNT);
        use LiveResultClassification::*;
        let counts = errors.iter().fold([0usize; 5], |mut acc, err| {
            match classify_live_error(err) {
                ModelOutcome => acc[0] += 1,
                ContractViolation => acc[1] += 1,
                IgnoredNondeterministicTransport => acc[2] += 1,
                Unreachable => acc[3] += 1,
                FatalInfrastructure => acc[4] += 1,
            }
            acc
        });
        // Frozen OUTCOME-ERROR-MAPPING distribution:
        // 8 MODEL-OUTCOME, 11 CONTRACT-VIOLATION, 3 transport, 16
        // UNREACHABLE, 2 FATAL-INFRASTRUCTURE.
        assert_eq!(counts, [8, 11, 3, 16, 2]);
    }

    #[test]
    fn model_outcome_rows_match_the_frozen_mapping() {
        use LiveResultClassification::ModelOutcome;
        for err in [
            VfsError::NotFound,
            VfsError::PermissionDenied,
            VfsError::AlreadyExists,
            VfsError::BadHandle,
            VfsError::TooManyOpenFilesGlobal,
            VfsError::Busy,
            VfsError::Revoked,
            VfsError::InternalError,
        ] {
            assert_eq!(classify_live_error(&err), ModelOutcome);
        }
    }

    #[test]
    fn commit_classes_follow_rollback_commit_points() {
        use CommitPointClass::*;
        let rights = VfsRights::READ_DATA;
        let cases = [
            (
                VfsModelOperation::SetupProcess {
                    pid: ModelProcessId::new(1),
                },
                C1SingleMutationAtomic,
            ),
            (
                VfsModelOperation::CleanupProcess {
                    pid: ModelProcessId::new(1),
                },
                C2MultiMutationCommitAtReturn,
            ),
            (
                VfsModelOperation::SetupSecurityContext {
                    label: ModelContextLabel::new(1),
                },
                C3PairedMutationWithRollback,
            ),
            (
                VfsModelOperation::RemoveSecurityContext {
                    label: ModelContextLabel::new(1),
                },
                C1SingleMutationAtomic,
            ),
            (
                VfsModelOperation::InsertHandle {
                    pid: ModelProcessId::new(1),
                    object: ModelObjectId::new(1),
                    rights,
                },
                C3PairedMutationWithRollback,
            ),
            (
                VfsModelOperation::OfferCopy {
                    source_pid: ModelProcessId::new(1),
                    target_pid: ModelProcessId::new(2),
                    source_handle: ModelHandleKey::new(1),
                    rights,
                },
                C3PairedMutationWithRollback,
            ),
            (
                VfsModelOperation::OfferMove {
                    source_pid: ModelProcessId::new(1),
                    target_pid: ModelProcessId::new(2),
                    source_handle: ModelHandleKey::new(1),
                    rights,
                },
                C3PairedMutationWithRollback,
            ),
            (
                VfsModelOperation::ClaimDelivery {
                    target_pid: ModelProcessId::new(2),
                    delivery: MappedDeliveryId::new(1),
                },
                C3PairedMutationWithRollback,
            ),
            (
                VfsModelOperation::CancelDelivery {
                    source_pid: ModelProcessId::new(1),
                    delivery: MappedDeliveryId::new(1),
                },
                C3PairedMutationWithRollback,
            ),
            (
                VfsModelOperation::BindProcessContext {
                    pid: ModelProcessId::new(1),
                    label: ModelContextLabel::new(1),
                },
                C3PairedMutationWithRollback,
            ),
            (
                VfsModelOperation::SetProcessCreds {
                    pid: ModelProcessId::new(1),
                    rights,
                },
                C1SingleMutationAtomic,
            ),
            (
                VfsModelOperation::RevokeContextEpoch {
                    label: ModelContextLabel::new(1),
                },
                C1SingleMutationAtomic,
            ),
        ];
        for (op, expected) in cases {
            assert_eq!(commit_classification(&op), expected, "op={op:?}");
        }
    }

    #[test]
    fn unsupported_is_contractually_never_produced() {
        assert!(VfsModelOutcome::Unsupported.is_contractually_never_produced());
        assert!(!VfsModelOutcome::NotFound.is_contractually_never_produced());
        assert!(VfsModelOutcome::Success.is_success_form());
        assert!(VfsModelOutcome::DeliveryCreated(MappedDeliveryId::new(1)).is_success_form());
        assert!(VfsModelOutcome::HandleClaimed(ModelHandleKey::new(1)).is_success_form());
        assert!(!VfsModelOutcome::Revoked.is_success_form());
    }

    #[test]
    fn every_operation_cites_a_rac_rule() {
        let op = VfsModelOperation::SetupProcess {
            pid: ModelProcessId::new(1),
        };
        assert_eq!(op.rac_rule_id(), "RAC-OP-01");
    }
}
