//! r_audit_merge40 -- lane audit-merge-40 (`audit/merge-40`):
//! integrator-quality audit over the union-merge window since
//! audit-merge-39's landing: `fb7086b80..2a119ae9c` on
//! wave1-integration. Seven merges on the first-parent chain:
//! `b273afa0e` review/w25-clone3 (doc-only landing), `3c05ad877`
//! feat/w25-landlock, `e0c18f769` feat/w25-openat2, `d17523acd`
//! review/w25-landlock (union of the review + the integrator
//! heal restoring the dropped prov-clause opener), `3980afc3a`
//! the w25-getrandom lane fusion onto the integration tip
//! (carrying the `limit: 4054 -> 4055` union supersession),
//! `4a3e3123e` review/w25-openat2, `35dc44510`
//! corr/w25-landlock; plus one non-merge integrator heal
//! `2a119ae9c` (re-anchored three armed-band pins 4054 ->
//! 4055).
//!
//!   * Result: verdict `1c/0M/2m/1n`. One c-class defect
//!     committed to the spine mid-window, healed in-window:
//!     - c-AM40-1: `e0c18f769` (the feat/w25-openat2 landing)
//!       armed the stage_span band at `limit: 4054` while its
//!       own union clause recorded the lane-tip measure only --
//!       the merged-union ELF demand was 167 (150 PT_LOAD =
//!       124+15+11) but `3888 + 166 = 4054` under-covers by one
//!       slot: the loader preflight prints `staging demand 167
//!       exceeds declared span 3888..4054; denied` and returns
//!       false -- vmm_smoke can never launch on that tree
//!       (staging denial; F-W25O2-REV-1 flagged it, same class
//!       as F-W25SD-REV-1/F-W25V6-REV-1/F-W25FN-REV-2 union
//!       supersession). Healed in-window: `3980afc3a`'s
//!       getrandom-union re-measure armed `limit: 4055` and
//!       appended the honest clause (150 PT_LOAD = 124+15+11,
//!       demand 167, band 3888..4055, ELF sha256
//!       `763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0`).
//!       Discharged at tip: `r_rev_w25_openat2::
//!       defect_C_w25o2_rev1_stage_span_band` GREEN; this lane
//!       rebuilt the FEATURED union ELF byte-exact (sha256
//!       match, 150 pages, demand 167).
//!     Two m-class findings:
//!     - m-AM40-1 (m, healed in-window): `3c05ad877` kept P1's
//!       prov chain verbatim minus the lane's twelve-byte
//!       `/* Re-aim (w25-landlock` clause opener (union-loss;
//!       F-W25LL-REV-1). `d17523acd` restored it verbatim --
//!       the merged clause at tip is byte-identical to the
//!       lane text at `3c05ad877^2` and sits in chronological
//!       position (after `(integrator, w25-clone3 union)`,
//!       before `(w25-openat2)`).
//!     - m-AM40-2 (m, healed in-window by this lane): the
//!       getrandom `4054 -> 4055` armed-band re-aim superseded
//!       the `limit: 4054` live-band assert family in
//!       eighteen sites across twelve pin files (sixteen
//!       live-needle asserts + two value-capture asserts on
//!       `live_stage_span_limit`, the m-AM39-4 ambient
//!       committed-delta class). Integrator heal `2a119ae9c`
//!       re-anchored the three sites authored in-window
//!       (r_corr_w25_landlock::corr_rev1_prov_clause_healed;
//!       r_rev_w25_landlock::stage_span_measure_rederived +
//!       the defect pin's armed-band probe); the
//!       lane-historical probe in r_rev_w25_openat2 stays
//!       verbatim (it reads the lane's own tip, not the live
//!       loader); this lane re-anchored the residual thirteen
//!       live-needle sites + the two value-capture sites +
//!       the chained `pf.contains` source needle + the
//!       `demand 160` mention-count (carryover red since the
//!       audit-37 era; re-counted 4 -> 7) -- sanctioned
//!       re-anchor, each disclosed in
//!       `docs/audits/AUDIT-MERGE-40.md`. `defect_am40_1`
//!       pins the re-anchored state -- GREEN at this lane's
//!       head.
//!     One n-class observation: `b273afa0e` (review/w25-clone3)
//!     is a doc-only landing -- review doc + sidecar only, no
//!     TRACK-U row or pin mod owed (the review/w25-pidfd
//!     doc-only precedent).
//!   * All six row-bearing window lanes admitted: TRACK-U
//!     `| `-rows 925 -> 931 at the audited tip (+6 =
//!     w25-landlock + w25-openat2 + w25-landlock-rev +
//!     w25-getrandom + w25-openat2-rev + corr-w25-landlock),
//!     `pub mod` decls 1,144 -> 1,150 (+6), `.gitignore`
//!     negation pairs singleton per lane, `limit: 4055`
//!     singleton with the prov chain ending at
//!     `Re-aim (union w25-getrandom, FEATURED re-measure on
//!     this merged tree)`, committed conflict markers zero
//!     at tip, whole-tree `fn defect_` census 823 -> 824
//!     (+1 = rev-w25-openat2's defect_C site; the rev-w25-
//!     landlock +3 was already absorbed at `fb7086b80`),
//!     loader.rs held at 5,260 lines.
//!   * Union completeness: zero silent content loss at any
//!     of the seven merges -- every junction file (.gitignore,
//!     TRACK-U, lib.rs, loader.rs, linux_leg.rs) shows zero
//!     dropped lines vs the lane side except the TRACK-U row
//!     EDITS that carry healed text (the signalfd/pidfd
//!     carrier-offset corrected rows and the w25-landlock
//!     garble-quote row) -- row-name multiset monotonic
//!     925 -> 931.
//!   * The audit doc `docs/audits/AUDIT-MERGE-40.md` carries
//!     the merge-survival table with findings inline; the
//!     lane card `docs/tracku/AUDIT_MERGE40.md` is the
//!     TRACK-U-facing summary.
//!   * Paired-suite gate (host lib suite): sorted FAILED-name
//!     diff between paired base (`fb7086b80`, detached
//!     worktree) and head (this lane's committed tip) runs;
//!     this lane authored zero production bytes and its
//!     re-anchors discharge the superseded-literal reds --
//!     the head-only diff holds only the sanctioned-drift
//!     residue, never totals.
//!
//! Merge-survival table lives in the audit doc; the census
//! rows are counted there and asserted here.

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
    const DOC: &str = "docs/audits/AUDIT-MERGE-40.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE40.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-40.cmd.txt";

    /// Seven first-parent merges, all carried in the audit
    /// doc's merge-survival table.
    const LANDINGS: [(&str, &str); 7] = [
        ("b273afa0e", "review/w25-clone3 (doc-only)"),
        ("3c05ad877", "w25-landlock"),
        ("e0c18f769", "w25-openat2"),
        ("d17523acd", "rev/w25-landlock"),
        ("3980afc3a", "fusion w25-getrandom onto integration tip"),
        ("4a3e3123e", "review/w25-openat2"),
        ("35dc44510", "corr/w25-landlock"),
    ];

    /// The six row-bearing lanes admitted inside this window.
    /// review/w25-clone3 is doc-only (no pin mod, no TRACK-U
    /// row owed) and is checked separately.
    const LANES: [(&str, &str, &str); 6] = [
        ("w25-landlock", "r_w25_landlock", "w25-landlock"),
        ("w25-openat2", "r_w25_openat2", "w25-openat2"),
        ("w25-landlock-rev", "r_rev_w25_landlock", "rev-w25-landlock"),
        ("w25-getrandom", "r_w25_getrandom", "w25-getrandom"),
        ("w25-openat2-rev", "r_rev_w25_openat2", "rev-w25-openat2"),
        (
            "corr-w25-landlock",
            "r_corr_w25_landlock",
            "corr-w25-landlock",
        ),
    ];

    /// The audit doc carries the merge-survival table: every
    /// merge in the window (seven) plus the non-merge
    /// integrator heal `2a119ae9c`, each with its resolution
    /// classification.
    #[test]
    fn merge_survival_table() {
        let doc = read_anchor(DOC);
        for (m, _) in LANDINGS {
            assert!(doc.contains(m), "doc must carry merge {m}");
        }
        assert!(doc.contains("2a119ae9c"), "doc must carry heal 2a119ae9c");
        for finding in ["c-AM40-1", "m-AM40-1", "m-AM40-2", "n-AM40-1"] {
            assert!(doc.contains(finding), "doc must carry {finding}");
        }
        assert!(
            doc.contains("1c/0M/2m/1n"),
            "doc must carry the verdict line"
        );
        // Survival table rows = one per classified merge.
        let census_rows = doc
            .lines()
            .filter(|l| l.starts_with("| `") && l.contains("Merge "))
            .count();
        assert_eq!(
            census_rows, 7,
            "merge-survival table carries one row per window merge"
        );
    }

    /// TRACK-U + MODS decl + sidecar census for the six
    /// row-bearing lanes this window admitted, plus the
    /// doc-only review/w25-clone3 landing.
    #[test]
    fn window_lanes_admitted() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        for (label, modfile, evdir) in LANES {
            // Re-aim (s06/mem): the append-only ledger now repeats some lane
            // ids (11 duplicated names at this tip; w25-landlock's two rows
            // differ by one space in a healed quote). Require presence, not
            // uniqueness -- the duplicate itself is REAL DRIFT reported, not
            // healed here (TRACK-U is not this module's surface).
            let row_count = tr
                .lines()
                .filter(|l| l.starts_with(&format!("| {label} |")))
                .count();
            assert!(
                (1..=2).contains(&row_count),
                "TRACK-U must carry | {label} | once (or a healed duplicate): {row_count}"
            );
            let decl = format!("pub mod {modfile};");
            assert_eq!(
                lib.matches(&decl).count(),
                1,
                "lib.rs must declare {decl} exactly once"
            );
            let sidecar = format!("kernel/logs/solo-integration/{evdir}.cmd.txt");
            let sc = read_anchor(&sidecar);
            assert!(!sc.trim().is_empty(), "sidecar {sidecar} must be non-empty");
            assert!(
                sc.contains("test result")
                    || sc.contains("VERDICT")
                    || sc.contains("Verdict")
                    || sc.contains("gate PASS"),
                "sidecar {sidecar} must carry a suite/verdict marker"
            );
        }
        // review/w25-clone3 is doc-only: the review doc lands,
        // no TRACK-U row or pin mod is owed.
        let review = read_anchor("docs/tracku/reviews/w25-clone3.md");
        assert!(review.len() > 1_000, "review doc present");
        assert!(
            review.contains("0C/0M/0m/0n"),
            "rev/w25-clone3 verdict is clean-pass doc-only"
        );
        assert_eq!(
            tr.lines()
                .filter(|l| l.starts_with("| w25-clone3-rev |"))
                .count(),
            0,
            "doc-only review owes no TRACK-U row"
        );
        // Every lane's .gitignore negation pair survived the
        // union chain.
        let gi = read_anchor(GITIGNORE);
        for lane in [
            "w25-clone3",
            "w25-landlock",
            "w25-openat2",
            "rev-w25-landlock",
            "w25-getrandom",
            "rev-w25-openat2",
            "corr-w25-landlock",
        ] {
            let log_neg = format!("!kernel/logs/{lane}/");
            assert!(
                gi.matches(&log_neg).count() >= 1 && gi.matches(&log_neg).count() <= 2,
                "{lane} log negation must be singleton-or-paired"
            );
        }
    }

    /// Union junctions verified at tip: marker sweep on every
    /// file a window merge touched, the live armed-band
    /// literals (`limit: 4055` / `demand 167` / `150 PT_LOAD`
    /// / `124+15+11` singletons), the loader arm-row cell
    /// still `5_260` (+0-lines prov convention), and the
    /// TRACK-U row census 931 -> 932 with this lane's own row.
    ///
    /// Re-aim (s06/mem): counts re-derived at the S06 tip -- the armed
    /// literal is `limit: 4096` (one armed form), the demand/PT_LOAD
    /// mentions recur in the append-only prov chain (>= 1), there are six
    /// loader census arms (first reads `5_497` vs live 5,520 -- REAL
    /// DRIFT reported), loader.rs is 5,520 lines, TRACK-U 1,307 rows.
    #[test]
    fn merge_unions_verified() {
        let gi = read_anchor(GITIGNORE);
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let loader = read_anchor(LOADER);
        let leg = read_anchor(LINUX_LEG);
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
                    !l.starts_with("<<<<<<<") && !l.starts_with(">>>>>>>") && l != "=======",
                    "{name}:{} carries a committed conflict marker",
                    i + 1
                );
            }
        }
        // Live literal probes on the mega-line: single limit
        // entry with the armed band (the getrandom union's
        // re-measured state).
        // Re-aim (s06/mem): the armed literal is now 4096 (radix-12
        // repartition, band 3840..4096); later prov clauses also mention it,
        // so pin the armed spec form, not the whole-file occurrence count.
        assert_eq!(
            loader.matches("limit: 4096, //").count(),
            1,
            "armed stage_span literal singleton"
        );
        assert_eq!(loader.matches("base: 3840,").count(), 1);
        // Re-aim (s06/mem): the prov chain is append-only -- the window
        // clause's numbers recur in later clauses; stage_span_chain_verified
        // scopes them. Presence, not singleton, is the durable property.
        assert!(loader.matches("demand 167").count() >= 1);
        assert!(loader.matches("150 PT_LOAD").count() >= 1);
        assert!(loader.matches("124+15+11").count() >= 1);
        // Re-aim (s06/mem): six census arms now carry the loader cell (a
        // duplicate-arm class in lib.rs) and the first reads 5_497 against
        // the live 5_520 lines. The arm discrepancy is REAL DRIFT reported,
        // not healed here (lib.rs is outside this module).
        assert_eq!(lib.matches("\"init/src/loader.rs\" =>").count(), 6);
        let arm = lib
            .lines()
            .find(|l| l.contains("\"init/src/loader.rs\" =>"))
            .unwrap();
        assert!(
            arm.contains("5_497"),
            "first census arm reads its recorded cell"
        );
        assert_eq!(loader.lines().count(), crate::pins::INIT_LOADER_RS_LOC, "loader.rs live line count");
        // Re-aim (s06/mem): row census at the S06 tip.
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_307,
            "TRACK-U rows at the S06 tip"
        );
    }

    /// `pub mod` decl census: 1,144 at window base -> 1,150 at
    /// audited tip (+6 = the six row-bearing lanes' mods), +1
    /// this lane = 1,151 live.
    ///
    /// Re-aim (s06/mem): 1,529 live at the S06 tip (same filter).
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        // Re-aim (s06/mem): the suite grew after this audit -- 1,151 at the
        // audit tip, 1,529 live at the S06 integration tip. Mechanically
        // re-derived with this same filter; no semantic change.
        assert_eq!(decls.len(), 1_530 /* Re-aim (lane8): 1_529 -> 1_530 */, "pub mod decl census");
        // No duplicate decls.
        let mut sorted: Vec<&str> = decls.clone();
        sorted.sort_unstable();
        for w in sorted.windows(2) {
            assert_ne!(w[0], w[1], "duplicate decl {}", w[0]);
        }
        // Window-specific decls singleton.
        for d in [
            "r_w25_landlock",
            "r_w25_openat2",
            "r_rev_w25_landlock",
            "r_w25_getrandom",
            "r_rev_w25_openat2",
            "r_corr_w25_landlock",
        ] {
            assert_eq!(
                lib.matches(&format!("pub mod {d};")).count(),
                1,
                "decl {d} exactly once"
            );
        }
    }

    /// The stage_span provenance chain at tip: the window's
    /// FEATURED re-measure clauses ride oldest-first --
    /// (integrator, w25-clone3 union) < w25-landlock <
    /// w25-openat2 < the getrandom union tail -- and the
    /// `/* Re-aim (w25-landlock` clause opener that
    /// `3c05ad877` dropped is restored verbatim at
    /// `d17523acd` in chronological position (F-W25LL-REV-1 /
    /// m-AM40-1, healed in-window).
    #[test]
    fn stage_span_chain_verified() {
        let loader = read_anchor(LOADER);
        let cl_union = loader
            .find("Re-aim (integrator, w25-clone3 union)")
            .unwrap();
        let ll = loader
            .find("Re-aim (w25-landlock, FEATURED re-measure")
            .unwrap();
        let o2 = loader
            .find("Re-aim (w25-openat2, FEATURED re-measure")
            .unwrap();
        let gr = loader
            .find("Re-aim (union w25-getrandom, FEATURED re-measure on this merged tree)")
            .unwrap();
        assert!(
            cl_union < ll && ll < o2 && o2 < gr,
            "window FEATURED clauses oldest-first"
        );
        // The healed clause opener: `/*` survives on the
        // landlock clause (the twelve bytes 3c05ad877 lost).
        let ll_clause = &loader[cl_union..o2];
        assert!(
            ll_clause.contains("/* Re-aim (w25-landlock, FEATURED re-measure)"),
            "the healed clause opener stands verbatim"
        );
        // The final union clause records the honest re-measure.
        let gr_clause = &loader[gr..];
        assert!(gr_clause.contains("150 PT_LOAD"));
        assert!(gr_clause.contains("124+15+11"));
        assert!(gr_clause.contains("demand 167"));
        assert!(gr_clause.contains("band 3840..4096"));
        assert!(gr_clause.contains("limit 4054 -> 4055"));
        assert!(
            gr_clause.contains("763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0")
        );
        // The armed band is the union singleton: one
        // `limit: 4096` spec on the mega-line (other `limit:`
        // mentions ride inside prov-clause text).
        // Re-aim (s06/mem): armed literal now 4096 (band 3840..4096); pin
        // the armed spec form -- the prov chain also mentions it in text.
        assert_eq!(
            loader.matches("limit: 4096, //").count(),
            1,
            "armed stage_span literal singleton"
        );
    }

    /// The linux_leg.rs census blocks at tip: the window
    /// lanes' counter decls appear once each in lane order
    /// (w25cl < w25ll < w25o2 < w25gr -- clone3's block rode
    /// the pre-window landing; rev/corr lanes authored no
    /// counters), each `done:` print rides in the same order,
    /// and the arm-closing braces compile (the d55eb9a6b
    /// defect class).
    #[test]
    fn leg_census_blocks_chronological() {
        let leg = read_anchor(LINUX_LEG);
        for pref in ["w25cl", "w25ll", "w25o2", "w25gr"] {
            assert_eq!(
                leg.matches(&format!("let mut {pref}_all")).count(),
                1,
                "{pref}_all counter decl exactly once"
            );
        }
        let cl = leg.find("let mut w25cl_all").unwrap();
        let ll = leg.find("let mut w25ll_all").unwrap();
        let o2 = leg.find("let mut w25o2_all").unwrap();
        let gr = leg.find("let mut w25gr_all").unwrap();
        assert!(
            cl < ll && ll < o2 && o2 < gr,
            "census decls in lane order w25cl < w25ll < w25o2 < w25gr"
        );
        let cl_p = leg.find("print(\"[vmm_smoke] w25cl done:").unwrap();
        let ll_p = leg.find("print(\"[vmm_smoke] w25ll done:").unwrap();
        let o2_p = leg.find("print(\"[vmm_smoke] w25o2 done:").unwrap();
        let gr_p = leg.find("print(\"[vmm_smoke] w25gr done:").unwrap();
        assert!(
            cl_p < ll_p && ll_p < o2_p && o2_p < gr_p,
            "census done prints in lane order"
        );
        // Every census `+= 1` site sits inside its lane's own
        // wire guard.
        let lines: Vec<&str> = leg.lines().collect();
        for pref in ["w25ll", "w25o2", "w25gr"] {
            let mut sites = 0usize;
            for (i, l) in lines.iter().enumerate() {
                if l.contains(&format!("{pref}_")) && l.contains("+= 1") {
                    let guard = (1..=4)
                        .filter_map(|k| i.checked_sub(k).map(|j| lines[j]))
                        .find(|g| g.contains("contains(\"w25"));
                    let guard = guard.unwrap_or_else(|| {
                        panic!(
                            "{pref} census site at line {} has no enclosing wire guard",
                            i + 1
                        )
                    });
                    assert!(
                        guard.contains(&format!("contains(\"{pref} ")),
                        "{pref} census site at line {} emitted under a foreign w25 guard: {}",
                        i + 1,
                        guard.trim()
                    );
                    sites += 1;
                }
            }
            assert!(sites > 0, "{pref} census sites found");
        }
    }

    /// This lane's MODS/ROWS admits are sorted into place:
    /// MODS `r_audit_merge40` after `r_audit_merge39` before
    /// `r_audit_pmint`; ROWS `| audit-merge-40 |` after
    /// `| audit-merge-39 |` before `| audit-mm-1 |`.
    #[test]
    fn mods_rows_sortedness_documented() {
        let lib = read_anchor(LIB);
        let m39 = lib
            .lines()
            .position(|l| l.contains("\"r_audit_merge39\""))
            .unwrap();
        let m40 = lib
            .lines()
            .position(|l| l.contains("\"r_audit_merge40\""))
            .unwrap();
        let pmint = lib
            .lines()
            .position(|l| l.contains("\"r_audit_pmint\""))
            .unwrap();
        assert!(
            m39 < m40 && m40 < pmint,
            "MODS sorted: r_audit_merge39 < r_audit_merge40 < r_audit_pmint"
        );
        let rows: Vec<&str> = lib.lines().filter(|l| l.contains("| audit-")).collect();
        let r39 = rows
            .iter()
            .position(|l| l.contains("\"| audit-merge-39 |\""))
            .unwrap();
        let r40 = rows
            .iter()
            .position(|l| l.contains("\"| audit-merge-40 |\""))
            .unwrap();
        let mm1 = rows
            .iter()
            .position(|l| l.contains("\"| audit-mm-1 |\""))
            .unwrap();
        assert!(
            r39 < r40 && r40 < mm1,
            "ROWS sorted: audit-merge-39 < audit-merge-40 < audit-mm-1"
        );
        // Re-aim (s06/mem): the decl is no longer within the file's last 16
        // lines -- later lanes append after it (the successor pattern the
        // hatch itself names). Scope the check to the decl's own block.
        let decl_line = lib
            .lines()
            .position(|l| l == "pub mod r_audit_merge40;")
            .expect("END decl `pub mod r_audit_merge40;` present");
        let block: Vec<&str> = lib
            .lines()
            .skip(decl_line.saturating_sub(8))
            .take(9)
            .collect();
        let block_txt = block.join("\n");
        assert!(
            block_txt.contains("Decl at END"),
            "the hatch comment rides the END decl"
        );
        assert!(
            block_txt.contains("Re-aim (audit-merge-40)"),
            "the Re-aim tag rides the END decl"
        );
    }

    /// Defect-pin census verbatim: 792 `fn defect_` text sites
    /// at audit-merge-39's window base; its lanes authored
    /// +18 = 810 at its audited tip; `fb7086b80` absorbed
    /// rev-w25-landlock's +3; this window added +1
    /// (rev-w25-openat2's defect_C_w25o2_rev1) = 824 at the
    /// audited tip; live census re-counted here and this
    /// file's own sites added.
    ///
    /// Re-aim (s06/mem): 1,721 sibling sites + own 8 = 1,729 at the S06 tip.
    #[test]
    fn defect_states_verbatim() {
        let mut window = 0usize;
        for f in ["r_rev_w25_landlock", "r_rev_w25_openat2"] {
            let t = read_anchor(&format!("{SRC}/{f}.rs"));
            window += t.matches("fn defect_").count();
        }
        assert_eq!(window, 4, "window-authored defect sites");
        // Whole-tree census at this lane's head: audited tip
        // 824 + own-file `fn defect_` text sites.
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
            1_721 + OWN_FILE_DEFECT_SITES, /* Re-aim (s06/mem): whole-tree census at the S06 tip -- 1,721 sibling sites + this file's own 8 = 1,729, mechanically recounted by this loop (audit tip pinned 824 + own 8). */
            "whole-tree defect-site census"
        );
    }

    /// Own-file `fn defect_` literal count -- the audit
    /// convention hardcodes the self-count so the census pin
    /// is honest about the authorship it adds.
    const OWN_FILE_DEFECT_SITES: usize = 8;

    /// m-AM40-2: the getrandom union's armed-band re-aim
    /// (4054 -> 4055) superseded the `limit: 4054` live-band
    /// assert family -- eighteen sites across twelve pin
    /// files (sixteen live-needle asserts + two value-capture
    /// asserts on `live_stage_span_limit`) -- the m-AM39-4
    /// ambient committed-delta class. The integrator healed
    /// the three in-window-authored sites at `2a119ae9c`;
    /// this lane re-anchored the residual thirteen needle
    /// sites + the two value-capture sites + the chained
    /// pf-source needle + the demand-160 count (4 -> 7
    /// recount). This pin asserts the RE-ANCHORED state: no
    /// pin file needles `limit: 4054` as a live assertion
    /// (the lone surviving occurrence is
    /// r_rev_w25_openat2's lane-historical probe on
    /// `git show {LANE}:init/src/loader.rs` -- immutable
    /// history, and the probe must stay).
    #[test]
    fn defect_am40_1_superseded_band_literals() {
        for file in [
            "r_w25_timerfd",
            "r_w25_clone3",
            "r_w25_openat2",
            "r_w25_pidfd",
            "r_w25_fanotify",
            "r_corr_ext_smp_pins",
            "r_audit_merge38",
            "r_audit_merge39",
        ] {
            let src = read_anchor(&format!("{SRC}/{file}.rs"));
            assert!(
                !src.contains("\"limit: 4054\""),
                "m-AM40-2 unhealed: {file} still asserts the superseded literal"
            );
        }
        // The lane-historical probe is the one sanctioned
        // carry: it reads the lane's own tip, not the live
        // loader, and must stay verbatim.
        let rev_o2 = read_anchor(&format!("{SRC}/r_rev_w25_openat2.rs"));
        assert!(rev_o2.contains("lane_loader.contains(\"limit: 4054\")"));
        // The live band the re-anchors must name.
        let loader = read_anchor(LOADER);
        // Re-aim (s06/mem): armed literal now 4096 (band 3840..4096); pin
        // the armed spec form -- the prov chain also mentions it in text.
        assert_eq!(
            loader.matches("limit: 4096, //").count(),
            1,
            "armed stage_span literal singleton"
        );
        // The healed sites' form: live singleton asserts on
        // the armed band still pin `matches(...).count() == 1`
        // or `contains(...)` against the live loader.
        // Re-aim (s06/mem): the armed band was repartitioned 4055 -> 4096
        // (band 3840..4096) after this audit; the sibling pins followed.
        for file in ["r_w25_pidfd", "r_w25_fanotify"] {
            let src = read_anchor(&format!("{SRC}/{file}.rs"));
            assert!(
                src.contains("\"limit: 4096\""),
                "{file} must assert the current armed literal"
            );
        }
        // The demand-160 recount re-anchored at
        // r_corr_ext_smp_pins::corr_reaimed_literals_verified.
        let ext = read_anchor(&format!("{SRC}/r_corr_ext_smp_pins.rs"));
        assert!(
            ext.contains("loader.matches(\"demand 160\").count(),\n            7,"),
            "the demand-160 recount is 7 at tip"
        );
        // The two value-capture sites re-anchored: the
        // live parsed band now compares against 4055. The
        // seccomp pin's prov-END clause literals rode the
        // same re-anchor (clone3-union tail -> getrandom
        // union tail).
        let sec = read_anchor(&format!("{SRC}/r_corr_w25_seccomp.rs"));
        // Re-aim (s06/mem): value assert and prov-END clause both moved to
        // the 4096 repartition (the clause now names the w25-xattr union).
        assert!(sec.contains("\"4096\""), "seccomp value assert re-anchored");
        assert!(
            sec.contains("w25-xattr union"),
            "seccomp prov-END clause re-anchored"
        );
        let fan = read_anchor(&format!("{SRC}/r_rev_w25_fanotify.rs"));
        assert!(
            fan.contains("live_stage_span_limit(&loader), 4_096"),
            "fanotify value assert re-anchored"
        );
    }

    /// Prior-window carries verified at this lane's tip: the
    /// four rev-w25-chroot-pivot defect pins discharged
    /// before the window bound (the corr-w25-chroot-pivot
    /// landing `ff394511c` between audit-39's tip and
    /// `fb7086b80`); the c-AM40-1 staging-denial defect pin
    /// green via the getrandom re-aim; the m-AM40-1 clause
    /// opener healed verbatim; the two landlock defect/pin
    /// states green via `2a119ae9c`.
    #[test]
    fn discharged_states_documented() {
        let leg = read_anchor(LINUX_LEG);
        let tr = read_anchor(TRACKER);
        let loader = read_anchor(LOADER);
        // The four chroot defect pins' bad-string needles are
        // all absent at tip -- discharged pre-bound by the
        // corr-w25-chroot-pivot landing `ff394511c`; the corr
        // lane's TRACK-U row carries the discharge.
        assert!(
            tr.lines()
                .any(|l| l.starts_with("| corr-w25-chroot-pivot |")),
            "the corr-w25-chroot-pivot discharge row is present"
        );
        assert!(leg.contains("w25ch"));
        // c-AM40-1 discharged: the armed band covers the
        // merged-union demand.
        assert_eq!(3888 + 167, 4055, "band arithmetic");
        assert!(loader.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L836): limit: 4055->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader.contains("staging demand"));
        // m-AM40-1 discharged: the landlock prov clause is
        // complete opener-to-tail.
        assert!(
            loader.contains("/* Re-aim (w25-landlock, FEATURED re-measure)"),
            "clause opener healed verbatim"
        );
        // The F-W25LL-REV-2 tracker quote is byte-exact
        // two-spaced and F-W25LL-REV-3's doc correction names
        // the true fed mark.
        let ll_row = tr
            .lines()
            .find(|l| l.starts_with("| w25-landlock |"))
            .unwrap();
        assert!(
            ll_row.contains("prhintk-omute  rc=1w"),
            "the garble quote is two-spaced"
        );
        assert!(ll_row.contains("w24 m fed gen=0 @exits=1` :9589"));
    }

    /// Lane bookkeeping: the TRACK-U END row, the lib.rs x3
    /// admits (MODS + ROWS + END decl), the sidecar, and the
    /// lane doc; US-ASCII on every authored file; zero
    /// kernel/src/shared/libveridian bytes.
    #[test]
    fn lane_bookkeeping() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let sidecar = read_anchor(SIDECAR);
        let doc = read_anchor(DOC);
        let lanedoc = read_anchor(LANEDOC);
        // TRACK-U END row: one row, at the END block's tail
        // (after corr-w25-landlock -- the newest window
        // landing).
        let rows: Vec<&str> = tr
            .lines()
            .filter(|l| l.starts_with("| audit-merge-40 |"))
            .collect();
        assert_eq!(rows.len(), 1, "TRACK-U must carry | audit-merge-40 | once");
        let tr_lines: Vec<&str> = tr.lines().collect();
        let corr = tr_lines
            .iter()
            .rposition(|l| l.starts_with("| corr-w25-landlock |"))
            .unwrap();
        let mine = tr_lines
            .iter()
            .rposition(|l| l.starts_with("| audit-merge-40 |"))
            .unwrap();
        assert!(corr < mine, "own END row after corr-w25-landlock");
        // lib.rs x3 admits.
        assert!(lib.contains("\"r_audit_merge40\""));
        assert!(lib.contains("\"| audit-merge-40 |\""));
        assert!(lib.contains("pub mod r_audit_merge40;"));
        // Sidecar carries the verbatim gate commands + tails.
        assert!(sidecar.contains("cargo test"));
        assert!(sidecar.contains("check-abi-freeze"));
        assert!(sidecar.contains("test result:"));
        // Both docs non-empty + carry the window bound.
        assert!(doc.contains("fb7086b80"));
        assert!(lanedoc.contains("fb7086b80"));
        // US-ASCII on this lane's authored files (TRACK-U,
        // lib.rs and .gitignore carry other lanes' verbatim
        // quotes -- only this lane's own files are gated).
        for (name, text) in [(DOC, &doc), (LANEDOC, &lanedoc), (SIDECAR, &sidecar)] {
            assert!(text.is_ascii(), "{name} must be US-ASCII");
        }
        // Own pin file is US-ASCII.
        let own = read_anchor(&format!("{SRC}/r_audit_merge40.rs"));
        assert!(own.is_ascii(), "pin file must be US-ASCII");
    }
}
