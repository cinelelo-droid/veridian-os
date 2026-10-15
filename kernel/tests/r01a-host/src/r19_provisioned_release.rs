//! Lane-07 (services): Phase-19 lifecycle pin for the virtio boot path.
//!
//! `kernel/src/virtio/boot_selftest.rs` holds a `ProvisionedState`
//! session it never binds — the driver runs ring-3 via the handoff
//! table, so nothing calls `bind_driver`. The ratified exit for that
//! state is `release_provisioned` (`Provisioned → Unprovisioned`),
//! NOT `revoke_device` (`Bound`/`Active`-only, F-11): the old call
//! failed with `InvalidStateTransition`, the early `return` skipped
//! `authorize_range`/`set_iommu_domain`, and the ring-3 driver's DMA
//! was denied — `blk` never registered.
//!
//! These tests pin both halves of that contract on the production
//! broker (mounted by `#[path]`): the refuse-side semantics of
//! `revoke_device` on a Provisioned session, and the release path the
//! boot code now takes — state returns to Unprovisioned, the MMIO
//! ledger is swept, and re-provisioning is admitted with a bumped
//! generation that stales every prior-cycle grant.

use crate::platform::attributes::DeviceCapabilities;
use crate::platform::broker::{
    BrokerError, DeviceBroker, DeviceLifecycle, PlatformManifest,
};
use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
use crate::platform::interrupt::{InterruptSource, PciBdf};

fn manifest_one() -> (PlatformManifest, DeviceId) {
    let dev = DeviceId::platform(0, 1);
    let irq = InterruptSource::PciMsi {
        bdf: PciBdf::new(0, 0, 1, 0).unwrap(),
        message: 0,
    };
    let mut manifest = PlatformManifest::new();
    manifest
        .register_device(PlatformDevice::new(
            dev,
            DeviceType::Storage,
            DeviceCapabilities::from_bits(0),
            irq,
        ))
        .unwrap();
    (manifest, dev)
}

#[test]
fn p19_provisioned_session_exits_via_release() {
    // Mirrors the fixed boot path: provision → deliver_mmio →
    // receive_mmio → register_device takes ownership of the grant →
    // release_provisioned ends the never-bound session.
    let (manifest, dev) = manifest_one();
    let mut broker = DeviceBroker::new(&manifest);

    let mut session = broker.provision_device::<4>(dev).unwrap();
    assert_eq!(broker.lifecycle_of(dev), Some(DeviceLifecycle::Provisioned));
    let grant = broker.deliver_mmio(dev, 0x8000, 0x1000).unwrap();
    session.receive_mmio(grant).unwrap();

    broker.release_provisioned(session);
    assert_eq!(
        broker.lifecycle_of(dev),
        Some(DeviceLifecycle::Unprovisioned)
    );

    // The swept device re-provisions cleanly; the prior generation's
    // grant is stale under the new cycle.
    let mut next = broker.provision_device::<4>(dev).unwrap();
    assert_eq!(
        next.receive_mmio(grant),
        Err(BrokerError::ResourceGrantMismatch)
    );
    // The release swept the issued_mmio ledger: the same range is
    // deliverable to the new cycle without a bogus MmioRangeConflict.
    let fresh = broker.deliver_mmio(dev, 0x8000, 0x1000).unwrap();
    next.receive_mmio(fresh).unwrap();
    broker.release_provisioned(next);
}

#[test]
fn p19_revoke_refuses_provisioned_session() {
    // Regression pin for the bug shape: `revoke_device` on a
    // Provisioned session must fail closed — and per F-11 a refused
    // revoke still spends the session (bomb defused) while leaving the
    // device Provisioned. Before the fix the boot path then returned
    // early, leaving the device stranded in Provisioned forever.
    let (manifest, dev) = manifest_one();
    let mut broker = DeviceBroker::new(&manifest);

    let session = broker.provision_device::<4>(dev).unwrap();
    assert_eq!(
        broker.revoke_device(session),
        Err(BrokerError::InvalidStateTransition)
    );
    assert_eq!(broker.lifecycle_of(dev), Some(DeviceLifecycle::Provisioned));

    // A stranded Provisioned device is not re-provisionable — exactly
    // the wedge the old call produced mid-boot.
    match broker.provision_device::<4>(dev) {
        Err(BrokerError::DeviceAlreadyProvisioned) => {}
        Err(other) => panic!("expected DeviceAlreadyProvisioned, got {:?}", other),
        Ok(session) => {
            // Unreachable in the current model; retire the session
            // legally so the drop bomb stays defused if that changes.
            broker.release_provisioned(session);
            panic!("stranded Provisioned device admitted re-provisioning");
        }
    }
}

#[test]
fn p19_release_is_the_only_unbound_exit() {
    // The full boot ordering in miniature: deliver, then release — and
    // a second device behind it must still provision (the failing early
    // return used to kill the whole function before later handoff work).
    let dev_a = DeviceId::platform(0, 1);
    let dev_b = DeviceId::platform(0, 2);
    let irq = |function: u8| InterruptSource::PciMsi {
        bdf: PciBdf::new(0, 0, 1, function).unwrap(),
        message: 0,
    };
    let mut manifest = PlatformManifest::new();
    for (dev, function) in [(dev_a, 0u8), (dev_b, 1u8)] {
        manifest
            .register_device(PlatformDevice::new(
                dev,
                DeviceType::Storage,
                DeviceCapabilities::from_bits(0),
                irq(function),
            ))
            .unwrap();
    }
    let mut broker = DeviceBroker::new(&manifest);

    let mut sa = broker.provision_device::<4>(dev_a).unwrap();
    let ga = broker.deliver_mmio(dev_a, 0x9000, 0x1000).unwrap();
    sa.receive_mmio(ga).unwrap();
    broker.release_provisioned(sa);

    let sb = broker.provision_device::<4>(dev_b).unwrap();
    assert_eq!(broker.lifecycle_of(dev_b), Some(DeviceLifecycle::Provisioned));
    broker.release_provisioned(sb);
    assert_eq!(
        broker.lifecycle_of(dev_a),
        Some(DeviceLifecycle::Unprovisioned)
    );
    assert_eq!(
        broker.lifecycle_of(dev_b),
        Some(DeviceLifecycle::Unprovisioned)
    );
}

/// LANE-07 (spawn-lifecycle audit): `revoke_device`'s documented
/// contract is "a refused revoke still retires the session" — the bomb
/// is defused and the handle spent on EVERY refusal. Two paths broke
/// that:
///
/// * `find_index`'s `?` early-returned `UnknownDevice` while the session
///   parameter was still armed — dropping it panicked the kernel on an
///   armed DropBomb instead of returning the error.
/// * The `attachment_epoch` bump ran `checked_add(1).ok_or(..)?` AFTER
///   `states[index] = Revoked` — an overflow refusal would drop the armed
///   session AND leave the device half-revoked (state moved, epoch not).
///
/// Both are unreachable through the public surface today (sessions only
/// exist for manifest devices; the epoch starts at 1 and advances once
/// per cycle) — these pins keep the contract textually honest.
#[test]
fn p19_revoke_retires_session_on_every_refusal() {
    let broker_src = std::fs::read_to_string(format!(
        "{}/../../../kernel/src/platform/broker/broker.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("broker.rs")
    .replace("\r\n", "\n");

    let revoke_at = broker_src
        .find("pub fn revoke_device")
        .expect("revoke_device");
    let revoke_end = broker_src[revoke_at..]
        .find("pub fn release_provisioned")
        .map(|i| revoke_at + i)
        .expect("next fn");
    let revoke = &broker_src[revoke_at..revoke_end];

    // find_index failure is a match arm that defuses before returning —
    // no bare `?` may survive between fn entry and the state gate.
    let find_err = revoke
        .find("Err(error) => {")
        .expect("find_index error arm");
    let defuse = revoke[find_err..]
        .find("session.bomb.defuse()")
        .map(|i| find_err + i)
        .expect("error arm defuses");
    let ret = revoke[find_err..]
        .find("return Err(error)")
        .map(|i| find_err + i)
        .expect("error arm returns");
    assert!(
        defuse < ret,
        "the find_index refusal must defuse before returning"
    );
    let gate_at = revoke
        .find("DeviceLifecycle::Bound")
        .expect("Bound/Active gate");
    assert!(
        !revoke[..gate_at].contains("?"),
        "no `?` may early-return an armed session before the state gate"
    );

    // After `states[index] = Revoked` the function must not `?` again —
    // the epoch bump saturates instead of erroring out mid-transition.
    let committed = revoke
        .find("self.states[index] = DeviceLifecycle::Revoked")
        .expect("Revoked commit");
    assert!(
        !revoke[committed..].contains(".ok_or("),
        "no failable call may run after the Revoked commit"
    );
}
