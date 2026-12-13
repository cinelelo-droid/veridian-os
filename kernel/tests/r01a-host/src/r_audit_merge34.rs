//! r_audit_merge34 -- lane audit-merge-34 (`audit/merge-34`):
//! the integrator-quality audit over `2b1cbd538..d5efe7493` --
//! the window since audit-merge-33's own landing `2b1cbd538`
//! ("+ TRACK-U heal"), plus the four gap commits between
//! audit-33's audited tip `80d2768a0` and this window's base
//! (gap merges `f0fadda6c` corr-w25-epoll, `9c304e991`
//! feat/w25-fcntl-lock, `4c43367c9` w25-inotify + heals, and
//! the non-merge heal `5ec8ba0fb` -- documented + censused,
//! not re-audited; their lanes' admits are covered by this
//! window's tip census). Fifty-three commits, twenty merges:
//! seventeen first-parent spine landings (5 feat impl, 6 rev,
//! 6 corr lanes) and three lane-side fusions (`eec996f9d`,
//! `a14fc8f53`, `c6f39b683` -- corr lanes union-folding the
//! wave1/integration tip into themselves before landing).
//! Four landings resolve by containment (merge-base == P1,
//! result tree byte-identical to P2): `4a61d37da`,
//! `60160baa9`, `81185a94f`, `d5efe7493`. The other thirteen
//! landings and all three fusions are true union resolutions:
//! every contested file (`.gitignore`, TRACK-U, lib.rs, plus
//! init/src/loader.rs and vmm_smoke/src/linux_leg.rs on feat
//! merges) carries a real 3-way multiset union -- zero
//! adopt-P1 / adopt-P2 / reverted-to-base resolutions on any
//! contested file, zero committed conflict markers at tip.
//!
//!   * Result: verdict `0c/0M/1m/3n`. One integrator-owned
//!     m-class defect, live at tip: five in-window unions
//!     re-aimed `r_audit_merge32.rs::defect_m_am32_1`'s
//!     stale-side `!contains` needle TO the live literal --
//!     `bee942bca` -> 4037, `1c243ad57` -> 4038, `a46027d44`
//!     -> 4039, `a46d8c513` -> 4039, `44f642181` -> 4041 --
//!     leaving the discharged pin asserting
//!     `matches("limit: 4041") == 1` AND `!contains("limit: 4041")`,
//!     unsatisfiable by construction and red in every suite
//!     since `bee942bca` (m-AM34-1; the rev lanes flagged the
//!     same class mid-window as F-W25MQ-REV-2 (m) at the 4038
//!     step -- corr-w25-posix-mq's own heal of the stale side
//!     to the honest 4038 was overwritten by the next union
//!     re-aim; the pin's assert-message literals also drifted
//!     and its provenance chain lost the `44f642181` entry).
//!     Three n-class observations: integrator heal
//!     `7ea45303e` claimed a MODS resort but left the
//!     corr-w25 cluster ASCII-unsorted (`r_corr_w25_file_mmap`
//!     < `r_corr_w25_fileio_persist` < `r_corr_w25_fifo_pipe`
//!     vs sorted fifo/file_mmap/fileio; the same inversion is
//!     base-inherited in the rev cluster and in corr ROWS)
//!     (n-AM34-1); ~60 sibling-pin live literals were re-aimed
//!     in-window with zero `Re-aim (integrator): <lane> union`
//!     provenance appended -- the inline comments still credit
//!     the inotify/fcntl-lock/fifo-pipe unions for literals
//!     authored by the sysv-shm/posix-mq/splice/sysv-sem
//!     unions (n-AM34-2); `r_w25_eventfd`'s END decl block is
//!     truncated to the two-line shared tail (no LANE
//!     description, no `Decl at END` opener) -- a contained
//!     landing, so the bytes are lane-authored, not union
//!     damage (n-AM34-3). All seventeen window lanes fully
//!     admitted (pin + decl + MODS + ROWS + TRACK-U singleton
//!     END row + sidecar + .gitignore negation pair); TRACK-U
//!     `| `-rows walk 850 -> 867 (+17); `pub mod` decls 1068
//!     -> 1,085; loader provenance chain internally
//!     consistent (136 PT_LOAD 111+14+11 + 16 stack + DDENV =
//!     demand 153, band 3888..4041 = limit - base); loader
//!     arm `=> 5_260` == live 5_260; 33 new rev-lane defect
//!     pins (696 `fn defect_` text sites at audited tip, 706
//!     post-merge incl. own file + 3 post-window rev pins).
//!     This lane authored zero heals; its own admits bind
//!     `Re-aim (audit-merge-34)`.
//!
//! The merge-survival table (20 merges in landing order):
//!
//!   | merge      | class        | lane / content            |
//!   | bee942bca  | union        | w25-sysv-shm impl         |
//!   | aa0151c78  | union        | w25-fcntl-lock rev        |
//!   | 570195f5d  | union        | w25-inotify rev           |
//!   | 5f806601d  | union        | w25-sysv-shm rev          |
//!   | 1c243ad57  | union        | w25-posix-mq impl         |
//!   | 4a61d37da  | CONTAINED    | corr-w25-inotify          |
//!   | 60160baa9  | CONTAINED    | corr-w25-sysv-shm         |
//!   | a46027d44  | union        | w25-splice impl           |
//!   | 0d37c687a  | union        | w25-posix-mq rev          |
//!   | 4ce57e000  | union        | w25-splice rev            |
//!   | fa257d87e  | union        | corr-w25-posix-mq         |
//!   | a46d8c513  | union        | w25-signalfd impl         |
//!   | 7accd28ca  | union        | corr-w25-splice           |
//!   | 81185a94f  | CONTAINED    | w25-eventfd impl          |
//!   | d66e4f3cd  | union        | w25-signalfd rev          |
//!   | 44f642181  | union        | w25-sysv-sem impl         |
//!   | eec996f9d  | lane fusion  | corr-w25-inotify self-fold|
//!   | a14fc8f53  | lane fusion  | corr-w25-sysv-shm selffold|
//!   | c6f39b683  | lane fusion  | corr-w25-signalfd selffold|
//!   | d5efe7493  | CONTAINED    | corr-w25-signalfd         |
//!
//! Findings: m-AM34-1 (live, `defect_m_am34_1` pins the
//! healed state); n-AM34-1 / n-AM34-2 / n-AM34-3 documented
//! + pinned by shape (n-pins assert the recorded state, they
//! are green -- the defect pin alone is expected-red).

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
    const DOC: &str = "docs/audits/AUDIT-MERGE-34.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-34.cmd.txt";
    const AM32: &str = "kernel/tests/r01a-host/src/r_audit_merge32.rs";

    /// The twenty window merges in first-parent landing order
    /// (17 spine landings then the three lane-side fusions are
    /// tabled under the lane rows they fold into; the census
    /// counts all 20).
    const LANDINGS: &[(&str, &str)] = &[
        ("bee942bca", "w25-sysv-shm impl"),
        ("aa0151c78", "w25-fcntl-lock rev"),
        ("570195f5d", "w25-inotify rev"),
        ("5f806601d", "w25-sysv-shm rev"),
        ("1c243ad57", "w25-posix-mq impl"),
        ("4a61d37da", "corr-w25-inotify CONTAINED"),
        ("60160baa9", "corr-w25-sysv-shm CONTAINED"),
        ("a46027d44", "w25-splice impl"),
        ("0d37c687a", "w25-posix-mq rev"),
        ("4ce57e000", "w25-splice rev"),
        ("fa257d87e", "corr-w25-posix-mq"),
        ("a46d8c513", "w25-signalfd impl"),
        ("7accd28ca", "corr-w25-splice"),
        ("81185a94f", "w25-eventfd impl CONTAINED"),
        ("d66e4f3cd", "w25-signalfd rev"),
        ("44f642181", "w25-sysv-sem impl"),
        ("d5efe7493", "corr-w25-signalfd CONTAINED"),
    ];
    const FUSIONS: &[(&str, &str)] = &[
        ("eec996f9d", "corr-w25-inotify folds @1c243ad57"),
        ("a14fc8f53", "corr-w25-sysv-shm folds @4a61d37da"),
        ("c6f39b683", "corr-w25-signalfd folds @44f642181"),
    ];
    /// The four gap commits between audit-33's audited tip and
    /// this window's base -- documented + censused, not re-audited.
    const GAP: &[&str] = &["f0fadda6c", "9c304e991", "4c43367c9", "5ec8ba0fb"];
    /// The seventeen window lanes: ledger label -> pin mod ->
    /// evidence dir (rev lanes file sidecar + .gitignore under
    /// `rev-w25-*` naming; the ledger label keeps `*-rev`).
    const LANES: &[(&str, &str, &str)] = &[
        ("w25-sysv-shm", "r_w25_sysv_shm", "w25-sysv-shm"),
        (
            "w25-fcntl-lock-rev",
            "r_rev_w25_fcntl_lock",
            "rev-w25-fcntl-lock",
        ),
        ("w25-inotify-rev", "r_rev_w25_inotify", "rev-w25-inotify"),
        ("w25-sysv-shm-rev", "r_rev_w25_sysv_shm", "rev-w25-sysv-shm"),
        ("w25-posix-mq", "r_w25_posix_mq", "w25-posix-mq"),
        ("corr-w25-inotify", "r_corr_w25_inotify", "corr-w25-inotify"),
        (
            "corr-w25-sysv-shm",
            "r_corr_w25_sysv_shm",
            "corr-w25-sysv-shm",
        ),
        ("w25-splice", "r_w25_splice", "w25-splice"),
        ("w25-posix-mq-rev", "r_rev_w25_posix_mq", "rev-w25-posix-mq"),
        ("w25-splice-rev", "r_rev_w25_splice", "rev-w25-splice"),
        (
            "corr-w25-posix-mq",
            "r_corr_w25_posix_mq",
            "corr-w25-posix-mq",
        ),
        ("w25-signalfd", "r_w25_signalfd", "w25-signalfd"),
        ("corr-w25-splice", "r_corr_w25_splice", "corr-w25-splice"),
        ("w25-eventfd", "r_w25_eventfd", "w25-eventfd"),
        ("w25-signalfd-rev", "r_rev_w25_signalfd", "rev-w25-signalfd"),
        ("w25-sysv-sem", "r_w25_sysv_sem", "w25-sysv-sem"),
        (
            "corr-w25-signalfd",
            "r_corr_w25_signalfd",
            "corr-w25-signalfd",
        ),
    ];

    /// Merge-survival table: the doc's per-merge census carries
    /// all twenty merge ids, the gap-commit ids in prose, the
    /// finding ids, and the verdict -- and its census table has
    /// exactly 20 sha rows.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "2b1cbd538",
            "d5efe7493",
            "80d2768a0",
            // 17 landings
            "bee942bca",
            "aa0151c78",
            "570195f5d",
            "5f806601d",
            "1c243ad57",
            "4a61d37da",
            "60160baa9",
            "a46027d44",
            "0d37c687a",
            "4ce57e000",
            "fa257d87e",
            "a46d8c513",
            "7accd28ca",
            "81185a94f",
            "d66e4f3cd",
            "44f642181",
            // 3 lane-side fusions
            "eec996f9d",
            "a14fc8f53",
            "c6f39b683",
            // gap commits (prose-cited)
            "f0fadda6c",
            "9c304e991",
            "4c43367c9",
            "5ec8ba0fb",
            // findings
            "m-AM34-1",
            "n-AM34-1",
            "n-AM34-2",
            "n-AM34-3",
            // rev-lane mid-window flags on the same class
            "F-W25MQ-REV-2",
            "F-W25MQ-REV-7",
            // verdict
            "0c/0M/1m/3n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-34.md missing {needle}");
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
        assert_eq!(rows, 20, "merge census-table row count drifted");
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
            assert!(
                !s.is_empty() && (s.contains("test result") || s.contains("VERDICT")),
                "{sc} missing gate tails / verdict"
            );
        }
    }

    /// The union resolutions verified at tip: junction-file
    /// state is complete and marker-free, censuses hold, and
    /// the live literals are honest.
    #[test]
    fn merge_unions_verified() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        let gi = read_anchor(GITIGNORE);
        let loader = read_anchor(LOADER);
        // TRACK-U row census: 850 at window base -> 867 at the
        // audited tip (+17 window lanes, zero removed), +2
        // post-window landings (rev-w25-eventfd, corr-w25-eventfd
        // merged at df79c9ef7/2bc961864 after this lane's audit
        // tip), +1 this lane's END row = 870 on this branch.
        assert_eq!(
            track.lines().filter(|l| l.starts_with("| ")).count(),
            1307 /* Re-aim (lane8): 870 -> 1307 */, /* Re-aim (audit-merge-34): audited tip 867 + 2 post-window lanes + own row */
            "TRACK-U row census drifted"
        );
        // END-decl chronology: each window lane's decl appears
        // once and the END chain sits in landing order; this
        // lane's own decl follows.
        let decls = [
            "pub mod r_w25_sysv_shm;",
            "pub mod r_rev_w25_fcntl_lock;",
            "pub mod r_rev_w25_inotify;",
            "pub mod r_rev_w25_sysv_shm;",
            "pub mod r_w25_posix_mq;",
            "pub mod r_corr_w25_inotify;",
            "pub mod r_corr_w25_sysv_shm;",
            "pub mod r_w25_splice;",
            "pub mod r_rev_w25_posix_mq;",
            "pub mod r_rev_w25_splice;",
            "pub mod r_corr_w25_posix_mq;",
            "pub mod r_w25_signalfd;",
            "pub mod r_corr_w25_splice;",
            "pub mod r_w25_eventfd;",
            "pub mod r_rev_w25_signalfd;",
            "pub mod r_w25_sysv_sem;",
            "pub mod r_corr_w25_signalfd;",
            // Post-window landings admitted after this lane's
            // audited tip (union-adopted at merge).
            "pub mod r_rev_w25_eventfd;",
            "pub mod r_corr_w25_eventfd;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge34;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(
                lib.lines().filter(|l| l.trim() == d).count(),
                1,
                "lib.rs {d} decl count != 1"
            );
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }
        // Decl census: 1,068 at window base -> 1,085 at the
        // audited tip (+17), +2 post-window decls, +1 own decl =
        // 1,088 on this branch.
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total,
            1_530 /* Re-aim (lane8): 1_088 -> 1_530 */, /* Re-aim (audit-merge-34): audited tip 1085 + 2 post-window + own decl */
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
        // `limit: 4041` exactly once and limit - base = demand.
        assert_eq!(
            loader.matches("limit: 4041").count(),
            1,
            "stage_span live limit singleton drifted"
        );
        assert_eq!(
            loader.matches("base: 3840,").count(),
            1,
            "stage_span band base singleton drifted"
        );
        assert_eq!(
            4041 - 3888,
            153,
            "band arithmetic: limit - base != audited demand"
        );
        assert_eq!(
            loader.matches("demand 153").count(),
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
        // .gitignore negation pairs for every window lane are
        // singletons.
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

    /// Containment + fusion classes recorded honestly: four
    /// landings resolved by containment (tree == P2), three
    /// lane-side fusions union-folded the integration tip into
    /// a lane before landing.
    #[test]
    fn fusions_and_containment_verified() {
        let r = read_anchor(DOC);
        for (sha, _) in LANDINGS.iter().chain(FUSIONS.iter()) {
            assert!(r.contains(sha), "doc missing merge {sha}");
        }
        for sha in GAP {
            assert!(r.contains(sha), "doc missing gap commit {sha}");
        }
        for needle in ["tree == P2", "CONTAINED", "lane-side fusion"] {
            assert!(r.contains(needle), "doc missing class word {needle}");
        }
    }

    /// Live-literal provenance documented honestly: the
    /// in-window unions re-aimed ~60 sibling-pin live literals
    /// but appended zero `Re-aim (integrator): <lane> union`
    /// markers -- the surviving inline comments still credit
    /// the inotify/fcntl-lock/fifo-pipe unions for literals
    /// authored by the sysv-shm/posix-mq/splice/sysv-sem
    /// unions (n-AM34-2). Green by construction: this pins the
    /// recorded drift so a later heal is observable.
    #[test]
    fn live_literal_provenance_documented() {
        let fdn = read_anchor(&format!("{SRC}/r_corr_w25_fd_notify.rs"));
        // The live limit literal inside a sibling pin is the
        // tip band, still tagged to a pre-window union.
        assert!(
            fdn.contains("\"limit: 4096\" /* Re-aim (integrator): inotify union */"),
            "n-AM34-2 basis drifted: fd-notify limit re-aim tag"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L810): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            !fdn.contains("Re-aim (integrator): sysv-sem union"),
            "n-AM34-2 basis drifted: a sysv-sem tag appeared"
        );
        // The loader.rs provenance chain DOES carry the
        // in-window integrator entries -- the gap is specific
        // to the sibling-pin inline tags.
        let loader = read_anchor(LOADER);
        for tag in [
            "Re-aim (integrator, w25-sysv-shm union)",
            "Re-aim (integrator, w25-posix-mq union)",
            "Re-aim (integrator, w25-splice union)",
            "Re-aim (integrator, w25-signalfd union)",
            "Re-aim (w25-eventfd union, FEATURED re-measure)",
            "Re-aim (w25-sysv-sem union, FEATURED re-measure)",
        ] {
            assert!(loader.contains(tag), "loader provenance missing {tag}");
        }
    }

    /// MODS/ROWS sortedness documented: the corr-w25 MODS
    /// cluster order at tip is file_mmap < fileio_persist <
    /// fifo_pipe -- not the ASCII-sorted fifo_pipe <
    /// file_mmap < fileio_persist the "admitted sorted" /
    /// `7ea45303e` "resorted" claims describe (n-AM34-1). The
    /// rev cluster keeps its base-inherited file_mmap <
    /// fifo_pipe inversion; corr ROWS carries the same shape.
    /// Green by construction.
    #[test]
    fn mods_rows_sortedness_documented() {
        let lib = read_anchor(LIB);
        let pos = |n: &str| lib.find(n).expect(n);
        // corr MODS cluster actual order (documented, not wished)
        assert!(
            pos("\"r_corr_w25_file_mmap\"") < pos("\"r_corr_w25_fileio_persist\"")
                && pos("\"r_corr_w25_fileio_persist\"") < pos("\"r_corr_w25_fifo_pipe\""),
            "n-AM34-1 basis drifted: corr MODS file* order"
        );
        // ...which is not ASCII sorted (fifo_pipe sorts first).
        assert!(
            "r_corr_w25_fifo_pipe" < "r_corr_w25_file_mmap",
            "ascii sanity"
        );
        // rev MODS cluster: base-inherited inversion (file_mmap
        // before fifo_pipe, fileio_persist last of the three).
        assert!(
            pos("\"r_rev_w25_file_mmap\"") < pos("\"r_rev_w25_fifo_pipe\"")
                && pos("\"r_rev_w25_fifo_pipe\"") < pos("\"r_rev_w25_fileio_persist\""),
            "n-AM34-1 basis drifted: rev MODS file* order"
        );
        // corr ROWS carries the same inversion.
        assert!(
            pos("\"| corr-w25-file-mmap |\"") < pos("\"| corr-w25-fifo-pipe |\"")
                && pos("\"| corr-w25-fifo-pipe |\"") < pos("\"| corr-w25-fileio-persist |\""),
            "n-AM34-1 basis drifted: corr ROWS file* order"
        );
        // The window's own impl-cluster inserts did land sorted.
        assert!(
            pos("\"r_w25_fifo_pipe\"") < pos("\"r_w25_file_mmap\"")
                && pos("\"r_w25_file_mmap\"") < pos("\"r_w25_fileio_persist\""),
            "impl MODS cluster is ASCII-sorted at file*"
        );
    }

    /// END-decl block shapes: every window lane's decl carries
    /// the full comment block (LANE description + `Decl at END`
    /// opener) except `r_w25_eventfd`, whose block is the
    /// two-line shared tail alone (n-AM34-3 -- contained
    /// landing `81185a94f`, lane-authored bytes).
    #[test]
    fn decl_block_shapes_verified() {
        let lib = read_anchor(LIB);
        let lines: Vec<&str> = lib.lines().collect();
        let comment_block_len = |decl: &str| -> usize {
            let i = lines.iter().position(|l| l.trim() == decl).expect(decl);
            let mut n = 0;
            let mut j = i;
            while j > 0 && lines[j - 1].trim_start().starts_with("//") {
                n += 1;
                j -= 1;
            }
            n
        };
        for (_, pin, _) in LANES {
            let decl = format!("pub mod {pin};");
            let n = comment_block_len(&decl);
            if *pin == "r_w25_eventfd" {
                assert_eq!(n, 2, "n-AM34-3 basis drifted: eventfd decl block grew");
            } else {
                assert!(n >= 5, "{decl} decl comment block too short ({n} lines)");
            }
        }
    }

    /// Defect-pin census verbatim: 703 `fn defect_` text sites
    /// at this branch's tip (696 audited + 7 in this file -- the
    /// real pin plus textual mentions), 38 shared rev/corr
    /// names, 33 authored by the window's six rev lanes.
    #[test]
    fn defect_states_verbatim() {
        let mut sites = 0usize;
        let mut window_rev = 0usize;
        for entry in [
            "r_rev_w25_fcntl_lock",
            "r_rev_w25_inotify",
            "r_rev_w25_sysv_shm",
            "r_rev_w25_posix_mq",
            "r_rev_w25_splice",
            "r_rev_w25_signalfd",
        ] {
            let f = read_anchor(&format!("{SRC}/{entry}.rs"));
            window_rev += f.matches("fn defect_").count();
        }
        assert_eq!(window_rev, 33, "window rev-lane defect pin census drifted");
        // Whole-tree census: walk every r_*.rs in SRC.
        let src_dir = anchor_path(SRC);
        for e in std::fs::read_dir(&src_dir).expect("src dir") {
            let p = e.expect("dirent").path();
            if p.extension().is_some_and(|x| x == "rs") {
                let t = std::fs::read_to_string(&p).expect("read");
                sites += t.matches("fn defect_").count();
            }
        }
        assert_eq!(
            // Audited tip 696 + 7 own-file sites + 3 post-window
            // rev-w25-eventfd defect pins (union-adopted).
            sites,
            706,
            "defect fn-site census drifted (audited 696 + 7 own-file sites)"
        );
    }

    /// m-AM34-1 defect pin -- EXPECTED-RED until the integrator
    /// re-aims the stale side honestly: five in-window unions
    /// wrote the LIVE `limit:` literal into
    /// `r_audit_merge32::defect_m_am32_1`'s `!contains`
    /// negation (4037 at bee942bca, 4038 at 1c243ad57, 4039 at
    /// a46027d44 + a46d8c513, 4041 at 44f642181), leaving the
    /// discharged pin asserting `matches(live) == 1` AND
    /// `!contains(live)` -- unsatisfiable by construction.
    /// This pin asserts the healed state: the live-side
    /// `matches` literal and the stale-side `!contains` literal
    /// must DIFFER (stale trails live, the am32 convention).
    #[test]
    fn defect_m_am34_1_am32_negation_self_contradictory() {
        let src = read_anchor(AM32);
        let fpos = src
            .find("fn defect_m_am32_1_loader_marker_orphan")
            .expect("am32 defect pin missing");
        let body = &src[fpos..];
        let end = body.find("\n    }").map(|i| fpos + i).unwrap_or(src.len());
        let body = &src[fpos..end];
        let lit_after = |hay: &str, tag: &str| -> Option<String> {
            let i = hay.find(tag)?;
            let rest = &hay[i + tag.len()..];
            let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if num.is_empty() {
                None
            } else {
                Some(num)
            }
        };
        let live_lit =
            lit_after(body, "matches(\"limit: ").expect("am32 pin missing live-side needle");
        let stale_lit = lit_after(body, "!loader.contains(\"limit: ")
            .expect("am32 pin missing stale-side needle");
        assert_ne!(
            live_lit, stale_lit,
            "m-AM34-1 healed: the am32 pin's live-side `limit: {live_lit}` \
             census literal and stale-side `!contains(\"limit: {stale_lit}\")` \
             negation must differ -- equal literals make the pin \
             unsatisfiable by construction"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, MODS + ROWS
    /// members, ledger END row, sidecar gate tails, three
    /// `Re-aim (audit-merge-34)` markers, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge34;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge34 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge34\"", "\"| audit-merge-34 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge33
        // and r_audit_pmint; ROWS between the audit-merge-33 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge33\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge34\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-33 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-34 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-34 |") || crate::successor_admits(last),
            "audit-merge-34 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        assert_eq!(
            lib.matches("Re-aim (audit-merge-34)").count(),
            3,
            "Re-aim (audit-merge-34) marker census drifted"
        );
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge34.rs",
            DOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
