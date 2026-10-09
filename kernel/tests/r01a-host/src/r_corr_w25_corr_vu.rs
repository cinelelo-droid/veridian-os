//! CORRECTIVE leg -- lane `corr-w25-corr-vu` closing the
//! three open findings of the hostile re-verification
//! `rev-w25-corr-vu` (verdict REVISE -- 0C/0M/0m/3n, report
//! `docs/tracku/reviews/w25-corr-vu.md`; this lane branched
//! off `wave1-integration` tip `a31977f03`, which carries
//! the review's PR-#717 merge and matches the PR-base
//! `wave1/integration` slash tip at branch time, so the
//! authored window and the merge-base coincide). The
//! `defect_*_cvu_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_corr_vu.rs` assert
//! the corrected states; this module re-derives the healed
//! states host-side. Zero edits to the review pin file and
//! zero edits to the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-corr-vu)` section
//! closes the report).
//!
//! Findings + closures:
//!  F-CVU-REV-1 (n) -- REV-3 residual: the kernel-PML4
//!      writer-class claim in vmm.rs still under-enumerated
//!      -- `map_mmio_region` + `rollback_mmio_installs`
//!      reach the RAW `map_page_install`/`rollback_install`
//!      workers under `VMM.lock()` (never a *_no_flush
//!      twin), pci::ecam's `map_ecam_page` is a fourth
//!      unlisted twin caller, and the VMM `self_test`
//!      map->write->unmap cycle writes the kernel tree
//!      likewise unlisted. CLOSED by doc honesty again: the
//!      bullet now names the full three-door set -- the
//!      *_no_flush twins (all four call sites, ECAM
//!      included), the journaled raw workers under the same
//!      `VMM.lock()`, and kernel-tree `map_page`/
//!      `unmap_page` (which take `PAGE_TABLE_EDIT_LOCK`
//!      internally) -- keeping the "VMM.lock() serializes
//!      every kernel-table mut accessor" invariant
//!      verbatim. The frozen sib-corr pin forbids the
//!      literal `ecam.rs` anywhere in vmm.rs, so the ECAM
//!      site is named `pci::ecam`/`map_ecam_page` -- a
//!      documented sub-bullet naming constraint, not an
//!      elision.
//!  F-CVU-REV-2 (n) -- REV-4 residual: the door-path panic
//!      walk was not transitive-clean -- `alloc_zeroed_table`
//!      kept `.expect("Direct map overflow while zeroing
//!      page table")` reachable from SYS_VSPACE_CREATE via
//!      telemetry `map_page` -> `map_page_install` ->
//!      `alloc_table_journaled`. CLOSED in the F-SYS2-4 /
//!      F-VU-REV-4 shape: the checked_add arm is a `let
//!      Some(..) else` path -- serial log, raw
//!      `PMM.lock().free(frame, 0)` (the frame is not yet a
//!      registered table tree, so no walk or journal
//!      applies), `return None`. `alloc_table_journaled`
//!      already maps the None to `Err("page table OOM")`
//!      through `map_page_install` -> `map_page` -> the
//!      telemetry arm, which records `.is_ok()` and reclaims
//!      -- zero panic sites door-reachable.
//!  F-CVU-REV-3 (n) -- REV-5 residual: the confirm
//!      stabilized only `usercopy_recover_rip`; a
//!      same-function disarm+rearm ABA (identical
//!      republished triple) could tear the bounds pair to
//!      (0,E) while recover still re-confirmed R -- a
//!      phantom [0,E) window admitting any kernel rip < E.
//!      CLOSED by the dispatched triple-compare arm (the
//!      seq/epoch-cell alternative is forbidden by the
//!      frozen `corr_rev5_recover_confirm_reread` pin and
//!      by the frozen CpuLocal layout): the confirm now
//!      re-loads start AND end AND recover under ordered
//!      Acquire loads -- in publication order, bounds first,
//!      recover last -- and `continue`s past the record on
//!      ANY mismatch; `return Some(recover_rip)` only rides
//!      a full-triple confirm match.
//!
//! Scope grant honored: the dispatch grants the three defect
//! sites -- `kernel/src/mm/vmm.rs` (REV-1 doc + REV-2 alloc
//! arm) and `kernel/src/arch/x86_64/interrupts.rs` (REV-3
//! reader). `kernel/src/mm/usercopy.rs` needed no bytes (the
//! frozen disarm pins pin its 4x gs:[16]-clear ordering);
//! `kernel/src/arch/x86_64/syscall.rs` needed no bytes (the
//! CpuLocal layout is frozen by the offset_of! pins -- the
//! seq-cell arm was never a legal pick).
//!
//! Corr doc `docs/tracku/CORR_W25_CORR_VU.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-corr-vu.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-corr-vu/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_corr_vu.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `a31977f03..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Placeholder until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "4b7878689";
    /// The wave1-integration tip this lane branches off --
    /// the authored window's start (carries the review's
    /// PR-#717 merge).
    const LANE_FORK: &str = "a31977f0344d0eab0a687b5c53754b4ee9815fcc";
    /// `merge-base` vs the PR base `origin/wave1/integration`
    /// at branch time -- dash and slash tips coincide at
    /// `a31977f03`, so window start and merge-base match.
    const BASE_SHA: &str = "a31977f0344d0eab0a687b5c53754b4ee9815fcc";
    const VMM_RS: &str = "kernel/src/mm/vmm.rs";
    const INT_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_corr_vu.rs";
    const SIB_CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs";
    const SIB_REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_ucv.rs";
    const ALIAS_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_ucv_aliasing.rs";
    const ATOM_PIN: &str = "kernel/tests/r01a-host/src/r_w25_vmm_atomicity.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-corr-vu.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_CORR_VU.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-corr-vu.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-corr-vu.cmd.txt";
    const SIB_SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fix-vspace-ucv.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-corr-vu";

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Slice `src` from the `from` needle to the `to` needle --
    /// the same shape the frozen review pin uses.
    fn span<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let a = pos(src, from);
        assert!(a != usize::MAX, "anchor missing: {from}");
        let b = src[a + 1..]
            .find(to)
            .map(|i| a + 1 + i)
            .unwrap_or(src.len());
        &src[a..b]
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base HEAD origin/wave1/integration` -- the
    /// live base cross-check while the PR is open.
    fn merge_base() -> String {
        git(&["merge-base", "HEAD", "origin/wave1/integration"])
            .trim()
            .to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-CVU-REV-1 (n): the kernel-PML4 writer-class doc
    //        enumerates the full three-door set -- twins,
    //        raw journaled workers, and kernel-tree
    //        map_page/unmap_page.

    /// Re-derived from `kernel/src/mm/vmm.rs`: the doc span
    /// `the WRITER variant` .. `unsafe fn table_at_mut` still
    /// names the frozen `VMM.lock() callers of the
    /// *_no_flush` class + PAGE_TABLE_EDIT_LOCK + the
    /// amd_vi/intel_vtd cites + disjointness AND now names
    /// every door -- `map_mmio_region`, `rollback_mmio_installs`,
    /// `map_page_install`, pci::ecam's `map_ecam_page`, and
    /// the `self_test` kernel-tree cycle. The frozen sib-corr
    /// pin's `!vmm.contains("ecam.rs")` constraint is kept:
    /// the ECAM site is named by module path, not file.
    #[test]
    fn corr_rev1_writer_class_full_set() {
        let vmm = read_anchor(VMM_RS);
        let doc = span(&vmm, "the WRITER variant", "unsafe fn table_at_mut");
        // The frozen pins' literals all still stand.
        for needle in [
            "VMM.lock() callers of the *_no_flush",
            "PAGE_TABLE_EDIT_LOCK",
            "amd_vi.rs",
            "intel_vtd.rs",
            "disjoint",
        ] {
            assert!(doc.contains(needle), "frozen doc literal gone: {needle}");
        }
        // The complete writer set is enumerated (every door
        // the review named, plus the fourth twin caller).
        for needle in [
            "map_mmio_region",
            "rollback_mmio_installs",
            "map_page_install",
            "map_ecam_page",
            "pci::ecam",
            "self_test",
        ] {
            assert!(doc.contains(needle), "writer-class door unnamed: {needle}");
        }
        // The claim no longer pretends the twins alone are
        // the class: it names the journaled machinery AND
        // the kernel-tree map/unmap door.
        assert!(
            doc.contains("map_page`/`unmap_page`") || doc.contains("kernel-tree `map_page`"),
            "kernel-tree map/unmap door unnamed"
        );
        // The sibling-corr pin's literal ban holds -- the
        // ECAM site is `pci::ecam`, never `ecam.rs`.
        assert!(
            !vmm.contains("ecam.rs"),
            "the literal ecam.rs re-entered vmm.rs (frozen pin)"
        );
        // The named sites really are what the doc claims:
        // map_mmio_region reaches map_page_install under
        // VMM.lock(), and map_ecam_page reaches the twins.
        let mmio = span(&vmm, "fn map_mmio_region", "\n}\n");
        assert!(
            mmio.contains("VMM.lock()") && mmio.contains("map_page_install"),
            "map_mmio_region does not ride the claimed path"
        );
        let ecam = read_anchor("kernel/src/pci/ecam.rs");
        assert!(
            ecam.contains("map_page_no_flush") && ecam.contains("unmap_page_no_flush"),
            "pci::ecam is not a twin caller"
        );
    }

    // === F-CVU-REV-2 (n): alloc_zeroed_table's checked_add
    //        arm propagates None; zero panic sites
    //        door-reachable via map_page_install.

    /// Re-derived from `kernel/src/mm/vmm.rs`: the
    /// `alloc_zeroed_table` span carries zero
    /// `.expect(`/`.unwrap(` (the dispatch's transitivity is
    /// end-to-end: not only the return path but no panic op
    /// inside the span at all), the direct-map checked_add
    /// is a `let Some(..) else` that logs, frees the raw
    /// frame, and returns None -- the F-SYS2-4/F-VU-REV-4
    /// shape -- and the journaled route propagates the
    /// None through `alloc_table_journaled`'s
    /// `.ok_or("page table OOM")?` to `map_page_install`'s
    /// callers. The frozen atomicity pins keep
    /// `alloc_table_journaled` as the map-family alloc route
    /// and `rollback_install` as the error arm.
    #[test]
    fn corr_rev2_alloc_fallible_no_door_panic() {
        let vmm = read_anchor(VMM_RS);
        let alloc = span(&vmm, "fn alloc_zeroed_table", "\n    }\n");
        let panics = find(alloc, ".expect(") + find(alloc, ".unwrap(");
        assert_eq!(
            panics, 0,
            "alloc_zeroed_table still carries {panics} panic ops"
        );
        for needle in [
            "checked_add(DIRECT_MAP_OFFSET)",
            "let Some(virt)",
            "PMM.lock().free(frame, 0)",
            "return None",
            "Some(frame)",
        ] {
            assert!(
                alloc.contains(needle),
                "alloc_zeroed_table heal shape missing: {needle}"
            );
        }
        // The door chain keeps propagating: journaled alloc
        // maps None -> Err, the install walk consumes it.
        let journaled = span(&vmm, "fn alloc_table_journaled", "\n    }\n");
        assert!(
            journaled.contains("alloc_zeroed_table")
                && journaled.contains(".ok_or(\"page table OOM\")?"),
            "alloc_table_journaled no longer propagates the alloc None"
        );
        let install = span(&vmm, "fn map_page_install", "\n    }\n");
        assert!(
            find(install, "alloc_table_journaled") >= 1,
            "map_page_install lost the journaled alloc route"
        );
        // The sibling-corr door span (telemetry map_page in
        // create_new_vspace) stays `.expect`-free -- its
        // frozen pin's own span shape is unchanged.
        let create = span(&vmm, "pub fn create_new_vspace", "\n}\n");
        assert!(
            !create.contains(".expect(") && !create.contains(".unwrap("),
            "the VSPACE_CREATE door regained a panic op"
        );
    }

    // === F-CVU-REV-3 (n): the confirm re-loads the FULL
    //        triple under ordered Acquire loads -- a torn
    //        record is refused on any field mismatch.

    /// Re-derived from `kernel/src/arch/x86_64/interrupts.rs`:
    /// `usercopy_redirect_target` binds start/end to locals
    /// on the first read (recover first, then bounds -- the
    /// frozen ordering), and inside the armed branch the
    /// confirm re-loads `usercopy_start_rip` +
    /// `usercopy_end_rip` + `usercopy_recover_rip` (Acquire),
    /// requiring ALL THREE to match their first-read values
    /// before `return Some(recover_rip)`; any mismatch
    /// `continue`s. Exactly two loads per field; the banned
    /// seq/epoch scheme stays absent; the frozen read-order
    /// rec1 < start < end < rec2 holds.
    #[test]
    fn corr_rev3_confirm_triple_compare() {
        let intr = read_anchor(INT_RS);
        let red = span(&intr, "fn usercopy_redirect_target", "\n}\n");
        for (name, needle) in [
            ("recover", "usercopy_recover_rip.load(Ordering::Acquire)"),
            ("start", "usercopy_start_rip.load(Ordering::Acquire)"),
            ("end", "usercopy_end_rip.load(Ordering::Acquire)"),
        ] {
            assert_eq!(
                find(red, needle),
                2,
                "{name} must load Acquire exactly twice"
            );
        }
        // First-read order: recover first, then bounds
        // (frozen pins); confirm order: bounds, then recover
        // last (publication order).
        let rec = pos(red, "usercopy_recover_rip.load(Ordering::Acquire)");
        let bstart = pos(red, "usercopy_start_rip.load(Ordering::Acquire)");
        let bend = pos(red, "usercopy_end_rip.load(Ordering::Acquire)");
        let rec2 = red[rec + 1..]
            .find("usercopy_recover_rip.load(Ordering::Acquire)")
            .map(|i| rec + 1 + i)
            .unwrap_or(usize::MAX);
        let confirm = pos(red, "!= recover_rip");
        assert!(
            rec < bstart && bstart < bend && bend < rec2 && rec2 < confirm,
            "frozen read order rec < start < end < rec2 broken"
        );
        assert!(bstart < confirm, "confirm runs before first reads");
        for needle in [
            "!= start_rip",
            "!= end_rip",
            "!= recover_rip",
            "continue;",
            "return Some(recover_rip)",
            "recover_rip != 0",
            "for cl in locals.iter()",
        ] {
            assert!(red.contains(needle), "confirm shape missing: {needle}");
        }
        // The seq/epoch-cell arm is forbidden by the frozen
        // sib-corr pin and the frozen CpuLocal layout -- it
        // must stay absent.
        assert!(
            !red.contains("usercopy_recovery_seq") && !red.contains("usercopy_recovery_epoch"),
            "the forbidden seq/epoch scheme entered the reader"
        );
    }

    // === Defect pins: the three expected-red `defect_*`
    //        fns in r_rev_w25_corr_vu.rs now assert real
    //        (healed) state at this head -- their flip
    //        predicates are re-derived here.

    /// The three defect-pin conditions hold against the
    /// healed tree: REV-1's doc names the raw-worker caller
    /// class, REV-2's span is panic-literal-free, REV-3's
    /// reader loads each field twice (the triple compare).
    /// Plus the pins' own ban literals stay absent
    /// (`writers are` clause gone from the variant doc OR
    /// the mechanism-only restatement stands -- here the
    /// named-set arm is what landed).
    #[test]
    fn corr_defect_pins_flipped() {
        let vmm = read_anchor(VMM_RS);
        // defect_n_cvu_rev1_writer_class_incomplete.
        let doc = span(&vmm, "the WRITER variant", "unsafe fn table_at_mut");
        let names_raw_workers = doc.contains("map_mmio_region")
            || doc.contains("rollback_mmio_installs")
            || doc.contains("map_page_install");
        let names_ecam = doc.contains("ecam")
            && doc.contains("kernel-table mut accessor")
            && !doc.contains("writers are");
        assert!(
            names_raw_workers || names_ecam,
            "F-CVU-REV-1 flip predicate not met"
        );
        // defect_n_cvu_rev2_door_path_transitive_panic.
        let alloc = span(&vmm, "fn alloc_zeroed_table", "\n    }\n");
        assert_eq!(
            find(alloc, ".expect(") + find(alloc, ".unwrap("),
            0,
            "F-CVU-REV-2 flip predicate not met"
        );
        // defect_n_cvu_rev3_confirm_stabilizes_triple.
        let intr = read_anchor(INT_RS);
        let red = span(&intr, "fn usercopy_redirect_target", "\n}\n");
        let start_confirm = find(red, "usercopy_start_rip.load(Ordering::Acquire)") >= 2
            && find(red, "usercopy_end_rip.load(Ordering::Acquire)") >= 2;
        let cell_scheme =
            red.contains("usercopy_recovery_seq") || red.contains("usercopy_recovery_epoch");
        assert!(
            start_confirm || cell_scheme,
            "F-CVU-REV-3 flip predicate not met"
        );
    }

    /// The review's defect pins are byte-frozen: the review
    /// pin file is untouched in the lane window, the review
    /// doc's findings stand verbatim, and the corrective
    /// addendum closes each finding with a `| CLOSED |`
    /// row. The defect fns still live in the frozen file --
    /// this lane never rewrites a review pin, the flips are
    /// produced by the healed kernel/src sites they inspect.
    #[test]
    fn corr_defect_pins_verbatim() {
        let base = LANE_FORK;
        assert!(
            diff_names(&base, &[REV_PIN]).is_empty(),
            "frozen review pin file edited"
        );
        assert!(
            diff_names(&base, &[SIB_CORR_PIN]).is_empty()
                && diff_names(&base, &[SIB_REV_PIN]).is_empty()
                && diff_names(&base, &[ALIAS_PIN]).is_empty()
                && diff_names(&base, &[ATOM_PIN]).is_empty(),
            "a sibling frozen pin file edited"
        );
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_n_cvu_rev1_writer_class_incomplete",
            "defect_n_cvu_rev2_door_path_transitive_panic",
            "defect_n_cvu_rev3_confirm_stabilizes_triple",
        ] {
            assert!(rev.contains(name), "frozen defect pin missing: {name}");
        }
        // The review doc delta is append-only and every
        // finding row closes.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        let doc = read_anchor(REVIEW_DOC);
        assert!(
            doc.contains("## Corrective addendum (corr-w25-corr-vu)"),
            "the corrective addendum section is missing"
        );
        let add = doc
            .split("## Corrective addendum (corr-w25-corr-vu)")
            .nth(1)
            .expect("addendum split");
        assert_eq!(
            add.matches("| CLOSED |").count(),
            3,
            "addendum does not carry exactly three CLOSED rows"
        );
        for id in ["F-CVU-REV-1", "F-CVU-REV-2", "F-CVU-REV-3"] {
            assert!(
                add.contains(&format!("| {id} | CLOSED |")),
                "addendum missing the CLOSED row for {id}"
            );
        }
    }

    // === Window identity: the pinned constants name real
    //        commits and the live merge-base still matches
    //        the recorded branch-time base.

    /// `BASE_SHA` is the merge-base vs `wave1/integration`
    /// recorded at branch time (dash and slash tips coincide
    /// at `a31977f03`); `LANE_FORK` is that same tip (the
    /// authored window's start); `LANE_HEAD` resolves to a
    /// real commit once frozen. A live merge-base that drifts
    /// past `BASE_SHA` is the documented re-anchor class,
    /// not a lane failure.
    #[test]
    fn corr_window_identity() {
        assert!(
            merge_base().starts_with(BASE_SHA),
            "merge-base drifted from the branch-time record"
        );
        let out = Command::new("git")
            .args(["rev-parse", "--verify", "--quiet", LANE_FORK])
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "LANE_FORK unresolvable");
        let out = Command::new("git")
            .args(["rev-parse", "--verify", "--quiet", LANE_HEAD])
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "LANE_HEAD unresolvable -- freeze it to the records-commit sha"
        );
    }

    // === Scope: the kernel/src delta is exactly the two
    //        defect sites (vmm.rs doc + alloc arm,
    //        interrupts.rs reader); every other authored
    //        byte sits on declared record surfaces; frozen
    //        surfaces are untouched and the review doc
    //        delta is append-only.

    /// Literal-window scope guard over `a31977f03..LANE_HEAD`.
    #[test]
    fn corr_scope_defect_sites_only() {
        let base = LANE_FORK;
        // kernel/src delta: exactly the two defect sites.
        let mut ksrc = diff_names(&base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![INT_RS.to_string(), VMM_RS.to_string()],
            "kernel/src delta beyond the two defect files: {ksrc:?}"
        );
        // Zero production-side bytes outside kernel/src.
        for dir in [
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "pm",
            "tools",
            "kernel/src/mm/usercopy.rs",
            "kernel/src/arch/x86_64/syscall.rs",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            SIB_CORR_PIN,
            SIB_REV_PIN,
            ALIAS_PIN,
            ATOM_PIN,
            REV_SIDECAR,
            SIB_SIDECAR,
            "kernel/logs/rev-w25-corr-vu",
            "kernel/logs/corr-w25-fix-vspace-ucv",
            "kernel/logs/rev-w25-fix-vspace-ucv",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(&base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-corr-vu |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // The lib.rs delta inside the window is exactly the
        // MODS + ROWS admits (the END decl rides the freeze
        // commit, outside this literal window).
        for l in diff_text(&base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_corr_vu")
                            || b.contains("corr-w25-corr-vu")
                            || b.trim_start().starts_with("//"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // The .gitignore delta is add-only negation lines and
        // comments for this lane's log paths.
        for l in diff_text(&base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("corr-w25-corr-vu") || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            VMM_RS, INT_RS, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, GITIGNORE, SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-corr-vu/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, corr doc + sidecar exist, authored
    //        surfaces US-ASCII, review addendum marked, gate
    //        evidence committed under
    //        kernel/logs/corr-w25-corr-vu/ with the
    //        .gitignore negations keeping it committable.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-corr-vu |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-corr-vu");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_corr_vu;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_corr_vu;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_corr_vu\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-corr-vu |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_copy_file_range <
        // r_corr_w25_corr_vu < r_corr_w25_dns_resolve.
        let mine = line_idx(&lib, "\"r_corr_w25_corr_vu\"");
        let prev = line_idx(&lib, "\"r_corr_w25_copy_file_range\"");
        let next = line_idx(&lib, "\"r_corr_w25_dns_resolve\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-corr-vu-rev |.
        let rev_row = line_idx(&lib, "\"| w25-corr-vu-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-corr-vu |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-CVU-REV-1", "F-CVU-REV-2", "F-CVU-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_corr_vu") || l.contains("corr-w25-corr-vu"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-corr-vu/ -- the .gitignore
        // negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-corr-vu/suite-head.txt",
            "kernel/logs/corr-w25-corr-vu/suite-base.txt",
            "kernel/logs/corr-w25-corr-vu/suite-module.txt",
            "kernel/logs/corr-w25-corr-vu/head-only.txt",
            "kernel/logs/corr-w25-corr-vu/base-only.txt",
            "kernel/logs/corr-w25-corr-vu/cargo-check.txt",
            "kernel/logs/corr-w25-corr-vu/abi-freeze.txt",
            "kernel/logs/corr-w25-corr-vu/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-corr-vu/**/*.{log,txt}",
            "!kernel/logs/corr-w25-corr-vu/**/*.log",
            "!kernel/logs/corr-w25-corr-vu/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-corr-vu.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
