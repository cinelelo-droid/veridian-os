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
    HandoffError, MAX_DEVICE_RANGES, begin_revocation, is_device_active, is_device_quarantined,
    mark_queue_armed, mint_device_capability, register_device, reset_for_test, revoke_device,
};
use crate::virtio::transport::{
    VIRTIO_PCI_DEVICE_ID_BLOCK, VIRTIO_PCI_VENDOR_ID, VirtioPciCap, VirtioPciCapType,
    VirtioPciDevice,
};

fn create_mock_authority() -> DmaDomainAuthority<MAX_DEVICE_RANGES> {
    let mem_id = MemoryDomainId::allocate().unwrap();
    let dom_id = DmaDomainId::new(1).unwrap();
    let dom_gen = crate::platform::broker::authority::DmaDomainGeneration::initial();
    let dom_token = DmaDomainToken::new(dom_id, dom_gen);

    let att_id = DeviceAttachmentId::new(1).unwrap();
    let att_gen = crate::platform::broker::authority::DeviceAttachmentGeneration::initial();
    let dev_id = DeviceIdentity::new(1, 1).unwrap();
    let att_token = DeviceAttachmentToken::new(att_id, att_gen, dom_token, dev_id);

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

    // The provisioning path binds the authority to the device location; a
    // handoff registration for any other BDF must be rejected.
    auth.bind_device_location(crate::platform::broker::authority::DmaDeviceLocation::new(
        0, 0, 4, 0,
    ))
    .unwrap();

    auth
}

fn create_mock_device() -> VirtioPciDevice {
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
    let mut cnode = CNode::new(4, 0, 0).unwrap();
    // Non-existent device handle 99
    let res = mint_device_capability(&mut cnode, 2, 99, CapRights::RW);
    assert_eq!(res, Err(HandoffError::DeviceNotFound));
}

/// S6 (INV-SYM): a mock BAR reaches register_device ONLY as a
/// broker-issued MMIOGrant — the tests exercise the real mediated path
/// (manifest → provision → deliver_mmio), never a raw address.
fn create_broker_mmio_grant() -> crate::platform::broker::MMIOGrant {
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
    broker.revoke_device(session).unwrap();
    grant
}

#[test]
fn broker_handoff_and_cspace_rights_confinement() {
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let handle = register_device(
        dev,
        auth,
        create_broker_mmio_grant(),
        Bdf {
            segment: 0,
            bus: 0,
            device: 4,
            function: 0,
        },
    )
    .expect("registration ok");

    let mut cnode = CNode::new(4, 0, 0).unwrap();
    // Mint with full RW + GRANT rights
    let res = mint_device_capability(
        &mut cnode,
        2,
        handle,
        CapRights::RW | CapRights::GRANT | CapRights::REVOKE,
    );
    assert!(res.is_ok());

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
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let handle = register_device(
        dev,
        auth,
        create_broker_mmio_grant(),
        Bdf {
            segment: 0,
            bus: 0,
            device: 4,
            function: 0,
        },
    )
    .expect("registration ok");

    assert!(is_device_active(handle));

    // Revoke device
    revoke_device(handle).expect("revoke ok");

    // Device is immediately marked inactive
    assert!(!is_device_active(handle));

    // Subsequent mint attempts are rejected fail-closed
    let mut cnode = CNode::new(4, 0, 0).unwrap();
    let res = mint_device_capability(&mut cnode, 3, handle, CapRights::RW);
    assert_eq!(res, Err(HandoffError::DeviceInactive));
}

#[test]
fn revocation_linearization_blocks_handoff_and_submit() {
    reset_for_test();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    let handle = register_device(dev, auth, create_broker_mmio_grant(), bdf).expect("register");
    assert!(is_device_active(handle));

    begin_revocation(handle).expect("enter revocation");
    assert!(
        !is_device_active(handle),
        "revoking is immediately not submittable"
    );
    assert_eq!(
        begin_revocation(handle),
        Err(HandoffError::OrderingViolation),
        "only one path may own the revocation transition"
    );

    let mut cnode = CNode::new(4, 0, 0).unwrap();
    assert_eq!(
        mint_device_capability(&mut cnode, 2, handle, CapRights::RW),
        Err(HandoffError::DeviceInactive),
        "a capability cannot be minted after the linearization point"
    );
}

#[test]
fn successful_revocation_is_idempotent() {
    reset_for_test();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    let handle = register_device(dev, auth, create_broker_mmio_grant(), bdf).expect("register");
    revoke_device(handle).expect("first revoke");
    assert!(!is_device_active(handle));
    revoke_device(handle).expect("repeated revoke is idempotent");
    assert!(!is_device_active(handle));
    assert!(!is_device_quarantined(handle));
}

#[test]
fn armed_queue_without_a_reset_path_is_quarantined_and_retained() {
    reset_for_test();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    let handle = register_device(dev, auth, create_broker_mmio_grant(), bdf).expect("register");
    mark_queue_armed(handle, 0x1000).expect("arm");

    // The host profile has no pci-program MMIO reset, so an armed queue cannot
    // be proven stopped. Revocation must retain the entry and resources.
    assert_eq!(revoke_device(handle), Err(HandoffError::Quarantined));
    assert!(!is_device_active(handle));
    assert!(is_device_quarantined(handle));
    assert_eq!(
        revoke_device(handle),
        Err(HandoffError::Quarantined),
        "quarantine is not retried without a state change"
    );
}

#[test]
fn concurrent_revocations_do_not_corrupt_the_entry() {
    reset_for_test();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    let handle = register_device(dev, auth, create_broker_mmio_grant(), bdf).expect("register");

    let mut workers = Vec::new();
    for _ in 0..8 {
        workers.push(std::thread::spawn(move || revoke_device(handle)));
    }
    let mut ok = 0;
    let mut errors = 0;
    for worker in workers {
        match worker.join().expect("worker") {
            Ok(()) => ok += 1,
            Err(HandoffError::OrderingViolation) | Err(HandoffError::DeviceInactive) => errors += 1,
            Err(HandoffError::Quarantined) => errors += 1,
            Err(other) => panic!("unexpected revocation result: {other:?}"),
        }
    }
    assert!(ok >= 1, "at least one revocation completes");
    assert_eq!(ok + errors, 8);
    assert!(!is_device_active(handle));
}

#[test]
fn registration_rejects_an_authority_bound_to_another_device() {
    reset_for_test();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    let wrong = Bdf {
        segment: 0,
        bus: 0,
        device: 5,
        function: 0,
    };
    assert_eq!(
        register_device(dev, auth, create_broker_mmio_grant(), wrong),
        Err(HandoffError::Unauthorized),
        "the authority names 00:04.0, not 00:05.0"
    );
}
