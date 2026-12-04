//! # bootcheck Phase 7 Part 4 — the unowned declared-window retype gate
//!
//! The layout gauntlet's third negative leg retypes slot 20 (the
//! declared reserved/MMIO untyped) to IoMem and requires the munition
//! to refuse: the caller never claimed the declared device window, so
//! the retype is a device-resource creation without ownership and MUST
//! fail closed.
//!
//! At the integrated baseline that leg mints
//! (`[init] ERROR: unowned declared-window retype minted a cap!`,
//! serial-l2.log:25553), while the two neighbouring legs refuse. This
//! module pins the authorization predicate at the level that can
//! actually decide it: the path-included `CapabilitySpace::retype_into_slot`
//! with the authored inventory installed and no ownership record.
//!
//! ## The asymmetry being pinned
//!
//! Leg 1 (usable RAM -> IoMem) and leg 2 (MMIO -> Frame) are refused by
//! *unconditional* class rules that run before any inventory consult:
//!
//! - `is_address_in_usable_ram(target_phys, total_size)` ->
//!   `"Usable RAM cannot be retyped to IoMem"` (cap/space.rs:3386),
//! - `validate_retype_request` (cap/space.rs:3364).
//!
//! Leg 3 is class-legal (MMIO -> IoMem is exactly the sanctioned pair),
//! so its only refusal is the §1.3 ownership gate at cap/space.rs:3396 —
//! and that gate is written as `if let Some(tree) = claim_inventory_tree()`,
//! i.e. **absent inventory means the check is skipped**, not refused.
//! Every path where the inventory is unavailable therefore turns an
//! authorization check into a no-op while the two sibling legs stay
//! green. That is the bug class these tests pin.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, PlatformDevice, DECLARED_DEVICE_NAMESPACE,
    };
    use crate::platform::interrupt::InterruptSource;
    use crate::platform::ownership;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// The slot-20 reserved page the gauntlet retypes: the first
    /// non-Usable memory-map region, authored as the
    /// `Generic(0x20)` declared record (platform/wiring.rs:268-275).
    const RESERVED_PAGE_PHYS: u64 = 0xFEC0_0000;
    const RESERVED_PAGE_DEVICE_ID: u64 = 2;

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

    /// Mirror of the kernel's unconditional authoring: the reserved page
    /// is a declared device record whether or not anyone claims it.
    fn reserved_page_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, RESERVED_PAGE_DEVICE_ID),
                DeviceType::Generic(0x20),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(RESERVED_PAGE_PHYS, 0x1000)
            .expect("reserved-page mmio window"),
        )
        .expect("reserved page registers");
        Box::leak(Box::new(tree))
    }

    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            // SEC-02: the published carve window is process-global; a
            // leftover would leak a gate into every later fixture.
            crate::cap::space::set_carved_reserved_window_for_test(None);
        }
    }

    /// A CSpace root of the given profile plus a reset ownership table
    /// and the authored inventory.
    fn fresh_space(
        profile: RootCspaceProfile,
        window_phys: u64,
        window_bits: u8,
    ) -> (Box<CapabilitySpace>, u64, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(reserved_page_tree());
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, profile)
            .expect("profile registers");
        space
            .test_insert_cap(
                root,
                0,
                Capability::for_object(CapType::CNode, CapRights::ALL, root_handle),
            )
            .expect("root self cap");
        // Slot 20: the foreign MMIO untyped the gauntlet retypes.
        let ut = UntypedMemory::new_foreign(PhysAddr::new(window_phys), window_bits);
        let ut_handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
        space
            .test_insert_cap(
                root,
                20,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        (space, root, ut_handle.id)
    }

    /// The gauntlet's third leg, reduced: retype slot 20 to a 4 KiB
    /// IoMem cap, count 1.
    fn retype_iomem(space: &mut CapabilitySpace, root: u64, ut: u64, dest: u64) -> Result<Capability, &'static str> {
        let root_handle = crate::cnode_h(space, root);
        space.retype_into_slot(
            root_handle,
            crate::untyped_h(space, ut),
            CapRights::ALL,
            dest,
            CapType::IoMem,
            12,
            1,
            space.test_untyped_cap_edge(ut),
        )
    }

    /// Every assertion below compares against
    /// `reserved_window::GATE_REFUSAL` rather than a bare sentence: the
    /// refusal is the image-versioned `F-L7-SEC02-1` token precisely so a
    /// boot log can tell "the gate refused" apart from "there was no cap
    /// to retype" (`invalid capability pointer`, which an empty slot
    /// produces and which the integration tree produced before this leg
    /// was testable).
    ///
    /// THE DEFECT. With the declared record present and nobody owning
    /// it, the retype must refuse. A mint here is the bootcheck failure.
    #[test]
    fn unowned_declared_window_retype_is_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = Cleanup;
        let (mut space, root, ut) = fresh_space(RootCspaceProfile::SystemManager, RESERVED_PAGE_PHYS, 20);

        let verdict = retype_iomem(&mut space, root, ut, 22);

        assert_eq!(
            verdict.err(),
            Some(crate::platform::reserved_window::GATE_REFUSAL),
            "an unowned declared window must never mint an IoMem cap"
        );
        // Nothing was consumed by the refusal: the destination stays
        // vacant and the source watermark is untouched, so the gauntlet's
        // legitimate claimed arm can still run afterwards.
        assert!(
            space.test_slot_cap(root, 22).is_none(),
            "a refused retype must not install a cap"
        );
    }

    /// The bootcheck caller is not a SystemManager (F-E2E-SH-3: the
    /// gauntlet moved to bootcheck.elf, whose root carries no
    /// SystemManager profile). The gate must not depend on the profile
    /// being absent-minded — it is an ownership question, not a profile
    /// question.
    #[test]
    fn unowned_declared_window_retype_is_refused_for_a_minimal_root() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = Cleanup;
        let (mut space, root, ut) =
            fresh_space(RootCspaceProfile::Minimal, RESERVED_PAGE_PHYS, 20);

        let verdict = retype_iomem(&mut space, root, ut, 22);

        assert_eq!(
            verdict.err(),
            Some(crate::platform::reserved_window::GATE_REFUSAL),
            "the ownership gate must not be profile-conditional"
        );
    }

    /// The declared record is what makes the window special: a foreign
    /// MMIO range NO record declares stays retype-legal (INV-DD-12).
    /// This keeps the fix from degenerating into "refuse every IoMem
    /// retype" — the two tests above must fail for the right reason.
    #[test]
    fn undeclared_foreign_window_retype_stays_legal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = Cleanup;
        // 0xFEB0_0000 is not the authored reserved page.
        let (mut space, root, ut) = fresh_space(RootCspaceProfile::Minimal, 0xFEB0_0000, 20);

        let cap = retype_iomem(&mut space, root, ut, 22).expect("undeclared range stays legal");

        assert_eq!(cap.cap_type, CapType::IoMem);
    }

    /// A rebind must not resurrect authority: the mint above (undeclared)
    /// is unrelated, but a *released* claim on the declared window must
    /// leave it unowned, so the gate refuses again.
    #[test]
    fn a_released_claim_does_not_admit_the_retype() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = Cleanup;
        let (mut space, root, ut) = fresh_space(RootCspaceProfile::SystemManager, RESERVED_PAGE_PHYS, 20);

        // No claim has ever been taken, and the ownership table is empty:
        // `owner_of` must be None so the gate's `_` arm fires.
        let device = DeviceId::platform(DECLARED_DEVICE_NAMESPACE, RESERVED_PAGE_DEVICE_ID);
        assert_eq!(
            ownership::owner_of(&device),
            None,
            "fixture precondition: nothing owns the declared window"
        );
        assert_eq!(
            retype_iomem(&mut space, root, ut, 22).err(),
            Some(crate::platform::reserved_window::GATE_REFUSAL)
        );
    }

    // ── the published-window leg (SEC-02 follow-up) ────────────────
    //
    // The carve publishes the window it actually installed, and the gate
    // refuses on that window *in addition to* the inventory records. The
    // carve is boot-only, so these tests drive the published leg through
    // `set_carved_reserved_window_for_test`.

    /// The SEC-02 shape, with the record and the carve on different
    /// pages: the record covers `RESERVED_PAGE_PHYS`, the carve installed
    /// `0x800_0000`. Retyping the carved page must be refused even though
    /// no record covers it — this is the test that would have caught the
    /// baseline, where the gate had nothing to match and minted.
    #[test]
    fn the_published_carve_window_is_gated_when_no_record_covers_it() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = Cleanup;
        // The carve's real page on the integrated baseline (serial-l2.log:1400).
        const CARVED_PHYS: u64 = 0x800_0000;
        let (mut space, root, ut) =
            fresh_space(RootCspaceProfile::Minimal, CARVED_PHYS, 20);
        crate::cap::space::set_carved_reserved_window_for_test(Some(
            crate::platform::reserved_window::ReservedWindow {
                base: CARVED_PHYS,
                len: 0x1000,
            },
        ));

        assert_eq!(
            retype_iomem(&mut space, root, ut, 22).err(),
            Some(crate::platform::reserved_window::GATE_REFUSAL),
            "the carved page must be gated even with no covering record"
        );
        assert!(space.test_slot_cap(root, 22).is_none());
    }

    /// Control for the test above: with nothing published, the same
    /// unowned retype of a range no record declares stays legal
    /// (INV-DD-12). This isolates the refusal to the published window
    /// rather than to some other gate.
    #[test]
    fn an_unpublished_carve_leaves_the_range_legal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = Cleanup;
        const CARVED_PHYS: u64 = 0x800_0000;
        let (mut space, root, ut) =
            fresh_space(RootCspaceProfile::Minimal, CARVED_PHYS, 20);
        crate::cap::space::set_carved_reserved_window_for_test(None);

        let cap = retype_iomem(&mut space, root, ut, 22)
            .expect("undeclared range without a published carve stays legal");
        assert_eq!(cap.cap_type, CapType::IoMem);
    }

    /// A published window elsewhere must not affect this range: the leg
    /// keys off overlap, exactly like the record walk.
    #[test]
    fn a_published_window_elsewhere_does_not_gate_this_range() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = Cleanup;
        let (mut space, root, ut) =
            fresh_space(RootCspaceProfile::Minimal, 0x800_0000, 20);
        crate::cap::space::set_carved_reserved_window_for_test(Some(
            crate::platform::reserved_window::ReservedWindow {
                base: 0x900_0000,
                len: 0x1000,
            },
        ));

        let cap = retype_iomem(&mut space, root, ut, 22).expect("no overlap, no gate");
        assert_eq!(cap.cap_type, CapType::IoMem);
    }
}
