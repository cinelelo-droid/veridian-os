//! Validation V3 Implementation — Phase 3: live model generation and
//! metamorphic test suites.
//!
//! This suite instantiates the canonical Model State Machine over the
//! `veridian-state-machine` foundation (`StateMachineModel` /
//! `StateMachineRunner`), binds the `RealVfsAdapter` as the Live System
//! through the Generic Foundation (`veridian-validation-core`
//! `SystemUnderTest` bridge), and verifies the differential obligation:
//!
//! > For any generated sequence of the twelve `VfsModelOperation`s, the
//! > `RealVfsAdapter::current_snapshot()` MUST strictly equal the model's
//! > predicted `NormalizedVfsSnapshot` — structurally and by digest.
//!
//! The `VfsReferenceModel` computes exact deterministic transitions for
//! all twelve operations (D2 `REAL-VFS-ADAPTER-CONTRACT`, D3
//! `D3-SNAPSHOT-INTERFACE-SPEC`, D4 `D4-ID-MAPPING-SPEC`). It keeps a
//! dual-layer mirror of the adapter internals:
//!
//! - a **registry layer** mirroring the D4 obligations (pid map, context
//!   map, epoch tracker D4-IF-003, handle keys D4-IF-004, delivery
//!   lockstep D4-IF-005, request-id allocator D4-IF-007, object identity
//!   D4-IF-010);
//! - a **live layer** mirroring the canonical VFS state the admission
//!   paths inspect (namespace/security bindings, context credentials,
//!   open-file entries, delegation records, the delivery table) so every
//!   error outcome (`NotFound`, `PermissionDenied`, `AlreadyExists`,
//!   `Busy`, `BadHandle`, `Revoked`, `TooManyOpenFilesGlobal`,
//!   `InternalError`) is predicted exactly.
//!
//! The suite never mutates canonical core paths (VAL-INV-010); it only
//! exercises the frozen production surface through the adapter.
//!
//! Test inventory:
//! - `differential_state_machine_runner_seeded` — the generic-foundation
//!   `StateMachineRunner` with the built-in snapshot-differential check
//!   and exact-outcome expectations, over 8 seeds × 75 steps;
//! - `proptest_differential_random_operation_sequences` — proptest
//!   matrix: 256 randomized valid sequences (respecting PID
//!   registrations and label allocations), per-step exact outcome +
//!   structural snapshot + digest equality (VAL-INV-040 evidence);
//! - `differential_digest_witness_fixed_walk` — deterministic
//!   digest-equality witness (RAC-DET-01);
//! - `metamorphic_fault_matrix_covers_all_five_fault_points` —
//!   metamorphic fault matrix over all twelve operations: full
//!   `FaultCampaign`s for the eight operations whose complete fault
//!   surface the frozen adapter sustains, plus targeted FP-VFS-001 /
//!   FP-VFS-005 injection campaigns for the four operations whose
//!   injected live `InternalError` surfaces are frozen
//!   FATAL-INFRASTRUCTURE / IER-2 aborts — proving FP-VFS-001..005
//!   roll back (pre-commit) or reconcile (post-commit) without dirty
//!   state;
//! - `proptest_metamorphic_fault_campaigns` — randomized metamorphic
//!   fault-injection campaigns over generated scenarios;
//! - `sop_observations_trigger_precisely_per_generated_step` —
//!   VAL-INV-035 anchor: SOP-006/007/009 fire exactly according to the
//!   generated steps.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;

use veridian_fault_injection::{FaultCampaign, FaultConfig, FaultController, FaultPointId};
use veridian_state_machine::{
    generator::DeterministicGenerator,
    model::{ModelAction, StateMachineModel},
    runner::StateMachineRunner,
};
use veridian_validation_core::{
    ActionKind, ActorId, CompositeInvariantSet, Expectation, InvariantId, InvariantSet,
    StepObservation, Violation, ViolationCategory,
};
use veridian_vfs_adapter::{
    AdapterConfiguration, DeliveryMode, DeliveryRecordState, EpochValue, HandleActivation,
    HookEvent, MappedDeliveryId, ModelContextLabel, ModelHandleKey, ModelObjectId, ModelProcessId,
    NormalizedDeliveryRecord, NormalizedHandleEntry, NormalizedMountEntry,
    NormalizedNamespaceEntry, NormalizedProcessCreds, NormalizedVfsSnapshot, RealVfsAdapter,
    RequestId, TerminalReceiptSet, VfsModelOperation, VfsModelOutcome, VfsScenarioHarness,
};
use veridian_vfs_proto::mount::{FsDriverId, MountId};
use veridian_vfs_proto::namespace::NamespaceId;
use veridian_vfs_proto::security::{GroupId, PrincipalId, VfsRights};
use veridian_vfs_proto::validation::HookPoint;

const ACTOR: ActorId = ActorId(1);

/// The canonical fixture configuration shared with the Phase 2 suite
/// (D4-IF-008/009, D4-IF-007 seed).
fn config() -> AdapterConfiguration {
    let mut groups = BTreeSet::new();
    groups.insert(GroupId::new(10));
    AdapterConfiguration {
        fixture_namespace: NamespaceId(1),
        fixture_principal: PrincipalId::new(1000),
        fixture_groups: groups,
        request_id_seed: 1,
    }
}

// ===========================================================================
// Generation pools — bounded so scenario capacities (VFS_MAX_OPEN_FILES,
// VFS_MAX_HANDLE_DELIVERIES, VFS_MAX_DELEGATIONS, MAX_FD_COUNT) are never
// exhausted and every generated operation stays inside the frozen outcome
// domain (no panics, no FATAL-INFRASTRUCTURE arms).
// ===========================================================================

const PID_POOL: [u64; 3] = [1, 2, 3];
const LABEL_POOL: [u64; 3] = [1, 2, 3];
const OBJECT_POOL: [u64; 2] = [7, 8];

fn pid(raw: u64) -> ModelProcessId {
    ModelProcessId::new(raw)
}

fn label(raw: u64) -> ModelContextLabel {
    ModelContextLabel::new(raw)
}

/// Credentials rights pool for `SetProcessCreds`: grants and removes the
/// DELEGATE_HANDLE / RECEIVE_HANDLE capabilities to exercise the offer
/// and claim admission arms.
fn creds_pool() -> [VfsRights; 3] {
    [
        VfsRights::ALL,
        VfsRights::READ_DATA
            | VfsRights::WRITE_DATA
            | VfsRights::READ_METADATA
            | VfsRights::LIST_DIRECTORY
            | VfsRights::DELEGATE_HANDLE
            | VfsRights::RECEIVE_HANDLE,
        VfsRights::READ_DATA,
    ]
}

/// Offer rights pool: delegable subsets plus the invalid masks that
/// `VfsRights::validate_delegable_rights` rejects (empty, delegation
/// bits, out-of-delegable bits).
fn offer_rights_pool() -> [VfsRights; 6] {
    [
        VfsRights::READ_DATA,
        VfsRights::READ_DATA | VfsRights::READ_METADATA,
        VfsRights::READ_DATA
            | VfsRights::WRITE_DATA
            | VfsRights::READ_METADATA
            | VfsRights::LIST_DIRECTORY,
        VfsRights::from_raw_truncate(0),
        VfsRights::DELEGATE_HANDLE,
        VfsRights::ALL,
    ]
}

fn insert_rights_pool() -> [VfsRights; 2] {
    [VfsRights::ALL, VfsRights::READ_DATA]
}

// ===========================================================================
// The dual-layer mirror state
// ===========================================================================

/// Live open-file-table entry mirror (model-keyed; only Active entries
/// carry model handle keys — `PendingDelivery` target entries are tracked
/// through the delivery mirror, exactly as the canonical OFT owns them
/// between offer and claim).
#[derive(Clone, Debug)]
struct OftMirror {
    owner: ModelProcessId,
    rights: VfsRights,
    ctx_label: ModelContextLabel,
    /// `security_epoch` captured at allocation/activation time.
    epoch: u64,
    /// Claimed-copy handles carry their delegation record link.
    delegation: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LiveDelegationState {
    Active,
    Revoked,
}

/// Live delegation-record mirror (Copy offers only; Move offers never
/// create delegation records).
#[derive(Clone, Debug)]
struct LiveDelegationMirror {
    state: LiveDelegationState,
    source_pid: ModelProcessId,
    target_pid: ModelProcessId,
    source_ctx: ModelContextLabel,
    source_epoch: u64,
}

/// Live delivery-table record mirror.
#[derive(Clone, Debug)]
struct LiveDeliveryMirror {
    mode: DeliveryMode,
    state: DeliveryRecordState,
    source_pid: ModelProcessId,
    target_pid: ModelProcessId,
    source_handle: ModelHandleKey,
    rights: VfsRights,
    source_ctx: ModelContextLabel,
    target_ctx: ModelContextLabel,
    source_epoch: u64,
    target_epoch: u64,
    delegation: Option<u64>,
    /// Terminal-acknowledgement mirrors (`source_terminal_acknowledged`
    /// / `target_claim_acknowledged`) — needed for the cleanup terminal
    /// receipt-deletion rule.
    source_acked: bool,
    target_acked: bool,
    /// The model handle key bound at claim (idempotent replay returns
    /// this key).
    claimed_key: Option<ModelHandleKey>,
    /// False once the target pid was cleaned up after the claim (the
    /// live target entry is closed; a replay would hit the IER-2
    /// cross-link arm, so the generator must not emit it).
    replay_safe: bool,
}

/// The complete model state: the predicted `NormalizedVfsSnapshot` plus
/// the dual-layer mirror used to predict exact outcomes.
#[derive(Clone, Debug)]
struct ModelState {
    predicted: NormalizedVfsSnapshot,
    // -- D4 registry layer ------------------------------------------------
    registered_pids: BTreeSet<ModelProcessId>,
    active_labels: BTreeSet<ModelContextLabel>,
    epochs: BTreeMap<ModelContextLabel, u64>,
    /// Registry handle keys (D4-IF-004). Keys of moved-away handles
    /// remain registered (the registry never retires them at claim) even
    /// though their live OFT entry is gone.
    handle_owners: BTreeMap<ModelHandleKey, ModelProcessId>,
    next_mapped_delivery: u64,
    next_rid: u64,
    /// `(pid, object)` pairs registered through D4-IF-010; never cleared
    /// at cleanup (duplicate registrations surface SHM-018 even after a
    /// cleanup/re-setup cycle).
    object_pairs: BTreeSet<(ModelProcessId, ModelObjectId)>,
    fd_counts: BTreeMap<ModelProcessId, usize>,
    // -- live layer ---------------------------------------------------------
    live_bindings: BTreeMap<ModelProcessId, ModelContextLabel>,
    ctx_rights: BTreeMap<ModelContextLabel, VfsRights>,
    live_deliveries: BTreeMap<MappedDeliveryId, LiveDeliveryMirror>,
    live_delegations: BTreeMap<u64, LiveDelegationMirror>,
    next_live_delegation: u64,
    oft_entries: BTreeMap<ModelHandleKey, OftMirror>,
    // -- observation helpers ------------------------------------------------
    /// Terminal live delivery records deleted by the most recent
    /// committed cleanup (the exact SOP-006/007 trigger count,
    /// VAL-INV-035).
    last_terminal_deletions: u64,
}

/// The differential evaluation of one operation: the exact predicted
/// outcome plus the bookkeeping side effects of the failure path (the
/// request-id consumption point and the D4-IF-010 registration point).
#[derive(Clone, Debug)]
struct Eval {
    outcome: VfsModelOutcome,
    rid_consumed: bool,
    object_pair_registered: bool,
}

impl ModelState {
    fn initial() -> Self {
        let mut predicted = NormalizedVfsSnapshot::new();
        // The fixture topology is present from initialization
        // (SSC-023/024/025): one namespace, one mount.
        predicted
            .namespace_topology
            .insert(NamespaceId(1), NormalizedNamespaceEntry { flags: 0 });
        predicted.mount_topology.insert(
            MountId(1),
            NormalizedMountEntry {
                driver: FsDriverId(1),
                flags: 0,
            },
        );
        Self {
            predicted,
            registered_pids: BTreeSet::new(),
            active_labels: BTreeSet::new(),
            epochs: BTreeMap::new(),
            handle_owners: BTreeMap::new(),
            next_mapped_delivery: 1,
            next_rid: 1,
            object_pairs: BTreeSet::new(),
            fd_counts: BTreeMap::new(),
            live_bindings: BTreeMap::new(),
            ctx_rights: BTreeMap::new(),
            live_deliveries: BTreeMap::new(),
            live_delegations: BTreeMap::new(),
            next_live_delegation: 1,
            oft_entries: BTreeMap::new(),
            last_terminal_deletions: 0,
        }
    }

    fn pid_registered(&self, p: ModelProcessId) -> bool {
        self.registered_pids.contains(&p)
    }

    fn label_active(&self, l: ModelContextLabel) -> bool {
        self.active_labels.contains(&l)
    }

    fn binding_of(&self, p: ModelProcessId) -> Option<ModelContextLabel> {
        self.live_bindings.get(&p).copied()
    }

    fn epoch_of_label(&self, l: ModelContextLabel) -> u64 {
        self.epochs.get(&l).copied().unwrap_or(0)
    }

    fn creds_of_pid(&self, p: ModelProcessId) -> Option<VfsRights> {
        self.binding_of(p)
            .and_then(|l| self.ctx_rights.get(&l).copied())
    }

    /// D4-IF-004 first-free deterministic handle key scan.
    fn first_free_handle_key(&self) -> ModelHandleKey {
        let mut raw = 1u64;
        loop {
            let candidate = ModelHandleKey::new(raw);
            if !self.handle_owners.contains_key(&candidate) {
                return candidate;
            }
            raw += 1;
        }
    }

    fn pending_move_exists(&self, source: ModelProcessId, handle: ModelHandleKey) -> bool {
        self.live_deliveries.values().any(|d| {
            d.mode == DeliveryMode::Move
                && d.state == DeliveryRecordState::Pending
                && d.source_pid == source
                && d.source_handle == handle
        })
    }

    /// Live OFT entry count: model-keyed Active entries plus the
    /// `PendingDelivery` target entries owned by pending deliveries.
    fn oft_live_count(&self) -> usize {
        self.oft_entries.len()
            + self
                .live_deliveries
                .values()
                .filter(|d| d.state == DeliveryRecordState::Pending)
                .count()
    }

    fn delivery_known(&self, d: MappedDeliveryId) -> bool {
        d.raw() >= 1 && d.raw() < self.next_mapped_delivery
    }
}

/// The structural differential predicate: the model state equals a live
/// snapshot iff the predicted snapshot does (the mirror layers are
/// comparison-excluded volatile components per SNAPSHOT-STATE-COMPONENTS).
impl PartialEq<NormalizedVfsSnapshot> for ModelState {
    fn eq(&self, other: &NormalizedVfsSnapshot) -> bool {
        &self.predicted == other
    }
}

// ===========================================================================
// The exact outcome evaluator (the reference transition semantics)
// ===========================================================================

const OFT_CAPACITY: usize = 256; // VFS_MAX_OPEN_FILES
const DELEGATION_CAPACITY: usize = 128; // VFS_MAX_DELEGATIONS
const DELIVERY_CAPACITY: usize = 128; // VFS_MAX_HANDLE_DELIVERIES

fn evaluate_offer(
    state: &ModelState,
    source_pid: ModelProcessId,
    target_pid: ModelProcessId,
    source_handle: ModelHandleKey,
    rights: VfsRights,
    is_move: bool,
) -> Eval {
    let mut eval = Eval {
        outcome: VfsModelOutcome::InternalError,
        rid_consumed: false,
        object_pair_registered: false,
    };
    // Registry prechecks (D4-SHM-001 / D4-SHM-006).
    if !state.pid_registered(source_pid) || !state.pid_registered(target_pid) {
        eval.outcome = VfsModelOutcome::NotFound;
        return eval;
    }
    if !state.handle_owners.contains_key(&source_handle) {
        eval.outcome = VfsModelOutcome::BadHandle;
        return eval;
    }
    // Request construction consumes the deterministic request id
    // (D4-IF-007) before the live admission runs.
    eval.rid_consumed = true;

    // Live admission (offer_delegated/moved_handle_with_request order).
    if rights.is_empty() || !VfsRights::DELEGABLE_HANDLE_RIGHTS.contains(rights) {
        eval.outcome = VfsModelOutcome::PermissionDenied;
        return eval;
    }
    match state.creds_of_pid(source_pid) {
        Some(creds) if creds.contains(VfsRights::DELEGATE_HANDLE) => {}
        _ => {
            eval.outcome = VfsModelOutcome::PermissionDenied;
            return eval;
        }
    }
    match state.creds_of_pid(target_pid) {
        Some(creds) if creds.contains(VfsRights::RECEIVE_HANDLE) => {}
        _ => {
            eval.outcome = VfsModelOutcome::PermissionDenied;
            return eval;
        }
    }
    // lookup_handle: existence, PID ownership, epoch, delegation
    // integrity.
    let entry = match state.oft_entries.get(&source_handle) {
        Some(entry) => entry,
        None => {
            // Registered key whose live OFT entry is gone (moved away by
            // a claimed Move delivery): live `BadHandle`.
            eval.outcome = VfsModelOutcome::BadHandle;
            return eval;
        }
    };
    if entry.owner != source_pid {
        eval.outcome = VfsModelOutcome::BadHandle;
        return eval;
    }
    if state.epoch_of_label(entry.ctx_label) != entry.epoch {
        eval.outcome = VfsModelOutcome::Revoked;
        return eval;
    }
    if let Some(delegation_id) = entry.delegation {
        let delegation = &state.live_delegations[&delegation_id];
        if delegation.state != LiveDelegationState::Active
            || state.epoch_of_label(delegation.source_ctx) != delegation.source_epoch
        {
            eval.outcome = VfsModelOutcome::Revoked;
            return eval;
        }
        // A delegated handle may not re-delegate.
        eval.outcome = VfsModelOutcome::PermissionDenied;
        return eval;
    }
    if !entry.rights.contains(rights) {
        eval.outcome = VfsModelOutcome::PermissionDenied;
        return eval;
    }
    if is_move && state.pending_move_exists(source_pid, source_handle) {
        eval.outcome = VfsModelOutcome::AlreadyExists;
        return eval;
    }
    if state.binding_of(target_pid).is_none() {
        eval.outcome = VfsModelOutcome::PermissionDenied;
        return eval;
    }
    // Capacity previews (prepare_allocation order: OFT, delegation,
    // delivery).
    if state.oft_live_count() >= OFT_CAPACITY
        || (!is_move && state.live_delegations.len() >= DELEGATION_CAPACITY)
        || state.live_deliveries.len() >= DELIVERY_CAPACITY
    {
        eval.outcome = VfsModelOutcome::TooManyOpenFilesGlobal;
        return eval;
    }
    eval.outcome =
        VfsModelOutcome::DeliveryCreated(MappedDeliveryId::new(state.next_mapped_delivery));
    eval
}

fn evaluate_claim(
    state: &ModelState,
    target_pid: ModelProcessId,
    delivery: MappedDeliveryId,
) -> Eval {
    let mut eval = Eval {
        outcome: VfsModelOutcome::InternalError,
        rid_consumed: false,
        object_pair_registered: false,
    };
    if !state.delivery_known(delivery) {
        eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-008
        return eval;
    }
    if !state.pid_registered(target_pid) {
        eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-001
        return eval;
    }
    eval.rid_consumed = true;

    let live = match state.live_deliveries.get(&delivery) {
        Some(live) => live,
        None => {
            // Copy-cancelled or receipt-deleted live record.
            eval.outcome = VfsModelOutcome::NotFound;
            return eval;
        }
    };
    if live.target_pid != target_pid {
        eval.outcome = VfsModelOutcome::NotFound;
        return eval;
    }
    match live.state {
        DeliveryRecordState::Claimed => {
            // Idempotent terminal replay returns the bound key.
            eval.outcome = VfsModelOutcome::HandleClaimed(live.claimed_key.expect("claimed key"));
        }
        DeliveryRecordState::Cancelled => {
            eval.outcome = VfsModelOutcome::NotFound;
        }
        DeliveryRecordState::Pending => {
            let target_label = match state.binding_of(target_pid) {
                Some(l) => l,
                None => {
                    eval.outcome = VfsModelOutcome::PermissionDenied;
                    return eval;
                }
            };
            let creds = state.ctx_rights[&target_label];
            if !creds.contains(VfsRights::RECEIVE_HANDLE) {
                eval.outcome = VfsModelOutcome::PermissionDenied;
                return eval;
            }
            if target_label != live.target_ctx
                || state.epoch_of_label(target_label) != live.target_epoch
            {
                eval.outcome = VfsModelOutcome::Revoked;
                return eval;
            }
            if !state.label_active(live.source_ctx)
                || state.epoch_of_label(live.source_ctx) != live.source_epoch
            {
                eval.outcome = VfsModelOutcome::Revoked;
                return eval;
            }
            if live.mode == DeliveryMode::Copy {
                let delegation =
                    &state.live_delegations[&live.delegation.expect("copy delegation")];
                if delegation.state != LiveDelegationState::Active {
                    eval.outcome = VfsModelOutcome::Revoked;
                    return eval;
                }
            }
            eval.outcome = VfsModelOutcome::HandleClaimed(state.first_free_handle_key());
        }
    }
    eval
}

fn evaluate_cancel(
    state: &ModelState,
    source_pid: ModelProcessId,
    delivery: MappedDeliveryId,
) -> Eval {
    let mut eval = Eval {
        outcome: VfsModelOutcome::InternalError,
        rid_consumed: false,
        object_pair_registered: false,
    };
    if !state.delivery_known(delivery) {
        eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-008
        return eval;
    }
    if !state.pid_registered(source_pid) {
        eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-001
        return eval;
    }
    eval.rid_consumed = true;

    let live = match state.live_deliveries.get(&delivery) {
        Some(live) => live,
        None => {
            eval.outcome = VfsModelOutcome::NotFound;
            return eval;
        }
    };
    if live.source_pid != source_pid || live.state != DeliveryRecordState::Pending {
        eval.outcome = VfsModelOutcome::NotFound;
        return eval;
    }
    eval.outcome = VfsModelOutcome::Success;
    eval
}

fn evaluate_insert(
    state: &ModelState,
    p: ModelProcessId,
    object: ModelObjectId,
    rights: VfsRights,
) -> Eval {
    let _ = rights;
    let mut eval = Eval {
        outcome: VfsModelOutcome::InternalError,
        rid_consumed: false,
        object_pair_registered: false,
    };
    if !state.pid_registered(p) {
        eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-001
        return eval;
    }
    if state.object_pairs.contains(&(p, object)) {
        eval.outcome = VfsModelOutcome::AlreadyExists; // D4-SHM-018
        return eval;
    }
    // D4-IF-010 registration happens before the live context-binding
    // precheck; the pair stays registered on every later arm.
    eval.object_pair_registered = true;
    if state.binding_of(p).is_none() {
        eval.outcome = VfsModelOutcome::NotFound;
        return eval;
    }
    if state.oft_live_count() >= OFT_CAPACITY {
        eval.outcome = VfsModelOutcome::TooManyOpenFilesGlobal;
        return eval;
    }
    eval.outcome = VfsModelOutcome::Success;
    eval
}

fn evaluate(state: &ModelState, op: &VfsModelOperation) -> Eval {
    match op {
        VfsModelOperation::SetupProcess { .. } => Eval {
            outcome: VfsModelOutcome::Success,
            rid_consumed: false,
            object_pair_registered: false,
        },
        VfsModelOperation::CleanupProcess { pid } => Eval {
            outcome: VfsModelOutcome::Success,
            rid_consumed: false,
            object_pair_registered: false,
        }
        .and_pid(*pid, state),
        VfsModelOperation::SetupSecurityContext { .. } => Eval {
            outcome: VfsModelOutcome::Success,
            rid_consumed: false,
            object_pair_registered: false,
        },
        VfsModelOperation::RemoveSecurityContext { label } => {
            let mut eval = Eval {
                outcome: VfsModelOutcome::InternalError,
                rid_consumed: false,
                object_pair_registered: false,
            };
            if !state.label_active(*label) {
                eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-002
                return eval;
            }
            let busy = state.live_bindings.values().any(|l| l == label)
                || state.oft_entries.values().any(|e| e.ctx_label == *label)
                || state.live_deliveries.values().any(|d| {
                    d.state == DeliveryRecordState::Pending
                        && (d.source_ctx == *label || d.target_ctx == *label)
                })
                || state
                    .live_delegations
                    .values()
                    .any(|d| d.source_ctx == *label);
            eval.outcome = if busy {
                VfsModelOutcome::Busy
            } else {
                VfsModelOutcome::Success
            };
            eval
        }
        VfsModelOperation::InsertHandle {
            pid,
            object,
            rights,
        } => evaluate_insert(state, *pid, *object, *rights),
        VfsModelOperation::OfferCopy {
            source_pid,
            target_pid,
            source_handle,
            rights,
        } => evaluate_offer(
            state,
            *source_pid,
            *target_pid,
            *source_handle,
            *rights,
            false,
        ),
        VfsModelOperation::OfferMove {
            source_pid,
            target_pid,
            source_handle,
            rights,
        } => evaluate_offer(
            state,
            *source_pid,
            *target_pid,
            *source_handle,
            *rights,
            true,
        ),
        VfsModelOperation::ClaimDelivery {
            target_pid,
            delivery,
        } => evaluate_claim(state, *target_pid, *delivery),
        VfsModelOperation::CancelDelivery {
            source_pid,
            delivery,
        } => evaluate_cancel(state, *source_pid, *delivery),
        VfsModelOperation::BindProcessContext { pid, label } => {
            let mut eval = Eval {
                outcome: VfsModelOutcome::InternalError,
                rid_consumed: false,
                object_pair_registered: false,
            };
            if !state.pid_registered(*pid) {
                eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-001
            } else if !state.label_active(*label) {
                eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-002
            } else if state.binding_of(*pid).is_some() {
                eval.outcome = VfsModelOutcome::AlreadyExists;
            } else {
                eval.outcome = VfsModelOutcome::Success;
            }
            eval
        }
        VfsModelOperation::SetProcessCreds { pid, .. } => {
            let mut eval = Eval {
                outcome: VfsModelOutcome::InternalError,
                rid_consumed: false,
                object_pair_registered: false,
            };
            if !state.pid_registered(*pid) || state.binding_of(*pid).is_none() {
                eval.outcome = VfsModelOutcome::NotFound; // D4-SHM-001
            } else {
                eval.outcome = VfsModelOutcome::Success;
            }
            eval
        }
        VfsModelOperation::RevokeContextEpoch { label } => {
            let mut eval = Eval {
                outcome: VfsModelOutcome::InternalError,
                rid_consumed: false,
                object_pair_registered: false,
            };
            eval.outcome = if state.label_active(*label) {
                VfsModelOutcome::Success
            } else {
                VfsModelOutcome::NotFound // D4-SHM-002
            };
            eval
        }
    }
}

impl Eval {
    /// CleanupProcess is a no-op Success for unregistered pids and a
    /// full Success otherwise (both map to `Success`; the transition
    /// differs).
    fn and_pid(self, _pid: ModelProcessId, _state: &ModelState) -> Self {
        self
    }
}

// ===========================================================================
// The transition applier (mirrors the adapter-recorded updates and the
// live-state effects for every outcome arm)
// ===========================================================================

fn apply(state: &mut ModelState, op: &VfsModelOperation, outcome: &VfsModelOutcome) {
    let eval = evaluate(state, op);
    state.last_terminal_deletions = 0;

    // Failure-path side effects shared by every operation.
    if eval.rid_consumed {
        state.next_rid += 1;
    }
    if eval.object_pair_registered {
        if let VfsModelOperation::InsertHandle { pid, object, .. } = op {
            state.object_pairs.insert((*pid, *object));
        }
    }

    match op {
        VfsModelOperation::SetupProcess { pid } => {
            state.registered_pids.insert(*pid);
            state.predicted.processes.insert(*pid);
            state
                .predicted
                .namespace_bindings
                .insert(*pid, NamespaceId(1));
        }
        VfsModelOperation::CleanupProcess { pid } => {
            if !state.registered_pids.contains(pid) {
                // Unknown pid: live no-op Success; no recorded changes,
                // no receipts (frozen policy).
                return;
            }
            // D3-IF-002/007: pre-cleanup receipt exposure BEFORE the
            // pid-owned sections are deleted.
            let terminal_deliveries = state
                .predicted
                .deliveries
                .values()
                .filter(|rec| rec.state.is_terminal())
                .count() as u64;
            let receipts = TerminalReceiptSet {
                terminal_deliveries,
                delegations_removed: state.predicted.delegations.len() as u64,
                handles_closed: state
                    .predicted
                    .process_handles
                    .get(pid)
                    .map_or(0, |handles| handles.len()) as u64,
            };
            state.predicted.pre_cleanup_receipts.insert(*pid, receipts);
            state.predicted.processes.remove(pid);
            state.predicted.namespace_bindings.remove(pid);
            state.predicted.process_contexts.remove(pid);
            state.predicted.process_creds.remove(pid);
            state.predicted.process_handles.remove(pid);

            // Live mirror — phase 0B: transactional cancellation of
            // every pending delivery the pid participates in (with the
            // stored source pid).
            let pendings: Vec<MappedDeliveryId> = state
                .live_deliveries
                .iter()
                .filter(|(_, d)| {
                    d.state == DeliveryRecordState::Pending
                        && (d.source_pid == *pid || d.target_pid == *pid)
                })
                .map(|(mapped, _)| *mapped)
                .collect();
            for mapped in pendings {
                let (mode, delegation) = {
                    let d = &state.live_deliveries[&mapped];
                    (d.mode, d.delegation)
                };
                match mode {
                    DeliveryMode::Copy => {
                        if let Some(delegation_id) = delegation {
                            state.live_delegations.remove(&delegation_id);
                        }
                        state.live_deliveries.remove(&mapped);
                    }
                    DeliveryMode::Move => {
                        let d = state.live_deliveries.get_mut(&mapped).expect("pending");
                        d.state = DeliveryRecordState::Cancelled;
                        d.source_acked = false;
                        d.target_acked = true;
                    }
                }
            }
            // cleanup_terminal_receipts(pid): the SOP-006/007 deletion
            // rule (exact receipt-deletion count is the VAL-INV-035
            // observation anchor).
            let mut deleted = 0u64;
            let mut removals = Vec::new();
            for (mapped, d) in state.live_deliveries.iter_mut() {
                let remove = match (d.mode, d.state) {
                    (DeliveryMode::Copy, DeliveryRecordState::Claimed) => d.target_pid == *pid,
                    (DeliveryMode::Move, DeliveryRecordState::Claimed) => {
                        if d.source_pid == *pid {
                            d.source_acked = true;
                        }
                        if d.target_pid == *pid {
                            d.target_acked = true;
                        }
                        (d.source_pid == *pid || d.target_pid == *pid)
                            && d.source_acked
                            && d.target_acked
                    }
                    (DeliveryMode::Move, DeliveryRecordState::Cancelled) => d.source_pid == *pid,
                    _ => false,
                };
                if remove {
                    removals.push(*mapped);
                    deleted += 1;
                }
            }
            for mapped in removals {
                state.live_deliveries.remove(&mapped);
            }
            state.last_terminal_deletions = deleted;

            // Phase 1 / 2: revoke source delegations, remove target
            // delegations.
            for d in state.live_delegations.values_mut() {
                if d.source_pid == *pid {
                    d.state = LiveDelegationState::Revoked;
                }
            }
            let target_dels: Vec<u64> = state
                .live_delegations
                .iter()
                .filter(|(_, d)| d.target_pid == *pid)
                .map(|(id, _)| *id)
                .collect();
            for id in target_dels {
                state.live_delegations.remove(&id);
            }
            // Phase 3: close every live OFT entry owned by the pid.
            state.oft_entries.retain(|_, entry| entry.owner != *pid);
            // Replay safety: claimed deliveries whose target entry was
            // just closed can never replay (IER-2 guard).
            for d in state.live_deliveries.values_mut() {
                if d.state == DeliveryRecordState::Claimed && d.target_pid == *pid {
                    d.replay_safe = false;
                }
            }
            // D4 retirement obligations: handle keys, pid map, fd
            // table; security/namespace unbind.
            let keys: Vec<ModelHandleKey> = state
                .handle_owners
                .iter()
                .filter(|(_, owner)| **owner == *pid)
                .map(|(key, _)| *key)
                .collect();
            for key in keys {
                state.handle_owners.remove(&key);
            }
            state.live_bindings.remove(pid);
            state.registered_pids.remove(pid);
            state.fd_counts.remove(pid);
        }
        VfsModelOperation::SetupSecurityContext { label: l } => {
            if *outcome == VfsModelOutcome::Success {
                state.active_labels.insert(*l);
                state.epochs.insert(*l, EpochValue::INITIAL.raw());
                state.ctx_rights.insert(*l, VfsRights::from_raw_truncate(0));
                state.predicted.contexts.insert(*l);
                // D3-IF-003: the context appears together with its
                // initialized epoch (D4-IF-003 tracker mirrors
                // SecurityEpoch::INITIAL).
                state
                    .predicted
                    .context_epochs
                    .insert(*l, EpochValue::INITIAL);
            }
        }
        VfsModelOperation::RemoveSecurityContext { label: l } => {
            if *outcome == VfsModelOutcome::Success {
                state.active_labels.remove(l);
                state.epochs.remove(l);
                state.ctx_rights.remove(l);
                state.predicted.contexts.remove(l);
                // The D4-IF-003 tracker entry is retired with the
                // context (registry `retire_context`).
                state.predicted.context_epochs.remove(l);
            }
        }
        VfsModelOperation::InsertHandle {
            pid,
            object,
            rights,
        } => {
            if *outcome == VfsModelOutcome::Success {
                let key = state.first_free_handle_key();
                let ctx = state.binding_of(*pid).expect("bound at success");
                state.handle_owners.insert(key, *pid);
                state.oft_entries.insert(
                    key,
                    OftMirror {
                        owner: *pid,
                        rights: *rights,
                        ctx_label: ctx,
                        epoch: state.epoch_of_label(ctx),
                        delegation: None,
                    },
                );
                state
                    .predicted
                    .process_handles
                    .entry(*pid)
                    .or_default()
                    .insert(
                        key,
                        NormalizedHandleEntry {
                            handle: key,
                            rights: *rights,
                            activation: HandleActivation::Active,
                        },
                    );
                *state.fd_counts.entry(*pid).or_insert(0) += 1;
            }
            let _ = object;
        }
        VfsModelOperation::OfferCopy {
            source_pid,
            target_pid,
            source_handle,
            rights,
        }
        | VfsModelOperation::OfferMove {
            source_pid,
            target_pid,
            source_handle,
            rights,
        } => {
            let is_move = matches!(op, VfsModelOperation::OfferMove { .. });
            if let VfsModelOutcome::DeliveryCreated(mapped) = outcome {
                // The lockstep delivery allocator advances on every
                // first-observation mapping (D4-IF-005).
                if mapped.raw() >= state.next_mapped_delivery {
                    state.next_mapped_delivery = mapped.raw() + 1;
                }
                let rid = state.next_rid - 1; // consumed above
                let source_ctx = state.binding_of(*source_pid).expect("bound at success");
                let target_ctx = state.binding_of(*target_pid).expect("bound at success");
                let source_epoch = state.epoch_of_label(source_ctx);
                let target_epoch = state.epoch_of_label(target_ctx);
                state.predicted.deliveries.insert(
                    *mapped,
                    NormalizedDeliveryRecord {
                        mode: if is_move {
                            DeliveryMode::Move
                        } else {
                            DeliveryMode::Copy
                        },
                        state: DeliveryRecordState::Pending,
                        source_terminal_ack: !is_move,
                        target_claim_ack: false,
                        source_epoch: EpochValue::new(source_epoch),
                        target_epoch: EpochValue::new(target_epoch),
                        offer_request_id: RequestId::new(rid),
                    },
                );
                if is_move {
                    if let Some(handles) = state.predicted.process_handles.get_mut(source_pid) {
                        if let Some(entry) = handles.get_mut(source_handle) {
                            entry.activation = HandleActivation::PendingMove;
                        }
                    }
                }
                let delegation = if is_move {
                    None
                } else {
                    let id = state.next_live_delegation;
                    state.next_live_delegation += 1;
                    state.live_delegations.insert(
                        id,
                        LiveDelegationMirror {
                            state: LiveDelegationState::Active,
                            source_pid: *source_pid,
                            target_pid: *target_pid,
                            source_ctx,
                            source_epoch,
                        },
                    );
                    Some(id)
                };
                state.live_deliveries.insert(
                    *mapped,
                    LiveDeliveryMirror {
                        mode: if is_move {
                            DeliveryMode::Move
                        } else {
                            DeliveryMode::Copy
                        },
                        state: DeliveryRecordState::Pending,
                        source_pid: *source_pid,
                        target_pid: *target_pid,
                        source_handle: *source_handle,
                        rights: *rights,
                        source_ctx,
                        target_ctx,
                        source_epoch,
                        target_epoch,
                        delegation,
                        source_acked: !is_move,
                        target_acked: false,
                        claimed_key: None,
                        replay_safe: false,
                    },
                );
            }
        }
        VfsModelOperation::ClaimDelivery {
            target_pid,
            delivery,
        } => {
            if let VfsModelOutcome::HandleClaimed(key) = outcome {
                let was_pending = state
                    .live_deliveries
                    .get(delivery)
                    .map(|d| d.state == DeliveryRecordState::Pending)
                    .unwrap_or(false);
                let (mode, source_handle, rights, delegation) = {
                    let d = &state.live_deliveries[delivery];
                    (d.mode, d.source_handle, d.rights, d.delegation)
                };
                if was_pending {
                    let ctx = state.binding_of(*target_pid).expect("bound at success");
                    let target_epoch = state.live_deliveries[delivery].target_epoch;
                    state.handle_owners.insert(*key, *target_pid);
                    state.oft_entries.insert(
                        *key,
                        OftMirror {
                            owner: *target_pid,
                            rights,
                            ctx_label: ctx,
                            epoch: target_epoch,
                            delegation,
                        },
                    );
                    if mode == DeliveryMode::Move {
                        // The live source entry is consumed by the claim
                        // commit; the registry key remains bound (the
                        // adapter never retires it at claim).
                        state.oft_entries.remove(&source_handle);
                    }
                    let d = state.live_deliveries.get_mut(delivery).expect("present");
                    d.claimed_key = Some(*key);
                    d.replay_safe = true;
                }
                let d = state.live_deliveries.get_mut(delivery).expect("present");
                d.state = DeliveryRecordState::Claimed;
                let record = state
                    .predicted
                    .deliveries
                    .get_mut(delivery)
                    .expect("recorded");
                record.state = DeliveryRecordState::Claimed;
                // Canonical live behavior: the claim reply's `mode`
                // field carries the claimed handle's FileMode
                // (`S_IRWXU` under the fixture), which never equals
                // `VFS_HANDLE_DELIVERY_MODE_COPY`, so the recorded ack
                // pair is (false, false) on every claim commit
                // regardless of the delivery mode.
                record.source_terminal_ack = false;
                record.target_claim_ack = false;
                state
                    .predicted
                    .process_handles
                    .entry(*target_pid)
                    .or_default()
                    .insert(
                        *key,
                        NormalizedHandleEntry {
                            handle: *key,
                            rights,
                            activation: HandleActivation::Active,
                        },
                    );
            }
        }
        VfsModelOperation::CancelDelivery {
            source_pid,
            delivery,
        } => {
            if *outcome == VfsModelOutcome::Success {
                let record = state
                    .predicted
                    .deliveries
                    .get_mut(delivery)
                    .expect("recorded");
                let was_move = record.mode == DeliveryMode::Move;
                record.state = DeliveryRecordState::Cancelled;
                if was_move {
                    // D3-IF-006: restore the deterministic smallest
                    // pending-move key of the source pid.
                    if let Some(handles) = state.predicted.process_handles.get_mut(source_pid) {
                        if let Some((_, entry)) = handles
                            .iter_mut()
                            .find(|(_, entry)| entry.activation == HandleActivation::PendingMove)
                        {
                            entry.activation = HandleActivation::Active;
                        }
                    }
                    let d = state.live_deliveries.get_mut(delivery).expect("present");
                    d.state = DeliveryRecordState::Cancelled;
                    d.source_acked = false;
                    d.target_acked = true;
                } else {
                    let delegation = state
                        .live_deliveries
                        .remove(delivery)
                        .expect("present")
                        .delegation;
                    if let Some(delegation_id) = delegation {
                        state.live_delegations.remove(&delegation_id);
                    }
                }
            }
        }
        VfsModelOperation::BindProcessContext { pid, label: l } => {
            if *outcome == VfsModelOutcome::Success {
                state.live_bindings.insert(*pid, *l);
                state.predicted.process_contexts.insert(*pid, *l);
                state.predicted.contexts.insert(*l);
            }
        }
        VfsModelOperation::SetProcessCreds { pid, rights } => {
            if *outcome == VfsModelOutcome::Success {
                let bound = state.binding_of(*pid).expect("bound at success");
                state.ctx_rights.insert(bound, *rights);
                // D3-IF-008 / SSC-011: context-scoped propagation to
                // every aliased pid.
                let aliased: Vec<ModelProcessId> = state
                    .predicted
                    .process_contexts
                    .iter()
                    .filter(|(_, bound_label)| **bound_label == bound)
                    .map(|(aliased_pid, _)| *aliased_pid)
                    .collect();
                for aliased_pid in aliased {
                    state
                        .predicted
                        .process_creds
                        .insert(aliased_pid, NormalizedProcessCreds { rights: *rights });
                }
            }
        }
        VfsModelOperation::RevokeContextEpoch { label: l } => {
            if *outcome == VfsModelOutcome::Success {
                let epoch = state.epochs.get_mut(l).expect("initialized at setup");
                *epoch += 1;
                // The `context_epochs` section derives from the
                // authoritative D4-IF-003 tracker (D3-IF-009).
                state
                    .predicted
                    .context_epochs
                    .insert(*l, EpochValue::new(*epoch));
            }
        }
    }
}

// ===========================================================================
// The ReferenceStateMachine (StateMachineModel over the generic
// foundation) — the differential tester's model half
// ===========================================================================

/// The canonical reference model for the twelve `VfsModelOperation`s.
/// All state lives in `ModelState` (the runner holds it); the model
/// itself is stateless.
struct VfsReferenceModel;

impl StateMachineModel for VfsReferenceModel {
    type Operation = VfsModelOperation;
    type State = ModelState;
    type Outcome = VfsModelOutcome;

    fn initial_state() -> Self::State {
        ModelState::initial()
    }

    fn available_actions(
        &self,
        state: &Self::State,
        _gen: &mut DeterministicGenerator,
    ) -> Vec<ModelAction<Self::Operation, Self::Outcome>> {
        enumerate_valid_actions(state)
            .into_iter()
            .map(|operation| {
                let expectation = Expectation::Exact(evaluate(state, &operation).outcome);
                let kind = if matches!(
                    operation,
                    VfsModelOperation::SetupProcess { .. }
                        | VfsModelOperation::CleanupProcess { .. }
                        | VfsModelOperation::SetupSecurityContext { .. }
                        | VfsModelOperation::RemoveSecurityContext { .. }
                ) {
                    ActionKind::Setup
                } else {
                    ActionKind::Api
                };
                ModelAction {
                    actor: ACTOR,
                    operation,
                    kind,
                    expectation,
                }
            })
            .collect()
    }

    fn next_state(
        &self,
        state: &mut Self::State,
        action: &ModelAction<Self::Operation, Self::Outcome>,
        outcome: &Self::Outcome,
    ) {
        apply(state, &action.operation, outcome);
    }
}

/// The valid-action menu at a mirror state: every enumerated operation
/// is structurally safe (no panics, no FATAL arms) and its outcome is
/// exactly predictable. PID registrations and label allocations are
/// respected by construction (a `SetupSecurityContext` is only offered
/// for inactive labels — the adapter panics on a duplicate live label
/// recording, so the generator must never emit one).
fn enumerate_valid_actions(state: &ModelState) -> Vec<VfsModelOperation> {
    let mut ops: Vec<VfsModelOperation> = Vec::new();
    for &p in &PID_POOL {
        ops.push(VfsModelOperation::SetupProcess { pid: pid(p) });
        ops.push(VfsModelOperation::CleanupProcess { pid: pid(p) });
    }
    for &l in &LABEL_POOL {
        if !state.label_active(label(l)) {
            ops.push(VfsModelOperation::SetupSecurityContext { label: label(l) });
        }
        ops.push(VfsModelOperation::RemoveSecurityContext { label: label(l) });
        ops.push(VfsModelOperation::RevokeContextEpoch { label: label(l) });
    }
    for &p in &PID_POOL {
        for &l in &LABEL_POOL {
            ops.push(VfsModelOperation::BindProcessContext {
                pid: pid(p),
                label: label(l),
            });
        }
    }
    for &p in &PID_POOL {
        for rights in creds_pool() {
            ops.push(VfsModelOperation::SetProcessCreds {
                pid: pid(p),
                rights,
            });
        }
    }
    for &p in &PID_POOL {
        for &o in &OBJECT_POOL {
            for rights in insert_rights_pool() {
                ops.push(VfsModelOperation::InsertHandle {
                    pid: pid(p),
                    object: ModelObjectId::new(o),
                    rights,
                });
            }
        }
    }
    // Offers over the currently registered handle keys (bounded to keep
    // the menu compact).
    let handle_keys: Vec<ModelHandleKey> = state.handle_owners.keys().copied().take(3).collect();
    for &source in &PID_POOL {
        for &target in &PID_POOL {
            for &handle in &handle_keys {
                for rights in offer_rights_pool() {
                    ops.push(VfsModelOperation::OfferCopy {
                        source_pid: pid(source),
                        target_pid: pid(target),
                        source_handle: handle,
                        rights,
                    });
                    ops.push(VfsModelOperation::OfferMove {
                        source_pid: pid(source),
                        target_pid: pid(target),
                        source_handle: handle,
                        rights,
                    });
                }
            }
        }
    }
    // Claims and cancellations over every delivery the scenario has
    // produced (including stale live records — NotFound-class arms).
    for mapped_raw in 1..state.next_mapped_delivery {
        let mapped = MappedDeliveryId::new(mapped_raw);
        match state.live_deliveries.get(&mapped) {
            Some(live) => {
                let claim_allowed = live.state == DeliveryRecordState::Pending
                    || (live.state == DeliveryRecordState::Claimed && live.replay_safe);
                if claim_allowed {
                    ops.push(VfsModelOperation::ClaimDelivery {
                        target_pid: live.target_pid,
                        delivery: mapped,
                    });
                }
                // Wrong-target claim: always NotFound-class, never a
                // replay (the record target check precedes it).
                let wrong_target = pid((live.target_pid.raw() % 3) + 1);
                if wrong_target != live.target_pid {
                    ops.push(VfsModelOperation::ClaimDelivery {
                        target_pid: wrong_target,
                        delivery: mapped,
                    });
                }
                ops.push(VfsModelOperation::CancelDelivery {
                    source_pid: live.source_pid,
                    delivery: mapped,
                });
                let wrong_source = pid((live.source_pid.raw() % 3) + 1);
                if wrong_source != live.source_pid {
                    ops.push(VfsModelOperation::CancelDelivery {
                        source_pid: wrong_source,
                        delivery: mapped,
                    });
                }
            }
            None => {
                ops.push(VfsModelOperation::ClaimDelivery {
                    target_pid: pid(1),
                    delivery: mapped,
                });
                ops.push(VfsModelOperation::CancelDelivery {
                    source_pid: pid(1),
                    delivery: mapped,
                });
            }
        }
    }
    ops
}

// ===========================================================================
// VAL-INV-035 invariant: pre-cleanup receipt exposure
// ===========================================================================

/// Receipt-exposure invariant over the generic foundation observation:
/// a committed cleanup of a registered pid MUST expose the exact
/// pre-cleanup receipt set computed from the pre-operation snapshot; a
/// cleanup of an unknown pid MUST NOT add receipts.
struct CleanupReceiptInvariant;

impl InvariantSet<VfsModelOperation, VfsModelOutcome, NormalizedVfsSnapshot>
    for CleanupReceiptInvariant
{
    fn check(
        &self,
        obs: &StepObservation<'_, VfsModelOperation, VfsModelOutcome, NormalizedVfsSnapshot>,
        output: &mut Vec<Violation>,
    ) {
        let VfsModelOperation::CleanupProcess { pid } = obs.operation else {
            return;
        };
        if !obs.outcome.is_success_form() {
            return;
        }
        if obs.before.processes.contains(pid) {
            let expected = TerminalReceiptSet {
                terminal_deliveries: obs
                    .before
                    .deliveries
                    .values()
                    .filter(|rec| rec.state.is_terminal())
                    .count() as u64,
                delegations_removed: obs.before.delegations.len() as u64,
                handles_closed: obs
                    .before
                    .process_handles
                    .get(pid)
                    .map_or(0, |handles| handles.len()) as u64,
            };
            match obs.after.pre_cleanup_receipts.get(pid) {
                Some(receipts) if *receipts == expected => {}
                Some(receipts) => output.push(Violation::new(
                    InvariantId::new("VAL-INV-035-RECEIPT-CONTENT"),
                    obs.step,
                    ViolationCategory::StateMismatch,
                    std::format!("receipt mismatch: {receipts:?} != {expected:?}"),
                )),
                None => output.push(Violation::new(
                    InvariantId::new("VAL-INV-035-RECEIPT-MISSING"),
                    obs.step,
                    ViolationCategory::StateMismatch,
                    std::format!("pre-cleanup receipts missing for {pid:?}"),
                )),
            }
        } else if obs.after.pre_cleanup_receipts.get(pid)
            != obs.before.pre_cleanup_receipts.get(pid)
        {
            output.push(Violation::new(
                InvariantId::new("VAL-INV-035-RECEIPT-NOOP"),
                obs.step,
                ViolationCategory::StateMismatch,
                std::format!("unknown-pid cleanup altered receipts for {pid:?}"),
            ));
        }
    }
}

// ===========================================================================
// Test 1 — the generic-foundation differential runner (seeded)
// ===========================================================================

#[test]
fn differential_state_machine_runner_seeded() {
    for seed in 1..=8u64 {
        let mut invariants = CompositeInvariantSet::new();
        invariants.add(CleanupReceiptInvariant);
        let mut runner = StateMachineRunner {
            model: VfsReferenceModel,
            sut: VfsScenarioHarness::new(RealVfsAdapter::new(config())),
            invariants,
        };
        let report = runner.run(seed, 75, true);
        assert_eq!(
            report.steps.len(),
            75,
            "seed {seed}: the valid-action menu is never empty"
        );
        for step in &report.steps {
            assert!(
                step.is_valid(),
                "seed {seed} step {}: violations {:?} (op {:?}, outcome {:?})",
                step.step,
                step.violations,
                step.operation,
                step.outcome
            );
            // RAC-OUT-02 witness: Unsupported is never produced.
            assert!(
                !step.outcome.is_contractually_never_produced(),
                "seed {seed} step {}: Unsupported appeared",
                step.step
            );
        }
    }
}

// ===========================================================================
// Test 2 — proptest differential matrix (hundreds of randomized steps)
// ===========================================================================

/// One interpreted differential run: every generated tag is resolved
/// against the current mirror state into a valid operation (respecting
/// PID registrations and label allocations), applied to the live
/// adapter, and checked for exact outcome, structural snapshot equality
/// and digest equality (D3-IF-010). Returns the number of executed
/// steps and the SOP-006/007/009 precision verdicts.
fn run_interpreted_differential(tags: &[u16]) -> Result<(usize, usize), String> {
    let mut adapter = RealVfsAdapter::new(config());
    let mut state = ModelState::initial();
    let mut sop_checks = 0usize;

    for &tag in tags {
        let menu = enumerate_valid_actions(&state);
        let op = menu[(tag as usize) % menu.len()].clone();
        let expected = evaluate(&state, &op).outcome;

        // VAL-INV-035 pre-observation: was this a registered-pid
        // cleanup? The SOP trigger counts must match the generated
        // step exactly.
        let cleanup_expectation = match &op {
            VfsModelOperation::CleanupProcess { pid } => {
                Some((state.registered_pids.contains(pid), state.predicted.clone()))
            }
            _ => None,
        };

        let actual = adapter.dispatch(ACTOR, &op);
        if actual != expected {
            return Err(std::format!(
                "outcome divergence: op={op:?} expected={expected:?} actual={actual:?}"
            ));
        }
        apply(&mut state, &op, &actual);

        // DifferentialCheck: strict structural equality…
        let snapshot = adapter.current_snapshot();
        if state.predicted != snapshot {
            return Err(std::format!(
                "snapshot divergence after op={op:?}\nmodel={:#?}\nlive={:#?}",
                state.predicted,
                snapshot
            ));
        }
        // …including digest equality (D3-IF-010).
        if state.predicted.digest() != snapshot.digest() {
            return Err(std::format!("digest divergence after op={op:?}"));
        }

        // VAL-INV-035: SOP-006/007/009 fire precisely per the
        // generated step.
        if let Some((was_registered, _pre)) = cleanup_expectation {
            if actual == VfsModelOutcome::Success && was_registered {
                let events = adapter.last_events();
                let sop006 = events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            HookEvent::Observation {
                                point: HookPoint::Sop006PreDeleteTerminalReceipt,
                                ..
                            }
                        )
                    })
                    .count();
                let sop007 = events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            HookEvent::Observation {
                                point: HookPoint::Sop007PostAckDeletion,
                                ..
                            }
                        )
                    })
                    .count();
                let sop009 = events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            HookEvent::Observation {
                                point: HookPoint::Sop009PostCleanupBarrier,
                                ..
                            }
                        )
                    })
                    .count();
                let expected_deletions = state.last_terminal_deletions as usize;
                if sop009 != 1 || sop006 != expected_deletions || sop007 != expected_deletions {
                    return Err(std::format!(
                        "SOP precision broken: sop006={sop006} sop007={sop007} sop009={sop009} \
                         expected deletions={expected_deletions}"
                    ));
                }
                sop_checks += 1;
            }
        }
    }
    Ok((tags.len(), sop_checks))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// The property matrix: arbitrary valid operation sequences drive
    /// the differential tester; every step asserts exact outcome
    /// equality, structural snapshot equality and digest equality.
    #[test]
    fn proptest_differential_random_operation_sequences(
        tags in prop::collection::vec(any::<u16>(), 12..40)
    ) {
        let (steps, _sop) = run_interpreted_differential(&tags)
            .map_err(|message| TestCaseError::fail(message))?;
        prop_assert!(steps >= 12);
    }
}

// ===========================================================================
// Test 3 — deterministic digest witness (RAC-DET-01)
// ===========================================================================

#[test]
fn differential_digest_witness_fixed_walk() {
    // A fixed tag walk executed twice over identically constructed
    // adapters: identical digest sequences, and the model-predicted
    // digest equals the live digest at every step.
    let tags: Vec<u16> = (0..60u16).map(|i| i.wrapping_mul(251)).collect();
    let walk = |tags: &[u16]| {
        let mut adapter = RealVfsAdapter::new(config());
        let mut state = ModelState::initial();
        let mut digests = Vec::new();
        for &tag in tags {
            let menu = enumerate_valid_actions(&state);
            let op = menu[(tag as usize) % menu.len()].clone();
            let outcome = adapter.dispatch(ACTOR, &op);
            assert_eq!(outcome, evaluate(&state, &op).outcome);
            apply(&mut state, &op, &outcome);
            let snapshot = adapter.current_snapshot();
            assert_eq!(state.predicted.digest(), snapshot.digest());
            digests.push(snapshot.digest());
        }
        digests
    };
    assert_eq!(walk(&tags), walk(&tags));
}

// ===========================================================================
// Test 4 — metamorphic fault matrix over all twelve operations
// ===========================================================================

/// Build the deterministic base scenario used by the fault matrix:
/// three registered pids, three contexts (label 3 active but
/// unreferenced), credentials, two source handles, one pending Copy
/// delivery (pid1 -> pid2) and one pending Move delivery (pid1 ->
/// pid2). Returns the adapter plus the two handle keys and mapped
/// delivery ids.
fn build_fault_matrix_base() -> (RealVfsAdapter, [ModelHandleKey; 2], [MappedDeliveryId; 2]) {
    let mut adapter = RealVfsAdapter::new(config());
    let mut state = ModelState::initial();
    let dispatch = |adapter: &mut RealVfsAdapter, state: &mut ModelState, op: VfsModelOperation| {
        let expected = evaluate(state, &op).outcome;
        let actual = adapter.dispatch(ACTOR, &op);
        assert_eq!(actual, expected, "base scenario step diverged: {op:?}");
        apply(state, &op, &actual);
        actual
    };
    for p in PID_POOL {
        dispatch(
            &mut adapter,
            &mut state,
            VfsModelOperation::SetupProcess { pid: pid(p) },
        );
    }
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetupSecurityContext { label: label(1) },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetupSecurityContext { label: label(2) },
    );
    // Label 3 stays active but unreferenced so the fault matrix can
    // campaign `RemoveSecurityContext` over a committing baseline.
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetupSecurityContext { label: label(3) },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::BindProcessContext {
            pid: pid(1),
            label: label(1),
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::BindProcessContext {
            pid: pid(2),
            label: label(2),
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetProcessCreds {
            pid: pid(1),
            rights: VfsRights::ALL,
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetProcessCreds {
            pid: pid(2),
            rights: VfsRights::ALL,
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::InsertHandle {
            pid: pid(1),
            object: ModelObjectId::new(7),
            rights: VfsRights::ALL,
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::InsertHandle {
            pid: pid(1),
            object: ModelObjectId::new(8),
            rights: VfsRights::ALL,
        },
    );
    let keys: [ModelHandleKey; 2] = [ModelHandleKey::new(1), ModelHandleKey::new(2)];
    let copy_outcome = dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::OfferCopy {
            source_pid: pid(1),
            target_pid: pid(2),
            source_handle: keys[0],
            rights: VfsRights::READ_DATA,
        },
    );
    let move_outcome = dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::OfferMove {
            source_pid: pid(1),
            target_pid: pid(2),
            source_handle: keys[1],
            rights: VfsRights::READ_DATA,
        },
    );
    let VfsModelOutcome::DeliveryCreated(d1) = copy_outcome else {
        panic!("expected DeliveryCreated");
    };
    let VfsModelOutcome::DeliveryCreated(d2) = move_outcome else {
        panic!("expected DeliveryCreated");
    };
    (adapter, keys, [d1, d2])
}

#[test]
fn metamorphic_fault_matrix_covers_all_five_fault_points() {
    // The campaigns clone the whole SUT repeatedly; run on an enlarged
    // stack (this environment executes tests with a small main-thread
    // stack — same harness constraint as the Phase 2 campaign tests).
    let result = std::thread::Builder::new()
        .name("fault-matrix".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let (adapter, keys, deliveries) = build_fault_matrix_base();

            // PART A — full canonical `FaultCampaign`s.
            //
            // These eight operations sustain the complete observed
            // fault surface under the frozen adapter: every injected
            // occurrence maps to a deterministic rollback (pre-commit)
            // or a reconciled commit (post-commit). Each operation
            // COMMITS at the base state (the post-commit
            // reconciliation check requires a state-changing
            // baseline). `CleanupProcess` campaigns pid(3), which
            // holds no pending deliveries: a cleanup whose pid
            // participates in pending deliveries exposes the inner
            // cancel-path checkpoints (FP-VFS-002/003 tagged
            // CancelCopy/CancelMove) whose injected failures surface
            // as unrecoverable cancellation failures — the frozen
            // adapter aborts on that condition by design
            // (CleanupFailureBarrier).
            let ops: [VfsModelOperation; 8] = [
                VfsModelOperation::SetupProcess { pid: pid(4) },
                VfsModelOperation::CleanupProcess { pid: pid(3) },
                VfsModelOperation::InsertHandle {
                    pid: pid(2),
                    object: ModelObjectId::new(9),
                    rights: VfsRights::ALL,
                },
                VfsModelOperation::OfferCopy {
                    source_pid: pid(1),
                    target_pid: pid(2),
                    source_handle: keys[0],
                    rights: VfsRights::READ_DATA,
                },
                // key[1] already carries the pending Move delivery of
                // the base scenario (AlreadyExists would not commit).
                VfsModelOperation::OfferMove {
                    source_pid: pid(1),
                    target_pid: pid(2),
                    source_handle: keys[0],
                    rights: VfsRights::READ_DATA,
                },
                VfsModelOperation::BindProcessContext {
                    pid: pid(3),
                    label: label(2),
                },
                // pid(2) already holds ALL at the base; a distinct
                // rights value guarantees a state-changing baseline.
                VfsModelOperation::SetProcessCreds {
                    pid: pid(2),
                    rights: VfsRights::READ_DATA,
                },
                VfsModelOperation::RevokeContextEpoch { label: label(1) },
            ];

            let mut injected_points: BTreeSet<String> = BTreeSet::new();
            let mut total_rollbacks = 0usize;
            for op in &ops {
                // The campaign runs entirely over clones of the base
                // harness; the base itself is never mutated.
                let campaign = FaultCampaign::new(VfsScenarioHarness::new(adapter.clone()));
                let report = campaign.run_operation(ACTOR, op);
                assert!(
                    report.violations.is_empty(),
                    "fault campaign violations for {op:?}: {:?}",
                    report.violations
                );
                assert!(
                    !report.injected_faults.is_empty(),
                    "no fault points observed for {op:?}"
                );
                assert!(
                    report.successful_rollbacks >= 1,
                    "no clean rollback/reconciliation for {op:?}"
                );
                total_rollbacks += report.successful_rollbacks;
                for fault in &report.injected_faults {
                    injected_points.insert(fault.point.name.clone());
                }
            }

            // PART B — the abort-on-InternalError envelope.
            //
            // The remaining four operations map an injected live
            // `InternalError` (the FP-VFS-002/003 rollback surfaces of
            // `create_shared_context`, `remove_security_context` and
            // the claim/cancel cross-link checks) to frozen
            // FATAL-INFRASTRUCTURE / IER-2 aborts: a full campaign
            // cannot fault those internal points without tripping the
            // deliberate abort. Their metamorphic obligation is
            // discharged at the two adapter-sustained fault points:
            // FP-VFS-001 (abort before any live mutation: exact
            // rollback) and FP-VFS-005 (the snapshot window may only
            // postpone, never alter: reconciled commit).
            let envelope_ops: [VfsModelOperation; 4] = [
                VfsModelOperation::SetupSecurityContext { label: label(4) },
                VfsModelOperation::RemoveSecurityContext { label: label(3) },
                VfsModelOperation::ClaimDelivery {
                    target_pid: pid(2),
                    delivery: deliveries[0],
                },
                VfsModelOperation::CancelDelivery {
                    source_pid: pid(1),
                    delivery: deliveries[1],
                },
            ];
            for op in &envelope_ops {
                let initial = adapter.current_snapshot();

                // The committing baseline.
                let mut baseline = adapter.clone();
                let baseline_outcome = baseline.dispatch(ACTOR, op);
                let baseline_snapshot = baseline.current_snapshot();
                assert_ne!(
                    baseline_snapshot, initial,
                    "envelope baseline must commit: {op:?}"
                );

                // FP-VFS-001 occ 1: abort before any live mutation —
                // exact rollback.
                let mut pre_request = adapter.clone();
                let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
                    point: FaultPointId::pre_commit("BEFORE_REQUEST"),
                    occurrence: 1,
                });
                let outcome = pre_request.dispatch_with_faults(ACTOR, op, Some(&mut ctrl));
                assert_eq!(
                    outcome,
                    VfsModelOutcome::InternalError,
                    "FP-VFS-001 must abort the dispatch: {op:?}"
                );
                assert_eq!(
                    pre_request.current_snapshot(),
                    initial,
                    "FP-VFS-001 left dirty state: {op:?}"
                );
                assert_eq!(ctrl.injected_faults.len(), 1);
                injected_points.insert(ctrl.injected_faults[0].point.name.clone());
                total_rollbacks += 1;

                // FP-VFS-005 occ 1: the snapshot window may postpone
                // the digest capture, never alter the committed state.
                let mut snapshot_window = adapter.clone();
                let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
                    point: FaultPointId::post_commit("AFTER_RESPONSE_BEFORE_SNAPSHOT"),
                    occurrence: 1,
                });
                let outcome = snapshot_window.dispatch_with_faults(ACTOR, op, Some(&mut ctrl));
                assert_eq!(
                    outcome, baseline_outcome,
                    "FP-VFS-005 altered the outcome: {op:?}"
                );
                assert_eq!(
                    snapshot_window.current_snapshot(),
                    baseline_snapshot,
                    "FP-VFS-005 altered the committed state: {op:?}"
                );
                assert_eq!(ctrl.injected_faults.len(), 1);
                injected_points.insert(ctrl.injected_faults[0].point.name.clone());
                total_rollbacks += 1;
            }

            assert!(
                total_rollbacks >= 16,
                "expected clean rollback/reconciliation per fault injection"
            );
            // FP-VFS-001..005: the exhaustive canonical catalogue —
            // every point was injected and verified somewhere across
            // the twelve operations.
            for canonical in [
                "BEFORE_REQUEST",
                "AFTER_ADMISSION_BEFORE_MUTATION",
                "AFTER_FIRST_MUTATION_BEFORE_COMMIT",
                "AFTER_COMMIT_BEFORE_RESPONSE",
                "AFTER_RESPONSE_BEFORE_SNAPSHOT",
            ] {
                assert!(
                    injected_points.contains(canonical),
                    "canonical fault point {canonical} never injected; observed {injected_points:?}"
                );
            }
            injected_points.len()
        })
        .expect("spawn fault-matrix thread")
        .join();
    let point_count = result.expect("fault-matrix thread panicked");
    // Only the five canonical points exist (RAC-FLT-01 exhaustive
    // catalogue).
    assert_eq!(point_count, 5, "non-canonical fault points appeared");
}

// ===========================================================================
// Test 5 — randomized metamorphic fault campaigns (proptest)
// ===========================================================================

/// Whether the operation is a valid full-`FaultCampaign` target: it
/// must commit at the baseline (the campaign's post-commit
/// reconciliation check requires `after != initial`), AND its whole
/// observed fault surface must be sustained by the frozen adapter:
///
/// - `SetupSecurityContext` / `RemoveSecurityContext` /
///   `ClaimDelivery` / `CancelDelivery` map injected live
///   `InternalError`s (the FP-VFS-002/003 rollback surfaces) to
///   frozen FATAL-INFRASTRUCTURE / IER-2 aborts; they are campaigned
///   only at the adapter-sustained points by the fault-matrix Part B;
/// - a `CleanupProcess` whose pid participates in a pending delivery
///   exposes the inner cancel-path checkpoints (FP-VFS-002/003 tagged
///   CancelCopy/CancelMove) whose injected failures become
///   unrecoverable cancellation failures (CleanupFailureBarrier).
fn campaignable_commit(state: &ModelState, op: &VfsModelOperation) -> bool {
    let eval = evaluate(state, op);
    match (&eval.outcome, op) {
        (
            VfsModelOutcome::DeliveryCreated(_),
            VfsModelOperation::OfferCopy { .. } | VfsModelOperation::OfferMove { .. },
        ) => true,
        (VfsModelOutcome::Success, VfsModelOperation::CleanupProcess { pid }) => {
            state.registered_pids.contains(pid)
                && !state.live_deliveries.values().any(|d| {
                    d.state == DeliveryRecordState::Pending
                        && (d.source_pid == *pid || d.target_pid == *pid)
                })
        }
        (VfsModelOutcome::Success, VfsModelOperation::SetupProcess { pid }) => {
            !state.registered_pids.contains(pid)
        }
        (VfsModelOutcome::Success, VfsModelOperation::SetProcessCreds { pid, rights }) => {
            state.creds_of_pid(*pid) != Some(*rights)
        }
        (VfsModelOutcome::Success, VfsModelOperation::BindProcessContext { .. })
        | (VfsModelOutcome::Success, VfsModelOperation::RevokeContextEpoch { .. })
        | (VfsModelOutcome::Success, VfsModelOperation::InsertHandle { .. }) => true,
        _ => false,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// For a randomized scenario prefix, pick a valid operation and run
    /// the canonical `FaultCampaign`: every occurrence of every observed
    /// fault point must roll back exactly (pre-commit) or reconcile to
    /// the committed baseline (post-commit) — no dirty state.
    #[test]
    fn proptest_metamorphic_fault_campaigns(
        prefix in prop::collection::vec(any::<u16>(), 6..16),
        pick in any::<u16>(),
    ) {
        // The adapter holds `Rc`-shared harness state and is not
        // `Send`; scenario walk and campaign both run inside the
        // enlarged-stack thread. The walk is differential-checked at
        // every step; the campaigned operation is drawn only from the
        // campaign-sustainable committing subset of the valid menu
        // (`campaignable_commit`) so the post-commit reconciliation
        // check has a committed baseline and no frozen abort envelope
        // is tripped.
        let result = std::thread::Builder::new()
            .name("proptest-campaign".into())
            .stack_size(64 * 1024 * 1024)
            .spawn(move || {
                let mut adapter = RealVfsAdapter::new(config());
                let mut state = ModelState::initial();
                for &tag in &prefix {
                    let menu = enumerate_valid_actions(&state);
                    let op = menu[(tag as usize) % menu.len()].clone();
                    let outcome = adapter.dispatch(ACTOR, &op);
                    if outcome != evaluate(&state, &op).outcome {
                        return Err(std::format!("prefix divergence at {op:?}"));
                    }
                    apply(&mut state, &op, &outcome);
                }
                let committing: Vec<VfsModelOperation> = enumerate_valid_actions(&state)
                    .into_iter()
                    .filter(|op| campaignable_commit(&state, op))
                    .collect();
                if committing.is_empty() {
                    // No campaign-sustainable committing operation in
                    // this scenario: nothing for the campaign to
                    // prove.
                    return Ok(None);
                }
                let op = committing[(pick as usize) % committing.len()].clone();
                let campaign = FaultCampaign::new(VfsScenarioHarness::new(adapter));
                let report = campaign.run_operation(ACTOR, &op);
                if !report.violations.is_empty() {
                    return Err(std::format!(
                        "campaign violations for {op:?}: {:?}",
                        report.violations
                    ));
                }
                if report.injected_faults.is_empty() {
                    return Err(std::format!("no fault points observed for {op:?}"));
                }
                Ok(Some(report.successful_rollbacks))
            })
            .expect("spawn campaign thread")
            .join();
        match result {
            Ok(Ok(Some(rollbacks))) => prop_assert!(rollbacks >= 1),
            Ok(Ok(None)) => prop_assume!(false),
            Ok(Err(message)) => prop_assert!(false, "{message}"),
            Err(_) => prop_assert!(false, "campaign thread panicked"),
        }
    }
}

// ===========================================================================
// Test 6 — VAL-INV-035 SOP precision over a deterministic lifecycle
// ===========================================================================

#[test]
fn sop_observations_trigger_precisely_per_generated_step() {
    let mut adapter = RealVfsAdapter::new(config());
    let mut state = ModelState::initial();
    let dispatch = |adapter: &mut RealVfsAdapter, state: &mut ModelState, op: VfsModelOperation| {
        let expected = evaluate(state, &op).outcome;
        let actual = adapter.dispatch(ACTOR, &op);
        assert_eq!(actual, expected, "step diverged: {op:?}");
        apply(state, &op, &actual);
        actual
    };

    // Scenario: two pids, two contexts, credentials, a handle, a Copy
    // delivery claimed by the target (terminal receipt).
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetupProcess { pid: pid(1) },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetupProcess { pid: pid(2) },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetupSecurityContext { label: label(1) },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetupSecurityContext { label: label(2) },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::BindProcessContext {
            pid: pid(1),
            label: label(1),
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::BindProcessContext {
            pid: pid(2),
            label: label(2),
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetProcessCreds {
            pid: pid(1),
            rights: VfsRights::ALL,
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::SetProcessCreds {
            pid: pid(2),
            rights: VfsRights::ALL,
        },
    );
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::InsertHandle {
            pid: pid(1),
            object: ModelObjectId::new(7),
            rights: VfsRights::ALL,
        },
    );
    let created = dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::OfferCopy {
            source_pid: pid(1),
            target_pid: pid(2),
            source_handle: ModelHandleKey::new(1),
            rights: VfsRights::READ_DATA,
        },
    );
    let VfsModelOutcome::DeliveryCreated(mapped) = created else {
        panic!("expected DeliveryCreated");
    };
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::ClaimDelivery {
            target_pid: pid(2),
            delivery: mapped,
        },
    );

    // Cleanup of the target: exactly one terminal receipt is deleted
    // (the Claimed Copy delivery) — SOP-006 pre-delete and SOP-007
    // post-delete MUST each fire exactly once, SOP-009 exactly once.
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::CleanupProcess { pid: pid(2) },
    );
    assert_eq!(state.last_terminal_deletions, 1);
    let events = adapter.last_events();
    let count = |point: fn(&HookPoint) -> bool| {
        events
            .iter()
            .filter(|event| match event {
                HookEvent::Observation { point: p, .. } => point(p),
                _ => false,
            })
            .count()
    };
    assert_eq!(
        count(|p| matches!(p, HookPoint::Sop006PreDeleteTerminalReceipt)),
        1,
        "SOP-006 must fire exactly once for the single deleted receipt"
    );
    assert_eq!(
        count(|p| matches!(p, HookPoint::Sop007PostAckDeletion)),
        1,
        "SOP-007 must fire exactly once for the single deletion"
    );
    assert_eq!(
        count(|p| matches!(p, HookPoint::Sop009PostCleanupBarrier)),
        1,
        "SOP-009 must fire exactly once per committed cleanup"
    );

    // Cleanup of pid 1 (no terminal receipts left to delete): SOP-006
    // and SOP-007 MUST NOT fire; SOP-009 still fires exactly once.
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::CleanupProcess { pid: pid(1) },
    );
    let events = adapter.last_events();
    let count = |point: fn(&HookPoint) -> bool| {
        events
            .iter()
            .filter(|event| match event {
                HookEvent::Observation { point: p, .. } => point(p),
                _ => false,
            })
            .count()
    };
    assert_eq!(
        count(|p| matches!(p, HookPoint::Sop006PreDeleteTerminalReceipt)),
        0
    );
    assert_eq!(count(|p| matches!(p, HookPoint::Sop007PostAckDeletion)), 0);
    assert_eq!(
        count(|p| matches!(p, HookPoint::Sop009PostCleanupBarrier)),
        1
    );

    // Unknown-pid cleanup is a live no-op: no SOP-009 barrier (the
    // server cleanup path still emits it — the frozen policy exercises
    // the live no-op; observation surface is the live server's own).
    // The snapshot-differential obligation continues to hold.
    dispatch(
        &mut adapter,
        &mut state,
        VfsModelOperation::CleanupProcess {
            pid: ModelProcessId::new(99),
        },
    );
    assert_eq!(adapter.current_snapshot(), state.predicted);
}

// Suppress the unused-import lint for the fault-injection trait that is
// only exercised through `FaultCampaign` in this file.
#[allow(unused_imports)]
use veridian_fault_injection::FaultInjectableSystem as _;
