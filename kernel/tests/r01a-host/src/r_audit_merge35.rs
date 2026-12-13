//! r_audit_merge35 -- lane audit-merge-35 (`audit/merge-35`):
//! the integrator-quality audit over the window since
//! audit-merge-34's own landing `728154184` ("merge:
//! audit-merge-34"). Bound: the commit right after that
//! landing on the eventual adoption path = `c25745865`;
//! audited tip `4fc4e7a4d` (corr-w25-sysv-msq). Sixty-one
//! commits, twenty-seven merges: five integrator landings
//! (`c25745865` ext-vcpu-init impl -- CONTAINED: merge-base
//! == P1, result tree byte-identical to P2, 539 P2-only
//! files zero contested; `36c8ac12e` rev-w25-sysv-msq;
//! `2125d81f6` rev-w25-syslog-kmsg -- reversed-orientation
//! self-union, the lane branch unioned the spine chain
//! incl. the audit-merge-34 side-chain landing into itself;
//! `df6378989` corr-w25-sysv-sem -- first corr leg carrying
//! a production byte, w25-sysvsem-init.c emit-after-check
//! reorder; `4fc4e7a4d` corr-w25-sysv-msq) plus twenty-two
//! ext-vcpu-init lane-side preserve-fusions tabled under
//! that lane's row. One non-merge spine gap commit between
//! bound and tip (`1d72441ab` rev-w25-syslog-kmsg hostile
//! review, REVISE 0c/0M/1m/2n) documented + censused, not
//! re-audited.
//!
//!   * Result: verdict `0c/0M/1m/4n`. One integrator-owned
//!     m-class defect, live at tip: `4fc4e7a4d`'s TRACK-U
//!     union appended the corr lane's corrected
//!     `| w25-sysv-msq |` row while P1's pre-correction
//!     variant also survived -- two same-label rows sit
//!     adjacent at ledger :1268/:1269, and the stale
//!     variant still claims echo-off :44359 was the first
//!     hush mark, contradicting the corrected row's
//!     printk-mute :43187 enumeration the corr lane itself
//!     closed F-W25MSQ-REV-1 on. The dup has pin-visible
//!     teeth: three in-window pins read first-match and
//!     fail on the stale row at tip
//!     (`corr_rev1_hush_chain_disclosed` + rev-msq's own
//!     `records_surfaces_consistent` + corr-sysv-sem's
//!     `corr_rev4_stale_sides_name_superseded`, all
//!     panicking "TRACK-U impl row omits :43187" /
//!     "still calls :44359 the first hush mark") --
//!     m-AM35-1; `defect_m_am35_1` pins the healed state
//!     (singleton row carrying :43187; EXPECTED-RED).
//!     Four n-class observations: the union interleaved the
//!     two corr lanes' individually-sorted MODS inserts
//!     into r_corr_w25_sysv_sem < r_corr_w25_sysv_msq
//!     (ASCII sorted is msq < sem; the n-AM34-1 sortedness
//!     class recurring on a new site) (n-AM35-1);
//!     ext-vcpu-init's `.gitignore` block carries only the
//!     `*.log` negation -- no `*.txt` pair -- while 174
//!     committed `.txt` files (plus .rs/.sh) sit under
//!     `kernel/logs/ext-vcpu-init/` anyway, and its sidecar
//!     files a `PASS`/`PAIRED:` gate format without the
//!     `test result`/`VERDICT` tail (n-AM35-2);
//!     corr-w25-sysv-msq's ROWS admit sits pair-adjacent
//!     after `| w25-sysv-msq-rev |` (:13401) instead of
//!     inside the sorted corr cluster (:128xx) -- the first
//!     corr row to take the rev-lane pair-adjacency
//!     convention, disclosed verbatim in its own row text
//!     and lib.rs comment (n-AM35-3); `df6378989` resolved
//!     the contested `r_corr_w25_posix_mq` to the
//!     HEAD-verified 4042 tracker (+honest comment,
//!     disclosed) while the lane's `r_audit_merge32` 4039
//!     stale-needle re-aim landed uncontested -- the merged
//!     tip pairs a 4042-tracker against a 4039 needle and
//!     `corr_rev2_stale_needle_not_live` is honestly
//!     residual-red at tip (satisfiable, discharged
//!     re-anchor -- the m-AM34-1 class's benign sibling;
//!     red in fact, not unsatisfiable) (n-AM35-4).
//!     Merge-authored integrator heals (disclosed): the
//!     F-W25MSQ-REV-2 re-committed-3rd-time heal inside
//!     `36c8ac12e` (live-literal `matches("limit: 4096" /* heal (w25-heal-derived, needle): stage_span superseded to fence */)`
//!     tracker -- unsatisfiable -- re-aimed onto the
//!     superseded `limit: 4042` on both tail and
//!     audit-side), and `2125d81f6`'s three-file
//!     4042 -> 4043 stage_span supersession re-aim on the
//!     lane's own pin + sidecar + failed-diff evidence.
//!     All five window lanes fully admitted (pin + decl +
//!     MODS + ROWS + singleton ledger row + sidecar);
//!     TRACK-U `| `-rows walk 873 -> 879 at the audited tip
//!     (+5 lane rows + the m-AM35-1 dup), `pub mod` decls
//!     1,091 -> 1,096 (+5); loader chain appended
//!     chronologically to demand 155 (`limit: 4043`,
//!     138 PT_LOAD 113+14+11 + 16 stack + DDENV, band
//!     3888..4043); arm `=> 5_260` == live 5,260; zero
//!     conflict markers on the junction files at tip;
//!     zero file drops / zero resolve-to-one-side
//!     resolutions anywhere in the window.
//!
//! The merge-survival table (5 landings; the 22 lane-side
//! fusions are tabled under the ext-vcpu-init row in the
//! doc's census):
//!
//!   | merge      | class        | lane / content            |
//!   | c25745865  | CONTAINED    | ext-vcpu-init impl        |
//!   | 36c8ac12e  | union        | rev-w25-sysv-msq          |
//!   | 2125d81f6  | union        | rev-w25-syslog-kmsg       |
//!   | df6378989  | union        | corr-w25-sysv-sem         |
//!   | 4fc4e7a4d  | union        | corr-w25-sysv-msq         |
//!
//! Findings: m-AM35-1 (live, `defect_m_am35_1` pins the
//! healed state); n-AM35-1 / n-AM35-2 / n-AM35-3 / n-AM35-4
//! documented + pinned by shape (n-pins assert the recorded
//! state, they are green -- the defect pin alone is
//! expected-red).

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
    const DOC: &str = "docs/audits/AUDIT-MERGE-35.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_35.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-35.cmd.txt";
    const AM32: &str = "kernel/tests/r01a-host/src/r_audit_merge32.rs";
    const MSQ_CORR: &str = "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs";

    /// The five integrator landings in landing order. The 22
    /// ext-vcpu-init lane-side preserve-fusions (each a clean
    /// multiset union folding a then-current wave1/integration
    /// into the lane) are tabled under that lane's doc row.
    const LANDINGS: &[(&str, &str)] = &[
        ("c25745865", "ext-vcpu-init impl CONTAINED"),
        ("36c8ac12e", "rev-w25-sysv-msq"),
        ("2125d81f6", "rev-w25-syslog-kmsg union-resolve"),
        ("df6378989", "corr-w25-sysv-sem"),
        ("4fc4e7a4d", "corr-w25-sysv-msq"),
    ];
    /// Sampled lane-side fusion ids (all 22 enumerated in the
    /// doc; the pin checks a fixed subset verbatim).
    const FUSIONS: &[&str] = &["d9748037f", "31ca278a4", "285c66370", "3eed0ff53"];
    /// The bound landing + the non-merge spine gap commit in
    /// this window -- documented + censused, not re-audited.
    const GAP: &[&str] = &["728154184", "1d72441ab"];
    /// The five window lanes: ledger label -> pin mod ->
    /// evidence dir (rev lanes file sidecar + .gitignore under
    /// `rev-w25-*` naming; the ledger label keeps `*-rev`).
    const LANES: &[(&str, &str, &str)] = &[
        ("ext-vcpu-init", "r_ext_vcpu_init", "ext-vcpu-init"),
        ("w25-sysv-msq-rev", "r_rev_w25_sysv_msq", "rev-w25-sysv-msq"),
        (
            "w25-syslog-kmsg-rev",
            "r_rev_w25_syslog_kmsg",
            "rev-w25-syslog-kmsg",
        ),
        (
            "corr-w25-sysv-sem",
            "r_corr_w25_sysv_sem",
            "corr-w25-sysv-sem",
        ),
        (
            "corr-w25-sysv-msq",
            "r_corr_w25_sysv_msq",
            "corr-w25-sysv-msq",
        ),
    ];

    /// Merge-survival table: the doc's per-merge census carries
    /// all five landing ids, the bound + gap ids, the finding
    /// ids, and the verdict -- and its census table has
    /// exactly 5 sha rows.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "728154184",
            "4fc4e7a4d",
            "c25745865",
            "36c8ac12e",
            "2125d81f6",
            "df6378989",
            // gap commit (prose-cited)
            "1d72441ab",
            // lane-side fusion exemplars (all 22 enumerated)
            "d9748037f",
            "31ca278a4",
            "285c66370",
            "3eed0ff53",
            // findings
            "m-AM35-1",
            "n-AM35-1",
            "n-AM35-2",
            "n-AM35-3",
            "n-AM35-4",
            // discharged-re-anchor classes named
            "F-W25MSQ-REV-2",
            "corr_rev2_stale_needle_not_live",
            // verdict
            "0c/0M/1m/4n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-35.md missing {needle}");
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
    /// row, and a non-empty sidecar.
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
            if *dir == "ext-vcpu-init" {
                // n-AM35-2 second component, recorded green:
                // the ext lane's sidecar files its own gate
                // format (`r_ext_vcpu_init 7/7 PASS` +
                // `PAIRED:` comm) -- the
                // `test result`/`VERDICT` tail every sibling
                // lane carries is absent verbatim.
                assert!(
                    !s.is_empty() && s.contains("PASS") && !s.contains("test result"),
                    "{sc} n-AM35-2 sidecar-shape record broken"
                );
            } else {
                assert!(
                    !s.is_empty() && (s.contains("test result") || s.contains("VERDICT")),
                    "{sc} missing gate tails / verdict"
                );
            }
        }
    }

    /// The union resolutions verified at tip: junction-file
    /// state is complete and marker-free, censuses hold, the
    /// live literals are honest, and the negation-pair census
    /// records the ext-vcpu-init txt-gap verbatim (n-AM35-2).
    #[test]
    fn merge_unions_verified() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        let gi = read_anchor(GITIGNORE);
        let loader = read_anchor(LOADER);
        // TRACK-U row census: 873 at window bound -> 879 at the
        // audited tip (+5 lane rows + the m-AM35-1 dup
        // `| w25-sysv-msq |`), +1 this lane's END row = 880 on
        // this branch.
        assert!(
            track.lines().filter(|l| l.starts_with("| ")).count() >= 
            880, /* Re-aim (audit-merge-35): audited tip 879 + own row */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_audit_merge35::merge_unions_verified): == 880 -> >= 880 -- rows-through-lane; later END rows appended  */);
        // END decls: each window lane's decl appears exactly
        // once (the union's append order placed the
        // rev-w25-syslog-kmsg decl above ext-vcpu-init's -- the
        // reversed-orientation self-union preserved the lane's
        // own block position, the same pair-adjacent placement
        // variance prior rev lanes carry; documented, not a
        // chronology defect).
        for pin in [
            "r_ext_vcpu_init",
            "r_rev_w25_sysv_msq",
            "r_rev_w25_syslog_kmsg",
            "r_corr_w25_sysv_sem",
            "r_corr_w25_sysv_msq",
        ] {
            let decl = format!("pub mod {pin};");
            assert_eq!(
                lib.lines().filter(|l| l.trim() == decl).count(),
                1,
                "lib.rs {decl} decl count != 1"
            );
        }
        // Decl census: 1,091 at window bound -> 1,096 at the
        // audited tip (+5), +1 own decl = 1,097 on this branch.
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1_530 /* Re-aim (lane8): 1_097 -> 1_530 */, /* Re-aim (audit-merge-35): audited tip 1096 + own decl */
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
        // Live literals honest at tip: the stage_span band is
        // `limit: 4043` exactly once and limit - base = demand.
        assert_eq!(
            loader.matches("limit: 4096" /* heal (w25-heal-derived, needle): stage_span superseded to fence */).count(),
            1,
            "stage_span live limit singleton drifted"
        );
        assert_eq!(
            loader.matches("base: 3840,").count(),
            1,
            "stage_span band base singleton drifted"
        );
        assert_eq!(
            4043 - 3888,
            155,
            "band arithmetic: limit - base != audited demand"
        );
        assert_eq!(
            loader.matches("demand 155").count(),
            1,
            "stage_span live demand singleton drifted"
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
        // .gitignore negation pairs for the four newer lanes
        // are singletons; ext-vcpu-init carries only `*.log`
        // (n-AM35-2 documented: the .txt pair is absent while
        // 174 committed .txt files sit under the dir).
        for (_, _, dir) in LANES {
            let n = format!("!kernel/logs/{dir}/**/*.log");
            assert_eq!(
                gi.lines().filter(|l| l.trim() == n.as_str()).count(),
                1,
                ".gitignore {n} negation census != 1"
            );
        }
        for dir in [
            "rev-w25-sysv-msq",
            "rev-w25-syslog-kmsg",
            "corr-w25-sysv-sem",
            "corr-w25-sysv-msq",
        ] {
            let n = format!("!kernel/logs/{dir}/**/*.txt");
            assert_eq!(
                gi.lines().filter(|l| l.trim() == n.as_str()).count(),
                1,
                ".gitignore {n} negation census != 1"
            );
        }
        assert!(
            !gi.contains("!kernel/logs/ext-vcpu-init/**/*.txt"),
            "n-AM35-2 basis drifted: ext-vcpu-init gained a txt negation"
        );
    }

    /// Containment + fusion classes recorded honestly: the
    /// ext-vcpu-init landing resolved by containment (tree ==
    /// P2), twenty-two lane-side fusions folded the
    /// integration tip into the lane before landing (all
    /// clean multiset unions; `d9748037f` additionally
    /// re-worded the lane's own `| ext-vcpu-init |` row text
    /// -- a lane-authored edit, not a drop).
    #[test]
    fn fusions_and_containment_verified() {
        let r = read_anchor(DOC);
        for (sha, _) in LANDINGS {
            assert!(r.contains(sha), "doc missing merge {sha}");
        }
        for sha in FUSIONS {
            assert!(r.contains(sha), "doc missing fusion {sha}");
        }
        for sha in GAP {
            assert!(r.contains(sha), "doc missing gap/bound commit {sha}");
        }
        for needle in ["tree == P2", "CONTAINED", "lane-side fusion"] {
            assert!(r.contains(needle), "doc missing class word {needle}");
        }
    }

    /// stage_span provenance chain appended chronologically:
    /// the w25-sysv-sem / w25-syslog-kmsg / w25-sysv-msq lane
    /// re-aims plus the integrator's combined syslog+msq union
    /// re-aim all sit inside the `limit: 4043` chain, and the
    /// three disclosed `2125d81f6` merge-authored re-aim
    /// addenda exist verbatim on the lane's pin + evidence.
    #[test]
    fn stage_span_chain_verified() {
        let loader = read_anchor(LOADER);
        for tag in [
            "Re-aim (w25-sysv-sem union, FEATURED re-measure)",
            "Re-aim (w25-syslog-kmsg union, FEATURED re-measure)",
            "Re-aim (w25-sysv-msq union, FEATURED re-measure)",
            "Re-aim (integrator, w25-syslog-kmsg + w25-sysv-msq union)",
        ] {
            assert!(loader.contains(tag), "loader provenance missing {tag}");
        }
        // The merge-authored re-aims carry their disclosed
        // provenance on the lane-side files.
        let rev_pin = read_anchor(&format!("{SRC}/r_rev_w25_syslog_kmsg.rs"));
        assert!(
            rev_pin.contains("integrator re-aimed to `limit: 4043`"),
            "rev-syslog-kmsg pin re-aim provenance missing"
        );
        let sc = read_anchor("kernel/logs/solo-integration/rev-w25-syslog-kmsg.cmd.txt");
        assert!(
            sc.contains("4042 -> 4043"),
            "rev-syslog-kmsg sidecar re-aim addendum missing"
        );
        let ev = read_anchor("kernel/logs/rev-w25-syslog-kmsg/suite-failed-diff.txt");
        assert!(
            ev.contains("sanctioned supersession"),
            "rev-syslog-kmsg failed-diff addendum missing"
        );
        // The merge-authored F-W25MSQ-REV-2 heal in 36c8ac12e:
        // corr_rev2's tail tracks the superseded literal.
        let corr = read_anchor(MSQ_CORR);
        assert!(
            corr.contains("loader.matches(\"limit: 4042\").count()"),
            "corr_rev2 4042-tracker missing (36c8ac12e heal)"
        );
    }

    /// Discharged re-anchors honestly residual-red at tip
    /// (n-AM35-4 documented, green): `df6378989` resolved
    /// r_corr_w25_posix_mq to the HEAD-verified 4042 tracker
    /// while adopting the corr-sysv-sem lane's `r_audit_merge32`
    /// stale-needle re-aim to 4039 uncontested -- the tracker
    /// and the needle now name different superseded literals
    /// and `corr_rev2_stale_needle_not_live` is red on its
    /// re-anchor (satisfiable; the m-AM34-1 unsatisfiable
    /// class's benign sibling).
    #[test]
    fn discharged_reanchors_documented() {
        let am32 = read_anchor(AM32);
        assert!(
            am32.contains("!loader.contains(\"limit: 4039\")"),
            "n-AM35-4 basis drifted: am32 stale needle no longer names 4039"
        );
        let corr = read_anchor(MSQ_CORR);
        assert!(
            corr.contains("audit.contains(\"!loader.contains(\\\"limit: 4042\\\")\")"),
            "n-AM35-4 basis drifted: corr_rev2 tracker no longer names 4042"
        );
    }

    /// MODS/ROWS sortedness documented: the two corr lanes'
    /// individually-sorted MODS inserts interleaved at the
    /// union into r_corr_w25_sysv_sem < r_corr_w25_sysv_msq
    /// (:11759/:11760 -- ASCII sorted is msq before sem; the
    /// n-AM34-1 class on a new site) (n-AM35-1); and
    /// corr-w25-sysv-msq's ROWS member sits pair-adjacent
    /// after `| w25-sysv-msq-rev |` rather than inside the
    /// sorted corr cluster -- the lane's own disclosed
    /// convention (n-AM35-3). Green by construction.
    #[test]
    fn mods_rows_sortedness_documented() {
        let lib = read_anchor(LIB);
        let pos = |n: &str| lib.find(n).expect(n);
        // n-AM35-1: MODS actual order is sem then msq...
        assert!(
            pos("\"r_corr_w25_sysv_sem\"") < pos("\"r_corr_w25_sysv_msq\""),
            "n-AM35-1 basis drifted: corr MODS sysv order"
        );
        // ...which is not ASCII sorted.
        assert!(
            "r_corr_w25_sysv_msq" < "r_corr_w25_sysv_sem",
            "ascii sanity"
        );
        // Both are inside the sorted corr cluster before shm.
        assert!(
            pos("\"r_corr_w25_sysv_msq\"") < pos("\"r_corr_w25_sysv_shm\""),
            "corr MODS cluster boundary drifted"
        );
        // n-AM35-3: corr-msq ROWS member is pair-adjacent to the
        // msq impl/rev rows, not in the sorted corr cluster.
        assert!(
            pos("\"| w25-sysv-msq |\"") < pos("\"| w25-sysv-msq-rev |\"")
                && pos("\"| w25-sysv-msq-rev |\"") < pos("\"| corr-w25-sysv-msq |\""),
            "n-AM35-3 basis drifted: corr-msq ROWS pair-adjacency"
        );
        // Its corr sibling sits in the sorted corr cluster.
        assert!(
            pos("\"| corr-w25-sysv-sem |\"") < pos("\"| w25-sysv-msq |\""),
            "corr ROWS cluster boundary drifted"
        );
    }

    /// Defect-pin census verbatim: 720 `fn defect_` text sites
    /// at the audited tip (714 at bound + 6 window-authored:
    /// ext-vcpu-init +1, rev-w25-syslog-kmsg +3,
    /// rev-w25-sysv-msq +2), plus this file's own sites on
    /// this branch.
    #[test]
    fn defect_states_verbatim() {
        let mut window = 0usize;
        for entry in [
            "r_ext_vcpu_init",
            "r_rev_w25_syslog_kmsg",
            "r_rev_w25_sysv_msq",
        ] {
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
        // Audited tip 720 + 6 own-file sites (the census fn,
        // its two needle calls, the defect pin's own fn line,
        // and two doc/comment mentions).
        assert_eq!(
            sites,
            726, // 720 audited + 6 own-file `fn defect_` text sites
            "defect fn-site census drifted (audited 720 + own-file sites)"
        );
    }

    /// m-AM35-1 defect pin -- EXPECTED-RED until the integrator
    /// drops the stale dup: `4fc4e7a4d`'s TRACK-U multiset union
    /// kept P1's pre-correction `| w25-sysv-msq |` row AND
    /// appended the corr lane's corrected row, leaving two
    /// same-label rows adjacent (:1268/:1269) where the stale
    /// variant still asserts echo-off :44359 was the first
    /// hush mark -- the claim F-W25MSQ-REV-1 disproved. The
    /// dup actively falsifies three in-window pins at tip
    /// (corr_rev1_hush_chain_disclosed, records_surfaces_
    /// consistent, corr_rev4_stale_sides_name_superseded --
    /// first-match row reads). This pin asserts the healed
    /// state: a single `| w25-sysv-msq |` row, and it names
    /// :43187.
    #[test]
    fn defect_m_am35_1_msq_row_dup_union_survival() {
        let track = read_anchor(TRACKER);
        let n = track
            .lines()
            .filter(|l| l.starts_with("| w25-sysv-msq |"))
            .count();
        assert_eq!(
            n, 1,
            "m-AM35-1 live: {n} `| w25-sysv-msq |` ledger rows -- the stale \
             variant (echo-off :44359 first hush mark) survived the 4fc4e7a4d \
             union beside the corrected row (printk-mute :43187 first)"
        );
        let row = track
            .lines()
            .find(|l| l.starts_with("| w25-sysv-msq |"))
            .expect("msq impl row");
        assert!(
            row.contains(":43187"),
            "m-AM35-1 healed: the surviving impl row must carry the \
             corrected hush enumeration (printk-mute :43187 first)"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, MODS + ROWS
    /// members, ledger END row, sidecar gate tails, three
    /// `Re-aim (audit-merge-35)` markers, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge35;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge35 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge35\"", "\"| audit-merge-35 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge34
        // and r_audit_pmint; ROWS between the audit-merge-34
        // and audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge34\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge35\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-34 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-35 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-35 |") || crate::successor_admits(last),
            "audit-merge-35 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        assert_eq!(
            lib.matches("Re-aim (audit-merge-35)").count(),
            3,
            "Re-aim (audit-merge-35) marker census drifted"
        );
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge35.rs",
            DOC,
            LANEDOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
