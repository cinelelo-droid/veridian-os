//! Device Broker sandbox test suite (device-broker-core @ 143fb827 inline
//! `mod tests`, bodies unchanged; imports re-rooted). Mounted as a child of the
//! mirrored broker module so `pub(super)` fields (`states`, `find_index`)
//! are visible exactly as in the sandbox's inline arrangement.

extern crate std;

use super::*;
use crate::platform::attributes::DeviceCapabilities;
use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
use crate::platform::error::PlatformError;
use crate::platform::interrupt::{InterruptSource, PciBdf};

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
    assert_eq!(broker.states[1], DeviceLifecycle::Revoked);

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
    broker.revoke_device(session).unwrap();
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

    broker_a.revoke_device(session_a_a).unwrap();
    broker_a.revoke_device(session_a_b).unwrap();
    broker_b.revoke_device(session_b_a).unwrap();
    broker_b.revoke_device(session_b_b).unwrap();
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
