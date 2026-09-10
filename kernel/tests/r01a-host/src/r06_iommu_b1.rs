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
        DmaDomainGeneration, DmaDomainId, DmaDomainToken, MemoryDomainId,
    };
    use crate::platform::broker::DeviceBroker;
    use crate::platform::device_tree::{
        DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnit, IommuUnitId, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::wiring::PHASE2_BROKER;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{create_broker_mmio_grant, create_mock_authority, create_mock_device};
    use crate::vm;

    use crate::platform::attributes::DeviceCapabilities;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
        vm::reset_vm_authorities();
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

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) -> u64 {
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        space
            .bind_vm_authority_to_cnode_slot(root, 2, auth_slot, authority_ref)
            .expect("authority mint");
        authority_ref
    }

    fn create_dma_domain(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dma_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        space.dma_domain_create(root, auth_cptr, 2, dma_slot)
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

        let res = space.dma_domain_attach_device(root, dma_cptr, dest_cptr(99));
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

        let res = space.dma_domain_attach_device(root, dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidArgument(_))), "{:?}", res);
    }

    #[test]
    fn attach_tagged_vm_authority_ref() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        let _domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        
        let dma_cptr = dest_cptr(5);

        let tagged = vm::vm_authority_object_ref(0);
        let vm_auth_cap = Capability::new(CapType::VirtioDevice, CapRights::READ, tagged);
        space.test_insert_cap(dest, 6, vm_auth_cap).unwrap();

        let res = space.dma_domain_attach_device(root, dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidArgument(_))), "{:?}", res);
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

        let res = space.dma_domain_attach_device(root, dma_cptr, dest_cptr(6));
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
        let res = space.dma_domain_attach_device(root, dma_cptr, dest_cptr(6));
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

        let res = space.dma_domain_attach_device(root, dma_cptr, dest_cptr(6));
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

        let res = space.dma_domain_attach_device(root, dma_cptr, dest_cptr(6));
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

        let res = space.dma_domain_attach_device(root, dma_cptr, dest_cptr(6));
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
        let attachment_id = crate::platform::broker::authority::DeviceAttachmentId::from_device_id(
            DeviceId::Pci(PCI_COVERED),
        )
        .unwrap()
        .get();
        space.dma_domain_object_mut(domain_a)
            .unwrap()
            .attached_devices
            .push(attachment_id)
            .unwrap();

        // Attempting to attach the same device to domain B must be refused.
        let res = space.dma_domain_attach_device(root, domain_b_cptr, device_cptr);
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

        let res = space.dma_domain_detach_device(root, dma_cptr, dest_cptr(6));
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);
    }

    #[test]
    fn broker_issue_dma_attachment_domain_binding() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();

        let mem = MemoryDomainId::allocate().unwrap();
        let domain_id = DmaDomainId::new(mem.get()).unwrap();
        let domain_token = DmaDomainToken::new(domain_id, DmaDomainGeneration::initial());

        let attachment = broker.issue_dma_attachment(id, domain_token).unwrap();
        assert_eq!(attachment.domain(), domain_token);

        // Clear and re-issue is allowed within the same provisioning cycle.
        broker.clear_dma_attachment(id).unwrap();
        let attachment2 = broker.issue_dma_attachment(id, domain_token).unwrap();
        assert_eq!(attachment2.domain(), domain_token);

        broker.revoke_device(session).unwrap();
    }

    #[test]
    fn broker_issue_dma_attachment_rejects_wrong_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_host_fixtures();
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();

        let mem = MemoryDomainId::allocate().unwrap();
        let domain_id = DmaDomainId::new(mem.get()).unwrap();
        let domain_token = DmaDomainToken::new(domain_id, DmaDomainGeneration::initial());

        let attachment = broker.issue_dma_attachment(id, domain_token).unwrap();

        let other_mem = MemoryDomainId::allocate().unwrap();
        let other_id = DmaDomainId::new(other_mem.get()).unwrap();
        let other_token = DmaDomainToken::new(other_id, DmaDomainGeneration::initial());

        let authority = crate::platform::broker::authority::DmaDomainAuthority::<16>::new_for_test(
            mem,
            other_token,
            attachment,
        );
        assert!(
            authority.is_err(),
            "authority construction must reject cross-domain attachment token"
        );

        broker.revoke_device(session).unwrap();
    }
}
