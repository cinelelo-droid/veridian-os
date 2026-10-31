//! Corrective pins closing rev/w6-gmem-large-map's four note-class
//! findings (docs/reviews/REVIEW_W6_GMEM_LARGE_MAP.md — SOUND
//! 0c/0M/0m/4n) on `corr/w6-gmem-large-map`, PR into
//! `wave1/integration`:
//!
//!   F-W6GLM-REV-1 (n): TRACK-U's `| w6-gmem-large-map |` pins cell
//!       claimed "11 tests" while the module carries 12 `#[test]` fns.
//!       Fixed: the cell re-aimed to "12 tests".
//!   F-W6GLM-REV-2 (n): `gmem_map_range`'s own `///` doc block in
//!       kernel/src/cap/space.rs still contracted a pure-4 KiB door
//!       while the abi twins were re-aimed. Fixed: the block names
//!       the A-D1-9 leaf arm — a head slot holding a 2 MiB / 1 GiB
//!       `Frame` cap commits one 512- / 262144-page leaf interval
//!       through `map_leaf`, the `page_count` vs window-slots span
//!       bound applying to the 4 KiB arm only.
//!   F-W6GLM-REV-3 (n): the lane pin's "empty head" leg fired the
//!       span bound (`page_count > window_slots − slot_base`) instead
//!       of reaching the named empty-slot refusal. Fixed: the leg
//!       uses `page_count = 1 ≤ 16 − 7` so the walk reads empty slot
//!       7 and asserts the verbatim `InvalidMapping("window slot is
//!       empty")` rather than an either-class union.
//!   F-W6GLM-REV-4 (n): `unmap_range_reverse`'s leaf-unit sweep was
//!       source-needled only. Fixed: `leaf_arm_refusals` carries a
//!       runtime leg driving `GMEM_MAP_RANGE_FAIL_AFTER` = 0 on the
//!       ModelOnly arm — the failed leaf commit unwinds in one
//!       leaf-unit call (trace == `[gpa_base]`, no tracker interval).

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w6_gmem_large_map.rs";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w6_gmem_large_map.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W6_GMEM_LARGE_MAP.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W6_GMEM_LARGE_MAP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w6-gmem-large-map.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const PERMS_RW: u8 =
        crate::syscall::GMAP_PERM_READ as u8 | crate::syscall::GMAP_PERM_WRITE as u8;
    const HUGE_PAGES: u64 = 512;
    const GPA_2M_A: u64 = 0x40_0000;
    const F2M_SLOT: usize = 30;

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

    /// Vm + derived GuestMemory + an empty window CNode (radix
    /// `window_radix`) — the same fixture the lane file carries.
    /// Returns `(gmem_id, gmem_cptr, window_cptr)`.
    fn model_vm_with_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        window_radix: u8,
    ) -> (u64, u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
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
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        let window = space.test_create_cnode(window_radix).expect("window CNode");
        space
            .test_insert_cap(
                destination,
                10,
                Capability::new(CapType::CNode, CapRights::WRITE, window),
            )
            .expect("window cnode cap");
        (gmem_id, dest_cptr(8), dest_cptr(10))
    }

    /// Copy a root-held frame cap into window slot `wslot`.
    fn window_frame(space: &mut CapabilitySpace, root: u64, frame_slot: usize, wslot: usize) {
        space
            .test_copy_cap(root, frame_slot as u64, dest_cptr(10), wslot)
            .expect("copy frame into window");
    }

    // ── F-W6GLM-REV-1 ───────────────────────────────────────────────

    /// The lane TRACK-U row's pins cell names the module's real test
    /// count — and the module really does carry 12 `#[test]` fns.
    #[test]
    fn f1_tracku_pin_cell_names_12_tests() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|line| line.starts_with("| w6-gmem-large-map |"))
            .expect("lane TRACK-U row");
        assert!(
            row.contains("12 tests"),
            "F-W6GLM-REV-1 residual: pins cell still undercounts"
        );
        let pins = read_anchor(LANE_PINS);
        let test_fns = pins.matches("#[test]").count();
        assert_eq!(test_fns, 12, "module test-fn census drifted");
    }

    // ── F-W6GLM-REV-2 ───────────────────────────────────────────────

    /// `gmem_map_range`'s own `///` doc block names the leaf arm it
    /// now heads — the same walk-back extraction the defect pin ran.
    #[test]
    fn f2_gmem_map_range_doc_names_leaf_arm() {
        let s = read_anchor(SPACE_RS);
        let sig_at = s
            .find("pub(crate) fn gmem_map_range(")
            .expect("gmem_map_range sig");
        let mut doc_lines: Vec<&str> = Vec::new();
        for line in s[..sig_at].lines().rev() {
            let t = line.trim_start();
            if t.starts_with("///") {
                doc_lines.push(line);
            } else if doc_lines.is_empty() {
                continue;
            } else {
                break;
            }
        }
        let doc = doc_lines.join("\n");
        assert!(!doc.is_empty(), "doc block must exist");
        assert!(
            doc.contains("leaf") || doc.contains("A-D1-9"),
            "F-W6GLM-REV-2 residual: the door's own contract still \
             describes a pure-4 KiB walk"
        );
    }

    // ── F-W6GLM-REV-3 ───────────────────────────────────────────────

    /// Text leg: the lane pin file names the verbatim empty-slot
    /// refusal string — the either-class union is gone.
    #[test]
    fn f3_pin_file_names_verbatim_refusal() {
        let pins = read_anchor(LANE_PINS);
        assert!(
            pins.contains("window slot is empty"),
            "F-W6GLM-REV-3 residual: no leg asserts the verbatim \
             empty-slot refusal"
        );
    }

    /// Runtime leg: re-derived on this head — a radix-4 window whose
    /// head of the addressed range (slot 7) is empty, with
    /// `page_count = 1 ≤ 16 − 7` so the span bound stays silent and
    /// the walk reads the empty slot, refuses verbatim.
    #[test]
    fn f3_empty_head_reaches_verbatim_refusal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame");
        window_frame(&mut space, root, F2M_SLOT, 0);
        let root_h = crate::cnode_h(&*space, root);
        let r = space.gmem_map_range(root_h, gmem_cptr, window_cptr, GPA_2M_A, 1, 7, PERMS_RW);
        match r {
            Err(VmmError::InvalidMapping(msg)) => {
                assert_eq!(msg, "window slot is empty", "verbatim empty-slot refusal")
            }
            other => panic!("F-W6GLM-REV-3 residual: empty head gave {other:?}"),
        }
        assert_eq!(
            space.gmem_object(gmem_id).expect("gmem").mappings.len(),
            0,
            "nothing committed"
        );
    }

    // ── F-W6GLM-REV-4 ───────────────────────────────────────────────

    /// Text leg: the lane pin file drives the unwind seam by name.
    #[test]
    fn f4_pin_file_drives_fail_after() {
        let pins = read_anchor(LANE_PINS);
        assert!(
            pins.contains("GMEM_MAP_RANGE_FAIL_AFTER"),
            "F-W6GLM-REV-4 residual: no leaf-arm failure-unwind leg"
        );
    }

    /// Runtime leg: re-derived on this head — FAIL_AFTER = 0 fails the
    /// ModelOnly leaf commit, and the unwind sweep runs in leaf units:
    /// one trace entry at the commit's gpa base, no tracker interval.
    #[test]
    fn f4_leaf_unwind_is_one_leaf_unit() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (gmem_id, gmem_cptr, window_cptr) =
            model_vm_with_window(&mut space, root, destination, 4);
        space
            .test_create_frame_2m(root, F2M_SLOT)
            .expect("2M frame");
        window_frame(&mut space, root, F2M_SLOT, 0);
        let root_h = crate::cnode_h(&*space, root);

        vm::GMEM_UNWIND_TRACE.lock().clear();
        vm::GMEM_MAP_RANGE_FAIL_AFTER.store(0, Ordering::Relaxed);
        let outcome = space.gmem_map_range(
            root_h,
            gmem_cptr,
            window_cptr,
            GPA_2M_A,
            HUGE_PAGES,
            0,
            PERMS_RW,
        );
        vm::GMEM_MAP_RANGE_FAIL_AFTER.store(u64::MAX, Ordering::Relaxed);
        assert!(matches!(outcome, Err(VmmError::InvalidMapping(_))));
        let got: Vec<u64> = vm::GMEM_UNWIND_TRACE.lock().iter().copied().collect();
        assert_eq!(
            got,
            vec![GPA_2M_A],
            "a leaf commit unwinds in one leaf-unit call, not a \
             512-page sweep"
        );
        assert_eq!(
            space.gmem_object(gmem_id).expect("gmem").mappings.len(),
            0,
            "a failed leaf commit lands no tracker interval"
        );
    }

    // ── bookkeeping ─────────────────────────────────────────────────

    /// The review's four expected-red defect pins sit in the rev file
    /// asserting exactly the shapes this correction lands — this
    /// suite's run is their green evidence. Re-derive each fix's
    /// source anchors here so the pin proves the defects are fixed,
    /// not just that the file names them.
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_n_w6glm_rev1_tracku_pin_cell_names_12_tests",
            "defect_n_w6glm_rev2_gmem_map_range_doc_names_leaf_arm",
            "defect_n_w6glm_rev3_empty_head_leg_reaches_empty_slot_refusal",
            "defect_n_w6glm_rev4_leaf_unwind_runtime_leg",
        ] {
            assert!(rev.contains(needle), "rev file lost {needle}");
        }
        // F-1: the re-aimed cell.
        let tracker = read_anchor(TRACKER);
        assert!(tracker
            .lines()
            .find(|line| line.starts_with("| w6-gmem-large-map |"))
            .expect("lane row")
            .contains("12 tests"));
        // F-2/F-3/F-4 anchors re-derived in the per-finding pins above.
        let pins = read_anchor(LANE_PINS);
        assert!(pins.contains("window slot is empty"));
        assert!(pins.contains("GMEM_MAP_RANGE_FAIL_AFTER"));
    }

    /// Corrective addendum on the review doc names all four findings
    /// and this lane.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w6-gmem-large-map",
            "F-W6GLM-REV-1",
            "F-W6GLM-REV-2",
            "F-W6GLM-REV-3",
            "F-W6GLM-REV-4",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, impl/rev Evidence cells
    /// amended, MODS/ROWS/END lib.rs admissions, own sidecar fields,
    /// corr lane doc, TRACK-U census, and the merged-head recount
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
            last_row.starts_with("| corr-w6-gmem-large-map |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w6-gmem-large-map |"))
            .expect("corr row");
        assert!(
            own_row.contains("158,670" /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): merged-tip total */) /* Re-aim (merge-w7-dma-bind-perms) */ && own_row.contains("window slot is empty"),
            "corr row lost the fix names"
        );
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w6-gmem-large-map |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w6-gmem-large-map |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w6-gmem-large-map")
                && rev_row.contains("corr-w6-gmem-large-map"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w6_gmem_large_map\","));
        assert!(lib.contains("\"| corr-w6-gmem-large-map |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w6_gmem_large_map;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w6_gmem_large_map;"));
        assert!(successor_admits("| corr-w6-gmem-large-map |"));
        // Merged-head census: kernel/src LoC recount cells carry the
        // corr arm as provenance (the tip's live arm stays first per
        // merge convention).
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"161_421\", /* Re-aim (sweep-w16-census): kernel/src recount 161_249 -> 161_421 at sweep tip; 248 files / 645 unsafe / 141 asm */" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */),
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
            total.contains("corr-w6-gmem-large-map"),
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
        for needle in [
            "F-W6GLM-REV-1",
            "F-W6GLM-REV-2",
            "F-W6GLM-REV-3",
            "F-W6GLM-REV-4",
            "SOUND",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w6-gmem-large-map", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w6-gmem-large-map): merged tip recount 503 */ /* Re-aim (corr-w6-gmem-large-map): +1 corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
        );
    }
}
