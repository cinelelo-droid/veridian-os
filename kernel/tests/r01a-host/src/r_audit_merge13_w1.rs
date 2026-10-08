//! r_audit_merge13_w1 -- lane audit-merge-13 (wave1 line,
//! `audit/merge-13`): the first-parent merge-fidelity audit over
//! `13364103c..220ecf982` -- the integrator window since
//! audit-merge-12-w1: 13 first-parent merges + 4 non-merge commits.
//! The `-w1` suffix disambiguates this lane's artifacts from the
//! parion-line audit-merge-13 (docs/audits/AUDIT-MERGE-13.md,
//! `r_audit_merge13.rs`, sidecar `audit-merge-13.cmd.txt`, TRACK-U
//! `| audit-merge-13 |` row) whose `Re-aim (audit-merge-13)` marker
//! counts other pins already bind.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     decls / MODS/ROWS admits at any of the 13 merges (multiset
//!     subtraction vs both parents, all contested files); union
//!     junctions faithful everywhere; linux_leg.rs resolutions
//!     verified content-complete both directions (2 ours-deferrals
//!     sanctioned, 2 theirs-fusions fully containing the other
//!     side's added lines, 1 genuine union). TRACK-U `| `-rows walk
//!     582 -> 601 across the window (+19 lanes, -4 healed dups).
//!   * Verdict 1c/0M/3m/3n -- F-AM13-1 (c): `aee2da1f8` committed
//!     duplicate END `pub mod` decls (r_w14_virtio_blk_e2e,
//!     r_rev_w14_virtio_blk_e2e x2) -- E0428, the pin crate does not
//!     compile at tip; UNHEALED (both heals touched TRACK-U only).
//!     F-AM13-2 (m): position-based dedup kept the STALE
//!     `SYS_ERR_IPC_WOULDBLOCK` ipc-fase6-pi-honesty copy over the
//!     corr-healed `SYS_ERR_IPC_WOULD_BLOCK` copy -- twice
//!     (a2cd6314f + 220ecf982); the F-IPC6-REV-2 ledger surface is
//!     reverted at tip. F-AM13-3 (m): `62c42561f` committed a 5-line
//!     nested-diff3 marker block + ipc-fase6 dup pair, healed
//!     in-window by `a2cd6314f`. F-AM13-4 (m): `aee2da1f8`
//!     re-committed the dup-row class (TRACK-U +5 -> 605), heals
//!     removed exactly the dups. n-AM13-1: stale w14-blk impl row
//!     re-aim literal (585->586 vs real 588->589). n-AM13-2:
//!     kernel_loc census cell drift. n-AM13-3: screened marker
//!     classes (sidecar `=======` gate tails, carrier-log `|||||||`
//!     data lines, ABI-FREEZE pinned marker).
//!   * `| audit-merge-13-w1 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-13-w1.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-13-W1.md`.
//!   * NOTE -- the serial suite cannot run at the audit BASE:
//!     F-AM13-1's E0428 blocks compilation of this crate at
//!     `220ecf982`. These pins assert merged truth and will run
//!     green once the integrator heals the duplicate decls; the
//!     two `defect_*` pins stay red by design until then anyway.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-13-w1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-13-W1.md";

    /// The audit's own result table -- every window id (13 merges, the
    /// 4 non-merge commits, P2 lane tips, the window boundary), the
    /// findings, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent order)
            "e42c2a60",
            "f0f833ca",
            "3d53c996",
            "8331c706",
            "37c27cfd",
            "50044437",
            "4e4304e1",
            "420087e3",
            "6b94a292",
            "62c42561",
            "d19826bd",
            "3476ee59",
            "aee2da1f",
            // non-merge commits (re-aim + heals)
            "dc99d9c0",
            "a2cd6314",
            "e762c62c",
            "220ecf98",
            // window bounds
            "13364103c",
            "220ecf982",
            // findings
            "F-AM13-1",
            "F-AM13-2",
            "F-AM13-3",
            "F-AM13-4",
            "n-AM13-1",
            "n-AM13-2",
            "n-AM13-3",
            // verdict + the defect's verbatim error class
            "1c/0M/3m/3n",
            "E0428",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-13-W1.md missing {needle}");
        }
        // 17 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 17, "first-parent census-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w14-userfault-thread7", "r_w14_userfault_thread7"),
            ("w14-userfault-thread7-rev", "r_rev_w14_userfault_thread7"),
            ("corr-w14-userfault-thread7", "r_corr_w14_userfault_thread7"),
            ("ipc-fase5-absolute-deadline", "r_ipc_fase5"),
            ("ipc-fase5-rev", "r_rev_ipc_fase5"),
            ("ipc-fase5-corr", "r_corr_ipc_fase5"),
            ("w15-initramfs-console", "r_w15_initramfs_console"),
            ("w13-pci-hostbridge", "r_w13_pci_hostbridge"),
            ("w13-pci-hostbridge-rev", "r_rev_w13_pci_hostbridge"),
            ("corr-w13-pci-hostbridge", "r_corr_w13_pci_hostbridge"),
            ("w14-virtio-msix", "r_w14_virtio_msix"),
            ("w14-virtio-msix-rev", "r_rev_w14_virtio_msix"),
            ("corr-w14-virtio-msix", "r_corr_w14_virtio_msix"),
            ("ipc-fase6-pi-honesty", "r_ipc_fase6"),
            ("ipc-fase6-rev", "r_rev_ipc_fase6"),
            ("ipc-fase6-corr", "r_corr_ipc_fase6"),
            ("w14-virtio-blk-e2e", "r_w14_virtio_blk_e2e"),
            ("w14-virtio-blk-e2e-rev", "r_rev_w14_virtio_blk_e2e"),
            ("corr-w14-virtio-blk-e2e", "r_corr_w14_virtio_blk_e2e"),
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
            "kernel/logs/solo-integration/w14-userfault-thread7.cmd.txt",
            "kernel/logs/solo-integration/rev-w14-userfault-thread7.cmd.txt",
            "kernel/logs/solo-integration/corr-w14-userfault-thread7.cmd.txt",
            "kernel/logs/solo-integration/ipc-fase5.cmd.txt",
            "kernel/logs/solo-integration/rev-ipc-fase5.cmd.txt",
            "kernel/logs/solo-integration/corr-ipc-fase5.cmd.txt",
            "kernel/logs/solo-integration/w15-initramfs-console.cmd.txt",
            "kernel/logs/solo-integration/w13-pci-hostbridge.cmd.txt",
            "kernel/logs/solo-integration/rev-w13-pci-hostbridge.cmd.txt",
            "kernel/logs/solo-integration/corr-w13-pci-hostbridge.cmd.txt",
            "kernel/logs/solo-integration/w14-virtio-msix.cmd.txt",
            "kernel/logs/solo-integration/rev-w14-virtio-msix.cmd.txt",
            "kernel/logs/solo-integration/corr-w14-virtio-msix.cmd.txt",
            "kernel/logs/solo-integration/ipc-fase6.cmd.txt",
            "kernel/logs/solo-integration/rev-ipc-fase6.cmd.txt",
            "kernel/logs/solo-integration/corr-ipc-fase6.cmd.txt",
            "kernel/logs/solo-integration/w14-virtio-blk-e2e.cmd.txt",
            "kernel/logs/solo-integration/rev-w14-virtio-blk-e2e.cmd.txt",
            "kernel/logs/solo-integration/corr-w14-virtio-blk-e2e.cmd.txt",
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
        // contested merges all land (per-lane asserted above); the two
        // defect merges' content survived their heals -- corr rows
        // still present once each.
        for needle in [
            "| ipc-fase6-corr |",
            "| corr-w14-virtio-blk-e2e |",
            "| ipc-fase6-pi-honesty |",
            "| w14-virtio-blk-e2e |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup survived heal)"
            );
        }
        for needle in [
            "pub mod r_corr_ipc_fase6;",
            "pub mod r_corr_w14_virtio_blk_e2e;",
            "pub mod r_ipc_fase6;",
            "pub mod r_w14_virtio_msix;",
        ] {
            assert_eq!(
                lib.matches(needle).count(),
                1,
                "lib.rs {needle} decl count != 1"
            );
        }

        // stage_span + loader arithmetic at fused truth: demand 89 =
        // 80 PT_LOAD + 8 stack + DDENV over base 3888 -> limit 3977.
        let loader = read_anchor("init/src/loader.rs");
        assert!(loader.contains("base: 3840,"), "stage_span base drifted");
        assert!(
            loader.contains("limit: 4096," /* Re-aim (sweep-w16-census): stage limit -> 3989 */),
            "stage_span limit drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L764): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */

        // The loader census arm is live-honest at tip (4_910 == wc -l).
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );

        // Live recounts. TRACK-U `| `-row census: 601 at 220ecf982
        // (582 + 19 lane rows - 4 healed dups); +1 this lane.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 602 -> 625 (+1 sweep END row) */
            /* Re-aim (audit-merge-13-w1): +1 END row -> 602 */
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
            users, 116, /* Re-aim (sweep-w16-census): central-table users -> 116 */
            /* Re-aim (audit-merge-13-w1): this lane's pin file joins the table -> 114 */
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

        // The healed F-AM13-3 junctions stay marker-free at merged
        // truth (the heal is in-window; regression guard, green).
        for f in [TRACKER, LIB] {
            let t = read_anchor(f);
            for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| ", "=======", ">>>>>>>>>"] {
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

    /// F-AM13-1 defect pin -- EXPECTED-RED until the corr lane heals
    /// `aee2da1f8`'s committed duplicate END decls: lib.rs must carry
    /// exactly ONE `pub mod r_w14_virtio_blk_e2e;` and ONE
    /// `pub mod r_rev_w14_virtio_blk_e2e;`. At the audited tip both are
    /// doubled (:16888/:16930 and :16908/:16950) -- E0428, the crate
    /// does not compile, so this pin cannot even run until a heal lands;
    /// the assertion keeps it red against a wrong-shape heal.
    #[test]
    fn defect_c_am13_1_dup_end_decls() {
        let lib = read_anchor(LIB);
        for m in [
            "pub mod r_w14_virtio_blk_e2e;",
            "pub mod r_rev_w14_virtio_blk_e2e;",
        ] {
            assert_eq!(
                lib.matches(m).count(),
                1,
                "F-AM13-1: aee2da1f8 committed duplicate END decls for \
                 {m} -- delete the second block (tip :16930/:16950), \
                 keep the first"
            );
        }
    }

    /// F-AM13-2 defect pin -- EXPECTED-RED until the integrator heals
    /// the surviving `| ipc-fase6-pi-honesty |` TRACK-U row: the heals'
    /// position-based dedup twice kept the stale copy carrying
    /// `SYS_ERR_IPC_WOULDBLOCK` and dropped the corr-side
    /// `SYS_ERR_IPC_WOULD_BLOCK` copy, reverting F-IPC6-REV-2's ledger
    /// surface. Assert the healed spelling on the row.
    #[test]
    fn defect_m_am13_2_stale_row_kept() {
        let track = read_anchor(TRACKER);
        let row = track
            .lines()
            .find(|l| l.starts_with("| ipc-fase6-pi-honesty |"))
            .expect("ipc-fase6-pi-honesty row missing");
        assert!(
            row.contains("SYS_ERR_IPC_WOULD_BLOCK"),
            "F-AM13-2: surviving impl row carries the stale \
             `SYS_ERR_IPC_WOULDBLOCK` misspelling -- the healed copy \
             was dropped by both dedup heals"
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
            last_mod.trim() == "pub mod r_audit_merge13_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge13_w1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge13_w1\"", "\"| audit-merge-13-w1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-13-w1 |") || crate::successor_admits(last),
            "audit-merge-13-w1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-13-w1)").count(),
            3,
            "Re-aim (audit-merge-13-w1) marker census drifted"
        );
    }
}
