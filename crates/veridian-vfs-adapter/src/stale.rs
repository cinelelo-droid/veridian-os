//! Complete stale-handle translation catalogue — `D4-STALE-HANDLE-MAP.tsv`
//! rows `D4-SHM-001..022`, one method per row.
//!
//! The catalogue is the authoritative translation of stale, retired and
//! defect conditions into live `VfsError` outcomes (with exact frozen
//! discriminants), CONTRACT-VIOLATION or FATAL-INFRASTRUCTURE, per the
//! `result_kind` / `vfs_error_code` / `error_discriminant` /
//! `model_outcome` columns of the frozen table. D4-SHM-004/005 discharge
//! the D4-IF-003 stale-error catalogue mandate (V3C D4-IF-003 named
//! requirement): Revoked at claim scope, PermissionDenied at
//! credential-evaluation scopes.

use crate::error::{
    ContractViolation, ContractViolationKind, FatalInfrastructure, FatalInfrastructureKind,
};
use crate::identity::StaleScope;
use crate::operations::VfsModelOutcome;

/// Frozen stale-map row identifiers (`D4-SHM-001..022`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StaleMapId {
    Shm001,
    Shm002,
    Shm003,
    Shm004,
    Shm005,
    Shm006,
    Shm007,
    Shm008,
    Shm009,
    Shm010,
    Shm011,
    Shm012,
    Shm013,
    Shm014,
    Shm015,
    Shm016,
    Shm017,
    Shm018,
    Shm019,
    Shm020,
    Shm021,
    Shm022,
}

impl StaleMapId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Shm001 => "D4-SHM-001",
            Self::Shm002 => "D4-SHM-002",
            Self::Shm003 => "D4-SHM-003",
            Self::Shm004 => "D4-SHM-004",
            Self::Shm005 => "D4-SHM-005",
            Self::Shm006 => "D4-SHM-006",
            Self::Shm007 => "D4-SHM-007",
            Self::Shm008 => "D4-SHM-008",
            Self::Shm009 => "D4-SHM-009",
            Self::Shm010 => "D4-SHM-010",
            Self::Shm011 => "D4-SHM-011",
            Self::Shm012 => "D4-SHM-012",
            Self::Shm013 => "D4-SHM-013",
            Self::Shm014 => "D4-SHM-014",
            Self::Shm015 => "D4-SHM-015",
            Self::Shm016 => "D4-SHM-016",
            Self::Shm017 => "D4-SHM-017",
            Self::Shm018 => "D4-SHM-018",
            Self::Shm019 => "D4-SHM-019",
            Self::Shm020 => "D4-SHM-020",
            Self::Shm021 => "D4-SHM-021",
            Self::Shm022 => "D4-SHM-022",
        }
    }

    /// The number of rows in the frozen stale-map catalogue.
    pub const COUNT: usize = 22;
}

/// The `result_kind` column of D4-STALE-HANDLE-MAP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaleResultKind {
    /// Translates to a live `VfsError` outcome with a model mapping.
    VfsError,
    /// Adapter defect: the run fails as CONTRACT-VIOLATION.
    ContractViolation,
    /// Infrastructure failure: the run aborts.
    FatalInfrastructure,
}

/// A translation from the frozen stale-handle catalogue.
///
/// Variants carrying a [`StaleMapId`] are the `vfs-error` rows; the
/// discriminants are the frozen `error_discriminant` values of the live
/// `VfsError` domain (re-derived by the V3E verifier at the pinned
/// commit). `MountNotFound` (-31) and `DriverNotFound` (-37) carry no
/// model outcome under the frozen mapping (fixture defects).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaleTranslation {
    /// Discriminant -1.
    NotFound(StaleMapId),
    /// Discriminant -2.
    PermissionDenied(StaleMapId),
    /// Discriminant -3.
    AlreadyExists(StaleMapId),
    /// Discriminant -17.
    BadHandle(StaleMapId),
    /// Discriminant -43.
    Revoked(StaleMapId),
    /// Discriminant -31; no model outcome (fixture defect).
    MountNotFound(StaleMapId),
    /// Discriminant -37; no model outcome (fixture defect).
    DriverNotFound(StaleMapId),
    /// Discriminant -99.
    InternalError(StaleMapId),
    ContractViolation(ContractViolationKind),
    FatalInfrastructure(FatalInfrastructureKind),
}

impl StaleTranslation {
    /// The frozen live `VfsError` discriminant, when this translation is a
    /// `vfs-error` row.
    pub const fn discriminant(&self) -> Option<i32> {
        match self {
            Self::NotFound(_) => Some(-1),
            Self::PermissionDenied(_) => Some(-2),
            Self::AlreadyExists(_) => Some(-3),
            Self::BadHandle(_) => Some(-17),
            Self::Revoked(_) => Some(-43),
            Self::MountNotFound(_) => Some(-31),
            Self::DriverNotFound(_) => Some(-37),
            Self::InternalError(_) => Some(-99),
            Self::ContractViolation(_) => None,
            Self::FatalInfrastructure(_) => None,
        }
    }

    /// The `model_outcome` column: `None` for MountNotFound/DriverNotFound
    /// (no model outcome under the frozen mapping) and for the
    /// contract-violation / fatal-infrastructure rows.
    pub const fn model_outcome(&self) -> Option<VfsModelOutcome> {
        match self {
            Self::NotFound(_) => Some(VfsModelOutcome::NotFound),
            Self::PermissionDenied(_) => Some(VfsModelOutcome::PermissionDenied),
            Self::AlreadyExists(_) => Some(VfsModelOutcome::AlreadyExists),
            Self::BadHandle(_) => Some(VfsModelOutcome::BadHandle),
            Self::Revoked(_) => Some(VfsModelOutcome::Revoked),
            Self::InternalError(_) => Some(VfsModelOutcome::InternalError),
            Self::MountNotFound(_) => None,
            Self::DriverNotFound(_) => None,
            Self::ContractViolation(_) => None,
            Self::FatalInfrastructure(_) => None,
        }
    }

    /// The `result_kind` column.
    pub const fn result_kind(&self) -> StaleResultKind {
        match self {
            Self::NotFound(_)
            | Self::PermissionDenied(_)
            | Self::AlreadyExists(_)
            | Self::BadHandle(_)
            | Self::Revoked(_)
            | Self::MountNotFound(_)
            | Self::DriverNotFound(_)
            | Self::InternalError(_) => StaleResultKind::VfsError,
            Self::ContractViolation(_) => StaleResultKind::ContractViolation,
            Self::FatalInfrastructure(_) => StaleResultKind::FatalInfrastructure,
        }
    }

    /// The governing stale-map row, when the translation is row-cited
    /// (contract-violation kinds without an SHM row report `None`).
    pub const fn shm_id(&self) -> Option<StaleMapId> {
        match self {
            Self::NotFound(id)
            | Self::PermissionDenied(id)
            | Self::AlreadyExists(id)
            | Self::BadHandle(id)
            | Self::Revoked(id)
            | Self::MountNotFound(id)
            | Self::DriverNotFound(id)
            | Self::InternalError(id) => Some(*id),
            Self::ContractViolation(_) => None,
            Self::FatalInfrastructure(kind) => Some(match kind {
                FatalInfrastructureKind::EchoedReplyIdMismatch => StaleMapId::Shm012,
                FatalInfrastructureKind::FixtureNamespaceUncreatable => StaleMapId::Shm014,
                FatalInfrastructureKind::FixturePrincipalMissing => StaleMapId::Shm015,
                FatalInfrastructureKind::FixtureGroupSetMissing => StaleMapId::Shm016,
            }),
        }
    }
}

/// The stateless stale-handle translator. Every method is a pure function
/// of its arguments: identical inputs yield identical translations
/// (RAC-DET-01), and the 22 methods cover the 22 frozen rows exactly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StaleHandleMap;

impl StaleHandleMap {
    pub const fn new() -> Self {
        Self
    }

    /// D4-SHM-001 — retired model pid referenced by an operation
    /// (any scope). Retired mappings are never resurrected.
    pub const fn shm001_retired_pid_reference(&self) -> StaleTranslation {
        StaleTranslation::NotFound(StaleMapId::Shm001)
    }

    /// D4-SHM-002 — removed context referenced by a model position
    /// (context-reference scope).
    pub const fn shm002_removed_context_reference(&self) -> StaleTranslation {
        StaleTranslation::NotFound(StaleMapId::Shm002)
    }

    /// D4-SHM-003 — live hit for a context id the registry does not know
    /// (adapter defect, not a translatable stale condition).
    pub const fn shm003_unmapped_live_context_hit(&self) -> ContractViolation {
        ContractViolation::new(ContractViolationKind::UnmappedLiveContextHit)
    }

    /// D4-SHM-004 — stale epoch holder at ClaimDelivery scope: the live
    /// claim path returns `VfsError::Revoked`.
    pub const fn shm004_stale_epoch_at_claim_scope(&self) -> StaleTranslation {
        StaleTranslation::Revoked(StaleMapId::Shm004)
    }

    /// D4-SHM-005 — stale epoch holder at non-claim credential-evaluation
    /// scope: live access checks return `VfsError::PermissionDenied`.
    /// Together with SHM-004 this discharges the D4-IF-003 catalogue
    /// mandate.
    pub const fn shm005_stale_epoch_at_credential_evaluation_scope(&self) -> StaleTranslation {
        StaleTranslation::PermissionDenied(StaleMapId::Shm005)
    }

    /// D4-IF-003 scope dispatch: the complete stale-error catalogue for a
    /// stale epoch holder, by operation scope.
    pub const fn translate_stale_epoch(&self, scope: StaleScope) -> StaleTranslation {
        match scope {
            StaleScope::Claim => self.shm004_stale_epoch_at_claim_scope(),
            StaleScope::CredentialEvaluation => {
                self.shm005_stale_epoch_at_credential_evaluation_scope()
            }
        }
    }

    /// D4-SHM-006 — retired or never-mapped handle at offer scope: live
    /// `BadHandle`.
    pub const fn shm006_retired_handle_at_offer_scope(&self) -> StaleTranslation {
        StaleTranslation::BadHandle(StaleMapId::Shm006)
    }

    /// D4-SHM-007 — unmapped handle surfacing at fd resolution
    /// (adapter sequencing defect).
    pub const fn shm007_unmapped_handle_at_fd_resolution(&self) -> ContractViolation {
        ContractViolation::new(ContractViolationKind::UnmappedHandleAtFdResolution)
    }

    /// D4-SHM-008 — unknown or retired delivery id at
    /// ClaimDelivery/CancelDelivery scope.
    pub const fn shm008_unknown_delivery_at_claim_cancel_scope(&self) -> StaleTranslation {
        StaleTranslation::NotFound(StaleMapId::Shm008)
    }

    /// D4-SHM-009 — unmapped live delivery id in a model position
    /// (adapter defect).
    pub const fn shm009_unmapped_live_delivery_in_model_position(&self) -> ContractViolation {
        ContractViolation::new(ContractViolationKind::UnmappedLiveDeliveryInModelPosition)
    }

    /// D4-SHM-010 — retired fd presented for use (impossible under
    /// lowest-free allocation with process-scoped retirement; the
    /// directive-named BadFileDescriptor token aligns to the live
    /// InvalidFd variant per the V3E schema alignment table).
    pub const fn shm010_retired_fd_use(&self) -> ContractViolation {
        ContractViolation::new(ContractViolationKind::RetiredFdUse)
    }

    /// D4-SHM-011 — request allocator counter at `u64::MAX`: the strict
    /// monotonic guard returns `InternalError` before any advance.
    pub const fn shm011_request_allocator_overflow(&self) -> StaleTranslation {
        StaleTranslation::InternalError(StaleMapId::Shm011)
    }

    /// D4-SHM-012 — echoed reply id differs from the sent id
    /// (FATAL-INFRASTRUCTURE).
    pub const fn shm012_echoed_reply_id_mismatch(&self) -> FatalInfrastructure {
        FatalInfrastructure::new(FatalInfrastructureKind::EchoedReplyIdMismatch)
    }

    /// D4-SHM-013 — fixture namespace missing at SetupProcess
    /// (fixture defect).
    pub const fn shm013_fixture_namespace_missing_at_setup(&self) -> ContractViolation {
        ContractViolation::new(ContractViolationKind::FixtureNamespaceMissingAtSetup)
    }

    /// D4-SHM-014 — fixture namespace cannot be created at initialization.
    pub const fn shm014_fixture_namespace_uncreatable(&self) -> FatalInfrastructure {
        FatalInfrastructure::new(FatalInfrastructureKind::FixtureNamespaceUncreatable)
    }

    /// D4-SHM-015 — fixture principal missing at initialization.
    pub const fn shm015_fixture_principal_missing(&self) -> FatalInfrastructure {
        FatalInfrastructure::new(FatalInfrastructureKind::FixturePrincipalMissing)
    }

    /// D4-SHM-016 — fixture group set missing at initialization
    /// (supplementary groups bounded by `VFS_MAX_SUPPLEMENTARY_GROUPS=8`).
    pub const fn shm016_fixture_group_set_missing(&self) -> FatalInfrastructure {
        FatalInfrastructure::new(FatalInfrastructureKind::FixtureGroupSetMissing)
    }

    /// D4-SHM-017 — unknown object presented pre-mutation:
    /// `resolve_object` fails closed.
    pub const fn shm017_unknown_object_pre_mutation(&self) -> StaleTranslation {
        StaleTranslation::NotFound(StaleMapId::Shm017)
    }

    /// D4-SHM-018 — duplicate `(pid, model_object)` registration.
    pub const fn shm018_duplicate_object_registration(&self) -> StaleTranslation {
        StaleTranslation::AlreadyExists(StaleMapId::Shm018)
    }

    /// D4-SHM-019 — unknown or cancelled delegation id at cancel scope.
    pub const fn shm019_unknown_delegation_at_cancel_scope(&self) -> StaleTranslation {
        StaleTranslation::NotFound(StaleMapId::Shm019)
    }

    /// D4-SHM-020 — delegation record absent at exact-removal bookkeeping
    /// (adapter bookkeeping inconsistency, model `InternalError`).
    pub const fn shm020_delegation_record_absent_at_removal(&self) -> StaleTranslation {
        StaleTranslation::InternalError(StaleMapId::Shm020)
    }

    /// D4-SHM-021 — fixture mount missing at resolution (fixture defect;
    /// no model outcome under the frozen mapping).
    pub const fn shm021_fixture_mount_missing(&self) -> StaleTranslation {
        StaleTranslation::MountNotFound(StaleMapId::Shm021)
    }

    /// D4-SHM-022 — fixture driver missing at registration lookup
    /// (fixture defect; no model outcome under the frozen mapping).
    pub const fn shm022_fixture_driver_missing(&self) -> StaleTranslation {
        StaleTranslation::DriverNotFound(StaleMapId::Shm022)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeSet;

    #[test]
    fn vfs_error_rows_carry_frozen_discriminants_and_outcomes() {
        let m = StaleHandleMap::new();
        let cases: [(StaleTranslation, i32, Option<VfsModelOutcome>); 8] = [
            (
                m.shm001_retired_pid_reference(),
                -1,
                Some(VfsModelOutcome::NotFound),
            ),
            (
                m.shm002_removed_context_reference(),
                -1,
                Some(VfsModelOutcome::NotFound),
            ),
            (
                m.shm004_stale_epoch_at_claim_scope(),
                -43,
                Some(VfsModelOutcome::Revoked),
            ),
            (
                m.shm005_stale_epoch_at_credential_evaluation_scope(),
                -2,
                Some(VfsModelOutcome::PermissionDenied),
            ),
            (
                m.shm006_retired_handle_at_offer_scope(),
                -17,
                Some(VfsModelOutcome::BadHandle),
            ),
            (
                m.shm008_unknown_delivery_at_claim_cancel_scope(),
                -1,
                Some(VfsModelOutcome::NotFound),
            ),
            (
                m.shm011_request_allocator_overflow(),
                -99,
                Some(VfsModelOutcome::InternalError),
            ),
            (
                m.shm018_duplicate_object_registration(),
                -3,
                Some(VfsModelOutcome::AlreadyExists),
            ),
        ];
        for (translation, discriminant, outcome) in cases {
            assert_eq!(translation.discriminant(), Some(discriminant));
            assert_eq!(translation.model_outcome(), outcome);
            assert_eq!(translation.result_kind(), StaleResultKind::VfsError);
        }
    }

    #[test]
    fn fixture_defect_rows_have_no_model_outcome() {
        let m = StaleHandleMap::new();
        let mount = m.shm021_fixture_mount_missing();
        assert_eq!(mount.discriminant(), Some(-31));
        assert_eq!(mount.model_outcome(), None);
        let driver = m.shm022_fixture_driver_missing();
        assert_eq!(driver.discriminant(), Some(-37));
        assert_eq!(driver.model_outcome(), None);
    }

    #[test]
    fn stale_epoch_scope_dispatch_is_the_complete_catalogue() {
        let m = StaleHandleMap::new();
        assert_eq!(
            m.translate_stale_epoch(StaleScope::Claim),
            StaleTranslation::Revoked(StaleMapId::Shm004)
        );
        assert_eq!(
            m.translate_stale_epoch(StaleScope::CredentialEvaluation),
            StaleTranslation::PermissionDenied(StaleMapId::Shm005)
        );
    }

    #[test]
    fn contract_violation_and_fatal_rows() {
        let m = StaleHandleMap::new();
        assert_eq!(
            m.shm003_unmapped_live_context_hit(),
            ContractViolation::new(ContractViolationKind::UnmappedLiveContextHit)
        );
        assert_eq!(
            m.shm007_unmapped_handle_at_fd_resolution(),
            ContractViolation::new(ContractViolationKind::UnmappedHandleAtFdResolution)
        );
        assert_eq!(
            m.shm009_unmapped_live_delivery_in_model_position(),
            ContractViolation::new(ContractViolationKind::UnmappedLiveDeliveryInModelPosition)
        );
        assert_eq!(
            m.shm010_retired_fd_use(),
            ContractViolation::new(ContractViolationKind::RetiredFdUse)
        );
        assert_eq!(
            m.shm013_fixture_namespace_missing_at_setup(),
            ContractViolation::new(ContractViolationKind::FixtureNamespaceMissingAtSetup)
        );
        assert_eq!(
            m.shm012_echoed_reply_id_mismatch(),
            FatalInfrastructure::new(FatalInfrastructureKind::EchoedReplyIdMismatch)
        );
        assert_eq!(
            m.shm014_fixture_namespace_uncreatable(),
            FatalInfrastructure::new(FatalInfrastructureKind::FixtureNamespaceUncreatable)
        );
        assert_eq!(
            m.shm015_fixture_principal_missing(),
            FatalInfrastructure::new(FatalInfrastructureKind::FixturePrincipalMissing)
        );
        assert_eq!(
            m.shm016_fixture_group_set_missing(),
            FatalInfrastructure::new(FatalInfrastructureKind::FixtureGroupSetMissing)
        );
    }

    #[test]
    fn catalogue_covers_all_22_rows_exactly_once() {
        let m = StaleHandleMap::new();
        let mut ids: BTreeSet<StaleMapId> = BTreeSet::new();
        // The 18 translations that carry (or imply) an SHM row directly.
        for t in [
            m.shm001_retired_pid_reference(),
            m.shm002_removed_context_reference(),
            m.shm004_stale_epoch_at_claim_scope(),
            m.shm005_stale_epoch_at_credential_evaluation_scope(),
            m.shm006_retired_handle_at_offer_scope(),
            m.shm008_unknown_delivery_at_claim_cancel_scope(),
            m.shm011_request_allocator_overflow(),
            m.shm017_unknown_object_pre_mutation(),
            m.shm018_duplicate_object_registration(),
            m.shm019_unknown_delegation_at_cancel_scope(),
            m.shm020_delegation_record_absent_at_removal(),
            m.shm021_fixture_mount_missing(),
            m.shm022_fixture_driver_missing(),
        ] {
            ids.insert(t.shm_id().expect("vfs-error rows carry an SHM id"));
        }
        // Contract-violation rows cited by SHM id.
        ids.insert(StaleMapId::Shm003);
        ids.insert(StaleMapId::Shm007);
        ids.insert(StaleMapId::Shm009);
        ids.insert(StaleMapId::Shm010);
        ids.insert(StaleMapId::Shm013);
        // Fatal-infrastructure rows cited through their kind.
        for t in [
            StaleTranslation::FatalInfrastructure(FatalInfrastructureKind::EchoedReplyIdMismatch),
            StaleTranslation::FatalInfrastructure(
                FatalInfrastructureKind::FixtureNamespaceUncreatable,
            ),
            StaleTranslation::FatalInfrastructure(FatalInfrastructureKind::FixturePrincipalMissing),
            StaleTranslation::FatalInfrastructure(FatalInfrastructureKind::FixtureGroupSetMissing),
        ] {
            ids.insert(t.shm_id().expect("fatal rows carry an SHM id"));
        }
        assert_eq!(ids.len(), StaleMapId::COUNT);
        assert_eq!(ids.len(), 22);
    }
}
