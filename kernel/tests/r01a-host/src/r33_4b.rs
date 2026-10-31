//! Phase 33.4b — the claim→broker-issuance gap: diagnosis pin + bridge
//! verdict.
//!
//! 33.4 TCG evidence (ptvblk profile): `SYS_DMA_ATTACH_DEVICE` on the
//! claim-minted vblk handle refused with "device attachment issuance
//! refused by broker". Instrumented (`P33-ATTACH` marker) the refusal
//! resolves to `BrokerError::InvalidStateTransition` with the device
//! still `Unprovisioned` — the claim path mints caps, Authority, and
//! the handoff handle but never provisions the device in PHASE2_BROKER's
//! lifecycle table, so issuance's `Provisioned|Bound|Active` gate fails
//! closed.
//!
//! Bridge (option b — `issue_dma_attachment` consults the ownership
//! ledger): a claimed `Unprovisioned`/`Revoked` device admits issuance
//! when the presenting domain's `claim_binding` names a claim held by
//! the SAME owner root — the claim-minted `Authority(DeviceDma)` is the
//! domain binding. `Failed` stays terminal; `Provisioned`/`Bound`/
//! `Active` take the verbatim arm. Option (a) — claim registers the
//! device as provisioned — is dead on arrival: `provision_device` calls
//! `deliver_dma_domain`, which sets `issued_dma`, which `may_be_assigned`
//! refuses upstream (`ResourceAlreadyDelivered`); making it work needs a
//! new lifecycle state = contract rework.
//!
//! Devices: NIC `00:02.0` (the domain's bound claim — the e1000 analog),
//! VBLK `00:03.0` (the attached device — the ptvblk analog), FOREIGN
//! `00:05.0` (claimed by a different root), UNCLAIMED `00:06.0` (broker
//! manifest only).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::dma_domain::DmaDomainObject;
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::{
        BrokerError, DeviceBroker, DeviceLifecycle, DriverInstance, ResourceBundle,
    };
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        FirmwareIommuScope, FirmwareIommuUnit, join_iommu_inventory,
    };
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::source_pins::read_anchor;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const NIC_BDF: (u8, u8, u8) = (0, 2, 0);
    const VBLK_BDF: (u8, u8, u8) = (0, 3, 0);
    const FOREIGN_BDF: (u8, u8, u8) = (0, 5, 0);
    const UNCLAIMED_BDF: (u8, u8, u8) = (0, 6, 0);

    fn bdf((bus, device, function): (u8, u8, u8)) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    fn dev((bus, device, function): (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(bdf((bus, device, function)))
    }

    fn endpoint(bus: u8, device: u8, function: u8) -> FirmwareIommuScope {
        FirmwareIommuScope {
            bus,
            device,
            function,
            bus_scope: false,
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16)
            | ((bdf.device() as u64) << 11)
            | ((bdf.function() as u64) << 8)
    }

    fn claim_target(bdf: PciBdf) -> u64 {
        packed(0, pci_claim_id(bdf))
    }

    /// Claim-side inventory: every endpoint DMAR-covered so each claim
    /// mints `Authority(DeviceDma)` — the same coverage shape the vmm
    /// profile sees on the TCG q35 + intel-iommu topology.
    fn joined_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        let scopes = [
            endpoint(NIC_BDF.0, NIC_BDF.1, NIC_BDF.2),
            endpoint(VBLK_BDF.0, VBLK_BDF.1, VBLK_BDF.2),
            endpoint(FOREIGN_BDF.0, FOREIGN_BDF.1, FOREIGN_BDF.2),
            endpoint(UNCLAIMED_BDF.0, UNCLAIMED_BDF.1, UNCLAIMED_BDF.2),
        ];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &scopes,
        }];
        join_iommu_inventory(&mut tree, &units).expect("join");
        Box::leak(Box::new(tree))
    }

    /// Broker manifest: the same devices PHASE2_BROKER sees — registered
    /// but never provisioned (nothing claims them into a session).
    fn broker_manifest() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for id in [dev(NIC_BDF), dev(VBLK_BDF), dev(FOREIGN_BDF), dev(UNCLAIMED_BDF)] {
            tree.register_device(PlatformDevice::new(
                id,
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: id_pci_bdf(id),
                    message: 0,
                },
            ))
            .unwrap();
        }
        Box::leak(Box::new(tree))
    }

    fn id_pci_bdf(id: DeviceId) -> PciBdf {
        match id {
            DeviceId::Pci(b) => b,
            _ => unreachable!("fixture registers PCI ids only"),
        }
    }

    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(joined_tree());
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        (space, root, caller_cap)
    }

    fn add_target_root(
        space: &mut CapabilitySpace,
        caller_root: u64,
        cptr: u64,
    ) -> (u64, u64) {
        let target = space.test_create_cnode(5).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile registers");
        space
            .test_insert_cap(
                caller_root,
                cptr as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target CNode cap in caller root");
        (target, cptr)
    }

    /// Drive the real `device_claim` path: caps + ownership publish into
    /// the target root. `base_slot`/`anchor_slot` differ per claim so the
    /// windows do not collide.
    fn claim_device(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        id: DeviceId,
        cptr: u64,
        base_slot: u64,
        anchor_slot: u64,
    ) -> u32 {
        let DeviceId::Pci(target_bdf) = id else {
            unreachable!("PCI fixture");
        };
        let claim_gen = space
            .device_claim(
                caller_cap,
                claim_target(target_bdf),
                cptr,
                base_slot,
                0,
                anchor_slot,
            )
            .expect("claim succeeds");
        assert_eq!(
            ownership::claim_state(&id),
            Some(ClaimRecordState::Live),
            "claim must publish a live ownership record"
        );
        claim_gen
    }

    struct FailingDriver;
    impl DriverInstance<16> for FailingDriver {
        fn activate(&mut self, _bundle: &mut ResourceBundle<16>) -> Result<(), BrokerError> {
            Err(BrokerError::DriverActivationFailed)
        }
    }

    /// THE 33.4b diagnosis pin: a successful claim leaves the device
    /// `Unprovisioned` in the broker's lifecycle table — the gap that
    /// made `issue_dma_attachment` fail closed with
    /// `InvalidStateTransition` (P33-ATTACH marker on the TCG wire).
    #[test]
    fn claim_never_provisions_broker_lifecycle() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let vblk = dev(VBLK_BDF);
        let mut broker = DeviceBroker::new(broker_manifest());
        assert_eq!(
            broker.lifecycle_of(vblk),
            Some(DeviceLifecycle::Unprovisioned)
        );

        claim_device(&mut space, &caller_cap, vblk, cptr, 0, 5);

        // The claim minted caps + ownership; the broker's lifecycle is
        // untouched — this is the entire gap.
        assert_eq!(
            broker.lifecycle_of(vblk),
            Some(DeviceLifecycle::Unprovisioned),
            "claim must not provision the broker — the gap IS the lifecycle"
        );
    }

    /// THE ptvblk shape: the domain is bound to the NIC's claim and the
    /// VBLK is claimed by the SAME owner root — admission under the
    /// bridge issues the attachment.
    #[test]
    fn bridge_admits_same_owner_bound_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let nic = dev(NIC_BDF);
        let vblk = dev(VBLK_BDF);
        let nic_gen = claim_device(&mut space, &caller_cap, nic, cptr, 0, 5);
        claim_device(&mut space, &caller_cap, vblk, cptr, 16, 6);
        assert_eq!(
            ownership::owner_of(&nic).map(|(_, owner)| owner),
            ownership::owner_of(&vblk).map(|(_, owner)| owner),
            "both claims land on the same owner root — the vmm"
        );

        let mut broker = DeviceBroker::new(broker_manifest());
        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((nic, nic_gen));

        let attachment = broker
            .issue_dma_attachment(vblk, &domain, domain.broker_token())
            .expect("claim-bound domain attaches the claimed device");
        assert_eq!(attachment.domain(), domain.broker_token());

        // Single-issuance holds under the claim arm too.
        assert!(matches!(
            broker.issue_dma_attachment(vblk, &domain, domain.broker_token()),
            Err(BrokerError::ResourceAlreadyDelivered)
        ));
        // Clear is scoped to the presented domain token — a foreign
        // domain must not re-arm issuance.
        let other = DmaDomainObject::new(1).unwrap();
        assert!(matches!(
            broker.clear_dma_attachment(vblk, other.broker_token()),
            Err(BrokerError::ResourceGrantMismatch)
        ));
        broker
            .clear_dma_attachment(vblk, domain.broker_token())
            .expect("presenting domain clears its own attachment");
        let attachment2 = broker
            .issue_dma_attachment(vblk, &domain, domain.broker_token())
            .expect("re-issue after clear");
        assert!(
            attachment2.attachment_epoch().get() > attachment.attachment_epoch().get(),
            "re-issue carries a bumped attachment epoch"
        );
    }

    /// The self-bound shape: a domain bound to the attached device's OWN
    /// claim also admits — the authority literally wraps this device.
    #[test]
    fn bridge_admits_self_bound_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let vblk = dev(VBLK_BDF);
        let vblk_gen = claim_device(&mut space, &caller_cap, vblk, cptr, 0, 5);

        let mut broker = DeviceBroker::new(broker_manifest());
        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((vblk, vblk_gen));
        broker
            .issue_dma_attachment(vblk, &domain, domain.broker_token())
            .expect("self-bound domain attaches");
    }

    /// A claimed device presented to a domain bound to NOTHING must
    /// refuse — the claim alone does not name the domain.
    #[test]
    fn unbound_domain_refused_for_claimed_device() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let vblk = dev(VBLK_BDF);
        claim_device(&mut space, &caller_cap, vblk, cptr, 0, 5);

        let mut broker = DeviceBroker::new(broker_manifest());
        let domain = DmaDomainObject::new(1).unwrap();
        assert_eq!(domain.claim_binding, None);
        assert!(matches!(
            broker.issue_dma_attachment(vblk, &domain, domain.broker_token()),
            Err(BrokerError::InvalidStateTransition)
        ));
    }

    /// An unclaimed device presented to a bound domain must refuse —
    /// the domain's binding cannot conjure ownership of the device.
    #[test]
    fn unclaimed_device_refused_for_bound_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let nic = dev(NIC_BDF);
        let nic_gen = claim_device(&mut space, &caller_cap, nic, cptr, 0, 5);
        let unclaimed = dev(UNCLAIMED_BDF);
        assert_eq!(ownership::owner_of(&unclaimed), None);

        let mut broker = DeviceBroker::new(broker_manifest());
        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((nic, nic_gen));
        assert!(matches!(
            broker.issue_dma_attachment(unclaimed, &domain, domain.broker_token()),
            Err(BrokerError::InvalidStateTransition)
        ));
    }

    /// A domain bound to a claim owned by a DIFFERENT root must refuse —
    /// same-owner is the admission condition, not any-claim.
    #[test]
    fn foreign_owner_bound_claim_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);
        let (_target2, cptr2) = add_target_root(&mut space, root, 11);

        let vblk = dev(VBLK_BDF);
        let foreign = dev(FOREIGN_BDF);
        claim_device(&mut space, &caller_cap, vblk, cptr, 0, 5);
        let foreign_gen = claim_device(&mut space, &caller_cap, foreign, cptr2, 0, 6);
        assert_ne!(
            ownership::owner_of(&vblk).map(|(_, o)| o),
            ownership::owner_of(&foreign).map(|(_, o)| o),
            "different target roots mint different owners"
        );

        let mut broker = DeviceBroker::new(broker_manifest());
        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((foreign, foreign_gen));
        assert!(matches!(
            broker.issue_dma_attachment(vblk, &domain, domain.broker_token()),
            Err(BrokerError::InvalidStateTransition)
        ));
    }

    /// A domain bound to a claim at a STALE generation must refuse —
    /// the recorded generation must still be the live one.
    #[test]
    fn stale_bound_claim_generation_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let nic = dev(NIC_BDF);
        let vblk = dev(VBLK_BDF);
        let nic_gen = claim_device(&mut space, &caller_cap, nic, cptr, 0, 5);
        claim_device(&mut space, &caller_cap, vblk, cptr, 16, 6);

        let mut broker = DeviceBroker::new(broker_manifest());
        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((nic, nic_gen + 1));
        assert!(matches!(
            broker.issue_dma_attachment(vblk, &domain, domain.broker_token()),
            Err(BrokerError::InvalidStateTransition)
        ));
    }

    /// `Failed` is terminal: a live claim over a failed device does NOT
    /// admit issuance — the lifecycle arm checks Failed first.
    #[test]
    fn failed_lifecycle_stays_terminal_under_claim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let nic = dev(NIC_BDF);
        let vblk = dev(VBLK_BDF);
        let nic_gen = claim_device(&mut space, &caller_cap, nic, cptr, 0, 5);
        claim_device(&mut space, &caller_cap, vblk, cptr, 16, 6);

        let mut broker = DeviceBroker::new(broker_manifest());
        // Drive vblk to Failed through the session path.
        let session = broker.provision_device::<16>(vblk).unwrap();
        let bound = match broker.bind_driver(session, FailingDriver) {
            Ok(b) => b,
            Err((e, _s)) => panic!("bind failed: {:?}", e),
        };
        let Err((_e, bound_back)) = broker.activate_device(bound) else {
            panic!("FailingDriver must fail activation");
        };
        assert_eq!(
            broker.lifecycle_of(vblk),
            Some(DeviceLifecycle::Failed)
        );
        // Retire the session (defused + dropped) — Failed stands.
        let _ = broker.revoke_device(bound_back);

        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((nic, nic_gen));
        assert!(matches!(
            broker.issue_dma_attachment(vblk, &domain, domain.broker_token()),
            Err(BrokerError::InvalidStateTransition),
        ));
    }

    /// The non-claim broker flow is verbatim: a session-provisioned
    /// device issues to an UNBOUND domain exactly as before the bridge —
    /// no claim consult is consulted on the Provisioned arm.
    #[test]
    fn non_claim_flow_issue_unchanged() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let unclaimed = dev(UNCLAIMED_BDF);
        assert_eq!(ownership::owner_of(&unclaimed), None);

        let mut broker = DeviceBroker::new(broker_manifest());
        let session = broker.provision_device::<16>(unclaimed).unwrap();
        let domain = DmaDomainObject::new(1).unwrap();
        assert_eq!(domain.claim_binding, None);
        let attachment = broker
            .issue_dma_attachment(unclaimed, &domain, domain.broker_token())
            .expect("provisioned device issues to an unbound domain");
        assert_eq!(attachment.domain(), domain.broker_token());
        broker.release_provisioned(session);
    }

    /// Source pins — the bridge shape and the evidence marker.
    #[test]
    fn bridge_shape_source_pins() {
        let broker_src = read_anchor("kernel/src/platform/broker/broker.rs");
        // The claim-consult arm reads the ownership ledger, not a new
        // lifecycle state — no broker-table mutation on claim mint.
        assert!(
            broker_src.contains("platform::ownership::owner_of"),
            "issue_dma_attachment must consult the ownership ledger"
        );
        assert!(
            broker_src.contains("domain.claim_binding"),
            "admission keys on the domain's claim binding"
        );

        let space_src = read_anchor("kernel/src/cap/space.rs");
        assert!(
            space_src.contains("[P33-ATTACH]"),
            "the refusal-site diagnostic marker must be carried"
        );
        assert!(
            space_src.contains("ownership::binding_of"),
            "dma_domain_create must keep sourcing claim_binding from the ledger"
        );
    }
}
