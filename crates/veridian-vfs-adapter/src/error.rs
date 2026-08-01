//! Contract error vocabulary for the adapter mapping layer.
//!
//! The variant names of [`MapError`] are the exact error tokens mandated by
//! `D4-INTERFACE-SPEC.tsv` (`D4-IF-001..010`). [`ContractViolationKind`] and
//! [`FatalInfrastructureKind`] enumerate the contract-violation and
//! fatal-infrastructure rows of `D4-STALE-HANDLE-MAP.tsv`
//! (`D4-SHM-001..022`) plus the named adapter-defect conditions of the D4
//! interface rows. Every kind reports the governing `D4-SHM-*` id through
//! `shm_id()` so that failures are traceable to the frozen contract row.

use core::fmt;

/// Mapping-layer lookup failures, named per the D4 interface signatures.
///
/// Each registry trait documents which subset of variants it produces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    /// `D4-MAP-MISSING` — no registration exists for the model key
    /// (D4-IF-001/002). Retired mappings are never resurrected, so a retired
    /// key resolves here as well (D4-SHM-001/002).
    MapMissing,
    /// Unmapped or retired handle in an offer scope (D4-IF-004, D4-SHM-006).
    BadHandleMapping,
    /// Model-side key with no live record (D4-IF-005/010, D4-SHM-008/017).
    NotFoundMapping,
    /// Duplicate `(pid, model_object)` registration (D4-IF-010, D4-SHM-018).
    AlreadyExistsMapping,
    /// Checked-arithmetic overflow of a monotonic allocator
    /// (D4-IF-003/007, D4-SHM-011; live `InternalError` at `u64::MAX`).
    OverflowInternalError,
}

impl MapError {
    /// The frozen stale-map row governing this failure, when one names it.
    pub const fn shm_id(self) -> Option<&'static str> {
        match self {
            Self::MapMissing => Some("D4-SHM-001"),
            Self::BadHandleMapping => Some("D4-SHM-006"),
            Self::NotFoundMapping => Some("D4-SHM-008"),
            Self::AlreadyExistsMapping => Some("D4-SHM-018"),
            Self::OverflowInternalError => Some("D4-SHM-011"),
        }
    }
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::MapMissing => "D4-MAP-MISSING",
            Self::BadHandleMapping => "BadHandleMapping",
            Self::NotFoundMapping => "NotFoundMapping",
            Self::AlreadyExistsMapping => "AlreadyExistsMapping",
            Self::OverflowInternalError => "OverflowInternalError",
        };
        write!(f, "{name}")
    }
}

/// Adapter-defect conditions classified as CONTRACT-VIOLATION.
///
/// Per RAC-SCOPE-01 every contract-level failure is CONTRACT-VIOLATION
/// unless a frozen mapping classifies it otherwise. These kinds are the
/// `contract-violation` rows of D4-STALE-HANDLE-MAP plus the named
/// adapter-defect conditions of the D4 interface rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContractViolationKind {
    /// Live hit for a context id the registry does not know — a stale
    /// adapter map, not a translatable stale condition (D4-SHM-003).
    UnmappedLiveContextHit,
    /// Unmapped handle surfacing at fd resolution — adapter sequencing
    /// defect (D4-SHM-007).
    UnmappedHandleAtFdResolution,
    /// Unmapped live delivery id appearing in a model position — stale
    /// adapter map (D4-SHM-009).
    UnmappedLiveDeliveryInModelPosition,
    /// Retired fd presented for use — impossible under lowest-free
    /// allocation with process-scoped retirement (D4-SHM-010).
    RetiredFdUse,
    /// Fixture namespace missing at SetupProcess — fixture defect
    /// (D4-SHM-013).
    FixtureNamespaceMissingAtSetup,
    /// Same live pid registered under two distinct model pids — breaks the
    /// injectivity obligation of D4-IF-001.
    DuplicateLiveProcessBinding,
    /// Same live context id recorded under two distinct model labels —
    /// breaks the injectivity obligation of D4-IF-002.
    DuplicateLiveContextBinding,
    /// Same model handle key bound to two distinct live handles — breaks
    /// the bidirectional mapping obligation of D4-IF-004.
    DuplicateHandleKeyBinding,
    /// Live handle allocation emitted a value reserved for a fixture handle
    /// — violates the fixture/live partition (D4-AGR-013, D4-IF-004).
    ReservedFixtureHandleCollision,
    /// Same-request replay carried a different payload than the original
    /// (RAC-DET-02, RAC-REPLAY-01: PAYLOAD-MISMATCH-CONTRACT-VIOLATION).
    ReplayPayloadMismatch,
}

impl ContractViolationKind {
    /// The frozen stale-map row governing this violation, when one names it.
    pub const fn shm_id(self) -> Option<&'static str> {
        match self {
            Self::UnmappedLiveContextHit => Some("D4-SHM-003"),
            Self::UnmappedHandleAtFdResolution => Some("D4-SHM-007"),
            Self::UnmappedLiveDeliveryInModelPosition => Some("D4-SHM-009"),
            Self::RetiredFdUse => Some("D4-SHM-010"),
            Self::FixtureNamespaceMissingAtSetup => Some("D4-SHM-013"),
            Self::DuplicateLiveProcessBinding => None,
            Self::DuplicateLiveContextBinding => None,
            Self::DuplicateHandleKeyBinding => None,
            Self::ReservedFixtureHandleCollision => None,
            Self::ReplayPayloadMismatch => None,
        }
    }
}

/// A contract-level failure: the run fails as an adapter defect, never as a
/// comparable SUT outcome (RAC-SCOPE-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContractViolation {
    pub kind: ContractViolationKind,
}

impl ContractViolation {
    pub const fn new(kind: ContractViolationKind) -> Self {
        Self { kind }
    }
}

impl fmt::Display for ContractViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CONTRACT-VIOLATION({self:?})")
    }
}

/// Conditions classified as FATAL-INFRASTRUCTURE: the run aborts as an
/// infrastructure failure and is never compared as a semantic result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FatalInfrastructureKind {
    /// Echoed reply id differs from the sent id (D4-SHM-012).
    EchoedReplyIdMismatch,
    /// Fixture namespace cannot be created at initialization (D4-SHM-014).
    FixtureNamespaceUncreatable,
    /// Fixture principal missing at initialization (D4-SHM-015).
    FixturePrincipalMissing,
    /// Fixture group set missing at initialization (D4-SHM-016).
    FixtureGroupSetMissing,
}

impl FatalInfrastructureKind {
    pub const fn shm_id(self) -> &'static str {
        match self {
            Self::EchoedReplyIdMismatch => "D4-SHM-012",
            Self::FixtureNamespaceUncreatable => "D4-SHM-014",
            Self::FixturePrincipalMissing => "D4-SHM-015",
            Self::FixtureGroupSetMissing => "D4-SHM-016",
        }
    }
}

/// A fatal infrastructure failure: the run aborts (RAC-OUT-01 class
/// FATAL-INFRASTRUCTURE).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FatalInfrastructure {
    pub kind: FatalInfrastructureKind,
}

impl FatalInfrastructure {
    pub const fn new(kind: FatalInfrastructureKind) -> Self {
        Self { kind }
    }
}

impl fmt::Display for FatalInfrastructure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FATAL-INFRASTRUCTURE({self:?})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_error_shm_citations() {
        assert_eq!(MapError::MapMissing.shm_id(), Some("D4-SHM-001"));
        assert_eq!(MapError::BadHandleMapping.shm_id(), Some("D4-SHM-006"));
        assert_eq!(MapError::NotFoundMapping.shm_id(), Some("D4-SHM-008"));
        assert_eq!(MapError::AlreadyExistsMapping.shm_id(), Some("D4-SHM-018"));
        assert_eq!(MapError::OverflowInternalError.shm_id(), Some("D4-SHM-011"));
    }

    #[test]
    fn fatal_kinds_cite_shm_rows() {
        assert_eq!(
            FatalInfrastructureKind::EchoedReplyIdMismatch.shm_id(),
            "D4-SHM-012"
        );
        assert_eq!(
            FatalInfrastructureKind::FixtureNamespaceUncreatable.shm_id(),
            "D4-SHM-014"
        );
        assert_eq!(
            FatalInfrastructureKind::FixturePrincipalMissing.shm_id(),
            "D4-SHM-015"
        );
        assert_eq!(
            FatalInfrastructureKind::FixtureGroupSetMissing.shm_id(),
            "D4-SHM-016"
        );
    }
}
