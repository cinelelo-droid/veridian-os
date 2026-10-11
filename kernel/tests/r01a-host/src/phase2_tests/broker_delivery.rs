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
    // F-PLT-1: `deliver_mmio` binds grants to declared `mmio_windows()`
    // -- the fixture declares every range the tests exercise.
    manifest
        .register_device(
            PlatformDevice::new(
                first,
                DeviceType::Storage,
                DeviceCapabilities::from_bits(0),
                first_irq,
            )
            .try_with_mmio_window(0x1000, 0x2000)
            .unwrap()
            .try_with_mmio_window(0x4000, 0x1000)
            .unwrap()
            .try_with_mmio_window(0x6000, 0x1000)
            .unwrap()
            .try_with_mmio_window(0x8000, 0x2000)
            .unwrap(),
        )
        .unwrap();
    manifest
        .register_device(
            PlatformDevice::new(
                second,
                DeviceType::Storage,
                DeviceCapabilities::from_bits(0),
                second_irq,
            )
            .try_with_mmio_window(0x3000, 0x1000)
            .unwrap(),
        )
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
    // F-PLT-1: the manifest's declared windows are pairwise-disjoint,
    // so a grant that would overlap an issued range is refused one
    // gate earlier -- the foreign range is simply undeclared for
    // `second`. The `MmioRangeConflict` arm stays as defense-in-depth.
    assert_eq!(
        broker.deliver_mmio(second, 0x2000, 0x1000),
        Err(BrokerError::MmioNotDeclared)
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
