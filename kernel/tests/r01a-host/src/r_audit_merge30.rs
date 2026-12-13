//! r_audit_merge30 -- lane audit-merge-30 (`audit/merge-30`):
//! the first-parent merge-fidelity audit over `30d337e66..7d2ae0d14`
//! -- the integrator window since audit-merge-29's tip. Twelve merge
//! commits plus two non-merge heal commits on the spine:
//! `30d337e66` (corr/w24-dns-udp, the window base), `065c44fa0`
//! (rev/w24-multi-conn), `4c259cc27` (audit-29's lane-side fusion --
//! reversed orientation, P1 lane `b86cde0f4`, P2 spine `065c44fa0`),
//! `ea9a062a7` (audit/merge-29 adoption -- a P2-contains-P1 landing,
//! result tree byte-identical to `4c259cc27`), `3553b3468` (spine
//! heal: defect_am29_2 decl-tail restore), `18c2f7f27`
//! (corr/w24-multi-conn), `ee44fefe5` (feat/w24-post-exec-io, stale
//! base `53e573cef`), `68a5f5ce6` (feat/w25-blk-write-path),
//! `f5f18b371` (feat/w24-boot-gen3, stale base `b297aeee9`),
//! `27a5abc7f` (rev/w24-post-exec-io), `46efd095a`
//! (rev/w25-blk-write-path), `c9f0174e5` (corr/w24-post-exec-io --
//! P2-contains-P1), `0f181d5e7` (corr/w25-blk-write-path),
//! `7d2ae0d14` (integrator heal: TRACK-U residual-marker scrub +
//! corr-row adoption). This lane authored zero heals (no live union
//! loss besides the pinned doc-marker defect); its own admits bind
//! `Re-aim (audit-merge-30)`.
//!
//!   * Result: two defects, one already discharged in-window.
//!     `0f181d5e7` committed TRACK-U carrying residual diff3
//!     conflict machinery -- a 7-pipe base-marker line naming
//!     `46efd095a`, a 7-equals divider, a 7-gt theirs-marker naming
//!     `origin/corr/w25-blk-write-path`, and a bare `<<<<`-HEAD
//!     opener ahead of the two corr END rows, with duplicated
//!     impl-row debris; union content-complete (missing=0) but 8
//!     debris lines committed and the file truncated mid-conflict.
//!     Healed by integrator commit `7d2ae0d14` keeping HEAD's
//!     `| w24-post-exec-io |` row + theirs' corr-corrected
//!     `| w25-blk-write-path |` row + both corr END rows -- pinned
//!     `defect_am30_1` asserting the healed state (green at tip).
//!     Pre-window merge `255f702b6` left a stray 7-pipe base-marker
//!     line (`ee1cbf3a`) mid-table inside
//!     `docs/ring0/ABI-FREEZE-1.0.md`, live at base and tip --
//!     pinned `defect_am30_2` asserting removal (expected-red).
//!     Every other contested-file union re-derived line-set
//!     complete. All ten window lanes landed: singleton TRACK-U END
//!     rows + singleton END decls in landing order + sorted
//!     MODS/ROWS admits + docs + sidecars + .gitignore negations.
//!     TRACK-U `| `-rows walk 776 -> 786 (+10 window lanes), 787 on
//!     this branch; decl census 1,004 at the audited tip, 1,005 on
//!     branch; init/src census 7,172 live; loader arm `5_061` ==
//!     live.
//!   * Verdict 0c/0M/2m/1n -- m-AM30-1 the TRACK-U residual-marker
//!     commit at `0f181d5e7` (healed in-window); m-AM30-2 the live
//!     pre-window ABI-FREEZE stray base-marker (pinned
//!     `defect_am30_2` asserting the FIXED state, expected-red
//!     until a corr lane deletes the line); n-AM30-1 the landing
//!     topology (reversed-orientation fusion + two P2-contains-P1
//!     landings + two stale-base merges + two spine heals).
//!   * `| audit-merge-30 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-30.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-30.md`.
//!   * NOTE -- the serial suite's mass-red norm (~590 FAILED at
//!     the window tip) is integrator-owned expected drift; the
//!     verdict gate is the sorted FAILED-name diff vs the base
//!     worktree, never totals alone. Own pins authored green at
//!     tip except `defect_am30_2`, red by design.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-30.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-30.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge commit in the window as a `| `-row
    /// whose first cell is a 9-hex sha) plus the finding ids and the
    /// verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "30d337e66",
            "b792a4ea5",
            "39e328f0a",
            "8119b3822",
            "065c44fa0",
            "d01f1afcc",
            "4c259cc27",
            "b86cde0f4",
            "ea9a062a7",
            "3553b3468",
            "18c2f7f27",
            "e1de5b934",
            "ee44fefe5",
            "652e96c5e",
            "53e573cef",
            "68a5f5ce6",
            "cf88d0cc1",
            "f5f18b371",
            "dc8a81596",
            "b297aeee9",
            "27a5abc7f",
            "9c90fa115",
            "46efd095a",
            "f2968b13b",
            "c9f0174e5",
            "1b87a853d",
            "0f181d5e7",
            "2f4a508ff",
            "7d2ae0d14",
            "255f702b6",
            "ee1cbf3a",
            // findings
            "m-AM30-1",
            "m-AM30-2",
            "n-AM30-1",
            // verdict
            "0c/0M/2m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-30.md missing {needle}");
        }
        // 12 merge-commit rows in the per-merge census table
        // (9-hex sha cells): the window base merge, ten lane
        // landings, and the audit-29 adoption pair.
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
        assert_eq!(rows, 12, "merge census-table row count drifted");
    }

    /// Every lane landed in the window (plus the corr-w24-dns-udp
    /// lane admitted at the window base) carries its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, ledger row, and
    /// sidecar. (The rev lanes admit under the `*-rev` ledger
    /// labels.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("corr-w24-dns-udp", "r_corr_w24_dns_udp"),
            ("w24-multi-conn-rev", "r_rev_w24_multi_conn"),
            ("audit-merge-29", "r_audit_merge29"),
            ("corr-w24-multi-conn", "r_corr_w24_multi_conn"),
            ("w24-post-exec-io", "r_w24_post_exec_io"),
            ("w25-blk-write-path", "r_w25_blk_write_path"),
            ("w24-boot-gen3", "r_w24_boot_gen3"),
            ("w24-post-exec-io-rev", "r_rev_w24_post_exec_io"),
            ("w25-blk-write-path-rev", "r_rev_w25_blk_write_path"),
            ("corr-w24-post-exec-io", "r_corr_w24_post_exec_io"),
            ("corr-w25-blk-write-path", "r_corr_w25_blk_write_path"),
        ] {
            let path = format!("{SRC}/{pin}.rs");
            let _ = read_anchor(&path);
            let decl = format!("pub mod {pin};");
            assert!(lib.contains(&decl), "lib.rs missing {decl}");
            let admit = format!("\"{pin}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let row = format!("\"| {lane} |\"");
            assert!(lib.contains(&row), "ROWS missing {row}");
            let trow = format!("| {lane} |");
            // Line-start match: sibling rows cite the label inline in
            // their re-aim text, so a raw substring count over-counts.
            assert!(
                track.lines().filter(|l| l.starts_with(&trow)).count() == 1,
                "TRACK-U {trow} row count != 1"
            );
        }
        for sc in [
            "kernel/logs/solo-integration/corr-w24-dns-udp.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-multi-conn.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-29.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-multi-conn.cmd.txt",
            "kernel/logs/solo-integration/w24-post-exec-io.cmd.txt",
            "kernel/logs/solo-integration/w25-blk-write-path.cmd.txt",
            "kernel/logs/solo-integration/w24-boot-gen3.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-post-exec-io.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-blk-write-path.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-post-exec-io.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-blk-write-path.cmd.txt",
        ] {
            // Sidecar header grammar varies by lane (`TIMESTAMP:`
            // vs `LANE <name>` conventions); the admit check is
            // existence + non-empty content.
            let t = read_anchor(sc);
            assert!(!t.trim().is_empty(), "{sc} empty or missing");
        }
    }

    /// The window's contested-file unions pinned at merged truth:
    /// the window's END rows/decls land exactly once each and in
    /// landing order, the stale-base semantic unions keep every
    /// named mechanism live, the window's .gitignore negations are
    /// singletons, the TRACK-U row census walks to tip + this
    /// lane's row, the decl census counts this lane's pin, and
    /// every junction stays marker-free at tip.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows from both sides of the window's
        // contested merges all land exactly once.
        for needle in [
            "| corr-w24-dns-udp |",
            "| w24-multi-conn-rev |",
            "| audit-merge-29 |",
            "| corr-w24-multi-conn |",
            "| w24-post-exec-io |",
            "| w25-blk-write-path |",
            "| w24-boot-gen3 |",
            "| w24-post-exec-io-rev |",
            "| w25-blk-write-path-rev |",
            "| corr-w24-post-exec-io |",
            "| corr-w25-blk-write-path |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // TRACK-U row census: 776 at window base -> 786 at the
        // audited tip (+10 window lanes), 787 on this branch with
        // this lane's END row.
        assert_eq!(
            track.lines().filter(|l| l.starts_with("| ")).count(),
            1307 /* Re-aim (lane8): 787 -> 1307 */, /* Re-aim (audit-merge-30): audited tip 786 + own row */
            "TRACK-U row census drifted from audited 786 + own row"
        );
        // END-decl chronology: each decl appears exactly once; the
        // window decls sit in landing order at END.
        let decls = [
            "pub mod r_corr_w24_dns_udp;",
            "pub mod r_rev_w24_multi_conn;",
            "pub mod r_audit_merge29;",
            "pub mod r_corr_w24_multi_conn;",
            "pub mod r_w24_post_exec_io;",
            "pub mod r_w25_blk_write_path;",
            "pub mod r_w24_boot_gen3;",
            "pub mod r_rev_w24_post_exec_io;",
            "pub mod r_rev_w25_blk_write_path;",
            "pub mod r_corr_w24_post_exec_io;",
            "pub mod r_corr_w25_blk_write_path;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge30;",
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
        // Decl census + line-exact dedup at tip: 994 at window base
        // -> 1,004 at the audited tip (+10 window lanes), 1,005 on
        // this branch with this lane's own decl; zero duplicate
        // `pub mod`-leading lines (the `iommu` cfg-exclusive pair
        // differs in line text and is the legit exception).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1_530 /* Re-aim (lane8): 1_005 -> 1_530 */, /* Re-aim (audit-merge-30): audited tip 1004 + own decl */
            "decl census drifted from audited 1004 + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // The w24-post-exec-io / w25-blk-write-path / w24-boot-gen3
        // stale-base unions kept every mechanism live at tip -- the
        // window's junction production file
        // `vmm_smoke/src/linux_leg.rs` carries all four feature
        // strands plus the prior window's dns-udp/multi-conn
        // machinery.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            // w24-dns-udp (prior window): the proto-17 machinery.
            "const W24_DNS_PORT: u16 = 53;",
            "fn w24_udp_cksum(",
            "fn w24_dns_pkt(",
            // w24-multi-conn (prior window): the conn-B re-listen arm.
            "self.tcp_st == 4",
            // w24-post-exec-io: the staged-inject tail + reirq arm.
            "staged_inject_tail",
            "[vmm_smoke] w24 reirq ",
            "[vmm_smoke] w16intx",
            // w25-blk-write-path: the image-backed write path.
            "struct W11Disk",
            "impl BlkBackend for W11Disk",
            // w24-boot-gen3: the per-generation marker feed.
            "W24 (boot-gen3): the per-generation marker",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        // The guest persona's composed query + two-conn marks ride
        // the same unions in tools/linux-guest/src/net-init.c.
        let net = read_anchor("tools/linux-guest/src/net-init.c");
        for n in [
            "dns_name_end",
            "veridian-ldd guest: w24 dns rx ",
            "w24mc both-open",
        ] {
            assert!(net.contains(n), "union lost net-init {n}");
        }
        // Window .gitignore negations singletons (15 in-window).
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/rev-w24-multi-conn/**/*.log",
            "!kernel/logs/rev-w24-multi-conn/**/*.txt",
            "!kernel/logs/corr-w24-multi-conn/**/*.log",
            "!kernel/logs/corr-w24-multi-conn/**/*.txt",
            "!kernel/logs/w24-post-exec-io/**/*.log",
            "!kernel/logs/w25-blk-write-path/**/*.log",
            "!kernel/logs/w24-boot-gen3/**/*.log",
            "!kernel/logs/rev-w24-post-exec-io/**/*.log",
            "!kernel/logs/rev-w24-post-exec-io/**/*.txt",
            "!kernel/logs/rev-w25-blk-write-path/**/*.log",
            "!kernel/logs/rev-w25-blk-write-path/**/*.txt",
            "!kernel/logs/corr-w24-post-exec-io/**/*.log",
            "!kernel/logs/corr-w24-post-exec-io/**/*.txt",
            "!kernel/logs/corr-w25-blk-write-path/**/*.log",
            "!kernel/logs/corr-w25-blk-write-path/**/*.txt",
        ] {
            assert_eq!(
                gi.matches(n).count(),
                1,
                ".gitignore negation {n} census != 1"
            );
        }
        // Marker sweep at tip: zero conflict markers in the
        // junction files.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
            "tools/linux-guest/src/net-init.c",
            "vmm_smoke/src/linux_leg.rs",
        ] {
            let t = read_anchor(f);
            assert!(
                !t.lines().any(|l| l.starts_with("<<<<<<<")
                    || l.starts_with("=======")
                    || l.starts_with(">>>>>>>")
                    || l.starts_with("|||||||")),
                "{f} carries a conflict marker"
            );
        }
    }

    /// The two merge-free landings and the adopted fusion are
    /// honest: audit-merge-29's lane-side fusion `4c259cc27`
    /// threads the spine on its second-parent edge (P1 lane
    /// `b86cde0f4`, P2 spine `065c44fa0`) and entered the
    /// first-parent spine via `ea9a062a7` -- a P2-contains-P1
    /// landing whose result tree is byte-identical to the fusion.
    /// `c9f0174e5` is the same containment shape for
    /// corr-w24-post-exec-io.
    #[test]
    fn fusions_and_ff_landings_verified() {
        let r = read_anchor(DOC);
        for n in [
            "4c259cc27",
            "b86cde0f4",
            "ea9a062a7",
            "3553b3468",
            "1b87a853d",
            "c9f0174e5",
            "first-parent",
            "P2-contains-P1",
            "7d2ae0d14",
        ] {
            assert!(r.contains(n), "fusion/FF provenance missing {n}");
        }
        // The adopted fusion's spine order is honest in lib.rs:
        // rev-mc's decl precedes audit-29's decl, which precedes
        // corr-mc's decl (chronology asserted ascending in
        // merge_unions_verified).
        let lib = read_anchor(LIB);
        let p_rev = lib
            .find("pub mod r_rev_w24_multi_conn;")
            .expect("rev-mc decl");
        let p_audit = lib.find("pub mod r_audit_merge29;").expect("audit-29 decl");
        let p_corr = lib
            .find("pub mod r_corr_w24_multi_conn;")
            .expect("corr-mc decl");
        assert!(
            p_rev < p_audit && p_audit < p_corr,
            "adopted-fusion decl order drifted"
        );
    }

    /// Sanctioned supersessions stay honest: the corr lanes'
    /// TRACK-U record corrections are real fixes (the
    /// `| w25-blk-write-path |` row's premise corrected to the
    /// w21-blk-write e2e proof + image-backed-store novelty; the
    /// `| w24-post-exec-io |` row's census corrections); the
    /// w25-blk-write-path lane's loader re-aim carried the arm and
    /// stage_span together (`5_061`, `limit: 4020`).
    #[test]
    fn sanctioned_supersessions_honest() {
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("limit: 4096"),
            "stage_span re-aim needle drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L797): limit: 4020->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        let track = read_anchor(TRACKER);
        // The corr lane's w25-bwp row rewrite is the sanctioned
        // F-W25BWP-REV-1 closure: the impl row now names the w21
        // e2e proof and claims only the image-backed-store novelty.
        let bwp_row = track
            .lines()
            .find(|l| l.starts_with("| w25-blk-write-path |"))
            .expect("w25-bwp impl row present");
        assert!(
            bwp_row.contains("w21") && bwp_row.contains("image-backed store"),
            "F-W25BWP-REV-1 correction missing: impl row still misstates the premise"
        );
        // The corr-pew row's in-place corrections: the true 42-exit
        // census with the kernel-rip site.
        let pei_row = track
            .lines()
            .find(|l| l.starts_with("| w24-post-exec-io |"))
            .expect("w24-pei impl row present");
        assert!(
            pei_row.contains("0xffffffff822ac270"),
            "F-W24PEI-REV-1 correction missing: kernel-rip site absent"
        );
        // Audit-29's lane fusion re-aimed its own census literals
        // for the unioned rev-mc landing -- the sanctioned
        // supersession lives inside audit-29-owned files.
        let a29 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge29.rs");
        for n in ["778", "996"] {
            assert!(a29.contains(n), "audit-29 re-aim literal {n} missing");
        }
    }

    /// Heal-honesty pin -- every prior heal-mark census holds at
    /// its audited value; this window carries audit-merge-29's
    /// single lane heal (the `5_046 -> 5_052` loader arm, landed
    /// via `ea9a062a7`) plus the two integrator spine heals
    /// (`3553b3468`, `7d2ae0d14`); this lane authored zero.
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8,
        // audit-22 x6, audit-23 x0, audit-24 x0, audit-25 x2,
        // audit-26 x0, audit-merge-27 x4, audit-merge-28 x3,
        // audit-merge-29 x1; this lane authored 0.
        for (mark, n) in [
            ("heal (audit-17)", 1),
            ("heal (audit-18)", 1),
            ("heal (audit-19)", 6),
            ("heal (audit-20)", 6),
            ("heal (audit-21)", 8),
            ("heal (audit-22)", 6),
            ("heal (audit-23)", 0),
            ("heal (audit-24)", 0),
            ("heal (audit-25)", 2),
            ("heal (audit-26)", 0),
            ("heal (audit-merge-27)", 4),
            ("heal (audit-merge-28)", 3),
            ("heal (audit-merge-29)", 1),
            ("heal (audit-merge-30)", 0),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
        // The healed/re-aimed loader arm now reads the live
        // recount: expected_count re-derives 5_061 == live.
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_061"),
            "loader census arm not at the re-aimed literal"
        );
        assert!(
            !lib.contains("\"init/src/loader.rs\" => 5_046"),
            "stale loader census arm literal still present"
        );
        let loader = read_anchor("init/src/loader.rs");
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader.lines().count(),
            "loader census arm != live recount post-re-aim"
        );
    }

    /// defect_* pins still asserting their states: the thirteen
    /// window defect pin names are verbatim in their review pin
    /// files and the corr lanes closed them via real fixes
    /// (assertions untouched in the review files -- all thirteen
    /// green at tip); audit-merge-29's defect_am29_2 pin asserting
    /// r_audit_merge_28's restored decl tail evaluates green at
    /// tip -- the spine heal `3553b3468` discharged it.
    #[test]
    fn defect_states_verbatim() {
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w24_multi_conn.rs",
                &[
                    "defect_n_w24mc_rev1_isn_alias_bound",
                    "defect_n_w24mc_rev2_stale_syn_timewait",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w24_post_exec_io.rs",
                &[
                    "defect_m_w24pei_rev1_exit_count_off_by_one",
                    "defect_m_w24pei_rev2_reirq_window_and_con_vector",
                    "defect_m_w24pei_rev3_probe_run_garble_never_arrived",
                    "defect_m_w24pei_rev4_conprobe_done_x1",
                    "defect_n_w24pei_rev5_gen2_svc_err_unnamed",
                    "defect_n_w24pei_rev6_present_lines_gen1_only",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_blk_write_path.rs",
                &[
                    "defect_m_w25bwp_rev1_first_time_falsified",
                    "defect_n_w25bwp_rev2_wb_head_misquote",
                    "defect_n_w25bwp_rev3_descs_enumeration",
                    "defect_n_w25bwp_rev4_tracker_test_count",
                    "defect_n_w25bwp_rev5_w16intx_miscite",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
        // defect_am29_2 discharged in-window: r_audit_merge_28's
        // END-decl tail pair is present at tip (restored verbatim
        // by spine heal 3553b3468).
        let lib = read_anchor(LIB);
        let pos = lib.find("pub mod r_audit_merge_28;").expect("decl present");
        let tail = &lib[..pos];
        let joined: String = tail.lines().rev().take(12).collect::<Vec<_>>().join("\n");
        assert!(
            joined.contains("Decl at END -- every prior END-reaching reader carries")
                && joined.contains("this lane's END decl */"),
            "defect_am29_2 restoration regressed: r_audit_merge_28 tail pair"
        );
    }

    /// F-AM30-1 defect pin -- merge `0f181d5e7`
    /// (corr/w25-blk-write-path landing) committed TRACK-U carrying
    /// residual diff3 conflict machinery: a 7-pipe base-marker line
    /// naming `46efd095a`, a 7-equals divider, a 7-gt theirs-marker
    /// naming `origin/corr/w25-blk-write-path`, a bare `<<<<`-HEAD
    /// opener ahead of the corr END rows, and duplicated impl-row
    /// debris -- the file terminated mid-conflict. Union
    /// content-complete (missing=0) but 8 debris lines committed.
    /// Healed in-window by integrator commit `7d2ae0d14` -- this
    /// pin asserts the healed state and is GREEN at tip.
    #[test]
    fn defect_am30_1_tracku_residual_markers_healed() {
        let track = read_anchor(TRACKER);
        // Zero line-start conflict markers anywhere in the ledger.
        assert!(
            !track.lines().any(|l| l.starts_with("<<<<<<<")
                || l.starts_with("=======")
                || l.starts_with(">>>>>>>")
                || l.starts_with("|||||||")),
            "F-AM30-1: TRACK-U still carries a conflict-marker line"
        );
        // The duplicated impl rows are back to singletons, and the
        // heal kept theirs' corrected w25-bwp row (the sanctioned
        // F-W25BWP-REV-1 premise fix) plus both corr END rows.
        for needle in [
            "| w24-post-exec-io |",
            "| w25-blk-write-path |",
            "| corr-w24-post-exec-io |",
            "| corr-w25-blk-write-path |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "F-AM30-1: {needle} row census != 1 post-heal"
            );
        }
        let bwp_row = track
            .lines()
            .find(|l| l.starts_with("| w25-blk-write-path |"))
            .expect("w25-bwp row present");
        assert!(
            bwp_row.contains("image-backed store"),
            "F-AM30-1: heal dropped theirs' corrected premise row"
        );
        // The ledger terminates with the corr END row, not
        // mid-conflict: the last row is the window's last corr row
        // or a successor's admit.
        let last = track.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| corr-w25-blk-write-path |") || crate::successor_admits(last),
            "F-AM30-1: ledger tail not a clean row post-heal"
        );
    }

    /// F-AM30-2 defect pin -- EXPECTED-RED until a corr lane
    /// deletes the residual diff3 base-marker line inside
    /// `docs/ring0/ABI-FREEZE-1.0.md`: line 542 carries a bare
    /// 7-pipe marker naming `ee1cbf3a`, mid-table in the amendment
    /// ledger -- committed by pre-window merge `255f702b6` and live
    /// at base `30d337e66` and tip `7d2ae0d14`. Prior audit marker
    /// sweeps covered only junction files, so it persisted
    /// unreported. The pin asserts the FIXED state (marker absent).
    #[test]
    fn defect_am30_2_abi_freeze_stray_base_marker() {
        let f = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            !f.lines().any(|l| l.starts_with("|||||||")),
            "F-AM30-2: ABI-FREEZE-1.0.md still carries the residual \
             7-pipe base-marker line (ee1cbf3a) mid-table at :542 -- \
             delete it verbatim on a corr lane"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, own re-aim markers at the three lib.rs edit sites.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge30;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge30 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge30\"", "\"| audit-merge-30 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge29 and
        // r_audit_pmint; ROWS between the audit-merge-29 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge29\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge30\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-29 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-30 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-30 |") || crate::successor_admits(last),
            "audit-merge-30 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (this lane authored zero heals -- the marker census
        // is x3).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-30)").count(),
            3,
            "Re-aim (audit-merge-30) marker census drifted"
        );
        // US-ASCII on this lane's authored bytes.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge30.rs",
            DOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
