//! Operational fault/observation bridge between the canonical VFS
//! instrumentation hooks (`veridian-vfs-proto` `validation` feature,
//! SOP-001..010 / FP-VFS-001..005) and the canonical fault machinery
//! (`veridian-fault-injection`: `FaultController`, `FaultConfig`,
//! `FaultDecision`, `FaultPointId`).
//!
//! The canonical VFS crate embeds NO fault logic (VAL-INV-010): every
//! checkpoint delegates the proceed/fail decision to this bridge through
//! the `ValidationHooks` trait boundary. Occurrence counting follows the
//! canonical `FaultConfig::FailAtOccurrence` semantics; observed points
//! and injected faults are recorded in the canonical `FaultController`
//! fields (`observed_points`, `injected_faults`) so the established
//! verifier suites (`FaultCampaign`, `RollbackCheck`) remain directly
//! reachable (VAL-INV-037).

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use veridian_fault_injection::{FaultController, FaultDecision, FaultPointId};
use veridian_vfs_proto::validation::{
    HookCarrier, HookDirective, HookPoint, ObservationPayload, ValidationHooks,
};

use crate::fault::FaultPoint;

/// A recorded hook interaction (SSC-033: harness state, never VFS state).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookEvent {
    /// A fault-point-aligned checkpoint and the directive returned for
    /// this occurrence (SOP-002/003/004 observation is this event).
    Checkpoint {
        point: HookPoint,
        directive: HookDirective,
    },
    /// A lifecycle observation point (SOP-006/007/008/009).
    Observation {
        point: HookPoint,
        payload: ObservationPayload,
    },
}

/// The adapter-side hook bridge.
///
/// One bridge per adapter; it is `Rc`-shared with the instrumented VFS
/// owners (`VfsServer`, `HandleDeliveryTable`, `SecurityContextTable`)
/// so occurrence counting and event recording stay unified across every
/// checkpoint site. Single-threaded deterministic execution only
/// (RAC-DET-01 / RAC-SCOPE-03).
#[derive(Clone, Debug, Default)]
pub struct HookBridge {
    controller: Option<FaultController>,
    events: Vec<HookEvent>,
}

impl HookBridge {
    /// An empty bridge: no controller installed, every checkpoint
    /// resolves to `FaultDecision::Continue`.
    pub fn new() -> Self {
        Self {
            controller: None,
            events: Vec::new(),
        }
    }

    /// Install (or clear) the active fault controller for a dispatch.
    pub fn set_controller(&mut self, controller: Option<FaultController>) {
        self.controller = controller;
    }

    /// Remove and return the active controller (observations included).
    pub fn take_controller(&mut self) -> Option<FaultController> {
        self.controller.take()
    }

    /// Drain the recorded hook events.
    pub fn take_events(&mut self) -> Vec<HookEvent> {
        core::mem::take(&mut self.events)
    }

    /// Adapter-layer fault check for FP-VFS-001 / FP-VFS-005 (the adapter
    /// owns these call sites; no live instrumentation is involved).
    pub fn adapter_checkpoint(&mut self, point: FaultPoint) -> FaultDecision {
        let fault_point_id = canonical_point_id(point);
        match &mut self.controller {
            Some(controller) => controller.check(fault_point_id),
            None => FaultDecision::Continue,
        }
    }
}

/// The canonical `FaultPointId` for a catalogue point: the frozen
/// `canonical_point` name with the canonical campaign phase. FP-VFS-004
/// (committed, response dropped) and FP-VFS-005 (terminal observation:
/// the fault may postpone the digest, never alter it) carry the
/// `PostCommitStateCommitted` class — the campaign compares against the
/// committed baseline. FP-VFS-001/002/003 carry the
/// `PreCommitRollbackRequired` class (vacuously exact for the
/// zero-mutation points).
fn canonical_point_id(point: FaultPoint) -> FaultPointId {
    match point {
        FaultPoint::AfterCommitBeforeResponse | FaultPoint::AfterResponseBeforeSnapshot => {
            FaultPointId::post_commit(point.canonical_name())
        }
        FaultPoint::BeforeRequest
        | FaultPoint::AfterAdmissionBeforeMutation
        | FaultPoint::AfterFirstMutationBeforeCommit => {
            FaultPointId::pre_commit(point.canonical_name())
        }
    }
}

/// The catalogue point and fail-directive for a vfs-core checkpoint.
fn hook_point_binding(point: HookPoint) -> Option<(FaultPoint, HookDirective)> {
    match point {
        HookPoint::Fp002AfterAdmission(_) => Some((
            FaultPoint::AfterAdmissionBeforeMutation,
            HookDirective::FailBeforeMutation,
        )),
        HookPoint::Fp003AfterFirstMutation(_) => Some((
            FaultPoint::AfterFirstMutationBeforeCommit,
            HookDirective::FailPreCommitRollback,
        )),
        HookPoint::Fp004AfterCommit(_) => Some((
            FaultPoint::AfterCommitBeforeResponse,
            HookDirective::DropResponse,
        )),
        // Pure lifecycle observations never fail.
        HookPoint::Sop006PreDeleteTerminalReceipt
        | HookPoint::Sop007PostAckDeletion
        | HookPoint::Sop008PostTransactionRollback(_)
        | HookPoint::Sop009PostCleanupBarrier => None,
    }
}

impl ValidationHooks for HookBridge {
    fn checkpoint(&mut self, point: HookPoint) -> HookDirective {
        let directive = match hook_point_binding(point) {
            Some((fault_point, fail_directive)) => {
                let decision = match &mut self.controller {
                    Some(controller) => controller.check(canonical_point_id(fault_point)),
                    None => FaultDecision::Continue,
                };
                if decision == FaultDecision::Fail {
                    fail_directive
                } else {
                    HookDirective::Proceed
                }
            }
            None => HookDirective::Proceed,
        };
        self.events.push(HookEvent::Checkpoint { point, directive });
        directive
    }

    fn observe(&mut self, point: HookPoint, payload: ObservationPayload) {
        self.events.push(HookEvent::Observation { point, payload });
    }
}

/// A shared bridge handle (cloned into the adapter and the VFS owners).
pub type SharedHookBridge = Rc<RefCell<HookBridge>>;

/// Create a shared bridge pair: the adapter keeps the controlling
/// handle; the returned carrier is installed into the instrumented VFS
/// owners (`VfsServer::set_validation_hooks`).
pub fn shared_bridge() -> (SharedHookBridge, HookCarrier) {
    let bridge: SharedHookBridge = Rc::new(RefCell::new(HookBridge::new()));
    let carrier = HookCarrier::new(bridge.clone());
    (bridge, carrier)
}

#[cfg(test)]
mod tests {
    use super::*;
    use veridian_fault_injection::FaultConfig;
    use veridian_vfs_proto::validation::OperationTag;

    #[test]
    fn disabled_bridge_always_proceeds() {
        let mut bridge = HookBridge::new();
        assert_eq!(
            bridge.checkpoint(HookPoint::Fp003AfterFirstMutation(OperationTag::OfferCopy)),
            HookDirective::Proceed
        );
        assert_eq!(
            bridge.adapter_checkpoint(FaultPoint::BeforeRequest),
            FaultDecision::Continue
        );
        assert_eq!(bridge.events().len(), 1);
    }

    #[test]
    fn fail_at_occurrence_drives_directives() {
        let mut bridge = HookBridge::new();
        bridge.set_controller(Some(FaultController::new(FaultConfig::FailAtOccurrence {
            point: FaultPointId::pre_commit("AFTER_FIRST_MUTATION_BEFORE_COMMIT"),
            occurrence: 2,
        })));
        let point = HookPoint::Fp003AfterFirstMutation(OperationTag::OfferCopy);
        assert_eq!(bridge.checkpoint(point), HookDirective::Proceed);
        assert_eq!(
            bridge.checkpoint(point),
            HookDirective::FailPreCommitRollback
        );
        // Exactly one injection recorded in canonical metadata.
        let controller = bridge.take_controller().unwrap();
        assert_eq!(controller.injected_faults.len(), 1);
        assert_eq!(controller.observed_points.len(), 2);
    }

    #[test]
    fn adapter_points_map_to_canonical_names() {
        assert_eq!(
            canonical_point_id(FaultPoint::BeforeRequest).name,
            "BEFORE_REQUEST"
        );
        assert_eq!(
            canonical_point_id(FaultPoint::AfterCommitBeforeResponse).phase,
            veridian_fault_injection::FaultPhase::PostCommitStateCommitted
        );
        // FP-VFS-005 is terminal-observation: post-commit class (the
        // fault may postpone the digest, never alter it).
        assert_eq!(
            canonical_point_id(FaultPoint::AfterResponseBeforeSnapshot).phase,
            veridian_fault_injection::FaultPhase::PostCommitStateCommitted
        );
        assert_eq!(
            canonical_point_id(FaultPoint::AfterFirstMutationBeforeCommit).phase,
            veridian_fault_injection::FaultPhase::PreCommitRollbackRequired
        );
    }

    #[test]
    fn shared_bridge_unifies_counting_across_carriers() {
        let (bridge, carrier) = shared_bridge();
        bridge
            .borrow_mut()
            .set_controller(Some(FaultController::new(FaultConfig::FailAtOccurrence {
                point: FaultPointId::pre_commit("AFTER_ADMISSION_BEFORE_MUTATION"),
                occurrence: 1,
            })));
        assert_eq!(
            carrier.checkpoint(HookPoint::Fp002AfterAdmission(OperationTag::OfferCopy)),
            HookDirective::FailBeforeMutation
        );
        assert_eq!(bridge.borrow().events().len(), 1);
    }
}

impl HookBridge {
    /// The recorded events (inspection helper).
    pub fn events(&self) -> &[HookEvent] {
        &self.events
    }
}
