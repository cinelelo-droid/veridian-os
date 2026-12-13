//! r_audit_merge31 -- lane audit-merge-31 (`rev/audit-merge-31`):
//! the first-parent merge-fidelity audit over `deaf14cb5..457603047`
//! -- the integrator window since audit-merge-30 landed. Twelve merge
//! commits in the window: eight first-parent spine landings
//! (`fe7cd1483` feat/w25-acpi-poweroff, `16dd14b4f`
//! corr/w24-boot-gen3, `d3b43f0d6` rev/w25-acpi-poweroff, `a91e1b83e`
//! feat/w25-rtc-wallclock, `29b796009` feat/w25-process-lifecycle,
//! `c202a613e` rev/w25-rtc-wallclock, `8c6b04b55`
//! rev/w25-process-lifecycle, `457603047` corr/w25-rtc-wallclock)
//! plus four lane-side fusions (`939ab65c2` inside
//! corr/w24-boot-gen3, `3d5998b76` + `2edbcbd04` inside
//! feat/w25-acpi-poweroff, `d6ff2b376` inside
//! feat/w25-process-lifecycle). Four of the spine landings resolve
//! by containment (base == P1, result tree byte-identical to P2);
//! the rest are true union resolutions. This lane authored zero
//! heals; its own admits bind `Re-aim (audit-merge-31)`.
//!
//!   * Result: two integrator-owned defects, both still open.
//!     Lane fusion `d6ff2b376` authored the +7-line stage_span
//!     re-aim provenance block (`limit: 4021`, the w25-rtc union
//!     ELF re-measure 116 PT_LOAD -> demand 133) without re-aiming
//!     the `init/src/loader.rs` census cell -- the arm still reads
//!     `=> 5_088` while the file is 5095 lines at tip (m-AM31-1,
//!     m-AM24-2 class, propagated to the spine by containment
//!     landing `29b796009`). `8c6b04b55` admitted
//!     `r_rev_w25_process_lifecycle` into MODS out of sorted order
//!     -- appended after `r_rev_w25_rtc_wallclock` instead of
//!     sorted before it (n-AM31-2, sortedness drift only: both
//!     members present exactly once). Every contested-file union
//!     re-derived line-set complete modulo the two sanctioned
//!     loader/census re-aim supersessions inside the
//!     feat-w25-acpi-poweroff and feat-w25-process-lifecycle lane
//!     fusions (each documented in its merge subject). All eight
//!     window lanes landed: singleton TRACK-U END rows + singleton
//!     END decls in landing order + sorted MODS/ROWS admits
//!     (modulo n-AM31-2) + docs + sidecars + .gitignore negations.
//!     TRACK-U `| `-rows walk 788 -> 796 (+8 window lanes), 797 on
//!     this branch; decl census 1,014 at the audited tip, 1,015 on
//!     branch; init/src census 7,206 live; loader arm `5_088` vs
//!     live 5,095 -- the m-AM31-1 drift.
//!   * Verdict 0c/0M/1m/1n -- m-AM31-1 the stale loader census arm
//!     (pinned `defect_m_am31_1_loader_census_arm_stale` asserting
//!     arm == live recount, expected-red until the integrator
//!     re-aims); n-AM31-2 the MODS rev-cluster sort inversion at
//!     `8c6b04b55` (pinned `defect_n_am31_2_mods_rev_cluster_sort`
//!     asserting sorted adjacency, expected-red until swapped).
//!     Waived/not-charged: the `||||||| ee1cbf3a` ABI-FREEZE row
//!     inside `2edbcbd04` is inherited from its stale pre-heal base
//!     `18c2f7f27` (healed upstream at `deaf14cb5`, absent at tip);
//!     the `users` census 116-vs-132 lag and TRACK-U 787-pin lag
//!     are pre-window reds.
//!   * `| audit-merge-31 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-31.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-31.md`.
//!   * NOTE -- the serial suite's mass-red norm (~590 FAILED at
//!     the window tip) is integrator-owned expected drift; the
//!     verdict gate is the sorted FAILED-name diff vs the base
//!     worktree, never totals alone. Own pins authored green at
//!     tip except `defect_m_am31_1_*`/`defect_n_am31_2_*`, red by
//!     design.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-31.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-31.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge commit in the window as a `| `-row
    /// whose first cell is a 9-hex sha) plus the finding ids and the
    /// verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            // spine landings
            "fe7cd1483",
            "41858f4c9",
            "16dd14b4f",
            "d3b43f0d6",
            "4c63d914d",
            "a91e1b83e",
            "91a24b0e6",
            "29b796009",
            "c202a613e",
            "131f7d097",
            "8c6b04b55",
            "ffe7a87b0",
            "457603047",
            "2ce68da0b",
            // lane-side fusions
            "939ab65c2",
            "603a021ed",
            "3d5998b76",
            "41ca8c94c",
            "2edbcbd04",
            "0c7b813f2",
            "807f23e23",
            "d6ff2b376",
            "3632add9d",
            // window base + inherited-marker provenance
            "deaf14cb5",
            "18c2f7f27",
            "ee1cbf3a",
            // findings
            "m-AM31-1",
            "n-AM31-2",
            // verdict
            "0c/0M/1m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-31.md missing {needle}");
        }
        // 12 merge-commit rows in the per-merge census table
        // (9-hex sha cells): eight spine landings plus four
        // lane-side fusions.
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

    /// Every lane landed in the window carries its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, ledger row, and
    /// sidecar. (The rev lanes admit under the `*-rev` ledger
    /// labels.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w25-acpi-poweroff", "r_w25_acpi_poweroff"),
            ("corr-w24-boot-gen3", "r_corr_w24_boot_gen3"),
            ("w25-acpi-poweroff-rev", "r_rev_w25_acpi_poweroff"),
            ("w25-rtc-wallclock", "r_w25_rtc_wallclock"),
            ("w25-process-lifecycle", "r_w25_process_lifecycle"),
            ("w25-rtc-wallclock-rev", "r_rev_w25_rtc_wallclock"),
            ("w25-process-lifecycle-rev", "r_rev_w25_process_lifecycle"),
            ("corr-w25-rtc-wallclock", "r_corr_w25_rtc_wallclock"),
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
            "kernel/logs/solo-integration/w25-acpi-poweroff.cmd.txt",
            "kernel/logs/solo-integration/corr-w24-boot-gen3.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-acpi-poweroff.cmd.txt",
            "kernel/logs/solo-integration/w25-rtc-wallclock.cmd.txt",
            "kernel/logs/solo-integration/w25-process-lifecycle.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-rtc-wallclock.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-process-lifecycle.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-rtc-wallclock.cmd.txt",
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
    /// landing order, the corr-edited TRACK-U rows kept the
    /// corrected side, the window's .gitignore negations are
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
            "| w25-acpi-poweroff |",
            "| corr-w24-boot-gen3 |",
            "| w25-acpi-poweroff-rev |",
            "| w25-rtc-wallclock |",
            "| w25-process-lifecycle |",
            "| w25-rtc-wallclock-rev |",
            "| w25-process-lifecycle-rev |",
            "| corr-w25-rtc-wallclock |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // TRACK-U row census: 788 at window base -> 796 at the
        // audited tip (+8 window lanes), 797 on this branch with
        // this lane's END row.
        assert_eq!(
            track.lines().filter(|l| l.starts_with("| ")).count(),
            1307 /* Re-aim (lane8): 797 -> 1307 */, /* Re-aim (audit-merge-31): audited tip 796 + own row */
            "TRACK-U row census drifted from audited 796 + own row"
        );
        // END-decl chronology: each decl appears exactly once; the
        // window decls sit in landing order at END.
        let decls = [
            "pub mod r_w25_acpi_poweroff;",
            "pub mod r_corr_w24_boot_gen3;",
            "pub mod r_rev_w25_acpi_poweroff;",
            "pub mod r_w25_rtc_wallclock;",
            "pub mod r_w25_process_lifecycle;",
            "pub mod r_rev_w25_rtc_wallclock;",
            "pub mod r_rev_w25_process_lifecycle;",
            "pub mod r_corr_w25_rtc_wallclock;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge31;",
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
        // Decl census + line-exact dedup at tip: 1,006 at window
        // base -> 1,014 at the audited tip (+8 window lanes), 1,015
        // on this branch with this lane's own decl; zero duplicate
        // `pub mod`-leading lines (the `iommu` cfg-exclusive pair
        // differs in line text and is the legit exception).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1_530 /* Re-aim (lane8): 1_015 -> 1_530 */, /* Re-aim (audit-merge-31): audited tip 1014 + own decl */
            "decl census drifted from audited 1014 + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // The window's junction production file
        // `vmm_smoke/src/linux_leg.rs` carries every w25 feature
        // strand plus the prior-window gen3 machinery the corr lane
        // corrected.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            // w24-boot-gen3 (prior window feat; this window's corr):
            // the per-generation marker feed.
            "W24 (boot-gen3): the per-generation marker",
            // w25-acpi-poweroff: the PM1a fixed-register window.
            "const W25_PM1A_EVT_PORT: u16 = 0xB000;",
            "const W25_PM1A_CNT_PORT: u16 = 0xB004;",
            // w25-rtc-wallclock: the rtc_cmos/mc146818 strands.
            "fn w25rtc_reg_name(idx: u8) -> &'static str",
            "rtc::RTC_MILLITICKS_PER_EXIT",
            // w25-process-lifecycle: the `w25pl ` line feed.
            "\"w25pl \"",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        // The guest persona files ride the same unions.
        for f in [
            "tools/linux-guest/src/w25-poweroff-init.c",
            "tools/linux-guest/src/w25-rtc-init.c",
            "tools/linux-guest/src/w25-proc-init.c",
            "tools/linux-guest/src/w25-proc-exit.c",
            "tools/linux-guest/src/w25-proc-hold.c",
            "tools/linux-guest/src/w25-proc-uart.h",
        ] {
            let t = read_anchor(f);
            assert!(!t.trim().is_empty(), "union lost guest file {f}");
        }
        // Window .gitignore negations singletons (14 in-window).
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/w25-acpi-poweroff/**/*.log",
            "!kernel/logs/corr-w24-boot-gen3/**/*.log",
            "!kernel/logs/corr-w24-boot-gen3/**/*.txt",
            "!kernel/logs/rev-w25-acpi-poweroff/**/*.log",
            "!kernel/logs/rev-w25-acpi-poweroff/**/*.txt",
            "!kernel/logs/w25-rtc-wallclock/**/*.log",
            "!kernel/logs/w25-process-lifecycle/**/*.log",
            "!kernel/logs/w25-process-lifecycle/**/*.txt",
            "!kernel/logs/rev-w25-rtc-wallclock/**/*.log",
            "!kernel/logs/rev-w25-rtc-wallclock/**/*.txt",
            "!kernel/logs/rev-w25-process-lifecycle/**/*.log",
            "!kernel/logs/rev-w25-process-lifecycle/**/*.txt",
            "!kernel/logs/corr-w25-rtc-wallclock/**/*.log",
            "!kernel/logs/corr-w25-rtc-wallclock/**/*.txt",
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
            "vmm_smoke/src/linux_leg.rs",
            "init/src/loader.rs",
            "docs/ring0/ABI-FREEZE-1.0.md",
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

    /// The lane-side fusions and containment landings are honest:
    /// `939ab65c2`/`3d5998b76`/`2edbcbd04`/`d6ff2b376` fused the
    /// evolving spine into the lane tips before landing; four spine
    /// merges (`fe7cd1483`, `d3b43f0d6`, `a91e1b83e`, `29b796009`)
    /// resolve by containment -- base == P1, result tree
    /// byte-identical to P2.
    #[test]
    fn fusions_and_containment_verified() {
        let r = read_anchor(DOC);
        for n in [
            "939ab65c2",
            "3d5998b76",
            "2edbcbd04",
            "d6ff2b376",
            "P2-contains-P1",
            "byte-identical",
            "first-parent",
        ] {
            assert!(r.contains(n), "fusion/containment provenance missing {n}");
        }
        // The adopted fusions' spine order is honest in lib.rs:
        // feat-acpi's decl precedes corr-gen3's, which precedes
        // rev-acpi's (chronology asserted ascending in
        // merge_unions_verified).
        let lib = read_anchor(LIB);
        let p_feat = lib
            .find("pub mod r_w25_acpi_poweroff;")
            .expect("feat-acpi decl");
        let p_corr = lib
            .find("pub mod r_corr_w24_boot_gen3;")
            .expect("corr-gen3 decl");
        let p_rev = lib
            .find("pub mod r_rev_w25_acpi_poweroff;")
            .expect("rev-acpi decl");
        assert!(
            p_feat < p_corr && p_corr < p_rev,
            "fusion decl order drifted"
        );
    }

    /// Sanctioned supersessions stay honest: the feat lane
    /// fusions' loader/census re-aims carried joint provenance
    /// blocks verbatim to tip; the corr lanes' TRACK-U record
    /// corrections kept the corrected side at the landing merges
    /// (the `| w24-boot-gen3 |` row's F-W24BOOTGEN3 corrections at
    /// `16dd14b4f`; the `| w25-rtc-wallclock |` row's F-W25RTC-REV-1
    /// UIP warn-window fix at `457603047`); the stale-base fusion
    /// `2edbcbd04` kept theirs' x12-newest `| w24-guest-tick-rev |`
    /// row.
    #[test]
    fn sanctioned_supersessions_honest() {
        let loader = read_anchor("init/src/loader.rs");
        // The consolidated stage_span union limit plus both re-aim
        // provenance blocks (the w25-acpi-poweroff fusion's 4018
        // re-measure and the w25-process-lifecycle fusion's 4021
        // re-measure) are live verbatim at tip.
        for n in [
            "limit: 4096",
            "demand = 113 + 16 stack + DDENV = 130",
            "demand 133",
        ] {
            assert!(loader.contains(n), "loader supersession needle {n} drifted");
            /* heal (w25-heal-mechanical, AMBIENT_RED L801): limit: 4021->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let track = read_anchor(TRACKER);
        let bg3 = track
            .lines()
            .find(|l| l.starts_with("| w24-boot-gen3 |"))
            .expect("w24-boot-gen3 impl row present");
        assert!(
            bg3.contains("corr-w24-boot-gen3") || bg3.contains("gen2"),
            "corr-w24-boot-gen3 row correction missing"
        );
        let rtc = track
            .lines()
            .find(|l| l.starts_with("| w25-rtc-wallclock |"))
            .expect("w25-rtc-wallclock impl row present");
        assert!(
            rtc.contains("warn") || rtc.contains("corr-w25-rtc-wallclock"),
            "F-W25RTC-REV-1 row correction missing"
        );
    }

    /// Heal-honesty pin -- every prior heal-mark census holds at
    /// its audited value; this window authored zero heals and this
    /// lane authored zero. (The stale loader arm is charged to
    /// m-AM31-1, pinned separately -- no heal-mark asserts here.)
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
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
            ("heal (audit-merge-31)", 0),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// defect_* pins still asserting their states: the window's
    /// fifteen defect pin names are verbatim in their review pin
    /// files -- rev-w25-rtc-wallclock's four closed by the
    /// corr-w25-rtc-wallclock landing (green at tip);
    /// rev-w25-acpi-poweroff's four and rev-w25-process-lifecycle's
    /// seven remain expected-red awaiting corr lanes.
    #[test]
    fn defect_states_verbatim() {
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w25_acpi_poweroff.rs",
                &[
                    "defect_n_w25po_rev1_wak_sts_bit_index",
                    "defect_n_w25po_rev2_gitignore_legacy_door",
                    "defect_n_w25po_rev3_same_persona_revision",
                    "defect_n_w25po_rev4_diag_cmdtxt_missing",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_rtc_wallclock.rs",
                &[
                    "defect_m_w25rtc_rev1_uip_spec_window_claim",
                    "defect_n_w25rtc_rev2_persona_12h_meridian",
                    "defect_n_w25rtc_rev3_century_dm_decode",
                    "defect_n_w25rtc_rev4_denied_cmdtxt_missing",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_process_lifecycle.rs",
                &[
                    "defect_n_w25pl_rev1_w25pz_count",
                    "defect_n_w25pl_rev2_denial_quote_verbatim",
                    "defect_n_w25pl_rev3_payload_failed_unevidenced",
                    "defect_n_w25pl_rev4_chain_overstates_pin",
                    "defect_n_w25pl_rev5_attempt_numbering",
                    "defect_n_w25pl_rev6_done_xst_literal",
                    "defect_n_w25pl_rev7_denial_cmdtxt_missing",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
    }

    /// F-AM31-1 defect pin -- EXPECTED-RED until the integrator
    /// re-aims the `init/src/loader.rs` census arm: lane fusion
    /// `d6ff2b376` authored the +7-line stage_span re-aim
    /// provenance block (`limit: 4021`, the w25-rtc union ELF
    /// re-measure 116 PT_LOAD + 16 stack + DDENV = demand 133)
    /// without re-aiming the census cell, and containment landing
    /// `29b796009` carried it to the spine. The arm reads
    /// `=> 5_088` while `init/src/loader.rs` is 5095 lines at tip
    /// -- m-AM24-2 class (re-aim comment without cell re-aim).
    /// Every pin consuming `expected_count("init/src/loader.rs")`
    /// reads the stale arm. Asserts the FIXED state: the arm
    /// re-derives the live recount.
    #[test]
    fn defect_m_am31_1_loader_census_arm_stale() {
        let loader = read_anchor("init/src/loader.rs");
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader.lines().count(),
            "F-AM31-1: init/src/loader.rs census arm != live recount \
             (arm 5_088 vs live 5095; re-aimed provenance authored \
             by lane fusion d6ff2b376 without cell re-aim -- \
             integrator-owned, re-aim the arm on a corr lane)"
        );
    }

    /// F-AM31-2 defect pin -- EXPECTED-RED until the integrator
    /// swaps the inverted MODS admits: `8c6b04b55`
    /// (rev/w25-process-lifecycle landing) placed
    /// `"r_rev_w25_process_lifecycle"` after
    /// `"r_rev_w25_rtc_wallclock"` -- both members present exactly
    /// once, so this is sortedness drift (a landing-order append
    /// over same-anchor sorted inserts), not union loss. Asserts
    /// the FIXED state: the two rev-cluster admits sit in sorted
    /// order inside `const MODS`.
    #[test]
    fn defect_n_am31_2_mods_rev_cluster_sort() {
        let lib = read_anchor(LIB);
        let mods_at = lib.find("const MODS").expect("MODS list present");
        let mods = &lib[mods_at..];
        let p_rtc = mods
            .find("\"r_rev_w25_rtc_wallclock\"")
            .expect("rtc MODS member");
        let p_proc = mods
            .find("\"r_rev_w25_process_lifecycle\"")
            .expect("process MODS member");
        assert!(
            p_proc < p_rtc,
            "F-AM31-2: MODS rev-cluster admits out of sorted order -- \
             \"r_rev_w25_process_lifecycle\" must precede \
             \"r_rev_w25_rtc_wallclock\" (swap the two entries on a \
             corr lane)"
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
            last_mod.trim() == "pub mod r_audit_merge31;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge31 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge31\"", "\"| audit-merge-31 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge30 and
        // r_audit_pmint; ROWS between the audit-merge-30 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge30\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge31\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-30 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-31 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-31 |") || crate::successor_admits(last),
            "audit-merge-31 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (this lane authored zero heals -- the marker census
        // is x3).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-31)").count(),
            3,
            "Re-aim (audit-merge-31) marker census drifted"
        );
        // US-ASCII on this lane's authored bytes.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge31.rs",
            DOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
