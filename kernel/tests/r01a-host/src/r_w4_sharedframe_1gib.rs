//! A-D1-5 — SharedFrame 1 GiB-backed window installs (the second named
//! out-of-scope item of the A-D1-2 amendment): `SYS_SHAREDFRAME_MAP`
//! gains a door-scoped `SHAREDFRAME_MAP_1G` flag bit (bit 4 of
//! map_flags, previously refused as unknown — deliberately outside
//! `FRAME_MAP_KNOWN_BITS` so sibling doors still refuse it). Set, the
//! door installs ONE PDPT-PS leaf over a contiguous 262144-page,
//! 1 GiB-aligned window extent backed by a live 1 GiB `FrameObject`
//! at a 1 GiB-aligned `user_vaddr`, committing the same paired
//! `FrameMapping`/`SharedInstall` records keyed at the leaf base.
//! Bit 4 and bit 3 are mutually exclusive. Wire shape unchanged:
//! same registers, same RDX=hpa return, flag absent ⇒ 4 KiB
//! semantics verbatim. The delegated-window bound lifts 1024 →
//! 524288 pages so a leaf can sit at an interior window position.
//! UC/IoMem-backed extents and non-contiguous runs still refuse;
//! UC/IoMem delegations and nested/shadow sharing stay deferred.
//!
//! Software-model evidence only — no hardware claim. On host the door
//! bodies run verbatim inside `CapabilitySpace`; the model
//! `PageTableManager` records gigantic leaves in
//! `GIGANTIC_TRANSLATIONS` (interior addresses resolve to
//! leaf_base + offset like production `translate`; an interior unmap
//! consult clears the whole leaf).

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
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-5-SHAREDFRAME-1GIB-LEAVES.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W4_SHAREDFRAME_1GIB.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w4-sharedframe-1gib.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const GIG: u64 = 0x4000_0000;
    const GIG_PAGES: u64 = 262144;

    /// Gigantic-leg installs at 1 GiB-aligned user vaddrs; each leaf
    /// spans 1 GiB so consecutive bases tile without overlap. The
    /// 4 KiB / 2 MiB comparison vaddrs sit below the first leaf.
    const VA_1G_A: u64 = 0x4000_0000;
    const VA_1G_B: u64 = 0x8000_0000;
    const VA_4K: u64 = 0x0000_0100_0000;
    const VA_HUGE: u64 = 0x0000_0200_0000;

    /// W1: 524288-page window at 1 GiB-aligned GPA_A over two adjacent
    /// 1 GiB frames (phys F1G_A..F1G_A+2GiB) — the A-D1-5 lifted bound
    /// admits a leaf at an interior window position. W2: 512-page
    /// window at GPA_B backed by one 4 KiB frame. W3: 262144-page
    /// window at 1 GiB-aligned GPA_C whose interval table the tests
    /// rebuild. W4: 1024-page window at GPA_D over two adjacent 2 MiB
    /// frames.
    const GPA_A: u64 = 0x4000_0000;
    const GPA_B: u64 = 0x80_0000;
    // 1 GiB-aligned, above W1's two-gibibyte span — the gmem interval
    // table refuses any gpa overlap between committed intervals.
    const GPA_C: u64 = 0xC000_0000;
    const GPA_D: u64 = 0x100_0000;
    // Root slots 0 (self) and 2 (destination CNode cap) are taken —
    // slots 3/4 keep the two 1 GiB frames' phys run contiguous
    // (slot → phys_base = 0x4_0000_0000 + slot·1 GiB).
    const F4K_SLOT: usize = 1;
    const F1G_SLOT_A: usize = 3;
    const F1G_SLOT_B: usize = 4;
    const F2M_SLOT_A: usize = 5;
    const F2M_SLOT_B: usize = 6;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;
    const F2M_PHYS_A: u64 = 0x2_0000_0000 + (F2M_SLOT_A as u64) * 0x20_0000;
    const F2M_PHYS_B: u64 = 0x2_0000_0000 + (F2M_SLOT_B as u64) * 0x20_0000;
    const F1G_PHYS_A: u64 = 0x4_0000_0000 + (F1G_SLOT_A as u64) * GIG;
    const F1G_PHYS_B: u64 = 0x4_0000_0000 + (F1G_SLOT_B as u64) * GIG;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const GIG_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_1G;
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

    /// A-D1-5 fixture: two adjacent live 1 GiB frames committed as one
    /// contiguous 524288-page interval at GPA_A → W1's whole span is
    /// 1 GiB-frame-backed.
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

    /// W4's interval: two adjacent live 2 MiB frames committed as one
    /// contiguous 1024-page interval at GPA_D.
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

    /// W3's default backing: one contiguous 262144-page interval at
    /// GPA_C whose hpa run starts inside the claimable range but has
    /// no frame objects — the contiguity/refusal test rebuilds this
    /// wholesale.
    fn gmem_1g_span(space: &mut CapabilitySpace, gmem_id: u64) {
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem object")
            .map_range(GPA_C, PhysAddr::new(0x1_8000_0000), 262144, PERMS_RW)
            .expect("262144-page commit");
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

    /// (a) TRACK-U `| ` census on this branch: 472 rows (471 base + 1
    /// END row appended by this lane).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +corr END row over their head */ /* Re-aim (w4-sharedframe-1gib): +1 END row */ /* Re-aim (corr-w4-sharedframe-1gib): +1 corr END row */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_w4_sharedframe_1gib::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w4-sharedframe-1gib |") || successor_admits(last_row));
    }

    /// (b) The gigantic install commits ONE PDPT-PS leaf plus the
    /// paired FrameMapping/SharedInstall records keyed at the leaf
    /// base; unmap's consult clears the whole leaf and drops both
    /// records.
    #[test]
    fn gigantic_install_commits_one_pdpt_leaf_and_dual_records() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, frame_b) = backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Commit: one gigantic-PDPTE install over the 262144-page
        // extent at window position 0 — the out-value is the leaf's
        // phys base.
        let hpa = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_A,
                0,
                GIG_FLAG,
            )
            .expect("gigantic install");
        assert_eq!(hpa, F1G_PHYS_A);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        // The leaf translates its base AND every interior address to
        // phys_base + offset — the 262144 pages land as one consult.
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G_A)),
            Some(PhysAddr::new(F1G_PHYS_A))
        );
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G_A + 0x12345)),
            Some(PhysAddr::new(F1G_PHYS_A + 0x12345))
        );
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G_A + GIG - 4096)),
            Some(PhysAddr::new(F1G_PHYS_A + GIG - 4096))
        );
        // Exactly ONE record pair — the leaf base keys both sides.
        let frame = space.frame_object(frame_a).expect("frame");
        let recs: Vec<_> = frame.mappings().iter().flatten().collect();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].vspace_root, PhysAddr::new(VSPACE_ROOT));
        assert_eq!(recs[0].user_vaddr, VA_1G_A);
        assert_eq!(recs[0].map_flags, GIG_FLAG);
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
        assert_eq!(installs[0].user_vaddr, VA_1G_A);

        // A second gigantic install into the second 1 GiB frame's
        // span (window position 262144 — the A-D1-5 bound lift makes
        // the interior leaf reachable) lands its own leaf + record
        // pair.
        let hpa_b = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_B,
                262144,
                GIG_FLAG,
            )
            .expect("second gigantic install");
        assert_eq!(hpa_b, F1G_PHYS_B);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 2);

        // Owner sweep: BOTH leaves clear and both record pairs drop.
        let removed = space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("owner unmap");
        assert_eq!(removed, 2);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        for va in [
            VA_1G_A,
            VA_1G_B,
            VA_1G_A + 0x2000_0000,
            VA_1G_B + 0x3FFF_F000,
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
    /// extended — bit 5 stays outside), EXEC still refuses, the two
    /// leaf-size flags are mutually exclusive, misaligned window
    /// position / vaddr / extent-overrun refuse, smaller-granularity
    /// backing refuses a gigantic install, and a gigantic backing
    /// refuses a plain or huge install.
    #[test]
    fn gigantic_install_refusal_shapes() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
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

        // EXEC + 1G — the executable refusal precedes leaf shape.
        refuse(
            &mut space,
            VA_1G_A,
            0,
            GIG_FLAG | crate::syscall::FRAME_MAP_EXEC,
        );
        // A bit outside the door's flag alphabet still refuses — bit 4
        // joined the alphabet but bit 5 did not.
        refuse(&mut space, VA_1G_A, 0, GIG_FLAG | (1 << 5));
        // Both leaf-size flags set — mutually exclusive.
        refuse(&mut space, VA_1G_A, 0, GIG_FLAG | HUGE_FLAG);
        // Extent overrun: page_index 400000 leaves a 262144-page leaf
        // poking past the 524288-page window.
        refuse(&mut space, VA_1G_A, 400000, GIG_FLAG);
        // Misaligned window position: index 1 (gpa GPA_A+4 KiB) is not
        // 1 GiB-aligned.
        refuse(&mut space, VA_1G_A, 1, GIG_FLAG);
        // Interior position at a non-aligned stride — index 131072 is
        // inside the window but gpa GPA_A+512 MiB is not 1
        // GiB-aligned.
        refuse(&mut space, VA_1G_A, 131072, GIG_FLAG);
        // Misaligned vaddr.
        refuse(&mut space, VA_1G_A + 0x1000, 0, GIG_FLAG);
        refuse(&mut space, VA_1G_A + 0x20_0000, 0, GIG_FLAG);
        // Unregistered vspace still refuses (frame exists; the
        // registered check fires after the frame lookup).
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(0x0BAD_0000),
                VA_1G_A,
                0,
                GIG_FLAG
            )
            .is_err());
        // A plain (non-gigantic) install at a 1 GiB frame's phys_base
        // keeps refusing — mid-extent hits on 1 GiB frames stay
        // refused.
        refuse(&mut space, VA_4K, 0, 0);
        refuse(&mut space, VA_4K, 262144, 0);
        // A huge install at the 1 GiB frame's phys_base refuses — the
        // hpa is a live 1 GiB frame, not a 2 MiB one.
        refuse(&mut space, VA_HUGE, 0, HUGE_FLAG);
        refuse(&mut space, VA_HUGE, 262144, HUGE_FLAG);
        // A gigantic install where the hpa run is contiguous but no
        // live 1 GiB FrameObject exists at its base refuses.
        space
            .gmem_object_mut(gmem_id)
            .expect("gmem")
            .map_range(GPA_C, PhysAddr::new(0x1_8000_0000), 262144, PERMS_RW)
            .expect("262144-page commit");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_C, 262144)
            .expect("derive W3");
        let w3 = dest_cptr(10);
        assert!(matches!(
            space.sharedframe_map(root_h, w3, PhysAddr::new(VSPACE_ROOT), VA_1G_A, 0, GIG_FLAG),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G_A)),
            None
        );
    }

    /// (b) The A-D1-5 bound lift: `len_pages` up to 524288 is served
    /// (a leaf can sit at an interior window position); 524289 still
    /// refuses. A 262144-page window admits exactly one leaf position.
    #[test]
    fn derive_bound_admits_the_leaf_extent() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);

        // The lifted bound serves a two-leaf span; one page past it
        // refuses.
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive at the lifted bound");
        assert!(space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_A, 524289)
            .is_err());
        // A one-leaf window still derives.
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 11, GPA_A, 262144)
            .expect("single-leaf derive");
        let sf_cptr = dest_cptr(9);
        let w1leaf = dest_cptr(11);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Interior leaf position: index 262144 lands on the second
        // 1 GiB frame — only reachable because the bound lifted past
        // one extent.
        let hpa = space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_A,
                262144,
                GIG_FLAG,
            )
            .expect("interior gigantic install");
        assert_eq!(hpa, F1G_PHYS_B);
        // In the one-leaf window the same index is outside the window.
        assert!(space
            .sharedframe_map(
                root_h,
                w1leaf,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_B,
                262144,
                GIG_FLAG,
            )
            .is_err());
    }

    /// (b) The contiguity scan refuses an extent that leaves the
    /// frame's run — a discontiguous interval pair, a gpa hole, or a
    /// UC granule mid-extent all land on the same refusal; and a
    /// whole-extent UC window refuses at the page-0 resolution.
    #[test]
    fn gigantic_extent_must_be_contiguous_and_non_uc() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        gmem_1g_span(&mut space, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_C, 262144)
            .expect("derive W3");
        let w3 = dest_cptr(10);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // Discontiguous backing: the second half resolves to an hpa
        // run that does not continue the first — the leaf would
        // translate gpa the window covers to phys outside any frame.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_C, 0x1_8000_0000, 131072, false),
                iv(GPA_C + 131072 * 4096, 0x1_C000_0000, 131072, false),
            ],
        );
        assert!(matches!(
            space.sharedframe_map(root_h, w3, PhysAddr::new(VSPACE_ROOT), VA_1G_A, 0, GIG_FLAG),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G_A)),
            None
        );

        // A gpa hole mid-extent: the second interval starts 200000
        // pages in — the hole resolves to nothing.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_C, 0x1_8000_0000, 131072, false),
                iv(GPA_C + 200000 * 4096, 0x1_9000_0000, 62144, false),
            ],
        );
        assert!(matches!(
            space.sharedframe_map(root_h, w3, PhysAddr::new(VSPACE_ROOT), VA_1G_A, 0, GIG_FLAG),
            Err(VmmError::InvalidMapping(_))
        ));

        // UC mid-extent: same refusal — the resolution skips UC
        // intervals, so a UC granule is a hole in the extent.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_C, 0x1_8000_0000, 131072, false),
                iv(GPA_C + 131072 * 4096, 0x1_A000_0000, 131072, true),
            ],
        );
        assert!(matches!(
            space.sharedframe_map(root_h, w3, PhysAddr::new(VSPACE_ROOT), VA_1G_A, 0, GIG_FLAG),
            Err(VmmError::InvalidMapping(_))
        ));

        // Whole-extent UC: page 0 itself resolves to nothing — the
        // not-backed refusal (UC/IoMem-backed extent stays refused).
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[iv(GPA_C, 0x1_8000_0000, 262144, true)],
        );
        assert!(matches!(
            space.sharedframe_map(root_h, w3, PhysAddr::new(VSPACE_ROOT), VA_1G_A, 0, GIG_FLAG),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G_A)),
            None
        );

        // Wrong class at the leaf base: a live 2 MiB frame whose
        // phys_base is the resolved hpa still refuses the gigantic
        // install (size_bits must be 30), while a HUGE install over
        // the same window position commits.
        let f2m = space
            .test_create_frame_2m(root, F2M_SLOT_A)
            .expect("2 MiB frame at W3's hpa base");
        let _ = f2m;
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_C, F2M_PHYS_A, 262144, false)]);
        assert!(matches!(
            space.sharedframe_map(root_h, w3, PhysAddr::new(VSPACE_ROOT), VA_1G_A, 0, GIG_FLAG),
            Err(VmmError::InvalidMapping(_))
        ));
        let hpa = space
            .sharedframe_map(
                root_h,
                w3,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE,
                0,
                HUGE_FLAG,
            )
            .expect("huge install on the 2 MiB-backed leaf base");
        assert_eq!(hpa, F2M_PHYS_A);
    }

    /// (b) VMM-side collision shapes: an interior 4 KiB page inside
    /// the target 1 GiB span makes the PDPTE present → refusal with
    /// no record committed; a 4 KiB or 2 MiB install at an interior
    /// vaddr of a committed gigantic leaf fails the door's own
    /// already-mapped consult; a huge leaf inside the target span
    /// makes the VMM refuse the gigantic install.
    #[test]
    fn gigantic_leaf_collisions_refuse_clean() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        backed_gmem_4k(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_B, 512)
            .expect("derive W2");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        let w2 = dest_cptr(10);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // A seeded interior 4 KiB translation makes the PDPTE present —
        // map_gigantic_page refuses and no record lands.
        pt.seed_page(
            crate::mm::address::VirtAddr::new(VA_1G_A + 0x4000),
            PhysAddr::new(0x1_5000_0000),
        );
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_A,
                0,
                GIG_FLAG
            )
            .is_err());
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        pt.unmap_page(crate::mm::address::VirtAddr::new(VA_1G_A + 0x4000))
            .expect("unseed");

        // A seeded interior 2 MiB leaf inside the target span makes
        // the PDPTE present the same way.
        pt.map_huge_page(
            crate::mm::address::VirtAddr::new(VA_1G_A + 0x20_0000),
            PhysAddr::new(0x1_6000_0000),
            crate::mm::vmm::PageFlags::PRESENT,
        )
        .expect("seed huge leaf");
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_A,
                0,
                GIG_FLAG
            )
            .is_err());
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        pt.unmap_page(crate::mm::address::VirtAddr::new(VA_1G_A + 0x20_0000))
            .expect("unseed huge");

        // Commit the gigantic leaf at VA_1G_B; a 4 KiB install
        // (through W2's frame-backed page) at an interior vaddr of
        // the leaf hits the door's already-mapped check — the
        // interior translate consult resolves to the leaf.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_B,
                262144,
                GIG_FLAG,
            )
            .expect("gigantic install");
        assert!(space
            .sharedframe_map(
                root_h,
                w2,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_B + 0x1000,
                0,
                0,
            )
            .is_err());
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        // The model's production-parity refusal arms cover the same
        // consults for callers that skip the door's translate check:
        // map_page / map_huge_page interior to the leaf both refuse.
        assert!(pt
            .map_page(
                crate::mm::address::VirtAddr::new(VA_1G_B + 0x2000),
                PhysAddr::new(0x1_5000_0000),
                crate::mm::vmm::PageFlags::PRESENT,
            )
            .is_err());
        assert!(pt
            .map_huge_page(
                crate::mm::address::VirtAddr::new(VA_1G_B + 0x20_0000),
                PhysAddr::new(0x1_6000_0000),
                crate::mm::vmm::PageFlags::PRESENT,
            )
            .is_err());
        // Same-base re-install refuses at the door's translate
        // consult — no second leaf, no second record.
        assert!(space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_B,
                262144,
                GIG_FLAG
            )
            .is_err());
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
    }

    /// (b) Unmap batch semantics for 1 GiB installs: one record covers
    /// the whole leaf — a mixed window set (gigantic leaf + a huge
    /// leaf + a 4 KiB install) sweeps each in its own door call; the
    /// frame-death consult keys are granularity-agnostic.
    #[test]
    fn unmap_batch_semantics_cover_mixed_granularities() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, _frame_b) = backed_gmem_1g(&mut space, root, gmem_id);
        backed_gmem_2m(&mut space, root, gmem_id);
        backed_gmem_4k(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        // W1's span is 1 GiB-backed, W4's is 2 MiB-backed, W2's is
        // 4 KiB-backed — the mixed granularity lives across three
        // windows. Each window's owner sweep removes its own installs
        // keyed (vspace_root, user_vaddr) — one SharedInstall covers
        // the whole gigantic leaf, leaf size implied only by the
        // translation at that address.
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive W1");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 10, GPA_B, 512)
            .expect("derive W2");
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 11, GPA_D, 1024)
            .expect("derive W4");
        let sf1 = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf2 = space.test_slot_cap(destination, 10).unwrap().object_ref;
        let sf4 = space.test_slot_cap(destination, 11).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        space
            .sharedframe_map(
                root_h,
                dest_cptr(9),
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_A,
                0,
                GIG_FLAG,
            )
            .expect("gigantic install");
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
        space
            .sharedframe_map(
                root_h,
                dest_cptr(11),
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE,
                0,
                HUGE_FLAG,
            )
            .expect("huge install");
        assert_eq!(space.test_sharedframe_install_count(sf1), 1);
        assert_eq!(space.test_sharedframe_install_count(sf2), 1);
        assert_eq!(space.test_sharedframe_install_count(sf4), 1);

        // Owner sweep on W1 removes the whole 1 GiB leaf as one
        // record — interior translations die with it — and leaves the
        // other windows' installs untouched.
        let removed = space
            .sharedframe_unmap(root_h, dest_cptr(9))
            .expect("W1 sweep");
        assert_eq!(removed, 1);
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_1G_A + GIG - 4096)),
            None
        );
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_4K)),
            Some(PhysAddr::new(F4K_PHYS))
        );
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE + 0x1000)),
            Some(PhysAddr::new(F2M_PHYS_A + 0x1000))
        );
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame.mappings().iter().flatten().next().is_none());

        // The other sweeps still work; unmap consults translate(base)
        // == frame phys_base — the same consult shape for all leaf
        // sizes.
        assert_eq!(space.sharedframe_unmap(root_h, dest_cptr(10)).unwrap(), 1);
        assert_eq!(space.sharedframe_unmap(root_h, dest_cptr(11)).unwrap(), 1);
        assert_eq!(
            pt.translate(crate::mm::address::VirtAddr::new(VA_HUGE)),
            None
        );
        assert_eq!(pt.translate(crate::mm::address::VirtAddr::new(VA_4K)), None);
    }

    /// (b) Record-capacity refusal precedes the PTE commit — a fifth
    /// install of the same 1 GiB frame refuses before
    /// `map_gigantic_page` runs, so the vaddr stays unmapped.
    #[test]
    fn capacity_refusal_precedes_pte_commit() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // MAX_MAPPINGS is 4: four distinct 1 GiB-aligned vaddrs
        // install the same frame's leaf; the fifth refuses capacity
        // BEFORE the PTE commits — a record-less leaf can never exist.
        let vas = [0x4000_0000u64, 0x8000_0000, 0xC000_0000, 0x1_0000_0000];
        for va in vas {
            space
                .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), va, 0, GIG_FLAG)
                .unwrap_or_else(|_| panic!("install at {va:#x}"));
        }
        let full_va = 0x1_4000_0000u64;
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                full_va,
                0,
                GIG_FLAG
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

    /// (c) Source-shape pins: the door's gigantic leg, the door-scoped
    /// flag const in both ABI twins, the frame class on the retype
    /// gate, the lifted window bound, the VMM call site, the unchanged
    /// dispatch arm and wire shape (no SYS_SHAREDFRAME_MAP2, reserved
    /// row 67 untouched), and the model-side gigantic-leaf surface.
    #[test]
    fn mechanism_source_shapes() {
        let space = read_anchor(SPACE_RS);
        let flat_space = flat(&space);
        for needle in [
            "pub(crate)fnsharedframe_map(",
            "crate::syscall::SHAREDFRAME_MAP_1G",
            "vmm.map_gigantic_page(",
            "shared-frame1GiBinstallrequiresa1GiB-alignedwindowposition",
            "shared-frame1GiBinstallrequiresa1GiB-alignedvirtualaddress",
            "shared-frame1GiBextentoutsidethewindow",
            "windowextentisnotcontiguouslybackedbycommittedcoverage", /* Re-aim (merge-w5-sharedframe-uc-iomem): A-D1-7 class-blind message */
            "windowextentisnotbackedbyalive1GiBframe",
            "shared-frameleafsizeflagsaremutuallyexclusive",
            "FRAME_OBJECT_SIZE_BITS_1G",
            "pub(crate)fntest_create_frame_1g(",
            "pub(crate)constSHAREDFRAME_MAX_PAGES:u32=524288;",
            "Frameretypeexpectssize_bits12,21or30",
            // Unwind-on-record-failure survives for all granularities:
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
            "pub(crate) const SHAREDFRAME_MAP_1G: u64 = 1 << 4;",
            "pub(crate) const FRAME_OBJECT_SIZE_BITS_1G: u8 = 30;",
            // KNOWN_BITS deliberately unchanged — sibling doors keep
            // refusing bits 3 and 4.
            "pub(crate) const FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC;",
        ] {
            assert!(abi.contains(needle), "kernel abi.rs lost `{needle}`");
        }
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_MAP: u64 = 82;",
            "pub const SHAREDFRAME_MAP_1G: u64 = 1 << 4;",
            "pub const FRAME_1G_SIZE_BITS: u8 = 30;",
            "A-D1-5",
        ] {
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        // The door's flag gate names KNOWN_BITS | SHAREDFRAME_MAP_HUGE
        // | SHAREDFRAME_MAP_1G — the flat check pins the gate's shape,
        // not just the consts.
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
        // The host model gained the gigantic-leaf mirror.
        let lib = read_anchor(LIB);
        let flat_lib = flat(&lib);
        for needle in [
            "GIGANTIC_TRANSLATIONS",
            "fnmap_gigantic_page(",
            "GIGANTIC_PAGE_SIZE",
        ] {
            assert!(flat_lib.contains(needle), "host model lost `{needle}`");
        }
        // libveridian's door doc names the flag.
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert!(
            lv.contains("sharedframe_map"),
            "libveridian lost the sharedframe_map door"
        );
    }

    /// (c) A-D1-5 amendment record + manifest drift coverage + the
    /// freeze doc's §13 row. Arms/members census is unchanged — the
    /// flag is a field-value extension on served row 82, not a new
    /// dispatch member.
    #[test]
    fn amendment_record_and_manifest() {
        let a = read_anchor(AMENDMENT);
        for needle in [
            "A-D1-5",
            "RECORDED",
            "## Surface touched",
            "## Referenced rows",
            "SYS_SHAREDFRAME_MAP",
            "SHAREDFRAME_MAP_1G",
            "## Out of scope",
            "ADR-0002",
        ] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let freeze = read_anchor(FREEZE_MD);
        let f = flat(&freeze);
        for needle in ["w4-sharedframe-1gib(A-D1-5", "feat/w4-sharedframe-1gib"] {
            assert!(f.contains(needle), "freeze doc missing `{needle}`");
        }
        let m = read_anchor(MANIFEST);
        for needle in [
            "SHAREDFRAME_MAP_1G: u64 = 1 << 4",
            "A-D1-5-SHAREDFRAME-1GIB-LEAVES.md",
            "arms = 81",
            "members = 84",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        // R0_E1's deferred ledger re-scoped: 1 GiB installs landed;
        // UC/IoMem + nested/shadow sharing stay deferred.
        let e1 = read_anchor(R0_E1_MD);
        assert!(e1.contains("A-D1-5"), "R0_E1 missing A-D1-5");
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
        assert!(last_row.starts_with("| w4-sharedframe-1gib |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w4_sharedframe_1gib;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w4-sharedframe-1gib", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["A-D1-5", "SHAREDFRAME_MAP_1G", "Out of scope", "host-model"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
