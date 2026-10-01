//! REV-W3-SHAREDFRAME-PROTECT — hostile independent review of
//! `w3-sharedframe-protect` (A-D1-4, `SYS_SHAREDFRAME_PROTECT` on
//! armed row 78), read-only on production files and the lane's own
//! files.
//!
//! Verdict: **REVISE — 0c/0M/1m/2n.** Every headline claim re-derived
//! on the host model and at source: the demote-only algebra is real
//! (subset gate over the LIVE set's recorded `map_flags`, run before
//! any PTE/record mutation; EXEC + unknown bits refused; the PTE flag
//! word is synthesized from a fixed PRESENT|USER|NO_EXECUTE profile so
//! no caller bit can unset PRESENT/USER or set PAT/PCD/GLOBAL), the
//! page-exact selection is real (`SharedInstall.gpa` recorded at map),
//! the per-leaf phys-match never touches a foreign PTE, the WRITE
//! gate consults the looked-up cap's own rights in the caller's
//! cspace, both paired records rewrite in the same CAP_SPACE hold,
//! and the census/amendment surface is internally consistent
//! (82 arms / 84 members / 92 names / manifest rebake verified).
//!
//! F-W3SP-REV-1 (m): the door manufactures `shootdown_pending` on a
//! STILL-PRESENT re-flagged leaf (`reprotect_page_expect` →
//! `ShootdownFailed` → `mark_mapping_pending`), but every pending
//! consumer implements the F-20-4 contract "the unmap already cleared
//! the PTE — an ACK proves the last stale reference gone, drop the
//! record". A retry-ACK therefore drops BOTH paired records under a
//! live (RO, user, still-translating) leaf — this door's own pending
//! leg, `sweep_shared_installs`, and `unmap_frame_translations` all
//! do it. The orphan is unwedgeable (no record can ever reach the
//! page again: the vaddr stays "already mapped" to the bookkeeping
//! layer) and, on frame death, a dangling read-only translation is
//! left pointing into reclaimed memory. Same latent shape row 10
//! `SYS_FRAME_PROTECT` carries — but this door extends it to paired
//! records and a new object family, and the lane files it as
//! "teardown-committed" when nothing tears the translation down.
//! FIX: discriminate leaf state in the pending leg (present leaf ⇒
//! retain the pair with the demoted word, clear pending only after
//! the re-driven ACK; absent ⇒ drop) or actually unmap on retry.
//! Expected-red pin `defect_m_w3sp_rev1_pending_orphans_live_leaf`.
//!
//! F-W3SP-REV-2 (n): `update_shared_install_flags` discards BOTH
//! exact-match bools (`FrameObject::update_mapping_flags` and
//! `SharedFrameObject::update_install_flags`) — a half-failed pair
//! update still writes the other side, silently diverging the two
//! records it exists to keep in lockstep. Expected-red pin
//! `defect_n_w3sp_rev2_update_flags_bool_discarded`.
//!
//! F-W3SP-REV-3 (n): reserved-row narration still names row 78 as
//! reserved-typed (`r40_1` header "72, 78, 79 to the typed refusal"
//! + "78|79 alternation" arm text, `r40_2` "5 reserved-typed
//! (67–69 + 72/78/79)", `r40_3` "78/79" remark) — machine-checked
//! cells all correct, comments drifted. Expected-red pin
//! `defect_n_w3sp_rev3_reserved_comment_drift`.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{Capability, CapRights, CapType};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::{PhysAddr, VirtAddr};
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
    const LANE_DOC: &str = "docs/tracku/W3_SHAREDFRAME_PROTECT.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W3_SHAREDFRAME_PROTECT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w3-sharedframe-protect.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const R40_1: &str = "kernel/tests/r01a-host/src/r40_1.rs";
    const R40_2: &str = "kernel/tests/r01a-host/src/r40_2.rs";
    const R40_3: &str = "kernel/tests/r01a-host/src/r40_3.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const VSPACE_ROOT2: u64 = 0x0308_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const USER_VA2: u64 = 0x0000_0040_1000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_SLOT2: usize = 3;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;
    const FOREIGN_PHYS: u64 = 0x2_0000_0000;

    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);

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

    fn model_vm_family(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64) {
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

    /// The same wired-up fixture every leg needs: sf at destination
    /// slot 9 over a one-page backed gmem window at `GPA_BASE`.
    fn wired_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64) {
        let (_gmem_id, gmem_cptr) = model_vm_family(space, root, destination);
        backed_gmem(space, root, gmem_cptr);
        space
            .sharedframe_derive(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                2,
                9,
                GPA_BASE,
                1,
            )
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        (sf_id, dest_cptr(9))
    }

    /// The review lane adds exactly one TRACK-U END row — the `| `
    /// census on this branch is 461 (lane head's 460 + 1; Re-aim
    /// (corr-w3-sharedframe-protect): the corrective's own END row
    /// makes it 462 here) — and the
    /// row lands at END.
    #[test]
    fn tracker_census_and_ledger_row() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert_eq!(rows, 576 /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-protect): +1 corr END row */, /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* +1 END row over the lane head's 460 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            /* +1 END row over the lane head's 460 */
            "TRACK-U `| ` census drifted"
        );
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w3-sharedframe-protect |")
                || successor_admits(last_row),
            "last ledger row is not this review's row or an admit"
        );
    }

    /// lib.rs admissions: END decl (exactly one, last-or-admitted),
    /// MODS and ROWS members present.
    #[test]
    fn lib_rs_admissions() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("pub mod r_rev_w3_sharedframe_protect;").count(),
            1
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w3_sharedframe_protect;"
                || successor_admits(last_mod),
            "last mod is not this review's decl or an admit"
        );
        for needle in [
            "\"r_rev_w3_sharedframe_protect\"",
            "\"| rev-w3-sharedframe-protect |\"",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
    }

    /// Demote-only, independently re-derived on the model: every
    /// widening shape refuses, every refusal class maps to the right
    /// VmmError, and a refused widen leaves PTE and records byte-
    /// identical.
    #[test]
    fn demote_only_matrix_reverified() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = wired_window(&mut space, root, destination);
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();

        // No installs → InvalidMapping (not InvalidArgument — the page
        // names nothing).
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        // Argument gates precede any consult.
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE | 1, 0),
            Err(VmmError::InvalidGpa)
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE + 0x1000, 0),
            Err(VmmError::InvalidArgument(_))
        ));
        // Unknown bits and EXEC refuse outright — EXEC is absent from
        // the family mask entirely (bit-alias attack: cannot smuggle an
        // exec right through a rights word).
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 1 << 5),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(
                root_h,
                sf_cptr,
                GPA_BASE,
                crate::syscall::FRAME_MAP_EXEC,
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        // A Frame cptr (not SharedFrame) refuses CapSpace.
        assert!(matches!(
            space.sharedframe_protect(root_h, FRAME_SLOT as u64, GPA_BASE, 0),
            Err(VmmError::CapSpace(_))
        ));

        // A live RO install: widening to WRITE refuses, and the
        // refusal is total — leaf and BOTH records untouched.
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                0,
            )
            .expect("ro install");
        assert!(matches!(
            space.sharedframe_protect(
                root_h,
                sf_cptr,
                GPA_BASE,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);

        // WRITE-holder-only is enforced on the looked-up cap's own
        // rights word, not the caller's domain — a READ-bearing copy
        // of the same object refuses.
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

    /// The rights algebra is subset-over-recorded-flags, not "clear
    /// the W bit": a disjoint-bit rights word (the WC trick — asking
    /// for a bit the install never carried) refuses as widening, the
    /// gate vets EVERY live install of the named page before any
    /// mutation commits, and WC is a real recorded right that
    /// demotion can retain.
    #[test]
    fn rights_algebra_subset_not_w_bit() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = wired_window(&mut space, root, destination);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // The same window page installed twice in one vspace — a
        // W-only install and a W|WC install — so the gate must vet
        // both.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("w install");
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE | crate::syscall::FRAME_MAP_WC,
            )
            .expect("w|wc install");

        // Demoting to WC: the W-only install lacks the bit, so the
        // whole call refuses InvalidArgument — and the gate fires
        // BEFORE any mutation (neither leaf's flags moved).
        assert!(matches!(
            space.sharedframe_protect(
                root_h,
                sf_cptr,
                GPA_BASE,
                crate::syscall::FRAME_MAP_WC,
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RW));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RW));

        // Demoting to 0: 0 ⊆ every recorded word — both installs
        // commit in one call, and both records carry the requested
        // rights word verbatim (the WC bit drops with W — a full
        // demote writes the new word, not the intersection).
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            2
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RO));
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        let installs: Vec<_> = sf.installed().iter().flatten().collect();
        assert_eq!(installs.len(), 2);
        assert!(installs.iter().all(|m| m.map_flags == 0));
        // Idempotent re-demote is legal (0 ⊆ 0).
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            2
        );
    }

    /// In-scope means THIS window's installs of the named page — the
    /// walk demotes the same page under a second registered vspace in
    /// the same call, never touches a different window's install, and
    /// a phys-mismatch leaf is dropped as stale bookkeeping without
    /// the foreign PTE being written.
    #[test]
    fn selection_scope_cross_vspace_foreign_leaf() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let root_h = crate::cnode_h(&*space, root);
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        // A second window over the same gmem's second page.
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
            .expect("commit page 1");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .expect("derive window A");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_BASE + 0x1000, 1)
            .expect("derive window B");
        let sf_a_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_a = dest_cptr(9);
        let sf_b_id = space.test_slot_cap(destination, 10).unwrap().object_ref;
        let sf_b = dest_cptr(10);

        // Window A's page installed under TWO vspace roots; window B's
        // page under the first.
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT2), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_a,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("A under root1");
        space
            .sharedframe_map(
                root_h,
                sf_a,
                PhysAddr::new(VSPACE_ROOT2),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("A under root2");
        space
            .sharedframe_map(
                root_h,
                sf_b,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("B under root1");

        // One call demotes both of A's installs (the window's WRITE
        // holder commands its installs wherever they live) and leaves
        // window B's install byte-identical.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_a, GPA_BASE, 0)
                .unwrap(),
            2
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT2, USER_VA), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RW));
        let sf_b_obj = space.sharedframe_object(sf_b_id).expect("window B");
        assert_eq!(
            sf_b_obj
                .installed()
                .iter()
                .flatten()
                .next()
                .expect("B install")
                .map_flags,
            crate::syscall::FRAME_MAP_WRITE
        );

        // A second install of A's same page at a fresh va under
        // root1, then that leaf rebinds to a foreign phys (the domain
        // remapped its own va — record-vs-reality drift). The walk
        // drops the stale pair and never writes the foreign PTE.
        const USER_VA3: u64 = 0x0000_0040_2000;
        space
            .sharedframe_map(
                root_h,
                sf_a,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA3,
                0,
                0, /* Re-aim (merge-w4-bzimage-consumer): narrowed bound is RO —
                      a second WRITE install correctly refuses per A-D1-8 */
            )
            .expect("A second install root1");
        assert_eq!(space.test_sharedframe_install_count(sf_a_id), 3);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        pt.map_page(
            VirtAddr::new(USER_VA3),
            PhysAddr::new(FOREIGN_PHYS),
            vmm::PageFlags::PRESENT
                | vmm::PageFlags::USER
                | vmm::PageFlags::NO_EXECUTE,
        )
        .expect("foreign rebind");
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_a, GPA_BASE, 0)
                .unwrap(),
            2 // the two phys-matching leaves re-flag; the drifted one drops
        );
        assert_eq!(
            pt.translate(VirtAddr::new(USER_VA3)),
            Some(PhysAddr::new(FOREIGN_PHYS)),
            "foreign PTE was rewritten by the walk"
        );
        // The drifted pair dropped wholesale — both records, not one.
        assert_eq!(space.test_sharedframe_install_count(sf_a_id), 2);
        let frame = space.frame_object(frame_id).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .all(|m| m.user_vaddr != USER_VA3));
    }

    /// F-W3SP-REV-1 (m, expected-red until corr): the
    /// `shootdown_pending` contract is "the unmap already cleared the
    /// PTE — an ACK proves the last stale reference gone, drop the
    /// record" (`mark_mapping_pending` doc; the
    /// `unmap_frame_translations` pending arm's own comment). This
    /// door sets it on a leaf `reprotect_page_expect` just re-flagged
    /// and left PRESENT — so the retry-ACK drops BOTH paired records
    /// under a live RO translation. The orphan is unwedgeable (no
    /// record can ever reach the page again) and survives into frame
    /// teardown, where `unmap_frame_translations`' pending arm
    /// ACK-drops the record and frees the frame under a dangling RO
    /// PTE. FIXED shape (either fixes it): a translating leaf never
    /// outlives its paired records.
    #[test]
    fn defect_m_w3sp_rev1_pending_orphans_live_leaf() {
        // Model work under the harness lock; the assertion fires after
        // the guard drops so an expected-red panic never poisons it.
        let (leaf_alive, records_alive) = {
            let _g = TEST_LOCK.lock().unwrap();
            let (mut space, root, destination) = fresh_space();
            let root_h = crate::cnode_h(&*space, root);
            let (sf_id, sf_cptr) = wired_window(&mut space, root, destination);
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
                .expect("w install");

            // Wedged shootdown: leaf re-flagged RO in place, records
            // retained (pre-failure word), frame mapping marked
            // pending.
            vmm::SHOOTDOWN_WEDGED.store(true, core::sync::atomic::Ordering::Relaxed);
            let wedged = space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0);
            assert!(wedged.is_err(), "wedged protect must fail");
            assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
            vmm::SHOOTDOWN_WEDGED.store(false, core::sync::atomic::Ordering::Relaxed);
            // The next pass re-drives the acknowledged shootdown — an
            // ACK, which every pending consumer treats as "PTE proven
            // gone ⇒ drop the records".
            let _ = space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0);

            let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
            (
                pt.translate(VirtAddr::new(USER_VA)).is_some(),
                space.test_sharedframe_install_count(sf_id) > 0,
            )
        };

        // The invariant the F-20-4 shape requires: a leaf that still
        // translates MUST still have its paired records — else nothing
        // can ever reach it again (the F-20-5 bookkeeping invariant:
        // a PTE without records is untraceable).
        assert!(
            !leaf_alive || records_alive,
            "F-W3SP-REV-1: pending-ACK dropped the paired records under \
             a still-translating (RO) leaf — orphaned, unwedgeable \
             translation (needs corr lane)"
        );
    }

    /// F-W3SP-REV-2 (n, expected-red until corr):
    /// `update_shared_install_flags` exists to rewrite the pair in
    /// lockstep, yet discards BOTH exact-match bools — a frame-side
    /// miss still updates the window side (and vice versa), silently
    /// diverging the records. FIXED shape: the return values are
    /// consumed (bound, asserted, or gated).
    #[test]
    fn defect_n_w3sp_rev2_update_flags_bool_discarded() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        let body_at = flat_space
            .find("fnupdate_shared_install_flags(")
            .expect("update_shared_install_flags lost");
        let body = &flat_space[body_at..];
        let end = body
            .find("///A-D1-1:freea")
            .map(|e| body_at + e)
            .unwrap_or(flat_space.len());
        let body = &flat_space[body_at..end];
        assert!(
            body.contains("debug_assert!(frame.update_mapping_flags(")
                || body.contains("if!frame.update_mapping_flags(")
                || body.contains("=frame.update_mapping_flags(")
                || body.contains("debug_assert!(sf.update_install_flags(")
                || body.contains("if!sf.update_install_flags(")
                || body.contains("=sf.update_install_flags(")
                || body.contains("->bool"),
            "F-W3SP-REV-2: both exact-match bools still discarded — \
             half-failed pair update diverges silently (needs corr)"
        );
    }

    /// F-W3SP-REV-3 (n, expected-red until corr): the reserved-row
    /// narration still names row 78 reserved-typed — `r40_2`'s "5
    /// reserved-typed (67–69 + 72/78/79)" is now 4 (67–69 + 79), and
    /// `r40_1`/`r40_3` still narrate the armed row 78 in the
    /// 78|79-refusal alternation. FIXED shape: comments re-derived to
    /// the armed set.
    #[test]
    fn defect_n_w3sp_rev3_reserved_comment_drift() {
        let r2 = read_anchor(R40_2);
        let r1 = read_anchor(R40_1);
        let r3 = read_anchor(R40_3);
        assert!(
            !r2.contains("72/78/79")
                && !r1.contains("72, 78, 79")
                && !r3.contains("78/79"),
            "F-W3SP-REV-3: reserved-typed narration still names the \
             armed row 78 (comment drift, needs corr)"
        );
    }

    /// Census + amendment hygiene, re-derived: the reserved alternation
    /// narrowed to row 79 alone, row 78 served by a real arm beside the
    /// SharedFrame family, both ABI twins carry the armed const beside
    /// the kept alias, the manifest and freeze doc record it, and
    /// `SYS_DEVICE_RESERVED_78` stays in `NEVER_EMITTED` (the alias is
    /// never emitted on the wire).
    #[test]
    fn census_and_amendment_reverified() {
        let abi = read_anchor(ABI_RS);
        for needle in [
            "pub const SYS_DEVICE_RESERVED_78: u64 = 78;",
            "pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;",
        ] {
            assert!(abi.contains(needle), "kernel abi.rs lost `{needle}`");
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "pub const SYS_DEVICE_RESERVED_78: u64 = 78;",
            "pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;",
        ] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        let flat_mod = flat(&read_anchor(MOD_RS));
        // Alternation re-aimed: only 79 keeps the typed refusal.
        assert!(
            !flat_mod.contains("crate::syscall::abi::SYS_DEVICE_RESERVED_79=>{")
                && !flat_mod.contains(
                    "SYS_DEVICE_RESERVED_78|crate::syscall::abi::SYS_DEVICE_RESERVED_79"
                )
                && flat_mod.contains(
                    "crate::syscall::abi::SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69=>{"
                ),
            "reserved alternation still carries row 78 or lost row 79"
        );
        // The arm decodes rdi/rsi/rdx, takes CAP_SPACE, returns
        // 0-with-RDX=protected on Ok, err.as_return_code() on Err.
        for needle in [
            "abi::SYS_SHAREDFRAME_PROTECT=>{",
            "space.sharedframe_protect(caller_root,frame.rdi,frame.rsi,frame.rdx)",
            "frame.rdx=protected;",
        ] {
            assert!(flat_mod.contains(needle), "dispatch arm lost `{needle}`");
        }
        // Row 78 is out of every reserved census array: r40_1's served
        // member list arms SYS_SHAREDFRAME_PROTECT (not the alias), and
        // r40_3's NEVER_EMITTED keeps the alias (named, never emitted).
        let r1 = read_anchor(R40_1);
        assert!(
            r1.contains("\"SYS_SHAREDFRAME_PROTECT\"")
                && r1.contains("\"SYS_DEVICE_RESERVED_79\"")
                && !r1.contains("\"SYS_DEVICE_RESERVED_78\","),
            "r40_1 arm census drifted"
        );
        let r3 = read_anchor(R40_3);
        assert!(
            r3.contains("\"SYS_DEVICE_RESERVED_78\""),
            "r40_3 NEVER_EMITTED lost the row-78 alias (it must never emit)"
        );
        // Amendment + manifest + freeze doc.
        let a = read_anchor(AMENDMENT);
        for needle in [
            "A-D1-4",
            "RECORDED",
            "## Surface touched",
            "SYS_SHAREDFRAME_PROTECT",
            "## Out of scope",
        ] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let m = read_anchor(MANIFEST);
        for needle in [
            "SYS_SHAREDFRAME_PROTECT: u64 = 78",
            "A-D1-4-SHAREDFRAME-PROTECT.md",
            "arms = 82",
            "members = 84",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        let freeze = flat(&read_anchor(FREEZE_MD));
        assert!(
            freeze.contains("w3-sharedframe-protect(A-D1-4")
                && freeze.contains("SYS_SHAREDFRAME_PROTECT"),
            "freeze doc missing the amendment row"
        );
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert!(
            lv.contains("pub fn sharedframe_protect(")
                && lv.contains("SYS_SHAREDFRAME_PROTECT"),
            "libveridian lost the wrapper"
        );
    }

    /// The kernel-side claim that PTE flags are caller-proof: the
    /// door synthesizes the flag word from a fixed
    /// PRESENT|USER|NO_EXECUTE profile, adding WRITABLE only from the
    /// new rights word's WRITE bit — no caller bit can unset
    /// PRESENT/USER, set PWT/PCD/GLOBAL, or flip present/UC/WT.
    #[test]
    fn pte_flag_profile_caller_proof() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        let door_at = flat_space
            .find("pub(crate)fnsharedframe_protect(")
            .expect("door lost");
        let body = &flat_space[door_at..];
        let end = body
            .find("fnsharedframe_unmap(")
            .or_else(|| body.find("fnsweep_shared_installs("))
            .map(|e| door_at + e)
            .unwrap_or(flat_space.len());
        let body = &flat_space[door_at..end];
        for needle in [
            "PageFlags::PRESENT",
            "PageFlags::USER",
            "PageFlags::NO_EXECUTE",
            "FRAME_MAP_WRITE",
        ] {
            assert!(body.contains(needle), "door lost `{needle}`");
        }
        // The demote gate is the subset check over each live install's
        // recorded word, run before any mutation.
        assert!(
            body.contains("(new_flags&!m.map_flags)!=0"),
            "demote gate is not subset-over-recorded-flags"
        );
        // And the refusal texts are pinned (independently re-derived
        // error surface: InvalidArgument for the widening gate).
        assert!(body.contains("wideningrefused"));
        // The pending leg re-drives the shootdown instead of the
        // re-flag path, and `blocked` turns the call into
        // InvalidMapping.
        assert!(body.contains("retry_vspace_shootdown("));
        assert!(body.contains("mark_mapping_pending("));
    }

    /// Review bookkeeping: verdict-stamped doc, sidecar fields, and
    /// the impl lane's own artifacts still in place.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W3SP-REV-1",
            "F-W3SP-REV-2",
            "F-W3SP-REV-3",
            "pending",
        ] {
            assert!(doc.contains(needle), "review doc missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: rev/w3-sharedframe-protect",
            "VERDICT: REVISE",
            "SCOPE:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        // The lane's own files still exist and are untouched.
        let lane = read_anchor(LANE_DOC);
        assert!(lane.contains("A-D1-4"));
        let ledger = read_anchor(TRACKER);
        assert!(
            ledger.contains("| w3-sharedframe-protect |"),
            "lane's own ledger row lost"
        );
    }
}
