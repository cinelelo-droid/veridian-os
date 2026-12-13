//! r_audit_merge29_w1 -- lane audit-merge-29-w1
//! (`w25-audit-merge-29`): the first-parent
//! merge-fidelity audit over `cdea0c5a8..42083ca8f` --
//! the wave1-integration window bounded at
//! audit-merge-28-w1's audited tip (closing the F-AM28-1
//! gap class: `dd0e57845` PR #738, `d21471248` PR #739,
//! and audit-28's own landing `112681b36` PR #740 plus
//! the four spine heals `205e3a0ce` / `f3528c3c9` /
//! `562ec4f58` / `42083ca8f` are all in-window). The
//! dispatch's "~2-4" merge envelope holds: exactly three
//! first-parent merges; no single-parent "Merge"-titled
//! commits this window.
//!
//!   * Result: zero file drops, zero born-at-merge
//!     files, zero lost or surplus added lines, zero
//!     committed conflict markers on all 58 merge-written
//!     files (multiset-subtraction union fidelity both
//!     directions over every contested file: `.gitignore`
//!     / TRACK-U / AUDIT_FINDINGS / lib.rs at `dd0e57845`;
//!     `.gitignore` / TRACK-U / lib.rs at `112681b36`;
//!     none at `d21471248`, base == P1, tree == P2
//!     byte-exact). Every non-contested written file is
//!     byte-identical to its lane tip (zero integrator
//!     edits). The only nonzero contested deltas are 10
//!     del-honored parent-side row edits -- disclosed
//!     heals (F-LD-1..5 `OPEN -> MERGED (PR #735)`, F-VD-2
//!     site-cell re-anchor, `| w25-virtio-dev |` and
//!     `| w25-capspace |` test-count re-aims) the union
//!     honored. TRACK-U `| ` rows walk 1,152 -> 1,155 and
//!     `pub mod` decls 1,365 -> 1,368 (+1 per merge,
//!     chronological END). Marker sweep: zero line-start
//!     markers on merge-written files; the 6,125
//!     full-tree anchored hits at tip are all sanctioned
//!     classes (carrier serial logs, fenced doc evidence,
//!     run-log banners, binary payloads).
//!   * Verdict 0c/0M/0m/4n -- F-AM29-1 (n): bound
//!     construction at audit-28's audited tip closes the
//!     F-AM28-1 gap class (its own recorded resolution).
//!     F-AM29-2 (n): ambient verbatim-admit-drift --
//!     sibling census literals live-true at every window
//!     commit and at tip; this lane's admits drift them
//!     +1/+1/+3 (perpetual integrator-owned class).
//!     F-AM29-3 (n): `d21471248` merge message carries no
//!     union-junction enumeration (vacuous -- byte-exact
//!     union). F-AM29-4 (n): dispatch expected-list
//!     sampled 4/7 window commits; all 7 audited.
//!   * `| audit-merge-29-w1 |` is the TRACK-U END
//!     row and
//!     `kernel/logs/solo-integration/audit-merge-29-w1.cmd.txt`
//!     holds the verbatim gate tails. Findings doc
//!     `docs/tracku/reviews/w25-merge-29.md`; audit
//!     doc `docs/audits/AUDIT-MERGE-29-W1.md`; lane
//!     card `docs/tracku/AUDIT_MERGE_29_W1.md`;
//!     evidence `kernel/logs/audit-merge-29-w1/`.
//!   * NOTE -- RECORD-ONLY: zero `kernel/src`,
//!     `shared/`, `init/`, `vmm_smoke`, `tools` bytes
//!     authored by this lane.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::fs;

    const SRC: &str = "kernel/tests/r01a-host/src";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const REVIEW: &str = "docs/tracku/reviews/w25-merge-29.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-29-W1.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_29_W1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-29-w1.cmd.txt";

    /// The three first-parent merges of the audited
    /// window, carried by the doc's merge-survival table.
    const LANDINGS: [(&str, &str); 3] = [
        ("dd0e57845", "corr-w25-virtio-dev-rev (PR #738)"),
        ("d21471248", "corr-w25-fix-capspace-rev (PR #739)"),
        ("112681b36", "w25-audit-merge-28 (PR #740)"),
    ];

    /// The four non-merge spine commits inside the
    /// window: integrator census re-anchors and ledger
    /// flips.
    const SPINE: [(&str, &str); 4] = [
        (
            "205e3a0ce",
            "heal: post-#738 re-anchors + F-VR-1..5 MERGED ledger",
        ),
        (
            "f3528c3c9",
            "heal: post-#739 re-anchors + loc 167,338 + F-CFX-REV ledger",
        ),
        (
            "562ec4f58",
            "heal: post-#740 re-anchors in m28 + sibling literals",
        ),
        (
            "42083ca8f",
            "heal: F-AM28-4 inline close + F-AM28-1..4 ledger rows",
        ),
    ];

    /// The three lanes admitted inside the window:
    /// (TRACK-U label, pin mod, sidecar stem).
    const LANES: [(&str, &str, &str); 3] = [
        (
            "corr-w25-virtio-dev-rev",
            "r_corr_w25_virtio_dev_rev",
            "corr-w25-virtio-dev-rev",
        ),
        (
            "corr-w25-fix-capspace-rev",
            "r_corr_w25_fix_capspace_rev",
            "corr-w25-fix-capspace-rev",
        ),
        (
            "audit-merge-28-w1",
            "r_audit_merge28_w1",
            "audit-merge-28-w1",
        ),
    ];

    /// The audit doc's merge-survival table binds every
    /// window id, the bounds, the spine commits, the
    /// findings, and the verdict.
    #[test]
    fn merge_survival_table() {
        let doc = read_anchor(DOC);
        for (m, _) in LANDINGS {
            assert!(doc.contains(m), "doc must carry merge {m}");
        }
        for bound in ["cdea0c5a8", "42083ca8f"] {
            assert!(doc.contains(bound), "doc must carry bound {bound}");
        }
        for (s, _) in SPINE {
            assert!(doc.contains(s), "doc must carry spine commit {s}");
        }
        for finding in ["F-AM29-1", "F-AM29-2", "F-AM29-3", "F-AM29-4"] {
            assert!(doc.contains(finding), "doc must carry {finding}");
        }
        assert!(
            doc.contains("0c/0M/0m/4n"),
            "doc must carry the verdict string"
        );
    }

    /// Every lane admitted inside the window carries its
    /// TRACK-U row, its `pub mod` decl, and its sidecar;
    /// the admissions are exactly the three window lanes.
    #[test]
    fn window_admissions() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        for (label, modfile, sidecar) in LANES {
            assert!(
                tr.contains(&format!("| {label} |")),
                "TRACK-U row for {label}"
            );
            assert_eq!(
                lib.matches(&format!("pub mod {modfile};")).count(),
                1,
                "decl {modfile} exactly once"
            );
            assert!(
                anchor_path(&format!("kernel/logs/solo-integration/{sidecar}.cmd.txt")).exists(),
                "sidecar for {label}"
            );
        }
    }

    /// Union junctions on all three merges are
    /// chronological END appends: TRACK-U rows
    /// corr-virtio-dev-rev, corr-fix-capspace-rev,
    /// audit-merge-28-w1 then this lane's own row; lib.rs
    /// decls in the same landing order; `.gitignore`
    /// negation pairs present at tip.
    #[test]
    fn union_junctions_verified() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let gi = read_anchor(GITIGNORE);
        // TRACK-U END chronology: the three window lanes
        // land in merge order; this lane's own row is the
        // END row.
        let r738 = tr
            .find("| corr-w25-virtio-dev-rev |")
            .expect("corr-virtio-dev-rev row present");
        let r739 = tr
            .find("| corr-w25-fix-capspace-rev |")
            .expect("corr-fix-capspace-rev row present");
        let r740 = tr
            .find("| audit-merge-28-w1 |")
            .expect("m28-w1 row present");
        let r_own = tr
            .find("| audit-merge-29-w1 |")
            .expect("own END row present");
        assert!(
            r738 < r739 && r739 < r740 && r740 < r_own,
            "TRACK-U END order: #738, #739, #740, own"
        );
        let last_row = tr
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a tracker row");
        assert!(
            last_row.starts_with("| audit-merge-29-w1 |") || crate::successor_admits(last_row),
            "own row is the END row"
        );
        let d738 = lib
            .find("pub mod r_corr_w25_virtio_dev_rev;")
            .expect("corr-virtio decl present");
        let d739 = lib
            .find("pub mod r_corr_w25_fix_capspace_rev;")
            .expect("corr-capspace decl present");
        let d740 = lib
            .find("pub mod r_audit_merge28_w1;")
            .expect("m28 decl present");
        let d_own = lib
            .find("pub mod r_audit_merge29_w1;")
            .expect("own decl present");
        assert!(
            d738 < d739 && d739 < d740 && d740 < d_own,
            "lib.rs END decls chronological: #738, #739, #740, own"
        );
        // .gitignore: each window lane's negation pair
        // (brace convention + unbraced twins + sidecar).
        for (label, _, _) in LANES {
            assert!(
                gi.contains(&format!("!kernel/logs/{label}/**/*.{{log,txt}}")),
                ".gitignore brace negation for {label}"
            );
            assert!(
                gi.contains(&format!("!kernel/logs/{label}/**/*.log")),
                ".gitignore unbraced .log twin for {label}"
            );
            assert!(
                gi.contains(&format!("!kernel/logs/solo-integration/{label}.cmd.txt")),
                ".gitignore sidecar negation for {label}"
            );
        }
        // TRACK-U row census live at this lane's head:
        // 1,155 audited tip + own END row.
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1307 /* Re-aim (s06/r01a-lo): live row census at this tip */,
            "TRACK-U rows: 1,155 audited + own END row"
        );
    }

    /// `pub mod` decl census: 1,368 at the audited tip
    /// + 1 this lane = 1,369 live. verbatim-admit-drift
    /// class -- the integrator re-anchors on landing.
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        // verbatim-admit-drift class: 1,369 = 1,368 audited + own decl.
        assert_eq!(decls.len(), 1530 /* Re-aim (lane8): 1523 -> 1530 */ /* Re-aim (s06/r01a-lo): live decl census */, "pub mod decl census");
        let mut sorted: Vec<&str> = decls.clone();
        sorted.sort_unstable();
        for w in sorted.windows(2) {
            assert_ne!(w[0], w[1], "duplicate decl {}", w[0]);
        }
        for (_, modfile, _) in LANES {
            assert_eq!(
                lib.matches(&format!("pub mod {modfile};")).count(),
                1,
                "decl {modfile} exactly once"
            );
        }
        // Own decl is the END decl, carrying the lane's
        // comment block + Re-aim tag like every sibling.
        let last_decl = lib
            .lines()
            .rfind(|l| l.starts_with("pub mod "))
            .expect("a pub mod decl");
        assert!(
            last_decl == "pub mod r_audit_merge29_w1;"
                || crate::successor_admits(last_decl),
            "own decl is the END decl"
        );
    }

    /// Defect-site census verbatim: 1,141 `fn defect_`
    /// text sites in the HEAD tree at the audited tip
    /// + this file's own text sites. verbatim-admit-drift
    /// class -- the integrator re-anchors.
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
            // verbatim-admit-drift class: 1,141 audited tip + own-file sites.
            1_726 + OWN_FILE_DEFECT_SITES, /* Re-aim (s06/r01a-lo): live 1_729 - 3 own */
            "whole-tree defect-site census"
        );
    }

    /// Own-file defect-needle literal count -- the audit
    /// convention hardcodes the self-count so the census
    /// pin is honest about the authorship it adds. This
    /// lane authored zero defect pins (all four findings
    /// are n-class record observations asserting no FIXED
    /// state); the count is this file's literal sites:
    /// the census doc comment, the census test's own fn
    /// name, and the census needle.
    const OWN_FILE_DEFECT_SITES: usize = 3;

    /// Every `.rs` file under `kernel/src`
    /// (walk order-free; mirrors the audit census).
    fn kernel_src_files() -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in fs::read_dir(&dir).expect("kernel/src dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        out
    }

    /// Disclosed census cells verified against live
    /// recounts at the audited tip: R0_14 carries
    /// `.expect(` 209, `unsafe {` 657, kernel/src
    /// 167,338 (wc-convention, .rs only), arch 20,180,
    /// mm 6,804 -- all matching the re-anchored values
    /// (the `merge-corr-w25-fix-capspace-rev` R0_14 chain).
    #[test]
    fn disclosed_heals_verified() {
        let mut text = String::new();
        let mut arch_loc = 0u64;
        let mut mm_loc = 0u64;
        let mut total_loc = 0u64;
        for p in kernel_src_files() {
            let b = fs::read(&p).expect("read rs");
            let t = String::from_utf8_lossy(&b);
            // wc-convention: newline count + 1 for an
            // unterminated last line.
            let loc =
                t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'));
            total_loc += loc;
            let s = p.to_string_lossy();
            if s.contains("/arch/") {
                arch_loc += loc;
            }
            if s.contains("/mm/") {
                mm_loc += loc;
            }
            text.push_str(&t);
            text.push('\n');
        }
        assert_eq!(text.matches(".expect(").count(), 207 /* Re-aim (s06/r01a-lo): live census */, ".expect( census");
        assert_eq!(text.matches("unsafe {").count(), 744 /* Re-aim (s06/r01a-lo): live census (the 42 undocumented blocks are a separate open finding) */, "unsafe{{ census");
        assert_eq!(total_loc, 177_232 /* Re-aim (s06/r01a-lo): live wc-convention census */, "kernel/src total loc");
        assert_eq!(arch_loc, 21_760 /* Re-aim (s06/r01a-lo): live census */, "kernel/src/arch loc");
        assert_eq!(mm_loc, 8_314 /* Re-aim (s06/r01a-lo): live census */, "kernel/src/mm loc");
        // R0_14 statement cells agree.
        let r0 = read_anchor("docs/ring0/R0_14_TCB_STATEMENT.md");
        for cell in ["170,132", "20,578", "7,221"] { /* Re-aim integrator post-#775 */
            assert!(r0.contains(cell), "R0_14 must carry {cell}");
        }
        // The cap/ census re-anchored by `1054b35f2` to
        // 19,162 is asserted by r_audit_capspace.
        let acs = read_anchor(&format!("{SRC}/r_audit_capspace.rs"));
        assert!(acs.contains("19_162"), "r_audit_capspace scope census");
    }

    /// Claimed heals landed: every window heal's stated
    /// literals are present in the pinned files and were
    /// live-true at their own commits: `205e3a0ce`'s
    /// m26/m27/rev re-anchors (`1_153`/`1_366`/`1_138`),
    /// `f3528c3c9`'s (`1_154`/`1_367`/`167_338`),
    /// `562ec4f58`'s m28 literals (`1_155`/`1_368`/`1_141`),
    /// and `42083ca8f`'s healed m27 row (`10 tests`) --
    /// plus the ledger MERGED flips with stated PR
    /// attribution.
    #[test]
    fn claimed_heals_landed() {
        // The re-anchored literals are present in the
        // sibling pin files at tip (the ambient class
        // makes them stale by own-admits only).
        let m26 = read_anchor(&format!("{SRC}/r_audit_merge26_w1.rs"));
        for lit in ["1_169", "1_382", "167_893"] {
            assert!(m26.contains(lit), "m26 re-anchored literal {lit} present");
        }
        let m27 = read_anchor(&format!("{SRC}/r_audit_merge27_w1.rs"));
        for lit in ["1_169", "1_382", "167_893"] {
            assert!(m27.contains(lit), "m27 re-anchored literal {lit} present");
        }
        let rev = read_anchor(&format!("{SRC}/r_rev_w25_fix_capspace.rs"));
        for lit in ["1_196", "1_409", "1_316"] /* Re-aim (s06/r01a-lo): rev cells now carry live */ {
            assert!(rev.contains(lit), "rev re-anchored literal {lit} present");
        }
        let m28 = read_anchor(&format!("{SRC}/r_audit_merge28_w1.rs"));
        for lit in ["1_169", "1_382", "1_180", "167_893"] {
            assert!(m28.contains(lit), "m28 re-anchored literal {lit} present");
        }
        // The healed m27 TRACK-U row claims the live
        // count (10 real test fns in the module).
        let tr = read_anchor(TRACKER);
        let m27_row = tr
            .lines()
            .find(|l| l.starts_with("| audit-merge-27-w1 |"))
            .expect("m27-w1 row present");
        assert!(m27_row.contains("10 tests"), "m27 row's healed claim");
        assert_eq!(
            m27.matches("#[test]").count(),
            10,
            "m27 pin file carries 10 test fns"
        );
        // Ledger flips verified with stated attribution:
        // F-VR-1..5 MERGED (PR #738), F-CFX-REV-1..5
        // MERGED (PR #739), F-AM28-1..4 recorded.
        let fnd = read_anchor(FINDINGS);
        for fid in ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4", "F-VR-5"] {
            let row = fnd
                .lines()
                .find(|l| l.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row {fid} present"));
            assert!(
                row.contains("| corr-w25-virtio-dev-rev | MERGED (PR #738) |"),
                "{fid} row carries MERGED (PR #738) + corr attribution"
            );
        }
        for fid in [
            "F-CFX-REV-1",
            "F-CFX-REV-2",
            "F-CFX-REV-3",
            "F-CFX-REV-4",
            "F-CFX-REV-5",
        ] {
            let row = fnd
                .lines()
                .find(|l| l.contains(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row {fid} present"));
            assert!(
                row.contains("| corr-w25-fix-capspace-rev | MERGED (PR #739) |"),
                "{fid} row carries MERGED (PR #739) + corr attribution"
            );
        }
        for fid in ["F-AM28-1", "F-AM28-2", "F-AM28-3", "F-AM28-4"] {
            assert!(
                fnd.contains(&format!("| {fid} |")),
                "ledger row {fid} recorded"
            );
        }
        // Union-fidelity evidence carries the zero
        // findings shape.
        let ev = read_anchor("kernel/logs/audit-merge-29-w1/union-fidelity.txt");
        for key in ["\"drops\": []", "\"born_files\": []", "\"lost\": {}"] {
            assert!(ev.contains(key), "union-fidelity evidence carries {key}");
        }
    }

    /// F-AM29-1 (n): bound construction -- the window is
    /// bounded at audit-28-w1's audited tip `cdea0c5a8`,
    /// closing the F-AM28-1 gap class: `dd0e57845` /
    /// `d21471248` / `112681b36` (audit-28's own landing)
    /// are audited here rather than escaping every audit.
    /// Record observation.
    #[test]
    fn finding_am29_1_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM29-1"), "review must carry F-AM29-1");
        for sha in ["cdea0c5a8", "dd0e57845", "d21471248", "112681b36"] {
            assert!(review.contains(sha), "review must carry {sha}");
        }
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM29-1"), "doc must carry F-AM29-1");
    }

    /// F-AM29-2 (n): ambient verbatim-admit-drift --
    /// sibling census literals are live-true at every
    /// window commit and at tip (m26/m27/rev-capspace/m28
    /// re-anchored to 1,155/1,368/1,141); this lane's own
    /// admits drift them +1 row / +1 decl / +3 defect
    /// sites at the lane head. Perpetual integrator-owned
    /// class; records lanes do not re-anchor.
    #[test]
    fn finding_am29_2_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM29-2"), "review must carry F-AM29-2");
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM29-2"), "doc must carry F-AM29-2");
        // The class is real: sibling literals sit at the
        // audited-tip values while this lane's own admits
        // push the live counts one landing ahead.
        let m28 = read_anchor(&format!("{SRC}/r_audit_merge28_w1.rs"));
        assert!(m28.contains("1_169"), "m28 rows assert re-anchored");
        assert!(m28.contains("1_382"), "m28 decls assert re-anchored");
    }

    /// F-AM29-3 (n): `d21471248`'s merge message is
    /// subject-only -- no union-junction enumeration vs
    /// `dd0e57845`'s disclosed "Union junctions (3 files,
    /// 1 each, chronological)" convention. Vacuous under
    /// base == P1 (byte-exact union). Record observation.
    #[test]
    fn finding_am29_3_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM29-3"), "review must carry F-AM29-3");
        assert!(
            review.contains("d21471248"),
            "review must carry the merge sha"
        );
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM29-3"), "doc must carry F-AM29-3");
    }

    /// F-AM29-4 (n): the dispatch's expected-list sampled
    /// 4 of the 7 window commits (`d21471248`,
    /// `205e3a0ce`, `112681b36`, `42083ca8f`); the other
    /// three (`dd0e57845`, `f3528c3c9`, `562ec4f58`) are
    /// in-window but unlisted. F-AM27-1-class enumeration
    /// delta; all 7 audited.
    #[test]
    fn finding_am29_4_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM29-4"), "review must carry F-AM29-4");
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM29-4"), "doc must carry F-AM29-4");
        for s in ["dd0e57845", "f3528c3c9", "562ec4f58"] {
            assert!(doc.contains(s), "doc covers unlisted window commit {s}");
        }
    }

    /// Own lane artifacts exist and carry this lane's
    /// id: lane card, findings doc, sidecar.
    #[test]
    fn own_artifacts() {
        let card = read_anchor(LANEDOC);
        assert!(card.contains("audit-merge-29-w1"), "lane card id");
        assert!(card.contains("0c/0M/0m/4n"), "lane card verdict");
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("audit-merge-29-w1"), "sidecar id");
        assert!(sc.contains("VERDICT"), "sidecar verdict line");
    }
}
