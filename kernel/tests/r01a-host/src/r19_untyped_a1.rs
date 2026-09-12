//! FASE 19.6 / R-19-2 slice 2 — parent references and untyped pin rules.
//!
//! Tests that:
//! - a live child (Frame, Endpoint, ...) carved from an untyped pins the
//!   parent untyped and prevents its PMM return;
//! - the parent reference uses the exact untyped index and generation, so
//!   a stale reference cannot pin a reused slot;
//! - the untyped is returned with the exact recorded PMM order;
//! - the untyped only returns after its last child dies.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, ParentRef};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root, foreign)
    }

    fn install_untyped(
        space: &mut CapabilitySpace,
        root: u64,
        slot: usize,
        base: u64,
        size_bits: u8,
        order: u8,
    ) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(base), size_bits, order);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    fn retype_frame_cap(
        space: &mut CapabilitySpace,
        root: u64,
        ut_id: u64,
        dest_slot: usize,
    ) -> Capability {
        space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                dest_slot as u64,
                CapType::Frame,
                12,
                1,
            )
            .expect("retype frame")
    }

    fn retype_endpoint_cap(
        space: &mut CapabilitySpace,
        root: u64,
        ut_id: u64,
        dest_slot: usize,
    ) -> Capability {
        space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                dest_slot as u64,
                CapType::Endpoint,
                6,
                1,
            )
            .expect("retype endpoint")
    }

    /// §2.4 clause 3: a Frame carved from an untyped keeps the parent alive
    /// when the parent CSpace is destroyed while a foreign cap to the frame
    /// survives.
    #[test]
    fn untyped_free_is_refused_while_a_retyped_frame_lives() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, foreign) = fresh_space();

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let frame_cap = retype_frame_cap(&mut space, root, ut_id, 2);

        // Insert an independent root cap to the frame in the foreign CNode.
        space
            .test_insert_cap(foreign, 0, frame_cap.clone())
            .expect("foreign frame cap");

        // Destroy root. The frame is still live in `foreign`, so the untyped
        // must not be freed.
        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.frames, 0, "foreign frame must not be freed");
        assert_eq!(report.untypeds, 0, "untyped must stay pinned");
        assert_eq!(report.untypeds_pinned, 1, "pinned count");
        assert!(
            space.untyped_object(ut_id).is_some(),
            "untyped slot stays live"
        );
        assert!(
            space.frame_object(frame_cap.object_ref).is_some(),
            "frame slot stays live"
        );

        // The PMM did not receive the untyped range.
        assert!(PMM.lock().take_free_log().is_empty());
    }

    /// §2.3: Endpoint is one of the carved object types that receives a
    /// parent reference and pins its source untyped.
    #[test]
    fn endpoint_child_pins_its_parent_untyped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, foreign) = fresh_space();

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 16, 4);
        let ep_cap = retype_endpoint_cap(&mut space, root, ut_id, 2);

        // Keep the endpoint live in the foreign CNode.
        space
            .test_insert_cap(foreign, 0, ep_cap.clone())
            .expect("foreign endpoint cap");

        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.endpoints, 0, "foreign endpoint must not be freed");
        assert_eq!(report.untypeds, 0, "untyped pinned by live endpoint");
        assert_eq!(report.untypeds_pinned, 1);
    }

    /// §2.4/§2.8: a reused untyped slot has a new generation, so a stale
    /// `ParentRef::Untyped { index, old_generation }` does not match it.
    #[test]
    fn stale_parent_reference_does_not_pin_a_reused_untyped_slot() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();

        // First untyped: create, retype, and capture its generation.
        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let _ = retype_frame_cap(&mut space, root, ut_id, 2);
        let old_gen = space
            .test_slot_cap(root, 1)
            .expect("untyped capability")
            .object_gen;

        // Destroy the first root: the frame and the untyped go away.
        let report = space.destroy_cspace(root).expect("destroy first root");
        assert_eq!(report.untypeds, 1, "first untyped frees after child dies");
        assert_eq!(report.frames, 1);

        // Reuse the same slot with a new untyped (new generation).
        let root2 = space.test_create_cnode(6).expect("root 2");
        space
            .test_insert_cap(
                root2,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root2),
            )
            .expect("root 2 self cap");

        // New untyped at the same index as the old one.
        let new_ut = UntypedMemory::new_owned(PhysAddr::new(0xB0_0000), 20, 5);
        let new_handle = space.alloc_untyped(new_ut).expect("alloc new untyped");
        assert_eq!(new_handle.id, ut_id, "same slot reused");
        assert!(
            new_handle.generation > old_gen,
            "new untyped has a fresh generation"
        );
        space
            .test_insert_cap(
                root2,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, new_handle),
            )
            .expect("new untyped cap");

        // Create a fake frame and stamp it with the *old* parent reference.
        let stale_frame = space.test_create_frame(root2, 2).expect("fake frame");
        space.test_set_slot_parent(
            CapType::Frame,
            stale_frame,
            ParentRef::Untyped {
                index: ut_id as u16,
                generation: old_gen,
            },
        );

        // The stale parent must not pin the new untyped.
        assert!(
            !space.test_untyped_has_live_child(new_handle.id),
            "stale parent reference cannot pin a reused, new-generation untyped"
        );

        // Destroy root2: the fake frame is freed, the new untyped has no
        // children, so it is freed too.
        let report2 = space.destroy_cspace(root2).expect("destroy root 2");
        assert_eq!(report2.frames, 1, "fake frame freed");
        assert_eq!(report2.untypeds, 1, "new untyped freed (not pinned)");
        assert_eq!(report2.untypeds_pinned, 0);
    }

    /// §2.3: the untyped free passes the recorded `PmmOwned { order }` to
    /// `PMM::free`, not a size-derived order.
    #[test]
    fn untyped_returns_exactly_its_allocation_order() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();

        // size_bits=20 would naively imply order 8; provenance records 5.
        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let _ = retype_frame_cap(&mut space, root, ut_id, 2);

        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.frames, 1);
        assert_eq!(report.untypeds, 1);

        // Verify the PMM received the exact recorded order.
        let log = PMM.lock().take_free_log();
        assert_eq!(log.len(), 1, "exactly one PMM free");
        assert_eq!(log[0].0, PhysAddr::new(0xA0_0000), "exact untyped base");
        assert_eq!(log[0].1, 5, "recorded allocation order");
        assert_eq!(log[0].2, Ok(()), "free succeeded");
    }

    /// §2.5: the untyped is only freed at rank 6 after all carved children
    /// have been considered at residual rank 5.
    #[test]
    fn untyped_range_returns_after_the_last_child_dies() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let frame_cap = retype_frame_cap(&mut space, root, ut_id, 2);

        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.frames, 1);
        assert_eq!(report.untypeds, 1);

        // Event log order: child (Frame) at residual rank 5, then untyped
        // at terminal rank 6.  The `events` vector itself is ordered by
        // teardown sequence; compare positions, not object IDs.
        let ut_pos = report
            .events
            .iter()
            .position(|e| e.0 == CapType::Untyped)
            .expect("untyped event");
        let frame_pos = report
            .events
            .iter()
            .position(|e| e.0 == CapType::Frame)
            .expect("frame event");
        assert_eq!(report.events[ut_pos].2, 6, "untyped must free at rank 6");
        assert_eq!(report.events[frame_pos].2, 5, "frame child must free at rank 5");
        assert!(
            frame_pos < ut_pos,
            "frame event precedes untyped event"
        );

        // The child frame is gone; the untyped was returned.
        assert!(space.frame_object(frame_cap.object_ref).is_none());
        let log = PMM.lock().take_free_log();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].0, PhysAddr::new(0xA0_0000));
    }

    /// §8.3-6: EVERY retype product stamps the exact parent (untyped
    /// index + slot generation) — table-driven over all six retypeable
    /// types. The five RAM-carved products come from an owned untyped;
    /// IoMem requires a Foreign (non-usable-RAM) source per the address
    /// gate.
    /// Mutation criterion: removing any single `parent = parent_ref`
    /// assignment inside `retype_into_slot` fails that type's row.
    #[test]
    fn all_six_retype_products_stamp_exact_parent() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();

        let ram_ut = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let io_ut = UntypedMemory::new_foreign(PhysAddr::new(0xFEC0_0000), 16);
        let io_handle = space.alloc_untyped(io_ut).expect("alloc io untyped");
        space
            .test_insert_cap(
                root,
                3,
                Capability::for_object(CapType::Untyped, CapRights::ALL, io_handle),
            )
            .expect("io untyped cap");
        let ram_gen = space
            .test_slot_cap(root, 1)
            .expect("ram ut cap")
            .object_gen;
        let io_gen = space
            .test_slot_cap(root, 3)
            .expect("io ut cap")
            .object_gen;

        // (type, size_bits) — the exact sizes `validate_retype_request`
        // enforces; every row must stamp `ParentRef::Untyped` exactly.
        const CASES: &[(CapType, u8)] = &[
            (CapType::Endpoint, 6),
            (CapType::Notification, 6),
            (CapType::CNode, 4),
            (CapType::Tcb, 11),
            (CapType::Frame, 12),
        ];
        for (i, (ty, bits)) in CASES.iter().enumerate() {
            let cap = space
                .retype_into_slot(
                    crate::cnode_h(&*space, root),
                    crate::untyped_h(&*space, ram_ut),
                    CapRights::ALL,
                    (10 + i) as u64,
                    *ty,
                    *bits,
                    1,
                )
                .unwrap_or_else(|e| panic!("retype {ty}: {e}"));
            let parent = space
                .test_slot_parent(*ty, cap.object_ref)
                .unwrap_or_else(|| panic!("{ty}: no parent recorded"));
            assert_eq!(
                parent,
                ParentRef::Untyped {
                    index: ram_ut as u16,
                    generation: ram_gen
                },
                "{ty}: exact parent stamp"
            );
        }
        let iomem_cap = space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                io_handle,
                CapRights::ALL,
                20,
                CapType::IoMem,
                12,
                1,
            )
            .expect("retype iomem");
        let parent = space
            .test_slot_parent(CapType::IoMem, iomem_cap.object_ref)
            .expect("iomem parent");
        assert_eq!(
            parent,
            ParentRef::Untyped {
                index: io_handle.id as u16,
                generation: io_gen
            },
            "IoMem: exact parent stamp"
        );
    }
}
