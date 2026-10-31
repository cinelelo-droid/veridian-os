//! Independent review pins for `w5-sharedframe-rights-narrowing` (PR #74)
//! — a hostile pass over A-D1-8's claimed semantics: `SYS_SHAREDFRAME_PROTECT`
//! scoping the window chain (target + every live descendant demote together,
//! `m.map_flags & new_flags` demote-only), the `SharedNarrowBound` ledger
//! (generation-exact owner key, evicts on window free,
//! `MAX_SHARED_NARROWED_BOUNDS = 256`, records-first, persists past teardown),
//! `SYS_SHAREDFRAME_MAP` consulting the chain-minimum effective bound so a
//! demotion cannot be re-widened via unmap+remap, child derive, or narrower
//! mint, and `cap.rights` never written → zero wire drift.
//!
//! Verified-good pins re-derive each claim at source level (descendant
//! fixpoint, records-first bound write, generation-exact consult, id-wide
//! free eviction, fail-closed capacity, `&mut self` serialization) and at
//! host-model level (the 4 KiB remap refusal + bound persistence across
//! unmap — the mechanism as claimed where it holds). Two `defect_*` pins
//! assert the FIXED shapes of the findings — F-W5RN-REV-1 (the bound
//! consult keys on the leaf BASE gpa only: `gpa = sf.gpa_base() +
//! page_index * 4096` at space.rs:7349 feeds one
//! `sharedframe_effective_bound(sf_id, gpa)` call at space.rs:7359, so a
//! `SharedNarrowBound` at an interior page of a requested huge/1 GiB
//! extent is never consulted — demotion re-widened via unmap+remap, the
//! verbatim path the lane claims closed) and F-W5RN-REV-2 (protect
//! selection is `m.gpa == gpa_base` page-exact at space.rs:8182 — a leaf
//! install covering the named page is never selected: leaf-only interior
//! protect refuses "window page has no installed translations" despite a
//! live translation, and leaf+4 KiB coexistence demotes only the 4 KiB
//! side while `bound[P]` records — silent defeat; the corrective already
//! merged on integration via the protect-leaf interval coverage, so the
//! pin greens on re-aim) — and stay red on this head until correctives
//! land.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{Capability, CapRights, CapType};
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
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const LANE_DOC: &str = "docs/tracku/W5_SHAREDFRAME_RIGHTS_NARROWING.md";
    const LANE_SIDECAR: &str =
        "kernel/logs/solo-integration/w5-sharedframe-rights-narrowing.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W5_SHAREDFRAME_RIGHTS_NARROWING.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/rev-w5-rights-narrowing.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const VSPACE_ROOT2: u64 = 0x0308_0000;

    /// W_2M: a 1024-page window at GPA_D over one contiguous 4 MiB hpa
    /// run — two leaf positions; the interior bound lives at page 300.
    const GPA_D: u64 = 0x100_0000;
    /// W_1G: a 262144-page window at GPA_A over one live 1 GiB frame.
    const GPA_A: u64 = 0x4000_0000;
    const GIG: u64 = 0x4000_0000;
    const VA_HUGE_A: u64 = 0x0000_0200_0000;
    const VA_4K_X: u64 = 0x0000_0300_0000;
    const VA_4K_Y: u64 = 0x0000_0300_1000;
    const VA_1G_A: u64 = 0x0000_4000_0000;

    const F4K_SLOT: usize = 1;
    const F1G_SLOT_A: usize = 3;
    const F2M_SLOT_A: usize = 5;
    const F2M_SLOT_B: usize = 6;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;
    const F2M_PHYS_A: u64 = 0x2_0000_0000 + (F2M_SLOT_A as u64) * 0x20_0000;
    const F1G_PHYS_A: u64 = 0x4_0000_0000 + (F1G_SLOT_A as u64) * GIG;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const GIG_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_1G;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

    /// Model PTE flag words: PRESENT|USER|NO_EXECUTE(+WRITABLE) and the
    /// leaf bit.
    const PTE_PS: u64 = 1 << 7;
    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);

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

    fn pte_flags(vspace_root: u64, va: u64) -> Option<u64> {
        vmm::TRANSLATION_FLAGS
            .lock()
            .get(&(vspace_root, va))
            .copied()
    }

    /// (a) TRACK-U `| ` census on THIS branch: 491 rows (490 at the
    /// feat head + this review lane's END row). Prior lanes' census
    /// cells asserting 490 are integrator-owned expected-red.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert_eq!(rows, 576 /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w5-rights-narrowing): +1 corr END row */, /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (expected 490 lane + 1 review END row)"
        );
        let last = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last.starts_with("| rev-w5-sharedframe-rights-narrowing |")
                || successor_admits(last),
            "own row not at ledger END: {last}"
        );
    }

    /// (b) Chain-scope + ledger source anchors — every claim re-derived
    /// in the door bodies: the descendant fixpoint admits only live
    /// generation-exact parents; the demote-only gate precedes all
    /// commits; the bound write is records-first and fail-closed; the
    /// free path evicts id-wide; the map consult is chain-minimum.
    #[test]
    fn chain_and_ledger_source_anchors() {
        let s = read_anchor(SPACE_RS);

        let desc = flat(fn_body(&s, "fn sharedframe_descendants("));
        for needle in [
            ".parent()",
            "p==root||descendants.iter().any(|h|*h==p)",
            "id==root.id",
        ] {
            assert!(desc.contains(needle), "descendants fixpoint lost `{needle}`");
        }

        let eff = flat(fn_body(&s, "fn sharedframe_effective_bound("));
        for needle in [
            "FRAME_MAP_KNOWN_BITS",
            "narrowed_bound_for(h,gpa)",
            "slot_matches_handle",
            "MAX_REGISTRY_SHARED_FRAMES",
            "bound&=",
        ] {
            assert!(eff.contains(needle), "effective-bound walk lost `{needle}`");
        }

        let rec = flat(fn_body(&s, "fn narrow_bound_record("));
        for needle in ["b.flags&=flags", "b.owner==owner&&b.gpa==gpa"] {
            assert!(rec.contains(needle), "bound record lost `{needle}`");
        }

        let prot = flat(fn_body(&s, "fn sharedframe_protect("));
        for needle in [
            "new_flags&!crate::syscall::FRAME_MAP_KNOWN_BITS)!=0",
            "new_flags&crate::syscall::FRAME_MAP_EXEC)!=0",
            "gpa_base<sf.gpa_base()||gpa_base>=sf.gpa_end()",
            "sharedframe_descendants(h)",
            "m.gpa==gpa_base",
            "(new_flags&!m.map_flags)!=0",
            "narrow_bound_record(",
            "shared-framenarrowed-boundrecordcapacityreached",
            "m.map_flags&new_flags",
            "update_shared_install_flags",
        ] {
            assert!(prot.contains(needle), "protect body lost `{needle}`");
        }

        let free = flat(fn_body(&s, "fn free_sharedframe("));
        assert!(
            free.contains("b.owner.id==obj_id"),
            "free path lost the id-wide bound eviction"
        );

        // The consult in sharedframe_map exists and gates KNOWN bits —
        // its leaf-base granularity is F-W5RN-REV-1 (defect pins below).
        let map = flat(fn_body(&s, "fn sharedframe_map("));
        for needle in [
            // Re-aim (corr-w5-rights-narrowing): the consult gained the
            // covered-extent arg — covering-leaf granularity (F-1 fix).
            "sharedframe_effective_bound(sf_id,gpa,leaf_pages)",
            "(map_flags&crate::syscall::FRAME_MAP_KNOWN_BITS)&!rights_bound!=0",
            "shared-frameinstallexceeds",
        ] {
            assert!(map.contains(needle), "map consult lost `{needle}`");
        }

        // cap.rights is never written in the narrowing arm.
        assert!(
            !prot.contains(".rights="),
            "protect wrote cap.rights — wire drift"
        );
    }

    /// (c) The mechanism holds at 4 KiB — verified-good runtime pin:
    /// bound records at protect, persists across unmap, and refuses a
    /// same-page WRITE remap. Contrast leg for F-W5RN-REV-1 (the same
    /// sequence at leaf granularity escapes).
    #[test]
    fn bound_gate_4k_remap_refuses() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem
                .mappings
                .push(iv(GPA_D, F4K_PHYS, 512, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 512)
            .expect("derive window");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Rebuild so the interior page resolves onto the live 4 KiB
        // frame — the same interval-rebuild shape the leaf-extent
        // attacks use.
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem
                .mappings
                .push(iv(GPA_D + 300 * 4096, F4K_PHYS, 1, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_4K_X,
                300,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("4 KiB install at interior page");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_4K_X), Some(PTE_RW));
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 300 * 4096, 0)
                .expect("interior demote"),
            1
        );
        assert_eq!(
            space.shared_narrowed_bound(sf_id, GPA_D + 300 * 4096),
            Some(0),
            "bound not recorded at the named page"
        );
        assert_eq!(pte_flags(VSPACE_ROOT, VA_4K_X), Some(PTE_RO));

        // The bound persists past the installs' teardown — the lane's
        // own claim — and the same-page WRITE remap refuses.
        space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("unmap the chain");
        assert_eq!(
            space.shared_narrowed_bound(sf_id, GPA_D + 300 * 4096),
            Some(0),
            "bound lost across unmap"
        );
        assert!(matches!(
            space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_4K_Y,
                300,
                crate::syscall::FRAME_MAP_WRITE,
            ),
            Err(VmmError::InvalidMapping(_))
        ));
        // A narrower-mint (no WRITE) on the bound page still installs.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_4K_Y,
                300,
                0,
            )
            .expect("read-only mint under bound");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_4K_Y), Some(PTE_RO));
    }

    /// F-W5RN-REV-1 (M, expected-red): the map-door bound consult keys
    /// on the leaf BASE gpa — `sharedframe_effective_bound(sf_id, gpa)`
    /// at space.rs:7359 with `gpa` the leaf base (space.rs:7349). A
    /// bound recorded at an interior page of a requested 512-page leaf
    /// extent is never consulted: protect the interior page, unmap the
    /// 4 KiB install, then huge-install the covering leaf — the consult
    /// at the leaf base finds no entry and the leaf commits WRITABLE
    /// over the bound page. This is verbatim the "demotion can't be
    /// re-widened via unmap+remap" claim falsified. Fixed shape: the
    /// door consults the effective bound over the leaf's whole extent
    /// (`[gpa, gpa + leaf_pages·4096)`), refusing the install.
    #[test]
    fn defect_m_w5rn_rev1_huge_extent_skips_interior_bound() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let _f1 = space
            .test_create_frame_2m(root, F2M_SLOT_A)
            .expect("2 MiB backing frame A");
        let _f2 = space
            .test_create_frame_2m(root, F2M_SLOT_B)
            .expect("2 MiB backing frame B");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem
                .mappings
                .push(iv(GPA_D, F2M_PHYS_A, 1024, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive W_2M");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Rebuild the interval table so interior page 300 resolves to a
        // live 4 KiB frame, install it, protect it: bound[P] = 0 and
        // the install demotes.
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem
                .mappings
                .push(iv(GPA_D + 300 * 4096, F4K_PHYS, 1, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_4K_X,
                300,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("4 KiB install at interior page");
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 300 * 4096, 0)
                .expect("interior demote"),
            1
        );
        assert_eq!(
            space.shared_narrowed_bound(sf_id, GPA_D + 300 * 4096),
            Some(0)
        );

        // Unmap — the bound persists (the lane's own claim) — then
        // restore the contiguous 2 MiB-backed interval and request a
        // WRITE huge leaf at the covering base. The consult at the
        // leaf base never sees bound[P] — the leaf commits over a
        // page whose bound is 0.
        space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("unmap the 4 KiB install");
        assert_eq!(
            space.shared_narrowed_bound(sf_id, GPA_D + 300 * 4096),
            Some(0),
            "bound lost across unmap"
        );
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem
                .mappings
                .push(iv(GPA_D, F2M_PHYS_A, 1024, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        // The verdict is computed under the guard and asserted after
        // it drops — an expected-red panic must not poison
        // HARNESS_TEST_LOCK for the rest of the suite.
        let res = space.sharedframe_map(
            root_h,
            sf_cptr,
            PhysAddr::new(VSPACE_ROOT),
            VA_HUGE_A,
            0,
            crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
        );
        drop(_g);
        assert!(
            matches!(res, Err(VmmError::InvalidMapping(_))),
            "F-W5RN-REV-1: huge leaf at a base covering a bound interior page committed {res:?} — the demotion was re-widened via unmap+remap"
        );
    }

    /// F-W5RN-REV-1 (M, expected-red, gigantic arm): identical escape at
    /// 1 GiB — the consult at the leaf base never consults a bound at
    /// an interior page of the 262144-page extent.
    #[test]
    fn defect_m_w5rn_rev1_gigantic_extent_skips_interior_bound() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let _f1 = space
            .test_create_frame_1g(root, F1G_SLOT_A)
            .expect("1 GiB backing frame A");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem
                .mappings
                .push(iv(GPA_A, F1G_PHYS_A, 262144, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 262144)
            .expect("derive W_1G");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem
                .mappings
                .push(iv(GPA_A + 300 * 4096, F4K_PHYS, 1, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_4K_X,
                300,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("4 KiB install at interior page");
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_A + 300 * 4096, 0)
                .expect("interior demote"),
            1
        );
        assert_eq!(
            space.shared_narrowed_bound(sf_id, GPA_A + 300 * 4096),
            Some(0)
        );
        space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("unmap the 4 KiB install");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem
                .mappings
                .push(iv(GPA_A, F1G_PHYS_A, 262144, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        let res = space.sharedframe_map(
            root_h,
            sf_cptr,
            PhysAddr::new(VSPACE_ROOT),
            VA_1G_A,
            0,
            crate::syscall::FRAME_MAP_WRITE | GIG_FLAG,
        );
        drop(_g);
        assert!(
            matches!(res, Err(VmmError::InvalidMapping(_))),
            "F-W5RN-REV-1: 1 GiB leaf covering a bound interior page committed {res:?} — the demotion was re-widened via unmap+remap"
        );
    }

    /// F-W5RN-REV-2 (m, expected-red; corrective already on integration
    /// via the merged protect-leaf interval coverage at 9f4d61ee):
    /// in-scope selection is `m.gpa == gpa_base` (space.rs:8182) — a
    /// leaf install covering the named page is never selected. With a
    /// leaf covering P plus a coexisting 4 KiB install at P (the record
    /// set is interval-truth-agnostic — the interval table is rebuilt
    /// between installs), `protect(W, P, 0)` selects only the 4 KiB
    /// side, demotes it, and records `bound[P]` — while the covering
    /// leaf keeps translating P writable: the demotion is silently
    /// defeated. Fixed shape: interval coverage selects every install
    /// serving the named page — count 2, both demoted.
    #[test]
    fn defect_m_w5rn_rev2_interior_protect_misses_covering_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let _f1 = space
            .test_create_frame_2m(root, F2M_SLOT_A)
            .expect("2 MiB backing frame A");
        let _f2 = space
            .test_create_frame_2m(root, F2M_SLOT_B)
            .expect("2 MiB backing frame B");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem
                .mappings
                .push(iv(GPA_D, F2M_PHYS_A, 1024, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive W_2M");
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT2), root_h);

        // Leaf install covering interior page 300 in vspace A.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
            )
            .expect("huge install v1");
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RW | PTE_PS));

        // Rebuild the interval table so interior page 300 resolves to a
        // live 4 KiB frame — a 4 KiB install of that same window page
        // in vspace B now coexists with the covering leaf.
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem
                .mappings
                .push(iv(GPA_D + 300 * 4096, F4K_PHYS, 1, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT2),
                VA_4K_X,
                300,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("interior 4 KiB install v2");

        // Naming the interior page must demote EVERY install serving
        // that page — the covering leaf wholesale AND the 4 KiB PTE.
        // Assert after the guard drops (expected-red must not poison
        // the harness lock).
        let verdict = space
            .sharedframe_protect(root_h, sf_cptr, GPA_D + 300 * 4096, 0)
            .expect("interior demote");
        let leaf_flags = pte_flags(VSPACE_ROOT, VA_HUGE_A);
        let page_flags = pte_flags(VSPACE_ROOT2, VA_4K_X);
        drop(_g);
        assert_eq!(
            verdict, 2,
            "F-W5RN-REV-2: interior protect demoted {verdict} installs — the covering leaf escaped selection"
        );
        assert_eq!(
            leaf_flags,
            Some(PTE_RO | PTE_PS),
            "F-W5RN-REV-2: covering leaf still translates writable"
        );
        assert_eq!(page_flags, Some(PTE_RO));
    }

    /// (d) Zero wire drift — the twin surface carries the row-78 door
    /// unchanged and `cap.rights` stays mint-time only.
    #[test]
    fn wire_surface_unchanged() {
        let shared = read_anchor(SHARED_ABI_RS);
        let lv = read_anchor(LIBVERIDIAN_RS);
        let abi = read_anchor(ABI_RS);
        for needle in ["sharedframe_protect", "SHAREDFRAME_PROTECT"] {
            assert!(
                shared.contains(needle)
                    || lv.contains(needle)
                    || abi.contains(needle),
                "wire twin lost {needle}"
            );
        }
        assert!(
            abi.contains("FRAME_MAP_KNOWN_BITS"),
            "abi.rs lost the KNOWN_BITS const"
        );
        // The leaf-size door bits deliberately live outside KNOWN_BITS.
        assert!(
            flat(&abi).contains(
                "FRAME_MAP_KNOWN_BITS:u64=FRAME_MAP_WRITE|FRAME_MAP_EXEC|FRAME_MAP_WC"
            ),
            "KNOWN_BITS drifted from WRITE|EXEC|WC"
        );
        // The narrowing arm writes no wire-visible field: zero diff on
        // the twin surface files (verified via git diff — the anchors
        // here pin the consult class the wire contract names).
        let lane = read_anchor(LANE_DOC);
        assert!(
            lane.contains("cap.rights"),
            "lane doc lost the rights claim"
        );
    }

    /// Review bookkeeping: this lane's mod at lib.rs END, the TRACK-U
    /// row at ledger END with the REVISE verdict, the review doc +
    /// sidecar on disk, the lane's own pin file/sidecar/doc present.
    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w5_sharedframe_rights_narrowing;"
                || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w5-sharedframe-rights-narrowing |")
                || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w5-sharedframe-rights-narrowing |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"), "review row lost the verdict");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W5RN-REV-1",
            "F-W5RN-REV-2",
            "0c/1M/1m/0n",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: rev/w5-sharedframe-rights-narrowing",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        for needle in [
            LANE_DOC,
            LANE_SIDECAR,
            "kernel/tests/r01a-host/src/r_w5_sharedframe_rights_narrowing.rs",
        ] {
            let _ = read_anchor(needle);
        }
    }
}
