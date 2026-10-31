//! Typed IOMMU failures.
//!
//! The variants are deliberately fieldless so they stay `Copy` on syscall and
//! teardown paths. Per-unit evidence lives in [`crate::iommu::invalidation`]
//! reports; this type only names the category a caller must handle.

use super::bounds::BoundsError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuError {
    UnsupportedIommu,
    InvalidAcpiTable,
    OutOfMemory,
    CapacityFull,
    PermissionDenied,
    UnsupportedMapping,
    DomainNotFound,
    AddressOverflow,
    ProgramGuardFailed,
    /// A command/status wait expired. The command may have been emitted, but
    /// completion was not observed: never interpret this as success.
    HardwareTimeout,
    UnsafeToEnable,

    // --- authorization / ownership -------------------------------------
    /// A permission set with no access bits reached the IOMMU gate.
    InvalidPermissions,
    /// The domain exists but is not in a lifecycle state that accepts maps.
    DomainNotActive,
    /// The domain's revocation linearization point has been crossed.
    DomainRevoked,
    /// Hardware invalidation could not be proven; resources are retained.
    DomainQuarantined,
    /// A stale `(id, generation)` handle was presented after reuse.
    StaleDomainHandle,
    /// No device is attached to this domain (or the authority has no binding).
    DeviceNotAttached,
    /// The supplied BDF/authority does not belong to this domain.
    DeviceOwnershipMismatch,
    /// The device is absent, disabled, or no longer responding.
    DeviceUnavailable,

    // --- mapping transaction -------------------------------------------
    /// The requested IOVA range overlaps a committed mapping.
    MappingOverlap,
    /// The requested HPA range aliases an already mapped page in this domain.
    HpaAlias,
    /// No committed mapping exactly matches the requested unmap.
    MappingNotFound,
    /// A leaf was absent or did not match the committed mapping.
    MappingNotInstalled,
    /// Installation failed; every leaf written by this attempt was rolled
    /// back. Newly allocated, still-empty table pages remain accounted.
    MappingInstallFailed,
    /// A rollback could not restore the pre-operation leaf state.
    MappingRollbackFailed,
    /// The domain has mappings and cannot be destroyed without revocation.
    DomainHasMappings,

    // --- invalidation ---------------------------------------------------
    /// At least one required unit did not confirm invalidation.
    InvalidationIncomplete,
    /// Every failure observed was a completion timeout.
    InvalidationTimeout,
    /// A unit returned an invalid completion/status value.
    InvalidationProtocolError,
    /// The domain has no hardware unit that could be invalidated.
    InvalidationTargetMissing,

    /// Released table/page accounting did not return to its pre-operation
    /// value. Treated as a leak, never as success.
    ConservationViolation,
}

impl From<BoundsError> for IommuError {
    fn from(err: BoundsError) -> Self {
        match err {
            BoundsError::AddressOverflow => IommuError::AddressOverflow,
            BoundsError::AllocationTooLarge => IommuError::OutOfMemory,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuBackendKind {
    IntelVtd,
    AmdVi,
}
