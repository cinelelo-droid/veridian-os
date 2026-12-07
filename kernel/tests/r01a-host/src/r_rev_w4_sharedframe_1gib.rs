//! Independent review pins for `w4-sharedframe-1gib` @fdb9a8c7 (PR #56)
//! — a hostile pass over A-D1-5: the door-scoped `SHAREDFRAME_MAP_1G`
//! (bit 4, deliberately outside `FRAME_MAP_KNOWN_BITS`, mutually
//! exclusive with bit 3), the 262144-page contiguity re-resolve through
//! the bound gmem's non-UC interval table, the `map_gigantic_page`
//! PDPT-PS leaf commit plus the paired `FrameMapping`/`SharedInstall`
//! records under one CAP_SPACE hold, the record-failure unwind, the
//! leaf-granularity-agnostic sweep / unmap / teardown consults, and the
//! §8 amendment + manifest rebake.
//! Verified-good pins re-derive each claim at source level (both ABI
//! twins, the dispatch arm, the VMM leaf contract, the unconditional
//! PDPT-PS split refusal) and at host-model level (refusal shape,
//! record pairing, sweep semantics, leaf collisions). Five `defect_*`
//! pins assert the FIXED shapes of the residual findings —
//! F-W4SF1G-REV-1 (a bound-domain install plants
//! `DmaMapping{iova=gpa, len=4096}` and overlap-probes only the
//! candidate's first page — a bound 1 GiB install records a 4 KiB
//! claim while the leaf makes the whole span DMA-translatable, and an
//! interior `SYS_DMA_MAP` can double-claim territory the ledger's
//! non-overlap invariant cannot see), F-W4SF1G-REV-2
//! (`sharedframe_derive`'s coverage-loop comment still reads "Bounded:
//! ≤1024 pages" after the bound lifted to 524288 — dead contract text),
//! F-W4SF1G-REV-3 (the lane's manifest/freeze/sidecar census cells say
//! `arms = 81` while the manifest's own header at this head says `82`
//! — copied verbatim from the w3 row where it was honest at w3's head),
//! F-W4SF1G-REV-4 (the gigantic leg is production-latent — no served
//! door commits non-UC coverage from a >4 KiB frame, so the
//! `size_bits == 30` backing gate is unsatisfiable today; undisclosed
//! in the lane doc/amendment) and F-W4SF1G-REV-5 (the lane sidecar's
//! `--- verbatim tails ---` section is empty — the claimed gate
//! evidence was never appended) — and stay red on this head until
//! correctives land.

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
    const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-5-SHAREDFRAME-1GIB-LEAVES.md";
    const R0_E1_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W4_SHAREDFRAME_1GIB.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w4-sharedframe-1gib.cmd.txt";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w4_sharedframe_1gib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W4_SHAREDFRAME_1GIB.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w4-sharedframe-1gib.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const GIG: u64 = 0x4000_0000;

    /// W1: a 524288-page (2 GiB) window at 1 GiB-aligned GPA_A whose
    /// interval table the tests control — two adjacent live 1 GiB
    /// frames cover its whole span contiguously.
    const GPA_A: u64 = 0x4000_0000;
    const F1G_SLOT_A: usize = 3;
    const F1G_SLOT_B: usize = 4;
    const F1G_PHYS_A: u64 = 0x4_0000_0000 + (F1G_SLOT_A as u64) * GIG;

    /// Extra 1 GiB-aligned install vaddrs for the capacity pin.
    const VA_1G_A: u64 = 0x4000_0000;
    const VA_1G_B: u64 = 0x8000_0000;
    const VA_1G_C: u64 = 0xC000_0000;
    const VA_1G_D: u64 = 0x1_0000_0000;
    const VA_1G_E: u64 = 0x1_4000_0000;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const GIG_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_1G;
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

    /// Two adjacent live 1 GiB frames committed as one contiguous
    /// 524288-page interval at GPA_A — W1's whole span is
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

    /// (a) TRACK-U `| ` census on THIS branch: 473 rows (472 at the
    /// feat head + this review lane's END row) — the census cell is
    /// honest.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +corr END row over their head */ /* Re-aim (corr-w4-sharedframe-1gib): +1 corr END row */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_rev_w4_sharedframe_1gib::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last.starts_with("| rev-w4-sharedframe-1gib |") || successor_admits(last),
            "own row not at ledger END: {last}"
        );
    }

    /// (b) Bit-4 door-scoping, re-derived: the flag is a twin const at
    /// `1 << 4` on BOTH ABI files, deliberately outside
    /// `FRAME_MAP_KNOWN_BITS` (still `WRITE|EXEC|WC`), the door's own
    /// alphabet admits `KNOWN|HUGE|1G` with 3+4 mutually exclusive,
    /// and every sibling flag door still refuses bit 4:
    /// `SYS_VSPACE_MAP_FRAME`, `SYS_VSPACE_MAP_ANON`,
    /// `decode_frame_page_flags`, and `SYS_SHAREDFRAME_PROTECT`'s
    /// `new_flags` gate all run `!FRAME_MAP_KNOWN_BITS`. Verified at
    /// source AND in-model (bit3|bit4 refuses, bit 5 still refuses).
    #[test]
    fn bit4_door_scoped_and_siblings_refuse() {
        let shared = read_anchor(SHARED_ABI_RS);
        let kern = read_anchor(ABI_RS);
        assert!(
            shared.contains("SHAREDFRAME_MAP_1G") && kern.contains("SHAREDFRAME_MAP_1G"),
            "SHAREDFRAME_MAP_1G missing a twin"
        );
        for needle in [
            "SHAREDFRAME_MAP_1G: u64 = 1 << 4",
            "FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC",
        ] {
            assert!(kern.contains(needle), "kernel abi lost `{needle}`");
        }
        assert!(
            shared.contains("SHAREDFRAME_MAP_1G: u64 = 1 << 4"),
            "shared abi lost the public const row"
        );
        // The door's alphabet: KNOWN | HUGE | 1G, mutually exclusive.
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_map(");
        for needle in [
            "crate::syscall::SHAREDFRAME_MAP_HUGE",
            "crate::syscall::SHAREDFRAME_MAP_1G",
            "huge && gigantic",
            "mutually exclusive",
        ] {
            assert!(body.contains(needle), "door alphabet lost `{needle}`");
        }
        // Sibling doors keep refusing bit 4 — none gained a bit-4 arm.
        let m = read_anchor(MOD_RS);
        assert!(
            m.matches("map_flags & !FRAME_MAP_KNOWN_BITS").count() >= 2,
            "a sibling door lost the unknown-bits refusal"
        );
        let h = read_anchor(HELPERS_RS);
        assert!(
            h.contains("map_flags & !FRAME_MAP_KNOWN_BITS"),
            "decode_frame_page_flags lost the refusal"
        );
        assert!(
            s.contains("new_flags & !crate::syscall::FRAME_MAP_KNOWN_BITS"),
            "sharedframe_protect's new_flags gate lost the refusal"
        );
        // In-model: bit3|bit4 refuses; bit 5 (outside the alphabet)
        // still refuses.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        for flags in [GIG_FLAG | HUGE_FLAG, GIG_FLAG | (1 << 5)] {
            assert!(
                space
                    .sharedframe_map(
                        root_h,
                        sf_cptr,
                        PhysAddr::new(VSPACE_ROOT),
                        VA_1G_A,
                        0,
                        flags
                    )
                    .is_err(),
                "map_flags {flags:#x} accepted"
            );
        }
    }

    /// (c) The gigantic leg's refusal set re-derived independently —
    /// misaligned window position, misaligned vaddr, extent overflow,
    /// hole, UC interval, non-contiguous run, and a wrong frame class
    /// all refuse BEFORE the leaf commits (the target vaddr stays
    /// unmapped in every refusal).
    #[test]
    fn gigantic_install_refusals_are_pre_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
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
                    VA_1G_A,
                    1,
                    GIG_FLAG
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
                    VA_1G_A + 0x1000,
                    0,
                    GIG_FLAG
                )
                .is_err(),
            "misaligned vaddr accepted"
        );
        // Extent past the window end: page_index 262145 on a 524288-page
        // window leaves only 262143 pages — the leaf would poke out
        // (262144 itself is a legal interior leaf position — the
        // "two-leaf window" the lifted bound serves).
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G_A,
                    262145,
                    GIG_FLAG
                )
                .is_err(),
            "out-of-window extent accepted"
        );
        // Re-aim (merge-w5-sharedframe-uc-iomem): A-D1-7 class-blind — a
        // uniformly UC-backed 1 GiB extent over a live 1 GiB object
        // installs as a UC leaf; only a class seam mid-extent refuses.
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F1G_PHYS_A, 524288, true)]);
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G_B,
                    0,
                    GIG_FLAG
                )
                .is_ok(),
            "uniform UC-backed extent refused"
        );
        // A hole in the extent refuses — only the first HALF of the
        // leaf's 262144-page span is committed; the per-page
        // re-resolve walks into the hole at page 131072.
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F1G_PHYS_A, 131072, false)]);
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G_A,
                    0,
                    GIG_FLAG
                )
                .is_err(),
            "holed extent accepted"
        );
        // A committed-but-NON-contiguous run refuses: interval A covers
        // the first half at phys P, interval B the second half at a
        // disjoint phys — no single 1 GiB leaf can translate both.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[
                iv(GPA_A, F1G_PHYS_A, 131072, false),
                iv(
                    GPA_A + 131072 * 4096,
                    F1G_PHYS_A + 0x300_0000,
                    131072,
                    false,
                ),
            ],
        );
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G_A,
                    0,
                    GIG_FLAG
                )
                .is_err(),
            "non-contiguous extent accepted"
        );
        // Wrong frame class refuses: a contiguous interval whose hpa
        // is a live 2 MiB frame's phys_base never satisfies the
        // wanted_size_bits == 30 gate.
        let f2m_phys = 0x2_0000_0000 + 5 * 0x20_0000;
        space
            .test_create_frame_2m(root, 5)
            .expect("2 MiB backing frame");
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, f2m_phys, 262144, false)]);
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G_A,
                    0,
                    GIG_FLAG
                )
                .is_err(),
            "2 MiB-backed extent accepted for the gigantic leg"
        );
        // A contiguous extent with NO live frame object at its base
        // refuses the same way.
        rebuild_intervals(
            &mut space,
            gmem_id,
            &[iv(GPA_A, 0x1_8000_0000, 262144, false)],
        );
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G_A,
                    0,
                    GIG_FLAG
                )
                .is_err(),
            "frame-less extent accepted for the gigantic leg"
        );
        // Every refusal landed BEFORE the leaf — no target vaddr ever
        // committed a translation.
        for va in [VA_1G_A, VA_1G_A + 0x1000] {
            assert_eq!(
                pt.translate(VirtAddr::new(va)),
                None,
                "refusal leaked a translation at {va:#x}"
            );
        }
    }

    /// (d) The commit installs ONE PDPT-PS leaf plus the paired records
    /// keyed at the leaf base, and the owner sweep clears the whole
    /// leaf — the consult is leaf-granularity-agnostic because
    /// translate(interior) resolves base+offset and unmap consults the
    /// base. A second gigantic install at the leaf base refuses on the
    /// occupancy consult.
    #[test]
    fn leaf_records_and_sweep_reverified() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, _frame_b) = backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));

        let hpa = space
            .sharedframe_map(
                root_h,
                dest_cptr(9),
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_A,
                0,
                GIG_FLAG,
            )
            .expect("gigantic install");
        assert_eq!(hpa, F1G_PHYS_A);
        // One leaf — interior resolves base+offset.
        assert_eq!(
            pt.translate(VirtAddr::new(VA_1G_A + 0x12345)),
            Some(PhysAddr::new(F1G_PHYS_A + 0x12345))
        );
        assert_eq!(
            pt.translate(VirtAddr::new(VA_1G_A + GIG - 4096)),
            Some(PhysAddr::new(F1G_PHYS_A + GIG - 4096))
        );
        // One record pair at the leaf base.
        let frame = space.frame_object(frame_a).expect("frame");
        assert_eq!(frame.mappings().iter().flatten().count(), 1);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
        // Leaf collision: a second gigantic install at the same base
        // refuses on the door's occupancy consult.
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    dest_cptr(9),
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G_A,
                    0,
                    GIG_FLAG,
                )
                .is_err(),
            "gigantic leaf collision accepted"
        );
        // Owner sweep clears the WHOLE leaf and drops both records.
        assert_eq!(
            space
                .sharedframe_unmap(root_h, dest_cptr(9))
                .expect("sweep"),
            1
        );
        assert_eq!(pt.translate(VirtAddr::new(VA_1G_A)), None);
        assert_eq!(pt.translate(VirtAddr::new(VA_1G_A + GIG - 4096)), None);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame.mappings().iter().flatten().next().is_none());
    }

    /// (e) Record-capacity refusal precedes the leaf commit: the fifth
    /// gigantic install of the same 1 GiB frame (MAX_MAPPINGS = 4)
    /// refuses before `map_gigantic_page` runs — the refused vaddr
    /// stays unmapped.
    #[test]
    fn capacity_refusal_precedes_leaf_commit() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        for va in [VA_1G_A, VA_1G_B, VA_1G_C, VA_1G_D] {
            space
                .sharedframe_map(
                    root_h,
                    dest_cptr(9),
                    PhysAddr::new(VSPACE_ROOT),
                    va,
                    0,
                    GIG_FLAG,
                )
                .expect("install");
        }
        assert!(
            space
                .sharedframe_map(
                    root_h,
                    dest_cptr(9),
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G_E,
                    0,
                    GIG_FLAG,
                )
                .is_err(),
            "fifth mapping accepted past MAX_MAPPINGS"
        );
        assert_eq!(
            pt.translate(VirtAddr::new(VA_1G_E)),
            None,
            "capacity refusal still committed the leaf"
        );
    }

    /// (f) The VMM leaf contract is real: `map_gigantic_page` refuses a
    /// present PDPTE (PD holding any translation in the span, or a
    /// prior gigantic leaf), checks both alignments and the user-half
    /// bound, panics on W^X, and rolls the leaf back on shootdown
    /// failure. The refusal sits before the leaf write; the door's
    /// unwind arms tear the leaf down before the record slots release
    /// (the bound-domain arm drops the domain row between unmap and
    /// the frame-record removal).
    #[test]
    fn map_gigantic_page_contract_and_unwind_shape() {
        let v = read_anchor(VMM_RS);
        let gig = fn_body(&v, "pub fn map_gigantic_page(");
        for needle in [
            "PageTable::pte_present(pdpt.entries[pdpt_idx])",
            "1 GiB region already mapped",
            "W^X violation",
            "user page may not map into the kernel half",
            "virtual address is not 1 GiB-aligned",
            "physical address is not 1 GiB-aligned",
            "PAGE_TABLE_EDIT_LOCK",
            "unmap_page_no_flush",
            "PDPTE rolled back",
        ] {
            assert!(gig.contains(needle), "map_gigantic_page lost {needle}");
        }
        // Refusal precedes commit: the present-PDPTE check sits before
        // the leaf write.
        let refuse = gig
            .find("1 GiB region already mapped")
            .expect("present-PDPTE refuse");
        let write = gig.find("pdpt.entries[pdpt_idx] =").expect("leaf write");
        assert!(refuse < write, "leaf write precedes the present check");
        // Unwind: the add_mapping failure arm unmaps the leaf; the
        // bound-domain plant arm unmaps AND removes the frame record;
        // the add_install failure arm unmaps, drops the domain row,
        // then removes the frame record — in that order.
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
        let plant_fail = body.find("if !planted").expect("domain plant arm");
        let unmap_plant = body[plant_fail..]
            .find("unmap_page")
            .map(|i| plant_fail + i)
            .expect("plant-failure unmap");
        let remove_plant = body[plant_fail..]
            .find("remove_mapping_exact")
            .map(|i| plant_fail + i)
            .expect("plant-failure record removal");
        let add_install_fail = body.find("add_install(").expect("add_install arm");
        let unmap2 = body[add_install_fail..]
            .find("unmap_page")
            .map(|i| add_install_fail + i)
            .expect("install-failure unmap");
        let drop_dma = body[add_install_fail..]
            .find("drop_shared_dma_record")
            .map(|i| add_install_fail + i)
            .expect("install-failure dma drop");
        let remove = body[add_install_fail..]
            .find("remove_mapping_exact")
            .map(|i| add_install_fail + i)
            .expect("install-failure record removal");
        assert!(
            add_map_fail < unmap1
                && unmap_plant < remove_plant
                && add_install_fail < unmap2
                && unmap2 < drop_dma
                && drop_dma < remove,
            "unwind order drifted"
        );
    }

    /// (g) F-W3SF2M-REV-1 class check — the 2mib wedge is NOT
    /// replicated at 1 GiB: `map_page_no_flush`'s F-MM-1-3 arm refuses
    /// a present PDPT-PS leaf UNCONDITIONALLY (a PDPT leaf has no PD
    /// to split into — no kernel-half carve-out like the PD-PS arm's),
    /// `map_huge_page` carries the verbatim arm, and the host model
    /// refuses an interior 4 KiB install the same way.
    #[test]
    fn pdpt_ps_split_wedge_closed() {
        let v = read_anchor(VMM_RS);
        for sig in ["pub fn map_page_no_flush(", "pub fn map_huge_page("] {
            let body = fn_body(&v, sig);
            let needle = "present 1 GiB PDPT leaf";
            let arm = body
                .find(needle)
                .unwrap_or_else(|| panic!("{sig} lost the PDPT-PS refusal"));
            // The arm must be unconditional — scan the ~250 bytes
            // immediately before the needle (the `if` arm head) for a
            // user-half carve-out like the PD-PS arm's.
            let ctx = &body[arm.saturating_sub(250)..arm];
            assert!(
                !ctx.contains("pml4_index() < 256"),
                "{sig} gained a kernel-half split carve-out for PDPT-PS"
            );
        }
        // In-model: a 4 KiB install interior to a live gigantic leaf
        // refuses — the records' one-leaf claim can never desync.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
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
        let interior = VA_1G_A + 0x4000;
        assert!(
            pt.map_page(
                VirtAddr::new(interior),
                PhysAddr::new(0x1_0500_0000),
                vmm::PageFlags::PRESENT | vmm::PageFlags::USER,
            )
            .is_err(),
            "interior 4 KiB install landed inside a live PDPT-PS leaf"
        );
        // The leaf is undisturbed — interior still resolves into it.
        assert_eq!(
            pt.translate(VirtAddr::new(interior)),
            Some(PhysAddr::new(F1G_PHYS_A + 0x4000))
        );
    }

    /// (h) The frame doors stay 4 KiB-gated so a 1 GiB frame's records
    /// cannot be walked by `SYS_FRAME_UNMAP`/`SYS_FRAME_PROTECT` —
    /// every `size_bits != 4K` refusal is present — while the retype
    /// Frame arm honestly admits `size_bits` 30 and the
    /// `test_create_frame_1g` fixture draws from a base disjoint from
    /// both existing helpers' reachable ranges.
    #[test]
    fn frame_doors_gated_retype_and_fixtures() {
        let m = read_anchor(MOD_RS);
        assert!(
            m.matches("size_bits() != FRAME_OBJECT_SIZE_BITS_4K")
                .count()
                >= 3,
            "a frame door lost the 4 KiB gate"
        );
        let s = read_anchor(SPACE_RS);
        assert!(
            s.contains("Frame retype expects size_bits 12, 21 or 30"),
            "the Frame retype arm does not name the 1G class"
        );
        assert!(
            s.contains("FRAME_OBJECT_SIZE_BITS_1G"),
            "space.rs lost the 1G size-bits reference"
        );
        // Fixture disjointness (F-W3SF2M-REV-3 class): the three frame
        // helpers draw from bases whose reachable slot ranges never
        // collide — 4 KiB tops out at 0x1e+4096·4KiB < 0x2e, 2 MiB tops
        // out at 0x2e+4095·2MiB = 0x3FFE00000 < 0x4e.
        let f4k = fn_body(&s, "fn test_create_frame(");
        let f2m = fn_body(&s, "fn test_create_frame_2m(");
        let f1g = fn_body(&s, "fn test_create_frame_1g(");
        for (name, body, base) in [
            ("4K", f4k, "0x1_0000_0000"),
            ("2M", f2m, "0x2_0000_0000"),
            ("1G", f1g, "0x4_0000_0000"),
        ] {
            assert!(
                body.contains(base),
                "test_create_frame_{name} lost its disjoint phys base {base}"
            );
        }
    }

    /// (i) §8 amendment completeness, re-derived: the manifest carries
    /// the flag on BOTH rows (public + pub(crate)) plus the
    /// `FRAME_OBJECT_SIZE_BITS_1G`/`FRAME_1G_SIZE_BITS` `30` rows and
    /// the amendment doc-hash — and NOTHING else: no MAP2 const, no
    /// dispatch drift (header `arms = 82`, `members = 84`); the freeze
    /// doc gained exactly the §13 row; the amendment is RECORDED;
    /// R0_E1's deferred ledger names A-D1-5 and the Frame alphabet
    /// reads `12, 21, 30`.
    #[test]
    fn amendment_and_manifest_rebake_verified() {
        let m = read_anchor(MANIFEST);
        assert_eq!(
            m.matches("SHAREDFRAME_MAP_1G: u64 = 1 << 4").count(),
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
            "FRAME_OBJECT_SIZE_BITS_1G",
            "FRAME_1G_SIZE_BITS",
            "arms = 82",
            "members = 84",
            "A-D1-5-SHAREDFRAME-1GIB-LEAVES.md sha256:6ee79f90ac4bc023", /* Re-aim (corr-w4-sharedframe-1gib): F-3/F-4 corrections + disclosures rebaked the decision file */
        ] {
            assert!(m.contains(needle), "manifest missing `{needle}`");
        }
        let f = flat(&read_anchor(FREEZE_MD));
        for needle in [
            "w4-sharedframe-1gib",
            "A-D1-5",
            "SHAREDFRAME_MAP_1G",
            "map_flags",
        ] {
            assert!(f.contains(needle), "freeze doc missing `{needle}`");
        }
        let a = read_anchor(AMENDMENT);
        for needle in ["A-D1-5", "RECORDED", "SHAREDFRAME_MAP_1G"] {
            assert!(a.contains(needle), "amendment missing `{needle}`");
        }
        let e1 = read_anchor(R0_E1_MD);
        assert!(e1.contains("A-D1-5"), "R0_E1 deferred ledger unre-aimed");
        assert!(
            e1.contains("12, 21, 30"),
            "R0_E1 Frame retype alphabet unre-aimed"
        );
    }

    /// (j) The lane's census cells are honest at this head: kernel/src
    /// LoC recounts to 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip *//* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w5-rights-narrowing): live recount at merged tip */ /* Re-aim (w5-sharedframe-rights-narrowing): +301 kernel/src LoC — A-D1-8 narrowing arm + bound ledger */ /* Re-aim (merge-w4-sharedframe-1gib): +37 scheduler.rs rode in at merged tip */, space.rs `CapRights::ALL` census is 15,
    /// libveridian syscalls.rs is 2_097 /* Re-aim (merge-corr-w8-dma-bind-widen): +38 libveridian — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +39 — unbind binding + reserved_in doc rows */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w6-sf-dma-program): +41 dma-bind/dma-program wrappers */ lines — spot-checked against the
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
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (merge-w5-rights-narrowing): live recount at merged tip */ /* Re-aim (w5-sharedframe-rights-narrowing): +301 kernel/src LoC — A-D1-8 narrowing arm + bound ledger */ /* Re-aim (merge-w4-sharedframe-1gib): +37 scheduler.rs rode in at merged tip */
            "kernel/src LoC census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen /* heal (w25-heal-derived, r_rev_w4_sharedframe_1gib::census_cells_recounted): 161421 -> 166284 -- live recount */ ): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */
        /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let s = read_anchor(SPACE_RS);
        assert_eq!(
            s.matches("CapRights::ALL").count(),
            15,
            "space.rs CapRights::ALL census drifted"
        );
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert_eq!(
            lv.lines().count(),
            crate::pins::LIBVERIDIAN_SYSCALLS_RS_LOC, /* Re-aim (sweep-w16-census): libveridian syscalls recount -> 2_261 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 2_212 -> 2_241 */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +38 libveridian — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +39 — unbind binding + reserved_in doc rows */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w6-sf-dma-program): +41 wrappers */
            "libveridian LoC drifted"
        ); /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }

    /// F-W4SF1G-REV-1 (n, expected-red): a bound-domain install plants
    /// a 4 KiB-shaped `DmaMapping` (`len: 4096`) and overlap-probes
    /// only `gpa + 4096` — the ledger records one page of a 1 GiB
    /// leaf's DMA-visible span, and its non-overlap invariant cannot
    /// see interior `SYS_DMA_MAP` claims inside the leaf (a stale
    /// claim keyed to a different frame survives the install's own
    /// release — bookkeeping divergence, fail-closed). Inherited from
    /// A-D1-2's 2 MiB leg; the lane extends it to 1 GiB without
    /// re-scoping. Fixed shape: the planted row sizes to the leaf
    /// extent and the overlap probe covers it.
    #[test]
    fn defect_n_w4sf1g_rev1_dma_claim_undercovers_leaf() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_map(");
        let plant = body
            .find("let mapping = crate::dma_domain::DmaMapping {")
            .expect("dma plant");
        let lit: String = body[plant..].chars().take(400).collect();
        assert!(
            !lit.contains("len: 4096"),
            "F-W4SF1G-REV-1: bound-domain claim row still 4 KiB-shaped for leaf installs"
        );
        assert!(
            !body.contains("m.iova < gpa + 4096"),
            "F-W4SF1G-REV-1: bound-domain overlap probe still covers only the first page"
        );
    }

    /// F-W4SF1G-REV-2 (n, expected-red): `sharedframe_derive`'s
    /// coverage-loop comment still reads "Bounded: ≤1024 pages ×
    /// interval count" — dead bound text after `SHAREDFRAME_MAX_PAGES`
    /// lifted `1024 → 524288` in this lane (the same class as
    /// F-W3SF2M-REV-2, one function up). Fixed shape: the stale bound
    /// is gone from space.rs.
    #[test]
    fn defect_n_w4sf1g_rev2_derive_bound_doc_stale() {
        let s = read_anchor(SPACE_RS);
        assert!(
            !s.contains("Bounded: ≤1024 pages"),
            "F-W4SF1G-REV-2: sharedframe_derive's coverage-loop bound comment unre-aimed"
        );
    }

    /// F-W4SF1G-REV-3 (n, expected-red): the lane's own census cell is
    /// stale — its manifest row, freeze §13 row and sidecar all claim
    /// "arms = 81"/"81/84" while the manifest's authoritative header at
    /// this head is `arms = 82` (integrator re-aim 674c456a bumped it
    /// when the dma-bind lane armed row 79 — before this lane's base).
    /// The clause was copied verbatim from the w3 row where `81` was
    /// honest at w3's head. Fixed shape: every w4 lane surface names
    /// the live dispatch census.
    #[test]
    fn defect_n_w4sf1g_rev3_manifest_arms_cell() {
        let m = read_anchor(MANIFEST);
        let row = m
            .lines()
            .find(|l| l.starts_with("w4-sharedframe-1gib"))
            .expect("w4 manifest row");
        assert!(
            !row.contains("arms = 81") && row.contains("arms = 82"),
            "F-W4SF1G-REV-3: w4 manifest row quotes the stale arms=81 cell"
        );
        let f = read_anchor(FREEZE_MD);
        let frow = f
            .lines()
            .find(|l| l.starts_with("| w4-sharedframe-1gib"))
            .expect("w4 freeze row");
        assert!(
            !frow.contains("arms = 81") && frow.contains("arms = 82"),
            "F-W4SF1G-REV-3: w4 freeze row quotes the stale arms=81 cell"
        );
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("81/84"),
            "F-W4SF1G-REV-3: lane sidecar quotes the stale 81/84 census"
        );
    }

    /// F-W4SF1G-REV-4 (n, expected-red): the gigantic leg's backing
    /// gate is unsatisfiable through served doors — every commit path
    /// into `gmem.mappings` is 4 KiB-granular (`gmem_map` plants
    /// `map_4k`, `gmem_map_range` refuses `size_bits != 4K` per slot,
    /// `map_iomem` commits UC intervals the resolver skips), so
    /// `resolve(gpa)` can never return a live 1 GiB frame's
    /// `phys_base` in production. The leg is honest machinery but
    /// production-latent; neither the lane doc nor the amendment
    /// discloses it. Fixed shape: the docs name the latency.
    #[test]
    fn defect_n_w4sf1g_rev4_production_latency_undisclosed() {
        let doc = read_anchor(LANE_DOC);
        let amend = read_anchor(AMENDMENT);
        assert!(
            format!("{doc}{amend}").contains("latent"),
            "F-W4SF1G-REV-4: production latency still undisclosed in lane doc + amendment"
        );
    }

    /// F-W4SF1G-REV-5 (n, expected-red): the lane sidecar ends at
    /// `--- verbatim tails ---` with nothing appended — the commit
    /// message claims host suite / abi-freeze / cargo check results
    /// but the evidence ledger records none of the verbatim output
    /// every prior lane's sidecar carries. (The results are real —
    /// this review re-ran all three gates at the same head; the
    /// evidence is missing, not fabricated.) Fixed shape: a non-empty
    /// tails section containing gate output.
    #[test]
    fn defect_n_w4sf1g_rev5_sidecar_tails_empty() {
        let s = read_anchor(LANE_SIDECAR);
        let tails = s
            .split("--- verbatim tails ---")
            .nth(1)
            .expect("tails marker");
        assert!(
            tails.contains("test result:") && tails.contains("PASS"),
            "F-W4SF1G-REV-5: lane sidecar's verbatim tails section is empty"
        );
    }

    /// Review bookkeeping: this lane's mod at lib.rs END, the TRACK-U
    /// row at ledger END with the REVISE verdict, the review doc +
    /// sidecar on disk, the census at 473.
    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w4_sharedframe_1gib;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w4-sharedframe-1gib |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w4-sharedframe-1gib |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"), "review row lost the verdict");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W4SF1G-REV-1",
            "F-W4SF1G-REV-2",
            "F-W4SF1G-REV-3",
            "F-W4SF1G-REV-4",
            "F-W4SF1G-REV-5",
            "0c/0M/0m/5n",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w4-sharedframe-1gib", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +corr END row over their head */ /* Re-aim (corr-w4-sharedframe-1gib): +1 corr END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_rev_w4_sharedframe_1gib::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let _ = VmmError::InvalidArgument;
    }
}
