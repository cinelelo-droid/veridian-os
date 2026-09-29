//! Phase 31.8 (p31/8-bounded): host pins for the bounded-resource
//! teardown corrective —
//!
//! * (N6 exhaustion surface) `map_range` interval coalescing: a commit
//!   that abuts a live interval on BOTH the gpa and hpa axes under the
//!   same perms merges in place instead of consuming a tracker slot —
//!   including a mergeable commit on a FULL tracker, which needs no
//!   slot at all.
//! * (N6 ratified semantic) interior `unmap_4k` on a full tracker is a
//!   transient refuse-before-backend — never a partial unmap — and a
//!   dying frame whose translation cannot split is retained
//!   fail-closed (never freed under a live PTE) until a slot frees and
//!   the orphan sweep re-drives the consult.
//! * (F-30-06-1) `destroy_cspace`'s Phase-2 candidate table is sized
//!   past the whole registry population (16384 > 13680) in a shared
//!   static workspace — a tree carrying >256 distinct live objects now
//!   destroys cleanly instead of refusing `cspace object overflow`.
//! * (DQ-31-1(a)) `MAX_IO_INTERCEPTS` is 64 — the refuse-when-full
//!   edge moved; the behavior at it is unchanged.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::source_pins::read_anchor;
    use crate::syscall as abi;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        // PENDING_RECLAIM is kernel-global — flush siblings' leftovers so
        // a foreign ObjectHandle can never claim one of this space's
        // objects during the teardown pin's drain.
        CapabilitySpace::test_clear_pending_reclaim();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        // Re-aim (W4 KI-2): radix 8 — the full-tracker pins fill
        // MAX_GMEM_MAPPINGS (64) extents through a window whose source
        // frames need ~100 root slots, past radix-6's 64.
        let root = space.test_create_cnode(8).expect("root CNode");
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
        // Re-aim (W4 KI-2): the shift is the ROOT's radix (now 8).
        2 | (slot << 8)
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                auth_slot,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
    }

    /// Same fixture as r30_2: a Vm + derived GuestMemory and a *window*
    /// CNode of `count` contiguous 4 KiB frames (root slots
    /// `first_frame_slot..` ⇒ contiguous phys bases; copied into window
    /// slots `0..count`).  Destination layout: 4 = authority, 5 = vm
    /// cap, 8 = gmem cap, 10 = window CNode cap.
    fn model_vm_with_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        count: usize,
        first_frame_slot: usize,
    ) -> (u64, u64, u64) {
        install_authority(space, root, 4);
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;

        // Re-aim (W4 KI-2): size the window to the request — the
        // full-tracker pins fill MAX_GMEM_MAPPINGS extents through it.
        let mut window_radix = 4u8;
        while (1usize << window_radix) < count {
            window_radix += 1;
        }
        let window = space.test_create_cnode(window_radix).expect("window CNode");
        space
            .test_insert_cap(
                destination,
                10,
                Capability::new(CapType::CNode, CapRights::WRITE, window),
            )
            .expect("window cnode cap");

        for i in 0..count {
            // test_create_frame pins phys_base = 0x1_0000_0000 +
            // slot·4KiB — consecutive root slots give a contiguous run.
            space
                .test_create_frame(root, first_frame_slot + i)
                .expect("frame");
            space
                .test_copy_cap(
                    root,
                    (first_frame_slot + i) as u64,
                    dest_cptr(10),
                    i,
                )
                .expect("copy frame into window");
        }

        (gmem_id, dest_cptr(8), dest_cptr(10))
    }

    fn gmem_of<'a>(space: &'a CapabilitySpace, gmem_id: u64) -> &'a vm::GuestMemoryObject {
        space.gmem_object(gmem_id).expect("gmem object")
    }

    /// 31.8/N6: a gpa- and hpa-adjacent same-perms commit extends the
    /// live interval's tail — one slot where two used to be spent.
    #[test]
    fn map_range_merges_an_adjacent_same_perms_commit() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 8, 20);
        let root_h = crate::cnode_h(&*space, root);
        let rw = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, rw)
            .expect("first window");
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_4000, 4, 4, rw)
            .expect("adjacent window merges");

        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(
            gmem.mappings.len(),
            1,
            "an adjacent contiguous same-perms commit must not spend a slot"
        );
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, 0x2_0000);
        assert_eq!(iv.len_pages, 8);
        assert_eq!(iv.hpa_base, 0x1_0000_0000 + 20 * 4096);
        assert_eq!(iv.perms, rw);
    }

    /// The merge also covers the prepend edge — the interval's base
    /// moves down to the new commit's start.
    #[test]
    fn map_range_merges_a_prepended_run() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 8, 20);
        let root_h = crate::cnode_h(&*space, root);
        let rw = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_4000, 4, 4, rw)
            .expect("tail window");
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, rw)
            .expect("head window prepends");

        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(gmem.mappings.len(), 1);
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, 0x2_0000);
        assert_eq!(iv.hpa_base, 0x1_0000_0000 + 20 * 4096);
        assert_eq!(iv.len_pages, 8);
    }

    /// A commit that lands between two mergeable intervals fuses all
    /// three — and frees the absorbed slot.
    #[test]
    fn map_range_bridges_two_intervals_and_frees_the_slot() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 12, 20);
        let root_h = crate::cnode_h(&*space, root);
        let rw = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, rw)
            .expect("left");
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_8000, 4, 8, rw)
            .expect("right");
        assert_eq!(gmem_of(&space, gmem_id).mappings.len(), 2);

        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_4000, 4, 4, rw)
            .expect("bridge commit");

        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(
            gmem.mappings.len(),
            1,
            "the bridge merge consumes the new run AND the absorbed slot"
        );
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, 0x2_0000);
        assert_eq!(iv.len_pages, 12);
        assert_eq!(iv.hpa_end(), 0x1_0000_0000 + 32 * 4096);
    }

    /// Coalescing needs BOTH axes adjacent under the same perms — a
    /// perms mismatch or an hpa gap leaves a distinct interval.
    #[test]
    fn map_range_coalescing_needs_both_axes_and_same_perms() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 8, 20);
        let root_h = crate::cnode_h(&*space, root);
        let r = abi::GMAP_PERM_READ as u8;
        let rw = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, r)
            .expect("read window");
        // Contiguous hpa, adjacent gpa — but different perms.
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_4000, 4, 4, rw)
            .expect("perms-mismatched adjacent window");
        assert_eq!(
            gmem_of(&space, gmem_id).mappings.len(),
            2,
            "a perms mismatch never coalesces"
        );

        // gpa abuts the first interval's head under the same perms, but
        // the backing run is disjoint (root slots 40..43 ⇒ hpa far
        // below the window run) — no merge.
        for i in 0..4usize {
            space
                .test_create_frame(root, 40 + i)
                .expect("disjoint frame");
            space
                .test_copy_cap(root, (40 + i) as u64, dest_cptr(10), 8 + i)
                .expect("disjoint frame into window");
        }
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x1_c000, 4, 8, r)
            .expect("hpa-gapped adjacent window");
        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(
            gmem.mappings.len(),
            3,
            "an hpa gap never coalesces even at the same perms"
        );
        assert_eq!(gmem.mappings[2].gpa_base, 0x1_c000);
        assert_eq!(gmem.mappings[2].hpa_base, 0x1_0000_0000 + 40 * 4096);
    }

    /// N6 fix pin: a mergeable commit consumes NO slot — it lands on a
    /// full tracker where a disjoint commit still refuses.
    #[test]
    fn map_range_merges_on_a_full_tracker() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        // Re-aim (W4 KI-2): "full" keys on MAX_GMEM_MAPPINGS — the
        // interval + (cap − 1) gpa-gapped single-page window commits.
        // Window slot 16 (its source phys abuts the interval's run)
        // is held back for the merge commit, so singles draw from 17.
        let (gmem_id, gmem_cptr, window_cptr) = model_vm_with_window(
            &mut space,
            root,
            destination,
            16 + vm::MAX_GMEM_MAPPINGS,
            20,
        );
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x4_0000, 16, 0, 1)
            .expect("16-page window");
        for i in 0..(vm::MAX_GMEM_MAPPINGS as u64 - 1) {
            space
                .gmem_map_range(
                    root_h,
                    gmem_cptr,
                    window_cptr,
                    0x8_0000 + i * 0x2000,
                    1,
                    17 + i,
                    1,
                )
                .expect("single-page window commit");
        }
        assert_eq!(gmem_of(&space, gmem_id).mappings.len(), vm::MAX_GMEM_MAPPINGS);

        // Window slot 16's phys follows the interval's run — the
        // commit at gpa 0x5_0000 abuts the big interval on both axes
        // and merges despite the full tracker.
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x5_0000, 1, 16, 1)
            .expect("a merge needs no tracker slot");
        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(gmem.mappings.len(), vm::MAX_GMEM_MAPPINGS);
        assert_eq!(gmem.mappings[0].len_pages, 17);

        // A non-mergeable commit on the same full tracker still fails
        // closed — the probe gpa sits past the (cap-sized) singles run.
        space.test_create_frame(root, 200).expect("overflow frame");
        let overflow = space.gmem_map(root_h, gmem_cptr, 200, 0x400_0000, 1);
        assert!(matches!(overflow, Err(VmmError::OutOfMemory(_))), "overflow commit returned {:?}", overflow);
    }

    /// N6 ratified semantic at the tracker: interior-on-full refuses
    /// BEFORE the backend (the interval is untouched) and the same
    /// call succeeds once a slot frees — transient, never partial.
    #[test]
    fn unmap_4k_interior_on_full_refuses_then_drains() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        // Re-aim (W4 KI-2): "full" keys on MAX_GMEM_MAPPINGS — the
        // interval + (cap − 1) gpa-gapped single-page window commits
        // drawn from window slots 16.. fill the tracker.
        let (gmem_id, gmem_cptr, window_cptr) = model_vm_with_window(
            &mut space,
            root,
            destination,
            16 + vm::MAX_GMEM_MAPPINGS,
            20,
        );
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x4_0000, 16, 0, 1)
            .expect("16-page window");
        for i in 0..(vm::MAX_GMEM_MAPPINGS as u64 - 1) {
            space
                .gmem_map_range(
                    root_h,
                    gmem_cptr,
                    window_cptr,
                    0x8_0000 + i * 0x2000,
                    1,
                    16 + i,
                    1,
                )
                .expect("single-page window commit");
        }
        assert_eq!(gmem_of(&space, gmem_id).mappings.len(), vm::MAX_GMEM_MAPPINGS);

        // Interior split needs one more slot — refuse, zero mutation.
        assert!(matches!(
            space.gmem_unmap(root_h, gmem_cptr, 0x4_8000),
            Err(VmmError::OutOfMemory(_))
        ));
        assert_eq!(gmem_of(&space, gmem_id).mappings[0].len_pages, 16);

        // A whole-interval unmap (len==1 → remove, never a split)
        // frees a slot; the retried interior unmap then splits.
        space
            .gmem_unmap(root_h, gmem_cptr, 0x8_0000)
            .expect("drain one slot");
        assert_eq!(
            gmem_of(&space, gmem_id).mappings.len(),
            vm::MAX_GMEM_MAPPINGS - 1
        );
        space
            .gmem_unmap(root_h, gmem_cptr, 0x4_8000)
            .expect("interior unmap retries cleanly");
        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(gmem.mappings.len(), vm::MAX_GMEM_MAPPINGS);
        assert_eq!(gmem.mappings[0].len_pages, 8);
        assert_eq!(gmem.mappings[1].gpa_base, 0x4_9000);
        assert_eq!(gmem.mappings[1].len_pages, 7);
    }

    /// N6 ratified semantic at the consumer: a dying frame whose gpa is
    /// interior to a saturated interval is retained fail-closed —
    /// never freed under a live PTE — and the orphan sweep's re-drive
    /// frees it once a slot frees.
    #[test]
    fn frame_death_on_a_full_tracker_retains_then_drains() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        // Re-aim (W4 KI-2): "full" keys on MAX_GMEM_MAPPINGS — the
        // interval + (cap − 1) gpa-gapped single-page window commits
        // drawn from window slots 16.. fill the tracker.
        let (gmem_id, gmem_cptr, window_cptr) = model_vm_with_window(
            &mut space,
            root,
            destination,
            16 + vm::MAX_GMEM_MAPPINGS,
            20,
        );
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x4_0000, 16, 0, 1)
            .expect("16-page window");
        for i in 0..(vm::MAX_GMEM_MAPPINGS as u64 - 1) {
            space
                .gmem_map_range(
                    root_h,
                    gmem_cptr,
                    window_cptr,
                    0x8_0000 + i * 0x2000,
                    1,
                    16 + i,
                    1,
                )
                .expect("single-page window commit");
        }
        assert_eq!(gmem_of(&space, gmem_id).mappings.len(), vm::MAX_GMEM_MAPPINGS);

        // Root slot 21's phys is interior to the big interval's hpa
        // run (gpa 0x4_1000) — the frame-death consult needs a split
        // slot the full tracker does not have.
        let frame_id = space.test_slot_cap(root, 21).unwrap().object_ref;
        space
            .revoke_cap_in_slot(root, 21)
            .expect("revoke the interior frame's cap");
        assert!(
            space.frame_object(frame_id).is_some(),
            "retained fail-closed — never a free under a live PTE"
        );
        assert_eq!(
            gmem_of(&space, gmem_id).mappings[0].len_pages,
            16,
            "the live translation is untouched while the frame is held"
        );

        // Drain: unmapping a whole singleton interval frees a slot;
        // the orphan sweep re-drives the consult, splits, and frees.
        space
            .gmem_unmap(root_h, gmem_cptr, 0x8_0000)
            .expect("free a tracker slot");
        space.orphan_sweep(usize::MAX);
        assert!(
            space.frame_object(frame_id).is_none(),
            "the retained frame drains once a split slot exists"
        );
        assert!(
            gmem_of(&space, gmem_id)
                .mappings
                .iter()
                .all(|iv| !iv.covers_hpa(0x1_0000_0000 + 21 * 4096)),
            "the dead frame's page is out of the translation"
        );
    }

    /// F-30-06-1: the Phase-2 candidate table is sized past the whole
    /// registry population — a tree carrying >256 distinct live objects
    /// destroys cleanly (the old 256-entry preflight refused with
    /// `cspace object overflow`).
    #[test]
    fn destroy_cspace_past_the_256_candidate_bound() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _destination) = fresh_space();

        // A radix-10 child cnode inside the tree holds the bulk set:
        // 300 distinct live Frame objects.
        let bulk = space.test_create_cnode(10).expect("bulk CNode");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, bulk),
            )
            .expect("bulk cnode cap in root");
        let mut frame_ids = Vec::new();
        for i in 0..300usize {
            frame_ids.push(space.test_create_frame(bulk, i).expect("bulk frame"));
        }

        let report = space.destroy_cspace(root).expect("destroy over >256 candidates");
        assert_eq!(report.frames, 300);
        for id in frame_ids {
            assert!(space.frame_object(id).is_none(), "frame {id} reclaimed");
        }
        // The tree itself is gone too.
        assert!(space.cnode(bulk).is_none());
        assert!(space.cnode(root).is_none());
    }

    /// DQ-31-1(a): `MAX_IO_INTERCEPTS` is 64 — the per-Vm table admits
    /// 64 records and the 65th fails closed, same edge as before.
    #[test]
    fn io_intercept_table_admits_64_then_refuses() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, _gmem_cptr, _window_cptr) =
            model_vm_with_window(&mut space, root, destination, 0, 20);
        let root_h = crate::cnode_h(&*space, root);
        let vm_cptr = dest_cptr(5);
        let vm_id = space.test_slot_cap(destination, 5).unwrap().object_ref;

        let flags = (abi::IO_INTERCEPT_IN as u8)
            | ((abi::IO_INTERCEPT_SIZE_1 as u8) << (abi::IO_INTERCEPT_SIZE_SHIFT as u8));
        for i in 0..64u16 {
            space
                .vm_set_io_intercept(root_h, vm_cptr, 0x100 + i, flags)
                .expect("record within the 64 bound");
        }
        assert_eq!(
            space.vm_object(vm_id).unwrap().io_intercepts.len(),
            64,
            "the ratified bound admits 64 records"
        );
        assert!(matches!(
            space.vm_set_io_intercept(root_h, vm_cptr, 0x140, flags),
            Err(VmmError::OutOfMemory(_))
        ));
        // The boundary is refuse-when-full only — an update of an
        // existing port still succeeds on the full table.
        space
            .vm_set_io_intercept(root_h, vm_cptr, 0x100, flags)
            .expect("update on a full table is not a push");
    }

    /// Mutation criterion: the lane's structural anchors — the sized
    /// candidate workspace, the raised intercept bound, and the
    /// coalescing edges — are pinned in source so a silent revert trips
    /// this pin.
    #[test]
    fn bounded_teardown_shape_is_pinned_by_source() {
        let vm = read_anchor("kernel/src/vm.rs");
        assert!(vm.contains("pub const MAX_IO_INTERCEPTS: usize = 64"));
        assert!(
            vm.contains("iv.gpa_end() == gpa_base && iv.hpa_end() == hpa_base.as_u64()"),
            "the gpa+hpa adjacency edge is the coalescing condition"
        );
        assert!(
            vm.contains("if !coalesce && self.mappings.is_full()"),
            "a mergeable commit must skip the capacity preflight"
        );
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(space.contains("const MAX_DESTROY_CANDIDATES: usize = 16384"));
        assert!(space.contains("static DESTROY_CANDIDATES"));
    }
}
