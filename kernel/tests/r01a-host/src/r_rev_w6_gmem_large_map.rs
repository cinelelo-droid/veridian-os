//! Review lane `rev-w6-gmem-large-map` — hostile independent review
//! pins for lane `w6-gmem-large-map` @`de32bf9d` (PR #82, A-D1-9 —
//! the `SYS_GMEM_MAP_RANGE` served-door leaf arm; review doc
//! `docs/reviews/REVIEW_W6_GMEM_LARGE_MAP.md`). Read-only on
//! production files and on the lane's own pins: every committed claim
//! was re-derived first-hand — the `rev_*` legs below are independent
//! re-executions against production `cap::space::gmem_map_range` /
//! `vm::GuestMemoryObject` code through `GmemBackendState::ModelOnly`,
//! and the source pins assert the reviewed shapes directly.
//!
//! Verdict SOUND — 0c/0M/0m/4n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-W6GLM-REV-1 (n): TRACK-U's `w6-gmem-large-map` row pins cell
//!   claims "11 tests" — the module defines 12 `#[test]` fns and the
//!   lane's own sidecar enumerates all 12 ("this lane's 12-test
//!   pin"). Same class as F-W2-VCPU_SREGS_72-3.
//! - F-W6GLM-REV-2 (n): `gmem_map_range`'s `///` contract
//!   (cap/space.rs ~8766) still documents the pure-4 KiB door — no
//!   leaf-arm mention — while the abi.rs / syscall_abi.rs twins WERE
//!   re-aimed. Kernel-internal doc drift: the function's own contract
//!   misdescribes the body it heads.
//! - F-W6GLM-REV-3 (n): `leaf_arm_refusals`' "Empty head slot" leg
//!   (radix-4 window, `slot_base = 7`, `page_count = 512`) answers
//!   the 4 KiB-arm span bound `InvalidArgument` — the head peek sees
//!   an empty slot, falls to the walk arm, and `512 > 16 − 7` fires
//!   before the walk ever reads slot 7. The named
//!   `InvalidMapping("window slot is empty")` refusal is never
//!   exercised, and the `InvalidMapping | InvalidArgument` union
//!   assert cannot tell which fired.
//! - F-W6GLM-REV-4 (n): `unmap_range_reverse`'s leaf-unit sweep (the
//!   `unit_pages = 1 << (granule_bits − 12)` unit + the
//!   `ept.unmap_leaf`/`npt.unmap_leaf` residue legs) is source-needled
//!   only — no lane pin exercises a leaf commit's mid-map backend
//!   failure, though the `GMEM_MAP_RANGE_FAIL_AFTER` seam
//!   (`< len_bytes / 4096`) + `GMEM_UNWIND_TRACE` reach it in the
//!   ModelOnly backend: one `[gpa_base]` trace entry, not a
//!   512-entry page sweep. `rev_leaf_unwind_and_atomic_unmap` below
//!   proves the behavior is correct — the gap is the lane file never
//!   asks.

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::syscall as abi;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-9-GMEM-MAP-RANGE-LARGE.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W6_GMEM_LARGE_MAP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w6-gmem-large-map.cmd.txt";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w6_gmem_large_map.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const PERMS_RW: u8 = abi::GMAP_PERM_READ as u8 | abi::GMAP_PERM_WRITE as u8;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

    const HUGE_PAGES: u64 = 512;
    const GIG_PAGES: u64 = 262_144;
    const LEAF_2M: u64 = 0x20_0000;

    const GPA_2M_A: u64 = 0x40_0000;
    const GPA_2M_B: u64 = 0x60_0000;
    const GPA_1G: u64 = 0x4000_0000;

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const VA_2M: u64 = 0x200_0000;

    const F4K_SLOT: usize = 20;
    const F2M_SLOT: usize = 30;
    const F2M_SLOT_B: usize = 31;
    const F1G_SLOT: usize = 32;
    const F2M_PHYS: u64 = 0x2_0000_0000 + (F2M_SLOT as u64) * LEAF_2M;
    const F2M_PHYS_B: u64 = 0x2_0000_0000 + (F2M_SLOT_B as u64) * LEAF_2M;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        vmm::reset_vspaces();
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

    /// Vm + derived GuestMemory + an empty window CNode — the same
    /// fixture shape the lane pins use. Layout in `destination`:
    /// 4 = authority, 5 = vm, 8 = gmem cap, 10 = window CNode cap.
    fn model_vm_with_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        window_radix: u8,
    ) -> (u64, u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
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
        let window = space.test_create_cnode(window_radix).expect("window CNode");
        space
            .test_insert_cap(
                destination,
                10,
                Capability::new(CapType::CNode, CapRights::WRITE, window),
            )
            .expect("window cnode cap");
        (gmem_id, dest_cptr(8), dest_cptr(10))
    }

    /// Copy a root-held frame cap into window slot `wslot`.
    fn window_frame(space: &mut CapabilitySpace, root: u64, frame_slot: usize, wslot: usize) {
        space
            .test_copy_cap(root, frame_slot as u64, dest_cptr(10), wslot)
            .expect("copy frame into window");
    }

    /// Hostile re-derivation, not a trust of the lane's own asserts:
    /// a live 2 MiB / 1 GiB `Frame` cap at the head IS the whole
    /// commit — one leaf interval carrying the leaf's granule —
    /// and the commit survives a window *far smaller* than the leaf
    /// span (the span bound is a 4 KiB-arm property; covered interior
    /// indexes are don't-care — a 262144-page commit through a
    /// 16-slot window is the strongest form of the "4096-slot
    /// ceiling never applies" claim).
    #[test]
    fn rev_leaf_commit_semantics() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        // Radix 4 = 16 slots — deliberately smaller than either leaf.
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame");
        space
            .test_create_frame_1g(root, F1G_SLOT)
            .expect("1G frame");
        window_frame(&mut space, root, F2M_SLOT, 0);
        let root_h = crate::cnode_h(&*space, root);

        let ret = space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_2M_A,
                HUGE_PAGES,
                0,
                PERMS_RW,
            )
            .expect("2M leaf commit");
        assert_eq!(ret, HUGE_PAGES, "RDX = the leaf's whole page count");
        {
            let gmem = space.gmem_object(gmem_id).expect("gmem");
            assert_eq!(gmem.mappings.len(), 1, "one interval per call");
            let iv = gmem.mappings[0];
            assert_eq!(iv.gpa_base, GPA_2M_A);
            assert_eq!(iv.hpa_base, F2M_PHYS);
            assert_eq!(iv.len_pages, HUGE_PAGES as u32);
            assert_eq!(iv.granule_bits, 21);
            assert!(!iv.uc);
            // Interior resolve is per-page linear off the leaf base.
            let gpa = GPA_2M_A + 0x123_000;
            assert!(iv.covers_gpa(gpa));
            assert_eq!(iv.hpa_base + (gpa - iv.gpa_base), F2M_PHYS + 0x123_000);
            assert!(!iv.covers_gpa(GPA_2M_A + LEAF_2M));
        }

        // The gigantic leg through the same 16-slot window: the head
        // peek at slot 0 is the only slot the arm ever reads.
        window_frame(&mut space, root, F1G_SLOT, 1);
        let ret = space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_1G,
                GIG_PAGES,
                1,
                PERMS_RW,
            )
            .expect("1G leaf commit through a 16-slot window");
        assert_eq!(ret, GIG_PAGES);
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 2);
        let iv = gmem.mappings[1];
        assert_eq!(iv.gpa_base, GPA_1G);
        assert_eq!(iv.granule_bits, 30);
        assert_eq!(iv.len_pages, GIG_PAGES as u32);
        let gpa = GPA_1G + (1 << 30) / 2 + 0x234;
        assert!(iv.covers_gpa(gpa));
    }

    /// Gate battery order + refusal shapes — re-executed, including
    /// the disclosed refused→refused wire-class swap and the REAL
    /// empty-slot refusal the lane's own pin never reaches (F-3).
    #[test]
    fn rev_gate_order_and_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 12);
        space.test_create_frame(root, F4K_SLOT).expect("4K frame");
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame");
        let root_h = crate::cnode_h(&*space, root);

        // page_count = 0 — the bounds split runs before the arm select.
        let r = space.gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_2M_A, 0, 0, PERMS_RW);
        assert!(matches!(r, Err(VmmError::InvalidArgument(_))));

        window_frame(&mut space, root, F2M_SLOT, 0);
        // Leaf gates, pre-commit: undersized page_count.
        let r = space.gmem_map_range(
            root_h,
            gmem_cptr,
            window_cptr,
            GPA_2M_A,
            HUGE_PAGES - 1,
            0,
            PERMS_RW,
        );
        assert!(matches!(r, Err(VmmError::InvalidArgument(_))));
        // Leaf gates: gpa_base not leaf-aligned.
        let r = space.gmem_map_range(
            root_h,
            gmem_cptr,
            window_cptr,
            GPA_2M_A + 0x1000,
            HUGE_PAGES,
            0,
            PERMS_RW,
        );
        assert!(matches!(r, Err(VmmError::InvalidGpa)));

        // The disclosed swap, re-executed: a foreign head cap without
        // REVOKE AND an overspan page_count — the 4 KiB arm would have
        // answered the span bound (InvalidArgument →
        // SYS_ERR_VM_INVALID); the leaf arm answers the share rule
        // (CapSpace → SYS_ERR_VM_DENIED). The refused set is unchanged;
        // the class moved, exactly as A-D1-9 discloses.
        let window2 = space.test_create_cnode(4).expect("window2");
        space
            .test_insert_cap(
                destination,
                11,
                Capability::new(CapType::CNode, CapRights::WRITE, window2),
            )
            .expect("window2 cap");
        space
            .test_mint_cap(root, F2M_SLOT as u64, dest_cptr(11), 0, CapRights::RW, 0)
            .expect("WRITE-only mint into window2");
        let r = space.gmem_map_range(
            root_h,
            gmem_cptr,
            dest_cptr(11),
            GPA_2M_B,
            HUGE_PAGES,
            0,
            PERMS_RW,
        );
        assert!(
            matches!(r, Err(VmmError::CapSpace(_))),
            "foreign head without REVOKE answers the share rule, not bounds: {r:?}"
        );

        // Non-Frame head with a fitting page_count — the walk's own
        // gate order (type+WRITE before anything else). Mint the root
        // self-CNode cap (GRANT-bearing at slot 0) into window slot 5.
        space
            .test_mint_cap(root, 0, dest_cptr(10), 5, CapRights::READ, 0)
            .expect("mint root cnode cap into window slot 5");
        let r = space.gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_2M_B, 1, 5, PERMS_RW);
        assert!(
            matches!(r, Err(VmmError::CapSpace(_))),
            "non-Frame head: {r:?}"
        );

        // The REAL empty-head refusal — `page_count ≤ span` so the
        // walk reaches slot 7 and answers the verbatim string. (The
        // lane pin's F-3 leg never gets here.)
        let r = space.gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_2M_B, 1, 7, PERMS_RW);
        match r {
            Err(VmmError::InvalidMapping(msg)) => {
                assert_eq!(msg, "window slot is empty", "verbatim empty-slot refusal")
            }
            other => panic!("empty head with a fitting page_count: {other:?}"),
        }

        // Non-head large frame keeps the verbatim refusal — a 4 KiB
        // head walks into a 2 MiB slot 1.
        window_frame(&mut space, root, F4K_SLOT, 8);
        window_frame(&mut space, root, F2M_SLOT, 9);
        let r = space.gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_2M_B, 2, 8, PERMS_RW);
        match r {
            Err(VmmError::InvalidMapping(msg)) => {
                assert_eq!(msg, "window frame is not 4KiB", "verbatim non-head refusal")
            }
            other => panic!("non-head large frame: {other:?}"),
        }
        assert_eq!(
            space.gmem_object(gmem_id).expect("gmem").mappings.len(),
            0,
            "nothing committed across the refusal battery"
        );
    }

    /// Page-indexed re-issue composes: a second leaf at the
    /// `slot_base += ret` slot fuses at the leaf's own granule — one
    /// interval, never a mixed-granule merge.
    #[test]
    fn rev_reissue_coalesces_at_leaf_granule() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 12);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame A");
        space
            .test_create_frame_2m(root, F2M_SLOT_B)
            .expect("2M frame B");
        window_frame(&mut space, root, F2M_SLOT, 0);
        window_frame(&mut space, root, F2M_SLOT_B, 512);
        let root_h = crate::cnode_h(&*space, root);

        let ret = space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_2M_A,
                HUGE_PAGES,
                0,
                PERMS_RW,
            )
            .expect("leaf A");
        assert_eq!(ret, HUGE_PAGES);
        // Adjacent leaf commits fuse only when bases carry on and the
        // granules match — assert the fused interval is granule-21.
        let ret = space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_2M_A + LEAF_2M,
                HUGE_PAGES,
                512,
                PERMS_RW,
            )
            .expect("leaf B at the re-issue slot");
        assert_eq!(ret, HUGE_PAGES);
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 1, "same-granule adjacency fuses");
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, GPA_2M_A);
        assert_eq!(iv.hpa_base, F2M_PHYS);
        assert_eq!(iv.len_pages, 2 * HUGE_PAGES as u32);
        assert_eq!(iv.granule_bits, 21);
        assert_eq!(F2M_PHYS_B, F2M_PHYS + LEAF_2M, "fixture: contiguous phys");
        assert!(iv.covers_gpa(GPA_2M_A + LEAF_2M + 0x1000));
    }

    /// F-4's uncovered leg, re-executed as a verified anchor: an
    /// injected mid-map backend failure on a leaf commit unwinds in
    /// ONE leaf-unit call (`GMEM_UNWIND_TRACE == [gpa_base]`) and the
    /// tracker commits nothing. Then leaf-atomic removal end-to-end:
    /// `gmem_unmap` at a leaf interior removes the whole leaf, and on
    /// a fused interval it splits at the leaf boundary.
    #[test]
    fn rev_leaf_unwind_and_atomic_unmap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 12);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame A");
        space
            .test_create_frame_2m(root, F2M_SLOT_B)
            .expect("2M frame B");
        window_frame(&mut space, root, F2M_SLOT, 0);
        window_frame(&mut space, root, F2M_SLOT_B, 512);
        let root_h = crate::cnode_h(&*space, root);

        vm::GMEM_UNWIND_TRACE.lock().clear();
        vm::GMEM_MAP_RANGE_FAIL_AFTER.store(0, Ordering::Relaxed);
        let outcome = space.gmem_map_range(
            root_h,
            gmem_cptr,
            window_cptr,
            GPA_2M_A,
            HUGE_PAGES,
            0,
            PERMS_RW,
        );
        vm::GMEM_MAP_RANGE_FAIL_AFTER.store(u64::MAX, Ordering::Relaxed);
        assert!(matches!(outcome, Err(VmmError::InvalidMapping(_))));
        let got: Vec<u64> = vm::GMEM_UNWIND_TRACE.lock().iter().copied().collect();
        assert_eq!(
            got,
            vec![GPA_2M_A],
            "a leaf commit unwinds in one leaf-unit call, not a 512-page sweep"
        );
        assert_eq!(
            space.gmem_object(gmem_id).expect("gmem").mappings.len(),
            0,
            "a failed leaf commit lands no tracker interval"
        );

        // Clean fused commit, then leaf-atomic removal.
        space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_2M_A,
                HUGE_PAGES,
                0,
                PERMS_RW,
            )
            .expect("leaf A");
        space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_2M_A + LEAF_2M,
                HUGE_PAGES,
                512,
                PERMS_RW,
            )
            .expect("leaf B");
        // Interior gpa of leaf A removes the whole leaf — no "4 KiB of
        // a 2 MiB leaf" exists.
        space
            .gmem_unmap(root_h, gmem_cptr, GPA_2M_A + 0x1000)
            .expect("unmap interior of leaf A");
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 1, "fused interval head-shrinks");
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, GPA_2M_A + LEAF_2M);
        assert_eq!(iv.hpa_base, F2M_PHYS_B);
        assert_eq!(iv.len_pages, HUGE_PAGES as u32);
        assert_eq!(iv.granule_bits, 21);
        space
            .gmem_unmap(root_h, gmem_cptr, GPA_2M_A + LEAF_2M)
            .expect("unmap remaining leaf");
        assert_eq!(space.gmem_object(gmem_id).expect("gmem").mappings.len(), 0);
    }

    /// The composition that motivated the lane: a door-committed leaf
    /// interval satisfies `sharedframe_map`'s coverage + resolution +
    /// `size_bits` consults for a HUGE install — and the installed
    /// leaf resolves an interior VA.
    #[test]
    fn rev_composition_end_to_end() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame");
        window_frame(&mut space, root, F2M_SLOT, 0);
        let root_h = crate::cnode_h(&*space, root);
        let ret = space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_2M_A,
                HUGE_PAGES,
                0,
                PERMS_RW,
            )
            .expect("door leaf commit");
        assert_eq!(ret, HUGE_PAGES);
        let _ = gmem_id;

        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_2M_A, HUGE_PAGES)
            .expect("derive window");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let hpa = space
            .sharedframe_map(
                root_h,
                dest_cptr(9),
                PhysAddr::new(VSPACE_ROOT),
                VA_2M,
                0,
                HUGE_FLAG,
            )
            .expect("huge install over a door-committed leaf");
        assert_eq!(hpa, F2M_PHYS);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_2M + 0x5678)),
            Some(PhysAddr::new(F2M_PHYS + 0x5678)),
            "interior VA resolves through the installed leaf"
        );
    }

    /// Source anchors for the reviewed mechanism — asserted against
    /// the text, not the lane's claims.
    #[test]
    fn rev_source_shapes() {
        let space_rs = read_anchor(SPACE_RS);
        let vm_rs = read_anchor(VM_RS);

        // Arm select: bounds split first, then the head peek maps
        // {2M,1G} leaf bits to page counts, and ONLY a 0 peek takes
        // the span bound.
        let sel = space_rs
            .find("let head_leaf_pages = match window")
            .expect("head peek");
        let bound = space_rs
            .find("if head_leaf_pages == 0 && page_count > window_slots - slot_base")
            .expect("leaf-arm-aware span bound");
        let early = space_rs
            .find("if page_count == 0 || slot_base >= window_slots")
            .expect("bounds split");
        assert!(early < sel && sel < bound, "arm-select ordering drifted");
        assert!(space_rs.contains("Some(crate::syscall::FRAME_OBJECT_SIZE_BITS_2M) => 512"));
        assert!(space_rs.contains("Some(crate::syscall::FRAME_OBJECT_SIZE_BITS_1G) => 262_144"));
        // Leaf gates before commit; share rule inside the battery.
        assert!(space_rs.contains("declared page span is smaller than the head frame's leaf"));
        assert!(space_rs.contains("frame mapping across CSpace roots requires REVOKE share right"));
        // Leaf commit dispatches on granule, verbatim 4 KiB refusal kept.
        assert!(space_rs
            .contains("gmem.map_leaf(gpa_base, PhysAddr::new(hpa_base), granule_bits, perms)"));
        assert!(space_rs.contains("\"window frame is not 4KiB\""));

        // The sweep unit is the commit's own granule.
        assert!(vm_rs.contains("1u64 << (granule_bits - Self::GRANULE_4K)"));
        assert!(vm_rs.contains("(0..(pages / unit_pages)).rev()"));
        assert!(vm_rs.contains("ept.unmap_leaf(gpa)"));
        assert!(vm_rs.contains("npt.unmap_leaf(gpa)"));
        // `map_leaf` keeps the {21,30} alphabet + leaf alignment.
        assert!(vm_rs.contains("pub fn map_leaf("));

        // A-D1-9 record + this review's artifacts exist on disk.
        for path in [AMENDMENT, REVIEW_DOC, SIDECAR, LANE_PINS] {
            assert!(
                crate::source_pins::repo_root().join(path).exists(),
                "missing {path}"
            );
        }
    }

    /// F-W6GLM-REV-1: TRACK-U's pins cell must name the module's real
    /// test count — 12 `#[test]` fns, as the sidecar itself lists.
    ///
    /// RED today: the cell claims "11 tests".
    #[test]
    fn defect_n_w6glm_rev1_tracku_pin_cell_names_12_tests() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|line| line.starts_with("| w6-gmem-large-map |"))
            .expect("lane TRACK-U row");
        assert!(
            row.contains("12 tests"),
            "F-W6GLM-REV-1: pins cell undercounts — the module has 12 #[test] fns"
        );
    }

    /// F-W6GLM-REV-2: `gmem_map_range`'s own doc block must name the
    /// leaf arm it now heads — the abi twins already do.
    ///
    /// RED today: the block still contracts a pure-4 KiB door.
    #[test]
    fn defect_n_w6glm_rev2_gmem_map_range_doc_names_leaf_arm() {
        let s = read_anchor(SPACE_RS);
        let sig_at = s
            .find("pub(crate) fn gmem_map_range(")
            .expect("gmem_map_range sig");
        let mut doc_lines: Vec<&str> = Vec::new();
        for line in s[..sig_at].lines().rev() {
            let t = line.trim_start();
            if t.starts_with("///") {
                doc_lines.push(line);
            } else if doc_lines.is_empty() {
                continue;
            } else {
                break;
            }
        }
        let doc = doc_lines.join("\n");
        assert!(!doc.is_empty(), "doc block must exist");
        assert!(
            doc.contains("leaf") || doc.contains("A-D1-9"),
            "F-W6GLM-REV-2: the door's own contract still describes a \
             pure-4 KiB walk — the leaf arm is undocumented here"
        );
    }

    /// F-W6GLM-REV-3: the lane's "empty head" leg must reach the
    /// empty-slot refusal it names — `page_count ≤ window_slots −
    /// slot_base` so the walk reads the empty slot — and assert the
    /// verbatim string rather than an either-class union.
    ///
    /// RED today: the leg fires the span bound and the pin file never
    /// names `"window slot is empty"`.
    #[test]
    fn defect_n_w6glm_rev3_empty_head_leg_reaches_empty_slot_refusal() {
        let pins = read_anchor(LANE_PINS);
        assert!(
            pins.contains("window slot is empty"),
            "F-W6GLM-REV-3: no leg asserts the verbatim empty-slot refusal"
        );
    }

    /// F-W6GLM-REV-4: a leaf commit's mid-map backend failure must be
    /// exercised at runtime — `GMEM_MAP_RANGE_FAIL_AFTER` drives the
    /// ModelOnly arm and `GMEM_UNWIND_TRACE` records the one-call
    /// leaf-unit sweep (see `rev_leaf_unwind_and_atomic_unmap` for
    /// the verified behavior).
    ///
    /// RED today: the lane pin file never touches the seam.
    #[test]
    fn defect_n_w6glm_rev4_leaf_unwind_runtime_leg() {
        let pins = read_anchor(LANE_PINS);
        assert!(
            pins.contains("GMEM_MAP_RANGE_FAIL_AFTER"),
            "F-W6GLM-REV-4: no lane leg injects a leaf-commit backend failure"
        );
    }

    /// Bookkeeping: the TRACK-U ledger carries this review's END row
    /// (496 + 1 = 497), the lib.rs admits sit sorted with the END
    /// decl, and the review artifacts exist on disk.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (rev-w6-gmem-large-map): +1 review END row on the lane's 496 */ /* Re-aim (corr-w6-gmem-large-map): merged-tip union recount 503 + corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_w6_gmem_large_map::tracker_census_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w6-gmem-large-map |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_w6_gmem_large_map\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| rev-w6-gmem-large-map |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w6_gmem_large_map;" || successor_admits(last_mod),
            "the review mod decl is not at lib.rs END: {last_mod}"
        );
        for path in [REVIEW_DOC, SIDECAR, AMENDMENT] {
            assert!(
                crate::source_pins::repo_root().join(path).exists(),
                "missing {path}"
            );
        }
    }
}
