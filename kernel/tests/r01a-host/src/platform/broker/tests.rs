//! Device Broker sandbox test suite (device-broker-core @ 143fb827 inline
//! `mod tests`, bodies unchanged; imports re-rooted). Mounted as a child of the
//! mirrored broker module so `pub(super)` fields (`states`, `find_index`)
//! are visible exactly as in the sandbox's inline arrangement.

extern crate std;

use super::*;
use crate::platform::attributes::DeviceCapabilities;
use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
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
    let sessions = broker.bootstrap_devices(&registry);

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
