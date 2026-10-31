//! Host security and authority tests for S3: Broker -> CSpace VirtIO Capability Handoff.

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::cap::cnode::CNode;
use crate::pci::device::Bdf;
use crate::platform::broker::authority::{
    AuthorityRange, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity, DmaBufferKind,
    DmaDomainAuthority, DmaDomainId, DmaDomainToken, DmaPermissions, IntegrationError,
    MemoryDomainId,
};
use crate::virtio::handoff::{
    is_device_active, mint_device_capability, register_device, revoke_device, HandoffError,
    MAX_DEVICE_RANGES,
};
use crate::virtio::transport::{
    TransportError, VirtioPciCap, VirtioPciCapType, VirtioPciDevice, VIRTIO_PCI_DEVICE_ID_BLOCK,
    VIRTIO_PCI_VENDOR_ID,
};

pub(crate) fn create_mock_authority() -> DmaDomainAuthority<MAX_DEVICE_RANGES> {
    let mem_id = MemoryDomainId::allocate().unwrap();
    let dom_id = DmaDomainId::new(1).unwrap();
    let dom_gen = crate::platform::broker::authority::DmaDomainGeneration::initial();
    let dom_token = DmaDomainToken::new(dom_id, dom_gen);

    let att_id = DeviceAttachmentId::new(1).unwrap();
    let att_gen = crate::platform::broker::authority::DeviceAttachmentGeneration::initial();
    let dev_id = DeviceIdentity::new(1, 1).unwrap();
    let att_token = DeviceAttachmentToken::new(att_id, att_gen, att_gen, dom_token, dev_id);

    let mut auth = DmaDomainAuthority::new_for_test(mem_id, dom_token, att_token).unwrap();
    // Authorize IOVA window [0x1000_0000, 0x1001_0000) for Read + Write
    auth.add_range(
        0x1000_0000,
        0x10000,
        DmaPermissions {
            read: true,
            write: true,
        },
        DmaBufferKind::Pinned,
    )
    .unwrap();

    // Authorize IOVA window [0x2000_0000, 0x2000_1000) for Read-Only
    auth.add_range(
        0x2000_0000,
        0x1000,
        DmaPermissions::DEVICE_READ,
        DmaBufferKind::Pinned,
    )
    .unwrap();

    auth
}

pub(crate) fn create_mock_device() -> VirtioPciDevice {
    let bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    let mut dev = VirtioPciDevice::new(bdf, VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
    dev.common_cfg = Some(VirtioPciCap {
        cap_type: VirtioPciCapType::CommonCfg,
        bar: 4,
        offset: 0x0000,
        length: 0x0038,
        notify_off_multiplier: None,
    });
    dev.notify_cfg = Some(VirtioPciCap {
        cap_type: VirtioPciCapType::NotifyCfg,
        bar: 4,
        offset: 0x1000,
        length: 0x1000,
        notify_off_multiplier: Some(2),
    });
    dev.isr_cfg = Some(VirtioPciCap {
        cap_type: VirtioPciCapType::IsrCfg,
        bar: 4,
        offset: 0x0800,
        length: 1,
        notify_off_multiplier: None,
    });
    dev
}

#[test]
fn mint_without_broker_authorization_rejected() {
    let _suite = crate::test_sync::lock();
    // Non-existent device handle 99 (REV-10: the cap is returned for the
    // caller to install via insert_cap_slot, not inserted here).
    let res = mint_device_capability(99, CapRights::RW);
    assert!(matches!(res, Err(HandoffError::DeviceNotFound)));
}

/// S6 (INV-SYM): a mock BAR reaches register_device ONLY as a
/// broker-issued MMIOGrant — the tests exercise the real mediated path
/// (manifest → provision → deliver_mmio), never a raw address.
pub(crate) fn create_broker_mmio_grant() -> crate::platform::broker::MMIOGrant {
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::{DeviceBroker, PlatformManifest};
    use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
    use crate::platform::interrupt::{InterruptSource, PciBdf};

    let id = DeviceId::platform(0, 4);
    let mut manifest = PlatformManifest::new();
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PciBdf::new(0, 0, 4, 0).unwrap(),
                message: 0,
            },
        ))
        .unwrap();
    let mut broker = DeviceBroker::new(&manifest);
    let session = broker.provision_device::<16>(id).unwrap();
    let grant = broker.deliver_mmio(id, 0xFEB0_0000, 0x1000).unwrap();
    broker.release_provisioned(session);
    grant
}

#[test]
fn broker_handoff_and_cspace_rights_confinement() {
    let _suite = crate::test_sync::lock();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let handle = register_device(dev, auth, create_broker_mmio_grant(), Bdf { segment: 0, bus: 0, device: 4, function: 0 }).expect("registration ok");

    let mut cnode = CNode::new(4, 0, 0).unwrap();
    // Mint with full RW + GRANT rights (REV-10: returns the cap; the
    // production install path is `insert_cap_slot` — here the test
    // inserts it directly to keep this a pure handoff-module test).
    let cap = mint_device_capability(
        handle,
        CapRights::RW | CapRights::GRANT | CapRights::REVOKE,
    )
    .expect("mint ok");
    cnode.insert(2, cap);

    let cap = cnode.get(2).expect("cap exists");
    assert_eq!(cap.cap_type, CapType::VirtioDevice);
    assert_eq!(cap.object_ref, handle);
    assert!(cap.has_right(CapRights::READ));
    assert!(cap.has_right(CapRights::WRITE));
    assert!(cap.has_right(CapRights::GRANT));

    // Derive child cap with only READ right
    let child_cap = cap.mint(CapRights::READ, 0).expect("mint ok");
    assert_eq!(child_cap.cap_type, CapType::VirtioDevice);
    assert!(child_cap.has_right(CapRights::READ));
    assert!(!child_cap.has_right(CapRights::WRITE));
    assert!(!child_cap.has_right(CapRights::GRANT));

    // Child cap cannot mint further (no GRANT right)
    assert!(child_cap.mint(CapRights::READ, 0).is_none());
}

#[test]
fn dma_domain_authority_boundary_enforcement() {
    let _suite = crate::test_sync::lock();
    let auth = create_mock_authority();

    // 1. Authorized RW access within [0x1000_0000, 0x1001_0000)
    let kind = auth.authorize(
        0x1000_0000,
        0x1000,
        DmaPermissions {
            read: true,
            write: true,
        },
    );
    assert_eq!(kind, Ok(DmaBufferKind::Pinned));

    // 2. Unauthorized access outside any window
    let unauth = auth.authorize(0x3000_0000, 0x1000, DmaPermissions::DEVICE_READ);
    assert_eq!(unauth, Err(IntegrationError::RangeNotAuthorized));

    // 3. Write access requested on Read-Only window [0x2000_0000, 0x2000_1000)
    let denied = auth.authorize(
        0x2000_0000,
        0x1000,
        DmaPermissions {
            read: true,
            write: true,
        },
    );
    assert_eq!(denied, Err(IntegrationError::PermissionDenied));

    // 4. Overlapping window boundary overrun
    let overrun = auth.authorize(0x1000_F000, 0x2000, DmaPermissions::DEVICE_READ);
    assert_eq!(overrun, Err(IntegrationError::RangeNotAuthorized));
}

#[test]
fn revocation_lawful_order_enforced() {
    let _suite = crate::test_sync::lock();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let handle = register_device(dev, auth, create_broker_mmio_grant(), Bdf { segment: 0, bus: 0, device: 4, function: 0 }).expect("registration ok");

    assert!(is_device_active(handle));

    // Revoke device
    revoke_device(handle).expect("revoke ok");

    // Device is immediately marked inactive
    assert!(!is_device_active(handle));

    // Subsequent mint attempts are rejected fail-closed
    let res = mint_device_capability(handle, CapRights::RW);
    assert!(matches!(res, Err(HandoffError::DeviceInactive)));
}

/// Lane-07 (lifecycle audit): the broker's `revoke_device` admits only
/// Bound/Active — the handoff-table analogue must refuse the same way.
/// Every sibling mutator already gates `entry.active`; without the gate
/// a re-invocation on a tombstoned entry re-ran the unmap+probe+reset
/// ceremony and printed a second "revocation PASS" for hardware work
/// that did not happen (a false truthful emitter), while `DeviceNotFound`
/// on an empty/absent handle was unreachable before the ceremony ran.
#[test]
fn revocation_refuses_a_tombstoned_or_absent_device() {
    let _suite = crate::test_sync::lock();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let handle = register_device(dev, auth, create_broker_mmio_grant(), Bdf { segment: 0, bus: 0, device: 4, function: 0 }).expect("registration ok");

    // First revoke on the live entry: lawful ceremony, Ok.
    revoke_device(handle).expect("first revoke");
    assert!(!is_device_active(handle));

    // Second revoke: the entry is a tombstone — the transition is invalid
    // for its state and must refuse BEFORE any ceremony side effects.
    assert_eq!(
        revoke_device(handle),
        Err(HandoffError::DeviceInactive),
        "a revoked device cannot be revoked twice"
    );

    // An absent handle and an out-of-range handle both refuse as
    // DeviceNotFound — no ceremony ran for either.
    let empty_slot = (0..crate::virtio::handoff::MAX_VIRTIO_DEVICES as u64)
        .find(|h| {
            crate::virtio::handoff::with_entry(*h, |_| ()).is_none()
        })
        .expect("an empty table slot exists");
    assert_eq!(
        revoke_device(empty_slot),
        Err(HandoffError::DeviceNotFound)
    );
    assert_eq!(
        revoke_device(u64::MAX),
        Err(HandoffError::DeviceNotFound),
        "out-of-range handle must refuse, not index the table"
    );
}

#[test]
fn register_rejects_divergent_cap_bars() {
    let _suite = crate::test_sync::lock();
    // The grant covers exactly one BAR (common_cfg's). A device whose notify
    // cap names a different BAR would have its doorbell silently addressed at
    // `bar_phys + notify_off` — register_device must refuse it fail-closed.
    let auth = create_mock_authority();
    let mut dev = create_mock_device();
    dev.notify_cfg = Some(VirtioPciCap {
        cap_type: VirtioPciCapType::NotifyCfg,
        bar: 5, // spec-legal index, but not the granted BAR (4)
        offset: 0x1000,
        length: 0x1000,
        notify_off_multiplier: Some(2),
    });
    let res = register_device(
        dev,
        auth,
        create_broker_mmio_grant(),
        Bdf { segment: 0, bus: 0, device: 4, function: 0 },
    );
    assert_eq!(
        res,
        Err(HandoffError::Transport(TransportError::BarNotMapped(5)))
    );
}
