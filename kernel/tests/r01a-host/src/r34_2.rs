//! Phase 34.2 — the claim-attach composition inside
//! `SYS_DMA_ATTACH_DEVICE` (P34-R2/R3, DQ-34-1(a)/3(a)/4(a)).
//!
//! The door arm under pin is `#[cfg(all(not(test), iommu-program,
//! virtio, r02b-i1-logical-topology))]` — it does not compile under
//! this harness, so the pins split the way the phase conventions split:
//! the DOOR'S OWN sequencing and predicate expression are pinned on the
//! production source (`read_anchor` over `kernel/src/cap/space.rs`), and
//! every mechanism the door composes is exercised on the REAL mounted
//! surfaces — the `IommuManager` release lattice (34.1), the real
//! `CapabilitySpace::dma_domain_by_iommu_did` CSpace survey (the
//! door's capless proof — 25.9 mounted it), and the real
//! `DeviceBroker` issuance/`clear_dma_attachment` pair the door's
//! `unwind_issuance` runs (33.4b's claim bridge).
//!
//! The predicate the pins encode, in the door's own order:
//!   issue_dma_attachment`?` (claim authorized) → `iommu_did` resolved
//!   (`bound_did` or `open_authorized_domain`) → `assignment_domain(bdf)`
//!   names a DID no `DmaDomainObject` stamps (capless = boot-held;
//!   blocked reaches the release and no-ops) → `release_held_binding`
//!   → `attach_and_program_device` re-points and re-arms the IRTE.
//!
//! DID-2 story carried from 34.1: PHASE4's `open_authorized_domain`
//! makes the boot-held domain a real `DmaDomain` record — capless is
//! the absent CSpace object, so `mappings`/`queue_armed` read honestly
//! manager-side and the release's own lattice carries every refusal
//! before any side effect.

#[cfg(test)]
mod tests {
    use crate::acpi::mcfg::{McfgEntry, McfgTable};
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::dma_domain::DmaDomainObject;
    use crate::iommu::{
        DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, Hpa, IommuError,
        IommuManager, Iova,
    };
    use crate::mm::pmm::PMM;
    use crate::pci::{device::Bdf, ecam, topology::PciTopology};
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::{BrokerError, DeviceBroker, DeviceLifecycle};
    use crate::platform::device_tree::{
        AuthorityGrantClass, DeviceId, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        join_iommu_inventory, FirmwareIommuScope, FirmwareIommuUnit,
    };
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::{mark_queue_armed, register_device, reset_devices};
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";

    /// The PHASE4 boot-held domain — capless: a real `DmaDomain` record
    /// no `DmaDomainObject` ever stamps.
    const CAPLESS: u16 = 2;
    /// The claiming domain's stamped DID (the 34.3 milestone's `3`).
    const CLAIM: u16 = 9;
    /// A DID no manager-side domain record carries at all.
    const NONEXISTENT: u16 = 0x77;

    const ECAM_BASE: u64 = 0xE000_0000;
    const VENDOR: u32 = 0x8086;

    /// Claim fixture devices — the r33_4b topology trimmed to the three
    /// arms this lane exercises: NIC = the domain's bound claim, VBLK =
    /// the boot-held attach target, UNCLAIMED = manifest-only.
    const NIC_BDF: (u8, u8, u8) = (0, 2, 0);
    const VBLK_BDF: (u8, u8, u8) = (0, 3, 0);
    const UNCLAIMED_BDF: (u8, u8, u8) = (0, 6, 0);

    fn bdf(device: u8, function: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus: 0,
            device,
            function,
        }
    }

    fn guest_domain(id: u16) -> DmaDomain {
        DmaDomain::new(DmaDomainId(id), DmaDomainState::GuestCandidate, None)
    }

    // ── ECAM shadow fixtures (the r33_1/r34_1 convention) ─────────

    fn ecam_phys(bdf: Bdf, offset: u16) -> u64 {
        ECAM_BASE
            + ((bdf.bus as u64) << 20)
            + ((bdf.device as u64) << 15)
            + ((bdf.function as u64) << 12)
            + offset as u64
    }

    fn seed(bdf: Bdf, offset: u16, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        let phys = ecam_phys(bdf, offset);
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    fn seed_endpoint(bdf: Bdf) {
        seed(bdf, 0x00, 0x1234_0000 | VENDOR);
        seed(bdf, 0x04, 0);
        seed(bdf, 0x08, 0);
        seed(bdf, 0x0C, 0);
    }

    /// Enumerate the seeded shadow — the fixture BDF is a real shadow
    /// device, not an invented address.
    fn enumerated(bdf: Bdf) -> PciTopology {
        let mcfg = McfgTable {
            entries: {
                let mut entries = heapless::Vec::new();
                entries
                    .push(McfgEntry {
                        base_address: ECAM_BASE,
                        segment_group: 0,
                        start_bus: 0,
                        end_bus: 0xff,
                    })
                    .expect("mcfg entry");
                entries
            },
        };
        let mut topology = PciTopology::new();
        ecam::enumerate_into(&mcfg, &mut topology).expect("enumerate");
        assert!(
            topology.devices.iter().any(|d| d.bdf == bdf),
            "seeded endpoint must enumerate"
        );
        topology
    }

    /// PHASE4's posture: a fresh manager carrying the capless boot-held
    /// GuestCandidate domain with `bdf` attached.
    fn held_binding(bdf: Bdf) -> IommuManager {
        let mut manager = IommuManager::new();
        manager
            .domains
            .push(guest_domain(CAPLESS))
            .expect("domain push");
        manager
            .attach_device(DmaDomainId(CAPLESS), bdf)
            .expect("boot attach");
        manager
    }

    /// (DID, state) the live assignment record currently names.
    fn record_state(manager: &IommuManager, bdf: Bdf) -> (DmaDomainId, DmaDomainState) {
        let record = manager
            .assignments
            .iter()
            .find(|a| a.bdf == bdf)
            .expect("assignment record");
        let state = manager
            .domains
            .iter()
            .find(|d| d.id == record.domain)
            .expect("assigned domain")
            .state;
        (record.domain, state)
    }

    // ── CSpace stamped-DID survey fixtures (the r25_9 convention) ──

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// Register a real `DmaDomainObject` in the space's registry — the
    /// object `dma_domain_by_iommu_did` surveys — and stamp its DID.
    fn stamped_domain(space: &mut CapabilitySpace, root: u64, did: u16) -> u64 {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let domain_id = space
            .dma_domain_create(crate::cnode_h(space, root), dest_cptr(4), 2, 5)
            .expect("dma domain");
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .iommu_domain = Some(did);
        domain_id
    }

    // ── claim/broker fixtures (the r33_4b convention, trimmed) ────

    fn pci_bdf((bus, device, function): (u8, u8, u8)) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("pci bdf")
    }

    fn dev((bus, device, function): (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(pci_bdf((bus, device, function)))
    }

    fn endpoint(bus: u8, device: u8, function: u8) -> FirmwareIommuScope {
        FirmwareIommuScope {
            bus,
            device,
            function,
            bus_scope: false,
        }
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16)
            | ((bdf.device() as u64) << 11)
            | ((bdf.function() as u64) << 8)
    }

    fn claim_target(bdf: PciBdf) -> u64 {
        pci_claim_id(bdf) // namespace 0 (PCI-BDF) packed high
    }

    /// Claim-side inventory: every endpoint DMAR-covered so each claim
    /// mints `Authority(DeviceDma)` — the TCG q35 + intel-iommu shape.
    fn joined_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        let scopes = [
            endpoint(NIC_BDF.0, NIC_BDF.1, NIC_BDF.2),
            endpoint(VBLK_BDF.0, VBLK_BDF.1, VBLK_BDF.2),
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

    /// Broker manifest: the devices PHASE2_BROKER sees — registered but
    /// never provisioned (the claim model: nothing provisions them).
    fn broker_manifest() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for id in [dev(NIC_BDF), dev(VBLK_BDF), dev(UNCLAIMED_BDF)] {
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

    fn claim_space() -> (Box<CapabilitySpace>, u64, Capability) {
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

    /// Drive the real `device_claim` path (caps + ownership publish).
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

    // ── Predicate lattice: capless / stamped / blocked ────────────

    /// THE door composition: the live assignment names a DID no
    /// `DmaDomainObject` stamps (capless = boot-held) → the release
    /// fires → the record re-points blocked → the claim-domain attach
    /// lands the out-of-blocked re-point. The whole progression the
    /// 34.3 TCG leg expects to journal: 2 → blocked → claim DID, the
    /// release strictly before the re-point.
    #[test]
    fn door_release_composes_capless_then_attach() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(3, 0); // 00:03.0 — the ptvblk vblk analog
        seed_endpoint(target);
        let _topology = enumerated(target);

        let (mut space, root) = fresh_space();
        let mut manager = held_binding(target);

        // The claiming domain is a real CSpace object stamped with its
        // own DID — the survey on the LIVE did still resolves none.
        stamped_domain(&mut space, root, CLAIM);

        // The door's capless leg: the live assignment's DID is stamped
        // by no `DmaDomainObject`.
        let live_did = manager.assignment_domain(target).expect("live assignment");
        assert_eq!(live_did, DmaDomainId(CAPLESS));
        assert_eq!(
            space.dma_domain_by_iommu_did(live_did.0),
            None,
            "capless: no DmaDomainObject stamps the boot-held DID"
        );

        // The door calls release with the observed capless DID …
        manager
            .release_held_binding(target, live_did)
            .expect("release");
        let (parked_did, parked_state) = record_state(&manager, target);
        assert_ne!(parked_did, DmaDomainId(CAPLESS));
        assert_eq!(parked_state, DmaDomainState::Blocked);

        // … then `attach_and_program_device`'s `attach_device` leg re-
        // points out of blocked into the claim domain — legal, and the
        // stamped DID the survey resolves is the one the object carries.
        manager
            .domains
            .push(guest_domain(CLAIM))
            .expect("claim domain record");
        manager
            .attach_device(DmaDomainId(CLAIM), target)
            .expect("attach out of blocked");
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CLAIM), DmaDomainState::GuestCandidate)
        );
        assert_eq!(
            space.dma_domain_by_iommu_did(CLAIM).is_some(),
            true,
            "the attach's target DID is the claim domain's stamp"
        );
    }

    /// CSpace-stamped outcome: the live assignment names a DID a
    /// `DmaDomainObject` claims → the door's capless survey resolves it
    /// → release is skipped entirely → the bare re-point attempt
    /// refuses at `assign_device` (not quiesced) leaving the record
    /// byte-identical — the live binding is never released for a domain
    /// that isn't boot-held.
    #[test]
    fn stamped_live_did_skips_release_and_repoint_refuses() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(4, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let (mut space, root) = fresh_space();
        let mut manager = held_binding(target);
        manager
            .domains
            .push(guest_domain(CLAIM))
            .expect("claim domain record");

        // The live DID IS stamped — a claim-bound domain owns the
        // binding, so the door's predicate never reaches the release.
        stamped_domain(&mut space, root, CAPLESS);
        let live_did = manager.assignment_domain(target).expect("live assignment");
        assert!(
            space.dma_domain_by_iommu_did(live_did.0).is_some(),
            "stamped: the DID resolves to a live DmaDomainObject"
        );

        // With the release skipped the re-point itself refuses —
        // attach-out-of-capless is illegal without the release step.
        assert_eq!(
            manager.attach_device(DmaDomainId(CLAIM), target),
            Err(IommuError::UnsafeToEnable),
            "unquiesced cross-domain re-point must refuse"
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate),
            "the stamped binding is byte-identical — no release ran"
        );
    }

    /// Blocked outcome: the live assignment already names the blocked
    /// domain — the survey resolves no stamp (the blocked DID is never
    /// bound to a CSpace object), the release is reached and no-ops
    /// `Ok` (already-detached), and the attach's out-of-blocked
    /// re-point is legal with no release having fired.
    #[test]
    fn blocked_live_did_release_noops_and_attach_legal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(5, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let (mut space, root) = fresh_space();
        let mut manager = IommuManager::new();
        manager.set_blocked_domain(target).expect("park blocked");
        let blocked_did = manager.assignment_domain(target).expect("record");
        manager
            .domains
            .push(guest_domain(CLAIM))
            .expect("claim domain record");
        stamped_domain(&mut space, root, CLAIM);

        // The door's survey resolves no stamp for the blocked DID; the
        // release it reaches is the manager's own no-op arm.
        assert_eq!(space.dma_domain_by_iommu_did(blocked_did.0), None);
        assert_eq!(
            manager.release_held_binding(target, blocked_did),
            Ok(()),
            "already-detached is a no-op — the record never moved"
        );
        assert_eq!(manager.assignment_domain(target), Some(blocked_did));

        manager
            .attach_device(DmaDomainId(CLAIM), target)
            .expect("attach out of blocked");
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CLAIM), DmaDomainState::GuestCandidate)
        );
    }

    /// Release refusal → the post-gate unwind arm runs and the boot
    /// binding stays byte-identical. The manager half: a live binding
    /// (non-empty `mappings` — 34.1's queue leg rides the same gate)
    /// refuses `UnsafeToEnable` and the record is untouched. The door
    /// half (`unwind_issuance`): `clear_dma_attachment` retires the
    /// just-issued token and a re-issue succeeds — the refusal unwinds
    /// issuance cleanly, never wedges a retry.
    #[test]
    fn release_refusal_preserves_binding_and_unwinds_issuance() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(8, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        // Manager half — live binding refuses, record byte-identical.
        let mut manager = held_binding(target);
        manager
            .domains
            .iter_mut()
            .find(|d| d.id == DmaDomainId(CAPLESS))
            .expect("capless domain")
            .mappings
            .push(DmaMapping {
                iova: Iova(0x4000_0000),
                hpa: Hpa(0x0810_0000),
                len: 0x1000,
                perms: DmaPerms {
                    read: true,
                    write: false,
                },
            })
            .expect("mapping slot");
        let live_did = manager.assignment_domain(target).expect("live assignment");
        assert_eq!(
            manager.release_held_binding(target, live_did),
            Err(IommuError::UnsafeToEnable)
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate),
            "release refusal leaves the boot binding byte-identical"
        );

        // Door half — the unwind leg on the real broker: issue under
        // the claim bridge, then `unwind_issuance`'s own call
        // (`clear_dma_attachment` on the domain token) retires it, and
        // the device re-issues — a refused release wedges no retry.
        let (mut space, root, caller_cap) = claim_space();
        let (_t, t_cptr) = add_target_root(&mut space, root, 10);
        let nic = dev(NIC_BDF);
        let vblk = dev(VBLK_BDF);
        let nic_gen = claim_device(&mut space, &caller_cap, nic, t_cptr, 0, 5);
        claim_device(&mut space, &caller_cap, vblk, t_cptr, 16, 6);

        let mut broker = DeviceBroker::new(broker_manifest());
        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((nic, nic_gen));

        broker
            .issue_dma_attachment(vblk, &domain, domain.broker_token())
            .expect("bridge-admitted issuance");
        broker
            .clear_dma_attachment(vblk, domain.broker_token())
            .expect("unwind_issuance clears the token");
        broker
            .issue_dma_attachment(vblk, &domain, domain.broker_token())
            .expect("re-issue succeeds — the refusal unwound cleanly");
    }

    /// DQ-34-4(a): released-then-failed parks in blocked — the
    /// fail-closed terminal. The release lands, the claim attach fails
    /// (a DID no domain record carries refuses DomainNotFound — the
    /// post-release failure class `attach_and_program_device` can
    /// raise), and the device stays denied: the record still names the
    /// blocked domain, never resurrected to the retired binding.
    #[test]
    fn post_release_attach_failure_parks_blocked() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(11, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        manager
            .release_held_binding(target, DmaDomainId(CAPLESS))
            .expect("release");
        let blocked_did = manager.assignment_domain(target).expect("record");

        // The attach leg fails — no such domain.
        assert_eq!(
            manager.attach_device(DmaDomainId(NONEXISTENT), target),
            Err(IommuError::DomainNotFound)
        );
        assert_eq!(
            record_state(&manager, target),
            (blocked_did, DmaDomainState::Blocked),
            "released-then-failed parks blocked — fail-closed, no restore"
        );
    }

    /// The claim-binding authorization gate: `issue_dma_attachment`'s
    /// refusal arms (stale-generation binding, absent binding, absent
    /// claim on the device) return before the door's release block —
    /// so a non-authorized call can never fire a boot release. Each
    /// arm asserts the manager record untouched: the release was never
    /// modeled because issuance `?`'d out upstream.
    #[test]
    fn claim_gate_refusal_never_reaches_release() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(3, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);
        let manager = held_binding(target);

        let (mut space, root, caller_cap) = claim_space();
        let (_t, t_cptr) = add_target_root(&mut space, root, 10);
        let nic = dev(NIC_BDF);
        let vblk = dev(VBLK_BDF);
        let unclaimed = dev(UNCLAIMED_BDF);
        let nic_gen = claim_device(&mut space, &caller_cap, nic, t_cptr, 0, 5);
        claim_device(&mut space, &caller_cap, vblk, t_cptr, 16, 6);
        assert_eq!(
            ownership::owner_of(&nic).map(|(_, o)| o),
            ownership::owner_of(&vblk).map(|(_, o)| o),
            "same owner root — the vmm claims both"
        );

        let mut broker = DeviceBroker::new(broker_manifest());
        assert_eq!(
            broker.lifecycle_of(vblk),
            Some(DeviceLifecycle::Unprovisioned)
        );

        // Arm (a): a stale-generation claim binding refuses.
        let mut stale = DmaDomainObject::new(1).unwrap();
        stale.claim_binding = Some((nic, nic_gen + 1));
        assert_eq!(
            broker.issue_dma_attachment(vblk, &stale, stale.broker_token()),
            Err(BrokerError::InvalidStateTransition)
        );
        assert_eq!(
            manager.assignment_domain(target),
            Some(DmaDomainId(CAPLESS)),
            "refused issuance: the release never ran — binding intact"
        );

        // Arm (b): no claim binding on the presenting domain refuses.
        let bare = DmaDomainObject::new(1).unwrap();
        assert_eq!(bare.claim_binding, None);
        assert_eq!(
            broker.issue_dma_attachment(vblk, &bare, bare.broker_token()),
            Err(BrokerError::InvalidStateTransition)
        );
        assert_eq!(
            manager.assignment_domain(target),
            Some(DmaDomainId(CAPLESS))
        );

        // Arm (c): the device carries no claim at all — a binding to a
        // live claim cannot resurrect an unclaimed device.
        let mut bound = DmaDomainObject::new(1).unwrap();
        bound.claim_binding = Some((nic, nic_gen));
        assert_eq!(
            broker.issue_dma_attachment(unclaimed, &bound, bound.broker_token()),
            Err(BrokerError::InvalidStateTransition)
        );
        assert_eq!(
            manager.assignment_domain(target),
            Some(DmaDomainId(CAPLESS))
        );
    }

    /// The armed-queue liveness leg composes at the door exactly as at
    /// the manager: a handoff entry naming the device with
    /// `queue_armed` set refuses the release (`UnsafeToEnable`), the
    /// record stays on the capless DID — and the post-refusal unwind
    /// (IRTE drop + issuance clear) is the arm the door runs verbatim.
    #[test]
    fn armed_queue_binding_refuses_at_door_gate() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(9, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        let mut dev_fixture = create_mock_device();
        dev_fixture.bdf = target;
        let handle = register_device(
            dev_fixture,
            create_mock_authority(),
            create_broker_mmio_grant(),
            target,
        )
        .expect("register virtio device");
        mark_queue_armed(handle, 0x0).expect("arm queue");

        let live_did = manager.assignment_domain(target).expect("live assignment");
        assert_eq!(
            manager.release_held_binding(target, live_did),
            Err(IommuError::UnsafeToEnable),
            "a live consumer's armed queue refuses the release"
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate)
        );
    }

    // ── Door-source composition pins ──────────────────────────────

    /// Slice of `dma_domain_attach_device`'s `not(test)` production arm
    /// (from its cfg opener to the `#[cfg(all(not(test), not(all(..)`
    /// fallback arm that follows it) — every position assertion in the
    /// structural pins is scoped to this arm.
    fn production_arm() -> String {
        let src = read_anchor(SPACE_RS);
        let start = src
            .find("pub(crate) fn dma_domain_attach_device(")
            .expect("attach door");
        let tail = &src[start..];
        let cfg_test = tail.find("#[cfg(test)]").expect("test arm");
        tail[..cfg_test].to_string()
    }

    /// DQ-34-1(a) placement + the refusal-clean ordering invariant:
    /// inside the production arm the retirement block sits after issuance
    /// and DID resolution and immediately before
    /// `attach_and_program_device` — so every upstream refusal
    /// (`with_entry` for the e1000/handle-less arm, the §5.1 IRTE gate
    /// that produces the `rc=…f9` refusal, issuance, domain open)
    /// returns before the retirement can fire: zero `P34-RELEASE`/
    /// `P35-DRAIN` on any pre-retirement refusal, the boot binding
    /// byte-identical. Phase 35.2 generalized the seat's call from
    /// `release_held_binding` to `drain_held_binding` (the idle arm
    /// delegates to release — one lattice) — the seat itself is
    /// unchanged.
    #[test]
    fn release_sits_after_authorization_and_before_repoint() {
        let arm = production_arm();
        let flat: String = arm.chars().filter(|c| !c.is_whitespace()).collect();

        let with_entry = flat.find("handoff::with_entry").expect("entry resolve");
        let irte_gate = flat
            .find("iommu::attach_gate_program_irte")
            .expect("§5.1 gate");
        let issuance = flat.find("issue_dma_attachment").expect("issuance");
        let open_did = flat
            .find("iommu::open_authorized_domain")
            .expect("domain open");
        let release_probe = flat
            .find("iommu::assignment_domain(bdf)")
            .expect("release probe");
        let capless = flat
            .find("dma_domain_by_iommu_did(live_did.0).is_none()")
            .expect("capless survey");
        let release = flat
            .find("iommu::drain_held_binding(bdf,live_did,self)")
            .expect("drain call (the 35.2 retirement seat)");
        let attach = flat
            .find("iommu::attach_and_program_device(iommu_did,bdf)")
            .expect("attach re-point");
        let stamp = flat.find("bind_iommu_did").expect("DID stamp");

        assert!(
            with_entry < irte_gate
                && irte_gate < issuance
                && issuance < open_did
                && open_did < release_probe
                && release_probe < capless
                && capless < release
                && release < attach
                && attach < stamp,
            "door order: entry → IRTE gate → issuance → DID open → \
             capless probe → drain (release seat) → attach → stamp"
        );
    }

    /// The drain-refusal arm is the existing post-gate unwind
    /// verbatim: `unprogram_irte_for_attach` (the gate's IRTE — no
    /// detach leg can reach it, the assignment never moved) then
    /// `unwind_issuance` then `Err` — and NO `detach_and_deprogram`
    /// between the drain and the attach (the assignment is still the
    /// boot-held one; a detach keyed to `iommu_did` would corrupt a
    /// record the drain left untouched). 35.2 carries the release
    /// refusal's shape word-for-word.
    #[test]
    fn release_refusal_runs_post_gate_unwind_verbatim() {
        let arm = production_arm();
        let flat: String = arm.chars().filter(|c| !c.is_whitespace()).collect();

        let release = flat
            .find("iommu::drain_held_binding(bdf,live_did,self)")
            .expect("drain call (the 35.2 retirement seat)");
        let attach = flat
            .find("iommu::attach_and_program_device(iommu_did,bdf)")
            .expect("attach re-point");
        let refusal_arm = &flat[release..attach];

        let unprogram = refusal_arm
            .find("iommu::unprogram_irte_for_attach(irte_lease);")
            .expect("IRTE drop");
        let unwind = refusal_arm.find("unwind_issuance(device_id,domain_token);").expect("issuance unwind");
        let ret = refusal_arm
            .find("returnErr(map_iommu_error(err))")
            .expect("typed refusal return");
        assert!(
            unprogram < unwind && unwind < ret,
            "refusal arm order: IRTE drop → issuance unwind → Err"
        );
        assert!(
            !refusal_arm.contains("detach_and_deprogram"),
            "drain refusal never detaches — the live assignment did not move"
        );
    }

    /// The e1000/handle-less arm is untouched: the door's retirement
    /// call exists exactly once, in the production arm only — the
    /// `#[cfg(test)]` arm carries none, and `with_entry`'s
    /// inactive-entry refusal stays upstream of every release-related
    /// call, so a handle-less entry (the tagged-inert e1000 stub)
    /// refuses before the retirement can ever be attempted. Since 35.2
    /// the seat calls `drain_held_binding` — `release_held_binding` no
    /// longer appears in space.rs (it is the drain's idle delegate).
    #[test]
    fn release_exists_only_in_the_production_arm() {
        let src = read_anchor(SPACE_RS);
        assert_eq!(
            src.matches("iommu::drain_held_binding").count(),
            1,
            "space.rs carries exactly one drain call site"
        );
        assert_eq!(
            src.matches("iommu::release_held_binding").count(),
            0,
            "the door retired the bare release call in 35.2"
        );

        // The test arm (from `#[cfg(test)]` through the end of
        // `dma_domain_attach_device`) contains no release and no
        // capless probe — unchanged.
        let fn_start = src
            .find("pub(crate) fn dma_domain_attach_device(")
            .expect("attach door");
        let fn_tail = &src[fn_start..];
        let cfg_test_at = fn_tail.find("#[cfg(test)]").expect("test arm");
        let test_arm = &fn_tail[cfg_test_at..];
        let fn_end = test_arm
            .find("\n    /// R0.6 §6.6: `SYS_DMA_DETACH_DEVICE(")
            .expect("detach door follows");
        let test_arm = &test_arm[..fn_end];
        assert!(
            !test_arm.contains("release_held_binding")
                && !test_arm.contains("assignment_domain")
                && !test_arm.contains("dma_domain_by_iommu_did"),
            "the cfg(test) arm stays untouched — no release composition"
        );

        // e1000 ordering: the handoff entry resolve precedes every
        // retirement-related symbol in the production arm.
        let arm = production_arm();
        let flat: String = arm.chars().filter(|c| !c.is_whitespace()).collect();
        let with_entry = flat.find("handoff::with_entry").expect("entry resolve");
        assert!(
            with_entry < flat.find("iommu::assignment_domain(bdf)").unwrap()
                && with_entry < flat.find("iommu::drain_held_binding").unwrap(),
            "with_entry refuses inactive/handle-less entries before any drain leg"
        );
    }

    /// P34-R3 door-side honesty: the release itself touches no handoff
    /// stamp — `set_iommu_domain_for_bdf` lives inside
    /// `attach_and_program_device` (re-stamps on success), and the
    /// production arm contains no manual stamping (the stale-but-inert
    /// window between release and re-attach is the ratified shape; the
    /// P34.6/m-34-1 released-then-failed park arm CLEARS the stamp —
    /// `clear_iommu_domain_for_bdf` under `released_held` — which the
    /// r34_6 pins own).
    #[test]
    fn handoff_stamp_follows_attach_not_release() {
        let iommu_src = read_anchor(IOMMU_MOD);
        let flat: String = iommu_src.chars().filter(|c| !c.is_whitespace()).collect();
        let attach_fn = flat
            .find("pubfnattach_and_program_device(")
            .expect("attach entry");
        let attach_tail = &flat[attach_fn..];
        assert!(
            attach_tail.contains("handoff::set_iommu_domain_for_bdf(bdf,domain)"),
            "the attach leg re-stamps the handoff entry on success"
        );

        let arm = production_arm();
        let flat_arm: String = arm.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            !flat_arm.contains("set_iommu_domain_for_bdf("),
            "the door never calls the handoff stamp itself — attach re-stamps it"
        );
    }
}
