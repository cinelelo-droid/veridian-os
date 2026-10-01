//! W5 — `SYS_SHAREDFRAME_PROTECT` on leaf installs (the named A-D1-5
//! out-of-scope item: "the protect door is page-exact
//! (`SharedInstall.gpa` selects one window page's installs); a 1 GiB
//! leaf is installed wholesale and demoted wholesale"). The wire
//! shape is honored unchanged — `gpa` still names ONE window page —
//! but selection is by leaf coverage: an install is in scope when its
//! committed leaf covers the named page. A 4 KiB install covers
//! exactly one page (page-exact A-D1-4 semantics preserved); a
//! `SHAREDFRAME_MAP_HUGE` (512 pages) or `SHAREDFRAME_MAP_1G`
//! (262144 pages) install matches any interior page and demotes
//! WHOLESALE — the PTE is one leaf entry, so leaf granularity is the
//! only honest shape (splitting a served leaf into 4 KiB records is a
//! different feature). `SharedInstall.leaf_pages` records the span at
//! map time so coverage never depends on `map_flags` (rewritten by
//! protect) or a live frame lookup.
//!
//! No §8 amendment: no new arg, flag, error, or row — `gpa`'s
//! documented meaning ("the page inside the minted span, 4
//! KiB-aligned") already covers interior pages of a leaf. The
//! amendment ledger keeps the A-D1-4 row verbatim; no A-D1-7 was
//! filed (nothing on the wire moved).
//!
//! Software-model evidence only — no hardware claim. On host the
//! door body runs verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` gains leaf arms in `reprotect_page_expect` and
//! seeds `TRANSLATION_FLAGS` at leaf-map bases so the pins observe
//! the leaf's rights rewrite itself.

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
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const LANE_DOC: &str = "docs/tracku/W5_SHAREDFRAME_PROTECT_LEAF.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w5-sharedframe-protect-leaf.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const VSPACE_ROOT2: u64 = 0x0308_0000;
    const GIG: u64 = 0x4000_0000;

    /// Leaf installs at size-aligned user vaddrs. The 4 KiB
    /// comparison vaddr sits in its own PDE slot.
    const VA_4K: u64 = 0x0000_0100_0000;
    const VA_4K_B: u64 = 0x0000_0100_1000;
    const VA_HUGE_A: u64 = 0x0000_0200_0000;
    const VA_HUGE_B: u64 = 0x0000_0220_0000;
    const VA_1G_A: u64 = 0x4000_0000;
    const VA_1G_B: u64 = 0x8000_0000;

    /// W_4K: 512-page window at GPA_B (one 4 KiB frame at page 0).
    /// W_2M: 1024-page window at GPA_D over two adjacent 2 MiB frames
    /// (two leaf positions). W_1G: 524288-page window at 1 GiB-aligned
    /// GPA_A over two adjacent 1 GiB frames.
    const GPA_A: u64 = 0x4000_0000;
    const GPA_B: u64 = 0x80_0000;
    const GPA_D: u64 = 0x100_0000;
    // Root slots 0 (self) and 2 (destination CNode cap) are taken —
    // frame slots keep each size class's phys run contiguous.
    const F4K_SLOT: usize = 1;
    const F1G_SLOT_A: usize = 3;
    const F1G_SLOT_B: usize = 4;
    const F2M_SLOT_A: usize = 5;
    const F2M_SLOT_B: usize = 6;
    const F4K_SLOT_B: usize = 7;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;
    const F4K_PHYS_B: u64 = 0x1_0000_0000 + (F4K_SLOT_B as u64) * 0x1000;
    const F2M_PHYS_A: u64 = 0x2_0000_0000 + (F2M_SLOT_A as u64) * 0x20_0000;
    const F2M_PHYS_B: u64 = 0x2_0000_0000 + (F2M_SLOT_B as u64) * 0x20_0000;
    const F1G_PHYS_A: u64 = 0x4_0000_0000 + (F1G_SLOT_A as u64) * GIG;
    const F1G_PHYS_B: u64 = 0x4_0000_0000 + (F1G_SLOT_B as u64) * GIG;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const GIG_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_1G;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

    /// Model PTE flag words (`crate::mm::vmm::PageFlags` consts):
    /// PRESENT|USER|NO_EXECUTE(+WRITABLE).
    const PTE_PS: u64 = 1 << 7;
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

    /// W_4K's backing: two 4 KiB frames committed one page each at
    /// GPA_B and GPA_B+0x1000 through the `SYS_GMEM_MAP` door — the
    /// page-exact regression leg's two sibling installs.
    fn backed_gmem_4k(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> u64 {
        let f = space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB backing frame");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                F4K_SLOT as u64,
                GPA_B,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit page 0");
        space
            .test_create_frame(root, F4K_SLOT_B)
            .expect("second 4 KiB frame");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                F4K_SLOT_B as u64,
                GPA_B + 0x1000,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit page 1");
        f
    }

    /// W_2M's interval: two adjacent live 2 MiB frames committed as
    /// one contiguous 1024-page interval at GPA_D.
    fn backed_gmem_2m(space: &mut CapabilitySpace, root: u64, gmem_id: u64) -> (u64, u64) {
        let f1 = space
            .test_create_frame_2m(root, F2M_SLOT_A)
            .expect("2 MiB backing frame A");
        let f2 = space
            .test_create_frame_2m(root, F2M_SLOT_B)
            .expect("2 MiB backing frame B");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_D, PhysAddr::new(F2M_PHYS_A), 1024, PERMS_RW)
            .expect("1024-page commit");
        (f1, f2)
    }

    /// W_1G's interval: two adjacent live 1 GiB frames committed as
    /// one contiguous 524288-page interval at GPA_A.
    fn backed_gmem_1g(space: &mut CapabilitySpace, root: u64, gmem_id: u64) -> (u64, u64) {
        let f1 = space
            .test_create_frame_1g(root, F1G_SLOT_A)
            .expect("1 GiB backing frame A");
        let f2 = space
            .test_create_frame_1g(root, F1G_SLOT_B)
            .expect("1 GiB backing frame B");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_A, PhysAddr::new(F1G_PHYS_A), 524288, PERMS_RW)
            .expect("524288-page commit");
        (f1, f2)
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
        hay.find(needle).unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// (a) TRACK-U `| ` census on this branch: 484 rows (483 base + 1
    /// END row appended by this lane).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
       assert_eq!(rows, 576 /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w5-sharedframe-protect-leaf): +1 corr END row */ /* Re-aim (rev-w5-sharedframe-protect-leaf): +1 END row */ /* Re-aim (w5-sharedframe-protect-leaf): +1 END row */, "TRACK-U `| ` census drifted"); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w5-sharedframe-protect-leaf |") || successor_admits(last_row)
        );
    }

    /// (b) A writable 2 MiB leaf demotes wholesale on an interior
    /// page-name: the leaf's PTE flag word loses WRITABLE at the leaf
    /// base, the phys stays the frame's base, interior translations
    /// still resolve leaf_base+offset, and BOTH paired records carry
    /// the demoted rights word. The sibling leaf (a different
    /// window-page position) is untouched — coverage selection never
    /// spills past the leaf the named page sits in.
    #[test]
    fn protect_demotes_huge_leaf_wholesale() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, frame_b) = backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive W_2M");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // Two writable huge-leaf installs — one per window leaf
        // position (gpa 2 MiB-aligned, vaddr 2 MiB-aligned).
        let hpa_a = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("huge install A");
        assert_eq!(hpa_a, F2M_PHYS_A);
        let hpa_b = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_B,
                512,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("huge install B");
        assert_eq!(hpa_b, F2M_PHYS_B);
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RW | PTE_PS));
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_B), Some(PTE_RW | PTE_PS));
        // The leaf's records carry the span at map — selection never
        // has to ask the frame or the (later-rewritten) flags word.
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        let install = sf
            .installed()
            .iter()
            .flatten()
            .find(|m| m.user_vaddr == VA_HUGE_A)
            .expect("leaf-A install");
        assert_eq!(install.gpa, GPA_D);
        assert_eq!(install.leaf_pages, 512);

        // The named page is INTERIOR to leaf A — page-exact semantics
        // would refuse; leaf coverage selects and demotes wholesale.
        let protected = space
            .sharedframe_protect(root_h, sf_cptr, GPA_D + 0x3000, 0)
            .expect("protect interior page of leaf A");
        assert_eq!(protected, 1);
        // Leaf A's flag word is demoted at the leaf base; phys and
        // interior translation are untouched.
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RO | PTE_PS));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A + 0x3000)),
            Some(PhysAddr::new(F2M_PHYS_A + 0x3000))
        );
        // Leaf B is a different leaf — untouched.
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_B), Some(PTE_RW | PTE_PS));
        // Flag rows exist only at leaf bases — no interior rows.
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A + 0x1000), None);
        // Both paired records carry the demoted word; the frame-side
        // mapping rewrites in lockstep.
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        let install = sf
            .installed()
            .iter()
            .flatten()
            .find(|m| m.user_vaddr == VA_HUGE_A)
            .expect("leaf-A install");
        assert_eq!(install.map_flags, 0);
        assert_eq!(install.leaf_pages, 512, "protect must not touch the span");
        let frame = space.frame_object(frame_a).expect("frame A");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .any(|m| m.user_vaddr == VA_HUGE_A && m.map_flags == 0));
        let frame_b = space.frame_object(frame_b).expect("frame B");
        assert!(frame_b
            .mappings()
            .iter()
            .flatten()
            .all(|m| m.map_flags == crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG));

        // The leaf-base gpa selects the same leaf — an interior name
        // and the base name are the same install.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 512 * 4096, 0)
                .unwrap(),
            1
        );
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_B), Some(PTE_RO | PTE_PS));
    }

    /// (b) Same wholesale demote at 1 GiB: a deep-interior page name
    /// (hundreds of pages into the leaf) selects the PDPT-PS install,
    /// and the SAME leaf installed under a second vspace demotes in
    /// the same pass — every install covering the named page is
    /// in scope.
    #[test]
    fn protect_demotes_gigantic_leaf_wholesale() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (_frame_a, _frame_b) = backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive W_1G");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT2), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        let pt2 = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT2));

        // The same 1 GiB leaf installed into two vspaces — two
        // installs covering the same window leaf.
        let hpa = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | GIG_FLAG,
            )
            .expect("gigantic install vs1");
        assert_eq!(hpa, F1G_PHYS_A);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT2),
                VA_1G_B,
                0,
                crate::syscall::FRAME_MAP_WRITE | GIG_FLAG,
            )
            .expect("gigantic install vs2");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_1G_A), Some(PTE_RW | PTE_PS));
        assert_eq!(pte_flags(VSPACE_ROOT2, VA_1G_B), Some(PTE_RW | PTE_PS));

        // Name a page 300 KiB into the leaf — every install covering
        // it demotes wholesale.
        let protected = space
            .sharedframe_protect(root_h, sf_cptr, GPA_A + 0x4_8000, 0)
            .expect("protect deep-interior page of leaf");
        assert_eq!(protected, 2);
        assert_eq!(pte_flags(VSPACE_ROOT, VA_1G_A), Some(PTE_RO | PTE_PS));
        assert_eq!(pte_flags(VSPACE_ROOT2, VA_1G_B), Some(PTE_RO | PTE_PS));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G_A + GIG - 4096)),
            Some(PhysAddr::new(F1G_PHYS_A + GIG - 4096))
        );
        assert_eq!(
            pt2.translate(crate::mm::address::VirtAddr::new(VA_1G_B)),
            Some(PhysAddr::new(F1G_PHYS_A))
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(space.test_sharedframe_install_count(sf_id), 2);
        assert!(sf
            .installed()
            .iter()
            .flatten()
            .all(|m| m.map_flags == 0 && m.leaf_pages == 262144 && m.gpa == GPA_A));

        // A no-op re-demote is idempotent (0 ⊆ 0); a widen refuses —
        // demote-only is honest on a leaf too.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_A + 0x1000, 0)
                .unwrap(),
            2
        );
        assert!(matches!(
            space.sharedframe_protect(
                root_h,
                sf_cptr,
                GPA_A,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        assert_eq!(pte_flags(VSPACE_ROOT, VA_1G_A), Some(PTE_RO | PTE_PS));
    }

    /// (b) Page-exact semantics preserved on the 4 KiB leg: a
    /// two-install window demotes only the named page's install; the
    /// sibling page keeps its rights word and its record.
    #[test]
    fn page_exact_install_still_selects_exactly() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_4k(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_B, 2)
            .expect("derive W_4K");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_4K,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("4 KiB install page 0");
        // A second 4 KiB install one page along — the sibling whose
        // record the named-page selection must NOT touch.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_4K_B,
                1,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("4 KiB install page 1");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_4K), Some(PTE_RW));
        assert_eq!(pte_flags(VSPACE_ROOT, VA_4K_B), Some(PTE_RW));

        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_B, 0)
                .unwrap(),
            1
        );
        assert_eq!(pte_flags(VSPACE_ROOT, VA_4K), Some(PTE_RO));
        assert_eq!(pte_flags(VSPACE_ROOT, VA_4K_B), Some(PTE_RW));
    }

    /// (b) Selection follows leaf coverage, not the (rewritten)
    /// map_flags word: after a WRITE-only no-op demote the leaf
    /// install's map_flags carries no leaf bit, yet an interior page
    /// still selects it — `leaf_pages` is the span, honest and
    /// independent of the rights word.
    #[test]
    fn leaf_coverage_survives_flags_rewrite() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (_frame_a, _frame_b) = backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive W_2M");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("huge install");

        // WRITE ⊆ (WRITE|HUGE): a no-op rights demote that drops the
        // leaf bit out of map_flags.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D, crate::syscall::FRAME_MAP_WRITE)
                .unwrap(),
            1
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        let install = sf
            .installed()
            .iter()
            .flatten()
            .next()
            .expect("install");
        assert_eq!(install.map_flags, crate::syscall::FRAME_MAP_WRITE);
        assert_eq!(install.leaf_pages, 512);
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RW | PTE_PS));

        // Coverage still comes from leaf_pages — the interior name
        // still selects and demotes, even though map_flags no longer
        // advertises the leaf.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 0x2000, 0)
                .unwrap(),
            1
        );
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RO | PTE_PS));
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        let install = sf
            .installed()
            .iter()
            .flatten()
            .next()
            .expect("install");
        assert_eq!(install.map_flags, 0);
    }

    /// (c) Refusal shapes preserved on the leaf-coverage door: the
    /// alignment gate (4 KiB) precedes coverage, an out-of-window or
    /// uncovered gpa still refuses, EXEC/unknown bits still refuse at
    /// the arg gate, widening on a leaf install refuses, and the door
    /// stays WRITE-holder-only.
    #[test]
    fn refusal_shapes_preserved() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (_fa, _fb) = backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive W_2M");
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        let sf_id = sf_cap.object_ref;
        let sf_cptr = dest_cptr(9);

        // No installs yet — a covered-looking gpa still names nothing.
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        // Argument gates (before any install consult).
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D | 0x800, 0),
            Err(VmmError::InvalidGpa)
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D - 0x1000, 0),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D + 1024 * 4096, 0),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D, 1 << 5),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(
                root_h,
                sf_cptr,
                GPA_D,
                crate::syscall::FRAME_MAP_EXEC,
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        // A non-SharedFrame cap (backing frame A at root slot 5).
        assert!(matches!(
            space.sharedframe_protect(root_h, F2M_SLOT_A as u64, GPA_D, 0),
            Err(VmmError::CapSpace(_))
        ));

        // Install leaf A only — the leaf-B window pages stay
        // uncovered and refuse (an interior name only selects the
        // covering leaf, never the next one).
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("huge install");
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D + 513 * 4096, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        // Leaf A demoted; widening it back refuses and leaves the PTE
        // and records untouched.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 0x1000, 0)
                .unwrap(),
            1
        );
        assert!(matches!(
            space.sharedframe_protect(
                root_h,
                sf_cptr,
                GPA_D,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RO | PTE_PS));
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);

        // WRITE-holder-only: same cap without WRITE refuses.
        let mut ro_cap = sf_cap;
        ro_cap.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 10, ro_cap)
            .expect("read-only sf cap");
        assert!(matches!(
            space.sharedframe_protect(root_h, dest_cptr(10), GPA_D, 0),
            Err(VmmError::CapSpace(_))
        ));
    }

    /// (c) Record consistency post-protect: the wedged-shootdown leg
    /// marks the leaf's frame record pending on a live leaf and keeps
    /// the pair (retry ACKs and clears); a destroyed-owner leaf pair
    /// is stale bookkeeping and drops; and the owner sweep afterwards
    /// still walks leaf installs wholesale — leaf and records die
    /// together, flag rows included.
    #[test]
    fn record_consistency_post_protect() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, _frame_b) = backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive W_2M");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("huge install");

        // Wedged Protect shootdown on a LEAF: the leaf already
        // re-flags, the door refuses, and the frame record marks
        // pending — "invalidation owed on a live leaf".
        vmm::SHOOTDOWN_WEDGED.store(true, core::sync::atomic::Ordering::Relaxed);
        assert!(space
            .sharedframe_protect(root_h, sf_cptr, GPA_D + 0x2000, 0)
            .is_err());
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RO | PTE_PS));
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .any(|m| m.user_vaddr == VA_HUGE_A && m.shootdown_pending));
        vmm::SHOOTDOWN_WEDGED.store(false, core::sync::atomic::Ordering::Relaxed);
        // The retry ACKs: the leaf still translates, so the mark
        // clears and the pair survives at the committed demoted word.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 0x1000, 0)
                .unwrap(),
            0
        );
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .any(|m| m.user_vaddr == VA_HUGE_A && !m.shootdown_pending));

        // The owner sweep afterwards still removes the whole leaf as
        // one record — leaf, both paired records, and the flag row at
        // the leaf base die together.
        let removed = space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("owner sweep");
        assert_eq!(removed, 1);
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A + 0x8000)),
            None
        );
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), None);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame.mappings().iter().flatten().next().is_none());

        // A stale-owner leaf pair drops clean: install under a second
        // vspace, destroy it, protect the covering gpa — the records
        // are bookkeeping and the live count is honest.
        // Re-aim (merge-w5-rights-narrowing): the demoted word is the
        // window's narrow bound past teardown — a wider re-install
        // refuses, re-install at the bound's own word admits.
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .is_err());
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG,
            )
            .expect("huge install again");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT2), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT2),
                VA_HUGE_B,
                0,
                HUGE_FLAG,
            )
            .expect("huge install vs2");
        vmm::destroy_vspace(
            PhysAddr::new(VSPACE_ROOT2),
            vmm::vspace_generation_of(PhysAddr::new(VSPACE_ROOT2)),
            &space,
        )
        .expect("destroy_vspace");
        // Interior name selects both records covering the page; the
        // dead pair drops and the live leaf demotes — count is 1.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 0x4000, 0)
                .unwrap(),
            1
        );
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RO | PTE_PS));
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .all(|m| m.vspace_root != PhysAddr::new(VSPACE_ROOT2)));
    }

    /// (d) Source-shape pins: the leaf-coverage selection and the
    /// `leaf_pages` span field in cap/space.rs, the model's leaf arms
    /// and flag-row lifecycle in lib.rs, and the UNCHANGED wire
    /// surface (row-78 twins, dispatch arm, libveridian wrapper — no
    /// A-D1-7, no §13 row, manifest untouched).
    #[test]
    fn mechanism_source_shapes() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        for needle in [
            "pub(crate)fnsharedframe_protect(",
            "publeaf_pages:u32,",
            "leaf_pages:leaf_pagesasu32,",
            "gpa_base-m.gpa<m.leaf_pagesasu64*4096",
            "fnupdate_shared_install_flags(",
            "reprotect_page_expect(",
            "rightswideningrefused",
            "windowpagehasnoinstalledtranslations",
        ] {
            assert!(
                flat_space.contains(needle),
                "cap/space.rs lost `{needle}`"
            );
        }
        // The model mirrors leaf-granular reprotect and seeds the leaf
        // PTE word at the leaf base.
        let flat_lib = flat(&read_anchor(LIB));
        for needle in [
            "pubfnmap_huge_page(",
            "pubfnmap_gigantic_page(",
            "pubfnreprotect_page_expect(",
            "TRANSLATION_FLAGS.lock().insert((root,base),flags.bits()|PageFlags::HUGE_PAGE.bits())",
        ] {
            assert!(flat_lib.contains(needle), "host model lost `{needle}`");
        }
        // Zero wire drift: the row-78 const twins, dispatch arm, and
        // wrapper are byte-identical — no new arg, flag, or error.
        let abi = read_anchor(ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;",
            "SYS_DEVICE_RESERVED_78` name stays",
        ] {
            assert!(abi.contains(needle), "kernel abi.rs lost `{needle}`");
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;",
            "SYS_SHAREDFRAME_PROTECT` | sf_cptr | gpa_base | rights",
        ] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        let mo = read_anchor(MOD_RS);
        let flat_mod = flat(&mo);
        let protect_at = pos(&flat_mod, "abi::SYS_SHAREDFRAME_PROTECT=>{");
        assert!(protect_at > 0);
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert!(
            lv.contains("pub fn sharedframe_protect("),
            "libveridian lost the protect wrapper"
        );
        // No A-D1-7 amendment was filed and §13 names no W5 row —
        // nothing on the wire moved.
        let m = read_anchor(MANIFEST);
        assert!(
            !m.contains("w5-sharedframe-protect-leaf") /* Re-aim (merge-w5-sharedframe-protect-leaf): A-D1-7 predates this lane (uc-iomem merge) */,
            "manifest drifted for a no-amendment lane"
        );
        let f = flat(&read_anchor(FREEZE_MD));
        assert!(
            !f.contains("w5-sharedframe-protect-leaf"),
            "freeze doc gained a W5 row — wire did not move"
        );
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
        assert!(
            last_row.starts_with("| w5-sharedframe-protect-leaf |")
                || successor_admits(last_row)
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w5_sharedframe_protect_leaf;" || successor_admits(last_mod)
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: feat/w5-sharedframe-protect-leaf",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "A-D1-4",
            "A-D1-5",
            "SharedFrame",
            "Out of scope",
            "host-model",
            "leaf",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
