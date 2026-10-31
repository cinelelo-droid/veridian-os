//! Phase 39.6 (p39/6-faultcampaign): the lifecycle fault-injection
//! campaign's host half — the Phase-35 matrix under adversarial
//! timing, driven over the domain-side machinery where the host build
//! can honestly reach it, with the injected-failure shapes that need
//! the TCG/MMIO path pinned on source verbatim (the campaign's own
//! rule: a cell that can't run honestly is K-parked, never
//! fabricated).
//!
//! Cells run live on the host suite:
//!   (a) the quiesce refusal lattice — `dma_domain_quiesce` under
//!       injected `Quarantined` / `Quiescing` / `Faulted` postures
//!       lands the typed `DmaDomain not quiesceable` refusal verbatim
//!       (37.2's TCG verdict `rc=0xfffffffffffffff8` re-proven at the
//!       door itself, extended to the full non-quiesceable set), and
//!       the wedge posture is non-retryable: a fail-closed quiesce
//!       leaves `Quarantined`+unconfirmed and the SECOND quiesce takes
//!       the same typed refusal, never a silent quiesce;
//!   (b) the map-side twin — `dma_domain_map` on a `Quarantined`
//!       domain lands `DmaDomain not in an active lifecycle` verbatim
//!       (the TCG `pt fault2 map refused` cell's host twin);
//!   (c) the gen-2 re-claim lattice under a recorded fault — a claim
//!       whose bound-authority-minted domain has quarantined with a
//!       delivered record still refuses re-claim `DEVICE_CLAIMED`;
//!       `Indeterminate` (the drain-in-flight shape) refuses
//!       `DEVICE_INDETERMINATE`; `complete_indeterminate_revoke`
//!       re-opens the claim generation-exactly; `Failed` is
//!       `DEVICE_FAILED` — the lattice verdicts are fault-decoupled;
//!   (d) teardown-under-fault orderings — the enqueue-then-fault
//!       interleavings: an eligible (Quiesced) enqueued domain that
//!       faults mid-teardown quarantines confirmed and still drains
//!       to free; an Active enqueued domain faulted mid-flight wedges
//!       `Quarantined`+unconfirmed — the drain Retains it and the
//!       fault record stays served while the wedge stands;
//!   (e) the manager-side drain/release refusal lattice — a live
//!       armed binding's release refuses `UnsafeToEnable` with the
//!       binding byte-identical (refusal is pre-sever, never a
//!       half-sever); a completed drain's retry is the blocked no-op
//!       arm regardless of the caller's stale DID (the re-claim racing
//!       a finished drain); a multi-queue arm's disarm cuts every
//!       queue's stamp; a disarm on a never-armed entry is a clean
//!       no-op.
//!
//! Pinned on source (the injected-failure shapes the host arm can't
//! reach — TCG/MMIO legs): the `[P35-DRAIN-FAIL]` leg=revoke/probe/
//! detach journal shapes inside `drain_held_binding` and the
//! probe-fail `tail`→`HardwareTimeout` ordering; the
//! `[P34-RELEASE-FAIL]` mid-sequence refusal and its idempotent-tail
//! contract comment; and the attach door's lifecycle posture —
//! `dma_domain_attach_device`'s production arm now carries the map
//! door's `Created|Active` gate verbatim ahead of the
//! `lifecycle = Active` commit (the 39.6-corr disposition — the
//! re-aimed pins below record the landed shape; `r39_6c` carries the
//! corrective's own pins).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        enqueue_pending_reclaim, CapabilitySpace, EnqueueOutcome, PinReason,
        RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::dma_domain::{
        DmaDomainError, DmaDomainLifecycle, DMA_PERM_READ, DMA_PERM_WRITE,
    };
    use crate::iommu::{
        DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, Hpa,
        IommuBackendKind, IommuError, IommuManager, IommuUnit, Iova,
    };
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::platform::device_tree::{
        AuthorityGrantClass, AuthorityRecord, DECLARED_DEVICE_NAMESPACE, DeviceId,
        DeviceScope, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::platform::device_tree::IommuIrState;
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::{
        armed_notify_for_bdf, disarm_queue_for_bdf, mark_queue_armed,
        mark_queue_armed_indexed, register_device, reset_devices, with_entry,
        VIRTIO_DEVICES,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";

    /// The fault record in the milestone's own shape (37.3's args —
    /// the TCG `reason=262 iova=0x8400000 id=25` record verbatim).
    const REASON_A: u64 = 0x0106;
    const IOVA_A: u64 = 0x8400_0000;
    const ATT_A: u64 = 25;

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── fixtures ────────────────────────────────────────────────────

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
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

    /// The VmHosting grant the domain mint resolves — installed once
    /// per space at destination slot 4 (the mint references it, it is
    /// never consumed).
    fn install_dma_authority(space: &mut CapabilitySpace, root: u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
    }

    fn create_dma_domain(space: &mut CapabilitySpace, root: u64, dma_slot: usize) -> u64 {
        space
            .dma_domain_create(crate::cnode_h(space, root), dest_cptr(4), 2, dma_slot)
            .expect("dma domain")
    }

    fn lifecycle_of(space: &CapabilitySpace, domain_id: u64) -> DmaDomainLifecycle {
        space.dma_domain_object(domain_id).unwrap().lifecycle
    }

    fn confirmed_of(space: &CapabilitySpace, domain_id: u64) -> bool {
        space
            .dma_domain_object(domain_id)
            .unwrap()
            .containment_confirmed
    }

    /// The claim fixture (r24_3's shape — authored tree, SystemManager
    /// caller root, Minimal destination root): the claim door's real
    /// path on the host build.
    const DEV1_MMIO_PHYS: u64 = 0xFE81_0000;
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;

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

    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: DEV0_IRQ },
            )
            .try_with_mmio_window(DEV0_MMIO_PHYS, 0x1000)
            .expect("mmio window")
            .try_with_irq_source(InterruptSource::LegacyIsaLine { line: DEV0_IRQ })
            .expect("irq source"),
        )
        .expect("dev0 registers");
        // Device id 1 carries the DMA scope — the claim's window
        // delivers IoMem + Authority(DeviceDma) + handle, and the
        // delivered Authority cap carries the claim binding the domain
        // mint consults (the TCG `claim → domain` shape on host).
        let dev1_id = DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 1);
        tree.register_device(
            PlatformDevice::new(
                dev1_id,
                DeviceType::Generic(0x11),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(DEV1_MMIO_PHYS, 0x1000)
            .expect("mmio window")
            .with_dma_scope(DeviceScope::exact(dev1_id)),
        )
        .expect("dev1 registers");
        tree.register_device(
            PlatformDevice::new(
                DeviceId::pci(PciBdf::new(0, 0x40, 0x12, 3).expect("bdf")),
                DeviceType::Generic(0x12),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(0xFE82_0000, 0x1000)
            .expect("mmio window"),
        )
        .expect("pci device registers");
        tree.register_authority_record(AuthorityRecord::new(
            0,
            AuthorityGrantClass::VmHosting,
        ))
        .expect("authority record registers");
        Box::leak(Box::new(tree))
    }

    /// Resets the claim tables + inventory when the test ends (the
    /// r24_3 convention — claim-installed state is residue no other
    /// test may observe).
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    /// The claim fixture's caller space: SystemManager root + the
    /// destination CNode at cptr 2 (the claim's window and the
    /// domain-mint destination share it).
    fn fresh_claim_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(authored_tree());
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
        // The destination CNode the claim's window lands in — cptr 2
        // in the caller root (the r37_3 convention).
        let destination = space.test_create_cnode(5).expect("destination CNode");
        let dest_handle = space
            .test_handle_for(CapType::CNode, destination)
            .expect("destination handle");
        space
            .register_root_profile(dest_handle, RootCspaceProfile::Minimal)
            .expect("destination profile registers");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::ALL, destination),
            )
            .expect("destination CNode capability");
        (space, root, caller_cap)
    }

    fn dev1() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 1)
    }

    // ── (a) the quiesce refusal lattice under injected states ───────

    /// Every non-quiesceable lifecycle lands the typed refusal
    /// verbatim — the host twin of the TCG `quiesce refused
    /// rc=0xfffffffffffffff8` verdict, run at the door itself on each
    /// injected posture (`Quarantined` — the 37.2 verdict re-proven;
    /// `Quiescing` — the R-16-3 in-flight shape; `Faulted` — the
    /// transient arm), against the admitting pair (`Created` quiesces;
    /// `Quiesced` is the confirmed no-op).
    #[test]
    fn quiesce_refusal_lattice_under_injected_states() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _dest) = fresh_space();
        install_dma_authority(&mut space, root);

        for (i, state) in [
            DmaDomainLifecycle::Quarantined,
            DmaDomainLifecycle::Quiescing,
            DmaDomainLifecycle::Faulted,
        ]
        .iter()
        .enumerate()
        {
            let slot = 5 + i;
            let domain_id = create_dma_domain(&mut space, root, slot);
            space
                .dma_domain_object_mut(domain_id)
                .unwrap()
                .lifecycle = *state;
            let err = space
                .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(slot as u64))
                .expect_err("a non-quiesceable lifecycle refuses typed");
            assert_eq!(
                err,
                DmaDomainError::InvalidState("DmaDomain not quiesceable"),
                "{state:?} refuses verbatim"
            );
            assert_eq!(
                lifecycle_of(&space, domain_id),
                *state,
                "the refusal is read-only — the lifecycle never moved"
            );
        }

        // The admitting postures stay verbatim.
        let created = create_dma_domain(&mut space, root, 8);
        space
            .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(8))
            .expect("Created quiesces");
        assert_eq!(
            lifecycle_of(&space, created),
            DmaDomainLifecycle::Quiesced
        );
        space
            .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(8))
            .expect("Quiesced is the confirmed no-op");
        assert!(confirmed_of(&space, created));
    }

    /// The delivered-fault posture plus the wedge's non-retryability:
    /// a domain quarantined by `process_fault` refuses quiesce typed;
    /// a fail-closed quiesce (attached device, no iommu-program) lands
    /// `Quarantined`+unconfirmed — and the SECOND quiesce refuses the
    /// same typed verdict: a wedge never becomes a silent quiesce.
    #[test]
    fn quiesce_refusals_on_faulted_and_wedged_postures() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _dest) = fresh_space();
        install_dma_authority(&mut space, root);

        // Delivered fault → Quarantined: the door refuses verbatim.
        let faulted = create_dma_domain(&mut space, root, 5);
        space.dma_domain_process_fault(faulted, REASON_A, IOVA_A, ATT_A);
        assert_eq!(
            lifecycle_of(&space, faulted),
            DmaDomainLifecycle::Quarantined
        );
        let err = space
            .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(5))
            .expect_err("the quarantined domain refuses quiesce");
        assert_eq!(
            err,
            DmaDomainError::InvalidState("DmaDomain not quiesceable")
        );

        // The wedge: an attached device fail-closes quiesce to
        // Quarantined+unconfirmed (the host arm's UnsupportedBackend
        // arm) — and every retry refuses the same typed refusal.
        let wedged = create_dma_domain(&mut space, root, 6);
        let domain_token = space
            .dma_domain_object(wedged)
            .unwrap()
            .broker_token();
        space
            .dma_domain_object_mut(wedged)
            .unwrap()
            .attached_devices
            .push(
                crate::platform::broker::authority::DeviceAttachmentToken::new(
                    crate::platform::broker::authority::DeviceAttachmentId::new(
                        0x1234,
                    )
                    .unwrap(),
                    crate::platform::broker::authority::DeviceAttachmentGeneration::new(
                        domain_token.generation().get(),
                    )
                    .unwrap(),
                    crate::platform::broker::authority::DeviceAttachmentGeneration::initial(),
                    domain_token,
                    crate::platform::broker::authority::DeviceIdentity::new(0, 1)
                        .unwrap(),
                ),
            )
            .unwrap();
        let err = space
            .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(6))
            .expect_err("attached-device quiesce fail-closes");
        assert!(
            matches!(err, DmaDomainError::UnsupportedBackend(_)),
            "the host arm's fail-closed shape"
        );
        assert_eq!(
            lifecycle_of(&space, wedged),
            DmaDomainLifecycle::Quarantined
        );
        assert!(!confirmed_of(&space, wedged));
        let err = space
            .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(6))
            .expect_err("the wedge refuses every retry");
        assert_eq!(
            err,
            DmaDomainError::InvalidState("DmaDomain not quiesceable"),
            "a wedge never becomes a silent quiesce"
        );
        assert_eq!(
            lifecycle_of(&space, wedged),
            DmaDomainLifecycle::Quarantined
        );
    }

    /// FINDING-39-6-2's record — the corrective shape, re-aimed at
    /// the 39.6-corr disposition: a refused `dma_domain_quiesce` on a
    /// `Quarantined` + `containment_confirmed` domain lands the typed
    /// refusal and leaves ALL state byte-identical — the door-side
    /// claim now seeds `post_containment_confirmed` from the domain's
    /// live flag (the drain-side idiom — `process_fault`'s `|=`
    /// discipline documents the flag as monotonic: "a committed
    /// containment must never clear"), so the refusal's commit is a
    /// no-op. The verdict chain is recorded exactly: the refusal
    /// refuses, the lifecycle stays `Quarantined`, and the monotonic
    /// flag stays set — the confirmed quarantine stays
    /// teardown-eligible verbatim.
    #[test]
    fn refused_quiesce_on_confirmed_quarantine_preserves_the_flag() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _dest) = fresh_space();
        install_dma_authority(&mut space, root);
        let domain_id = create_dma_domain(&mut space, root, 5);

        // The TCG quarantine's committed shape — Quarantined with the
        // containment flag ON (the 37.2 milestone's posture).
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Quarantined;
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .containment_confirmed = true;

        let err = space
            .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(5))
            .expect_err("the quarantined domain refuses quiesce");
        assert_eq!(
            err,
            DmaDomainError::InvalidState("DmaDomain not quiesceable")
        );
        assert_eq!(
            lifecycle_of(&space, domain_id),
            DmaDomainLifecycle::Quarantined
        );
        assert_eq!(
            confirmed_of(&space, domain_id),
            true,
            "39.6-corr: the refused call is state-silent — the monotonic \
             flag survives verbatim"
        );
    }

    // ── (b) the map-side lifecycle gate under quarantine ────────────

    /// `dma_domain_map` on a fault-quarantined domain lands the typed
    /// refusal verbatim — the TCG `pt fault2 map refused` cell's host
    /// twin (the gate's own text, `DmaDomain not in an active
    /// lifecycle`).
    #[test]
    fn map_refuses_on_quarantined_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, dest) = fresh_space();
        install_dma_authority(&mut space, root);
        let domain_id = create_dma_domain(&mut space, root, 5);
        let dma_cptr = dest_cptr(5);
        let _frame_id = space.test_create_frame(dest, 6).expect("frame");
        let frame_cptr = dest_cptr(6);

        // Admitted while live — the gate passes Created/Active.
        space
            .dma_domain_map(
                crate::cnode_h(&space, root),
                dma_cptr,
                frame_cptr,
                0x8000_0000,
                0x1000,
                DMA_PERM_READ,
            )
            .expect("live map");

        // Quarantine, then the same call refuses the lifecycle verdict.
        space.dma_domain_process_fault(domain_id, REASON_A, IOVA_A, ATT_A);
        assert_eq!(
            lifecycle_of(&space, domain_id),
            DmaDomainLifecycle::Quarantined
        );
        let err = space
            .dma_domain_map(
                crate::cnode_h(&space, root),
                dma_cptr,
                frame_cptr,
                0x8000_1000,
                0x1000,
                DMA_PERM_READ | DMA_PERM_WRITE,
            )
            .expect_err("map on the quarantined domain refuses");
        assert_eq!(
            err,
            DmaDomainError::InvalidState("DmaDomain not in an active lifecycle")
        );
        assert_eq!(
            space
                .dma_domain_object(domain_id)
                .unwrap()
                .mappings
                .len(),
            1,
            "the refused map never appended a mapping"
        );
    }

    // ── (c) the gen-2 re-claim lattice under a recorded fault ───────

    /// The re-claim-race cells: a claim whose bound-authority domain
    /// carries a delivered fault keeps refusing re-claim by the
    /// lattice, generation-exactly — `Live` + recorded fault →
    /// `DEVICE_CLAIMED` (the fault never releases the record);
    /// `Indeterminate` (the drain-in-flight tombstone) →
    /// `DEVICE_INDETERMINATE`; `complete_indeterminate_revoke` re-opens
    /// the claim at a fresh generation; `Failed` → `DEVICE_FAILED`.
    /// The claim lattice and the domain fault log are decoupled by
    /// construction — each verdict is recorded verbatim.
    #[test]
    fn reclaim_verdicts_under_recorded_fault() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_claim_space();

        // Claim dev1 — the DMA-scoped platform device — into the
        // destination cnode at window base 8 (IoMem@8 + Authority@9 +
        // handle@10), anchor at caller slot 5.
        let gen1 = space
            .device_claim(&caller_cap, packed(1, 1), 2, 8, 0, 5)
            .expect("first claim");

        // Mint the claim-bound domain under the delivered Authority
        // cap (destination slot 9) — `claim_binding` resolves the
        // claim's own binding, the TCG `claim → domain` shape.
        let domain_id = space
            .dma_domain_create(crate::cnode_h(&space, root), dest_cptr(9), 2, 12)
            .expect("claim-bound dma domain");
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().claim_binding,
            Some((dev1(), gen1)),
            "the domain names the claim it was minted under"
        );

        // The recorded-fault posture: the domain quarantines with its
        // record; the claim lattice is untouched by construction.
        space.dma_domain_process_fault(domain_id, REASON_A, IOVA_A, ATT_A);
        assert_eq!(
            lifecycle_of(&space, domain_id),
            DmaDomainLifecycle::Quarantined
        );
        assert_eq!(
            space
                .dma_domain_object(domain_id)
                .unwrap()
                .fault_log
                .len(),
            1,
            "the delivered record sits in the domain's log"
        );
        assert_eq!(
            ownership::claim_state(&dev1()),
            Some(ClaimRecordState::Live),
            "the recorded fault never disturbs the claim record"
        );

        // Re-claim while the fault is recorded on the bound domain:
        // the lattice verdict is the typed refusal — a Live record
        // owns the device generation-exactly, fault or no fault.
        let err = space
            .device_claim(&caller_cap, packed(1, 1), 2, 0, 0, 6)
            .expect_err("re-claim under a live claim refuses");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_CLAIMED
        );

        // The drain-in-flight tombstone: Indeterminate refuses
        // re-claim with its own typed verdict — the re-claim racing a
        // mid-flight drain can never take the device.
        assert!(ownership::mark_claim_indeterminate(&dev1(), gen1));
        let err = space
            .device_claim(&caller_cap, packed(1, 1), 2, 0, 0, 6)
            .expect_err("indeterminate blocks re-claim");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_INDETERMINATE
        );

        // Completing the indeterminate revoke re-opens the claim —
        // generation-exactly (the lattice's verdict, never a reuse).
        assert!(ownership::complete_indeterminate_revoke(&dev1(), gen1));
        let gen2 = space
            .device_claim(&caller_cap, packed(1, 1), 2, 0, 0, 6)
            .expect("re-claim after the completed revoke");
        assert_eq!(gen2, gen1 + 1, "fresh generation — never aliases");

        // The terminal tombstone refuses permanently.
        assert!(ownership::mark_claim_failed(&dev1(), gen2));
        let err = space
            .device_claim(&caller_cap, packed(1, 1), 2, 0, 0, 7)
            .expect_err("failed is terminal");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_FAILED
        );
    }

    // ── (d) teardown orderings under a delivered fault ──────────────

    /// The enqueue-then-fault interleavings: an ALREADY-QUEUED domain
    /// (eligibility sampled at enqueue) that faults before the drain
    /// lands keeps the teardown verdict the lifecycle commits —
    /// `Quiesced` → fault → `Quarantined`+confirmed → the drain still
    /// frees it (the confirmed flag was committed by the quiesce, the
    /// fault only arms the record); `Active` → fault →
    /// `Quarantined`+unconfirmed → the drain Retains — the entry
    /// re-queues, the object lives, and the delivered record stays
    /// served while the wedge stands.
    #[test]
    fn teardown_orderings_under_delivered_fault() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root, _dest) = fresh_space();

        // (i) eligible-then-faulted: enqueued at Quiesced, the
        // delivered fault quarantines it confirmed — the drain frees
        // it; the record dies with the domain.
        let eligible = space.test_alloc_dma_domain().expect("alloc domain");
        space
            .dma_domain_object_mut(eligible.id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Quiesced;
        space
            .dma_domain_object_mut(eligible.id)
            .unwrap()
            .containment_confirmed = true;
        assert_eq!(
            enqueue_pending_reclaim(eligible, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        space.dma_domain_process_fault(eligible.id, REASON_A, IOVA_A, ATT_A);
        assert_eq!(
            lifecycle_of(&space, eligible.id),
            DmaDomainLifecycle::Quarantined
        );
        assert!(confirmed_of(&space, eligible.id));
        assert_eq!(
            space.drain_pending_reclaim_for(),
            1,
            "the confirmed quarantine still tears down — delivered mid-queue"
        );
        assert!(
            space.dma_domain_object(eligible.id).is_none(),
            "the domain (and its record) is freed"
        );

        // (ii) live-then-faulted: enqueued at Active, the delivered
        // fault quarantines it unconfirmed — the drain retains it and
        // the record stays servable through the wedge.
        let wedged = space.test_alloc_dma_domain().expect("alloc domain");
        space
            .dma_domain_object_mut(wedged.id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Active;
        assert_eq!(
            enqueue_pending_reclaim(wedged, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        space.dma_domain_process_fault(wedged.id, REASON_A, IOVA_A, ATT_A);
        assert_eq!(
            lifecycle_of(&space, wedged.id),
            DmaDomainLifecycle::Quarantined
        );
        assert!(!confirmed_of(&space, wedged.id));
        assert_eq!(
            space.drain_pending_reclaim_for(),
            0,
            "the unconfirmed quarantine wedges the teardown — Retain"
        );
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            1,
            "the retained entry re-queued — never dropped, never wedged"
        );
        assert!(space.dma_domain_object(wedged.id).is_some());
        assert_eq!(
            space
                .dma_domain_object(wedged.id)
                .unwrap()
                .fault_log
                .len(),
            1,
            "the delivered record stays served while the wedge stands"
        );
    }

    // ── (e) the manager-side drain/release refusal lattice ──────────

    fn bdf(device: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus: 0,
            device,
            function: 0,
        }
    }

    /// PHASE4's provisioned posture (the r35_1 fixture): an Intel-VTd
    /// covering unit with a programmed root + IR enabled, over a held
    /// binding whose non-empty `mappings` arm the liveness gate's live
    /// arm.
    const CAPLESS: u16 = 2;

    fn provisioned_held_binding(target: Bdf) -> IommuManager {
        let mut manager = IommuManager::new();
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, true);
        let sid =
            crate::iommu::intel_encoding::vtd_source_id(target.bus, target.device, target.function);
        unit.ir = IommuIrState::enabled(&[sid]).expect("ir enabled");
        unit.tables.intel_root = Some(PhysAddr::new(0x4000_0000));
        manager.units.push(unit).expect("unit slot");
        manager
            .domains
            .push(DmaDomain::new(
                DmaDomainId(CAPLESS),
                DmaDomainState::GuestCandidate,
                None,
            ))
            .expect("domain slot");
        manager
            .attach_device(DmaDomainId(CAPLESS), target)
            .expect("boot attach");
        manager
            .domains
            .iter_mut()
            .find(|d| d.id == DmaDomainId(CAPLESS))
            .expect("capless domain")
            .mappings
            .push(DmaMapping {
                iova: Iova(0x8000_0000),
                hpa: Hpa(0x10_0000),
                len: 0x1000,
                perms: DmaPerms {
                    read: true,
                    write: false,
                },
            })
            .expect("mapping");
        manager
    }

    /// An ACTIVE, armed handoff entry naming `bdf` (r35_1's fixture —
    /// `queue_armed` + `queue_notify_offset` via the real writer, the
    /// `iommu_domain` stamp seeded).
    fn armed_entry(bdf: Bdf, domain: DmaDomainId) -> u64 {
        let mut fixture = create_mock_device();
        fixture.bdf = bdf;
        let handle = register_device(
            fixture,
            create_mock_authority(),
            create_broker_mmio_grant(),
            bdf,
        )
        .expect("register virtio device");
        mark_queue_armed(handle, 0x44).expect("arm queue");
        {
            let mut table = VIRTIO_DEVICES.lock();
            table[handle as usize]
                .as_mut()
                .expect("entry")
                .iommu_domain = Some(domain);
        }
        handle
    }

    /// The mid-flight release refusal: a live binding (mapped + armed)
    /// refuses `release_held_binding` `UnsafeToEnable` — and the
    /// refusal is pre-sever: mappings, the armed stamp, and the
    /// assignment record are byte-identical after it.
    #[test]
    fn release_on_live_binding_refuses_unsafe_leaves_byte_identical() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(6);
        let mut manager = provisioned_held_binding(target);
        let _handle = armed_entry(target, DmaDomainId(CAPLESS));

        let err = manager
            .release_held_binding(target, DmaDomainId(CAPLESS))
            .expect_err("a live armed binding refuses release");
        assert_eq!(err, IommuError::UnsafeToEnable);
        assert_eq!(
            manager
                .domains
                .iter()
                .find(|d| d.id == DmaDomainId(CAPLESS))
                .unwrap()
                .mappings
                .len(),
            1,
            "the refusal left the mappings intact"
        );
        assert_eq!(
            manager.assignment_domain(target),
            Some(DmaDomainId(CAPLESS)),
            "the assignment never moved"
        );
        assert!(
            armed_notify_for_bdf(target).is_some(),
            "the armed stamp survives the refused release"
        );
        reset_devices();
    }

    /// The drain retry lattice: a completed drain re-runs as the
    /// blocked no-op arm — a re-issued drain (the mid-flight caller's
    /// retry) lands `Ok(())` verbatim, even with a stale foreign DID
    /// (the blocked check precedes the foreign-DID refusal — a racing
    /// re-claim's outdated proof can never escalate the retry into a
    /// sever), and a drain on a never-assigned device is the typed
    /// `DomainNotFound` refusal.
    #[test]
    fn drain_retry_is_the_blocked_no_op_never_a_sever() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(7);
        let mut manager = provisioned_held_binding(target);
        let _handle = armed_entry(target, DmaDomainId(CAPLESS));

        manager
            .drain_held_binding(target, DmaDomainId(CAPLESS))
            .expect("the live drain");
        // Retry 1 — the blocked no-op arm, verbatim.
        assert_eq!(
            manager.drain_held_binding(target, DmaDomainId(CAPLESS)),
            Ok(()),
            "a re-issued drain on the blocked posture is the no-op"
        );
        // Retry 2 — a stale foreign DID never escalates a retry.
        assert_eq!(
            manager.drain_held_binding(target, DmaDomainId(77)),
            Ok(()),
            "the blocked check precedes the foreign-DID refusal"
        );
        // The absent record's typed refusal.
        assert_eq!(
            manager.drain_held_binding(bdf(9), DmaDomainId(CAPLESS)),
            Err(IommuError::DomainNotFound),
            "a never-assigned device refuses typed"
        );
        reset_devices();
    }

    /// The disarm leg's scope: a dual-queue arm clears EVERY armed
    /// stamp for the BDF (the drain never leaves a second queue live),
    /// and a disarm on a never-armed entry is a clean no-op — the
    /// mid-flight retry's tolerance shape.
    #[test]
    fn disarm_clears_every_queue_stamp_and_tolerates_unarmed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(8);
        let handle = armed_entry(target, DmaDomainId(CAPLESS));
        mark_queue_armed_indexed(handle, 0x54, 1).expect("second queue arm");
        assert!(armed_notify_for_bdf(target).is_some());
        assert!(
            disarm_queue_for_bdf(target),
            "the disarm reports the cut"
        );
        assert_eq!(
            armed_notify_for_bdf(target),
            None,
            "every queue's armed stamp cleared"
        );
        assert_eq!(
            with_entry(handle, |e| e.active),
            Some(true),
            "disarm is not a revoke — the entry stays active"
        );

        // Never-armed: the disarm returns false, nothing mutates.
        let quiet = {
            let mut fixture = create_mock_device();
            fixture.bdf = bdf(9);
            register_device(
                fixture,
                create_mock_authority(),
                create_broker_mmio_grant(),
                bdf(9),
            )
            .expect("register second device")
        };
        assert!(!disarm_queue_for_bdf(bdf(9)), "unarmed is a no-op");
        assert_eq!(with_entry(quiet, |e| e.queue_armed), Some(false));
        reset_devices();
    }

    // ── (f) the injected-failure shapes, pinned on source ───────────

    /// The `[P35-DRAIN-FAIL]` journal shapes the program arm carries —
    /// `leg=revoke`/`leg=probe`/`leg=detach` in drain order — plus the
    /// probe-fail tail ordering (the shared detach tail runs FIRST —
    /// denied-but-intact — then `Err(HardwareTimeout)`) and the
    /// `[P34-RELEASE-FAIL]` mid-sequence refusal's own shape + its
    /// idempotent-tail contract. The host build's drain arm is
    /// bookkeeping-only, so the injected legs' journal shapes pin
    /// here; the live forms run TCG-side.
    #[test]
    fn drain_and_release_failure_shapes_on_source() {
        let src = read_anchor(IOMMU_MOD);
        let flat_src = flat(&src);

        let drain = pos(
            &flat_src,
            "pub(crate)fndrain_held_binding(&mutself,bdf:Bdf,expected_did:DmaDomainId,",
        );
        let drain_tail = &flat_src[drain..];

        // The failure journal's three legs in drain order — revoke →
        // probe → detach — each carrying its own shape verbatim.
        let revoke_fail = pos(
            drain_tail,
            "\"[P35-DRAIN-FAIL]bdf={}did={}leg=revokeerr={:?}\"",
        );
        let probe_fail = pos(
            drain_tail,
            "\"[P35-DRAIN-FAIL]bdf={}did={}leg=probetail_ok={}\"",
        );
        let detach_fail = pos(
            drain_tail,
            "\"[P35-DRAIN-FAIL]bdf={}did={}leg=detacherr={:?}\"",
        );
        assert!(
            revoke_fail < probe_fail && probe_fail < detach_fail,
            "the failure journal's legs land in drain order"
        );
        // The probe arm's failure contract: the shared tail runs
        // before the typed refusal — `tail?` then `HardwareTimeout`.
        let tail_first = pos(&drain_tail[probe_fail..], "tail?;");
        let timeout = pos(&drain_tail[probe_fail..], "returnErr(IommuError::HardwareTimeout);");
        assert!(
            tail_first < timeout,
            "probe-fail still lands the detach tail — denied-but-intact"
        );

        // The release arm's own failure shape — `[P34-RELEASE-FAIL]`
        // mid-sequence — and its idempotent-tail contract comment, so
        // a retry re-runs the tail instead of wedging.
        let release = pos(
            &flat_src,
            "release_held_binding(&mutself,bdf:Bdf,expected_did:DmaDomainId,",
        );
        let release_tail = &flat_src[release..release + 3000.min(flat_src.len() - release)];
        pos(
            release_tail,
            "\"[P34-RELEASE-FAIL]bdf={}old_did={}err={:?}—mid-sequencerefusal\"",
        );
        pos(release_tail, "thenextattemptre-runstheidempotenttail");
    }

    /// The attach door's lifecycle posture, re-aimed at the
    /// 39.6-corr disposition: the map and quiesce doors carry explicit
    /// lifecycle gates (`DmaDomain not in an active lifecycle` /
    /// `not quiesceable`), and `dma_domain_attach_device`'s production
    /// arm now carries the map door's gate verbatim — a
    /// `domain.lifecycle` read matching `Created|Active`, refusing
    /// `InvalidState("DmaDomain not in an active lifecycle")` before
    /// the `recorded` closure's `lifecycle = Active` commit. The TCG
    /// `pt fault2 attach` cell's `attach=Ok` on a still-Quarantined
    /// domain can never recur; the same arc lands the refusal
    /// verbatim.
    #[test]
    fn attach_door_lifecycle_gate_on_source() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        // The map door's gate — the anchor shape on every
        // lifecycle-sensible mutation.
        let map = pos(
            &flat_src,
            "pub(crate)fndma_domain_map(&mutself,root_cnode:ObjectHandle,",
        );
        pos(
            &flat_src[map..map + 12000.min(flat_src.len() - map)],
            "\"DmaDomainnotinanactivelifecycle\"",
        );

        // The attach door: between `fn dma_domain_attach_device` and
        // the commit's `lifecycle = Active` write, the 39.6-corr gate
        // stands — a domain-lifecycle read, the `Created|Active`
        // lattice, and the map door's refusal text, all strictly
        // inside that span.
        let attach = pos(
            &flat_src,
            "pub(crate)fndma_domain_attach_device(&mutself,root_cnode:ObjectHandle,",
        );
        let attach_commit = pos(
            &flat_src[attach..],
            "domain.lifecycle=crate::dma_domain::DmaDomainLifecycle::Active;",
        ) + attach;
        let span = &flat_src[attach..attach_commit];
        let read_pos = span
            .find("domain.lifecycle")
            .expect("39.6-corr: the attach arm reads domain.lifecycle before the commit");
        let refusal_pos = span
            .find("\"DmaDomainnotinanactivelifecycle\"")
            .expect("39.6-corr: the attach arm refuses with the map door's text verbatim");
        assert!(
            read_pos < refusal_pos,
            "the lifecycle read precedes its refusal in the attach arm"
        );
        assert!(
            span.contains("DmaDomainLifecycle::Created")
                && span.contains("DmaDomainLifecycle::Active"),
            "the gate admits exactly the Created|Active lattice"
        );
    }

    /// The quiesce door's gate table itself, pinned on source — the
    /// pre-lifecycle match's own ordering: `Quiesced` short-circuits
    /// confirmed, `Created`|`Active` enter `Quiescing`, everything else
    /// takes the typed refusal.
    #[test]
    fn quiesce_gate_table_on_source() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);
        let claim = pos(&flat_src, "matchclaim.pre_lifecycle");
        let tail = &flat_src[claim..claim + 2600.min(flat_src.len() - claim)];
        let quiesced_arm = pos(tail, "DmaDomainLifecycle::Quiesced=>{");
        let live_arm = pos(
            tail,
            "DmaDomainLifecycle::Created|crate::dma_domain::DmaDomainLifecycle::Active=>{",
        );
        let refuse_arm = pos(tail, "\"DmaDomainnotquiesceable\"");
        assert!(
            quiesced_arm < live_arm && live_arm < refuse_arm,
            "the gate table's arm order: no-op → Quiescing → refusal"
        );
    }
}
