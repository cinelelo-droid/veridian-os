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

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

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
                space.test_untyped_cap_edge(ut_id))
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
                space.test_untyped_cap_edge(ut_id))
            .expect("retype endpoint")
    }

    /// §2.4 clause 3: a Frame carved from an untyped keeps the parent alive
    /// when the parent CSpace is destroyed while a foreign cap to the frame
    /// survives.
    /// Re-aim (a-cnode-corr): F-CNODE-1-1 made retype products CHILDREN of
    /// the carving untyped's edge, so destroying the root revokes the
    /// untyped edge and the cascade kills every derived cap — including
    /// foreign-held clones that share the product edge. The frame is
    /// reclaimed, the pin releases, the untyped returns to the PMM.
    /// (The foreign-survival premise this test pinned WAS the
    /// revoke-totality loophole; the ParentRef pin's positive arm — a
    /// live child keeps its parent — is covered in r_cnode_corr.)
    #[test]
    fn untyped_free_is_refused_while_a_retyped_frame_lives() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, foreign) = fresh_space();

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let frame_cap = retype_frame_cap(&mut space, root, ut_id, 2);

        // The foreign CNode holds a cap sharing the product's edge.
        space
            .test_insert_cap(foreign, 0, frame_cap.clone())
            .expect("foreign frame cap");

        // Destroy root: the untyped edge's revoke cascades through the
        // derived product edge — the foreign cap dies with it.
        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.frames, 1, "derived frame freed by the cascade");
        assert_eq!(report.untypeds, 1, "untyped unpinned and freed");
        assert_eq!(report.untypeds_pinned, 0, "no live child pins it");
        assert!(
            space.untyped_object(ut_id).is_none(),
            "untyped slot reclaimed"
        );
        assert!(
            space.frame_object(frame_cap.object_ref).is_none(),
            "frame slot reclaimed"
        );

        // The PMM received the untyped range.
        assert!(!PMM.lock().take_free_log().is_empty());
    }

    /// §2.3: Endpoint is one of the carved object types that receives a
    /// parent reference and pins its source untyped.
    /// Re-aim (a-cnode-corr): under F-CNODE-1-1's derive-under-untyped,
    /// destroying the root revokes the untyped edge — the endpoint's
    /// product edge dies in the cascade, the foreign cap is swept, and
    /// the freed endpoint releases the pin: the untyped is reclaimed.
    /// The positive pin arm (a LIVE child keeps its parent) is pinned
    /// in r_cnode_corr via the non-revoke removal path.
    #[test]
    fn endpoint_child_pins_its_parent_untyped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, foreign) = fresh_space();

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 16, 4);
        let ep_cap = retype_endpoint_cap(&mut space, root, ut_id, 2);

        // Keep the endpoint live in the foreign CNode — its edge shares
        // the product edge, so the cascade sweeps it too.
        space
            .test_insert_cap(foreign, 0, ep_cap.clone())
            .expect("foreign endpoint cap");

        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.endpoints, 1, "derived endpoint freed by the cascade");
        assert_eq!(report.untypeds, 1, "untyped unpinned and freed");
        assert_eq!(report.untypeds_pinned, 0);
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
                space.test_untyped_cap_edge(ram_ut))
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
                space.test_untyped_cap_edge(io_handle.id))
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

// Orch4 step 1 (docs/design/2026-12-14-reclamacao-untyped.md): sub-Untyped
// watermark rewind when childless; root Untypeds never rewind.
#[cfg(test)]
mod orch4_rewind_tests {
    use crate::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE, GEN_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, ParentRef};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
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
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self cap");
        (space, root)
    }

    fn install_untyped(space: &mut CapabilitySpace, root: u64, slot: usize, base: u64) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(base), 16, 4);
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

    /// A sub-Untyped: a root Untyped (slot 1) plus a second one whose slot
    /// parent names it. Returns (root_ut_id, sub_ut_id).
    fn sub_untyped(space: &mut CapabilitySpace, root: u64) -> (u64, u64) {
        let parent_id = install_untyped(space, root, 1, 0xA0_0000);
        let sub_id = install_untyped(space, root, 2, 0xB0_0000);
        let pgen = crate::untyped_h(&*space, parent_id).generation;
        space.test_set_slot_parent(
            CapType::Untyped,
            sub_id,
            ParentRef::Untyped { index: parent_id as u16, generation: pgen },
        );
        (parent_id, sub_id)
    }

    fn carve(
        space: &mut CapabilitySpace,
        root: u64,
        ut_id: u64,
        dest: usize,
        ty: CapType,
        bits: u8,
        edged: bool,
    ) -> Capability {
        let edge = if edged {
            space.test_untyped_cap_edge(ut_id)
        } else {
            (CDT_NODE_NONE, GEN_NONE)
        };
        space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                dest as u64,
                ty,
                bits,
                1,
                edge,
            )
            .expect("retype")
    }

    fn wm(space: &CapabilitySpace, id: u64) -> u64 {
        space.untyped_object(id).expect("untyped").watermark
    }

    #[test]
    fn revoke_with_all_children_dead_rewinds_sub_untyped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (_p, sub) = sub_untyped(&mut space, root);
        carve(&mut space, root, sub, 3, CapType::Endpoint, 6, true);
        carve(&mut space, root, sub, 4, CapType::Endpoint, 6, true);
        assert!(wm(&space, sub) > 0);
        // pm-style: revoke each child cap (the sub-Untyped cap itself stays).
        space.revoke_cap_in_slot(root, 3).expect("revoke child 1");
        assert!(wm(&space, sub) > 0, "one child still live: unchanged");
        space.revoke_cap_in_slot(root, 4).expect("revoke child 2");
        assert_eq!(wm(&space, sub), 0, "no live child: watermark rewound");
        // Re-carvable from offset 0.
        carve(&mut space, root, sub, 3, CapType::Endpoint, 6, true);
        assert_eq!(wm(&space, sub), 64);
    }

    #[test]
    fn live_child_blocks_rewind() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (_p, sub) = sub_untyped(&mut space, root);
        // One child outside the untyped edge survives the revoke.
        carve(&mut space, root, sub, 3, CapType::Endpoint, 6, false);
        carve(&mut space, root, sub, 4, CapType::Endpoint, 6, true);
        let before = wm(&space, sub);
        space.revoke_cap_in_slot(root, 4).expect("revoke");
        assert_eq!(wm(&space, sub), before, "a live child pins the watermark");
    }

    #[test]
    fn mapped_or_dma_pinned_frame_blocks_rewind() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (_p, sub) = sub_untyped(&mut space, root);
        let f = carve(&mut space, root, sub, 3, CapType::Frame, 12, true);
        // A recorded translation whose VSpace was never registered: the
        // reclaim retains the frame (fail-closed), so the range stays pinned.
        let root_h = crate::cnode_h(&*space, root);
        space
            .frame_object_mut(f.object_ref)
            .expect("frame")
            .add_mapping(PhysAddr::new(0x7000_0000), 0x4000_0000, 0, root_h)
            .expect("record mapping");
        let before = wm(&space, sub);
        assert!(before > 0);
        space.revoke_cap_in_slot(root, 3).expect("revoke");
        assert_eq!(wm(&space, sub), before, "mapped frame pins the range");

        // DMA-pinned frame likewise.
        let (mut space, root) = fresh_space();
        let (_p, sub) = sub_untyped(&mut space, root);
        let f = carve(&mut space, root, sub, 3, CapType::Frame, 12, true);
        space.test_pin_frame_dma(f.object_ref);
        let before = wm(&space, sub);
        space.revoke_cap_in_slot(root, 3).expect("revoke");
        assert_eq!(wm(&space, sub), before, "dma-pinned frame pins the range");
    }

    #[test]
    fn root_untyped_never_rewinds() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let ut = install_untyped(&mut space, root, 1, 0xA0_0000);
        carve(&mut space, root, ut, 3, CapType::Endpoint, 6, true);
        let before = wm(&space, ut);
        assert!(before > 0);
        space.revoke_cap_in_slot(root, 3).expect("revoke child of root untyped");
        assert_eq!(wm(&space, ut), before, "ParentRef::None untyped never auto-resets");
        assert_eq!(space.rewind_childless_sub_untypeds(), 0);
    }

    #[test]
    fn domain_exit_rewinds_sub_untyped_in_surviving_space() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (_p, sub) = sub_untyped(&mut space, root);
        let other = space.test_create_cnode(5).expect("other root");
        space
            .test_insert_cap(other, 0, Capability::new(CapType::CNode, CapRights::ALL, other))
            .expect("self cap");
        // Child lives in `other`'s tree; the sub-Untyped is in `root`.
        carve(&mut space, root, sub, 3, CapType::Endpoint, 6, false);
        space.destroy_cspace_on_exit(other).expect("exit unrelated domain");
        assert!(wm(&space, sub) > 0, "child still live in root: unchanged");
        space.destroy_cspace_on_exit(root).expect("exit owner");
        // Sub-Untyped itself is reclaimed with its domain; no stale watermark.
        assert!(space.untyped_object(sub).is_none() || wm(&space, sub) == 0);
    }

    fn try_retype(
        space: &mut CapabilitySpace,
        root: u64,
        ut_id: u64,
        dest: usize,
        ty: CapType,
        bits: u8,
    ) -> Result<Capability, &'static str> {
        space.retype_into_slot(
            crate::cnode_h(&*space, root),
            crate::untyped_h(&*space, ut_id),
            CapRights::ALL,
            dest as u64,
            ty,
            bits,
            1,
            (CDT_NODE_NONE, GEN_NONE),
        )
    }

    /// Orch4 hardening: root Untyped -> sub-Untyped is allowed.
    #[test]
    fn root_untyped_retypes_into_sub_untyped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let rid = install_untyped(&mut space, root, 1, 0xA0_0000);
        assert!(try_retype(&mut space, root, rid, 3, CapType::Untyped, 12).is_ok());
        assert!(wm(&space, rid) > 0);
    }

    /// Orch4 hardening: sub-Untyped -> Untyped is refused, no state moved.
    #[test]
    fn sub_untyped_cannot_nest_untyped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (_p, sub) = sub_untyped(&mut space, root);
        let before = wm(&space, sub);
        let r = try_retype(&mut space, root, sub, 3, CapType::Untyped, 12);
        assert_eq!(r.err(), Some("nested Untyped retype refused"));
        assert_eq!(wm(&space, sub), before, "watermark unchanged on refusal");
        let cn = space.cnode(root).expect("root cnode");
        assert!(cn.get(3).is_none(), "destination slot stays empty");
    }

    /// Orch4 hardening: non-Untyped objects still carve from a sub-Untyped.
    #[test]
    fn sub_untyped_still_retypes_endpoint_and_frame() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (_p, sub) = sub_untyped(&mut space, root);
        assert!(try_retype(&mut space, root, sub, 3, CapType::Endpoint, 6).is_ok());
        assert!(try_retype(&mut space, root, sub, 4, CapType::Frame, 12).is_ok());
    }

    /// F-UR-1: re-carved Frames are zeroed at the carve, not at the rewind.
    #[test]
    fn recarve_scrub_is_at_the_frame_carve() {
        let src = include_str!("../../../src/cap/space.rs");
        let scrub = src.find("write_bytes(frame_ptr.add(offset), 0, chunk)").expect("scrub");
        let guard = src[..scrub].rfind("if object_type == CapType::Frame").expect("guard");
        assert!(scrub - guard < 1500, "scrub sits under the Frame-only carve guard");
    }
}
