//! Phase 26.1 — claim↔handoff join pins (P26-R4, P26-R5, DQ-26-2/3).
//!
//! REAL behavioral coverage of the join the claim mint performs:
//! - A claim on a PCI-BDF target whose BDF names an ACTIVE
//!   `VIRTIO_DEVICES` entry mints the WORKING `VirtioDevice` handle —
//!   `object_ref` is the entry's table index, the exact shape the
//!   `SYS_VIRTIO_*` use-verbs resolve. The cap is bound to
//!   `(DeviceId, gen)` through the existing publication machinery.
//! - The claim-minted working handle consumes the entry's mint-once
//!   latch on install (`mark_handed_off`); `SYS_VIRTIO_BIND` on the same
//!   BDF fails closed — claim exclusivity (`claim_state`) is the record,
//!   the latch is the symmetric mechanism the bind path consults.
//! - Claim teardown releases the latch (DQ-26-2): a gen-N+1 re-claim
//!   mints a working handle again.
//! - A claim on a PCI target with a missing/mismatched/inactive entry
//!   keeps the tagged-inert encoding (`packed_target |
//!   CLAIM_HANDLE_TAG`) — the verbs fail closed on it.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{DeviceId, DeviceTree, DeviceType, PlatformDevice};
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::virtio::handoff::{
        self, entry_index_for_bdf, mint_device_capability, register_device, reset_devices,
        with_entry, HandoffError,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// The tag the inert handle carries (space.rs `CLAIM_HANDLE_TAG`).
    const CLAIM_HANDLE_TAG: u64 = 1 << 48;

    const CLAIMED_BDF: PciBdf = match PciBdf::new(0, 0, 4, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };
    const SECOND_BDF: PciBdf = match PciBdf::new(0, 0, 5, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };
    /// Device-tree record with no `VIRTIO_DEVICES` entry behind it.
    const UNJOINED_BDF: PciBdf = match PciBdf::new(0, 0, 6, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };

    fn dev_bdf(b: PciBdf) -> Bdf {
        Bdf {
            segment: b.segment(),
            bus: b.bus(),
            device: b.device(),
            function: b.function(),
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16) | ((bdf.device() as u64) << 11) | ((bdf.function() as u64) << 8)
    }

    /// A `VIRTIO_DEVICES` entry on `pci` — the mock device's own BDF is
    /// overridden so the entry is internally consistent.
    fn register_virtio(pci: PciBdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = dev_bdf(pci);
        register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            dev_bdf(pci),
        )
        .expect("virtio entry registers")
    }

    /// Inventory: plain PCI endpoint records (PciMsi primary — no
    /// Interrupt slot, no dma_scope) for every BDF the tests name.
    fn tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for bdf in [CLAIMED_BDF, SECOND_BDF, UNJOINED_BDF] {
            tree.register_device(PlatformDevice::new(
                DeviceId::Pci(bdf),
                DeviceType::Generic(0x30),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi { bdf, message: 0 },
            ))
            .expect("endpoint registers");
        }
        Box::leak(Box::new(tree))
    }

    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            reset_devices();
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
        reset_devices();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(tree());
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

    /// Claim the endpoint into the caller's own root; the window is a
    /// lone `DeviceHandle` at `base_slot`, anchor at `anchor_slot`.
    fn claim_pci(space: &mut CapabilitySpace, caller_cap: &Capability, bdf: PciBdf) -> u32 {
        space
            .device_claim(caller_cap, packed(0, pci_claim_id(bdf)), 0, 10, 0, 5)
            .expect("claim succeeds")
    }

    /// P26-R4: a claim on a PCI-BDF target whose BDF names an ACTIVE
    /// `VIRTIO_DEVICES` entry mints the WORKING handle — `object_ref` is
    /// the entry index the `SYS_VIRTIO_*` verbs resolve, bound to
    /// `(DeviceId, gen)` by the existing publication machinery.
    #[test]
    fn claim_on_active_entry_mints_working_handle() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let handle = register_virtio(CLAIMED_BDF);
        let device = DeviceId::Pci(CLAIMED_BDF);

        let claim_gen = claim_pci(&mut space, &caller_cap, CLAIMED_BDF);
        let cap = space.test_slot_cap(root, 10).expect("handle installed");
        assert_eq!(cap.cap_type, CapType::VirtioDevice);
        assert_eq!(
            cap.object_ref, handle,
            "working handle: object_ref is the table index, not the tagged target"
        );
        assert_eq!(
            cap.object_ref & CLAIM_HANDLE_TAG,
            0,
            "the join mints the untagged working encoding"
        );
        // The claim mask is the fixed §4 row-13 mask — identical to the
        // VIRTIO_BIND mint, and carrying READ which GET_STATUS requires.
        assert!(cap.has_right(CapRights::READ));
        assert!(cap.has_right(CapRights::WRITE));
        assert!(cap.has_right(CapRights::GRANT));
        assert!(cap.has_right(CapRights::REVOKE));
        // The resolution SYS_VIRTIO_GET_STATUS performs — cap cptr →
        // object_ref as table index → active entry — succeeds through
        // this handle.
        assert_eq!(
            with_entry(cap.object_ref, |e| e.active && e.bdf == dev_bdf(CLAIMED_BDF)),
            Some(true),
            "the handle resolves the live entry the verbs operate on"
        );
        // Bound to (DeviceId, gen) through the existing machinery.
        assert!(
            ownership::bindings_of(cap.cdt_node, cap.cdt_gen)
                .contains(&(device, claim_gen)),
            "handle edge bound to the claim record"
        );
        assert_eq!(ownership::claim_state(&device), Some(ClaimRecordState::Live));
        // P26-R5: install consumed the mint-once latch.
        assert_eq!(
            with_entry(handle, |e| e.handed_off),
            Some(true),
            "claim install marked the entry handed_off"
        );
    }

    /// P26-R5: `SYS_VIRTIO_BIND` on the same BDF fails closed while a
    /// claim is live (claim exclusivity, `claim_state`) — and the latch
    /// the claim set independently blocks the mint. A claim after a
    /// bind is denied by the same record (symmetric direction, pinned).
    #[test]
    fn bind_and_claim_on_same_bdf_are_mutually_exclusive() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;

        // claim → bind denied (both mechanisms).
        {
            let (mut space, root, caller_cap) = fresh_space();
            let handle = register_virtio(CLAIMED_BDF);
            claim_pci(&mut space, &caller_cap, CLAIMED_BDF);
            let root_h = crate::cnode_h(&space, root);
            assert_eq!(
                space.bind_virtio_to_cnode_slot(root_h, 0, 30, handle, CapRights::RW),
                Err("device ownership is already recorded"),
                "claim_state gates a bind on the claimed device"
            );
            assert!(
                space.test_slot_cap(root, 30).is_none(),
                "the refused bind installed nothing"
            );
            assert!(
                matches!(
                    mint_device_capability(handle, CapRights::RW),
                    Err(HandoffError::AlreadyHandedOff)
                ),
                "the claim's latch independently blocks the mint"
            );
        }

        // bind → claim denied (existing exclusivity — pinned).
        {
            let (mut space, root, caller_cap) = fresh_space();
            let handle = register_virtio(CLAIMED_BDF);
            let root_h = crate::cnode_h(&space, root);
            space
                .bind_virtio_to_cnode_slot(root_h, 0, 30, handle, CapRights::RW)
                .expect("bind succeeds on an unclaimed device");
            assert!(matches!(
                space.device_claim(&caller_cap, packed(0, pci_claim_id(CLAIMED_BDF)), 0, 10, 0, 5),
                Err(ClaimError::Claimed),
            ));
        }
    }

    /// P26-R5 / DQ-26-2: anchor revoke sweeps the handle (gen-1 dead,
    /// use-verbs fail on it) AND releases the latch — a gen-N+1
    /// re-claim mints a working handle again.
    #[test]
    fn revoke_releases_latch_and_reclaim_mints_working() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let handle = register_virtio(CLAIMED_BDF);
        let device = DeviceId::Pci(CLAIMED_BDF);

        let gen1 = claim_pci(&mut space, &caller_cap, CLAIMED_BDF);
        let dead = space.test_slot_cap(root, 10).expect("gen-1 handle");

        space.revoke_cap_in_slot(root, 5).expect("anchor revoke");

        // Gen-1 is dead: the slot is empty, the corpse resolves nothing,
        // and the use-verb resolution (index → active entry) that a
        // forged look-alike would need still names the entry — but the
        // cap itself is unusable, so no verb can reach it.
        assert!(space.test_slot_cap(root, 10).is_none());
        assert!(!space.cap_usable(&dead), "gen-1 handle is dead");
        assert_eq!(ownership::claim_state(&device), None, "claim released");
        assert_eq!(
            with_entry(handle, |e| e.handed_off),
            Some(false),
            "the sweep released the mint-once latch (DQ-26-2)"
        );

        let gen2 = claim_pci(&mut space, &caller_cap, CLAIMED_BDF);
        assert_ne!(gen1, gen2, "re-claim runs a fresh generation");
        let cap = space.test_slot_cap(root, 10).expect("gen-2 handle installed");
        assert_eq!(cap.cap_type, CapType::VirtioDevice);
        assert_eq!(cap.object_ref, handle, "gen-2 mints the working handle");
        assert_eq!(
            with_entry(cap.object_ref, |e| e.active),
            Some(true),
            "the re-claimed handle resolves a live entry again"
        );
        assert_eq!(ownership::claim_state(&device), Some(ClaimRecordState::Live));
    }

    /// P26-R4 (negative): a PCI claim whose BDF names NO active
    /// `VIRTIO_DEVICES` entry keeps the tagged-inert encoding — the
    /// use-verbs fail closed on it (the tag lifts `object_ref` far past
    /// the table bound).
    #[test]
    fn claim_without_entry_keeps_tagged_inert() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        // An entry exists — but for a different BDF (the "mismatched"
        // half of the ruling).
        register_virtio(CLAIMED_BDF);

        claim_pci(&mut space, &caller_cap, UNJOINED_BDF);
        let cap = space.test_slot_cap(root, 10).expect("handle installed");
        assert_eq!(cap.cap_type, CapType::VirtioDevice);
        let want = packed(0, pci_claim_id(UNJOINED_BDF)) | CLAIM_HANDLE_TAG;
        assert_eq!(
            cap.object_ref, want,
            "no active entry: the tagged-inert encoding is preserved"
        );
        assert!(
            with_entry(cap.object_ref, |e| e.active).is_none(),
            "the tagged object_ref resolves no table entry — verbs fail closed"
        );
        // The unrelated entry kept its latch free.
        assert_eq!(with_entry(0, |e| e.handed_off), Some(false));
    }

    /// P26-R4 (inactive): a claim on a REVOKED entry keeps the inert
    /// encoding too — `entry_index_for_bdf` only names live devices.
    #[test]
    fn claim_on_revoked_entry_keeps_tagged_inert() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let handle = register_virtio(CLAIMED_BDF);
        handoff::revoke_device(handle).expect("device revokes");
        assert_eq!(
            entry_index_for_bdf(dev_bdf(CLAIMED_BDF)),
            None,
            "an inactive entry resolves no index"
        );

        claim_pci(&mut space, &caller_cap, CLAIMED_BDF);
        let cap = space.test_slot_cap(root, 10).expect("handle installed");
        assert_ne!(
            cap.object_ref & CLAIM_HANDLE_TAG,
            0,
            "claim on a revoked entry stays tagged-inert"
        );
    }

    /// The working handle resolves the entry's OWN index — the claim on
    /// the second registered device lands `object_ref = 1`, never 0.
    #[test]
    fn working_handle_resolves_the_exact_table_index() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        register_virtio(CLAIMED_BDF);
        let second = register_virtio(SECOND_BDF);
        assert_eq!(second, 1, "precondition: second entry at index 1");

        claim_pci(&mut space, &caller_cap, SECOND_BDF);
        let cap = space.test_slot_cap(root, 10).expect("handle installed");
        assert_eq!(cap.object_ref, 1, "object_ref is the entry's own index");
        assert_eq!(
            with_entry(cap.object_ref, |e| e.bdf == dev_bdf(SECOND_BDF)),
            Some(true),
            "the index resolves the claimed BDF — not an off-by-one neighbour"
        );
        assert_eq!(
            entry_index_for_bdf(dev_bdf(SECOND_BDF)),
            Some(1),
            "the accessor agrees"
        );
    }

    /// DQ-26-3 + the fail-closed shape: the `SYS_VIRTIO_*` verb arms
    /// resolve `cap.object_ref` as the table index under the
    /// MAX_VIRTIO_DEVICES bound (a tagged-inert `object_ref` can never
    /// satisfy it), and possession of the typed cap is the check — no
    /// OwningRoot gate sits on the verb path.
    #[test]
    fn verb_arms_resolve_object_ref_bounded_source_pin() {
        let src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
        let get_status = src
            .find("SYS_VIRTIO_GET_STATUS =>")
            .expect("GET_STATUS arm exists");
        let arm = &src[get_status..get_status + 1400];
        assert!(
            arm.contains("let idx = cap.object_ref as usize;"),
            "the verb indexes the table by the handle's object_ref"
        );
        assert!(
            arm.contains("idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES"),
            "the index is bounded — a tagged object_ref fails closed"
        );
        assert!(
            arm.contains("Some(e) if e.active"),
            "the entry must be active for the verb to run"
        );
        assert!(
            !arm.contains("OwningRoot"),
            "DQ-26-3: no OwningRoot check on the use-verb path"
        );
    }
}
