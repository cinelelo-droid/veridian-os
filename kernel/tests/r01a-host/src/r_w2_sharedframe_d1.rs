//! A-D1-1 — the first SharedFrame D-1 amendment slice (R0.8 §7.3's
//! GPA-scoped delegated window; DQ-42-4's "first 1.x amendment
//! candidate" per `docs/ring0/R0_14_DIRECTION_1.X.md`).
//! `CapType::SharedFrame = 12` is activated: a registry-backed
//! `SharedFrameObject` minted as a CDT child of a GRANT-held
//! `GuestMemory` cap (`SYS_SHAREDFRAME_DERIVE=81`), one page at a time
//! installed into a user VSpace (`SYS_SHAREDFRAME_MAP=82`, backed by a
//! live 4 KiB `FrameObject`'s phys_base resolved through the gmem's
//! CURRENT non-UC interval table), and batch-uninstalled
//! (`SYS_SHAREDFRAME_UNMAP=83` — owner WRITE sweeps all, non-owner
//! REVOKE sweeps its own installs). Cap-only transfer per ADR-0002.
//!
//! Software-model evidence only — no hardware claim. On host the door
//! bodies run verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` records translations without PTE flag bits.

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
    const CAP_RS: &str = "kernel/src/cap/capability.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W2_SHAREDFRAME_D1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w2-sharedframe-d1.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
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

    /// A backed gmem: one 4 KiB frame in `root` slot `FRAME_SLOT`,
    /// committed at `GPA_BASE` — the SharedFrame window's coverage.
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

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// (a) TRACK-U `| ` census on this branch: 468 rows (451 base + 1
    /// END row appended by this lane).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
       assert_eq!(rows, 576 /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): merged ledger */, "TRACK-U `| ` census drifted"); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w2-sharedframe-d1 |") || successor_admits(last_row)
        );
    }

    /// (b) Derive mints the object + installed cap through the
    /// production funnel; refusal shapes hold.
    #[test]
    fn derive_mints_window_cap_and_refuses_bad_args() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);

        // The gmem cap minted by vm_derive_gmem carries GRANT.
        let gmem_cap = space.test_slot_cap(destination, 8).unwrap();
        assert_eq!(gmem_cap.cap_type, CapType::GuestMemory);
        assert!(gmem_cap.has_right(CapRights::GRANT));

        // Derive the window into destination slot 9 — dest cnode named
        // by cptr 2 (root's slot-2 destination CNode).
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .expect("sharedframe derive");
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        assert_eq!(sf_cap.cap_type, CapType::SharedFrame);
        let sf_id = sf_cap.object_ref;
        // The object records the binding: gmem + window + owner root.
        let sf = space.sharedframe_object(sf_id).expect("sharedframe object");
        assert_eq!(sf.gpa_base(), GPA_BASE);
        assert_eq!(sf.len_pages(), 1);
        assert_eq!(sf.owner_cspace_root(), crate::cnode_h(&*space, root));
        // Child-rights mask: a SharedFrame never carries EXECUTE.
        assert!(!sf_cap.has_right(CapRights::EXECUTE));
        // gmem id recorded for the gen-exact re-check at map time.
        let _ = gmem_id;

        // Refusals — argument shape.
        assert!(matches!(
            space.sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_BASE | 1, 1),
            Err(VmmError::InvalidGpa)
        ));
        assert!(matches!(
            space.sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_BASE, 0),
            Err(VmmError::InvalidArgument(_))
        ));
        // Window outside committed coverage refuses.
        assert!(matches!(
            space.sharedframe_derive(root_h, gmem_cptr, 2, 10, 0x4000, 2),
            Err(VmmError::InvalidMapping(_))
        ));
        // Occupied destination slot refuses.
        assert!(space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .is_err());
        // A non-gmem source cap refuses (frame cap at root slot 1).
        assert!(space
            .sharedframe_derive(root_h, FRAME_SLOT as u64, 2, 10, GPA_BASE, 1)
            .is_err());
    }

    /// (b) Map installs the PTE + BOTH bookkeeping records inside one
    /// hold; unmap sweeps with the owner/REVOKE discipline.
    #[test]
    fn map_commits_pte_and_dual_records_unmap_sweeps() {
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

        // EXECUTE installs refuse outright — the right is absent.
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_EXEC,
            )
            .is_err());
        // page_index outside the window refuses.
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                1,
                0,
            )
            .is_err());
        // Unregistered vspace refuses.
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(0x0BAD_0000),
                USER_VA,
                0,
                0,
            )
            .is_err());

        // Commit: HPA out-value is the backing frame's phys_base.
        let hpa = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                0,
            )
            .expect("sharedframe map");
        assert_eq!(hpa, FRAME_PHYS);
        // The PTE is real in the model page table.
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            Some(PhysAddr::new(FRAME_PHYS))
        );
        // Dual records: FrameMapping on the frame + SharedInstall on the
        // window.
        let frame = space.frame_object(frame_id).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .any(|m| m.vspace_root == PhysAddr::new(VSPACE_ROOT)
                && m.user_vaddr == USER_VA));
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        // Double-map at the same VA refuses (already mapped).
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                0,
            )
            .is_err());

        // Owner WRITE sweep: both records drop, PTE gone.
        let removed = space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("owner unmap");
        assert_eq!(removed, 1);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            None
        );
        let frame = space.frame_object(frame_id).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .all(|m| m.user_vaddr != USER_VA));
        // Idempotent: a second sweep removes nothing.
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 0);
    }

    /// (b) Non-owner sweep: a foreign root with REVOKE removes only the
    /// installs its own root recorded — never the owner's.
    #[test]
    fn foreign_revoke_sweep_is_scoped_to_own_installs() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_g, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let _frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_BASE, 1)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        let sf_cptr = dest_cptr(9);

        // A second root — the foreign mapper.
        let root2 = space.test_create_cnode(6).expect("root2");
        space
            .test_insert_cap(
                root2,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root2),
            )
            .expect("root2 self");
        // Deliver the sf cap into root2 slot 1 verbatim (the IPC
        // deposit shape — same object, same cdt lineage).
        space
            .test_insert_cap(root2, 1, sf_cap.clone())
            .expect("sf cap into root2");
        let root2_h = crate::cnode_h(&*space, root2);

        // Each root installs the window's page into its own vspace.
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let vspace2 = 0x0400_0000u64;
        vmm::register_vspace(PhysAddr::new(vspace2), root2_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("owner map");
        space
            .sharedframe_map(root2_h, 1, PhysAddr::new(vspace2), USER_VA, 0, 0)
            .expect("foreign map");
        assert_eq!(space.test_sharedframe_install_count(sf_id), 2);

        // A foreign caller whose sf cap lacks REVOKE refuses: the
        // non-owner sweep leg requires REVOKE on the cap. Same object,
        // same cdt lineage — only the rights differ.
        let mut ro_cap = sf_cap;
        ro_cap.rights = CapRights::READ;
        space
            .test_insert_cap(root2, 2, ro_cap)
            .expect("read-only sf cap");
        assert!(space.sharedframe_unmap(root2_h, 2).is_err());
        // Nothing was swept by the refused call.
        assert_eq!(space.test_sharedframe_install_count(sf_id), 2);

        // Foreign REVOKE sweep removes only root2's install.
        let removed = space
            .sharedframe_unmap(root2_h, 1)
            .expect("foreign revoke unmap");
        assert_eq!(removed, 1);
        // The owner's install survives; the foreign PTE is gone.
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        let pt2 = vmm::PageTableManager::new_for_process(PhysAddr::new(vspace2));
        assert_eq!(
            pt2.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            None
        );
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(USER_VA)),
            Some(PhysAddr::new(FRAME_PHYS))
        );
    }

    /// (c) Source-shape pins: the doors exist with the frozen-register
    /// layout, the EXECUTE funnel names SharedFrame, the IPC lift is
    /// the REVOKE-foreign rule, and the amendment surface is wired.
    #[test]
    fn mechanism_source_shapes() {
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "pubstructSharedFrameObject{",
            "pub(crate)fnsharedframe_derive(",
            "pub(crate)fnsharedframe_map(",
            "pub(crate)fnsharedframe_unmap(",
            "fnfree_sharedframe(",
            "fnsweep_shared_installs(",
            "pub(crate)structSharedInstall{",
            "EXECUTEisneverlegalonVm-family,DmaDomain,orSharedFramecapabilities",
            "CapType::SharedFrame=>self.free_sharedframe(handle,report)",
            "fntest_alloc_sharedframe(",
            // IPC: foreign-root SharedFrame caps deliver only on a
            // REVOKE-bearing cap (the refuse-all arm is gone).
            "cap.cap_type==CapType::SharedFrame",
            "\"SharedFrameIPCtransferacrossCSpacesrequiresREVOKE\"",
        ] {
            assert!(
                flat_space.contains(needle),
                "cap/space.rs lost `{needle}`"
            );
        }
        let cap = read_anchor(CAP_RS);
        let flat_cap = flat(&cap);
        for needle in [
            "SharedFrame=12,",
            "SHARED_FRAME_FAMILY",
            "pubconstfnis_shared_frame(",
            "TableId::SharedFrame",
        ] {
            assert!(flat_cap.contains(needle), "capability.rs lost `{needle}`");
        }
        let abi = read_anchor(ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_DERIVE: u64 = 81;",
            "pub const SYS_SHAREDFRAME_MAP: u64 = 82;",
            "pub const SYS_SHAREDFRAME_UNMAP: u64 = 83;",
        ] {
            assert!(abi.contains(needle), "kernel abi.rs lost `{needle}`");
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_DERIVE: u64 = 81;",
            "pub const SYS_SHAREDFRAME_MAP: u64 = 82;",
            "pub const SYS_SHAREDFRAME_UNMAP: u64 = 83;",
            "A-D1-1",
        ] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        // The dispatch arms exist between SYS_TCB_EXIT_STATUS and `_`.
        let mo = read_anchor(MOD_RS);
        let flat_mod = flat(&mo);
        let derive_at = pos(&flat_mod, "abi::SYS_SHAREDFRAME_DERIVE=>{");
        let map_at = pos(&flat_mod, "abi::SYS_SHAREDFRAME_MAP=>{");
        let unmap_at = pos(&flat_mod, "abi::SYS_SHAREDFRAME_UNMAP=>{");
        assert!(derive_at < map_at && map_at < unmap_at);
        // libveridian exposes all three doors.
        let lv = read_anchor(LIBVERIDIAN_RS);
        for needle in [
            "pub fn sharedframe_derive(",
            "pub fn sharedframe_map(",
            "pub fn sharedframe_unmap(",
        ] {
            assert!(lv.contains(needle), "libveridian lost `{needle}`");
        }
    }

    /// (c) A-D1-1 amendment record + manifest drift coverage + the
    /// freeze doc's §13 row.
    #[test]
    fn amendment_record_and_manifest() {
        let a = read_anchor(AMENDMENT);
        for needle in [
            "A-D1-1",
            "RECORDED",
            "## Surface touched",
            "## Referenced rows",
            "SYS_SHAREDFRAME_DERIVE",
            "SYS_SHAREDFRAME_MAP",
            "SYS_SHAREDFRAME_UNMAP",
            "## Out of scope",
            "ADR-0002",
            "additive",
        ] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let freeze = read_anchor(FREEZE_MD);
        let f = flat(&freeze);
        for needle in [
            "w2-sharedframe-d1(A-D1-1SharedFramedelegatedwindow",
            "feat/w2-sharedframe-d1",
            "84dispatch",
        ] {
            assert!(f.contains(needle), "freeze doc missing `{needle}`");
        }
        // The manifest carries the new rows + the decision file hash.
        let m = read_anchor(MANIFEST);
        for needle in [
            "SYS_SHAREDFRAME_DERIVE: u64 = 81",
            "SYS_SHAREDFRAME_MAP: u64 = 82",
            "SYS_SHAREDFRAME_UNMAP: u64 = 83",
            "A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md",
            "arms = 81" /* Re-aim (merge-w2-sharedframe-d1+sregs): sregs 78 + 3 sharedframe arms */,
            "members = 84",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        // R0_E1 admits the activated cap type.
        let e1 = read_anchor(R0_E1_MD);
        assert!(e1.contains("A-D1-1"), "R0_E1 missing A-D1-1");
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
            last_row.starts_with("| w2-sharedframe-d1 |") || successor_admits(last_row)
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w2_sharedframe_d1;" || successor_admits(last_mod)
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w2-sharedframe-d1", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["A-D1-1", "SharedFrame", "Out of scope", "host-model"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
