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

use alloc::collections::BTreeSet;

use veridian_validation_core::{ActorId, SystemUnderTest};
use veridian_vfs_proto::mount::MountId;
use veridian_vfs_proto::namespace::NamespaceId;
use veridian_vfs_proto::security::{GroupId, PrincipalId, VfsRights};

use crate::identity::{ModelContextLabel, ModelProcessId, SeedRecord};
use crate::ids::{D4IdsRegistry, FixtureIdentities};
use crate::operations::{VfsModelOperation, VfsModelOutcome};
use crate::snapshot::{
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
#[derive(Clone, Debug)]
pub struct RealVfsAdapter {
    registry: D4IdsRegistry,
    stale: StaleHandleMap,
    transport: TransportBinding,
    recorded: NormalizedVfsSnapshot,
    last_pre_op_digest: Option<SnapshotDigest>,
    last_post_op_digest: Option<SnapshotDigest>,
}

impl RealVfsAdapter {
    /// Creates the adapter with the fixture identity constants established
    /// before the first SetupProcess/SetupSecurityContext (D4-AGR-011).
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
        Self {
            registry,
            stale: StaleHandleMap::new(),
            transport: TransportBinding::InProcess,
            recorded,
            last_pre_op_digest: None,
            last_post_op_digest: None,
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

    // -- Phase 2 operational surface (scaffolded) -------------------------

    /// Dispatches a model operation through the in-process transport and
    /// maps the live result per OUTCOME-ERROR-MAPPING (RAC-OP-01..12,
    /// RAC-ACT-01: every request carries the explicitly mapped actor).
    ///
    /// Phase 1 scaffolding: the signature and types are complete; the
    /// operational wiring arrives in Phase 2 together with the
    /// D3 observation-point hooks.
    pub fn dispatch(&mut self, actor: ActorId, operation: &VfsModelOperation) -> VfsModelOutcome {
        let _ = (
            actor,
            operation,
            &self.registry,
            &self.stale,
            self.transport,
        );
        todo!(
            "Phase 2 operational wiring: drive VfsServer/VfsClient through \
             InProcessVfsTransport per RAC-OP-01..12 with D3-IF-010 \
             observation points and D4-IF resolution at every id boundary"
        )
    }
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
            adapter.registry().resolve(ModelProcessId::new(1)),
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
        adapter
            .registry_mut()
            .register(model, ProcessId::new(30))
            .unwrap();
        assert_eq!(adapter.registry().resolve(model), Ok(ProcessId::new(30)));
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
