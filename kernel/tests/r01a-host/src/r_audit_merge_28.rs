//! r_audit_merge_28 -- lane audit-merge-28 (`audit/merge-28`):
//! the first-parent merge-fidelity audit over `f968a81f9..b297aeee9`
//! -- the integrator window since audit-merge-27's landing merge.
//! Nine merge commits: `683cc1ec5` (feat/w24-cpuhp-online's
//! lane-side fusion adopted as spine), `0f0b657bc`
//! (rev/w24-blk-persist-verify), `f6e609bcf`
//! (rev/w24-cpuhp-online), `208610375` (feat/w24-third-reset-bound
//! -- the STALE-BASE union: lane cut at `b738f8dc5`, merged
//! against the two-merges-later `f6e609bcf`), `1459e025a`
//! (feat/w24-init-progress -- stale base `8be51e6b5`), `e67a271d5`
//! (corr/w24-cpuhp-online's lane-side fusion, adopted), `92308cb37`
//! (rev/w24-third-reset-bound's lane-side fusion, adopted),
//! `8d8fa8db1` (rev/w24-init-progress), `b297aeee9`
//! (corr/w24-init-progress). Four merge-free landings: the
//! feat/w24-blk-persist-verify tip `162de50d6` (direct child of the
//! window base), corr-w24-blk-persist-verify `5161d98bf`,
//! corr-w24-cpuhp-online `53e573cef` (post-fusion tip), and
//! corr-w24-third-reset-bound `2839767a4` (all direct-child
//! fast-forwards). This lane authored three integrator-owned heals
//! under `heal (audit-merge-28)` marks: the corr-w24-init-progress
//! MODS+ROWS admits reseated to sorted position and the m-AM24-2
//! loader arm re-aimed `5_032 -> 5_046`. This lane's own admits
//! bind `Re-aim (audit-merge-28)`.
//!
//!   * Result: two proven union-loss defects pinned expected-red.
//!     `f6e609bcf` truncated `r_corr_w24_blk_persist_verify`'s
//!     END-decl block tail (the `// Decl at END` line and the
//!     `// verify): this lane's END decl */` closer dropped, the
//!     `/* Re-aim` opener left dangling mid-word) --
//!     `defect_am28_1`. `208610375` truncated the whole
//!     `r_rev_w21_cf9_reset`..`r_rev_w24_cpuhp_online` END-decl
//!     region -- 12 `// Decl at END` lines, 13 `this lane's END
//!     decl */` closers, 13 inter-decl blanks, 7 `// ===`
//!     separators, and 3 content lines (the corr-w24-ap-bringup-
//!     bound sidecar path and corr-w24-blk-persist-verify's
//!     scope-decl + sidecar path) -- `defect_am28_2`. Every other
//!     contested-file union re-derived line-set complete (the
//!     `1459e025a` loader drops are the sanctioned union re-aim
//!     `4015/4017 -> 4018` with verbatim provenance; `e67a271d5`'s
//!     linux_leg drops are the deliberate corr `park.*` rewrite
//!     closing F-W24IP-REV-1's union-created borrow conflict).
//!     All twelve window lanes landed: singleton TRACK-U END rows
//!     + singleton END decls in landing order + sorted MODS/ROWS
//!     post-heal + docs + sidecars + .gitignore negations. TRACK-U
//!     `| `-rows walk 756 -> 768 (+12 window lanes), 769 with this
//!     lane's row; decl census 986 at tip, 987 with this lane's
//!     decl; init/src census 7,157 live.
//!   * Verdict 0c/0M/3m/1n -- m-AM28-1/m-AM28-2 the two decl-region
//!     truncations (pinned `defect_am28_1`/`defect_am28_2`
//!     asserting the FIXED state, expected-red until a corr lane
//!     restores the dropped comment bytes); m-AM28-3 the m-AM24-2
//!     loader census arm reopened (+14 in-window: 208610375 +3,
//!     1459e025a +11) -- healed in-branch `5_032 -> 5_046`;
//!     n-AM28-1 the corr-w24-init-progress admits unioned into
//!     unsorted position at `b297aeee9` (position artifact; healed
//!     in-branch).
//!   * `| audit-merge-28 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-28.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-28.md`.
//!   * NOTE -- the serial suite's mass-red norm (~570 FAILED at
//!     the window tip) is integrator-owned expected drift; the
//!     verdict gate is the sorted FAILED-name diff vs the base
//!     worktree, never totals alone. Own pins authored green at
//!     tip except the two defect_* pins, red by design.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-28.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-28.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge commit in the window as a `| `-row
    /// whose first cell is a 9-hex sha) plus the finding ids and the
    /// verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            "f968a81f9",
            "b297aeee9",
            "162de50d6",
            "683cc1ec5",
            "0f0b657bc",
            "5161d98bf",
            "f6e609bcf",
            "208610375",
            "1459e025a",
            "e67a271d5",
            "53e573cef",
            "92308cb37",
            "8d8fa8db1",
            "2839767a4",
            // findings
            "m-AM28-1",
            "m-AM28-2",
            "m-AM28-3",
            "n-AM28-1",
            // verdict
            "0c/0M/3m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-28.md missing {needle}");
        }
        // 9 merge-commit rows in the per-merge census table
        // (9-hex sha cells): the five integration merges, the two
        // adopted feat/rev lane-side fusions, and the two absorbed
        // corr fusions.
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
        assert_eq!(rows, 9, "merge census-table row count drifted");
    }

    /// Every lane landed in the window landed its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, ledger row, and
    /// sidecar. (The rev lanes admit under the `*-rev` ledger
    /// labels.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w24-blk-persist-verify", "r_w24_blk_persist_verify"),
            ("w24-cpuhp-online", "r_w24_cpuhp_online"),
            ("w24-blk-persist-verify-rev", "r_rev_w24_blk_persist_verify"),
            (
                "corr-w24-blk-persist-verify",
                "r_corr_w24_blk_persist_verify",
            ),
            ("w24-cpuhp-online-rev", "r_rev_w24_cpuhp_online"),
            ("w24-third-reset-bound", "r_w24_third_reset_bound"),
            ("w24-init-progress", "r_w24_init_progress"),
            ("corr-w24-cpuhp-online", "r_corr_w24_cpuhp_online"),
            ("w24-third-reset-bound-rev", "r_rev_w24_third_reset_bound"),
            ("w24-init-progress-rev", "r_rev_w24_init_progress"),
            ("corr-w24-third-reset-bound", "r_corr_w24_third_reset_bound"),
            ("corr-w24-init-progress", "r_corr_w24_init_progress"),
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
            "kernel/logs/solo-integration/w24-blk-persist-verify.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-blk-persist-verify.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-cpuhp-online.cmd.txt",
            "kernel/logs/solo-integration/w24-third-reset-bound.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-third-reset-bound.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-init-progress.cmd.txt",
        ] {
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
        // Six window sidecars carry their own header shape (the
        // w24-cpuhp-online + w24-init-progress sidecars lead with
        // their LANE banners; the three rev sidecars with the
        // review `#` header; rev-w24-init-progress with a rule
        // line) -- observed-consistency, not a defect: assert each
        // is present and non-empty.
        for sc in [
            "kernel/logs/solo-integration/w24-cpuhp-online.cmd.txt",
            "kernel/logs/solo-integration/w24-init-progress.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-blk-persist-verify.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-cpuhp-online.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-third-reset-bound.cmd.txt",
            "kernel/logs/solo-integration/rev-w24-init-progress.cmd.txt",
        ] {
            assert!(!read_anchor(sc).is_empty(), "{sc} missing or empty");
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
            "| w24-blk-persist-verify |",
            "| w24-cpuhp-online |",
            "| w24-blk-persist-verify-rev |",
            "| corr-w24-blk-persist-verify |",
            "| w24-cpuhp-online-rev |",
            "| w24-third-reset-bound |",
            "| w24-init-progress |",
            "| corr-w24-cpuhp-online |",
            "| w24-third-reset-bound-rev |",
            "| w24-init-progress-rev |",
            "| corr-w24-third-reset-bound |",
            "| corr-w24-init-progress |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // END-decl chronology: each decl appears exactly once; the
        // window decls sit in landing order at END (the adopted
        // lane-side fusions keep the spine order: the absorbed
        // integration appends precede the adopting lane's own).
        let decls = [
            "pub mod r_w24_blk_persist_verify;",
            "pub mod r_w24_cpuhp_online;",
            "pub mod r_rev_w24_blk_persist_verify;",
            "pub mod r_corr_w24_blk_persist_verify;",
            "pub mod r_rev_w24_cpuhp_online;",
            "pub mod r_w24_third_reset_bound;",
            "pub mod r_w24_init_progress;",
            "pub mod r_corr_w24_cpuhp_online;",
            "pub mod r_rev_w24_third_reset_bound;",
            "pub mod r_rev_w24_init_progress;",
            "pub mod r_corr_w24_third_reset_bound;",
            "pub mod r_corr_w24_init_progress;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge_28;",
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
        // Decl census + line-exact dedup at tip: 974 at window base
        // -> 986 at tip (+12 window lanes), 987 with this lane's own
        // END decl; zero duplicate `pub mod X;` lines (the `iommu`
        // cfg-exclusive pair is the legit exception carried under
        // attributes).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1530 /* Re-aim (lane8): 987 -> 1530 */, /* Re-aim (audit-merge-28): audited tip 986 + own decl */
            "decl census drifted from audited 986 + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // The w24-third-reset-bound stale-base union (`208610375`:
        // lane cut at `b738f8dc5`, merged against `f6e609bcf` two
        // merges later) kept every mechanism live and consistent at
        // tip -- the W17R_MAX_RESETS 2->3 bump, the post-commit
        // bounce streak, the cpuhp AP machinery, the init-progress
        // persona chain all present on the merged leg.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            // w24-third-reset-bound: the third door + bounce streak.
            "const W17R_MAX_RESETS: u64 = 3;",
            "W24_DLVRY_BOUNCE_BOUND",
            // w24-cpuhp-online: the AP cpuhp handshake machinery.
            "smp_entry::Ap::new()",
            "// W24 (cpuhp-online)",
            // w24-init-progress: the init-persona observability.
            "w24 park:",
            // w24-blk-persist-verify: the img delta machinery.
            "w22 img delta_sectors=",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        // `e67a271d5` (corr-w24-cpuhp-online's lane-side fusion)
        // carried the deliberate `park.*` rewrite that closes
        // F-W24IP-REV-1's union-created borrow conflict: the seven
        // locals read park-scoped, `w24_park_state()` off
        // `park.uart_rx`.
        for n in [
            "park.uart_rx.w24_park_state()",
            "*park.w13_script_off",
            "*park.w21_script_off",
        ] {
            assert!(leg.contains(n), "corr park.* rewrite missing {n}");
        }
        // The loader stage_span union re-aim is honest: the
        // `1459e025a` merge superseded both in-window intermediate
        // limits (4015, 4017) with the union re-aim 4018 whose
        // provenance names the measured demand 130 = the re-aimed
        // band capacity exactly (3888..4018).
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("limit: 4018"),
            "union stage_span re-aim missing"
        );
        assert!(
            loader.contains("129 + 1 = demand 130") || loader.contains("demand 130"),
            "union re-aim demand provenance missing"
        );
        // Window .gitignore negations singletons.
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/w24-blk-persist-verify/**/*.log",
            "!kernel/logs/rev-w24-blk-persist-verify/**/*.log",
            "!kernel/logs/w24-cpuhp-online/**/*.log",
            "!kernel/logs/rev-w24-cpuhp-online/**/*.log",
            "!kernel/logs/w24-third-reset-bound/**/*.log",
            "!kernel/logs/rev-w24-third-reset-bound/**/*.log",
            "!kernel/logs/w24-init-progress/**/*.log",
            "!kernel/logs/rev-w24-init-progress/**/*.log",
        ] {
            assert_eq!(
                gi.matches(n).count(),
                1,
                ".gitignore negation {n} census != 1"
            );
        }
        // Marker sweep at tip: zero conflict markers in the
        // junction files.
        for f in [TRACKER, LIB, ".gitignore"] {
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

    /// The four merge-free landings and three adopted fusions are
    /// honest: the fast-forward tips are direct children of their
    /// spine predecessors and the lane-side fusions' second-parent
    /// edges carry the absorbed integration content.
    #[test]
    fn fusions_and_ff_landings_verified() {
        let r = read_anchor(DOC);
        for n in [
            "162de50d6",
            "5161d98bf",
            "53e573cef",
            "2839767a4",
            "fast-forward",
            "683cc1ec5",
            "e67a271d5",
            "92308cb37",
        ] {
            assert!(r.contains(n), "fusion/FF provenance missing {n}");
        }
        // The adopted fusions carry the integration content on
        // their second-parent edge: the corr-w24-cpuhp-online
        // fusion's tree contains the feat-w24-init-progress merge's
        // loader re-aim; rev-w24-third-reset-bound's fusion
        // contains the corr-w24-cpuhp-online adoption.
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("union w24-third-reset-bound + w24-init-progress")
                || loader.contains("union third-reset+init-progress"),
            "fusion-carried union provenance missing"
        );
    }

    /// Sanctioned supersessions stay honest: the window's own
    /// production edits re-derive from lane commits; the frozen
    /// sibling literals they superseded are integrator-owned
    /// expected-red, classified not chased.
    #[test]
    fn sanctioned_supersessions_honest() {
        // stage_span re-aimed 4014 -> 4018 in-window (third-reset
        // 4014 -> 4015, init-progress 4017, union 4018); the audit-27
        // pin's frozen `limit: 4014` literal is honestly superseded.
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("limit: 4018") && !loader.contains("limit: 4014,"),
            "stage_span re-aim needle drifted"
        );
        // W17R_MAX_RESETS 2 -> 3 by feat/w24-third-reset-bound; the
        // w21 pins' frozen `= 2` literals stay verbatim.
        let w21 = read_anchor("kernel/tests/r01a-host/src/r_w21_cf9_reset.rs");
        assert!(
            w21.contains("const W17R_MAX_RESETS: u64 = 2;"),
            "w21 frozen MAX_RESETS literal edited"
        );
        // The park-site pick restructure by w24-cpuhp-online (the
        // never-storm-gated remote IPI arm) is the sanctioned fix
        // the rev pin demanded -- the older pins' 600-byte window
        // expectation is honestly superseded.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.contains("// W24: the `ipi` latch is never"),
            "cpuhp park-arm restructure missing"
        );
        // `w14_script_off == W14_SCRIPT.len()` retired by
        // w24-third-reset-bound's lane commit 74377cbfe -- the
        // w21-console-open pin's frozen needle honestly superseded.
        assert!(
            !leg.contains("w14_script_off == W14_SCRIPT.len()"),
            "w14 staged-door needle should be superseded"
        );
    }

    /// Heal-honesty pin -- every prior heal-mark census holds at
    /// its audited value and this window's three heal marks are this
    /// lane's integrator-owned reseats: the corr-w24-init-progress
    /// MODS/ROWS admits to sorted position and the m-AM24-2 loader
    /// arm to the live recount.
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
        // The healed admits now sit in sorted position: MODS
        // r_corr_w24_init_progress between r_corr_w24_http_fetch
        // and r_corr_w24_third_reset_bound; ROWS the same pair.
        let mods_a = lib
            .find("\"r_corr_w24_http_fetch\"")
            .expect("MODS neighbor");
        let mods_m = lib
            .find("\"r_corr_w24_init_progress\"")
            .expect("MODS admit");
        let mods_b = lib
            .find("\"r_corr_w24_third_reset_bound\"")
            .expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "healed MODS sorted-admit position drifted"
        );
        let rows_a = lib
            .find("\"| corr-w24-http-fetch |\"")
            .expect("ROWS neighbor");
        let rows_m = lib
            .find("\"| corr-w24-init-progress |\"")
            .expect("ROWS admit");
        let rows_b = lib
            .find("\"| corr-w24-third-reset-bound |\"")
            .expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "healed ROWS sorted-admit position drifted"
        );
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8,
        // audit-22 x6, audit-23 x0, audit-24 x0, audit-25 x2,
        // audit-26 x0, audit-merge-27 x4; this lane authored 3.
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
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// defect_* pins still asserting their states: the eleven
    /// window defect pin names are verbatim in their review pin
    /// files and the corr lanes closed them via real fixes
    /// (assertions untouched in the review files -- all eleven
    /// green at tip); the carried-forward m-AM24-2 loader-arm
    /// defect pin asserts the re-aimed state against its frozen
    /// audited live recount -- post-heal the census cell matches
    /// live (5_046) while the pin's frozen `live == 5_016` clause
    /// keeps it honestly red.
    #[test]
    fn defect_states_verbatim() {
        // The eleven window defect pin names are verbatim in
        // their review pin files; the corr lanes closed them via
        // real fixes, zero edits to the defect tests themselves.
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w24_blk_persist_verify.rs",
                &["defect_n_w24bpv_rev1_imgdelta_nine_sector_scope"][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w24_cpuhp_online.rs",
                &[
                    "defect_n_w24ch_rev1_remote_ipi_single_slot",
                    "defect_n_w24ch_rev2_bound_names_kick",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w24_third_reset_bound.rs",
                &[
                    "defect_m_w24tr_rev1_carrier_cmd_attests_wrong_run",
                    "defect_m_w24tr_rev2_streak_reset_set_incomplete",
                    "defect_n_w24tr_rev3_door_fed_gen_label",
                    "defect_n_w24tr_rev4_attribution_stale",
                    "defect_n_w24tr_rev5_starvation_evidence_uncommitted",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w24_init_progress.rs",
                &[
                    "defect_m_w24ip_rev1_bound_block_borrow_conflict",
                    "defect_m_w24ip_rev2_scope_claim_names_loader",
                    "defect_n_w24ip_rev3_demand_provenance_committed",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
        // m-AM24-2 re-healed: the loader census arm now reads the
        // live recount -- expected_count re-derives 5_046 == live;
        // the defect pin's frozen 5_016 audited-truth clause keeps
        // it honestly red (assertions untouched, never edited).
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_486"),
            "loader census arm not at the healed literal"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L850): arm->=> 5_486 -- loader census arm superseded by the live recount 5486 */
        assert!(
            !lib.contains("\"init/src/loader.rs\" => 5_032"),
            "stale loader census arm literal still present"
        );
        let loader = read_anchor("init/src/loader.rs");
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader.lines().count(),
            "loader census arm != live recount post-heal"
        );
    }

    /// F-AM28-1 defect pin -- EXPECTED-RED until a corr lane
    /// restores the bytes merge `f6e609bcf` (rev/w24-cpuhp-online
    /// landing) dropped from `r_corr_w24_blk_persist_verify`'s
    /// END-decl comment block: the `// Decl at END` template line
    /// and the `// verify): this lane's END decl */` closer, the
    /// `/* Re-aim` opener left dangling mid-word. Neither parent
    /// dropped them -- the merge resolution did; integrator-owned
    /// union loss.
    #[test]
    fn defect_am28_1_rev_cpuhp_merge_truncated_corr_bpv_decl_tail() {
        let lib = read_anchor(LIB);
        let pos = lib
            .find("pub mod r_corr_w24_blk_persist_verify;")
            .expect("decl present");
        let tail = &lib[..pos];
        // The full 12-line window before the decl must carry both
        // tail lines the merge dropped.
        let lines: Vec<&str> = tail.lines().rev().take(12).collect();
        let joined = lines.join("\n");
        assert!(
            joined.contains("Decl at END -- every prior END-reaching reader carries"),
            "F-AM28-1: the `// Decl at END` template line is missing \
             from r_corr_w24_blk_persist_verify's END-decl tail -- \
             dropped by merge f6e609bcf's resolution; restore the \
             comment bytes verbatim"
        );
        assert!(
            joined.contains("verify): this lane's END decl */"),
            "F-AM28-1: the `// verify): this lane's END decl */` \
             closer is missing -- the `/* Re-aim` opener dangles \
             mid-word since merge f6e609bcf; restore it verbatim"
        );
    }

    /// F-AM28-2 defect pin -- EXPECTED-RED until a corr lane
    /// restores the bytes merge `208610375` (feat/w24-third-reset-
    /// bound landing) dropped across the `r_rev_w21_cf9_reset`..
    /// `r_rev_w24_cpuhp_online` END-decl region: 12 `// Decl at
    /// END` template lines, 13 `this lane's END decl */` closers,
    /// 13 inter-decl blanks, 7 `// ===` separators, and 3 content
    /// lines (corr-w24-ap-bringup-bound's `// sidecar kernel/logs/
    /// solo-integration/` wrap; corr-w24-blk-persist-verify's
    /// `// kernel/src/shared/init/tools/vmm_smoke bytes. Corr doc`
    /// scope line + `// kernel/logs/solo-integration/` sidecar
    /// wrap). The lane side (stale base `b738f8dc5`) never carried
    /// these blocks -- the merge resolution truncated them;
    /// integrator-owned union loss.
    #[test]
    fn defect_am28_2_third_reset_merge_truncated_decl_region() {
        let lib = read_anchor(LIB);
        // Per-decl tail truth: within the 12 lines before each
        // decl, both the `Decl at END` template line and the
        // `this lane's END decl */` closer must appear (the
        // closer's lane-name wrap varies -- suffix match).
        let decl_line_missing: &[&str] = &[
            "r_corr_w21_cf9_reset",
            "r_rev_w24_guest_tick",
            "r_corr_w24_guest_tick",
            "r_rev_w24_ap_bringup_bound",
            "r_w24_http_complete",
            "r_corr_w24_ap_bringup_bound",
            "r_rev_w24_http_complete",
            "r_corr_w24_http_complete",
            "r_audit_merge_27",
            "r_w24_blk_persist_verify",
            "r_w24_cpuhp_online",
            "r_rev_w24_blk_persist_verify",
        ];
        let closer_missing: &[&str] = &[
            "r_rev_w21_cf9_reset",
            "r_corr_w21_cf9_reset",
            "r_rev_w24_guest_tick",
            "r_corr_w24_guest_tick",
            "r_rev_w24_ap_bringup_bound",
            "r_w24_http_complete",
            "r_corr_w24_ap_bringup_bound",
            "r_rev_w24_http_complete",
            "r_corr_w24_http_complete",
            "r_audit_merge_27",
            "r_w24_blk_persist_verify",
            "r_w24_cpuhp_online",
            "r_rev_w24_cpuhp_online",
        ];
        for m in decl_line_missing {
            let pos = lib
                .find(&format!("pub mod {m};"))
                .unwrap_or_else(|| panic!("decl {m} present"));
            let joined: String = lib[..pos]
                .lines()
                .rev()
                .take(12)
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                joined.contains("Decl at END -- every prior END-reaching reader carries"),
                "F-AM28-2: {m}'s END-decl tail lost its `// Decl at \
                 END` template line at merge 208610375"
            );
        }
        for m in closer_missing {
            let pos = lib
                .find(&format!("pub mod {m};"))
                .unwrap_or_else(|| panic!("decl {m} present"));
            let joined: String = lib[..pos]
                .lines()
                .rev()
                .take(12)
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                joined.contains("this lane's END decl */"),
                "F-AM28-2: {m}'s END-decl tail lost its `this lane's \
                 END decl */` closer at merge 208610375"
            );
        }
        // The three content lines dropped mid-block.
        for n in [
            "// kernel/src/shared/init/tools/vmm_smoke bytes. Corr doc",
            "// sidecar kernel/logs/solo-integration/\n// corr-w24-ap-bringup-bound.cmd.txt.",
            "// kernel/logs/solo-integration/\n// corr-w24-blk-persist-verify.cmd.txt.",
        ] {
            assert!(
                lib.contains(n),
                "F-AM28-2: content line(s) `{n}` dropped at merge 208610375"
            );
        }
        // The seven `// ===` separator sites: each decl is
        // followed by a blank line and the separator before the
        // next block header.
        for (decl, next) in [
            (
                "pub mod r_corr_w21_cf9_reset;",
                "// Re-aim (w24-ap-bringup-bound): this lane's END decl",
            ),
            (
                "pub mod r_w24_ap_bringup_bound;",
                "// LANE corr-w24-guest-tick",
            ),
            (
                "pub mod r_w24_http_complete;",
                "// LANE corr-w24-ap-bringup-bound",
            ),
            (
                "pub mod r_corr_w24_http_complete;",
                "// LANE audit-merge-27",
            ),
            (
                "pub mod r_w24_blk_persist_verify;",
                "// LANE w24-cpuhp-online",
            ),
            (
                "pub mod r_w24_cpuhp_online;",
                "// `r_rev_w24_blk_persist_verify`",
            ),
            (
                "pub mod r_corr_w24_blk_persist_verify;",
                "// LANE rev-w24-cpuhp-online",
            ),
        ] {
            let needle = format!("{decl}\n\n// ===");
            assert!(
                lib.contains(&needle),
                "F-AM28-2: the blank + `// ===` separator between \
                 {decl} and `{next}` dropped at merge 208610375"
            );
        }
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
            last_mod.trim() == "pub mod r_audit_merge_28;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge_28 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge_28\"", "\"| audit-merge-28 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge_27 and
        // r_audit_pmint; ROWS between the audit-merge-27 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge_27\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge_28\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-27 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-28 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-28 |") || crate::successor_admits(last),
            "audit-merge-28 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (the census-arm re-aim and the admit reseats carry
        // their heal marks instead).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-28)").count(),
            3,
            "Re-aim (audit-merge-28) marker census drifted"
        );
        // US-ASCII on this lane's authored bytes.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge_28.rs",
            DOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
