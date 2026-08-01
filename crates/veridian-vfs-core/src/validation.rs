//! Validation instrumentation surface (SOP-001..010 / FP-VFS-001..005).
//!
//! Compiled ONLY under the `validation` feature (off by default). Without
//! the feature this module does not exist and no hook field, checkpoint or
//! observation point is present anywhere in the crate: production builds
//! are bit-for-bit identical to the un-instrumented canonical VFS.
//!
//! The crate itself embeds NO fault logic and NO identity logic here
//! (VAL-INV-010): every checkpoint delegates the proceed/fail decision to
//! an externally supplied [`ValidationHooks`] carrier owned by the
//! validation adapter. The canonical fault machinery
//! (`veridian-fault-injection` `FaultController` semantics) lives entirely
//! behind that trait boundary.
//!
//! Contract authority (frozen, read-only):
//! - `docs/integrations/validation-sandbox/V3C/VFS-FAULT-POINTS.tsv`
//!   (FP-VFS-001..005 canonical points);
//! - `docs/integrations/validation-sandbox/V3C/OPERATION-FAULT-BINDING.tsv`
//!   (per-operation applicability);
//! - `docs/integrations/validation-sandbox/V3C/ROLLBACK-COMMIT-POINTS.tsv`
//!   (paired-write windows and rollback obligations);
//! - `docs/integrations/validation-sandbox/V3D/contracts/SNAPSHOT-OBSERVATION-POINTS.tsv`
//!   (SOP-001..010 triggers and obligations).

use alloc::rc::Rc;
use core::cell::RefCell;
use core::fmt;

/// The operation context carried by every fault-point-aligned hook so the
/// external controller can attribute checkpoints to model operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationTag {
    /// OfferCopy: `offer_delegated_handle_with_request`.
    OfferCopy,
    /// OfferMove: `offer_moved_handle_with_request`.
    OfferMove,
    /// ClaimDelivery (Copy mode): `claim_copied_handle`.
    ClaimCopy,
    /// ClaimDelivery (Move mode): `claim_moved_handle`.
    ClaimMove,
    /// CancelDelivery (Copy mode): `cancel_handle_delivery`.
    CancelCopy,
    /// CancelDelivery (Move mode): `cancel_moved_handle`.
    CancelMove,
    /// CleanupProcess: `cleanup_process` phase 0B cancellation window.
    Cleanup,
    /// SetupSecurityContext: `SecurityContextTable::create_context`.
    SetupSecurityContext,
    /// RemoveSecurityContext: `VfsServer::remove_security_context`.
    RemoveSecurityContext,
    /// BindProcessContext: adapter-composed binding (direct table write).
    BindProcessContext,
}

/// Instrumentation points exposed by the canonical VFS crate.
///
/// Fault-point-aligned checkpoints (FP-VFS-002/003/004) return a
/// [`HookDirective`]; lifecycle observation points (SOP-006/007/008/009)
/// are fire-and-forget observations via [`HookCarrier::observe`].
/// SOP-001/005/010 are adapter-layer points (no live instrumentation) and
/// SOP-002/003/004 are recorded as the checkpoint events themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookPoint {
    /// FP-VFS-002: after all live admission checks passed, before the
    /// first state write.
    Fp002AfterAdmission(OperationTag),
    /// FP-VFS-003: after the first state write, before the operation's
    /// commit point. Failing here carries the PreCommitRollbackRequired
    /// obligation (SOP-003) and MUST be followed by SOP-008 once the
    /// pre-operation state is restored.
    Fp003AfterFirstMutation(OperationTag),
    /// FP-VFS-004: after the commit writes, before response construction
    /// (wire opcode handlers only; synchronous administrative operations
    /// collapse into FP-VFS-005 per OPERATION-FAULT-BINDING).
    Fp004AfterCommit(OperationTag),
    /// SOP-006: a terminal receipt record is fully visible (both
    /// acknowledgement flags) immediately before its deletion.
    Sop006PreDeleteTerminalReceipt,
    /// SOP-007: the acknowledged receipt deletion has completed; record
    /// absence is the deterministic expectation.
    Sop007PostAckDeletion,
    /// SOP-008: PreCommitRollbackRequired rollback has executed; the
    /// snapshot equals the pre-operation snapshot.
    Sop008PostTransactionRollback(OperationTag),
    /// SOP-009: `cleanup_process` successful return barrier; report
    /// counters and unbind booleans are exposed for response-domain
    /// comparison.
    Sop009PostCleanupBarrier,
}

/// Decision returned by an external fault controller for a checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookDirective {
    /// Proceed normally; no injected fault at this occurrence.
    Proceed,
    /// FP-VFS-002 injection: fail with zero mutations (no rollback
    /// obligation exists because nothing was written).
    FailBeforeMutation,
    /// FP-VFS-003 injection: fail and restore the pre-operation state
    /// before surfacing the fault (PreCommitRollbackRequired).
    FailPreCommitRollback,
    /// FP-VFS-004 injection: the commit stands; drop the response
    /// (transport-loss class, reconciled via post-commit snapshot
    /// observation per OUTCOME-ERROR-MAPPING).
    DropResponse,
}

/// SOP-006 pre-delete terminal receipt view (D3-IF-007 anchor).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalReceiptView {
    pub delivery_id: crate::security::HandleDeliveryId,
    pub source_terminal_acknowledged: bool,
    pub target_claim_acknowledged: bool,
}

/// SOP-009 cleanup barrier view (report domain).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CleanupBarrierView {
    pub closed_handles: u16,
    pub revoked_delegations: u16,
    pub removed_delegations: u16,
    pub cancelled_deliveries: u16,
    pub namespace_unbound: bool,
    pub security_unbound: bool,
}

/// Payload attached to lifecycle observations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationPayload {
    None,
    TerminalReceipt(TerminalReceiptView),
    CleanupBarrier(CleanupBarrierView),
}

/// The external instrumentation contract. Implemented by the validation
/// adapter's hook bridge; the canonical VFS crate never decides here.
pub trait ValidationHooks {
    /// A fault-point-aligned checkpoint. The implementor records the
    /// observation (SOP-002/003/004 alignment) and returns the directive
    /// for this occurrence.
    fn checkpoint(&mut self, point: HookPoint) -> HookDirective;

    /// A lifecycle observation point (SOP-006/007/008/009). Never
    /// influences control flow: snapshot capture never mutates live
    /// state (SOP-005 note).
    fn observe(&mut self, point: HookPoint, payload: ObservationPayload);
}

/// Shared, cloneable carrier for a [`ValidationHooks`] implementor.
///
/// `Rc`-shared because one logical hook bridge is installed across the
/// server and its nested paired-write tables; occurrence counting and
/// event recording stay unified. Single-threaded deterministic execution
/// only (RAC-DET / RAC-SCOPE-03 in-process transport).
#[derive(Clone, Default)]
pub struct HookCarrier {
    inner: Option<Rc<RefCell<dyn ValidationHooks>>>,
}

impl HookCarrier {
    /// Wrap a shared hooks implementor.
    pub fn new(hooks: Rc<RefCell<dyn ValidationHooks>>) -> Self {
        Self { inner: Some(hooks) }
    }

    /// An empty carrier: every checkpoint resolves to
    /// [`HookDirective::Proceed`].
    pub const fn empty() -> Self {
        Self { inner: None }
    }

    /// Run a checkpoint; `Proceed` when no hooks are installed.
    pub fn checkpoint(&self, point: HookPoint) -> HookDirective {
        match &self.inner {
            Some(hooks) => hooks.borrow_mut().checkpoint(point),
            None => HookDirective::Proceed,
        }
    }

    /// Record an observation; no-op when no hooks are installed.
    pub fn observe(&self, point: HookPoint, payload: ObservationPayload) {
        if let Some(hooks) = &self.inner {
            hooks.borrow_mut().observe(point, payload);
        }
    }
}

impl fmt::Debug for HookCarrier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HookCarrier")
            .field("installed", &self.inner.is_some())
            .finish()
    }
}

/// The hook slot stored (under cfg) on every instrumented owner.
pub type ValidationHookSlot = Option<HookCarrier>;

/// Checkpoint helper for owners holding a slot: `Proceed` when the slot
/// is empty.
pub fn checkpoint_slot(slot: &ValidationHookSlot, point: HookPoint) -> HookDirective {
    match slot {
        Some(carrier) => carrier.checkpoint(point),
        None => HookDirective::Proceed,
    }
}

/// Observation helper for owners holding a slot.
pub fn observe_slot(slot: &ValidationHookSlot, point: HookPoint, payload: ObservationPayload) {
    if let Some(carrier) = slot {
        carrier.observe(point, payload);
    }
}

/// FP-VFS-004 reconciliation view over a committed delivery record,
/// exposing only wire-visible facts (no internal table positions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidationDeliveryView {
    pub delivery_id: crate::security::HandleDeliveryId,
    /// `VFS_HANDLE_DELIVERY_MODE_COPY` (1) or `VFS_HANDLE_DELIVERY_MODE_MOVE` (2).
    pub mode_raw: u16,
    /// 0 = Pending, 1 = Claimed, 2 = Cancelled.
    pub state_raw: u8,
    pub source_pid: crate::types::ProcessId,
    pub target_pid: crate::types::ProcessId,
    pub target_handle: crate::types::VfsHandle,
    pub granted_rights: crate::security::VfsRights,
    pub source_terminal_acknowledged: bool,
    pub target_claim_acknowledged: bool,
    pub offer_request_id: u64,
}

/// FP-VFS-004 reconciliation view over a committed open-file entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidationOpenFileView {
    pub handle: crate::types::VfsHandle,
    pub pid: crate::types::ProcessId,
    pub granted_rights: crate::security::VfsRights,
}

/// Project a delivery record onto its wire-visible view.
pub(crate) fn validation_delivery_view_of(
    record: crate::security::HandleDeliveryRecord,
) -> ValidationDeliveryView {
    ValidationDeliveryView {
        delivery_id: record.delivery_id,
        mode_raw: match record.mode {
            crate::security::HandleDeliveryMode::Copy => 1,
            crate::security::HandleDeliveryMode::Move => 2,
        },
        state_raw: match record.state {
            crate::security::HandleDeliveryState::Pending => 0,
            crate::security::HandleDeliveryState::Claimed => 1,
            crate::security::HandleDeliveryState::Cancelled => 2,
        },
        source_pid: record.source_pid,
        target_pid: record.target_pid,
        target_handle: record.target_handle,
        granted_rights: record.granted_rights,
        source_terminal_acknowledged: record.source_terminal_acknowledged,
        target_claim_acknowledged: record.target_claim_acknowledged,
        offer_request_id: record.offer_request_id,
    }
}
