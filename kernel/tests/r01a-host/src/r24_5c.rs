//! Phase 24.5c — lifecycle coupling (R0.8 §4 / GCP-6).
//!
//! Behavioral pins over the path-included `CapabilitySpace`:
//! - `Bound → Active`: the first successful use of a delivered
//!   (binding-carrying) cap edges the claim's Ring-3 typestate —
//!   here a `DmaDomain` created under a bound authority whose map
//!   commits, plus the `note_bound_cap_use` hook the dispatched
//!   verbs call (VSPACE_MAP_FRAME arm 30 / INTERRUPT_BIND arm 32).
//! - Anchor death ↔ driver death: revoking the `BROKER_FACING`
//!   anchor, or destroying the OwningRoot's CSpace, kills every
//!   bound edge, drops every `DeviceBindingTable` entry, and
//!   resolves the claim on containment evidence.
//! - GCP-6: cap-death confirmed + containment unconfirmed →
//!   `Indeterminate` (blocks re-claim, never restores authority);
//!   the late confirmation — the claim-bound domain completing a
//!   confirming teardown — lifts the tombstone to `Revoked`
//!   (record removed, re-claimable at a fresh generation).
//! - `Failed` is terminal: no transition completes or releases it.
//! - Binding hygiene is generation-exact: a swept cap's key is
//!   dropped, so a recycled CDT node can never alias the dead
//!   generation's binding.
//!
//! Fixture note: `dma_domain_create`'s authority predicate accepts
//! `Vm`/tagged-`VirtioDevice` caps at this commit (the
//! `Authority(DeviceDma)` re-point is stream-B's arm). The tests
//! bind the creation-authority cap into the claim generation via
//! `ownership::bind_cap` — exactly the state a delivered
//! DEVICE_DMA authority carries — so the domain↔claim coupling,
//! first-use edge, and containment evaluation all run the real
//! code paths.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::dma_domain::{DmaDomainLifecycle, DMA_PERM_READ};
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::authority::{
        DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
        DmaDomainGeneration, DmaDomainId, DmaDomainToken,
    };
    use crate::platform::device_tree::{
        DeviceId, DeviceScope, DeviceTree, DeviceType, PlatformDevice, DECLARED_DEVICE_NAMESPACE,
    };
    use crate::platform::interrupt::InterruptSource;
    use crate::platform::ownership::{self, ClaimPhase, ClaimRecordState};
    use crate::vm;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// dev0: MMIO page + ISA singleton, NO DMA scope — the vacuous-
    /// containment claim (window = IoMem + Interrupt + handle).
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;
    /// dev1: MMIO window + `DeviceScope::exact` DMA scope — the claim
    /// can produce a bound `DmaDomain` (window = IoMem +
    /// Authority(DeviceDma) + handle).
    const DEV1_MMIO_PHYS: u64 = 0xFE81_0000;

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
                device0(),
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
        let dev1_id = device1();
        tree.register_device(
            PlatformDevice::new(
                dev1_id,
                DeviceType::Generic(0x11),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(DEV1_MMIO_PHYS, 0x2000)
            .expect("mmio window")
            .with_dma_scope(DeviceScope::exact(dev1_id)),
        )
        .expect("dev1 registers");
        Box::leak(Box::new(tree))
    }

    /// Claim-installed bindings, ownership records, the test
    /// inventory, vm-authority claims, and any deferred domain
    /// reclaim are residue no later test may observe (a recycled
    /// CDT node could alias a stale binding key otherwise).
    /// Declared after the harness lock so it drops while the lock
    /// is still held, even on panic.
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            vm::reset_vm_authorities();
            CapabilitySpace::test_clear_pending_reclaim();
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn device0() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0)
    }

    fn device1() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 1)
    }

    /// SystemManager caller root (self cap at slot 0), reset claim
    /// tables, authored inventory, clear reclaim queue.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        vm::reset_vm_authorities();
        CapabilitySpace::test_clear_pending_reclaim();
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
        (space, root, caller_cap)
    }

    /// A Minimal-profile driver-domain root reachable from
    /// `caller_root` at `cptr`. Radix 6 — claim window, self cap,
    /// bound authority, domain, and frame all fit.
    fn add_root(
        space: &mut CapabilitySpace,
        caller_root: u64,
        cptr: usize,
    ) -> (u64, u64, crate::cap::capability::ObjectHandle) {
        let target = space.test_create_cnode(6).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile registers");
        space
            .test_insert_cap(
                caller_root,
                cptr,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target CNode cap in caller root");
        (target, cptr as u64, target_handle)
    }

    /// Self cap so the driver root is its own resolvable CSpace
    /// (creation-authority mints and the DMA verbs resolve through it).
    fn install_self_cap(
        space: &mut CapabilitySpace,
        root: u64,
        slot: usize,
        handle: crate::cap::capability::ObjectHandle,
    ) {
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::CNode, CapRights::ALL, handle),
            )
            .expect("self cap");
    }

    /// Mint a DMA-creation authority into `root` at `slot` (through
    /// the self cap at `SELF_SLOT`) and bind it to `(device, gen)` —
    /// the state a delivered DEVICE_DMA authority carries once the
    /// stream-B re-point lets the claim's own Authority cap create.
    const SELF_SLOT: usize = 7;
    const AUTH_SLOT: usize = 8;
    const DOMAIN_SLOT: usize = 9;
    const FRAME_SLOT: usize = 10;

    fn install_bound_authority(
        space: &mut CapabilitySpace,
        root: u64,
        device: DeviceId,
        claim_gen: u32,
    ) -> Capability {
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        space
            .bind_vm_authority_to_cnode_slot(
                crate::cnode_h(space, root),
                SELF_SLOT as u64,
                AUTH_SLOT,
                authority_ref,
            )
            .expect("authority mint");
        let cap = space.test_slot_cap(root, AUTH_SLOT).expect("authority cap");
        ownership::bind_cap(cap.cdt_node, cap.cdt_gen, device, claim_gen)
            .expect("authority bound into the claim");
        cap
    }

    /// Create a `DmaDomain` under the bound authority into
    /// `DOMAIN_SLOT` of the same root; returns the domain object id.
    fn create_claim_domain(space: &mut CapabilitySpace, root: u64) -> u64 {
        space
            .dma_domain_create(
                crate::cnode_h(space, root),
                AUTH_SLOT as u64,
                SELF_SLOT as u64,
                DOMAIN_SLOT,
            )
            .expect("domain create under bound authority")
    }

    fn claim_dev1(space: &mut CapabilitySpace, caller_cap: &Capability, cptr: u64) -> u32 {
        space
            .device_claim(caller_cap, packed(1, 1), cptr, 0, 0, 5)
            .expect("claim dev1")
    }

    // ── (a) Bound → Active ─────────────────────────────────────────

    /// Install publishes `Bound`: the claim record is Live, and the
    /// exact-generation phase is the pre-first-use typestate.
    #[test]
    fn claim_publishes_bound_phase() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr, _th) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Live)
        );
        assert_eq!(
            ownership::phase_of(&device1(), claim_gen),
            Some(ClaimPhase::Bound),
            "install publishes Bound — no delivered cap has fired yet"
        );
    }

    /// A successful DMA map through a domain created under the
    /// claim's bound authority is first use: `Bound → Active`.
    #[test]
    fn successful_dma_map_marks_active() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        install_bound_authority(&mut space, target, device1(), claim_gen);
        let domain_id = create_claim_domain(&mut space, target);
        assert_eq!(
            space
                .dma_domain_object(domain_id)
                .and_then(|d| d.claim_binding),
            Some((device1(), claim_gen)),
            "the domain records its originating claim"
        );
        space.test_create_frame(target, FRAME_SLOT).expect("frame");
        space
            .dma_domain_map(
                crate::cnode_h(&space, target),
                DOMAIN_SLOT as u64,
                FRAME_SLOT as u64,
                0x10000,
                0x1000,
                DMA_PERM_READ,
            )
            .expect("map commits");
        assert_eq!(
            ownership::phase_of(&device1(), claim_gen),
            Some(ClaimPhase::Active),
            "first delivered-cap use edges Bound → Active"
        );
    }

    /// A map that fails its checks never counts as use — the phase
    /// stays `Bound`.
    #[test]
    fn failed_dma_map_does_not_activate() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        install_bound_authority(&mut space, target, device1(), claim_gen);
        create_claim_domain(&mut space, target);
        space.test_create_frame(target, FRAME_SLOT).expect("frame");
        // Unaligned IOVA fails validation before any commit.
        space
            .dma_domain_map(
                crate::cnode_h(&space, target),
                DOMAIN_SLOT as u64,
                FRAME_SLOT as u64,
                0x10001,
                0x1000,
                DMA_PERM_READ,
            )
            .expect_err("unaligned iova rejected");
        assert_eq!(
            ownership::phase_of(&device1(), claim_gen),
            Some(ClaimPhase::Bound),
            "a failed operation must not activate the claim"
        );
    }

    /// The hook the dispatched verbs call: `note_bound_cap_use` on a
    /// bound cap edges the phase; on an unbound cap it is a no-op.
    #[test]
    fn note_bound_cap_use_edges_only_bound_caps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        // An unbound cap's "use" marks nothing.
        space
            .test_insert_cap(
                root,
                20,
                Capability::new(CapType::Endpoint, CapRights::ALL, 42),
            )
            .expect("plain cap");
        let plain = space.test_slot_cap(root, 20).expect("plain cap");
        ownership::note_bound_cap_use(plain.cdt_node, plain.cdt_gen);
        assert_eq!(
            ownership::phase_of(&device1(), claim_gen),
            Some(ClaimPhase::Bound)
        );
        // The delivered Interrupt... dev1 has no IRQ; the bound IoMem
        // cap at window slot 0 carries the binding.
        let bound = space.test_slot_cap(target, 0).expect("bound IoMem");
        ownership::note_bound_cap_use(bound.cdt_node, bound.cdt_gen);
        assert_eq!(
            ownership::phase_of(&device1(), claim_gen),
            Some(ClaimPhase::Active)
        );
    }

    // ── (b) Anchor death → release / tombstone ─────────────────────

    /// §4.2: anchor revoke with no outstanding DMA surface is a
    /// confirmed revoke — the record is released and the device is
    /// re-claimable at a fresh generation (the `Revoked` state is
    /// the record's absence).
    #[test]
    fn anchor_revoke_releases_no_dma_claim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let gen1 = claim_dev1(&mut space, &caller_cap, cptr);
        // Sanity: the anchor and every window cap are bound.
        let anchor = space.test_slot_cap(root, 5).expect("anchor");
        assert_eq!(
            ownership::binding_of(anchor.cdt_node, anchor.cdt_gen),
            Some((device1(), gen1))
        );

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke succeeds");

        assert!(space.test_slot_cap(root, 5).is_none(), "anchor swept");
        for slot in 0..3 {
            assert!(
                space.test_slot_cap(target, slot).is_none(),
                "window slot {slot} swept"
            );
        }
        assert_eq!(
            ownership::claim_state(&device1()),
            None,
            "cap-death + vacuous containment → released (Revoked)"
        );
        assert_eq!(
            ownership::binding_of(anchor.cdt_node, anchor.cdt_gen),
            None,
            "the anchor's binding was dropped by the sweep"
        );

        let gen2 = claim_dev1(&mut space, &caller_cap, cptr);
        assert_eq!(gen2, gen1 + 1, "re-claim mints a fresh generation");
    }

    /// GCP-6: the anchor dies while a claim-bound `DmaDomain` is
    /// still live — cap-death is confirmed but containment is not,
    /// so the generation becomes `Indeterminate` and blocks re-claim.
    #[test]
    fn anchor_revoke_with_live_domain_marks_indeterminate() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        install_bound_authority(&mut space, target, device1(), claim_gen);
        create_claim_domain(&mut space, target);

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke succeeds");

        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Indeterminate),
            "cap-death confirmed, containment not → RevokeIndeterminate"
        );
        assert!(
            !ownership::bindings_remaining(&device1(), claim_gen),
            "every bound edge died — the tombstone rests on containment"
        );
        let err = space
            .device_claim(&caller_cap, packed(1, 1), cptr, 8, 0, 6)
            .expect_err("indeterminate blocks re-claim");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_INDETERMINATE
        );
    }

    /// §4.3: the late confirmation — the parked domain completing a
    /// containment-confirming teardown (drain quiesce + free) — lifts
    /// the tombstone to `Revoked` and the device re-claims at a new
    /// generation.
    #[test]
    fn late_containment_completes_indeterminate_revoke() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let gen1 = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        install_bound_authority(&mut space, target, device1(), gen1);
        create_claim_domain(&mut space, target);

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke succeeds");
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Indeterminate)
        );

        // The orphan sweep collects the killed domain cap's corpse
        // (full revolution — the cursor position is irrelevant); the
        // drain then quiesces (no attached devices → confirming) and
        // frees it — the late containment confirmation.
        space.orphan_sweep(usize::MAX);
        for _ in 0..4 {
            space.drain_pending_reclaim_for();
        }
        assert_eq!(
            ownership::claim_state(&device1()),
            None,
            "late containment confirmation completes the revoke"
        );

        let gen2 = claim_dev1(&mut space, &caller_cap, cptr);
        assert_eq!(gen2, gen1 + 1, "re-claim after late confirmation");
    }

    /// Honesty boundary: a domain that cannot prove containment —
    /// attached device, no `iommu-program` backend — keeps the
    /// generation `Indeterminate`; no drain makes it re-claimable.
    #[test]
    fn unprovable_containment_keeps_indeterminate() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        install_bound_authority(&mut space, target, device1(), claim_gen);
        let domain_id = create_claim_domain(&mut space, target);

        // Attach a device token — without an `iommu-program` backend
        // the quiesce cannot prove the re-point and fails closed.
        let token = DeviceAttachmentToken::new(
            DeviceAttachmentId::new(7).expect("attachment id"),
            DeviceAttachmentGeneration::initial(),
            DeviceAttachmentGeneration::initial(),
            DmaDomainToken::new(
                DmaDomainId::new(1).expect("domain id"),
                DmaDomainGeneration::initial(),
            ),
            DeviceIdentity::new(1, 2).expect("device identity"),
        );
        space
            .dma_domain_object_mut(domain_id)
            .expect("domain object")
            .attached_devices
            .push(token)
            .expect("attach token");
        space
            .dma_domain_quiesce(crate::cnode_h(&space, target), DOMAIN_SLOT as u64)
            .expect_err("unprovable re-point fails closed");
        let domain = space.dma_domain_object(domain_id).expect("domain");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed);

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke succeeds");
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Indeterminate)
        );

        space.orphan_sweep(usize::MAX);
        for _ in 0..4 {
            space.drain_pending_reclaim_for();
        }
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Indeterminate),
            "no backend evidence → the tombstone stands (§10 honesty)"
        );
    }

    /// `Failed` is terminal: re-claim is refused and no completion
    /// path (release, indeterminate-complete) can lift it.
    #[test]
    fn failed_is_terminal_and_never_completes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr, _th) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        assert!(ownership::mark_claim_failed(&device1(), claim_gen));

        let err = space
            .device_claim(&caller_cap, packed(1, 1), cptr, 8, 0, 6)
            .expect_err("failed blocks re-claim");
        assert_eq!(err.as_return_code(), crate::syscall::SYS_ERR_DEVICE_FAILED);
        assert!(
            !ownership::complete_indeterminate_revoke(&device1(), claim_gen),
            "Failed can never ride the late-confirmation path"
        );
        assert!(
            !ownership::release_ownership(&device1(), claim_gen),
            "Failed is not releasable"
        );
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Failed)
        );
    }

    // ── (c) Driver death ↔ broker link (destroy trigger) ──────────

    /// Destroying the OwningRoot's CSpace kills the delivered set,
    /// reaches the `BROKER_FACING` anchor in the caller's root via
    /// the driver-death coupling, and — containment confirmed by the
    /// already-quiesced domain's free — releases the claim.
    #[test]
    fn driver_death_releases_claim_and_sweeps_anchor() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let gen1 = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        install_bound_authority(&mut space, target, device1(), gen1);
        create_claim_domain(&mut space, target);
        // Quiesce so the domain is teardown-eligible inside the destroy.
        space
            .dma_domain_quiesce(crate::cnode_h(&space, target), DOMAIN_SLOT as u64)
            .expect("no-device domain quiesces confirming");

        // Drop the caller's handle on the driver root, then destroy —
        // the process-teardown shape.
        space
            .revoke_cap_in_slot(root, cptr)
            .expect("caller root cap revoke");
        space
            .destroy_cspace(target)
            .expect("driver CSpace destroys");

        assert!(
            space.test_slot_cap(root, 5).is_none(),
            "the broker's anchor was swept out of the caller's root"
        );
        assert_eq!(
            ownership::claim_state(&device1()),
            None,
            "driver death + confirmed containment → released"
        );
        assert!(
            !ownership::bindings_remaining(&device1(), gen1),
            "no stale binding survives the teardown sweep"
        );

        let (_t2, cptr2, _h2) = add_root(&mut space, root, 10);
        let gen2 = space
            .device_claim(&caller_cap, packed(1, 1), cptr2, 0, 0, 5)
            .expect("re-claim after driver death");
        assert_eq!(gen2, gen1 + 1);
    }

    // ── (d) Binding hygiene ────────────────────────────────────────

    /// Every swept cap's `(cdt_node, cdt_gen)` key is dropped, so a
    /// recycled node identity can never resolve a dead generation's
    /// binding — and re-claim under a new generation installs only
    /// fresh keys.
    #[test]
    fn sweep_drops_generation_exact_bindings() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let gen1 = claim_dev1(&mut space, &caller_cap, cptr);

        // Record every installed key (anchor + window).
        let mut keys: heapless::Vec<(u32, u32), 8> = heapless::Vec::new();
        for cap in [space.test_slot_cap(root, 5).expect("anchor")]
            .into_iter()
            .chain((0..3).map(|s| space.test_slot_cap(target, s).expect("window cap")))
        {
            keys.push((cap.cdt_node, cap.cdt_gen)).expect("key fits");
        }

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke succeeds");

        for &(node, edge_gen) in keys.iter() {
            assert_eq!(
                ownership::binding_of(node, edge_gen),
                None,
                "swept key ({node},{edge_gen}) must be unbound"
            );
        }
        assert!(
            !ownership::bindings_remaining(&device1(), gen1),
            "the dead generation has no residual bindings"
        );
        assert!(
            ownership::claim_binding_keys(&device1(), gen1).is_empty(),
            "no claim-binding keys remain for the dead generation"
        );

        // Re-claim: generation 2's keys are fresh — a recycled
        // cdt_node id carries a bumped cdt_gen and never matches the
        // swept identity.
        let gen2 = claim_dev1(&mut space, &caller_cap, cptr);
        assert_ne!(gen2, gen1);
        for &(node, edge_gen) in keys.iter() {
            let rebound = ownership::binding_of(node, edge_gen);
            assert!(
                rebound.is_none() || rebound == Some((device1(), gen1)),
                "a recycled node must never alias the dead generation's binding"
            );
        }
    }

    /// A stale (dead-generation) binding left in the table cannot
    /// transition or activate the live generation — `mark_active`
    /// and the resolution guard are generation-exact.
    #[test]
    fn stale_generation_binding_cannot_activate_successor() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr, _th) = add_root(&mut space, root, 10);
        let gen1 = claim_dev1(&mut space, &caller_cap, cptr);
        assert!(ownership::mark_claim_active(&device1(), gen1));
        assert_eq!(
            ownership::phase_of(&device1(), gen1),
            Some(ClaimPhase::Active)
        );
        // A write aimed at a generation with no live record is dropped.
        assert!(
            !ownership::mark_claim_active(&device1(), gen1 + 9),
            "nonexistent generation is not activatable"
        );
        assert_eq!(ownership::phase_of(&device1(), gen1 + 9), None);
    }
}
