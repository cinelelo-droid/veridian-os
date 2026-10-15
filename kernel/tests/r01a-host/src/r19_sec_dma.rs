//! Lane 16 (sec-dma-iommu) — Phase 19 DMA/IOMMU security regression.
//!
//! Mission-scope host coverage that pins the closed exploit paths from the
//! Phase 19 fix range (`2591d49..c9f3283`) and the residual interaction
//! classes the audit called out. Each test states what it kills:
//!
//!   - lifecycle gates on `SYS_DMA_MAP`/`SYS_DMA_UNMAP` — map/unmap on
//!     Quiescing/Faulted/Quarantined domains must refuse with zero
//!     mutation (map-after-quarantine / map-after-fault stays closed);
//!   - detach-while-mapped: a refused `SYS_DMA_DETACH_DEVICE` mutates
//!     NOTHING — attachment record, attachment epoch, mapping table, and
//!     frame `dma_ref_count` all survive, and the broker's claim is never
//!     re-armed (F-16 polarity + record-scope ordering);
//!   - containment-attestation integrity: a refused quiesce and a
//!     post-quarantine fault must preserve `containment_confirmed`
//!     (SEC-16-A/B — a WRITE-cap holder or the fault path could otherwise
//!     strip teardown eligibility and pin a domain forever);
//!   - the fail-closed direction stays pinned: a fault on a `Quiesced`
//!     domain revokes teardown eligibility (`Quarantined`, unconfirmed,
//!     retained), and entering `Faulted` clears a stale attestation;
//!   - F-10 across a real slot recycle: a stale-generation `DmaDomain`
//!     capability resolves NOTHING against the recycled occupant, and a
//!     broker token minted by the dead epoch cannot satisfy the
//!     (device, domain, generation) detach scope;
//!   - notification binding generation-exactness (R-16-D): the bound
//!     `notification` field is an `ObjectHandle` — (index, generation)
//!     exact. A bound notification that dies and has its registry slot
//!     recycled can NEVER receive the fault word, and the dead binding
//!     is released on first use (was: generation-blind raw index — a
//!     fault signaled whatever object recycled the slot).
//!   - G-19-2 stale-translation hygiene: the per-device DMA window
//!     record is single-slot (`record_window` refuses a second live
//!     window — the per-device IOVA-window limit), `retire_window`
//!     drops it on any overlapping unmap and on revocation, and the
//!     syscall arms are ordered so the IOTLB invalidate completes
//!     before the record dies (source-gated below, since the emulated
//!     record is the software arm's authoritative translation state).
//!   - G-19-2b coverage gate: while a window record is live, the only
//!     lawful unmap covers it ENTIRELY — `unmap_covers_window` refuses
//!     partial/zero/overflowing unmaps before any PTE is touched, so
//!     still-translating residue can never outlive its record.
//!   - spawn-rollback (DMA window): every post-map failure arm of the
//!     virtio-blk driver's `new()` returns the granted window through
//!     `virtio_dma_unmap` — a mid-provisioning failure must not leave
//!     device-visible DMA authority behind (source gate).
//!   - R-16-F adjudication: `free_dma_domain` now retires the broker's
//!     (device, domain, generation)-scoped attachment claims before the
//!     object record drops — a device attached to a dead domain stays
//!     re-issuable (was: bricked forever, `ResourceAlreadyDelivered`),
//!     the release is domain-token scoped, and the per-device epoch
//!     still advances (F-9).
//!   - detach cfg-polarity pin: the same `UnsupportedBackend` refusal
//!     fires under both `iommu-program` feature arms, and the message
//!     identifies which arm refused — the observable proof that the
//!     r01a-host `iommu-program` feature mirror compiled the feature arm.
//!   - F-17 source gate: the firmware-supplied IOMMU register-base check
//!     and the graph slot bound are release-active, not `debug_assert!`.
//!
//! No hardware claim is made: every `iommu-program`-gated body here is
//! exercised only through its software-model halves (the same halves the
//! kernel runs on the default profile).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainError, DmaDomainLifecycle, DMA_PERM_READ};
    use crate::pci::device::Bdf;
    use crate::platform::broker::authority::{
        DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    };
    use crate::platform::broker::{BrokerError, DeviceBroker};
    use crate::platform::device_tree::{DeviceId, DeviceTree, DeviceType, PlatformDevice};
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::attributes::DeviceCapabilities;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::vm;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    const BDF_COVERED: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    const PCI_COVERED: PciBdf = match PciBdf::new(0, 0, 4, 0) {
        Ok(b) => b,
        Err(_) => panic!("invalid covered BDF"),
    };

    /// Test reset for the kernel-global reclaim/virtio state — the queue,
    /// the claimed set, the drain guard, and the orphan-work word are
    /// shared across every test binary-wide; sibling leftovers must never
    /// poison this file's assertions.
    fn reset_global_state() {
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
        *crate::platform::wiring::PHASE2_BROKER.lock() = None;
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = None;
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        reset_global_state();
        CDT.lock().init(2048);
        vm::reset_vm_authorities();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    /// A `DmaDomain` cap installed directly in the root CNode at `slot`
    /// (cptr == slot). `DMA_DOMAIN_FAMILY` carries R|W|G|V.
    fn make_domain(space: &mut CapabilitySpace, root: u64, slot: usize) -> (u64, u32) {
        space.test_create_dma_domain(root, slot).expect("create domain")
    }

    /// A `Frame` cap in the root CNode at `slot` (cptr == slot).
    fn make_frame(space: &mut CapabilitySpace, root: u64, slot: usize) -> u64 {
        space.test_create_frame(root, slot).expect("create frame")
    }

    fn set_lifecycle(space: &mut CapabilitySpace, id: u64, lc: DmaDomainLifecycle) {
        space.dma_domain_object_mut(id).expect("domain").lifecycle = lc;
    }

    fn set_containment(space: &mut CapabilitySpace, id: u64, v: bool) {
        space
            .dma_domain_object_mut(id)
            .expect("domain")
            .containment_confirmed = v;
    }

    fn virtio_handle_for(bdf: Bdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = bdf;
        let auth = create_mock_authority();
        let grant = create_broker_mmio_grant();
        register_device(dev, auth, grant, bdf).expect("register virtio device")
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

    // ── SEC-16-1: map/unmap lifecycle gates ──────────────────────────────

    /// Map on a `Quarantined` domain must refuse — a quarantined domain's
    /// second-level table is frozen evidence, not a live target. Kills a
    /// regression where the lifecycle gate accepted anything but Created.
    #[test]
    fn map_refused_on_quarantined_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        let frame_id = make_frame(&mut space, root, 6);

        set_lifecycle(&mut space, domain_id, DmaDomainLifecycle::Quarantined);

        let err = space
            .dma_domain_map(root, 5, 6, 0x10000, 0x1000, DMA_PERM_READ)
            .expect_err("map into a quarantined domain must refuse");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
        assert!(space.dma_domain_object(domain_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// Map on a `Faulted` domain must refuse — the transient fault state
    /// is quarantine-in-flight, not a mappable epoch.
    #[test]
    fn map_refused_on_faulted_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        let frame_id = make_frame(&mut space, root, 6);

        // Budget 2: the first fault lands the domain in transient Faulted.
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .quarantine_budget = 2;
        space.dma_domain_process_fault(domain_id, 0x11, 0x2000, 0x5);
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().lifecycle,
            DmaDomainLifecycle::Faulted
        );

        let err = space
            .dma_domain_map(root, 5, 6, 0x10000, 0x1000, DMA_PERM_READ)
            .expect_err("map into a faulted domain must refuse");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
        assert!(space.dma_domain_object(domain_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// Map on a `Quiescing` domain must refuse — mid-quiesce is the
    /// exact window a stale IOVA write would race the re-point.
    #[test]
    fn map_refused_on_quiescing_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        let frame_id = make_frame(&mut space, root, 6);

        set_lifecycle(&mut space, domain_id, DmaDomainLifecycle::Quiescing);

        let err = space
            .dma_domain_map(root, 5, 6, 0x10000, 0x1000, DMA_PERM_READ)
            .expect_err("map into a quiescing domain must refuse");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
        assert!(space.dma_domain_object(domain_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// Unmap on `Faulted`/`Quarantined` must refuse and keep both the
    /// mapping record and the frame's DMA reference — the bookkeeping is
    /// teardown evidence, not mutable state.
    #[test]
    fn unmap_refused_on_faulted_and_quarantined_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        let frame_id = make_frame(&mut space, root, 6);

        space
            .dma_domain_map(root, 5, 6, 0x10000, 0x1000, DMA_PERM_READ)
            .expect("map while Active");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);

        for lc in [DmaDomainLifecycle::Faulted, DmaDomainLifecycle::Quarantined] {
            set_lifecycle(&mut space, domain_id, lc);
            let err = space
                .dma_domain_unmap(root, 5, 0x10000, 0x1000)
                .expect_err("unmap on a terminal/faulted domain must refuse");
            assert!(matches!(err, DmaDomainError::InvalidState(_)), "{lc:?} {err:?}");
            assert_eq!(
                space.dma_domain_object(domain_id).unwrap().mappings.len(),
                1,
                "{lc:?}: a refused unmap must not drop the mapping record"
            );
            assert_eq!(
                space.frame_object(frame_id).unwrap().dma_ref_count(),
                1,
                "{lc:?}: a refused unmap must not release the frame's DMA ref"
            );
        }
    }

    // ── SEC-16-2: detach ordering vs. mappings, epochs, broker claim ─────

    /// F-16 + record-scope ordering under load: a live-scoped attachment
    /// AND a live mapping — detach must refuse `UnsupportedBackend` on the
    /// default profile and mutate NOTHING: the record, its attachment
    /// epoch, the mapping, and the frame's `dma_ref_count` all survive.
    #[test]
    fn detach_while_mapped_refuses_and_mutates_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        let frame_id = make_frame(&mut space, root, 6);
        space
            .dma_domain_map(root, 5, 6, 0x10000, 0x1000, DMA_PERM_READ)
            .expect("map while Active");

        let handle = virtio_handle_for(BDF_COVERED);
        space
            .test_insert_cap(
                root,
                7,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");

        // Seed a record bound to the LIVE token at a distinctive epoch.
        let attachment_id =
            DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED)).unwrap();
        let token = space.dma_domain_object(domain_id).unwrap().broker_token();
        let epoch7 = DeviceAttachmentGeneration::new(7).unwrap();
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                attachment_id,
                DeviceAttachmentGeneration::new(token.generation().get()).unwrap(),
                epoch7,
                token,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();

        let res = space.dma_domain_detach_device(root, 5, 7);
        assert!(
            matches!(res, Err(DmaDomainError::UnsupportedBackend(_))),
            "no programmable backend => detach refuses UnsupportedBackend, {res:?}"
        );

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(
            domain.attached_devices.len(),
            1,
            "a refused detach must not retire the attachment record"
        );
        assert_eq!(
            domain.attached_devices[0].attachment_epoch(),
            epoch7,
            "a refused detach must not bump the attachment epoch"
        );
        assert_eq!(domain.mappings.len(), 1, "mapping survives refused detach");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
    }

    /// A refused detach must never re-arm the broker: a device that holds
    /// an issued attachment stays `ResourceAlreadyDelivered` for any later
    /// issuance — including to the SAME live domain — until a real clear
    /// lands. This pins the detach↔broker-claim ordering (F-16/F-10).
    #[test]
    fn refused_detach_preserves_the_brokers_claim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        let handle = virtio_handle_for(BDF_COVERED);
        space
            .test_insert_cap(
                root,
                7,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");

        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();
        let live = space.dma_domain_object(domain_id).unwrap().broker_token();
        let attachment = broker
            .issue_dma_attachment(id, space.dma_domain_object(domain_id).unwrap(), live)
            .expect("issue attachment to the live domain");
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(attachment)
            .unwrap();

        let res = space.dma_domain_detach_device(root, 5, 7);
        assert!(matches!(res, Err(DmaDomainError::UnsupportedBackend(_))));

        // The broker claim was never cleared: a second issuance — even
        // presenting the same live token — is refused, and the domain's
        // record is untouched.
        let res2 = broker.issue_dma_attachment(
            id,
            space.dma_domain_object(domain_id).unwrap(),
            live,
        );
        assert!(
            matches!(res2, Err(BrokerError::ResourceAlreadyDelivered)),
            "a refused detach must not re-arm issuance, {res2:?}"
        );
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().attached_devices.len(),
            1
        );

        broker.release_provisioned(session);
    }

    // ── SEC-16-A: refused quiesce preserves the containment attestation ──

    /// A quiesce on an invalid pre-state (here `Quarantined` with a
    /// confirmed containment) is refused — and MUST leave
    /// `containment_confirmed` untouched. Without the writeback gate a
    /// WRITE-cap holder could strip the A-16-5 attestation and pin a
    /// teardown-eligible domain forever: nothing re-confirms containment
    /// on the default profile.
    #[test]
    fn refused_quiesce_preserves_containment_attestation() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        set_lifecycle(&mut space, domain_id, DmaDomainLifecycle::Quarantined);
        set_containment(&mut space, domain_id, true);

        let err = space
            .dma_domain_quiesce(root, 5)
            .expect_err("quiesce on Quarantined is InvalidState");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(
            domain.containment_confirmed,
            "SEC-16-A: a refused quiesce must not strip the containment attestation"
        );

        // The domain is still teardown-eligible — the kill-shot: if the
        // attestation had been clobbered, reclaim would retain it.
        space
            .revoke_cap_in_slot(root, 5)
            .expect("revoke runs reclaim");
        assert!(
            space.dma_domain_object(domain_id).is_none(),
            "a Quarantined+confirmed domain must remain teardown-eligible"
        );
    }

    /// The valid fail-closed refusal — an attached device with no
    /// programmable backend — still writes its quarantine transition.
    /// (Companion to the previous test: the writeback gate must not
    /// swallow the committed `post != pre` transition.)
    #[test]
    fn refused_quiesce_with_attached_device_still_quarantines() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        let token = space.dma_domain_object(domain_id).unwrap().broker_token();
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                DeviceAttachmentId::new(3).unwrap(),
                DeviceAttachmentGeneration::new(token.generation().get()).unwrap(),
                DeviceAttachmentGeneration::initial(),
                token,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();

        let err = space
            .dma_domain_quiesce(root, 5)
            .expect_err("attached device without backend is unprovable");
        assert!(
            matches!(err, DmaDomainError::UnsupportedBackend(_)),
            "{err:?}"
        );
        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed, "failed quiesce is unconfirmed");
    }

    // ── SEC-16-B: fault path vs. containment ─────────────────────────────

    /// A fault landing on an already-`Quarantined` domain is the
    /// containment mechanism working as intended — it must NOT strip the
    /// confirmed attestation. Without the preserved writeback the fault
    /// accounting itself would pin a teardown-eligible domain.
    #[test]
    fn post_quarantine_fault_preserves_containment() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        set_lifecycle(&mut space, domain_id, DmaDomainLifecycle::Quarantined);
        set_containment(&mut space, domain_id, true);

        space.dma_domain_process_fault(domain_id, 0xdead, 0x4000, 0x9);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(
            domain.containment_confirmed,
            "SEC-16-B: a post-quarantine fault must not strip containment"
        );
        assert_eq!(domain.fault_count, 1, "the fault is still accounted");
        assert_eq!(domain.fault_log.len(), 1);
        assert_eq!(domain.fault_log[0].reason, 0xdead);

        // Kill-shot again: teardown eligibility rides on the attestation.
        space
            .revoke_cap_in_slot(root, 5)
            .expect("revoke runs reclaim");
        assert!(
            space.dma_domain_object(domain_id).is_none(),
            "Quarantined+confirmed stays teardown-eligible after a fault"
        );
    }

    /// The fail-closed direction stays pinned: a fault on a `Quiesced`
    /// (contained) domain invalidates the eligibility — the domain drops
    /// to unconfirmed `Quarantined` and reclaim retains it.
    #[test]
    fn fault_on_quiesced_domain_revokes_teardown_eligibility() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        space
            .dma_domain_quiesce(root, 5)
            .expect("empty domain quiesces");
        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quiesced);
        assert!(domain.containment_confirmed);

        space.dma_domain_process_fault(domain_id, 0xbeef, 0x5000, 0x2);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(
            !domain.containment_confirmed,
            "a fault after quiesce revokes the containment attestation"
        );

        // Retained — the failed quarantine is a bounded, visible leak.
        let (_freed, retained) = space.revoke_cap_in_slot(root, 5).expect("revoke");
        assert!(retained >= 1, "the faulted domain is retained, not freed");
        assert!(space.dma_domain_object(domain_id).is_some());
    }

    /// Entering `Faulted` under budget discards a stale containment
    /// attestation — the fault evidence post-dates the quiesce-time proof,
    /// so the flag must not survive into the next lifecycle.
    #[test]
    fn fault_under_budget_clears_stale_containment() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        // Quiesced + confirmed + raised budget: the first fault under
        // budget lands in Faulted rather than Quarantined.
        set_lifecycle(&mut space, domain_id, DmaDomainLifecycle::Quiesced);
        set_containment(&mut space, domain_id, true);
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .quarantine_budget = 5;

        space.dma_domain_process_fault(domain_id, 0x1, 0x6000, 0x1);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Faulted);
        assert!(
            !domain.containment_confirmed,
            "entering Faulted discards the stale containment attestation"
        );
    }

    /// Fault-storm accounting: the counter saturates (never wraps to a
    /// low value that would fall under budget) and the domain stays
    /// Quarantined across a storm of post-terminal faults.
    #[test]
    fn fault_count_saturates_and_domain_stays_quarantined() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        set_lifecycle(&mut space, domain_id, DmaDomainLifecycle::Quarantined);
        space.dma_domain_object_mut(domain_id).unwrap().fault_count = u32::MAX - 1;

        space.dma_domain_process_fault(domain_id, 0xa, 0x1000, 0x1);
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().fault_count,
            u32::MAX
        );
        space.dma_domain_process_fault(domain_id, 0xb, 0x2000, 0x1);
        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.fault_count, u32::MAX, "saturating — never wraps");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(
            domain.fault_log.len(),
            1,
            "only the first fault is ever recorded (MAX_DMA_FAULT_LOG is a cap, not a rollover)"
        );
    }

    // ── SEC-16-4: drain-side teardown releases DMA bookkeeping ───────────

    /// A revoked `Active` domain with a live mapping is queued for the
    /// deferred kernel quiesce; the drain quiesces it (no devices ⇒
    /// software transition) and frees it — releasing the frame's DMA ref.
    #[test]
    fn drain_frees_mapped_domain_and_releases_frame_dma_ref() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        let frame_id = make_frame(&mut space, root, 6);
        space
            .dma_domain_map(root, 5, 6, 0x10000, 0x1000, DMA_PERM_READ)
            .expect("map");

        let (_freed, retained) = space.revoke_cap_in_slot(root, 5).expect("revoke");
        assert!(retained >= 1, "Active domain is retained for the drain");
        assert!(space.dma_domain_object(domain_id).is_some());

        let freed = space.drain_pending_reclaim_for();
        assert_eq!(freed, 1, "the drain quiesces and frees the orphan");
        assert!(space.dma_domain_object(domain_id).is_none());
        assert_eq!(
            space.frame_object(frame_id).unwrap().dma_ref_count(),
            0,
            "domain free released the frame's DMA reference"
        );
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
    }

    // ── SEC-16-5: stale epochs across a slot recycle ─────────────────────

    /// Exploit pin (F-10/REV-01): a `DmaDomain` cap minted against epoch N
    /// is INERT against the slot's epoch N+1 occupant — it resolves to
    /// nothing, never the recycled domain. Map and quiesce through it must
    /// fail `CapSpace`.
    #[test]
    fn stale_generation_domain_cap_resolves_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, gen1) = make_domain(&mut space, root, 5);
        let frame_id = make_frame(&mut space, root, 6);

        // Kill the object but keep the cap in place (a stale reference —
        // the production equivalent of a cap that outlived its object).
        space.test_free_dma_domain(domain_id);
        let (domain_id2, gen2) = {
            let h = space.test_alloc_dma_domain().expect("recycled alloc");
            (h.id, h.generation)
        };
        assert_eq!(domain_id2, domain_id, "the slot is recycled");
        assert_eq!(gen2, gen1 + 1, "the generation advanced");

        // The stale cap at slot 5 still names the dead generation.
        let cap = space.test_slot_cap(root, 5).expect("stale cap present");
        assert_eq!(cap.object_gen, gen1);

        let err = space
            .dma_domain_map(root, 5, 6, 0x10000, 0x1000, DMA_PERM_READ)
            .expect_err("a stale-generation cap resolves to nothing");
        assert!(matches!(err, DmaDomainError::CapSpace(_)), "{err:?}");
        let err = space
            .dma_domain_quiesce(root, 5)
            .expect_err("stale cap cannot quiesce the recycled domain");
        assert!(matches!(err, DmaDomainError::CapSpace(_)), "{err:?}");

        // The recycled occupant is untouched.
        let domain = space.dma_domain_object(domain_id2).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Created);
        assert!(domain.mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// F-10 across a real slot recycle: a broker token minted by the dead
    /// domain epoch can never satisfy the live object's (device, domain,
    /// generation) detach scope.
    #[test]
    fn recycled_domain_slot_rejects_stale_broker_token() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, gen1) = make_domain(&mut space, root, 5);
        let old_token = space.dma_domain_object(domain_id).unwrap().broker_token();

        // Quiesce + revoke → reclaim frees the object; the slot recycles.
        space.dma_domain_quiesce(root, 5).expect("quiesce");
        space.revoke_cap_in_slot(root, 5).expect("revoke frees");
        assert!(space.dma_domain_object(domain_id).is_none());

        let (domain_id2, gen2) = make_domain(&mut space, root, 5);
        assert_eq!(domain_id2, domain_id, "slot recycled in place");
        assert_eq!(gen2, gen1 + 1);
        let new_token = space.dma_domain_object(domain_id2).unwrap().broker_token();
        assert_ne!(new_token, old_token, "the recycled epoch mints a fresh token");

        // A record minted against the DEAD epoch: the detach-scope match
        // (attachment_id AND live domain token) can never bind it.
        let attachment_id =
            DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED)).unwrap();
        let stale_record = DeviceAttachmentToken::new(
            attachment_id,
            DeviceAttachmentGeneration::new(old_token.generation().get()).unwrap(),
            DeviceAttachmentGeneration::initial(),
            old_token,
            DeviceIdentity::new(0, 1).unwrap(),
        );
        space
            .dma_domain_object_mut(domain_id2)
            .unwrap()
            .attached_devices
            .push(stale_record)
            .unwrap();

        let live = space.dma_domain_object(domain_id2).unwrap().broker_token();
        assert!(
            !space
                .dma_domain_object(domain_id2)
                .unwrap()
                .attached_devices
                .iter()
                .any(|t| t.attachment_id() == attachment_id && t.domain() == live),
            "a stale-epoch record can never satisfy the live (device, domain, generation) scope"
        );

        // And the broker refuses to issue against the dead epoch's token.
        let id = DeviceId::Pci(PCI_COVERED);
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();
        let res = broker.issue_dma_attachment(
            id,
            space.dma_domain_object(domain_id2).unwrap(),
            old_token,
        );
        assert!(
            matches!(res, Err(BrokerError::ResourceGrantMismatch)),
            "the dead epoch's token must not bind a new attachment, {res:?}"
        );
        broker.release_provisioned(session);
    }

    // ── SEC-16-6: notification binding generation-exactness (R-16-D) ─────

    /// R-16-D adjudication: `DmaDomainObject.notification` is now a
    /// generation-exact `ObjectHandle`. When the bound notification dies
    /// and its registry slot is recycled by a different object, a fault
    /// must NOT signal the recycled occupant — and the dead binding is
    /// released (`None`), because a registry slot generation never goes
    /// backwards so the binding can never become live again.
    #[test]
    fn stale_notification_index_cannot_signal_recycled_object() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        let notif_id = space.test_create_notification(root, 7).unwrap();
        space.dma_domain_object_mut(domain_id).unwrap().notification =
            space.test_handle_for(CapType::Notification, notif_id);

        // The bound notification dies and its registry slot is recycled
        // by a fresh object — the domain's stored handle is generation-
        // mismatched with the new occupant.
        space.test_free_notification(notif_id);
        let notif_id2 = space.test_create_notification(root, 8).unwrap();
        assert_eq!(notif_id2, notif_id, "the registry slot is recycled");

        space.dma_domain_process_fault(domain_id, 0x42, 0x7000, 0x3);

        let word = space.notification_mut(notif_id).unwrap().word;
        assert_eq!(
            word, 0,
            "R-16-D: the fault word must never reach the recycled occupant — \
             the binding is (index, generation)-exact"
        );
        assert_eq!(
            space.dma_domain_object_mut(domain_id).unwrap().notification,
            None,
            "R-16-D: a provably dead binding is released, not kept riding \
             every future fault"
        );
    }

    /// Positive arm: while the bound notification instance is still live,
    /// a fault signals it exactly (word0 = reason | domain hint) and the
    /// binding is retained for subsequent faults.
    #[test]
    fn live_notification_binding_signals_and_is_retained() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        let notif_id = space.test_create_notification(root, 7).unwrap();
        let binding = space.test_handle_for(CapType::Notification, notif_id);
        space.dma_domain_object_mut(domain_id).unwrap().notification = binding;

        space.dma_domain_process_fault(domain_id, 0x42, 0x7000, 0x3);

        let word = space.notification_mut(notif_id).unwrap().word;
        assert_eq!(word, 0x42 | ((domain_id as u64) << 32));
        assert!(
            space
                .dma_domain_object_mut(domain_id)
                .unwrap()
                .notification
                .is_some(),
            "a live binding stays bound"
        );
    }

    /// A bound notification that is freed WITHOUT slot recycling (empty
    /// slot, generation unchanged) is equally dead — the signal must not
    /// fire against the empty slot either, and the binding releases.
    #[test]
    fn freed_notification_binding_is_not_signaled() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        let notif_id = space.test_create_notification(root, 7).unwrap();
        space.dma_domain_object_mut(domain_id).unwrap().notification =
            space.test_handle_for(CapType::Notification, notif_id);
        space.test_free_notification(notif_id);

        space.dma_domain_process_fault(domain_id, 0x42, 0x7000, 0x3);

        assert!(
            space.notification_mut(notif_id).is_none(),
            "the slot stays empty — no object to signal"
        );
        assert_eq!(
            space.dma_domain_object_mut(domain_id).unwrap().notification,
            None,
            "the dead binding is released"
        );
    }

    // ── SEC-16-7b: G-19-2 window-record hygiene + per-device limit ───────

    /// Per-device IOVA-window limit: the recorded window is a single slot.
    /// A second `record_window` while one is live must refuse — silently
    /// keeping the stale first record (the old `get_or_insert`) would let
    /// a second mapping go live with no kernel record describing it.
    #[test]
    fn record_window_refuses_a_second_live_window() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::virtio::handoff::{record_window, retire_window, DmaWindow};

        let handle = virtio_handle_for(BDF_COVERED);
        let w1 = DmaWindow {
            iova: 0x4000_0000,
            hpa: 0x10_0000,
            len: 0x2000,
        };
        record_window(handle, w1).expect("first window records");
        let w2 = DmaWindow {
            iova: 0x5000_0000,
            hpa: 0x20_0000,
            len: 0x2000,
        };
        assert_eq!(
            record_window(handle, w2),
            Err(crate::virtio::handoff::HandoffError::OrderingViolation),
            "a second live window is the per-device limit — refuse it"
        );
        // The recorded window is still the first one — no silent replace.
        crate::virtio::handoff::with_entry(handle, |e| {
            assert_eq!(e.window, Some(w1));
        })
        .expect("entry");
        // After an overlapping unmap retires it, a new window may record.
        assert!(retire_window(handle, w1.iova, w1.len));
        record_window(handle, w2).expect("window records again after retire");
    }

    /// `retire_window` is intersect-based and record-removing: an unmap
    /// overlapping the recorded window retires it; a disjoint unmap keeps
    /// it; unmap on an empty record is a no-op. This is the emulated
    /// arm's translation invalidation — the record IS the observable
    /// translation state.
    #[test]
    fn retire_window_drops_overlapping_records_only() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::virtio::handoff::{record_window, retire_window, DmaWindow};

        let handle = virtio_handle_for(BDF_COVERED);
        let w = DmaWindow {
            iova: 0x4000_0000,
            hpa: 0x10_0000,
            len: 0x4000,
        };
        record_window(handle, w).expect("record");

        // Disjoint unmap: record survives.
        assert!(!retire_window(handle, 0x6000_0000, 0x1000));
        crate::virtio::handoff::with_entry(handle, |e| {
            assert_eq!(e.window, Some(w));
        })
        .expect("entry");

        // Partial overlap (unmap covers the window's tail): the single-
        // record model cannot represent a half-true window — retire it.
        assert!(retire_window(handle, w.iova + 0x2000, 0x1000));
        crate::virtio::handoff::with_entry(handle, |e| {
            assert_eq!(e.window, None);
        })
        .expect("entry");

        // Empty record: nothing to retire.
        assert!(!retire_window(handle, w.iova, w.len));
    }

    /// Revocation retires the recorded window together with the device —
    /// `teardown_device` clears `entry.window` so the record can never
    /// outlive the device it described.
    #[test]
    fn teardown_retires_the_recorded_window() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::virtio::handoff::{record_window, DmaWindow};

        let handle = virtio_handle_for(BDF_COVERED);
        record_window(
            handle,
            DmaWindow {
                iova: 0x4000_0000,
                hpa: 0x10_0000,
                len: 0x2000,
            },
        )
        .expect("record");
        crate::virtio::handoff::revoke_device(handle).expect("revoke");
        crate::virtio::handoff::with_entry(handle, |e| {
            assert_eq!(e.window, None, "revocation retires the window record");
            assert!(!e.active);
        })
        .expect("entry survives teardown");
    }

    /// G-19-2b: the syscall-side coverage gate keeps the record and the
    /// hardware state atomic — a live window may only retire via an unmap
    /// that covers it ENTIRELY. Partial overlaps (head, tail, middle),
    /// zero-length unmaps inside the window, and overflowing ranges all
    /// refuse BEFORE any PTE is touched, so no still-translating residue
    /// can outlive the record that described it.
    #[test]
    fn unmap_coverage_gate_refuses_partial_retire() {
        use crate::virtio::handoff::{unmap_covers_window, DmaWindow};

        let w = Some(DmaWindow {
            iova: 0x4000_0000,
            hpa: 0x10_0000,
            len: 0x4000,
        });
        // No record: any unmap shape passes (record side is a no-op).
        assert!(unmap_covers_window(None, 0x4000_0000, 0x1000));
        assert!(unmap_covers_window(None, u64::MAX - 8, 0x10));
        // Exact cover and strict supersets retire lawfully.
        assert!(unmap_covers_window(w, 0x4000_0000, 0x4000));
        assert!(unmap_covers_window(w, 0x3FFF_F000, 0x8000));
        // Head-only, tail-only, and interior subrange unmaps refuse.
        assert!(!unmap_covers_window(w, 0x4000_0000, 0x1000));
        assert!(!unmap_covers_window(w, 0x4000_3000, 0x1000));
        assert!(!unmap_covers_window(w, 0x4000_1000, 0x1000));
        // A zero-length unmap can never cover a live window.
        assert!(!unmap_covers_window(w, 0x4000_0000, 0));
        // Overflowing unmap end refuses rather than wrapping into cover.
        assert!(!unmap_covers_window(
            Some(DmaWindow {
                iova: u64::MAX - 0x1000,
                hpa: 0x10_0000,
                len: 0x2000,
            }),
            u64::MAX - 0x2000,
            0x4000
        ));
    }

    /// F-16 host mirror: `detach_repoint_device` must refuse
    /// `UnsupportedIommu` — the host harness never runs discovery, so
    /// `SMOKE_MANAGER.units` is empty and no unit covers any BDF. The
    /// cap-space layer maps this to `UnsupportedBackend`, producing the
    /// same observable refusal the `not(iommu-program)` arm produces.
    /// The mirror module only exists under the `iommu-program` host
    /// feature, so this test is gated with it.
    #[cfg(feature = "iommu-program")]
    #[test]
    fn detach_repoint_mirror_refuses_without_units() {
        let err = crate::iommu::detach_repoint_device(Bdf {
            segment: 0,
            bus: 0,
            device: 4,
            function: 0,
        })
        .expect_err("no discovered units => re-point refuses");
        assert!(
            matches!(err, crate::iommu::IommuError::UnsupportedIommu),
            "{err:?}"
        );
    }

    /// Source gates for the kernel/driver arms the host cannot reach:
    ///
    ///   a) `SYS_VIRTIO_DMA_UNMAP` must retire the recorded window
    ///      through `retire_window` AFTER the IOTLB flush succeeds —
    ///      the flush-then-record ordering is the shootdown.
    ///   b) `dma_map_and_record` must roll the hardware mapping back
    ///      when `record_window` refuses — no device-visible translation
    ///      may exist unrecorded.
    ///   c) Every post-map failure arm of the driver's `new()` must call
    ///      `virtio_dma_unmap` — spawn-rollback of the granted window.
    #[test]
    fn dma_unmap_retire_and_spawn_rollback_source_gates() {
        let syscall = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .expect("read syscall/mod.rs");
        let unmap_at = syscall
            .find("SYS_VIRTIO_DMA_UNMAP => {")
            .expect("SYS_VIRTIO_DMA_UNMAP arm");
        let arm_end = syscall[unmap_at..]
            .find("SYS_VIRTIO_BIND")
            .map(|i| unmap_at + i)
            .expect("next arm");
        let arm = &syscall[unmap_at..arm_end];
        let flush_at = arm
            .find("flush_domain_iotlb")
            .expect("unmap arm must flush the IOTLB");
        let retire_at = arm
            .find("retire_window")
            .expect("unmap arm must retire the recorded window");
        assert!(
            flush_at < retire_at,
            "G-19-2: the IOTLB invalidate must run before the record dies"
        );

        let map_at = syscall
            .find("fn dma_map_and_record")
            .expect("dma_map_and_record");
        let map_end = syscall[map_at..]
            .find("\n#[cfg(")
            .map(|i| map_at + i)
            .expect("fn end");
        let map_body = &syscall[map_at..map_end];
        let rec_call = map_body
            .rfind("record_window(")
            .expect("the record_window call site");
        let rollback_unmap = map_body
            .rfind("unmap_domain_iova")
            .expect("the rollback unmap");
        assert!(
            rec_call < rollback_unmap && map_body.contains("flush_domain_iotlb"),
            "map/record atomicity: a refused record must roll the hardware \
             mapping back (unmap + flush) rather than leave live \
             unrecorded translations"
        );

        let driver = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../crates/virtio-blk-driver/src/main.rs"
        ))
        .expect("read virtio-blk-driver main.rs");
        let new_at = driver.find("fn new(").expect("driver new()");
        let new_end = driver[new_at..]
            .find("\n    fn ")
            .map(|i| new_at + i)
            .unwrap_or(driver.len());
        let new_body = &driver[new_at..new_end];
        // Both post-map failure arms (UnexpectedIova, SetupQueue) roll back.
        let unmaps = new_body.matches("virtio_dma_unmap(").count();
        assert!(
            unmaps >= 2,
            "spawn rollback: every failure arm after a granted DMA window \
             must unmap it — found {unmaps} virtio_dma_unmap calls"
        );
        assert!(
            !new_body[..new_body
                .find("virtio_dma_map(")
                .expect("the map call")]
                .contains("virtio_dma_unmap("),
            "no unmap may precede the map grant"
        );
    }

    // ── SEC-16-7: source gates ───────────────────────────────────────────

    /// F-17 source gate: the firmware-supplied IOMMU register base is
    /// validated at RUNTIME in both drivers (a `debug_assert!` would be
    /// dead in release), the stored base is the masked page, and the
    /// graph slot bound is a release `assert!`. Mutation criterion: moving
    /// either check into a debug-gate, or storing the unmasked base,
    /// turns this red.
    #[test]
    fn iommu_window_bases_are_release_checked() {
        let read_src = |name: &str| {
            std::fs::read_to_string(format!(
                "{}/../../src/{name}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .expect("read kernel source")
        };
        let vtd = read_src("iommu/intel_vtd.rs");
        let amd = read_src("iommu/amd_vi.rs");
        let graph = read_src("platform/graph.rs");

        for (driver, src) in [("intel_vtd", &vtd), ("amd_vi", &amd)] {
            let map_at = src
                .find("fn map(base: u64) -> Result<Self, IommuError>")
                .unwrap_or_else(|| panic!("{driver}: register map fn missing"));
            // The refusal is a runtime `if` on the FIRST statement of the
            // body — before any mapping arithmetic — and the stored base
            // is the masked page.
            let body = &src[map_at..(map_at + 1600).min(src.len())];
            assert!(
                body.contains("if base & (PAGE_SIZE - 1) != 0"),
                "{driver}: the unaligned-base refusal must be a release-active runtime check"
            );
            assert!(
                body.contains("return Err(IommuError::InvalidAcpiTable)"),
                "{driver}: unaligned firmware base must be refused, not masked-and-mapped"
            );
            let ret = body.find("Err(IommuError::InvalidAcpiTable)").unwrap();
            let store = body.find("Ok(Self { base: page_phys })").unwrap();
            assert!(
                ret < store,
                "{driver}: the refusal must precede the successful store"
            );
        }

        let slot_fn_at = graph
            .find("fn representable_slot")
            .expect("graph slot conversion");
        let body = &graph[slot_fn_at..(slot_fn_at + 500).min(graph.len())];
        assert!(
            body.contains("assert!("),
            "graph: the u16 slot bound must hold in release"
        );
        assert!(
            !body.contains("debug_assert!"),
            "graph: a debug-gated bound silently aliases NodeIds in release"
        );
    }

    /// SEC-16-A source gate: the cap-path quiesce writeback must stay
    /// transition-gated — a refused quiesce (post == pre) may never write
    /// `post_containment_confirmed`. Mutation criterion: re-instate the
    /// unconditional writeback and this is red (it also red-flags the
    /// corresponding host test above).
    #[test]
    fn quiesce_writeback_is_transition_gated() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/cap/space.rs"
        ))
        .expect("read space.rs");
        let body_at = src
            .find("fn kernel_quiesce_dma_domain(&mut self")
            .expect("cap-path quiesce body");
        // The method's closing brace is the first line holding exactly
        // `    }` (4-space indent) after the signature — inner blocks
        // close deeper. CRLF-safe: don't demand the trailing newline.
        let body_end = src[body_at..]
            .find("\n    }")
            .map(|i| body_at + i)
            .expect("fn closing brace");
        let body = &src[body_at..body_end];
        assert!(
            body.contains("claim.post_lifecycle != claim.pre_lifecycle"),
            "the writeback must be gated on a committed transition — \
             an unconditional writeback lets a refused quiesce strip \
             containment_confirmed (SEC-16-A)"
        );
    }

    // ── SEC-16-F: domain free retires the broker's attachment claims ────
    //
    // R-16-F adjudication. `free_dma_domain` drops `attached_devices`
    // with the object; the broker's `attachment_domain`/`attachment_issued`
    // survive. The only scoped clear (`clear_dma_attachment`) needs the
    // domain token — read from the live object (`dma_domain_detach_device`)
    // — which no longer exists; `revoke_device`/`release_provisioned`
    // clear it but are unreachable without a live `DriverSession` (no
    // production caller), and `virtio::handoff::revoke_device` never
    // touches the broker. So the device was bricked for re-issue
    // forever. The fix retires domain-scoped claims at free time.

    /// Install a `DeviceBroker` over `devices` into the kernel-global
    /// `PHASE2_BROKER` (the static `free_dma_domain` consults) and return
    /// nothing — access goes back through the lock each time.
    fn install_broker(devices: &[DeviceId]) {
        let manifest = broker_manifest_with(devices);
        *crate::platform::wiring::PHASE2_BROKER.lock() = Some(DeviceBroker::new(manifest));
    }

    /// KILL TEST: a contained domain freed while a device attachment is
    /// live must retire the broker claim — the device's re-issue is the
    /// observable. Without the sweep the claim outlives every token that
    /// could clear it and `issue_dma_attachment` refuses the device
    /// forever.
    #[test]
    fn freed_domain_retires_broker_claim_and_device_reissues() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        let id = DeviceId::Pci(PCI_COVERED);
        install_broker(&[id]);
        let session = {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard.as_mut().unwrap().provision_device::<16>(id).unwrap()
        };
        let live = space.dma_domain_object(domain_id).unwrap().broker_token();
        let retired_token = {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard
                .as_mut()
                .unwrap()
                .issue_dma_attachment(id, space.dma_domain_object(domain_id).unwrap(), live)
                .expect("issue attachment to the live domain")
        };
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(retired_token)
            .unwrap();

        // The intended future state: every attached device was re-pointed
        // and flushed, containment is confirmed — teardown-eligible.
        set_lifecycle(&mut space, domain_id, DmaDomainLifecycle::Quarantined);
        set_containment(&mut space, domain_id, true);

        space.revoke_cap_in_slot(root, 5).expect("revoke frees");
        assert!(
            space.dma_domain_object(domain_id).is_none(),
            "a Quarantined+confirmed domain is freed"
        );

        // The broker claim died with the domain: the device re-issues
        // against a NEW domain instance, and the new token carries a
        // later attachment epoch than the retired one (F-9 preserved).
        let (domain_id2, _gen2) = make_domain(&mut space, root, 6);
        let live2 = space.dma_domain_object(domain_id2).unwrap().broker_token();
        let reissued = {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard
                .as_mut()
                .unwrap()
                .issue_dma_attachment(id, space.dma_domain_object(domain_id2).unwrap(), live2)
        }
        .expect(
            "R-16-F: a device attached to a freed domain must be re-issuable — \
             the broker claim must not outlive the domain record",
        );
        assert_eq!(
            reissued.attachment_epoch().get(),
            retired_token.attachment_epoch().get() + 1,
            "the retired attachment cycle advanced the per-device epoch"
        );

        let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
        guard.as_mut().unwrap().release_provisioned(session);
    }

    /// The release is (device, domain, generation)-scoped: claims bound
    /// to a DIFFERENT domain instance are untouched by the free.
    #[test]
    fn freed_domain_release_leaves_foreign_domain_claims() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        let (domain2_id, _gen2) = make_domain(&mut space, root, 6);

        let id_a = DeviceId::Pci(PCI_COVERED);
        let bdf_b = match PciBdf::new(0, 0, 5, 0) {
            Ok(b) => b,
            Err(_) => panic!("valid bdf"),
        };
        let id_b = DeviceId::Pci(bdf_b);
        install_broker(&[id_a, id_b]);
        let (session_a, session_b) = {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            let broker = guard.as_mut().unwrap();
            (
                broker.provision_device::<16>(id_a).unwrap(),
                broker.provision_device::<16>(id_b).unwrap(),
            )
        };

        // Device A claims domain1 (the dying one); device B claims
        // domain2 (survives).
        let live1 = space.dma_domain_object(domain_id).unwrap().broker_token();
        {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard
                .as_mut()
                .unwrap()
                .issue_dma_attachment(id_a, space.dma_domain_object(domain_id).unwrap(), live1)
                .expect("issue A->domain1");
        }
        let live2 = space.dma_domain_object(domain2_id).unwrap().broker_token();
        {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard
                .as_mut()
                .unwrap()
                .issue_dma_attachment(id_b, space.dma_domain_object(domain2_id).unwrap(), live2)
                .expect("issue B->domain2");
        }

        set_lifecycle(&mut space, domain_id, DmaDomainLifecycle::Quarantined);
        set_containment(&mut space, domain_id, true);
        space.revoke_cap_in_slot(root, 5).expect("revoke frees domain1");
        assert!(space.dma_domain_object(domain_id).is_none());

        // Device B's claim on the LIVE domain2 is untouched: a second
        // issuance for B still refuses, and A re-issues cleanly.
        let res_b = {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard
                .as_mut()
                .unwrap()
                .issue_dma_attachment(id_b, space.dma_domain_object(domain2_id).unwrap(), live2)
        };
        assert!(
            matches!(res_b, Err(BrokerError::ResourceAlreadyDelivered)),
            "a claim on a surviving domain must not be released, {res_b:?}"
        );
        let res_a = {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard.as_mut().unwrap().issue_dma_attachment(
                id_a,
                space.dma_domain_object(domain2_id).unwrap(),
                live2,
            )
        };
        assert!(
            res_a.is_ok(),
            "device A's claim died with domain1 — re-issuable, {res_a:?}"
        );

        let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
        let broker = guard.as_mut().unwrap();
        broker.release_provisioned(session_a);
        broker.release_provisioned(session_b);
    }

    /// Feature-mirror pin: the detach refusal is `UnsupportedBackend`
    /// under BOTH cfg polarities, and the message identifies which arm
    /// refused. On the default profile it is the missing backend; under
    /// `iommu-program` (the host feature mirror) the wired F-16 re-point
    /// backend runs and refuses at the no-covering-unit check (the host
    /// mirror never populates `SMOKE_MANAGER.units`) — this is the
    /// observable that the feature arm actually compiled and ran, not
    /// just that the suite stayed green.
    #[test]
    fn detach_refusal_identifies_the_refusing_arm() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        let handle = virtio_handle_for(BDF_COVERED);
        space
            .test_insert_cap(
                root,
                7,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");

        let live = space.dma_domain_object(domain_id).unwrap().broker_token();
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED)).unwrap(),
                DeviceAttachmentGeneration::new(live.generation().get()).unwrap(),
                DeviceAttachmentGeneration::initial(),
                live,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();

        let err = space
            .dma_domain_detach_device(root, 5, 7)
            .expect_err("detach is fail-closed under both polarities");
        let DmaDomainError::UnsupportedBackend(msg) = err else {
            panic!("detach must refuse UnsupportedBackend, {err:?}");
        };
        #[cfg(feature = "iommu-program")]
        assert!(
            msg.contains("no IOMMU unit covers"),
            "iommu-program arm: the re-point backend compiled and the no-covering-unit arm is the refuser, got {msg:?}"
        );
        #[cfg(not(feature = "iommu-program"))]
        assert!(
            msg.contains("programmable IOMMU backend"),
            "default arm: the missing backend is the refuser, got {msg:?}"
        );
    }
    /// SEC-16 end-to-end polarity chain:
    /// attach → bind-notify → fault → detach (refused) → fault.
    ///
    /// The detach attempt sits BETWEEN two faults so the
    /// repoint-before-mutation polarity is observable end-to-end. A
    /// detach that mutated before its re-point proof would drop the
    /// attachment record while the broker claim — and now the
    /// notification binding — still named it. Under BOTH cfg arms the
    /// detach refuses fail-closed (`no programmable IOMMU backend`
    /// default / `no IOMMU unit covers` under iommu-program),
    /// so the record, its epoch, and the binding must survive verbatim
    /// — and the second fault must still reach the SAME live
    /// notification instance.
    ///
    /// This is also the first host evidence of the production bind
    /// writer (SYS_DMA_DOMAIN_BIND_NOTIFICATION) feeding the
    /// generation-exact delivery path: the `notification` field is
    /// populated by `dma_domain_bind_notification`, not a test seam.
    #[test]
    fn attach_bind_fault_detach_fault_sequence_holds_polarity() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);

        // Attach: a broker-issued record bound to the live domain token
        // (the faithful issuer — `attached_devices` has no production
        // writer until the attach verb's IR gate lands).
        let handle = virtio_handle_for(BDF_COVERED);
        space
            .test_insert_cap(
                root,
                7,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");

        let id = DeviceId::Pci(PCI_COVERED);
        install_broker(&[id]);
        let session = {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard.as_mut().unwrap().provision_device::<16>(id).unwrap()
        };
        let live = space.dma_domain_object(domain_id).unwrap().broker_token();
        let attachment = {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            guard
                .as_mut()
                .unwrap()
                .issue_dma_attachment(id, space.dma_domain_object(domain_id).unwrap(), live)
                .expect("issue attachment to the live domain")
        };
        let epoch0 = attachment.attachment_epoch();
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(attachment)
            .unwrap();

        // Bind the fault sink via the PRODUCTION writer — syscall 67's
        // capability-space body.
        let notif_id = space.test_create_notification(root, 8).unwrap();
        space
            .dma_domain_bind_notification(root, 5, 8)
            .expect("bind succeeds");
        let bound = space.dma_domain_object(domain_id).unwrap().notification;
        assert_eq!(
            bound,
            space.test_handle_for(CapType::Notification, notif_id),
            "bind writes the live instance's generation-exact handle"
        );

        // Raise the budget so fault #1 lands in transient `Faulted`
        // rather than terminal `Quarantined` — the mid-sequence state.
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .quarantine_budget = 2;

        // Fault #1 → Faulted; the bound notification takes the word.
        space.dma_domain_process_fault(domain_id, 0xf1, 0x1000, 1);
        {
            let domain = space.dma_domain_object(domain_id).unwrap();
            assert_eq!(domain.lifecycle, DmaDomainLifecycle::Faulted);
            assert_eq!(domain.fault_count, 1);
        }
        assert_eq!(
            space.notification_mut(notif_id).unwrap().word,
            0xf1 | (domain_id << 32),
            "fault #1 signals through the production-bound handle"
        );

        // Detach: refused fail-closed under both cfg arms — and the
        // refusal is mutation-free: the attachment record, its epoch,
        // and the notification binding survive verbatim.
        let err = space
            .dma_domain_detach_device(root, 5, 7)
            .expect_err("detach is fail-closed under both polarities");
        assert!(
            matches!(err, DmaDomainError::UnsupportedBackend(_)),
            "{err:?}"
        );
        {
            let domain = space.dma_domain_object(domain_id).unwrap();
            assert_eq!(
                domain.attached_devices.len(),
                1,
                "the refused detach must not drop the attachment record"
            );
            assert_eq!(
                domain.attached_devices[0].attachment_epoch(),
                epoch0,
                "the refused detach must not touch the attachment epoch"
            );
            assert_eq!(
                domain.notification, bound,
                "the refused detach must not touch the notification binding"
            );
        }

        // The broker claim also survives — no re-arm after the refused
        // mutation.
        {
            let mut guard = crate::platform::wiring::PHASE2_BROKER.lock();
            let res = guard.as_mut().unwrap().issue_dma_attachment(
                id,
                space.dma_domain_object(domain_id).unwrap(),
                live,
            );
            assert!(
                matches!(res, Err(BrokerError::ResourceAlreadyDelivered)),
                "the refused detach must not re-arm issuance, {res:?}"
            );
            // The session's only remaining role is Drop-bomb discipline;
            // release it BEFORE the asserts below so a failing assertion
            // cannot turn unwind into a process-killing double panic
            // (DropBomb::drop panics if a session is dropped un-revoked).
            guard.as_mut().unwrap().release_provisioned(session);
        }

        // Fault #2 → Quarantined (budget hit); the SAME live binding is
        // re-signaled — the refusal never severed the fault surface.
        // `Notification::signal` is bitwise-OR (pending-signal semantics):
        // the word accumulates both fault deliveries, so the observable
        // is (0xf1 | 0xf2) = 0xf3 in the reason bits.
        space.dma_domain_process_fault(domain_id, 0xf2, 0x2000, 1);
        {
            let domain = space.dma_domain_object(domain_id).unwrap();
            assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
            assert_eq!(domain.fault_count, 2);
        }
        assert_eq!(
            space.notification_mut(notif_id).unwrap().word,
            0xf3 | (domain_id << 32),
            "fault #2 still reaches the live binding after the refused detach \r
             (signal words accumulate bitwise-OR: 0xf1 | 0xf2 = 0xf3)"
        );
    }

    /// Source gate: syscall 67 dispatches to the capability-space bind
    /// body — it must never fall through to the reserved stub, and the
    /// argument order (RDI = domain cptr, RSI = notification cptr) is
    /// pinned so a future refactor cannot silently swap the caps.
    #[test]
    fn bind_notification_dispatch_is_wired() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .expect("syscall/mod.rs readable");
        let flat: String = src.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat.contains("SYS_DMA_DOMAIN_BIND_NOTIFICATION=>{"),
            "syscall 67 has its own dispatch arm"
        );
        assert!(
            flat.contains("dma_domain_bind_notification(caller_root,frame.rdi,frame.rsi)"),
            "RDI = domain cptr, RSI = notification cptr"
        );
        // Verbs 68/69 are now dispatched arms (contract §5 amendment):
        // no reserved stub may remain for either constant, each arm has
        // its own match target, and the register convention is pinned
        // (68: RDI=domain, RSI=iova, RDX=len; 69: RDI=device only).
        assert!(
            !flat.contains("SYS_DMA_RESERVED_68") && !flat.contains("SYS_DMA_RESERVED_69"),
            "68/69 are implemented verbs — no RESERVED_* stubs remain"
        );
        assert!(
            flat.contains("SYS_DMA_DOMAIN_INVALIDATE=>{"),
            "syscall 68 has its own dispatch arm"
        );
        assert!(
            flat.contains(
                "dma_domain_invalidate(caller_root,frame.rdi,frame.rsi,frame.rdx)"
            ),
            "verb 68: RDI = domain cptr, RSI = iova, RDX = len"
        );
        assert!(
            flat.contains("SYS_DMA_DEVICE_QUIESCE=>{"),
            "syscall 69 has its own dispatch arm"
        );
        assert!(
            flat.contains("dma_device_quiesce(caller_root,frame.rdi)"),
            "verb 69: RDI = device cptr"
        );
    }

    // ── SEC-16-G: verb 68 `SYS_DMA_DOMAIN_INVALIDATE` — gates + proof ────

    /// Helper: install the live-scoped attachment record for `BDF_COVERED`
    /// on `domain_id` (same token shape the detach tests seed).
    fn seed_live_attachment(space: &mut CapabilitySpace, domain_id: u64, epoch: u64) {
        let attachment_id =
            DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED)).unwrap();
        let token = space.dma_domain_object(domain_id).unwrap().broker_token();
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                attachment_id,
                DeviceAttachmentGeneration::new(token.generation().get()).unwrap(),
                DeviceAttachmentGeneration::new(epoch).unwrap(),
                token,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();
    }

    /// Helper: register `BDF_COVERED` and install its VirtioDevice cap at
    /// `slot` with the given rights.
    fn make_device_cap(space: &mut CapabilitySpace, root: u64, slot: usize, rights: CapRights) -> u64 {
        let handle = virtio_handle_for(BDF_COVERED);
        space
            .test_insert_cap(
                root,
                slot,
                Capability::new(CapType::VirtioDevice, rights, handle),
            )
            .expect("device cap");
        handle
    }

    /// Wrong-generation rejection: a domain cap minted for a dead epoch
    /// resolves NOTHING — the stale `object_gen` fails
    /// `cap_names_live_object` before the verb's gates ever run. The
    /// domain's `iommu_domain` seeding survives untouched and no
    /// invalidation reaches the backend surface.
    #[test]
    fn invalidate_refuses_stale_generation_domain_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, dom_gen) = make_domain(&mut space, root, 5);

        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .iommu_domain = Some(9);
        // Recycle the registry epoch out from under the installed cap.
        space.test_set_dma_domain_generation(domain_id, dom_gen.wrapping_add(1));

        let err = space
            .dma_domain_invalidate(root, 5, 0x10000, 0x1000)
            .expect_err("stale-generation domain cap must refuse");
        assert!(
            matches!(err, DmaDomainError::CapSpace(_)),
            "generation-inexact resolution is a CapSpace refusal, {err:?}"
        );
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().iommu_domain,
            Some(9),
            "a refused invalidate mutates nothing"
        );
    }

    /// Range gates run before the materialized-domain check and before
    /// any backend call: unaligned iova, zero len, unaligned len, and an
    /// overflowing end are each `InvalidArgument`.
    #[test]
    fn invalidate_range_gates_fire_before_backend() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .iommu_domain = Some(9);

        for (iova, len, why) in [
            (0x10001u64, 0x1000u64, "unaligned iova"),
            (0x10000, 0, "zero len"),
            (0x10000, 0x800, "unaligned len"),
            (u64::MAX & !0xFFFu64, 0x2000, "overflowing end"),
        ] {
            let err = space
                .dma_domain_invalidate(root, 5, iova, len)
                .expect_err(why);
            assert!(
                matches!(err, DmaDomainError::InvalidArgument(_)),
                "{why}: {err:?}"
            );
        }
        // Missing WRITE right is a typed authority refusal, not an
        // argument failure.
        let (mut space2, root2) = fresh_space();
        let (domain_id2, _g2) = make_domain(&mut space2, root2, 5);
        space2
            .dma_domain_object_mut(domain_id2)
            .unwrap()
            .iommu_domain = Some(9);
        // Install a READ-only domain cap at slot 6 (slot 5 stays the
        // ALL-rights mint — the verb must refuse through the weak cap).
        let handle = space2
            .test_handle_for(CapType::DmaDomain, domain_id2)
            .unwrap();
        space2
            .test_insert_cap(
                root2,
                6,
                Capability::for_object(CapType::DmaDomain, CapRights::READ, handle),
            )
            .unwrap();
        let err = space2
            .dma_domain_invalidate(root2, 6, 0x10000, 0x1000)
            .expect_err("READ-only domain cap must refuse invalidate");
        assert!(matches!(err, DmaDomainError::NoAuthority), "{err:?}");
    }

    /// A domain that never attached a device holds no materialized IOMMU
    /// domain — the verb refuses `InvalidState` rather than touching a
    /// domain-0 default surface.
    #[test]
    fn invalidate_refuses_without_materialized_iommu_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (_domain_id, _gen) = make_domain(&mut space, root, 5);
        let err = space
            .dma_domain_invalidate(root, 5, 0x10000, 0x1000)
            .expect_err("no materialized IOMMU domain must refuse");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
    }

    /// Fail-closed parity across both feature arms: a materialized domain
    /// with no covering backend (no `iommu-program`, or a facade with no
    /// seeded units) refuses `UnsupportedBackend` — never a silent
    /// bookkeeping-only success.
    #[test]
    fn invalidate_without_covering_unit_fails_closed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(feature = "iommu-program")]
        {
            *crate::iommu::MODEL.lock().unwrap() = None;
        }
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .iommu_domain = Some(9);
        let err = space
            .dma_domain_invalidate(root, 5, 0x10000, 0x1000)
            .expect_err("no covering unit must refuse");
        assert!(
            matches!(err, DmaDomainError::UnsupportedBackend(_)),
            "{err:?}"
        );
    }

    /// Happy path under the seeded model: a GuestCandidate + bound
    /// authority domain invalidates domain-scoped — the recorded op is
    /// exactly `(did, iova, len)`; the domain's records are untouched
    /// (the verb mutates nothing by construction).
    #[cfg(feature = "iommu-program")]
    #[test]
    fn invalidate_records_domain_scoped_op_on_proven_path() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        *crate::iommu::MODEL.lock().unwrap() = Some(crate::iommu::FacadeModel {
            units_present: true,
            domains: vec![(9, true, true)],
            ..Default::default()
        });
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .iommu_domain = Some(9);
        space
            .dma_domain_invalidate(root, 5, 0x20000, 0x4000)
            .expect("GuestCandidate + bound authority invalidates");
        {
            let model = crate::iommu::MODEL.lock().unwrap();
            let model = model.as_ref().unwrap();
            assert_eq!(model.invalidations, vec![(9u16, 0x20000u64, 0x4000u64)]);
        }
        *crate::iommu::MODEL.lock().unwrap() = None;
    }

    /// Denied iommu-side states refuse typed — not GuestCandidate and
    /// missing authority both map through `PermissionDenied` to
    /// `InvalidState`, and NOTHING is recorded.
    #[cfg(feature = "iommu-program")]
    #[test]
    fn invalidate_refuses_unproven_iommu_states() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        *crate::iommu::MODEL.lock().unwrap() = Some(crate::iommu::FacadeModel {
            units_present: true,
            domains: vec![(9, false, true), (10, true, false)],
            ..Default::default()
        });
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .iommu_domain = Some(9);
        let err = space
            .dma_domain_invalidate(root, 5, 0x10000, 0x1000)
            .expect_err("non-GuestCandidate refuses");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .iommu_domain = Some(10);
        let err = space
            .dma_domain_invalidate(root, 5, 0x10000, 0x1000)
            .expect_err("unbound authority refuses");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
        {
            let model = crate::iommu::MODEL.lock().unwrap();
            assert!(
                model.as_ref().unwrap().invalidations.is_empty(),
                "a refused invalidate records nothing on the backend surface"
            );
        }
        *crate::iommu::MODEL.lock().unwrap() = None;
    }

    // ── SEC-16-H: verb 69 `SYS_DMA_DEVICE_QUIESCE` — gates + proof ──────

    /// `WRITE` is mandatory: a READ-only device cap is a typed
    /// `NoAuthority` refusal before the attachment gate.
    #[test]
    fn quiesce_requires_write_right() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        seed_live_attachment(&mut space, domain_id, 7);
        make_device_cap(&mut space, root, 7, CapRights::READ);
        let err = space
            .dma_device_quiesce(root, 7)
            .expect_err("READ-only device cap must refuse quiesce");
        assert!(matches!(err, DmaDomainError::NoAuthority), "{err:?}");
    }

    /// No live attachment record anywhere → `InvalidState`; the device's
    /// armed queue survives untouched.
    #[test]
    fn quiesce_requires_live_attachment_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let handle = make_device_cap(&mut space, root, 7, CapRights::WRITE);
        crate::virtio::handoff::mark_queue_armed(handle, 0, 128, 0x40).unwrap();
        let err = space
            .dma_device_quiesce(root, 7)
            .expect_err("no attachment record must refuse");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
        let armed = crate::virtio::handoff::with_entry(handle, |e| e.queues[0].is_some());
        assert_eq!(armed, Some(true), "a refused quiesce keeps the armed queue");
    }

    /// Generation-scope on the attachment record: a token minted against
    /// a dead domain epoch (broker token != the domain's live token)
    /// cannot prove quiescence — same scope rule as detach.
    #[test]
    fn quiesce_refuses_attachment_on_dead_domain_epoch() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        // Forge a record whose domain token is NOT the live broker token:
        // mint a second domain, take its token, and record it on the
        // first domain (the scope then matches neither).
        let (other_id, _gen2) = make_domain(&mut space, root, 6);
        let foreign_token = space.dma_domain_object(other_id).unwrap().broker_token();
        let attachment_id =
            DeviceAttachmentId::from_device_id(DeviceId::Pci(PCI_COVERED)).unwrap();
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(DeviceAttachmentToken::new(
                attachment_id,
                DeviceAttachmentGeneration::new(foreign_token.generation().get()).unwrap(),
                DeviceAttachmentGeneration::initial(),
                foreign_token,
                DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();
        make_device_cap(&mut space, root, 7, CapRights::WRITE);
        let err = space
            .dma_device_quiesce(root, 7)
            .expect_err("dead-epoch attachment must refuse");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
    }

    /// Happy path on the software model (no `iommu-program`): the
    /// transport-stop / event-drain arms are vacuous (no IOMMU event
    /// surface exists) — the armed-queue table clears, while the
    /// attachment record and the live DMA window stay authoritative.
    /// In-flight DMA window interaction: the window record is NOT
    /// quiesce's to retire — unmap/revoke own it.
    #[cfg(not(feature = "iommu-program"))]
    #[test]
    fn quiesce_clears_armed_queues_keeps_attachment_and_window() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        seed_live_attachment(&mut space, domain_id, 7);
        let handle = make_device_cap(&mut space, root, 7, CapRights::WRITE);
        crate::virtio::handoff::mark_queue_armed(handle, 0, 128, 0x40).unwrap();
        crate::virtio::handoff::record_window(
            handle,
            crate::virtio::handoff::DmaWindow {
                iova: 0x4000,
                hpa: 0x8000,
                len: 0x1000,
            },
        )
        .unwrap();

        space
            .dma_device_quiesce(root, 7)
            .expect("live attachment + software-model stop succeeds");

        let entry = crate::virtio::handoff::with_entry(handle, |e| {
            (e.queues[0].is_some(), e.window.is_some(), e.active)
        })
        .unwrap();
        assert_eq!(entry.0, false, "armed queue drained after the proof");
        assert!(entry.1, "in-flight window record survives quiesce");
        assert!(entry.2, "device stays active — detach owns teardown");
        assert_eq!(
            space
                .dma_domain_object(domain_id)
                .unwrap()
                .attached_devices
                .len(),
            1,
            "attachment record survives — detach retires it"
        );

        // Idempotent: a second quiesce re-runs the proofs and clears
        // nothing more.
        space
            .dma_device_quiesce(root, 7)
            .expect("quiesce is idempotent");
    }

    /// Happy path under the seeded IOMMU model: pending fault records
    /// (including one naming this device's requester id) are consumed by
    /// the drain BEFORE the armed-queue table clears.
    #[cfg(feature = "iommu-program")]
    #[test]
    fn quiesce_drains_iommu_events_then_clears_queues() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // devid for BDF (0,0,4,0): bus<<8 | dev<<3 | fn = 0x20.
        *crate::iommu::MODEL.lock().unwrap() = Some(crate::iommu::FacadeModel {
            units_present: true,
            pending_events: vec![0x20, 0x99],
            ..Default::default()
        });
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        seed_live_attachment(&mut space, domain_id, 7);
        let handle = make_device_cap(&mut space, root, 7, CapRights::WRITE);
        crate::virtio::handoff::mark_queue_armed(handle, 0, 128, 0x40).unwrap();

        space
            .dma_device_quiesce(root, 7)
            .expect("live attachment + seeded units succeeds");
        {
            let model = crate::iommu::MODEL.lock().unwrap();
            assert!(
                model.as_ref().unwrap().pending_events.is_empty(),
                "event drain consumes every pending record"
            );
        }
        let armed = crate::virtio::handoff::with_entry(handle, |e| e.queues[0].is_some());
        assert_eq!(armed, Some(false), "queue cleared only after the drain");
        *crate::iommu::MODEL.lock().unwrap() = None;
    }

    /// Bounded-drain expiry is fail-closed: a timed-out event drain
    /// refuses `UnsupportedBackend` and NOTHING mutates — armed queue,
    /// attachment record, and window all survive as evidence.
    #[cfg(feature = "iommu-program")]
    #[test]
    fn quiesce_fails_closed_when_event_drain_times_out() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        *crate::iommu::MODEL.lock().unwrap() = Some(crate::iommu::FacadeModel {
            units_present: true,
            pending_events: vec![0x20],
            drain_times_out: true,
            ..Default::default()
        });
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        seed_live_attachment(&mut space, domain_id, 7);
        let handle = make_device_cap(&mut space, root, 7, CapRights::WRITE);
        crate::virtio::handoff::mark_queue_armed(handle, 0, 128, 0x40).unwrap();

        let err = space
            .dma_device_quiesce(root, 7)
            .expect_err("timed-out drain must refuse");
        assert!(
            matches!(err, DmaDomainError::UnsupportedBackend(_)),
            "{err:?}"
        );
        let armed = crate::virtio::handoff::with_entry(handle, |e| e.queues[0].is_some());
        assert_eq!(armed, Some(true), "refused quiesce keeps the armed queue");
        assert_eq!(
            space
                .dma_domain_object(domain_id)
                .unwrap()
                .attached_devices
                .len(),
            1,
            "refused quiesce keeps the attachment record"
        );
        *crate::iommu::MODEL.lock().unwrap() = None;
    }

    /// Polarity pin: after a successful detach the attachment record is
    /// gone, so verb 69 refuses `InvalidState` — detach without a
    /// preceding 69 stays lawful (the documented weaker order), but the
    /// device-side proof cannot run against a retired binding.
    #[cfg(feature = "iommu-program")]
    #[test]
    fn detach_then_quiesce_refuses_no_live_attachment() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        *crate::iommu::MODEL.lock().unwrap() = Some(crate::iommu::FacadeModel {
            units_present: true,
            ..Default::default()
        });
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        seed_live_attachment(&mut space, domain_id, 7);
        // Detach needs READ on the device cap; quiesce needs WRITE —
        // install a READ|WRITE cap to serve both.
        make_device_cap(
            &mut space,
            root,
            7,
            CapRights::RW,
        );
        space
            .dma_domain_detach_device(root, 5, 7)
            .expect("detach with seeded unit succeeds");
        let err = space
            .dma_device_quiesce(root, 7)
            .expect_err("post-detach quiesce has no live record");
        assert!(matches!(err, DmaDomainError::InvalidState(_)), "{err:?}");
        *crate::iommu::MODEL.lock().unwrap() = None;
    }

    /// Full contract sequence under the seeded model:
    ///   bind-notification → 68 invalidate → 69 quiesce → 65 detach.
    /// Every proof lands in order and the observables are pinned:
    /// notification bound (generation-exact), the domain-scoped
    /// invalidation recorded, the event drain consumed, the armed queue
    /// cleared, then the attachment record retired by detach.
    #[cfg(feature = "iommu-program")]
    #[test]
    fn bind_invalidate_quiesce_detach_chain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        *crate::iommu::MODEL.lock().unwrap() = Some(crate::iommu::FacadeModel {
            units_present: true,
            domains: vec![(9, true, true)],
            pending_events: vec![0x20],
            ..Default::default()
        });
        let (mut space, root) = fresh_space();
        let (domain_id, _gen) = make_domain(&mut space, root, 5);
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .iommu_domain = Some(9);
        let notif_id = space.test_create_notification(root, 8).unwrap();
        let binding = space.test_handle_for(CapType::Notification, notif_id);
        seed_live_attachment(&mut space, domain_id, 7);
        let handle = make_device_cap(
            &mut space,
            root,
            7,
            CapRights::RW,
        );
        crate::virtio::handoff::mark_queue_armed(handle, 0, 128, 0x40).unwrap();

        // 67 → 68 → 69 → 65.
        space
            .dma_domain_bind_notification(root, 5, 8)
            .expect("bind notification");
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().notification,
            binding
        );
        space
            .dma_domain_invalidate(root, 5, 0x20000, 0x4000)
            .expect("domain-scoped invalidate");
        space
            .dma_device_quiesce(root, 7)
            .expect("device quiesce after proofs");
        space
            .dma_domain_detach_device(root, 5, 7)
            .expect("detach after quiesce");

        {
            let model = crate::iommu::MODEL.lock().unwrap();
            let model = model.as_ref().unwrap();
            assert_eq!(model.invalidations, vec![(9u16, 0x20000u64, 0x4000u64)]);
            assert!(model.pending_events.is_empty(), "event log drained");
            assert_eq!(model.detachments, vec![(0u8, 4u8, 0u8)]);
        }
        assert!(
            space
                .dma_domain_object(domain_id)
                .unwrap()
                .attached_devices
                .is_empty(),
            "detach retires the attachment record after quiesce"
        );
        *crate::iommu::MODEL.lock().unwrap() = None;
    }
}
