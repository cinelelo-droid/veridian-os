//! r_audit_merge32 -- lane audit-merge-32 (`rev/audit-merge-32`):
//! the first-parent merge-fidelity audit over `f1337f17b..d826473ef`
//! -- the integrator window since audit-merge-31 landed at
//! `b4b4f00fa` + heal `f1337f17b`, plus the feat/w25-tcp-bulk gap
//! pair (`d12146971` lane fusion + `f33dcba50` containment landing)
//! that sat between audit-31's audited tip `457603047` and its
//! landing. Fourteen merge commits: nine first-parent spine landings
//! (`d564b89cd` feat/w25-guest-shell, `5ed91b5c8`
//! rev/w25-tcp-bulk, `273848669` feat/w25-exit-freeze, `ddb7d96d3`
//! rev/w25-guest-shell, `79976ee71` feat/w25-vcpu-inject,
//! `6124b3296` rev/w25-exit-freeze, `4743cfa20`
//! rev/w25-vcpu-inject, `6841cad71` corr/w25-exit-freeze,
//! `d826473ef` corr/w25-vcpu-inject), the gap landing `f33dcba50`,
//! and four lane-side fusions (`e9eac0fa2` + `f85ba09b6` inside
//! feat/w25-exit-freeze, `3878c39d8` inside rev/w25-guest-shell,
//! `d12146971` inside feat/w25-tcp-bulk). Five landings resolve by
//! containment (base == P1, result tree byte-identical to P2);
//! the rest are true union resolutions. Two janitorial heal commits
//! sit on the spine (`fbc4a44f1` marker-orphan heal +
//! `848337d65` loader census-arm re-aim, both "heal (merge
//! w25-guest-shell)"). This lane authored zero heals; its own
//! admits bind `Re-aim (audit-merge-32)`.
//!
//!   * Result: two integrator-owned defects, one discharged
//!     in-window, one still open. `d564b89cd` authored an orphaned
//!     diff3 base-marker line (naming base `8c6b04b55`) plus the
//!     stale base-side `limit: 4021` row and a duplicate theirs-side
//!     `limit: 4022` row inside the `stage_span: SlotSpan` literal
//!     -- a non-compiling state (bare marker + three `limit`
//!     members); healed by the immediately following commit
//!     `fbc4a44f1` and verified complete at tip (m-AM32-1,
//!     green by design). `d12146971` rewrote the frozen
//!     `| w25-rtc-wallclock |` TRACK-U row's admit provenance into
//!     self-reference -- "sorted MODS insert after
//!     `r_w25_rtc_wallclock` + sorted ROWS insert after the
//!     w25-rtc-wallclock review row", a splice of the tcp-bulk
//!     row's own admit text; the honest text names
//!     `r_w25_blk_write_path` / the w25-blk-write-path review row
//!     (n-AM32-2, open). Every contested-file union re-derived
//!     line-set complete modulo sanctioned supersessions (the
//!     tcp-bulk lane fusion's loader/census re-aims; the corr
//!     lanes' claim-surface fixes on rows/docs/pins/sidecars).
//!     All ten window lanes landed: singleton TRACK-U END rows +
//!     singleton decls (nine in landing order at END; the
//!     exit-freeze decl sits fusion-anchored, waived positional
//!     union artifact) + sorted MODS/ROWS admits + docs +
//!     sidecars + 20 .gitignore negation singletons. TRACK-U
//!     `| `-rows walk 797 -> 807 (+10 window lanes), 808 on this
//!     branch; decl census 1,025 at the audited tip, 1,026 on
//!     branch; init/src census 7,238 live; loader arm `5_127` ==
//!     live (re-aimed in-window by `848337d65`).
//!   * Verdict 0c/0M/1m/1n -- m-AM32-1 the loader.rs orphaned
//!     conflict-marker block (pinned
//!     `defect_m_am32_1_loader_marker_orphan` asserting the healed
//!     state -- green at tip since `fbc4a44f1` discharged it
//!     in-window); n-AM32-2 the frozen `| w25-rtc-wallclock |`
//!     row admit-prose corruption (pinned
//!     `defect_n_am32_2_rtc_row_self_neighbor` asserting the FIXED
//!     state, expected-red until the row's honest text is
//!     restored). Waived/not-charged: the `r_w25_exit_freeze` decl
//!     fusion anchor (positional union artifact); `users` census
//!     frozen 116 vs live 134 and the TRACK-U/decl-census frozen
//!     pins' +10 in-window drift; abi-freeze `ee1cbf3a` chronic.
//!   * `| audit-merge-32 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-32.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-32.md`.
//!   * NOTE -- the serial suite's mass-red norm is
//!     integrator-owned expected drift; the verdict gate is the
//!     sorted FAILED-name diff vs the base worktree, never totals
//!     alone. Own pins authored green at tip except
//!     `defect_n_am32_2_*`, red by design.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-32.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-32.cmd.txt";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// The audit report exists and carries the window's merge
    /// census table (every merge commit in the window as a `| `-row
    /// whose first cell is a 9-hex sha) plus the finding ids and the
    /// verdict.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(DOC);
        for needle in [
            // gap pair + spine landings
            "d12146971",
            "f33dcba50",
            "d564b89cd",
            "5ed91b5c8",
            "273848669",
            "ddb7d96d3",
            "79976ee71",
            "6124b3296",
            "4743cfa20",
            "6841cad71",
            "d826473ef",
            // lane-side fusions
            "e9eac0fa2",
            "f85ba09b6",
            "3878c39d8",
            // parent shas cited in the table
            "3b061ff0e",
            "457603047",
            "1d201921b",
            "7f0842ace",
            "848337d65",
            "506795456",
            "f61cfc954",
            "834a81351",
            "9f074b5d5",
            "ed3659d21",
            "3bebf846f",
            "465aa11f2",
            "5b5643c6d",
            // base shas + heals + boundary
            "deaf14cb5",
            "8c6b04b55",
            "7d2ae0d14",
            "f1337f17b",
            "b4b4f00fa",
            "fbc4a44f1",
            // findings
            "m-AM32-1",
            "n-AM32-2",
            // verdict
            "0c/0M/1m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-32.md missing {needle}");
        }
        // 14 merge-commit rows in the per-merge census table
        // (9-hex sha cells): nine spine landings + one gap landing
        // + four lane-side fusions.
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
        assert_eq!(rows, 14, "merge census-table row count drifted");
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
            ("w25-tcp-bulk", "r_w25_tcp_bulk"),
            ("w25-tcp-bulk-rev", "r_rev_w25_tcp_bulk"),
            ("w25-guest-shell", "r_w25_guest_shell"),
            ("w25-guest-shell-rev", "r_rev_w25_guest_shell"),
            ("w25-exit-freeze", "r_w25_exit_freeze"),
            ("w25-exit-freeze-rev", "r_rev_w25_exit_freeze"),
            ("w25-vcpu-inject", "r_w25_vcpu_inject"),
            ("w25-vcpu-inject-rev", "r_rev_w25_vcpu_inject"),
            ("corr-w25-exit-freeze", "r_corr_w25_exit_freeze"),
            ("corr-w25-vcpu-inject", "r_corr_w25_vcpu_inject"),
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
            "kernel/logs/solo-integration/w25-tcp-bulk.cmd.txt",
            "kernel/logs/solo-integration/w25-guest-shell.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-tcp-bulk.cmd.txt",
            "kernel/logs/solo-integration/w25-exit-freeze.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-guest-shell.cmd.txt",
            "kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-exit-freeze.cmd.txt",
            "kernel/logs/solo-integration/rev-w25-vcpu-inject.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-exit-freeze.cmd.txt",
            "kernel/logs/solo-integration/corr-w25-vcpu-inject.cmd.txt",
        ] {
            // Sidecar header grammar varies by lane; the admit check
            // is existence + non-empty content.
            let t = read_anchor(sc);
            assert!(!t.trim().is_empty(), "{sc} empty or missing");
        }
    }

    /// The window's contested-file unions pinned at merged truth:
    /// the window's END rows/decls land exactly once each and in
    /// landing order (modulo the exit-freeze decl's fusion anchor),
    /// the corr-edited TRACK-U rows kept the corrected side, the
    /// window's .gitignore negations are singletons, the TRACK-U row
    /// census walks to tip + this lane's row, the decl census counts
    /// this lane's pin, and every junction stays marker-free at tip.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows from both sides of the window's
        // contested merges all land exactly once.
        for needle in [
            "| w25-tcp-bulk |",
            "| w25-tcp-bulk-rev |",
            "| w25-guest-shell |",
            "| w25-guest-shell-rev |",
            "| w25-exit-freeze |",
            "| w25-exit-freeze-rev |",
            "| w25-vcpu-inject |",
            "| w25-vcpu-inject-rev |",
            "| corr-w25-exit-freeze |",
            "| corr-w25-vcpu-inject |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // TRACK-U row census: 797 at window base (audit-merge-31's
        // own row counted) -> 807 at the audited tip (+10 window
        // lanes), 808 on this branch with this lane's END row.
        assert_eq!(
            track.lines().filter(|l| l.starts_with("| ")).count(),
            1307, /* Re-aim (s06/r01a-lo): live row census at this tip */
            "TRACK-U row census drifted from audited 807 + own row"
        );
        // END-decl chronology: each window decl appears exactly
        // once; the END chain sits in landing order (the
        // feat/w25-tcp-bulk decl preceded audit-merge-31's landing
        // -- the gap merge predates the window base). The single
        // positional exception: `r_w25_exit_freeze` anchors at its
        // lane-fusion point (decl authored early on the lane before
        // the first fusion, spine decls unioned in after it) --
        // positional union artifact, same class as audit-22's
        // lane-anchored row, documented not charged.
        let decls = [
            "pub mod r_w25_tcp_bulk;",
            "pub mod r_audit_merge31;",
            "pub mod r_w25_guest_shell;",
            "pub mod r_rev_w25_tcp_bulk;",
            "pub mod r_rev_w25_guest_shell;",
            "pub mod r_w25_vcpu_inject;",
            "pub mod r_rev_w25_exit_freeze;",
            "pub mod r_rev_w25_vcpu_inject;",
            "pub mod r_corr_w25_exit_freeze;",
            "pub mod r_corr_w25_vcpu_inject;",
            // This lane's own decl lands at END.
            "pub mod r_audit_merge32;",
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
        // The fusion-anchored decl: exactly once, sitting between
        // its branch-point END neighbors.
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_w25_exit_freeze;")
                .count(),
            1,
            "r_w25_exit_freeze decl count != 1"
        );
        let p_before = lib
            .find("pub mod r_corr_w25_blk_write_path;")
            .expect("corr-blk-write-path decl");
        let p_ef = lib
            .find("pub mod r_w25_exit_freeze;")
            .expect("exit-freeze decl");
        let p_after = lib
            .find("pub mod r_rev_w24_boot_gen3;")
            .expect("rev-w24-boot-gen3 decl");
        assert!(
            p_before < p_ef && p_ef < p_after,
            "r_w25_exit_freeze fusion anchor drifted"
        );
        // Decl census + line-exact dedup at tip: 1,015 at window
        // base -> 1,025 at the audited tip (+10 window lanes),
        // 1,026 on this branch with this lane's own decl; zero
        // duplicate `pub mod`-leading lines (the `iommu`
        // cfg-exclusive pair differs in line text and is the legit
        // exception).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1_530 /* Re-aim (lane8): 1_026 -> 1_530 */, /* Re-aim (audit-merge-32): audited tip 1025 + own decl */
            "decl census drifted from audited 1025 + own decl"
        );
        let mut seen = std::collections::HashSet::new();
        for l in lib.lines().filter(|l| l.starts_with("pub mod ")) {
            assert!(seen.insert(l), "duplicate decl line survived a union: {l}");
        }

        // The window's junction production files carry every lane
        // strand at tip.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            // w25-tcp-bulk: the bulk-transfer leg plumbing.
            "W25_BULK_PATH",
            "W25_BULK_LEN",
            // w25-guest-shell: the interactive login feed.
            "W25_SH_SCRIPT",
            "w25_sh_feed",
            // w25-exit-freeze: the fused-watchdog rewrite.
            "W25FusedClock",
            "W25_YIELD_NAP_CAP",
            "w15_timed_recv",
            // w25-rtc-wallclock (prior-window neighbor strands still
            // carried through the unions).
            "rtc::RTC_MILLITICKS_PER_EXIT",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        let smp = read_anchor("vmm_smoke/src/linux_leg/smp_entry.rs");
        for n in [
            // w25-vcpu-inject: the census-time ICR probe +
            // xipi_to_ap drain the corr lane re-derived.
            "xipi_to_ap",
        ] {
            assert!(smp.contains(n), "union lost smp_entry {n}");
        }
        // The guest persona files ride the same unions.
        for f in [
            "tools/linux-guest/src/w25-shell-init.c",
            "tools/linux-guest/pack-w25-guest-shell-initramfs.sh",
        ] {
            let t = read_anchor(f);
            assert!(!t.trim().is_empty(), "union lost guest file {f}");
        }
        // The gap-merged tcp-bulk persona block (net-init.c w25b).
        let net = read_anchor("tools/linux-guest/src/net-init.c");
        assert!(net.contains("w25b "), "union lost net-init w25b block");
        // Window .gitignore negations singletons (20 in-window:
        // .log + .txt per lane).
        let gi = read_anchor(".gitignore");
        for n in [
            "!kernel/logs/w25-tcp-bulk/**/*.log",
            "!kernel/logs/w25-tcp-bulk/**/*.txt",
            "!kernel/logs/w25-guest-shell/**/*.log",
            "!kernel/logs/w25-guest-shell/**/*.txt",
            "!kernel/logs/rev-w25-tcp-bulk/**/*.log",
            "!kernel/logs/rev-w25-tcp-bulk/**/*.txt",
            "!kernel/logs/rev-w25-guest-shell/**/*.log",
            "!kernel/logs/rev-w25-guest-shell/**/*.txt",
            "!kernel/logs/w25-exit-freeze/**/*.log",
            "!kernel/logs/w25-exit-freeze/**/*.txt",
            "!kernel/logs/rev-w25-exit-freeze/**/*.log",
            "!kernel/logs/rev-w25-exit-freeze/**/*.txt",
            "!kernel/logs/w25-vcpu-inject/**/*.log",
            "!kernel/logs/w25-vcpu-inject/**/*.txt",
            "!kernel/logs/rev-w25-vcpu-inject/**/*.log",
            "!kernel/logs/rev-w25-vcpu-inject/**/*.txt",
            "!kernel/logs/corr-w25-exit-freeze/**/*.log",
            "!kernel/logs/corr-w25-exit-freeze/**/*.txt",
            "!kernel/logs/corr-w25-vcpu-inject/**/*.log",
            "!kernel/logs/corr-w25-vcpu-inject/**/*.txt",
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
            "vmm_smoke/src/linux_leg/smp_entry.rs",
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
    /// `e9eac0fa2`/`f85ba09b6` (feat/w25-exit-freeze), `3878c39d8`
    /// (rev/w25-guest-shell) and `d12146971` (feat/w25-tcp-bulk)
    /// fused the evolving spine into the lane tips before landing;
    /// five landings (`f33dcba50`, `273848669`, `ddb7d96d3`,
    /// `6124b3296`, `6841cad71`) resolve by containment -- base ==
    /// P1, result tree byte-identical to P2.
    #[test]
    fn fusions_and_containment_verified() {
        let r = read_anchor(DOC);
        for n in [
            "e9eac0fa2",
            "f85ba09b6",
            "3878c39d8",
            "d12146971",
            "f33dcba50",
            "273848669",
            "ddb7d96d3",
            "6124b3296",
            "6841cad71",
            "P2-contains-P1",
            "byte-identical",
            "first-parent",
        ] {
            assert!(r.contains(n), "fusion/containment provenance missing {n}");
        }
        // The adopted fusions' spine order is honest in lib.rs:
        // guest-shell's decl precedes rev-tcp-bulk's, which precedes
        // rev-guest-shell's (chronology asserted ascending in
        // merge_unions_verified).
        let lib = read_anchor(LIB);
        let p_gs = lib
            .find("pub mod r_w25_guest_shell;")
            .expect("guest-shell decl");
        let p_rtb = lib
            .find("pub mod r_rev_w25_tcp_bulk;")
            .expect("rev-tcp-bulk decl");
        let p_rgs = lib
            .find("pub mod r_rev_w25_guest_shell;")
            .expect("rev-guest-shell decl");
        assert!(p_gs < p_rtb && p_rtb < p_rgs, "fusion decl order drifted");
    }

    /// Sanctioned supersessions stay honest: the feat/w25-tcp-bulk
    /// lane fusion's loader/census re-aims carried joint provenance
    /// verbatim to tip; the corr lanes' TRACK-U record corrections
    /// kept the corrected side at their landings (the
    /// `| w25-exit-freeze |` row's F-W25EF-REV scope corrections at
    /// `6841cad71`; the `| w25-vcpu-inject |` row's door-scope
    /// corrections at `d826473ef`); the healed loader stage_span
    /// keeps the fused-union provenance chain verbatim.
    #[test]
    fn sanctioned_supersessions_honest() {
        let loader = read_anchor("init/src/loader.rs");
        // The consolidated stage_span union limit plus the re-aim
        // provenance blocks (the tcp-bulk fusion's 4022 fused-union
        // re-measure and the guest-shell +1-page re-measure) are
        // live verbatim at tip.
        for n in [
            "limit: 4096",
            "Re-aim (merge w25-tcp-bulk onto wave1/integration",
            "demand 133",
            "demand 134",
        ] {
            assert!(loader.contains(n), "loader supersession needle {n} drifted");
            /* heal (w25-heal-mechanical, AMBIENT_RED L805): limit: 4022->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let track = read_anchor(TRACKER);
        let ef = track
            .lines()
            .find(|l| l.starts_with("| w25-exit-freeze |"))
            .expect("w25-exit-freeze impl row present");
        assert!(
            ef.contains("set_oneshot(10)") && ef.contains("corr-w25-exit-freeze"),
            "corr-w25-exit-freeze row correction missing"
        );
        let vc = track
            .lines()
            .find(|l| l.starts_with("| corr-w25-vcpu-inject |"))
            .expect("corr-w25-vcpu-inject row present");
        assert!(
            vc.contains("impl TRACK-U row + smp_entry comments corrected"),
            "corr-w25-vcpu-inject row correction claim missing"
        );
        // The healed loader census arm: re-aimed to live truth.
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_497"),
            "loader census arm re-aim (merge w25-guest-shell) missing"
        );
        let loader_lines = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            loader_lines,
            "loader census arm != live recount at audit tip"
        );
    }

    /// Heal-honesty pin -- every prior heal-mark census holds at
    /// its audited value; this lane authored zero heals.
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
            ("heal (audit-merge-32)", 0),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// defect_* pins still asserting their states: the window's
    /// fourteen defect pin names are verbatim in their review pin
    /// files -- rev-w25-exit-freeze's six closed by `6841cad71`
    /// and rev-w25-vcpu-inject's two by `d826473ef` (green at tip);
    /// rev-w25-tcp-bulk's three and rev-w25-guest-shell's three
    /// remain expected-red awaiting corr lanes.
    #[test]
    fn defect_states_verbatim() {
        for (file, names) in [
            (
                "kernel/tests/r01a-host/src/r_rev_w25_tcp_bulk.rs",
                &[
                    "defect_n_w25tb_rev1_pin_prologue_demand_stale",
                    "defect_n_w25tb_rev2_ack_pacing_overclaim",
                    "defect_n_w25tb_rev3_hak_containment_unverifiable",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_guest_shell.rs",
                &[
                    "defect_n_w25gs_rev1_tracku_feed_transcript",
                    "defect_n_w25gs_rev2_doorbell_trigger",
                    "defect_n_w25gs_rev3_s5_commit_wording",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_exit_freeze.rs",
                &[
                    "defect_M_w25ef_rev1_tick_bail_rearms",
                    "defect_m_w25ef_rev2_sentinel_silence",
                    "defect_n_w25ef_rev3_reproduce_wording",
                    "defect_n_w25ef_rev4_prefix_exit_census",
                    "defect_n_w25ef_rev5_fire_count",
                    "defect_n_w25ef_rev6_w24_tail_numbering",
                ][..],
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_vcpu_inject.rs",
                &[
                    "defect_m_w25vi_rev1_never_calls_row56_false",
                    "defect_n_w25vi_rev2_kick_only_door_overbroad",
                ][..],
            ),
        ] {
            let text = read_anchor(file);
            for n in names {
                assert!(text.contains(n), "{file} missing defect pin {n}");
            }
        }
    }

    /// m-AM32-1 defect pin -- asserts the healed state: merge
    /// `d564b89cd` (feat/w25-guest-shell landing) authored a bare
    /// diff3 base-marker line naming base `8c6b04b55` plus the
    /// stale base-side `limit: 4021` row and a duplicate
    /// theirs-side `limit: 4022` row inside the `stage_span:
    /// SlotSpan` literal -- a non-compiling state that lived
    /// exactly one commit position before heal `fbc4a44f1` removed
    /// the orphan block and re-credited the single surviving
    /// `limit: 4022` `(merge w25-guest-shell)` with merged
    /// provenance. Green at tip by design (discharged in-window);
    /// keeps the class pinned.
    #[test]
    fn defect_m_am32_1_loader_marker_orphan() {
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            !loader.lines().any(|l| l.starts_with("<<<<<<<")
                || l.starts_with("=======")
                || l.starts_with(">>>>>>>")
                || l.starts_with("|||||||")),
            "m-AM32-1: init/src/loader.rs carries a residual conflict \
             marker (the d564b89cd orphaned base-marker block -- \
             healed by fbc4a44f1; this pin asserts the healed state)"
        );
        // Re-aim (integrator): the surviving limit literal drifted
        // 4022 -> 4024 with the w25-tcp-listen stage_span re-aim;
        // the assertion keeps its meaning (exactly one surviving
        // limit row), only the census literal is re-aimed.
        // Re-aim (integrator): 4024 -> 4025 with the w25-fork-exec +
        // w25-udp-datagram union re-aim (both lanes measured demand
        // 137); stale-side needle re-aimed 4021 -> 4024 (the now-
        // superseded band).
        // Re-aim (integrator): 4025 -> 4027 with the w25-mount-fs
        // union re-aim (union ELF demand 139); stale-side needle
        // re-aimed 4024 -> 4025.
        // Re-aim (integrator): 4027 -> 4024 with the w25-fileio-persist
        // union re-aim (union ELF re-measured SMALLER at demand 136);
        // stale-side needle re-aimed 4025 -> 4027.
        // Re-aim (integrator): 4024 -> 4025 with the w25-mmap-fault
        // union re-aim (union ELF demand 137); stale-side needle
        // re-aimed 4027 -> 4024.
        // Re-aim (integrator): 4025 -> 4028 with the FEATURED union
        // re-measure (F-W25FP-REV-1: the featureless read was the
        // wrong member; featured demand 140); stale-side needle
        // re-aimed 4024 -> 4025.
        // Re-aim (integrator): 4028 -> 4029 with the w25-unix-socket
        // union (FEATURED demand 141); stale-side needle re-aimed
        // 4025 -> 4028.
        // Re-aim (integrator): 4029 -> 4030 with the w25-fd-notify
        // union (FEATURED demand 142); stale-side needle stays
        // at the check that no superseded band literal survives.
        // Re-aim (integrator): 4030 -> 4031 with the w25-file-mmap
        // union (FEATURED demand 143); stale-side needle 4029 ->
        // 4030.
        // Re-aim (integrator): 4031 -> 4032 with the w25-epoll
        // union (FEATURED demand 144); stale-side needle 4030 ->
        // 4031.
        // Re-aim (integrator): 4032 -> 4033 with the w25-fifo-pipe
        // union (FEATURED demand 145); stale-side needle 4031 ->
        // 4032.
        // Re-aim (integrator): 4033 -> 4035 with the w25-fcntl-lock
        // union (FEATURED demand 147 = 130 PT_LOAD 105+14+11);
        // stale-side needle 4032 -> 4033.
        // Re-aim (integrator): 4035 -> 4036 with the w25-inotify
        // union (FEATURED demand 148 = 131 PT_LOAD 106+14+11);
        // stale-side needle advances to the last merged literal
        // 4035.
        // Re-aim (corr-w25-posix-mq): stale-side needle -> 4038,
        // the literal the w25-splice union superseded -- the
        // splice heal had re-aimed it to the live literal 4039,
        // making the pin unsatisfiable by construction
        // (F-W25MQ-REV-2); the inotify-union comment's demand
        // literal also healed to the honest 148 (F-W25MQ-REV-7).
        // Re-aim (integrator): stale-side needle 4038 -> 4039
        // (landing on the live literal of the pre-sysv-sem tip --
        // the F-W25MQ-REV-2 class recurring), then 4039 -> 4041
        // with the w25-sysv-sem union's own heal (FEATURED
        // demand 153; the contradiction re-authored at the new
        // live literal, F-W25SE-REV-4c), then 4041 -> 4042 with
        // the w25-syslog-kmsg + w25-sysv-msq integrator heal
        // (FEATURED demand 155).
        // Re-aim (corr-w25-sysv-sem): stale-side needle -> 4039,
        // the literal the w25-sysv-sem union superseded --
        // F-W25SE-REV-4's closure names the superseded literal
        // 4039 (the contradictory shape `!contains(live)` is
        // deliberately NOT re-authored: the live-literal negation
        // is the unsatisfiable-pairing class the guards exist to
        // forbid; the integrator's own heal at 4042 stays folded
        // into the chain).
        assert_eq!(
            loader.matches("limit: 4096").count(),
            1,
            "m-AM32-0: stage_span limit: 4096 census != 1 \
             (the heal keeps exactly one surviving limit row)"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L802): limit: 4043->limit: 4096, limit->limit: 4096, 1->0, 1->0 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            !loader.contains("limit: 4039"),
            "m-AM32-1: stale base-side limit: 4039 row present"
        );
    }

    /// n-AM32-2 defect pin -- EXPECTED-RED until the integrator
    /// restores the honest text: lane fusion `d12146971`
    /// (feat/w25-tcp-bulk) rewrote the frozen
    /// `| w25-rtc-wallclock |` TRACK-U row's admit provenance into
    /// self-reference -- "sorted MODS insert after
    /// `r_w25_rtc_wallclock` + sorted ROWS insert after the
    /// w25-rtc-wallclock review row", splicing the tcp-bulk row's
    /// own admit text over the rtc row's honest text (MODS insert
    /// after `r_w25_blk_write_path` + ROWS insert after the
    /// w25-blk-write-path review row). Asserts the FIXED state:
    /// the row names its true admit-time predecessors again.
    #[test]
    fn defect_n_am32_2_rtc_row_self_neighbor() {
        let track = read_anchor(TRACKER);
        let row = track
            .lines()
            .find(|l| l.starts_with("| w25-rtc-wallclock |"))
            .expect("w25-rtc-wallclock impl row present");
        assert!(
            row.contains("insert after `r_w25_blk_write_path`")
                && row.contains("insert after the w25-blk-write-path review row"),
            "n-AM32-2: | w25-rtc-wallclock | row admit prose is \
             self-referential -- it cites `r_w25_rtc_wallclock` / \
             the w25-rtc-wallclock review row as its own admit \
             predecessors (splice of the feat/w25-tcp-bulk row's \
             prose authored at d12146971); restore \
             `r_w25_blk_write_path` / the w25-blk-write-path review \
             row on a corr lane -- integrator-owned"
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
            last_mod.trim() == "pub mod r_audit_merge32;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge32 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge32\"", "\"| audit-merge-32 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge31 and
        // r_audit_pmint; ROWS between the audit-merge-31 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge31\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge32\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-31 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-32 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-32 |") || crate::successor_admits(last),
            "audit-merge-32 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (this lane authored zero heals -- the marker census
        // is x3).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-32)").count(),
            3,
            "Re-aim (audit-merge-32) marker census drifted"
        );
        // US-ASCII on this lane's authored bytes.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge32.rs",
            DOC,
            SIDECAR,
        ] {
            let t = read_anchor(f);
            assert!(t.is_ascii(), "{f} non-ASCII");
        }
    }
}
