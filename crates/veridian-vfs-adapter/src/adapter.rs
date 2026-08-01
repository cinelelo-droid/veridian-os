//! The `RealVfsAdapter` foundation (D2 `REAL-VFS-ADAPTER-CONTRACT.tsv`).
//!
//! Phase 1 scope: structural foundation and interface fulfillment.
//!
//! Fully implemented (deterministic, unit-tested):
//! - the D4 id-mapping registry ([`crate::ids::D4IdsRegistry`]);
//! - the D4 stale-handle translation catalogue ([`crate::stale::StaleHandleMap`]);
//! - the D3 snapshot provider over adapter-recorded normalized state
//!   ([`VfsSnapshotProvider`] for [`RealVfsAdapter`]);
//! - the fixture identity constants (D4-IF-008/009, D4-AGR-011) and the
//!   in-process transport identity (RAC-SCOPE-03).
//!
//! Scaffolded with complete signatures for Phase 2 (operational wiring):
//! - [`RealVfsAdapter::dispatch`] — the twelve model operations through
//!   the in-process transport (RAC-OP-01..12);
//! - [`VfsScenarioHarness`] — the Generic Foundation `SystemUnderTest`
//!   bridge (VAL-INV-008 integration; `apply` delegates to `dispatch`).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use veridian_fault_injection::{
    FaultConfig, FaultController, FaultDecision, FaultInjectableSystem, InjectedFault,
};
use veridian_validation_core::{ActorId, SystemUnderTest};
use veridian_vfs_proto::ipc::{
    is_supported_abi_version, CancelHandleRequest, ClaimHandleRequest, OfferHandleRequest,
    VfsMessageHeader, VfsOpcode, VfsReplyHeader, VFS_HANDLE_DELIVERY_MODE_COPY,
    VFS_HANDLE_DELIVERY_MODE_MOVE,
};
use veridian_vfs_proto::mount::FsDriverId;
use veridian_vfs_proto::namespace::NamespaceFlags;
use veridian_vfs_proto::path::normalize_path_bytes;
use veridian_vfs_proto::security::{GroupId, PrincipalId, VfsCredentials};
use veridian_vfs_proto::validation::{
    HookDirective, HookPoint, ObservationPayload, OperationTag, ValidationHooks,
};
use veridian_vfs_proto::{
    FileMode, HandleDeliveryId, InProcessVfsTransport, MockFsDriver, MockNodeId, MockUserMemory,
    MountId, NamespaceId, OpenFlags, ProcessId, VfsError, VfsHandle, VfsResultCode, VfsRights,
    VfsServer, VfsTransport,
};

use crate::bridge::{shared_bridge, HookEvent, SharedHookBridge};
use crate::error::MapError;
use crate::fault::FaultPoint;
use crate::identity::{
    EpochValue, MappedDeliveryId, ModelContextLabel, ModelHandleKey, ModelObjectId, ModelProcessId,
    RequestId, SeedRecord,
};
use crate::ids::{
    D4IdsRegistry, DeliveryMap, EpochTracker, FdAllocator, FixtureIdentities, HandleMap,
    ObjectIdentityRegistry, PidMap, RequestAllocator, SecurityContextMap,
};
use crate::operations::{
    classify_live_error, LiveResultClassification, VfsModelOperation, VfsModelOutcome,
};
use crate::snapshot::{
    DeliveryMode, DeliveryRecordState, HandleActivation, NormalizedDeliveryRecord,
    NormalizedHandleEntry, NormalizedMountEntry, NormalizedNamespaceEntry, NormalizedProcessCreds,
    NormalizedVfsSnapshot, SnapshotDigest, TerminalReceiptSet, VfsSnapshotProvider,
};
use crate::stale::StaleHandleMap;

/// Transport identity (RAC-SCOPE-03): the adapter SHALL use only the
/// canonical in-process transport; real/kernel transport remains out of
/// scope and separately gated. The single-variant enum makes any other
/// transport unrepresentable at the type level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportBinding {
    /// `InProcessVfsTransport` (inprocess_transport.rs): synchronous,
    /// single-client, strictly sequential (RAC-DET-03). Transport error
    /// classes are asserted never to occur under this binding.
    InProcess,
}

/// Adapter initialization configuration: the fixture identity constants
/// (D4-IF-008/009, D4-AGR-011) and the request-id seed (D4-IF-007).
///
/// A missing fixture identity at initialization is FATAL-INFRASTRUCTURE
/// (D4-SHM-014..016); the complete configuration type makes the missing
/// cases unrepresentable — every field MUST be supplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterConfiguration {
    /// The single deterministic fixture namespace created before the first
    /// SetupProcess (D4-IF-008).
    pub fixture_namespace: NamespaceId,
    /// The fixture principal supplied into `VfsCredentials` (D4-IF-009).
    pub fixture_principal: PrincipalId,
    /// The fixture supplementary group set (D4-IF-009; bounded by
    /// `VFS_MAX_SUPPLEMENTARY_GROUPS=8`).
    pub fixture_groups: BTreeSet<GroupId>,
    /// The deterministic request-id seed entering through the D4 allocator
    /// configuration (D4-IF-007, D4-AGR-009).
    pub request_id_seed: u64,
}

/// The RealVfsAdapter foundation.
///
/// One adapter instance per scenario instance; the D4 registry re-seeds at
/// the scenario boundary (D4-AGR-012). Snapshot captures reflect the
/// adapter-recorded normalized state; the `context_epochs` section is
/// derived from the authoritative D4-IF-003 epoch tracker.
///
/// Phase 2 adds the operational wiring: the in-process transport
/// (RAC-SCOPE-03) with the deterministic fixture topology (D4-IF-008/009),
/// the shared hook bridge driving the canonical VFS instrumentation
/// (SOP-001..010 / FP-VFS-001..005) through the canonical fault controller,
/// and the complete `dispatch` translation of the twelve model operations
/// (RAC-OP-01..12) with OUTCOME-ERROR-MAPPING / D4-STALE-HANDLE-MAP
/// response handling.
#[derive(Clone, Debug)]
pub struct RealVfsAdapter {
    registry: D4IdsRegistry,
    stale: StaleHandleMap,
    transport: TransportBinding,
    recorded: NormalizedVfsSnapshot,
    last_pre_op_digest: Option<SnapshotDigest>,
    last_post_op_digest: Option<SnapshotDigest>,
    // -- Phase 2 operational state ---------------------------------------
    live: InProcessVfsTransport,
    bridge: SharedHookBridge,
    last_events: Vec<HookEvent>,
    last_injected: Vec<InjectedFault>,
    object_fixtures:
        BTreeMap<ModelObjectId, (MockNodeId, veridian_vfs_proto::path::NormalizedPath)>,
    fixture_driver_id: FsDriverId,
}

impl RealVfsAdapter {
    /// Creates the adapter with the fixture identity constants established
    /// before the first SetupProcess/SetupSecurityContext (D4-AGR-011) and
    /// the deterministic live fixture topology (one driver, one namespace,
    /// one mount; SSC-023/024/025 fixture-lifetime components). The shared
    /// validation hook bridge is installed into the instrumented server.
    pub fn new(config: AdapterConfiguration) -> Self {
        let registry = D4IdsRegistry::new(
            config.fixture_namespace,
            config.fixture_principal,
            config.fixture_groups,
            SeedRecord {
                seed: config.request_id_seed,
            },
        );
        let mut recorded = NormalizedVfsSnapshot::new();
        // The fixture topology is present from initialization (SSC-023/025
        // fixture-lifetime components).
        recorded.namespace_topology.insert(
            config.fixture_namespace,
            NormalizedNamespaceEntry { flags: 0 },
        );

        // Live fixture topology (D4-IF-008/009): deterministic driver,
        // namespace and mount, created before the first operation. A
        // missing fixture identity here is FATAL-INFRASTRUCTURE
        // (D4-SHM-014..016/021/022).
        let fixture_driver_id = FsDriverId(1);
        let mut server = VfsServer::new();
        server
            .register_driver(fixture_driver_id, MockFsDriver::new())
            .expect("D4-SHM-022: fixture driver registration is FATAL-INFRASTRUCTURE");
        let root = normalize_path_bytes(b"/").expect("deterministic fixture root path");
        let live_namespace = server
            .create_namespace(root, NamespaceFlags::NONE)
            .expect("D4-SHM-014: fixture namespace uncreatable is FATAL-INFRASTRUCTURE");
        if live_namespace != config.fixture_namespace {
            panic!(
                "D4-SHM-014: fixture namespace identity diverged from the \
                 deterministic configuration"
            );
        }
        let mount_prefix = normalize_path_bytes(b"/vfs").expect("deterministic mount prefix");
        let live_mount = server
            .mount_in_namespace(
                live_namespace,
                mount_prefix,
                fixture_driver_id,
                veridian_vfs_proto::mount::MountFlags::empty(),
            )
            .expect("D4-SHM-021: fixture mount missing is FATAL-INFRASTRUCTURE");
        recorded.mount_topology.insert(
            live_mount,
            NormalizedMountEntry {
                driver: fixture_driver_id,
                flags: 0,
            },
        );

        // The in-process transport (RAC-SCOPE-03) with the shared hook
        // bridge installed (SOP-*/FP-VFS-* surface; no-op unless a fault
        // controller is armed).
        let memory = MockUserMemory::new();
        let mut live = InProcessVfsTransport::new(server, memory);
        let (bridge, carrier) = shared_bridge();
        live.server_mut().set_validation_hooks(Some(carrier));

        Self {
            registry,
            stale: StaleHandleMap::new(),
            transport: TransportBinding::InProcess,
            recorded,
            last_pre_op_digest: None,
            last_post_op_digest: None,
            live,
            bridge,
            last_events: Vec::new(),
            last_injected: Vec::new(),
            object_fixtures: BTreeMap::new(),
            fixture_driver_id,
        }
    }

    /// The D4 id-mapping registry (read-only).
    pub const fn registry(&self) -> &D4IdsRegistry {
        &self.registry
    }

    /// The D4 id-mapping registry (mutable; Phase 2 wiring records
    /// allocations here per the D4-IF obligations).
    pub fn registry_mut(&mut self) -> &mut D4IdsRegistry {
        &mut self.registry
    }

    /// The stale-handle translation catalogue.
    pub const fn stale_map(&self) -> &StaleHandleMap {
        &self.stale
    }

    /// Transport identity (RAC-SCOPE-03): always in-process in Phase 1.
    pub const fn transport(&self) -> TransportBinding {
        self.transport
    }

    /// The digest of the most recent pre-operation capture, when one has
    /// occurred (D3-IF-010 observation evidence).
    pub const fn last_pre_op_digest(&self) -> Option<SnapshotDigest> {
        self.last_pre_op_digest
    }

    /// The digest of the most recent post-operation capture.
    pub const fn last_post_op_digest(&self) -> Option<SnapshotDigest> {
        self.last_post_op_digest
    }

    /// The current normalized view: adapter-recorded state with the
    /// `context_epochs` section derived from the authoritative epoch
    /// tracker (D3-IF-009).
    pub fn current_snapshot(&self) -> NormalizedVfsSnapshot {
        let mut snapshot = self.recorded.clone();
        snapshot.context_epochs = self.registry.epoch_expectations().clone();
        snapshot
    }

    /// D4-AGR-012 reboot-recycle isolation: discards every registration,
    /// re-seeds every counter and clears the recorded normalized state
    /// (the fixture topology is re-established identically — D4-AGR-011).
    pub fn begin_new_scenario_instance(&mut self, request_id_seed: u64) -> u64 {
        let epoch = self.registry.begin_new_scenario_instance(SeedRecord {
            seed: request_id_seed,
        });
        let namespace = self.registry.fixture_namespace();
        self.recorded = NormalizedVfsSnapshot::new();
        self.recorded
            .namespace_topology
            .insert(namespace, NormalizedNamespaceEntry { flags: 0 });
        self.last_pre_op_digest = None;
        self.last_post_op_digest = None;
        epoch
    }

    // -- adapter-recorded normalized state (D3 normalization surface) ----
    //
    // Phase 2 operational wiring drives these from live observation points
    // (D3-IF-001..010); Phase 1 exposes them so the snapshot provider and
    // its digest are fully testable against authentic recorded state.

    /// Records a SetupProcess binding (D3-IF-001; SSC-001: rebind
    /// overwrites atomically).
    pub fn record_process_binding(&mut self, pid: ModelProcessId, namespace: NamespaceId) {
        self.recorded.processes.insert(pid);
        self.recorded.namespace_bindings.insert(pid, namespace);
    }

    /// Records a pid -> context binding (D3-IF-008; SSC-002/012).
    pub fn record_process_context_binding(
        &mut self,
        pid: ModelProcessId,
        label: ModelContextLabel,
    ) {
        self.recorded.contexts.insert(label);
        self.recorded.process_contexts.insert(pid, label);
    }

    /// Records the normalized credentials view for a pid (D3-IF-008;
    /// SSC-011: context-scoped; aliased pids observe the update).
    pub fn record_process_creds(&mut self, pid: ModelProcessId, rights: VfsRights) {
        self.recorded
            .process_creds
            .insert(pid, NormalizedProcessCreds { rights });
    }

    /// Records a handle entry under a pid (D3-IF-004; handles ascending
    /// within pid).
    pub fn record_handle_entry(&mut self, pid: ModelProcessId, entry: NormalizedHandleEntry) {
        self.recorded
            .process_handles
            .entry(pid)
            .or_default()
            .insert(entry.handle, entry);
    }

    /// Records a fixture mount topology entry (SSC-023/024;
    /// fixture-lifetime).
    pub fn record_mount_entry(&mut self, mount: MountId, entry: NormalizedMountEntry) {
        self.recorded.mount_topology.insert(mount, entry);
    }

    /// CleanupProcess normalization with pre-cleanup receipt exposure
    /// (D3-IF-002/007): terminal receipts are recorded BEFORE the pid's
    /// entries are removed, then every pid-owned section entry is deleted.
    /// Returns the exposed receipt set.
    pub fn record_cleanup(&mut self, pid: ModelProcessId) -> TerminalReceiptSet {
        let terminal_deliveries = self
            .recorded
            .deliveries
            .values()
            .filter(|rec| rec.state.is_terminal())
            .count() as u64;
        let delegations_removed = self.recorded.delegations.len() as u64;
        let handles_closed = self
            .recorded
            .process_handles
            .get(&pid)
            .map_or(0, |handles| handles.len()) as u64;
        let receipts = TerminalReceiptSet {
            terminal_deliveries,
            delegations_removed,
            handles_closed,
        };
        self.recorded.pre_cleanup_receipts.insert(pid, receipts);
        self.recorded.processes.remove(&pid);
        self.recorded.namespace_bindings.remove(&pid);
        self.recorded.process_contexts.remove(&pid);
        self.recorded.process_creds.remove(&pid);
        self.recorded.process_handles.remove(&pid);
        receipts
    }

    /// The read-only recorded snapshot sections (inspection helper).
    pub const fn recorded_view(&self) -> &NormalizedVfsSnapshot {
        &self.recorded
    }

    // -- Phase 2 operational surface --------------------------------------

    /// The live in-process server view (inspection; the deterministic
    /// fixture topology and any validation reconciliation reads).
    pub fn server(&self) -> &VfsServer {
        self.live.server()
    }

    /// The live in-process server (mutable; fixture setup extensions).
    pub fn server_mut(&mut self) -> &mut VfsServer {
        self.live.server_mut()
    }

    /// The shared hook bridge (fault control and observation inspection).
    pub fn bridge(&self) -> &SharedHookBridge {
        &self.bridge
    }

    /// The hook events recorded during the most recent dispatch
    /// (SOP-001..010 / FP-VFS-001..005 observation evidence).
    pub fn last_events(&self) -> &[HookEvent] {
        &self.last_events
    }

    /// The canonical injected-fault records from the most recent
    /// dispatch (`FaultController.injected_faults`).
    pub fn last_injected_faults(&self) -> &[InjectedFault] {
        &self.last_injected
    }

    /// Dispatches a model operation through the in-process transport and
    /// maps the live result per OUTCOME-ERROR-MAPPING (RAC-OP-01..12,
    /// RAC-ACT-01: every request carries the explicitly mapped actor —
    /// the resolved live pid in the request header). No fault injection
    /// is active on this path.
    pub fn dispatch(&mut self, actor: ActorId, operation: &VfsModelOperation) -> VfsModelOutcome {
        self.dispatch_with_faults(actor, operation, None)
    }

    /// Dispatch with a canonical fault controller installed for the
    /// duration of the operation (FP-VFS-001..005; occurrence semantics
    /// per `FaultConfig::FailAtOccurrence`). The controller is returned
    /// to the caller with its `observed_points`/`injected_faults`
    /// records, keeping `FaultCampaign`/`RollbackCheck` directly
    /// reachable (VAL-INV-037).
    pub fn dispatch_with_faults(
        &mut self,
        actor: ActorId,
        operation: &VfsModelOperation,
        mut fault_ctrl: Option<&mut FaultController>,
    ) -> VfsModelOutcome {
        // Install the caller's controller, preserving any controller
        // already active on the bridge (nesting safety).
        let previous = self.bridge.borrow_mut().take_controller();
        if let Some(ctrl) = fault_ctrl.as_deref_mut() {
            let taken = core::mem::replace(ctrl, FaultController::new(FaultConfig::Disabled));
            self.bridge.borrow_mut().set_controller(Some(taken));
        }

        // SOP-001: the pre-operation baseline capture (identical to the
        // previous post-operation snapshot; D3-IF-010).
        let _pre = self.capture_pre_op();

        let outcome = self.dispatch_inner(actor, operation);

        // FP-VFS-005 (SOP-005 aligned): the adapter response-handling
        // window. A fault here may only postpone the digest, never alter
        // it — capture twice and require digest equality.
        if self
            .bridge
            .borrow_mut()
            .adapter_checkpoint(FaultPoint::AfterResponseBeforeSnapshot)
            == FaultDecision::Fail
        {
            let first = self.capture_post_op();
            let second = self.capture_post_op();
            debug_assert_eq!(first.digest(), second.digest());
        } else {
            let _post = self.capture_post_op();
        }

        // Drain the observation log and restore the controller with its
        // canonical records.
        let events = self.bridge.borrow_mut().take_events();
        if let Some(active) = self.bridge.borrow_mut().take_controller() {
            self.last_injected = active.injected_faults.clone();
            if let Some(ctrl) = fault_ctrl.as_deref_mut() {
                *ctrl = active;
            }
        }
        self.bridge.borrow_mut().set_controller(previous);
        self.last_events = events;
        outcome
    }

    /// The twelve operation translations (RAC-OP-01..12).
    fn dispatch_inner(&mut self, actor: ActorId, operation: &VfsModelOperation) -> VfsModelOutcome {
        // FP-VFS-001 (adapter call site): abort after request-construction
        // semantics, before anything reaches the live entry point. No
        // live state is touched; the harness records an injected-fault
        // event and the outcome is never compared as an SUT result.
        if self
            .bridge
            .borrow_mut()
            .adapter_checkpoint(FaultPoint::BeforeRequest)
            == FaultDecision::Fail
        {
            let _ = actor;
            return VfsModelOutcome::InternalError;
        }
        match operation {
            VfsModelOperation::SetupProcess { pid } => self.op_setup_process(*pid),
            VfsModelOperation::CleanupProcess { pid } => self.op_cleanup_process(*pid),
            VfsModelOperation::SetupSecurityContext { label } => {
                self.op_setup_security_context(*label)
            }
            VfsModelOperation::RemoveSecurityContext { label } => {
                self.op_remove_security_context(*label)
            }
            VfsModelOperation::InsertHandle {
                pid,
                object,
                rights,
            } => self.op_insert_handle(*pid, *object, *rights),
            VfsModelOperation::OfferCopy {
                source_pid,
                target_pid,
                source_handle,
                rights,
            } => self.op_offer(*source_pid, *target_pid, *source_handle, *rights, false),
            VfsModelOperation::OfferMove {
                source_pid,
                target_pid,
                source_handle,
                rights,
            } => self.op_offer(*source_pid, *target_pid, *source_handle, *rights, true),
            VfsModelOperation::ClaimDelivery {
                target_pid,
                delivery,
            } => self.op_claim_delivery(*target_pid, *delivery),
            VfsModelOperation::CancelDelivery {
                source_pid,
                delivery,
            } => self.op_cancel_delivery(*source_pid, *delivery),
            VfsModelOperation::BindProcessContext { pid, label } => {
                self.op_bind_process_context(*pid, *label)
            }
            VfsModelOperation::SetProcessCreds { pid, rights } => {
                self.op_set_process_creds(*pid, *rights)
            }
            VfsModelOperation::RevokeContextEpoch { label } => self.op_revoke_context_epoch(*label),
        }
    }

    // -- per-operation translations ---------------------------------------

    fn op_setup_process(&mut self, pid: ModelProcessId) -> VfsModelOutcome {
        let live_pid = ProcessId::new(pid.raw());
        if PidMap::register(&mut self.registry, pid, live_pid).is_err()
            && PidMap::resolve(&self.registry, pid).is_err()
        {
            panic!(
                "CONTRACT-VIOLATION(DuplicateLiveProcessBinding): unresolvable \
                 pid registration"
            );
        }
        let namespace = self.registry.fixture_namespace();
        // Live entry point: ProcessNamespaceMap::bind_process (LE-01);
        // rebind is observationally idempotent.
        match self
            .live
            .server_mut()
            .bind_process_to_namespace(live_pid, namespace)
        {
            Ok(()) => {
                self.record_process_binding(pid, namespace);
                VfsModelOutcome::Success
            }
            Err(VfsError::TooManyNamespaces) => panic!(
                "FATAL-INFRASTRUCTURE(TooManyNamespaces): scenario-bound \
                 binding-table exhaustion"
            ),
            Err(err) => self.contract_violation_unexpected(err),
        }
    }

    fn op_setup_security_context(&mut self, label: ModelContextLabel) -> VfsModelOutcome {
        let credentials = self.fixture_credentials(VfsRights::from_raw_truncate(0));
        let live = self
            .live
            .server_mut()
            .process_security_mut()
            .context_table_mut()
            .create_shared_context(credentials);
        match live {
            Ok(context_id) => {
                SecurityContextMap::record_allocated(&mut self.registry, label, context_id).expect(
                    "CONTRACT-VIOLATION(DuplicateLiveContextBinding): \
                         context label re-recorded with a divergent live id",
                );
                // D3-IF-003: the context appears with its initialized
                // epoch (D4-IF-003 tracker mirrors SecurityEpoch::INITIAL).
                self.registry.initialize_epoch(label);
                self.recorded.contexts.insert(label);
                VfsModelOutcome::Success
            }
            Err(VfsError::InternalError) => panic!(
                "FATAL-INFRASTRUCTURE(SecurityContextCapacity): table full \
                 or id overflow under scenario bounds"
            ),
            Err(err) => self.contract_violation_unexpected(err),
        }
    }

    fn op_remove_security_context(&mut self, label: ModelContextLabel) -> VfsModelOutcome {
        let live = match SecurityContextMap::resolve_label(&self.registry, label) {
            Ok(id) => id,
            Err(_) => {
                return self.stale_model_outcome(self.stale.shm002_removed_context_reference())
            }
        };
        match self.live.server_mut().remove_security_context(live) {
            Ok(()) => {
                self.registry.retire_context(label);
                self.recorded.contexts.remove(&label);
                VfsModelOutcome::Success
            }
            Err(VfsError::Busy) => VfsModelOutcome::Busy,
            Err(VfsError::NotFound) => {
                let violation = self.stale.shm003_unmapped_live_context_hit();
                panic!("CONTRACT-VIOLATION({violation:?}): live context absent though mapped")
            }
            Err(err) => self.contract_violation_unexpected(err),
        }
    }

    fn op_bind_process_context(
        &mut self,
        pid: ModelProcessId,
        label: ModelContextLabel,
    ) -> VfsModelOutcome {
        let live_pid = match PidMap::resolve(&self.registry, pid) {
            Ok(p) => p,
            Err(_) => return self.stale_model_outcome(self.stale.shm001_retired_pid_reference()),
        };
        let live_ctx = match SecurityContextMap::resolve_label(&self.registry, label) {
            Ok(c) => c,
            Err(_) => {
                return self.stale_model_outcome(self.stale.shm002_removed_context_reference())
            }
        };
        // Composed admission prechecks (adapter level; the direct table
        // method never returns NotFound, so the prechecks carry the
        // NotFound-class semantic rejections).
        if !self
            .live
            .server_mut()
            .process_namespaces()
            .contains_process(live_pid)
        {
            return VfsModelOutcome::NotFound;
        }
        if self
            .live
            .server_mut()
            .process_security()
            .context_table()
            .resolve_context(live_ctx)
            .is_err()
        {
            return VfsModelOutcome::NotFound;
        }
        // FP-VFS-002 (APPLICABLE at adapter level per OPERATION-FAULT-BINDING:
        // admission has genuinely passed, no mutation has occurred).
        if self
            .bridge
            .borrow_mut()
            .checkpoint(HookPoint::Fp002AfterAdmission(
                OperationTag::BindProcessContext,
            ))
            == HookDirective::FailBeforeMutation
        {
            return VfsModelOutcome::InternalError;
        }
        if self
            .live
            .server_mut()
            .process_security()
            .binding_table()
            .resolve_process_context(live_pid)
            .is_ok()
        {
            return VfsModelOutcome::AlreadyExists;
        }
        match self
            .live
            .server_mut()
            .process_security_mut()
            .binding_table_mut()
            .bind_process_context(live_pid, live_ctx)
        {
            Ok(()) => {
                // FP-VFS-003 (APPLICABLE at adapter level): single slot
                // write; rollback = unbind, restoring pre-operation state.
                if self
                    .bridge
                    .borrow_mut()
                    .checkpoint(HookPoint::Fp003AfterFirstMutation(
                        OperationTag::BindProcessContext,
                    ))
                    == HookDirective::FailPreCommitRollback
                {
                    let _ = self
                        .live
                        .server_mut()
                        .process_security_mut()
                        .binding_table_mut()
                        .unbind_process_context(live_pid);
                    self.bridge.borrow_mut().observe(
                        HookPoint::Sop008PostTransactionRollback(OperationTag::BindProcessContext),
                        ObservationPayload::None,
                    );
                    return VfsModelOutcome::InternalError;
                }
                self.record_process_context_binding(pid, label);
                VfsModelOutcome::Success
            }
            Err(VfsError::AlreadyExists) => VfsModelOutcome::AlreadyExists,
            Err(VfsError::InternalError) => {
                panic!("FATAL-INFRASTRUCTURE(BindingTableFull): scenario-bound exhaustion")
            }
            Err(err) => self.contract_violation_unexpected(err),
        }
    }

    fn op_set_process_creds(&mut self, pid: ModelProcessId, rights: VfsRights) -> VfsModelOutcome {
        let live_pid = match PidMap::resolve(&self.registry, pid) {
            Ok(p) => p,
            Err(_) => return self.stale_model_outcome(self.stale.shm001_retired_pid_reference()),
        };
        let credentials = self.fixture_credentials(rights);
        match self
            .live
            .server_mut()
            .update_process_credentials(live_pid, credentials)
        {
            Ok(()) => {
                // D3-IF-008: context-scoped update visible as propagation
                // to every aliased pid.
                let label = self.recorded.process_contexts.get(&pid).copied();
                let aliased: Vec<ModelProcessId> = self
                    .recorded
                    .process_contexts
                    .iter()
                    .filter(|(_, bound)| Some(**bound) == label)
                    .map(|(aliased_pid, _)| *aliased_pid)
                    .collect();
                for aliased_pid in aliased {
                    self.recorded
                        .process_creds
                        .insert(aliased_pid, NormalizedProcessCreds { rights });
                }
                VfsModelOutcome::Success
            }
            Err(VfsError::NotFound) => {
                self.stale_model_outcome(self.stale.shm001_retired_pid_reference())
            }
            Err(err) => self.contract_violation_unexpected(err),
        }
    }

    fn op_revoke_context_epoch(&mut self, label: ModelContextLabel) -> VfsModelOutcome {
        let live_ctx = match SecurityContextMap::resolve_label(&self.registry, label) {
            Ok(c) => c,
            Err(_) => {
                return self.stale_model_outcome(self.stale.shm002_removed_context_reference())
            }
        };
        match self.live.server_mut().revoke_security_context(live_ctx) {
            Ok(new_epoch) => {
                let model_epoch = self
                    .registry
                    .advance_epoch(label)
                    .expect("epoch tracker initialized at SetupSecurityContext (D4-IF-003)");
                if model_epoch.raw() != new_epoch.to_raw() {
                    panic!(
                        "FATAL-INFRASTRUCTURE(EpochDivergence): D4-IF-003 tracker \
                         disagrees with the live epoch"
                    );
                }
                VfsModelOutcome::Success
            }
            Err(VfsError::NotFound) => {
                let violation = self.stale.shm003_unmapped_live_context_hit();
                panic!("CONTRACT-VIOLATION({violation:?}): live context absent though mapped")
            }
            Err(VfsError::InternalError) => {
                panic!("FATAL-INFRASTRUCTURE(EpochOverflow): checked_add overflow")
            }
            Err(err) => self.contract_violation_unexpected(err),
        }
    }

    fn op_cleanup_process(&mut self, pid: ModelProcessId) -> VfsModelOutcome {
        let live_pid = match PidMap::resolve(&self.registry, pid) {
            Ok(p) => p,
            Err(_) => {
                // Cleanup of an unknown pid: no-op Success with a zero
                // report (frozen policy). Exercise the live no-op.
                let _ = self
                    .live
                    .server_mut()
                    .cleanup_process(ProcessId::new(pid.raw()));
                return VfsModelOutcome::Success;
            }
        };
        // Live entry point: VfsServer::cleanup_process (LE-02); the only
        // return form is Ok(CleanupReport).
        match self.live.server_mut().cleanup_process(live_pid) {
            Ok(report) => {
                // Injected FP-VFS-003: either the cleanup-level checkpoint
                // rewound committed cancellations (SOP-008 for Cleanup),
                // or the injection fired inside a phase-0B cancellation
                // and rolled back there (SOP-008 for Cancel*). Either way
                // the live state is restored; the model state must stay
                // unchanged and the faulted run is never compared.
                if self.observed_rollback(OperationTag::Cleanup)
                    || self.observed_any_cancel_rollback()
                {
                    return VfsModelOutcome::InternalError;
                }
                if report.failed_delivery_cancellations != 0 {
                    panic!(
                        "FATAL-INFRASTRUCTURE(CleanupFailureBarrier): \
                         failed_delivery_cancellations != 0 (C2 barrier)"
                    );
                }
                // D3-IF-002/007: pre-cleanup receipt exposure, then
                // pid-owned section deletion; D4 retirement obligations.
                let _receipts = self.record_cleanup(pid);
                self.registry.retire_process_handles(pid);
                PidMap::retire(&mut self.registry, pid);
                VfsModelOutcome::Success
            }
            Err(err) => self.contract_violation_unexpected(err),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn op_offer(
        &mut self,
        source_pid: ModelProcessId,
        target_pid: ModelProcessId,
        source_handle: ModelHandleKey,
        rights: VfsRights,
        is_move: bool,
    ) -> VfsModelOutcome {
        let live_source = match PidMap::resolve(&self.registry, source_pid) {
            Ok(p) => p,
            Err(_) => return self.stale_model_outcome(self.stale.shm001_retired_pid_reference()),
        };
        let live_target = match PidMap::resolve(&self.registry, target_pid) {
            Ok(p) => p,
            Err(_) => return self.stale_model_outcome(self.stale.shm001_retired_pid_reference()),
        };
        let live_handle = match HandleMap::resolve(&self.registry, source_handle) {
            Ok(h) => h,
            Err(_) => {
                return self.stale_model_outcome(self.stale.shm006_retired_handle_at_offer_scope())
            }
        };
        let rid = match RequestAllocator::next_rid(&mut self.registry) {
            Ok(r) => r,
            Err(_) => {
                return self.stale_model_outcome(self.stale.shm011_request_allocator_overflow())
            }
        };
        let req = OfferHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::OfferHandle,
                rid.raw(),
                live_source,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: live_handle,
            target_pid: live_target,
            requested_rights: rights.to_raw(),
            delivery_mode: if is_move {
                VFS_HANDLE_DELIVERY_MODE_MOVE
            } else {
                VFS_HANDLE_DELIVERY_MODE_COPY
            },
            reserved: 0,
        };
        let rsp = self.live.send_offer_handle(&req);
        self.verify_reply(&rsp.header, rid, live_source, VfsOpcode::OfferHandle);
        match reply_vfs_error(&rsp.header) {
            None => self.finish_offer_success(
                HandleDeliveryId::new(rsp.delivery_id),
                rid,
                source_pid,
                target_pid,
                source_handle,
                is_move,
            ),
            Some(VfsError::Interrupted) => {
                // FP-VFS-004 reconciliation (OUTCOME-ERROR-MAPPING
                // transport-loss rows): infer the committed outcome from
                // the post-commit snapshot via the deterministic
                // request_id echoed in offer_request_id.
                match self
                    .live
                    .server()
                    .validation_find_offer(live_source, rid.raw())
                {
                    Some(view) => self.finish_offer_success(
                        view.delivery_id,
                        rid,
                        source_pid,
                        target_pid,
                        source_handle,
                        view.mode_raw == VFS_HANDLE_DELIVERY_MODE_MOVE,
                    ),
                    None => panic!(
                        "FATAL-INFRASTRUCTURE(PostCommitSnapshotInvisible): \
                         committed offer record not observable (D3-IF-007)"
                    ),
                }
            }
            Some(err) => self.map_model_error(err, ErrorScope::Offer),
        }
    }

    fn finish_offer_success(
        &mut self,
        live_delivery: HandleDeliveryId,
        rid: RequestId,
        source_pid: ModelProcessId,
        target_pid: ModelProcessId,
        source_handle: ModelHandleKey,
        is_move: bool,
    ) -> VfsModelOutcome {
        // Lockstep delivery recording (D4-IF-005 / D4-AGR-004); transport
        // replays (identical offer, no second mutation) resolve to the
        // existing mapped id.
        let mapped = match self.registry.resolve_mapped_delivery(live_delivery) {
            Ok(existing) => existing,
            Err(_) => DeliveryMap::record_delivery(&mut self.registry, live_delivery),
        };
        let source_epoch = self.epoch_of_pid(source_pid);
        let target_epoch = self.epoch_of_pid(target_pid);
        let record_mode = if is_move {
            DeliveryMode::Move
        } else {
            DeliveryMode::Copy
        };
        // Only insert the normalized record for a first observation.
        self.recorded
            .deliveries
            .entry(mapped)
            .or_insert(NormalizedDeliveryRecord {
                mode: record_mode,
                state: DeliveryRecordState::Pending,
                source_terminal_ack: !is_move,
                target_claim_ack: false,
                source_epoch,
                target_epoch,
                offer_request_id: rid,
            });
        if is_move {
            // D3-IF-006: source handle activation becomes pending-move.
            if let Some(handles) = self.recorded.process_handles.get_mut(&source_pid) {
                if let Some(entry) = handles.get_mut(&source_handle) {
                    entry.activation = HandleActivation::PendingMove;
                }
            }
        }
        VfsModelOutcome::DeliveryCreated(mapped)
    }

    fn op_claim_delivery(
        &mut self,
        target_pid: ModelProcessId,
        delivery: MappedDeliveryId,
    ) -> VfsModelOutcome {
        let live_delivery = match DeliveryMap::resolve(&self.registry, delivery) {
            Ok(d) => d,
            Err(_) => {
                return self.stale_model_outcome(
                    self.stale.shm008_unknown_delivery_at_claim_cancel_scope(),
                )
            }
        };
        let live_target = match PidMap::resolve(&self.registry, target_pid) {
            Ok(p) => p,
            Err(_) => return self.stale_model_outcome(self.stale.shm001_retired_pid_reference()),
        };
        let rid = match RequestAllocator::next_rid(&mut self.registry) {
            Ok(r) => r,
            Err(_) => {
                return self.stale_model_outcome(self.stale.shm011_request_allocator_overflow())
            }
        };
        let req = ClaimHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::ClaimHandle,
                rid.raw(),
                live_target,
                ClaimHandleRequest::payload_size(),
            ),
            delivery_id: live_delivery.to_raw(),
        };
        let rsp = self.live.send_claim_handle(&req);
        self.verify_reply(&rsp.header, rid, live_target, VfsOpcode::ClaimHandle);
        match reply_vfs_error(&rsp.header) {
            None => self.finish_claim_success(
                target_pid,
                delivery,
                rsp.handle,
                rsp.granted_rights,
                rsp.mode,
            ),
            Some(VfsError::Interrupted) => {
                // FP-VFS-004 reconciliation: the committed claim stands;
                // observe the Claimed record (D3-IF-005/007).
                match self.live.server().validation_delivery_view(live_delivery) {
                    Some(view) if view.state_raw == 1 => self.finish_claim_success(
                        target_pid,
                        delivery,
                        view.target_handle,
                        view.granted_rights.to_raw(),
                        view.mode_raw,
                    ),
                    _ => panic!(
                        "FATAL-INFRASTRUCTURE(PostCommitSnapshotInvisible): \
                         committed claim not observable (D3-IF-007)"
                    ),
                }
            }
            Some(VfsError::NotFound) => VfsModelOutcome::NotFound,
            Some(VfsError::PermissionDenied) => VfsModelOutcome::PermissionDenied,
            Some(VfsError::Revoked) => VfsModelOutcome::Revoked,
            Some(VfsError::InternalError) => panic!(
                "FATAL-INFRASTRUCTURE(ClaimCrossLinkInconsistency): IER-2 — \
                 InternalError outside offer scopes aborts the run"
            ),
            Some(err) => self.map_model_error(err, ErrorScope::Claim),
        }
    }

    fn finish_claim_success(
        &mut self,
        target_pid: ModelProcessId,
        delivery: MappedDeliveryId,
        live_handle: VfsHandle,
        granted_rights_raw: u32,
        mode_raw: u16,
    ) -> VfsModelOutcome {
        let rights =
            VfsRights::try_from_raw(granted_rights_raw).expect("contract-defined granted rights");
        // Idempotent terminal replay: an already-bound live handle
        // resolves to its existing model key (never a second binding).
        let key = match self.registry.resolve_handle_key(live_handle) {
            Some(existing) => existing,
            None => {
                let fresh = self.registry.first_free_handle_key();
                self.registry
                    .bind_live_handle(fresh, target_pid, live_handle)
                    .expect(
                        "CONTRACT-VIOLATION(ReservedFixtureHandleCollision): fresh claim \
                     binding collided with a fixture reservation",
                    );
                fresh
            }
        };
        self.record_handle_entry(
            target_pid,
            NormalizedHandleEntry {
                handle: key,
                rights,
                activation: HandleActivation::Active,
            },
        );
        if let Some(record) = self.recorded.deliveries.get_mut(&delivery) {
            record.state = DeliveryRecordState::Claimed;
            if mode_raw == VFS_HANDLE_DELIVERY_MODE_COPY {
                record.source_terminal_ack = true;
                record.target_claim_ack = false;
            } else {
                record.source_terminal_ack = false;
                record.target_claim_ack = false;
            }
        }
        VfsModelOutcome::HandleClaimed(key)
    }

    fn op_cancel_delivery(
        &mut self,
        source_pid: ModelProcessId,
        delivery: MappedDeliveryId,
    ) -> VfsModelOutcome {
        let live_delivery = match DeliveryMap::resolve(&self.registry, delivery) {
            Ok(d) => d,
            Err(_) => {
                return self.stale_model_outcome(
                    self.stale.shm008_unknown_delivery_at_claim_cancel_scope(),
                )
            }
        };
        let live_source = match PidMap::resolve(&self.registry, source_pid) {
            Ok(p) => p,
            Err(_) => return self.stale_model_outcome(self.stale.shm001_retired_pid_reference()),
        };
        let rid = match RequestAllocator::next_rid(&mut self.registry) {
            Ok(r) => r,
            Err(_) => {
                return self.stale_model_outcome(self.stale.shm011_request_allocator_overflow())
            }
        };
        let req = CancelHandleRequest {
            header: VfsMessageHeader::new(
                VfsOpcode::CancelHandle,
                rid.raw(),
                live_source,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: live_delivery.to_raw(),
        };
        let rsp = self.live.send_cancel_handle(&req);
        self.verify_reply(&rsp.header, rid, live_source, VfsOpcode::CancelHandle);
        match reply_vfs_error(&rsp.header) {
            None => {
                self.finish_cancel_model_update(source_pid, delivery);
                VfsModelOutcome::Success
            }
            Some(VfsError::Interrupted) => {
                // FP-VFS-004 reconciliation: observe the terminal record.
                match self.live.server().validation_delivery_view(live_delivery) {
                    Some(view) if view.state_raw == 2 => {
                        self.finish_cancel_model_update(source_pid, delivery);
                        VfsModelOutcome::Success
                    }
                    _ => panic!(
                        "FATAL-INFRASTRUCTURE(PostCommitSnapshotInvisible): \
                         committed cancellation not observable (D3-IF-007)"
                    ),
                }
            }
            // Second cancel surfaces NotFound-class: a natural live
            // outcome mapped to the model outcome, NOT a violation.
            Some(VfsError::NotFound) => VfsModelOutcome::NotFound,
            Some(VfsError::InternalError) => panic!(
                "FATAL-INFRASTRUCTURE(CancelCrossLinkInconsistency): IER-2 — \
                 InternalError outside offer scopes aborts the run"
            ),
            Some(err) => self.map_model_error(err, ErrorScope::Cancel),
        }
    }

    fn finish_cancel_model_update(
        &mut self,
        source_pid: ModelProcessId,
        delivery: MappedDeliveryId,
    ) {
        if let Some(record) = self.recorded.deliveries.get_mut(&delivery) {
            let was_move = record.mode == DeliveryMode::Move;
            record.state = DeliveryRecordState::Cancelled;
            if was_move {
                // D3-IF-006: restore the source activation (deterministic
                // smallest pending-move key of the source pid).
                if let Some(handles) = self.recorded.process_handles.get_mut(&source_pid) {
                    if let Some((_, entry)) = handles
                        .iter_mut()
                        .find(|(_, entry)| entry.activation == HandleActivation::PendingMove)
                    {
                        entry.activation = HandleActivation::Active;
                    }
                }
            }
        }
    }

    fn op_insert_handle(
        &mut self,
        pid: ModelProcessId,
        object: ModelObjectId,
        rights: VfsRights,
    ) -> VfsModelOutcome {
        let live_pid = match PidMap::resolve(&self.registry, pid) {
            Ok(p) => p,
            Err(_) => return self.stale_model_outcome(self.stale.shm001_retired_pid_reference()),
        };
        let principal = self.registry.fixture_principal();
        let primary_group = self.primary_group();
        // Fixture object provisioning (adapter-internal fixture setup; the
        // canonical ValidationVfsFixtureHarness surface is
        // BLOCKED-ON-LIVE-SURFACE per LE-05-R3, so installation uses the
        // public production primitives: driver create/open + OFT
        // allocation, never kernel/test-only helpers).
        // The fixture install flags must be identical for the driver
        // handle state and the OFT entry: the live integrity checks
        // (claim replay, cancellation cross-validation) compare them.
        let install_flags = OpenFlags::RDWR | OpenFlags::CREATE;
        let driver_handle = match self.object_fixtures.get(&object) {
            Some((_, path)) => {
                let path = path.clone();
                let (driver, fs) = self
                    .live
                    .server_mut()
                    .get_driver_and_fs_mut(self.fixture_driver_id)
                    .expect("fixture driver registered at initialization");
                match driver.open(
                    &path,
                    install_flags,
                    FileMode::S_IRWXU,
                    fs,
                    principal,
                    primary_group,
                    rights,
                ) {
                    Ok(handle) => handle,
                    Err(VfsError::NotFound) => return VfsModelOutcome::NotFound,
                    Err(err) => return self.map_model_error(err, ErrorScope::Insert),
                }
            }
            None => {
                let path = normalize_path_bytes(alloc::format!("/f{}", object.raw()).as_bytes())
                    .expect("deterministic fixture object path");
                let (driver, fs) = self
                    .live
                    .server_mut()
                    .get_driver_and_fs_mut(self.fixture_driver_id)
                    .expect("fixture driver registered at initialization");
                let handle = driver
                    .create(
                        &path,
                        install_flags,
                        FileMode::S_IRWXU,
                        fs,
                        principal,
                        primary_group,
                        rights,
                    )
                    .expect("fixture node provisioning is FATAL-INFRASTRUCTURE");
                let node = fs.lookup(&path).expect("fixture node just created");
                self.object_fixtures.insert(object, (node, path));
                handle
            }
        };
        let node = self
            .object_fixtures
            .get(&object)
            .map(|(node, _)| *node)
            .expect("object provisioned above");
        // D4-IF-010 object identity registration.
        match ObjectIdentityRegistry::register(&mut self.registry, pid, object, node) {
            Ok(_) => {}
            Err(MapError::AlreadyExistsMapping) => {
                // Roll back the live fixture handle opened for the
                // duplicate tuple: nothing is installed.
                if let Ok((driver, fs)) = self
                    .live
                    .server_mut()
                    .get_driver_and_fs_mut(self.fixture_driver_id)
                {
                    let _ = driver.close(driver_handle, fs);
                }
                return self.stale_model_outcome(self.stale.shm018_duplicate_object_registration());
            }
            Err(_) => {
                if let Ok((driver, fs)) = self
                    .live
                    .server_mut()
                    .get_driver_and_fs_mut(self.fixture_driver_id)
                {
                    let _ = driver.close(driver_handle, fs);
                }
                return self.stale_model_outcome(self.stale.shm017_unknown_object_pre_mutation());
            }
        }
        let live_ctx = match self
            .live
            .server_mut()
            .process_security()
            .binding_table()
            .resolve_process_context(live_pid)
        {
            Ok(ctx) => ctx,
            Err(_) => {
                if let Ok((driver, fs)) = self
                    .live
                    .server_mut()
                    .get_driver_and_fs_mut(self.fixture_driver_id)
                {
                    let _ = driver.close(driver_handle, fs);
                }
                return VfsModelOutcome::NotFound;
            }
        };
        let epoch = self
            .live
            .server_mut()
            .process_security()
            .context_table()
            .current_epoch(live_ctx)
            .expect("bound context exists");
        match self.live.server_mut().open_files_mut().allocate(
            live_pid,
            self.fixture_driver_id,
            driver_handle,
            install_flags,
            FileMode::S_IRWXU,
            rights,
            live_ctx,
            epoch,
            None,
        ) {
            Ok(handle) => {
                let key = self.registry.first_free_handle_key();
                self.registry.bind_live_handle(key, pid, handle).expect(
                    "CONTRACT-VIOLATION(ReservedFixtureHandleCollision): fixture \
                     install collided with a reserved value",
                );
                // D4-IF-006: deterministic lowest-free fd allocation.
                let _fd = FdAllocator::allocate_lowest_free(&mut self.registry, pid);
                self.record_handle_entry(
                    pid,
                    NormalizedHandleEntry {
                        handle: key,
                        rights,
                        activation: HandleActivation::Active,
                    },
                );
                VfsModelOutcome::Success
            }
            Err(VfsError::TooManyOpenFilesGlobal) => VfsModelOutcome::TooManyOpenFilesGlobal,
            Err(err) => self.map_model_error(err, ErrorScope::Insert),
        }
    }

    // -- shared dispatch helpers -------------------------------------------

    /// The fixture credentials with the configured identity constants
    /// (D4-IF-009) and caller-supplied rights.
    fn fixture_credentials(&self, rights: VfsRights) -> VfsCredentials {
        let mut credentials = VfsCredentials::new(
            self.registry.fixture_principal(),
            self.primary_group(),
            rights,
        );
        for &group in self
            .registry
            .fixture_groups()
            .iter()
            .filter(|group| **group != self.primary_group())
        {
            credentials
                .add_supplementary_group(group)
                .expect("fixture groups are distinct and bounded (D4-IF-009)");
        }
        credentials
    }

    /// The primary fixture group; a missing group set is
    /// FATAL-INFRASTRUCTURE (D4-SHM-016).
    fn primary_group(&self) -> GroupId {
        *self.registry.fixture_groups().iter().next().expect(
            "FATAL-INFRASTRUCTURE(FixtureGroupSetMissing): D4-SHM-016 — \
             the fixture group set is empty",
        )
    }

    /// The D4-IF-003 epoch expectation for a pid's bound context
    /// (ABSENT when the pid has no binding).
    fn epoch_of_pid(&self, pid: ModelProcessId) -> EpochValue {
        match self.recorded.process_contexts.get(&pid) {
            Some(label) => self.registry.expected_epoch(*label),
            None => EpochValue::ABSENT,
        }
    }

    /// Whether the current operation's event log contains a completed
    /// pre-commit rollback (SOP-008) for the given operation tag.
    fn observed_rollback(&self, tag: OperationTag) -> bool {
        self.bridge.borrow().events().iter().any(|event| {
            matches!(
                event,
                HookEvent::Observation {
                    point: HookPoint::Sop008PostTransactionRollback(observed),
                    ..
                } if *observed == tag
            )
        })
    }

    /// Whether the current event log contains a completed rollback inside
    /// a delivery cancellation (Copy or Move). Used by CleanupProcess: an
    /// FP-VFS-003 injection inside a phase-0B cancellation rolls back
    /// within `cancel_handle_delivery` (which then returns an error),
    /// leaving the live state already restored.
    fn observed_any_cancel_rollback(&self) -> bool {
        self.bridge.borrow().events().iter().any(|event| {
            matches!(
                event,
                HookEvent::Observation {
                    point: HookPoint::Sop008PostTransactionRollback(
                        OperationTag::CancelCopy | OperationTag::CancelMove
                    ),
                    ..
                }
            )
        })
    }

    /// Reply identity verification (SHM-012): the reply must echo the
    /// deterministic request id, the mapped actor pid and the opcode.
    fn verify_reply(
        &self,
        header: &VfsReplyHeader,
        rid: RequestId,
        pid: ProcessId,
        opcode: VfsOpcode,
    ) {
        if header.request_id != rid.raw()
            || header.pid != pid
            || header.opcode != opcode.raw()
            || !is_supported_abi_version(header.abi_version)
        {
            let fatal = self.stale.shm012_echoed_reply_id_mismatch();
            panic!("FATAL-INFRASTRUCTURE({fatal:?}): reply identity does not echo the request");
        }
    }

    /// Map a stale-catalogue translation to its model outcome
    /// (D4-STALE-HANDLE-MAP `model_outcome` column).
    fn stale_model_outcome(&self, translation: crate::stale::StaleTranslation) -> VfsModelOutcome {
        translation
            .model_outcome()
            .unwrap_or(VfsModelOutcome::InternalError)
    }

    /// Scope-aware live-error mapping per OUTCOME-ERROR-MAPPING.
    /// MODEL-OUTCOME rows map to model outcomes; CONTRACT-VIOLATION,
    /// UNREACHABLE and FATAL-INFRASTRUCTURE rows fail the run (the frozen
    /// verification obligation: "asserted never to appear").
    fn map_model_error(&self, err: VfsError, scope: ErrorScope) -> VfsModelOutcome {
        match classify_live_error(&err) {
            LiveResultClassification::ModelOutcome => match err {
                VfsError::NotFound => VfsModelOutcome::NotFound,
                VfsError::PermissionDenied => VfsModelOutcome::PermissionDenied,
                VfsError::AlreadyExists => VfsModelOutcome::AlreadyExists,
                VfsError::BadHandle => VfsModelOutcome::BadHandle,
                VfsError::TooManyOpenFilesGlobal => VfsModelOutcome::TooManyOpenFilesGlobal,
                VfsError::Busy => VfsModelOutcome::Busy,
                VfsError::Revoked => VfsModelOutcome::Revoked,
                VfsError::InternalError => match scope {
                    ErrorScope::Offer => VfsModelOutcome::InternalError,
                    _ => panic!(
                        "FATAL-INFRASTRUCTURE(InternalErrorOutsideOfferScope): \
                         IER-2 — aborts the run"
                    ),
                },
                other => panic!("CONTRACT-VIOLATION(UnmappedModelArm): {other:?}"),
            },
            LiveResultClassification::ContractViolation => panic!(
                "CONTRACT-VIOLATION({err:?}): OUTCOME-ERROR-MAPPING — occurrence fails the run"
            ),
            LiveResultClassification::IgnoredNondeterministicTransport => panic!(
                "CONTRACT-VIOLATION(TransportClassUnderInProcessTransport): {err:?} — \
                 asserted never to appear under RAC-SCOPE-03"
            ),
            LiveResultClassification::Unreachable => {
                panic!("CONTRACT-VIOLATION(UnreachableErrorAppeared): {err:?}")
            }
            LiveResultClassification::FatalInfrastructure => {
                panic!("FATAL-INFRASTRUCTURE({err:?}): run aborted")
            }
        }
    }

    /// Any unexpected live error under an administrative operation is a
    /// contract violation (adapter sequencing defect).
    fn contract_violation_unexpected(&self, err: VfsError) -> ! {
        panic!(
            "CONTRACT-VIOLATION(UnexpectedLiveError): {err:?} under an \
             administrative operation — adapter sequencing defect"
        )
    }
}

/// The OUTCOME-ERROR-MAPPING operation scope for scope-sensitive rows
/// (InternalError is a model arm only in offer scopes; IER-2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ErrorScope {
    Offer,
    Claim,
    Cancel,
    Insert,
}

/// Parse a reply header result code into the frozen `VfsError` domain
/// (the wire discriminants of `crates/veridian-vfs-core/src/error.rs`;
/// `VfsResultCode::from_result_code` is crate-private, so the adapter
/// maps the frozen table directly).
fn reply_vfs_error(header: &VfsReplyHeader) -> Option<VfsError> {
    if header.result == VfsResultCode::SUCCESS {
        return None;
    }
    Some(match header.result.0 {
        -1 => VfsError::NotFound,
        -2 => VfsError::PermissionDenied,
        -3 => VfsError::AlreadyExists,
        -4 => VfsError::NotDirectory,
        -5 => VfsError::IsDirectory,
        -6 => VfsError::InvalidInput,
        -7 => VfsError::IoError,
        -8 => VfsError::Unsupported,
        -9 => VfsError::FileTooLarge,
        -10 => VfsError::NoSpace,
        -11 => VfsError::ReadOnly,
        -12 => VfsError::BrokenPipe,
        -13 => VfsError::Interrupted,
        -14 => VfsError::WouldBlock,
        -15 => VfsError::InvalidFd,
        -16 => VfsError::TooManyOpenFiles,
        -17 => VfsError::BadHandle,
        -18 => VfsError::InvalidPath,
        -19 => VfsError::InvalidBuffer,
        -20 => VfsError::InvalidOpcode,
        -21 => VfsError::InvalidMessageSize,
        -22 => VfsError::InvalidAbiVersion,
        -23 => VfsError::InvalidResultCode,
        -24 => VfsError::InvalidReservedField,
        -25 => VfsError::InvalidFlags,
        -30 => VfsError::TooManyMounts,
        -31 => VfsError::MountNotFound,
        -32 => VfsError::InvalidMount,
        -33 => VfsError::TooManyNamespaces,
        -34 => VfsError::NamespaceNotFound,
        -35 => VfsError::InvalidNamespace,
        -36 => VfsError::TooManyDrivers,
        -37 => VfsError::DriverNotFound,
        -38 => VfsError::TooManyOpenFilesGlobal,
        -39 => VfsError::ProcessNotBound,
        -40 => VfsError::CrossDevice,
        -41 => VfsError::DirectoryNotEmpty,
        -42 => VfsError::Busy,
        -43 => VfsError::Revoked,
        -99 => VfsError::InternalError,
        other => panic!(
            "FATAL-INFRASTRUCTURE(InvalidResultCode): SHM-012 class — \
             unknown reply code {other}"
        ),
    })
}

impl FixtureIdentities for RealVfsAdapter {
    fn fixture_namespace(&self) -> NamespaceId {
        self.registry.fixture_namespace()
    }

    fn fixture_principal(&self) -> PrincipalId {
        self.registry.fixture_principal()
    }

    fn fixture_groups(&self) -> &BTreeSet<GroupId> {
        self.registry.fixture_groups()
    }
}

impl VfsSnapshotProvider for RealVfsAdapter {
    fn capture_pre_op(&mut self) -> NormalizedVfsSnapshot {
        let snapshot = self.current_snapshot();
        self.last_pre_op_digest = Some(snapshot.digest());
        snapshot
    }

    fn capture_post_op(&mut self) -> NormalizedVfsSnapshot {
        let snapshot = self.current_snapshot();
        self.last_post_op_digest = Some(snapshot.digest());
        snapshot
    }

    fn snapshot_digest(&self, snapshot: &NormalizedVfsSnapshot) -> SnapshotDigest {
        snapshot.digest()
    }
}

/// Generic Foundation bridge (VAL-INV-008): a scenario harness over the
/// adapter, implementing `veridian_validation_core::SystemUnderTest` with
/// the contracted Operation/Outcome/Snapshot types.
///
/// `apply` delegates to [`RealVfsAdapter::dispatch`] and therefore carries
/// the same Phase 2 scaffolding status; `snapshot` is fully operational
/// through the D3 provider.
#[derive(Clone, Debug)]
pub struct VfsScenarioHarness {
    adapter: RealVfsAdapter,
}

impl VfsScenarioHarness {
    pub fn new(adapter: RealVfsAdapter) -> Self {
        Self { adapter }
    }

    pub const fn adapter(&self) -> &RealVfsAdapter {
        &self.adapter
    }

    pub fn adapter_mut(&mut self) -> &mut RealVfsAdapter {
        &mut self.adapter
    }
}

impl SystemUnderTest for VfsScenarioHarness {
    type Operation = VfsModelOperation;
    type Outcome = VfsModelOutcome;
    type Snapshot = NormalizedVfsSnapshot;

    fn is_success(outcome: &Self::Outcome) -> bool {
        outcome.is_success_form()
    }

    fn apply(&mut self, actor: ActorId, operation: &Self::Operation) -> Self::Outcome {
        self.adapter.dispatch(actor, operation)
    }

    fn snapshot(&self) -> Self::Snapshot {
        self.adapter.current_snapshot()
    }
}

/// Canonical fault-campaign bridge (VAL-INV-037): the harness is directly
/// drivable by `veridian_fault_injection::FaultCampaign` —
/// `apply_with_faults` routes the controller through
/// [`RealVfsAdapter::dispatch_with_faults`], so the systematic
/// per-occurrence rollback matrix (FaultPhase::PreCommitRollbackRequired:
/// exact post-rollback snapshot equality) runs against the live wiring.
impl FaultInjectableSystem for VfsScenarioHarness {
    fn apply_with_faults(
        &mut self,
        actor: ActorId,
        operation: &Self::Operation,
        fault_ctrl: &mut FaultController,
    ) -> Self::Outcome {
        self.adapter
            .dispatch_with_faults(actor, operation, Some(fault_ctrl))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{EpochValue, ModelHandleKey};
    use crate::identity::{MappedDeliveryId, RequestId};
    use crate::ids::{EpochTracker, PidMap};
    use crate::snapshot::{
        DeliveryMode, DeliveryRecordState, HandleActivation, NormalizedDeliveryRecord,
    };
    use veridian_vfs_proto::types::ProcessId;

    fn config() -> AdapterConfiguration {
        let mut groups = BTreeSet::new();
        groups.insert(GroupId::new(10));
        groups.insert(GroupId::new(11));
        AdapterConfiguration {
            fixture_namespace: NamespaceId(1),
            fixture_principal: PrincipalId::new(1000),
            fixture_groups: groups,
            request_id_seed: 1,
        }
    }

    #[test]
    fn adapter_instantiates_with_fixture_constants() {
        let adapter = RealVfsAdapter::new(config());
        assert_eq!(adapter.fixture_namespace(), NamespaceId(1));
        assert_eq!(adapter.fixture_principal(), PrincipalId::new(1000));
        assert_eq!(adapter.fixture_groups().len(), 2);
        assert_eq!(adapter.transport(), TransportBinding::InProcess);
        assert_eq!(adapter.registry().scenario_instance_epoch(), 1);
        // The fixture namespace topology is present from initialization.
        assert!(adapter
            .recorded_view()
            .namespace_topology
            .contains_key(&NamespaceId(1)));
    }

    #[test]
    fn snapshot_provider_digest_requirements() {
        let mut adapter = RealVfsAdapter::new(config());
        let pid = ModelProcessId::new(1);
        adapter.record_process_binding(pid, NamespaceId(1));
        adapter.record_process_creds(pid, VfsRights::READ_DATA);
        adapter.record_handle_entry(
            pid,
            NormalizedHandleEntry {
                handle: ModelHandleKey::new(3),
                rights: VfsRights::READ_DATA,
                activation: HandleActivation::Active,
            },
        );

        // D3-IF-010: identical state yields identical digests across
        // captures.
        let pre1 = adapter.capture_pre_op();
        let pre2 = adapter.capture_pre_op();
        assert_eq!(pre1, pre2);
        assert_eq!(
            adapter.snapshot_digest(&pre1),
            adapter.snapshot_digest(&pre2)
        );
        assert_eq!(adapter.last_pre_op_digest(), Some(pre1.digest()));

        // State change changes the digest.
        adapter.record_process_binding(ModelProcessId::new(2), NamespaceId(1));
        let post = adapter.capture_post_op();
        assert_ne!(post.digest(), pre1.digest());
        assert_eq!(adapter.last_post_op_digest(), Some(post.digest()));
    }

    #[test]
    fn context_epochs_derive_from_the_epoch_tracker() {
        let mut adapter = RealVfsAdapter::new(config());
        let label = ModelContextLabel::new(7);
        adapter.registry_mut().initialize_epoch(label);
        let snap = adapter.current_snapshot();
        assert_eq!(snap.context_epochs.get(&label), Some(&EpochValue::INITIAL));
        adapter.registry_mut().advance_epoch(label).unwrap();
        assert_eq!(
            adapter.current_snapshot().context_epochs.get(&label),
            Some(&EpochValue::new(2))
        );
    }

    #[test]
    fn cleanup_exposes_pre_cleanup_receipts_before_deletion() {
        let mut adapter = RealVfsAdapter::new(config());
        let pid = ModelProcessId::new(5);
        adapter.record_process_binding(pid, NamespaceId(1));
        adapter.record_handle_entry(
            pid,
            NormalizedHandleEntry {
                handle: ModelHandleKey::new(1),
                rights: VfsRights::READ_DATA,
                activation: HandleActivation::Active,
            },
        );
        adapter.recorded_view();
        // A terminal delivery visible before cleanup (D3-IF-007).
        let mut adapter = adapter;
        adapter.recorded_mut_for_test().deliveries.insert(
            MappedDeliveryId::new(1),
            NormalizedDeliveryRecord {
                mode: DeliveryMode::Copy,
                state: DeliveryRecordState::Claimed,
                source_terminal_ack: true,
                target_claim_ack: true,
                source_epoch: EpochValue::INITIAL,
                target_epoch: EpochValue::INITIAL,
                offer_request_id: RequestId::new(2),
            },
        );
        let receipts = adapter.record_cleanup(pid);
        assert_eq!(receipts.handles_closed, 1);
        assert_eq!(receipts.terminal_deliveries, 1);
        // Receipts exposed before deletion remain observable.
        assert!(adapter
            .recorded_view()
            .pre_cleanup_receipts
            .contains_key(&pid));
        // Pid-owned sections are gone.
        assert!(!adapter.recorded_view().processes.contains(&pid));
        assert!(!adapter.recorded_view().process_handles.contains_key(&pid));
    }

    #[test]
    fn scenario_reseed_reestablishes_fixture_topology() {
        let mut adapter = RealVfsAdapter::new(config());
        adapter.record_process_binding(ModelProcessId::new(1), NamespaceId(1));
        let epoch = adapter.begin_new_scenario_instance(1);
        assert_eq!(epoch, 2);
        assert!(adapter.recorded_view().processes.is_empty());
        assert!(adapter
            .recorded_view()
            .namespace_topology
            .contains_key(&NamespaceId(1)));
        assert_eq!(adapter.last_pre_op_digest(), None);
        assert_eq!(
            PidMap::resolve(adapter.registry(), ModelProcessId::new(1)),
            Err(crate::error::MapError::MapMissing)
        );
    }

    #[test]
    fn determinism_witness_identical_construction_identical_digest() {
        // RAC-DET-01: two adapters constructed identically produce
        // identical canonical state and digests.
        let mut a = RealVfsAdapter::new(config());
        let mut b = RealVfsAdapter::new(config());
        for adapter in [&mut a, &mut b] {
            adapter.record_process_binding(ModelProcessId::new(9), NamespaceId(1));
            adapter.record_process_creds(ModelProcessId::new(9), VfsRights::ALL);
        }
        assert_eq!(a.capture_post_op().digest(), b.capture_post_op().digest());
    }

    #[test]
    fn generic_foundation_bridge_types() {
        // VAL-INV-008 integration witness: the harness implements
        // SystemUnderTest with the contracted associated types.
        fn assert_sut<
            T: SystemUnderTest<
                Operation = VfsModelOperation,
                Outcome = VfsModelOutcome,
                Snapshot = NormalizedVfsSnapshot,
            >,
        >() {
        }
        assert_sut::<VfsScenarioHarness>();

        let harness = VfsScenarioHarness::new(RealVfsAdapter::new(config()));
        let snap = SystemUnderTest::snapshot(&harness);
        assert!(snap.namespace_topology.contains_key(&NamespaceId(1)));
        assert!(VfsScenarioHarness::is_success(&VfsModelOutcome::Success));
        assert!(!VfsScenarioHarness::is_success(&VfsModelOutcome::Busy));
    }

    #[test]
    fn pid_registration_flows_through_the_adapter_registry() {
        let mut adapter = RealVfsAdapter::new(config());
        let model = ModelProcessId::new(3);
        PidMap::register(adapter.registry_mut(), model, ProcessId::new(30)).unwrap();
        assert_eq!(
            PidMap::resolve(adapter.registry(), model),
            Ok(ProcessId::new(30))
        );
    }
}

// Test-only mutation access used to seed delivery records without the
// Phase 2 wiring; never part of the production surface.
impl RealVfsAdapter {
    #[cfg(test)]
    fn recorded_mut_for_test(&mut self) -> &mut NormalizedVfsSnapshot {
        &mut self.recorded
    }
}
