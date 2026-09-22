//! r39.6-corr — the corrective for FINDING-39-6-1 +
//! FINDING-39-6-2, the two containment-relevant findings the 39.6
//! fault campaign recorded (lane `p39/6-corr`; `r39_6`'s cells that
//! pinned the buggy shape are re-aimed at the landed verdicts).
//!
//! FINDING-39-6-1 — the attach door resurrected a Quarantined domain:
//! `dma_domain_attach_device` never read `domain.lifecycle` and
//! unconditionally wrote `Active` at commit. The corrective installs
//! the map door's lifecycle gate verbatim on the attach door (both
//! the production and `#[cfg(test)]` arms): `Created`/`Active`
//! attachable; `Quiescing`/`Quiesced`/`Faulted`/`Quarantined` refuse
//! typed `InvalidState("DmaDomain not in an active lifecycle")` —
//! `SYS_ERR_DMA_DENIED`. A quarantined domain is containment-terminal
//! for attach: the only honest exits are quiesce→teardown, and
//! re-activation is the reclaim path's verdict, not a bare attach.
//!
//! FINDING-39-6-2 — a refused `dma_domain_quiesce` on
//! `Quarantined`+`containment_confirmed` committed
//! `post_containment_confirmed: false`, stripping the monotonic flag
//! and leaving the domain teardown-ineligible forever. The corrective
//! seeds the door-side claim's `post_containment_confirmed` from the
//! domain's live flag — the drain-side idiom — so a refusal's commit
//! is byte-identical and only the body's transition arms rewrite it.
//!
//! Cells: attach refuses on every non-attachable lifecycle with the
//! refusal verbatim (live, the `Created→Active` lattice unaffected);
//! the refused quiesce leaves `containment_confirmed` byte-true and
//! the posture the preserved flag authorizes still drains to free;
//! pins: the gate's presence on source (a lifecycle read before the
//! `Active` write, in both arms), the refusal code verbatim
//! (`SYS_ERR_DMA_DENIED`), and the monotonic-flag no-clear-on-refusal
//! seed on source.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        enqueue_pending_reclaim, CapabilitySpace, EnqueueOutcome, PinReason,
    };
    use crate::dma_domain::{DmaDomainError, DmaDomainLifecycle};
    use crate::intel_encoding::vtd_source_id;
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::DeviceBroker;
    use crate::platform::device_tree::{
        AuthorityGrantClass, DeviceId, DeviceScope, DeviceTree, DeviceType,
        IommuUnit, IommuUnitId, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::wiring::PHASE2_BROKER;
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";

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

    // The attach fixture (r25_8's shape): a distinct BDF (device 10) so
    // this module's handoff/table state never collides with the other
    // lanes' fixture devices.
    const BDF_DEV: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 10,
        function: 0,
    };
    const PCI_DEV: PciBdf = match PciBdf::new(0, 0, 10, 0) {
        Ok(b) => b,
        Err(_) => panic!("invalid BDF"),
    };
    const DEV_SID: u16 = vtd_source_id(0, 10, 0);

    fn pci_device(id: DeviceId) -> PlatformDevice {
        let DeviceId::Pci(bdf) = id else {
            panic!("pci device id required")
        };
        PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
            InterruptSource::PciMsi { bdf, message: 0 },
        )
        .with_dma_scope(DeviceScope::exact(id))
    }

    /// One inventory: the attach device covered by a unit whose
    /// published IR state the caller controls (`None` = IR-absent
    /// record).
    fn set_ir_device_tree(sids: Option<&[u16]>) {
        let mut tree = DeviceTree::<512>::new();
        let id = DeviceId::Pci(PCI_DEV);
        tree.register_device(pci_device(id)).unwrap();
        let unit = match sids {
            Some(sids) => IommuUnit::new(IommuUnitId::new(1), DeviceScope::exact(id))
                .with_ir_enabled(sids)
                .unwrap(),
            None => IommuUnit::new(IommuUnitId::new(1), DeviceScope::exact(id)),
        };
        tree.register_iommu(unit).unwrap();
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = Some(Box::leak(Box::new(tree)));
    }

    fn reset_fixtures() {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
        *PHASE2_BROKER.lock() = None;
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = None;
    }

    fn install_broker() {
        let manifest = Box::leak(Box::new({
            let mut tree = DeviceTree::<512>::new();
            tree.register_device(pci_device(DeviceId::Pci(PCI_DEV))).unwrap();
            tree
        }));
        *PHASE2_BROKER.lock() = Some(DeviceBroker::new(manifest));
    }

    /// A registered VirtioDevice cap for the fixture device at
    /// destination slot 6 — a VALID device target, so an attach
    /// refusal on top of it is lifecycle-only.
    fn device_cptr(space: &mut CapabilitySpace, dest: u64) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = BDF_DEV;
        let handle = register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            BDF_DEV,
        )
        .expect("register virtio device");
        space
            .test_insert_cap(
                dest,
                6,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .unwrap();
        dest_cptr(6)
    }

    fn attach(
        space: &mut CapabilitySpace,
        root: u64,
        domain_cptr: u64,
        device: u64,
    ) -> Result<(), DmaDomainError> {
        space.dma_domain_attach_device(
            crate::cnode_h(space, root),
            domain_cptr,
            device,
        )
    }

    // ── cells ───────────────────────────────────────────────────────

    /// FINDING-39-6-1's corrective, live: attach refuses typed on
    /// every non-attachable lifecycle — `Quiescing`, `Quiesced`,
    /// `Faulted`, `Quarantined` all land the map door's refusal
    /// verbatim and leave the domain's state byte-identical (the
    /// lifecycle unmoved; on `Quarantined` the committed containment
    /// flag is untouched too — the refused attach is state-silent).
    /// The device target is a VALID VirtioDevice cap, so the refusal
    /// is provably the lifecycle gate's and not a device-side verdict.
    #[test]
    fn attach_refuses_each_non_attachable_lifecycle_verbatim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for lifecycle in [
            DmaDomainLifecycle::Quiescing,
            DmaDomainLifecycle::Quiesced,
            DmaDomainLifecycle::Faulted,
            DmaDomainLifecycle::Quarantined,
        ] {
            reset_fixtures();
            let (mut space, root, dest) = fresh_space();
            install_dma_authority(&mut space, root);
            let domain_id = create_dma_domain(&mut space, root, 5);
            {
                let domain = space.dma_domain_object_mut(domain_id).unwrap();
                domain.lifecycle = lifecycle;
                domain.containment_confirmed =
                    lifecycle == DmaDomainLifecycle::Quarantined;
            }
            let device = device_cptr(&mut space, dest);

            let err = attach(&mut space, root, dest_cptr(5), device)
                .expect_err("a non-attachable lifecycle refuses attach");
            assert_eq!(
                err,
                DmaDomainError::InvalidState("DmaDomain not in an active lifecycle"),
                "{lifecycle:?} refuses with the map door's text verbatim"
            );
            assert_eq!(
                lifecycle_of(&space, domain_id),
                lifecycle,
                "{lifecycle:?}: the refused attach never moved the lifecycle"
            );
            assert_eq!(
                confirmed_of(&space, domain_id),
                lifecycle == DmaDomainLifecycle::Quarantined,
                "{lifecycle:?}: the refused attach is state-silent"
            );
        }
        reset_fixtures();
    }

    /// The gate's admit side: the normal `Created`→attach lattice is
    /// unaffected — a `Created` domain under a programmed IR record
    /// still lands `Ok(())`, an `Active` domain (the re-attach path
    /// the TCG domain2 leg exercises) still lands `Ok(())`, and the
    /// pre-gate refusal alphabet is preserved verbatim: `Created`
    /// under an IR-absent unit still lands `UnsupportedBackend` — the
    /// lifecycle gate admits and the §5.1 IR gate decides, in order.
    #[test]
    fn attach_admits_created_and_active_lattice() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        for lifecycle in [
            DmaDomainLifecycle::Created,
            DmaDomainLifecycle::Active,
        ] {
            reset_fixtures();
            set_ir_device_tree(Some(&[DEV_SID]));
            install_broker();
            let (mut space, root, dest) = fresh_space();
            install_dma_authority(&mut space, root);
            let domain_id = create_dma_domain(&mut space, root, 5);
            space
                .dma_domain_object_mut(domain_id)
                .unwrap()
                .lifecycle = lifecycle;
            let device = device_cptr(&mut space, dest);
            assert_eq!(
                attach(&mut space, root, dest_cptr(5), device),
                Ok(()),
                "{lifecycle:?}: the attachable lattice admits"
            );
        }

        // And the gate is transparent to the IR refusal alphabet: a
        // Created domain under an IR-absent unit still takes the
        // §5.1 verdict, unchanged.
        reset_fixtures();
        set_ir_device_tree(None);
        install_broker();
        let (mut space, root, dest) = fresh_space();
        install_dma_authority(&mut space, root);
        let domain_id = create_dma_domain(&mut space, root, 5);
        let device = device_cptr(&mut space, dest);
        let err = attach(&mut space, root, dest_cptr(5), device)
            .expect_err("IR-absent still refuses the Created domain");
        assert!(
            matches!(err, DmaDomainError::UnsupportedBackend(_)),
            "{err:?}: the §5.1 refusal alphabet survives the gate"
        );
        assert_eq!(lifecycle_of(&space, domain_id), DmaDomainLifecycle::Created);
        reset_fixtures();
    }

    /// The refusal code verbatim: the lifecycle gate's
    /// `InvalidState` maps to `SYS_ERR_DMA_DENIED` — the same return
    /// code the TCG arc prints as `attach refused rc=...f8`.
    #[test]
    fn attach_refusal_maps_to_dma_denied_rc() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_fixtures();
        let (mut space, root, dest) = fresh_space();
        install_dma_authority(&mut space, root);
        let domain_id = create_dma_domain(&mut space, root, 5);
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Quarantined;
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .containment_confirmed = true;
        let device = device_cptr(&mut space, dest);

        let err = attach(&mut space, root, dest_cptr(5), device)
            .expect_err("Quarantined refuses attach");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DMA_DENIED,
            "the attach refusal's ABI code is the map door's verbatim"
        );
        reset_fixtures();
    }

    /// FINDING-39-6-2's corrective, live: the refused quiesce on a
    /// `Quarantined`+`containment_confirmed` domain leaves ALL state
    /// byte-identical — and the flag it preserves is exactly the
    /// A-16-5 teardown predicate: an uncapped domain carrying the same
    /// committed posture still enqueues and drains to free (the wedge
    /// the cleared flag would have committed can never recur).
    #[test]
    fn refused_quiesce_preserves_flag_and_teardown_eligibility() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _dest) = fresh_space();
        install_dma_authority(&mut space, root);
        let domain_id = create_dma_domain(&mut space, root, 5);
        {
            let domain = space.dma_domain_object_mut(domain_id).unwrap();
            domain.lifecycle = DmaDomainLifecycle::Quarantined;
            domain.containment_confirmed = true;
        }

        let err = space
            .dma_domain_quiesce(crate::cnode_h(&space, root), dest_cptr(5))
            .expect_err("the quarantined domain refuses quiesce");
        assert_eq!(err, DmaDomainError::InvalidState("DmaDomain not quiesceable"));
        assert_eq!(
            lifecycle_of(&space, domain_id),
            DmaDomainLifecycle::Quarantined
        );
        assert_eq!(
            confirmed_of(&space, domain_id),
            true,
            "the refused quiesce's commit is byte-identical — the \
             monotonic flag survives"
        );

        // The preserved flag IS the eligibility the drain consults:
        // the same committed posture on an unreferenced domain tears
        // down verbatim.
        let eligible = space.test_alloc_dma_domain().expect("alloc domain");
        {
            let domain = space.dma_domain_object_mut(eligible.id).unwrap();
            domain.lifecycle = DmaDomainLifecycle::Quarantined;
            domain.containment_confirmed = true;
        }
        assert_eq!(
            enqueue_pending_reclaim(eligible, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        assert_eq!(
            space.drain_pending_reclaim_for(),
            1,
            "the confirmed quarantine is teardown-eligible verbatim"
        );
        assert!(
            space.dma_domain_object(eligible.id).is_none(),
            "the domain is freed"
        );
    }

    // ── pins (source-structure) ─────────────────────────────────────

    /// The lifecycle gate's presence on source — in
    /// `dma_domain_attach_device` the `domain.lifecycle` read (the
    /// `Created|Active` matches) stands ahead of BOTH the production
    /// arm's `recorded`-closure `Active` write and the `#[cfg(test)]`
    /// arm's body, and the refusal text is the map door's verbatim.
    #[test]
    fn attach_lifecycle_gate_on_source() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);
        let attach = pos(
            &flat_src,
            "pub(crate)fndma_domain_attach_device(&mutself,root_cnode:ObjectHandle,",
        );

        // The gate idiom, flatted: `matches!(domain.lifecycle,`
        // `...Created | ...Active)` refusing the map door's text.
        let gate = "matches!(domain.lifecycle,crate::dma_domain::DmaDomainLifecycle::Created|crate::dma_domain::DmaDomainLifecycle::Active)";
        let count = flat_src[attach..].matches(gate).count();
        assert!(
            count >= 2,
            "the gate stands on both the production and cfg(test) arms \
             (found {count})"
        );

        // The production arm's ordering: gate read → refusal → the
        // `Active` commit — attach reads lifecycle before writing it.
        let commit = pos(
            &flat_src[attach..],
            "domain.lifecycle=crate::dma_domain::DmaDomainLifecycle::Active;",
        ) + attach;
        let span = &flat_src[attach..commit];
        let read_at = pos(span, "matches!(domain.lifecycle,");
        let refuse_at = pos(span, "\"DmaDomainnotinanactivelifecycle\"");
        assert!(
            read_at < refuse_at,
            "the lifecycle read precedes its refusal, ahead of the commit"
        );
    }

    /// The monotonic-flag no-clear-on-refusal, on source: in
    /// `kernel_quiesce_dma_domain` the snapshot tuple reads
    /// `domain.containment_confirmed`, the claim's
    /// `post_containment_confirmed` seeds from that live value, and
    /// the commit site's `domain.containment_confirmed =
    /// claim.post_containment_confirmed` lands under the
    /// `domain.lifecycle == claim.pre_lifecycle` guard — so a refusal
    /// commits byte-identical; only the body's transition arms
    /// rewrite the post flag.
    #[test]
    fn quiesce_claim_seeds_flag_from_live_on_source() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);
        let door = pos(
            &flat_src,
            "fnkernel_quiesce_dma_domain(&mutself,domain_id:u64)",
        );
        let commit = pos(
            &flat_src[door..],
            "domain.containment_confirmed=claim.post_containment_confirmed;",
        ) + door;
        let span = &flat_src[door..commit];

        // Snapshot → seed → commit, in that order.
        let read_at = pos(span, "domain.containment_confirmed");
        let claim = pos(span, "letmutclaim=DmaDomainClaim{");
        let init_end = pos(&span[claim..], "};") + claim;
        let seed_at = pos(
            &span[claim..init_end],
            "post_containment_confirmed:containment_confirmed",
        ) + claim;
        assert!(
            read_at < claim && claim < seed_at,
            "the live read precedes the claim's seed"
        );
        // The claim's own initializer never carries the bug's bare
        // `false` on the monotonic flag.
        assert!(
            !span[claim..init_end].contains("post_containment_confirmed:false"),
            "the claim never seeds a bare false on the monotonic flag"
        );
        // The commit fires only under the pre-lifecycle guard — the
        // m-35-3 discipline that makes a refusal byte-identical.
        let guard = pos(
            &flat_src[claim..],
            "ifdomain.lifecycle==claim.pre_lifecycle{",
        ) + claim;
        assert!(
            claim < guard && guard < commit,
            "the commit is guarded by the unchanged-pre-lifecycle check"
        );
    }
}
