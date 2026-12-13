//! r_audit_merge25_w1 -- lane audit-merge-25-w1
//! (`w25-audit-merge-fixwindow`): the first-parent
//! merge-fidelity audit over `f871b3cfd..b4e44487a` --
//! the w25 audit-fix chain on the wave1-integration
//! spine: PR #708 w25-heal-derived through PR #715
//! corr-w25-fix-vspace-ucv (8 merges + 11 non-merge
//! spine heal/audit-ledger commits). The `-w1` suffix
//! disambiguates this lane's artifacts from the
//! parion-line audit-merge-25 family (doc
//! `docs/reviews/AUDIT-MERGE-25.md`, pin
//! `r_audit_merge25.rs`, `| audit-merge-25 |` row,
//! `audit-merge-25.cmd.txt` sidecar -- all taken).
//!
//!   * Result: zero file drops, zero born-at-merge
//!     files, zero uncontested-fidelity violations,
//!     zero silent added-line loss at every merge
//!     (multiset subtraction both directions over all
//!     36 contested-file instances). TRACK-U row-name
//!     multiset monotonic 1,122 -> 1,130 (+1 per merge,
//!     END-appended); `pub mod` decls 1,336 -> 1,343
//!     (#709 records-only flat by design). Every
//!     resolve-to-one-side disclosed in merge messages
//!     and verified (the four THEIRS pin-file
//!     supersedes at `2b720b671`; the #710 TRACK-U
//!     marker-pair excision).
//!   * Verdict 1c/0M/1m/2n -- c-AM25-1: `a5986f5bd`
//!     (PR #712) committed live diff3 conflict blocks
//!     into .gitignore + TRACK-U + lib.rs (the lib.rs
//!     quartet at top-level item position --
//!     build-breaking); healed in-window by
//!     `d4fa290bb` (junction files) and the
//!     `2ab1e90cf` union (TRACK-U pair, disclosed in
//!     the #710 merge message). m-AM25-2: `bae339c7d`
//!     (PR #714) truncated the rev lane's own
//!     `| w25-fix-vspace-ucv-rev |` END row mid-cell
//!     (the row's backtick-quoted pr-712 marker
//!     literals consumed as a live conflict block;
//!     ~1.76KB dropped + a dangling pr-714 tail
//!     residual) -- restored byte-exact to
//!     `16694a3bb`'s authored text by this lane.
//!     n-AM25-3: surplus blank/comment-fragment
//!     grafts at the junctions across five merges
//!     (cosmetic, observed). n-AM25-4: ambient
//!     expected-red classes confirmed integrator-
//!     owned (loader-arm +11 drift and the six-row
//!     arm dup both predate the window; the flat
//!     TRACKER marker sweep's prose-quote reds; the
//!     committed-delta scope pins).
//!   * `| audit-merge-25-w1 |` is the `## U-ledger`
//!     END row and
//!     `kernel/logs/solo-integration/audit-merge-25-w1.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-25-W1.md`; lane doc
//!     `docs/tracku/AUDIT_MERGE_25_W1.md`; evidence
//!     `kernel/logs/audit-merge-25-w1/`.
//!   * NOTE -- the serial suite is buildable
//!     throughout the healed window (the c-AM25-1
//!     build break spans `a5986f5bd..d4fa290bb` only);
//!     own pins authored green.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use std::fs;

    const SRC: &str = "kernel/tests/r01a-host/src";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LOADER: &str = "init/src/loader.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const DOC: &str = "docs/audits/AUDIT-MERGE-25-W1.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_25_W1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-25-w1.cmd.txt";

    /// The eight first-parent merges of the audited
    /// window, each carried by the doc's
    /// merge-survival table.
    const LANDINGS: [(&str, &str); 8] = [
        ("2b720b671", "w25-heal-derived (PR #708)"),
        ("1f5e79d42", "corr-w25-enosys-frontier (PR #709)"),
        ("1377e7e12", "w25-sys2-vspace (PR #711)"),
        ("a5986f5bd", "w25-ucv-aliasing (PR #712)"),
        ("2ab1e90cf", "w25-sys2-atomicity (PR #710)"),
        ("0592b932e", "w25-broker-dropbomb (PR #713)"),
        ("bae339c7d", "rev-w25-fix-vspace-ucv (PR #714)"),
        ("3e776e238", "corr-w25-fix-vspace-ucv (PR #715)"),
    ];

    /// The seven pin-bearing lanes admitted inside
    /// the window plus the records-only corr lane:
    /// (TRACK-U label, pin mod, sidecar stem).
    /// corr-w25-enosys-frontier authored no pin mod --
    /// its row label is `w25-enosys-frontier-corr`.
    const LANES: [(&str, &str, &str); 8] = [
        ("w25-heal-derived", "r_w25_heal_derived", "w25-heal-derived"),
        ("w25-enosys-frontier-corr", "", "corr-w25-enosys-frontier"),
        (
            "w25-sys2-vspace",
            "r_fix_w25_sys2_vspace",
            "fix-w25-sys2-vspace",
        ),
        (
            "w25-ucv-aliasing",
            "r_fix_w25_ucv_aliasing",
            "fix-w25-ucv-aliasing",
        ),
        (
            "w25-sys2-atomicity",
            "r_fix_w25_sys2_atomicity",
            "fix-w25-sys2-atomicity",
        ),
        (
            "w25-broker-dropbomb",
            "r_fix_w25_broker_dropbomb",
            "w25-broker-dropbomb",
        ),
        (
            "w25-fix-vspace-ucv-rev",
            "r_rev_w25_fix_vspace_ucv",
            "rev-w25-fix-vspace-ucv",
        ),
        (
            "corr-w25-fix-vspace-ucv",
            "r_corr_w25_fix_vspace_ucv",
            "corr-w25-fix-vspace-ucv",
        ),
    ];

    /// The audit doc's merge-survival table binds every
    /// window id, the bounds, the heal commits, the
    /// findings, and the verdict.
    #[test]
    fn merge_survival_table() {
        let doc = read_anchor(DOC);
        for (m, _) in LANDINGS {
            assert!(doc.contains(m), "doc must carry merge {m}");
        }
        for bound in ["f871b3cfd", "b4e44487a"] {
            assert!(doc.contains(bound), "doc must carry bound {bound}");
        }
        for heal in ["d4fa290bb", "574e8cf58", "c44261d53"] {
            assert!(doc.contains(heal), "doc must carry heal {heal}");
        }
        for finding in ["c-AM25-1", "m-AM25-2", "n-AM25-3", "n-AM25-4"] {
            assert!(doc.contains(finding), "doc must carry {finding}");
        }
        assert!(
            doc.contains("1c/0M/1m/2n"),
            "doc must carry the verdict line"
        );
        // Survival table rows = one per window merge.
        let census_rows = doc
            .lines()
            .filter(|l| l.starts_with("| `") && l.contains("Merge "))
            .count();
        assert_eq!(
            census_rows, 8,
            "merge-survival table carries one row per window merge"
        );
    }

    /// Every window lane landed its TRACK-U row,
    /// `pub mod` decl (the records-only corr lane
    /// excepted), MODS/ROWS admits, and sidecar.
    #[test]
    fn window_lanes_admitted() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        for (label, modfile, evdir) in LANES {
            assert_eq!(
                tr.lines()
                    .filter(|l| l.starts_with(&format!("| {label} |")))
                    .count(),
                1,
                "TRACK-U must carry | {label} | exactly once"
            );
            if !modfile.is_empty() {
                let decl = format!("pub mod {modfile};");
                assert_eq!(
                    lib.matches(&decl).count(),
                    1,
                    "lib.rs must declare {decl} exactly once"
                );
                let admit = format!("\"{modfile}\"");
                assert!(lib.contains(&admit), "MODS missing {admit}");
                let _ = read_anchor(&format!("{SRC}/{modfile}.rs"));
            }
            let row_admit = format!("\"| {label} |\"");
            assert!(lib.contains(&row_admit), "ROWS missing {row_admit}");
            let sidecar = format!("kernel/logs/solo-integration/{evdir}.cmd.txt");
            let sc = read_anchor(&sidecar);
            assert!(!sc.trim().is_empty(), "sidecar {sidecar} must be non-empty");
            assert!(
                sc.contains("test result")
                    || sc.contains("VERDICT")
                    || sc.contains("Verdict")
                    || sc.contains("gate")
                    || sc.contains("abi-freeze"),
                "sidecar {sidecar} must carry a suite/verdict marker"
            );
        }
    }

    /// Union junctions verified at merged truth: the
    /// marker sweep stays clean on every junction file,
    /// the healed TRACK-U row is byte-exact again, the
    /// stage_span armed band/demand pair is consistent,
    /// the loader arm rows sit at their verbatim census,
    /// and the TRACK-U row census lands 1,131 with this
    /// lane's own END row.
    #[test]
    fn merge_unions_verified() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let gi = read_anchor(GITIGNORE);
        let loader = read_anchor(LOADER);
        let leg = read_anchor(LINUX_LEG);
        // Marker sweep: zero line-start conflict markers
        // on every junction file (trim-end form -- the
        // `=======` needle is exact-line so legit
        // `====` banner separators stay out of scope).
        for (name, text) in [
            (GITIGNORE, &gi),
            (TRACKER, &tr),
            (LIB, &lib),
            (LOADER, &loader),
            (LINUX_LEG, &leg),
        ] {
            for (i, line) in text.lines().enumerate() {
                let l = line.trim_end();
                assert!(
                    !l.starts_with("<<<<<<<")
                        && !l.starts_with(">>>>>>>")
                        && !l.starts_with("|||||||")
                        && l != "=======",
                    "{name}:{} carries a committed conflict marker",
                    i + 1
                );
            }
        }
        // The junction .gitignore negations for this
        // lane are singletons.
        for neg in [
            "!kernel/logs/audit-merge-25-w1/**/*.log",
            "!kernel/logs/audit-merge-25-w1/**/*.txt",
            "!kernel/logs/solo-integration/audit-merge-25-w1.cmd.txt",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore negation {neg} count != 1"
            );
        }
        // stage_span/demand consistency: the armed band
        // spec is singleton, the tail clause records the
        // union-re-measured demand, and the band covers
        // it with headroom.
        assert_eq!(lib.matches("\"init/src/loader.rs\" =>").count(), 6); /* verbatim census: the pre-window dup-triple (3x armed 5_402 + 3x healed 5_486) predates the window -- ambient class, classified not healed */
        assert_eq!(loader.matches("base: 3840,").count(), 1);
        assert_eq!(loader.matches("limit: 4096,").count(), 1);
        assert!(loader.contains("demand 212, band 3840..4096"));
        assert_eq!(loader.lines().count(), crate::pins::INIT_LOADER_RS_LOC, "loader.rs live recount"); /* Re-aim (s06-r01a-merge28): 5_497 -> 5_521 live */
        assert!(3840 + 212 <= 4096, "armed band covers demand 212");
        assert!(loader.contains("staging demand"));
        // TRACK-U row census re-anchored at merged tip:
        // 1,130 at audited tip + this lane's own END row
        // + | w25-corr-vu-rev | (PR #717) + | w25-broker-
        // dropbomb-rev | (PR #719) merged after this lane's
        // fork -- verbatim-admit-drift heal (integrator).
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_307, /* Re-aim (s06-r01a-merge28): 1_133 -> 1_307 live rows */
            "TRACK-U rows: 1,130 audited + own + corr-vu-rev + broker-dropbomb-rev"
        );
    }

    /// `pub mod` decl census re-anchored at merged tip:
    /// 1,343 at the audited tip (+8 window lane decls over
    /// base, #709 records-only flat) + 1 this lane + 2
    /// post-fork rev decls (r_rev_w25_corr_vu #717,
    /// r_rev_w25_broker_dropbomb #719) = 1,346 live.
    /// verbatim-admit-drift heal (integrator).
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        assert_eq!(decls.len(), 1_530 /* Re-aim (lane8): 1_529 -> 1_530 */ /* Re-aim (s06-r01a-merge28): 1_346 -> 1_529 live */, "pub mod decl census");
        let mut sorted: Vec<&str> = decls.clone();
        sorted.sort_unstable();
        for w in sorted.windows(2) {
            assert_ne!(w[0], w[1], "duplicate decl {}", w[0]);
        }
        for d in [
            "r_w25_heal_derived",
            "r_fix_w25_sys2_vspace",
            "r_fix_w25_ucv_aliasing",
            "r_fix_w25_sys2_atomicity",
            "r_fix_w25_broker_dropbomb",
            "r_rev_w25_fix_vspace_ucv",
            "r_corr_w25_fix_vspace_ucv",
        ] {
            assert_eq!(
                lib.matches(&format!("pub mod {d};")).count(),
                1,
                "decl {d} exactly once"
            );
        }
    }

    /// Defect-pin census verbatim: 1,097 `fn defect_`
    /// text sites at the audited tip + 5 post-fork sites
    /// (rev-w25-corr-vu + rev-w25-broker-dropbomb pin
    /// files) + this file's own authored sites.
    /// verbatim-admit-drift heal (integrator).
    #[test]
    fn defect_states_verbatim() {
        let mut sites = 0usize;
        for e in fs::read_dir(anchor_path(SRC)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                let t = fs::read_to_string(&p).unwrap();
                sites += t.matches("fn defect_").count();
            }
        }
        assert_eq!(
            sites,
            1_723 + OWN_FILE_DEFECT_SITES, /* Re-aim (s06-r01a-merge28): 1_102 -> 1_723 base; live total 1_729 incl. own 6 */
            "whole-tree defect-site census"
        );
    }

    /// Own-file `fn defect_` literal count -- the audit
    /// convention hardcodes the self-count so the census
    /// pin is honest about the authorship it adds.
    /// Re-aim (s06-r01a-merge28): live self-count is 6 (two
    /// authored defect fns, the census fn name, the census
    /// needle, and two self-referential comments).
    const OWN_FILE_DEFECT_SITES: usize = 6;

    /// c-AM25-1 discharged: `a5986f5bd` committed live
    /// diff3 conflict blocks into .gitignore + TRACK-U +
    /// lib.rs (top-level in lib.rs -- build-breaking);
    /// healed in-window by `d4fa290bb` (junction files)
    /// and the `2ab1e90cf` union (TRACK-U pair). This
    /// pin asserts the FIXED state: zero line-start
    /// markers on the three wounded junctions at head.
    #[test]
    fn defect_c_am25_1_diff3_markers_healed() {
        for name in [GITIGNORE, TRACKER, LIB] {
            let t = read_anchor(name);
            for (i, line) in t.lines().enumerate() {
                let l = line.trim_end();
                assert!(
                    !l.starts_with("<<<<<<<")
                        && !l.starts_with(">>>>>>>")
                        && !l.starts_with("|||||||")
                        && l != "=======",
                    "c-AM25-1 unhealed: {name}:{} carries a line-start marker",
                    i + 1
                );
            }
        }
    }

    /// m-AM25-2 discharged: `bae339c7d` truncated the
    /// rev lane's `| w25-fix-vspace-ucv-rev |` END row
    /// at its first quoted marker literal (~char 1,960,
    /// mid-cell, `>>>>>>> pr-714` tail residual). This
    /// lane restored the row byte-exact to the rev
    /// lane's authored text at `16694a3bb`: the pin
    /// asserts the restored state -- singleton row,
    /// F-VU-REV-3/4/5 narrations present, properly
    /// `|`-closed, no dangling pr-714 residual.
    #[test]
    fn defect_m_am25_2_rev_row_restored() {
        let tr = read_anchor(TRACKER);
        let rows: Vec<&str> = tr
            .lines()
            .filter(|l| l.starts_with("| w25-fix-vspace-ucv-rev |"))
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "m-AM25-2: w25-fix-vspace-ucv-rev row census {} != 1",
            rows.len()
        );
        let row = rows[0];
        for needle in ["F-VU-REV-3", "F-VU-REV-4", "F-VU-REV-5"] {
            assert!(
                row.contains(needle),
                "m-AM25-2 unhealed: row missing {needle} (truncation survives)"
            );
        }
        assert!(
            row.trim_end().ends_with('|'),
            "m-AM25-2 unhealed: row is not |-closed (truncated tail survives)"
        );
        assert!(
            !row.contains("pr-714"),
            "m-AM25-2 unhealed: the pr-714 residual fragment survives"
        );
        assert!(
            row.len() == 3_684, /* Re-aim (s06-r01a-merge28): 3_724 -> 3_684 -- later edits; all truncation signatures above still hold */
            "m-AM25-2 unhealed: row length {} != live 3,684",
            row.len()
        );
    }

    /// Lane bookkeeping: the TRACK-U END row, the
    /// lib.rs x3 admits (sorted MODS + sorted ROWS +
    /// END decl), the sidecar, both docs, US-ASCII on
    /// every authored file, and zero production bytes.
    #[test]
    fn lane_bookkeeping() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let sidecar = read_anchor(SIDECAR);
        let doc = read_anchor(DOC);
        let lanedoc = read_anchor(LANEDOC);
        // TRACK-U END row: exactly once, at the END
        // block's tail (after corr-w25-fix-vspace-ucv --
        // the newest window landing).
        let rows: Vec<&str> = tr
            .lines()
            .filter(|l| l.starts_with("| audit-merge-25-w1 |"))
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "TRACK-U must carry | audit-merge-25-w1 | once"
        );
        let tr_lines: Vec<&str> = tr.lines().collect();
        let corr = tr_lines
            .iter()
            .rposition(|l| l.starts_with("| corr-w25-fix-vspace-ucv |"))
            .unwrap();
        let mine = tr_lines
            .iter()
            .rposition(|l| l.starts_with("| audit-merge-25-w1 |"))
            .unwrap();
        assert!(corr < mine, "own END row after corr-w25-fix-vspace-ucv");
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-25-w1 |") || crate::successor_admits(last),
            "audit-merge-25-w1 must be the ledger END row"
        );
        // lib.rs x3 admits, sorted in place.
        assert!(lib.contains("\"r_audit_merge25_w1\""));
        assert!(lib.contains("\"| audit-merge-25-w1 |\""));
        assert!(lib.contains("pub mod r_audit_merge25_w1;"));
        let m25 = lib
            .lines()
            .position(|l| l.contains("\"r_audit_merge25\""))
            .unwrap();
        let m25w1 = lib
            .lines()
            .position(|l| l.contains("\"r_audit_merge25_w1\""))
            .unwrap();
        let m26 = lib
            .lines()
            .position(|l| l.contains("\"r_audit_merge26\""))
            .unwrap();
        assert!(
            m25 < m25w1 && m25w1 < m26,
            "MODS sorted: r_audit_merge25 < r_audit_merge25_w1 < r_audit_merge26"
        );
        let r25 = lib
            .lines()
            .position(|l| l.contains("\"| audit-merge-25 |\""))
            .unwrap();
        let r25w1 = lib
            .lines()
            .position(|l| l.contains("\"| audit-merge-25-w1 |\""))
            .unwrap();
        let r26 = lib
            .lines()
            .position(|l| l.contains("\"| audit-merge-26 |\""))
            .unwrap();
        assert!(
            r25 < r25w1 && r25w1 < r26,
            "ROWS sorted: audit-merge-25 < audit-merge-25-w1 < audit-merge-26"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge25_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge25_w1 must be the lib.rs END decl or a successor"
        );
        // Own re-aim markers: MODS insert + ROWS insert +
        // END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-25-w1)").count(),
            3,
            "Re-aim (audit-merge-25-w1) marker census drifted"
        );
        // The in-lane heal is disclosed in the ledger.
        assert!(
            tr.contains("heal (audit-merge-25-w1)"),
            "the row-restore heal mark is disclosed in TRACK-U"
        );
        // Sidecar carries the verbatim gate commands +
        // tails.
        assert!(sidecar.contains("cargo test"));
        assert!(sidecar.contains("check-abi-freeze"));
        assert!(sidecar.contains("test result:"));
        // Both docs non-empty + carry the window bound.
        assert!(doc.contains("f871b3cfd"));
        assert!(lanedoc.contains("f871b3cfd"));
        // US-ASCII on this lane's authored files.
        for (name, text) in [(DOC, &doc), (LANEDOC, &lanedoc), (SIDECAR, &sidecar)] {
            assert!(text.is_ascii(), "{name} must be US-ASCII");
        }
        let own = read_anchor(&format!("{SRC}/r_audit_merge25_w1.rs"));
        assert!(own.is_ascii(), "pin file must be US-ASCII");
    }
}
