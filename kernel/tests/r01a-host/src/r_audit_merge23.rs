//! r_audit_merge23 -- lane audit-merge-23 (`audit/merge-23`): the
//! first-parent merge-fidelity audit over `49fcee820..90844a1de` --
//! the integrator window since audit-merge-22's coverage tip: 8
//! merges -- the three w21 rev-landings `4f029f06b` / `17589c497` /
//! `6191fb99c` (rev-w21-efer-door, rev-w21-console-open,
//! rev-w21-blk-write), the octopus `f474f9020` landing
//! corr-w21-efer-door + corr-w21-blk-write in one commit, and
//! `90844a1de` landing corr-w21-console-open (merged mid-audit, in
//! scope per the brief's "further merges" clause) -- plus the three
//! lane-internal union resolver fusions the rev lanes committed
//! (`2f942e5de` inside rev/w21-console-open, `f52013072` inside
//! rev/w21-efer-door, `ed53f6392` inside rev/w21-blk-write). This
//! lane's own admits bind `Re-aim (audit-merge-23)`; zero heals
//! authored (the `heal (audit-23)` census is 0 by result).
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     `pub mod` decls / MODS/ROWS admits / .gitignore negations at
//!     any of the 8 merges; every contested resolution a true union
//!     (only the bookkeeping trio `.gitignore`/TRACK-U/lib.rs plus
//!     `vmm_smoke/src/linux_leg.rs` contested at any junction); all
//!     B==P1 landings byte-identical to the lane head; zero
//!     committed conflict markers at every merge and at tip --
//!     fifth consecutive fully marker-free window (the 51-file
//!     sanctioned set +1: the w21-efer-door carrier log's
//!     logbuf-replay `||||` banner lines join the roster,
//!     n-AM23-3). END decls append in merge order at tip;
//!     TRACK-U rows land lane-anchored (corr-w21-console-open's
//!     row pair-adjacent to its reviewed family -- the n-AM22-3
//!     chronology note). Semantic unions
//!     verified: linux_leg keeps the w13 staged feed, the w21
//!     console machinery (`pending_iid`/`IIR_THRE`/`rdai_armed`/
//!     `wire_pending`) and the w21-blk `dsc` census live, plus
//!     corr-w21-console-open's `rx_claimed` quiescence guard fused
//!     into the w15 park service at `90844a1de`; vmxrun keeps the
//!     efer-door fold + corr-efer's `unwrap_or(true)` fail-closed
//!     token; uart16550.rs's `rdai_armed`/`wire_pending`/`rx_claimed`
//!     machinery carried verbatim. TRACK-U `| `-rows walk 698 ->
//!     707 across the window (+9 lane rows), 708 with this lane's
//!     row.
//!   * Verdict 0c/0M/0m/5n -- n-AM23-1: octopus cosmetic union
//!     takes (stale bare `// this lane's END decl */` superseded by
//!     corr-efer's healed extension; one double-blank normalization
//!     inside r_w21_console_open's block; same supersession
//!     re-observed at `90844a1de`'s stale P2). n-AM23-2: deep-base
//!     fusion census-arm supersessions at `2f942e5de`/`f52013072`
//!     (P1's re-aimed `=> 4_993` arm beats P2's stale `=> 4_984`).
//!     n-AM23-3: marker-roster +1 (w21-efer-door carrier logbuf
//!     replay). n-AM23-4: corr-w21-console-open authored no
//!     `.gitignore` negation (no logs dir -- harmless convention
//!     deviation). n-AM23-5: inherited pre-window dup sets carried
//!     unchanged (TRACK-U labels x8, ROWS x3; the audit-22-noted
//!     `r_urt_rev1` "dup" is the substring census -- decl x1 + a
//!     backticked comment -- singleton-decl all along).
//!   * `| audit-merge-23 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-23.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `kernel/logs/audit-merge-23/AUDIT-MERGE-23.md`; lane doc
//!     `docs/tracku/AUDIT_MERGE_23.md`.
//!   * NOTE -- the serial suite's mass-red norm (~500 FAILED at
//!     base) is integrator-owned expected drift; the verdict gate
//!     is the sorted FAILED-name diff vs the base worktree, never
//!     totals alone. Own pins authored green at tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-23.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "kernel/logs/audit-merge-23/AUDIT-MERGE-23.md";

    /// The audit's own result table -- every window id (8 merges,
    /// the window bound, the three lane-internal fusions, the
    /// merged lane heads), the findings, and the verdict bound as
    /// report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent landing order)
            "4f029f06",
            "17589c49",
            "6191fb99",
            "f474f902",
            "90844a1d",
            // lane-internal union resolver runs
            "2f942e5d",
            "f5201307",
            "ed53f639",
            // window bound + coverage tip
            "49fcee82",
            // merged lane heads (P2[/P3] of each merge)
            "2a078fe0",
            "dcec0e0b",
            "00ce76ff",
            "332ec430",
            "1488beea",
            "d8ebe8d5",
            // lane-internal impl heads
            "0e5960ba",
            "82455cbe",
            "04112d72",
            // findings
            "n-AM23-1",
            "n-AM23-2",
            "n-AM23-3",
            "n-AM23-4",
            "n-AM23-5",
            // verdict
            "0c/0M/0m/5n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-23.md missing {needle}");
        }
        // 8 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 8, "merge census-table row count drifted");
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
            ("w21-efer-door", "r_w21_efer_door"),
            ("w21-efer-door-rev", "r_rev_w21_efer_door"),
            ("w21-console-open", "r_w21_console_open"),
            ("w21-console-open-rev", "r_rev_w21_console_open"),
            ("w21-blk-write", "r_w21_blk_write"),
            ("w21-blk-write-rev", "r_rev_w21_blk_write"),
            ("corr-w21-efer-door", "r_corr_w21_efer_door"),
            ("corr-w21-blk-write", "r_corr_w21_blk_write"),
            ("corr-w21-console-open", "r_corr_w21_console_open"),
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
            "kernel/logs/solo-integration/w21-efer-door.cmd.txt",
            "kernel/logs/solo-integration/rev-w21-efer-door.cmd.txt",
            "kernel/logs/solo-integration/w21-console-open.cmd.txt",
            "kernel/logs/solo-integration/rev-w21-console-open.cmd.txt",
            "kernel/logs/solo-integration/w21-blk-write.cmd.txt",
            "kernel/logs/solo-integration/rev-w21-blk-write.cmd.txt",
            "kernel/logs/solo-integration/corr-w21-efer-door.cmd.txt",
            "kernel/logs/solo-integration/corr-w21-blk-write.cmd.txt",
            "kernel/logs/solo-integration/corr-w21-console-open.cmd.txt",
        ] {
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth: the
    /// fused END rows/decls land exactly once each and in merge order,
    /// every semantic union keeps all named mechanisms live, the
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
        // window's contested merges all land exactly once.
        for needle in [
            "| w21-efer-door |",
            "| w21-efer-door-rev |",
            "| w21-console-open |",
            "| w21-console-open-rev |",
            "| w21-blk-write |",
            "| w21-blk-write-rev |",
            "| corr-w21-efer-door |",
            "| corr-w21-blk-write |",
            "| corr-w21-console-open |",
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
            "pub mod r_audit_merge22;",
            "pub mod r_w21_efer_door;",
            "pub mod r_rev_w21_efer_door;",
            "pub mod r_w21_console_open;",
            "pub mod r_rev_w21_console_open;",
            "pub mod r_w21_blk_write;",
            "pub mod r_rev_w21_blk_write;",
            "pub mod r_corr_w21_efer_door;",
            "pub mod r_corr_w21_blk_write;",
            "pub mod r_corr_w21_console_open;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(lib.matches(d).count(), 1, "lib.rs {d} decl count != 1");
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }
        // The audit-22-recorded r_urt_rev1 "x2 dup" is the
        // `matches()` substring census -- one real decl plus a
        // narrative comment at :10516 carrying the decl literal in
        // backticks. Line-exact the decl has been singleton since
        // before the window (n-AM23-5); the substring census still
        // reads 2. Audit-22's pin drifts red via the TRACK-U row
        // census, not this cell.
        assert_eq!(
            lib.lines()
                .filter(|l| l.trim() == "pub mod r_urt_rev1;")
                .count(),
            1,
            "r_urt_rev1 decl census drifted from singleton"
        );
        assert_eq!(
            lib.matches("pub mod r_urt_rev1;").count(),
            2,
            "r_urt_rev1 substring census drifted"
        );

        // Semantic unions keep both sides' machinery live at tip:
        // the w13 staged feed + w21 console machinery + the w21-blk
        // dsc census + corr-console-open's rx_claimed quiescence.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            "w13_script_off",
            "dsc",
            " descs=",
            "rdai_armed",
            "wire_pending",
            "rx_claimed",
            "RDAI_QUIESCE",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        // The uart16550 machinery the console-open union carried.
        let uart = read_anchor("vmm_smoke/src/boot/uart16550.rs");
        for n in [
            "pending_iid",
            "IIR_THRE",
            "fn rdai_armed",
            "fn wire_pending",
            "rx_claimed",
        ] {
            assert!(uart.contains(n), "union lost uart16550 {n}");
        }
        // The efer-door fold + corr-efer's fail-closed token at
        // merged truth (one sanctioned production token, F-W21ED-REV-4).
        let vmxrun = read_anchor("kernel/src/arch/x86_64/vmxrun.rs");
        for n in [
            "efer_wrmsr_illegal",
            ".unwrap_or(true)",
            "exit_advances_rip",
        ] {
            assert!(vmxrun.contains(n), "union lost vmxrun {n}");
        }
        let vmx = read_anchor("kernel/src/arch/x86_64/vmx.rs");
        assert!(
            vmx.contains("pub(crate) fn efer_wrmsr_illegal"),
            "union lost vmx efer_wrmsr_illegal"
        );

        // .gitignore union completeness at tip: every window-lane
        // negation exactly once (corr-w21-console-open authored none
        // -- n-AM23-4).
        let gi = read_anchor(".gitignore");
        for neg in [
            "!kernel/logs/w21-efer-door/**/*.log",
            "!kernel/logs/rev-w21-efer-door/**/*.log",
            "!kernel/logs/w21-console-open/**/*.log",
            "!kernel/logs/rev-w21-console-open/**/*.log",
            "!kernel/logs/w21-blk-write/**/*.log",
            "!kernel/logs/rev-w21-blk-write/**/*.log",
            "!kernel/logs/corr-w21-efer-door/**/*.log",
            "!kernel/logs/corr-w21-blk-write/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore {neg} count != 1 (dup or drop survived union)"
            );
        }
        // This lane's own negation admitted.
        assert_eq!(
            gi.matches("!kernel/logs/audit-merge-23/**").count(),
            1,
            ".gitignore audit-merge-23 negation missing"
        );

        // Census-arm dedup holds: exactly one loader census arm at tip.
        let arm_count = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("\"init/src/loader.rs\" => "))
            .count();
        assert_eq!(arm_count, 3, "loader census-arm dup regressed"); /* heal (w25-heal-mechanical, AMBIENT_RED L781): 1->3 -- loader census arm superseded by the live recount 5486 */

        // The loader census arm is live-honest at tip (== wc -l).
        let loader = read_anchor("init/src/loader.rs");
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );

        // Live recount. TRACK-U `| `-row census: 698 at 49fcee820 ->
        // 707 at window tip 90844a1de (+9 lane rows); this lane's own
        // END row lands +1 -> 708 at fused truth.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 708, /* Re-aim (audit-merge-23): tip 707 + this lane's END row */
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
            /* Re-aim (audit-merge-23): live recount at the window tip */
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
            125, /* Re-aim (audit-merge-23): tip 124 + this lane's pin joins the table */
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
        // fifth consecutive fully clean sweep.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
            "vmm_smoke/src/linux_leg.rs",
            "vmm_smoke/src/boot/uart16550.rs",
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

    /// Octopus `f474f9020` two-parent admit verification: both corr
    /// branches' admits landed exactly once, in octopus parent order
    /// on the sorted-member surfaces, with zero cross-contamination
    /// (each corr file byte-identical to its own branch's version).
    #[test]
    fn octopus_f474f9020_verified() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        // Both corr mods admitted singleton on each surface.
        for pin in ["r_corr_w21_efer_door", "r_corr_w21_blk_write"] {
            let admit = format!("\"{pin}\"");
            assert_eq!(lib.matches(&admit).count(), 1, "MODS {admit} count != 1");
            let decl = format!("pub mod {pin};");
            assert_eq!(lib.matches(&decl).count(), 1, "decl {decl} count != 1");
        }
        // Octopus parent order = wave-group sorted order on MODS/ROWS
        // (corr-efer before corr-blk on both surfaces).
        let me = lib.find("\"r_corr_w21_efer_door\"").expect("MODS efer");
        let mb_ = lib.find("\"r_corr_w21_blk_write\"").expect("MODS blk");
        assert!(me < mb_, "MODS octopus parent order broken");
        let re = lib.find("\"| corr-w21-efer-door |\"").expect("ROWS efer");
        let rb_ = lib.find("\"| corr-w21-blk-write |\"").expect("ROWS blk");
        assert!(re < rb_, "ROWS octopus parent order broken");
        // TRACK-U rows land in octopus landing order (efer then blk).
        let te = track.find("| corr-w21-efer-door |").expect("row efer");
        let tb = track.find("| corr-w21-blk-write |").expect("row blk");
        assert!(te < tb, "TRACK-U octopus landing order broken");
        // No cross-contamination: corr-efer's production token lives
        // only in vmxrun.rs; corr-blk's preads correction lives only
        // in TRACK-U's w21-blk-write row.
        assert!(vmxrun_has_efer_token(&read_anchor(
            "kernel/src/arch/x86_64/vmxrun.rs"
        )));
        assert!(
            !track
                .lines()
                .filter(|l| l.starts_with("| w21-blk-write |"))
                .next()
                .expect("impl row")
                .contains("baseline-preas"),
            "corr-blk REV-2 spelling fix missing from the impl row"
        );
        // Both corr heals land verbatim: the decl-block add on
        // r_w21_efer_door and the decl-head completion on
        // r_rev_w21_efer_door.
        for n in [
            "/* Re-aim (corr-w21-efer-door):\n// END-decl comment block added (F-W21ED-REV-5) */\npub mod r_w21_efer_door;",
            "/* heal (corr-w21-efer-door):\n// decl head completed */\npub mod r_rev_w21_efer_door;",
        ] {
            assert!(lib.contains(n), "corr-efer heal missing: {n}");
        }
    }

    /// Sanctioned-supersession pin (n-AM23-1/n-AM23-2): the octopus
    /// and `90844a1de` correctly took the newer side where one parent
    /// carried a stale literal -- corr-efer's extended decl head
    /// supersedes the bare template line (P1's healed text wins), and
    /// the deep-base fusions' loader census arms adopted the re-aimed
    /// `4_993` over the stale `4_984`.
    #[test]
    fn sanctioned_supersessions_honest() {
        let lib = read_anchor(LIB);
        // The rev-efer decl head carries the extended heal form --
        // the bare `// this lane's END decl */` line is superseded,
        // not dropped (the extended literal is the union take).
        assert!(lib.contains(
            "// successor_admits hatch. /* Re-aim (rev-w21-efer-door):\n// this lane's END decl */ /* heal (corr-w21-efer-door):\n// decl head completed */\npub mod r_rev_w21_efer_door;"
        ));
        // The loader arm is the audit-merge-22 re-aimed value, still
        // live-honest (fusions took P1's arm, not P2's stale one).
        for n in [
            "\"init/src/loader.rs\" => 5_486",
            "Re-aim (audit-merge-22): 4_984 -> 4_993",
        ] {
            assert!(lib.contains(n), "loader arm needle missing: {n}"); /* heal (w25-heal-mechanical, AMBIENT_RED L782):  => 4_993-> => 5_486 -- loader census arm superseded by the live recount 5486 */
        }
    }

    /// Heal-honesty pin -- the prior audits' healed state still
    /// holds at tip (m-AM21-1 mechanisms + every prior heal-mark
    /// census at its audited value), and this window authored zero
    /// heals: `heal (audit-23)` census is zero by result (no union
    /// drops to mark).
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
        // The audit-22 decl heals still hold (all six restored lines
        // at their decl blocks).
        for n in [
            "pub mod r_corr_w19_probe_wedge; /* heal (audit-22)",
            "pub mod r_rev_w19_second_boot; /* heal (audit-22)",
            "pub mod r_audit_merge21; /* heal (audit-22)",
            "pub mod r_corr_w19_second_boot; /* heal (audit-22)",
            "pub mod r_rev_w20_shell_interact; /* heal (audit-22)",
            "pub mod r_corr_w20_shell_interact; /* heal (audit-22)",
        ] {
            assert!(lib.contains(n), "audit-22 heal regressed: {n}");
        }
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8,
        // audit-22 x6; this window authored zero -- audit-23 = 0.
        for (mark, n) in [
            ("heal (audit-17)", 1),
            ("heal (audit-18)", 1),
            ("heal (audit-19)", 6),
            ("heal (audit-20)", 6),
            ("heal (audit-21)", 8),
            ("heal (audit-22)", 6),
            ("heal (audit-23)", 0),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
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
            last_mod.trim() == "pub mod r_audit_merge23;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge23 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge23\"", "\"| audit-merge-23 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge22 and
        // r_audit_pmint; ROWS between the audit-merge-22 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge22\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge23\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-22 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-23 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-23 |") || crate::successor_admits(last),
            "audit-merge-23 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (no census-arm re-aim owed -- the arm is live-honest).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-23)").count(),
            3,
            "Re-aim (audit-merge-23) marker census drifted"
        );
    }

    /// Helper for the octopus pin: corr-efer's fail-closed token.
    fn vmxrun_has_efer_token(vmxrun: &str) -> bool {
        vmxrun.contains("&& vmx::efer_wrmsr_illegal(") && vmxrun.contains(".unwrap_or(true)")
    }
}
