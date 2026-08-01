//! RealVfsAdapter foundation — Validation V3 Implementation Phase 1.
//!
//! This crate bootstraps the structural foundation of the `RealVfsAdapter`
//! mandated by the frozen Validation contracts:
//!
//! - **D2** — `REAL-VFS-ADAPTER-CONTRACT.tsv` (V3C, rules `RAC-*`): the
//!   authoritative adapter contract. Phase 1 materializes the type surface
//!   only: operation/outcome vocabulary, the exhaustive live-error
//!   classification (RAC-OUT-01), commit-point classes (RAC-RB-01) and the
//!   canonical fault-point catalogue (RAC-FLT-01). Operational semantics and
//!   live transport wiring are deferred to Phase 2.
//! - **D3** — `D3-SNAPSHOT-INTERFACE-SPEC.tsv` (V3D, `D3-IF-001..010`): the
//!   `VfsSnapshotProvider` trait and the canonical `NormalizedVfsSnapshot`
//!   DTO with ascending section orders and a deterministic digest
//!   (D3-IF-010).
//! - **D4** — `D4-INTERFACE-SPEC.tsv`, `D4-ALLOCATION-GENERATION-RULES.tsv`,
//!   `D4-STALE-HANDLE-MAP.tsv`, `D4-ID-MAPPING-CATALOGUE.tsv` (V3E,
//!   `D4-IF-001..010`, `D4-AGR-001..013`, `D4-SHM-001..022`,
//!   `D4-IDM-001..016`): the id-mapping registry traits, deterministic
//!   allocation logic and the complete stale-handle translation catalogue.
//!
//! # Locked invariants honored here
//!
//! - **VAL-INV-002**: based strictly on `837a0ae7` (V3E HEAD).
//! - **VAL-INV-008 / VAL-INV-009**: the Generic Foundation and the canonical
//!   VFS crate are used as read-only dependencies; neither is modified.
//! - **VAL-INV-036**: no raw numeric cast or positional index substitutes
//!   for the authoritative id-mapping contract. Every cross-side identity
//!   transition is an explicit registry lookup between distinct newtypes;
//!   counter arithmetic is checked and is never identity data.
//! - **RAC-DET-01**: no wall-clock, scheduling, pointer, unseeded-random or
//!   hash-iteration-order dependence. All maps are `BTreeMap`/`BTreeSet`
//!   (ascending order is the canonical order per D3-IF-010).
//!
//! # Phase 1 scope note
//!
//! Deterministic pieces (id registration/resolution, allocation rules,
//! stale translation, canonical encoding and digest, outcome classification,
//! snapshot normalization of adapter-recorded state) are fully implemented
//! and unit-tested. The live operational wiring (driving `VfsServer` /
//! `VfsClient` through the in-process transport) is scaffolded with complete
//! signatures and `todo!()` bodies for Phase 2, as authorized by the Phase 1
//! directive.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod adapter;
pub mod bridge;
pub mod error;
pub mod fault;
pub mod identity;
pub mod ids;
pub mod operations;
pub mod snapshot;
pub mod stale;

pub use adapter::{AdapterConfiguration, RealVfsAdapter, TransportBinding, VfsScenarioHarness};
pub use bridge::{shared_bridge, HookBridge, HookEvent, SharedHookBridge};
pub use error::{
    ContractViolation, ContractViolationKind, FatalInfrastructure, FatalInfrastructureKind,
    MapError,
};
pub use fault::{
    FaultEventClassification, FaultImplementability, FaultPhase, FaultPoint, InjectedFaultRecord,
};
pub use identity::{
    EpochValue, MappedDelegationKey, MappedDeliveryId, ModelContextLabel, ModelHandleKey,
    ModelObjectId, ModelProcessId, Recording, Registration, RequestId, Reservation,
    RetirementCount, SeedRecord, StaleScope, StaleVerdict,
};
pub use ids::{
    D4IdsRegistry, DeliveryMap, EpochTracker, FdAllocator, FixtureIdentities, HandleMap,
    ObjectIdentityRegistry, PidMap, RequestAllocator, SecurityContextMap, MAX_FD_COUNT,
};
pub use operations::{
    classify_live_error, commit_classification, CommitPointClass, LiveResultClassification,
    VfsModelOperation, VfsModelOutcome,
};
pub use snapshot::{
    DelegationRecordState, DeliveryMode, DeliveryRecordState, HandleActivation,
    NormalizedDelegationEntry, NormalizedDeliveryRecord, NormalizedHandleEntry,
    NormalizedMountEntry, NormalizedNamespaceEntry, NormalizedProcessCreds, NormalizedVfsSnapshot,
    SnapshotDigest, TerminalReceiptSet, VfsSnapshotProvider,
};
pub use stale::{StaleHandleMap, StaleMapId, StaleTranslation};

/// Count of live `VfsError` variants classified by [`classify_live_error`].
///
/// Mirrors the frozen OUTCOME-ERROR-MAPPING domain (RAC-OUT-01): exactly 40
/// variants, each classified exactly once, no catch-all.
pub const LIVE_ERROR_VARIANT_COUNT: usize = 40;
