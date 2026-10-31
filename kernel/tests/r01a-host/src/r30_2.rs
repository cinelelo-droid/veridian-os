//! Phase 30.2 / A-30-2 (row 73): host pins for `SYS_GMEM_MAP_RANGE` —
//! the bulk guest-RAM door over a caller-owned *window* CNode of 4 KiB
//! `Frame` caps, and the DQ-30-5(a) interval-compact mapping tracker it
//! rides on (the §9 teardown consumer-set finding: the only per-gpa
//! reader of `GuestMemory::mappings` is the frame-reclaim sweep
//! `unmap_frame_translations`, which now consults intervals by
//! hpa-range match — frame objects ↔ physical pages are bijective
//! under the disjoint carve).
//!
//! The behavioral pins exercise the PRODUCTION `vm.rs` + `cap/space.rs`
//! door through the `GmemBackendState::ModelOnly` seam.  Real NPT
//! writes are TCG/K-class (`tools/run-r30-2-tcg.sh`); the unwind-order
//! pin runs the production `unmap_range_reverse` via the
//! `GMEM_MAP_RANGE_FAIL_AFTER` injection seam.

#[cfg(test)]
mod tests {
    use core::sync::atomic::Ordering;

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

    /// Set up a Vm + derived GuestMemory and a *window* CNode of
    /// `count` contiguous 4 KiB frames (root slots `first_frame_slot
    /// ..` are contiguous ⇒ phys bases are contiguous; each is copied
    /// into window slots `0..count`).  Returns `(gmem_id, gmem_cptr,
    /// window_cptr)`; slot layout in `destination`: 4 = authority,
    /// 5 = vm cap, 8 = gmem cap, 10 = window CNode cap.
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

    /// 4 contiguous pages ⇒ ONE interval carrying the whole run.
    #[test]
    fn map_range_commits_one_interval_for_the_whole_window() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);

        space
            .gmem_map_range(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                window_cptr,
                0x2_0000,
                4,
                0,
                abi::GMAP_PERM_READ as u8 | abi::GMAP_PERM_WRITE as u8,
            )
            .expect("bulk map");

        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(gmem.mappings.len(), 1, "one interval per window — not per page");
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, 0x2_0000);
        assert_eq!(iv.len_pages, 4);
        assert_eq!(iv.perms, (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8);
        // Frames sat at root slots 20..24 ⇒ contiguous hpa run.
        assert_eq!(iv.hpa_base, 0x1_0000_0000 + 20 * 4096);
        assert_eq!(iv.gpa_end(), 0x2_0000 + 4 * 4096);
        assert!(iv.covers_gpa(0x2_0000 + 3 * 4096));
        assert!(!iv.covers_gpa(0x2_0000 + 4 * 4096));
    }

    /// Window arithmetic: zero pages, out-of-range slot base, and a
    /// window that runs past the CNode's slots all refuse before the
    /// gmem is touched.
    #[test]
    fn map_range_rejects_bad_window_arithmetic() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);

        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 0, 0, 1),
            Err(VmmError::InvalidArgument(_))
        ));
        // radix-4 window ⇒ 16 slots; base 16 is out, 14+4 overruns.
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 1, 16, 1),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 14, 1),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(gmem_of(&space, gmem_id).mappings.is_empty());
    }

    /// Every window slot must be a live writable 4 KiB Frame cap.
    #[test]
    fn map_range_rejects_malformed_window_slots() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);
        let window_id = space.test_slot_cap(destination, 10).unwrap().object_ref;

        // Empty window slot in range.
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 6, 0, 1),
            Err(VmmError::InvalidMapping(_))
        ));

        // Non-Frame cap in a window slot.
        space
            .test_insert_cap(
                window_id,
                4,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0xA1),
            )
            .expect("endpoint into window");
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 5, 0, 1),
            Err(VmmError::CapSpace(_))
        ));

        // Read-only Frame cap in the window.
        space.test_remove_cap(window_id, 4);
        space
            .test_insert_cap(
                window_id,
                4,
                Capability::new(CapType::Frame, CapRights::READ, 0x60),
            )
            .expect("read-only frame into window");
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 5, 0, 1),
            Err(VmmError::CapSpace(_))
        ));

        assert!(gmem_of(&space, gmem_id).mappings.is_empty());
    }

    /// A phys gap in the window is NOT a refusal: the door commits the
    /// maximal contiguous prefix and returns its page count — the caller
    /// re-issues at `slot_base += ret` to cover the rest, one tracker
    /// interval per call (the shared-untyped interleave shape).
    #[test]
    fn map_range_commits_the_prefix_run_on_a_phys_gap() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);
        let window_id = space.test_slot_cap(destination, 10).unwrap().object_ref;

        // Replace window slot 2 with a REAL frame whose phys is
        // elsewhere — the hpa run breaks into [0,2) and two singletons.
        space.test_create_frame(root, 30).expect("gap frame");
        space.test_remove_cap(window_id, 2);
        space
            .test_copy_cap(root, 30, dest_cptr(10), 2)
            .expect("gap frame into window");

        // Call 1 commits the [0,2) prefix run only.
        let n = space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, 1)
            .expect("prefix run commits");
        assert_eq!(n, 2);
        {
            let gmem = gmem_of(&space, gmem_id);
            assert_eq!(gmem.mappings.len(), 1);
            assert_eq!(gmem.mappings[0].gpa_base, 0x2_0000);
            assert_eq!(gmem.mappings[0].len_pages, 2);
        }

        // Calls 2+3 at slot_base += ret commit the discontiguous tail
        // slots as their own single-page intervals — gpa follows slot
        // order (the caller's loop idiom).
        let n = space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_2000, 4 - 2, 2, 1)
            .expect("gap run commits");
        assert_eq!(n, 1);
        let n = space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_3000, 1, 3, 1)
            .expect("tail run commits");
        assert_eq!(n, 1);
        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(gmem.mappings.len(), 3);
        assert_eq!(gmem.mappings[1].gpa_base, 0x2_2000);
        assert_eq!(gmem.mappings[1].len_pages, 1);
        assert_eq!(gmem.mappings[2].gpa_base, 0x2_3000);
        assert_eq!(gmem.mappings[2].len_pages, 1);
    }

    /// gpa arithmetic: the interval end must not wrap.
    #[test]
    fn map_range_rejects_gpa_overflow_and_bad_perms() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);

        assert!(matches!(
            space.gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                u64::MAX - 0xFFF,
                2,
                0,
                1,
            ),
            Err(VmmError::InvalidGpa)
        ));
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0001, 2, 0, 1),
            Err(VmmError::InvalidGpa)
        ));
        // Reserved perms bits and the zero mask are validated once,
        // up front.
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, 0xff),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, 0),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(gmem_of(&space, gmem_id).mappings.is_empty());
    }

    /// Range-overlap refusal: abutting intervals are fine, any
    /// intersection is not — for either a new window over a committed
    /// interval or a single-page map into one.
    #[test]
    fn map_range_rejects_overlap_and_accepts_adjacency() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);

        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, 1)
            .expect("first window");

        // Interior hit.
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_1000, 2, 0, 1),
            Err(VmmError::InvalidMapping(_))
        ));
        // Partial overlap at the tail.
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_3000, 2, 0, 1),
            Err(VmmError::InvalidMapping(_))
        ));
        // Adjacent at the end is accepted — and stays a distinct
        // interval when the hpa run breaks (31.8 coalescing merges a
        // commit that abuts on BOTH the gpa and hpa axes under the same
        // perms, so the second window maps a disjoint frame run).
        for i in 0..4usize {
            space
                .test_create_frame(root, 30 + i)
                .expect("disjoint frame");
            space
                .test_copy_cap(root, (30 + i) as u64, dest_cptr(10), 8 + i)
                .expect("disjoint frame into window");
        }
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_4000, 4, 8, 1)
            .expect("adjacent window");
        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(gmem.mappings.len(), 2);
        assert_eq!(gmem.mappings[1].gpa_base, 0x2_4000);

        // The single-page door refuses an interior gpa of either
        // interval (the old exact-start dup check's superset).
        space.test_create_frame(root, 40).expect("extra frame");
        assert!(matches!(
            space.gmem_map(root_h, gmem_cptr, 40, 0x2_2000, 1),
            Err(VmmError::InvalidMapping(_))
        ));
    }

    /// Partial-failure unwind: the production `unmap_range_reverse`
    /// runs in map-REVERSE order and the tracker commits nothing.
    #[test]
    fn partial_failure_unwinds_in_map_reverse_order() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);

        vm::GMEM_UNWIND_TRACE.lock().clear();
        vm::GMEM_MAP_RANGE_FAIL_AFTER.store(2, Ordering::Relaxed);
        let outcome = space.gmem_map_range(
            root_h,
            gmem_cptr,
            window_cptr,
            0x2_0000,
            4,
            0,
            1,
        );
        vm::GMEM_MAP_RANGE_FAIL_AFTER.store(u64::MAX, Ordering::Relaxed);

        assert!(matches!(outcome, Err(VmmError::InvalidMapping(_))));
        let trace = vm::GMEM_UNWIND_TRACE.lock();
        let got: Vec<u64> = trace.iter().copied().collect();
        drop(trace);
        // The unwind sweeps the whole window descending — the backend
        // does not report its partial prefix, and unmapping a
        // never-mapped tail page is a no-op at every level.
        assert_eq!(
            got,
            vec![0x2_0000 + 3 * 4096, 0x2_0000 + 2 * 4096, 0x2_0000 + 4096, 0x2_0000],
            "unwind must run in map-reverse order"
        );
        assert!(
            gmem_of(&space, gmem_id).mappings.is_empty(),
            "a failed range commits no tracker interval"
        );
    }

    /// Interior unmap splits an interval; head/tail unmaps shrink it;
    /// a full tracker refuses the split BEFORE the backend walk.
    #[test]
    fn unmap_splits_and_shrinks_intervals() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, 1)
            .expect("bulk map");

        // Interior unmap at page 1 splits into [base, +1) and [+2, +4).
        space
            .gmem_unmap(root_h, gmem_cptr, 0x2_1000)
            .expect("interior unmap");
        {
            let gmem = gmem_of(&space, gmem_id);
            assert_eq!(gmem.mappings.len(), 2);
            assert_eq!(gmem.mappings[0].gpa_base, 0x2_0000);
            assert_eq!(gmem.mappings[0].len_pages, 1);
            assert_eq!(gmem.mappings[1].gpa_base, 0x2_2000);
            assert_eq!(gmem.mappings[1].len_pages, 2);
            assert_eq!(
                gmem.mappings[1].hpa_base,
                0x1_0000_0000 + 20 * 4096 + 2 * 4096,
                "right half keeps the hpa run aligned to its gpa"
            );
        }
        // Head shrink on the right interval.
        space
            .gmem_unmap(root_h, gmem_cptr, 0x2_2000)
            .expect("head shrink");
        {
            let gmem = gmem_of(&space, gmem_id);
            assert_eq!(gmem.mappings[1].gpa_base, 0x2_3000);
            assert_eq!(gmem.mappings[1].len_pages, 1);
        }
        // Drain both.
        space.gmem_unmap(root_h, gmem_cptr, 0x2_0000).expect("drain");
        space.gmem_unmap(root_h, gmem_cptr, 0x2_3000).expect("drain");
        assert!(gmem_of(&space, gmem_id).mappings.is_empty());
    }

    /// A full tracker refuses an interior unmap before touching the
    /// backend — the tracker must never diverge from the tables.
    #[test]
    fn unmap_interior_split_refuses_on_a_full_tracker() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        // Re-aim (W4 KI-2): "full" keys on MAX_GMEM_MAPPINGS — a
        // 16-page window interval + (cap − 1) gpa-gapped single-page
        // window commits = a full tracker. The singles sit a gpa page
        // apart so 31.8 coalescing cannot merge them.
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

        // Interior unmap of the big interval needs one more slot.
        assert!(matches!(
            space.gmem_unmap(root_h, gmem_cptr, 0x4_8000),
            Err(VmmError::OutOfMemory(_))
        ));
        // And the interval is untouched — no divergence.
        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(gmem.mappings[0].len_pages, 16);
    }

    /// The §9 frame-reclaim consult under DQ-30-5(a): revoking a root
    /// frame cap whose page sits mid-interval must unmap exactly its
    /// gpa (hpa-range match) — the interval splits, the frame reclaims,
    /// and the window's now-dead copy changes nothing.
    #[test]
    fn frame_reclaim_sweep_splits_the_interval_by_hpa_match() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);
        space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, 1)
            .expect("bulk map");

        let frame_id = space.test_slot_cap(root, 21).unwrap().object_ref;
        space
            .revoke_cap_in_slot(root, 21)
            .expect("revoke the middle frame's cap");

        // The harness reclaims synchronously inside the revoke — no
        // drain here: `PENDING_RECLAIM`/`CDT` are kernel-global and a
        // drain pass could claim a sibling test's stale entries against
        // this space's recycled registry ids.
        assert!(
            space.frame_object(frame_id).is_none(),
            "the frame must reclaim once its gmem translation is gone"
        );
        let gmem = gmem_of(&space, gmem_id);
        assert_eq!(gmem.mappings.len(), 2, "interior consult split");
        assert_eq!(gmem.mappings[0].gpa_base, 0x2_0000);
        assert_eq!(gmem.mappings[0].len_pages, 1);
        assert_eq!(gmem.mappings[1].gpa_base, 0x2_2000);
        assert_eq!(gmem.mappings[1].len_pages, 2);
    }

    /// Window cap shape: the door takes a writable CNode cap, not the
    /// gmem itself or a frame.
    #[test]
    fn map_range_requires_a_writable_cnode_window() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4, 20);
        let root_h = crate::cnode_h(&*space, root);

        // The gmem cap is not a window.
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, gmem_cptr, 0x2_0000, 4, 0, 1),
            Err(VmmError::CapSpace(_))
        ));
        // A read-only CNode cap is refused.
        let window_id = space.test_slot_cap(destination, 10).unwrap();
        space.test_remove_cap(destination, 10);
        space
            .test_insert_cap(
                destination,
                10,
                Capability::new(window_id.cap_type, CapRights::READ, window_id.object_ref),
            )
            .unwrap();
        assert!(matches!(
            space.gmem_map_range(root_h, gmem_cptr, window_cptr, 0x2_0000, 4, 0, 1),
            Err(VmmError::CapSpace(_))
        ));
    }

    /// Source pins: row-73 allocation in BOTH ABI twins, the unwind
    /// loop's reverse order, and the interval-compact tracker shape
    /// (mutation criterion — reverting to per-page tuples or a
    /// forward-order sweep fails the pin).
    #[test]
    fn door_and_tracker_shape_is_pinned_by_source() {
        let kernel_abi = read_anchor("kernel/src/syscall/abi.rs");
        let shared_abi = read_anchor("shared/src/syscall_abi.rs");
        for src in [kernel_abi, shared_abi] {
            assert!(src.contains("pub const SYS_GMEM_MAP_RANGE: u64 = 73;"));
            assert!(src.contains("pub const SYS_DEVICE_RESERVED_73: u64 = 73;"));
        }
        let vm = read_anchor("kernel/src/vm.rs");
        assert!(vm.contains("pub struct GmemMapping"));
        assert!(vm.contains("pub len_pages: u32"));
        assert!(vm.contains("heapless::Vec<GmemMapping, MAX_GMEM_MAPPINGS>"));
        let unwind = vm.find("fn unmap_range_reverse").expect("unwind loop");
        let window = &vm[unwind..(unwind + 1200).min(vm.len())];
        // Re-aim (w6-gmem-large-map): the sweep unit is the commit's
        // own leaf granularity (`granule_bits` — A-D1-9 leaf commits
        // unwind one leaf per call, not a per-4 KiB sweep); still
        // map-reverse.
        assert!(
            window.contains("(0..(pages / unit_pages)).rev()"),
            "the unwind must sweep in map-reverse order"
        );
        let space = read_anchor("kernel/src/cap/space.rs");
        let consult = space
            .find("(b) GuestMemory translations backed by this frame")
            .expect("interval consult");
        let w2 = &space[consult..(consult + 1600).min(space.len())];
        // G-corr (m-G-1): the sweep consults the frame's whole extent —
        // an hpa-range overlap test, leaf-stepped per interval.
        assert!(
            w2.contains("hpa_base < frame_end"),
            "the §9 sweep consults intervals by hpa-range match"
        );
    }
}
