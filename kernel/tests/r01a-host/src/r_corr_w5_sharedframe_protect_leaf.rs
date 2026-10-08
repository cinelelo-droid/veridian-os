//! Corrective pins closing rev/w5-sharedframe-protect-leaf's two
//! findings (docs/reviews/REVIEW_W5_SHAREDFRAME_PROTECT_LEAF.md —
//! REVISE 0c/0M/0m/2n) on `corr/w5-sharedframe-protect-leaf`, PR into
//! `wave1/integration`:
//!
//!   F-W5PL-REV-1 (nit): R0_14's appended `**total**` row re-derived
//!       at the merged head's live recount — 153,439 (the lane's
//!       honest +27, now carried on the corr-w5-sharedframe-nested
//!       -re-aimed 153,412 instead of the stale chain).
//!   F-W5PL-REV-2 (nit): the host model's `reprotect_page_expect`
//!       consults covering leaf maps (gigantic then huge) BEFORE the
//!       exact 4 KiB `TRANSLATIONS` row — `match leaf { Some(..) =>
//!       leaf-base flag row, None => exact row }` — matching its own
//!       comment and production's leaf-first walk order.

#[cfg(test)]
mod tests {
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::vmm;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const R0_14_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w5_sharedframe_protect_leaf.rs";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w5_sharedframe_protect_leaf.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W5_SHAREDFRAME_PROTECT_LEAF.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W5_SHAREDFRAME_PROTECT_LEAF.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w5-sharedframe-protect-leaf.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0500_0000;
    /// Model leaf span (`vmm::HUGE_TRANSLATIONS` covers [base, base+2 MiB)).
    const HUGE_SIZE: u64 = 0x20_0000;
    const VA_LEAF: u64 = 0x0000_0200_0000;
    const VA_EXACT: u64 = 0x0000_0100_0000;
    const LEAF_PHYS: u64 = 0x2_0000_0000;
    const STALE_PHYS: u64 = 0x3_0000_0000;

    /// Model PTE flag words (`crate::mm::vmm::PageFlags` consts):
    /// PRESENT|USER|NO_EXECUTE(+WRITABLE).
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
    /// or inside the signature's own indent — same convention the
    /// r_corr_w5_sharedframe_nested sibling carries.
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

    /// F-W5PL-REV-1 closure: R0_14's `**total**` row equals a live
    /// `find kernel/src -name '*.rs' | xargs cat | wc -l` recount of
    /// the merged head, and the `cap/` cluster cell that carries the
    /// lane's +27 matches its own live recount — the whole row is
    /// back on the doc's §1 convention.
    #[test]
    fn f1_r014_total_reaimed_at_live_recount() {
        let doc = read_anchor(R0_14_MD);
        let totals: Vec<&str> = doc
            .lines()
            .filter(|l| l.starts_with("| **total**"))
            .collect();
        assert_eq!(totals.len(), 1, "R0_14 gained duplicate total rows");
        let total = totals[0];
        let live = kernel_src_loc();
        assert_eq!(
            loc_cell(total) as usize,
            live,
            "F-W5PL-REV-1: R0_14 total row != live recount ({live})"
        );
        assert!(
            total.contains("corr-w5-sharedframe-protect-leaf"),
            "total row lost the corr Re-aim marker"
        );
        let cap_row = doc
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("R0_14 cap/ cluster row");
        assert_eq!(
            loc_cell(cap_row),
            cluster_loc("kernel/src/cap"),
            "F-W5PL-REV-1: R0_14 `cap/` LoC cell != live recount"
        );
    }

    /// F-W5PL-REV-2 closure (text leg): the model's select arm matches
    /// `leaf` first — a covering leaf's flag row at its base — and the
    /// exact 4 KiB `TRANSLATIONS` consult sits inside the `None` arm.
    #[test]
    fn f2_model_selects_leaf_first_text() {
        let s = read_anchor(LIB);
        let body = fn_body(&s, "pub fn reprotect_page_expect(");
        let fb = flat(body);
        assert!(
            fb.contains("=matchleaf{"),
            "F-W5PL-REV-2: model still consults the exact row before leaf"
        );
        let leaf_arm = fb.find("=matchleaf{").unwrap();
        let exact_consult = fb.find("TRANSLATIONS.lock().get").unwrap();
        assert!(
            leaf_arm < exact_consult,
            "exact 4 KiB consult still ordered before the leaf match"
        );
    }

    /// F-W5PL-REV-2 closure (behavioral leg): seed the model state no
    /// served door can produce — a covering 2 MiB leaf AND a stale
    /// exact 4 KiB row at an interior vaddr carrying a different
    /// phys — and drive `reprotect_page_expect` for the leaf's own
    /// phys. Exact-first order reports `PhysMismatch(stale)`; the
    /// corrected leaf-first order reprotects the leaf wholesale and
    /// lands the new flag word at the LEAF BASE, leaving the stale
    /// exact row untouched. A vaddr with only an exact row still
    /// reprotects at its own base — page-exact semantics preserved.
    #[test]
    fn f2_model_selects_leaf_first_behavioral() {
        let _g = TEST_LOCK.lock().unwrap();
        vmm::reset_vspaces();
        let root = VSPACE_ROOT;
        // A committed 2 MiB leaf [VA_LEAF, VA_LEAF+2 MiB) -> LEAF_PHYS.
        vmm::HUGE_TRANSLATIONS
            .lock()
            .insert((root, VA_LEAF), LEAF_PHYS);
        vmm::TRANSLATION_FLAGS
            .lock()
            .insert((root, VA_LEAF), PTE_RW);
        // A stale exact row interior to the leaf — production can
        // never express both (the leaf slot IS the leaf or a table
        // pointer), which is exactly why the old order was
        // door-unreachable; here it makes the consult order
        // observable.
        let interior = VA_LEAF + 0x3000;
        vmm::TRANSLATIONS
            .lock()
            .insert((root, interior), STALE_PHYS);
        vmm::TRANSLATION_FLAGS
            .lock()
            .insert((root, interior), PTE_RW);
        // An exact-only row outside any leaf coverage.
        vmm::TRANSLATIONS
            .lock()
            .insert((root, VA_EXACT), STALE_PHYS + 0x1000);
        vmm::TRANSLATION_FLAGS
            .lock()
            .insert((root, VA_EXACT), PTE_RW);

        let mut pt = vmm::PageTableManager::new_for_process(PhysAddr::new(root));
        let ro = vmm::PageFlags::PRESENT | vmm::PageFlags::USER | vmm::PageFlags::NO_EXECUTE;
        // Interior page of the leaf: leaf-first order re-flags at the
        // leaf base and returns the leaf's phys.
        assert_eq!(
            pt.reprotect_page_expect(VirtAddr::new(interior), PhysAddr::new(LEAF_PHYS), ro,),
            Ok(vmm::ExpectReprotect::Reprotected(PhysAddr::new(LEAF_PHYS)))
        );
        assert_eq!(
            vmm::TRANSLATION_FLAGS.lock().get(&(root, VA_LEAF)).copied(),
            Some(PTE_RO | (1 << 7)),
            "leaf-base flag word not demoted"
        );
        assert_eq!(
            vmm::TRANSLATION_FLAGS
                .lock()
                .get(&(root, interior))
                .copied(),
            Some(PTE_RW),
            "stale exact row must stay untouched"
        );
        // Exact-only row still hits the TRANSLATIONS consult.
        assert_eq!(
            pt.reprotect_page_expect(
                VirtAddr::new(VA_EXACT),
                PhysAddr::new(STALE_PHYS + 0x1000),
                ro,
            ),
            Ok(vmm::ExpectReprotect::Reprotected(PhysAddr::new(
                STALE_PHYS + 0x1000
            )))
        );
        assert_eq!(
            vmm::TRANSLATION_FLAGS
                .lock()
                .get(&(root, VA_EXACT))
                .copied(),
            Some(PTE_RO),
            "exact-row flag word not demoted"
        );
    }

    /// The review's two expected-red defect pins sit in the rev file
    /// asserting exactly the shapes this correction lands (no
    /// `153,345` total row; `match leaf` first) — this suite's run is
    /// their green evidence: the fixed shapes hold, so they PASS.
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_n_w5pl_rev1_r0_14_head_total_stale",
            "defect_n_w5pl_rev2_model_exact_before_leaf",
        ] {
            assert!(rev.contains(needle), "rev file lost {needle}");
        }
        // Re-derive both defect assertions against this head.
        let doc = read_anchor(R0_14_MD);
        let last_total = doc
            .lines()
            .filter(|l| l.starts_with("| **total**"))
            .last()
            .expect("R0_14 total row");
        assert!(
            !last_total.contains("153,345"),
            "F-W5PL-REV-1 defect still live"
        );
        let s = read_anchor(LIB);
        let body = fn_body(&s, "pub fn reprotect_page_expect(");
        assert!(
            flat(body).contains("=matchleaf{"),
            "F-W5PL-REV-2 defect still live"
        );
        // The lane pin file is untouched by the correction — the
        // production door shapes it pins are unchanged.
        assert!(read_anchor(LANE_PINS).contains("leaf_pages"));
    }

    /// Corrective addendum on the review doc names both findings and
    /// this lane.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w5-sharedframe-protect-leaf",
            "F-W5PL-REV-1",
            "F-W5PL-REV-2",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, impl/rev Evidence cells
    /// amended, MODS/ROWS/END lib.rs admissions, own sidecar fields,
    /// named lane doc, TRACK-U census, the central recount cell
    /// unchanged on this head.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w5-sharedframe-protect-leaf |")
                || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w5-sharedframe-protect-leaf |"))
            .expect("corr row");
        assert!(
            own_row.contains("153,439") && own_row.contains("leaf-first"),
            "corr row lost the fix names"
        );
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w5-sharedframe-protect-leaf |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w5-sharedframe-protect-leaf |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w5-sharedframe-protect-leaf")
                && rev_row.contains("corr-w5-sharedframe-protect-leaf"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w5_sharedframe_protect_leaf\","));
        assert!(lib.contains("\"| corr-w5-sharedframe-protect-leaf |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w5_sharedframe_protect_leaf;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits(
            "pub mod r_corr_w5_sharedframe_protect_leaf;"
        ));
        assert!(successor_admits("| corr-w5-sharedframe-protect-leaf |"));
        // Central recount cell carries the merged head — the corr
        // itself moves 0 kernel/src LoC.
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"161_421\", /* Re-aim (sweep-w16-census): kernel/src recount 161_249 -> 161_421 at sweep tip; 248 files / 645 unsafe / 141 asm */" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */),
            "central recount cell drifted"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W5PL-REV-1", "F-W5PL-REV-2", "REVISE"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w5-sharedframe-protect-leaf",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w5-sharedframe-protect-leaf): +1 corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w5_sharedframe_protect_leaf::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
