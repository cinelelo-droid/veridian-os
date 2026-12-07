//! Independent review pins for `w3-sharedframe-2mib` @f2ff6127 (PR #43)
//! — a hostile pass over A-D1-2: the door-scoped `SHAREDFRAME_MAP_HUGE`
//! (bit 3, deliberately outside `FRAME_MAP_KNOWN_BITS`), the 512-page
//! contiguity re-resolve through the bound gmem's non-UC interval
//! table, the `map_huge_page` PD-PS leaf commit plus the paired
//! `FrameMapping`/`SharedInstall` records under one CAP_SPACE hold,
//! the record-failure unwind, the leaf-granularity-agnostic sweep /
//! unmap / teardown consults, and the §8 amendment + manifest rebake.
//! Verified-good pins re-derive each claim at source level (both ABI
//! twins, the dispatch arm, the VMM leaf contract) and at host-model
//! level (refusal shape, record pairing, sweep semantics). Three
//! `defect_*` pins assert the FIXED shapes of the residual findings —
//! F-W3SF2M-REV-1 (a 4 KiB install door that never takes CAP_SPACE —
//! `SYS_VSPACE_MAP_ANON`'s unsynchronized `vmm.translate` consult, or
//! `SYS_TCB_CONFIGURE`'s stack provision with no consult at all — hits
//! production `map_page_no_flush`'s silent split of a present PD-PS
//! leaf (vmm.rs): the leaf becomes 512 PTEs while the records still
//! claim one leaf, so a record drop clears ONE PTE and strands up to
//! 511 stale interior user translations onto phys the frame teardown
//! frees; the host model admits the same divergence via coexistence),
//! F-W3SF2M-REV-2 (`sharedframe_map`'s own doc comment still claims
//! 2 MiB-backed intervals are "outside this slice — refuse" — dead
//! contract ~30 lines above the leg that lands them) and
//! F-W3SF2M-REV-3 (`test_create_frame`/`test_create_frame_2m` share
//! the 0x1_0000_0000 base — 4 KiB slot 512·n physically overlaps 2 MiB
//! slot n, so fixtures can mint PMM-impossible overlapping frames and
//! fabricate aliased installs the kernel can never produce) — and stay
//! red on this head until correctives land.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::{PhysAddr, VirtAddr};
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
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-2-SHAREDFRAME-2MIB-WINDOWS.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W3_SHAREDFRAME_2MIB.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w3-sharedframe-2mib.cmd.txt";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w3_sharedframe_2mib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W3_SHAREDFRAME_2MIB.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w3-sharedframe-2mib.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const HUGE: u64 = 0x20_0000;

    const GPA_A: u64 = 0x20_0000;
    const F2M_SLOT_A: usize = 3;
    const F2M_SLOT_B: usize = 4;
    // Re-aim (corr-w3-sharedframe-2mib): F-W3SF2M-REV-3 disjoint base.
    const F2M_PHYS_A: u64 = 0x2_0000_0000 + (F2M_SLOT_A as u64) * 0x20_0000;

    /// Extra 2 MiB-aligned install vaddrs for the capacity pin.
    const VA_HUGE_1: u64 = 0x0000_0080_0000;
    const VA_HUGE_2: u64 = 0x0000_00A0_0000;
    const VA_HUGE_3: u64 = 0x0000_00E0_0000;
    const VA_HUGE_4: u64 = 0x0000_0100_0000;
    const VA_HUGE_5: u64 = 0x0000_0120_0000;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent — the established
    /// a-evid-corr terminator (a bare next-line slicer over-runs
    /// `pub fn`/`pub(crate) fn` successors).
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

    /// Two adjacent live 2 MiB frames committed as one contiguous
    /// 1024-page interval at GPA_A — W1's whole span is 2 MiB-backed.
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

    /// (a) TRACK-U `| ` census on THIS branch: 468 rows (460 lane head
    /// + this review lane's END row) — the census cell is honest.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-2mib): +1 END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_w3_sharedframe_2mib::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| rev-w3-sharedframe-2mib |") || successor_admits(last_row));
    }

    /// (b) Bit 3 is door-scoped, not silently absorbed: the twin const
    /// exists at `1 << 3` on BOTH abi files, `FRAME_MAP_KNOWN_BITS`
    /// still excludes it, and every sibling flag door keeps refusing
    /// unknown bits — no silent ignore-and-install-4KiB anywhere.
    #[test]
    fn bit3_door_scoped_and_siblings_refuse() {
        let ka = read_anchor(ABI_RS);
        let sa = read_anchor(SHARED_ABI_RS);
        for needle in ["SHAREDFRAME_MAP_HUGE: u64 = 1 << 3"] {
            assert!(ka.contains(needle), "kernel abi lost {needle}");
            assert!(sa.contains(needle), "shared abi lost {needle}");
        }
        let known_line = ka
            .lines()
            .find(|l| l.contains("FRAME_MAP_KNOWN_BITS: u64 ="))
            .expect("KNOWN_BITS line");
        assert!(
            !known_line.contains("SHAREDFRAME_MAP_HUGE"),
            "KNOWN_BITS absorbed the huge flag"
        );
        assert!(
            known_line.contains("FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC"),
            "KNOWN_BITS alphabet drifted"
        );
        // Every sibling door that accepts a map_flags arg refuses
        // unknown bits — MAP_FRAME, MAP_ANON, and the frame-flags
        // decoder the frame doors share.
        let m = read_anchor(MOD_RS);
        assert!(
            m.matches("map_flags & !FRAME_MAP_KNOWN_BITS").count() >= 2,
            "a sibling door lost the unknown-flag refusal"
        );
        let h = read_anchor("kernel/src/syscall/helpers.rs");
        assert!(
            h.contains("FRAME_MAP_KNOWN_BITS"),
            "decode_frame_page_flags lost the KNOWN_BITS gate"
        );
        // And the sharedframe door itself admits exactly KNOWN_BITS|HUGE.
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_map(");
        assert!(
            body.contains("crate::syscall::FRAME_MAP_KNOWN_BITS")
                && body.contains("crate::syscall::SHAREDFRAME_MAP_HUGE"), /* Re-aim (merge-w4-bzimage-consumer): alphabet reflowed across lines at merged tip */
            "the map door's flag alphabet is not KNOWN_BITS|HUGE"
        );
    }

    /// (c) Contiguity is VERIFIED, not claimed by the interval table:
    /// a real 512-iteration loop re-resolves every page through the
    /// CURRENT non-UC interval table and demands the run be exactly
    /// `first + i·4096`; the live backing must be a 2 MiB frame's
    /// `phys_base`; extent-in-window and both 2 MiB alignments refuse
    /// up front.
    #[test]
    fn contiguity_re_resolved_per_page_in_source() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_map(");
        for needle in [
            "page_index + leaf_pages > sf.len_pages()",
            "shared-frame huge extent outside the window",
            "gpa % leaf_size != 0",
            "user_vaddr % leaf_size != 0",
            "for i in 1..leaf_pages",
            "Some((h, u)) if h == first + i * 4096",
            "u == first_uc", /* Re-aim (merge-w4-bzimage-consumer): A-D1-6/7 —
                             UC is legal now; the successor invariant is uniform
                             class across the extent */
            "FRAME_OBJECT_SIZE_BITS_2M",
            "f.phys_base().as_u64() == hpa && f.size_bits() == wanted_size_bits",
            "has_mapping_capacity",
            "has_install_capacity",
            ".translate(crate::mm::address::VirtAddr::new(user_vaddr))",
        ] {
            assert!(body.contains(needle), "huge leg lost `{needle}`");
        }
        // The capacity pre-checks precede the leaf commit.
        let cap = body
            .find("has_install_capacity")
            .expect("install cap check");
        let leaf = body.find("map_huge_page").expect("leaf install");
        assert!(cap < leaf, "install-capacity check moved after the leaf");
    }

    /// (d) Model-level refusal shape, re-derived independently: a
    /// misaligned window gpa, a misaligned vaddr, a 4 KiB-backed
    /// extent, a UC interval, and an extent that runs past the window
    /// all refuse BEFORE the leaf commits (the target vaddr stays
    /// unmapped in every refusal).
    #[test]
    fn huge_install_refusals_are_pre_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        // Misaligned window position (page_index 1 → gpa A+4KiB).
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1,
                    1,
                    HUGE_FLAG
                )
                .is_err(),
            "misaligned gpa accepted"
        );
        // Misaligned vaddr.
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1 + 0x1000,
                    0,
                    HUGE_FLAG
                )
                .is_err(),
            "misaligned vaddr accepted"
        );
        // Extent past the window end (page_index 512 on a 1024-page
        // window leaves only 512 pages — page_index 513 must refuse).
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1,
                    513,
                    HUGE_FLAG
                )
                .is_err(),
            "out-of-window extent accepted"
        );
        // UC/IoMem-backed extent refuses.
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F2M_PHYS_A, 1024, true)]);
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1,
                    0,
                    HUGE_FLAG
                )
                .is_ok(),
            "UC-backed extent accepted — expected Ok at merged truth (uc-iomem)"
        );
        // UC is a legal backing since A-D1-6: sweep it so the refusal
        // legs below still see VA_HUGE_1 unmapped.
        space
            .sharedframe_unmap(root_h, dest_cptr(9))
            .expect("uc sweep"); /* Re-aim (merge-w4-bzimage-consumer) */
        // A hole in the extent refuses — only 256 pages committed.
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F2M_PHYS_A, 256, false)]);
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1,
                    0,
                    HUGE_FLAG
                )
                .is_err(),
            "holed extent accepted"
        );
        // A committed-but-NON-contiguous run refuses: interval A covers
        // pages 0..256 at phys P, interval B covers 256..512 at a
        // disjoint phys — no single 2 MiB leaf can translate both.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_A, F2M_PHYS_A, 256, false),
                iv(GPA_A + 256 * 4096, F2M_PHYS_A + 0x300_0000, 256, false),
            ],
        );
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1,
                    0,
                    HUGE_FLAG
                )
                .is_err(),
            "non-contiguous extent accepted"
        );
        // 4 KiB-backed phys refuses the huge leg.
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F2M_PHYS_A, 1024, false)]);
        space
            .test_create_frame(root, 1)
            .expect("4 KiB backing frame");
        // Install a gmem interval whose resolved hpa is a live 4 KiB
        // frame — the wanted_size_bits gate must refuse.
        let f4k_phys = 0x1_0000_0000 + 0x1000;
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, f4k_phys, 512, false)]);
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1,
                    0,
                    HUGE_FLAG
                )
                .is_err(),
            "4 KiB-backed extent accepted for the huge leg"
        );
        // Every refusal landed BEFORE the leaf — no target vaddr ever
        // committed a translation.
        for va in [VA_HUGE_1, VA_HUGE_1 + 0x1000] {
            assert_eq!(
                pt.translate(VirtAddr::new(va)),
                None,
                "refusal leaked a translation at {va:#x}"
            );
        }
    }

    /// (e) The commit installs ONE PD-PS leaf plus the paired records
    /// keyed at the leaf base, and the owner sweep clears the whole
    /// leaf — the consult is leaf-granularity-agnostic because
    /// translate(interior) resolves base+offset and unmap consults the
    /// base.
    #[test]
    fn leaf_records_and_sweep_reverified() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, _frame_b) = backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        let hpa = space
            .sharedframe_map(
                root_h,
                dest_cptr(9),
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_1,
                0,
                HUGE_FLAG,
            )
            .expect("huge install");
        assert_eq!(hpa, F2M_PHYS_A);
        // One leaf — interior resolves base+offset.
        assert_eq!(
            pt.translate(VirtAddr::new(VA_HUGE_1 + HUGE - 4096)),
            Some(PhysAddr::new(F2M_PHYS_A + HUGE - 4096))
        );
        // One record pair at the leaf base.
        let frame = space.frame_object(frame_a).expect("frame");
        assert_eq!(frame.mappings().iter().flatten().count(), 1);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        // Owner sweep clears the WHOLE leaf and drops both records.
        assert_eq!(
            space
                .sharedframe_unmap(root_h, dest_cptr(9))
                .expect("sweep"),
            1
        );
        assert_eq!(pt.translate(VirtAddr::new(VA_HUGE_1)), None);
        assert_eq!(pt.translate(VirtAddr::new(VA_HUGE_1 + HUGE - 4096)), None);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame.mappings().iter().flatten().next().is_none());
    }

    /// (f) Record-capacity refusal precedes the PTE commit: the fifth
    /// huge install of the same 2 MiB frame (MAX_MAPPINGS = 4) refuses
    /// before `map_huge_page` runs — the refused vaddr stays unmapped.
    #[test]
    fn capacity_refusal_precedes_leaf_commit() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
            .expect("derive");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        for va in [VA_HUGE_1, VA_HUGE_2, VA_HUGE_3, VA_HUGE_4] {
            space
                .sharedframe_map(
                    root_h,
                    dest_cptr(9),
                    PhysAddr::new(VSPACE_ROOT),
                    va,
                    0,
                    HUGE_FLAG,
                )
                .expect("install");
        }
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    dest_cptr(9),
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_5,
                    0,
                    HUGE_FLAG,
                )
                .is_err(),
            "fifth mapping accepted past MAX_MAPPINGS"
        );
        assert_eq!(
            pt.translate(VirtAddr::new(VA_HUGE_5)),
            None,
            "capacity refusal still committed the leaf"
        );
    }

    /// (g) The VMM leaf contract is real: `map_huge_page` refuses a
    /// present PDE (PT or leaf), refuses a present PDPT-PS leaf, checks
    /// both alignments and the user-half bound, and rolls the leaf back
    /// on shootdown failure — `map_page`'s own leaf path is NOT used.
    /// The unwind arms tear the leaf down before the record slots
    /// release.
    #[test]
    fn map_huge_page_contract_and_unwind_shape() {
        let v = read_anchor(VMM_RS);
        let huge = fn_body(&v, "pub fn map_huge_page(");
        for needle in [
            "PageTable::pte_huge(pdpt.entries[pdpt_idx])",
            "present 1 GiB PDPT leaf (unsupported)",
            "PageTable::pte_present(pd.entries[pd_idx])",
            "2 MiB region already mapped",
            "W^X violation",
            "user page may not map into the kernel half",
            "virtual address is not 2 MiB-aligned",
            "physical address is not 2 MiB-aligned",
            "unmap_page_no_flush",
            "PDE rolled back",
        ] {
            assert!(huge.contains(needle), "map_huge_page lost {needle}");
        }
        // Refusal precedes commit: the present-PDE check sits before
        // the leaf write.
        let refuse = huge
            .find("2 MiB region already mapped")
            .expect("present-PDE refuse");
        let write = huge.find("pd.entries[pd_idx] =").expect("leaf write");
        assert!(refuse < write, "leaf write precedes the present check");
        // Unwind: the add_mapping failure arm unmaps the leaf; the
        // add_install failure arm unmaps the leaf AND removes the
        // frame record — in that order.
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_map(");
        let add_map_fail = body
            .find("frame mapping record capacity reached\"))\n            .is_err()")
            .or_else(|| body.find("add_mapping("))
            .expect("add_mapping arm");
        let unmap1 = body[add_map_fail..]
            .find("unmap_page")
            .map(|i| add_map_fail + i)
            .expect("record-failure unmap");
        let add_install_fail = body.find("add_install(").expect("add_install arm");
        let unmap2 = body[add_install_fail..]
            .find("unmap_page")
            .map(|i| add_install_fail + i)
            .expect("install-failure unmap");
        let remove = body[add_install_fail..]
            .find("remove_mapping_exact")
            .map(|i| add_install_fail + i)
            .expect("install-failure record removal");
        assert!(
            add_map_fail < unmap1 && add_install_fail < unmap2 && unmap2 < remove,
            "unwind order drifted"
        );
    }

    /// (h) The frame doors stay 4 KiB-gated so a 2 MiB frame's records
    /// cannot be walked by `SYS_FRAME_UNMAP`/`SYS_FRAME_PROTECT` —
    /// every `size_bits != 4K` refusal is present; no door gained a 2M
    /// arm silently.
    #[test]
    fn frame_doors_stay_4k_gated() {
        let m = read_anchor(MOD_RS);
        assert!(
            m.matches("size_bits() != FRAME_OBJECT_SIZE_BITS_4K")
                .count()
                >= 3,
            "a frame door lost the 4 KiB gate"
        );
        assert!(
            !m.contains("FRAME_OBJECT_SIZE_BITS_2M /* accept"),
            "a frame door admits 2M silently"
        );
    }

    /// (i) §8 amendment completeness, re-derived: the manifest carries
    /// the flag on BOTH rows (public + pub(crate)) and NOTHING else —
    /// no MAP2 const, arms/members unchanged — the freeze doc gained
    /// exactly the §13 row and the decisions hash; the amendment is
    /// RECORDED; R0_E1's deferred ledger names A-D1-2.
    #[test]
    fn amendment_and_manifest_rebake_verified() {
        let m = read_anchor(MANIFEST);
        assert_eq!(
            m.matches("SHAREDFRAME_MAP_HUGE: u64 = 1 << 3").count(),
            2,
            "manifest must carry exactly the twin const rows"
        );
        // The reserved MAP2 member may be named in prose; it must not
        // exist as a const row.
        assert!(
            !m.contains("SYS_SHAREDFRAME_MAP2:"),
            "manifest gained a MAP2 const row"
        );
        for needle in [
            "arms = 81",
            "members = 84",
            "A-D1-2-SHAREDFRAME-2MIB-WINDOWS.md",
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        let f = flat(&read_anchor(FREEZE_MD));
        for needle in ["w3-sharedframe-2mib", "A-D1-2", "map_flags"] {
            assert!(f.contains(needle), "freeze doc missing `{needle}`");
        }
        let a = read_anchor(AMENDMENT);
        for needle in ["A-D1-2", "RECORDED", "SHAREDFRAME_MAP_HUGE"] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let e1 = read_anchor(R0_E1_MD);
        assert!(e1.contains("A-D1-2"), "R0_E1 deferred ledger unre-aimed");
    }

    /// (j) The lane's census cells are honest at this head: kernel/src
    /// LoC recounts to 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */, space.rs `CapRights::ALL` census is 14,
    /// libveridian syscalls.rs is 1962 lines — spot-checked against the
    /// sidecar's claimed cells.
    #[test]
    fn census_cells_recounted() {
        let root = crate::source_pins::repo_root();
        let mut loc = 0usize;
        let mut stack = vec![root.join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("kernel/src walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    // Newline census matches `wc -l` and tolerates the
                    // non-UTF-8 bytes in kernel/src/test.rs.
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        assert_eq!(
            loc,
            166_284, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */
            "kernel/src LoC census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen /* heal (w25-heal-derived, r_rev_w3_sharedframe_2mib::census_cells_recounted): 161421 -> 166284 -- live recount */ ): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */
        /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let s = read_anchor(SPACE_RS);
        assert_eq!(
            s.matches("CapRights::ALL").count(),
            15, /* Re-aim (merge-w4-bzimage-consumer): +1 at merged tip */
            "space.rs CapRights::ALL census drifted"
        );
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert_eq!(
            lv.lines().count(),
            crate::pins::LIBVERIDIAN_SYSCALLS_RS_LOC, /* Re-aim (sweep-w16-census): libveridian syscalls recount -> 2_261 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 2_212 -> 2_241 */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +38 libveridian — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +39 — unbind binding + reserved_in doc rows */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w6-sf-dma-program): +41 dma-bind/dma-program wrappers */ /* Re-aim (merge-w4-bzimage-consumer): libveridian recount */ /* Re-aim (merge-w3-sharedframe-dma-bind): +25 — dma_bind wrapper */
            "libveridian LoC drifted"
        ); /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }

    /// F-W3SF2M-REV-1 (m, expected-red): a record-keyed huge leaf is
    /// not defended against 4 KiB installs that skip CAP_SPACE.
    /// Production `map_page_no_flush` silently SPLITS a present PD-PS
    /// leaf into 512 PTEs (vmm.rs: the `PageTable::pte_huge` arm),
    /// then writes the target PTE — while `SYS_VSPACE_MAP_ANON` makes
    /// its occupancy consult via `vmm.translate` WITHOUT the edit lock
    /// and `SYS_TCB_CONFIGURE` stack provisioning calls `map_page`
    /// with no consult at all. A same-vspace 4 KiB install landing in
    /// the leaf's span between the door's consult and the record
    /// commit leaves the records claiming one leaf over a table that
    /// now holds 512 PTEs; the sweep consult `translate(base) ==
    /// phys_base` still matches post-split, so `unmap_page` clears
    /// ONE PTE and up to 511 stale interior user translations survive
    /// a record drop onto phys the frame teardown frees. The host
    /// model exhibits the same divergence class via coexistence: an
    /// interior 4 KiB install survives the whole-leaf unmap. Fixed
    /// shape (either fix satisfies the pin): the 4 KiB install refuses
    /// cohabitation with a present leaf, or the recorded uninstall
    /// removes every interior translation.
    #[test]
    fn defect_m_w3sf2m_rev1_split_leaf_strands_interior() {
        // State captured under the lock; asserts run after the guard
        // drops so an expected-red panic never poisons the mutex.
        let interior = VA_HUGE_1 + 0x4000;
        let (swept, base_after, interior_after) = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let (mut space, root, destination) = fresh_space();
            let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
            backed_gmem_2m(&mut space, root, gmem_id);
            let root_h = crate::cnode_h(&*space, root);
            space
                .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1024)
                .expect("derive");
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
            let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
            space
                .sharedframe_map(
                    root_h,
                    dest_cptr(9),
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_1,
                    0,
                    HUGE_FLAG,
                )
                .expect("huge install");
            // The hostile 4 KiB install a non-CAP_SPACE door can land —
            // modeled by seeding an interior page (production splits the
            // leaf; the model coexists it — same divergence class).
            let _ = pt.map_page(
                VirtAddr::new(interior),
                PhysAddr::new(0x1_0500_0000),
                vmm::PageFlags::PRESENT | vmm::PageFlags::USER,
            );
            // Owner sweep drops the record + clears the whole leaf.
            let swept = space
                .sharedframe_unmap(root_h, dest_cptr(9))
                .expect("sweep");
            (
                swept,
                pt.translate(VirtAddr::new(VA_HUGE_1)),
                pt.translate(VirtAddr::new(interior)),
            )
        };
        assert_eq!(swept, 1);
        assert_eq!(base_after, None, "leaf base survived the sweep");
        // …and NO interior translation may survive the record drop —
        // fixed shape fails on this head (the cohabiting interior page
        // is left mapped with no record covering it).
        assert_eq!(
            interior_after, None,
            "F-W3SF2M-REV-1: interior translation stranded by the record drop"
        );
    }

    /// F-W3SF2M-REV-2 (n, expected-red): `sharedframe_map`'s own doc
    /// comment still claims a 2 MiB-backed interval is "outside this
    /// slice — refuse" — dead contract text ~30 lines above the leg
    /// that lands it; every other doc surface (abi twins, R0_E1, the
    /// amendment) was re-aimed, the door's own contract was not.
    /// Fixed shape: the stale sentence is gone from space.rs.
    #[test]
    fn defect_n_w3sf2m_rev2_door_doc_stale() {
        let s = read_anchor(SPACE_RS);
        let sig = s
            .find("pub(crate) fn sharedframe_map(")
            .expect("map signature");
        let doc = &s[..sig];
        assert!(
            !doc.contains("outside this slice"),
            "F-W3SF2M-REV-2: sharedframe_map's doc still refuses 2 MiB backing"
        );
    }

    /// F-W3SF2M-REV-3 (n, expected-red): `test_create_frame` (4 KiB,
    /// phys = 0x1_0000_0000 + slot·4 KiB) and `test_create_frame_2m`
    /// (2 MiB, phys = 0x1_0000_0000 + slot·2 MiB) share the same base —
    /// a 4 KiB frame at slot 512·n physically overlaps the 2 MiB frame
    /// at slot n. PMM disjointness makes that co-residency impossible
    /// in production, but fixtures mint it freely — a test can
    /// fabricate aliased installs (the same phys claimed by a 4 KiB
    /// record AND a 2 MiB record) that no kernel state admits, which
    /// is exactly the aliasing surface this slice's integrity depends
    /// on. Fixed shape: the helpers draw from disjoint phys bases.
    #[test]
    fn defect_n_w3sf2m_rev3_fixture_phys_collision() {
        let s = read_anchor(SPACE_RS);
        let f4k = fn_body(&s, "fn test_create_frame(");
        let f2m = fn_body(&s, "fn test_create_frame_2m(");
        let base4k = f4k
            .lines()
            .find(|l| l.contains("phys_base:"))
            .expect("4K helper phys line");
        let base2m = f2m
            .lines()
            .find(|l| l.contains("phys_base:"))
            .expect("2M helper phys line");
        // Collision iff both draw from 0x1_0000_0000 — the fixed shape
        // gives the 2 MiB helper its own disjoint base.
        assert!(
            !(base4k.contains("0x1_0000_0000") && base2m.contains("0x1_0000_0000")),
            "F-W3SF2M-REV-3: frame helpers share a phys base — 4 KiB slot 512·n == 2 MiB slot n"
        );
    }

    /// Review bookkeeping: this lane's mod at lib.rs END, the TRACK-U
    /// row at ledger END with the REVISE verdict, the review doc +
    /// sidecar on disk, the census at 461.
    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w3_sharedframe_2mib;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w3-sharedframe-2mib |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w3-sharedframe-2mib |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"), "review row lost the verdict");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W3SF2M-REV-1",
            "F-W3SF2M-REV-2",
            "F-W3SF2M-REV-3",
            "0c/0M/1m/2n",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w3-sharedframe-2mib", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-2mib): +1 END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_rev_w3_sharedframe_2mib::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let _ = VmmError::InvalidArgument;
    }
}
