//! D4 id-mapping registry: traits (`D4-IF-001..010`) and the deterministic
//! [`D4IdsRegistry`] implementation.
//!
//! All mapping state lives in `BTreeMap`/`BTreeSet` structures so that every
//! iteration order is the canonical ascending order required by D3-IF-010
//! and so that no hash-iteration-order dependence exists (RAC-DET-01).
//!
//! Allocation semantics follow `D4-ALLOCATION-GENERATION-RULES.tsv`
//! verbatim:
//!
//! - checked monotonic arithmetic everywhere; overflow is an error, never a
//!   wrap (D4-AGR-001..005, 009);
//! - lowest-free deterministic fd scan over a per-process slot set, with
//!   positional slot indices forbidden as identity data (D4-AGR-010,
//!   VAL-INV-036);
//! - the fixture/live handle partition is maintained by explicit
//!   reservation disjoint from the live sequence (D4-AGR-013);
//! - every counter re-seeds at the scenario-instance boundary
//!   (D4-AGR-012 reboot-recycle isolation).

use alloc::collections::{BTreeMap, BTreeSet};

use veridian_vfs_proto::fs_mock::MockNodeId;
use veridian_vfs_proto::namespace::NamespaceId;
use veridian_vfs_proto::security::{GroupId, HandleDeliveryId, PrincipalId, SecurityContextId};
use veridian_vfs_proto::types::{FileDescriptor, ProcessId, VfsHandle};

use crate::error::{ContractViolation, ContractViolationKind, MapError};
use crate::identity::{
    EpochValue, MappedDeliveryId, ModelContextLabel, ModelHandleKey, ModelObjectId, ModelProcessId,
    Recording, Registration, RequestId, Reservation, RetirementCount, SeedRecord, StaleVerdict,
};

/// Live per-process fd table capacity (D4-AGR-010: `MAX_FD_COUNT=64`).
pub const MAX_FD_COUNT: usize = 64;

/// D4-IF-001 — pid-map registration and lookup (bidirectional).
pub trait PidMap {
    /// Registers exactly one live process per model process; rebind is
    /// idempotent (RAC-OP-01, SSC-001).
    fn register(
        &mut self,
        model_pid: ModelProcessId,
        live_pid: ProcessId,
    ) -> Result<Registration, ContractViolation>;

    /// Model -> live resolution for request construction.
    fn resolve(&self, model_pid: ModelProcessId) -> Result<ProcessId, MapError>;

    /// Live -> model resolution for snapshot keying.
    fn resolve_model(&self, live_pid: ProcessId) -> Result<ModelProcessId, MapError>;

    /// CleanupProcess retirement; retired mappings are never resurrected.
    fn retire(&mut self, model_pid: ModelProcessId) -> bool;
}

/// D4-IF-002 — security-context mapping with allocation recording.
pub trait SecurityContextMap {
    /// Records the live-allocated context id under the model label after
    /// `create_context` (RAC-OP-03).
    fn record_allocated(
        &mut self,
        model_label: ModelContextLabel,
        live_context_id: SecurityContextId,
    ) -> Result<Recording, ContractViolation>;

    fn resolve_label(&self, model_label: ModelContextLabel) -> Result<SecurityContextId, MapError>;

    /// RemoveSecurityContext retirement (D4-IF-002 retirement obligation).
    fn retire_context(&mut self, model_label: ModelContextLabel) -> bool;
}

/// D4-IF-003 — security-epoch expectation tracker.
pub trait EpochTracker {
    /// Initializes the epoch expectation at context creation
    /// (D4-AGR-002: live epochs start at `SecurityEpoch::INITIAL`).
    fn initialize_epoch(&mut self, model_context: ModelContextLabel) -> EpochValue;

    /// The expected live epoch for the model context;
    /// [`EpochValue::ABSENT`] when the context is unknown or retired.
    fn expected_epoch(&self, model_context: ModelContextLabel) -> EpochValue;

    /// Mirrors a successful live `RevokeContextEpoch` (bump by exactly one;
    /// overflow is `InternalError` per D4-AGR-002, never a wrap).
    fn advance_epoch(&mut self, model_context: ModelContextLabel) -> Result<EpochValue, MapError>;

    /// Stale-holder verdict; the scope-dependent translation lives in
    /// [`crate::stale::StaleHandleMap`] (D4-SHM-004/005).
    fn check_holder(
        &self,
        model_context: ModelContextLabel,
        presented_epoch: EpochValue,
    ) -> StaleVerdict;
}

/// D4-IF-004 — handle-map resolution with fixture partition.
pub trait HandleMap {
    /// Model -> live handle resolution for offer scopes; unmapped handles
    /// translate per D4-SHM-006 (`BadHandleMapping`).
    fn resolve(&self, handle_key: ModelHandleKey) -> Result<VfsHandle, MapError>;

    /// Records a fixture handle reservation at InsertHandle before any live
    /// allocation (D4-AGR-013 fixture/live partition).
    fn reserve_fixture(
        &mut self,
        pid: ModelProcessId,
        handle_value: VfsHandle,
    ) -> Result<Reservation, ContractViolation>;
}

/// D4-IF-005 — delivery-id lockstep recorder.
pub trait DeliveryMap {
    /// Live -> model recording at `DeliveryCreated`; one increment per
    /// successful offer; model and live counters advance in lockstep
    /// (D4-AGR-004).
    fn record_delivery(&mut self, live_delivery_id: HandleDeliveryId) -> MappedDeliveryId;

    /// Model -> live lookup at Claim/Cancel/Observed/Ack.
    fn resolve(&self, mapped_id: MappedDeliveryId) -> Result<HandleDeliveryId, MapError>;

    /// Retirement at terminal acknowledgement, CancelDelivery or
    /// CleanupProcess; ids are never re-allocated.
    fn retire_delivery(&mut self, mapped_id: MappedDeliveryId) -> bool;
}

/// D4-IF-006 — deterministic fd allocation (adapter-owned; the model never
/// sees fds, D4-IDM-006).
pub trait FdAllocator {
    /// Allocates the lowest free fd slot in deterministic lowest-free order
    /// (D4-AGR-010). Table exhaustion is contractually unreachable under
    /// scenario bounds (test TMO-1); see [`FdAllocator::try_allocate_lowest_free`].
    fn allocate_lowest_free(&mut self, pid: ModelProcessId) -> FileDescriptor;

    /// Checked form of [`FdAllocator::allocate_lowest_free`] returning the
    /// exhaustion condition instead of treating it as unreachable.
    fn try_allocate_lowest_free(
        &mut self,
        pid: ModelProcessId,
    ) -> Result<FileDescriptor, FdTableExhausted>;

    /// CleanupProcess retirement of every fd owned by the pid.
    fn retire_all(&mut self, pid: ModelProcessId) -> RetirementCount;
}

/// Per-process fd table exhaustion at `MAX_FD_COUNT` (live
/// `TooManyOpenFiles`; scenario-generation violation per the frozen
/// OUTCOME-ERROR-MAPPING row, not an implementation divergence).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FdTableExhausted {
    pub pid: ModelProcessId,
}

/// D4-IF-007 — request-id allocator configuration.
pub trait RequestAllocator {
    /// Returns the current id then advances by one; the `u64::MAX` guard
    /// errors before any advance and no id is produced past the guard
    /// (D4-AGR-009, D4-SHM-011).
    fn next_rid(&mut self) -> Result<RequestId, MapError>;

    /// The initial seed enters through the D4 allocator configuration; the
    /// `#[cfg(test)]` `VfsClient::set_next_request_id` is source evidence
    /// only and MUST NOT be cited as the production interface (RAC-DET-02).
    fn configure_seed(&mut self, deterministic_seed: u64) -> SeedRecord;
}

/// D4-IF-010 — object identity registry (`IdsRegistry`).
pub trait ObjectIdentityRegistry {
    /// `ids.resolve_object(model_object)` before any write; fails closed
    /// with `NotFoundMapping` (D4-SHM-017).
    fn resolve_object(&self, model_object: ModelObjectId) -> Result<MockNodeId, MapError>;

    /// Registration creates the live fixture/node identity; the duplicate
    /// key is `(pid, model_object)` (D4-SHM-018). Retired mappings are not
    /// reused.
    fn register(
        &mut self,
        pid: ModelProcessId,
        model_object: ModelObjectId,
        live_node: MockNodeId,
    ) -> Result<MockNodeId, MapError>;
}

/// D4-IF-008 / D4-IF-009 visibility obligations — fixture identity
/// constants fixed at adapter initialization (D4-AGR-011).
pub trait FixtureIdentities {
    /// The single deterministic fixture namespace created before the first
    /// SetupProcess (D4-AGR-008: one namespace per scenario).
    fn fixture_namespace(&self) -> NamespaceId;

    /// The fixture principal supplied into `VfsCredentials`.
    fn fixture_principal(&self) -> PrincipalId;

    /// The fixture supplementary group set (bounded by
    /// `VFS_MAX_SUPPLEMENTARY_GROUPS=8`).
    fn fixture_groups(&self) -> &BTreeSet<GroupId>;
}

/// The authoritative D4 id-mapping registry.
///
/// One instance per scenario instance; [`D4IdsRegistry::begin_new_scenario_instance`]
/// re-seeds every counter and discards every registration, implementing the
/// reboot/recycle isolation rule D4-AGR-012 (ids from a previous scenario
/// instance are unresolvable).
#[derive(Clone, Debug)]
pub struct D4IdsRegistry {
    // D4-IF-001
    pid_forward: BTreeMap<ModelProcessId, ProcessId>,
    pid_reverse: BTreeMap<ProcessId, ModelProcessId>,
    // D4-IF-002
    ctx_forward: BTreeMap<ModelContextLabel, SecurityContextId>,
    ctx_reverse: BTreeMap<SecurityContextId, ModelContextLabel>,
    // D4-IF-003
    epochs: BTreeMap<ModelContextLabel, EpochValue>,
    // D4-IF-004 / D4-AGR-013
    handles: BTreeMap<ModelHandleKey, VfsHandle>,
    handle_owners: BTreeMap<ModelHandleKey, ModelProcessId>,
    fixture_reservations: BTreeMap<VfsHandle, ModelProcessId>,
    /// Tombstones for fixture values retired with their process; per
    /// D4-AGR-013 reuse policy a retired fixture value is NOT re-reserved
    /// within the scenario.
    retired_fixture_handles: BTreeSet<VfsHandle>,
    // D4-IF-005 / D4-AGR-004
    delivery_forward: BTreeMap<MappedDeliveryId, HandleDeliveryId>,
    delivery_reverse: BTreeMap<HandleDeliveryId, MappedDeliveryId>,
    next_mapped_delivery_id: u64,
    // D4-IF-006 / D4-AGR-010
    fd_tables: BTreeMap<ModelProcessId, BTreeSet<i32>>,
    // D4-IF-007 / D4-AGR-009
    next_request_id: u64,
    // D4-IF-010
    object_pairs: BTreeMap<(ModelProcessId, ModelObjectId), MockNodeId>,
    object_index: BTreeMap<ModelObjectId, MockNodeId>,
    // D4-IF-008/009 / D4-AGR-011
    fixture_namespace: NamespaceId,
    fixture_principal: PrincipalId,
    fixture_groups: BTreeSet<GroupId>,
    // D4-AGR-012
    scenario_instance_epoch: u64,
}

impl D4IdsRegistry {
    /// Creates a registry for a fresh scenario instance with the fixture
    /// identity constants (D4-AGR-011) and the request-id seed
    /// (D4-IF-007 / D4-AGR-009).
    pub fn new(
        fixture_namespace: NamespaceId,
        fixture_principal: PrincipalId,
        fixture_groups: BTreeSet<GroupId>,
        request_id_seed: SeedRecord,
    ) -> Self {
        Self {
            pid_forward: BTreeMap::new(),
            pid_reverse: BTreeMap::new(),
            ctx_forward: BTreeMap::new(),
            ctx_reverse: BTreeMap::new(),
            epochs: BTreeMap::new(),
            handles: BTreeMap::new(),
            handle_owners: BTreeMap::new(),
            fixture_reservations: BTreeMap::new(),
            retired_fixture_handles: BTreeSet::new(),
            delivery_forward: BTreeMap::new(),
            delivery_reverse: BTreeMap::new(),
            next_mapped_delivery_id: 1,
            fd_tables: BTreeMap::new(),
            next_request_id: request_id_seed.seed,
            object_pairs: BTreeMap::new(),
            object_index: BTreeMap::new(),
            fixture_namespace,
            fixture_principal,
            fixture_groups,
            scenario_instance_epoch: 1,
        }
    }

    /// D4-AGR-012 reboot-recycle isolation: every live-counter mirror
    /// re-seeds and every registration is discarded; ids from the previous
    /// instance become unresolvable. Returns the new scenario-instance
    /// epoch (adapter-recorded, not a live counter).
    pub fn begin_new_scenario_instance(&mut self, request_id_seed: SeedRecord) -> u64 {
        self.scenario_instance_epoch = self
            .scenario_instance_epoch
            .checked_add(1)
            .expect("D4-AGR-012: scenario-instance epoch overflow is contractually unreachable");
        self.pid_forward.clear();
        self.pid_reverse.clear();
        self.ctx_forward.clear();
        self.ctx_reverse.clear();
        self.epochs.clear();
        self.handles.clear();
        self.handle_owners.clear();
        self.fixture_reservations.clear();
        // Tombstones are scenario-scoped: a new scenario instance may
        // re-establish identical fixture constants (D4-AGR-011).
        self.retired_fixture_handles.clear();
        self.delivery_forward.clear();
        self.delivery_reverse.clear();
        self.next_mapped_delivery_id = 1;
        self.fd_tables.clear();
        self.next_request_id = request_id_seed.seed;
        self.object_pairs.clear();
        self.object_index.clear();
        self.scenario_instance_epoch
    }

    /// The adapter-recorded scenario-instance epoch (D4-AGR-012).
    pub const fn scenario_instance_epoch(&self) -> u64 {
        self.scenario_instance_epoch
    }

    // -- D4-IF-004 extension points used by the Phase 2 wiring -----------

    /// Binds a model handle key to a live handle value, enforcing the
    /// fixture/live partition: any live allocation emitting a reserved
    /// fixture value is CONTRACT-VIOLATION (D4-AGR-013 named requirement).
    pub fn bind_live_handle(
        &mut self,
        handle_key: ModelHandleKey,
        owner: ModelProcessId,
        live: VfsHandle,
    ) -> Result<VfsHandle, ContractViolation> {
        if self.fixture_reservations.contains_key(&live) {
            return Err(ContractViolation::new(
                ContractViolationKind::ReservedFixtureHandleCollision,
            ));
        }
        if let Some(&prior) = self.handles.get(&handle_key) {
            if prior == live {
                return Ok(prior);
            }
            return Err(ContractViolation::new(
                ContractViolationKind::DuplicateHandleKeyBinding,
            ));
        }
        self.handles.insert(handle_key, live);
        self.handle_owners.insert(handle_key, owner);
        Ok(live)
    }

    /// D4-IF-004 reverse resolution used by idempotent terminal replay
    /// (ClaimDelivery replay path): locate the model handle key currently
    /// bound to a live handle value, when one exists. The lookup is an
    /// authoritative registry scan between distinct newtypes (VAL-INV-036);
    /// ascending key order makes it deterministic.
    pub fn resolve_handle_key(&self, live: VfsHandle) -> Option<ModelHandleKey> {
        self.handles
            .iter()
            .find_map(|(key, value)| (*value == live).then_some(*key))
    }

    /// The first model handle key not currently bound anywhere in the
    /// registry (deterministic ascending scan from 1). Handle keys are
    /// registry-global identities; claim allocation uses this to bind the
    /// freshly claimed live handle under a fresh key.
    pub fn first_free_handle_key(&self) -> ModelHandleKey {
        let mut raw = 1u64;
        loop {
            let candidate = ModelHandleKey::new(raw);
            if !self.handles.contains_key(&candidate) {
                return candidate;
            }
            raw = raw
                .checked_add(1)
                .expect("model handle key space exhausted (scenario-bound)");
        }
    }

    /// CleanupProcess handle retirement: removes every handle owned by the
    /// pid and retires the pid's fixture reservations (D4-IF-004 retirement
    /// obligation). Retired fixture values are tombstoned for the rest of
    /// the scenario per the D4-AGR-013 reuse policy. Returns the number of
    /// retired handles.
    pub fn retire_process_handles(&mut self, pid: ModelProcessId) -> usize {
        let keys: alloc::vec::Vec<ModelHandleKey> = self
            .handle_owners
            .iter()
            .filter(|(_, owner)| **owner == pid)
            .map(|(key, _)| *key)
            .collect();
        let count = keys.len();
        for key in keys {
            self.handles.remove(&key);
            self.handle_owners.remove(&key);
        }
        let reservations: alloc::vec::Vec<VfsHandle> = self
            .fixture_reservations
            .iter()
            .filter(|(_, owner)| **owner == pid)
            .map(|(handle, _)| *handle)
            .collect();
        for handle in reservations {
            self.fixture_reservations.remove(&handle);
            self.retired_fixture_handles.insert(handle);
        }
        count
    }

    /// Reverse delivery lookup (live -> model); an unmapped live id in a
    /// model position is CONTRACT-VIOLATION per D4-SHM-009 — callers use
    /// this to detect the defect.
    pub fn resolve_mapped_delivery(
        &self,
        live: HandleDeliveryId,
    ) -> Result<MappedDeliveryId, MapError> {
        self.delivery_reverse
            .get(&live)
            .copied()
            .ok_or(MapError::NotFoundMapping)
    }

    /// Read-only view of the epoch expectation mirror, used to derive the
    /// `context_epochs` snapshot section (D3-IF-009 generation view) from
    /// the authoritative D4-IF-003 tracker.
    pub fn epoch_expectations(&self) -> &BTreeMap<ModelContextLabel, EpochValue> {
        &self.epochs
    }

    /// Whether the registry holds no live registrations
    /// (test/inspection helper).
    pub fn is_empty_registry(&self) -> bool {
        self.pid_forward.is_empty()
    }
}

impl PidMap for D4IdsRegistry {
    fn register(
        &mut self,
        model_pid: ModelProcessId,
        live_pid: ProcessId,
    ) -> Result<Registration, ContractViolation> {
        // Injectivity: the same live pid may not be bound to two model pids.
        if let Some(&other_model) = self.pid_reverse.get(&live_pid) {
            if other_model != model_pid {
                return Err(ContractViolation::new(
                    ContractViolationKind::DuplicateLiveProcessBinding,
                ));
            }
        }
        let outcome = if let Some(&prior_live) = self.pid_forward.get(&model_pid) {
            if prior_live == live_pid {
                Registration::Rebound
            } else {
                // Idempotent administrative rebind overwrites atomically
                // (SSC-001); the stale reverse binding is dropped.
                self.pid_reverse.remove(&prior_live);
                Registration::Rebound
            }
        } else {
            Registration::Registered
        };
        self.pid_forward.insert(model_pid, live_pid);
        self.pid_reverse.insert(live_pid, model_pid);
        Ok(outcome)
    }

    fn resolve(&self, model_pid: ModelProcessId) -> Result<ProcessId, MapError> {
        self.pid_forward
            .get(&model_pid)
            .copied()
            .ok_or(MapError::MapMissing)
    }

    fn resolve_model(&self, live_pid: ProcessId) -> Result<ModelProcessId, MapError> {
        self.pid_reverse
            .get(&live_pid)
            .copied()
            .ok_or(MapError::MapMissing)
    }

    fn retire(&mut self, model_pid: ModelProcessId) -> bool {
        if let Some(live) = self.pid_forward.remove(&model_pid) {
            self.pid_reverse.remove(&live);
            true
        } else {
            false
        }
    }
}

impl SecurityContextMap for D4IdsRegistry {
    fn record_allocated(
        &mut self,
        model_label: ModelContextLabel,
        live_context_id: SecurityContextId,
    ) -> Result<Recording, ContractViolation> {
        if let Some(&other_label) = self.ctx_reverse.get(&live_context_id) {
            if other_label != model_label {
                return Err(ContractViolation::new(
                    ContractViolationKind::DuplicateLiveContextBinding,
                ));
            }
        }
        self.ctx_forward.insert(model_label, live_context_id);
        self.ctx_reverse.insert(live_context_id, model_label);
        Ok(Recording {
            recorded_live_id: live_context_id,
        })
    }

    fn resolve_label(&self, model_label: ModelContextLabel) -> Result<SecurityContextId, MapError> {
        self.ctx_forward
            .get(&model_label)
            .copied()
            .ok_or(MapError::MapMissing)
    }

    fn retire_context(&mut self, model_label: ModelContextLabel) -> bool {
        if let Some(live) = self.ctx_forward.remove(&model_label) {
            self.ctx_reverse.remove(&live);
            self.epochs.remove(&model_label);
            true
        } else {
            false
        }
    }
}

impl EpochTracker for D4IdsRegistry {
    fn initialize_epoch(&mut self, model_context: ModelContextLabel) -> EpochValue {
        self.epochs.insert(model_context, EpochValue::INITIAL);
        EpochValue::INITIAL
    }

    fn expected_epoch(&self, model_context: ModelContextLabel) -> EpochValue {
        self.epochs
            .get(&model_context)
            .copied()
            .unwrap_or(EpochValue::ABSENT)
    }

    fn advance_epoch(&mut self, model_context: ModelContextLabel) -> Result<EpochValue, MapError> {
        let entry = self
            .epochs
            .get_mut(&model_context)
            .ok_or(MapError::MapMissing)?;
        let advanced = entry
            .raw()
            .checked_add(1)
            .ok_or(MapError::OverflowInternalError)?;
        *entry = EpochValue::new(advanced);
        Ok(*entry)
    }

    fn check_holder(
        &self,
        model_context: ModelContextLabel,
        presented_epoch: EpochValue,
    ) -> StaleVerdict {
        match self.epochs.get(&model_context) {
            None => StaleVerdict::UnknownContext,
            Some(&expected) if presented_epoch == expected => StaleVerdict::Fresh,
            Some(&expected) if presented_epoch.raw() < expected.raw() => StaleVerdict::Stale,
            // presented > expected: the expectation mirror is behind the
            // holder — an adapter bookkeeping inconsistency, never a fresh
            // verdict.
            Some(_) => StaleVerdict::UnknownContext,
        }
    }
}

impl HandleMap for D4IdsRegistry {
    fn resolve(&self, handle_key: ModelHandleKey) -> Result<VfsHandle, MapError> {
        self.handles
            .get(&handle_key)
            .copied()
            .ok_or(MapError::BadHandleMapping)
    }

    fn reserve_fixture(
        &mut self,
        pid: ModelProcessId,
        handle_value: VfsHandle,
    ) -> Result<Reservation, ContractViolation> {
        // Active reservation collision or a retired fixture value presented
        // for re-reservation within the scenario (D4-AGR-013 reuse policy).
        if self.fixture_reservations.contains_key(&handle_value)
            || self.retired_fixture_handles.contains(&handle_value)
        {
            return Err(ContractViolation::new(
                ContractViolationKind::ReservedFixtureHandleCollision,
            ));
        }
        self.fixture_reservations.insert(handle_value, pid);
        Ok(Reservation {
            reserved_handle: handle_value,
        })
    }
}

impl DeliveryMap for D4IdsRegistry {
    fn record_delivery(&mut self, live_delivery_id: HandleDeliveryId) -> MappedDeliveryId {
        let mapped = MappedDeliveryId::new(self.next_mapped_delivery_id);
        // D4-AGR-004: the cursor is monotonic and never wraps; overflow is
        // contractually unreachable under VFS_MAX_HANDLE_DELIVERIES=128.
        self.next_mapped_delivery_id = self.next_mapped_delivery_id.checked_add(1).expect(
            "D4-AGR-004: delivery cursor overflow is contractually unreachable \
             (VFS_MAX_HANDLE_DELIVERIES=128)",
        );
        self.delivery_forward.insert(mapped, live_delivery_id);
        self.delivery_reverse.insert(live_delivery_id, mapped);
        mapped
    }

    fn resolve(&self, mapped_id: MappedDeliveryId) -> Result<HandleDeliveryId, MapError> {
        self.delivery_forward
            .get(&mapped_id)
            .copied()
            .ok_or(MapError::NotFoundMapping)
    }

    fn retire_delivery(&mut self, mapped_id: MappedDeliveryId) -> bool {
        if let Some(live) = self.delivery_forward.remove(&mapped_id) {
            self.delivery_reverse.remove(&live);
            true
        } else {
            false
        }
    }
}

impl FdAllocator for D4IdsRegistry {
    fn allocate_lowest_free(&mut self, pid: ModelProcessId) -> FileDescriptor {
        self.try_allocate_lowest_free(pid).unwrap_or_else(|_| {
            panic!(
                "D4-AGR-010: fd table exhaustion at MAX_FD_COUNT={MAX_FD_COUNT} is a \
                 scenario-generation violation (test TMO-1), not reachable under \
                 conforming scenario bounds"
            )
        })
    }

    fn try_allocate_lowest_free(
        &mut self,
        pid: ModelProcessId,
    ) -> Result<FileDescriptor, FdTableExhausted> {
        let slots = self.fd_tables.entry(pid).or_default();
        // Deterministic lowest-free linear scan from slot zero
        // (D4-AGR-010). Positional slot indices are never identity data
        // (VAL-INV-036): the returned FileDescriptor is the mapped value.
        for candidate in 0..(MAX_FD_COUNT as i32) {
            if slots.insert(candidate) {
                return Ok(FileDescriptor::new(candidate));
            }
        }
        Err(FdTableExhausted { pid })
    }

    fn retire_all(&mut self, pid: ModelProcessId) -> RetirementCount {
        match self.fd_tables.remove(&pid) {
            Some(slots) => RetirementCount {
                file_descriptors: slots.len(),
            },
            None => RetirementCount::default(),
        }
    }
}

impl RequestAllocator for D4IdsRegistry {
    fn next_rid(&mut self) -> Result<RequestId, MapError> {
        // D4-AGR-009 / D4-SHM-011: the u64::MAX guard errors BEFORE any
        // advance; no id is produced past the guard and ids are never
        // reused.
        if self.next_request_id == u64::MAX {
            return Err(MapError::OverflowInternalError);
        }
        let issued = self.next_request_id;
        self.next_request_id += 1;
        Ok(RequestId::new(issued))
    }

    fn configure_seed(&mut self, deterministic_seed: u64) -> SeedRecord {
        self.next_request_id = deterministic_seed;
        SeedRecord {
            seed: deterministic_seed,
        }
    }
}

impl ObjectIdentityRegistry for D4IdsRegistry {
    fn resolve_object(&self, model_object: ModelObjectId) -> Result<MockNodeId, MapError> {
        self.object_index
            .get(&model_object)
            .copied()
            .ok_or(MapError::NotFoundMapping)
    }

    fn register(
        &mut self,
        pid: ModelProcessId,
        model_object: ModelObjectId,
        live_node: MockNodeId,
    ) -> Result<MockNodeId, MapError> {
        if self.object_pairs.contains_key(&(pid, model_object)) {
            return Err(MapError::AlreadyExistsMapping);
        }
        // Injectivity within a scenario: one object maps to one node.
        if let Some(&prior_node) = self.object_index.get(&model_object) {
            if prior_node != live_node {
                return Err(MapError::AlreadyExistsMapping);
            }
        }
        self.object_pairs.insert((pid, model_object), live_node);
        self.object_index.insert(model_object, live_node);
        Ok(live_node)
    }
}

impl FixtureIdentities for D4IdsRegistry {
    fn fixture_namespace(&self) -> NamespaceId {
        self.fixture_namespace
    }

    fn fixture_principal(&self) -> PrincipalId {
        self.fixture_principal
    }

    fn fixture_groups(&self) -> &BTreeSet<GroupId> {
        &self.fixture_groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> D4IdsRegistry {
        let mut groups = BTreeSet::new();
        groups.insert(GroupId::new(10));
        D4IdsRegistry::new(
            NamespaceId(1),
            PrincipalId::new(1000),
            groups,
            SeedRecord { seed: 1 },
        )
    }

    #[test]
    fn pid_register_resolve_rebind_retire() {
        let mut r = registry();
        let m = ModelProcessId::new(7);
        let live = ProcessId::new(42);
        assert_eq!(
            PidMap::register(&mut r, m, live),
            Ok(Registration::Registered)
        );
        assert_eq!(PidMap::resolve(&r, m), Ok(live));
        assert_eq!(r.resolve_model(live), Ok(m));
        // Idempotent rebind to the same live pid.
        assert_eq!(PidMap::register(&mut r, m, live), Ok(Registration::Rebound));
        // Administrative rebind to a new live pid overwrites atomically.
        let live2 = ProcessId::new(43);
        assert_eq!(
            PidMap::register(&mut r, m, live2),
            Ok(Registration::Rebound)
        );
        assert_eq!(PidMap::resolve(&r, m), Ok(live2));
        assert_eq!(r.resolve_model(live), Err(MapError::MapMissing));
        // Retirement: never resurrected (D4-SHM-001).
        assert!(r.retire(m));
        assert_eq!(PidMap::resolve(&r, m), Err(MapError::MapMissing));
        assert!(!r.retire(m));
    }

    #[test]
    fn pid_injectivity_is_enforced() {
        let mut r = registry();
        PidMap::register(&mut r, ModelProcessId::new(1), ProcessId::new(10)).unwrap();
        assert_eq!(
            PidMap::register(&mut r, ModelProcessId::new(2), ProcessId::new(10)),
            Err(ContractViolation::new(
                ContractViolationKind::DuplicateLiveProcessBinding
            ))
        );
    }

    #[test]
    fn context_record_resolve_retire() {
        let mut r = registry();
        let label = ModelContextLabel::new(3);
        let live = SecurityContextId::new(9);
        let rec = r.record_allocated(label, live).unwrap();
        assert_eq!(rec.recorded_live_id, live);
        assert_eq!(r.resolve_label(label), Ok(live));
        assert!(r.retire_context(label));
        assert_eq!(r.resolve_label(label), Err(MapError::MapMissing));
    }

    #[test]
    fn epoch_tracker_stale_verdicts() {
        let mut r = registry();
        let label = ModelContextLabel::new(5);
        // Realistic SetupSecurityContext flow: the live-allocated id is
        // recorded first, then the epoch expectation is initialized.
        r.record_allocated(label, SecurityContextId::new(50))
            .unwrap();
        assert_eq!(r.initialize_epoch(label), EpochValue::INITIAL);
        assert_eq!(r.expected_epoch(label), EpochValue::INITIAL);
        assert_eq!(
            r.check_holder(label, EpochValue::INITIAL),
            StaleVerdict::Fresh
        );
        // RevokeContextEpoch mirror: bump by exactly one.
        assert_eq!(r.advance_epoch(label), Ok(EpochValue::new(2)));
        assert_eq!(
            r.check_holder(label, EpochValue::INITIAL),
            StaleVerdict::Stale
        );
        assert_eq!(
            r.check_holder(label, EpochValue::new(2)),
            StaleVerdict::Fresh
        );
        // Unknown or retired context.
        assert_eq!(
            r.check_holder(ModelContextLabel::new(99), EpochValue::INITIAL),
            StaleVerdict::UnknownContext
        );
        assert!(r.retire_context(label));
        assert_eq!(
            r.check_holder(label, EpochValue::new(2)),
            StaleVerdict::UnknownContext
        );
    }

    #[test]
    fn epoch_advance_overflow_is_internal_error() {
        let mut r = registry();
        let label = ModelContextLabel::new(1);
        r.initialize_epoch(label);
        // Force the mirror to the last representable epoch.
        r.epochs.insert(label, EpochValue::new(u64::MAX));
        assert_eq!(r.advance_epoch(label), Err(MapError::OverflowInternalError));
        // D4-AGR-002: overflow is an error, never a wrap.
        assert_eq!(r.expected_epoch(label), EpochValue::new(u64::MAX));
    }

    #[test]
    fn handle_fixture_partition_is_disjoint() {
        let mut r = registry();
        let pid = ModelProcessId::new(2);
        let fixture_handle = VfsHandle::new(0xF1);
        assert_eq!(
            HandleMap::reserve_fixture(&mut r, pid, fixture_handle),
            Ok(Reservation {
                reserved_handle: fixture_handle
            })
        );
        // Double reservation collides (D4-AGR-013).
        assert_eq!(
            HandleMap::reserve_fixture(&mut r, pid, fixture_handle),
            Err(ContractViolation::new(
                ContractViolationKind::ReservedFixtureHandleCollision
            ))
        );
        // A live allocation emitting the reserved fixture value is a
        // CONTRACT-VIOLATION (named requirement D4-IF-004).
        assert_eq!(
            r.bind_live_handle(ModelHandleKey::new(1), pid, fixture_handle),
            Err(ContractViolation::new(
                ContractViolationKind::ReservedFixtureHandleCollision
            ))
        );
        // A distinct live value binds cleanly and resolves.
        let live = VfsHandle::new(1);
        assert_eq!(
            r.bind_live_handle(ModelHandleKey::new(1), pid, live),
            Ok(live)
        );
        assert_eq!(HandleMap::resolve(&r, ModelHandleKey::new(1)), Ok(live));
        assert_eq!(
            HandleMap::resolve(&r, ModelHandleKey::new(2)),
            Err(MapError::BadHandleMapping)
        );
        // Cleanup retirement releases handles and reservations.
        assert_eq!(r.retire_process_handles(pid), 1);
        assert_eq!(
            HandleMap::resolve(&r, ModelHandleKey::new(1)),
            Err(MapError::BadHandleMapping)
        );
        // D4-AGR-013 reuse policy: a retired fixture value is NOT
        // re-reserved within the scenario.
        assert_eq!(
            HandleMap::reserve_fixture(&mut r, pid, fixture_handle),
            Err(ContractViolation::new(
                ContractViolationKind::ReservedFixtureHandleCollision
            ))
        );
        // A fresh scenario instance re-establishes identical constants
        // (D4-AGR-011/012) and the tombstone is lifted.
        r.begin_new_scenario_instance(SeedRecord { seed: 1 });
        assert!(HandleMap::reserve_fixture(&mut r, pid, fixture_handle).is_ok());
    }

    #[test]
    fn delivery_lockstep_recording() {
        let mut r = registry();
        let m1 = r.record_delivery(HandleDeliveryId::new(1));
        let m2 = r.record_delivery(HandleDeliveryId::new(2));
        assert_eq!(m1, MappedDeliveryId::new(1));
        assert_eq!(m2, MappedDeliveryId::new(2));
        assert_eq!(DeliveryMap::resolve(&r, m1), Ok(HandleDeliveryId::new(1)));
        assert_eq!(r.resolve_mapped_delivery(HandleDeliveryId::new(2)), Ok(m2));
        assert!(r.retire_delivery(m1));
        assert_eq!(DeliveryMap::resolve(&r, m1), Err(MapError::NotFoundMapping));
        // Ids are never re-allocated: the next mapping continues the
        // monotonic sequence.
        let m3 = r.record_delivery(HandleDeliveryId::new(3));
        assert_eq!(m3, MappedDeliveryId::new(3));
    }

    #[test]
    fn fd_lowest_free_determinism() {
        let mut r = registry();
        let pid = ModelProcessId::new(1);
        let first: alloc::vec::Vec<i32> = (0..5)
            .map(|_| r.try_allocate_lowest_free(pid).unwrap().raw())
            .collect();
        assert_eq!(first, [0, 1, 2, 3, 4]);
        // Release slot 2 via full retirement of another pid is a no-op;
        // retire this pid and re-allocate from zero.
        assert_eq!(
            r.retire_all(pid),
            RetirementCount {
                file_descriptors: 5
            }
        );
        assert_eq!(r.try_allocate_lowest_free(pid).unwrap().raw(), 0);
    }

    #[test]
    fn fd_exhaustion_at_capacity() {
        let mut r = registry();
        let pid = ModelProcessId::new(9);
        for expected in 0..(MAX_FD_COUNT as i32) {
            assert_eq!(r.try_allocate_lowest_free(pid).unwrap().raw(), expected);
        }
        assert_eq!(
            r.try_allocate_lowest_free(pid),
            Err(FdTableExhausted { pid })
        );
        assert_eq!(r.retire_all(pid).file_descriptors, MAX_FD_COUNT);
    }

    #[test]
    fn request_ids_are_strictly_monotonic_with_guard() {
        let mut r = registry();
        assert_eq!(r.configure_seed(10), SeedRecord { seed: 10 });
        assert_eq!(r.next_rid(), Ok(RequestId::new(10)));
        assert_eq!(r.next_rid(), Ok(RequestId::new(11)));
        // The u64::MAX guard errors BEFORE any advance (D4-SHM-011).
        r.configure_seed(u64::MAX);
        assert_eq!(r.next_rid(), Err(MapError::OverflowInternalError));
        assert_eq!(r.next_rid(), Err(MapError::OverflowInternalError));
    }

    #[test]
    fn object_registry_duplicate_and_unknown() {
        let mut r = registry();
        let pid = ModelProcessId::new(1);
        let obj = ModelObjectId::new(77);
        let node = MockNodeId::new(5);
        assert_eq!(
            ObjectIdentityRegistry::register(&mut r, pid, obj, node),
            Ok(node)
        );
        assert_eq!(ObjectIdentityRegistry::resolve_object(&r, obj), Ok(node));
        // Duplicate (pid, model_object) -> AlreadyExists (D4-SHM-018).
        assert_eq!(
            ObjectIdentityRegistry::register(&mut r, pid, obj, MockNodeId::new(6)),
            Err(MapError::AlreadyExistsMapping)
        );
        // Unknown object fails closed before mutation (D4-SHM-017).
        assert_eq!(
            ObjectIdentityRegistry::resolve_object(&r, ModelObjectId::new(78)),
            Err(MapError::NotFoundMapping)
        );
    }

    #[test]
    fn scenario_reseed_discards_all_registrations() {
        let mut r = registry();
        PidMap::register(&mut r, ModelProcessId::new(1), ProcessId::new(2)).unwrap();
        let m = r.record_delivery(HandleDeliveryId::new(1));
        let epoch_before = r.scenario_instance_epoch();
        let epoch_after = r.begin_new_scenario_instance(SeedRecord { seed: 1 });
        assert_eq!(epoch_after, epoch_before + 1);
        assert_eq!(
            PidMap::resolve(&r, ModelProcessId::new(1)),
            Err(MapError::MapMissing)
        );
        assert_eq!(DeliveryMap::resolve(&r, m), Err(MapError::NotFoundMapping));
        assert!(r.is_empty_registry());
        // The lockstep counter re-seeds at one (D4-AGR-012).
        assert_eq!(
            r.record_delivery(HandleDeliveryId::new(1)),
            MappedDeliveryId::new(1)
        );
    }

    #[test]
    fn fixture_identities_are_constant_views() {
        let r = registry();
        assert_eq!(FixtureIdentities::fixture_namespace(&r), NamespaceId(1));
        assert_eq!(
            FixtureIdentities::fixture_principal(&r),
            PrincipalId::new(1000)
        );
        assert_eq!(FixtureIdentities::fixture_groups(&r).len(), 1);
    }
}
