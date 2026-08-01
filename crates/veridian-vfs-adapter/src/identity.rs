//! Model-side identity newtypes and D4 interface token types.
//!
//! Every model-side identifier is a distinct newtype so that the type system
//! itself enforces VAL-INV-036: there is no `From`/`Into` conversion between
//! a model-side id and its live counterpart, and no cast substitutes for the
//! authoritative mapping. The only legal cross-side transition is an
//! explicit registry lookup in [`crate::ids`] (D4-IF-001..010).
//!
//! The live-side counterparts are the canonical newtypes of
//! `veridian-vfs-proto` (`ProcessId`, `VfsHandle`, `SecurityContextId`,
//! `SecurityEpoch`, `HandleDeliveryId`, `DelegationId`, `FileDescriptor`,
//! `NamespaceId`, `PrincipalId`, `GroupId`, `FsDriverId`, `MountId`),
//! preserving VAL-INV-009 canonical VFS identity.

use core::fmt;

macro_rules! model_id_newtype {
    ($(#[$meta:meta])* $name:ident, $display:expr) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u64);

        impl $name {
            /// Explicit registration constructor. Deliberately not a `From`
            /// conversion: identity transitions are registry lookups only.
            pub const fn new(raw: u64) -> Self {
                Self(raw)
            }

            pub const fn raw(self) -> u64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!($display, "({})"), self.0)
            }
        }
    };
}

model_id_newtype!(
    /// Model process identifier (D4-IDM-001: `process_id` model entities).
    ModelProcessId,
    "ModelPid"
);
model_id_newtype!(
    /// Model security-context label, one per model context (D4-IDM-002).
    ModelContextLabel,
    "ModelCtx"
);
model_id_newtype!(
    /// Model handle entity key (D4-IDM-004: `handle` model entity).
    ModelHandleKey,
    "ModelHandle"
);
model_id_newtype!(
    /// Mapped delivery id: the model `next_delivery_id` mirror advanced in
    /// lockstep with the live allocation (D4-IDM-005, D4-IF-005).
    MappedDeliveryId,
    "MappedDelivery"
);
model_id_newtype!(
    /// Mapped delegation key for snapshot accounting (D4-IDM-012).
    MappedDelegationKey,
    "MappedDelegation"
);
model_id_newtype!(
    /// Model object identity carried by `InsertHandle.object`
    /// (D4-IDM-011, D4-IF-010).
    ModelObjectId,
    "ModelObject"
);
model_id_newtype!(
    /// Adapter-owned monotonic request identifier (D4-IDM-007, D4-IF-007).
    RequestId,
    "RequestId"
);
model_id_newtype!(
    /// Epoch expectation value mirrored from the model `context_epochs`
    /// sequence (D4-IDM-003, D4-IF-003).
    EpochValue,
    "Epoch"
);

impl EpochValue {
    /// The initial epoch for a new context, equal to the live
    /// `SecurityEpoch::INITIAL` (D4-AGR-002: the live epoch starts at 1).
    pub const INITIAL: Self = Self(1);

    /// Sentinel returned by `expected_epoch` for a context that was never
    /// initialized or has been retired; any presented holder epoch against
    /// it yields `StaleVerdict::UnknownContext`.
    pub const ABSENT: Self = Self(0);
}

/// Success token for `pid_map.register` (D4-IF-001). Rebind is legitimate
/// and idempotent (RAC-OP-01; SSC-001 rebind overwrites the slot atomically).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registration {
    /// First binding of this model pid.
    Registered,
    /// Idempotent administrative rebind of an already-registered model pid.
    Rebound,
}

/// Success token for `security_map.record_allocated` (D4-IF-002).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recording {
    /// The live-allocated context id recorded under the model label.
    pub recorded_live_id: veridian_vfs_proto::security::SecurityContextId,
}

/// Success token for `handle_map.reserve_fixture` (D4-IF-004, D4-AGR-013).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reservation {
    pub reserved_handle: veridian_vfs_proto::types::VfsHandle,
}

/// Record of the request allocator seed configuration (D4-IF-007,
/// D4-AGR-009: the initial seed enters through the D4 allocator
/// configuration, never through the `#[cfg(test)]` client setter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedRecord {
    pub seed: u64,
}

/// Count of adapter-owned resources retired by a process-scoped retirement
/// (D4-IF-006 `retire_all`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct RetirementCount {
    pub file_descriptors: usize,
}

/// The operation scope that determines how a stale epoch holder is
/// translated (D4-IF-003 stale-error catalogue, discharged by
/// D4-SHM-004/005).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaleScope {
    /// ClaimDelivery scope: the live claim path returns `VfsError::Revoked`
    /// for stale epoch holders (D4-SHM-004).
    Claim,
    /// Non-claim credential-evaluation scope: live access checks return
    /// `VfsError::PermissionDenied` for stale holders (D4-SHM-005).
    CredentialEvaluation,
}

/// Verdict of `epoch_tracker.check_holder` (D4-IF-003).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaleVerdict {
    /// Presented epoch equals the expected context epoch.
    Fresh,
    /// Presented epoch is below the current context epoch; the holder is
    /// stale and the translation depends on the operation scope.
    Stale,
    /// The context is unknown or retired: the reference translates per
    /// D4-SHM-002 (NotFound at context-reference scope) or, for a live id
    /// the registry does not know, per D4-SHM-003 (CONTRACT-VIOLATION).
    UnknownContext,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_ids_order_ascending() {
        let mut ids = [
            ModelProcessId::new(7),
            ModelProcessId::new(2),
            ModelProcessId::new(5),
        ];
        ids.sort();
        assert_eq!(
            ids,
            [
                ModelProcessId::new(2),
                ModelProcessId::new(5),
                ModelProcessId::new(7)
            ]
        );
    }

    #[test]
    fn epoch_initial_matches_live() {
        assert_eq!(
            EpochValue::INITIAL.raw(),
            veridian_vfs_proto::security::SecurityEpoch::INITIAL.to_raw()
        );
    }

    #[test]
    fn distinct_model_id_types_are_not_interchangeable() {
        // Compile-time witness: these are distinct types; the line below
        // would not compile, which is exactly the VAL-INV-036 guarantee:
        //   let _: ModelHandleKey = ModelProcessId::new(1);
        let pid = ModelProcessId::new(1);
        let key = ModelHandleKey::new(1);
        assert_eq!(pid.raw(), key.raw());
        assert_ne!(
            core::any::type_name::<ModelProcessId>(),
            core::any::type_name::<ModelHandleKey>()
        );
    }
}
