//! Phase 24.6a — adversarial pins on the R0.8 claim + gate machinery
//! (contract §8 / INV-DD-1..14). The earlier lanes pinned the happy
//! paths; this module pushes the same machinery off them:
//!
//! - Re-claim matrix edge cases: a `Live` claim rejects re-claim from
//!   ANY caller root into ANY target root (the lifecycle check fires
//!   before target resolution, so a dead target cptr still reports
//!   CLAIMED), `Indeterminate`/`Failed` tombstones are typed and
//!   terminal, and the generation allocator never reissues a number —
//!   capacity-preflight rejections burn no generation, releases and
//!   re-claims keep the counter monotonic.
//! - Binding propagation stress: COPY→COPY chains, rights-degraded
//!   MINTs, IPC deposit→re-deposit all keep the `(device, gen)`
//!   binding; the `MAX_DEVICE_BINDINGS` table fails closed at the
//!   exact boundary and recovers on unbind; the claim's own preflight
//!   rejects before the generation is burned.
//! - Stale-generation negative space: a cap bound to gen N is inert
//!   once the device lives at gen N+1 — COPY/MINT/MOVE/IPC all
//!   reject, and `note_bound_cap_use` cannot edge the successor.
//! - Anchor games: the BROKER_FACING anchor is the lifecycle edge —
//!   a second revoke is a typed failure, bound children inside AND
//!   laundered bound caps outside its subtree die with it, and a
//!   non-anchor `Authority` cap's death leaves the claim `Live`.
//! - Containment: a surviving claim-bound `DmaDomain` object holds the
//!   tombstone while sibling corpses drain — the release is staged on
//!   the LAST reference's confirming teardown, not the first.
//! - Cross-gate interplay: `SYS_DEVICE_CLAIM` and `VIRTIO_BIND` share
//!   the ownership table in both directions, and the RETYPE→IoMem
//!   gate follows the live generation, not historical ownership.
//! - DDENV corroboration: the published window layout names the exact
//!   slots the claim installed — checked end-to-end against the real
//!   CNode contents.
//! - Registry exactness: recycled CDT nodes and recycled owner-root
//!   object indices can never alias a dead generation's binding or
//!   ownership record.
//!
//! Fixture note: like r24_5c, claim-bound `DmaDomain`s are staged
//! through `test_install_authority_cap` + `ownership::bind_cap`.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::cap::untyped::UntypedMemory;
    use crate::ddenv::{
        Ddenv, DDENV_CLASS_AUTHORITY, DDENV_CLASS_GENERIC, DDENV_SLOT_NONE,
    };
    use crate::inventory::{
        InvAuthority, InvDevice, InvMmio, InventoryPage, ResolvedClaim,
    };
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        AuthorityGrantClass, AuthorityRecord, DeviceId, DeviceScope, DeviceTree, DeviceType,
        PlatformDevice, AUTHORITY_RECORD_NAMESPACE, DECLARED_DEVICE_NAMESPACE,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{
        self, pack_owner_root, unpack_owner_root, ClaimPhase, ClaimRecordState,
        MAX_DEVICE_BINDINGS,
    };
    use crate::virtio::handoff::{register_device, reset_devices};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// dev0: MMIO page + ISA singleton, NO DMA scope.
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;
    /// dev1: MMIO window + `DeviceScope::exact` DMA scope.
    const DEV1_MMIO_PHYS: u64 = 0xFE81_0000;
    /// Two PCI device records — BDF 0000:00:04.0 matches the mock
    /// virtio handoff device, so claim↔VIRTIO_BIND exclusivity can be
    /// exercised in both directions; 0000:00:05.0 is the second lane.
    const PCI_MMIO_A: u64 = 0xFE82_0000;
    const PCI_MMIO_B: u64 = 0xFE83_0000;
    const VIRTIO_DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    const SECOND_DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 5,
        function: 0,
    };
    /// `bus<<16|dev<<11|fn<<8` claim encodings for the two records.
    const PCI_PACKED_A: u64 = 4 << 11;
    const PCI_PACKED_B: u64 = 5 << 11;

    /// Slot layout inside a claimed target root (radix 6).
    const SELF_SLOT: usize = 7;
    const AUTH_SLOT: usize = 8;
    const DOMAIN_SLOT: usize = 9;
    const AUTH2_SLOT: usize = 11;
    const DOMAIN2_SLOT: usize = 12;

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

    fn pci_a() -> DeviceId {
        DeviceId::pci(PciBdf::new(0, 0, 4, 0).expect("bdf"))
    }

    fn pci_b() -> DeviceId {
        DeviceId::pci(PciBdf::new(0, 0, 5, 0).expect("bdf"))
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
            .try_with_mmio_window(DEV1_MMIO_PHYS, 0x1000) // 26.5: one-page claimable shape
            .expect("mmio window")
            .with_dma_scope(DeviceScope::exact(dev1_id)),
        )
        .expect("dev1 registers");
        tree.register_device(
            PlatformDevice::new(
                pci_a(),
                DeviceType::Generic(0x12),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(PCI_MMIO_A, 0x1000)
            .expect("mmio window"),
        )
        .expect("pci-a registers");
        tree.register_device(
            PlatformDevice::new(
                pci_b(),
                DeviceType::Generic(0x13),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(PCI_MMIO_B, 0x1000)
            .expect("mmio window"),
        )
        .expect("pci-b registers");
        tree.register_authority_record(AuthorityRecord::new(
            0,
            AuthorityGrantClass::VmHosting,
        ))
        .expect("authority record registers");
        Box::leak(Box::new(tree))
    }

    /// Claim-installed bindings, ownership records, the test
    /// inventory, registered virtio devices, and any deferred domain
    /// reclaim are residue no later test may observe.
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            reset_devices();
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
    /// tables, authored inventory, clear reclaim queue + virtio table.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        reset_devices();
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
    /// bound authority, domains, frame, and the IPC deposit scan
    /// (starting at slot 16) all fit.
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

    /// A second SystemManager caller root — the §2.4 caller gate must
    /// accept it, and its claims must still hit the lifecycle checks.
    fn add_sm_root(space: &mut CapabilitySpace) -> (u64, Capability) {
        let root = space.test_create_cnode(6).expect("second SM root");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("SM profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("self cap");
        (root, caller_cap)
    }

    /// Self cap so the driver root is its own resolvable CSpace.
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

    /// Install a `DeviceDma` authority into `root` at `auth_slot` and
    /// bind its CDT identity into `(device, claim_gen)` — the state a
    /// delivered DEVICE_DMA authority carries.
    fn install_bound_authority(
        space: &mut CapabilitySpace,
        root: u64,
        auth_slot: usize,
        device: DeviceId,
        claim_gen: u32,
    ) -> Capability {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                SELF_SLOT as u64,
                auth_slot,
                AuthorityGrantClass::DeviceDma,
            )
            .expect("authority install");
        let cap = space.test_slot_cap(root, auth_slot).expect("authority cap");
        ownership::bind_cap(cap.cdt_node, cap.cdt_gen, device, claim_gen)
            .expect("authority bound into the claim");
        cap
    }

    /// Create a `DmaDomain` under the authority at `auth_slot` into
    /// `domain_slot` of the same root; returns the domain object id.
    fn create_claim_domain(
        space: &mut CapabilitySpace,
        root: u64,
        auth_slot: usize,
        domain_slot: usize,
    ) -> u64 {
        space
            .dma_domain_create(
                crate::cnode_h(space, root),
                auth_slot as u64,
                SELF_SLOT as u64,
                domain_slot,
            )
            .expect("domain create under bound authority")
    }

    /// Install a foreign (non-RAM) untyped cap over `base` into `root`
    /// at `slot`; returns the untyped registry id.
    fn install_foreign_untyped(
        space: &mut CapabilitySpace,
        root: u64,
        slot: usize,
        base: u64,
        size_bits: u8,
    ) -> u64 {
        let ut = UntypedMemory::new_foreign(PhysAddr::new(base), size_bits);
        let handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    fn claim_dev0(space: &mut CapabilitySpace, caller_cap: &Capability, cptr: u64) -> u32 {
        space
            .device_claim(caller_cap, packed(1, 0), cptr, 0, 0, 5)
            .expect("claim dev0")
    }

    fn claim_dev1(space: &mut CapabilitySpace, caller_cap: &Capability, cptr: u64) -> u32 {
        space
            .device_claim(caller_cap, packed(1, 1), cptr, 0, 0, 5)
            .expect("claim dev1")
    }

    // ── §A Re-claim matrix ─────────────────────────────────────────

    /// A `Live` claim rejects re-claim from every direction: the same
    /// caller into the same target, the same caller into a different
    /// target, a different SystemManager caller into a fresh target —
    /// and even a claim aimed at a dead cptr reports CLAIMED because
    /// the lifecycle check precedes target resolution.
    #[test]
    fn live_claim_rejects_reclaim_from_any_caller_or_target() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_t1, cptr1, _h1) = add_root(&mut space, root, 10);
        let (_t2, cptr2, _h2) = add_root(&mut space, root, 11);
        claim_dev0(&mut space, &caller_cap, cptr1);

        // Same caller, same target (fresh window/anchor slots — the
        // lifecycle check still wins over slot validation).
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr1, 8, 0, 6)
            .expect_err("same-root duplicate is CLAIMED, never idempotent");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_CLAIMED
        );
        // Same caller, different target root.
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr2, 0, 0, 6)
            .expect_err("re-claim into another root is CLAIMED");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_CLAIMED
        );
        // A second SystemManager caller, a third target — still
        // CLAIMED: ownership is exclusive across the whole system.
        let (sm2, caller2) = add_sm_root(&mut space);
        let (_t3, cptr3, _h3) = add_root(&mut space, sm2, 10);
        let err = space
            .device_claim(&caller2, packed(1, 0), cptr3, 0, 0, 5)
            .expect_err("second SystemManager cannot take the device");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_CLAIMED
        );
        // Ordering pin: the lifecycle check fires before target
        // resolution — a dead target cptr still reports CLAIMED.
        let err = space
            .device_claim(&caller_cap, packed(1, 0), 63, 0, 0, 6)
            .expect_err("claimed device reports CLAIMED even for a dead cptr");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_CLAIMED
        );
    }

    /// The front gates cannot be probed through to reach the
    /// lifecycle row: a non-SystemManager caller gets INVALID (not
    /// CLAIMED) on a live device, a bad access value gets INVALID,
    /// and an absent record gets UNKNOWN — each before the state
    /// check could leak anything.
    #[test]
    fn front_gates_fire_before_the_lifecycle_check() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_t1, cptr1, _h1) = add_root(&mut space, root, 10);
        claim_dev0(&mut space, &caller_cap, cptr1);

        // A Minimal-profile caller on the LIVE device: the profile
        // gate fires first → INVALID, never CLAIMED.
        let (minimal, _mc, minimal_handle) = add_root(&mut space, root, 12);
        install_self_cap(&mut space, minimal, SELF_SLOT, minimal_handle);
        let minimal_cap =
            Capability::for_object(CapType::CNode, CapRights::ALL, minimal_handle);
        let err = space
            .device_claim(&minimal_cap, packed(1, 0), SELF_SLOT as u64, 0, 0, 5)
            .expect_err("non-SystemManager caller is INVALID even on a live device");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_CLAIM_INVALID
        );
        // Out-of-contract access on a live device → INVALID (step 1).
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr1, 8, 2, 6)
            .expect_err("bad access is INVALID before the lifecycle check");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_CLAIM_INVALID
        );
        // An absent record while dev0 is live → UNKNOWN (inventory
        // resolution precedes the lifecycle check).
        let err = space
            .device_claim(&caller_cap, packed(1, 99), cptr1, 8, 0, 6)
            .expect_err("absent record is UNKNOWN");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_UNKNOWN
        );
    }

    /// After release the device re-claims under a fresh generation,
    /// and the new claim's owner is the new target root — ownership
    /// does not drift back to the previous holder.
    #[test]
    fn reclaim_after_release_installs_fresh_gen_and_owner() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_t1, cptr1, _h1) = add_root(&mut space, root, 10);
        let (t2, cptr2, h2) = add_root(&mut space, root, 11);
        let gen1 = claim_dev0(&mut space, &caller_cap, cptr1);
        assert!(ownership::release_ownership(&device0(), gen1));

        // Slot 5 still holds the first claim's anchor — release drops
        // the record, not the installed caps.
        let gen2 = space
            .device_claim(&caller_cap, packed(1, 0), cptr2, 0, 0, 6)
            .expect("re-claim at gen-2");
        assert_eq!(gen2, gen1 + 1, "the allocator never reissues a number");
        assert_eq!(
            ownership::owner_of(&device0()),
            Some((gen2, pack_owner_root(h2.id, h2.generation))),
            "ownership follows the new claim's target root"
        );
        // The new window caps carry gen-2 bindings.
        let cap = space.test_slot_cap(t2, 0).expect("installed IoMem");
        assert_eq!(
            ownership::binding_of(cap.cdt_node, cap.cdt_gen),
            Some((device0(), gen2))
        );
    }

    /// `Indeterminate` and `Failed` tombstones are typed and terminal:
    /// every caller sees the typed error, and once `Failed` lands no
    /// completion path can lift it.
    #[test]
    fn tombstones_block_reclaim_and_failed_is_terminal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_t1, cptr1, _h1) = add_root(&mut space, root, 10);
        let (_t2, cptr2, _h2) = add_root(&mut space, root, 11);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr1);
        assert!(ownership::mark_claim_indeterminate(&device0(), claim_gen));
        for cptr in [cptr1, cptr2] {
            let err = space
                .device_claim(&caller_cap, packed(1, 0), cptr, 8, 0, 6)
                .expect_err("indeterminate tombstone blocks re-claim");
            assert_eq!(
                err.as_return_code(),
                crate::syscall::SYS_ERR_DEVICE_INDETERMINATE
            );
        }
        // Late completion lifts Indeterminate → Revoked → claimable.
        assert!(ownership::complete_indeterminate_revoke(&device0(), claim_gen));
        let gen2 = space
            .device_claim(&caller_cap, packed(1, 0), cptr2, 0, 0, 6)
            .expect("claimable again after the tombstone lifts");
        assert_eq!(gen2, claim_gen + 1);

        // Failed is terminal — from Indeterminate or Live, and no
        // release/complete can resurrect it.
        assert!(ownership::mark_claim_failed(&device0(), gen2));
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr1, 8, 0, 6)
            .expect_err("failed device is terminal");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_FAILED
        );
        assert!(!ownership::release_ownership(&device0(), gen2));
        assert!(!ownership::complete_indeterminate_revoke(&device0(), gen2));
    }

    /// A claim that dies at the bookkeeping preflight burns NO
    /// generation — the capacity check precedes the allocator.
    #[test]
    fn capacity_preflight_burns_no_generation() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_t1, cptr1, _h1) = add_root(&mut space, root, 10);
        let (_t2, cptr2, _h2) = add_root(&mut space, root, 11);
        // dev1's claim installs 4 bindings; fill the table so only 3
        // free — dev0's window (3 caps + anchor) needs 4.
        let gen1 = claim_dev1(&mut space, &caller_cap, cptr1);
        let (_ownership_free, binding_free) = ownership::claim_capacity_free();
        for i in 0..(binding_free - 3) {
            ownership::bind_cap(4000 + i as u32, 77, device1(), gen1)
                .expect("synthetic bind");
        }
        let (_of, bf) = ownership::claim_capacity_free();
        assert_eq!(bf, 3, "exactly one short of the window+1 requirement");
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr2, 0, 0, 6)
            .expect_err("binding-table pressure fails the claim closed");
        assert_eq!(err.as_return_code(), u64::MAX);
        assert_eq!(
            ownership::claim_state(&device0()),
            None,
            "no ownership record was installed"
        );
        // Recover one slot — the claim succeeds and gets gen2, proving
        // the failed claim consumed nothing.
        assert!(ownership::unbind_cap(4000, 77));
        let gen2 = space
            .device_claim(&caller_cap, packed(1, 0), cptr2, 0, 0, 6)
            .expect("dev0 claim after capacity recovers");
        assert_eq!(gen2, gen1 + 1, "the preflight rejection burned no generation");
    }

    /// The generation counter is monotonic across devices and across
    /// release/reclaim; `reset_ownership` restarts it at 1 but also
    /// clears both tables, so the recycled number cannot alias stale
    /// state.
    #[test]
    fn generation_counter_monotonic_and_reset_is_alias_free() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_t1, cptr1, _h1) = add_root(&mut space, root, 10);
        let (_t2, cptr2, _h2) = add_root(&mut space, root, 11);
        let g1 = claim_dev0(&mut space, &caller_cap, cptr1);
        let g2 = space
            .device_claim(&caller_cap, packed(1, 1), cptr2, 0, 0, 6)
            .expect("claim dev1");
        assert_eq!((g1, g2), (1, 2), "devices share one allocator");
        let bound = space.test_slot_cap(_t1, 0).expect("bound cap");
        let stale_key = (bound.cdt_node, bound.cdt_gen);
        assert!(ownership::release_ownership(&device0(), g1));
        let g3 = space
            .device_claim(&caller_cap, packed(1, 0), cptr1, 8, 0, 7)
            .expect("re-claim dev0");
        assert_eq!(g3, 3, "release does not recycle the generation");

        // Reset restarts the allocator but empties every table — the
        // re-issued gen-1 cannot resolve anything stale.
        ownership::reset_ownership();
        assert_eq!(ownership::binding_of(stale_key.0, stale_key.1), None);
        assert_eq!(ownership::claim_state(&device0()), None);
        assert_eq!(ownership::claim_state(&device1()), None);
        // 38.1: the binding table grew to cover the 192-mint bound
        // (A-38-1 chunk claims mint up to MAX_CLAIM_IOMEM_MINTS caps).
        assert_eq!(ownership::claim_capacity_free(), (64, 256));
    }

    // ── §B Binding propagation stress ─────────────────────────────

    /// COPY→COPY chains propagate the binding to every descendant,
    /// and a copy into an interior (non-root) CNode of the owning
    /// root stays bound.
    #[test]
    fn copy_chain_propagates_binding_generation_exact() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, _th);

        space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20)
            .expect("first copy");
        space
            .copy_cap_to_cnode_slot(target, 20, SELF_SLOT as u64, 21)
            .expect("copy-of-copy");
        for slot in [20usize, 21] {
            let cap = space.test_slot_cap(target, slot).expect("child cap");
            assert_eq!(
                ownership::binding_of(cap.cdt_node, cap.cdt_gen),
                Some((device0(), claim_gen)),
                "every derived generation keeps the exact binding"
            );
        }
        // Interior CNode inside the owning root — the destination
        // root resolves to the caller's root → still confined, bound.
        let interior = space.test_create_cnode(4).expect("interior CNode");
        space
            .test_insert_cap(
                target,
                30,
                Capability::for_object(
                    CapType::CNode,
                    CapRights::ALL,
                    crate::cnode_h(&space, interior),
                ),
            )
            .expect("interior CNode cap");
        space
            .copy_cap_to_cnode_slot(target, 0, 30, 3)
            .expect("copy into interior CNode");
        let cap = space.test_slot_cap(interior, 3).expect("interior child");
        assert_eq!(
            ownership::binding_of(cap.cdt_node, cap.cdt_gen),
            Some((device0(), claim_gen))
        );
    }

    /// A rights-degraded MINT keeps the binding — and the minted
    /// child delegates onward while it still carries GRANT.
    #[test]
    fn mint_rights_degradation_preserves_binding() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, _th);

        space
            .mint_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20, CapRights::RWG, 0)
            .expect("degraded mint keeps GRANT");
        let minted = space.test_slot_cap(target, 20).expect("minted cap");
        assert_eq!(minted.rights, CapRights::RWG);
        assert_eq!(
            ownership::binding_of(minted.cdt_node, minted.cdt_gen),
            Some((device0(), claim_gen)),
            "the minted child carries the same binding"
        );
        // Mint-of-mint further down the chain stays bound.
        space
            .mint_cap_to_cnode_slot(target, 20, SELF_SLOT as u64, 21, CapRights::RW, 0)
            .expect("mint-of-mint");
        let grandchild = space.test_slot_cap(target, 21).expect("grandchild");
        assert_eq!(
            ownership::binding_of(grandchild.cdt_node, grandchild.cdt_gen),
            Some((device0(), claim_gen))
        );
    }

    /// An IPC-deposited bound cap lands rebound in the owning root,
    /// and depositing THAT child again derives a still-bound
    /// grandchild — confinement holds at every hop.
    #[test]
    fn ipc_deposit_then_redeposit_stays_bound_and_confined() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let (_other, _c2, other_handle) = add_root(&mut space, root, 11);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        let bound = space.test_slot_cap(target, 0).expect("bound IoMem");

        let (slots, n) = space
            .deposit_ipc_caps_transactional(target_handle, &[Some(bound), None, None], 1, false)
            .expect("deposit into the owning root");
        assert_eq!(n, 1);
        let deposited = space
            .test_slot_cap(target, slots[0] as usize)
            .expect("deposited child");
        assert_eq!(
            ownership::binding_of(deposited.cdt_node, deposited.cdt_gen),
            Some((device0(), claim_gen))
        );

        // Re-deposit the deposited child — the second hop rebinds.
        let (slots2, n2) = space
            .deposit_ipc_caps_transactional(
                target_handle,
                &[Some(deposited.clone()), None, None],
                1,
                false,
            )
            .expect("re-deposit into the owning root");
        assert_eq!(n2, 1);
        let redeposited = space
            .test_slot_cap(target, slots2[0] as usize)
            .expect("re-deposited grandchild");
        assert_eq!(
            ownership::binding_of(redeposited.cdt_node, redeposited.cdt_gen),
            Some((device0(), claim_gen)),
            "every hop is generation-exact"
        );

        // Confinement still holds at the second hop — the non-owner
        // receiver rejects the deposited child outright.
        space
            .deposit_ipc_caps_transactional(other_handle, &[Some(deposited), None, None], 1, false)
            .expect_err("re-deposit into a non-owner fails closed");
    }

    /// `MAX_DEVICE_BINDINGS` is a hard boundary: at 64 entries the
    /// next propagation fails closed, the preflight for a multi-cap
    /// IPC batch counts bound caps exactly, and unbind restores the
    /// headroom.
    #[test]
    fn binding_capacity_exhaustion_fails_closed_and_recovers() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        let bound = space.test_slot_cap(target, 0).expect("bound IoMem");

        // Fill the binding table to the exact boundary.
        let (_of, bf) = ownership::claim_capacity_free();
        for i in 0..bf {
            ownership::bind_cap(4000 + i as u32, 77, device1(), claim_gen)
                .expect("synthetic bind fills the table");
        }
        let (_of2, bf2) = ownership::claim_capacity_free();
        assert_eq!(bf2, 0, "table is at MAX_DEVICE_BINDINGS");
        assert_eq!(
            MAX_DEVICE_BINDINGS, 256,
            "the pinned contract constant (38.1: covers 192-mint claims)"
        );

        // A bound copy fails closed — no partial propagation.
        let err = space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20)
            .expect_err("copy of a bound cap at capacity fails");
        assert!(err.contains("binding capacity"), "gate error, got: {err}");
        assert!(space.test_slot_cap(target, 20).is_none());

        // IPC deposit preflights the WHOLE batch: 2 bound caps need 2
        // free slots — with 0 it fails before any child is derived.
        let batch = [Some(bound.clone()), Some(bound.clone()), None];
        space
            .deposit_ipc_caps_transactional(target_handle, &batch, 2, false)
            .expect_err("batch deposit over capacity fails atomically");
        assert!(
            space.test_slot_cap(target, 16).is_none(),
            "nothing was deposited — the failure is pre-commit"
        );

        // Unbind one synthetic — propagation recovers immediately.
        assert!(ownership::unbind_cap(4000, 77));
        space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20)
            .expect("copy succeeds once a slot frees");
        let child = space.test_slot_cap(target, 20).expect("child");
        assert_eq!(
            ownership::binding_of(child.cdt_node, child.cdt_gen),
            Some((device1(), claim_gen))
        );
    }

    // ── §C Stale-generation negative space ─────────────────────────

    /// Release + re-claim at gen N+1 leaves the old caps bound to gen
    /// N — every delegation verb rejects them, the binding record
    /// stays honest (never aliases the new generation), and
    /// `note_bound_cap_use` cannot edge the successor's phase.
    #[test]
    fn stale_generation_cap_is_inert_on_every_verb() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let gen1 = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        let stale = space.test_slot_cap(target, 0).expect("gen-1 cap");
        let stale_key = (stale.cdt_node, stale.cdt_gen);

        // Release gen-1 and re-claim into the SAME root at a second
        // window — gen-2 caps land at slots 8.., gen-1 caps stay.
        assert!(ownership::release_ownership(&device0(), gen1));
        let gen2 = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 8, 0, 6)
            .expect("re-claim at gen-2");
        assert_eq!(gen2, gen1 + 1);

        // The stale cap's binding is honest: still (dev0, gen1).
        assert_eq!(
            ownership::binding_of(stale_key.0, stale_key.1),
            Some((device0(), gen1)),
            "the stale binding never aliases the live generation"
        );
        let err = space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20)
            .expect_err("stale cap cannot COPY");
        assert!(err.contains("confined"), "gate error, got: {err}");
        space
            .mint_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20, CapRights::RW, 0)
            .expect_err("stale cap cannot MINT");
        space
            .move_cap_between_slots(target, 0, SELF_SLOT as u64, 20)
            .expect_err("stale cap cannot MOVE");
        space
            .deposit_ipc_caps_transactional(
                target_handle,
                &[Some(stale.clone()), None, None],
                1,
                false,
            )
            .expect_err("stale cap cannot IPC-deposit even into the owner");

        // First-use on the stale cap must not edge the live claim.
        ownership::note_bound_cap_use(stale_key.0, stale_key.1);
        assert_eq!(
            ownership::phase_of(&device0(), gen2),
            Some(ClaimPhase::Bound),
            "a dead-generation use cannot activate the successor"
        );
        // The gen-2 window caps delegate normally.
        space
            .copy_cap_to_cnode_slot(target, 8, SELF_SLOT as u64, 20)
            .expect("the live generation still delegates");
    }

    /// A bound cap whose claim is tombstoned is inert even though its
    /// binding record still names the (device, gen) — `owner_of`
    /// reports `None` for non-Live records, so every gate fails
    /// closed and the record never restores authority.
    #[test]
    fn tombstoned_claim_bound_cap_is_delegation_inert() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        let bound = space.test_slot_cap(target, 0).expect("bound cap");

        // Drive the record to Indeterminate directly — the adversarial
        // state where bindings still exist under a tombstone.
        assert!(ownership::mark_claim_indeterminate(&device0(), claim_gen));
        assert_eq!(ownership::owner_of(&device0()), None);
        assert_eq!(
            ownership::claim_state(&device0()),
            Some(ClaimRecordState::Indeterminate)
        );
        assert_eq!(
            ownership::binding_of(bound.cdt_node, bound.cdt_gen),
            Some((device0(), claim_gen)),
            "the binding record still names the tombstoned generation"
        );
        space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20)
            .expect_err("bound cap under a tombstone cannot delegate");
        space
            .deposit_ipc_caps_transactional(
                target_handle,
                &[Some(bound.clone()), None, None],
                1,
                false,
            )
            .expect_err("bound cap under a tombstone cannot deposit");

        // Escalating to Failed keeps every gate closed — terminal.
        assert!(ownership::mark_claim_failed(&device0(), claim_gen));
        space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20)
            .expect_err("bound cap under Failed stays inert");
    }

    // ── §D Anchor games ────────────────────────────────────────────

    /// The second revoke of the anchor is a typed failure, not a
    /// no-op that could mask a lifecycle bug — and the claim it
    /// parented stays released.
    #[test]
    fn double_anchor_revoke_is_typed_failure() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_t, cptr, _th) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);

        space
            .revoke_cap_in_slot(root, 5)
            .expect("first anchor revoke succeeds");
        assert_eq!(
            ownership::claim_state(&device0()),
            None,
            "dev0 has no DMA surface — the claim released cleanly"
        );
        let err = space
            .revoke_cap_in_slot(root, 5)
            .expect_err("second revoke is a typed failure");
        assert!(err.contains("empty"), "expected empty-slot error, got: {err}");
        assert_eq!(ownership::claim_state(&device0()), None);
        let _ = claim_gen;
    }

    /// A bound child derived before the anchor dies is inside the
    /// anchor's subtree — the cascade kills it and drops its binding
    /// along with the window caps'.
    #[test]
    fn anchor_revoke_kills_derived_bound_children() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20)
            .expect("derived bound child");
        let child_key = {
            let c = space.test_slot_cap(target, 20).expect("child");
            (c.cdt_node, c.cdt_gen)
        };
        assert_eq!(
            ownership::binding_of(child_key.0, child_key.1),
            Some((device0(), claim_gen))
        );

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke");
        assert!(
            space.test_slot_cap(target, 20).is_none(),
            "the derived child died with the anchor's subtree"
        );
        assert_eq!(ownership::binding_of(child_key.0, child_key.1), None);
        assert_eq!(ownership::claim_state(&device0()), None);
    }

    /// A bound cap parked in a FOREIGN root (sharing the source's CDT
    /// node via `test_insert_cap`) is outside the anchor's subtree —
    /// but `kill_claim_edges` revokes by binding-table key, not by
    /// tree position, so the laundered copy dies too.
    #[test]
    fn bound_cap_laundered_outside_anchor_subtree_still_dies() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let (other, _c2, _oh) = add_root(&mut space, root, 11);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        let bound = space.test_slot_cap(target, 0).expect("bound cap");
        let key = (bound.cdt_node, bound.cdt_gen);

        // Launder the bound cap into the foreign root — the clone
        // keeps the source's CDT identity, so it stays bound.
        space
            .test_insert_cap(other, 0, bound.clone())
            .expect("laundered bound cap");
        assert_eq!(
            ownership::binding_of(key.0, key.1),
            Some((device0(), claim_gen))
        );

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke");
        assert!(
            space.test_slot_cap(other, 0).is_none(),
            "the laundered cap's shared edge died — the binding table caught it"
        );
        assert_eq!(ownership::binding_of(key.0, key.1), None);
        assert_eq!(ownership::claim_state(&device0()), None);
    }

    /// The claim window's own `Authority(DeviceDma)` cap is bound but
    /// NOT the anchor — revoking it drops its binding while the claim
    /// stays Live on the remaining edges.
    #[test]
    fn non_anchor_authority_revoke_keeps_claim_live() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        let dma_cap = space.test_slot_cap(target, 1).expect("DeviceDma authority");
        assert_eq!(dma_cap.cap_type, CapType::Authority);
        assert_eq!(
            ownership::binding_of(dma_cap.cdt_node, dma_cap.cdt_gen),
            Some((device1(), claim_gen))
        );

        space
            .revoke_cap_in_slot(target, 1)
            .expect("revoke the bound non-anchor authority");
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Live),
            "only the BROKER_FACING anchor's death resolves the claim"
        );
        assert!(space.test_slot_cap(target, 1).is_none());
        // Sibling window caps and the anchor survive.
        assert!(space.test_slot_cap(target, 0).is_some());
        assert!(space.test_slot_cap(target, 2).is_some());
        assert!(space.test_slot_cap(root, 5).is_some());
        assert!(ownership::bindings_remaining(&device1(), claim_gen));
    }

    /// `Authority` is unconditionally non-delegable — the type check
    /// fires before the binding gate, so even a BOUND authority cap
    /// inside the owning root cannot be copied, minted, moved, or
    /// IPC-deposited. The anchor itself is equally locked.
    #[test]
    fn bound_authority_caps_are_non_delegable_and_non_transferable() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        let auth = space.test_slot_cap(target, 1).expect("bound authority");
        assert_eq!(
            ownership::binding_of(auth.cdt_node, auth.cdt_gen),
            Some((device1(), claim_gen))
        );

        let err = space
            .copy_cap_to_cnode_slot(target, 1, SELF_SLOT as u64, 20)
            .expect_err("bound authority cannot be copied even inside the owner");
        assert!(err.contains("Authority"), "type gate, got: {err}");
        space
            .mint_cap_to_cnode_slot(target, 1, SELF_SLOT as u64, 20, CapRights::RW, 0)
            .expect_err("bound authority cannot be minted");
        space
            .move_cap_between_slots(target, 1, SELF_SLOT as u64, 20)
            .expect_err("bound authority cannot be moved");
        let err = space
            .deposit_ipc_caps_transactional(target_handle, &[Some(auth), None, None], 1, false)
            .expect_err("bound authority cannot be deposited over IPC");
        assert!(err.contains("Authority"), "IPC type gate, got: {err}");

        // The BROKER_FACING anchor in the caller root is locked the
        // same way.
        space
            .copy_cap_to_cnode_slot(root, 5, 10, 20)
            .expect_err("the anchor itself is non-delegable");
    }

    // ── §E Containment edge ────────────────────────────────────────

    /// Two claim-bound domains: the anchor's death kills only the
    /// bound authority edges. Domain-2's authority was unbound
    /// beforehand, so its cap survives and its OBJECT keeps the
    /// tombstone `Indeterminate` after domain-1's corpse drains — the
    /// release is staged on the LAST referencing domain's confirming
    /// teardown, then re-claim lands at gen+1.
    #[test]
    fn surviving_claim_bound_domain_holds_the_tombstone() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev1(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        let _auth1 = install_bound_authority(&mut space, target, AUTH_SLOT, device1(), claim_gen);
        let domain1 = create_claim_domain(&mut space, target, AUTH_SLOT, DOMAIN_SLOT);
        let auth2 = install_bound_authority(&mut space, target, AUTH2_SLOT, device1(), claim_gen);
        let domain2 = create_claim_domain(&mut space, target, AUTH2_SLOT, DOMAIN2_SLOT);
        assert_eq!(
            space
                .dma_domain_object(domain2)
                .and_then(|d| d.claim_binding),
            Some((device1(), claim_gen))
        );
        // Unbind auth2 — its subtree (domain2's cap) is no longer a
        // bound edge, so it survives the anchor's cascade while the
        // domain OBJECT keeps referencing the claim.
        assert!(ownership::unbind_cap(auth2.cdt_node, auth2.cdt_gen));

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke");
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Indeterminate),
            "cap-death confirmed, containment not — the tombstone stands"
        );

        // Domain-1's corpse drains; domain-2's object is still a live
        // reference — the tombstone holds past the first teardown.
        space.orphan_sweep(usize::MAX);
        for _ in 0..4 {
            space.drain_pending_reclaim_for();
        }
        assert!(
            space.dma_domain_object(domain1).is_none(),
            "domain-1's object completed teardown"
        );
        assert_eq!(
            ownership::claim_state(&device1()),
            Some(ClaimRecordState::Indeterminate),
            "a surviving claim-bound domain holds the tombstone alone"
        );

        // Kill domain-2's cap → orphan → drain → the last reference's
        // confirming teardown lifts the tombstone.
        space
            .revoke_cap_in_slot(target, DOMAIN2_SLOT as u64)
            .expect("domain-2 cap dies");
        space.orphan_sweep(usize::MAX);
        for _ in 0..4 {
            space.drain_pending_reclaim_for();
        }
        assert!(
            space.dma_domain_object(domain2).is_none(),
            "domain-2's object completed teardown"
        );
        assert_eq!(
            ownership::claim_state(&device1()),
            None,
            "late confirmation of the last reference releases the claim"
        );
        let gen2 = claim_dev1(&mut space, &caller_cap, cptr);
        assert_eq!(gen2, claim_gen + 1, "re-claim lands at the next generation");
    }

    // ── §F Cross-gate interplay ────────────────────────────────────

    /// `SYS_DEVICE_CLAIM` and `VIRTIO_BIND` share the ownership table
    /// in both directions: a claim-owned device rejects a virtio
    /// bind, and a virtio-bound device rejects the claim.
    #[test]
    fn claim_and_virtio_bind_are_mutually_exclusive() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);

        // Direction A: claim the PCI device first → bind rejects.
        let h1 = register_device(
            crate::virtio_tests::handoff::create_mock_device(),
            crate::virtio_tests::handoff::create_mock_authority(),
            crate::virtio_tests::handoff::create_broker_mmio_grant(),
            VIRTIO_DEV_BDF,
        )
        .expect("first registration");
        space
            .device_claim(&caller_cap, packed(0, PCI_PACKED_A), cptr, 0, 0, 5)
            .expect("claim the PCI device");
        // 24.8a F-6: the bind carries the §2.4 SystemManager gate —
        // the SystemManager root calls, the domain root is the dest.
        let err = space
            .bind_virtio_to_cnode_slot(
                crate::cnode_h(&space, root),
                cptr,
                20,
                h1,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect_err("VIRTIO_BIND on a claim-owned device fails closed");
        assert!(
            err.contains("already recorded"),
            "ownership-table reject, got: {err}"
        );

        // Direction B: bind the second device first → claim is
        // CLAIMED.
        let h2 = register_device(
            crate::virtio_tests::handoff::create_mock_device(),
            crate::virtio_tests::handoff::create_mock_authority(),
            crate::virtio_tests::handoff::create_broker_mmio_grant(),
            SECOND_DEV_BDF,
        )
        .expect("second registration");
        space
            .bind_virtio_to_cnode_slot(
                crate::cnode_h(&space, root),
                cptr,
                21,
                h2,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect("virtio bind records ownership");
        let err = space
            .device_claim(&caller_cap, packed(0, PCI_PACKED_B), cptr, 8, 0, 6)
            .expect_err("claim on a virtio-owned device is CLAIMED");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_CLAIMED
        );
    }

    /// The RETYPE→IoMem gate follows the CURRENT ownership record,
    /// not cap possession or history: after release + re-grant to a
    /// different root, the new owner retypes and the old owner is
    /// rejected.
    #[test]
    fn retype_gate_follows_the_live_generation() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (t1, cptr1, h1) = add_root(&mut space, root, 10);
        let (t2, cptr2, h2) = add_root(&mut space, root, 11);
        let gen1 = claim_dev0(&mut space, &caller_cap, cptr1);
        install_self_cap(&mut space, t1, SELF_SLOT, h1);
        install_self_cap(&mut space, t2, SELF_SLOT, h2);
        assert!(ownership::release_ownership(&device0(), gen1));
        // Re-grant to the SECOND root at gen-2 — ownership moved.
        ownership::grant_ownership(
            device0(),
            2,
            pack_owner_root(h2.id, h2.generation),
        )
        .expect("gen-2 grant to t2");

        let ut2 = install_foreign_untyped(&mut space, t2, 40, DEV0_MMIO_PHYS, 20);
        space
            .retype_into_slot(
                crate::cnode_h(&space, t2),
                crate::untyped_h(&space, ut2),
                CapRights::ALL,
                41,
                CapType::IoMem,
                12,
                1,
            )
            .expect("the live owner retypes over its window");

        let ut1 = install_foreign_untyped(&mut space, t1, 40, DEV0_MMIO_PHYS, 20);
        let err = space
            .retype_into_slot(
                crate::cnode_h(&space, t1),
                crate::untyped_h(&space, ut1),
                CapRights::ALL,
                41,
                CapType::IoMem,
                12,
                1,
            )
            .expect_err("the gen-1 owner lost the gate with its generation");
        assert!(err.contains("declared device window"), "gate error, got: {err}");
        let _ = (cptr2, gen1);
    }

    /// The retype gate reads the ownership table regardless of HOW
    /// the record was written — a `VIRTIO_BIND`-owned device's
    /// declared window is gated exactly like a claim-owned one.
    #[test]
    fn virtio_owned_declared_window_retype_is_owner_gated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);
        let handle = register_device(
            crate::virtio_tests::handoff::create_mock_device(),
            crate::virtio_tests::handoff::create_mock_authority(),
            crate::virtio_tests::handoff::create_broker_mmio_grant(),
            VIRTIO_DEV_BDF,
        )
        .expect("registration");
        // 24.8a F-6: §2.4 SystemManager gate — SM root calls into the
        // domain root's CSpace via its cptr.
        space
            .bind_virtio_to_cnode_slot(
                crate::cnode_h(&space, root),
                cptr,
                20,
                handle,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect("virtio bind owns the PCI device");
        assert!(ownership::is_owned(&pci_a()));

        // The SystemManager root is NOT the owner — its retype over
        // the declared window fails closed.
        let ut = install_foreign_untyped(&mut space, root, 40, PCI_MMIO_A, 20);
        let err = space
            .retype_into_slot(
                crate::cnode_h(&space, root),
                crate::untyped_h(&space, ut),
                CapRights::ALL,
                41,
                CapType::IoMem,
                12,
                1,
            )
            .expect_err("non-owner retype over a virtio-owned window fails");
        assert!(err.contains("declared device window"), "gate error, got: {err}");

        // The owning root retypes — the gate is ownership-mechanism
        // agnostic.
        let ut2 = install_foreign_untyped(&mut space, target, 40, PCI_MMIO_A, 20);
        space
            .retype_into_slot(
                crate::cnode_h(&space, target),
                crate::untyped_h(&space, ut2),
                CapRights::ALL,
                41,
                CapType::IoMem,
                12,
                1,
            )
            .expect("the virtio-recorded owner may retype its window");
    }

    // ── §G DDENV / corroboration ───────────────────────────────────

    /// The DDENV block the author publishes must corroborate the REAL
    /// installed window — every `cap_slot` it names is checked against
    /// the cap actually sitting in the target CNode.
    fn inventory_page() -> InventoryPage {
        let mut page = InventoryPage::new();
        page.devices[0] = InvDevice {
            device_id: 0,
            namespace: 1,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0x10,
            mmio_count: 1,
            irq_count: 1,
            non_isa_irq_count: 0,
            has_dma_scope: 0,
            mmio: [
                InvMmio {
                    phys: DEV0_MMIO_PHYS,
                    len: 0x1000,
                },
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
            ],
            irq_lines: [DEV0_IRQ, 0],
            overflow: 0,
        };
        page.devices[1] = InvDevice {
            device_id: 1,
            namespace: 1,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0x11,
            mmio_count: 1,
            irq_count: 0,
            non_isa_irq_count: 0,
            has_dma_scope: 1,
            mmio: [
                InvMmio {
                    phys: DEV1_MMIO_PHYS,
                    len: 0x1000,
                },
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
            ],
            irq_lines: [0; 2],
            overflow: 0,
        };
        page.device_count = 2;
        page.authorities[0] = InvAuthority {
            record_id: 0,
            grant_class: crate::syscall_abi::AUTHORITY_GRANT_VM_HOSTING as u8,
            _reserved: [0; 7],
        };
        page.authority_count = 1;
        page
    }

    #[test]
    fn ddenv_corroboration_matches_the_installed_window() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (t0, cptr0, _h0) = add_root(&mut space, root, 10);
        let (t1, cptr1, _h1) = add_root(&mut space, root, 11);
        let page = inventory_page();
        let mut env = Ddenv::new();

        // dev0: window = IoMem@0, Interrupt@1, handle@2, no DMA slot.
        let res0 = page
            .resolve(1, 0, DDENV_CLASS_GENERIC, 0x10)
            .expect("dev0 resolves");
        assert_eq!(
            res0,
            ResolvedClaim::Device {
                index: 0,
                window_len: 3
            }
        );
        let gen0 = claim_dev0(&mut space, &caller_cap, cptr0);
        env.corroborate(0, &page, res0, 1, 0, DDENV_CLASS_GENERIC, 0, 0, gen0);
        let e0 = env.devices[0];
        assert_eq!(e0.claim_generation, gen0);
        assert_eq!(e0.mmio_count, 1);
        assert_eq!(e0.mmio[0].cap_slot, 0);
        assert_eq!(e0.mmio[0].phys_base, DEV0_MMIO_PHYS);
        assert_eq!(e0.mmio[0].len, 0x1000);
        assert_eq!(e0.irq[0].cap_slot, 1);
        assert_eq!(e0.irq[0].line, DEV0_IRQ);
        assert_eq!(e0.dma_authority_slot, DDENV_SLOT_NONE);
        assert_eq!(e0.handle_slot, 2);
        // Every named slot holds the cap the contract promises.
        let cap0 = space.test_slot_cap(t0, 0).expect("slot 0");
        assert_eq!(cap0.cap_type, CapType::IoMem);
        let cap1 = space.test_slot_cap(t0, 1).expect("slot 1");
        assert_eq!(cap1.cap_type, CapType::Interrupt);
        assert_eq!(cap1.interrupt_singleton_line(), Some(DEV0_IRQ));
        let cap2 = space.test_slot_cap(t0, 2).expect("slot 2");
        assert_eq!(cap2.cap_type, CapType::VirtioDevice);

        // dev1: window = IoMem@0, Authority(DeviceDma)@1, handle@2.
        let res1 = page
            .resolve(1, 1, DDENV_CLASS_GENERIC, 0x11)
            .expect("dev1 resolves");
        let gen1 = space
            .device_claim(&caller_cap, packed(1, 1), cptr1, 0, 0, 6)
            .expect("claim dev1");
        env.corroborate(1, &page, res1, 1, 1, DDENV_CLASS_GENERIC, 0, 0, gen1);
        let e1 = env.devices[1];
        assert_eq!(e1.claim_generation, gen1);
        assert_eq!(e1.dma_authority_slot, 1);
        assert_eq!(e1.handle_slot, 2);
        let dma = space.test_slot_cap(t1, 1).expect("dma authority slot");
        assert_eq!(dma.cap_type, CapType::Authority);
        assert_eq!(
            dma.object_ref,
            crate::syscall_abi::AUTHORITY_GRANT_DEVICE_DMA,
            "the named slot holds the DEVICE_DMA grant cap"
        );
        let h = space.test_slot_cap(t1, 2).expect("handle slot");
        assert_eq!(h.cap_type, CapType::VirtioDevice);
    }

    /// `InventoryPage::resolve` fails closed on every mismatch — and
    /// an authority claim's window is exactly one slot.
    #[test]
    fn inventory_resolve_fails_closed_on_mismatch() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let page = inventory_page();

        // Baseline resolutions.
        assert!(page.resolve(1, 0, DDENV_CLASS_GENERIC, 0x10).is_some());
        // Wrong class, wrong tag, wrong namespace, unknown id — all None.
        assert_eq!(page.resolve(1, 0, 0, 0x10), None, "class mismatch");
        assert_eq!(page.resolve(1, 0, DDENV_CLASS_GENERIC, 0x99), None, "tag mismatch");
        assert_eq!(page.resolve(0, 0, DDENV_CLASS_GENERIC, 0x10), None, "namespace mismatch");
        assert_eq!(page.resolve(1, 7, DDENV_CLASS_GENERIC, 0x10), None, "unknown record");
        // Authority namespace: resolve only as DDENV_CLASS_AUTHORITY
        // with the exact grant class.
        assert_eq!(
            page.resolve(
                crate::syscall_abi::DEVICE_NS_AUTHORITY as u8,
                0,
                DDENV_CLASS_AUTHORITY,
                crate::syscall_abi::AUTHORITY_GRANT_VM_HOSTING as u16,
            ),
            Some(ResolvedClaim::Authority { index: 0 }),
            "the authority claim's window is exactly one slot"
        );
        assert_eq!(
            page.resolve(
                crate::syscall_abi::DEVICE_NS_AUTHORITY as u8,
                0,
                DDENV_CLASS_GENERIC,
                0,
            ),
            None,
            "authority records refuse device classes"
        );
        // The sentinels the readers decode.
        assert_eq!(DDENV_SLOT_NONE, 0xFFFF);
        assert_eq!(crate::ddenv::DDENV_MAGIC, u32::from_le_bytes(*b"DDEV"));
        // 33.3: the window_len helper now takes the mmio slice — one
        // IoMem cap per PAGE of each window.
        let one_page = [crate::inventory::InvMmio {
            phys: 0xFE80_0000,
            len: 0x1000,
        }];
        assert_eq!(crate::ddenv::device_window_len(&one_page, 1, false), 3);
        assert_eq!(crate::ddenv::device_window_len(&one_page, 0, true), 3);
        let _ = InvAuthority::EMPTY;
        let _ = AUTHORITY_RECORD_NAMESPACE;
    }

    // ── §H Registry exactness ──────────────────────────────────────

    /// A recycled CDT node carries a new generation — the dead
    /// generation's binding key can never resolve again.
    #[test]
    fn recycled_cdt_node_cannot_alias_a_dead_binding() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, SELF_SLOT, target_handle);

        space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 20)
            .expect("bound child");
        let (node, old_gen) = {
            let c = space.test_slot_cap(target, 20).expect("child");
            (c.cdt_node, c.cdt_gen)
        };
        assert_eq!(
            ownership::binding_of(node, old_gen),
            Some((device0(), claim_gen))
        );

        // Revoke the child — its node returns to the CDT free list;
        // the next derive recycles the index at generation+1.
        space
            .revoke_cap_in_slot(target, 20)
            .expect("revoke the bound child");
        assert_eq!(ownership::binding_of(node, old_gen), None);
        assert!(!CDT.lock().is_valid_at(node, old_gen));

        space
            .copy_cap_to_cnode_slot(target, 0, SELF_SLOT as u64, 21)
            .expect("next copy recycles the node id");
        let recycled = space.test_slot_cap(target, 21).expect("recycled child");
        assert_eq!(
            recycled.cdt_node, node,
            "LIFO recycle gives the same node index back"
        );
        assert_ne!(recycled.cdt_gen, old_gen, "at a fresh generation");
        // The dead key fails closed; the recycled key resolves.
        assert_eq!(ownership::binding_of(node, old_gen), None);
        assert_eq!(
            ownership::binding_of(node, recycled.cdt_gen),
            Some((device0(), claim_gen))
        );
        assert!(!CDT.lock().is_valid_at(node, old_gen));
        assert!(CDT.lock().is_valid_at(node, recycled.cdt_gen));
    }

    /// A recycled owner-root object index is a different root: the
    /// packed `(id, generation)` the record stores never satisfies
    /// `is_owned_by` for the recycled instance.
    #[test]
    fn recycled_owner_root_does_not_inherit_ownership() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        let owner_packed = pack_owner_root(target_handle.id, target_handle.generation);
        assert_eq!(
            ownership::owner_of(&device0()),
            Some((claim_gen, owner_packed))
        );
        assert!(ownership::is_owned_by(&device0(), owner_packed));

        // Free the root object and recreate — the registry index is
        // recycled at generation+1.
        space.test_free_cnode(target);
        let recycled = space.test_create_cnode(6).expect("recycled root");
        assert_eq!(recycled, target, "the index is recycled");
        let recycled_handle = space
            .test_handle_for(CapType::CNode, recycled)
            .expect("recycled handle");
        assert_ne!(
            recycled_handle.generation, target_handle.generation,
            "the generation bumped on recycle"
        );
        let recycled_packed =
            pack_owner_root(recycled_handle.id, recycled_handle.generation);
        assert!(
            !ownership::is_owned_by(&device0(), recycled_packed),
            "a recycled root id is a different OwningRoot"
        );
        // The record still names the dead instance — honestly.
        assert_eq!(
            ownership::owner_of(&device0()),
            Some((claim_gen, owner_packed))
        );
        let _ = cptr;
    }

    /// `pack_owner_root`/`unpack_owner_root` are exact inverses — the
    /// packed form the whole gate machinery compares is lossless.
    #[test]
    fn pack_owner_root_roundtrip_is_exact() {
        for (id, g) in [(0u64, 1u32), (63, 7), (u64::from(u32::MAX), u32::MAX)] {
            let packed = pack_owner_root(id, g);
            assert_eq!(
                unpack_owner_root(packed),
                (id, g),
                "roundtrip must be exact for ({id}, {g})"
            );
        }
    }
}
