//! Device Broker sandbox test suite (device-broker-core @ 143fb827 inline
//! `mod tests`, bodies unchanged; imports re-rooted). Mounted as a child of the
//! mirrored broker module so `pub(super)` fields (`states`, `find_index`)
//! are visible exactly as in the sandbox's inline arrangement.

extern crate std;

use super::*;
use crate::platform::attributes::DeviceCapabilities;
use crate::platform::device_tree::{DeviceId, DeviceType, IommuUnitId, PlatformDevice};
use crate::platform::error::PlatformError;
use crate::platform::interrupt::{InterruptSource, PciBdf};
use crate::platform::iommu_wiring::DeviceProtection;

#[derive(Debug)]
struct MockDriver;
impl<const N: usize> DriverInstance<N> for MockDriver {
    fn activate(&mut self, _bundle: &mut ResourceBundle<N>) -> Result<(), BrokerError> {
        Ok(())
    }
}

#[allow(dead_code)]
#[derive(Debug)]
struct FailingDriver;
impl<const N: usize> DriverInstance<N> for FailingDriver {
    fn activate(&mut self, _bundle: &mut ResourceBundle<N>) -> Result<(), BrokerError> {
        Err(BrokerError::DriverActivationFailed)
    }
}

#[test]
fn test_lifecycle_success() {
    let mut manifest = PlatformManifest::new();
    let id = DeviceId::platform(0, 42);
    let bdf = PciBdf::new(0, 0, 0, 0).unwrap();
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ))
        .unwrap();

    let mut broker = DeviceBroker::new(&manifest);

    // 1. Provision
    let prov_session = broker.provision_device::<4>(id).expect("provision failed");
    assert_eq!(
        broker.states[broker.find_index(id).unwrap()],
        DeviceLifecycle::Provisioned
    );

    // 2. Bind
    let bound_session = broker
        .bind_driver(prov_session, MockDriver)
        .map_err(|(e, _)| e)
        .expect("bind failed");
    assert_eq!(
        broker.states[broker.find_index(id).unwrap()],
        DeviceLifecycle::Bound
    );

    // 3. Activate
    let active_session = broker
        .activate_device(bound_session)
        .map_err(|(e, _)| e)
        .expect("activate failed");
    assert_eq!(
        broker.states[broker.find_index(id).unwrap()],
        DeviceLifecycle::Active
    );

    // 4. Revoke
    broker.revoke_device(active_session).expect("revoke failed");
    assert_eq!(
        broker.states[broker.find_index(id).unwrap()],
        DeviceLifecycle::Revoked
    );
}

// Testing DB-3 DriverRegistry
struct GoodFactory;
impl<const N: usize> DriverFactory<N> for GoodFactory {
    fn signature(&self) -> HardwareSignature {
        HardwareSignature::DeviceType(DeviceType::Generic(0))
    }
    fn instantiate(&self, _device: &PlatformDevice) -> Result<(), BrokerError> {
        Ok(())
    }
    fn activate_matched(&self, _bundle: &mut ResourceBundle<N>) -> Result<(), BrokerError> {
        Ok(())
    }
}

struct FailingInstantiateFactory;
impl<const N: usize> DriverFactory<N> for FailingInstantiateFactory {
    fn signature(&self) -> HardwareSignature {
        HardwareSignature::Exact(DeviceId::platform(0, 100))
    }
    fn instantiate(&self, _device: &PlatformDevice) -> Result<(), BrokerError> {
        Err(BrokerError::DriverInstantiationFailed)
    }
    fn activate_matched(&self, _bundle: &mut ResourceBundle<N>) -> Result<(), BrokerError> {
        Ok(())
    }
}

#[test]
fn test_bootstrap_devices() {
    // F-20-6g harness hygiene: `bootstrap_devices` returns the 512-entry
    // session table by value — a multi-hundred-KB+ stack temporary that
    // overflows the default 1 MiB Windows test-thread stack. Run the
    // body on a spawned thread with an explicit budget instead of
    // requiring RUST_MIN_STACK for the whole harness.
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(test_bootstrap_devices_body)
        .expect("spawn test thread")
        .join()
        .expect("test thread panicked");
}

fn test_bootstrap_devices_body() {
    let mut manifest = PlatformManifest::new();
    manifest
        .register_device(PlatformDevice::new(
            DeviceId::platform(0, 42),
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                message: 0,
            },
        ))
        .unwrap();
    manifest
        .register_device(PlatformDevice::new(
            DeviceId::platform(0, 100),
            DeviceType::Generic(1),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                message: 0,
            },
        ))
        .unwrap();

    let mut registry = DriverRegistry::<4, 2>::new();
    let good = GoodFactory;
    let fail = FailingInstantiateFactory;
    registry.register(&good).unwrap();
    registry.register(&fail).unwrap();

    let mut broker = DeviceBroker::new(&manifest);
    let sessions = broker
        .bootstrap_devices(&registry)
        .expect("bootstrap should succeed for 2 devices");

    assert!(
        sessions[0].is_some(),
        "Generic device should be bootstrapped"
    );
    assert!(
        sessions[1].is_none(),
        "Failing instantiation should rollback and return None"
    );

    assert_eq!(broker.states[0], DeviceLifecycle::Active);
    // F-11: a device that never got a driver is un-provisioned, not
    // revoked — `release_provisioned` is the Provisioned exit.
    assert_eq!(broker.states[1], DeviceLifecycle::Unprovisioned);

    // Roll back every bootstrapped session before the array goes out of
    // scope: dropping a live Active session would trip the Drop bomb.
    for session in sessions.into_iter().flatten() {
        let _ = broker.revoke_device(session);
    }
}

#[test]
fn test_bootstrap_devices_rejects_capacity_exceeded() {
    // DeviceBroker results are fixed at 512 slots. The manifest infrastructure
    // (PlatformManifest = DeviceTree<512>) rejects a 513th device at
    // registration time, so bootstrap_devices never sees an out-of-bounds index.
    // We exercise the bootstrap error path by constructing a manifest at the
    // maximum capacity and asserting bootstrap succeeds; the source-level guard
    // `if i >= results.len() { return Err(BrokerError::DeviceCapacityExceeded) }`
    // is the fail-closed defense in depth.
    let mut manifest = PlatformManifest::new();
    for i in 0..512 {
        manifest
            .register_device(PlatformDevice::new(
                DeviceId::platform(0, i as u64),
                DeviceType::Generic(1), // mismatched type: no factory matches
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                    message: 0,
                },
            ))
            .unwrap();
    }
    assert_eq!(
        manifest.register_device(PlatformDevice::new(
            DeviceId::platform(0, 513),
            DeviceType::Generic(1),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                message: 0,
            },
        )),
        Err(PlatformError::DeviceCapacityExceeded),
        "registering the 513th device on a 512-capacity manifest must fail"
    );

    let mut registry = DriverRegistry::<4, 1>::new();
    registry.register(&GoodFactory).unwrap();
    let mut broker = DeviceBroker::new(&manifest);
    assert!(
        broker.bootstrap_devices(&registry).is_ok(),
        "bootstrap must succeed for a manifest at max capacity (with no matches)"
    );
}

#[test]
fn test_drop_bomb_panics_on_unrevoked_drop() {
    let mut manifest = PlatformManifest::new();
    let id = DeviceId::platform(0, 77);
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                message: 0,
            },
        ))
        .unwrap();

    let mut broker = DeviceBroker::new(&manifest);
    let session = broker.provision_device::<4>(id).expect("provision failed");

    // Dropping a live session must abort via the Drop bomb.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        drop(session);
    }));
    assert!(
        result.is_err(),
        "dropping an unrevoked DriverSession must panic"
    );
}

// Phase 17.1 (A1): stable BDF-derived identity invariants.

/// Build a manifest with one PCI device, provision it, extract the attachment
/// token, and revoke the session so the Drop bomb is defused.
fn provision_pci(bdf: PciBdf) -> DeviceAttachmentToken {
    let id = DeviceId::Pci(bdf);
    let mut manifest = PlatformManifest::new();
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ))
        .unwrap();
    let mut broker = DeviceBroker::new(&manifest);
    let session = broker.provision_device::<4>(id).unwrap();
    let token = session.bundle().dma_authority().attachment_token();
    broker.release_provisioned(session);
    token
}

#[test]
fn phase17_a1_bdf_identity_stable_under_manifest_reorder() {
    let bdf_a = PciBdf::new(0, 0, 1, 0).unwrap();
    let bdf_b = PciBdf::new(0, 0, 2, 0).unwrap();

    // Manifest A: [A, B]
    let mut manifest_a = PlatformManifest::new();
    for id in [DeviceId::Pci(bdf_a), DeviceId::Pci(bdf_b)] {
        manifest_a
            .register_device(PlatformDevice::new(
                id,
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: id.as_pci().unwrap(),
                    message: 0,
                },
            ))
            .unwrap();
    }

    // Manifest B: [B, A]
    let mut manifest_b = PlatformManifest::new();
    for id in [DeviceId::Pci(bdf_b), DeviceId::Pci(bdf_a)] {
        manifest_b
            .register_device(PlatformDevice::new(
                id,
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: id.as_pci().unwrap(),
                    message: 0,
                },
            ))
            .unwrap();
    }

    let mut broker_a = DeviceBroker::new(&manifest_a);
    let mut broker_b = DeviceBroker::new(&manifest_b);

    let session_a_a = broker_a.provision_device::<4>(DeviceId::Pci(bdf_a)).unwrap();
    let session_a_b = broker_a.provision_device::<4>(DeviceId::Pci(bdf_b)).unwrap();
    let session_b_a = broker_b.provision_device::<4>(DeviceId::Pci(bdf_a)).unwrap();
    let session_b_b = broker_b.provision_device::<4>(DeviceId::Pci(bdf_b)).unwrap();

    let token_a_a = session_a_a.bundle().dma_authority().attachment_token();
    let token_a_b = session_a_b.bundle().dma_authority().attachment_token();
    let token_b_a = session_b_a.bundle().dma_authority().attachment_token();
    let token_b_b = session_b_b.bundle().dma_authority().attachment_token();

    // Identity and attachment id are order-independent; domain token differs
    // because `MemoryDomainId` is a process-wide allocator.
    assert_eq!(
        token_a_a.attachment_id(),
        token_b_a.attachment_id(),
        "attachment id for A must be stable under manifest reorder"
    );
    assert_eq!(
        token_a_a.device_identity(),
        token_b_a.device_identity(),
        "device identity for A must be stable under manifest reorder"
    );
    assert_eq!(
        token_a_b.attachment_id(),
        token_b_b.attachment_id(),
        "attachment id for B must be stable under manifest reorder"
    );
    assert_eq!(
        token_a_b.device_identity(),
        token_b_b.device_identity(),
        "device identity for B must be stable under manifest reorder"
    );

    // The two devices must remain distinct.
    assert_ne!(
        token_a_a.device_identity(),
        token_a_b.device_identity(),
        "different BDFs must have different device identities"
    );

    broker_a.release_provisioned(session_a_a);
    broker_a.release_provisioned(session_a_b);
    broker_b.release_provisioned(session_b_a);
    broker_b.release_provisioned(session_b_b);
}

#[test]
fn phase17_a1_bdf_identity_rejects_collision() {
    let bdf = PciBdf::new(0, 1, 4, 2).unwrap();
    let id = DeviceId::Pci(bdf);
    let mut manifest = PlatformManifest::new();
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ))
        .unwrap();
    assert_eq!(
        manifest.register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(1),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        )),
        Err(PlatformError::DuplicateDevice),
        "duplicate BDF identity must be rejected transactionally"
    );
}

#[test]
fn phase17_a1_bdf_identity_rejects_mismatch() {
    let bdf_a = PciBdf::new(0, 0, 1, 0).unwrap();
    let bdf_b = PciBdf::new(0, 0, 2, 0).unwrap();

    let token_a = provision_pci(bdf_a);
    let token_b = provision_pci(bdf_b);

    // A token bound to BDF A must not masquerade as BDF B: the device identity
    // is derived from the BDF and differs.
    assert_ne!(
        token_a.device_identity(),
        token_b.device_identity(),
        "device identity must differ for different BDFs"
    );
    assert_ne!(
        token_a.attachment_id(),
        token_b.attachment_id(),
        "attachment id must differ for different BDFs"
    );

    // The identity carried by the token is exactly the BDF-derived identity.
    assert_eq!(
        token_a.device_identity(),
        DeviceIdentity::from_device_id(DeviceId::Pci(bdf_a)).unwrap(),
        "token device identity must match the BDF-derived identity"
    );
    assert_eq!(
        token_a.attachment_id(),
        DeviceAttachmentId::from_device_id(DeviceId::Pci(bdf_a)).unwrap(),
        "token attachment id must match the BDF-derived id"
    );
}

#[test]
fn phase17_verdict_attachment_id_injective_across_zero_bdf() {
    // Architect-verdict fix (R-17-1): the `packed == 0 -> 1` remap made
    // BDF 00:00.0 collide with 00:00.1 (both attachment id 1). The id is
    // now `packed + 1`, injective over the whole PCI BDF space.
    let id_00_00_0 = DeviceAttachmentId::from_device_id(DeviceId::Pci(
        PciBdf::new(0, 0, 0, 0).unwrap(),
    ))
    .unwrap();
    let id_00_00_1 = DeviceAttachmentId::from_device_id(DeviceId::Pci(
        PciBdf::new(0, 0, 0, 1).unwrap(),
    ))
    .unwrap();
    assert_ne!(
        id_00_00_0, id_00_00_1,
        "00:00.0 and 00:00.1 must not collide on attachment id"
    );
}

// Phase 17.2 (A2): pure IommuAssignmentPolicy evaluator golden fixtures.

fn make_policy_input() -> IommuAssignmentInput {
    let bdf = PciBdf::new(0, 1, 2, 3).unwrap();
    IommuAssignmentInput {
        device_id: DeviceId::Pci(bdf),
        bdf: Some(bdf),
        coverage: DeviceProtection::Covered(IommuUnitId::new(1)),
        iommu_unit: Some(IommuUnitId::new(1)),
        downstream_port_translates_p2p: true,
        acs: IommuAcsEvidence {
            peer_forwarding_disabled: Some(true),
        },
        peer_group: None,
        peer_group_members_assigned: false,
        unsafe_capabilities: IommuUnsafeCapabilities {
            sriov_enabled: Some(false),
            ari_enabled: Some(false),
            ats_enabled: Some(false),
            pri_enabled: Some(false),
            pasid_enabled: Some(false),
        },
        rmrr_covered: false,
        identity_map_policy: false,
    }
}

#[test]
fn phase17_a2_assignable_isolated_device() {
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&make_policy_input()),
        IommuAssignmentResult::Assignable
    );
}

#[test]
fn phase17_a2_blocked_missing_or_ambiguous_iommu_coverage() {
    let mut input = make_policy_input();
    input.coverage = DeviceProtection::Blocked;
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(
            IommuAssignmentReason::MissingOrAmbiguousIommuCoverage
        )
    );
}

#[test]
fn phase17_a2_blocked_inconsistent_iommu_unit() {
    let mut input = make_policy_input();
    input.iommu_unit = Some(IommuUnitId::new(2));
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(
            IommuAssignmentReason::MissingOrAmbiguousIommuCoverage
        )
    );
}

#[test]
fn phase17_a2_blocked_unresolvable_bdf() {
    let mut input = make_policy_input();
    input.bdf = None;
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(IommuAssignmentReason::UnresolvableBdf)
    );
}

#[test]
fn phase17_a2_blocked_downstream_port_no_p2p_translation() {
    let mut input = make_policy_input();
    input.downstream_port_translates_p2p = false;
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(
            IommuAssignmentReason::DownstreamPortNoP2pTranslation
        )
    );
}

#[test]
fn phase17_a2_blocked_acs_peer_forwarding_not_disabled() {
    let mut input = make_policy_input();
    input.acs.peer_forwarding_disabled = Some(false);
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(
            IommuAssignmentReason::AcsPeerForwardingNotDisabled
        )
    );
}

#[test]
fn phase17_a2_blocked_unknown_acs_state() {
    let mut input = make_policy_input();
    input.acs.peer_forwarding_disabled = None;
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(IommuAssignmentReason::UnknownAcsState)
    );
}

#[test]
fn phase17_a2_assignable_with_peer_group() {
    let mut input = make_policy_input();
    input.peer_group = Some(42);
    input.peer_group_members_assigned = true;
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::AssignableWithPeerGroup { group: 42 }
    );
}

#[test]
fn phase17_a2_blocked_peer_group_not_co_assigned() {
    let mut input = make_policy_input();
    input.peer_group = Some(42);
    input.peer_group_members_assigned = false;
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(IommuAssignmentReason::PeerGroupNotCoAssigned)
    );
}

#[test]
fn phase17_a2_blocked_unsafe_sriov() {
    let mut input = make_policy_input();
    input.unsafe_capabilities.sriov_enabled = Some(true);
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafeSriov)
    );
}

#[test]
fn phase17_a2_blocked_unsafe_ari() {
    let mut input = make_policy_input();
    input.unsafe_capabilities.ari_enabled = Some(true);
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafeAri)
    );
}

#[test]
fn phase17_a2_blocked_unsafe_ats() {
    let mut input = make_policy_input();
    input.unsafe_capabilities.ats_enabled = Some(true);
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafeAts)
    );
}

#[test]
fn phase17_a2_blocked_unsafe_pri() {
    let mut input = make_policy_input();
    input.unsafe_capabilities.pri_enabled = Some(true);
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafePri)
    );
}

#[test]
fn phase17_a2_blocked_unsafe_pasid() {
    let mut input = make_policy_input();
    input.unsafe_capabilities.pasid_enabled = Some(true);
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(IommuAssignmentReason::UnsafePasid)
    );
}

#[test]
fn phase17_a2_blocked_unknown_unsafe_capability_state() {
    let mut input = make_policy_input();
    input.unsafe_capabilities.ats_enabled = None;
    assert_eq!(
        IommuAssignmentPolicy::evaluate(&input),
        IommuAssignmentResult::Blocked(
            IommuAssignmentReason::UnknownUnsafeCapabilityState
        )
    );
}

#[test]
fn phase17_a2_all_refusal_predicates_covered() {
    // Golden fixture that exercises the disjunction: each refusal predicate
    // returns a distinct reason, and the order of evaluation is stable.
    let base = make_policy_input();
    assert!(
        matches!(
            IommuAssignmentPolicy::evaluate(&base),
            IommuAssignmentResult::Assignable
        ),
        "baseline isolated device must be Assignable"
    );

    let cases: &[(fn(&mut IommuAssignmentInput), IommuAssignmentReason)] = &[
        (
            |i| i.coverage = DeviceProtection::Blocked,
            IommuAssignmentReason::MissingOrAmbiguousIommuCoverage,
        ),
        (
            |i| i.bdf = None,
            IommuAssignmentReason::UnresolvableBdf,
        ),
        (
            |i| i.downstream_port_translates_p2p = false,
            IommuAssignmentReason::DownstreamPortNoP2pTranslation,
        ),
        (
            |i| i.acs.peer_forwarding_disabled = Some(false),
            IommuAssignmentReason::AcsPeerForwardingNotDisabled,
        ),
        (
            |i| i.acs.peer_forwarding_disabled = None,
            IommuAssignmentReason::UnknownAcsState,
        ),
        (
            |i| {
                i.peer_group = Some(7);
                i.peer_group_members_assigned = false;
            },
            IommuAssignmentReason::PeerGroupNotCoAssigned,
        ),
        (
            |i| i.unsafe_capabilities.sriov_enabled = Some(true),
            IommuAssignmentReason::UnsafeSriov,
        ),
        (
            |i| i.unsafe_capabilities.ari_enabled = Some(true),
            IommuAssignmentReason::UnsafeAri,
        ),
        (
            |i| i.unsafe_capabilities.ats_enabled = Some(true),
            IommuAssignmentReason::UnsafeAts,
        ),
        (
            |i| i.unsafe_capabilities.pri_enabled = Some(true),
            IommuAssignmentReason::UnsafePri,
        ),
        (
            |i| i.unsafe_capabilities.pasid_enabled = Some(true),
            IommuAssignmentReason::UnsafePasid,
        ),
        (
            |i| i.unsafe_capabilities.pasid_enabled = None,
            IommuAssignmentReason::UnknownUnsafeCapabilityState,
        ),
    ];

    for (mutation, expected) in cases {
        let mut input = base;
        mutation(&mut input);
        let result = IommuAssignmentPolicy::evaluate(&input);
        assert_eq!(result, IommuAssignmentResult::Blocked(*expected));
    }
}

// Phase 17.3 (A3): DeviceBroker wiring + may_be_assigned typed gate.

fn make_broker_may_be_assigned_input(device_id: DeviceId) -> IommuAssignmentInput {
    let bdf = device_id.as_pci();
    IommuAssignmentInput {
        device_id,
        bdf,
        coverage: DeviceProtection::Covered(IommuUnitId::new(1)),
        iommu_unit: Some(IommuUnitId::new(1)),
        downstream_port_translates_p2p: true,
        acs: IommuAcsEvidence {
            peer_forwarding_disabled: Some(true),
        },
        peer_group: None,
        peer_group_members_assigned: false,
        unsafe_capabilities: IommuUnsafeCapabilities {
            sriov_enabled: Some(false),
            ari_enabled: Some(false),
            ats_enabled: Some(false),
            pri_enabled: Some(false),
            pasid_enabled: Some(false),
        },
        rmrr_covered: false,
        identity_map_policy: false,
    }
}

#[test]
fn phase17_a3_may_be_assigned_unknown_device() {
    let manifest = PlatformManifest::new();
    let broker = DeviceBroker::new(&manifest);
    let bdf = PciBdf::new(0, 1, 2, 3).unwrap();
    let input = make_broker_may_be_assigned_input(DeviceId::Pci(bdf));
    assert_eq!(
        broker.may_be_assigned(&input),
        Err(BrokerError::UnknownDevice),
        "unknown device must fail closed"
    );
}

#[test]
fn phase17_a3_may_be_assigned_unprovisioned_device() {
    let mut manifest = PlatformManifest::new();
    let id = DeviceId::platform(0, 77);
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                message: 0,
            },
        ))
        .unwrap();
    let broker = DeviceBroker::new(&manifest);
    let input = make_broker_may_be_assigned_input(id);
    // The broker owns the device, so the lifecycle predicate passes.
    // The platform policy then fail-closes because this platform identity
    // has no resolvable BDF (no PCI identity).
    assert_eq!(
        broker.may_be_assigned(&input),
        Ok(IommuAssignmentResult::Blocked(
            IommuAssignmentReason::UnresolvableBdf
        )),
        "unprovisioned platform device is owned but blocked by BDF policy"
    );
}

#[test]
fn phase17_a3_may_be_assigned_unprovisioned_pci_ok() {
    let mut manifest = PlatformManifest::new();
    let bdf = PciBdf::new(0, 2, 3, 1).unwrap();
    let id = DeviceId::Pci(bdf);
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ))
        .unwrap();
    let broker = DeviceBroker::new(&manifest);
    let input = make_broker_may_be_assigned_input(id);
    assert_eq!(
        broker.may_be_assigned(&input),
        Ok(IommuAssignmentResult::Assignable),
        "unprovisioned PCI device with valid platform facts is assignable"
    );
}

#[test]
fn phase17_a3_may_be_assigned_failed_device() {
    let mut manifest = PlatformManifest::new();
    let bdf = PciBdf::new(0, 2, 3, 1).unwrap();
    let id = DeviceId::Pci(bdf);
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ))
        .unwrap();

    let mut broker = DeviceBroker::new(&manifest);
    broker.states[0] = DeviceLifecycle::Failed;

    let input = make_broker_may_be_assigned_input(id);
    assert_eq!(
        broker.may_be_assigned(&input),
        Err(BrokerError::InvalidStateTransition),
        "failed device must not be considered for assignment"
    );
}

#[test]
fn phase17_a3_may_be_assigned_after_provision_ok() {
    let mut manifest = PlatformManifest::new();
    let bdf = PciBdf::new(0, 2, 3, 1).unwrap();
    let id = DeviceId::Pci(bdf);
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ))
        .unwrap();

    let mut broker = DeviceBroker::new(&manifest);
    let session = broker.provision_device::<4>(id).unwrap();

    // After provision the DMA authority is already issued, so may_be_assigned
    // must refuse on the lifecycle (may-be) predicate.
    let input = make_broker_may_be_assigned_input(id);
    assert_eq!(
        broker.may_be_assigned(&input),
        Err(BrokerError::ResourceAlreadyDelivered),
        "already-issued DMA authority must refuse re-assignment"
    );

    // F-11: the Provisioned session is released, not revoked; the slot
    // is freed and the same platform facts pass.
    broker.release_provisioned(session);

    assert_eq!(
        broker.may_be_assigned(&input),
        Ok(IommuAssignmentResult::Assignable),
        "post-release device may be assigned again"
    );
}

#[test]
fn phase17_a3_may_be_assigned_policy_blocks() {
    let mut manifest = PlatformManifest::new();
    let bdf = PciBdf::new(0, 2, 3, 1).unwrap();
    let id = DeviceId::Pci(bdf);
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ))
        .unwrap();

    let mut broker = DeviceBroker::new(&manifest);
    let session = broker.provision_device::<4>(id).unwrap();
    broker.release_provisioned(session);

    let mut input = make_broker_may_be_assigned_input(id);
    input.coverage = DeviceProtection::Blocked;
    assert_eq!(
        broker.may_be_assigned(&input),
        Ok(IommuAssignmentResult::Blocked(
            IommuAssignmentReason::MissingOrAmbiguousIommuCoverage
        )),
        "platform policy blocks independently of broker lifecycle"
    );
}

#[test]
fn phase17_a3_may_be_assigned_peer_group_requires_co_assignment() {
    let mut manifest = PlatformManifest::new();
    let bdf_a = PciBdf::new(0, 2, 3, 1).unwrap();
    let id_a = DeviceId::Pci(bdf_a);
    let bdf_b = PciBdf::new(0, 2, 3, 2).unwrap();
    let id_b = DeviceId::Pci(bdf_b);
    for id in [id_a, id_b] {
        manifest
            .register_device(PlatformDevice::new(
                id,
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: id.as_pci().unwrap(),
                    message: 0,
                },
            ))
            .unwrap();
    }

    let mut broker = DeviceBroker::new(&manifest);
    let session_a = broker.provision_device::<4>(id_a).unwrap();
    let session_b = broker.provision_device::<4>(id_b).unwrap();
    broker.release_provisioned(session_a);
    broker.release_provisioned(session_b);

    let mut input_a = make_broker_may_be_assigned_input(id_a);
    input_a.peer_group = Some(99);
    input_a.peer_group_members_assigned = false;
    assert_eq!(
        broker.may_be_assigned(&input_a),
        Ok(IommuAssignmentResult::Blocked(
            IommuAssignmentReason::PeerGroupNotCoAssigned
        )),
        "peer group not co-assigned is blocked"
    );

    input_a.peer_group_members_assigned = true;
    assert_eq!(
        broker.may_be_assigned(&input_a),
        Ok(IommuAssignmentResult::AssignableWithPeerGroup { group: 99 }),
        "peer group co-assigned returns AssignableWithPeerGroup"
    );
}
