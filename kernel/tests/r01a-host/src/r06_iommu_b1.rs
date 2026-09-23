//! R0.6 Phase 18 / B1 — host tests for `SYS_DMA_ATTACH_DEVICE` and
//! `SYS_DMA_DETACH_DEVICE` authority presentation, broker policy, and
//! fail-closed IR precondition.
//!
//! Covered here:
//!   - missing device cap, wrong cap type, tagged VM-authority ref;
//!   - dead/non-existent `VIRTIO_DEVICES` entry;
//!   - `PHASE2_BROKER` absent;
//!   - `IommuAssignmentPolicy::Blocked` (kernel-gathered evidence);
//!   - §5.1 interrupt-remapping precondition fails closed with `UnsupportedBackend`;
//!   - reassignment refused while an attachment id is still recorded;
//!   - detach of a never-attached device returns `InvalidState`;
//!   - `DeviceBroker::issue_dma_attachment` domain binding and clearing.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainError;
    use crate::pci::device::Bdf;
    use crate::platform::broker::authority::{
        DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
        DmaDomainGeneration, DmaDomainId, DmaDomainToken, MemoryDomainId,
    };
    use crate::platform::broker::{
        BrokerError, DeviceBroker, DeviceLifecycle, DriverInstance, ResourceBundle,
    };
    use crate::dma_domain::DmaDomainObject;
    use crate::platform::device_tree::{
        DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnit, IommuUnitId, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::wiring::PHASE2_BROKER;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{create_broker_mmio_grant, create_mock_authority, create_mock_device};

    use crate::platform::attributes::DeviceCapabilities;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    // Covered and uncovered PCI BDFs used by the synthetic topology.
    const BDF_COVERED: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    const BDF_UNCOVERED: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 5,
        function: 0,
    };
    const PCI_COVERED: PciBdf = match PciBdf::new(0, 0, 4, 0) {
        Ok(b) => b,
        Err(_) => panic!("invalid covered BDF"),
    };
    const PCI_UNCOVERED: PciBdf = match PciBdf::new(0, 0, 5, 0) {
        Ok(b) => b,
        Err(_) => panic!("invalid uncovered BDF"),
    };

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) {
        space
            .test_install_authority_cap(crate::cnode_h(&*space, root), 2, auth_slot, AuthorityGrantClass::VmHosting)
            .expect("authority install");
    }

    fn create_dma_domain(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dma_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        space.dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 2, dma_slot)
    }

    fn virtio_handle_for(bdf: Bdf) -> u64 {
        let dev = create_mock_device();
        // BDF is hard-coded in create_mock_device to (0,0,4,0); override it.
        let mut dev = dev;
        dev.bdf = bdf;
        let auth = create_mock_authority();
        let grant = create_broker_mmio_grant();
        register_device(dev, auth, grant, bdf).expect("register virtio device")
    }

    fn set_b1_device_tree() {
        let mut tree = DeviceTree::<512>::new();

        // Add the covered and uncovered PCI devices to the device tree.
        let id_covered = DeviceId::Pci(PCI_COVERED);
        let id_uncovered = DeviceId::Pci(PCI_UNCOVERED);
        tree.register_device(PlatformDevice::new(
            id_covered,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PCI_COVERED,
                message: 0,
            },
        ))
        .unwrap();
        tree.register_device(PlatformDevice::new(
            id_uncovered,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PCI_UNCOVERED,
                message: 0,
            },
        ))
        .unwrap();

        // Only the covered device sits behind an IOMMU unit.
        tree.register_iommu(IommuUnit::new(
            IommuUnitId::new(1),
            DeviceScope::exact(id_covered),
        ))
        .unwrap();

        let leaked = Box::leak(Box::new(tree));
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = Some(leaked);
    }

    fn broker_manifest_with(devices: &[DeviceId]) -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for &id in devices {
            tree.register_device(PlatformDevice::new(
                id,
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                match id {
                    DeviceId::Pci(bdf) => InterruptSource::PciMsi { bdf, message: 0 },
                    _ => InterruptSource::PciMsi {
                        bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                        message: 0,
                    },
                },
            ))
            .unwrap();
        }
        Box::leak(Box::new(tree))
    }

    fn install_broker(devices: &[DeviceId]) {
        let manifest = broker_manifest_with(devices);
        let broker = DeviceBroker::new(manifest);
        *PHASE2_BROKER.lock() = Some(broker);
    }

    fn clear_broker() {
        *PHASE2_BROKER.lock() = None;
    }

    fn reset_host_fixtures() {
        // B1 tests mint fresh VirtIO handoff entries and install their own
        // broker and device tree; clear global tables so the 4-slot
        // VIRTIO_DEVICES table is not exhausted across sequential tests and
        // the device-tree override does not leak between tests.
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
        *PHASE2_BROKER.lock() = None;
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = None;
    }

    // ── cap-presentation refusal classes ────────────────────────────────

    #[test]
    fn attach_missing_device_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        
        let dma_cptr = dest_cptr(5);

        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(99));
        assert!(matches!(res, Err(DmaDomainError::CapSpace(_))), "{:?}", res);
    }

    #[test]
    fn attach_wrong_cap_type() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        
        let dma_cptr = dest_cptr(5);

        // Insert a raw Frame cap at slot 6 as the "device" cap.
        let frame = Capability::new(CapType::Frame, CapRights::READ, 1);
        space.test_insert_cap(dest, 6, frame).unwrap();

        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidArgument(_))), "{:?}", res);
    }

    #[test]
    fn attach_device_arg_is_a_pure_device_handle() {
        // 24.5b: the tagged-authority overload is retired — a
        // `VirtioDevice` cap carrying a high-bit `object_ref` is just a
        // device handle naming a nonexistent device; rows 64/65 have no
        // authority path at all.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();

        let dma_cptr = dest_cptr(5);

        let vm_auth_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, 1 << 63);
        space.test_insert_cap(dest, 6, vm_auth_cap).unwrap();

        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
    }

    #[test]
    fn attach_dead_virtio_entry() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        
        let dma_cptr = dest_cptr(5);

        // Slot 6 points to a VirtioDevice cap whose object_ref has no table entry.
        let dead_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, 99);
        space.test_insert_cap(dest, 6, dead_cap).unwrap();

        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
    }

    #[test]
    fn attach_broker_absent() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        
        let dma_cptr = dest_cptr(5);

        let handle = virtio_handle_for(BDF_COVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 6, dev_cap).unwrap();

        clear_broker();
        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
    }

    #[test]
    fn attach_device_not_in_broker() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        
        let dma_cptr = dest_cptr(5);

        let handle = virtio_handle_for(BDF_COVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 6, dev_cap).unwrap();

        // Broker exists but does not know the covered PCI device.
        let other = DeviceId::Pci(PciBdf::new(0, 0, 7, 0).unwrap());
        install_broker(&[other]);

        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
    }

    #[test]
    fn attach_policy_blocked() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        set_b1_device_tree();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        
        let dma_cptr = dest_cptr(5);

        let handle = virtio_handle_for(BDF_UNCOVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 6, dev_cap).unwrap();

        install_broker(&[DeviceId::Pci(PCI_UNCOVERED)]);

        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
    }

    #[test]
    fn attach_ir_precondition_fails_closed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        set_b1_device_tree();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        
        let dma_cptr = dest_cptr(5);

        let handle = virtio_handle_for(BDF_COVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 6, dev_cap).unwrap();

        install_broker(&[DeviceId::Pci(PCI_COVERED)]);

        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(6));
        assert!(
            matches!(res, Err(DmaDomainError::UnsupportedBackend(_))),
            "{:?}",
            res
        );
    }

    #[test]
    fn attach_reassignment_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        // Domain A will hold the synthetic attachment record.
        let domain_a = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let _domain_a_cptr = dest_cptr(5);
        // Domain B is the target of the illegal second attach.
        let _domain_b = create_dma_domain(&mut space, root, auth_cptr, 6).unwrap();
        let domain_b_cptr = dest_cptr(6);

        let handle = virtio_handle_for(BDF_COVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 7, dev_cap).unwrap();
        let device_cptr = dest_cptr(7);

        // Pre-seed domain A's attachment list as if the device were attached.
        let attachment_id = DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED))
            .unwrap();
        let domain_token = space.dma_domain_object(domain_a).unwrap().broker_token();
        space
            .dma_domain_object_mut(domain_a)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                attachment_id,
                DeviceAttachmentGeneration::new(domain_token.generation().get()).unwrap(),
                DeviceAttachmentGeneration::initial(),
                domain_token,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();

        // Attempting to attach the same device to domain B must be refused.
        let res = space.dma_domain_attach_device(crate::cnode_h(&*space, root), domain_b_cptr, device_cptr);
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
    }

    #[test]
    fn detach_never_attached_device() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        let handle = virtio_handle_for(BDF_COVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 6, dev_cap).unwrap();

        let res = space.dma_domain_detach_device(crate::cnode_h(&*space, root), dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
    }

    /// A driver whose `activate` always fails — drives the device to the
    /// terminal `Failed` lifecycle state.
    #[derive(Debug)]
    struct FailingDriver;
    impl DriverInstance<16> for FailingDriver {
        fn activate(&mut self, _bundle: &mut ResourceBundle<16>) -> Result<(), BrokerError> {
            Err(BrokerError::DriverActivationFailed)
        }
    }

    #[test]
    fn broker_issue_dma_attachment_domain_binding() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();

        // F-10: the presented token must name a LIVE DmaDomainObject.
        let domain = DmaDomainObject::new(1).unwrap();
        let domain_token = domain.broker_token();

        let attachment = broker
            .issue_dma_attachment(id, &domain, domain_token)
            .unwrap();
        assert_eq!(attachment.domain(), domain_token);

        // F-9: clear and re-issue is allowed within the same provisioning
        // cycle — but the re-issued token is DISTINCT byte-for-byte.
        broker.clear_dma_attachment(id, domain_token).unwrap();
        let attachment2 = broker
            .issue_dma_attachment(id, &domain, domain_token)
            .unwrap();
        assert_eq!(attachment2.domain(), domain_token);
        assert_ne!(
            attachment, attachment2,
            "a re-issued attachment token must differ from the retired one"
        );
        assert!(
            attachment2.attachment_epoch().get() > attachment.attachment_epoch().get(),
            "re-issue must carry a bumped attachment epoch"
        );

        broker.release_provisioned(session);
    }

    #[test]
    fn broker_issue_dma_attachment_rejects_wrong_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();

        let domain = DmaDomainObject::new(1).unwrap();
        let live = domain.broker_token();

        // Forged token: same id, wrong (future) generation.
        let forged = DmaDomainToken::new(
            live.id(),
            DmaDomainGeneration::new(live.generation().get() + 1).unwrap(),
        );
        assert!(
            matches!(
                broker.issue_dma_attachment(id, &domain, forged),
                Err(BrokerError::ResourceGrantMismatch)
            ),
            "a forged domain token must be refused"
        );

        // Dead domain: a token minted by a DIFFERENT live domain object.
        let other = DmaDomainObject::new(1).unwrap();
        assert!(
            matches!(
                broker.issue_dma_attachment(id, &domain, other.broker_token()),
                Err(BrokerError::ResourceGrantMismatch)
            ),
            "a foreign domain's token must be refused"
        );

        // The live token still issues cleanly, and single issuance holds:
        // a second issue — even to another live domain — is refused.
        let attachment = broker
            .issue_dma_attachment(id, &domain, live)
            .unwrap();
        assert!(matches!(
            broker.issue_dma_attachment(id, &other, other.broker_token()),
            Err(BrokerError::ResourceAlreadyDelivered)
        ));

        // Structural authority check still applies downstream.
        let mem = MemoryDomainId::allocate().unwrap();
        let authority = crate::platform::broker::authority::DmaDomainAuthority::<16>::new_for_test(
            mem,
            other.broker_token(),
            attachment,
        );
        assert!(
            authority.is_err(),
            "authority construction must reject cross-domain attachment token"
        );

        broker.release_provisioned(session);
    }

    #[test]
    fn detach_scoped_clear_does_not_rearm_issuance_for_the_wrong_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();

        let domain_a = DmaDomainObject::new(1).unwrap();
        let domain_b = DmaDomainObject::new(1).unwrap();
        let token_a = domain_a.broker_token();

        let t1 = broker
            .issue_dma_attachment(id, &domain_a, token_a)
            .unwrap();

        // A clear presenting domain B's token is refused — the device's
        // issuance must stay armed against the LIVE domain A binding.
        assert!(matches!(
            broker.clear_dma_attachment(id, domain_b.broker_token()),
            Err(BrokerError::ResourceGrantMismatch)
        ));
        assert!(matches!(
            broker.issue_dma_attachment(id, &domain_a, token_a),
            Err(BrokerError::ResourceAlreadyDelivered)
        ));

        // The correctly-scoped clear re-arms issuance — with a bumped epoch.
        broker.clear_dma_attachment(id, token_a).unwrap();
        let t2 = broker
            .issue_dma_attachment(id, &domain_a, token_a)
            .unwrap();
        assert_ne!(t1, t2, "re-issued token must carry the bumped epoch");

        broker.release_provisioned(session);
    }

    #[test]
    fn failed_device_is_terminal_no_path_returns_to_provisioned() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);

        let session = broker.provision_device::<16>(id).unwrap();
        let bound = match broker.bind_driver(session, FailingDriver) {
            Ok(b) => b,
            Err((e, _s)) => panic!("bind failed: {:?}", e),
        };
        let Err((_e, bound_back)) = broker.activate_device(bound) else {
            panic!("FailingDriver must fail activation");
        };
        assert_eq!(
            broker.lifecycle_of(id),
            Some(DeviceLifecycle::Failed),
            "activation failure must mark the device Failed"
        );

        // Path 1 — revoke: refused (Failed is outside the revocation set);
        // the session is still retired (defused + dropped).
        assert!(matches!(
            broker.revoke_device(bound_back),
            Err(BrokerError::InvalidStateTransition)
        ));
        assert_eq!(broker.lifecycle_of(id), Some(DeviceLifecycle::Failed));

        // Path 2 — re-provision: refused; Failed admits no transition.
        assert!(matches!(
            broker.provision_device::<16>(id),
            Err(BrokerError::DeviceAlreadyProvisioned)
        ));
        assert_eq!(broker.lifecycle_of(id), Some(DeviceLifecycle::Failed));

        // Path 3 — assignment gating: Failed is not assignable.
        assert_eq!(broker.may_be_assigned(&crate::platform::broker::policy::IommuAssignmentInput {
            device_id: id,
            bdf: None,
            coverage: crate::platform::iommu_wiring::DeviceProtection::Blocked,
            iommu_unit: None,
            downstream_port_translates_p2p: false,
            acs: crate::platform::broker::policy::IommuAcsEvidence {
                peer_forwarding_disabled: None,
            },
            peer_group: None,
            peer_group_members_assigned: false,
            unsafe_capabilities: crate::platform::broker::policy::IommuUnsafeCapabilities {
                sriov_enabled: None,
                ari_enabled: None,
                ats_enabled: None,
                pri_enabled: None,
                pasid_enabled: None,
            },
            rmrr_covered: false,
            identity_map_policy: false,
        }), Err(BrokerError::InvalidStateTransition));
    }

    #[test]
    fn revoked_device_reprovisions_and_epoch_keeps_tokens_distinct() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);

        // Revoked → Provisioned is a ratified re-provisioning path: drive
        // the device to Bound, revoke it, then provision again.
        let session = broker.provision_device::<16>(id).unwrap();
        let bound = match broker.bind_driver(session, FailingDriver) {
            Ok(b) => b,
            Err((e, _s)) => panic!("bind failed: {:?}", e),
        };
        broker.revoke_device(bound).unwrap();
        assert_eq!(broker.lifecycle_of(id), Some(DeviceLifecycle::Revoked));

        let session2 = broker.provision_device::<16>(id).unwrap();
        assert_eq!(
            broker.lifecycle_of(id),
            Some(DeviceLifecycle::Provisioned)
        );

        // The domain-binding epoch never reset: a token minted in the new
        // cycle is distinct from anything issued in the old one.
        let domain = DmaDomainObject::new(1).unwrap();
        let t = broker
            .issue_dma_attachment(id, &domain, domain.broker_token())
            .unwrap();
        assert!(
            t.attachment_epoch().get() >= 2,
            "revocation must have advanced the attachment epoch, got {}",
            t.attachment_epoch().get()
        );

        broker.release_provisioned(session2);
    }

    #[test]
    fn attachment_token_generation_reflects_the_domain_epoch() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();

        // A domain object whose registry slot is on its SECOND use —
        // epoch 2. The minted attachment token's generation must equal
        // the domain epoch, not the device's provisioning counter (1).
        let domain = DmaDomainObject::new(2).unwrap();
        assert_eq!(domain.broker_token().generation().get(), 2);

        let t = broker
            .issue_dma_attachment(id, &domain, domain.broker_token())
            .unwrap();
        assert_eq!(
            t.generation().get(),
            2,
            "the attachment token's generation is the domain epoch"
        );
        assert_eq!(t.domain(), domain.broker_token());
        // Re-aim (comp-r1-corr): provision itself is the fourth
        // clearing door — it retires the pre-provision cycle
        // (epoch 1 → 2, matching revoke/release which also bump
        // unconditionally), so the first attachment cycle reads 2.
        assert_eq!(
            t.attachment_epoch().get(),
            2,
            "first attachment cycle after the provision retire"
        );

        broker.release_provisioned(session);
    }

    #[test]
    fn detach_via_wrong_domain_refuses_and_preserves_the_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_a = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let _domain_b = create_dma_domain(&mut space, root, auth_cptr, 6).unwrap();
        let domain_b_cptr = dest_cptr(6);

        let handle = virtio_handle_for(BDF_COVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 7, dev_cap).unwrap();
        let device_cptr = dest_cptr(7);

        // Seed domain A with the live-scoped attachment record.
        let attachment_id =
            DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED)).unwrap();
        let token_a = space.dma_domain_object(domain_a).unwrap().broker_token();
        space
            .dma_domain_object_mut(domain_a)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                attachment_id,
                DeviceAttachmentGeneration::new(token_a.generation().get()).unwrap(),
                DeviceAttachmentGeneration::initial(),
                token_a,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();

        // Detach via domain B is refused and the domain-A record is intact.
        let res = space.dma_domain_detach_device(crate::cnode_h(&*space, root), domain_b_cptr, device_cptr);
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
        assert_eq!(
            space
                .dma_domain_object(domain_a)
                .unwrap()
                .attached_devices
                .len(),
            1,
            "a wrong-domain detach must not retire domain A's record"
        );
    }

    #[test]
    fn detach_rejects_a_stale_epoch_attachment_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_a = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let domain_a_cptr = dest_cptr(5);

        let handle = virtio_handle_for(BDF_COVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 6, dev_cap).unwrap();
        let device_cptr = dest_cptr(6);

        // Seed a record bound to a STALE epoch of the same domain id —
        // the generation differs from the live broker token.
        let attachment_id =
            DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED)).unwrap();
        let live = space.dma_domain_object(domain_a).unwrap().broker_token();
        let stale = DmaDomainToken::new(
            live.id(),
            DmaDomainGeneration::new(live.generation().get() + 1).unwrap(),
        );
        space
            .dma_domain_object_mut(domain_a)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                attachment_id,
                DeviceAttachmentGeneration::new(stale.generation().get()).unwrap(),
                DeviceAttachmentGeneration::initial(),
                stale,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();

        let res = space.dma_domain_detach_device(crate::cnode_h(&*space, root), domain_a_cptr, device_cptr);
        assert!(
            matches!(res, Err(DmaDomainError::InvalidState(_))),
            "a stale-epoch record must not be detachable, {:?}",
            res
        );
    }

    /// F-16 (19.18b): without a programmable IOMMU backend detach must
    /// refuse `UnsupportedBackend` and mutate NOTHING — the attachment
    /// record and the broker's claim stay authoritative. The pre-fix
    /// polarity ran the mutation on the default profile; this test is
    /// green only when the no-backend arm refuses.
    #[test]
    fn detach_without_programmable_backend_refuses_and_mutates_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_a = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let domain_a_cptr = dest_cptr(5);

        let handle = virtio_handle_for(BDF_COVERED);
        let dev_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, handle);
        space.test_insert_cap(dest, 6, dev_cap).unwrap();
        let device_cptr = dest_cptr(6);

        // Seed a record bound to the LIVE domain token — passes the
        // (device, domain, generation) scope check and reaches the
        // backend arms.
        let attachment_id =
            DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED)).unwrap();
        let token_a = space.dma_domain_object(domain_a).unwrap().broker_token();
        space
            .dma_domain_object_mut(domain_a)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                attachment_id,
                DeviceAttachmentGeneration::new(token_a.generation().get()).unwrap(),
                DeviceAttachmentGeneration::initial(),
                token_a,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();

        let res = space.dma_domain_detach_device(crate::cnode_h(&*space, root), domain_a_cptr, device_cptr);
        assert!(
            matches!(res, Err(DmaDomainError::UnsupportedBackend(_))),
            "no programmable backend => detach must refuse UnsupportedBackend, {:?}",
            res
        );
        assert_eq!(
            space
                .dma_domain_object(domain_a)
                .unwrap()
                .attached_devices
                .len(),
            1,
            "a refused detach must not retire the attachment record"
        );
    }
}
