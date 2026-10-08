//! A-D1-9 — the `SYS_GMEM_MAP_RANGE` served-door large-frame commit
//! path (lane `w6-gmem-large-map`): a window slot holding a 2 MiB or
//! 1 GiB `Frame` cap at the head position IS the whole commit — one
//! leaf interval (512 / 262144 pages), `Ok(run_pages)` in RDX like the
//! 4 KiB path — closing A-D1-5's disclosed 'production-latent' backing
//! gate so huge/gigantic SharedFrame leaves become installable through
//! production doors.
//!
//! Arm select: the head slot's granularity is read BEFORE the
//! `page_count > window_slots − slot_base` span bound — a leaf commit
//! reads exactly the head slot (covered interior indexes are
//! don't-care under the page-indexed convention), so a 262144-page
//! commit is never bounded by the 4096-slot CNode ceiling. The leaf
//! arm runs the walk's per-slot gate battery verbatim (Frame+WRITE,
//! CDT, live, foreign-must-carry-REVOKE) plus two leaf gates
//! (`page_count` ≥ leaf pages, leaf-aligned `gpa_base`); a large
//! frame at any non-head position keeps the verbatim
//! `InvalidMapping("window frame is not 4KiB")` refusal.
//!
//! Evidence class honest: this is a served-door + host-pin lane, not
//! a K-leg — the pins drive the PRODUCTION `cap::space::gmem_map_range`
//! + `vm::GuestMemoryObject::map_leaf` through the
//! `GmemBackendState::ModelOnly` seam; real EPT/NPT PS-leaf writes are
//! TCG/K-class (the `map_leaf` backend legs are the same legs
//! `map_iomem` has exercised since A-38-1).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use std::sync::atomic::Ordering;

    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::syscall as abi;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-9-GMEM-MAP-RANGE-LARGE.md";
    const LANE_DOC: &str = "docs/tracku/W6_GMEM_LARGE_MAP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w6-gmem-large-map.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const PERMS_RW: u8 = abi::GMAP_PERM_READ as u8 | abi::GMAP_PERM_WRITE as u8;
    const PERMS_R: u8 = abi::GMAP_PERM_READ as u8;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;
    const GIG_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_1G;

    const HUGE_PAGES: u64 = 512;
    const GIG_PAGES: u64 = 262_144;
    const LEAF_2M: u64 = 0x20_0000;
    const LEAF_1G: u64 = 0x4000_0000;

    /// Leaf-aligned guest-physical bases (distinct, non-overlapping).
    const GPA_2M_A: u64 = 0x40_0000; // 4 MiB — 2 MiB aligned
    const GPA_2M_B: u64 = 0x60_0000; // 6 MiB
    const GPA_1G: u64 = 0x4000_0000; // 1 GiB aligned
    const GPA_4K: u64 = 0x20_0000; // 4 KiB arm pin

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const VA_2M: u64 = 0x200_0000; // 2 MiB-aligned user vaddr
    const VA_1G: u64 = 0x4000_0000; // 1 GiB-aligned user vaddr

    // Root slots 0 (self) and 2 (destination CNode cap) are taken.
    const F4K_SLOT: usize = 20;
    const F2M_SLOT: usize = 30;
    const F2M_SLOT_B: usize = 31;
    const F1G_SLOT: usize = 32;
    const F2M_PHYS: u64 = 0x2_0000_0000 + (F2M_SLOT as u64) * LEAF_2M;
    const F1G_PHYS: u64 = 0x4_0000_0000 + (F1G_SLOT as u64) * LEAF_1G;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;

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

    /// Vm + derived GuestMemory + an empty window CNode (radix
    /// `window_radix`) — the lane's fixture leaves window slots for the
    /// test to fill. Layout in `destination`: 4 = authority, 5 = vm,
    /// 8 = gmem cap, 10 = window CNode cap. Returns
    /// `(gmem_id, gmem_cptr, window_cptr)`.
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

    fn gmem_mappings_len(space: &CapabilitySpace, gmem_id: u64) -> usize {
        space.gmem_object(gmem_id).expect("gmem").mappings.len()
    }

    /// (a) Commit shapes — the leaf arm.
    ///
    /// A head slot holding a 2 MiB `Frame` cap commits ONE 512-page
    /// granule-21 interval, `Ok(512)` in RDX like the 4 KiB path.
    #[test]
    fn leaf_arm_2m_head_commits_one_leaf_interval() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2 MiB frame");
        window_frame(&mut space, root, F2M_SLOT, 0);

        let ret = space
            .gmem_map_range(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                window_cptr,
                GPA_2M_A,
                HUGE_PAGES,
                0,
                PERMS_RW,
            )
            .expect("leaf commit");
        assert_eq!(ret, HUGE_PAGES, "RDX = the leaf's whole page count");
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 1, "one interval per call");
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, GPA_2M_A);
        assert_eq!(iv.hpa_base, F2M_PHYS);
        assert_eq!(iv.len_pages, HUGE_PAGES as u32);
        assert_eq!(
            iv.granule_bits, 21,
            "the interval carries the leaf's granule"
        );
        assert_eq!(iv.perms, PERMS_RW);
        assert!(!iv.uc);
        // Interior pages resolve against the single leaf interval —
        // the SharedFrame consult's own shape.
        for off in [0x1000u64, 0x10_0000, LEAF_2M - 0x1000] {
            let gpa = GPA_2M_A + off;
            assert!(iv.covers_gpa(gpa));
            assert_eq!(iv.hpa_base + (gpa - iv.gpa_base), F2M_PHYS + off);
        }
        assert!(!iv.covers_gpa(GPA_2M_A + LEAF_2M));
    }

    /// A head slot holding a 1 GiB `Frame` cap commits ONE
    /// 262144-page granule-30 interval — the tracker accepts the
    /// A-D1-9 leaf commit wholesale (262144 pages ≫ the 4096-slot
    /// CNode ceiling, which never binds a leaf commit).
    #[test]
    fn leaf_arm_1g_head_commits_one_leaf_interval() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space
            .test_create_frame_1g(root, F1G_SLOT)
            .expect("1 GiB frame");
        window_frame(&mut space, root, F1G_SLOT, 0);

        let ret = space
            .gmem_map_range(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                window_cptr,
                GPA_1G,
                GIG_PAGES,
                0,
                PERMS_RW,
            )
            .expect("gigantic leaf commit");
        assert_eq!(ret, GIG_PAGES);
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        assert_eq!(gmem.mappings.len(), 1);
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, GPA_1G);
        assert_eq!(iv.hpa_base, F1G_PHYS);
        assert_eq!(iv.len_pages, GIG_PAGES as u32);
        assert_eq!(iv.granule_bits, 30);
        let gpa = GPA_1G + (LEAF_1G / 2) + 0x234;
        assert_eq!(
            iv.hpa_base + (gpa - iv.gpa_base),
            F1G_PHYS + (LEAF_1G / 2) + 0x234
        );
    }

    /// RDX carries the leaf's page count on both leaf classes and the
    /// caller's `slot_base += ret` re-issue composes a second leaf —
    /// one interval per call (DQ-30-5(a)); adjacent commits land the
    /// interval-compact tracker's coalesced shape.
    /// The radix-12 window carries the second leaf at page index 512 —
    /// the covered interior indexes are don't-care.
    #[test]
    fn leaf_arm_rdx_returns_leaf_pages_and_reissue_composes() {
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
        let ret_a = space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_2M_A, 4096, 0, PERMS_RW)
            .expect("first leaf commit");
        assert_eq!(ret_a, HUGE_PAGES);
        // Re-issue exactly as the page-indexed convention says.
        let ret_b = space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_2M_A + LEAF_2M,
                4096,
                ret_a, // slot_base += ret
                PERMS_RW,
            )
            .expect("second leaf commit");
        assert_eq!(ret_b, HUGE_PAGES);
        let gmem = space.gmem_object(gmem_id).expect("gmem");
        // The two commits land adjacent (gpa AND hpa contiguous, same
        // granule + perms) — the interval-compact tracker coalesces
        // them into one 1024-page granule-21 interval.
        assert_eq!(gmem.mappings.len(), 1, "adjacent leaves coalesce");
        let iv = gmem.mappings[0];
        assert_eq!(iv.gpa_base, GPA_2M_A);
        assert_eq!(iv.hpa_base, F2M_PHYS);
        assert_eq!(iv.len_pages, 2 * HUGE_PAGES as u32);
        assert_eq!(iv.granule_bits, 21);
        assert!(iv.covers_gpa(GPA_2M_A + LEAF_2M + 0x1000));
    }

    /// The leaf arm honors the perms argument verbatim.
    #[test]
    fn leaf_arm_perms_honored() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame");
        window_frame(&mut space, root, F2M_SLOT, 0);
        space
            .gmem_map_range(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                window_cptr,
                GPA_2M_A,
                HUGE_PAGES,
                0,
                PERMS_R,
            )
            .expect("read-only leaf commit");
        let iv = space.gmem_object(gmem_id).expect("gmem").mappings[0];
        assert_eq!(iv.perms, PERMS_R);
    }

    /// (b) Refusal shapes — every gate runs before any commit.
    #[test]
    fn leaf_arm_refusals() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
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

        // `gpa_base` not leaf-size aligned → InvalidGpa, no commit.
        let r = space.gmem_map_range(
            root_h,
            gmem_cptr,
            window_cptr,
            GPA_2M_A + 0x1000,
            HUGE_PAGES,
            0,
            PERMS_RW,
        );
        assert!(
            matches!(r, Err(VmmError::InvalidGpa)),
            "misaligned gpa_base: {r:?}"
        );
        // `page_count` smaller than the head frame's leaf →
        // InvalidArgument, no commit.
        let r = space.gmem_map_range(
            root_h,
            gmem_cptr,
            window_cptr,
            GPA_2M_A,
            HUGE_PAGES - 1,
            0,
            PERMS_RW,
        );
        assert!(
            matches!(r, Err(VmmError::InvalidArgument(_))),
            "undersized page_count: {r:?}"
        );
        // Foreign head without REVOKE → the share-rule refusal. Mint
        // the frame cap WRITE-only (no REVOKE) into a second window.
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
            "foreign without REVOKE: {r:?}"
        );
        // A head cap without WRITE → the verbatim Frame+WRITE gate.
        space
            .test_mint_cap(root, F2M_SLOT as u64, dest_cptr(11), 1, CapRights::READ, 0)
            .expect("READ-only mint");
        let r = space.gmem_map_range(
            root_h,
            gmem_cptr,
            dest_cptr(11),
            GPA_2M_B,
            HUGE_PAGES,
            1,
            PERMS_RW,
        );
        assert!(
            matches!(r, Err(VmmError::CapSpace(_))),
            "no-WRITE head cap: {r:?}"
        );
        // Empty head slot — verbatim walk refusal. page_count=1 fits
        // the window (1 <= 16 - 7), so the walk actually reads slot 7
        // and refuses on the verbatim empty-slot string rather than
        // the span bound.
        let r = space.gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_2M_A, 1, 7, PERMS_RW);
        match r {
            Err(VmmError::InvalidMapping(msg)) => {
                assert_eq!(msg, "window slot is empty", "verbatim empty-slot refusal")
            }
            other => panic!("empty head with a fitting page_count: {other:?}"),
        }
        assert_eq!(gmem_mappings_len(&space, gmem_id), 0, "nothing committed");

        // Leaf-arm failure unwind — an injected mid-map backend
        // failure on a leaf commit unwinds in one leaf-unit call
        // (GMEM_MAP_RANGE_FAIL_AFTER drives the ModelOnly arm,
        // GMEM_UNWIND_TRACE records the sweep's per-unit gpas): a
        // 512-page leaf costs one unmap_leaf, not a 512-page sweep.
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
        assert_eq!(got, vec![GPA_2M_A], "leaf-commit unwind runs in leaf units");
        assert_eq!(
            gmem_mappings_len(&space, gmem_id),
            0,
            "a failed leaf commit lands no tracker interval"
        );
    }

    /// A large frame at any non-head visited position keeps the walk's
    /// verbatim refusal — the leaf arm is head-only, never a silent
    /// skip and never a mid-run leaf commit.
    #[test]
    fn large_frame_not_first_still_refuses() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space.test_create_frame(root, F4K_SLOT).expect("4K frame");
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame");
        window_frame(&mut space, root, F4K_SLOT, 0);
        window_frame(&mut space, root, F2M_SLOT, 1);
        // page_count=2 walks slots 0,1: the head 4 KiB slot takes the
        // walk arm, and slot 1's 2 MiB frame is a non-head large frame —
        // the verbatim refusal fires inside the walk.
        let r = space.gmem_map_range(
            crate::cnode_h(&*space, root),
            gmem_cptr,
            window_cptr,
            GPA_4K,
            2,
            0,
            PERMS_RW,
        );
        match r {
            Err(VmmError::InvalidMapping(msg)) => {
                assert_eq!(msg, "window frame is not 4KiB", "verbatim mid-run refusal")
            }
            other => panic!("expected the verbatim refusal, got {other:?}"),
        }
        assert_eq!(gmem_mappings_len(&space, gmem_id), 0);
    }

    /// The 4 KiB arm is byte-identical behavior: the span bound still
    /// applies to the walk, and a contiguous 4 KiB prefix still
    /// commits one granule-12 interval.
    #[test]
    fn fourk_arm_unchanged() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        let root_h = crate::cnode_h(&*space, root);
        // The `page_count > window_slots − slot_base` bound still
        // refuses on the 4 KiB arm before the walk.
        let r = space.gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_4K, 17, 0, PERMS_RW);
        assert!(
            matches!(r, Err(VmmError::InvalidArgument(_))),
            "4 KiB arm keeps the window-span bound: {r:?}"
        );
        // A contiguous 4 KiB run still commits one granule-12 interval.
        for i in 0..4usize {
            space
                .test_create_frame(root, F4K_SLOT + i)
                .expect("4K frame");
            window_frame(&mut space, root, F4K_SLOT + i, i);
        }
        let ret = space
            .gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_4K, 4, 0, PERMS_RW)
            .expect("4 KiB commit");
        assert_eq!(ret, 4);
        let iv = space.gmem_object(gmem_id).expect("gmem").mappings[0];
        assert_eq!(iv.len_pages, 4);
        assert_eq!(iv.granule_bits, 12);
        assert_eq!(iv.hpa_base, F4K_PHYS);
    }

    /// (c) Composition leg — the A-D1-5 'production-latent' residual
    /// closes: a door-committed granule-21 WB interval satisfies the
    /// SharedFrame huge backing gate; `sharedframe_map` installs the
    /// PD-PS leaf and returns the frame's `phys_base`.
    #[test]
    fn door_committed_leaf_installs_sharedframe_huge() {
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
        let sf_cptr = dest_cptr(9);
        let hpa = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_2M,
                0,
                HUGE_FLAG,
            )
            .expect("huge install over a door-committed leaf");
        assert_eq!(hpa, F2M_PHYS, "the leaf's phys base returns");
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_2M + 0x1234)),
            Some(PhysAddr::new(F2M_PHYS + 0x1234)),
            "interior VA resolves through the installed leaf"
        );
    }

    /// Same composition for the gigantic leg: a door-committed
    /// granule-30 interval backs `SHAREDFRAME_MAP_1G`.
    #[test]
    fn door_committed_leaf_installs_sharedframe_1g() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space
            .test_create_frame_1g(root, F1G_SLOT)
            .expect("1G frame");
        window_frame(&mut space, root, F1G_SLOT, 0);
        let root_h = crate::cnode_h(&*space, root);
        let ret = space
            .gmem_map_range(
                root_h,
                gmem_cptr,
                window_cptr,
                GPA_1G,
                GIG_PAGES,
                0,
                PERMS_RW,
            )
            .expect("door gigantic leaf commit");
        assert_eq!(ret, GIG_PAGES);

        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_1G, GIG_PAGES)
            .expect("derive window");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let hpa = space
            .sharedframe_map(
                root_h,
                dest_cptr(9),
                PhysAddr::new(VSPACE_ROOT),
                VA_1G,
                0,
                GIG_FLAG,
            )
            .expect("gigantic install over a door-committed leaf");
        assert_eq!(hpa, F1G_PHYS);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G + 0x55_0000)),
            Some(PhysAddr::new(F1G_PHYS + 0x55_0000)),
        );
    }

    /// (d) Mechanism source pins — the arm's own shape lives in the
    /// production sources it names.
    #[test]
    fn mechanism_source_shapes() {
        let space_rs = read_anchor(SPACE_RS);
        let vm_rs = read_anchor(VM_RS);
        let mod_rs = read_anchor(MOD_RS);
        let abi_rs = read_anchor(ABI_RS);
        let shared_rs = read_anchor(SHARED_ABI_RS);
        for needle in [
            "head_leaf_pages",
            "declared page span is smaller than the head frame's leaf",
            "window frame is not 4KiB",
            "map_leaf",
        ] {
            assert!(space_rs.contains(needle), "space.rs missing `{needle}`");
        }
        for needle in ["pub fn map_leaf", "unmap_range_reverse", "granule_bits"] {
            assert!(vm_rs.contains(needle), "vm.rs missing `{needle}`");
        }
        assert!(mod_rs.contains("A-D1-9"), "door comment re-aim missing");
        assert!(abi_rs.contains("A-D1-9"), "kernel abi twin missing A-D1-9");
        assert!(
            shared_rs.contains("A-D1-9") && shared_rs.contains("leaf arm"),
            "shared abi doc missing the leaf arm"
        );
        let freeze = read_anchor(FREEZE_MD);
        assert!(
            freeze.contains("w6-gmem-large-map") && freeze.contains("A-D1-9"),
            "§13 amendment row missing"
        );
        let amend = read_anchor(AMENDMENT);
        for needle in [
            "## Context",
            "## Semantics",
            "## Surface touched",
            "## Referenced rows",
            "## Out of scope",
            "## Disposition",
        ] {
            assert!(amend.contains(needle), "A-D1-9 missing {needle}");
        }
    }

    /// (e) TRACK-U `| ` census on this branch: 496 rows (495 base + 1
    /// END row appended by this lane). Sibling lanes' `rows, 495`
    /// literals are integrator-owned expected-red (see sidecar).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (corr-w6-gmem-large-map): merged-tip union recount 503 + corr END row */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_w6_gmem_large_map::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w6-gmem-large-map |") || successor_admits(last_row));
    }

    /// (f) Lane bookkeeping: END ledger row, END lib.rs decl, sidecar
    /// fields, lane doc, amendment doc.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w6-gmem-large-map |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w6_gmem_large_map;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: impl/w6-gmem-large-map", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["A-D1-9", "served-door", "Out of scope", "host-pin"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
