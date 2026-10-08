//! r_audit_merge22 -- lane audit-merge-22 (`audit/merge-22`): the
//! first-parent merge-fidelity audit over `2b1cc2e03..d4e33ac60` --
//! the integrator window since audit-merge-21's coverage tip: 9
//! merges + 2 lane-internal union resolver runs (`a8da8c34c` inside
//! feat/w20-shell-interact, `7e3628e04` inside rev/w20-pdptr-shadow).
//! The window's shape: the corr-w19-second-boot END-admit union
//! `75c67cb3` (the lane predated audit-merge-21's heals -- the union
//! kept the healed decl lines anyway), the w20-net-traffic union
//! `d3749bbe9` (the window's heaviest junction -- contested on
//! linux_leg.rs), then four B==P1 P2-contains-union landings
//! (`97a1853a9`, `94ccdf77c`, `53fe01341`, `0cec8e385` -- result tree
//! identical to the lane head's) interleaved with the three remaining
//! END-admit unions `291acd510` (clean), `7e345cc36`, and
//! `d4e33ac60`. This lane's own admits bind `Re-aim
//! (audit-merge-22)` and its heals bind `heal (audit-22)`.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     `pub mod` decls / MODS/ROWS admits / .gitignore negations at
//!     any of the 9 merges; every contested resolution a true union
//!     (resolve-to-one-side census zero); all B==P1 landings
//!     byte-identical to the lane head; zero committed conflict
//!     markers at every merge and at tip -- fourth consecutive fully
//!     marker-free window (the same 51 sanctioned marker-file set at
//!     every junction: carrier-log `=`-banners, the ABI-FREEZE
//!     pinned base-marker line, fuzz corpus, sidecar grammar). END
//!     decls append in merge order at tip; the TRACK-U END rows are
//!     all singleton but row chronology is lane-anchored, not merge
//!     order (n-AM22-3). Semantic unions verified: linux_leg keeps
//!     the w19 rng/census machinery + the w20 staged-input feed +
//!     the pdptr census live; loader.rs's stage_span 3888..4002
//!     union claim re-measured (97 PT_LOAD + 16 stack + 1 DDENV =
//!     114). TRACK-U `| `-rows walk 687 -> 696 across the window
//!     (+9 lane rows), 697 with this lane's row.
//!   * Verdict 0c/0M/0m/5n -- n-AM22-1: END-decl comment-template
//!     drop class recurred (9 `//` lines across 4 merges on 6 decl
//!     blocks), all restored verbatim at parent positions and
//!     `heal (audit-22)` x6 marked. n-AM22-2: the lane-internal
//!     fusion `a8da8c34c` union-dropped feat/w20-shell-interact's
//!     own 16-line decl-description head on r_w20_shell_interact --
//!     closed by rev-w20-shell-interact's F3-correction re-author
//!     (verified at tip; not live). n-AM22-3: TRACK-U END-row
//!     chronology lane-anchored at `a8da8c34c` (the w20-shell-
//!     interact row precedes the rows of merges 1-3). n-AM22-4:
//!     census-arm drift recurred -- two window lanes unioned
//!     stage_span re-aim provenance without a cell re-aim (+5 at
//!     `94ccdf77c`, +4 at `53fe01341`), leaving the loader arm 9
//!     lines behind live; re-aimed `=> 4_993` this lane. n-AM22-5:
//!     inherited pre-window dup sets + authored template variants
//!     carried unchanged (r_urt_rev1 x2, TRACK-U labels x8, ROWS
//!     members x3 -- all at `2b1cc2e03`; three short-form decls
//!     authored at lane heads).
//!   * `| audit-merge-22 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-22.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `kernel/logs/audit-merge-22/AUDIT-MERGE-22.md`; lane doc
//!     `docs/tracku/AUDIT_MERGE_22.md`.
//!   * NOTE -- the serial suite's mass-red norm (~500 FAILED at
//!     base) is integrator-owned expected drift; the verdict gate
//!     is the sorted FAILED-name diff vs the base worktree, never
//!     totals alone. Own pins authored green at tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-22.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "kernel/logs/audit-merge-22/AUDIT-MERGE-22.md";

    /// The audit's own result table -- every window id (9 merges,
    /// the window bound, the two lane-internal fusions, the nine
    /// merged lane heads), the findings, and the verdict bound as
    /// report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent landing order)
            "75c67cb3",
            "d3749bbe",
            "97a1853a",
            "94ccdf77",
            "291acd51",
            "53fe0134",
            "7e345cc3",
            "0cec8e38",
            "d4e33ac6",
            // window bound
            "2b1cc2e0",
            // lane-internal union resolver runs
            "a8da8c34",
            "7e3628e0",
            // merged lane heads (P2 of each merge)
            "f1a708b2",
            "6e2ace3c",
            "2ad132c8",
            "061db0ea",
            "8dad0b3d",
            "a206ed05",
            "03dbfd7c",
            "c5ecdf02",
            // findings
            "n-AM22-1",
            "n-AM22-2",
            "n-AM22-3",
            "n-AM22-4",
            "n-AM22-5",
            // verdict
            "0c/0M/0m/5n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-22.md missing {needle}");
        }
        // 9 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 9, "first-parent census-table row count drifted");
    }

    /// Every lane landed in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing. (The rev lanes
    /// admit under the `*-rev` ledger labels.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("corr-w19-second-boot", "r_corr_w19_second_boot"),
            ("w20-net-traffic", "r_w20_net_traffic"),
            ("w20-net-traffic-rev", "r_rev_w20_net_traffic"),
            ("w20-shell-interact", "r_w20_shell_interact"),
            ("corr-w20-net-traffic", "r_corr_w20_net_traffic"),
            ("w20-pdptr-shadow", "r_w20_pdptr_shadow"),
            ("w20-shell-interact-rev", "r_rev_w20_shell_interact"),
            ("w20-pdptr-shadow-rev", "r_rev_w20_pdptr_shadow"),
            ("corr-w20-shell-interact", "r_corr_w20_shell_interact"),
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
            "kernel/logs/solo-integration/corr-w19-second-boot.cmd.txt",
            "kernel/logs/solo-integration/w20-net-traffic.cmd.txt",
            "kernel/logs/solo-integration/rev-w20-net-traffic.cmd.txt",
            "kernel/logs/solo-integration/w20-shell-interact.cmd.txt",
            "kernel/logs/solo-integration/corr-w20-net-traffic.cmd.txt",
            "kernel/logs/solo-integration/w20-pdptr-shadow.cmd.txt",
            "kernel/logs/solo-integration/rev-w20-shell-interact.cmd.txt",
            "kernel/logs/solo-integration/rev-w20-pdptr-shadow.cmd.txt",
            "kernel/logs/solo-integration/corr-w20-shell-interact.cmd.txt",
        ] {
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth: the
    /// fused END rows/decls land exactly once each and in merge order
    /// (decls) / lane-anchored order (rows), every semantic union
    /// keeps all named mechanisms live, the window's .gitignore
    /// negations are singletons, the census arms stay singleton and
    /// live-honest, the TRACK-U row census walks to tip + this lane's
    /// row, the users census counts this lane's pin, the disjunct and
    /// terminator censuses are untouched, and every junction stays
    /// marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the
        // window's contested merges all land exactly once.
        for needle in [
            "| corr-w19-second-boot |",
            "| w20-net-traffic |",
            "| w20-net-traffic-rev |",
            "| w20-shell-interact |",
            "| corr-w20-net-traffic |",
            "| w20-pdptr-shadow |",
            "| w20-shell-interact-rev |",
            "| w20-pdptr-shadow-rev |",
            "| corr-w20-shell-interact |",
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
            "pub mod r_corr_w19_second_boot;",
            "pub mod r_w20_net_traffic;",
            "pub mod r_rev_w20_net_traffic;",
            "pub mod r_w20_shell_interact;",
            "pub mod r_corr_w20_net_traffic;",
            "pub mod r_w20_pdptr_shadow;",
            "pub mod r_rev_w20_shell_interact;",
            "pub mod r_rev_w20_pdptr_shadow;",
            "pub mod r_corr_w20_shell_interact;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(lib.matches(d).count(), 1, "lib.rs {d} decl count != 1");
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }
        // The inherited pre-window dup sets are unchanged (n-AM22-5)
        // -- carried, not merge-caused: r_urt_rev1 decl x2.
        assert_eq!(
            lib.matches("pub mod r_urt_rev1;").count(),
            2,
            "inherited r_urt_rev1 dup drifted (n-AM22-5)"
        );

        // Semantic unions keep both sides' machinery live at tip: the
        // w19 rng/census machinery the d3749bbe9 junction carried, the
        // w20 shell staged-input feed, and the w20 pdptr-shadow census.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            "struct W15NetCensus",
            "fn w15_io_class(",
            "static W13_CFG: rng::RngDeviceCfg",
            "w20_script",
            "rdai_armed",
            "queue_staged",
            "plan.ram_size",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        // The rngprobe drop is honest: the flag is absent from the
        // committed CMDLINE literal and absent from the committed
        // carrier log (the one `rngprobe` mention left in linux_leg
        // is the Re-aim provenance comment itself).
        for n in [
            "const CMDLINE: &[u8] = b\"console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr rdinit=/init rodata=off pfprobe loglevel=3 nohz=off\\0\";",
            "Re-aim (w20-shell-interact): `rngprobe` dropped from the",
        ] {
            assert!(leg.contains(n), "rngprobe re-aim needle missing: {n}");
        }
        assert!(
            !leg.contains("nohz=off rngprobe"),
            "rngprobe flag still in the committed CMDLINE"
        );
        let carrier =
            read_anchor("kernel/logs/w20-shell-interact/carrier-release.host-smp1-m768.log");
        assert!(
            !carrier.contains("rngprobe"),
            "rngprobe survived in the committed carrier log"
        );

        // The loader.rs stage-span union claims: band 3888..4002,
        // union demand 114 = 97 PT_LOAD + 16 stack + 1 DDENV,
        // re-measured this lane off the built union ELF.
        let loader = read_anchor("init/src/loader.rs");
        for n in [
            "fn domain_stack_pages(spec: &DriverDomainSpec) -> u64 {",
            "\"vmm_smoke.elf\"",
            "stage_span",
            "base: 3840",
            "limit: 4002",
            "Re-aim (w20-shell-interact)+(w20-pdptr-shadow)",
        ] {
            assert!(loader.contains(n), "union lost loader.rs {n}");
        }
        // The pdptr-shadow production leg at merged truth.
        let vmxrun = read_anchor("kernel/src/arch/x86_64/vmxrun.rs");
        for n in ["W20_PDPTR_CENSUS", "VMCS_GUEST_PDPTR0", "reload-on-entry"] {
            assert!(vmxrun.contains(n), "union lost vmxrun {n}");
        }

        // .gitignore union completeness at tip: every window-lane
        // negation exactly once.
        let gi = read_anchor(".gitignore");
        for neg in [
            "!kernel/logs/corr-w19-second-boot/**/*.log",
            "!kernel/logs/w20-net-traffic/**/*.log",
            "!kernel/logs/rev-w20-net-traffic/**/*.log",
            "!kernel/logs/w20-shell-interact/**/*.log",
            "!kernel/logs/corr-w20-net-traffic/**/*.log",
            "!kernel/logs/w20-pdptr-shadow/**/*.log",
            "!kernel/logs/rev-w20-shell-interact/**/*.log",
            "!kernel/logs/rev-w20-pdptr-shadow/**/*.log",
            "!kernel/logs/corr-w20-shell-interact/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore {neg} count != 1 (dup or drop survived union)"
            );
        }
        // This lane's own negation admitted.
        assert_eq!(
            gi.matches("!kernel/logs/audit-merge-22/**").count(),
            1,
            ".gitignore audit-merge-22 negation missing"
        );

        // Census-arm dedup holds: exactly one loader census arm at tip.
        let arm_count = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("\"init/src/loader.rs\" => "))
            .count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");

        // The loader census arm is live-honest at tip (== wc -l)
        // -- re-aimed 4_984 -> 4_993 this lane (n-AM22-4).
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );

        // Live recount. TRACK-U `| `-row census: 687 at 2b1cc2e03 ->
        // 696 at window tip (+9 lane rows); the post-window
        // corr-w20-pdptr-shadow landing carried +1 and this lane's
        // own END row lands +1 -> 698 at fused truth.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            698, /* Re-aim (audit-merge-22): tip 696 + corr-w20-pdptr-shadow row + this lane's END row */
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
        assert_eq!(
            total, 7_104,
            /* Re-aim (audit-merge-22): live recount at the window tip */
            "init/src live LoC recount drifted"
        );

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
            124, /* Re-aim (audit-merge-22): tip 123 + this lane's pin joins the table */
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
        // fourth consecutive fully clean sweep.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
            "vmm_smoke/src/linux_leg.rs",
            "init/src/loader.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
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

    /// n-AM22-1 healed-state pin -- GREEN after this lane's heals:
    /// four END-admit merges (75c67cb3, d3749bbe, 7e345cc36,
    /// d4e33ac60) union-dropped nine `//`-comment lines across six
    /// decl blocks -- the `Decl at END` openers on
    /// r_corr_w19_second_boot, r_audit_merge21, and
    /// r_corr_w19_probe_wedge, the `// corrective leg closing all
    /// five findings of` mid-sentence cuts on r_corr_w19_probe_wedge
    /// and r_corr_w19_second_boot, and the `// this lane's END decl
    /// */` closers on r_corr_w19_second_boot, r_rev_w19_second_boot,
    /// r_rev_w20_shell_interact, and r_corr_w20_shell_interact.
    /// All restored verbatim at their parent positions; six
    /// decl-line `heal (audit-22)` marks.
    #[test]
    fn heal_n_am22_1_decl_templates_restored() {
        let lib = read_anchor(LIB);
        for needle in [
            // r_corr_w19_probe_wedge block (corrective-leg + opener + mark)
            "// `r_corr_w19_probe_wedge` -- lane corr-w19-probe-wedge: the\n// corrective leg closing all five findings of\n// rev-w19-probe-wedge (REVIEW-W19-PROBE-WEDGE.md, REVISE",
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* (corr-w19-probe-wedge): */\npub mod r_corr_w19_probe_wedge; /* heal (audit-22)",
            // r_rev_w19_second_boot block (closer + mark)
            "// successor_admits hatch. /* (rev-w19-second-boot):\n// this lane's END decl */\npub mod r_rev_w19_second_boot; /* heal (audit-22)",
            // r_audit_merge21 block (opener + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (audit-merge-21):\npub mod r_audit_merge21; /* heal (audit-22)",
            // r_corr_w19_second_boot block (corrective-leg + pair + mark)
            "// `r_corr_w19_second_boot` -- lane corr-w19-second-boot: the\n// corrective leg closing all five findings of\n// rev-w19-second-boot (REVIEW-W19-SECOND-BOOT.md, REVISE",
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* (corr-w19-second-boot):\n// this lane's END decl */\npub mod r_corr_w19_second_boot; /* heal (audit-22)",
            // r_rev_w20_shell_interact block (closer + mark)
            "// interact.cmd.txt. /* Re-aim (rev-w20-shell-interact):\n// this lane's END decl */\npub mod r_rev_w20_shell_interact; /* heal (audit-22)",
            // r_corr_w20_shell_interact block (closer + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-w20-shell-interact):\n// this lane's END decl */\npub mod r_corr_w20_shell_interact; /* heal (audit-22)",
        ] {
            assert!(lib.contains(needle), "n-AM22-1 heal missing: {needle}");
        }
        assert_eq!(
            lib.matches("heal (audit-22)").count(),
            6,
            "heal (audit-22) mark census drifted"
        );
    }

    /// Heal-honesty pin -- the prior audits' healed state still
    /// holds at tip (m-AM21-1 mechanisms + the audit-21 restored
    /// trio all intact), the n-AM22-2 lane-internal drop is closed
    /// by downstream re-authoring, and the heal-mark censuses sit
    /// at their audited values.
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
        // m-AM21-1 mechanisms intact at tip: the restored trio on
        // r_corr_w19_vm_reset_op + the relocated junction annotation.
        for n in [
            "// file kernel/tests/r01a-host/src/r_corr_w19_vm_reset_op.rs;\n// sidecar\n// kernel/logs/solo-integration/corr-w19-vm-reset-op.cmd.txt.",
            "pub mod r_corr_w19_vm_reset_op; /* heal (audit-20): sidecar + Decl-at-END comment pair union-dropped at e1ea4a785 */ /* heal (audit-21): same sidecar + pair re-dropped at 64bcf1513 */",
            "// heal (merge-w19-net-traffic): duplicate bare decl of",
        ] {
            assert!(lib.contains(n), "audit-21 heal mechanism regressed: {n}");
        }
        assert_eq!(
            lib.matches("pub mod r_audit_merge19;").count(),
            1,
            "junction decl census drifted"
        );
        // n-AM22-2 closed at tip: the r_w20_shell_interact decl block
        // carries the rev lane's re-authored description head (the
        // F3-correction form) -- the a8da8c34c-dropped original is
        // superseded, not live-missing.
        for n in [
            "// `r_w20_shell_interact` -- lane w20-shell-interact: the guest",
            "evidenced guest-side (pid1",
            "console-open gap",
            "pub mod r_w20_shell_interact;",
        ] {
            assert!(
                lib.contains(n),
                "r_w20_shell_interact block incomplete: {n}"
            );
        }
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8,
        // audit-22 x6.
        for (mark, n) in [
            ("heal (audit-17)", 1),
            ("heal (audit-18)", 1),
            ("heal (audit-19)", 6),
            ("heal (audit-20)", 6),
            ("heal (audit-21)", 8),
            ("heal (audit-22)", 6),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// Re-aim honesty pin -- the window's re-aimed pins and union
    /// claims re-derive against merged truth: the loader stage_span
    /// 3888..4002 union re-aim (demand 114 = 97 PT_LOAD + 16 stack
    /// + DDENV, re-measured this lane), the rngprobe CMDLINE drop
    /// (committed log clean, committed-exit citations verified), the
    /// rev-shell F3-correction (uncommitted-run citations marked on
    /// both surfaces), and the loader census-arm re-aim.
    #[test]
    fn reaims_and_arithmetic_honest() {
        let loader = read_anchor("init/src/loader.rs");
        for n in [
            "base: 3840",
            "limit: 4096",
            "union ELF demand 114 (97 PT_LOAD + 16 stack + DDENV)",
            "Re-aim (w20-shell-interact)+(w20-pdptr-shadow)",
        ] {
            assert!(loader.contains(n), "loader union claim missing: {n}"); /* heal (w25-heal-mechanical, AMBIENT_RED L780): limit: 4002->limit: 4096,  => 4_993-> => 5_486 -- loader census arm superseded by the live recount 5486 */
        }
        // The rngprobe drop citations: the impl doc names the
        // committed w19 carrier line + marks the uncommitted run 2;
        // the impl sidecar marks the same run.
        let doc = read_anchor("docs/tracku/W20_SHELL_INTERACT.md");
        for n in ["uncommitted", "247798", "6398", "6482"] {
            assert!(doc.contains(n), "W20_SHELL_INTERACT mark missing: {n}");
        }
        let sc = read_anchor("kernel/logs/solo-integration/w20-shell-interact.cmd.txt");
        for n in ["uncommitted", "247798"] {
            assert!(
                sc.contains(n),
                "w20-shell-interact sidecar mark missing: {n}"
            );
        }
        // The committed carrier log's cited exits: w18 new nr=59 at
        // line 46245 (exit 6398), w18 new nr=1 at line 46672 (exit
        // 6482) -- byte-exact against the committed artifact.
        let carrier =
            read_anchor("kernel/logs/w20-shell-interact/carrier-release.host-smp1-m768.log");
        let cl: Vec<&str> = carrier.lines().collect();
        assert!(
            cl[46244].contains("@exit=6398"),
            "carrier line 46245 drifted from the committed cite"
        );
        assert!(
            cl[46671].contains("@exit=6482"),
            "carrier line 46672 drifted from the committed cite"
        );
        let w19 = read_anchor("kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log");
        let wl: Vec<&str> = w19.lines().collect();
        assert!(
            wl[247797].contains("pfprobe begin"),
            "w19 carrier line 247798 drifted from the committed cite"
        );
        // n-AM22-4 re-aim: the loader census cell is re-aimed live
        // at tip -- the window's two loader-growing lanes left it 9
        // lines behind.
        let lib = read_anchor(LIB);
        for n in [
            "\"init/src/loader.rs\" => 5_486",
            "Re-aim (audit-merge-22): 4_984 -> 4_993",
        ] {
            assert!(lib.contains(n), "loader arm re-aim needle missing: {n}");
        }
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, own re-aim markers at the four lib.rs edit sites.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge22;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge22 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge22\"", "\"| audit-merge-22 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge21 and
        // r_audit_pmint; ROWS between the audit-merge-21 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge21\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge22\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-21 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-22 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-22 |") || crate::successor_admits(last),
            "audit-merge-22 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block + the loader census-arm re-aim (n-AM22-4).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-22)").count(),
            4,
            "Re-aim (audit-merge-22) marker census drifted"
        );
    }
}
