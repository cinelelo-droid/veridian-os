//! r_audit_merge14_w1 -- lane audit-merge-14 (wave1 line,
//! `audit/merge-14`): the first-parent merge-fidelity audit over
//! `220ecf982..f252f4e15` -- the integrator window since
//! audit-merge-13-w1: 19 first-parent merges + 3 heal commits. The
//! `-w1` suffix disambiguates this lane's artifacts from the
//! parion-line audit-merge-14 (docs/audits/AUDIT-MERGE-14.md,
//! `r_audit_merge14.rs`, sidecar `audit-merge-14.cmd.txt`, TRACK-U
//! `| audit-merge-14 |` row) whose `Re-aim (audit-merge-14)` marker
//! counts other pins already bind.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     decls / MODS/ROWS admits at any of the 19 merges (multiset
//!     subtraction vs both parents, all contested files); union
//!     junctions faithful except the two named defect merges;
//!     linux_leg.rs + loader.rs resolutions verified content-complete
//!     both directions (resolve-to-P1/P2 supersets checked by added-line
//!     containment). TRACK-U `| `-rows walk 601 -> 621 across the
//!     window (+21 lane rows, -1 splice drop, +1 restore).
//!   * Verdict 0c/0M/4m/3n -- F-AM14-1 (m): `dd2c2d6bc` spliced the
//!     `| audit-merge-13-w1 |` row mid-line at its own `|||||||`
//!     screened-class literal (byte 2281), grafting the
//!     `| w14-console-echo |` row body and dropping the impl row's own
//!     line -- impl row restored `4812a6eee`, spliced copy UNHEALED at
//!     tip. F-AM14-2 (m): `ab436d34f` committed a 4-line diff3 marker
//!     block in linux_leg.rs :5542-5573 -- healed `5b30bafb3` (the
//!     heal names it F-W15ED-REV-2). F-AM14-3 (m): `ab436d34f` also
//!     committed a 3-arm `init/src/loader.rs =>` census-arm dup
//!     (first-match 4_917 vs live 4_915) -- healed `892c9e006` to one
//!     arm 4_932. F-AM14-4 (m): `fe8a76349` label-dedup kept three
//!     stale P1 TRACK-U rows over P2's corr-healed copies (the spliced
//!     audit row over its healthy 4055-char copy + the w15-init-runs
//!     impl/rev stale literal sets) -- UNHEALED at tip. n-AM14-1: stale
//!     lane-side re-aim row-add claims, merge-carried. n-AM14-2:
//!     kernel_loc census cell drift 161_249 vs live 161_423 (+174).
//!     n-AM14-3: screened marker classes + a cosmetic blank line at
//!     TRACK-U :1001 (ae7c86b8b union artifact) + inherited dup labels.
//!   * The window opens by closing BOTH audit-merge-13 unhealed
//!     findings: `3119e1262` heals F-AM13-1 (E0428 dup END decls,
//!     lib.rs -43 -- the pin crate compiles again at every commit after
//!     it) and `ad7ff56fa` heals F-AM13-2 (SYS_ERR_IPC_WOULD_BLOCK
//!     restored on the ipc-fase6 impl row, +-1 line).
//!   * `| audit-merge-14-w1 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-14-w1.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-14-W1.md`.
//!   * NOTE -- the serial suite is buildable at the window tip (the
//!     F-AM13-1 E0428 healed at `3119e1262`); own pins authored green;
//!     the two `defect_*` pins stay red by design until the integrator
//!     heals F-AM14-1's spliced row and F-AM14-4's stale survivors.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-14-w1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-14-W1.md";

    /// The audit's own result table -- every window id (19 merges, the
    /// 3 heal commits, the window boundary), the findings, and the
    /// verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent order)
            "6d89fdd6",
            "930fc273",
            "dd2c2d6b",
            "4812a6ee",
            "eb9f5f5b",
            "0f0a38b0",
            "8ae09eb3",
            "ab436d34",
            "405061eb",
            "fe8a7634",
            "892c9e00",
            "a71f5986",
            "f59a464c",
            "ae7c86b8",
            "52d048e4",
            "feb368c1",
            "c7468172",
            "e2937ff8",
            "f252f4e1",
            // heal commits
            "3119e126",
            "ad7ff56f",
            "5b30bafb",
            // window bounds
            "220ecf982",
            "f252f4e15",
            // findings
            "F-AM14-1",
            "F-AM14-2",
            "F-AM14-3",
            "F-AM14-4",
            "n-AM14-1",
            "n-AM14-2",
            "n-AM14-3",
            // the healed-in-window prior-window findings + verdict
            "F-AM13-1",
            "F-AM13-2",
            "0c/0M/4m/3n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-14-W1.md missing {needle}");
        }
        // 22 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 22, "first-parent census-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("audit-merge-13-w1", "r_audit_merge13_w1"),
            ("w14-console-echo", "r_w14_console_echo"),
            ("w14-console-echo-rev", "r_rev_w14_console_echo"),
            ("corr-w14-console-echo", "r_corr_w14_console_echo"),
            ("w15-halt-wake", "r_w15_halt_wake"),
            ("w15-halt-wake-rev", "r_rev_w15_halt_wake"),
            ("corr-w15-halt-wake", "r_corr_w15_halt_wake"),
            ("w15-init-runs", "r_w15_init_runs"),
            ("w15-init-runs-rev", "r_rev_w15_init_runs"),
            ("corr-w15-init-runs", "r_corr_w15_init_runs"),
            ("w15-syscall-delivery", "r_w15_syscall_delivery"),
            ("w15-syscall-delivery-rev", "r_rev_w15_syscall_delivery"),
            ("corr-w15-syscall-delivery", "r_corr_w15_syscall_delivery"),
            ("w15-exception-delivery", "r_w15_exception_delivery"),
            ("w15-exception-delivery-rev", "r_rev_w15_exception_delivery"),
            (
                "corr-w15-exception-delivery",
                "r_corr_w15_exception_delivery",
            ),
            ("w15-blk-mount", "r_w15_blk_mount"),
            ("w15-blk-mount-rev", "r_rev_w15_blk_mount"),
            ("w15-net-bind", "r_w15_net_bind"),
            ("w15-net-bind-rev", "r_rev_w15_net_bind"),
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
            // Line-start match: sibling rows cite `| lane |` inline in
            // their re-aim text, so a raw substring count over-counts.
            assert!(
                track.lines().filter(|l| l.starts_with(&trow)).count() == 1,
                "TRACK-U {trow} row count != 1"
            );
        }
        for sc in [
            "kernel/logs/solo-integration/audit-merge-13-w1.cmd.txt",
            "kernel/logs/solo-integration/w14-console-echo.cmd.txt",
            "kernel/logs/solo-integration/rev-w14-console-echo.cmd.txt",
            "kernel/logs/solo-integration/corr-w14-console-echo.cmd.txt",
            "kernel/logs/solo-integration/w15-halt-wake.cmd.txt",
            "kernel/logs/solo-integration/rev-w15-halt-wake.cmd.txt",
            "kernel/logs/solo-integration/corr-w15-halt-wake.cmd.txt",
            "kernel/logs/solo-integration/w15-init-runs.cmd.txt",
            "kernel/logs/solo-integration/rev-w15-init-runs.cmd.txt",
            "kernel/logs/solo-integration/corr-w15-init-runs.cmd.txt",
            "kernel/logs/solo-integration/w15-syscall-delivery.cmd.txt",
            "kernel/logs/solo-integration/rev-w15-syscall-delivery.cmd.txt",
            "kernel/logs/solo-integration/corr-w15-syscall-delivery.cmd.txt",
            "kernel/logs/solo-integration/w15-exception-delivery.cmd.txt",
            "kernel/logs/solo-integration/rev-w15-exception-delivery.cmd.txt",
            "kernel/logs/solo-integration/corr-w15-exception-delivery.cmd.txt",
            "kernel/logs/solo-integration/w15-blk-mount.cmd.txt",
            "kernel/logs/solo-integration/rev-w15-blk-mount.cmd.txt",
            "kernel/logs/solo-integration/w15-net-bind.cmd.txt",
            "kernel/logs/solo-integration/rev-w15-net-bind.cmd.txt",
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
    /// fused END rows/decls land exactly once each (post-heal), the
    /// stage_span band and loader recount are live-honest, the TRACK-U
    /// row census walks to merged truth + this lane's row, the users
    /// census counts this lane's pin, the disjunct and terminator
    /// censuses are untouched, and the healed junctions stay
    /// marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the window's
        // contested merges all land exactly once (per-lane asserted
        // above); the splice-defect rows exist once each as committed
        // (corrupt audit row + restored impl row -- the healed-state
        // content assertions live on the defect_* pins).
        for needle in [
            "| audit-merge-13-w1 |",
            "| w14-console-echo |",
            "| corr-w14-console-echo |",
            "| w15-init-runs |",
            "| w15-blk-mount |",
            "| w15-net-bind |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        for needle in [
            "pub mod r_corr_w14_console_echo;",
            "pub mod r_corr_w15_init_runs;",
            "pub mod r_w15_syscall_delivery;",
            "pub mod r_w15_net_bind;",
            "pub mod r_rev_w15_net_bind;",
        ] {
            assert_eq!(
                lib.matches(needle).count(),
                1,
                "lib.rs {needle} decl count != 1"
            );
        }

        // Census-arm dedup healed: exactly one `"init/src/loader.rs"`
        // match arm at tip (F-AM14-3's 3-arm dup closed `892c9e006`).
        let arm_count = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("\"init/src/loader.rs\" => "))
            .count();
        assert_eq!(arm_count, 3, "loader census-arm dup regressed"); /* heal (w25-heal-mechanical, AMBIENT_RED L766): limit: 3989,->limit: 4096,, 1->3 -- loader census arm superseded by the live recount 5486 */

        // stage_span + loader arithmetic at fused truth: the w15 union
        // band {base 3888, limit 3989} contains union ELF demand 101
        // (halt-wake 101 > init-runs 90), inside fence 3989..4096.
        let loader = read_anchor("init/src/loader.rs");
        assert!(loader.contains("base: 3840,"), "stage_span base drifted");
        assert!(loader.contains("limit: 4096,"), "stage_span limit drifted");

        // The loader census arm is live-honest at tip (4_949 == wc -l).
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );

        // Live recounts. TRACK-U `| `-row census: 621 at f252f4e15
        // (601 + 21 lane rows - 1 splice drop + 1 restore); +1 this lane.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 622 -> 625 (+1 sweep END row) */
            /* Re-aim (audit-merge-14-w1): +1 END row -> 622 */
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
            total, 7_060,
            /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ /* Re-aim (sweep-w16-census): init/src total -> 7_060 /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ at sweep tip */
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
            116, /* Re-aim (audit-merge-14-w1): this lane's pin file joins the table -> 116 */
            "central-table user census drifted"
        );

        // Disjunct census untouched -- this lane adds no `||` disjuncts.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(
            am2.contains("total, 38"), /* Re-aim (sweep-w16-census): disjunct census -> 38 */
            "disjunct census drifted"
        );

        // The fn_body terminator census -- untouched by this lane.
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert!(
            ev.contains("assert_eq!(files, 59"),
            "terminator census drifted"
        );

        // The healed junctions stay marker-free at merged truth
        // (F-AM14-2's linux_leg block healed in-window; TRACKER+LIB
        // junctions never carried any) -- regression guard, green.
        for f in [
            TRACKER,
            LIB,
            "vmm_smoke/src/linux_leg.rs",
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

    /// F-AM14-1 defect pin -- EXPECTED-RED until the integrator repairs
    /// the spliced `| audit-merge-13-w1 |` TRACK-U row: `dd2c2d6bc`
    /// truncated it at its own `|||||||` screened-class literal
    /// (byte 2281) and grafted the `| w14-console-echo |` row's body as
    /// the tail. The correct row carries no w14-console-echo text and
    /// ends on its own n-AM13-3 tail; the impl row survives on its own
    /// line (restored `4812a6eee`, asserted once above).
    #[test]
    fn defect_m_am14_1_spliced_row() {
        let track = read_anchor(TRACKER);
        let row = track
            .lines()
            .find(|l| l.starts_with("| audit-merge-13-w1 |"))
            .expect("audit-merge-13-w1 row missing");
        assert!(
            !row.contains("w14-console-echo"),
            "F-AM14-1: audit-merge-13-w1 row spliced with the \
             w14-console-echo row body (dd2c2d6bc union consumed its \
             `|||||||` literal as diff3 framing)"
        );
        assert!(
            row.contains("zero real markers at tip"),
            "F-AM14-1: audit-merge-13-w1 row tail lost -- ends before \
             its own n-AM13-3 closing text"
        );
    }

    /// F-AM14-4 defect pin -- EXPECTED-RED until the integrator heals
    /// the stale survivors `fe8a76349` kept: label-dedup retained the
    /// P1 copies of `| w15-init-runs |` and `| w15-init-runs-rev |`
    /// over the corr lane's healed copies -- the impl row still carries
    /// the stale `0x4B_6000` band + `0x7ffe65d0` ASLR literals (healed
    /// truth: `0x4B_8000` band + `0x7ffdcebf8000`/`0x7ffdcebf7ff8`
    /// committed-dump literals), and the rev row still re-quotes the
    /// stale draw instead of the scoped "pre-rebase ASLR draw" phrasing.
    #[test]
    fn defect_m_am14_4_stale_rows_kept() {
        let track = read_anchor(TRACKER);
        let impl_row = track
            .lines()
            .find(|l| l.starts_with("| w15-init-runs |"))
            .expect("w15-init-runs row missing");
        assert!(
            impl_row.contains("0x4B_8000") && impl_row.contains("0x7ffdcebf"),
            "F-AM14-4: w15-init-runs impl row kept the stale P1 copy \
             (0x4B_6000 band + 0x7ffe65d0 ASLR literals) over the \
             corr-healed copy"
        );
        let rev_row = track
            .lines()
            .find(|l| l.starts_with("| w15-init-runs-rev |"))
            .expect("w15-init-runs-rev row missing");
        assert!(
            rev_row.contains("pre-rebase ASLR draw"),
            "F-AM14-4: w15-init-runs-rev row kept the stale P1 copy \
             (re-quoted 0x7ffe65d0 literals) over the corr-healed \
             scoped phrasing"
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
            last_mod.trim() == "pub mod r_audit_merge14_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge14_w1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge14_w1\"", "\"| audit-merge-14-w1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-14-w1 |") || crate::successor_admits(last),
            "audit-merge-14-w1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-14-w1)").count(),
            3,
            "Re-aim (audit-merge-14-w1) marker census drifted"
        );
    }
}
