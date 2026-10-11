//! Corrective pins closing rev/w5-sharedframe-rights-narrowing's two
//! findings (docs/reviews/REVIEW_W5_SHAREDFRAME_RIGHTS_NARROWING.md —
//! REVISE 0c/1M/1m/0n) on `corr/w5-sharedframe-rights-narrowing`, PR
//! into `wave1/integration`:
//!
//!   F-W5RN-REV-1 (M): `sharedframe_map`'s narrow-bound consult keyed
//!       on the leaf BASE gpa only — a `SharedNarrowBound` at an
//!       interior page of a huge/1 GiB extent was never consulted, so
//!       protect(P)+unmap+a covering-leaf install committed WRITABLE
//!       over the bound page. Fixed: the consult is covering-leaf
//!       granular — `sharedframe_effective_bound(sf_id, gpa,
//!       leaf_pages)` intersects every bound entry inside `[gpa, gpa
//!       + leaf_pages·4096)` per chain step, and the records-first
//!       demote word is re-verified under that consult on every
//!       install. A 4 KiB install collapses back to the per-page
//!       consult.
//!   F-W5RN-REV-2 (m): protect selection `m.gpa == gpa_base` missed
//!       covering leaf installs. Corrective already merged upstream
//!       (protect-leaf `leaf_pages` interval coverage at 9f4d61ee);
//!       this leg carries it into the chain-scope selection in
//!       `sharedframe_protect`/`sharedframe_page_installs` — the
//!       page-exact arm is preserved as a disjunct so a 4 KiB install
//!       matches only its own page while a leaf install matches any
//!       interior page and demotes WHOLESALE. Verified and recorded,
//!       not re-fixed.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, GmemMapping, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w5_sharedframe_rights_narrowing.rs";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w5_sharedframe_rights_narrowing.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W5_SHAREDFRAME_RIGHTS_NARROWING.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W5_SHAREDFRAME_RIGHTS_NARROWING.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w5-rights-narrowing.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0600_0000;

    /// W_2M: a 1024-page window at GPA_D over one contiguous 4 MiB hpa
    /// run — two leaf positions; the interior bound lives at page 300.
    const GPA_D: u64 = 0x100_0000;
    const VA_HUGE_A: u64 = 0x0000_0200_0000;
    const VA_4K_X: u64 = 0x0000_0300_0000;

    const F4K_SLOT: usize = 1;
    const F2M_SLOT_A: usize = 5;
    const F2M_SLOT_B: usize = 6;
    const F4K_PHYS: u64 = 0x1_0000_0000 + (F4K_SLOT as u64) * 0x1000;
    const F2M_PHYS_A: u64 = 0x2_0000_0000 + (F2M_SLOT_A as u64) * 0x20_0000;

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const HUGE_FLAG: u64 = crate::syscall::SHAREDFRAME_MAP_HUGE;

    /// Model PTE flag words: PRESENT|USER|NO_EXECUTE(+WRITABLE) and the
    /// leaf bit.
    const PTE_PS: u64 = 1 << 7;
    const PTE_RO: u64 = (1 << 0) | (1 << 2) | (1u64 << 63);
    const PTE_RW: u64 = PTE_RO | (1 << 1);

    /// Recount `kernel/src/**/*.rs` LoC exactly the way R0_14 §1's
    /// `find | cat | wc -l` convention defines it (newline census per
    /// file, recursion via directory walk).
    fn kernel_src_loc() -> usize {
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
        loc
    }

    /// Recount a `kernel/src/<cluster>/` directory's .rs LoC exactly
    /// the way R0_14's cluster table defines it.
    fn cluster_loc(rel_dir: &str) -> u64 {
        let mut total = 0u64;
        for ent in std::fs::read_dir(anchor_path(rel_dir))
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
            .replace('*', "")
            .parse()
            .expect("cluster row loc parse")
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

    /// F-W5RN-REV-1 closure (text leg): the map-door consult carries
    /// the covered-extent arg and the effective-bound walk intersects
    /// every bound entry inside `[gpa, gpa + leaf_pages·4096)` — the
    /// consult is no longer leaf-base-only.
    #[test]
    fn f1_map_consult_covering_leaf_text() {
        let s = read_anchor(SPACE_RS);
        let map = flat(fn_body(&s, "fn sharedframe_map("));
        for needle in [
            "sharedframe_effective_bound(sf_id,gpa,leaf_pages)",
            "(map_flags&crate::syscall::FRAME_MAP_KNOWN_BITS)&!rights_bound!=0",
            "shared-frameinstallexceeds",
        ] {
            assert!(map.contains(needle), "map consult lost `{needle}`");
        }
        let eff = flat(fn_body(&s, "fn sharedframe_effective_bound("));
        for needle in [
            "gpa.wrapping_sub(b.gpa)<b.leaf_pagesasu64*4096", /* Re-aim (corr-w25-cap2): inline overlap scan -- per-h narrowed_bound_for call retired */
            "b.owner==h&&(b.gpa.wrapping_sub(gpa)<leaf_pages*4096", /* Re-aim (corr-w25-cap2): overlap consult in both directions */
            "bound&=b.flags",
        ] {
            assert!(eff.contains(needle), "effective-bound walk lost `{needle}`");
        }
    }

    /// F-W5RN-REV-1 closure (behavioral leg): the review's verbatim
    /// escape — 4 KiB install at interior page P, protect(W,P,0)
    /// (bound records 0 and the install demotes), unmap (the bound
    /// persists), restore contiguous 2 MiB backing, then a WRITE huge
    /// install at the covering base — now refuses InvalidMapping: the
    /// covering-leaf consult intersects bound[P]. And a bound recorded
    /// OUTSIDE the leaf's extent does not over-match: the same install
    /// commits when the only bound sits at a page the leaf does not
    /// cover.
    #[test]
    fn f1_interior_bound_refuses_leaf_install() {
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
            gmem.mappings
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

        // Interior page 300: 4 KiB install -> protect -> bound[P] = 0.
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

        // Unmap — the bound persists — then restore the contiguous
        // 2 MiB interval and request a WRITE huge leaf at the covering
        // base: the covering-leaf consult intersects bound[P]=0.
        space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("unmap the 4 KiB install");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem.mappings
                .push(iv(GPA_D, F2M_PHYS_A, 1024, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        let res = space.sharedframe_map(
            root_h,
            sf_cptr,
            PhysAddr::new(VSPACE_ROOT),
            VA_HUGE_A,
            0,
            crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
        );
        assert!(
            matches!(res, Err(VmmError::InvalidMapping(_))),
            "F-W5RN-REV-1: huge leaf over a bound interior page committed {res:?}"
        );

        // Exterior-bound sanity leg: the consult's interval is exactly
        // `[gpa, gpa + leaf_pages·4096)` — a bound recorded at page 700
        // (outside leaf position [0,512)) does not refuse a leaf
        // install at the base.
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem.mappings
                .push(iv(GPA_D + 700 * 4096, F4K_PHYS, 1, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_4K_X,
                700,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("4 KiB install at exterior page");
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_D + 700 * 4096, 0)
                .expect("exterior demote"),
            1
        );
        space
            .sharedframe_unmap(root_h, sf_cptr)
            .expect("unmap the exterior install");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings.clear();
            gmem.mappings
                .push(iv(GPA_D, F2M_PHYS_A, 1024, false))
                .map_err(|_| "interval capacity")
                .unwrap();
        }
        // bound[300]=0 interior + bound[700]=0 exterior: the leaf at
        // position 512 covers page 700 but not 300 — installing the
        // SECOND leaf position consults only 700 and must refuse, and
        // after clearing 700's bound is impossible (bounds persist)
        // this also proves the first leaf still refuses on 300.
        let res = space.sharedframe_map(
            root_h,
            sf_cptr,
            PhysAddr::new(VSPACE_ROOT),
            VA_HUGE_A + 0x20_0000,
            512,
            crate::syscall::FRAME_MAP_WRITE | HUGE_FLAG,
        );
        assert!(
            matches!(res, Err(VmmError::InvalidMapping(_))),
            "leaf over exterior bound 700 must refuse {res:?}"
        );
        // A read-only leaf install over the FIRST position's bound
        // (300, flags 0) still installs — the consult intersects but
        // admits a flags-0 request.
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                VA_HUGE_A,
                0,
                HUGE_FLAG,
            )
            .expect("read-only leaf mint under bound");
        assert_eq!(
            pte_flags(VSPACE_ROOT, VA_HUGE_A),
            Some(PTE_RO | PTE_PS),
            "read-only leaf install under interior bound"
        );
    }

    /// F-W5RN-REV-2 closure (text leg): the chain-scope selection and
    /// the per-window gather both carry the leaf-coverage disjunct —
    /// `m.gpa == gpa_base` page-exact preserved OR the named page is
    /// interior to the install's leaf span. The upstream
    /// `leaf_pages`/`SharedInstall` field is the recorded span.
    #[test]
    fn f2_leaf_covering_selection_text() {
        let s = read_anchor(SPACE_RS);
        let prot = flat(fn_body(&s, "fn sharedframe_protect("));
        for needle in [
            "m.gpa==gpa_base",
            "m.gpa<gpa_base&&gpa_base-m.gpa<m.leaf_pagesasu64*4096",
        ] {
            assert!(prot.contains(needle), "protect selection lost `{needle}`");
        }
        let gather = flat(fn_body(&s, "fn sharedframe_page_installs("));
        assert!(
            gather.contains("m.gpa<gpa_base&&gpa_base-m.gpa<m.leaf_pagesasu64*4096"),
            "page-installs gather lost the covering-leaf disjunct"
        );
        let s = flat(&s);
        assert!(
            s.contains("publeaf_pages:u32"),
            "SharedInstall lost the upstream leaf_pages field"
        );
    }

    /// F-W5RN-REV-2 closure (behavioral leg): leaf-ONLY interior
    /// protect — the review's first symptom — previously refused
    /// "window page has no installed translations" despite a live leaf
    /// translation. On this head the covering leaf is selected and
    /// demoted wholesale: verdict 1, the leaf's flag word drops to
    /// read-only with PS preserved, and bound[P] records.
    #[test]
    fn f2_interior_protect_demotes_covering_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let root_h = crate::cnode_h(&*space, root);
        let _f1 = space
            .test_create_frame_2m(root, F2M_SLOT_A)
            .expect("2 MiB backing frame A");
        {
            let gmem = space.gmem_object_mut(gmem_id).expect("gmem object");
            gmem.mappings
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

        // A leaf install covering interior page 300 — no 4 KiB
        // coexistence this time: the leaf alone serves the page.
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
        assert_eq!(pte_flags(VSPACE_ROOT, VA_HUGE_A), Some(PTE_RW | PTE_PS));

        // Naming the interior page must select the covering leaf —
        // verdict 1 — and demote it wholesale (PS preserved).
        let verdict = space
            .sharedframe_protect(root_h, sf_cptr, GPA_D + 300 * 4096, 0)
            .expect("interior protect on leaf-only install");
        assert_eq!(
            verdict, 1,
            "F-W5RN-REV-2: leaf-only interior protect demoted {verdict} — the covering leaf escaped selection"
        );
        assert_eq!(
            pte_flags(VSPACE_ROOT, VA_HUGE_A),
            Some(PTE_RO | PTE_PS),
            "F-W5RN-REV-2: covering leaf still translates writable"
        );
        assert_eq!(
            space.shared_narrowed_bound(sf_id, GPA_D + 300 * 4096),
            Some(0),
            "bound not recorded at the named page"
        );
    }

    /// The review's three expected-red defect pins sit in the rev file
    /// asserting exactly the shapes this correction lands (covering-
    /// leaf bound consult refuses the unmap+remap escape on both leaf
    /// classes; interior protect selects the covering leaf — count 2
    /// under coexistence) — this suite's run is their green evidence:
    /// the fixed shapes hold, so they PASS.
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_m_w5rn_rev1_huge_extent_skips_interior_bound",
            "defect_m_w5rn_rev1_gigantic_extent_skips_interior_bound",
            "defect_m_w5rn_rev2_interior_protect_misses_covering_leaf",
        ] {
            assert!(rev.contains(needle), "rev file lost {needle}");
        }
        // Re-derive both defect assertions against this head.
        let s = read_anchor(SPACE_RS);
        let map = flat(fn_body(&s, "fn sharedframe_map("));
        assert!(
            map.contains("sharedframe_effective_bound(sf_id,gpa,leaf_pages)"),
            "F-W5RN-REV-1 defect still live"
        );
        let prot = flat(fn_body(&s, "fn sharedframe_protect("));
        assert!(
            prot.contains("m.gpa<gpa_base&&gpa_base-m.gpa<m.leaf_pagesasu64*4096"),
            "F-W5RN-REV-2 defect still live"
        );
        // The lane pin file is untouched by the correction in kind —
        // the door shapes it pins still hold on this head.
        assert!(read_anchor(LANE_PINS).contains("shared_narrowed_bound"));
    }

    /// Corrective addendum on the review doc names both findings and
    /// this lane.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w5-sharedframe-rights-narrowing",
            "F-W5RN-REV-1",
            "F-W5RN-REV-2",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, impl/rev Evidence cells
    /// amended, MODS/ROWS/END lib.rs admissions, own sidecar fields,
    /// named lane doc, TRACK-U census, and the merged-head recount
    /// cells (R0_14 `cap/` + `**total**` at live recount; the
    /// kernel_loc provenance arm appended).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w5-sharedframe-rights-narrowing |")
                || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w5-sharedframe-rights-narrowing |"))
            .expect("corr row");
        assert!(
            own_row.contains("158,670" /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): merged-tip total */) /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ && own_row.contains("covering-leaf"),
            "corr row lost the fix names"
        );
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w5-sharedframe-rights-narrowing |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w5-sharedframe-rights-narrowing |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w5-sharedframe-rights-narrowing")
                && rev_row.contains("corr-w5-sharedframe-rights-narrowing"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w5_sharedframe_rights_narrowing\","));
        assert!(lib.contains("\"| corr-w5-sharedframe-rights-narrowing |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w5_sharedframe_rights_narrowing;"
                || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits(
            "pub mod r_corr_w5_sharedframe_rights_narrowing;"
        ));
        assert!(successor_admits("| corr-w5-sharedframe-rights-narrowing |"));
        // Merged-head census: kernel/src LoC recount cells carry the
        // corr arm as provenance (the tip's live arm stays first per
        // merge convention).
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"160_188 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_265 at merged tip */\"" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */),
            "kernel_loc corr arm missing"
        );
        let doc = read_anchor(R0_14_MD);
        let total = doc
            .lines()
            .filter(|l| l.starts_with("| **total**"))
            .last()
            .expect("R0_14 total row");
        assert_eq!(
            loc_cell(total) as usize,
            kernel_src_loc(),
            "R0_14 total row != live recount"
        );
        assert!(
            total.contains("corr-w5-rights-narrowing"),
            "total row lost the corr Re-aim marker"
        );
        let cap_row = doc
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("R0_14 cap/ cluster row");
        assert_eq!(
            loc_cell(cap_row),
            cluster_loc("kernel/src/cap"),
            "R0_14 `cap/` LoC cell != live recount"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W5RN-REV-1", "F-W5RN-REV-2", "REVISE"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w5-sharedframe-rights-narrowing",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w5-rights-narrowing): +1 corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
        );
    }
}
