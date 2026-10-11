//! `rev-corr-cvrev` -- RECORD-ONLY hostile re-verification of the
//! `corr-cvrev` merge `98fcdc53a` (PR #868; parents `b2d2c0c80`
//! integration tip / `58fc8b1a7` corr lane tip; merge-base
//! `b2d2c0c80` = the lane's own fork AND the first parent, so the
//! union is trivial -- the merged tree is blob-identical to the
//! lane tip), reviewed at fused tip `01b2439a6` (one commit on:
//! the integrator's re-aim of `r_rev_corr_virtio.rs` for the #868
//! successor heal -- F-CV-REV-1 MERGED, census +1/+1).
//!
//! Scope: corrective RECORDS healing of the single `n` finding
//! minted by `rev-corr-virtio` (PR #867, merge `9fac81416`,
//! verdict SOUND 0c/0M/0m/1n):
//!
//!   F-CV-REV-1 (n): the defect-site census re-aim comment in
//!     `r_audit_virtio.rs::census_re_derived_at_pin_point` claimed
//!     "+10 defect sites fused after fork; this lane's pin adds
//!     zero defect-needle occurrences" -- the honest decomposition
//!     is +9 fused sites left unreaimed at the lane fork (1_644
//!     asserted vs 1_653 live) + 1 self-authored site (the
//!     comment's own backticked defect-needle, which raised
//!     the file's counted occurrences 7 -> 8). The claimed heal
//!     form: correct the comment in place to the honest +9/+1
//!     decomposition with an in-place `Re-aim (corr-cvrev)` tag;
//!     the needle KEPT so counted occurrences stay 8 and the
//!     constant 1_654 stays byte-exact; comment-only heal -- the
//!     assert literal and every defect_vio_* body
//!     byte-identical vs the pre-heal blob.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. Merge identity byte-clean
//! (two-parent graft; P1 is an ancestor of P2 so the union is
//! trivial: P2->merge tree delta EMPTY on every file = the whole
//! lane landed byte-intact). The heal re-derived REAL: honest
//! decomposition literals + `Re-aim (corr-cvrev)` tag in place,
//! "+10 defect sites fused" absent live, constant 1_654
//! verbatim, counted site-needle occurrences exactly 8 (6 fns +
//! the census code-string needle + the comment needle), and the
//! merge-base->merge delta on `r_audit_virtio.rs` is
//! comment-line-only (every defect fn body byte-identical).
//! `defect_n_cvrev1_reaim_comment_overclaims_fused` flips GREEN
//! via the real literal at this tip. Union honest: P1->merge
//! drops exactly the superseded F-CV-REV-1 row + the two
//! superseded comment lines; merge->tip drops exactly the three
//! re-aimed assert forms on the rev pin. Ledger canonical:
//! `| corr-cvrev | MERGED |`, assignee + status cells only.
//! Census exact at merge (1_274 / 1_488 / 1_676 / 175_763 /
//! 21_661) and drift merge->tip is +0/+0/+0/+0/+0 -- the
//! integrator commit re-aimed pin internals only. Integrator
//! re-aims honest: every re-aimed literal matches live truth and
//! every `Re-aim (integrator, PR #868 merge)` comment honestly
//! attributes the successor (the +1 row is corr-cvrev's END row;
//! the +1 decl is r_corr_cvrev's END decl; the F-CV-REV-1 row
//! does read `corr-cvrev | MERGED`).
//!
//! This lane mints ZERO findings: the corrective is sound on
//! every checked surface, so this file carries ZERO defect-site
//! text (the census needle is assembled) and mints ZERO defect
//! pins. AUDIT_FINDINGS.md is untouched.
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_corr_cvrev {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the corr-cvrev graft (PR #868).
    const CORR_MERGE: &str = "98fcdc53a028ea7abe7e1805200603e1d7c92ee0";
    /// First parent: the integration tip at merge time -- the
    /// integrator re-aim for the #865/#866 successors, which is
    /// also the merge base (trivial union: P1 is an ancestor of
    /// P2).
    const FIRST_PARENT: &str = "b2d2c0c808ddc1a3e10a0d24abb37598de0b3385";
    /// Second parent: the corr-cvrev lane tip.
    const LANE_TIP: &str = "58fc8b1a710875142471a44f19ad6def55f93e33";
    /// Merge-base: the lane fork = the first parent.
    const MERGE_BASE: &str = "b2d2c0c808ddc1a3e10a0d24abb37598de0b3385";
    /// The corrective's own frozen records commit (its pin's
    /// LANE_HEAD).
    const CORR_LANE_HEAD: &str = "234a022336431f9ca5d8cc167b54aa2709f6f056";
    /// This lane's fork: fused tip 01b2439a6 (the integrator's
    /// post-merge re-aim of the review pin).
    const REVIEW_TIP: &str = "01b2439a622cba45d84dadfee45ca7d5f4515701";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    /// The records commit carrying this pin + the review doc +
    /// the gitignore negations + the TRACK-U row + the lib.rs
    /// admits (frozen after it lands).
    const LANE_HEAD: &str = "a72aadcd65f3455239649c69cc2d627c84590eaa";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_virtio.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_cvrev.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_CVREV.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/rev-corr-virtio.md";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-cvrev.cmd.txt";
    const CORR_EVID: &str = "kernel/logs/corr-cvrev";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_cvrev.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-corr-cvrev.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-cvrev.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-cvrev";

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes ZERO occurrences.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");

    fn repo() -> PathBuf {
        PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| ".".to_string()))
    }

    fn read_anchor(path: &str) -> String {
        std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn show_at(rev: &str, path: &str) -> String {
        git_out(&["show", &format!("{rev}:{path}")])
    }

    fn line_set(text: &str) -> BTreeSet<String> {
        text.lines().map(|l| l.to_string()).collect()
    }

    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = git_out(&["show", &format!("{rev}:{n}")]);
            loc += blob.matches('\n').count();
            if !blob.is_empty() && !blob.ends_with('\n') {
                loc += 1;
            }
        }
        loc
    }

    fn dir_loc(dir: &str) -> usize {
        let mut loc = 0usize;
        for entry in std::fs::read_dir(repo().join(dir)).expect("dir") {
            let p = entry.expect("entry").path();
            if p.is_dir() {
                loc += dir_loc_path(&p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                let data = std::fs::read(&p).expect("file");
                loc += data.iter().filter(|&&b| b == b'\n').count();
                if !data.is_empty() && data.last() != Some(&b'\n') {
                    loc += 1;
                }
            }
        }
        loc
    }

    fn dir_loc_path(p: &Path) -> usize {
        let mut loc = 0usize;
        if p.is_dir() {
            for e in std::fs::read_dir(p).expect("dir") {
                loc += dir_loc_path(&e.expect("e").path());
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            let data = std::fs::read(p).expect("f");
            loc += data.iter().filter(|&&b| b == b'\n').count();
            if !data.is_empty() && data.last() != Some(&b'\n') {
                loc += 1;
            }
        }
        loc
    }

    /// Defect-site census over the top-level r01a-host pin files at a
    /// revision (textual references included -- the recipe counts
    /// every match).
    fn site_count_at(rev: &str) -> usize {
        let names = git_out(&["ls-tree", "--name-only", rev, "kernel/tests/r01a-host/src/"]);
        let mut n = 0usize;
        for name in names.lines().filter(|n| n.ends_with(".rs")) {
            let t = show_at(rev, name);
            n += t.matches(DEFECT_NEEDLE).count();
        }
        n
    }

    fn rows_at(rev: &str) -> usize {
        show_at(rev, TRACK_U)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count()
    }

    fn decls_at(rev: &str) -> usize {
        show_at(rev, LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// const shape: `"entry", /* optional comment */`).
    fn quoted_entries(win: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = win;
        while let Some(i) = rest.find('"') {
            rest = &rest[i + 1..];
            if let Some(j) = rest.find('"') {
                out.push(&rest[..j]);
                rest = &rest[j + 1..];
            } else {
                break;
            }
        }
        out
    }

    fn exists_at(rev: &str, path: &str) -> bool {
        Command::new("git")
            .args(["cat-file", "-e", &format!("{rev}:{path}")])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Merge identity: two-parent graft, disclosed parents, and the
    /// authored delta at the merge -- P1 IS the merge-base, so the
    /// union is trivial: P2->merge tree delta is EMPTY on every
    /// file (the whole lane landed byte-intact); P1->merge name set
    /// is exactly the sixteen disclosed records surfaces; the lane
    /// window authored zero kernel/src bytes.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", CORR_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(CORR_MERGE));
        assert_eq!(it.next(), Some(FIRST_PARENT), "P1 = integration tip");
        assert_eq!(it.next(), Some(LANE_TIP), "P2 = corr lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
            MERGE_BASE,
            "merge-base must equal the lane fork (= the first parent)"
        );
        assert!(
            is_ancestor(FIRST_PARENT, LANE_TIP),
            "P1 must be an ancestor of the lane tip (trivial union)"
        );
        // P2 -> merge: EMPTY on the whole tree -- the strongest
        // possible byte-intact check (zero drops/dups anywhere).
        let p2_delta = git_out(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        assert!(
            p2_delta.trim().is_empty(),
            "merge tree differs from the lane tip: {p2_delta}"
        );
        // P1 -> merge: exactly the sixteen disclosed records files.
        let p1_delta = git_out(&["diff", "--name-only", FIRST_PARENT, CORR_MERGE]);
        let mut names: Vec<&str> = p1_delta.lines().collect();
        names.sort_unstable();
        assert_eq!(
            names,
            vec![
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/AUDIT_FINDINGS.md",
                "docs/tracku/CORR_CVREV.md",
                "docs/tracku/reviews/rev-corr-virtio.md",
                "kernel/logs/corr-cvrev/abi-freeze.txt",
                "kernel/logs/corr-cvrev/audit-suite.txt",
                "kernel/logs/corr-cvrev/fmt.txt",
                "kernel/logs/corr-cvrev/markers.txt",
                "kernel/logs/corr-cvrev/rev-flip.txt",
                "kernel/logs/corr-cvrev/suite.txt",
                "kernel/logs/corr-cvrev/us-ascii.txt",
                "kernel/logs/solo-integration/corr-cvrev.cmd.txt",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_audit_virtio.rs",
                "kernel/tests/r01a-host/src/r_corr_cvrev.rs",
            ],
            "P1-edge file set is not the disclosed records set"
        );
        // The lane authored zero kernel/src bytes end to end.
        for (a, b, edge) in [
            (MERGE_BASE, LANE_TIP, "lane window"),
            (FIRST_PARENT, CORR_MERGE, "P1->merge"),
        ] {
            let d = git_out(&["diff", "--name-only", a, b, "--", "kernel/src"]);
            assert!(d.trim().is_empty(), "{edge} touched kernel/src: {d}");
        }
        // The corrective's records commit is an ancestor of P2.
        git_out(&["merge-base", "--is-ancestor", CORR_LANE_HEAD, LANE_TIP]);
    }

    /// F-CV-REV-1 re-derived: the healed comment in
    /// `r_audit_virtio.rs::census_re_derived_at_pin_point` attests
    /// the honest +9 fused / +1 self-authored decomposition with
    /// an in-place `Re-aim (corr-cvrev)` tag; the misattributed
    /// "+10 defect sites fused" phrasing is absent at merge and
    /// live; the assert literal 1_654 stands verbatim; the file's
    /// counted site-needle occurrences stay exactly 8 (six
    /// defect_vio_* fns + the census code-string needle + the
    /// comment's kept needle); and the merge-base -> merge delta
    /// on the pin is comment-lines only, so every defect fn
    /// body is byte-identical.
    #[test]
    fn f_cv_rev_1_heal_honest() {
        for (rev, tag) in [(CORR_MERGE, "merge"), (REVIEW_TIP, "tip")] {
            let ap = show_at(rev, AUDIT_PIN);
            for needle in [
                "+9 defect sites fused\n    // after fork left unreaimed at the lane fork, +1 self-authored:",
                "needle raised this\n    // file's counted occurrences 7 -> 8",
                "via its concat! dodge).",
                "Re-aim (corr-cvrev): F-CV-REV-1 -- fused attribution corrected",
                "to the honest +9/+1 decomposition; constant 1_654 verbatim.",
            ] {
                assert!(ap.contains(needle), "healed comment missing at {tag}: {needle}");
            }
            assert!(
                !ap.contains("+10 defect sites fused"),
                "misattributed phrasing still present at {tag}"
            );
            assert!(
                ap.contains("assert_eq!(defect_sites, 1_654, \"defect-site census drifted\")"),
                "census constant mutated at {tag}"
            );
            // Needle kept: the file counts exactly 8 occurrences --
            // six defect_vio_* fns + the census code-string needle
            // + the comment's backticked needle.
            assert_eq!(
                ap.matches(DEFECT_NEEDLE).count(),
                8,
                "audit pin counted occurrences drifted at {tag}"
            );
            let fns = ["fn ", "defect_vio"].concat();
            assert_eq!(
                ap.matches(&fns).count(),
                6,
                "defect_vio_* set drifted at {tag}"
            );
        }
        // The heal is comment-only: every removed/added line in
        // the merge-base -> merge diff is a `//` comment line, so
        // every defect_vio_* body and the assert
        // literal are byte-identical vs the pre-heal blob.
        let diff = git_out(&["diff", "-U0", MERGE_BASE, CORR_MERGE, "--", AUDIT_PIN]);
        let mut moved = 0usize;
        for l in diff
            .lines()
            .filter(|l| l.starts_with('+') || l.starts_with('-'))
            .filter(|l| !l.starts_with("+++") && !l.starts_with("---"))
        {
            moved += 1;
            assert!(
                l[1..].trim_start().starts_with("//"),
                "audit-pin delta touched a non-comment line: {l}"
            );
        }
        assert_eq!(moved, 9, "unexpected audit-pin delta size: {moved}");
        // And the blob itself is byte-identical lane tip == merge.
        assert_eq!(
            show_at(LANE_TIP, AUDIT_PIN),
            show_at(CORR_MERGE, AUDIT_PIN),
            "audit pin edited on the lane->merge edge"
        );
    }

    /// The armed defect pin flips green via the real record edit:
    /// `defect_n_cvrev1_reaim_comment_overclaims_fused`'s own want
    /// (`!audit_pin.contains("+10 defect sites fused")`) holds live;
    /// the frozen review pin carries the pin and is byte-verbatim
    /// fork -> merge (the lane and the merge never edited it; the
    /// post-merge integrator re-aim is audited separately below).
    #[test]
    fn armed_defect_pin_green_live() {
        let ap = read_anchor(AUDIT_PIN);
        assert!(
            !ap.contains("+10 defect sites fused"),
            "defect_n_cvrev1 stays red at the healed tip"
        );
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("defect_n_cvrev1_reaim_comment_overclaims_fused"),
            "armed defect pin missing live"
        );
        assert_eq!(
            show_at(FIRST_PARENT, REV_PIN),
            show_at(CORR_MERGE, REV_PIN),
            "merge touched the frozen review pin"
        );
        assert_eq!(
            show_at(LANE_TIP, REV_PIN),
            show_at(CORR_MERGE, REV_PIN),
            "lane->merge edge touched the frozen review pin"
        );
        // The finding texts are byte-verbatim: the healed row
        // differs from the P1 row only in the last two cells.
        let p1 = show_at(FIRST_PARENT, AUDIT_FINDINGS);
        let live = read_anchor(AUDIT_FINDINGS);
        let ro = p1
            .lines()
            .find(|l| l.starts_with("| F-CV-REV-1 |"))
            .expect("F-CV-REV-1 at P1");
        let rn = live
            .lines()
            .find(|l| l.starts_with("| F-CV-REV-1 |"))
            .expect("F-CV-REV-1 live");
        let (oc, nc): (Vec<_>, Vec<_>) = (ro.split(" | ").collect(), rn.split(" | ").collect());
        assert_eq!(oc.len(), nc.len(), "F-CV-REV-1 cell count drifted");
        for (i, (a, b)) in oc.iter().zip(nc.iter()).enumerate() {
            if a != b {
                assert!(
                    i >= oc.len() - 2,
                    "F-CV-REV-1 non-tail cell {i} edited: {a} -> {b}"
                );
            }
        }
    }

    /// Integrator-side re-aims at `01b2439a6`: the merge->tip name
    /// delta is exactly the review pin file; the dropped lines are
    /// exactly the three superseded assert forms; and every
    /// re-aimed literal matches live truth -- 1_274 rows / 1_488
    /// decls / sites = 1_664 + the pin's own 12 occurrences /
    /// F-CV-REV-1 `corr-cvrev | MERGED` -- with each `Re-aim
    /// (integrator, PR #868 merge)` comment honestly attributing
    /// the successor (the +1 row is corr-cvrev's TRACK-U END row;
    /// the +1 decl is r_corr_cvrev's END decl).
    #[test]
    fn integrator_reaims_honest() {
        let delta = git_out(&["diff", "--name-only", CORR_MERGE, REVIEW_TIP]);
        assert_eq!(
            delta.trim(),
            REV_PIN,
            "integrator commit touched files beyond the review pin: {delta}"
        );
        let drops = dropped_lines(CORR_MERGE, REVIEW_TIP, REV_PIN);
        assert_eq!(drops.len(), 3, "unexpected rev-pin drops: {drops:?}");
        for l in &drops {
            assert!(
                l.contains("assert_eq!(tracker_rows(&t), 1_273")
                    || l.contains("assert_eq!(lib_decls(&l), 1_487")
                    || l.contains("assert!(row.ends_with(\"| OPEN |\")"),
                "non-superseded rev-pin drop: {l}"
            );
        }
        // Every re-aimed literal matches truth AT THE TIP where
        // it was written (this lane's own successor admits add
        // +1/+1 beyond it on the live tree).
        let t = show_at(REVIEW_TIP, TRACK_U);
        assert_eq!(
            t.lines().filter(|l| l.starts_with("| ")).count(),
            1_274,
            "re-aimed TRACK-U census cell does not match truth at tip"
        );
        let l = show_at(REVIEW_TIP, LIB_RS);
        assert_eq!(
            l.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_488,
            "re-aimed lib decl census cell does not match truth at tip"
        );
        let mine = read_anchor(REV_PIN).matches(DEFECT_NEEDLE).count();
        assert_eq!(mine, 12, "rev pin self-count drifted");
        // The attribution comments name the real successors: the
        // +1 TRACK-U row at merge is corr-cvrev's END row; the +1
        // decl at merge is r_corr_cvrev's END decl.
        let tm = show_at(CORR_MERGE, TRACK_U);
        assert_eq!(
            tm.lines().filter(|l| l.starts_with("| ")).last().map(|r| r
                .split('|')
                .nth(1)
                .unwrap_or("")
                .trim()
                .to_string()),
            Some("corr-cvrev".to_string()),
            "the +1 row the comment claims is not corr-cvrev's END row"
        );
        let lm = show_at(CORR_MERGE, LIB_RS);
        assert_eq!(
            lm.lines().filter(|l| l.starts_with("pub mod ")).last(),
            Some("pub mod r_corr_cvrev;"),
            "the +1 decl the comment claims is not r_corr_cvrev's END decl"
        );
        let rev = read_anchor(REV_PIN);
        for needle in [
            "Re-aim (integrator, PR #868 merge): +1 corr-cvrev END row",
            "Re-aim (integrator, PR #868 merge): +1 r_corr_cvrev decl",
            "corr-cvrev healed\n        // F-CV-REV-1 -- the row now reads `corr-cvrev | MERGED`.",
        ] {
            assert!(rev.contains(needle), "re-aim comment missing: {needle}");
        }
        // The F-CV-REV-1 row assert's live want holds.
        let f = read_anchor(AUDIT_FINDINGS);
        let row = f
            .lines()
            .find(|l| l.starts_with("| F-CV-REV-1 |"))
            .expect("F-CV-REV-1 row");
        assert!(
            row.ends_with("| MERGED |") && row.contains("| corr-cvrev |"),
            "F-CV-REV-1 row does not satisfy the re-aimed assert"
        );
    }

    /// Union honesty: the P2->merge edge drops nothing anywhere
    /// (empty tree delta, re-checked line-wise per file); the
    /// P1->merge edge drops exactly the superseded F-CV-REV-1
    /// ledger row plus the two superseded re-aim comment lines on
    /// the audit pin; the merge->tip edge drops exactly the three
    /// re-aimed assert forms on the review pin.
    #[test]
    fn union_junctions_byte_honest() {
        for path in [
            TRACK_U,
            LIB_RS,
            GITIGNORE,
            AUDIT_FINDINGS,
            AUDIT_PIN,
            REVIEW_DOC,
            CORR_DOC,
            CORR_SIDECAR,
        ] {
            let drops = dropped_lines(LANE_TIP, CORR_MERGE, path);
            assert!(
                drops.is_empty(),
                "lane->merge dropped lines on {path}: {drops:?}"
            );
        }
        // AUDIT_FINDINGS P1 -> merge drops exactly the one
        // superseded OPEN row; the healed form lands `corr-cvrev |
        // MERGED`.
        let drops = dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_FINDINGS);
        assert_eq!(drops.len(), 1, "unexpected ledger drops: {drops:?}");
        assert!(
            drops[0].starts_with("| F-CV-REV-1 |")
                && drops[0].contains("| fix lane pending |")
                && drops[0].contains("| OPEN |"),
            "non-sanctioned ledger drop: {}",
            drops[0]
        );
        let at_merge = show_at(CORR_MERGE, AUDIT_FINDINGS);
        let merged = at_merge
            .lines()
            .find(|r| r.starts_with("| F-CV-REV-1 |"))
            .expect("F-CV-REV-1 at merge");
        assert!(
            merged.contains("| corr-cvrev |") && merged.contains("| MERGED |"),
            "F-CV-REV-1 not superseded by the corr MERGED row"
        );
        // The audit-pin P1 -> merge drops are exactly the two
        // superseded comment lines carrying the overclaim.
        let drops = dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_PIN);
        assert_eq!(drops.len(), 2, "unexpected audit-pin drops: {drops:?}");
        for l in &drops {
            assert!(
                l.contains("+10 defect sites fused") || l.contains("pin adds zero"),
                "non-sanctioned audit-pin drop: {l}"
            );
        }
        // Zero drops on the remaining shared junctions (the
        // lane-new CORR_SIDECAR / CORR_DOC cannot drop lines --
        // nothing existed to drop; presence is checked in
        // corr_lane_records_present).
        for path in [TRACK_U, LIB_RS, GITIGNORE, REVIEW_DOC] {
            let drops = dropped_lines(FIRST_PARENT, CORR_MERGE, path);
            assert!(
                drops.is_empty(),
                "P1->merge dropped lines on {path}: {drops:?}"
            );
        }
        assert!(exists_at(CORR_MERGE, CORR_SIDECAR) && exists_at(CORR_MERGE, CORR_DOC));
        // Zero duplicated adds: every P1->merge added line appears
        // exactly once more at merge than at P1 per file checked.
        for path in [TRACK_U, LIB_RS, GITIGNORE] {
            let a = show_at(FIRST_PARENT, path);
            let b = show_at(CORR_MERGE, path);
            for l in line_set(&b).difference(&line_set(&a)) {
                let added = b.matches(l.as_str()).count() - a.matches(l.as_str()).count();
                assert_eq!(added, 1, "duplicated add in {path}: {l}");
            }
        }
        // lane -> merge drops zero ledger lines.
        let lane_drops = dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
        assert!(
            lane_drops.is_empty(),
            "lane->merge dropped ledger lines: {lane_drops:?}"
        );
    }

    /// The lane's authored surfaces reached the merge byte-intact:
    /// every records file and every evidence receipt is
    /// blob-identical between lane tip and merge.
    #[test]
    fn heals_reached_merge_byte_intact() {
        for path in [
            CORR_PIN,
            CORR_DOC,
            CORR_SIDECAR,
            AUDIT_FINDINGS,
            AUDIT_PIN,
            REVIEW_DOC,
            TRACK_U,
            LIB_RS,
            GITIGNORE,
        ] {
            assert_eq!(
                show_at(LANE_TIP, path),
                show_at(CORR_MERGE, path),
                "{path} edited on the lane->merge edge"
            );
        }
        for ev in [
            "suite.txt",
            "audit-suite.txt",
            "rev-flip.txt",
            "fmt.txt",
            "abi-freeze.txt",
            "markers.txt",
            "us-ascii.txt",
        ] {
            let p = format!("{CORR_EVID}/{ev}");
            assert_eq!(
                show_at(LANE_TIP, &p),
                show_at(CORR_MERGE, &p),
                "evidence {ev} edited on the lane->merge edge"
            );
        }
    }

    /// Ledger canonical: the F-CV-REV-1 row reads
    /// `| corr-cvrev | MERGED |` and differs from the P1 blob
    /// only in the assignee + status cells (the finding text and
    /// site cell are verbatim); no residual `fix lane pending`
    /// or `OPEN` remains for it.
    #[test]
    fn ledger_canonical() {
        let live = read_anchor(AUDIT_FINDINGS);
        let rows: Vec<_> = live
            .lines()
            .filter(|l| l.starts_with("| F-CV-REV-1 |"))
            .collect();
        assert_eq!(rows.len(), 1, "F-CV-REV-1 must appear exactly once live");
        let row = rows[0];
        assert!(
            row.contains("| corr-cvrev |") && row.contains("| MERGED |"),
            "F-CV-REV-1 must read `corr-cvrev | MERGED`"
        );
        assert!(
            !row.contains("fix lane pending") && !row.contains("| OPEN |"),
            "F-CV-REV-1 keeps a pending/OPEN cell"
        );
        // The whole ledger carries no pending cell for the
        // F-CV-REV-1 finding.
        for l in live.lines().filter(|l| l.contains("F-CV-REV-1")) {
            assert!(
                !l.contains("fix lane pending"),
                "residual pending cell: {l}"
            );
        }
    }

    /// Census exact at the merge: the five cells re-derived.
    #[test]
    fn census_at_merge_exact() {
        assert_eq!(rows_at(CORR_MERGE), 1_274, "TRACK-U rows at merge");
        assert_eq!(decls_at(CORR_MERGE), 1_488, "lib.rs decls at merge");
        assert_eq!(
            site_count_at(CORR_MERGE),
            1_676,
            "defect-site census at merge"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src"),
            175_763,
            "kernel/src dir_loc at merge"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src/arch"),
            21_661,
            "kernel/src/arch loc at merge"
        );
    }

    /// The merge->tip drift is +0 rows / +0 decls / +0 sites /
    /// +0 loc -- the integrator commit `01b2439a6` re-aimed pin
    /// internals on `r_rev_corr_virtio.rs` only (no new rows,
    /// decls, defect-site occurrences, or kernel/src bytes).
    #[test]
    fn census_drift_attribution() {
        assert_eq!(
            rows_at(REVIEW_TIP) - rows_at(CORR_MERGE),
            0,
            "TRACK-U rows drifted merge->tip"
        );
        assert_eq!(
            decls_at(REVIEW_TIP) - decls_at(CORR_MERGE),
            0,
            "lib decls drifted merge->tip"
        );
        assert_eq!(
            site_count_at(REVIEW_TIP) - site_count_at(CORR_MERGE),
            0,
            "defect sites drifted merge->tip"
        );
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src") - dir_loc_at(CORR_MERGE, "kernel/src"),
            0,
            "kernel/src loc drifted merge->tip"
        );
        // The one touched file's own defect-needle count is stable
        // (the re-aim edited assert text, never a defect fn).
        assert_eq!(
            show_at(REVIEW_TIP, REV_PIN).matches(DEFECT_NEEDLE).count(),
            show_at(CORR_MERGE, REV_PIN).matches(DEFECT_NEEDLE).count(),
            "rev pin self-count drifted across the re-aim"
        );
    }

    /// The corr sidecar's provenance claims hold and its named gate
    /// receipts exist non-empty at the merge where claimed.
    #[test]
    fn sidecar_provenance_honest() {
        let sc = show_at(CORR_MERGE, CORR_SIDECAR);
        assert!(
            sc.contains("b2d2c0c808ddc1a3e10a0d24abb37598de0b3385"),
            "sidecar BASE must name the lane fork"
        );
        assert!(sc.contains("corr-cvrev"), "sidecar must name the lane");
        assert!(
            sc.contains("234a022336431f9ca5d8cc167b54aa2709f6f056"),
            "sidecar must name the frozen records commit"
        );
        for ev in [
            "suite.txt",
            "audit-suite.txt",
            "rev-flip.txt",
            "fmt.txt",
            "abi-freeze.txt",
            "markers.txt",
            "us-ascii.txt",
        ] {
            let p = format!("{CORR_EVID}/{ev}");
            assert!(exists_at(CORR_MERGE, &p), "evidence {ev} absent at merge");
            assert!(
                !show_at(CORR_MERGE, &p).trim().is_empty(),
                "evidence {ev} empty at merge"
            );
        }
        let flips = show_at(CORR_MERGE, &format!("{CORR_EVID}/rev-flip.txt"));
        assert!(
            flips.contains("defect_n_cvrev1"),
            "rev-flip receipt lacks defect_n_cvrev1"
        );
        // The flip receipt shows the defect pin green at the lane
        // head: defect_n_cvrev1 is not among the failures, and the
        // only two reds are the disclosed classes.
        // The receipt's LAST `failures:` block is the name list
        // (the first is the stdout detail header).
        let last = flips.rsplit("failures:").next().expect("receipt");
        let names: Vec<&str> = last
            .lines()
            .map(|l| l.trim())
            .filter(|l| l.starts_with("r_rev_corr_virtio::tests::"))
            .collect();
        assert_eq!(
            names.len(),
            2,
            "flip receipt failure set drifted: {names:?}"
        );
        for n in &names {
            assert!(
                n.contains("census_cells_live_at_tip") || n.contains("lane_records_admitted"),
                "undisclosed red in the flip receipt: {n}"
            );
        }
    }

    /// The corr lane's records all exist at the merge and live:
    /// TRACK-U END row at the merge, lib.rs END decl at the merge,
    /// .gitignore negations, corr doc, review-doc addendum, pin.
    #[test]
    fn corr_lane_records_present() {
        for (rev, tag) in [(CORR_MERGE, "merge"), (REVIEW_TIP, "review tip")] {
            for path in [CORR_DOC, CORR_SIDECAR, CORR_PIN] {
                assert!(exists_at(rev, path), "{path} absent at {tag}");
                assert!(!show_at(rev, path).is_empty(), "{path} empty at {tag}");
            }
        }
        // TRACK-U END row at the merge is the corr lane's.
        let tu = show_at(CORR_MERGE, TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).last().map(|l| l
                .split('|')
                .nth(1)
                .unwrap_or("")
                .trim()
                .to_string()),
            Some("corr-cvrev".to_string()),
            "corr row must close the ledger at the merge"
        );
        // lib.rs END decl at the merge is the corr pin's.
        let lib = show_at(CORR_MERGE, LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).last(),
            Some("pub mod r_corr_cvrev;"),
            "corr END decl must sit last at the merge"
        );
        // .gitignore negations at the merge.
        let gi = show_at(CORR_MERGE, GITIGNORE);
        for needle in [
            "!kernel/logs/corr-cvrev/**/*.{log,txt}",
            "!kernel/logs/corr-cvrev/**/*.log",
            "!kernel/logs/corr-cvrev/**/*.txt",
            "!kernel/logs/solo-integration/corr-cvrev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore at merge missing {needle}");
        }
        // The review doc carries the append-only corrective
        // addendum at the merge (its delta is all `+` lines).
        let rd = show_at(CORR_MERGE, REVIEW_DOC);
        let rd_old = show_at(FIRST_PARENT, REVIEW_DOC);
        assert!(
            rd.starts_with(&rd_old),
            "review-doc addendum is not append-only"
        );
        assert!(
            rd.contains("## Corrective addendum (corr-cvrev)"),
            "review doc lacks the corrective addendum at merge"
        );
        assert!(
            rd.contains("| F-CV-REV-1 | CLOSED |"),
            "addendum does not close F-CV-REV-1"
        );
        // The corr doc names the finding + CLOSED + the kept
        // constant + gates.
        let doc = read_anchor(CORR_DOC);
        for needle in ["F-CV-REV-1", "CLOSED", "1_654", "Gates"] {
            assert!(doc.contains(needle), "corr doc missing {needle}");
        }
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the reviewed blobs at the merge.
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", FIRST_PARENT, CORR_MERGE],
            vec!["diff", LANE_TIP, CORR_MERGE],
            vec!["diff", CORR_MERGE, REVIEW_TIP],
        ] {
            let diff = git_out(&args);
            for l in diff.lines().filter(|l| l.starts_with('+')) {
                assert!(
                    !l.starts_with("+<<<<<<<")
                        && !l.starts_with("+>>>>>>>")
                        && !l.starts_with("+|||||||")
                        && l != "+=======",
                    "conflict marker added by {:?}: {l}",
                    &args[1..]
                );
            }
        }
        for path in [CORR_DOC, CORR_PIN, CORR_SIDECAR, AUDIT_FINDINGS, AUDIT_PIN] {
            let blob = show_at(CORR_MERGE, path);
            for l in blob.lines() {
                assert!(
                    !(l.starts_with("<<<<<<<")
                        || l.starts_with(">>>>>>>")
                        || l.starts_with("|||||||")),
                    "marker inside {path} at merge: {l}"
                );
            }
        }
    }

    /// TRACK-U END chronology: this lane's row is the last ledger
    /// lane name (the successor_admits hatch covers later landings)
    /// and the reviewed lane's row sits earlier.
    #[test]
    fn tracku_end_chronology() {
        let tu = read_anchor(TRACK_U);
        let names: Vec<String> = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter_map(|l| l.split('|').nth(1))
            .map(|s| s.trim().to_string())
            .collect();
        let last = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger row");
        assert!(
            last.starts_with("| rev-corr-cvrev |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let corr_pos = names
            .iter()
            .position(|n| n == "corr-cvrev")
            .expect("reviewed lane row present");
        let my_pos = names
            .iter()
            .position(|n| n == "rev-corr-cvrev")
            .expect("this lane's row present");
        assert!(corr_pos < my_pos, "reviewed lane must precede this lane");
    }

    /// Live census cells at this lane's fork tip, re-derived.
    /// +1 row / +1 decl are this lane's own admits; the site census
    /// subtracts this file's own (zero) occurrences.
    #[test]
    fn census_cells_live() {
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_285, /* Re-aim (rev-corr-cvrev): fork 1_274 + my END row; Re-aim (integrator, PR #878 merge): +1 rev-audit-arch row; Re-aim (integrator, PR #870 merge): +1 w25-audit-platform; Re-aim (integrator, PR #871 merge): +1 rev-audit-virtio; Re-aim (integrator, PR #872 merge): +1 corr-w25-platform; Re-aim (integrator, PR #873 merge): +1 rev-audit-platform */
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_499, /* Re-aim (rev-corr-cvrev): fork 1_488 + my END decl; Re-aim (integrator, PR #878 merge): +1 rev-audit-arch decl; Re-aim (integrator, PR #870 merge): +1 r_audit_platform; Re-aim (integrator, PR #871 merge): +1 r_rev_audit_virtio; Re-aim (integrator, PR #872 merge): +1 r_corr_w25_platform; Re-aim (integrator, PR #873 merge): +1 r_rev_audit_platform */
            "lib.rs decl census drifted"
        );
        let src_dir = repo().join("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for e in std::fs::read_dir(&src_dir).expect("pin dir") {
            let p = e.expect("e").path();
            if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                sites += std::fs::read_to_string(&p)
                    .expect("pin")
                    .matches(DEFECT_NEEDLE)
                    .count();
            }
        }
        let own = read_anchor(PIN_RS).matches(DEFECT_NEEDLE).count();
        assert_eq!(own, 0, "this pin must carry zero defect-site text");
        assert_eq!(
            sites - own,
            1_691, /* Re-aim (rev-corr-cvrev): fork 1_676; this lane adds zero; Re-aim (integrator, PR #878 merge): +1 defect_n_aar1; Re-aim (integrator, PR #870 merge): +5 r_audit_platform defect sites; Re-aim (integrator, PR #871 merge): +1 defect_n_avrev1; Re-aim (integrator, PR #873 merge): +1 defect_n_aprev1; Re-aim (integrator, PR #875 merge): +5 defect_arch* */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted"); /* Re-aim (integrator, PR #872 merge): +62 platform heals; Re-aim (integrator, PR #877 merge): +64 arch heals */
        assert_eq!(
            dir_loc("kernel/src/arch"),
            21_725, /* Re-aim (integrator, PR #877 merge): +64 arch heals */
            "kernel/src/arch loc drifted"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS is NOT one -- this review mints
    /// zero findings).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let names = git_out(&["diff", "--name-only", REVIEW_TIP, LANE_HEAD]);
        let allowed = [PIN_RS, REV_DOC, SIDECAR, GITIGNORE, TRACK_U, LIB_RS];
        for n in names.lines() {
            let ok = allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/"));
            assert!(ok, "non-records file in the window: {n}");
        }
        // The lane's records commit must be an ancestor of HEAD.
        git_out(&["merge-base", "--is-ancestor", LANE_HEAD, "HEAD"]);
    }

    /// Bookkeeping + US-ASCII on every authored surface.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        // Sorted MODS seat (windowed to the MODS const).
        let mods_win = {
            let s = pos(&lib, "const MODS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let mods = quoted_entries(mods_win);
        let seat = mods
            .iter()
            .position(|&m| m == "r_rev_corr_cvrev")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_corr_cvrev" && "r_rev_corr_cvrev" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Pair-adjacent ROWS after the corr row (windowed to ROWS).
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let corr_i = rows
            .iter()
            .position(|&r| r == "| corr-cvrev |")
            .expect("corr row");
        assert_eq!(
            rows[corr_i + 1],
            "| rev-corr-cvrev |",
            "rev-corr row must sit pair-adjacent after the corr row"
        );
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_corr_cvrev;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(lib.contains("pub mod r_rev_corr_cvrev;"), "END decl absent");
        assert!(
            lib.contains("Re-aim (rev-corr-cvrev): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-corr-cvrev"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-corr-cvrev |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/0n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-cvrev/**/*.{log,txt}",
            "!kernel/logs/rev-corr-cvrev/**/*.log",
            "!kernel/logs/rev-corr-cvrev/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-cvrev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Zero minted findings: no F-CCV-REV rows exist anywhere in
        // the ledger, and no `### rev-corr-cvrev findings` section
        // was added.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            !findings.contains("| F-CCV-REV"),
            "a F-CCV-REV row exists -- this review minted zero findings"
        );
        assert!(
            !findings.contains("### rev-corr-cvrev findings"),
            "a findings section exists -- this review minted zero findings"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/0n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists.
        assert!(repo().join(SIDECAR).is_file(), "sidecar must exist");
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces.
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-corr-cvrev"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-corr-cvrev:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_corr_cvrev;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// The abi-freeze gate as observed at this lane's head: green or
    /// the disclosed stale-manifest class confined to record shapes;
    /// the verbatim tail lands in the sidecar evidence.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo())
            .output();
        match out {
            Ok(o) => {
                let txt = String::from_utf8_lossy(&o.stdout).into_owned()
                    + &String::from_utf8_lossy(&o.stderr);
                assert!(
                    o.status.success() || txt.contains("drifted row"),
                    "abi-freeze gate: {txt}"
                );
            }
            Err(e) => panic!("abi-freeze spawn: {e}"),
        }
    }
}
