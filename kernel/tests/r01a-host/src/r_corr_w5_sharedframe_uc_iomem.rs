//! Corrective pins closing rev/w5-sharedframe-uc-iomem's four
//! findings (docs/reviews/REVIEW_W5_SHAREDFRAME_UC_IOMEM.md —
//! REVISE 0c/0M/3m/1n) on `corr/w5-sharedframe-uc-iomem`, PR into
//! `wave1/integration` — merged to tip `3b937ca3` first (the PR was
//! ~60-file conflicted); the merge fused A-D1-5's generalized-leaf
//! legs with A-D1-7's class-blind resolver:
//!
//!   F-W5UC-REV-1 (m): `sharedframe_protect`'s UC/WC leaf-size
//!       select keyed on `m.map_flags & SHAREDFRAME_MAP_HUGE` — a
//!       bit `update_install_flags` drops on the first protect
//!       (door-scoped flags sit outside FRAME_MAP_KNOWN_BITS), so
//!       the SECOND protect armed bit-7 `PAT` on a PS leaf (the PS
//!       bit itself) and silently restored write-back. The select
//!       now keys on the backing object's stored `size_bits` —
//!       `!= FRAME_OBJECT_SIZE_BITS_4K` → `PAT_LARGE` — immune to
//!       the record rewrite and covering both PS levels.
//!   F-W5UC-REV-2 (m): a UC install on a DMA-bound window planted
//!       `DmaMapping` + `dma_ref_count` + claim-active edge with no
//!       designed semantics — resolved by refusal: `sharedframe_map`
//!       refuses `"uc install on a dma-bound window"` before any
//!       record commits; A-D1-7 names the bound.
//!   F-W5UC-REV-3 (m): the false `SHAREDFRAME_MAP_GIANT` doc symbol
//!       corrected to `SHAREDFRAME_MAP_1G`; the UC arm extended to
//!       `huge || gigantic` (bit 12 is the PAT select on every PS
//!       leaf) rather than refusing the composition — the
//!       class-blind resolver's gigantic leg keeps its attribute.
//!   F-W5UC-REV-4 (n): the UC arm's comment named NPT/EPT for a
//!       host PAT-index attribute — now `PWT|PCD, host PAT index 3`.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile};
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::mm::vmm;
    use crate::pci::ecam;
    use crate::platform::ownership;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::syscall as abi;
    use crate::virtio::handoff::reset_devices;
    use crate::vm::{self, GmemMapping};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-7-SHAREDFRAME-UC-IOMEM.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W5_SHAREDFRAME_UC_IOMEM.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W5_SHAREDFRAME_UC_IOMEM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w5-sharedframe-uc-iomem.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const VA_HUGE_UC: u64 = 0x0000_0080_0000;
    /// 1 GiB-aligned user vaddr for the gigantic leg.
    const VA_1G: u64 = 0x0000_4000_0000;

    const GPA_A: u64 = 0x0000_0000_0040_0000;
    /// 1 GiB-aligned window base for the gigantic leg.
    const GPA_1G: u64 = 0x0000_4000_0000;

    /// Independent fixture bases — disjoint from the lane's and the
    /// review's slot-scoped phys bases.
    const F4K_SLOT: usize = 31;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;
    const F2M_SLOT: usize = 13;
    const F2M_PHYS: u64 = 0x2_0000_0000 + (F2M_SLOT as u64) * 0x20_0000;
    const F1G_SLOT: usize = 3;
    const F1G_PHYS: u64 = 0x4_0000_0000 + (F1G_SLOT as u64) * 0x4000_0000;

    const RW_FLAGS: u64 = abi::FRAME_MAP_WRITE;
    const HUGE_FLAG: u64 = abi::SHAREDFRAME_MAP_HUGE;
    const GIG_FLAG: u64 = abi::SHAREDFRAME_MAP_1G;
    const WC: u64 = abi::FRAME_MAP_WC;
    const PERMS_RW: u8 = (abi::GMAP_PERM_READ | abi::GMAP_PERM_WRITE) as u8;

    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    /// The WC leaf word on a PS leaf: PWT|PCD cleared, PAT_LARGE
    /// (bit 12 — the PAT select under the PS bit) + the PS bit.
    const PTE_WC_PS_RO: u64 = PTE_RO | (1 << 12) | (1 << 7);

    // ── Fixtures — the review file's shapes, re-typed here (the
    //    helpers are module-private there; these are independently
    //    re-derived). No claim-tree path needed — hand-built UC
    //    intervals exercise every disposition.

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            reset_devices();
            ecam::ECAM_TEST_SHADOW.lock().clear();
            ecam::reset_door_mcfg();
            vm::GMEM_BACKEND_TRACE.lock().clear();
        }
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_clear_pending_reclaim();
        vmm::reset_vspaces();
        ownership::reset_ownership();
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        ecam::reset_door_mcfg();
        vm::GMEM_BACKEND_TRACE.lock().clear();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        (space, root, caller_cap)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    /// Vm + derived GuestMemory under the destination CNode (root slot
    /// 2); authority/vm/gmem at destination slots 4/5/8.
    fn model_vm_family(space: &mut CapabilitySpace, root: u64) -> (u64, u64, u64) {
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                crate::platform::device_tree::AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                crate::vm::VmmBackend::Svm,
                crate::vm::VmBackendState::ModelOnly,
                crate::vm::GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8), destination)
    }

    /// Mint a DmaDomain through the production door into `destination`
    /// slot `slot`; returns (domain id, domain cptr).
    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (domain_id, dest_cptr(slot))
    }

    fn iv(gpa_base: u64, hpa_base: u64, len_pages: u32, granule_bits: u8, uc: bool) -> GmemMapping {
        GmemMapping {
            gpa_base,
            hpa_base,
            len_pages,
            granule_bits,
            perms: PERMS_RW,
            uc,
        }
    }

    fn rebuild_intervals(space: &mut CapabilitySpace, gmem_id: u64, ivs: &[GmemMapping]) {
        let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
        gmem.mappings.clear();
        for m in ivs {
            gmem.mappings
                .push(*m)
                .map_err(|_| "interval capacity")
                .unwrap();
        }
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

    // ── Per-finding closure pins ──

    /// F-W5UC-REV-1 closed: a huge UC install minted WC keeps the WC
    /// attribute through EVERY demote — install + two no-op protects
    /// leave `PTE_RO | PAT_LARGE | PS` on the leaf while the stored
    /// record word drops bit 3. The leaf-size select reads the
    /// backing object's `size_bits`, not the rewritten `map_flags`.
    /// State captured under the lock, asserted after the guard drops.
    #[test]
    fn f1_second_protect_huge_wc_leaf_stays_wc() {
        let (at_install, after_first, recorded_word, after_second) = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let _cleanup = Cleanup;
            let (mut space, root, _cap) = fresh_space();
            let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
            space
                .test_create_frame_2m(root, F2M_SLOT)
                .expect("2 MiB object");
            let root_h = crate::cnode_h(&*space, root);
            rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F2M_PHYS, 512, 21, true)]);
            space
                .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 512)
                .expect("derive");
            let sf_cptr = dest_cptr(9);
            let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

            space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_HUGE_UC,
                    0,
                    HUGE_FLAG | WC,
                )
                .expect("huge uc wc install");
            let a = pte_flags(VSPACE_ROOT, VA_HUGE_UC);
            assert_eq!(
                space
                    .sharedframe_protect(root_h, sf_cptr, GPA_A, WC)
                    .expect("first protect"),
                1
            );
            let b = pte_flags(VSPACE_ROOT, VA_HUGE_UC);
            let word = space
                .sharedframe_object(sf_id)
                .expect("sf")
                .installed()
                .iter()
                .flatten()
                .next()
                .copied()
                .expect("install")
                .map_flags;
            assert_eq!(
                space
                    .sharedframe_protect(root_h, sf_cptr, GPA_A, WC)
                    .expect("second protect"),
                1
            );
            (a, b, word, pte_flags(VSPACE_ROOT, VA_HUGE_UC))
        };
        assert_eq!(at_install, Some(PTE_WC_PS_RO));
        assert_eq!(after_first, Some(PTE_WC_PS_RO), "first protect lost WC");
        assert_eq!(recorded_word, WC, "record rewrite must drop bit 3");
        assert_eq!(
            after_second,
            Some(PTE_WC_PS_RO),
            "second protect re-armed write-back — F-1 unfixed"
        );
        // Source pin: the select keys on the backing object's stored
        // granularity — the rewritten map_flags word is no longer read.
        let s = read_anchor(SPACE_RS);
        let prot = fn_body(&s, "fn sharedframe_protect(");
        let flat_prot = flat(prot);
        assert!(
            flat_prot.contains("f.size_bits()") && flat_prot.contains("FRAME_OBJECT_SIZE_BITS_4K"),
            "protect's leaf-size select no longer keys on the backing size_bits"
        );
        assert!(
            !prot.contains("m.map_flags & crate::syscall::SHAREDFRAME_MAP_HUGE"),
            "protect still reads the rewritten map_flags for leaf size"
        );
    }

    /// F-W5UC-REV-2 closed: a UC install on a DMA-bound window refuses
    /// before any record commits — no DmaMapping row, no
    /// dma_ref_count bump — and the amendment documents the bound.
    #[test]
    fn f2_bound_window_uc_install_refuses() {
        let (map_result_err, domain_rows, iomem_dma_refs) = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let _cleanup = Cleanup;
            let (mut space, root, _cap) = fresh_space();
            let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
            let iomem = space
                .test_create_frame(root, F4K_SLOT)
                .expect("4 KiB object");
            let root_h = crate::cnode_h(&*space, root);
            rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F4K_PHYS, 1, 12, true)]);
            space
                .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1)
                .expect("derive over UC coverage");
            let sf_cptr = dest_cptr(9);
            let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
            space
                .sharedframe_dma_bind(
                    root_h, sf_cptr, dom_cptr,
                    0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
                )
                .expect("bind");
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

            let result = space.sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS,
            );
            let rows = space
                .dma_domain_object(dom_id)
                .expect("domain")
                .mappings
                .len();
            let refs = space
                .frame_object(iomem)
                .expect("iomem object")
                .dma_ref_count();
            (result.is_err(), rows, refs)
        };
        assert!(map_result_err, "bound-window UC install committed");
        assert_eq!(domain_rows, 0, "bound UC install planted a DmaMapping row");
        assert_eq!(iomem_dma_refs, 0, "bound UC install bumped dma_ref_count");
        // The same bound window still installs its RAM coverage —
        // the refusal is UC-scoped, not a blanket bound-window block.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = Cleanup;
        let (mut space, root, _cap) = fresh_space();
        let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
        space
            .test_create_frame(root, F4K_SLOT)
            .expect("4 KiB object");
        let root_h = crate::cnode_h(&*space, root);
        rebuild_intervals(&mut space, gmem_id, &[iv(GPA_A, F4K_PHYS, 1, 12, false)]);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_A, 1)
            .expect("derive");
        let sf_cptr = dest_cptr(9);
        let (_dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (w6-dma-bind-perms): +bind_perms arg — 0 = unrestricted */
            )
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                RW_FLAGS,
            )
            .expect("RAM install on a bound window must still succeed");
        // The refusal string and the documented bound.
        let s = read_anchor(SPACE_RS);
        let map = fn_body(&s, "pub(crate) fn sharedframe_map(");
        assert!(
            map.contains("uc install on a dma-bound window"),
            "sharedframe_map lost the bound-window UC refusal"
        );
        let amend = read_anchor(AMENDMENT);
        assert!(
            amend.contains("DMA-bound") || amend.contains("dma-bound"),
            "A-D1-7 does not document the bound-window UC refusal"
        );
    }

    /// F-W5UC-REV-3 closed (extend-disposition): a 1 GiB UC extent
    /// composes through the gigantic leg — contiguous 262144-page UC
    /// interval over a live 1 GiB backing object installs ONE PDPT-PS
    /// leaf, `FRAME_MAP_WC` arms `PAT_LARGE` (bit 12 — not the bit-7
    /// PS bit), and a double protect keeps the word. The doc names
    /// the real `SHAREDFRAME_MAP_1G` symbol and documents the
    /// composition; the phantom `SHAREDFRAME_MAP_GIANT` is gone.
    #[test]
    fn f3_gigantic_uc_install_arms_pat_large() {
        let (at_install, after_protect) = {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let _cleanup = Cleanup;
            let (mut space, root, _cap) = fresh_space();
            let (gmem_id, gmem_cptr, destination) = model_vm_family(&mut space, root);
            space
                .test_create_frame_1g(root, F1G_SLOT)
                .expect("1 GiB object");
            let root_h = crate::cnode_h(&*space, root);
            rebuild_intervals(
                &mut space,
                gmem_id,
                &[iv(GPA_1G, F1G_PHYS, 262144, 30, true)],
            );
            space
                .sharedframe_derive(root_h, gmem_cptr, 2, 9, GPA_1G, 262144)
                .expect("derive over 1 GiB UC coverage");
            let sf_cptr = dest_cptr(9);
            let sf_id = space.test_slot_cap(destination, 9).unwrap().object_ref;
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

            let hpa = space
                .sharedframe_map(
                    root_h,
                    sf_cptr,
                    PhysAddr::new(VSPACE_ROOT),
                    VA_1G,
                    0,
                    GIG_FLAG | WC,
                )
                .expect("gigantic uc wc install");
            assert_eq!(hpa, F1G_PHYS);
            assert_eq!(
                vmm::PageTableManager::new_for_process(PhysAddr::new(VSPACE_ROOT))
                    .translate(crate::mm::address::VirtAddr::new(VA_1G + 0x8000)),
                Some(PhysAddr::new(F1G_PHYS + 0x8000)),
                "PDPT-PS leaf does not resolve interior offsets"
            );
            let at = pte_flags(VSPACE_ROOT, VA_1G);
            // Double protect — the size_bits-keyed select covers the
            // 1 GiB leaf too (the model's reprotect gained the
            // PDPTE-PS arm mirroring production).
            assert_eq!(
                space
                    .sharedframe_protect(root_h, sf_cptr, GPA_1G, WC)
                    .expect("first protect"),
                1
            );
            assert_eq!(
                space
                    .sharedframe_protect(root_h, sf_cptr, GPA_1G, WC)
                    .expect("second protect"),
                1
            );
            let installs_uc = space
                .sharedframe_object(sf_id)
                .expect("sf")
                .installed()
                .iter()
                .flatten()
                .all(|m| m.uc);
            assert!(installs_uc, "install record lost the uc mark");
            (at, pte_flags(VSPACE_ROOT, VA_1G))
        };
        assert_eq!(
            at_install,
            Some(PTE_WC_PS_RO),
            "gigantic UC+WC install missed PAT_LARGE (bit-7 arm = PS bit → WB)"
        );
        assert_eq!(
            after_protect,
            Some(PTE_WC_PS_RO),
            "gigantic UC+WC leaf did not survive the double protect"
        );
        // Source pins: the UC arm covers both PS granularities; the
        // doc carries the real symbol and no phantom.
        let s = read_anchor(SPACE_RS);
        let map = fn_body(&s, "pub(crate) fn sharedframe_map(");
        let flat_map = flat(map);
        assert!(
            flat_map.contains("huge||gigantic"),
            "the UC arm's leaf-size select does not cover gigantic"
        );
        let amend = read_anchor(AMENDMENT);
        assert!(
            !amend.contains("SHAREDFRAME_MAP_GIANT"),
            "A-D1-7 still names the phantom GIANT symbol"
        );
        assert!(
            amend.contains("SHAREDFRAME_MAP_1G"),
            "A-D1-7 lost the real 1 GiB flag symbol"
        );
    }

    /// F-W5UC-REV-4 closed: the map door's UC arm names the host
    /// PAT-index layer, not the nested-table encodings (which belong
    /// to `gmem_map_iomem`'s door).
    #[test]
    fn f4_uc_arm_comment_names_host_layer() {
        let s = read_anchor(SPACE_RS);
        let map = fn_body(&s, "pub(crate) fn sharedframe_map(");
        assert!(
            !map.contains("NPT PWT|PCD / EPT MT=UC"),
            "UC arm comment still names the NPT/EPT layer"
        );
        assert!(
            map.contains("host PAT index 3"),
            "UC arm comment lost the host PAT-index naming"
        );
    }

    /// The review doc carries the corrective addendum recording
    /// per-finding closure on this head — same convention the
    /// w1..w4 corrective lanes established.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective addendum",
            "corr-w5-sharedframe-uc-iomem",
            "F-W5UC-REV-1",
            "F-W5UC-REV-2",
            "F-W5UC-REV-3",
            "F-W5UC-REV-4",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, MODS/ROWS/END lib.rs
    /// admissions, own sidecar fields, named lane doc, the §13
    /// record-class errata row, TRACK-U census re-aim at merged tip.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w5-sharedframe-uc-iomem |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w5-sharedframe-uc-iomem |"))
            .expect("corr row");
        assert!(
            own_row.contains("size_bits") && own_row.contains("dma-bound"),
            "corr row lost the fix names"
        );
        // The impl/rev rows' Evidence cells record the correction.
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w5-sharedframe-uc-iomem |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w5-sharedframe-uc-iomem |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w5-sharedframe-uc-iomem")
                && rev_row.contains("corr-w5-sharedframe-uc-iomem"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w5_sharedframe_uc_iomem\","));
        assert!(lib.contains("\"| corr-w5-sharedframe-uc-iomem |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w5_sharedframe_uc_iomem;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w5_sharedframe_uc_iomem;"));
        assert!(successor_admits("| corr-w5-sharedframe-uc-iomem |"));
        // The §13 record carries this lane's record-class errata row.
        let freeze = read_anchor(FREEZE_MD);
        assert!(
            freeze.contains("w5-sharedframe-uc-iomem-corr (F-W5UC-REV"),
            "§13 lost the corr errata row"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W5UC-REV-1", "REVISE", "host-model"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w5-sharedframe-uc-iomem", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w5-sharedframe-uc-iomem): +1 corr END row at merged tip */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w5_sharedframe_uc_iomem::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
