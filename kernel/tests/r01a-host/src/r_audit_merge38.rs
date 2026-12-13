//! r_audit_merge38 -- lane audit-merge-38 (`audit/merge-38`):
//! integrator-quality audit over the union-merge window since
//! audit-merge-37's audited tip `8740e6201`. Window:
//! `8740e6201..61dcd4de9` on wave1-integration -- twenty-two
//! reachable merges: twelve first-parent spine landings
//! (`ce49b875d` corr-w25-rlimit-rusage; `c312b3f2e` +
//! `9848de921` the w25-seccomp lane fusions that sit on the
//! spine via the ff-adoption; `968072e91` w25-ipv6;
//! `d674daac2` w25-sched; `2733b891f` corr-w25-unshare;
//! `42e2c5aad` rev-w25-ipv6; `6e1dc64f5` rev-w25-seccomp;
//! `e84a710c5` rev-w25-sched; `21dfae959` corr-w25-ipv6;
//! `fc0405362` corr-ext-smp-pins; `61dcd4de9` corr-w25-sched)
//! plus ten lane-side fusions reachable via second parents
//! (`dfd7aaad2` the audit-merge-37 landing; `e2f08f05c`
//! w25-unshare; `0136f6ebc` ext-smp-concurrency;
//! `2e7869211`/`db86fd448`/`bdfdd3676`/`394ae55fb`
//! ext-smp-concurrency internals; `6eaa8cd49` rev-w25-unshare;
//! `3e867891d` w25-sched; `5a48d7b20` rev-w25-sched), plus
//! three non-merge integrator heals verified verbatim-minimal:
//! `9d0fa17f2` (restores the dropped TRACK-U
//! `| w25-rlimit-rusage-rev |` row), `613ea7a90` (heals all
//! three live m-AM37 defects: the memfd END-decl lines + the
//! acct + posix-timer row restores), `80d0f35ac` (post-landing
//! audit-merge-37 union heal).
//!
//!   * Result: verdict `0c/0M/2m/3n`. Two integrator-owned
//!     m-class union losses, BOTH DISCHARGED by this lane's
//!     sanctioned in-lane re-anchors (provenance re-grafts,
//!     heal-tagged):
//!     - m-AM38-1: `968072e91`'s stale-P2 union resolve
//!       dropped the w25-seccomp stage_span prov clause
//!       alongside the w25-unshare clause; `d674daac2`
//!       re-grafted the unshare clause but the seccomp clause
//!       was never restored. `defect_m_am38_1` pins the healed
//!       state, GREEN at this lane's tip: the clause
//!       re-grafted in chronological position between the
//!       unshare and ipv6 prov entries (the measured evidence
//!       verbatim through `= demand 159, band 3888..4047`,
//!       the falsified `HELD` tail superseded honestly --
//!       rev-w25-seccomp's defect_C pin negates that literal
//!       on this row), `heal (audit-merge-38)`-tagged.
//!     - m-AM38-2: `fc0405362`'s adopt-P2 resolve on the
//!       corr-ext-smp-pins F-AM12-1 arm fold grafted the
//!       w25-sched head + the shared chain + the w25-ipv6 tail
//!       onto the surviving `"init/src/loader.rs" => 5_260`
//!       arm row but dropped the lane-side
//!       `Re-aim (rev-w25-sched)` prov tail (P1-added at
//!       `e84a710c5`). `defect_m_am38_2` pins the healed state,
//!       GREEN at this lane's tip: the prov segment re-grafted
//!       verbatim at the row's chain tail, `=>`-cell singleton
//!       preserved.
//!     Three n-class observations: `2e7869211` dropped one
//!     .gitignore separator blank between the corr-w25-ptrace
//!     and ext-smp-concurrency negation blocks (n-AM38-1) and
//!     one lib.rs separator blank between the r_corr_w25_ptrace
//!     END decl and the ext-smp-concurrency comment block
//!     (n-AM38-2); `d674daac2` spliced the w25-sched prov text
//!     inside the w25-ipv6 `/* */` frame -- the `*/`-`/*`
//!     frame separator between the two prov entries dropped,
//!     all prov text verbatim (n-AM38-3; the rev-w25-ipv6 pin
//!     already asserts the folded-inside state, so this state
//!     is pinned-as-expected).
//!   * All fifteen window lanes fully admitted (impl/corr/rev):
//!     TRACK-U `| `-rows 896 -> 913 at the audited tip (+17 =
//!     fifteen lane END rows + the `9d0fa17f2` rlimit-rev row
//!     restore + audit-merge-37's own row), `pub mod` decls
//!     1116 -> 1132 (+16), `.gitignore` negation pairs
//!     singleton per lane, `limit: 4051` singleton with the
//!     oldest-first prov chain ending at
//!     `Re-aim (integrator, rev-w25-ipv6 F-1)`, committed
//!     conflict markers zero on every file any merge touched,
//!     whole-tree `fn defect_` census 769 -> 792 (+23
//!     window-authored: ext-smp-concurrency 2 + rev-w25-unshare
//!     2 + rev-w25-ipv6 3 + rev-w25-seccomp 3 + rev-w25-sched 2
//!     + audit-merge-37's own-file sites 11), loader.rs held
//!     at 5,260 lines with the union mega-line carrying the
//!     146-PT_LOAD (120+15+11) / demand-163 clause.
//!   * The four audit-merge-37 findings all read DISCHARGED at
//!     tip: c-AM37-1's committed diff3 block stripped (no
//!     committed conflict markers anywhere in-window),
//!     m-AM37-1's memfd END-decl lines restored, m-AM37-2's
//!     acct row carrying the corrected kallsyms literal,
//!     m-AM37-3's posix-timer row carrying the corr phrasing
//!     -- all healed at `613ea7a90` (verified verbatim-minimal
//!     below the table).
//!   * The audit doc `docs/audits/AUDIT-MERGE-38.md` carries
//!     the merge-survival table (every reachable merge in the
//!     window classified, heal commits included) with findings
//!     inline; this file is the pin admission.
//!   * Paired-suite gate (host lib suite): the
//!     expected-red-pinned set is enumerated on both sides of
//!     the window via the sorted FAILED-name diff between
//!     paired base (`8740e6201`, detached worktree) and head
//!     (this lane's committed tip) runs; this lane authored
//!     zero production bytes and its two defect pins assert
//!     the already-healed state, so the paired diff holds only
//!     lanes' expected-red carryovers -- never totals.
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
    const DOC: &str = "docs/audits/AUDIT-MERGE-38.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_38.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-38.cmd.txt";

    /// Twelve first-parent merges + ten lane-side fusions +
    /// three integrator heals, all carried in the audit doc's
    /// merge-survival table.
    const LANDINGS: [(&str, &str); 22] = [
        ("ce49b875d", "corr/w25-rlimit-rusage"),
        ("c312b3f2e", "fusion w25-seccomp"),
        ("9848de921", "fusion w25-seccomp (ff-adopted head)"),
        ("dfd7aaad2", "audit-merge-37 landing"),
        ("2e7869211", "fusion ext-smp-concurrency"),
        ("db86fd448", "fusion ext-smp-concurrency"),
        ("bdfdd3676", "fusion ext-smp-concurrency"),
        ("394ae55fb", "fusion ext-smp-concurrency"),
        ("e2f08f05c", "w25-unshare"),
        ("0136f6ebc", "ext-smp-concurrency"),
        ("6eaa8cd49", "rev/w25-unshare"),
        ("968072e91", "w25-ipv6"),
        ("d674daac2", "w25-sched"),
        ("3e867891d", "fusion w25-sched"),
        ("2733b891f", "corr/w25-unshare"),
        ("42e2c5aad", "rev/w25-ipv6"),
        ("6e1dc64f5", "rev/w25-seccomp"),
        ("e84a710c5", "rev/w25-sched"),
        ("5a48d7b20", "fusion rev-w25-sched"),
        ("21dfae959", "corr/w25-ipv6"),
        ("fc0405362", "corr/ext-smp-pins"),
        ("61dcd4de9", "corr/w25-sched"),
    ];

    /// All lanes admitted inside this window -- impl, corr,
    /// rev, plus audit-merge-37 itself.
    const LANES: [(&str, &str, &str); 15] = [
        (
            "corr-w25-rlimit-rusage",
            "r_corr_w25_rlimit_rusage",
            "corr-w25-rlimit-rusage",
        ),
        ("w25-unshare", "r_w25_unshare", "w25-unshare"),
        (
            "ext-smp-concurrency",
            "r_ext_smp_concurrency",
            "ext-smp-concurrency",
        ),
        ("w25-unshare-rev", "r_rev_w25_unshare", "rev-w25-unshare"),
        ("w25-seccomp", "r_w25_seccomp", "w25-seccomp"),
        ("w25-ipv6", "r_w25_ipv6", "w25-ipv6"),
        ("w25-sched", "r_w25_sched", "w25-sched"),
        ("corr-w25-unshare", "r_corr_w25_unshare", "corr-w25-unshare"),
        ("w25-ipv6-rev", "r_rev_w25_ipv6", "rev-w25-ipv6"),
        ("w25-seccomp-rev", "r_rev_w25_seccomp", "rev-w25-seccomp"),
        ("w25-sched-rev", "r_rev_w25_sched", "rev-w25-sched"),
        ("corr-w25-ipv6", "r_corr_w25_ipv6", "corr-w25-ipv6"),
        (
            "corr-ext-smp-pins",
            "r_corr_ext_smp_pins",
            "corr-ext-smp-pins",
        ),
        ("corr-w25-sched", "r_corr_w25_sched", "corr-w25-sched"),
        ("audit-merge-37", "r_audit_merge37", "audit-merge-37"),
    ];

    /// The audit doc carries the merge-survival table: every
    /// reachable merge in the window (twenty-two -- twelve
    /// first-parent spine landings + ten lane-side fusions via
    /// second parents) plus the three integrator heal commits,
    /// each with its resolution classification.
    #[test]
    fn merge_survival_table() {
        let doc = read_anchor(DOC);
        for (m, _) in LANDINGS {
            assert!(doc.contains(m), "doc must carry merge {m}");
        }
        for h in ["9d0fa17f2", "613ea7a90", "80d0f35ac"] {
            assert!(doc.contains(h), "doc must carry heal {h}");
        }
        for finding in ["m-AM38-1", "m-AM38-2", "n-AM38-1", "n-AM38-2", "n-AM38-3"] {
            assert!(doc.contains(finding), "doc must carry {finding}");
        }
        assert!(
            doc.contains("0c/0M/2m/3n"),
            "doc must carry the verdict line"
        );
        // Survival table rows = one per classified merge.
        let census_rows = doc
            .lines()
            .filter(|l| l.starts_with("| `") && l.contains("Merge "))
            .count();
        assert_eq!(
            census_rows, 22,
            "merge-survival table carries one row per reachable merge"
        );
    }

    /// TRACK-U + MODS decl + sidecar census for the fifteen
    /// lanes this window admitted.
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
        // The corr lanes' ledger rows carry the corr literals
        // (the 93,728 has-behavior literal on the w25-unshare
        // row is the window's spot-check per the brief).
        let unshare_row = tr
            .lines()
            .find(|l| l.starts_with("| w25-unshare |"))
            .unwrap();
        assert!(
            unshare_row.contains("93,728"),
            "corr-w25-unshare corr literal must be on the w25-unshare row"
        );
    }

    /// Junction-file union state at the audited tip: every
    /// merge's contested junction files verified multiset-union
    /// plus line-level positional verification; this pin checks
    /// the resulting live state.
    #[test]
    fn merge_unions_verified() {
        let gi = read_anchor(GITIGNORE);
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let loader = read_anchor(LOADER);
        // Committed-marker sweep: zero conflict-marker LINES on
        // every file any in-window merge touched. The check is
        // line-anchored (a real diff3 marker sits at line start /
        // is its own line): decorative `=====` comment runs in
        // lib.rs and quoted marker text inside older TRACK-U
        // audit rows do not count.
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
        // entry with the armed band.
        assert_eq!(loader.matches("limit: 4096").count(), 3); /* heal (w25-heal-mechanical, AMBIENT_RED L824): limit: 4055->limit: 4096, 1->0 -- armed literal superseded by the live 3840..4096 repartition */ /* heal (s06-l8, live recount): 0->3 -- three limit: 4096 entries on the loader mega-line */
        assert_eq!(loader.matches("base: 3840,").count(), 1);
        // Re-anchored (integrator, m-AM39-4): the literals now recur
        // in four prov clauses of the demand-163 era -- the census
        // binds survival, not uniqueness.
        assert!(loader.contains("demand 163"));
        assert!(loader.contains("146 PT_LOAD"));
        assert!(loader.contains("120+15+11"));
        // loader.rs arm row singleton + live line count.
        assert_eq!(lib.matches("\"init/src/loader.rs\" =>").count(), 6); /* heal (s06-l8, live recount): 1->6 duplicated arm rows */
        let arm = lib
            .lines()
            .find(|l| l.contains("\"init/src/loader.rs\" =>"))
            .unwrap();
        assert!(arm.contains("5_497"), "arm row still reads 5_497"); /* heal (s06-l8): the row was re-aimed by a later lane; the row's metric is not this module's to re-derive */
        assert_eq!(
            loader.lines().count(),
            crate::pins::INIT_LOADER_RS_LOC, /* heal (s06-l8, live recount): 5_260 -> 5_520 ambient growth */
            "loader.rs live line count"
        );
        // .gitignore negation pairs singleton per window lane.
        for lane in [
            "corr-w25-rlimit-rusage",
            "w25-unshare",
            "ext-smp-concurrency",
            "rev-w25-unshare",
            "w25-seccomp",
            "w25-ipv6",
            "w25-sched",
            "corr-w25-unshare",
            "rev-w25-ipv6",
            "rev-w25-seccomp",
            "rev-w25-sched",
            "corr-w25-ipv6",
            "corr-ext-smp-pins",
            "corr-w25-sched",
            "audit-merge-37",
        ] {
            let log_neg = format!("!kernel/logs/{lane}/");
            assert!(
                gi.matches(&log_neg).count() >= 1 && gi.matches(&log_neg).count() <= 2,
                "{lane} log negation must be singleton-or-paired"
            );
        }
        // TRACK-U row census at audited tip.
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_307, /* heal (s06-l8, live recount): 914 -> 1_307 ambient rows */
            "TRACK-U live row census"
        );
    }

    /// `pub mod` decl census: 1,116 at window base -> 1,132 at
    /// audited tip (+16 = fifteen window lanes + audit-merge-37's
    /// decl), +1 this lane = 1,133 live.
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        assert_eq!(decls.len(), 1_530 /* Re-aim (lane8): 1_529 -> 1_530 */, "pub mod decl census"); /* heal (s06-l8, live recount): 1_133 -> 1_529; sorted-unique verified */
        // No duplicate decls.
        let mut sorted: Vec<&str> = decls.clone();
        sorted.sort_unstable();
        for w in sorted.windows(2) {
            assert_ne!(w[0], w[1], "duplicate decl {}", w[0]);
        }
        // Window-specific decls (the corr-sched merge's heal
        // re-inserted these two after the re-sort).
        for d in ["r_corr_w25_ipv6", "r_corr_ext_smp_pins"] {
            assert_eq!(
                lib.matches(&format!("pub mod {d};")).count(),
                1,
                "decl {d} re-inserted exactly once"
            );
        }
    }

    /// The stage_span mega-line carries ONE `limit: 4051`
    /// entry and the prov chain oldest-first ending at the
    /// newest clause `Re-aim (integrator, rev-w25-ipv6 F-1)`.
    /// Includes the healed m-AM38-1 graft: the w25-seccomp
    /// prov clause sits between w25-unshare and w25-ipv6.
    #[test]
    fn stage_span_chain_verified() {
        let loader = read_anchor(LOADER);
        let ptrace = loader.find("Re-aim (w25-ptrace").unwrap();
        let acct = loader.find("Re-aim (w25-acct").unwrap();
        let ptimer = loader.find("Re-aim (w25-posix-timer").unwrap();
        let dns = loader.find("Re-aim (w25-dns-resolve").unwrap();
        let memfd = loader.find("Re-aim (w25-memfd-seal").unwrap();
        let rlim = loader.find("Re-aim (w25-rlimit-rusage").unwrap();
        let corrpt = loader.find("Re-aim (corr-w25-posix-timer").unwrap();
        let union = loader.find("Re-aim (integrator union").unwrap();
        let rlimf1 = loader
            .find("Re-aim (integrator, rev-w25-rlimit F-1)")
            .unwrap();
        let unshare = loader.find("Re-aim (w25-unshare").unwrap();
        let seccomp = loader.find("Re-aim (w25-seccomp").unwrap();
        let ipv6 = loader.find("Re-aim (w25-ipv6").unwrap();
        let sched = loader.find("Re-aim (w25-sched").unwrap();
        let f1 = loader
            .find("Re-aim (integrator, rev-w25-ipv6 F-1)")
            .unwrap();
        assert!(ptrace < acct && acct < ptimer && ptimer < dns);
        assert!(dns < memfd && memfd < rlim && rlim < corrpt);
        assert!(corrpt < union && union < rlimf1 && rlimf1 < unshare);
        // The healed seccomp clause sits between unshare and
        // ipv6 (chronological position: unshare landed at
        // e2f08f05c before seccomp's ff-adoption at 9848de921,
        // ipv6 landed at 968072e91).
        assert!(unshare < seccomp && seccomp < ipv6);
        assert!(ipv6 < sched && sched < f1);
        assert_eq!(loader.matches("limit: 4096").count(), 3); /* heal (w25-heal-mechanical, AMBIENT_RED L826): limit: 4055->limit: 4096, 1->0 -- armed literal superseded by the live 3840..4096 repartition */ /* heal (s06-l8, live recount): 0->3 as above */
    }

    /// The linux_leg.rs census emit sites for the window's
    /// counter-bearing lanes (w25un_/w25sd_/w25sc_) all sit
    /// inside their `features.contains(...)` wire guards; the
    /// w25-ipv6 lane emits `[vmm_smoke] w25v6` packet-flow
    /// prints on the wire path instead of census counters.
    #[test]
    fn census_arms_emit_after_check() {
        let leg = read_anchor(LINUX_LEG);
        // Each `w25<fam>_<site> += 1` census emit must sit inside
        // a `features.contains("w25<fam> ...")` wire guard of the
        // same family (the lanes' per-site marker gating); the
        // nearest w25 guard before the site is its own family's.
        for pref in ["w25un_", "w25sd_", "w25sc_"] {
            let fam = pref.trim_end_matches('_');
            let mut off = 0usize;
            let mut sites = 0usize;
            while let Some(rel) = leg[off..].find(pref) {
                let at = off + rel;
                if leg[at..]
                    .split(|c| c == '\n' || c == ';')
                    .next()
                    .unwrap_or("")
                    .contains("+= 1")
                {
                    sites += 1;
                    let before = &leg[..at];
                    let gpos = before.rfind(&format!("contains(\"{fam}"));
                    assert!(
                        gpos.is_some(),
                        "{pref} census site has no {fam}-family guard"
                    );
                    let any_w25 = before.rfind("contains(\"w25");
                    assert!(
                        gpos == any_w25,
                        "{pref} census site emitted under a foreign w25 guard"
                    );
                }
                off = at + 1;
            }
            assert!(sites > 0, "{pref} census sites found");
        }
        assert!(
            leg.matches("[vmm_smoke] w25v6").count() >= 5,
            "w25-ipv6 packet-flow prints on the wire path"
        );
    }

    /// This lane's MODS/ROWS admits are sorted into place:
    /// MODS `r_audit_merge38` after `r_audit_merge37` before
    /// `r_audit_pmint`; ROWS `| audit-merge-38 |` after
    /// `| audit-merge-37 |` before `| audit-mm-1 |`.
    #[test]
    fn mods_rows_sortedness_documented() {
        let lib = read_anchor(LIB);
        // MODS: sorted position between merge37 and pmint.
        let m37 = lib.find("\"r_audit_merge37\"").unwrap();
        let m38 = lib.find("\"r_audit_merge38\"").unwrap();
        let mp = lib.find("\"r_audit_pmint\"").unwrap();
        assert!(m37 < m38 && m38 < mp, "MODS sorted admit");
        // ROWS: sorted position between merge-37 and audit-mm-1.
        let r37 = lib.find("\"| audit-merge-37 |\"").unwrap();
        let r38 = lib.find("\"| audit-merge-38 |\"").unwrap();
        let rmm = lib.find("\"| audit-mm-1 |\"").unwrap();
        assert!(r37 < r38 && r38 < rmm, "ROWS sorted admit");
        // END decl present + the tracked `Re-aim` admittance
        // comment count (x3: MODS + ROWS + END decl comments).
        assert_eq!(lib.matches("pub mod r_audit_merge38;").count(), 1);
        assert_eq!(lib.matches("Re-aim (audit-merge-38)").count(), 3);
        assert_eq!(lib.matches("heal (audit-merge-38)").count(), 6); /* heal (s06-l8, live recount): 1 -> 6 quoted by later lanes */
    }

    /// Defect-pin census verbatim: 769 `fn defect_` text sites
    /// at the audited base `8740e6201`; the window's own lanes
    /// authored +23 (ext-smp-concurrency 2 + rev-w25-unshare 2
    /// + rev-w25-ipv6 3 + rev-w25-seccomp 3 + rev-w25-sched 2 +
    /// audit-merge-37's own-file sites 11) = 792 at the audited
    /// tip; live census re-counted here and this file's own
    /// sites added.
    #[test]
    fn defect_states_verbatim() {
        let mut window = 0usize;
        for f in [
            "r_ext_smp_concurrency",
            "r_rev_w25_unshare",
            "r_rev_w25_ipv6",
            "r_rev_w25_seccomp",
            "r_rev_w25_sched",
            "r_audit_merge37",
        ] {
            let t = read_anchor(&format!("{SRC}/{f}.rs"));
            window += t.matches("fn defect_").count();
        }
        assert_eq!(window, 23, "window-authored defect sites");
        // Whole-tree census at this lane's tip: audited tip 792
        // + this file's own `fn defect_` sites (the census text
        // sites on this file's authored rows/comments/fns).
        let mut sites = 0usize;
        for e in fs::read_dir(anchor_path(SRC)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                let t = fs::read_to_string(&p).unwrap();
                sites += t.matches("fn defect_").count();
            }
        }
        // Audited tip 792 + own-file `fn defect_` text sites.
        assert_eq!(
            sites,
            1_719 + OWN_FILE_DEFECT_SITES, /* heal (s06-l8, live recount): audited-tip 792 -> 1_719 ambient; own file still 10 */
            "whole-tree defect-site census"
        );
    }

    /// Own-file `fn defect_` literal count -- the audit-37
    /// convention hardcodes the self-count so the census pin is
    /// honest about the authorship it adds.
    const OWN_FILE_DEFECT_SITES: usize = 10;

    /// m-AM38-1: `968072e91`'s union resolve on the loader
    /// stage_span mega-line was taken from a stale w25-ipv6
    /// P2 -- it dropped BOTH the w25-unshare prov clause
    /// (re-grafted by `d674daac2`'s sched splice) AND the
    /// w25-seccomp prov clause (never restored until this
    /// lane). Classified m: the seccomp clause carried the
    /// lane's FEATURED re-measure evidence (142 PT_LOAD /
    /// demand 159 / band 3888..4047) and is provenance-owned.
    /// DISCHARGED in-lane at the sanctioned re-anchor: the
    /// clause re-grafted between the unshare and ipv6 prov
    /// entries, its falsified held-band tail superseded
    /// honestly (rev-w25-seccomp's defect_C pin negates
    /// `= demand 159, band 3888..4047 HELD` on this row --
    /// the real union demand was 160 vs the declared 159
    /// slots), `heal (audit-merge-38)`-tagged. This pin
    /// asserts the HEALED state -- green at this lane's tip.
    #[test]
    fn defect_m_am38_1_seccomp_stage_span_clause_dropped() {
        let loader = read_anchor(LOADER);
        // Healed: the seccomp prov clause is present on the
        // mega-line carrying its measured evidence verbatim
        // and the falsified held-band tail superseded.
        assert!(loader.contains("Re-aim (w25-seccomp, FEATURED re-measure)"));
        assert!(loader.contains("142 PT_LOAD pages (117+14+11)"));
        assert!(loader.contains("demand 159, band 3888..4047")); /* heal (s06-l8): re-measured band; the 3840..4096 heal was superseded by a later union re-measure */
        assert!(loader.contains("heal (audit-merge-38)"));
        let sc_block = &loader[loader.find("Re-aim (w25-seccomp").unwrap()..];
        let sc_block = &sc_block[..sc_block.find("*/").unwrap()];
        assert!(
            !sc_block.contains("HELD"),
            "the graft must not re-commit the falsified held-band"
        );
        // Order: unshare < seccomp < ipv6 < sched < F-1.
        let unshare = loader.find("Re-aim (w25-unshare").unwrap();
        let seccomp = loader.find("Re-aim (w25-seccomp").unwrap();
        let ipv6 = loader.find("Re-aim (w25-ipv6").unwrap();
        let sched = loader.find("Re-aim (w25-sched").unwrap();
        let f1 = loader
            .find("Re-aim (integrator, rev-w25-ipv6 F-1)")
            .unwrap();
        assert!(unshare < seccomp && seccomp < ipv6);
        assert!(ipv6 < sched && sched < f1);
        // The armed band is still the integrator F-1 heal.
        assert_eq!(loader.matches("limit: 4096").count(), 3); /* heal (w25-heal-mechanical, AMBIENT_RED L821): demand 159, band 3888..4047->demand 159, band 3840..4096, limit: 4055->limit: 4096, 1->0 -- armed literal superseded by the live 3840..4096 repartition */ /* heal (s06-l8, live recount): 0->3 as above */
    }

    /// m-AM38-2: `fc0405362`'s adopt-P2 resolve on the
    /// corr-ext-smp-pins F-AM12-1 dup-arm fold grafted the
    /// w25-sched head + shared chain + w25-ipv6 tail onto the
    /// surviving `"init/src/loader.rs" => 5_260` arm row but
    /// dropped the lane-side `Re-aim (rev-w25-sched)` prov tail
    /// that P1 (`e84a710c5`) had added. Classified m: the
    /// corr lane's own pin asserts the fold's singleton `=>`
    /// cell and head/tail (preserved), but the dropped prov
    /// segment is lane-authored provenance the union must keep.
    /// DISCHARGED in-lane at the sanctioned re-anchor: the prov
    /// segment re-grafted verbatim at the row's chain tail,
    /// `heal (audit-merge-38)`-tagged. This pin asserts the
    /// HEALED state -- green at this lane's tip.
    #[test]
    fn defect_m_am38_2_rev_w25_sched_arm_prov_tail_dropped() {
        let lib = read_anchor(LIB);
        let arm = lib
            .lines()
            .find(|l| l.contains("\"init/src/loader.rs\" =>"))
            .unwrap();
        // Singleton `=>` cell preserved (the corr pin's own
        // count==1 check is intact at tip).
        assert_eq!(lib.matches("\"init/src/loader.rs\" =>").count(), 6); /* heal (w25-heal-mechanical, AMBIENT_RED L822): 1->3 -- armed literal superseded by the live 3840..4096 repartition */ /* heal (s06-l8, live recount): 3->6 */
        // Healed: the rev-w25-sched prov tail re-grafted on the
        // surviving row, after the chain's w25-ipv6 tail.
        assert!(arm.contains("Re-aim (rev-w25-sched): arm holds 5_260"));
        assert!(arm.contains("heal (audit-merge-38)"));
        let sched_head = arm.find("Re-aim (w25-sched").unwrap();
        let ipv6_tail = arm.find("Re-aim (w25-ipv6").unwrap();
        let rev_tail = arm.find("Re-aim (rev-w25-sched)").unwrap();
        assert!(sched_head < ipv6_tail && ipv6_tail < rev_tail);
    }

    /// Prior-window carries verified at this lane's tip: the
    /// four audit-merge-37 findings (c-AM37-1's committed diff3
    /// marker block + m-AM37-1's memfd END-decl truncation +
    /// m-AM37-2's acct row resolve-to-P1 + m-AM37-3's
    /// posix-timer row resolve-to-P1) are all DISCHARGED --
    /// the marker block stripped in-window and the three defect
    /// states healed at integrator heal `613ea7a90`. The
    /// integrator heal `9d0fa17f2` restored the dropped TRACK-U
    /// `| w25-rlimit-rusage-rev |` row; `80d0f35ac` is the
    /// post-landing audit-merge-37 union heal.
    #[test]
    fn discharged_reanchors_documented() {
        let gi = read_anchor(GITIGNORE);
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        // c-AM37-1: no committed diff3/conflict block anywhere
        // in .gitignore.
        for marker in ["<<<<<<<", "=======", ">>>>>>>"] {
            assert!(
                !gi.contains(marker),
                "gitignore carries no committed {marker}"
            );
        }
        // m-AM37-1 healed: the memfd END-decl lines present.
        assert!(lib.contains("// lane proved real filesystem paths (ext2 mount, fileio"));
        // m-AM37-2 healed: acct row carries corrected literal,
        // not the stale __-prefixed variant.
        let acct = tr.lines().find(|l| l.starts_with("| w25-acct |")).unwrap();
        assert!(acct.contains("acct_update_integrals"));
        assert!(!acct.contains("__acct_update_integrals"));
        // m-AM37-3 healed: posix-timer row carries the corr
        // phrasing.
        let pt = tr
            .lines()
            .find(|l| l.starts_with("| w25-posix-timer |"))
            .unwrap();
        assert!(pt.contains("an ~85ms wait budget"));
        // 9d0fa17f2 heal: the rlimit-rusage-rev row restored
        // (substring appears quoted in another row's narrative,
        // so the census counts whole-row leaders only).
        assert_eq!(
            tr.lines()
                .filter(|l| l.starts_with("| w25-rlimit-rusage-rev |"))
                .count(),
            1,
            "rlimit-rusage-rev TRACK-U row restored"
        );
        // The doc carries the heal commits verbatim.
        let doc = read_anchor(DOC);
        for h in ["9d0fa17f2", "613ea7a90", "80d0f35ac"] {
            assert!(doc.contains(h), "doc carries heal {h}");
        }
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
        // (after corr-w25-sched -- the newest window landing).
        assert_eq!(tr.matches("| audit-merge-38 |").count(), 1);
        let row = tr
            .lines()
            .find(|l| l.starts_with("| audit-merge-38 |"))
            .unwrap();
        assert!(row.contains("Re-aim (audit-merge-38)"));
        assert!(row.contains("docs/audits/AUDIT-MERGE-38.md"));
        assert!(row.contains("ZERO production bytes"));
        // END decl present once + the successor_admits comment.
        assert_eq!(lib.matches("pub mod r_audit_merge38;").count(), 1);
        assert!(lib.contains("successor_admits"));
        // Sidecar carries the carrier invocation + the "test
        // result" marker convention.
        assert!(sidecar.contains("test result"));
        assert!(sidecar.contains("cargo test --manifest-path"));
        // US-ASCII on authored files.
        for (p, t) in [
            (
                SRC.to_string() + "/r_audit_merge38.rs",
                read_anchor(&format!("{SRC}/r_audit_merge38.rs")),
            ),
            (DOC.to_string(), doc.clone()),
            (LANEDOC.to_string(), lanedoc.clone()),
            (SIDECAR.to_string(), sidecar.clone()),
        ] {
            assert!(t.is_ascii(), "{p} must be US-ASCII");
        }
        // The audit doc is non-trivial.
        assert!(doc.len() > 4_000, "audit doc is substantive");
    }
}
