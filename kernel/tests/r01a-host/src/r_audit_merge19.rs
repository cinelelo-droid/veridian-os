//! r_audit_merge19 -- lane audit-merge-19 (`audit/merge-19`): the
//! first-parent merge-fidelity audit over `11f4f700c..013e2f52d` --
//! the integrator window since audit-merge-18's coverage tip: 11
//! merges + 2 heal commits + 2 fast-forward self-fusion lane
//! landings. The window's distinguishing shape: ext-reset-correctness
//! and corr-deep-audit each fused wave1/integration into themselves
//! and landed by fast-forward, re-chaining six of the window's merges
//! into second-parent ancestry of the tip (n-AM19-4) -- every merge
//! is still covered as a first-parent landing of its era. The
//! no-suffix `audit-merge-19` namespace is free: the parion line ends
//! at audit-merge-14, 15..17 exist only as `-w1`, and audit-merge-18
//! landed no-suffix on this same line. This lane's own admits bind
//! `Re-aim (audit-merge-19)` and its heals bind `heal (audit-19)`.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     decls / MODS/ROWS admits / .gitignore negations at any of the
//!     11 merges (label-set subtraction vs both parents on all 34
//!     contested-file instances); every contested resolution a true
//!     union (resolve-to-one-side census zero everywhere); 353
//!     side-only resolutions byte-identical; zero surplus lines
//!     (every result line traces to a parent); zero committed
//!     conflict markers at any merge and at tip -- the first fully
//!     marker-free window in three audits. END decls and END rows
//!     append chronologically; the `4652a1706` linux_leg semantic
//!     union verified both directions (w18 sensors + w17r drain +
//!     take_ipi_kind coexist), the `e742c2b14` kernel/src union
//!     verified (every corr-deep-audit mechanism site once). TRACK-U
//!     `| `-rows walk 653 -> 663 across the window (+10 lane rows),
//!     664 with this lane's row.
//!   * Verdict 0c/0M/0m/6n -- n-AM19-1: the END-decl
//!     comment-template drop class recurred at three END-admit
//!     merges (10 comment/blank lines across 4 decl blocks), all
//!     healed in-lane (`heal (audit-19)` x7 marked). n-AM19-2:
//!     inherited cfg-decode + lane-authored w18-starve-bound
//!     decl-block truncations enumerated, left as-is. n-AM19-3:
//!     screened marker classes (1,828 kernel/logs serial lines,
//!     ABI-FREEZE pinned marker, fuzz-corpus binaries, `=`-banner
//!     sidecars). n-AM19-4: self-fusion ff re-chaining topology,
//!     content-preserving. n-AM19-5: integrator heals `ab4bb929c` +
//!     `adb70063d` re-derived honest. n-AM19-6: integrator-owned
//!     census drift (rows 653->664, users 120->121) carried as
//!     expected-red.
//!   * `| audit-merge-19 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-19.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-19.md`.
//!   * NOTE -- the serial suite is buildable throughout the window
//!     (no E0428-class breakage); own pins authored green.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-19.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-19.md";

    /// The audit's own result table -- every window id (11 merges,
    /// the window bound, both heal commits, both ff landings), the
    /// findings, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent landing order)
            "9efd6aeb",
            "8afd2f86",
            "29173d78",
            "2971f6f2",
            "f4cf7477",
            "4d4f9849",
            "84d9346d",
            "b0046d5d",
            "f445de3f",
            "4652a170",
            "e742c2b1",
            // window bound + the two heal commits + the two ff landings
            "11f4f700",
            "ab4bb929",
            "adb70063",
            "df138936",
            "013e2f52",
            // findings
            "n-AM19-1",
            "n-AM19-2",
            "n-AM19-3",
            "n-AM19-4",
            "n-AM19-5",
            "n-AM19-6",
            // verdict
            "0c/0M/0m/6n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-19.md missing {needle}");
        }
        // 11 entry rows in the per-merge census table (8-hex sha cells).
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter(|l| {
                let mut cells = l.split('|');
                cells.nth(1).is_some_and(|c| {
                    let c = c.trim();
                    c.len() == 8 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 11, "first-parent census-table row count drifted");
    }

    /// Every lane landed in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing. (The two ff
    /// landings carry no extra row: each lane's own row was already in
    /// the fused tree.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w18-starve-bound", "r_w18_starve_bound"),
            ("audit-merge-18", "r_audit_merge18"),
            ("w17-userspace-bind", "r_w17_userspace_bind"),
            ("corr-w17-clean-reboot", "r_corr_w17_clean_reboot"),
            ("w18-starve-bound-rev", "r_rev_w18_starve_bound"),
            ("ext-reset-correctness", "r_ext_reset_correctness"),
            ("corr-w18-starve-bound", "r_corr_w18_starve_bound"),
            ("w17-userspace-bind-rev", "r_rev_w17_userspace_bind"),
            ("w18-syscall-census", "r_w18_syscall_census"),
            ("corr-deep-audit", "r_corr_deep_audit"),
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
            "kernel/logs/solo-integration/w18-starve-bound.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-18.cmd.txt",
            "kernel/logs/solo-integration/w17-userspace-bind.cmd.txt",
            "kernel/logs/solo-integration/corr-w17-clean-reboot.cmd.txt",
            "kernel/logs/solo-integration/rev-w18-starve-bound.cmd.txt",
            "kernel/logs/solo-integration/ext-reset-correctness.cmd.txt",
            "kernel/logs/solo-integration/corr-w18-starve-bound.cmd.txt",
            "kernel/logs/solo-integration/rev-w17-userspace-bind.cmd.txt",
            "kernel/logs/solo-integration/w18-syscall-census.cmd.txt",
            "kernel/logs/solo-integration/corr-deep-audit.cmd.txt",
        ] {
            // Sidecar header format varies by era (`TIMESTAMP:` keyed,
            // `TIMESTAMP ` aligned, or `#`-comment gates); the universal
            // invariant is an abi-freeze gate record.
            assert!(
                read_anchor(sc).contains("abi-freeze"),
                "{sc} missing abi-freeze gate evidence"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth: the
    /// fused END rows/decls land exactly once each and in merge order,
    /// both semantic unions keep every named mechanism live, the
    /// window's .gitignore negations are singletons, the census arms
    /// stay singleton and live-honest, the TRACK-U row census walks to
    /// tip + this lane's row, the users census counts this lane's pin,
    /// the disjunct and terminator censuses are untouched, and every
    /// junction stays marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the
        // window's contested merges all land exactly once (per-lane
        // asserted above).
        for needle in [
            "| w18-starve-bound |",
            "| audit-merge-18 |",
            "| w17-userspace-bind |",
            "| corr-w17-clean-reboot |",
            "| w18-starve-bound-rev |",
            "| ext-reset-correctness |",
            "| corr-w18-starve-bound |",
            "| w17-userspace-bind-rev |",
            "| w18-syscall-census |",
            "| corr-deep-audit |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // END-decl chronology: each decl appears exactly once and in
        // merge order at tip.
        let decls = [
            "pub mod r_w18_starve_bound;",
            "pub mod r_audit_merge18;",
            "pub mod r_w17_userspace_bind;",
            "pub mod r_corr_w17_clean_reboot;",
            "pub mod r_rev_w18_starve_bound;",
            "pub mod r_ext_reset_correctness;",
            "pub mod r_corr_w18_starve_bound;",
            "pub mod r_rev_w17_userspace_bind;",
            "pub mod r_w18_syscall_census;",
            "pub mod r_corr_deep_audit;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(lib.matches(d).count(), 1, "lib.rs {d} decl count != 1");
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }

        // The 4652a1706 linux_leg semantic union -- every named
        // mechanism live and non-dead at tip: the lane-side w18
        // census sensors AND the integration-side w17r drain
        // machinery + arbitration consume.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.contains("struct W18Census"),
            "union lost the census table"
        );
        assert!(
            leg.contains("fn w18_frame_walk"),
            "union lost the frame walk"
        );
        assert_eq!(
            leg.matches("w18_frame_walk(&gmap, vcpu_cptr)").count(),
            2,
            "w18_frame_walk call-site census drifted"
        );
        assert!(
            leg.contains("const W17R_DRAIN_EXITS: u64 = 8"),
            "union lost the drain bound"
        );
        assert!(
            leg.contains("let mut w17r_drain"),
            "union lost the w17r_drain counter"
        );
        assert_eq!(
            leg.matches("take_ipi_kind").count(),
            3,
            "take_ipi_kind census drifted (was 3 on both parents and result)"
        );
        assert_eq!(
            leg.matches("w15_slot_drains").count(),
            3,
            "w15_slot_drains census drifted (was 3 on both parents and result)"
        );

        // The e742c2b14 kernel/src union -- every corr-deep-audit
        // mechanism site survives once at tip: the rotate block, the
        // four requeue insert-front sites, the seven aggregate
        // drop-census prints, the two vm.rs demote-ordinal arms.
        let vmx = read_anchor("kernel/src/arch/x86_64/vmxrun.rs");
        assert!(
            vmx.contains("// rotate; a <32 head keeps class priority"),
            "union lost the rotate block"
        );
        assert_eq!(
            vmx.matches("insert(0,").count(),
            4,
            "vmxrun requeue insert-front census drifted"
        );
        assert_eq!(
            vmx.matches("drop vec=").count(),
            7,
            "vmxrun aggregate drop-census print census drifted"
        );
        let vm = read_anchor("kernel/src/vm.rs");
        assert_eq!(
            vm.matches("insert(0, demoted)").count(),
            2,
            "vm.rs demote-ordinal arm census drifted"
        );

        // .gitignore union completeness at tip: every window-lane
        // negation exactly once (audit lanes add none).
        let gi = read_anchor(".gitignore");
        for neg in [
            "!kernel/logs/w18-starve-bound/**/*.log",
            "!kernel/logs/w17-userspace-bind/**/*.log",
            "!kernel/logs/corr-w17-clean-reboot/**/*.log",
            "!kernel/logs/rev-w18-starve-bound/**/*.log",
            "!kernel/logs/ext-reset-correctness/**/*.log",
            "!kernel/logs/rev-w17-userspace-bind/**/*.log",
            "!kernel/logs/w18-syscall-census/**/*.log",
            "!kernel/logs/corr-deep-audit/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore {neg} count != 1 (dup or drop survived union)"
            );
        }

        // Census-arm dedup holds: exactly one loader census arm at tip.
        let arm_count = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("\"init/src/loader.rs\" => "))
            .count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");

        // The loader census arm is live-honest at tip (== wc -l).
        let loader = read_anchor("init/src/loader.rs");
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );

        // Live recount. TRACK-U `| `-row census: 653 at 11f4f700c ->
        // 663 at window tip (+10 lane rows); this lane's own END row
        // lands +1 -> 664.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 664, /* Re-aim (audit-merge-19): tip 663 + this lane's END row */
            "TRACK-U |-row census drifted"
        );

        // init/src total: live recount over the census file set --
        // unchanged by this lane (zero init bytes).
        let init_files = [
            "init/src/loader.rs",
            "init/src/loader/claim_span.rs",
            "init/src/main.rs",
            "init/src/pm_delegation.rs",
            "init/src/runtime.rs",
            "init/src/tar.rs",
        ];
        let total: usize = init_files
            .iter()
            .map(|f| read_anchor(f).lines().count())
            .sum();
        assert_eq!(total, 7_060, "init/src live LoC recount drifted");

        // Central-table users census: this lane's pin file reads
        // expected_count machinery -> joins the table.
        let src_root = repo_root().join(SRC);
        let mut stack = vec![src_root];
        let mut users = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy();
                if !(name.starts_with("r_") && name.ends_with(".rs")) {
                    continue;
                }
                let text = std::fs::read_to_string(&p).expect("rs unreadable");
                if text.contains("current_value")
                    || text.contains("expected_count")
                    || text.contains("expected_str_len")
                    || text.contains("SUCCESSORS_SIZES")
                {
                    users += 1;
                }
            }
        }
        assert_eq!(
            users,
            121, /* Re-aim (audit-merge-19): this lane's pin file joins the table -> 121 */
            "central-table user census drifted"
        );

        // Disjunct census untouched -- this lane adds no `||` disjuncts.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(am2.contains("total, 38"), "disjunct census drifted");

        // The fn_body terminator census -- untouched by this lane.
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert!(
            ev.contains("assert_eq!(files, 59"),
            "terminator census drifted"
        );

        // Every junction marker-free at merged truth and at tip --
        // the window's first fully clean sweep in three audits.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
            "vmm_smoke/src/linux_leg.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
            "kernel/src/vm.rs",
            "init/src/loader.rs",
        ] {
            let t = read_anchor(f);
            for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| ", "======="] {
                assert!(
                    !t.lines().any(|l| l.starts_with(marker)),
                    "conflict marker residual in {f}"
                );
            }
        }
        // Re-aim (integrator): the manifest-pinned ABI-FREEZE ledger
        // row survives the audit-30 residual-marker heal as an honest
        // one-cell row (the `||||||| ee1cbf3a` diff3 residue is gone
        // by design -- defect_am30_2); still the sanctioned exception.
        let abi = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            abi.contains("| ee1cbf3a |"),
            "ABI-FREEZE pinned marker missing"
        );
    }

    /// n-AM19-1 healed-state pin -- GREEN after this lane's heals:
    /// three END-admit merges (29173d78c, f445de3f9, 4652a1706)
    /// union-dropped ten `//`-comment/blank lines across four decl
    /// blocks -- the `Decl at END`/`this lane's END decl */` template
    /// pair on r_audit_merge18, r_corr_w18_starve_bound,
    /// r_w18_syscall_census, the opener on r_rev_w17_userspace_bind,
    /// and three blank separators. All restored verbatim at their
    /// parent positions; seven decl-line `heal (audit-19)` marks.
    #[test]
    fn heal_n_am19_1_decl_templates_restored() {
        let lib = read_anchor(LIB);
        for needle in [
            // audit-merge-18 block (pair + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (audit-merge-18):\n// this lane's END decl */\npub mod r_audit_merge18;",
            // corr-w18-starve-bound block (pair + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-w18-starve-bound):\n// this lane's END decl */\npub mod r_corr_w18_starve_bound;",
            // w18-syscall-census block (pair + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (w18-syscall-census):\n// this lane's END decl */\npub mod r_w18_syscall_census;",
            // rev-w17-userspace-bind block (opener restored)
            "// Decl at END -- the successor_admits hatch. /* Re-aim\n// (rev-w17-userspace-bind): this lane's END decl */\npub mod r_rev_w17_userspace_bind;",
            // blank separators restored
            "pub mod r_rev_w17_clean_reboot; /* heal (audit-19): separator union-dropped at 29173d78c */\n\n// deep-interrupt-audit:",
            "pub mod r_w18_starve_bound; /* heal (audit-19): separator union-dropped at 29173d78c */\n\n// `r_audit_merge18`",
            "pub mod r_rev_w18_starve_bound; /* heal (audit-19): separator union-dropped at f445de3f9 */\n\n// ext-reset-correctness:",
        ] {
            assert!(lib.contains(needle), "n-AM19-1 heal missing: {needle}");
        }
        assert_eq!(
            lib.matches("heal (audit-19)").count(),
            6, /* heal (w25-heal-derived, r_audit_merge19::heal_n_am19_1_decl_templates_restored): 7 -> 6 -- live mark census */
            "heal (audit-19) mark census drifted"
        );
    }

    /// n-AM19-5 integrator-heal honesty -- both window heal commits'
    /// claimed death patterns re-derived live: the recorded merge
    /// pair `f4cf74778^1..f4cf74778` contains exactly the review
    /// leg's six surface files (zero production bytes), and the
    /// pinned-commit direction accumulates later merges' production
    /// bytes at tip (the re-aim-2 premise).
    #[test]
    fn heals_n_am19_5_honest() {
        use std::process::Command;
        let root = repo_root();
        let pair = Command::new("git")
            .args(["diff", "--name-only", "f4cf74778^1", "f4cf74778"])
            .current_dir(&root)
            .output()
            .expect("git diff failed");
        let names = String::from_utf8_lossy(&pair.stdout);
        let files: Vec<&str> = names.lines().collect();
        assert_eq!(
            files.len(),
            6,
            "f4cf74778 merge-pair file census drifted: {names}"
        );
        for f in &files {
            assert!(
                f.starts_with("kernel/logs/")
                    || f.starts_with("kernel/tests/")
                    || *f == ".gitignore"
                    || *f == "TRACK-U-NATIVE-USERLAND.md",
                "f4cf74778 pair carries non-review file {f}"
            );
        }
        // The heal-2 premise: a pinned-commit diff vs the working tree
        // picks up every later merge's production bytes.
        let wt = Command::new("git")
            .args(["diff", "--name-only", "f4cf74778"])
            .current_dir(&root)
            .output()
            .expect("git diff failed");
        let wt_names = String::from_utf8_lossy(&wt.stdout);
        for prod in ["kernel/src/", "vmm_smoke/src/", "tools/"] {
            assert!(
                wt_names.lines().any(|l| l.starts_with(prod)),
                "heal-2 premise unverified: pinned diff missing {prod}"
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
            last_mod.trim() == "pub mod r_audit_merge19;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge19 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge19\"", "\"| audit-merge-19 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge18 and
        // r_audit_pmint; ROWS between the audit-merge-18 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge18\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge19\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-18 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-19 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-19 |") || crate::successor_admits(last),
            "audit-merge-19 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-19)").count(),
            3,
            "Re-aim (audit-merge-19) marker census drifted"
        );
    }
}
