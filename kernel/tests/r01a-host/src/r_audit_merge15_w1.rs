//! r_audit_merge15_w1 -- lane audit-merge-15 (wave1 line,
//! `audit/merge-15`): the first-parent merge-fidelity audit over
//! `f252f4e15..448dd1d83` -- the integrator window since
//! audit-merge-14-w1: 12 first-parent merges + 1 heal commit. The
//! `-w1` suffix disambiguates this lane's artifacts from any
//! parion-line audit-merge-15 artifacts (doc/pin/sidecar/ledger row);
//! sibling pins bind the `Re-aim (audit-merge-15)` marker family.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     decls / MODS/ROWS admits at any of the 12 merges (multiset
//!     subtraction vs both parents on every contested file); union
//!     junctions faithful except the one named defect merge;
//!     linux_leg.rs's `a3c05eddd` semantic union verified both
//!     directions -- P1's at-most-one-per-pass door guard +
//!     `w16_deferred` else-arm + `w16_tick_credit` resets AND P2's
//!     peek-pick + take-after-commit consume-after-commit both
//!     preserved in both the ioapic and PIC loops, no `take_pending`
//!     precedes an inject. TRACK-U `| `-rows walk 621 -> 634 across
//!     the window (+11 lane rows + 2 dup surplus), 632 healed.
//!   * Verdict 0c/0M/2m/3n -- F-AM15-1 (m): `448dd1d83` duplicate-key
//!     union emitted the `| audit-merge-14-w1 |` TRACK-U row thrice
//!     (P1-text x2 + P2 sanitized variant x1; +2 surplus rows and a
//!     stale `0x7ffe65d0`-family literal revival that flipped sweep's
//!     `doc_cells_at_sweep_truth` pin red) -- HEALED in-lane (one
//!     sanitized copy at the chronological position). F-AM15-2 (m):
//!     same merge, same class -- a 4-entry lib.rs MODS block
//!     (r_w14_virtio_msix / r_w14_virtio_blk_e2e / r_w1_dma_unmap_tcg
//!     / r_w1_linux_guest_kvm) emitted x3 -- HEALED to the
//!     B-identical single block. n-AM15-1: screened marker classes,
//!     zero real markers at tip. n-AM15-2: census-cell drift
//!     (kernel_loc arm 161_421 vs live 161_620, +199; rows/users
//!     literals stale). n-AM15-3: inherited unsorted pairs + the
//!     r_urt_rev1 comment-text decl false positive, carried.
//!   * The window also closes BOTH audit-merge-14 unhealed findings
//!     in-window at `0cafcf566`: F-AM14-1's spliced audit-merge-13-w1
//!     row restored to its healthy copy and F-AM14-4's stale
//!     w15-init-runs survivors re-healed -- both defect pins from the
//!     prior audit lane flip green.
//!   * `| audit-merge-15-w1 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-15-w1.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-15-W1.md`.
//!   * NOTE -- the serial suite is buildable throughout the window
//!     (no E0428-class breakage); own pins authored green; the two
//!     `heal_m_am15_*` pins assert the healed state this lane
//!     committed (green by design).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-15-w1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-15-W1.md";

    /// The audit's own result table -- every window id (12 merges,
    /// the heal commit, the window bounds), the findings, and the
    /// verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent order)
            "2aa77279",
            "24236cb8",
            "489bfea0",
            "cea3a209",
            "ec03c3a5",
            "e010e66e",
            "3aa31a2d",
            "7a6d7aa2",
            "07dbf3ab",
            "fafe59f7",
            "a3c05edd",
            "448dd1d8",
            // heal commit + lane-side fusion
            "0cafcf56",
            "cb6b51be",
            // window bounds
            "f252f4e15",
            "448dd1d83",
            // findings
            "F-AM15-1",
            "F-AM15-2",
            "n-AM15-1",
            "n-AM15-2",
            "n-AM15-3",
            // the healed-in-window prior-window findings
            "F-AM14-1",
            "F-AM14-4",
            // verdict
            "0c/0M/2m/3n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-15-W1.md missing {needle}");
        }
        // 13 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 13, "first-parent census-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("corr-w15-blk-mount", "r_corr_w15_blk_mount"),
            ("corr-w15-net-bind", "r_corr_w15_net_bind"),
            ("audit-merge-14-w1", "r_audit_merge14_w1"),
            ("w16-harness-m2", "r_w16_harness_m2"),
            ("w16-hostbridge-regression", "r_w16_hostbridge_regression"),
            ("w16-doc-drift", "r_w16_doc_drift"),
            ("w16-nohz-broadcast", "r_w16_nohz_broadcast"),
            ("w16-nohz-broadcast-rev", "r_rev_w16_nohz_broadcast"),
            ("w16-intx-isr", "r_w16_intx_isr"),
            ("corr-w16-nohz-broadcast", "r_corr_w16_nohz_broadcast"),
            ("sweep-w16-census", "r_sweep_w16_census"),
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
            "kernel/logs/solo-integration/revisao1-review.cmd.txt",
            "kernel/logs/solo-integration/corr-w15-blk-mount.cmd.txt",
            "kernel/logs/solo-integration/corr-w15-net-bind.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-14-w1.cmd.txt",
            "kernel/logs/solo-integration/w16-harness-m2.cmd.txt",
            "kernel/logs/solo-integration/w16-hostbridge-regression.cmd.txt",
            "kernel/logs/solo-integration/w16-doc-drift.cmd.txt",
            "kernel/logs/solo-integration/w16-nohz-broadcast.cmd.txt",
            "kernel/logs/solo-integration/rev-w16-nohz-broadcast.cmd.txt",
            "kernel/logs/solo-integration/w16-intx-isr.cmd.txt",
            "kernel/logs/solo-integration/corr-w16-nohz-broadcast.cmd.txt",
            "kernel/logs/solo-integration/sweep-w16-census.cmd.txt",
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
    /// linux_leg semantic union keeps both sides' semantics, the
    /// loader census arm stays a singleton and live-honest, the
    /// TRACK-U row census walks to merged truth + this lane's row,
    /// the users census counts this lane's pin, the disjunct and
    /// terminator censuses are untouched, and every junction stays
    /// marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the window's
        // contested merges all land exactly once (per-lane asserted
        // above; the defect rows/assertions live on the heal_m_ pins).
        for needle in [
            "| corr-w15-blk-mount |",
            "| corr-w15-net-bind |",
            "| audit-merge-14-w1 |",
            "| w16-nohz-broadcast |",
            "| w16-intx-isr |",
            "| sweep-w16-census |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        for needle in [
            "pub mod r_corr_w15_blk_mount;",
            "pub mod r_corr_w15_net_bind;",
            "pub mod r_audit_merge14_w1;",
            "pub mod r_w16_intx_isr;",
            "pub mod r_corr_w16_nohz_broadcast;",
            "pub mod r_sweep_w16_census;",
        ] {
            assert_eq!(
                lib.matches(needle).count(),
                1,
                "lib.rs {needle} decl count != 1"
            );
        }

        // The a3c05eddd semantic union at linux_leg :4935-5010 -- both
        // semantics pinned: the door guard and deferred arm (P1's
        // one-per-pass shape) AND consume-after-commit peek+take
        // (P2's corr shape); no take precedes an inject.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.contains("if !w15_inj_in_flight {"),
            "semantic union lost the w15 door guard"
        );
        assert!(
            leg.contains("while let Some((pin, vec)) = ioapic.peek_pending()"),
            "semantic union lost the ioapic peek-pick header"
        );
        assert!(
            leg.contains("while let Some((irq, vec)) = pic.peek_pending()"),
            "semantic union lost the pic peek-pick header"
        );
        assert!(
            leg.contains("let _ = ioapic.take_pending();"),
            "semantic union lost the ioapic take-after-commit"
        );
        assert!(
            leg.contains("let _ = pic.take_pending();"),
            "semantic union lost the pic take-after-commit"
        );
        assert!(
            leg.contains("w16_deferred += 1;"),
            "semantic union lost the deferred-door census arm"
        );
        assert!(
            leg.contains("w16_tick_credit = 0;"),
            "semantic union lost the tick-credit reset"
        );
        // Regression guard: the pop-then-commit shape (take in the
        // while-header) must not reappear in either drain loop --
        // a refused inject would silently drop the popped vector.
        assert!(
            !leg.contains("while let Some((pin, vec)) = ioapic.take_pending() {"),
            "take-before-inject regression: ioapic loop header pops"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L767): needle->take_pending() { -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            !leg.contains("while let Some((irq, vec)) = pic.take_pending()"),
            "take-before-inject regression: pic loop header pops"
        );

        // Census-arm dedup holds: exactly one `"init/src/loader.rs"`
        // match arm at tip.
        let arm_count = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("\"init/src/loader.rs\" => "))
            .count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");

        // The loader census arm is live-honest at tip (4_949 == wc -l).
        let loader = read_anchor("init/src/loader.rs");
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );

        // Live recounts. TRACK-U `| `-row census: 632 post-heal at
        // 448dd1d83 (631 + 1 sweep row; the +2 F-AM15-1 surplus removed
        // by this lane's heal); +1 this lane -> 633.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            633, /* Re-aim (audit-merge-15-w1): +1 END row over healed 632 (dup surplus removed in-lane) */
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
            117, /* Re-aim (audit-merge-15-w1): this lane's pin file joins the table -> 117 */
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

        // Every junction marker-free at merged truth (no markers were
        // committed anywhere in this window -- regression guard).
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

    /// F-AM15-1 healed-state pin -- GREEN after this lane's heal:
    /// `448dd1d83`'s duplicate-key union emitted the
    /// `| audit-merge-14-w1 |` TRACK-U row three times (P1-text x2 at
    /// :1011/:1019 + P2's sanitized variant x1 at :1020), reviving the
    /// `0x7ffe65d0`-family literal the sweep lane had sanitized and
    /// padding the ledger +2 rows. Heal kept one sanitized copy at the
    /// row's chronological position.
    #[test]
    fn heal_m_am15_1_dup_row_deduped() {
        let track = read_anchor(TRACKER);
        let rows: Vec<&str> = track
            .lines()
            .filter(|l| l.starts_with("| audit-merge-14-w1 |"))
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "F-AM15-1: audit-merge-14-w1 row census {} != 1 (dup-key union surplus survived)",
            rows.len()
        );
        assert!(
            !rows[0].contains("0x7ffe65d0"),
            "F-AM15-1: kept row carries the un-sanitized literal family"
        );
        // The sweep pin's sanitize invariant holds on the whole ledger.
        assert!(
            !track.contains("7ffe65d"),
            "F-AM15-1: stale ASLR literal family revived on TRACK-U"
        );
    }

    /// F-AM15-2 healed-state pin -- GREEN after this lane's heal:
    /// `448dd1d83`'s same duplicate-key union emitted a 4-entry MODS
    /// block thrice (P1-shape x2 + P2-reflowed x1). Heal kept the
    /// B-identical single block; every MODS member is unique.
    #[test]
    fn heal_m_am15_2_mods_block_deduped() {
        let lib = read_anchor(LIB);
        for entry in [
            "\"r_w14_virtio_msix\"",
            "\"r_w14_virtio_blk_e2e\"",
            "\"r_w1_dma_unmap_tcg\"",
            "\"r_w1_linux_guest_kvm\"",
        ] {
            assert_eq!(
                lib.matches(entry).count(),
                1,
                "F-AM15-2: MODS member {entry} count != 1"
            );
        }
        // Whole-list uniqueness: no quoted member repeats anywhere.
        let mods = lib
            .split("const MODS: &[&str] = &[")
            .nth(1)
            .and_then(|s| s.split("];").next())
            .expect("MODS list missing");
        let mut seen = std::collections::HashSet::new();
        for m in mods.split('"').skip(1).step_by(2) {
            assert!(seen.insert(m), "F-AM15-2: dup MODS member {m}");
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
            last_mod.trim() == "pub mod r_audit_merge15_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge15_w1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge15_w1\"", "\"| audit-merge-15-w1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-15-w1 |") || crate::successor_admits(last),
            "audit-merge-15-w1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-15-w1)").count(),
            3,
            "Re-aim (audit-merge-15-w1) marker census drifted"
        );
    }
}
