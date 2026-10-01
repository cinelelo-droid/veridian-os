//! A-D1-8 — `SYS_SHAREDFRAME_PROTECT`'s parent-scoped narrowing arm:
//! the residual the `w5-sharedframe-nested-corr` errata named verbatim
//! (ABI-FREEZE-1.0 §13): "PROTECT demotes installs, never `cap.rights`;
//! children of a PROTECT'd parent mint at the parent's full cap rights
//! — install-level demotion does not propagate to derived windows; a
//! rights-narrowing follow-on is named residual." This lane is that
//! follow-on. Protect now scopes the window CHAIN — the named page's
//! installs on the target window AND on every live descendant window
//! demote together; the narrowed word lands on the target's per-page
//! bound ledger records-first — entries persist past the installs'
//! teardown, intersect demote-only on repeat protects, and
//! `SYS_SHAREDFRAME_MAP` consults the chain minimum, so a demotion is
//! never re-widened via unmap+remap, a child derive, or a narrower
//! mint. `cap.rights` stays mint-time only (A-19-4 child mask on mint,
//! CDT cascade on revoke) — install-level narrowing is what
//! propagates. Wire shape unchanged: same row-78 registers, same RAX
//! — kernel-internal semantics → no §8 amendment, no manifest rebake,
//! no new §13 row.
//!
//! Software-model evidence only — no hardware claim. On host the door
//! bodies run verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` records the PTE flag word per leaf (A-D1-4
//! mirror) so the pins observe the demotion itself, not just the
//! records.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{Capability, CapRights, CapType};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::mm::vmm;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LANE_DOC: &str = "docs/tracku/W5_SHAREDFRAME_RIGHTS_NARROWING.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/w5-sharedframe-rights-narrowing.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const USER_VA2: u64 = 0x0000_0040_1000;
    const USER_VA3: u64 = 0x0000_0040_2000;
    const USER_VA4: u64 = 0x0000_0040_3000;
    const GPA_BASE: u64 = 0x4000_0000;
    const FRAME_SLOT: usize = 1;
    const FRAME_SLOT2: usize = 3;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;

    /// Model PTE flag words (`crate::mm::vmm::PageFlags` consts):
    /// PRESENT|USER|NO_EXECUTE(+WRITABLE).
    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        // The model TRANSLATIONS/vspace registry is kernel-global —
        // flush it so a sibling test's committed installs don't leak
        // across fixtures.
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

    /// A backed gmem: a 4 KiB frame committed at `GPA_BASE` — the
    /// SharedFrame window's coverage.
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

    /// The standard lane chain: model vm + one committed page, then
    /// W -> C single-page SharedFrame windows over `GPA_BASE` (dest
    /// slots 9/10), cptrs returned.
    fn window_chain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64) {
        let (_gmem_id, gmem_cptr) = model_vm_family(space, root, destination);
        backed_gmem(space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .expect("derive parent window");
        space
            .sharedframe_derive(root_h, dest_cptr(9), 2, 10, GPA_BASE, 1)
            .expect("derive child window");
        (dest_cptr(9), dest_cptr(10))
    }

    fn install_flags(space: &CapabilitySpace, sf_id: u64) -> Vec<u64> {
        space
            .sharedframe_object(sf_id)
            .expect("window object")
            .installed()
            .iter()
            .flatten()
            .map(|m| m.map_flags)
            .collect()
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

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent (the a-evid-corr
    /// terminator shape).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// Recount a `kernel/src/<cluster>/` directory's .rs LoC exactly the
    /// way R0_14's cluster table defines it (newline count per file).
    fn cluster_loc(rel_dir: &str) -> u64 {
        let mut total = 0u64;
        for ent in std::fs::read_dir(crate::source_pins::anchor_path(rel_dir))
            .unwrap_or_else(|_| panic!("{rel_dir} unreadable"))
        {
            let path = ent.expect("dir entry").path();
            if path.extension().map_or(false, |e| e == "rs") {
                total += std::fs::read_to_string(&path)
                    .unwrap_or_else(|_| panic!("{path:?} unreadable"))
                    .lines()
                    .count() as u64;
            }
        }
        total
    }

    /// The numeric LoC cell (third `|`-field) of an R0_14 cluster row.
    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("cluster row loc cell")
            .trim()
            .replace(',', "")
            .parse()
            .expect("cluster row loc parse")
    }

    /// (a) TRACK-U `| ` census on this branch: 490 rows (489 tip + this
    /// lane's END row).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
       assert_eq!(rows, 576 /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w5-rights-narrowing): +1 corr END row */ /* Re-aim (rev-w5-sharedframe-rights-narrowing): +1 END row */ /* Re-aim (w5-sharedframe-rights-narrowing): +1 lane END row over the 489-row tip */, "TRACK-U `| ` census drifted"); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w5-sharedframe-rights-narrowing |")
                || successor_admits(last_row)
        );
    }

    /// (b) Narrowing the parent's authority demotes the chain's live
    /// installs transitively: one protect covers the target's AND the
    /// descendant's installs at the named page — both PTEs re-flag RO,
    /// both paired records carry the demoted word, and the narrowed
    /// word lands on the TARGET's bound ledger only (a descendant
    /// never writes bounds of its own).
    #[test]
    fn protect_demotes_the_whole_chain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (w_cptr, c_cptr) = window_chain(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let w_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let c_id = space.test_slot_cap(destination, 10).unwrap().object_ref;

        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        // Both windows install the same gpa — distinct leaves in one
        // vspace.
        space
            .sharedframe_map(
                root_h,
                w_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("parent install");
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("child install");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RW));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RW));

        let protected = space
            .sharedframe_protect(root_h, w_cptr, GPA_BASE, 0)
            .expect("protect the chain");
        assert_eq!(protected, 2);
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RO));
        // The leaves re-flag in place — same phys, rights only.
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            Some(PhysAddr::new(FRAME_PHYS))
        );
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA2)),
            Some(PhysAddr::new(FRAME_PHYS))
        );
        assert_eq!(install_flags(&space, w_id), vec![0]);
        assert_eq!(install_flags(&space, c_id), vec![0]);
        // The narrowed word is recorded on the TARGET's bound ledger —
        // entries persist past the installs' teardown; a descendant
        // consults them through the walk but never writes its own.
        assert_eq!(space.shared_narrowed_bound(w_id, GPA_BASE), Some(0));
        assert_eq!(space.shared_narrowed_bound(c_id, GPA_BASE), None);
        // Idempotent: a second protect at the same word re-demotes
        // cleanly and re-records the same bound.
        assert_eq!(
            space
                .sharedframe_protect(root_h, w_cptr, GPA_BASE, 0)
                .expect("repeat protect"),
            2
        );
    }

    /// (b) The chain walk is transitive: W -> C -> GC installs all
    /// demote under one protect on the root of the chain.
    #[test]
    fn narrowing_walks_two_generations() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (w_cptr, c_cptr) = window_chain(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, c_cptr, 2, 11, GPA_BASE, 1)
            .expect("derive grandchild window");
        let gc_cptr = dest_cptr(11);
        let gc_id = space.test_slot_cap(destination, 11).unwrap().object_ref;

        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        for (cptr, va) in [(w_cptr, USER_VA), (c_cptr, USER_VA2), (gc_cptr, USER_VA3)] {
            space
                .sharedframe_map(
                    root_h,
                    cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    va,
                    0,
                    crate::syscall::FRAME_MAP_WRITE,
                )
                .expect("chain install");
        }
        assert_eq!(
            space
                .sharedframe_protect(root_h, w_cptr, GPA_BASE, 0)
                .expect("protect the three-deep chain"),
            3
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA3), Some(PTE_RO));
        assert_eq!(install_flags(&space, gc_id), vec![0]);
        // And the bound now gates the grandchild's map door: a writable
        // reinstall exceeds the chain minimum.
        space
            .sharedframe_unmap(root_h, gc_cptr)
            .expect("grandchild unmap");
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                gc_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA3,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidMapping(_))
        ));
    }

    /// (b) Scope is the DERIVE CHAIN, not the gmem: a sibling window —
    /// gmem-derived beside the target, covering the same page — is out
    /// of scope; its install and records keep their rights word.
    #[test]
    fn sibling_windows_stay_out_of_scope() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let _f = backed_gmem(&mut space, root, gmem_cptr);
        let _ = gmem_id;
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .expect("derive parent window");
        space
            .sharedframe_derive(root_h, dest_cptr(9), 2, 10, GPA_BASE, 1)
            .expect("derive child window");
        // Sibling: a second gmem-derived window over the same page.
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 12, GPA_BASE, 1)
            .expect("derive sibling window");
        let s_id = space.test_slot_cap(destination, 12).unwrap().object_ref;

        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        for (cptr, va) in [
            (dest_cptr(9), USER_VA),
            (dest_cptr(10), USER_VA2),
            (dest_cptr(12), USER_VA3),
        ] {
            space
                .sharedframe_map(
                    root_h,
                    cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    va,
                    0,
                    crate::syscall::FRAME_MAP_WRITE,
                )
                .expect("chain/sibling install");
        }
        assert_eq!(
            space
                .sharedframe_protect(root_h, dest_cptr(9), GPA_BASE, 0)
                .expect("protect the chain"),
            2
        );
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RO));
        // The sibling's leaf and records keep WRITABLE.
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA3), Some(PTE_RW));
        assert_eq!(
            install_flags(&space, s_id),
            vec![crate::syscall::FRAME_MAP_WRITE]
        );
    }

    /// (b) The bound outlives the installs that produced it: after a
    /// protect + uninstall, a writable reinstall at the bound page
    /// refuses at the map door (InvalidMapping), while a still-subset
    /// install admits. Demote-only is forever — not just while a live
    /// install happens to hold the narrowed word.
    #[test]
    fn bound_survives_install_teardown() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (w_cptr, c_cptr) = window_chain(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("child install");
        assert_eq!(
            space
                .sharedframe_protect(root_h, w_cptr, GPA_BASE, 0)
                .expect("protect"),
            1
        );
        space
            .sharedframe_unmap(root_h, c_cptr)
            .expect("child unmap");
        // WRITE reinstall refuses; RO reinstall admits at bound ⊆ arg.
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                0,
            )
            .expect("ro reinstall inside the bound");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RO));
    }

    /// (b) The bound is page-exact and binds the target itself: a
    /// protect on page G narrows only that page's ledger — the
    /// window's other pages keep their installs, and the target's own
    /// fresh WRITE install at G now consults the bound it recorded.
    #[test]
    fn bound_is_page_exact_and_gates_the_target() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let _f = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        // Second committed page at GPA_BASE+0x1000.
        space
            .test_create_frame(root, FRAME_SLOT2)
            .expect("second backing frame");
        space
            .gmem_map(
                root_h,
                gmem_cptr,
                FRAME_SLOT2 as u64,
                GPA_BASE + 0x1000,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("page-1 commit");
        // W over BOTH pages; C nested over page 0 only.
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 2)
            .expect("derive two-page parent");
        space
            .sharedframe_derive(root_h, dest_cptr(9), 2, 10, GPA_BASE, 1)
            .expect("derive child over page 0");
        let (w_cptr, c_cptr) = (dest_cptr(9), dest_cptr(10));
        let w_id = space.test_slot_cap(destination, 9).unwrap().object_ref;

        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("child install on page 0");
        space
            .sharedframe_map(
                root_h,
                w_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                1,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("parent install on page 1");
        // Protect page 0: only the child's install demotes — the
        // target had none at G.
        assert_eq!(
            space
                .sharedframe_protect(root_h, w_cptr, GPA_BASE, 0)
                .expect("protect page 0"),
            1
        );
        // Page 1's install is untouched.
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RW));
        // The bound gates the TARGET's own fresh installs too — W never
        // installed at G, but bound(W, G) = 0 now holds.
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                w_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA4,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        // Page 1 remains installable — the bound is per-page.
        space
            .sharedframe_map(
                root_h,
                w_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA4,
                1,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("page-1 install outside the bound");
        assert_eq!(install_flags(&space, w_id).len(), 2);
    }

    /// (b) Cap-rights narrowing composes with the bound: a narrower
    /// mint (READ-only) still refuses writable installs at the
    /// pre-existing cap gate, and after a protect the bound consult
    /// refuses them on the FULL-rights cap too — two distinct refusal
    /// classes, one per authority stage.
    #[test]
    fn cap_gate_and_bound_gate_compose() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (w_cptr, c_cptr) = window_chain(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let c_id = space.test_slot_cap(destination, 10).unwrap().object_ref;
        // Mint a READ-only handle on the same child window — mint-time
        // narrowing stays mint-time only.
        let c_handle = space
            .test_handle_for(CapType::SharedFrame, c_id)
            .expect("child handle");
        space
            .test_insert_cap(
                destination,
                13,
                Capability::for_object(
                    CapType::SharedFrame,
                    CapRights::READ,
                    c_handle,
                ),
            )
            .expect("narrower mint");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        // Cap gate (existing): READ-only cap cannot install writable.
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                dest_cptr(13),
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::CapSpace(_))
        ));
        // Install RW via the full-rights cap, then protect the parent.
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("child install");
        space
            .sharedframe_protect(root_h, w_cptr, GPA_BASE, 0)
            .expect("protect");
        // Bound gate (new): the full-rights child cap cannot re-widen.
        space
            .sharedframe_unmap(root_h, c_cptr)
            .expect("child unmap");
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidMapping(_))
        ));
    }

    /// (b) The demote-only gate is unchanged on the target: a widening
    /// arg refuses BEFORE anything moves — chain installs, PTEs, and
    /// recorded bounds all untouched.
    #[test]
    fn demote_only_gate_is_unchanged() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (w_cptr, c_cptr) = window_chain(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let w_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let c_id = space.test_slot_cap(destination, 10).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        for (cptr, va) in [(w_cptr, USER_VA), (c_cptr, USER_VA2)] {
            space
                .sharedframe_map(
                    root_h,
                    cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    va,
                    0,
                    crate::syscall::FRAME_MAP_WRITE,
                )
                .expect("chain install");
        }
        space
            .sharedframe_protect(root_h, w_cptr, GPA_BASE, 0)
            .expect("demote to RO");
        // Widening over the child's recorded 0 refuses — the gate
        // consults the target's own installs, unchanged by the arm.
        assert!(matches!(
            space.sharedframe_protect(
                root_h,
                c_cptr,
                GPA_BASE,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        // Nothing moved: both installs still 0, PTEs still RO, the
        // bound unchanged.
        assert_eq!(install_flags(&space, w_id), vec![0]);
        assert_eq!(install_flags(&space, c_id), vec![0]);
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RO));
        assert_eq!(space.shared_narrowed_bound(w_id, GPA_BASE), Some(0));
    }

    /// (b) Honest bound on a dead ancestor: the walk consults live
    /// ancestors only — a freed parent's ledger dies with its window
    /// object, so the child's authority falls back to its own cap +
    /// ledger. Already-demoted records stay demoted; new installs are
    /// bound only by what still lives.
    #[test]
    fn dead_ancestor_carries_its_bound_with_it() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (w_cptr, c_cptr) = window_chain(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let w_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("child install");
        space
            .sharedframe_map(
                root_h,
                w_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("parent install");
        space
            .sharedframe_protect(root_h, w_cptr, GPA_BASE, 0)
            .expect("protect");
        let w_handle = space
            .test_handle_for(CapType::SharedFrame, w_id)
            .expect("parent handle");
        assert!(space.test_free_sharedframe(w_handle));
        // The dead parent's object is gone — its bound ledger with it.
        assert!(space.sharedframe_object(w_id).is_none());
        assert_eq!(space.shared_narrowed_bound(w_id, GPA_BASE), None);
        space
            .sharedframe_unmap(root_h, c_cptr)
            .expect("child unmap");
        // The child's authority is its own again: a writable install
        // through its still-live cap admits.
        space
            .sharedframe_map(
                root_h,
                c_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA2,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("child reinstall past the dead ancestor's bound");
        assert_eq!(pte_flags(VSPACE_ROOT, USER_VA2), Some(PTE_RW));
    }

    /// (b) The door's early refusal alphabet is preserved verbatim —
    /// cap/type/right gates, unknown bits, EXEC, unaligned gpa,
    /// out-of-window gpa — plus the page-empty refusal now consulting
    /// the WHOLE chain before it fires.
    #[test]
    fn refusal_alphabet_is_preserved() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (w_cptr, _c_cptr) = window_chain(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        assert!(matches!(
            space.sharedframe_protect(
                root_h,
                w_cptr,
                GPA_BASE,
                crate::syscall::FRAME_MAP_EXEC,
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, w_cptr, GPA_BASE, 1 << 5),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, w_cptr, GPA_BASE + 0x800, 0),
            Err(VmmError::InvalidGpa)
        ));
        // Out of this one-page window's span.
        assert!(matches!(
            space.sharedframe_protect(root_h, w_cptr, GPA_BASE + 0x1000, 0),
            Err(VmmError::InvalidArgument(_))
        ));
        // No installs anywhere in the chain at this page.
        assert!(matches!(
            space.sharedframe_protect(root_h, w_cptr, GPA_BASE, 0),
            Err(VmmError::InvalidMapping(_))
        ));
    }

    /// (c) Mechanism pins: the new machinery is present in space.rs and
    /// `cap.rights` is still never written by the door.
    #[test]
    fn mechanism_source_shapes() {
        let s = read_anchor(SPACE_RS);
        for needle in [
            "pub(crate) struct SharedNarrowBound",
            "parent: Option<ObjectHandle>",
            "shared_narrowed: [Option<SharedNarrowBound>; MAX_SHARED_NARROWED_BOUNDS]",
            "fn sharedframe_descendants(",
            "fn sharedframe_effective_bound(",
            "fn sharedframe_page_installs(",
            "fn narrow_bound_record(",
            "fn narrowed_bound_for(",
        ] {
            assert!(s.contains(needle), "space.rs missing `{needle}`");
        }
        let protect = flat(fn_body(&s, "fn sharedframe_protect("));
        for needle in [
            "sharedframe_descendants(",
            "core::iter::once((sf_id,true))",
            "narrow_bound_record(sf_cap.object_handle(),gpa_base,new_flags)",
            "m.map_flags&new_flags",
            "sharedframe_page_installs(",
            "shared-frameprotectisdemote-only--rightswideningrefused", /* Re-aim (w13-guest-oom): source sanitize — -> -- */
            "windowpagehasnoinstalledtranslations",
            "shared-framenarrowed-boundrecordcapacityreached",
            "aninstalledtranslationcouldnotbere-protected",
        ] {
            assert!(protect.contains(needle), "protect lost `{needle}`");
        }
        // Install-level narrowing only — the door never writes
        // `cap.rights` (same anti-overclaim the sibling lanes pin).
        for needle in [".rights=", "rights="] {
            assert!(
                !protect.contains(needle),
                "protect writes cap rights — widening path appeared"
            );
        }
        let map = flat(fn_body(&s, "fn sharedframe_map("));
        for needle in [
            "sharedframe_effective_bound(",
            "shared-frameinstallexceedsthewindow'snarrowedrightsbound",
        ] {
            assert!(map.contains(needle), "map lost `{needle}`");
        }
        // The nested-derive leg stamps the window->window parent edge
        // (generation-exact) — the handle the chain walk hangs on.
        let derive = flat(fn_body(&s, "fn sharedframe_derive("));
        assert!(
            derive.contains("id:src_cap.object_ref"),
            "derive lost the parent stamp"
        );
    }

    /// (c) The census cells this lane moved: R0_14's `cap/` cluster
    /// cell matches the live recount (the door machinery lives in
    /// space.rs).
    #[test]
    fn r0_14_cap_cluster_cell_tracks_space_rs() {
        let doc = read_anchor(R0_14_MD);
        let cap_row = doc
            .lines()
            .find(|line| line.starts_with("| `cap/`"))
            .expect("R0_14 cap/ cluster row");
        assert_eq!(
            loc_cell(cap_row),
            cluster_loc("kernel/src/cap"),
            "R0_14 `cap/` LoC cell != live recount"
        );
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, sorted
    /// MODS/ROWS admits, sidecar fields, lane doc — and the
    /// kernel-internal class pin: no §8 amendment, no manifest rebake,
    /// no §13 row for this lane (the wire surface did not move).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w5-sharedframe-rights-narrowing |")
                || successor_admits(last_row)
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w5_sharedframe_rights_narrowing;"
                || successor_admits(last_mod)
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: feat/w5-sharedframe-rights-narrowing",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["A-D1-8", "SharedFrame", "Out of scope", "host-model"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        // Kernel-internal: the lane adds no §13 row — asserting the
        // absence pins the class honestly.
        let freeze = read_anchor(FREEZE_MD);
        assert!(
            !flat(&freeze).contains("w5-sharedframe-rights-narrowing"),
            "kernel-internal lane claimed a §13 errata row"
        );
    }
}
