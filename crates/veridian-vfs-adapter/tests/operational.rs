//! Phase 2 operational-wiring integration tests: the twelve model
//! operations driven through the in-process transport with D4 id
//! translation, OUTCOME-ERROR-MAPPING response handling, the canonical
//! fault points (FP-VFS-001..005) and the snapshot observation points
//! (SOP-001..010) — including the mandatory FP-VFS-003 pre-commit
//! rollback obligation verified by snapshot-digest equality (SOP-008)
//! and the canonical `FaultCampaign` matrix (VAL-INV-037).

extern crate alloc;

use alloc::collections::BTreeSet;

use veridian_fault_injection::{
    FaultCampaign, FaultConfig, FaultController, FaultInjectableSystem, FaultPointId,
};
use veridian_validation_core::{ActorId, SystemUnderTest};
use veridian_vfs_adapter::{
    AdapterConfiguration, D4IdsRegistry, DeliveryRecordState, HandleActivation, HookEvent,
    ModelContextLabel, ModelHandleKey, ModelObjectId, ModelProcessId, NormalizedVfsSnapshot,
    PidMap, RealVfsAdapter, VfsModelOperation, VfsModelOutcome, VfsScenarioHarness,
    VfsSnapshotProvider,
};
use veridian_vfs_proto::namespace::NamespaceId;
use veridian_vfs_proto::security::{GroupId, PrincipalId, VfsRights};
use veridian_vfs_proto::validation::{HookPoint, ObservationPayload, OperationTag};
use veridian_vfs_proto::ProcessId;

const ACTOR: ActorId = ActorId(1);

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

fn adapter() -> RealVfsAdapter {
    RealVfsAdapter::new(config())
}

fn src() -> ModelProcessId {
    ModelProcessId::new(1)
}

fn tgt() -> ModelProcessId {
    ModelProcessId::new(2)
}

fn src_ctx() -> ModelContextLabel {
    ModelContextLabel::new(1)
}

fn tgt_ctx() -> ModelContextLabel {
    ModelContextLabel::new(2)
}

fn object() -> ModelObjectId {
    ModelObjectId::new(7)
}

/// A delegable subset of rights (VfsRights::validate_delegable_rights
/// rejects the delegation bits in ALL): used for offer requests.
fn offer_rights() -> VfsRights {
    VfsRights::READ_DATA
}

/// Seed a complete two-process scenario: both pids bound, both contexts
/// created and bound, credentials granted, and one active source handle
/// installed for the source pid.
fn seed_scenario(a: &mut RealVfsAdapter) {
    assert_eq!(
        a.dispatch(ACTOR, &VfsModelOperation::SetupProcess { pid: src() }),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.dispatch(ACTOR, &VfsModelOperation::SetupProcess { pid: tgt() }),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::SetupSecurityContext { label: src_ctx() }
        ),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::SetupSecurityContext { label: tgt_ctx() }
        ),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::BindProcessContext {
                pid: src(),
                label: src_ctx()
            }
        ),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::BindProcessContext {
                pid: tgt(),
                label: tgt_ctx()
            }
        ),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::SetProcessCreds {
                pid: src(),
                rights: VfsRights::ALL
            }
        ),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::SetProcessCreds {
                pid: tgt(),
                rights: VfsRights::ALL
            }
        ),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::InsertHandle {
                pid: src(),
                object: object(),
                rights: VfsRights::ALL
            }
        ),
        VfsModelOutcome::Success
    );
}

fn source_handle_key(a: &RealVfsAdapter) -> ModelHandleKey {
    *a.recorded_view()
        .process_handles
        .get(&src())
        .expect("source pid has handles after InsertHandle")
        .keys()
        .next()
        .expect("at least one handle key")
}

fn offer_copy(a: &mut RealVfsAdapter) -> VfsModelOutcome {
    let handle = source_handle_key(a);
    a.dispatch(
        ACTOR,
        &VfsModelOperation::OfferCopy {
            source_pid: src(),
            target_pid: tgt(),
            source_handle: handle,
            rights: offer_rights(),
        },
    )
}

fn offer_move(a: &mut RealVfsAdapter) -> VfsModelOutcome {
    let handle = source_handle_key(a);
    a.dispatch(
        ACTOR,
        &VfsModelOperation::OfferMove {
            source_pid: src(),
            target_pid: tgt(),
            source_handle: handle,
            rights: offer_rights(),
        },
    )
}

fn observed_rollback(a: &RealVfsAdapter, tag: OperationTag) -> bool {
    a.last_events().iter().any(|event| {
        matches!(
            event,
            HookEvent::Observation {
                point: HookPoint::Sop008PostTransactionRollback(observed),
                ..
            } if *observed == tag
        )
    })
}

// ---------------------------------------------------------------------------
// Operational round trips
// ---------------------------------------------------------------------------

#[test]
fn twelve_operation_round_trip_through_the_live_transport() {
    let mut a = adapter();

    // SetupProcess (x2) + security contexts + bindings + credentials.
    seed_scenario(&mut a);
    let snap = a.capture_post_op();
    assert!(snap.processes.contains(&src()));
    assert!(snap.processes.contains(&tgt()));
    assert!(snap.contexts.contains(&src_ctx()));
    assert_eq!(snap.process_contexts.get(&src()), Some(&src_ctx()));
    assert!(snap.process_creds.contains_key(&src()));

    // Duplicate binding is the model AlreadyExists arm.
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::BindProcessContext {
                pid: src(),
                label: src_ctx()
            }
        ),
        VfsModelOutcome::AlreadyExists
    );

    // InsertHandle duplicate (pid, object) maps through SHM-018.
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::InsertHandle {
                pid: src(),
                object: object(),
                rights: VfsRights::ALL
            }
        ),
        VfsModelOutcome::AlreadyExists
    );

    // OfferCopy -> DeliveryCreated with a Pending record.
    let created = offer_copy(&mut a);
    let mapped = match created {
        VfsModelOutcome::DeliveryCreated(mapped) => mapped,
        other => panic!("expected DeliveryCreated, got {other:?}"),
    };
    {
        let record = &a.recorded_view().deliveries[&mapped];
        assert_eq!(record.state, DeliveryRecordState::Pending);
        assert!(record.source_terminal_ack);
        assert!(!record.target_claim_ack);
    }

    // ClaimDelivery -> HandleClaimed; record becomes Claimed and the
    // target gains an Active handle.
    let claimed = a.dispatch(
        ACTOR,
        &VfsModelOperation::ClaimDelivery {
            target_pid: tgt(),
            delivery: mapped,
        },
    );
    let claimed_key = match claimed {
        VfsModelOutcome::HandleClaimed(key) => key,
        other => panic!("expected HandleClaimed, got {other:?}"),
    };
    assert_eq!(
        a.recorded_view().deliveries[&mapped].state,
        DeliveryRecordState::Claimed
    );
    assert_eq!(
        a.recorded_view().process_handles[&tgt()][&claimed_key].activation,
        HandleActivation::Active
    );

    // Idempotent terminal replay returns the SAME model handle key.
    let replayed = a.dispatch(
        ACTOR,
        &VfsModelOperation::ClaimDelivery {
            target_pid: tgt(),
            delivery: mapped,
        },
    );
    assert_eq!(replayed, VfsModelOutcome::HandleClaimed(claimed_key));

    // OfferMove -> source activation becomes PendingMove (D3-IF-006).
    let moved = offer_move(&mut a);
    let moved_mapped = match moved {
        VfsModelOutcome::DeliveryCreated(m) => m,
        other => panic!("expected DeliveryCreated, got {other:?}"),
    };
    let move_source_key = source_handle_key(&a);
    assert_eq!(
        a.recorded_view().process_handles[&src()][&move_source_key].activation,
        HandleActivation::PendingMove
    );

    // CancelDelivery (Move) -> Success and source activation restored.
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::CancelDelivery {
                source_pid: src(),
                delivery: moved_mapped
            }
        ),
        VfsModelOutcome::Success
    );
    assert_eq!(
        a.recorded_view().deliveries[&moved_mapped].state,
        DeliveryRecordState::Cancelled
    );
    assert_eq!(
        a.recorded_view().process_handles[&src()][&move_source_key].activation,
        HandleActivation::Active
    );

    // Second cancel surfaces the natural NotFound-class terminal outcome.
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::CancelDelivery {
                source_pid: src(),
                delivery: moved_mapped
            }
        ),
        VfsModelOutcome::NotFound
    );

    // RevokeContextEpoch -> epoch incremented in the snapshot view.
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::RevokeContextEpoch { label: src_ctx() }
        ),
        VfsModelOutcome::Success
    );
    assert_eq!(a.current_snapshot().context_epochs[&src_ctx()].raw(), 2);

    // RemoveSecurityContext with no references -> Success; with
    // references -> Busy (tgt context still bound).
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::RemoveSecurityContext { label: tgt_ctx() }
        ),
        VfsModelOutcome::Busy
    );

    // CleanupProcess(src) -> Success with pre-cleanup receipts exposed.
    assert_eq!(
        a.dispatch(ACTOR, &VfsModelOperation::CleanupProcess { pid: src() }),
        VfsModelOutcome::Success
    );
    assert!(a.recorded_view().pre_cleanup_receipts.contains_key(&src()));
    assert!(!a.recorded_view().processes.contains(&src()));

    // Cleanup of an unknown pid is a no-op Success (frozen policy).
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::CleanupProcess {
                pid: ModelProcessId::new(99)
            }
        ),
        VfsModelOutcome::Success
    );
}

#[test]
fn stale_pid_and_delivery_references_map_through_the_catalogue() {
    let mut a = adapter();
    // Unregistered pid -> SHM-001 -> model NotFound.
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::SetProcessCreds {
                pid: ModelProcessId::new(42),
                rights: VfsRights::ALL
            }
        ),
        VfsModelOutcome::NotFound
    );
    // Unregistered context -> SHM-002 -> model NotFound.
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::RevokeContextEpoch {
                label: ModelContextLabel::new(77)
            }
        ),
        VfsModelOutcome::NotFound
    );
    seed_scenario(&mut a);
    // Unknown delivery -> SHM-008 -> model NotFound.
    assert_eq!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::ClaimDelivery {
                target_pid: tgt(),
                delivery: veridian_vfs_adapter::MappedDeliveryId::new(999)
            }
        ),
        VfsModelOutcome::NotFound
    );
}

#[test]
fn live_wiring_is_deterministic_across_identical_runs() {
    // RAC-DET-01: identical operation sequences over identically
    // constructed adapters yield identical canonical digests.
    let run = || {
        let mut a = adapter();
        seed_scenario(&mut a);
        let created = offer_copy(&mut a);
        let mapped = match created {
            VfsModelOutcome::DeliveryCreated(m) => m,
            other => panic!("expected DeliveryCreated, got {other:?}"),
        };
        let _ = a.dispatch(
            ACTOR,
            &VfsModelOperation::ClaimDelivery {
                target_pid: tgt(),
                delivery: mapped,
            },
        );
        a.capture_post_op().digest()
    };
    assert_eq!(run(), run());
}

// ---------------------------------------------------------------------------
// FP-VFS-003 pre-commit rollback obligation (SOP-003 / SOP-008)
// ---------------------------------------------------------------------------

#[test]
fn fp_vfs_003_offer_copy_rollback_restores_the_pre_operation_snapshot() {
    let mut a = adapter();
    seed_scenario(&mut a);
    let pre = a.capture_pre_op();

    let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
        point: FaultPointId::pre_commit("AFTER_FIRST_MUTATION_BEFORE_COMMIT"),
        occurrence: 1,
    });
    let handle = source_handle_key(&a);
    let outcome = a.dispatch_with_faults(
        ACTOR,
        &VfsModelOperation::OfferCopy {
            source_pid: src(),
            target_pid: tgt(),
            source_handle: handle,
            rights: offer_rights(),
        },
        Some(&mut ctrl),
    );
    // The injected fault surfaces a non-compared placeholder outcome...
    assert_eq!(outcome, VfsModelOutcome::InternalError);
    // ...with exactly one canonical injection recorded...
    assert_eq!(ctrl.injected_faults.len(), 1);
    assert_eq!(ctrl.injected_faults[0].occurrence, 1);
    // ...SOP-008 rollback completion observed...
    assert!(observed_rollback(&a, OperationTag::OfferCopy));
    // ...and the post-rollback snapshot EQUALS the pre-operation snapshot
    // (the contractual rollback equivalence predicate).
    let post = a.capture_post_op();
    assert_eq!(post.digest(), pre.digest());
    assert_eq!(post, pre);

    // The single retry with identical deterministic inputs commits fully.
    let retry = a.dispatch_with_faults(
        ACTOR,
        &VfsModelOperation::OfferCopy {
            source_pid: src(),
            target_pid: tgt(),
            source_handle: handle,
            rights: offer_rights(),
        },
        Some(&mut ctrl),
    );
    assert!(matches!(retry, VfsModelOutcome::DeliveryCreated(_)));
    assert_ne!(a.capture_post_op().digest(), pre.digest());
}

#[test]
fn fp_vfs_003_cleanup_process_rollback_restores_state_and_zero_reports() {
    let mut a = adapter();
    seed_scenario(&mut a);
    let created = offer_copy(&mut a);
    let mapped = match created {
        VfsModelOutcome::DeliveryCreated(m) => m,
        other => panic!("expected DeliveryCreated, got {other:?}"),
    };
    let pre = a.capture_pre_op();

    let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
        point: FaultPointId::pre_commit("AFTER_FIRST_MUTATION_BEFORE_COMMIT"),
        occurrence: 1,
    });
    let outcome = a.dispatch_with_faults(
        ACTOR,
        &VfsModelOperation::CleanupProcess { pid: src() },
        Some(&mut ctrl),
    );
    assert_eq!(outcome, VfsModelOutcome::InternalError);
    assert_eq!(ctrl.injected_faults.len(), 1);
    // SOP-008 rollback completion observed — either at the cleanup level
    // or inside the phase-0B cancellation the injection fired in.
    assert!(
        observed_rollback(&a, OperationTag::Cleanup)
            || a.last_events().iter().any(|event| matches!(
                event,
                HookEvent::Observation {
                    point: HookPoint::Sop008PostTransactionRollback(OperationTag::CancelCopy),
                    ..
                }
            )),
        "SOP-008 rollback completion not observed"
    );
    // Exact pre-operation state restored.
    let post = a.capture_post_op();
    assert_eq!(post.digest(), pre.digest());
    // The live delivery is still Pending (the cancellation was rewound).
    let live = {
        let registry: &D4IdsRegistry = a.registry();
        veridian_vfs_adapter::DeliveryMap::resolve(registry, mapped).expect("mapped delivery")
    };
    let view = a
        .server()
        .validation_delivery_view(live)
        .expect("delivery present after rollback");
    assert_eq!(view.state_raw, 0, "delivery must be Pending after rollback");

    // Unfaulted cleanup then completes with receipts.
    assert_eq!(
        a.dispatch(ACTOR, &VfsModelOperation::CleanupProcess { pid: src() }),
        VfsModelOutcome::Success
    );
    assert!(a.recorded_view().pre_cleanup_receipts.contains_key(&src()));
}

#[test]
fn fault_campaign_matrix_over_offer_copy_is_violation_free() {
    // VAL-INV-037: the canonical FaultCampaign runs directly against the
    // wired harness; every occurrence of every observed point is
    // systematically failed and checked (pre-commit points: exact
    // rollback; post-commit points: committed-baseline equality).
    //
    // The campaign clones the whole SUT (a ~0.5 MB VfsServer plus mock
    // memory) several times; run on an enlarged stack — this environment
    // executes tests with a small main-thread stack (the canonical
    // vfs-core suite has two pre-existing stack-overflow tests under the
    // same harness).
    let result = std::thread::Builder::new()
        .name("fault-campaign".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let mut a = adapter();
            seed_scenario(&mut a);
            let harness = VfsScenarioHarness::new(a);
            let handle = source_handle_key(harness.adapter());
            let campaign = FaultCampaign::new(harness);
            let report = campaign.run_operation(
                ACTOR,
                &VfsModelOperation::OfferCopy {
                    source_pid: src(),
                    target_pid: tgt(),
                    source_handle: handle,
                    rights: offer_rights(),
                },
            );
            assert!(
                report.violations.is_empty(),
                "campaign violations: {:?}",
                report.violations
            );
            assert!(report.successful_rollbacks >= 1);
            assert!(!report.injected_faults.is_empty());
            assert!(report.total_points_observed >= 1);
        })
        .expect("spawn campaign thread")
        .join();
    assert!(result.is_ok(), "campaign thread panicked");
}

// ---------------------------------------------------------------------------
// FP-VFS-001 / FP-VFS-002 / FP-VFS-004 / FP-VFS-005
// ---------------------------------------------------------------------------

#[test]
fn fp_vfs_001_aborts_before_any_live_mutation() {
    let mut a = adapter();
    let pre = a.capture_pre_op();
    let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
        point: FaultPointId::pre_commit("BEFORE_REQUEST"),
        occurrence: 1,
    });
    let outcome = a.dispatch_with_faults(
        ACTOR,
        &VfsModelOperation::SetupProcess { pid: src() },
        Some(&mut ctrl),
    );
    assert_eq!(outcome, VfsModelOutcome::InternalError);
    assert_eq!(ctrl.injected_faults.len(), 1);
    // No live state touched; snapshot unchanged.
    assert_eq!(a.capture_post_op().digest(), pre.digest());
    assert!(!a.recorded_view().processes.contains(&src()));
}

#[test]
fn fp_vfs_002_is_injected_fault_no_mutation_never_a_natural_admission_failure() {
    let mut a = adapter();
    seed_scenario(&mut a);
    let pre = a.capture_pre_op();
    let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
        point: FaultPointId::pre_commit("AFTER_ADMISSION_BEFORE_MUTATION"),
        occurrence: 1,
    });
    let outcome = offer_copy_with(&mut a, Some(&mut ctrl));
    assert_eq!(outcome, VfsModelOutcome::InternalError);
    assert_eq!(ctrl.injected_faults.len(), 1);
    // Zero mutations: exact snapshot equivalence, vacuous rollback.
    assert_eq!(a.capture_post_op().digest(), pre.digest());
    assert!(a.recorded_view().deliveries.is_empty());

    fn offer_copy_with(
        a: &mut RealVfsAdapter,
        ctrl: Option<&mut FaultController>,
    ) -> VfsModelOutcome {
        let handle = source_handle_key(a);
        a.dispatch_with_faults(
            ACTOR,
            &VfsModelOperation::OfferCopy {
                source_pid: src(),
                target_pid: tgt(),
                source_handle: handle,
                rights: offer_rights(),
            },
            ctrl,
        )
    }
}

#[test]
fn fp_vfs_004_drops_the_response_and_reconciles_from_the_committed_snapshot() {
    let mut a = adapter();
    seed_scenario(&mut a);
    let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
        point: FaultPointId::post_commit("AFTER_COMMIT_BEFORE_RESPONSE"),
        occurrence: 1,
    });
    let handle = source_handle_key(&a);
    let outcome = a.dispatch_with_faults(
        ACTOR,
        &VfsModelOperation::OfferCopy {
            source_pid: src(),
            target_pid: tgt(),
            source_handle: handle,
            rights: offer_rights(),
        },
        Some(&mut ctrl),
    );
    // The committed operation stands: success inferred from the
    // post-commit snapshot (D3-IF-007), never blind replay.
    let mapped = match outcome {
        VfsModelOutcome::DeliveryCreated(m) => m,
        other => panic!("expected reconciled DeliveryCreated, got {other:?}"),
    };
    assert_eq!(ctrl.injected_faults.len(), 1);
    assert_eq!(
        a.recorded_view().deliveries[&mapped].state,
        DeliveryRecordState::Pending
    );
}

#[test]
fn fp_vfs_005_may_postpone_but_never_alter_the_digest() {
    let mut a = adapter();
    seed_scenario(&mut a);
    let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
        point: FaultPointId::post_commit("AFTER_RESPONSE_BEFORE_SNAPSHOT"),
        occurrence: 1,
    });
    let outcome = offer_move_with(&mut a, Some(&mut ctrl));
    assert!(matches!(outcome, VfsModelOutcome::DeliveryCreated(_)));
    assert_eq!(ctrl.injected_faults.len(), 1);
    // The operation committed normally; the observation window fault
    // changed nothing (double capture equality held inside dispatch).
    assert!(a
        .recorded_view()
        .deliveries
        .values()
        .any(|record| record.state == DeliveryRecordState::Pending));

    fn offer_move_with(
        a: &mut RealVfsAdapter,
        ctrl: Option<&mut FaultController>,
    ) -> VfsModelOutcome {
        let handle = source_handle_key(a);
        a.dispatch_with_faults(
            ACTOR,
            &VfsModelOperation::OfferMove {
                source_pid: src(),
                target_pid: tgt(),
                source_handle: handle,
                rights: offer_rights(),
            },
            ctrl,
        )
    }
}

// ---------------------------------------------------------------------------
// SOP-006/007/009 lifecycle observation points
// ---------------------------------------------------------------------------

#[test]
fn sop_006_exposes_terminal_receipts_before_their_deletion() {
    let mut a = adapter();
    seed_scenario(&mut a);
    let created = offer_copy(&mut a);
    let mapped = match created {
        VfsModelOutcome::DeliveryCreated(m) => m,
        other => panic!("expected DeliveryCreated, got {other:?}"),
    };
    assert!(matches!(
        a.dispatch(
            ACTOR,
            &VfsModelOperation::ClaimDelivery {
                target_pid: tgt(),
                delivery: mapped
            }
        ),
        VfsModelOutcome::HandleClaimed(_)
    ));

    // Cleanup of the target pid deletes the Claimed copy receipt through
    // cleanup_terminal_receipts: SOP-006 fires pre-delete (fully visible
    // record, VAL-INV-035 anchor) and SOP-007 post-delete.
    assert_eq!(
        a.dispatch(ACTOR, &VfsModelOperation::CleanupProcess { pid: tgt() }),
        VfsModelOutcome::Success
    );
    let saw_sop_006 = a.last_events().iter().any(|event| {
        matches!(
            event,
            HookEvent::Observation {
                point: HookPoint::Sop006PreDeleteTerminalReceipt,
                payload: ObservationPayload::TerminalReceipt(_),
            }
        )
    });
    let saw_sop_007 = a.last_events().iter().any(|event| {
        matches!(
            event,
            HookEvent::Observation {
                point: HookPoint::Sop007PostAckDeletion,
                ..
            }
        )
    });
    let saw_sop_009 = a.last_events().iter().any(|event| {
        matches!(
            event,
            HookEvent::Observation {
                point: HookPoint::Sop009PostCleanupBarrier,
                payload: ObservationPayload::CleanupBarrier(_),
            }
        )
    });
    assert!(
        saw_sop_006,
        "SOP-006 pre-delete receipt observation missing"
    );
    assert!(saw_sop_007, "SOP-007 post-deletion observation missing");
    assert!(saw_sop_009, "SOP-009 cleanup barrier observation missing");
    // Pre-cleanup receipts exposed in the normalized snapshot (D3-IF-002).
    assert!(a.recorded_view().pre_cleanup_receipts.contains_key(&tgt()));
}

// ---------------------------------------------------------------------------
// Generic Foundation bridge
// ---------------------------------------------------------------------------

#[test]
fn harness_apply_and_fault_injectable_surface_remain_operational() {
    let mut a = adapter();
    seed_scenario(&mut a);
    let mut harness = VfsScenarioHarness::new(a);

    let before: NormalizedVfsSnapshot = SystemUnderTest::snapshot(&harness);
    let handle = source_handle_key(harness.adapter());
    let outcome = SystemUnderTest::apply(
        &mut harness,
        ACTOR,
        &VfsModelOperation::OfferCopy {
            source_pid: src(),
            target_pid: tgt(),
            source_handle: handle,
            rights: offer_rights(),
        },
    );
    assert!(VfsScenarioHarness::is_success(&outcome));
    let after = SystemUnderTest::snapshot(&harness);
    assert_ne!(before.digest(), after.digest());

    // FaultInjectableSystem routes through the same wiring.
    let mut ctrl = FaultController::new(FaultConfig::Disabled);
    let handle2 = source_handle_key(harness.adapter());
    let outcome2 = harness.apply_with_faults(
        ACTOR,
        &VfsModelOperation::OfferCopy {
            source_pid: src(),
            target_pid: tgt(),
            source_handle: handle2,
            rights: offer_rights(),
        },
        &mut ctrl,
    );
    assert!(VfsScenarioHarness::is_success(&outcome2));
    assert!(ctrl.injected_faults.is_empty());

    // Registry identity check through the public surface.
    assert_eq!(
        PidMap::resolve(harness.adapter().registry(), src()),
        Ok(ProcessId::new(1))
    );
}
