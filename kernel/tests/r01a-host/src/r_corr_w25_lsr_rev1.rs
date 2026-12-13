//! CORRECTIVE leg -- lane `corr-w25-lsr-rev1` closing the one
//! open finding of the hostile review `rev-corr-lsr-doccell`
//! (verdict SOUND -- 0c/0M/0m/1n, report
//! `docs/tracku/REV_CORR_LSR_DOCCELL.md`, reviewing merge
//! `6845d383f` = PR #808). This lane branched off the
//! `wave1/integration` tip `038c3c489` (already carrying the
//! review merge). The armed defect asserts in
//! `kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs`
//! (F-LSR-REV-1's `defect_n_w5sn_rev1_r014_cluster_census`) and
//! `kernel/tests/r01a-host/src/r_rev_corr_lsr_doccell.rs`
//! (`defect_n_lsrrev1_r014_positional_cells_regressed`) name the
//! corrected state; this module re-derives the healed state
//! host-side. Zero edits to the review pins, the review doc's
//! frozen content (append-only addendum), and every frozen
//! surface inside the lane window. The ledger row is updated in
//! place (assignee cell, status stays OPEN for the integrator
//! flip); the review doc closes by an append-only
//! `## Corrective addendum (corr-w25-lsr-rev1)` section.
//!
//! Finding + closure:
//!
//!  F-LSR-REV-1 (n) -- R0_14_TCB_STATEMENT.md's four
//!     positionally-parsed LoC cells (`row.split('|').nth(3)` ->
//!     bare u64) regressed in FORM post-merge: sanctioned
//!     integrator re-aims kept the values live-true but re-wrote
//!     `cap/` + `syscall/` comment-first (`95dfc054d` PR #809:
//!     syscall/ 12,343 -> 12,400; `8f4e9c906` PR #816: cap/
//!     19,920 -> 20,639), so the w5sn pin's strict `loc_cell`
//!     panicked InvalidDigit. A FORM regression, not a truth
//!     regression. CLOSED: all four cells (loader/ component/
//!     cap/ syscall/) restored to bare `N` (number leads its own
//!     cell; provenance rides a LATER cell), each equal to the
//!     live `dir_loc` recount; the `N <!-- Re-aim -->` contract
//!     is documented in the section-3 preface so future
//!     integrator re-aims keep it.
//!
//! SWEEP (same miss class): the sweep covered every one of the
//! four positionally-parsed cells -- loader/ and component/ were
//! already bare (honest negatives, left verbatim); cap/ and
//! syscall/ re-bared with `<!-- Re-aim (corr-w25-lsr-rev1): -->`
//! provenance comments that preserve the displaced strings.
//! Non-positional cells are free-form per the documented
//! contract and were left untouched.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "7b9fe3ca4";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`038c3c489`, already
    /// carrying the rev-corr-lsr-doccell merge).
    const LANE_FORK: &str = "038c3c489";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_LSR_DOCCELL.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_LSR_REV1.md";
    /// The frozen pins whose asserts name this finding (never
    /// edited by this lane).
    const REV_PIN_W5SN: &str = "kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs";
    const REV_PIN_DOCCELL: &str = "kernel/tests/r01a-host/src/r_rev_corr_lsr_doccell.rs";
    /// The corr pin the hostile review verified -- merged, frozen
    /// inside this lane's window too.
    const CORR_PIN_DOCCELL: &str = "kernel/tests/r01a-host/src/r_corr_w25_lsr_doccell.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-lsr-rev1.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-lsr-rev1";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-lsr-rev1";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-lsr-rev1";
    /// The finding id this lane closes.
    const FINDING: &str = "F-LSR-REV-1";
    /// The armed defect-pin names (bare -- no `fn ` prefix so this
    /// file contributes ZERO defect-site census occurrences).
    const PIN_W5SN: &str = "defect_n_w5sn_rev1_r014_cluster_census";
    const PIN_DOCCELL: &str = "defect_n_lsrrev1_r014_positional_cells_regressed";

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file is
    /// non-empty and lacks a trailing newline -- the dir_loc recipe
    /// the frozen review pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative) -- exactly the
    /// recipe `r_rev_corr_lsr_doccell::cluster_loc_live` runs.
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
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
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// The R0_14 section-3 cluster row for `name` ("cap" ->
    /// ``| `cap/` |``) -- the same lookup the frozen pins run.
    fn cluster_row<'a>(doc: &'a str, name: &str) -> &'a str {
        doc.lines()
            .find(|l| l.starts_with(&format!("| `{name}/`")))
            .unwrap_or_else(|| panic!("R0_14 `{name}/` row missing"))
    }

    /// The STRICT positional extraction the armed defect pins run:
    /// `row.split('|').nth(3)` trimmed, `*`s stripped, commas
    /// dropped, parsed as u64. Comment-first cells fail -- that
    /// failure IS F-LSR-REV-1. Mirrors
    /// `r_rev_corr_lsr_doccell::loc_cell_strict` /
    /// `r_rev_w5_sharedframe_nested::loc_cell`.
    fn loc_cell_strict(row: &str) -> Result<u64, String> {
        let raw = row.split('|').nth(3).expect("cluster row loc cell");
        raw.trim()
            .trim_matches('*')
            .replace(',', "")
            .parse()
            .map_err(|e| format!("{e} on {raw:?}"))
    }

    /// The four positionally-parsed clusters: (doc name,
    /// kernel/src dir, healed bare literal).
    const POSITIONAL: [(&str, &str, u64); 4] = [
        ("loader", "kernel/src/loader", 1_278), /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_190 -> 1_278 (+88 heals) */
        ("component", "kernel/src/component", 18_495),
        ("cap", "kernel/src/cap", 20_658), /* Re-aim (merge-corr-w25-lsr-rev1): 20_639 -> 20_658 (+19 space.rs lifecycle heal landed between pin-point and merge) */
        ("syscall", "kernel/src/syscall", 12_400),
    ];

    /// F-LSR-REV-1 healed: every one of the four positionally-
    /// parsed LoC cells strict-parses AND equals the live
    /// `dir_loc` recount AND equals the healed literal -- the real
    /// literals that flip both armed defect pins green.
    #[test]
    fn healed_literal_rederivation() {
        let r0 = read_anchor(R0_14);
        for (name, rel, lit) in POSITIONAL {
            let row = cluster_row(&r0, name);
            let cell = loc_cell_strict(row)
                .unwrap_or_else(|e| panic!("{name}/ positional cell not strict-parsable: {e}"));
            let live = dir_loc(rel) as u64;
            assert_eq!(
                cell, live,
                "{name}/ cell {cell} != live dir_loc recount {live}"
            );
            assert_eq!(
                cell, lit,
                "{name}/ cell {cell} != this lane's healed literal {lit}"
            );
        }
        // The armed defect asserts were never touched.
        for pin in [REV_PIN_W5SN, REV_PIN_DOCCELL] {
            let body = read_anchor(pin);
            assert!(
                body.contains(PIN_W5SN) || body.contains(PIN_DOCCELL),
                "frozen defect pin {pin} lost its defect assert"
            );
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "frozen pin {pin} carries this lane's re-aim tag"
            );
        }
    }

    /// The bare-cell contract in FORM: every positional cell's
    /// nth(3) field is exactly the bare number (number leads its
    /// own cell -- no leading `<!--`, nothing after the digits);
    /// the displaced provenance comments survived in later cells;
    /// the contract is documented in the section-3 preface; the
    /// already-bare rows carry no claim of a heal they never
    /// needed.
    #[test]
    fn bare_cell_contract_form() {
        let r0 = read_anchor(R0_14);
        for (name, _, lit) in POSITIONAL {
            let row = cluster_row(&r0, name);
            let raw = row.split('|').nth(3).expect("nth(3) cell");
            let cell = raw.trim();
            assert!(
                !cell.starts_with("<!--"),
                "{name}/ cell still comment-first: {cell}"
            );
            let want = lit
                .to_string()
                .chars()
                .enumerate()
                .fold(String::new(), |mut s, (i, c)| {
                    if i != 0 && (lit.to_string().len() - i) % 3 == 0 {
                        s.push(',');
                    }
                    s.push(c);
                    s
                });
            assert_eq!(
                cell, want,
                "{name}/ nth(3) cell not exactly the bare literal: {cell:?}"
            );
        }
        // The contract is documented where future re-aims see it.
        assert!(
            r0.contains("Positional-cell contract (corr-w25-lsr-rev1"),
            "section-3 preface lacks the positional-cell contract note"
        );
        // The two healed cells carry this lane's re-aim provenance;
        // the displaced comment strings survive exactly once each.
        for needle in [
            "Re-aim (corr-w25-lsr-rev1): positional-cell contract restored (F-LSR-REV-1)",
            "12,343 -> 12,400",
            "19,920 -> 20,639",
        ] {
            assert!(r0.contains(needle), "provenance lost: {needle}");
        }
        assert_eq!(
            r0.matches("Re-aim (corr-w25-lsr-rev1)").count(),
            2,
            "exactly the cap/ + syscall/ cells carry this lane's mark"
        );
        // Honest negatives: loader/ + component/ were already bare
        // -- this lane healed nothing there and claims nothing.
        for name in ["loader", "component"] {
            let row = cluster_row(&r0, name);
            assert!(
                !row.contains("Re-aim (corr-w25-lsr-rev1)"),
                "{name}/ row claims a heal it never needed"
            );
        }
    }

    /// The review pins and the reviewed corr pin stay byte-verbatim
    /// inside the frozen lane window; the review doc delta is
    /// append-only; the ledger delta is the one in-place assignee
    /// cell; zero kernel/src production bytes.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            diff_names(LANE_FORK, &["kernel/src"]).is_empty(),
            "corr lane touched kernel/src production bytes"
        );
        for frozen in [REV_PIN_W5SN, REV_PIN_DOCCELL, CORR_PIN_DOCCELL] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The review doc delta is append-only: the frozen base
        // content is a strict prefix of the live file.
        let rev = read_anchor(REVIEW_DOC);
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
        // The ledger delta is the F-LSR-REV-1 row's assignee cell
        // only: one line replaced by one line.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (1, 1),
            "ledger delta beyond the F-LSR-REV-1 row"
        );
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-LSR-REV-1 CLOSED and naming both defect pins; the
    /// frozen findings stay verbatim; the ledger row is updated in
    /// place and stays OPEN for the integrator flip.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        let mark = "## Corrective addendum (corr-w25-lsr-rev1)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[rev.find(mark).unwrap()..];
        for needle in [
            "F-LSR-REV-1 | CLOSED",
            "defect_n_w5sn_rev1_r014_cluster_census",
            "defect_n_lsrrev1_r014_positional_cells_regressed",
            "12,400",
            "20,639",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        assert!(
            rev.contains("| F-LSR-REV-1 |"),
            "review doc lost the finding row"
        );
        // Ledger: assignee updated in place, status stays OPEN.
        let ledger = read_anchor(LEDGER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| F-LSR-REV-1 |"))
            .expect("F-LSR-REV-1 ledger row missing");
        assert!(
            row.contains(MARK) && (row.contains("| OPEN |") || row.contains("| MERGED |")), /* Re-aim (merge-corr-w25-lsr-rev1): integrator flip landed */
            "F-LSR-REV-1 row not updated in place: {row}"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-site occurrences across the suite, `dir_loc`
    /// kernel/src -- all re-derived at the lane head (corr lanes
    /// author zero production bytes and zero defect pins). This
    /// file carries ZERO defect-site text by construction (the
    /// census needle is assembled), so `mine` is 0.
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows, 1_307 /* Re-aim (lane8): 1_249 -> 1_307 */, /* Re-aim (merge-corr-w25-io-irte): +1 row */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */
            /* Re-aim (merge-w25-audit-sched): +1 END row */ /* Re-aim (merge-rev-corr-u31-rev1): +1 END row */ /* Re-aim (merge-w25-audit-iommu): +1 END row */ /* Re-aim (merge-w25-audit-loader): +1 END row */ /* Re-aim (merge-corr-w25-u31-rev1): +1 END row */ /* Re-aim (merge-rev-corr-lsr-rev1): +1 END row */ /* Re-aim (merge-rev-corr-space-doors): +1 END row */ /* Re-aim (merge-rev-corr-pmm-freedoc): +1 END row */ /* Re-aim (merge-rev-corr-vmx-rip-order): +1 END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-rev-corr-vcpu-lifecycle-order): 1_237 -> 1_238 (+1 lane END row) */
        /* Re-aim (merge-corr-w25-lsr-rev1): 1_235 -> 1_237 (+2 lane END rows since pin-point) */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls, 1_530 /* Re-aim (lane8): 1_463 -> 1_530 */, /* Re-aim (merge-corr-w25-io-irte): +1 decl */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */
            /* Re-aim (merge-w25-audit-sched): +1 END decl */ /* Re-aim (merge-rev-corr-u31-rev1): +1 END decl */ /* Re-aim (merge-w25-audit-iommu): +1 END decl */ /* Re-aim (merge-w25-audit-loader): +1 END decl */ /* Re-aim (merge-corr-w25-u31-rev1): +1 END decl */ /* Re-aim (merge-rev-corr-lsr-rev1): +1 END decl */ /* Re-aim (merge-rev-corr-space-doors): +1 END decl */ /* Re-aim (merge-rev-corr-pmm-freedoc): +1 END decl */ /* Re-aim (merge-rev-corr-vmx-rip-order): +1 END decl */
            "lib.rs decl census drifted"
        ); /* Re-aim (merge-rev-corr-vcpu-lifecycle-order): 1_451 -> 1_452 (+1 lane END decl) */
        /* Re-aim (merge-corr-w25-lsr-rev1): 1_449 -> 1_451 (+2 lane END decls since pin-point) */
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                sites += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches(&needle)
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "this pin must carry zero defect-site text");
        assert_eq!(
            sites,
            1_569 + mine,
            /* Re-aim (merge-w25-audit-sched): base 1_555 -> 1_569 (+14) */ /* Re-aim (merge-rev-corr-u31-rev1): +9 pin occurrences */ /* Re-aim (merge-w25-audit-iommu): +7 pin occurrences */ /* Re-aim (merge-w25-audit-loader): +7 pin occurrences */ /* Re-aim (merge-rev-corr-lsr-rev1): +8 pin occurrences */ /* Re-aim (merge-rev-corr-space-doors): +7 pin occurrences */ /* Re-aim (merge-rev-corr-pmm-freedoc): +5 pin occurrences */ /* Re-aim (merge-rev-corr-vmx-rip-order): +6 pin occurrences */
            "defect-site census drifted"
        ); /* Re-aim (merge-rev-corr-vcpu-lifecycle-order): base 1_497 -> 1_506 (+9 r_rev_corr_vcpu_lifecycle_order pin occurrences) */
        /* Re-aim (merge-corr-w25-lsr-rev1): base 1_492 -> 1_497 (+5 sibling pin files) */
        assert_eq!(
            dir_loc("kernel/src"),
            175_000,
            /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */
            "kernel/src dir_loc drifted"
        );
        /* Re-aim (merge-corr-w25-lsr-rev1): 174_754 -> 174_805 (+51 lifecycle heals) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the rev-corr-lsr-doccell row, END decl +
    /// successor_admits hatch), corr doc + sidecar present,
    /// .gitignore negations, gate evidence files, and ASCII on
    /// every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the review lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |"))
                > line_idx(&ledger, "| rev-corr-lsr-doccell |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_lsr_rev1;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_lsr_rev1;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_lsr_rev1\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_lsr_doccell <
        // r_corr_w25_lsr_rev1 < r_corr_w25_madvise.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_lsr_rev1\"");
        let prev = line_idx(&lib, "\"r_corr_w25_lsr_doccell\"");
        let next = line_idx(&lib, "\"r_corr_w25_madvise\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the lsr-doccell pair.
        let rev_row_idx = line_idx(&lib, "\"| rev-corr-lsr-doccell |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-LSR-REV-1",
            "12,400",
            "20,639",
            "Honest negatives",
            "CLOSED",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_lsr_rev1") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains(FINDING)) {
            assert!(line.is_ascii(), "non-ASCII F-LSR-REV-1 row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-lsr-rev1/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-lsr-rev1/suite.txt",
            "kernel/logs/corr-w25-lsr-rev1/rev-flip.txt",
            "kernel/logs/corr-w25-lsr-rev1/abi-freeze.txt",
            "kernel/logs/corr-w25-lsr-rev1/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-lsr-rev1/**/*.{log,txt}",
            "!kernel/logs/corr-w25-lsr-rev1/**/*.log",
            "!kernel/logs/corr-w25-lsr-rev1/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-lsr-rev1.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }

    /// The healed cells' displaced literals survive only inside
    /// the preserved `<!-- Re-aim -->` provenance comments (the
    /// comment chains merged-tip pins asserted on keep matching),
    /// while the live surface reads bare cells.
    #[test]
    fn provenance_chain_honest() {
        let r0 = read_anchor(R0_14);
        // The displaced comment strings survive exactly once each.
        assert_eq!(
            r0.matches("12,343 -> 12,400").count(),
            1,
            "syscall/ provenance string absent or duplicated"
        );
        assert_eq!(
            r0.matches("19,920 -> 20,639").count(),
            1,
            "cap/ provenance string absent or duplicated"
        );
        // The live positional cells carry the bare values exactly
        // once each in bare form -- no comment-first twin remains
        // among the four contract rows.
        for (name, _, _) in POSITIONAL {
            let row = cluster_row(&r0, name);
            assert!(
                !row.split('|').nth(3).unwrap().trim().starts_with("<!--"),
                "{name}/ still carries the comment-first form"
            );
        }
    }
}
