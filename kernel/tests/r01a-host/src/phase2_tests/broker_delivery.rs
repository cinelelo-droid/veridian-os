use crate::platform::attributes::DeviceCapabilities;
use crate::platform::broker::{
    BrokerError, DeviceBroker, DriverInstance, PlatformManifest, ResourceBundle,
};
use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
use crate::platform::interrupt::Vector;
use crate::platform::interrupt::{InterruptSource, PciBdf};
use crate::platform::topology::LogicalProcessor;

fn test_manifest() -> (
    PlatformManifest,
    DeviceId,
    DeviceId,
    InterruptSource,
    InterruptSource,
) {
    let first = DeviceId::platform(0, 1);
    let second = DeviceId::platform(0, 2);
    let first_irq = InterruptSource::PciMsi {
        bdf: PciBdf::new(0, 0, 1, 0).unwrap(),
        message: 0,
    };
    let second_irq = InterruptSource::PciMsi {
        bdf: PciBdf::new(0, 0, 2, 0).unwrap(),
        message: 0,
    };
    let mut manifest = PlatformManifest::new();
    manifest
        .register_device(PlatformDevice::new(
            first,
            DeviceType::Storage,
            DeviceCapabilities::from_bits(0),
            first_irq,
        ))
        .unwrap();
    manifest
        .register_device(PlatformDevice::new(
            second,
            DeviceType::Storage,
            DeviceCapabilities::from_bits(0),
            second_irq,
        ))
        .unwrap();
    (manifest, first, second, first_irq, second_irq)
}

#[test]
fn s6_delivery_rejects_invalid_state_ranges_overlap_and_foreign_irq() {
    let (manifest, first, second, first_irq, second_irq) = test_manifest();
    let mut broker = DeviceBroker::new(&manifest);
    assert_eq!(
        broker.deliver_mmio(first, 0x1000, 0x1000),
        Err(BrokerError::InvalidStateTransition)
    );
    assert_eq!(
        broker.deliver_dma_domain::<4>(&first),
        Err(BrokerError::InvalidStateTransition)
    );
    assert_eq!(
        broker.deliver_irq(first, first_irq, LogicalProcessor::new(0), Vector::new(48),),
        Err(BrokerError::InvalidStateTransition)
    );

    let mut first_session = broker.provision_device::<4>(first).unwrap();
    let mut second_session = broker.provision_device::<4>(second).unwrap();
    assert_ne!(
        first_session.bundle().dma_authority(),
        second_session.bundle().dma_authority()
    );
    assert_eq!(
        broker.deliver_dma_domain::<4>(&first),
        Err(BrokerError::ResourceAlreadyDelivered)
    );
    for (base, length) in [
        (0x1001, 0x1000),
        (0x1000, 0),
        (0x1000, 0x1001),
        (u64::MAX - 0xFFF, 0x2000),
        (1u64 << 52, 0x1000),
    ] {
        assert_eq!(
            broker.deliver_mmio(first, base, length),
            Err(BrokerError::InvalidMmioRange)
        );
    }

    let first_grant = broker.deliver_mmio(first, 0x1000, 0x2000).unwrap();
    assert_eq!(
        second_session.receive_mmio(first_grant),
        Err(BrokerError::ResourceGrantMismatch)
    );
    first_session.receive_mmio(first_grant).unwrap();
    assert_eq!(
        broker.deliver_mmio(second, 0x2000, 0x1000),
        Err(BrokerError::MmioRangeConflict)
    );
    let second_grant = broker.deliver_mmio(second, 0x3000, 0x1000).unwrap();
    second_session.receive_mmio(second_grant).unwrap();

    assert_eq!(
        broker.deliver_irq(first, second_irq, LogicalProcessor::new(0), Vector::new(48),),
        Err(BrokerError::IrqNotDeclared)
    );
    let first_route = broker
        .deliver_irq(first, first_irq, LogicalProcessor::new(0), Vector::new(48))
        .unwrap();
    assert_eq!(
        second_session.receive_irq(first_route),
        Err(BrokerError::ResourceGrantMismatch)
    );
    first_session.receive_irq(first_route).unwrap();
    let second_route = broker
        .deliver_irq(
            second,
            second_irq,
            LogicalProcessor::new(0),
            Vector::new(49),
        )
        .unwrap();
    second_session.receive_irq(second_route).unwrap();

    // F-11: Provisioned sessions exit via release, not revoke.
    broker.release_provisioned(first_session);
    broker.release_provisioned(second_session);
}

#[test]
fn s6_session_rejects_duplicate_mmio_and_irq_delivery() {
    let (manifest, first, _, first_irq, _) = test_manifest();
    let mut broker = DeviceBroker::new(&manifest);
    let mut session = broker.provision_device::<4>(first).unwrap();
    let grant = broker.deliver_mmio(first, 0x4000, 0x1000).unwrap();
    session.receive_mmio(grant).unwrap();
    assert_eq!(
        session.receive_mmio(grant),
        Err(BrokerError::ResourceAlreadyDelivered)
    );
    let route = broker
        .deliver_irq(first, first_irq, LogicalProcessor::new(1), Vector::new(49))
        .unwrap();
    session.receive_irq(route).unwrap();
    assert_eq!(
        session.receive_irq(route),
        Err(BrokerError::ResourceAlreadyDelivered)
    );
    broker.release_provisioned(session);
}

#[test]
fn s6_revocation_releases_mmio_and_rejects_stale_grants() {
    let (manifest, first, _, _, _) = test_manifest();
    let mut broker = DeviceBroker::new(&manifest);
    let mut first_session = broker.provision_device::<4>(first).unwrap();
    let stale = broker.deliver_mmio(first, 0x6000, 0x1000).unwrap();
    first_session.receive_mmio(stale).unwrap();
    // F-11: the Provisioned session is released (→ Unprovisioned), not
    // revoked; re-provisioning is then admitted directly.
    broker.release_provisioned(first_session);

    let mut second_session = broker.provision_device::<4>(first).unwrap();
    assert_eq!(
        second_session.receive_mmio(stale),
        Err(BrokerError::ResourceGrantMismatch)
    );
    let current = broker.deliver_mmio(first, 0x6000, 0x1000).unwrap();
    second_session.receive_mmio(current).unwrap();
    broker.release_provisioned(second_session);
}

#[derive(Debug)]
struct NativeProvider;

impl<const N: usize> DriverInstance<N> for NativeProvider {
    fn activate(&mut self, bundle: &mut ResourceBundle<N>) -> Result<(), BrokerError> {
        if bundle.mmio().is_none() || bundle.interrupt_route().is_none() {
            return Err(BrokerError::DriverActivationFailed);
        }
        Ok(())
    }
}

#[derive(Debug)]
struct DriverDomainProvider;

impl<const N: usize> DriverInstance<N> for DriverDomainProvider {
    fn activate(&mut self, bundle: &mut ResourceBundle<N>) -> Result<(), BrokerError> {
        if bundle.mmio().is_none() || bundle.interrupt_route().is_none() {
            return Err(BrokerError::DriverActivationFailed);
        }
        Ok(())
    }
}

fn provision_provider<D: DriverInstance<4>>(driver: D) -> (u64, u64, InterruptSource, u32, u8) {
    let (manifest, first, _, first_irq, _) = test_manifest();
    let mut broker = DeviceBroker::new(&manifest);
    let mut session = broker.provision_device::<4>(first).unwrap();
    let grant = broker.deliver_mmio(first, 0x8000, 0x2000).unwrap();
    session.receive_mmio(grant).unwrap();
    let route = broker
        .deliver_irq(first, first_irq, LogicalProcessor::new(2), Vector::new(50))
        .unwrap();
    session.receive_irq(route).unwrap();
    let bound = broker
        .bind_driver(session, driver)
        .map_err(|(e, _)| e)
        .unwrap();
    let active = broker.activate_device(bound).map_err(|(e, _)| e).unwrap();
    let mmio = active.bundle().mmio().unwrap();
    let irq = active.bundle().interrupt_route().unwrap();
    let observed = (
        mmio.base(),
        mmio.length(),
        irq.source(),
        irq.processor().index(),
        irq.vector().value(),
    );
    broker.revoke_device(active).unwrap();
    observed
}

#[test]
fn s6_native_and_driver_domain_providers_observe_identical_resources() {
    assert_eq!(
        provision_provider(NativeProvider),
        provision_provider(DriverDomainProvider)
    );
}

// ── Lane-08: bounded multi-BAR MMIO grants (MSI-X table BAR) ─────────
// QEMU's virtio-blk-pci keeps the register file in BAR4 but the MSI-X
// table+PBA in BAR1; the single-grant model made the table permanently
// unreachable (TableBarNotGranted). `deliver_mmio` now admits up to
// `MAX_MMIO_GRANTS_PER_DEVICE` disjoint windows per device — same
// lifecycle gate, same global non-overlap (INCLUDING against the
// device's own first grant), same ledger sweep on release/revoke.

#[test]
fn s6_second_mmio_grant_for_same_device_is_bounded() {
    let (manifest, first, second, _, _) = test_manifest();
    let mut broker = DeviceBroker::new(&manifest);
    let mut first_session = broker.provision_device::<4>(first).unwrap();
    let mut second_session = broker.provision_device::<4>(second).unwrap();

    // Two disjoint windows land for one device (register BAR + MSI-X
    // table BAR); the bound is exactly MAX_MMIO_GRANTS_PER_DEVICE.
    let g1 = broker.deliver_mmio(first, 0x1000, 0x1000).unwrap();
    let g2 = broker.deliver_mmio(first, 0x2000, 0x1000).unwrap();
    assert_ne!(g1, g2);
    first_session.receive_mmio(g1).unwrap();
    first_session.receive_mmio(g2).unwrap();
    // The primary accessor still yields the FIRST delivered window —
    // consumers that assume the register BAR keep working; the full set
    // is observable via mmio_grants().
    assert_eq!(first_session.bundle().mmio(), Some(g1));
    let held: std::vec::Vec<_> = first_session.bundle().mmio_grants().collect();
    assert_eq!(held.len(), 2);
    assert!(held.contains(&g1) && held.contains(&g2));

    // A third window exceeds the per-device bound.
    assert_eq!(
        broker.deliver_mmio(first, 0x3000, 0x1000),
        Err(BrokerError::ResourceAlreadyDelivered)
    );

    // Same-device overlap is still a conflict: the second grant is for
    // a DIFFERENT BAR, never a second copy of the first window. (Exact
    // re-grant of g1's range hits the overlap rule first.)
    assert_eq!(
        broker.deliver_mmio(first, 0x1000, 0x1000),
        Err(BrokerError::MmioRangeConflict),
        "overlapping the device's own live grant must refuse, not double-grant"
    );

    // Cross-device overlap enforcement is unchanged.
    assert_eq!(
        broker.deliver_mmio(second, 0x2000, 0x1000),
        Err(BrokerError::MmioRangeConflict)
    );
    let s2 = broker.deliver_mmio(second, 0x4000, 0x1000).unwrap();
    second_session.receive_mmio(s2).unwrap();

    broker.release_provisioned(first_session);
    broker.release_provisioned(second_session);
}

#[test]
fn s6_session_mmio_slots_dedup_and_bound() {
    let (manifest, first, _, _, _) = test_manifest();
    let mut broker = DeviceBroker::new(&manifest);
    let mut session = broker.provision_device::<4>(first).unwrap();
    let g1 = broker.deliver_mmio(first, 0x4000, 0x1000).unwrap();
    let g2 = broker.deliver_mmio(first, 0x5000, 0x1000).unwrap();
    session.receive_mmio(g1).unwrap();
    // Re-receiving the SAME grant is still a duplicate delivery — the
    // multi-slot model admits distinct windows, not replays.
    assert_eq!(
        session.receive_mmio(g1),
        Err(BrokerError::ResourceAlreadyDelivered)
    );
    session.receive_mmio(g2).unwrap();
    // A third receive cannot be exercised through the public surface:
    // deliver_mmio's per-device bound means a third grant to this
    // device can never be minted in the first place — the broker-side
    // bound is what makes the session slot bound unreachable-by-flow.
    broker.release_provisioned(session);
}

#[derive(Debug)]
struct BareProvider;
impl<const N: usize> DriverInstance<N> for BareProvider {
    fn activate(&mut self, _bundle: &mut ResourceBundle<N>) -> Result<(), BrokerError> {
        Ok(())
    }
}

#[test]
fn s6_revocation_sweeps_every_mmio_grant() {
    // A Bound+Active device holding BOTH grants: revoke sweeps every
    // ledger entry owned by the device, and a re-provisioned cycle can
    // re-deliver both windows without a bogus MmioRangeConflict.
    let (manifest, first, _, _, _) = test_manifest();
    let mut broker = DeviceBroker::new(&manifest);
    let mut session = broker.provision_device::<4>(first).unwrap();
    session
        .receive_mmio(broker.deliver_mmio(first, 0x8000, 0x1000).unwrap())
        .unwrap();
    session
        .receive_mmio(broker.deliver_mmio(first, 0x9000, 0x1000).unwrap())
        .unwrap();
    let bound = broker
        .bind_driver(session, BareProvider)
        .map_err(|(e, _)| e)
        .unwrap();
    let active = broker.activate_device(bound).map_err(|(e, _)| e).unwrap();
    broker.revoke_device(active).unwrap();

    let mut next = broker.provision_device::<4>(first).unwrap();
    let r1 = broker.deliver_mmio(first, 0x8000, 0x1000).unwrap();
    let r2 = broker.deliver_mmio(first, 0x9000, 0x1000).unwrap();
    next.receive_mmio(r1).unwrap();
    next.receive_mmio(r2).unwrap();
    // The dedup rule still holds under the new generation too.
    assert_eq!(
        next.receive_mmio(r1),
        Err(BrokerError::ResourceAlreadyDelivered)
    );
    broker.release_provisioned(next);
}
