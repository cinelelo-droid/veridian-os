//! CORRECTIVE leg -- lane `corr-w16-unsafe-docs` closing all four
//! findings of the hostile review `rev-w16-unsafe-docs` (verdict
//! REVISE -- 0c / 0M / 2m / 2n,
//! `docs/reviews/REVIEW_W16_UNSAFE_DOCS.md`, review PR #224 of
//! impl lane PR #222). Branched off `wave1/integration` tip
//! `f31191a52` carrying the merged rev lane. Every
//! `defect_*_unsafedoc_*` pin in
//! kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs asserts
//! the correct state and flips green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W16UD-REV-1 (m) -- the two `pmm.rs` comments now name the
//!      real guards verified in the code: the CPUID sub-leaf is
//!      bounded by the literal `0..10` cap plus the
//!      `cache_type == 0` early break (no "max-leaf probe" exists
//!      anywhere in the file), and `__kernel_end` is named as the
//!      linker-provided symbol it is -- referenced by address
//!      only, never written.
//!  F-W16UD-REV-2 (m) -- the six template-fill subjects rewritten
//!      with real ones: the direct-mapped LAPIC windows plus the
//!      contract-bounded / constant register offsets (smp.rs x2,
//!      tlb.rs x2, svm.rs x1) and the PMM-owned `frame_a`/`frame_b`
//!      at tlb.rs:742.
//!  F-W16UD-REV-3 (n) -- the `main.rs:342` row honestly
//!      reclassified `uncovered` and the derived census cells
//!      corrected (66 pre-existing / 568 lane / 634 strict total
//!      + 1 uncovered): a new marker was rejected since it would
//!      drift the frozen 586-marker census and the :341/:342
//!      pre-coverage split.
//!  F-W16UD-REV-4 (n) -- the sweep drift attribution now reads
//!      +5 `unsafe {` blocks (vmxrun +4, cap/space +1 via the
//!      `latched.iter().any(..)` closure block), zero new
//!      `unsafe fn`.
//!
//! Corr doc `docs/tracku/W16_UNSAFE_DOCS_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w16-unsafe-docs.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W16_UNSAFE_DOCS.md";
    const CORR_DOC: &str = "docs/tracku/W16_UNSAFE_DOCS_CORR.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W16_UNSAFE_DOCS.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs";
    const LANE_RS: &str = "kernel/tests/r01a-host/src/r_w16_unsafe_docs.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const AMD_VI: &str = "kernel/src/iommu/amd_vi.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w16-unsafe-docs.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w16_unsafe_docs.rs";
    const SWEEP_HEAD: &str = "0bb1b879";
    const LANE_HEAD: &str = "d3572da25";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive); used to read a code region without quoting
    /// whole files.
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    fn is_marker(t: &str) -> bool {
        t.starts_with("// SAFETY:")
            || t.starts_with("// Safety:")
            || t.starts_with("/// SAFETY:")
            || t.starts_with("/// Safety:")
            || t.starts_with("//! SAFETY:")
    }

    fn transparent(t: &str) -> bool {
        t.is_empty()
            || t.starts_with("//")
            || t.starts_with("#[")
            || t.starts_with("/*")
            || t.starts_with('*')
    }

    /// The doc's own adjacency rule: walk up the transparent
    /// comment/attr region above 0-based line `i`; returns the
    /// covering marker's 1-based line, or None when a code line
    /// intervenes.
    fn marker_above(lines: &[&str], i: usize) -> Option<usize> {
        let mut j = i;
        while j > 0 {
            j -= 1;
            let t = lines[j].trim_start();
            if !transparent(t) {
                return None;
            }
            if is_marker(t) {
                return Some(j + 1);
            }
        }
        None
    }

    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo_root())
            .args(["show", &format!("{rev}:{path}")])
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git show {rev}:{path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // === F-1 (m): the two pmm comments name real guards ===

    /// The phantom probe claim is gone and the real bound is
    /// re-derived on the code: the site's own marker names the
    /// `0..10` sub-leaf cap and the `cache_type == 0` early
    /// break, and the file's only cpuid call is the site itself.
    #[test]
    fn corr_rev1_cpuid_bound_is_loop_cap() {
        let pmm = read_anchor(PMM);
        assert!(
            !pmm.contains("max-leaf probe"),
            "the phantom max-leaf probe claim still stands"
        );
        assert_eq!(
            pmm.matches("__cpuid").count(),
            1,
            "no other cpuid probe exists in pmm.rs -- the site's own call is the only one"
        );
        let lines: Vec<&str> = pmm.lines().collect();
        let i = lines
            .iter()
            .position(|l| l.contains("__cpuid_count(4, i)"))
            .expect("the deterministic-parameters cpuid site");
        let m = marker_above(&lines, i).expect("site marker");
        let marker = lines[m - 1];
        assert!(marker.contains("0..10"), "marker names the loop cap");
        assert!(
            marker.contains("cache_type == 0"),
            "marker names the early break"
        );
        // The bounds re-derived from the code, not the prose.
        let loop_ = between(&pmm, "for i in 0..10", "if size > max_cache_size");
        assert!(loop_.contains("__cpuid_count(4, i)"));
        assert!(loop_.contains("cache_type == 0") && loop_.contains("break"));
    }

    /// `__kernel_end` is named as what it is: a linker-provided
    /// symbol referenced by address only -- the write-once-init
    /// claim is gone from the decl's region and nothing in the
    /// file assigns the symbol.
    #[test]
    fn corr_rev1_kernel_end_is_address_only() {
        let pmm = read_anchor(PMM);
        let k = pmm.find("static __kernel_end").expect("__kernel_end decl");
        let region = &pmm[k..pmm.len().min(k + 1400)];
        assert!(
            !region.contains("written once during init"),
            "the write-once claim still stands"
        );
        assert!(region.contains("linker-provided symbol"));
        assert!(region.contains("address only"));
        assert_eq!(
            pmm.matches("__kernel_end =").count(),
            0,
            "a linker symbol is never assigned"
        );
    }

    // === F-2 (m): six subjects now name real things ===

    /// Every template-fill subject is gone and each rewritten
    /// marker carries the real subject verified in the code.
    #[test]
    fn corr_rev2_six_subjects_real() {
        for (f, bad) in [
            (SMP, "`4)` names the window/frame"),
            (SVM, "`4)` names the window/frame"),
            (TLB, "`4)` names the window/frame"),
            (TLB, "`0xA11C_E001_A11C_E001` names the window/frame"),
            (SMP, "`value` names the window/frame"),
        ] {
            assert!(
                !read_anchor(f).contains(bad),
                "{f} still carries the template-fill {bad}"
            );
        }
        let smp = read_anchor(SMP);
        assert_eq!(
            smp.matches("direct-mapped LAPIC window at 0xFEE00000")
                .count(),
            2,
            "lapic_write + lapic_read markers both name the window"
        );
        let svm = read_anchor(SVM);
        assert!(svm.contains("page-aligned LAPIC base probed just above"));
        assert!(svm.contains("0x100..0x270"));
        let tlb = read_anchor(TLB);
        assert!(tlb.contains("constant APIC ID register offset"));
        assert!(tlb.contains("ICR register offsets"));
        assert!(tlb.contains("PMM-owned frames allocated just above"));
    }

    /// The three sole-coverage sites (safe enclosing fns) each
    /// carry a real-subject marker directly above their `unsafe`
    /// block -- the lane's own "real subject or DEFERRED" rule.
    #[test]
    fn corr_rev2_sole_coverage_markers_adjacent() {
        for (f, subj, decl) in [
            (
                TLB,
                "constant APIC ID register offset",
                "pub fn current_apic_id()",
            ),
            (
                TLB,
                "PMM-owned frames allocated just above",
                "pub fn run_r01d_runtime_smoke",
            ),
            (
                SVM,
                "page-aligned LAPIC base probed just above",
                "pub(crate) fn lapic_exit_vector",
            ),
        ] {
            let text = read_anchor(f);
            let lines: Vec<&str> = text.lines().collect();
            let m = lines
                .iter()
                .position(|l| l.trim_start().starts_with("// SAFETY:") && l.contains(subj))
                .unwrap_or_else(|| panic!("{f} marker naming {subj}"));
            let site = (m + 1..lines.len())
                .find(|&j| !transparent(lines[j].trim_start()))
                .expect("line after marker");
            assert!(
                lines[site].contains("unsafe"),
                "{f} marker at :{m} not adjacent to its unsafe site"
            );
            let d = lines[..m]
                .iter()
                .rposition(|l| l.contains(decl))
                .unwrap_or_else(|| panic!("{f} enclosing {decl}"));
            assert!(
                !lines[d].contains("unsafe"),
                "{decl} is a safe enclosing fn -- the marker is sole coverage"
            );
        }
    }

    // === F-3 (n): the :342 row + census cells are honest ===

    /// `main.rs:342` stays uncovered -- a new marker would drift
    /// the frozen 586-marker census and the lane/pre coverage
    /// split -- and the inventory row plus derived cells now say
    /// so honestly: 66 pre-existing, 568 lane-covered (567
    /// marker-adjacent + `amd_vi.rs:279` via the lane contract),
    /// 634 strict total, 1 uncovered.
    #[test]
    fn corr_rev3_main342_row_and_cells_honest() {
        let main = read_anchor(MAIN_RS);
        let lines: Vec<&str> = main.lines().collect();
        let i = lines
            .iter()
            .position(|l| l.contains("(*pm_ptr).as_ref()") && l.contains("unsafe"))
            .expect("main.rs (*pm_ptr).as_ref() site");
        assert!(
            marker_above(&lines, i).is_none(),
            "a code line still intervenes above the :342 site"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc
            .lines()
            .any(|l| l.contains("kernel/src/main.rs:342") && l.contains("uncovered")));
        assert!(!doc
            .lines()
            .any(|l| l.contains("kernel/src/main.rs:342") && l.contains("documented")));
        for cell in [
            "documented pre-lane | 66",
            "comments | 568",
            "**documented total** | **634**",
            "uncovered under the adjacency rule | 1",
        ] {
            assert!(doc.contains(cell), "doc missing corrected cell {cell}");
        }
        for stale in [
            "documented pre-lane | 68",
            "comments | 567",
            "**documented total** | **635**",
        ] {
            assert!(!doc.contains(stale), "doc still carries stale cell {stale}");
        }
        // The re-aim tag landed on the impl pin's stale literals.
        let lane = read_anchor(LANE_RS);
        assert!(lane.contains("Re-aim (corr-w16-unsafe-docs)"));
    }

    /// The lane-covered 568's contract leg re-derived: the
    /// `page_table_leaf` `unsafe fn` decl carries the lane-written
    /// SAFETY contract, and the :279 site inside it has no
    /// adjacent marker of its own -- it leans on the decl
    /// contract, exactly as the corrected cell says.
    #[test]
    fn corr_rev3_amd_vi_contract_leg() {
        let amd = read_anchor(AMD_VI);
        let lines: Vec<&str> = amd.lines().collect();
        let d = lines
            .iter()
            .position(|l| l.contains("unsafe fn page_table_leaf("))
            .expect("unsafe fn page_table_leaf decl");
        let m = marker_above(&lines, d).expect("lane contract marker");
        assert!(
            lines[m - 1].contains("PMM-owned table pages"),
            "the decl contract names the table pages"
        );
        let site = lines
            .iter()
            .position(|l| l.contains("let entry = unsafe { core::ptr::read_volatile(entry_ptr) }"))
            .expect("amd_vi.rs:279 site");
        assert!(site > d, "the site is inside the contracted fn");
        assert!(
            marker_above(&lines, site).is_none(),
            ":279 has no adjacent marker -- contract leg only"
        );
    }

    // === F-4 (n): the drift split is named correctly ===

    /// The +5 sweep drift re-derived per file on the frozen
    /// range the review measured (sweep head -> lane merge
    /// head): both drifted files gained `unsafe {` blocks only
    /// (vmxrun 24->28, cap/space 16->17) and zero `unsafe fn`;
    /// the doc's section 3 says so.
    #[test]
    fn corr_rev4_drift_is_five_unsafe_blocks() {
        for (f, base_want, head_want) in [(VMXRUN, 24usize, 28usize), (CAP_SPACE, 16usize, 17usize)]
        {
            let base = git_show(SWEEP_HEAD, f);
            let head = git_show(LANE_HEAD, f);
            assert_eq!(
                base.matches("unsafe {").count(),
                base_want,
                "{f} base drift"
            );
            assert_eq!(
                head.matches("unsafe {").count(),
                head_want,
                "{f} head drift"
            );
            assert_eq!(
                base.matches("unsafe fn").count(),
                head.matches("unsafe fn").count(),
                "{f} gained an unsafe fn -- the old attribution"
            );
        }
        let doc = read_anchor(LANE_DOC);
        let sec = between(&doc, "## 3.", "## 4.");
        assert!(
            !sec.contains("+1 `unsafe fn`"),
            "the +1 unsafe-fn claim still stands"
        );
        assert!(sec.contains("+5 `unsafe {`"));
        assert!(sec.contains("zero new `unsafe fn`"));
    }

    // === surface discipline: comment-text only ===

    /// The corr delta touched no unsafe surface: the kernel/src
    /// diff vs the merge base is exactly eight same-line
    /// `// SAFETY:` substitutions across four files -- eight
    /// marker lines removed, eight added, zero other bytes, and
    /// no `unsafe` needle inside any rewritten comment -- so
    /// every census quantity (markers, needle counts, per-line
    /// coverage provenance) is identical before and after.
    #[test]
    fn corr_surface_unchanged() {
        // Re-aim (merge corr-w16-unsafe-docs -> tip): post-merge,
        // merge-base(HEAD, integration) IS the merged tip and the live
        // delta collapses to zero. Pin the recorded merge pair instead:
        // 810017c3d^1..810017c3d carries exactly the corr's kernel/src
        // delta (merge conflicts were TRACK-U/lib.rs only).
        let diff = git(&[
            "diff",
            "-U0",
            "810017c3d^1",
            "810017c3d",
            "--",
            "kernel/src",
        ]);
        let (mut adds, mut dels) = (0usize, 0usize);
        let mut files = std::collections::HashSet::new();
        for l in diff.lines() {
            if let Some(rest) = l.strip_prefix("+++ b/") {
                files.insert(rest.to_string());
            } else if l.starts_with('+') && !l.starts_with("+++") {
                adds += 1;
                let t = l[1..].trim_start();
                assert!(t.starts_with("// SAFETY:"), "non-marker insertion: {l}");
                assert!(!t.contains("unsafe"), "needle byte inserted: {l}");
            } else if l.starts_with('-') && !l.starts_with("---") {
                dels += 1;
                assert!(
                    l[1..].trim_start().starts_with("// SAFETY:"),
                    "non-marker deletion: {l}"
                );
            }
        }
        assert_eq!(
            (adds, dels),
            (8usize, 8usize),
            "the corr delta is exactly the eight marker rewrites"
        );
        assert_eq!(files.len(), 4, "four kernel/src files touched");
    }

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo_root())
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // === defect pins + addendum ===

    /// Every `defect_*_unsafedoc_*` pin is present verbatim in
    /// the frozen review file, every finding id is named in the
    /// review doc, and the corrective addendum closes all four.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_unsafedoc_rev1_guard_mechanisms_exist",
            "defect_m_unsafedoc_rev2_marker_subjects_real",
            "defect_n_unsafedoc_rev3_main342_documented_row",
            "defect_n_unsafedoc_rev4_drift_class_wording",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W16UD-REV-{n}")),
                "finding F-W16UD-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 4);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, and the review doc (the addendum included).
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w16-unsafe-docs |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w16-unsafe-docs |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w16_unsafe_docs;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w16_unsafe_docs;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w16_unsafe_docs\""), "MODS admit");
        assert!(lib.contains("\"| corr-w16-unsafe-docs |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=4 {
            assert!(
                corr.contains(&format!("F-W16UD-REV-{n}")),
                "corr doc missing F-W16UD-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
