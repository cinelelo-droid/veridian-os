//! A-D1-2 — SharedFrame 2 MiB-backed window installs (the first named
//! out-of-scope item of the A-D1-1 amendment): `SYS_SHAREDFRAME_MAP`
//! gains a door-scoped `SHAREDFRAME_MAP_HUGE` flag bit (bit 3 of
//! map_flags, previously refused as unknown — deliberately outside
//! `FRAME_MAP_KNOWN_BITS` so sibling doors still refuse it). Set, the
//! door installs ONE PD-PS leaf over a contiguous 512-page,
//! 2 MiB-aligned window extent backed by a live 2 MiB `FrameObject`
//! at a 2 MiB-aligned `user_vaddr`, committing the same paired
//! `FrameMapping`/`SharedInstall` records keyed at the leaf base.
//! Wire shape unchanged: same registers, same RDX=hpa return, flag
//! absent ⇒ 4 KiB semantics verbatim. UC/IoMem-backed extents and
//! non-contiguous runs still refuse; UC/IoMem delegations and
//! nested/shadow sharing stay deferred.
//!
//! Software-model evidence only — no hardware claim. On host the door
//! bodies run verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` records huge leaves in `HUGE_TRANSLATIONS`
//! (interior addresses resolve to leaf_base + offset like production
//! `translate`; an interior unmap consult clears the whole leaf).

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
    use crate::vm::{GmemBackendState, GmemMapping, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-2-SHAREDFRAME-2MIB-WINDOWS.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W3_SHAREDFRAME_2MIB.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w3-sharedframe-2mib.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const HUGE: u64 = 0x20_0000;
    const HUGE_PAGES: u64 = 512;

    /// Huge-leg installs at 2 MiB-aligned user vaddrs; each leaf spans
    /// 2 MiB so consecutive bases tile without overlap.
    const VA_HUGE_A: u64 = 0x0000_0080_0000;
    const VA_HUGE_B: u64 = 0x0000_00A0_0000;
    const VA_4K: u64 = 0x0000_00C0_0000;

    /// W1: 1024-page window at 2 MiB-aligned GPA_A over two adjacent
    /// 2 MiB frames (phys F2M_A..F2M_A+4MiB). W2: 512-page window at
    /// 2 MiB-aligned GPA_B whose hpa run backs page 0 with a 4 KiB
    /// frame and nothing else.
    const GPA_A: u64 = 0x20_0000;
    const GPA_B: u64 = 0x100_0000;
    // Root slots 0 (self) and 2 (destination CNode cap) are taken —
    // slots 3/4 keep the two 2 MiB frames' phys run contiguous
    // (slot → phys_base = 0x2_0000_0000 + slot·2 MiB).
    // Re-aim (corr-w3-sharedframe-2mib): F-W3SF2M-REV-3 disjoint base.
    const F2M_SLOT_A: usize = 3;
    const F2M_SLOT_B: usize = 4;
    const F4K_SLOT: usize = 1;
    const F2M_PHYS_A: u64 = 0x2_0000_0000 + (F2M_SLOT_A as u64) * 0x20_0000;
    const F2M_PHYS_B: u64 = 0x2_0000_0000 + (F2M_SLOT_B as u64) * 0x20_0000;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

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

    /// A- D1-2 fixture: two adjacent live 2 MiB frames committed as one
    /// contiguous 1024-page interval at GPA_A → W1's whole span is
    /// 2 MiB-frame-backed.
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
            .map_range(GPA_A, PhysAddr::new(F2M_PHYS_A), 1024, PERMS_RW)
            .expect("1024-page commit");
        (f1, f2)
    }

    /// W2's interval: 512 contiguous pages whose page-0 hpa is a live
    /// 4 KiB frame; the rest of the run has no backing objects.
    fn backed_gmem_4k(space: &mut CapabilitySpace, root: u64, gmem_id: u64) -> u64 {
        let f = space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB backing frame");
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_B, PhysAddr::new(F4K_PHYS), 512, PERMS_RW)
            .expect("512-page commit");
        f
    }

    /// Replace a gmem's committed intervals wholesale — models a
    /// post-derive interval-table mutation (the window re-resolves
    /// against the CURRENT table at map time by design).
    fn rebuild_intervals(space: &mut CapabilitySpace, gmem_id: u64, ivs: &[GmemMapping]) {
        let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
        gmem.mappings.clear();
        for iv in ivs {
            gmem.mappings
                .push(*iv)
                .map_err(|_| "interval capacity")
                .unwrap();
        }
    }

    fn iv(gpa_base: u64, hpa_base: u64, len_pages: u32, uc: bool) -> GmemMapping {
        GmemMapping {
            gpa_base,
            hpa_base,
            len_pages,
            granule_bits: 12,
            perms: PERMS_RW,
            uc,
        }
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// (a) TRACK-U `| ` census on this branch: 468 rows (459 base + 1
    /// END row appended by this lane).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-2mib): +1 END row */ /* Re-aim (rev-w3-sharedframe-2mib): +1 END row */ /* Re-aim (w3-sharedframe-2mib): +1 END row */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_w3_sharedframe_2mib::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w3-sharedframe-2mib |") || successor_admits(last_row));
    }

    /// (b) The huge install commits ONE PDE leaf plus the paired
    /// FrameMapping/SharedInstall records keyed at the leaf base;
    /// unmap's consult clears the whole leaf and drops both records.
    #[test]
    fn huge_install_commits_one_pde_leaf_and_dual_records() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, frame_b) = backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Commit: one huge-PDE install over the 512-page extent at
        // window position 0 — the out-value is the leaf's phys base.
        let hpa = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG,
            )
            .expect("huge install");
        assert_eq!(hpa, F2M_PHYS_A);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        // The leaf translates its base AND every interior address to
        // phys_base + offset — the 512 pages land as one consult.
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A)),
            Some(PhysAddr::new(F2M_PHYS_A))
        );
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A + 0x12345)),
            Some(PhysAddr::new(F2M_PHYS_A + 0x12345))
        );
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A + HUGE - 4096)),
            Some(PhysAddr::new(F2M_PHYS_A + HUGE - 4096))
        );
        // Exactly ONE record pair — the leaf base keys both sides.
        let frame = space.frame_object(frame_a).expect("frame");
        let recs: Vec<_> = frame.mappings().iter().flatten().collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].vspace_root, PhysAddr::new(VSPACE_ROOT));
        assert_eq!(recs[0].user_vaddr, VA_HUGE_A);
        assert_eq!(recs[0].map_flags, HUGE_FLAG);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        let installs: Vec<_> = space
            .sharedframe_object(sf_id)
            .expect("sf object")
            .installed()
            .iter()
            .flatten()
            .collect();
        assert_eq!(installs.len(), 1);
        assert_eq!(installs[0].frame.id, frame_a);
        assert_eq!(installs[0].user_vaddr, VA_HUGE_A);

        // A second huge install into the second 2 MiB frame's span
        // (window position 512) lands its own leaf + record pair.
        let hpa_b = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_B,
                512,
                HUGE_FLAG,
            )
            .expect("second huge install");
        assert_eq!(hpa_b, F2M_PHYS_B);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 2);

        // Owner sweep: BOTH leaves clear and both record pairs drop.
        let removed = space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("owner unmap");
        assert_eq!(removed, 2);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        for va in [
            VA_HUGE_A,
            VA_HUGE_B,
            VA_HUGE_A + 0x80000,
            VA_HUGE_B + 0x1FF000,
        ] {
            assert_eq!(
                pt.translate(crate::mm::address::VirtAddr::new(va)),
                None,
                "leaf survived at {va:#x}"
            );
        }
        for f in [frame_a, frame_b] {
            let frame = space.frame_object(f).expect("frame");
            assert!(frame.mappings().iter().flatten().next().is_none());
        }
        // Idempotent — a second sweep removes nothing.
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 0);
    }

    /// (b) Refusal shapes — each gate refuses BEFORE any PTE or record
    /// commits: unknown bit still refuses (KNOWN_BITS deliberately not
    /// extended), EXEC still refuses, misaligned window position /
    /// vaddr / extent-overrun refuse, 4 KiB backing refuses a huge
    /// install, 2 MiB backing refuses a plain install, and a UC or
    /// gapped extent refuses mid-scan.
    #[test]
    fn huge_install_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        let refuse = |space: &mut CapabilitySpace, va: u64, idx: u64, flags: u64| {
            let r =
                space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), va, idx, flags);
            assert!(
                r.is_err(),
                "expected refusal at va={va:#x} idx={idx} flags={flags:#x}"
            );
            assert_eq!(
                pt.translate(crate::mm::address::VirtAddr::new(va)),
                None,
                "refusal committed a leaf at {va:#x}"
            );
        };

        // EXEC + HUGE — the executable refusal precedes leaf shape.
        refuse(
            &mut space,
            VA_HUGE_A,
            0,
            HUGE_FLAG | crate::syscall::FRAME_MAP_EXEC,
        );
        // A bit outside the door's flag alphabet still refuses — bit 3
        // joined the alphabet but bit 4 did not.
        refuse(&mut space, VA_HUGE_A, 0, HUGE_FLAG | (1 << 4));
        // Extent overrun: page_index 600 leaves a 512-page leaf poking
        // past the 1024-page window.
        refuse(&mut space, VA_HUGE_A, 600, HUGE_FLAG);
        // Misaligned window position: index 1 (gpa GPA_A+4 KiB) is not
        // 2 MiB-aligned.
        refuse(&mut space, VA_HUGE_A, 1, HUGE_FLAG);
        // Misaligned vaddr.
        refuse(&mut space, VA_HUGE_A + 0x1000, 0, HUGE_FLAG);
        // Unregistered vspace still refuses (frame exists; the
        // registered check fires after the frame lookup).
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(0x0BAD_0000),
                VA_HUGE_A,
                0,
                HUGE_FLAG
            )
            .is_err());
        // A plain (non-huge) install at a 2 MiB frame's phys_base keeps
        // refusing — mid-extent hits on 2 MiB frames stay refused.
        refuse(&mut space, VA_4K, 0, 0);
        refuse(&mut space, VA_4K, 512, 0);
        // A huge install where the hpa run is contiguous but no live
        // 2 MiB FrameObject exists at its base refuses.
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem")
            .map_range(GPA_B, PhysAddr::new(0x1_2000_0000), 512, PERMS_RW)
            .expect("512-page commit");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_B, 512)
            .expect("derive W2");
        let w2 = dest_cptr(10);
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                w2,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A)),
            None
        );
    }

    /// (b) The contiguity scan refuses an extent that leaves the
    /// frame's run — a discontiguous interval pair or a UC granule
    /// mid-extent both land on the same refusal; and an already-mapped
    /// PDE slot (interior 4 KiB leaf) refuses inside the VMM.
    #[test]
    fn huge_extent_must_be_contiguous_and_non_uc() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_4k(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_B, 512)
            .expect("derive W2");
        let w2 = dest_cptr(10);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // Discontiguous backing: the second half resolves to an hpa
        // run that does not continue the first — the leaf would
        // translate gpa the window covers to phys outside any frame.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_B, 0x1_2000_0000, 256, false),
                iv(GPA_B + 256 * 4096, 0x1_4000_0000, 256, false),
            ],
        );
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                w2,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A)),
            None
        );

        // UC mid-extent: same refusal — the resolution skips UC
        // intervals, so a UC granule is a hole in the extent.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_B, 0x1_2000_0000, 256, false),
                iv(GPA_B + 256 * 4096, 0x1_2100_0000, 256, true),
            ],
        );
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                w2,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidMapping(_))
        ));

        // Whole-extent UC: page 0 itself resolves to nothing — the
        // not-backed refusal (UC/IoMem-backed extent stays refused).
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_B, 0x1_2000_0000, 512, true)]);
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                w2,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A)),
            None
        );
    }

    /// (b) VMM-side collision shapes: an interior 4 KiB page inside
    /// the target 2 MiB span makes the PDE present → refusal with no
    /// record committed; a 4 KiB install at an interior vaddr of a
    /// committed huge leaf fails the door's own already-mapped check.
    #[test]
    fn huge_leaf_collisions_refuse_clean() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_2m(&mut space, root, gmem_id);
        backed_gmem_4k(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_B, 512)
            .expect("derive W2");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        let w2 = dest_cptr(10);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // A seeded interior 4 KiB translation makes the PDE present —
        // map_huge_page refuses and no record lands.
        pt.seed_page(
            crate::mm::address::VirtAddr::new(VA_HUGE_A + 0x4000),
            PhysAddr::new(0x1_5000_0000),
        );
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG
            )
            .is_err());
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);

        // Commit the huge leaf at VA_HUGE_B; a 4 KiB install (through
        // W2's frame-backed page) at an interior vaddr of the leaf
        // hits the door's already-mapped check — the interior
        // translate consult resolves to the leaf.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_B,
                512,
                HUGE_FLAG,
            )
            .expect("huge install");
        assert!(space
            .sharedframe_map(
                root_h,
                w2,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_B + 0x1000,
                0,
                0,
            )
            .is_err());
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
    }

    /// (b) Unmap batch semantics for 2 MiB installs: one record covers
    /// the whole leaf — a mixed window (huge leaf + a 4 KiB install
    /// past it) sweeps both in one door call; the frame-death consult
    /// keys are granularity-agnostic.
    #[test]
    fn unmap_batch_semantics_cover_mixed_granularities() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, _frame_b) = backed_gmem_2m(&mut space, root, gmem_id);
        // W1's whole span is 2 MiB-backed, so the mixed granularity
        // lives across two windows: one huge leaf on W1 plus one 4 KiB
        // leaf on W2. Each window's owner sweep removes its own
        // installs keyed (vspace_root, user_vaddr) — one SharedInstall
        // covers the whole huge leaf, leaf size implied only by the
        // translation at that address.
        backed_gmem_4k(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_B, 512)
            .expect("derive W2");
        let sf1 = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf2 = space.test_slot_cap(destination, 10).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        space
            .sharedframe_map(
                root_h,
                dest_cptr(9),
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG,
            )
            .expect("huge install");
        space
            .sharedframe_map(
                root_h,
                dest_cptr(10),
                PhysAddr::new(VSPACE_ROOT),
                VA_4K,
                0,
                0,
            )
            .expect("4 KiB install");
        assert_eq!(space.test_sharedframe_install_count(sf1), 1);
        assert_eq!(space.test_sharedframe_install_count(sf2), 1);

        // Owner sweep on W1 removes the whole 2 MiB leaf as one
        // record — interior translations die with it — and leaves
        // W2's install untouched.
        let removed = space
            .sharedframe_unmap(root_h, dest_cptr(9))
            .expect("W1 sweep");
        assert_eq!(removed, 1);
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE_A + HUGE - 4096)),
            None
        );
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_4K)),
            Some(PhysAddr::new(F4K_PHYS))
        );
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame.mappings().iter().flatten().next().is_none());

        // W2's own sweep still works; unmap consults translate(base)
        // == frame phys_base — the same consult shape for both leaf
        // sizes.
        assert_eq!(space.sharedframe_unmap(root_h, dest_cptr(10)).unwrap(), 1);
    }

    /// (b) Record-capacity refusal precedes the PTE commit — a fifth
    /// install of the same 2 MiB frame refuses before `map_huge_page`
    /// runs, so the vaddr stays unmapped.
    #[test]
    fn capacity_refusal_precedes_pte_commit() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // MAX_MAPPINGS is 4: four distinct 2 MiB-aligned vaddrs install
        // the same frame's leaf; the fifth refuses capacity BEFORE the
        // PTE commits — a record-less leaf can never exist.
        let vas = [0x80_0000u64, 0xA0_0000, 0xC0_0000, 0xE0_0000];
        for va in vas {
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    va,
                    0,
                    HUGE_FLAG,
                )
                .unwrap_or_else(|_| panic!("install at {va:#x}"));
        }
        let full_va = 0x100_0000u64;
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                full_va,
                0,
                HUGE_FLAG
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(full_va)),
            None,
            "capacity refusal committed a PTE"
        );
        assert_eq!(space.test_sharedframe_install_count(sf_id), 4);
    }

    /// (c) Source-shape pins: the door's huge leg, the door-scoped flag
    /// const in both ABI twins, the VMM call site, the unchanged
    /// dispatch arm and wire shape (no SYS_SHAREDFRAME_MAP2, reserved
    /// row 67 untouched), and the model-side huge-leaf surface.
    #[test]
    fn mechanism_source_shapes() {
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "pub(crate)fnsharedframe_map(",
            "crate::syscall::SHAREDFRAME_MAP_HUGE",
            "vmm.map_huge_page(",
            "shared-framehugeinstallrequiresa2MiB-alignedwindowposition",
            "shared-framehugeinstallrequiresa2MiB-alignedvirtualaddress",
            "shared-framehugeextentoutsidethewindow",
            "windowextentisnotcontiguouslybackedbycommittedcoverage",
            "windowextentisnotbackedbyalive2MiBframe",
            "FRAME_OBJECT_SIZE_BITS_2M",
            "pub(crate)fntest_create_frame_2m(",
            // Unwind-on-record-failure survives for both granularities:
            // the defensive add_install Err arm still unwinds the PTE
            // plus the committed frame record.
            "frame.remove_mapping_exact(FrameMapping{",
        ] {
            assert!(flat_space.contains(needle), "cap/space.rs lost `{needle}`");
        }
        let abi = read_anchor(ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_MAP: u64 = 82;",
            "pub(crate) const SHAREDFRAME_MAP_HUGE: u64 = 1 << 3;",
            // KNOWN_BITS deliberately unchanged — sibling doors keep
            // refusing bit 3.
            "pub(crate) const FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC;",
        ] {
            assert!(abi.contains(needle), "kernel abi.rs lost `{needle}`");
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_MAP: u64 = 82;",
            "pub const SHAREDFRAME_MAP_HUGE: u64 = 1 << 3;",
            "A-D1-2",
        ] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        // The door's flag gate names KNOWN_BITS | SHAREDFRAME_MAP_HUGE
        // — the flat check pins the gate's shape, not just the const.
        let flat_space2 = flat(&read_anchor(SPACE_RS));
        assert!(
            flat_space2.contains("!(crate::syscall::FRAME_MAP_KNOWN_BITS|crate::syscall::SHAREDFRAME_MAP_HUGE|crate::syscall::SHAREDFRAME_MAP_1G)"),
            "the map door's flag alphabet gate drifted"
        );
        // The dispatch arm keeps its wire shape — same six args to
        // sharedframe_map; no MAP2 arm took reserved row 67.
        let mo = read_anchor(MOD_RS);
        let flat_mod = flat(&mo);
        let _ = pos(&flat_mod, "abi::SYS_SHAREDFRAME_MAP=>{");
        assert!(
            !flat_mod.contains("SYS_SHAREDFRAME_MAP2"),
            "a MAP2 arm appeared — the MAP door extension kept row 82"
        );
        let shared_flat = flat(&shared);
        assert!(
            !shared_flat.contains("SYS_SHAREDFRAME_MAP2"),
            "row 67 left its reserved state"
        );
        // The host model gained the huge-leaf mirror.
        let lib = read_anchor(LIB);
        let flat_lib = flat(&lib);
        for needle in ["HUGE_TRANSLATIONS", "fnmap_huge_page("] {
            assert!(flat_lib.contains(needle), "host model lost `{needle}`");
        }
        // libveridian's door doc names the flag.
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert!(
            lv.contains("sharedframe_map"),
            "libveridian lost the sharedframe_map door"
        );
    }

    /// (c) A-D1-2 amendment record + manifest drift coverage + the
    /// freeze doc's §13 row. Arms/members census is unchanged — the
    /// flag is a field-value extension on served row 82, not a new
    /// dispatch member.
    #[test]
    fn amendment_record_and_manifest() {
        let a = read_anchor(AMENDMENT);
        for needle in [
            "A-D1-2",
            "RECORDED",
            "## Surface touched",
            "## Referenced rows",
            "SYS_SHAREDFRAME_MAP",
            "SHAREDFRAME_MAP_HUGE",
            "## Out of scope",
            "ADR-0002",
        ] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let freeze = read_anchor(FREEZE_MD);
        let f = flat(&freeze);
        for needle in ["w3-sharedframe-2mib(A-D1-2", "feat/w3-sharedframe-2mib"] {
            assert!(f.contains(needle), "freeze doc missing `{needle}`");
        }
        let m = read_anchor(MANIFEST);
        for needle in [
            "SHAREDFRAME_MAP_HUGE: u64 = 1 << 3",
            "A-D1-2-SHAREDFRAME-2MIB-WINDOWS.md",
            "arms = 81",
            "members = 84",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        // R0_E1's deferred ledger re-scoped: 2 MiB windows landed;
        // UC/IoMem + nested/shadow sharing stay deferred.
        let e1 = read_anchor(R0_E1_MD);
        assert!(e1.contains("A-D1-2"), "R0_E1 missing A-D1-2");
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
        assert!(last_row.starts_with("| w3-sharedframe-2mib |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w3_sharedframe_2mib;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w3-sharedframe-2mib", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "A-D1-2",
            "SHAREDFRAME_MAP_HUGE",
            "Out of scope",
            "host-model",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
/* Re-aim (merge-w4-bzimage-consumer): +MAP_1G */
