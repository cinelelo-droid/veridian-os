// SPDX-License-Identifier: MIT
//
//! r_rev_corr_lsr_doccell -- record pins for lane
//! `rev-corr-lsr-doccell`: the hostile re-verification of the
//! corr-w25-lsr-doccell merge `6845d383f` onto `wave1/integration`
//! (parents `49c272388` integration-side, `6b875c10` corr lane tip;
//! merge-base `d298fd295` = the lane's fork -- the rev-w25-fix-loader-spawn
//! era tip the corr lane was cut at), reviewed at merged tip
//! `ec562162a` (= this lane's base).
//! Subject heal: F-LSR-1 (n, R0_14 **total** LoC cell stale vs the
//! pin-asserted live `dir_loc` recount) + the same-class sweep the
//! corr lane disclosed (every stale `N,NNN` cluster cell re-derived,
//! the `vm/` row adjoined, composition splits + member/delta cells).
//! Review doc docs/tracku/REV_CORR_LSR_DOCCELL.md; subject review
//! docs/tracku/reviews/w25-fix-loader-spawn.md; corr doc
//! docs/tracku/CORR_W25_LSR_DOCCELL.md; sidecar
//! kernel/logs/solo-integration/rev-corr-lsr-doccell.cmd.txt;
//! evidence kernel/logs/rev-corr-lsr-doccell/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY: two-parent merge; merge-base `d298fd295` is
//!     the lane fork. The P->M kernel/src delta is EMPTY -- the
//!     merged production tree is the integration parent's verbatim,
//!     so zero integrator-authored kernel/src grafts. The lane->merge
//!     kernel/src delta is exactly one file, `kernel/src/cap/space.rs`
//!     -- the already-merged F-CLR-REV heal grafted in from P.
//!     Every other lane->merge delta file is a records surface
//!     (junction unions, docs, lane evidence, pin re-aims); 56 files.
//!   UNION BYTE-HONEST: .gitignore / TRACK-U / lib.rs drop ZERO
//!     content lines lane->merge. The ledger's only removals are the
//!     nine `| F-` rows the union re-resolved: F-LSR-1 (this merge's
//!     flip), F-CLR-REV-1..3 (P-side MERGED stamps superseding the
//!     lane's stale copies), F-IT-1..4 + F-ISWR-2 (stale-dup OPEN
//!     rows superseded by MERGED twins). The R0_14 doc's only minus
//!     lines are the two disclosed fused cells: cap/ 19,854 -> 19,920
//!     and **total** 173,581 -> 173,647 (the +66 F-CLR-REV space.rs
//!     leg debt the merge message discloses).
//!   HEALED LITERALS REAL AT MERGE: the section-3 cluster table's
//!     15 cells + top-level all equal live recounts measured at the
//!     merge sha via git show (arch 21,617 / mm 8,193 / syscall
//!     12,343 / iommu 9,326 / sched 8,930 / loader 1,190 / acpi
//!     3,154 / cap 19,920 / virtio 15,354 / pci 1,342 / ipc 2,440 /
//!     platform 42,794 / component 18,495 / vm 363 / top-level
//!     8,186); the table sums to 173,647 == live dir_loc at merge.
//!     The four positionally-parsed cells (loader/component/cap/
//!     syscall) are BARE numerics -- the contract the corr lane
//!     restored for the downstream loc_cell parsers.
//!   DEFECT FLIPS REAL AT MERGE: replaying each defect pin's own
//!     check against the merge tree, all three are green on real
//!     literals -- lsrev1 (total cell == live dir_loc), ldrrev1
//!     (loader + component cells == live), w5sn (cap + syscall cells
//!     == live). At the review tip lsrev1 + ldrrev1 are still green;
//!     w5sn is red -- F-LSR-REV-1, a post-merge form regression, not
//!     this merge's defect (see below).
//!   CENSUS HONEST AT MERGE: TRACK-U `| ` rows 1_222, `pub mod `
//!     decls 1_436, `fn defect_` sites 1_442, kernel/src dir_loc
//!     173_647 re-measured byte-exact at `6845d383f`; the u31 recipe
//!     tuple (250, 173_646, 830, 171) carries the disclosed
//!     newline-only note (recipe differs from wc_loc by the
//!     unterminated test.rs tail).
//!   MERGE->TIP DISCLOSED: every kernel/src delta between the merge
//!     and the review tip is attributable to named post-merge heals
//!     -- PR #809 corr-w25-ipc-pairing (arch/x86_64/syscall.rs,
//!     sched/tcb.rs, syscall/mod.rs, sched/mod.rs), PR #810
//!     corr-w25-ipc-doors (ipc/endpoint.rs, ipc/notification.rs,
//!     sched/scheduler.rs), PR #813 corr-w25-pmm-freedoc (mm/pmm.rs
//!     doc lines), PR #815 corr-w25-vcpu-pending-relatch (vm.rs),
//!     PR #816 corr-w25-space-doors (cap/space.rs), PR #817
//!     corr-w25-vmx-rip-order (arch/x86_64/{vmx,vmxrun}.rs).
//!   NEW-DEFECT SWEEP -> F-LSR-REV-1 (n): defect pin
//!     `defect_n_w5sn_rev1_r014_cluster_census` is RED at tip --
//!     its positional `loc_cell` (`row.split('|').nth(3)`) panics
//!     InvalidDigit because the post-merge integrator re-aims that
//!     kept the cells live-true re-wrote cap/ + syscall/ in
//!     comment-first form (`95dfc054d` PR #809: syscall/ 12,343 ->
//!     12,400; `8f4e9c906` PR #816: cap/ 19,920 -> 20,639). Doc
//!     values are live-true at tip; the regression is the
//!     bare-numeric form this merge established for the four
//!     positionally-parsed cells. Not introduced by this merge --
//!     ledgered OPEN, corr lane pending.
//!
//! VERDICT: SOUND -- 0c/0M/0m/1n. One new finding minted
//! (F-LSR-REV-1, tip-state form regression on the positional-cell
//! contract); the merge under review is byte-clean and every claim
//! re-derives real.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes. One
//! `defect_*` pin is armed (the F-LSR-REV-1 expected-red assert);
//! the green pins re-derive the verified evidence.

#[cfg(test)]
mod r_rev_corr_lsr_doccell {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_lsr_doccell.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_LSR_DOCCELL.md";
    const SUBJECT_REVIEW: &str = "docs/tracku/reviews/w25-fix-loader-spawn.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_LSR_DOCCELL.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LSREV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs";
    const LDRREV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_loader.rs";
    const W5SN_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-lsr-doccell.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-lsr-doccell";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "6845d383f26ece3f10a95c532041de991b39e54e";
    /// The integration-side first parent (carries PR #807 etc.).
    const FIRST_PARENT: &str = "49c272388db032b5f108b2544e3280c9d91bf128";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "6b875c10bcc84919ace5b0dc3e1052a43d089570";
    /// The frozen merge-base -- the lane's fork on wave1/integration.
    const MERGE_BASE: &str = "d298fd2956fd2bb12763ed02c943ca9441116636";
    /// The merged tip this re-verification ran at (= lane base).
    const MERGED_TIP: &str = "ec562162ad296821273cad9afbb1856660371f34";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "19dbfa9c4a5aed06d1b69a37427f78cd37a8a4ff";

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// dir_loc over .rs files (kernel/src carries one non-UTF-8 file
    /// -- read bytes and lossy-decode).
    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// `git <args>` inside the pinned repo root; (success, stdout).
    fn git_out(args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
    fn git(args: &[&str]) -> String {
        let (ok, out) = git_out(args);
        assert!(ok, "git {args:?} failed");
        out
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Non-context minus lines of `git diff a b -- <f>` (unified).
    fn minus_lines(a: &str, b: &str, f: &str) -> Vec<String> {
        git(&["diff", a, b, "--", f])
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// The numeric LoC cell (third `|`-field) of an R0_14 cluster
    /// row -- a TOLERANT extraction: a leading `<!-- ... -->`
    /// provenance comment is stripped before the bare numeric, so
    /// both forms the integrators have written re-derive. The
    /// defect pins' own strict parser is positional and refuses the
    /// comment-first form; this helper is for doc-truth reads.
    fn loc_cell_tolerant(row: &str) -> usize {
        let raw = row.split('|').nth(3).expect("cluster row loc cell");
        let tail = raw.split("-->").last().unwrap_or(raw);
        tail.trim()
            .trim_matches('*')
            .replace(',', "")
            .parse()
            .unwrap_or_else(|_| panic!("cluster row loc parse: {tail}"))
    }

    /// The defect pins' STRICT positional extraction -- exactly what
    /// `r_rev_w5_sharedframe_nested::loc_cell` and
    /// `r_rev_w25_fix_loader`'s cell parse do: field 3 must be a bare
    /// number (no leading comment). Returns Err on the comment-first
    /// form instead of panicking so the caller can report it.
    fn loc_cell_strict(row: &str) -> Result<usize, String> {
        let raw = row.split('|').nth(3).expect("cluster row loc cell");
        raw.trim()
            .trim_matches('*')
            .replace(',', "")
            .parse()
            .map_err(|e| format!("{e} on {raw:?}"))
    }

    /// Section-3 cluster row text for `name` (e.g. "cap") in `doc`.
    fn cluster_row<'a>(doc: &'a str, name: &str) -> &'a str {
        doc.lines()
            .find(|l| l.starts_with(&format!("| `{name}/`")))
            .unwrap_or_else(|| panic!("R0_14 `{name}/` row missing"))
    }

    /// Recount a `kernel/src/<cluster>/` directory's .rs LoC exactly
    /// the way R0_14's cluster table defines it (wc_loc per file) at
    /// the LIVE tree.
    fn cluster_loc_live(rel_dir: &str) -> usize {
        dir_loc(&repo_root().join(rel_dir))
    }

    /// Recount a directory's .rs LoC at a given sha via git show.
    fn cluster_loc_at(rel_dir: &str, sha: &str) -> usize {
        let files = git(&["ls-tree", "-r", "--name-only", sha, rel_dir]);
        files
            .lines()
            .filter(|f| f.ends_with(".rs"))
            .map(|f| {
                let body = git(&["show", &format!("{sha}:{f}")]);
                wc_loc(&body)
            })
            .sum()
    }

    /// kernel/src dir_loc at a given sha (per-file git show walk,
    /// the same lossy-decode + unterminated-tail convention).
    fn dir_loc_at(sha: &str) -> usize {
        let files = git(&["ls-tree", "-r", "--name-only", sha, "kernel/src"]);
        files
            .lines()
            .filter(|f| f.ends_with(".rs"))
            .map(|f| wc_loc(&git(&["show", &format!("{sha}:{f}")])))
            .sum()
    }

    /// The R0_14 section-3 table region (`## 3.` .. `## 4.`).
    fn section3(doc: &str) -> &str {
        let i = doc.find("## 3.").expect("section 3");
        let j = doc.find("## 4.").expect("section 4");
        &doc[i..j]
    }

    // ----- merge identity + window -----

    /// Merge identity: `6845d383f` is a two-parent merge with first
    /// parent `49c272388` (integration, carrying the corr-cap-lifecycle
    /// merge PR #807) and second `6b875c10` (the corr lane tip); the
    /// merge-base is the lane fork `d298fd295`. The P->M kernel/src
    /// delta is EMPTY -- the merged production tree is the
    /// integration parent's verbatim (zero integrator-authored
    /// grafts). The lane->merge kernel/src delta is exactly
    /// `kernel/src/cap/space.rs` -- the already-merged F-CLR-REV heal
    /// grafted in from P.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", CORR_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {CORR_MERGE} is not two-parent");
        assert_eq!(
            cols[1], FIRST_PARENT,
            "first parent not the integration tip"
        );
        assert_eq!(cols[2], LANE_TIP, "second parent not the corr lane tip");
        for sha in [CORR_MERGE, MERGED_TIP, MERGE_BASE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
        }
        let mb = git(&["merge-base", LANE_TIP, FIRST_PARENT]);
        assert_eq!(
            mb.trim(),
            MERGE_BASE,
            "merge-base is not the lane fork d298fd295"
        );
        // The P->M kernel/src delta is EMPTY -- merged kernel/src is
        // the integration parent's tree verbatim.
        let ksrc_pm = git(&[
            "diff",
            "--name-only",
            FIRST_PARENT,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert!(
            ksrc_pm.trim().is_empty(),
            "integrator-authored kernel/src graft in the merge: {ksrc_pm}"
        );
        // The lane->merge kernel/src delta is exactly space.rs -- the
        // F-CLR-REV heal P already carried, grafted in by the union.
        let ksrc_lm = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert_eq!(
            ksrc_lm.trim(),
            SPACE_RS,
            "unexpected kernel/src lane->merge delta: {ksrc_lm}"
        );
        // Lane-authored doc surfaces the integrator did not disclose
        // editing are byte-identical lane->merge (the fused doc cells
        // and ledger unions are handled by union_junctions_byte_honest).
        for f in [CORR_DOC, SUBJECT_REVIEW] {
            assert!(
                git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", f]).0,
                "lane surface {f} drifted tip->merge"
            );
        }
        // The corr lane's evidence dir + sidecar land verbatim too.
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                LANE_TIP,
                CORR_MERGE,
                "--",
                "kernel/logs/corr-w25-lsr-doccell/",
                "kernel/logs/solo-integration/corr-w25-lsr-doccell.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted tip->merge"
        );
        // Every lane->merge delta is a records surface or the one
        // disclosed space.rs graft: junctions, docs, lane evidence,
        // or pin files (re-aims / int-side landings).
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f == SPACE_RS
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/");
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 56, "merge delta file census drifted");
    }

    /// Union byte-honesty on the junctions: .gitignore / TRACK-U /
    /// lib.rs drop ZERO content lines lane->merge (pure unions). The
    /// ledger's only removals are the nine `| F-` rows the union
    /// re-resolved: F-LSR-1 (this merge's flip) plus F-CLR-REV-1..3,
    /// F-IT-1..4, F-ISWR-2 (P-side MERGED stamps superseding the
    /// lane's stale copies). The R0_14 doc's only minus lines are
    /// the two disclosed fused cells (cap/ +66, **total** +66).
    #[test]
    fn union_junctions_byte_honest() {
        for f in [GITIGNORE, TRACKER, LIB_RS] {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert!(
                m.iter().all(|l| l.trim().is_empty()),
                "junction {f} dropped content lines at merge: {m:?}"
            );
        }
        // Ledger removals confined to the nine re-resolved finding
        // rows -- every one a `| F-` row, ids enumerated.
        let ledger_minus = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        let resolved = [
            "F-CLR-REV-1",
            "F-CLR-REV-2",
            "F-CLR-REV-3",
            "F-IT-1",
            "F-IT-2",
            "F-IT-3",
            "F-IT-4",
            "F-ISWR-2",
            "F-LSR-1",
        ];
        for l in &ledger_minus {
            let is_row = l.starts_with("| F-");
            assert!(is_row, "ledger dropped a non-finding line: {l}");
            assert!(
                resolved
                    .iter()
                    .any(|id| l.starts_with(&format!("| {id} |"))),
                "ledger dropped a finding outside the resolved set: {l}"
            );
        }
        assert_eq!(
            ledger_minus.len(),
            9,
            "ledger removal census drifted (want the nine re-resolved rows)"
        );
        // Every resolved row survives at merge stamped MERGED.
        let ledger_at_merge = git(&["show", &format!("{CORR_MERGE}:{LEDGER}")]);
        for id in resolved {
            let row = ledger_at_merge
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing at merge"));
            assert!(row.contains("MERGED"), "{id} not MERGED at merge: {row}");
        }
        // R0_14 doc removals confined to the two disclosed fused
        // cells: the cap/ row (19,854 -> 19,920) and the **total**
        // row (173,581 -> 173,647) -- the +66 space.rs leg debt.
        let doc_minus = minus_lines(LANE_TIP, CORR_MERGE, R0_14);
        assert_eq!(
            doc_minus.len(),
            2,
            "R0_14 minus-line census drifted: {doc_minus:?}"
        );
        assert!(
            doc_minus
                .iter()
                .any(|l| l.starts_with("| `cap/`") && l.contains("19,854")),
            "cap/ fused-cell minus line absent: {doc_minus:?}"
        );
        assert!(
            doc_minus
                .iter()
                .any(|l| l.contains("**total**") && l.contains("173,581")),
            "total fused-cell minus line absent: {doc_minus:?}"
        );
    }

    // ----- healed literals at the merge sha -----

    /// The F-LSR-1 heal + sweep re-derive REAL at the merge sha:
    /// every section-3 cluster cell equals its live recount measured
    /// at `6845d383f` via git show (never the lane's own pin text),
    /// the four positionally-parsed cells are bare numerics, the
    /// vm/ row is adjoined (guest_apic_runtime.rs 363 LoC), and the
    /// table sums to 173,647 == live dir_loc at merge. The disclosed
    /// +66 fusion reads in the diff: lane-tip cap/ 19,854 -> merge
    /// 19,920, lane-tip total 173,581 -> merge 173,647.
    #[test]
    fn healed_literals_at_merge() {
        let doc_at_merge = git(&["show", &format!("{CORR_MERGE}:{R0_14}")]);
        let sec = section3(&doc_at_merge);
        let expected: [(&str, &str, usize); 15] = [
            ("arch", "kernel/src/arch", 21_617),
            ("mm", "kernel/src/mm", 8_193),
            ("syscall", "kernel/src/syscall", 12_343),
            ("iommu", "kernel/src/iommu", 9_326),
            ("sched", "kernel/src/sched", 8_930),
            ("loader", "kernel/src/loader", 1_190),
            ("acpi", "kernel/src/acpi", 3_154),
            ("cap", "kernel/src/cap", 19_920),
            ("virtio", "kernel/src/virtio", 15_354),
            ("pci", "kernel/src/pci", 1_342),
            ("ipc", "kernel/src/ipc", 2_440),
            ("platform", "kernel/src/platform", 42_794),
            ("component", "kernel/src/component", 18_495),
            ("vm", "kernel/src/vm", 363),
            ("top-level", "kernel/src/", 8_186),
        ];
        let mut sum = 0usize;
        for (name, rel, cell) in expected {
            let row = if name == "top-level" {
                sec.lines()
                    .find(|l| l.starts_with("| top-level"))
                    .expect("top-level row missing at merge")
            } else {
                sec.lines()
                    .find(|l| l.starts_with(&format!("| `{name}/`")))
                    .unwrap_or_else(|| panic!("`{name}/` row missing at merge"))
            };
            let doc_cell = loc_cell_tolerant(row);
            assert_eq!(doc_cell, cell, "R0_14 `{name}` doc cell at merge drifted");
            let live = if name == "top-level" {
                let files = git(&["ls-tree", "--name-only", CORR_MERGE, "kernel/src/"]);
                files
                    .lines()
                    .filter(|f| f.ends_with(".rs"))
                    .map(|f| wc_loc(&git(&["show", &format!("{CORR_MERGE}:{f}")])))
                    .sum()
            } else {
                cluster_loc_at(rel, CORR_MERGE)
            };
            assert_eq!(
                live, cell,
                "R0_14 `{name}` cell {cell} != live recount {live} at merge"
            );
            sum += cell;
        }
        assert_eq!(sum, 173_647, "cluster table does not sum to the total cell");
        assert_eq!(
            sum,
            dir_loc_at(CORR_MERGE),
            "cluster table sum != live dir_loc at merge"
        );
        // The four positionally-parsed cells are bare numerics at
        // merge -- the contract the corr lane restored.
        for name in ["loader", "component", "cap", "syscall"] {
            let row = cluster_row(&doc_at_merge, name);
            assert!(
                loc_cell_strict(row).is_ok(),
                "`{name}/` cell not bare at merge: {row}"
            );
        }
        // The disclosed +66 fusion: lane-tip cells -> merge cells.
        let doc_at_lane = git(&["show", &format!("{LANE_TIP}:{R0_14}")]);
        let lane_sec = section3(&doc_at_lane);
        let cap_lane = lane_sec
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("cap/ row missing at lane tip");
        let total_lane = lane_sec
            .lines()
            .find(|l| l.contains("| **total**"))
            .expect("total row missing at lane tip");
        assert_eq!(
            loc_cell_tolerant(cap_lane),
            19_854,
            "lane-tip cap/ cell drifted from the disclosed 19,854"
        );
        assert!(
            total_lane.contains("173,581"),
            "lane-tip total cell drifted from the disclosed 173,581"
        );
        let total_merge = sec
            .lines()
            .find(|l| l.contains("| **total**"))
            .expect("total row missing at merge");
        assert!(
            total_merge.contains("173,647"),
            "merge total cell drifted from the disclosed 173,647"
        );
    }

    // ----- defect flips honest at the merge -----

    /// The three defect pins' own checks replayed against the merge
    /// tree are all green on real literals: lsrev1 (total ==
    /// live dir_loc), ldrrev1 (loader + component == live), w5sn
    /// (cap + syscall == live). This proves the merge message's
    /// "flip green via real literals" claim held AT THE MERGE --
    /// the tip-state w5sn red is post-merge collateral (F-LSR-REV-1).
    #[test]
    fn defect_flips_green_at_merge() {
        let doc_at_merge = git(&["show", &format!("{CORR_MERGE}:{R0_14}")]);
        // defect_n_lsrev1: total cell == live dir_loc at merge,
        // comma-formatted bold needle (the pin's own convention).
        let total = doc_at_merge
            .lines()
            .find(|l| l.contains("| **total**"))
            .expect("total row");
        let live_total = dir_loc_at(CORR_MERGE);
        assert_eq!(live_total, 173_647, "merge dir_loc re-measure drifted");
        assert!(
            total.contains("**173,647**"),
            "lsrev1 check fails at merge: total row {total} vs live {live_total}"
        );
        // defect_n_ldrrev1: loader + component strict cells == live.
        for (name, rel) in [
            ("loader", "kernel/src/loader"),
            ("component", "kernel/src/component"),
        ] {
            let row = cluster_row(&doc_at_merge, name);
            let cell = loc_cell_strict(row).expect("ldrrev1 cell must parse at merge");
            assert_eq!(
                cell,
                cluster_loc_at(rel, CORR_MERGE),
                "ldrrev1 `{name}` cell != live at merge"
            );
        }
        // defect_n_w5sn_rev1: cap + syscall strict cells == live.
        for (name, rel) in [("cap", "kernel/src/cap"), ("syscall", "kernel/src/syscall")] {
            let row = cluster_row(&doc_at_merge, name);
            let cell = loc_cell_strict(row).expect("w5sn cell must parse at merge");
            assert_eq!(
                cell,
                cluster_loc_at(rel, CORR_MERGE),
                "w5sn `{name}` cell != live at merge"
            );
        }
        // The defect pin functions exist verbatim in their files.
        for (pin, fname) in [
            (LSREV_PIN, "defect_n_lsrev1_r014_total_cell_stale"),
            (LDRREV_PIN, "defect_n_ldrrev1_r014_cluster_cells_stale"),
            (W5SN_PIN, "defect_n_w5sn_rev1_r014_cluster_census"),
        ] {
            let body = read_anchor(pin);
            assert!(
                body.contains(&format!("fn {fname}")),
                "{pin} defect pin missing"
            );
        }
    }

    /// Census literals at the merge re-measure exact: TRACK-U `| `
    /// rows 1_222, `pub mod ` decls 1_436, `fn defect_` sites 1_442,
    /// kernel/src dir_loc 173_647 -- all via `git show`/`git grep` at
    /// the merge sha. The u31 recipe tuple (250, 173_646, ...) differs
    /// from the wc_loc recipe by the unterminated test.rs tail and
    /// carries the disclosed newline-only note.
    #[test]
    fn census_at_merge() {
        let track_at_merge = git(&["show", &format!("{CORR_MERGE}:{TRACKER}")]);
        let rows = track_at_merge
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_222, "merge-time TRACK-U row census disagrees");
        let lib_at_merge = git(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
        let decls = lib_at_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_436, "merge-time decl census disagrees");
        let grep = git(&[
            "grep",
            "-c",
            "fn defect_",
            CORR_MERGE,
            "--",
            "kernel/tests/r01a-host/src",
        ]);
        let sites: usize = grep
            .lines()
            .filter_map(|l| l.rsplit(':').next().and_then(|n| n.parse::<usize>().ok()))
            .sum();
        assert_eq!(sites, 1_442, "merge-time defect-site census disagrees");
        assert_eq!(
            dir_loc_at(CORR_MERGE),
            173_647,
            "merge-time kernel/src loc disagrees"
        );
        // u31's newline-only recipe at merge (disclosed note).
        let u31 = git(&[
            "show",
            &format!("{CORR_MERGE}:kernel/tests/r01a-host/src/r_u31.rs"),
        ]);
        assert!(
            u31.contains("173_646") && u31.contains("counts newline bytes only"),
            "u31 recipe tuple/annotated note missing at merge"
        );
    }

    /// The merge->tip kernel/src window is fully disclosed: every
    /// file in the delta is attributable to a named post-merge heal.
    #[test]
    fn merge_to_tip_window_disclosed() {
        let disclosed = [
            // PR #809 corr-w25-ipc-pairing
            "kernel/src/arch/x86_64/syscall.rs",
            "kernel/src/sched/tcb.rs",
            "kernel/src/syscall/mod.rs",
            "kernel/src/sched/mod.rs",
            // PR #810 corr-w25-ipc-doors
            "kernel/src/ipc/endpoint.rs",
            "kernel/src/ipc/notification.rs",
            "kernel/src/sched/scheduler.rs",
            // PR #813 corr-w25-pmm-freedoc (doc lines)
            "kernel/src/mm/pmm.rs",
            // PR #815 corr-w25-vcpu-pending-relatch
            "kernel/src/vm.rs",
            // PR #816 corr-w25-space-doors
            "kernel/src/cap/space.rs",
            // PR #817 corr-w25-vmx-rip-order
            "kernel/src/arch/x86_64/vmx.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
        ];
        let names = git(&[
            "diff",
            "--name-only",
            CORR_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        for f in names.lines() {
            assert!(
                disclosed.iter().any(|d| d == &f),
                "merge->tip kernel/src delta outside the disclosed set: {f}"
            );
        }
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; the defect-site census gains this
    /// pin's own occurrences; kernel/src loc is unchanged (record-only).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_249, /* Re-aim (merge-corr-w25-io-irte): +1 row */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */ /* Re-aim (merge-w25-audit-sched): 1_246 -> 1_247 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_245 -> 1_246 */ /* Re-aim (merge-w25-audit-iommu): 1_244 -> 1_245 */ /* Re-aim (merge-w25-audit-loader): 1_243 -> 1_244 */ /* Re-aim (merge-corr-w25-u31-rev1): 1_242 -> 1_243 */ /* Re-aim (merge-rev-corr-lsr-rev1): 1_241 -> 1_242 */ /* Re-aim (merge-rev-corr-space-doors): 1_240 -> 1_241 */ /* Re-aim (merge-rev-corr-pmm-freedoc): 1_239 -> 1_240 */ /* Re-aim (merge-rev-corr-vmx-rip-order): 1_238 -> 1_239 */ /* Re-aim (merge-rev-corr-vcpu-lifecycle-order): 1_237 -> 1_238 */ /* Re-aim (merge-corr-w25-lsr-rev1): 1_236 -> 1_237 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 (rev-corr-ipc-pairing row landed between lane measure and merge) */ /* Re-aim (rev-corr-lsr-doccell): 1_231 live + this lane's +1 END row */
            "TRACK-U row census drifted -- expected +1 rev-corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_463, /* Re-aim (merge-corr-w25-io-irte): +1 decl */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */ /* Re-aim (merge-w25-audit-sched): 1_460 -> 1_461 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_459 -> 1_460 */ /* Re-aim (merge-w25-audit-iommu): 1_458 -> 1_459 */ /* Re-aim (merge-w25-audit-loader): 1_457 -> 1_458 */ /* Re-aim (merge-corr-w25-u31-rev1): 1_456 -> 1_457 */ /* Re-aim (merge-rev-corr-lsr-rev1): 1_455 -> 1_456 */ /* Re-aim (merge-rev-corr-space-doors): 1_454 -> 1_455 */ /* Re-aim (merge-rev-corr-pmm-freedoc): 1_453 -> 1_454 */ /* Re-aim (merge-rev-corr-vmx-rip-order): 1_452 -> 1_453 */ /* Re-aim (merge-rev-corr-vcpu-lifecycle-order): 1_451 -> 1_452 */ /* Re-aim (merge-corr-w25-lsr-rev1): 1_450 -> 1_451 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 (rev-corr-ipc-pairing decl landed between lane measure and merge) */ /* Re-aim (rev-corr-lsr-doccell): 1_445 live + this lane's +1 END decl */
            "lib.rs decl census drifted -- expected +1 rev-corr decl"
        );
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            mine, 8,
            "eight `fn defect_` occurrences in this file: two doc-comment \
             needles + the defect_flips_green_at_merge test name + the \
             git-grep needle + the sites-loop needle + the self-count \
             needle + this assert's message literal + the defect pin"
        );
        assert_eq!(
            sites,
            1_561 + mine,
            /* Re-aim (merge-w25-audit-sched): base 1_547 -> 1_561 (+14) */ /* Re-aim (merge-rev-corr-u31-rev1): base 1_538 -> 1_547 (+9) */ /* Re-aim (merge-w25-audit-iommu): base 1_531 -> 1_538 (+7) */ /* Re-aim (merge-w25-audit-loader): base 1_524 -> 1_531 (+7) */ /* Re-aim (merge-rev-corr-lsr-rev1): base 1_516 -> 1_524 (+8) */ /* Re-aim (merge-rev-corr-space-doors): base 1_509 -> 1_516 (+7) */ /* Re-aim (merge-rev-corr-pmm-freedoc): base 1_504 -> 1_512 (+5+3 sibling delta absorbed) */ /* Re-aim (merge-rev-corr-vmx-rip-order): base 1_498 -> 1_504 (+6) */
            "defect-site census drifted"
        ); /* Re-aim (merge-rev-corr-vcpu-lifecycle-order): base 1_489 -> 1_498 (+9 r_rev_corr_vcpu_lifecycle_order pin occurrences) */
 /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_484 -> 1_489 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */
 /* Re-aim (merge-rev-corr-ipc-doors): base 1_479 -> 1_484 (+5 r_rev_corr_ipc_doors pin occurrences) */
 /* Re-aim (merge-rev-corr-lsr-doccell): base 1_473 -> 1_479 (+6 r_rev_corr_ipc_pairing pin occurrences landed between lane measure and merge) */
 /* Re-aim (rev-corr-lsr-doccell): base measured live pre-lane */
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc,
            174_942, /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            "kernel/src loc census drifted"
        );
    }

    /// Zero production bytes changed: this lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (review doc +
    /// findings ledger + pin + tracker + lib.rs + .gitignore +
    /// evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let names = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for line in names.lines() {
            assert!(
                line == REVIEW_DOC
                    || line == LEDGER
                    || line == TRACKER
                    || line == SELF_RS
                    || line == LIB_RS
                    || line == GITIGNORE
                    || line.starts_with(&format!("{EVID_DIR}/"))
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    /// Bookkeeping: sorted MODS seat + pair-adjacent ROWS + END decl
    /// with the successor_admits hatch + TRACK-U END row + .gitignore
    /// negations + review doc + ledger section + sidecar + evidence
    /// dir; every authored surface US-ASCII.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_lsr_doccell;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-lsr-doccell |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_cap_lifecycle_rev <
        // r_rev_corr_lsr_doccell < r_rev_corr_pmm_cdt.
        let mine = line_idx(&lib, "\"r_rev_corr_lsr_doccell\"");
        let prev = line_idx(&lib, "\"r_rev_corr_cap_lifecycle_rev\"");
        let next = line_idx(&lib, "\"r_rev_corr_pmm_cdt\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-lsr-doccell |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-lsr-doccell |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_lsr_doccell;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_lsr_doccell;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-lsr-doccell |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-lsr-doccell/**/*.{log,txt}",
            "!kernel/logs/rev-corr-lsr-doccell/**/*.log",
            "!kernel/logs/rev-corr-lsr-doccell/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-lsr-doccell.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-lsr-doccell findings"),
            "ledger section missing"
        );
        let section_at = pos(&findings, "### rev-corr-lsr-doccell findings");
        let section = &findings[section_at..];
        assert!(
            section.contains("SOUND") && section.contains("F-LSR-REV-1"),
            "ledger section must record the verdict + the minted finding"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in ["F-LSR-1", "F-LSR-REV-1", "6845d383f"] {
            assert!(doc.contains(id), "review doc missing {id}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
        assert!(
            repo_root().join(EVID_DIR).is_dir(),
            "evidence dir missing: {EVID_DIR}"
        );
        // Whole-file ASCII on authored surfaces; TRACKER/LIB/LEDGER carry
        // pre-existing non-ASCII bytes (line-level check there).
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let bytes = fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_rev_corr_lsr_doccell") || l.contains("rev-corr-lsr-doccell"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker
            .lines()
            .filter(|l| l.contains("rev-corr-lsr-doccell"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-lsr-doccell"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in ledger");
        }
    }

    // ----- expected-red defect pin: F-LSR-REV-1 -----

    /// F-LSR-REV-1 (n): the positional-cell contract this merge
    /// delivered is broken AT TIP on two of its four rows. The corr
    /// lane restored `loader/` `component/` `cap/` `syscall/` to BARE
    /// numeric cells because the downstream defect pins parse
    /// `row.split('|').nth(3)` positionally. Post-merge integrator
    /// re-aims kept the values live-true but re-wrote cap/ + syscall/
    /// comment-first (`95dfc054d` PR #809 syscall/ 12,343 -> 12,400;
    /// `8f4e9c906` PR #816 cap/ 19,920 -> 20,639), so
    /// `defect_n_w5sn_rev1` now panics InvalidDigit. Healed state
    /// asserted here: all four cells parse STRICT (bare) and equal
    /// the live recount -- either by re-baring the cells (the
    /// merge-time form) or an equivalent contract restore; a corr
    /// lane may instead re-aim the w5sn parser and this pin's strict
    /// extraction with it.
    #[test]
    fn defect_n_lsrrev1_r014_positional_cells_regressed() {
        let doc = read_anchor(R0_14);
        let mut failures = Vec::new();
        for (name, rel) in [
            ("loader", "kernel/src/loader"),
            ("component", "kernel/src/component"),
            ("cap", "kernel/src/cap"),
            ("syscall", "kernel/src/syscall"),
        ] {
            let row = cluster_row(&doc, name);
            let live = cluster_loc_live(rel);
            match loc_cell_strict(row) {
                Err(e) => failures.push(format!("{name}/ cell not strict-parsable: {e}")),
                Ok(cell) if cell != live => {
                    failures.push(format!("{name}/ cell {cell} != live {live}"))
                }
                Ok(_) => {}
            }
        }
        assert!(
            failures.is_empty(),
            "F-LSR-REV-1: positional-cell contract regressed: {failures:?}"
        );
    }
}
