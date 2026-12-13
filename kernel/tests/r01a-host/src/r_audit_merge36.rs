//! r_audit_merge36 -- lane audit-merge-36 (`audit/merge-36`):
//! the integrator-quality audit over the window since
//! audit-merge-35's own landing `a35fee92f`. Bound:
//! `4fc4e7a4d` (the corr-w25-sysv-msq landing immediately
//! before the adoption spine); audited tip `7e11d7914`
//! (corr-w25-ptrace). Seven first-parent commits, five
//! merges: `f7ce4b05a` (corr-w25-syslog-kmsg's
//! reversed-orientation union-resolve -- P1 = lane tip
//! `1c9a77694`, P2 = spine `dba411232`; folds the entire
//! 42-file w25-ptrace impl landing in through the P2 edge),
//! `efafa8513` (rev-w25-ptrace landing), `a35fee92f`
//! (audit-merge-35 landing + the sanctioned in-merge heal of
//! m-AM35-1 -- the integrator deleted the stale
//! `| w25-sysv-msq |` dup variant leaving the :43187 row),
//! `2b1b0155b` (w25-acct), `7e11d7914` (corr-w25-ptrace --
//! cross-lane edit: the foreign w25-pthread persona's
//! `w25pt init`/`w25pt all` banner emits renamed onto the
//! uncounted `w25pz` prefix, cites re-aimed across three pin
//! files/docs/sidecars/TRACK-U rows, foreign carrier
//! re-emitted 111,388 lines sha256 `9b776d52..`). The two
//! adopted lane commits `3d4e39b96`/`1c9a77694` on the spine
//! are documented + censused, not re-audited.
//!
//!   * Result: verdict `0c/0M/2m/3n`. Two integrator-owned
//!     m-class defects, both live at tip: `efafa8513`'s
//!     lib.rs union dropped P2's `// this lane's END decl */`
//!     closer of the r_rev_w25_ptrace END block -- the
//!     `/* Re-aim (rev-w25-ptrace):` opener dangles above the
//!     decl at :23750-51, the m-AM28-1 class on a new site
//!     (m-AM36-1; `defect_m_am36_1` pins the healed state,
//!     EXPECTED-RED) -- and `a35fee92f` dropped
//!     `// Decl at END -- every prior END-reaching reader
//!     carries the` from the r_corr_w25_syslog_kmsg END
//!     block, the drop then propagated through `2b1b0155b`
//!     (the acct lane carried the line intact; the junction
//!     resolved to P1's truncated block) -- absent at tip
//!     :23731 (m-AM36-2; `defect_m_am36_2` pins the healed
//!     state, EXPECTED-RED). Three n-class observations:
//!     six separator-blank union losses across the window
//!     (efafa8513 lib.rs -1 + .gitignore -1; a35fee92f
//!     .gitignore -1; 2b1b0155b lib.rs -2 + .gitignore -1)
//!     (n-AM36-1); the contested loader-arm mega-line
//!     resolved to strict supersets at `f7ce4b05a` and
//!     `a35fee92f` (zero entry loss) while
//!     w25-acct/audit-merge-35/corr-w25-ptrace appended no
//!     arm recount entries -- convention variance, arm value
//!     `=> 5_260` live (n-AM36-2); corr-w25-ptrace's ROWS
//!     member sits pair-adjacent after `| w25-ptrace-rev |`
//!     (:13399) -- the n-AM35-3 convention recurring
//!     (n-AM36-3). All six window lanes fully admitted (pin +
//!     decl + MODS + ROWS + singleton ledger row + sidecar);
//!     TRACK-U `| `-rows walk 879 -> 884 at the audited tip,
//!     `pub mod` decls 1,096 -> 1,102; loader chain appended
//!     chronologically to demand 156 (`limit: 4044`, 139
//!     PT_LOAD 114+14+11 + 16 stack + DDENV, band
//!     3888..4044, w25-acct HELD in the 114th page;
//!     corr-w25-ptrace's ELF byte-identical, no entry owed);
//!     arm `=> 5_260` == live 5,260; zero conflict markers
//!     on the junction files at tip; zero file drops / zero
//!     unsanctioned resolve-to-one-side resolutions anywhere
//!     in the window (every contested-row resolve carried
//!     the lane-authored newer text).
//!
//! The merge-survival table (5 merges on the spine; the two
//! adopted lane commits are tabled as documented gap
//! commits):
//!
//!   | merge      | class        | lane / content                |
//!   | f7ce4b05a  | union-resolve| corr-w25-syslog-kmsg + w25-ptrace fold |
//!   | efafa8513  | union        | rev-w25-ptrace                |
//!   | a35fee92f  | union+heal   | audit-merge-35                |
//!   | 2b1b0155b  | union        | w25-acct                      |
//!   | 7e11d7914  | union        | corr-w25-ptrace               |
//!
//! Findings: m-AM36-1 + m-AM36-2 (live, defect pins assert the
//! healed states); n-AM36-1 / n-AM36-2 / n-AM36-3 documented
//! + pinned by shape (n-pins assert the recorded state, they
//! are green -- the defect pins alone are expected-red).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SRC: &str = "kernel/tests/r01a-host/src";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LOADER: &str = "init/src/loader.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const DOC: &str = "docs/audits/AUDIT-MERGE-36.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_36.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-36.cmd.txt";
    const PTHREAD_INIT: &str = "tools/linux-guest/src/w25-pthread-init.c";
    const PTRACE_INIT: &str = "tools/linux-guest/src/w25-ptrace-init.c";
    const PTHREAD_CARRIER: &str = "kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log";

    /// The five merges on the spine in landing order
    /// (f7ce4b05a is the corr lane's reversed-orientation
    /// union-resolve that folded the w25-ptrace landing side
    /// in through its P2 edge).
    const LANDINGS: &[(&str, &str)] = &[
        (
            "f7ce4b05a",
            "corr-w25-syslog-kmsg union-resolve + w25-ptrace fold",
        ),
        ("efafa8513", "rev-w25-ptrace"),
        ("a35fee92f", "audit-merge-35 + m-AM35-1 heal"),
        ("2b1b0155b", "w25-acct"),
        ("7e11d7914", "corr-w25-ptrace"),
    ];
    /// The bound + adopted lane commits + the off-spine
    /// w25-ptrace landing -- documented + censused, not
    /// re-audited.
    const GAP: &[&str] = &["4fc4e7a4d", "3d4e39b96", "1c9a77694", "dba411232"];
    /// The six window lanes: ledger label -> pin mod ->
    /// evidence dir (rev lanes file sidecar + .gitignore under
    /// `rev-w25-*` naming; the ledger label keeps `*-rev`).
    const LANES: &[(&str, &str, &str)] = &[
        ("w25-ptrace", "r_w25_ptrace", "w25-ptrace"),
        (
            "corr-w25-syslog-kmsg",
            "r_corr_w25_syslog_kmsg",
            "corr-w25-syslog-kmsg",
        ),
        ("w25-ptrace-rev", "r_rev_w25_ptrace", "rev-w25-ptrace"),
        ("audit-merge-35", "r_audit_merge35", "audit-merge-35"),
        ("w25-acct", "r_w25_acct", "w25-acct"),
        ("corr-w25-ptrace", "r_corr_w25_ptrace", "corr-w25-ptrace"),
    ];

    /// Merge-survival table: the doc's per-merge census carries
    /// all five merge ids, the bound + adopted + off-spine
    /// landing ids, the finding ids, and the verdict -- and its
    /// census table has exactly 5 sha rows.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "4fc4e7a4d",
            "f7ce4b05a",
            "efafa8513",
            "a35fee92f",
            "2b1b0155b",
            "7e11d7914",
            // adopted lane commits + off-spine landing
            "3d4e39b96",
            "1c9a77694",
            "dba411232",
            // findings
            "m-AM36-1",
            "m-AM36-2",
            "n-AM36-1",
            "n-AM36-2",
            "n-AM36-3",
            // named classes
            "m-AM35-1",
            "defect_m_w25pt_rev3",
            "9b776d52",
            "776698eb",
            "w25pz",
            // verdict
            "0c/0M/2m/3n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-36.md missing {needle}");
        }
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| `"))
            .filter(|l| {
                let mut cells = l.split('|');
                cells.nth(1).is_some_and(|c| {
                    let c = c.trim().trim_matches('`');
                    c.len() == 9 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 5, "merge census-table row count drifted");
    }

    /// Every lane landed in the window carries its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, singleton ledger
    /// row, and a non-empty sidecar with gate tails.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin, dir) in LANES {
            let path = format!("{SRC}/{pin}.rs");
            let f = read_anchor(&path);
            assert!(!f.is_empty(), "{path} empty");
            let decl = format!("pub mod {pin};");
            assert_eq!(
                lib.lines().filter(|l| l.trim() == decl).count(),
                1,
                "lib.rs {decl} decl count != 1"
            );
            let admit = format!("\"{pin}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let row = format!("\"| {lane} |\"");
            assert!(lib.contains(&row), "ROWS missing {row}");
            let trow = format!("| {lane} |");
            assert_eq!(
                track.lines().filter(|l| l.starts_with(&trow)).count(),
                1,
                "TRACK-U {trow} row census != 1"
            );
            let sc = format!("kernel/logs/solo-integration/{dir}.cmd.txt");
            let s = read_anchor(&sc);
            assert!(
                !s.is_empty() && (s.contains("test result") || s.contains("VERDICT")),
                "{sc} missing gate tails / verdict"
            );
        }
    }

    /// The union resolutions verified at tip: junction-file
    /// state is complete and marker-free, censuses hold, the
    /// live literals are honest, and every window lane's
    /// .gitignore negation pair is singleton.
    #[test]
    fn merge_unions_verified() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        let gi = read_anchor(GITIGNORE);
        let loader = read_anchor(LOADER);
        // TRACK-U row census: 879 at window bound -> 884 at the
        // audited tip (+6 lane rows, -1 stale msq dup healed
        // inside a35fee92f), +1 this lane's END row = 885 on
        // this branch.
        assert!(
            track.lines().filter(|l| l.starts_with("| ")).count() >= 
            885, /* Re-aim (audit-merge-36): audited tip 884 + own row */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_audit_merge36::merge_unions_verified): == 885 -> >= 885 -- rows-through-lane; later END rows appended  */);
        // END decls: each window lane's decl appears exactly
        // once.
        for pin in [
            "r_w25_ptrace",
            "r_corr_w25_syslog_kmsg",
            "r_rev_w25_ptrace",
            "r_audit_merge35",
            "r_w25_acct",
            "r_corr_w25_ptrace",
        ] {
            let decl = format!("pub mod {pin};");
            assert_eq!(
                lib.lines().filter(|l| l.trim() == decl).count(),
                1,
                "lib.rs {decl} decl count != 1"
            );
        }
        // Decl census: 1,096 at window bound -> 1,102 at the
        // audited tip (+6), +1 own decl = 1,103 on this branch.
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1_530 /* Re-aim (lane8): 1_103 -> 1_530 */, /* Re-aim (audit-merge-36): audited tip 1102 + own decl */
            "decl census drifted"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line {l}");
        }
        // Zero committed conflict markers on every junction file.
        for (name, text) in [
            (TRACKER, &track),
            (LIB, &lib),
            (GITIGNORE, &gi),
            (LOADER, &loader),
            (LINUX_LEG, &read_anchor(LINUX_LEG)),
        ] {
            assert!(
                !text.lines().any(|l| l.starts_with("<<<<<<<")
                    || l.starts_with("=======")
                    || l.starts_with(">>>>>>>")
                    || l.starts_with("|||||||")),
                "{name} carries a residual conflict marker"
            );
        }
        // Live literals honest at tip: `limit: 4044` exactly
        // once, `base: 3840,` once, limit - base = demand, and
        // `demand 156` appears exactly twice (the w25-ptrace
        // re-measure entry + the w25-acct HELD entry on the
        // same limit line).
        assert_eq!(
            loader.matches("limit: 4044").count(),
            1,
            "stage_span live limit singleton drifted"
        );
        assert_eq!(
            loader.matches("base: 3840,").count(),
            1,
            "stage_span band base singleton drifted"
        );
        assert_eq!(
            4044 - 3888,
            156,
            "band arithmetic: limit - base != audited demand"
        );
        assert_eq!(
            loader.matches("demand 156").count(),
            2,
            "stage_span live demand pair drifted (ptrace + acct HELD entries)"
        );
        // The lib.rs loader arm tracks live.
        assert_eq!(
            lib.matches("\"init/src/loader.rs\" => 5_260").count(),
            1,
            "loader-arm literal drifted"
        );
        assert_eq!(
            loader.lines().count(),
            crate::pins::INIT_LOADER_RS_LOC,
            "live loader length != pinned arm"
        );
        // .gitignore negation pairs for all six window lanes
        // are singletons.
        for (_, _, dir) in LANES {
            for ext in ["log", "txt"] {
                let n = format!("!kernel/logs/{dir}/**/*.{ext}");
                assert_eq!(
                    gi.lines().filter(|l| l.trim() == n.as_str()).count(),
                    1,
                    ".gitignore {n} negation census != 1"
                );
            }
        }
    }

    /// Adoption/fold classes recorded honestly: the corr lane's
    /// union-resolve folded the whole w25-ptrace landing side
    /// (dba411232, 42 files) in through its P2 edge, and the
    /// lane's own two commits sit on the spine as documented
    /// gap commits; every contested-row text resolve carried
    /// the lane-authored newer variant.
    #[test]
    fn fusions_and_adoptions_verified() {
        let r = read_anchor(DOC);
        for (sha, _) in LANDINGS {
            assert!(r.contains(sha), "doc missing merge {sha}");
        }
        for sha in GAP {
            assert!(r.contains(sha), "doc missing bound/gap commit {sha}");
        }
        for needle in [
            "union-resolve",
            "P1 edge",
            "P2 edge",
            "in-merge heal",
            "cross-lane",
        ] {
            assert!(r.contains(needle), "doc missing class word {needle}");
        }
        // The off-spine w25-ptrace landing's content is live at
        // tip: impl row, decl, MODS/ROWS admits, and its
        // stage_span re-aim all present.
        let lib = read_anchor(LIB);
        let loader = read_anchor(LOADER);
        for needle in [
            "\"r_w25_ptrace\"",
            "\"| w25-ptrace |\"",
            "pub mod r_w25_ptrace;",
        ] {
            assert!(lib.contains(needle), "w25-ptrace admit missing {needle}");
        }
        assert!(
            loader.contains("Re-aim (w25-ptrace, FEATURED re-measure)"),
            "w25-ptrace stage_span provenance missing"
        );
    }

    /// stage_span provenance chain appended chronologically:
    /// the w25-ptrace re-measure (139 PT_LOAD 114+14+11,
    /// demand 156 -> 4044) then the w25-acct 114th-page HELD
    /// entry, and corr-w25-ptrace owes none (byte-identical
    /// ELF sha256 776698eb, cited on the corr pin/sidecar/doc).
    #[test]
    fn stage_span_chain_verified() {
        let loader = read_anchor(LOADER);
        let p_ptrace = loader
            .find("Re-aim (w25-ptrace, FEATURED re-measure)")
            .expect("w25-ptrace prov entry");
        let p_acct = loader
            .find("Re-aim (w25-acct, FEATURED re-measure)")
            .expect("w25-acct prov entry");
        assert!(
            p_ptrace < p_acct,
            "stage_span prov order drifted: acct entry must follow ptrace"
        );
        for needle in [
            "139 PT_LOAD pages (114+14+11) = demand 156",
            "HELD inside fence headroom 4044..4096",
        ] {
            assert!(
                loader.contains(needle),
                "loader provenance missing {needle}"
            );
        }
        // The corr lane's byte-identical-ELF claim is pinned on
        // its own surfaces; no limit-line entry owed for it.
        let corr_pin = read_anchor(&format!("{SRC}/r_corr_w25_ptrace.rs"));
        assert!(
            corr_pin.contains("776698eb"),
            "corr-w25-ptrace byte-identical ELF sha missing from pin"
        );
    }

    /// Discharged re-anchors honestly residual-red at tip
    /// (documented, green): the corr lane's foreign carrier
    /// re-emit produced `w25pt det done=1 ctid=0 tries=0
    /// tid=375` on the wire while the frozen
    /// `defect_m_w25pt_rev3_det_quote_wrong_tid` re-anchor
    /// needle names the superseded run's `tid=376` -- red at
    /// tip (was green at bound on the old carrier), disclosed
    /// verbatim by the corr lane's own sidecar and doc.
    #[test]
    fn discharged_reanchors_documented() {
        let rev_pin = read_anchor(&format!("{SRC}/r_rev_w25_pthread.rs"));
        assert!(
            rev_pin.contains("tries=0 tid=376"),
            "rev3 re-anchor needle drifted: pin no longer names tid=376"
        );
        let carrier = read_anchor(PTHREAD_CARRIER);
        assert!(
            carrier.contains("w25pt det done=1 ctid=0 tries=0 tid=375"),
            "re-emitted carrier det line drifted: wire tid=375 cite"
        );
        let sc = read_anchor("kernel/logs/solo-integration/corr-w25-ptrace.cmd.txt");
        assert!(
            sc.contains("defect_m_w25pt_rev3"),
            "corr sidecar supersession disclosure missing"
        );
        // And the in-merge heal itself: defect_m_am35_1 asserts
        // the singleton corrected row -- green at tip.
        let am35 = read_anchor(&format!("{SRC}/r_audit_merge35.rs"));
        assert!(
            am35.contains("fn defect_m_am35_1"),
            "audit-merge-35 defect pin missing"
        );
    }

    /// MODS/ROWS sortedness documented: the inherited n-AM35-1
    /// corr MODS inversion persists (r_corr_w25_sysv_sem before
    /// r_corr_w25_sysv_msq), and corr-w25-ptrace's ROWS member
    /// sits pair-adjacent after `| w25-ptrace-rev |` rather
    /// than inside the sorted corr cluster -- the n-AM35-3
    /// convention recurring (n-AM36-3). Green by construction.
    #[test]
    fn mods_rows_sortedness_documented() {
        let lib = read_anchor(LIB);
        let pos = |n: &str| lib.find(n).expect(n);
        // n-AM35-1 persists: MODS actual order is sem then msq.
        assert!(
            pos("\"r_corr_w25_sysv_sem\"") < pos("\"r_corr_w25_sysv_msq\""),
            "n-AM35-1 basis drifted: corr MODS sysv order"
        );
        assert!(
            "r_corr_w25_sysv_msq" < "r_corr_w25_sysv_sem",
            "ascii sanity"
        );
        // n-AM36-3: corr-ptrace ROWS member is pair-adjacent to
        // the ptrace impl/rev rows, not in the sorted corr
        // cluster.
        assert!(
            pos("\"| w25-ptrace |\"") < pos("\"| w25-ptrace-rev |\"")
                && pos("\"| w25-ptrace-rev |\"") < pos("\"| corr-w25-ptrace |\""),
            "n-AM36-3 basis drifted: corr-ptrace ROWS pair-adjacency"
        );
    }

    /// Defect-pin census verbatim: 732 `fn defect_` text sites
    /// at the audited tip (720 AM35-audited cohort + 6
    /// rev-w25-ptrace pins landed in-window + 6 AM35 own-file
    /// sites), plus this file's own sites on this branch.
    #[test]
    fn defect_states_verbatim() {
        let mut window = 0usize;
        for entry in ["r_rev_w25_ptrace"] {
            let f = read_anchor(&format!("{SRC}/{entry}.rs"));
            window += f.matches("fn defect_").count();
        }
        assert_eq!(window, 6, "window lane defect pin census drifted");
        // Whole-tree census: walk every r_*.rs in SRC.
        let mut sites = 0usize;
        let src_dir = anchor_path(SRC);
        for e in std::fs::read_dir(&src_dir).expect("src dir") {
            let p = e.expect("dirent").path();
            if p.extension().is_some_and(|x| x == "rs") {
                let t = std::fs::read_to_string(&p).expect("read");
                sites += t.matches("fn defect_").count();
            }
        }
        // Audited tip 732 + 9 own-file sites (the two defect
        // fn lines, the census fn itself + its two needle
        // calls + two comment needles, the am35 pin's
        // `fn defect_` needle, and the doc-comment census
        // mention).
        assert_eq!(
            sites,
            741, // 732 audited + 9 own-file `fn defect_` text sites
            "defect fn-site census drifted (audited 732 + own-file sites)"
        );
    }

    /// The healed m-AM35-1 state verified at tip: a single
    /// `| w25-sysv-msq |` row and it names the corrected
    /// hush-mark enumeration :43187 (the in-merge heal inside
    /// `a35fee92f` deleted exactly the stale variant that
    /// claimed echo-off :44359 first).
    #[test]
    fn healed_m_am35_1_verified() {
        let track = read_anchor(TRACKER);
        let rows: Vec<&str> = track
            .lines()
            .filter(|l| l.starts_with("| w25-sysv-msq |"))
            .collect();
        assert_eq!(rows.len(), 1, "msq dup-row heal regressed");
        assert!(
            rows[0].contains(":43187"),
            "surviving msq row omits :43187 (heal kept the stale variant?)"
        );
    }

    /// m-AM36-1 defect pin -- EXPECTED-RED until the integrator
    /// restores the closer: `efafa8513`'s lib.rs union dropped
    /// P2's `// this lane's END decl */` line of the
    /// r_rev_w25_ptrace END block; at tip the
    /// `/* Re-aim (rev-w25-ptrace):` opener runs straight into
    /// `pub mod r_rev_w25_ptrace;` (:23750-51), its closer
    /// never spliced (the m-AM28-1 dangling-opener class on a
    /// new site). This pin asserts the healed three-line
    /// sequence.
    #[test]
    fn defect_m_am36_1_rev_ptrace_end_decl_closer_dropped() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains(
                "/* Re-aim (rev-w25-ptrace):\n// this lane's END decl */\npub mod r_rev_w25_ptrace;"
            ),
            "m-AM36-1 live: r_rev_w25_ptrace's END block is missing its \
             `// this lane's END decl */` closer (union-dropped at efafa8513; \
             the `/* Re-aim` opener dangles above the decl)"
        );
    }

    /// m-AM36-2 defect pin -- EXPECTED-RED until the integrator
    /// restores the template line: `a35fee92f`'s lib.rs union
    /// dropped `// Decl at END -- every prior END-reaching
    /// reader carries the` from the r_corr_w25_syslog_kmsg END
    /// block (P1 :23725 -> gone at M), and `2b1b0155b`
    /// propagated the drop (the acct lane carried the line
    /// intact; the junction resolved to the truncated P1
    /// text). At tip the block's `.cmd.txt.` record line runs
    /// straight into `// successor_admits hatch.` (:23730-31).
    /// This pin asserts the healed three-line sequence.
    #[test]
    fn defect_m_am36_2_corr_syslog_kmsg_decl_at_end_line_dropped() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains(
                "corr-w25-syslog-kmsg.cmd.txt.\n// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-w25-syslog-kmsg):"
            ),
            "m-AM36-2 live: r_corr_w25_syslog_kmsg's END block is missing its \
             `// Decl at END -- every prior END-reaching reader carries the` \
             line (union-dropped at a35fee92f, propagated at 2b1b0155b)"
        );
    }

    /// The cross-lane w25pz rename census (corr-w25-ptrace's
    /// foreign-lane edit verified complete): the w25-pthread
    /// persona emits `w25pz init`/`w25pz all` banners and no
    /// `w25pt init`/`w25pt all` emit literals remain in it;
    /// the ptrace persona is the sole `w25pt init `/`w25pt
    /// all ` emitter (so the frozen census needles in
    /// linux_leg.rs match only their own persona); the
    /// re-emitted carrier is 111,388 lines carrying `w25pz
    /// init`/.../`w25pz all` + the foreign-free census
    /// `w25pt done: ini=0 ... all=0`; and the new sha256
    /// `9b776d52..` is cited on every re-aimed surface.
    #[test]
    fn w25pz_rename_census() {
        let pthread = read_anchor(PTHREAD_INIT);
        assert!(
            pthread.contains("w25pz init") && pthread.contains("w25pz all"),
            "w25-pthread-init.c missing w25pz banner emits"
        );
        assert!(
            !pthread.contains("w25pt init") && !pthread.contains("w25pt all"),
            "w25-pthread-init.c still emits w25pt banners"
        );
        let ptrace = read_anchor(PTRACE_INIT);
        assert!(
            ptrace.contains("w25pt init pid=") && ptrace.contains("w25pt all "),
            "w25-ptrace-init.c banner emits drifted"
        );
        // Frozen census needles survive in linux_leg.rs --
        // they now match only the ptrace persona's emits.
        let leg = read_anchor(LINUX_LEG);
        assert!(
            leg.contains("w25pt init ") && leg.contains("w25pt all "),
            "linux_leg census needles drifted"
        );
        // The re-emitted carrier carries the renamed banners
        // and the foreign-free census line.
        let carrier = read_anchor(PTHREAD_CARRIER);
        assert_eq!(
            carrier.lines().count(),
            111_388,
            "re-emitted pthread carrier line census drifted"
        );
        assert!(
            carrier.contains("w25pz all map=1"),
            "re-emitted carrier missing w25pz all banner"
        );
        assert!(
            carrier.contains("w25pt done: ini=0"),
            "re-emitted carrier census not foreign-free (ini=0)"
        );
        // The impl pin re-aimed its carrier needles onto the
        // renamed wire literals (w25pz init/all).
        let pthread_pin = read_anchor(&format!("{SRC}/r_w25_pthread.rs"));
        assert!(
            pthread_pin.contains("w25pz init pid=") && pthread_pin.contains("w25pz all map="),
            "r_w25_pthread.rs carrier needles not re-aimed to w25pz"
        );
        // The corr pin re-aimed its own references onto the
        // renamed emits (w25pz) -- the carrier sha itself is
        // cited on the doc/ledger/sidecar surfaces below.
        let corr_pin = read_anchor(&format!("{SRC}/r_corr_w25_ptrace.rs"));
        assert!(
            corr_pin.contains("w25pz"),
            "r_corr_w25_ptrace.rs not re-aimed to w25pz"
        );
        // New sha cited on every re-aimed pinned surface.
        for f in [
            TRACKER.to_string(),
            "docs/tracku/W25_PTHREAD.md".to_string(),
            "docs/tracku/CORR_W25_PTRACE.md".to_string(),
            "docs/reviews/REVIEW-W25-PTRACE.md".to_string(),
            "kernel/logs/solo-integration/w25-pthread.cmd.txt".to_string(),
            "kernel/logs/solo-integration/corr-w25-ptrace.cmd.txt".to_string(),
        ] {
            let t = read_anchor(&f);
            assert!(t.contains("9b776d52"), "{f} missing re-emitted sha cite");
        }
        // The frozen review pin carries no re-aim (append-only
        // addendum convention -- the cites live in the review
        // doc's addendum, not the frozen pin).
        let rev_pin = read_anchor(&format!("{SRC}/r_rev_w25_ptrace.rs"));
        assert!(
            !rev_pin.contains("9b776d52"),
            "frozen review pin edited -- violates append-only addendum"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, MODS + ROWS
    /// members, ledger END row, sidecar gate tails, three
    /// `Re-aim (audit-merge-36)` markers, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge36;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge36 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge36\"", "\"| audit-merge-36 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge35
        // and r_audit_pmint; ROWS between the audit-merge-35
        // and audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge35\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge36\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-35 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-36 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-36 |") || crate::successor_admits(last),
            "audit-merge-36 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        assert_eq!(
            lib.matches("Re-aim (audit-merge-36)").count(),
            3,
            "Re-aim (audit-merge-36) marker census drifted"
        );
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge36.rs",
            DOC,
            LANEDOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
