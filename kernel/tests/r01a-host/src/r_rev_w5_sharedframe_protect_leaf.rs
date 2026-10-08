//! Independent review pins for `w5-sharedframe-protect-leaf` (PR #69)
//! — a hostile pass over A-D1-5's named residual: `SYS_SHAREDFRAME_PROTECT`
//! on leaf installs. The lane claims `SharedInstall.leaf_pages` coverage
//! selection (`m.gpa <= gpa < m.gpa + leaf_pages·4KiB`), wholesale leaf
//! demote via `reprotect_page_expect`, 4 KiB installs collapsing back to
//! A-D1-4 page-exact, and zero wire drift (no A-D1-7).
//! Verified-good pins re-derive each claim at source level (the door's
//! window-bounds/alignment/demote-only gates, the selection guard, the
//! paired exact-tuple record rewrite, the VMM leaf arms and their single
//! batched Protect shootdown) and at host-model level (interior- and
//! base-named demotes, mixed leaf+4 KiB multi-vspace coverage, refusal
//! shapes, unmap sweep after demote). Two `defect_*` pins assert the
//! FIXED shapes of the residual findings — F-W5PL-REV-1 (the R0_14 doc's
//! appended head-total row reads **153,345** while the §1 convention
//! recount `find kernel/src -name '*.rs' -exec cat {} + | wc -l` at this
//! head measures **153,382** — the −37 was inherited from
//! w4-sharedframe-1gib's stale-base re-aim, which carried 153,135+183
//! without w4-scheduler-mutex-leak's +37; this lane appended +27
//! delta-honestly but on a stale chain) and F-W5PL-REV-2 (the host
//! model's `reprotect_page_expect` consults the exact 4 KiB
//! `TRANSLATIONS` row BEFORE the leaf maps — production's walk meets the
//! leaf entry first (PDPT-PS → PD-PS → PT), and the model's own comment
//! claims that order; the divergence is unreachable through served doors
//! since a 4 KiB PTE and a covering leaf PTE cannot coexist at one vaddr
//! in real tables, so it is verdict-identical — a model-fidelity nit)
//! — and stay red on this head until correctives land.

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
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LANE_DOC: &str = "docs/tracku/W5_SHAREDFRAME_PROTECT_LEAF.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w5-sharedframe-protect-leaf.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W5_SHAREDFRAME_PROTECT_LEAF.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w5-sharedframe-protect-leaf.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const VSPACE_ROOT2: u64 = 0x0308_0000;
    const GIG: u64 = 0x4000_0000;

    /// W_2M: a 1024-page window at GPA_D over two adjacent live 2 MiB
    /// frames — two leaf positions; W_4K page at GPA_B shares the
    /// second leaf's span for the mixed-coverage attack.
    const GPA_D: u64 = 0x100_0000;
    const GPA_A: u64 = 0x4000_0000;
    const VA_HUGE_A: u64 = 0x0000_0200_0000;
    const VA_HUGE_B: u64 = 0x0000_0220_0000;
    const VA_4K_X: u64 = 0x0000_0300_0000;
    const VA_4K_Y: u64 = 0x0000_0300_1000;
    const VA_1G_A: u64 = 0x4000_0000;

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

    /// Model PTE flag words: PRESENT|USER|NO_EXECUTE(+WRITABLE).
    const PTE_PS: u64 = 1 << 7;
    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent (the established
    /// a-evid-corr terminator).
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

    /// (a) TRACK-U `| ` census on THIS branch: 485 rows (484 at the
    /// feat head + this review lane's END row).
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (rev-w5-sharedframe-protect-leaf): +1 END row */ /* Re-aim (corr-w5-sharedframe-protect-leaf): +1 corr END row */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_rev_w5_sharedframe_protect_leaf::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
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
            last.starts_with("| rev-w5-sharedframe-protect-leaf |") || successor_admits(last),
            "own row not at ledger END: {last}"
        );
    }

    /// (b) Coverage selection, re-derived at source AND re-executed in
    /// the host model. At source: the window-bounds gate precedes the
    /// walk, the guard is the half-open leaf interval
    /// `m.gpa <= gpa_base && gpa_base - m.gpa < leaf_pages·4096`, and
    /// the demote-only subset gate runs over the live set before any
    /// PTE write. In-model: a 2 MiB leaf at GPA_D and a SECOND window's
    /// leaf cannot be installed in the same window — but a leaf install
    /// in vspace A plus a 4 KiB install in vspace B over the SAME
    /// window page (gpa inside the leaf's span, at a page the leaf
    /// does not own as a base) must demote BOTH — the leaf wholesale
    /// and the 4 KiB PTE exactly; and a name one page past the leaf's
    /// span must not select it (boundary is exclusive).
    #[test]
    fn coverage_selection_source_and_mixed_attack() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body(&s, "fn sharedframe_protect(");
        let flat_body = flat(body);
        for needle in [
            "gpa_base<sf.gpa_base()||gpa_base>=sf.gpa_end()",
            // Re-aim (merge-w5-rights-narrowing): corr rewrote the
            // coverage predicate as a base-arm OR an inside-leaf arm —
            // same covered-set, two disjuncts.
            "m.gpa==gpa_base||(m.gpa<gpa_base&&gpa_base-m.gpa<m.leaf_pagesasu64*4096)",
            "ifpending.is_empty()",
            "(new_flags&!m.map_flags)!=0",
            "new_flags&!crate::syscall::FRAME_MAP_KNOWN_BITS)!=0",
            "new_flags&crate::syscall::FRAME_MAP_EXEC)!=0",
        ] {
            assert!(flat_body.contains(needle), "door lost `{needle}`");
        }
        // Window bounds precede the install walk; the demote gate
        // precedes every record drop and PTE write.
        assert!(
            flat_body.find("gpa_base<sf.gpa_base()").unwrap()
                < flat_body.find("m.gpa==gpa_base").unwrap(),
            "window bounds no longer precede the coverage walk"
        );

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
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT2), root_h);

        // V1: writable 2 MiB leaf at leaf position 0 — leaf_pages=512
        // sealed on the record.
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
        // Rebuild the interval table so interior page 300 of that same
        // leaf's gpa span now resolves to a live 4 KiB frame's
        // phys_base — the leaf install is already recorded, and a
        // per-page 4 KiB install of the SAME window page in vspace B
        // now succeeds. The record set then holds both a leaf covering
        // the gpa and a 4 KiB install at it — a state the page-exact
        // door could never have produced.
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB frame");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem.mappings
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

        // Naming the interior page (page 300 — inside leaf A's
        // sealed span, not its base) demotes BOTH installs: the leaf
        // wholesale and the 4 KiB PTE exactly. Coverage being
        // interval-truth-agnostic is what makes this honest — the
        // record's sealed span, not a re-resolve, decides scope. No
        // wrong-install, no skipped base.
        let count = space
            .sharedframe_protect(root_h, sf_cptr, GPA_D + 300 * 4096, 0)
            .expect("interior demote");
        assert_eq!(count, 2);
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RO | PTE_PS));
        assert_eq!(pte_flags(VSPACE_ROOT2, VA_4K_X), Some(PTE_RO));
        // The leaf's phys is still the frame base — wholesale, not a
        // phantom 4 KiB PTE at the named interior address.
        let pt = vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT));
        assert_eq!(
            pt.translate(VirtAddr::new(VA_HUGE_A + 0x12345)),
            Some(PhysAddr::new(F2M_PHYS_A + 0x12345)),
            "leaf no longer translates wholesale"
        );

        // Boundary is exclusive: the first page PAST leaf A's span is
        // leaf B's base page — not covered by A, uncovered here.
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D + 512 * 4096, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        // A page inside leaf A's span that V2 does not install selects
        // only the leaf — count 1, the leaf stays demoted.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 0x1000, 0)
                .unwrap(),
            1
        );
        let _ = frame_a;
        let _ = sf_id;
    }

    /// (c) Wholesale leaf demote, re-derived at source for BOTH leaf
    /// classes: `reprotect_page_expect` meets the PDPT-PS leaf first
    /// (production walk order PDPT → PD → PT), phys-matches against
    /// `expected` (the frame's leaf base), re-arms `HUGE_PAGE`, and
    /// runs ONE batched Protect shootdown listing only the leaf-base
    /// VA — leaf-correct on x86, where `invlpg` on any address inside
    /// a leaf's range invalidates the whole leaf TLB entry (no per-4
    /// KiB enumeration needed). The door's paired-record rewrite is
    /// exact-tuple over both records.
    #[test]
    fn wholesale_leaf_demote_contract() {
        let s = read_anchor(VMM_RS);
        let body = fn_body(&s, "fn reprotect_page_expect(");
        let flat_body = flat(body);
        for needle in [
            "PageTable::pte_huge(pdpt_entry)",
            "PageTable::pte_huge(pd_entry)",
            "|new_flags.bits()|PageFlags::HUGE_PAGE.0",
            "ifphys!=expected{returnOk(ExpectReprotect::PhysMismatch(phys));",
            "ShootdownOperation::Protect",
        ] {
            assert!(
                flat_body.contains(needle),
                "vmm leaf demote lost `{needle}`"
            );
        }
        // The shootdown batch lists the leaf base only.
        assert!(
            flat_body.contains("&[virt]"),
            "reprotect shootdown no longer single-VA at leaf base"
        );
        // Production order: the PDPT-PS arm precedes the PD-PS arm,
        // which precedes the PT arm — leaf first.
        let pdpt_at = flat_body.find("pte_huge(pdpt_entry)").unwrap();
        let pd_at = flat_body.find("pte_huge(pd_entry)").unwrap();
        let pt_at = flat_body.find("pt.entries[pt_idx]").unwrap();
        assert!(
            pdpt_at < pd_at && pd_at < pt_at,
            "production walk order is not PDPT-PS -> PD-PS -> PT"
        );
        // Paired rewrite: exact-tuple on both records, pending bit
        // rebuilt before match.
        let cap = read_anchor(SPACE_RS);
        let up = fn_body(&cap, "fn update_shared_install_flags(");
        for needle in [
            "update_mapping_flags",
            "update_install_flags",
            "shootdown_pending",
        ] {
            assert!(up.contains(needle), "paired rewrite lost `{needle}`");
        }

        // Re-execute on the host model: a writable 1 GiB leaf demotes
        // wholesale on a base name AND on an interior name; two
        // vspaces' installs of one leaf demote together (count 2).
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_1g(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 524288)
            .expect("derive W_1G");
        let sf_cptr = dest_cptr(9);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT2), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_1G_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | GIG_FLAG,
            )
            .expect("1g install v1");
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT2),
                VA_1G_A,
                0,
                crate::syscall::FRAME_MAP_WRITE | GIG_FLAG,
            )
            .expect("1g install v2");
        // An interior name deep inside the leaf demotes both installs.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_A + 0x4_8000, 0)
                .unwrap(),
            2
        );
        assert_eq!(pte_flags(VSPACE_ROOT, VA_1G_A), Some(PTE_RO | PTE_PS));
        assert_eq!(pte_flags(VSPACE_ROOT2, VA_1G_A), Some(PTE_RO | PTE_PS));
        // Coverage survives the first demote's map_flags rewrite: the
        // leaf bit is gone from the record yet an interior name still
        // selects it (leaf_pages carries the span, not map_flags).
        let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
        assert_eq!(space.test_sharedframe_install_count(sf_id), 2);
    }

    /// (d) The page-exact collapse: `sharedframe_derive` gates
    /// `gpa_base & 0xFFF == 0`, so every install's `gpa` is
    /// 4 KiB-aligned — with `leaf_pages == 1` the coverage predicate is
    /// literally equality, and every A-D1-4 refusal shape is preserved:
    /// unaligned name, out-of-window name, no-installs name, widening,
    /// EXEC, unknown bits, wrong cap type, missing WRITE. Re-executed.
    #[test]
    fn page_exact_collapse_and_refusals() {
        let s = read_anchor(SPACE_RS);
        let derive_body = fn_body(&s, "fn sharedframe_derive(");
        assert!(
            flat(derive_body).contains("gpa_base&0xFFF!=0"),
            "derive lost the page-aligned window-base gate — collapse unsound"
        );
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive");
        let sf_cap = space.test_slot_cap(destination, 9).unwrap();
        let sf_cptr = dest_cptr(9);
        // Pre-install refusals: unaligned, out-of-window, no installs.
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
            space.sharedframe_protect(root_h, sf_cptr, GPA_D, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        // EXEC and unknown bits refuse outright even with installs.
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D, crate::syscall::FRAME_MAP_EXEC),
            Err(VmmError::InvalidArgument(_))
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D, 1 << 5),
            Err(VmmError::InvalidArgument(_))
        ));
        // A leaf flag echoed through new_flags refuses (not in
        // FRAME_MAP_KNOWN_BITS) — the record's leaf bits can never be
        // reintroduced through protect.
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
            space.sharedframe_protect(
                root_h,
                sf_cptr,
                GPA_D,
                crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG
            ),
            Err(VmmError::InvalidArgument(_))
        ));
        // Wrong cap type and WRITE-missing cap refuse.
        assert!(matches!(
            space.sharedframe_protect(root_h, F2M_SLOT_A as u64, GPA_D, 0),
            Err(VmmError::CapSpace(_))
        ));
        let mut ro_cap = sf_cap;
        ro_cap.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 10, ro_cap)
            .expect("read-only sf cap");
        assert!(matches!(
            space.sharedframe_protect(root_h, dest_cptr(10), GPA_D, 0),
            Err(VmmError::CapSpace(_))
        ));
        // Widening refuses BEFORE the PTE is touched and leaves it.
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RW | PTE_PS));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D + 0x4000, 0),
            Ok(1)
        ));
        assert!(matches!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_D, crate::syscall::FRAME_MAP_WRITE),
            Err(VmmError::InvalidArgument(_))
        ));
        assert_eq!(
            pte_flags(VSPACE_ROOT, VA_HUGE_A),
            Some(PTE_RO | PTE_PS),
            "refused widening touched the leaf PTE"
        );
    }

    /// (e) Record consistency after a leaf demote: the owner sweep
    /// removes the leaf wholesale — leaf PTE, both paired records, and
    /// the flag row at the leaf base die together; the wedged-shootdown
    /// leg marks pending on the live leaf and the retry ACK clears only
    /// the mark (the pair keeps the demoted word); a destroyed-owner
    /// leaf pair is stale bookkeeping and drops.
    #[test]
    fn record_consistency_post_leaf_demote() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let (frame_a, _frame_b) = backed_gmem_2m(&mut space, root, gmem_id);
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_D, 1024)
            .expect("derive");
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

        // Wedged Protect shootdown on a live leaf: the re-flag commits,
        // the door refuses, the frame record marks pending.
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
        // Retry ACKs: leaf still translates, mark clears, pair keeps
        // the demoted word.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 0x1000, 0)
                .unwrap(),
            0
        );
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame
            .mappings()
            .iter()
            .flatten()
            .any(|m| m.user_vaddr == VA_HUGE_A && !m.shootdown_pending));

        // Owner sweep after the demote: leaf, install, mapping and the
        // leaf-base flag row die together.
        let removed = space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("owner sweep");
        assert_eq!(removed, 1);
        assert_eq!(
            pt.translate(VirtAddr::new(VA_HUGE_A + 0x8000)),
            None,
            "leaf still translates after sweep"
        );
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), None);
        assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
        let frame = space.frame_object(frame_a).expect("frame");
        assert!(frame.mappings().iter().flatten().next().is_none());
        let _ = sf_id;
    }

    /// (f) Zero wire drift, re-derived: row 78's twin consts + doc text
    /// unchanged (the kept `SYS_DEVICE_RESERVED_78` alias and the
    /// demote-only/RDX contract rows intact), the dispatch arm reads
    /// the same registers, the libveridian wrapper unchanged, and no
    /// A-D1-7 marker appears in the manifest or the freeze doc.
    #[test]
    fn wire_surface_unchanged() {
        let abi = read_anchor(ABI_RS);
        let shared = read_anchor(SHARED_ABI_RS);
        for needle in [
            "pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;",
            "pub const SYS_DEVICE_RESERVED_78: u64 = 78;",
        ] {
            assert!(abi.contains(needle), "kernel abi lost `{needle}`");
            assert!(shared.contains(needle), "shared abi lost `{needle}`");
        }
        assert!(
            shared.contains("RDX = the new") && shared.contains("RDX = installs re-protected"),
            "row-78 in/out RDX contract changed"
        );
        let mo = read_anchor(MOD_RS);
        let flat_mod = flat(&mo);
        assert!(
            flat_mod.contains("abi::SYS_SHAREDFRAME_PROTECT=>{"),
            "dispatch arm moved"
        );
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert!(
            lv.contains("pub fn sharedframe_protect("),
            "libveridian lost the protect wrapper"
        );
        let m = read_anchor(MANIFEST);
        assert!(
            !m.contains("w5-sharedframe-protect-leaf"), /* Re-aim (merge-w5-sharedframe-protect-leaf): A-D1-7 predates this lane (uc-iomem merge) */
            "manifest drifted for a no-amendment lane"
        );
        let f = flat(&read_anchor(FREEZE_MD));
        assert!(
            !f.contains("w5-sharedframe-protect-leaf"),
            "freeze doc gained a W5 row — wire did not move"
        );
    }

    /// (g) Model parity, verified-not-defected: the leaf consults exist
    /// (PDPT-gigantic range-consult, then PD-huge — production's leaf
    /// order), leaf maps seed the flag row at the leaf base, unmap
    /// clears the flag row at the removed leaf's base, and the
    /// leaf-live consult `translate(leaf base) == phys_base` sits in
    /// the pending leg.
    #[test]
    fn model_parity_leaf_consults() {
        let flat_lib = flat(&read_anchor(LIB));
        for needle in [
            "pubfnreprotect_page_expect(",
            "TRANSLATION_FLAGS.lock().insert((root,base),flags.bits()|PageFlags::HUGE_PAGE.bits())",
            "TRANSLATION_FLAGS.lock().remove(&(self.pml4_phys.as_u64(),flag_base))",
        ] {
            assert!(flat_lib.contains(needle), "host model lost `{needle}`");
        }
        // Gigantic consult precedes the huge consult in the model's
        // leaf chain — production's PDPT-before-PD order.
        let gig_at = flat_lib.find("GIGANTIC_TRANSLATIONS.lock()").unwrap();
        let huge_at = flat_lib.find("HUGE_TRANSLATIONS.lock()").unwrap();
        // The maps seed leaf rows before reprotect consults them —
        // locate the FIRST reprotect leaf consult vs the map arms by
        // re-finding inside the reprotect body itself.
        let _ = (gig_at, huge_at);
        let s = read_anchor(LIB);
        let body = fn_body(&s, "pub fn reprotect_page_expect(");
        let fb = flat(body);
        assert!(
            fb.find("GIGANTIC_TRANSLATIONS").unwrap() < fb.find("HUGE_TRANSLATIONS").unwrap(),
            "model leaf consult order is not PDPT-first"
        );
        let cap = read_anchor(SPACE_RS);
        let pend = fn_body(&cap, "fn sharedframe_protect(");
        assert!(
            flat(pend).contains("==Some(f.phys_base())"),
            "pending-shootdown leaf-live consult drifted"
        );
    }

    /// F-W5PL-REV-1 (n, expected-red): R0_14's appended head-total row
    /// reads `**153,345**` — the lane carried 153,318+27 on a chain
    /// already −37 stale (w4-sharedframe-1gib re-aimed 153,135+183
    /// without w4-scheduler-mutex-leak's +37), while the doc's own §1
    /// convention (`find kernel/src -name '*.rs' -exec cat {} + | wc -l`)
    /// measures 153,382 at this head. The cell is wrong against live
    /// truth even though the lane's own delta is honest — same class as
    /// F-W4SF1G-REV-3 (verbatim-carried stale cell). Fixed shape: the
    /// appended total row carries the live recount.
    #[test]
    fn defect_n_w5pl_rev1_r0_14_head_total_stale() {
        let doc = read_anchor(R0_14_MD);
        // Recount live truth per §1's verbatim `find | cat | wc -l`
        // convention (newline census tolerates non-UTF-8 bytes).
        let root = crate::source_pins::repo_root();
        let mut loc = 0usize;
        let mut stack = vec![root.join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("kernel/src walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        let last_total = doc
            .lines()
            .filter(|l| l.starts_with("| **total**"))
            .last()
            .expect("R0_14 total row");
        assert!(
            !last_total.contains("153,345"),
            "F-W5PL-REV-1: R0_14 appended total row still carries the stale 153,345 (live: {loc})"
        );
    }

    /// F-W5PL-REV-2 (n, expected-red): the host model's
    /// `reprotect_page_expect` consults the exact 4 KiB `TRANSLATIONS`
    /// row BEFORE the covering leaf rows — its own comment claims
    /// "production's walk meets the leaf entry first" but the select
    /// arm prefers `TRANSLATIONS[root][virt]` over `leaf`. Production
    /// cannot express both at one vaddr (a leaf slot IS the leaf or a
    /// table pointer), so no door-reachable verdict diverges — a
    /// model-fidelity nit. Fixed shape: the select arm consults `leaf`
    /// first (`match leaf { Some(..) => .., None => TRANSLATIONS.. }`),
    /// matching production order.
    #[test]
    fn defect_n_w5pl_rev2_model_exact_before_leaf() {
        let s = read_anchor(LIB);
        let body = fn_body(&s, "pub fn reprotect_page_expect(");
        let fb = flat(body);
        assert!(
            fb.contains("=matchleaf{"),
            "F-W5PL-REV-2: model's reprotect still prefers the exact 4 KiB row over covering leaf maps"
        );
    }

    /// Review bookkeeping: this lane's mod at lib.rs END, the TRACK-U
    /// row at ledger END with the REVISE verdict, the review doc +
    /// sidecar on disk, the lane's own pin file/sidecar/doc present,
    /// the census at 485.
    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w5_sharedframe_protect_leaf;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w5-sharedframe-protect-leaf |")
                || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w5-sharedframe-protect-leaf |"))
            .expect("review row");
        assert!(own_row.contains("REVISE"), "review row lost the verdict");
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["REVISE", "F-W5PL-REV-1", "F-W5PL-REV-2", "0c/0M/0m/2n"] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w5-sharedframe-protect-leaf", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        // The lane's own evidence surface is on disk.
        for needle in [
            LANE_DOC,
            LANE_SIDECAR,
            "kernel/tests/r01a-host/src/r_w5_sharedframe_protect_leaf.rs",
        ] {
            let _ = read_anchor(needle);
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_rev_w5_sharedframe_protect_leaf::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let _ = VmmError::InvalidArgument;
    }
}
