//! S8 — broker ownership-before-user-space proofs (PC-7 5.1/5.2).
//!
//! 5.1 deterministic ownership: identical manifest + registry ⇒ identical
//! ownership assignment (same devices bound to sessions, same lifecycle
//! states) across independent broker instances.
//! 5.2 negative access: double provisioning, unknown devices, and
//! post-revocation rules are enforced fail-closed by the broker.
//! (5.3 production-path audit and 5.4 init-order proof are evidence
//! artifacts: kernel/logs/phase2/s8/OWNERSHIP-AUDIT.md.)

use crate::platform::attributes::DeviceCapabilities;
use crate::platform::broker::{
    BrokerError, DeviceBroker, DeviceLifecycle, DriverFactory, DriverRegistry, HardwareSignature,
    PlatformManifest,
};
use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
use crate::platform::interrupt::{InterruptSource, PciBdf};
use crate::platform::broker::ResourceBundle;

struct GenericFactory;
impl<const N: usize> DriverFactory<N> for GenericFactory {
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

fn tree() -> PlatformManifest {
    let mut t = PlatformManifest::new();
    for (i, kind) in [0u16, 1, 0].iter().enumerate() {
        let id = DeviceId::platform(0, 42 + i as u64);
        t.register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(*kind),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                message: i as u16,
            },
        ))
        .unwrap();
    }
    t
}

/// 5.1 — deterministic ownership assignment: two independent broker runs over
/// identical manifest + registry produce identical device ownership (session
/// presence per slot) and identical lifecycle states.
#[test]
fn ownership_assignment_is_deterministic() {
    let mut registry = DriverRegistry::<4, 2>::new();
    let factory = GenericFactory;
    registry.register(&factory).unwrap();

    let ids = [
        DeviceId::platform(0, 42),
        DeviceId::platform(0, 43),
        DeviceId::platform(0, 44),
    ];
    let tree_a = tree();
    let tree_b = tree();
    let mut broker_a = DeviceBroker::new(&tree_a);
    // Move the 512-slot bootstrap result to the heap: the array is large and
    // two of them on the Windows test stack overflow the default 1 MiB thread.
    let mut sessions_a = Box::new(
        broker_a
            .bootstrap_devices(&registry)
            .expect("bootstrap_a should succeed"),
    );

    let mut broker_b = DeviceBroker::new(&tree_b);
    let mut sessions_b = Box::new(
        broker_b
            .bootstrap_devices(&registry)
            .expect("bootstrap_b should succeed"),
    );

    for i in 0..3 {
        assert_eq!(
            sessions_a[i].is_some(),
            sessions_b[i].is_some(),
            "ownership presence differs at slot {}",
            i
        );
        match (&sessions_a[i], &sessions_b[i]) {
            (Some(sa), Some(sb)) => assert_eq!(sa.id(), sb.id()),
            (None, None) => {}
            _ => unreachable!(),
        }
        assert_eq!(
            broker_a.lifecycle_of(sessions_a[i].as_ref().map(|s| s.id()).unwrap_or(ids[i])),
            broker_b.lifecycle_of(sessions_b[i].as_ref().map(|s| s.id()).unwrap_or(ids[i]))
        );
    }
    // Generic(0) devices (slots 0 and 2) are owned/Active; Generic(1) (slot 1)
    // found no driver and stays Unprovisioned (never handed to any driver).
    assert_eq!(broker_a.lifecycle_of(ids[0]), Some(DeviceLifecycle::Active));
    assert_eq!(
        broker_a.lifecycle_of(ids[1]),
        Some(DeviceLifecycle::Unprovisioned)
    );
    assert_eq!(broker_a.lifecycle_of(ids[2]), Some(DeviceLifecycle::Active));

    for i in 0..sessions_a.len() {
        if let Some(session) = sessions_a[i].take() {
            let _ = broker_a.revoke_device(session);
        }
    }
    for i in 0..sessions_b.len() {
        if let Some(session) = sessions_b[i].take() {
            let _ = broker_b.revoke_device(session);
        }
    }
}

/// 5.2 — double provisioning is rejected: while a device is under broker
/// ownership, no second session can be created for it.
#[test]
fn negative_double_provision_rejected() {
    let t = tree();
    let mut broker = DeviceBroker::new(&t);
    let id = DeviceId::platform(0, 42);
    let first = broker.provision_device::<4>(id).expect("first provision");
    let err = match broker.provision_device::<4>(id) {
        Ok(_) => panic!("double provision must be rejected"),
        Err(e) => e,
    };
    assert_eq!(err, BrokerError::DeviceAlreadyProvisioned);
    // F-11: a Provisioned session exits via release, not revoke.
    broker.release_provisioned(first);
}

/// 5.2 — unknown devices cannot enter the lifecycle at all.
#[test]
fn negative_unknown_device_rejected() {
    let t = tree();
    let mut broker = DeviceBroker::new(&t);
    let err = match broker.provision_device::<4>(DeviceId::platform(9, 9)) {
        Ok(_) => panic!("unknown device must be rejected"),
        Err(e) => e,
    };
    assert_eq!(err, BrokerError::UnknownDevice);
}

/// 5.2 — revocation returns the device to broker custody and reprovisioning
/// is allowed only AFTER the previous session was lawfully revoked.
#[test]
fn negative_reprovision_only_after_revoke() {
    let t = tree();
    let mut broker = DeviceBroker::new(&t);
    let id = DeviceId::platform(0, 42);
    let first = broker.provision_device::<4>(id).expect("provision");
    // F-11: `revoke_device` is Bound/Active-only — bind first so the
    // session lawfully reaches the revocable set.
    let bound = match broker.bind_driver(first, ()) {
        Ok(b) => b,
        Err((_e, s)) => {
            broker.release_provisioned(s);
            panic!("bind failed");
        }
    };
    broker.revoke_device(bound).expect("revoke");
    assert_eq!(broker.lifecycle_of(id), Some(DeviceLifecycle::Revoked));
    // Revoked devices may re-enter the lifecycle (ratified
    // `Revoked → Provisioned` re-provisioning, generation bumped).
    let second = broker.provision_device::<4>(id).expect("reprovision");
    broker.release_provisioned(second);
}
