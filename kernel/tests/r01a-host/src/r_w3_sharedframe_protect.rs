//! A-D1-4 — `SYS_SHAREDFRAME_PROTECT` (row 78): the demote-only
//! rights door for live SharedFrame installs — the A-D1-1 named
//! out-of-scope item ("a SYS_SHAREDFRAME-protect/reprotect door —
//! write→read downgrade of an installed page"). RDI = sf cptr
//! (WRITE), RSI = the window page's gpa_base, RDX = the new
//! `FRAME_MAP_*` rights word. Widening refuses before any PTE is
//! touched; EXEC refuses outright (absent from the family mask).
//! Each in-scope install takes `reprotect_page_expect` — the
//! F-MM-1-8 conditional re-flag under one `PAGE_TABLE_EDIT_LOCK`
//! hold — and both paired records' `map_flags` rewrite in the same
//! pass. Stale records drop, NeverRegistered owners fail closed,
//! shootdown failure marks the frame record pending and refuses
//! with committed demotions persisted.
//!
//! Software-model evidence only — no hardware claim. On host the
//! door body runs verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` now records the PTE flag word per leaf
//! (A-D1-4 mirror) so the pins observe the rights rewrite itself,
//! not just the records.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-4-SHAREDFRAME-PROTECT.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W3_SHAREDFRAME_PROTECT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w3-sharedframe-protect.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const USER_VA2: u64 = 0x0000_0040_1000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    // Root slot 2 is the destination CNode cap — the second backing
    // frame takes slot 3.
    const FRAME_SLOT2: usize = 3;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;

    /// Model PTE flag words (`crate::mm::vmm::PageFlags` consts):
    /// PRESENT|USER|NO_EXECUTE(+WRITABLE).
    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        // The model TRANSLATIONS/vspace registry is kernel-global —
        // flush it so a sibling test's committed installs don't leak
        // across fixtures (TRANSLATION_FLAGS rides the same reset).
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

    /// Vm + vCPU + derived GuestMemory through the production cap path
    /// (r30_6 layout): authority 4, vm 5, vcpu 7, gmem 8.
    fn model_vm_family(space: &mut CapabilitySpace, root: u64, destination: u64) -> (u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let _ = space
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
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8))
    }

    /// A backed gmem: 4 KiB frames committed at `GPA_BASE` (+`0x1000`
    /// when `two_pages`) — the SharedFrame window's coverage.
    fn backed_gmem(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> u64 {
        let frame_id = space
            .test_create_frame(root, FRAME_SLOT)
            .expect("backing frame");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                FRAME_SLOT as u64,
                GPA_BASE,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit");
        frame_id
    }

    fn pte_flags(vspace_root: u64, va: u64) -> Option<u64> {
        vmm::TRANSLATION_FLAGS
            .lock()
            .get(&(vspace_root, va))
            .copied()
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// (a) TRACK-U `| ` census on this branch: 460 rows (459 base + 1
    /// END row appended by this lane).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-protect): +1 corr END row */ /* Re-aim (w3-sharedframe-protect): +1 lane END row */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_w3_sharedframe_protect::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w3-sharedframe-protect |") || successor_admits(last_row));
    }

    /// (b) A writable install demotes to read-only: the PTE's WRITABLE
    /// bit clears (PRESENT/USER/NX preserved, phys untouched) and BOTH
    /// paired records' `map_flags` rewrite in the same pass.
    #[test]
    fn protect_demotes_writable_install_paired_records() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        assert!(sf_cap.has_right(CapRights::WRITE));
        let sf_cptr = dest_cptr(9);

        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("writable sharedframe map");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RW));

        let protected = space
            .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
            .expect("protect demote");
        assert_eq!(protected, 1);
        // The leaf re-flagged in place: same phys, WRITABLE cleared,
        // PRESENT|USER|NO_EXECUTE preserved.
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            Some(PhysAddr::new(FRAME_PHYS))
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        // Both paired records carry the new rights word.
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        let install = sf
            .installed()
            .iter()
            .flatten()
            .next()
            .expect("install record");
        assert_eq!(install.map_flags, 0);
        assert_eq!(install.gpa, GPA_BASE);
        let frame = space.frame_object(frame_id).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .any(|m| m.user_vaddr == USER_VA && m.map_flags == 0));
        // Idempotent: a no-op demotion still re-protects (0 ⊆ 0).
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            1
        );
    }

    /// (b) Page selection is exact: a multi-page window demotes only
    /// the named page's installs — the sibling page's PTE and records
    /// keep their rights word.
    #[test]
    fn protect_selects_only_the_named_window_page() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        // Two backing pages: GPA_BASE and GPA_BASE+0x1000.
        let _frame1 = backed_gmem(&mut space, root, gmem_cptr);
        space
            .test_create_frame(root, FRAME_SLOT2)
            .expect("second backing frame");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                FRAME_SLOT2 as u64,
                GPA_BASE + 0x1000,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit page 1");
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 2)
            .expect("derive 2-page window");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);

        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map page 0");
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                1,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map page 1");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RW));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RW));

        // Protect page 0 only — page 1's install is untouched.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            1
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RW));
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        let page1 = sf
            .installed()
            .iter()
            .flatten()
            .find(|m| m.gpa == GPA_BASE + 0x1000)
            .expect("page-1 install");
        assert_eq!(page1.map_flags, crate::syscall::FRAME_MAP_WRITE);

        // Installs spanning pages never co-sweep: protecting page 1
        // hits only its own record.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE + 0x1000, 0)
                .unwrap(),
            1
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RO));
    }

    /// (c) Demote-only refusal shapes: widening refuses outright (a bit
    /// no live install carries), EXEC refuses, unknown bits refuse, an
    /// unaligned/out-of-window gpa refuses, a page with no installs
    /// refuses, and a WRITE-less cap refuses — the door is
    /// WRITE-holder-only.
    #[test]
    fn demote_only_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .expect("derive");
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        let sf_cptr = dest_cptr(9);

        // No installs yet — the named page refuses.
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0),
            Err(VmmError::InvalidMapping(_))
        ));

        // Argument gates (before any install consult).
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE | 1, 0),
            Err(VmmError::InvalidGpa)
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE + 0x1000, 0),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 1 << 5),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, crate::syscall::FRAME_MAP_EXEC,),
            Err(VmmError::InvalidArgument(_))
        ));
        // A non-SharedFrame cap (the backing frame at root slot 1).
        assert!(matches!(
            space.sharedframe_protect(root_h, FRAME_SLOT as u64, GPA_BASE, 0),
            Err(VmmError::CapSpace(_))
        ));

        // A read-only install — widening to WRITE refuses.
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("ro sharedframe map");
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, crate::syscall::FRAME_MAP_WRITE,),
            Err(VmmError::InvalidArgument(_))
        ));
        // The refused widen left the PTE and records untouched.
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(
            space.test_sharedframe_install_count(
                space.test_slot_cap(destination, 9).unwrap().object_ref
            ),
            1
        );

        // WRITE-holder-only: same cap without WRITE refuses.
        let mut ro_cap = sf_cap;
        ro_cap.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 10, ro_cap)
            .expect("read-only sf cap");
        assert!(matches!(
            space.sharedframe_protect(root_h, dest_cptr(10), GPA_BASE, 0),
            Err(VmmError::CapSpace(_))
        ));
    }

    /// (c) The sweep consult legs: a Destroyed owner drops both stale
    /// records (protect reports 0 re-protected — nothing live was
    /// demoted); a wedged Protect shootdown refuses with the leaf
    /// already re-flagged and the frame record marked pending — the
    /// next pass re-drives the acknowledged shootdown and, the leaf
    /// still live, clears the mark and KEEPS the pair (Re-aim
    /// (corr-w3-sharedframe-protect): F-W3SP-REV-1 — pending on a
    /// live leaf means "invalidation owed", never "record dead").
    #[test]
    fn consult_legs_stale_and_pending() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);

        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map");

        // Wedged shootdown: the PTE re-flags, the door refuses, the
        // frame record marks pending, and the paired records carry the
        // committed demoted word (Re-aim (corr-w3-sharedframe-protect):
        // the wedged arm now writes the demoted word into the pair —
        // the leaf is authoritative; pending means "invalidation owed
        // on a LIVE leaf", not "record dead").
        vmm::SHOOTDOWN_WEDGED.store(true, core::sync::atomic::Ordering::Relaxed);
        assert!(space
            .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
            .is_err());
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        let frame = space.frame_object(frame_id).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .any(|m| m.user_vaddr == USER_VA && m.shootdown_pending));
        vmm::SHOOTDOWN_WEDGED.store(false, core::sync::atomic::Ordering::Relaxed);
        // Re-aim (corr-w3-sharedframe-protect): the retry leg
        // discriminates leaf state — the leaf still translates to the
        // frame, so the ACK clears the pending mark and KEEPS the pair
        // at the committed demoted word; the count is 0 (nothing live
        // was re-flagged this pass) and the install survives.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            0
        );
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        let frame = space.frame_object(frame_id).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .any(|m| m.user_vaddr == USER_VA && !m.shootdown_pending));

        // A second install under a DIFFERENT root, then that owner
        // destroyed: the record is stale bookkeeping — both records
        // drop. The kept first pair is a live install again, so this
        // pass re-demotes it through the live leg and reports 1
        // (Re-aim (corr-w3-sharedframe-protect): under the orphaned
        // drop the count pinned 0; honest is 1 — the first install
        // survives and its leaf is re-driven).
        const VSPACE_ROOT2: u64 = 0x0308_0000;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT2), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT2),
                USER_VA,
                0,
                0, /* Re-aim (merge-w4-bzimage-consumer): narrowed bound is RO —
                   WRITE correctly refuses per A-D1-8 */
            )
            .expect("map under second root");
        vmm::destroy_vspace(
            PhysAddr::new(VSPACE_ROOT2),
            vmm::vspace_generation_of(PhysAddr::new(VSPACE_ROOT2)),
            &space,
        )
        .expect("destroy_vspace");
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            1
        );
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        let frame = space.frame_object(frame_id).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .all(|m| m.user_vaddr != USER_VA || m.vspace_root != PhysAddr::new(VSPACE_ROOT2)));
    }

    /// (d) Source-shape pins: the const twins carry row 78 beside the
    /// pinned reserved alias, the dispatch arm sits with the
    /// SharedFrame family and the reserved alternation keeps row 79
    /// alone, the door/helper/field exist, and libveridian serves the
    /// wrapper.
    #[test]
    fn mechanism_source_shapes() {
        let abi = read_anchor(ABI_RS);
        for needle in [
            "pub const SYS_DEVICE_RESERVED_78: u64 = 78;",
            "pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;",
            "SYS_DEVICE_RESERVED_78` name stays",
        ] {
            assert!(abi.contains(needle), "kernel abi.rs lost `{needle}`");
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "pub const SYS_DEVICE_RESERVED_78: u64 = 78;",
            "pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;",
            "SYS_SHAREDFRAME_PROTECT` | sf_cptr | gpa_base | rights",
            "A-D1-4",
        ] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        // The dispatch arm sits past the SharedFrame family's UNMAP
        // arm and before `_`; row 78 left the reserved alternation
        // (row 79 alone keeps the typed refusal).
        let mo = read_anchor(MOD_RS);
        let flat_mod = flat(&mo);
        let unmap_at = pos(&flat_mod, "abi::SYS_SHAREDFRAME_UNMAP=>{");
        let protect_at = pos(&flat_mod, "abi::SYS_SHAREDFRAME_PROTECT=>{");
        let wild_at = pos(
            &flat_mod,
            "_=>{crate::serial_println!(\"[SYSCALL]Unknownsyscall",
        );
        assert!(unmap_at < protect_at && protect_at < wild_at);
        assert!(!flat_mod.contains("crate::syscall::abi::SYS_DEVICE_RESERVED_79=>{"));
        assert!(
            !flat_mod
                .contains("SYS_DEVICE_RESERVED_78|crate::syscall::abi::SYS_DEVICE_RESERVED_79")
                && !flat_mod.contains("crate::syscall::abi::SYS_DEVICE_RESERVED_78=>{"),
            "reserved alternation still carries a device-reserved row"
        );
        let flat_space = flat(&read_anchor(SPACE_RS));
        for needle in [
            "pub(crate)fnsharedframe_protect(",
            "fnupdate_shared_install_flags(",
            "fnupdate_install_flags(",
            "pubgpa:u64,",
            "reprotect_page_expect(",
            "rightswideningrefused",
            "windowpagehasnoinstalledtranslations",
        ] {
            assert!(flat_space.contains(needle), "cap/space.rs lost `{needle}`");
        }
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert!(
            lv.contains("pub fn sharedframe_protect("),
            "libveridian lost the protect wrapper"
        );
        assert!(
            lv.contains("SYS_SHAREDFRAME_PROTECT"),
            "libveridian lost the const use"
        );
    }

    /// (d) A-D1-4 amendment record + manifest drift coverage + the
    /// freeze doc's §13 row.
    #[test]
    fn amendment_record_and_manifest() {
        let a = read_anchor(AMENDMENT);
        for needle in [
            "A-D1-4",
            "RECORDED",
            "## Surface touched",
            "## Referenced rows",
            "SYS_SHAREDFRAME_PROTECT",
            "78",
            "## Out of scope",
            "A-D1-1",
            "demote",
        ] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let freeze = read_anchor(FREEZE_MD);
        let f = flat(&freeze);
        for needle in [
            "w3-sharedframe-protect(A-D1-4",
            "feat/w3-sharedframe-protect",
            "SYS_SHAREDFRAME_PROTECT",
        ] {
            assert!(f.contains(needle), "freeze doc missing `{needle}`");
        }
        // The manifest carries the armed row + the decision file hash.
        let m = read_anchor(MANIFEST);
        for needle in [
            "SYS_SHAREDFRAME_PROTECT: u64 = 78",
            "A-D1-4-SHAREDFRAME-PROTECT.md",
            "arms = 82",
            "members = 84",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        // R0_E1 admits the armed row.
        let e1 = read_anchor(R0_E1_MD);
        assert!(e1.contains("A-D1-4"), "R0_E1 missing A-D1-4");
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, sidecar
    /// fields, lane doc.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w3-sharedframe-protect |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w3_sharedframe_protect;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w3-sharedframe-protect", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["A-D1-4", "SharedFrame", "Out of scope", "host-model"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
