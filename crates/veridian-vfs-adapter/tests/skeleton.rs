//! Integration tests for the Phase 1 skeleton, exercising only the public
//! API of `veridian-vfs-adapter`.

use alloc::collections::BTreeSet;

use veridian_validation_core::SystemUnderTest;
use veridian_vfs_adapter::{
    classify_live_error, commit_classification, AdapterConfiguration, CommitPointClass,
    D4IdsRegistry, EpochTracker, FdAllocator, HandleMap, LiveResultClassification, MapError,
    ModelContextLabel, ModelHandleKey, ModelProcessId, NormalizedVfsSnapshot,
    ObjectIdentityRegistry, PidMap, RealVfsAdapter, RequestAllocator, SeedRecord, StaleMapId,
    StaleTranslation, TransportBinding, VfsModelOperation, VfsModelOutcome, VfsScenarioHarness,
    VfsSnapshotProvider, LIVE_ERROR_VARIANT_COUNT, MAX_FD_COUNT,
};
use veridian_vfs_proto::error::VfsError;
use veridian_vfs_proto::fs_mock::MockNodeId;
use veridian_vfs_proto::namespace::NamespaceId;
use veridian_vfs_proto::security::{GroupId, PrincipalId, VfsRights};
use veridian_vfs_proto::types::{ProcessId, VfsHandle};

extern crate alloc;

fn adapter() -> RealVfsAdapter {
    let mut groups = BTreeSet::new();
    groups.insert(GroupId::new(1));
    RealVfsAdapter::new(AdapterConfiguration {
        fixture_namespace: NamespaceId(1),
        fixture_principal: PrincipalId::new(2),
        fixture_groups: groups,
        request_id_seed: 1,
    })
}

#[test]
fn end_to_end_id_mapping_workflow() {
    let mut a = adapter();
    let reg = a.registry_mut();

    // D4-IF-001: pid registration and bidirectional resolution.
    let pid = ModelProcessId::new(10);
    PidMap::register(reg, pid, ProcessId::new(100)).unwrap();
    assert_eq!(PidMap::resolve(reg, pid), Ok(ProcessId::new(100)));

    // D4-IF-003: epoch expectation lifecycle.
    let ctx = ModelContextLabel::new(1);
    reg.initialize_epoch(ctx);
    reg.advance_epoch(ctx).unwrap();

    // D4-IF-004: fixture reservation and handle binding.
    reg.reserve_fixture(pid, VfsHandle::new(0xAA)).unwrap();
    reg.bind_live_handle(ModelHandleKey::new(1), pid, VfsHandle::new(1))
        .unwrap();
    assert_eq!(
        HandleMap::resolve(reg, ModelHandleKey::new(1)),
        Ok(VfsHandle::new(1))
    );

    // D4-IF-006: deterministic lowest-free fd allocation.
    let fd = reg.allocate_lowest_free(pid);
    assert_eq!(fd.raw(), 0);

    // D4-IF-007: strict monotonic request ids.
    let rid1 = reg.next_rid().unwrap();
    let rid2 = reg.next_rid().unwrap();
    assert!(rid1.raw() < rid2.raw());

    // D4-IF-010: object identity registration.
    ObjectIdentityRegistry::register(
        reg,
        pid,
        veridian_vfs_adapter::ModelObjectId::new(5),
        MockNodeId::new(9),
    )
    .unwrap();

    // D3-IF-010: capture + digest over the derived normalized state.
    let snap = a.capture_post_op();
    assert_eq!(snap.context_epochs.get(&ctx).unwrap().raw(), 2);
    assert_eq!(a.snapshot_digest(&snap), snap.digest());
}

#[test]
fn stale_catalogue_size_is_22_rows() {
    assert_eq!(StaleMapId::COUNT, 22);
    let m = veridian_vfs_adapter::StaleHandleMap::new();
    assert_eq!(
        m.shm001_retired_pid_reference(),
        StaleTranslation::NotFound(StaleMapId::Shm001)
    );
}

#[test]
fn live_error_classification_is_total_over_40_variants() {
    let all = [
        VfsError::NotFound,
        VfsError::PermissionDenied,
        VfsError::AlreadyExists,
        VfsError::NotDirectory,
        VfsError::IsDirectory,
        VfsError::InvalidInput,
        VfsError::IoError,
        VfsError::Unsupported,
        VfsError::FileTooLarge,
        VfsError::NoSpace,
        VfsError::ReadOnly,
        VfsError::BrokenPipe,
        VfsError::Interrupted,
        VfsError::WouldBlock,
        VfsError::InvalidFd,
        VfsError::TooManyOpenFiles,
        VfsError::BadHandle,
        VfsError::InvalidPath,
        VfsError::InvalidBuffer,
        VfsError::InvalidOpcode,
        VfsError::InvalidMessageSize,
        VfsError::InvalidAbiVersion,
        VfsError::InvalidResultCode,
        VfsError::InvalidReservedField,
        VfsError::InvalidFlags,
        VfsError::TooManyMounts,
        VfsError::MountNotFound,
        VfsError::InvalidMount,
        VfsError::TooManyNamespaces,
        VfsError::NamespaceNotFound,
        VfsError::InvalidNamespace,
        VfsError::TooManyDrivers,
        VfsError::DriverNotFound,
        VfsError::TooManyOpenFilesGlobal,
        VfsError::ProcessNotBound,
        VfsError::CrossDevice,
        VfsError::DirectoryNotEmpty,
        VfsError::Busy,
        VfsError::Revoked,
        VfsError::InternalError,
    ];
    assert_eq!(all.len(), LIVE_ERROR_VARIANT_COUNT);
    let mut total = 0usize;
    for err in all {
        let class = classify_live_error(&err);
        assert!(matches!(
            class,
            LiveResultClassification::ModelOutcome
                | LiveResultClassification::ContractViolation
                | LiveResultClassification::IgnoredNondeterministicTransport
                | LiveResultClassification::Unreachable
                | LiveResultClassification::FatalInfrastructure
        ));
        total += 1;
    }
    assert_eq!(total, LIVE_ERROR_VARIANT_COUNT);
}

#[test]
fn commit_classes_are_total_over_12_operations() {
    let rights = VfsRights::READ_DATA;
    let ops = [
        VfsModelOperation::SetupProcess {
            pid: ModelProcessId::new(1),
        },
        VfsModelOperation::CleanupProcess {
            pid: ModelProcessId::new(1),
        },
        VfsModelOperation::SetupSecurityContext {
            label: ModelContextLabel::new(1),
        },
        VfsModelOperation::RemoveSecurityContext {
            label: ModelContextLabel::new(1),
        },
        VfsModelOperation::InsertHandle {
            pid: ModelProcessId::new(1),
            object: veridian_vfs_adapter::ModelObjectId::new(1),
            rights,
        },
        VfsModelOperation::OfferCopy {
            source_pid: ModelProcessId::new(1),
            target_pid: ModelProcessId::new(2),
            source_handle: ModelHandleKey::new(1),
            rights,
        },
        VfsModelOperation::OfferMove {
            source_pid: ModelProcessId::new(1),
            target_pid: ModelProcessId::new(2),
            source_handle: ModelHandleKey::new(1),
            rights,
        },
        VfsModelOperation::ClaimDelivery {
            target_pid: ModelProcessId::new(2),
            delivery: veridian_vfs_adapter::MappedDeliveryId::new(1),
        },
        VfsModelOperation::CancelDelivery {
            source_pid: ModelProcessId::new(1),
            delivery: veridian_vfs_adapter::MappedDeliveryId::new(1),
        },
        VfsModelOperation::BindProcessContext {
            pid: ModelProcessId::new(1),
            label: ModelContextLabel::new(1),
        },
        VfsModelOperation::SetProcessCreds {
            pid: ModelProcessId::new(1),
            rights,
        },
        VfsModelOperation::RevokeContextEpoch {
            label: ModelContextLabel::new(1),
        },
    ];
    assert_eq!(ops.len(), 12);
    let mut c1 = 0;
    let mut c2 = 0;
    let mut c3 = 0;
    for op in ops {
        match commit_classification(&op) {
            CommitPointClass::C1SingleMutationAtomic => c1 += 1,
            CommitPointClass::C2MultiMutationCommitAtReturn => c2 += 1,
            CommitPointClass::C3PairedMutationWithRollback => c3 += 1,
        }
    }
    // ROLLBACK-COMMIT-POINTS distribution: 4 x C1, 1 x C2, 7 x C3.
    assert_eq!((c1, c2, c3), (4, 1, 7));
}

#[test]
fn fd_capacity_boundary_via_public_api() {
    let mut a = adapter();
    let pid = ModelProcessId::new(42);
    let reg = a.registry_mut();
    for _ in 0..MAX_FD_COUNT {
        reg.allocate_lowest_free(pid);
    }
    assert!(reg.try_allocate_lowest_free(pid).is_err());
    assert_eq!(reg.retire_all(pid).file_descriptors, MAX_FD_COUNT);
}

#[test]
fn retired_mappings_never_resurrect() {
    let mut a = adapter();
    let pid = ModelProcessId::new(7);
    PidMap::register(a.registry_mut(), pid, ProcessId::new(70)).unwrap();
    assert!(a.registry_mut().retire(pid));
    assert_eq!(
        PidMap::resolve(a.registry(), pid),
        Err(MapError::MapMissing)
    );
}

#[test]
fn object_registry_unknown_and_duplicate_via_public_api() {
    let mut a = adapter();
    let pid = ModelProcessId::new(1);
    let obj = veridian_vfs_adapter::ModelObjectId::new(2);
    assert_eq!(
        ObjectIdentityRegistry::resolve_object(a.registry(), obj),
        Err(MapError::NotFoundMapping)
    );
    ObjectIdentityRegistry::register(a.registry_mut(), pid, obj, MockNodeId::new(3)).unwrap();
    assert_eq!(
        ObjectIdentityRegistry::register(a.registry_mut(), pid, obj, MockNodeId::new(4)),
        Err(MapError::AlreadyExistsMapping)
    );
}

#[test]
fn harness_snapshot_is_operational_and_deterministic() {
    let h1 = VfsScenarioHarness::new(adapter());
    let h2 = VfsScenarioHarness::new(adapter());
    let s1: NormalizedVfsSnapshot = SystemUnderTest::snapshot(&h1);
    let s2 = SystemUnderTest::snapshot(&h2);
    assert_eq!(s1.digest(), s2.digest());
    assert!(VfsScenarioHarness::is_success(&VfsModelOutcome::Success));
}

#[test]
fn transport_binding_is_in_process_only() {
    assert_eq!(adapter().transport(), TransportBinding::InProcess);
}

#[test]
fn registry_reseed_via_configuration_seed() {
    let mut a = adapter();
    let seed = a.registry_mut().configure_seed(500);
    assert_eq!(seed.seed, 500);
    let rid = a.registry_mut().next_rid().unwrap();
    assert_eq!(rid.raw(), 500);
    let _ = SeedRecord { seed: 500 };
    let _ = D4IdsRegistry::new(
        NamespaceId(1),
        PrincipalId::new(1),
        BTreeSet::new(),
        SeedRecord { seed: 1 },
    );
}
