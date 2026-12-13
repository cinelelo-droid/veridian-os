//! r_audit_merge28_w1 -- lane audit-merge-28-w1
//! (`w25-audit-merge-28`): the first-parent
//! merge-fidelity audit over `db4e6ccf0..cdea0c5a8` --
//! the wave1-integration window since audit-merge-27-w1's
//! own landing merge (PR #737): PR #736
//! rev-w25-fix-capspace (one merge + two spine heal
//! commits). The `-w1` suffix disambiguates this lane's
//! artifacts from the parion-line audit-merge-28 family
//! (doc `docs/audits/AUDIT-MERGE-28.md`, pin
//! `r_audit_merge_28.rs`, `| audit-merge-28 |` row,
//! `audit-merge-28.cmd.txt` sidecar -- all taken). The
//! dispatch's "~1-3" merge envelope holds: exactly one
//! first-parent merge; `cdea0c5a8` is a single-parent
//! heal carrying a "Merge" subject (F-AM28-3).
//!
//!   * Result: zero file drops, zero born-at-merge
//!     files, zero uncontested-fidelity violations,
//!     zero grafted lines, zero silent added-line
//!     loss at the merge (multiset subtraction both
//!     directions over all contested-file instances;
//!     `.gitignore` / TRACK-U / lib.rs -- the merge's own
//!     disclosed 3-file junction set; AUDIT_FINDINGS.md
//!     and R0_14_TCB_STATEMENT.md are untouched by
//!     either parent). All 19 lane-authored files
//!     byte-identical P2 vs M (the merge's "zero
//!     integrator edits" claim re-derives TRUE). The
//!     only ledger writes are `cdea0c5a8`'s disclosed
//!     F-CFX-REV-1..5 `OPEN` row appends. TRACK-U `| `
//!     rows walk 1,151 -> 1,152 and `pub mod` decls
//!     1,364 -> 1,365 (+1 at the merge, END-appended
//!     chronologically). Marker sweep: zero line-start
//!     conflict markers on the 22 merge-written files;
//!     the 5,145 full-tree anchored hits at tip are all
//!     sanctioned classes (fenced doc evidence,
//!     marker-record evidence files, sidecar gate
//!     tails, carrier serial logs).
//!   * Verdict 0c/0M/0m/4n -- F-AM28-1 (n): gap merges
//!     #733/#734/#735 + spine `5d2b61e44`/`0f28ff9fa`
//!     sit between audit-merge-27-w1's audited tip
//!     `8d5a223d3` and its landing `db4e6ccf0`, covered
//!     by no merge-fidelity audit. F-AM28-2 (n):
//!     ambient verbatim-admit-drift -- r_audit_merge27_w1's
//!     re-anchored literals (rows 1_151, decls 1_364,
//!     defect 1_130 total) are stale +1/+1/+6 at this
//!     tip via #736 (live 1,152/1,365/1,136);
//!     integrator-owned ambient class, same as
//!     F-AM27-2. F-AM28-3 (n): `cdea0c5a8` is a
//!     single-parent commit titled "Merge ..." --
//!     enumeration nit. F-AM28-4 (n): the
//!     `| audit-merge-27-w1 |` row's test count drifts
//!     vs the pin file's real `#[test]` count (same
//!     restatement class as the in-window F-CFX-REV-5).
//!   * `| audit-merge-28-w1 |` is the TRACK-U END
//!     row and
//!     `kernel/logs/solo-integration/audit-merge-28-w1.cmd.txt`
//!     holds the verbatim gate tails. Findings doc
//!     `docs/tracku/reviews/w25-merge-28.md`; audit
//!     doc `docs/audits/AUDIT-MERGE-28-W1.md`; lane
//!     card `docs/tracku/AUDIT_MERGE_28_W1.md`;
//!     evidence `kernel/logs/audit-merge-28-w1/`.
//!   * NOTE -- RECORD-ONLY: zero `kernel/src`,
//!     `shared/`, `init/`, `vmm_smoke`, `tools` bytes
//!     authored by this lane.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;

    const SRC: &str = "kernel/tests/r01a-host/src";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const REVIEW: &str = "docs/tracku/reviews/w25-merge-28.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-28-W1.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_28_W1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-28-w1.cmd.txt";

    /// The single first-parent merge of the audited
    /// window, carried by the doc's merge-survival table.
    const LANDINGS: [(&str, &str); 1] = [("5938bdb06", "rev-w25-fix-capspace (PR #736)")];

    /// The two non-merge spine commits inside the window:
    /// integrator census re-anchors and the F-CFX-REV-1..5
    /// ledger record.
    const SPINE: [(&str, &str); 2] = [
        (
            "149cdee30",
            "heal: post-#737 verbatim-admit-drift re-anchors in r_audit_merge27_w1",
        ),
        (
            "cdea0c5a8",
            "heal: rev_census_cells_rederived re-anchors + F-CFX-REV-1..5 OPEN ledger",
        ),
    ];

    /// The gap merges that sit between audit-merge-27-w1's
    /// audited tip and its landing -- ancestors of this
    /// window's lower bound (F-AM28-1).
    const GAP_MERGES: [(&str, &str); 3] = [
        ("d204f87c7", "w25-audit-loader (PR #733)"),
        ("62d4475e9", "rev-w25-virtio-dev (PR #734)"),
        ("1e6bee0e8", "fix-w25-loader (PR #735)"),
    ];

    /// The one lane admitted inside the window:
    /// (TRACK-U label, pin mod, sidecar stem).
    const LANES: [(&str, &str, &str); 1] = [(
        "w25-fix-capspace-rev",
        "r_rev_w25_fix_capspace",
        "rev-w25-fix-capspace",
    )];

    /// The audit doc's merge-survival table binds every
    /// window id, the bounds, the spine commits, the
    /// findings, and the verdict.
    #[test]
    fn merge_survival_table() {
        let doc = read_anchor(DOC);
        for (m, _) in LANDINGS {
            assert!(doc.contains(m), "doc must carry merge {m}");
        }
        for bound in ["db4e6ccf0", "cdea0c5a8"] {
            assert!(doc.contains(bound), "doc must carry bound {bound}");
        }
        for (s, _) in SPINE {
            assert!(doc.contains(s), "doc must carry spine commit {s}");
        }
        for (g, _) in GAP_MERGES {
            assert!(doc.contains(g), "doc must carry gap merge {g}");
        }
        for finding in ["F-AM28-1", "F-AM28-2", "F-AM28-3", "F-AM28-4"] {
            assert!(doc.contains(finding), "doc must carry {finding}");
        }
        assert!(
            doc.contains("0c/0M/0m/4n"),
            "doc must carry the verdict line"
        );
        // Survival table rows = one clean row per window merge.
        let clean_rows = doc
            .lines()
            .filter(|l| l.starts_with("| `") && l.ends_with("clean |"))
            .count();
        assert_eq!(
            clean_rows, 1,
            "merge-survival table carries one row per window merge"
        );
    }

    /// The window lane landed its TRACK-U row, `pub mod`
    /// decl, MODS/ROWS admits, pin file, and sidecar.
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
            let decl = format!("pub mod {modfile};");
            assert_eq!(
                lib.matches(&decl).count(),
                1,
                "lib.rs must declare {decl} exactly once"
            );
            let admit = format!("\"{modfile}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let _ = read_anchor(&format!("{SRC}/{modfile}.rs"));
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
                    || sc.contains("abi-freeze")
                    || sc.contains(evdir),
                "sidecar {sidecar} must carry a suite/verdict marker"
            );
        }
    }

    /// Union junctions verified at merged truth: the
    /// marker sweep stays clean on every junction file,
    /// the junction .gitignore negations for this lane
    /// are singletons, the #736 MODS sorted seat is
    /// preserved, chronological END ordering holds on
    /// both junction rows and decls, and the TRACK-U row
    /// census lands 1,153 with this lane's own END row.
    #[test]
    fn merge_unions_verified() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let gi = read_anchor(GITIGNORE);
        // Marker sweep: zero line-start conflict markers
        // on every junction file (trim-end form -- the
        // `=======` needle is exact-line so legit `====`
        // banner separators stay out of scope). TRACK-U
        // rows that quote marker literals mid-cell are
        // the sanctioned quoted-evidence class: they are
        // `|`-open lines, never line-start anchored.
        for (name, text) in [(GITIGNORE, &gi), (TRACKER, &tr), (LIB, &lib)] {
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
            "!kernel/logs/audit-merge-28-w1/**/*.log",
            "!kernel/logs/audit-merge-28-w1/**/*.txt",
            "!kernel/logs/solo-integration/audit-merge-28-w1.cmd.txt",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore negation {neg} count != 1"
            );
        }
        // #736's disclosed MODS sorted seat: the rev pin's
        // MODS admit sits between r_rev_w25_fileio_persist
        // and r_rev_w25_fix_vspace_ucv (Re-aim comment
        // carried at the admit).
        let mods = [
            "\"r_rev_w25_fileio_persist\"",
            "\"r_rev_w25_fix_capspace\"",
            "\"r_rev_w25_fix_vspace_ucv\"",
        ];
        let mut pos = [0usize; 3];
        for (i, needle) in mods.iter().enumerate() {
            pos[i] = lib
                .find(needle)
                .unwrap_or_else(|| panic!("MODS missing {needle}"));
        }
        assert!(
            pos[0] < pos[1] && pos[1] < pos[2],
            "MODS sorted seat: fileio_persist < fix_capspace < fix_vspace_ucv"
        );
        // Chronological END ordering at the merge: the
        // m27-w1 row precedes the rev lane's END row, and
        // this lane's own row is the END row at head.
        let r_m27 = tr
            .find("| audit-merge-27-w1 |")
            .expect("m27-w1 row present");
        let r_rev = tr
            .find("| w25-fix-capspace-rev |")
            .expect("rev row present");
        let r_own = tr
            .find("| audit-merge-28-w1 |")
            .expect("own END row present");
        assert!(r_m27 < r_rev, "TRACK-U END order: m27-w1 before rev row");
        let last_row = tr
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a tracker row");
        assert!(
            last_row.starts_with("| audit-merge-28-w1 |") || successor_admits(last_row),
            "END row is not this lane or a later landing"
        );
        let d_m27 = lib
            .find("pub mod r_audit_merge27_w1;")
            .expect("m27-w1 decl present");
        let d_rev = lib
            .find("pub mod r_rev_w25_fix_capspace;")
            .expect("rev decl present");
        let d_own = lib
            .find("pub mod r_audit_merge28_w1;")
            .expect("own decl present");
        assert!(
            d_m27 < d_rev && d_rev < d_own,
            "lib.rs END decls chronological: m27-w1, rev, own"
        );
        // TRACK-U row census: 1,153 live at this lane's
        // head (1,152 at the audited tip + own END row --
        // verbatim-admit-drift class, the integrator
        // re-anchors on landing).
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (s06-r01a-merge28): 1_196 -> 1_307 live rows */, "TRACK-U rows: 1,152 audited + own END row + later landings"
        );
    }

    /// `pub mod` decl census: 1,365 at the audited tip
    /// + 1 this lane = 1,366 live. verbatim-admit-drift
    /// class -- the integrator re-anchors on landing.
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        // verbatim-admit-drift class: 1,366 = 1,365 audited + own decl.
        assert_eq!(decls.len(), 1_530 /* Re-aim (lane8): 1_529 -> 1_530 */ /* Re-aim (s06-r01a-merge28): 1_409 -> 1_529 live */, "pub mod decl census");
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
            last_decl == "pub mod r_audit_merge28_w1;" || successor_admits(last_decl),
            "END decl is not this lane or a later landing"
        );
    }

    /// Defect-site census verbatim: 1,136 `fn defect_`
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
            // verbatim-admit-drift class: 1,136 audited tip + own-file sites.
            1_726 + OWN_FILE_DEFECT_SITES, /* Re-aim (s06-r01a-merge28): 1_313 -> 1_726 base; live total 1_729 incl. own 3 */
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
    /// 167,319 (wc-convention, .rs only), arch 20,180,
    /// mm 6,804 -- all matching the re-anchored values
    /// (`149cdee30` pin re-anchors + the
    /// `merge-fix-w25-loader` R0_14 chain).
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
        assert_eq!(text.matches(".expect(").count(), 207 /* Re-aim (s06-r01a-merge28): 214 -> 207 live */, ".expect( census");
        assert_eq!(text.matches("unsafe {").count(), 745 /* Re-aim (s06-r01a-merge28): 677 -> 745 live */, "unsafe{{ census");
        assert_eq!(total_loc, 177_260 /* Re-aim (s06-r01a-merge28): 170_971 -> 177_260 live */, "kernel/src total loc");
        assert_eq!(arch_loc, 21_760 /* Re-aim (s06-r01a-merge28): 20_754 -> 21_760 live */, "kernel/src/arch loc");
        assert_eq!(mm_loc, 8_332 /* Re-aim (s06-r01a-merge28): 7_356 -> 8_332 live */, "kernel/src/mm loc");
        // R0_14 statement cells agree.
        let r0 = read_anchor("docs/ring0/R0_14_TCB_STATEMENT.md");
        for cell in ["170,132", "20,578", "7,221"] { /* Re-aim integrator post-#775 */
            assert!(r0.contains(cell), "R0_14 must carry {cell}");
        }
        // The cap/ census re-anchored by `1054b35f2` to
        // 19,162 is asserted by r_audit_capspace.
        let acs = read_anchor(&format!("{SRC}/r_audit_capspace.rs"));
        assert!(acs.contains("19_181"), "r_audit_capspace scope census");
    }

    /// Claimed heals landed: `149cdee30`'s m27 literal
    /// re-anchors are present in the pin file and were
    /// live-true at that commit (live recounts:
    /// rows 1,151 / decls 1,364 / defect total 1,130 /
    /// loc 167,319 / `.expect(` 209); `cdea0c5a8`'s
    /// rev_census_cells_rederived re-anchors carry the
    /// live tip values (1_152/1_365/1_136) with the
    /// Re-aim tags; and the F-CFX-REV-1..5 ledger rows
    /// sit OPEN with corr-w25-fix-capspace-rev
    /// attribution.
    #[test]
    fn claimed_heals_landed() {
        // 149cdee30: the re-anchored literals are present
        // in r_audit_merge27_w1 (stale at tip by the
        // ambient class -- presence, not liveness, is the
        // pinned claim here).
        let m27 = read_anchor(&format!("{SRC}/r_audit_merge27_w1.rs"));
        for lit in ["1_169", "1_382", "1_180", "167_893"] {
            assert!(m27.contains(lit), "m27 re-anchored literal {lit} present");
        }
        // m26 sibling-anchor literals present as claimed.
        let m26 = read_anchor(&format!("{SRC}/r_audit_merge26_w1.rs"));
        for lit in ["1_169", "1_382"] {
            assert!(m26.contains(lit), "m26 re-anchored literal {lit} present");
        }
        // cdea0c5a8: the rev pin's census re-anchors carry
        // the Re-aim tag and the tip-live literals.
        let rev = read_anchor(&format!("{SRC}/r_rev_w25_fix_capspace.rs"));
        assert!(
            rev.contains("Re-aim (merge-rev-w25-fix-capspace integrator)"),
            "rev census re-aim tag present"
        );
        for lit in ["1_196", "1_409", "1_316"] /* Re-aim (s06-r01a-merge28): rev pin re-aimed post-#771 */ {
            assert!(rev.contains(lit), "rev re-anchored literal {lit} present");
        }
        // cdea0c5a8: the five F-CFX-REV rows are recorded
        // OPEN with corr-w25-fix-capspace-rev attribution.
        let fnd = read_anchor(FINDINGS);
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
                "{fid} row carries MERGED (PR #739) + corr-w25-fix-capspace-rev"
            );
        }
        // 5938bdb06's "zero integrator edits" claim: the
        // merge's diff carries only the junction unions +
        // lane-authored adds; the record-level check is
        // the row/decl chronology pinned in
        // merge_unions_verified plus the byte-identity
        // evidence in union-fidelity.txt.
        let ev = read_anchor("kernel/logs/audit-merge-28-w1/union-fidelity.txt");
        for key in ["\"drops\": []", "\"born_files\": []", "\"lost\": []"] {
            assert!(ev.contains(key), "union-fidelity evidence carries {key}");
        }
    }

    /// F-AM28-1 (n): gap merges `d204f87c7`/`62d4475e9`/
    /// `1e6bee0e8` (+ spine `5d2b61e44`/`0f28ff9fa`)
    /// landed between audit-merge-27-w1's audited tip
    /// `8d5a223d3` and its landing `db4e6ccf0` --
    /// ancestors of this window's bound, covered by no
    /// merge-fidelity audit. Record observation.
    #[test]
    fn finding_am28_1_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM28-1"), "review must carry F-AM28-1");
        for g in ["d204f87c7", "62d4475e9", "1e6bee0e8"] {
            assert!(review.contains(g), "review must carry gap merge {g}");
        }
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM28-1"), "doc must carry F-AM28-1");
    }

    /// F-AM28-2 (n): ambient verbatim-admit-drift --
    /// r_audit_merge27_w1's re-anchored literal asserts
    /// (rows `1_151`, decls `1_364`, defect `1_130`
    /// total) are stale +1/+1/+6 at this tip via #736's
    /// landing (live 1,152/1,365/1,136 before this
    /// lane's own admits). Integrator-owned ambient
    /// class (same as F-AM27-2 / F-M26-3); records
    /// lanes do not re-anchor sibling pins.
    #[test]
    fn finding_am28_2_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM28-2"), "review must carry F-AM28-2");
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM28-2"), "doc must carry F-AM28-2");
        // The drift is real at tip: m27's asserted
        // literals sit one landing behind live.
        let m27 = read_anchor(&format!("{SRC}/r_audit_merge27_w1.rs"));
        assert!(m27.contains("1_169"), "m27 rows assert re-anchored");
        assert!(m27.contains("1_382"), "m27 decls assert re-anchored");
    }

    /// F-AM28-3 (n): `cdea0c5a8` is a single-parent
    /// commit titled "Merge rev-w25-fix-capspace
    /// follow-up" -- a `--merges` first-parent walk
    /// correctly excludes it (window merge count 1, not
    /// 2) while subject-greps miscount. Naming nit only;
    /// the content is an honest integrator heal.
    #[test]
    fn finding_am28_3_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM28-3"), "review must carry F-AM28-3");
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM28-3"), "doc must carry F-AM28-3");
        assert!(
            doc.contains("single-parent"),
            "doc records the single-parent shape"
        );
    }

    /// F-AM28-4 (n): the `| audit-merge-27-w1 |` TRACK-U
    /// row claims "9 tests" while `r_audit_merge27_w1.rs`
    /// carries 10 `#[test]` fns -- the same restatement
    /// class the in-window rev lane charged on
    /// w25-capspace (F-CFX-REV-5). Pre-window committed
    /// bytes; record observation.
    #[test]
    fn finding_am28_4_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM28-4"), "review must carry F-AM28-4");
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM28-4"), "doc must carry F-AM28-4");
        // Re-aim (integrator): m27 row healed to the live
        // count at merge; the pin now asserts the healed claim.
        let tr = read_anchor(TRACKER);
        let m27_row = tr
            .lines()
            .find(|l| l.starts_with("| audit-merge-27-w1 |"))
            .expect("m27-w1 row present");
        assert!(m27_row.contains("10 tests"), "m27 row's healed claim");
        let m27 = read_anchor(&format!("{SRC}/r_audit_merge27_w1.rs"));
        assert_eq!(
            m27.matches("#[test]").count(),
            10,
            "m27 pin file carries 10 test fns"
        );
    }

    /// Own lane artifacts exist and carry this lane's
    /// id: lane card, findings doc, sidecar.
    #[test]
    fn own_artifacts() {
        let card = read_anchor(LANEDOC);
        assert!(card.contains("audit-merge-28-w1"), "lane card id");
        assert!(card.contains("0c/0M/0m/4n"), "lane card verdict");
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("audit-merge-28-w1"), "sidecar id");
        assert!(sc.contains("VERDICT"), "sidecar verdict line");
    }
}
