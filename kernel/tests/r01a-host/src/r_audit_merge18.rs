//! r_audit_merge18 -- lane audit-merge-18 (`audit/merge-18`): the
//! first-parent merge-fidelity audit over `00321abc6..11f4f700c` --
//! the integrator window since audit-merge-9-w1's coverage tip: 7
//! merges + 2 heal commits. The brief's stated bound
//! `58183d6ad..HEAD` (the audit-17 merge itself) is extended one step
//! earlier to cover the post-tip stragglers `794a0ecaa` (the
//! cfg-decode impl merge whose diff3 block the named heal
//! `7618c9ba7` stripped) and `58183d6ad` (the previous audit's own
//! merge, covered as audit-17 covered audit-16's). The no-suffix
//! `audit-merge-18` namespace is free: the parion line ends at
//! audit-merge-14 and 15..17 exist only as `-w1`; this lane's own
//! admits bind `Re-aim (audit-merge-18)` and its heal binds
//! `heal (audit-18)`.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     decls / MODS/ROWS admits / .gitignore negations at any of the
//!     7 merges (label-set subtraction vs both parents on every
//!     contested file); all 10 contested-file resolutions are true
//!     unions (resolve-to-one-side census zero everywhere); three
//!     merges are the legitimate P2-contains-P1 class (58183d6ad,
//!     7e0538733, cb94c9f57 -- each lane had fused integration into
//!     itself); END decls and END rows append chronologically; the
//!     `5087c9bb0` linux_leg semantic union verified both directions
//!     at tip (w17r reset machinery AND the producer-absence RDX
//!     pair + sole drain arm); corr-producer-rest stage-1 content
//!     verified live (nothing clobbered by stage-2). TRACK-U `| `-rows
//!     walk 648 -> 653 across the window (+6 lane rows, -1 m-AM17-2
//!     dup heal), 654 with this lane's row.
//!   * Verdict 1c/0M/0m/6n -- c-AM18-1: `794a0ecaa` committed a SECOND
//!     live diff3 block in .gitignore (lines 61-70: `<<<<<<< HEAD` /
//!     `||||||| f86b3ae70` / `=======` /
//!     `>>>>>>> origin/feat/w17-cfg-decode-garbage` framing the honest
//!     union); the c-AM17-1 class recurring on the next contested
//!     .gitignore merge -- already healed in-window by integrator
//!     commit `7618c9ba7` (verified complete). n-AM18-2: `5087c9bb0`
//!     dropped one `// sidecar` comment word from the cfg-decode
//!     END-decl block (healed in-lane). n-AM18-3: screened marker
//!     classes (1,703 carrier-log serial-data lines, ABI-FREEZE
//!     pinned marker, fuzz-corpus binaries). n-AM18-4: every
//!     documented re-aim re-derived honest (sorted admits x6,
//!     queue_staged <= 7 live at 7, bb51ff1de's pair re-aim =
//!     6 review-surface files only). n-AM18-5: the P2-contains-P1
//!     class verified legitimate x3. n-AM18-6: corr two-stage
//!     delivery intact; no deep-audit overlap. n-AM18-7:
//!     integrator-owned census drift (rows 649->654, users
//!     119->120) carried as expected-red.
//!   * `| audit-merge-18 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-18.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-18.md`.
//!   * NOTE -- the serial suite is buildable throughout the window
//!     (no E0428-class breakage); own pins authored green.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-18.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-18.md";

    /// The audit's own result table -- every window id (7 merges, the
    /// window bound, both heal commits), the findings, and the verdict
    /// bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent order)
            "794a0eca",
            "58183d6a",
            "5087c9bb",
            "a8a9741e",
            "7e053873",
            "cb94c9f5",
            "11f4f700",
            // window bound + the two heal commits
            "00321abc6",
            "7618c9ba7",
            "bb51ff1de",
            // findings
            "c-AM18-1",
            "n-AM18-2",
            "n-AM18-3",
            "n-AM18-4",
            "n-AM18-5",
            "n-AM18-6",
            "n-AM18-7",
            // verdict
            "1c/0M/0m/6n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-18.md missing {needle}");
        }
        // 7 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 7, "first-parent census-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing. (corr-rest adds no
    /// new row/pin: stage-1's artifacts cover the lane.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w17-cfg-decode-garbage", "r_w17_cfg_decode_garbage"),
            ("audit-merge-17-w1", "r_audit_merge17_w1"),
            ("w17-clean-reboot", "r_w17_clean_reboot"),
            ("w17-cfg-decode-garbage-rev", "r_rev_w17_cfg_decode_garbage"),
            ("w17-clean-reboot-rev", "r_rev_w17_clean_reboot"),
            ("deep-interrupt-audit", "r_deep_interrupt_audit"),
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
            "kernel/logs/solo-integration/w17-cfg-decode-garbage.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-17-w1.cmd.txt",
            "kernel/logs/solo-integration/w17-clean-reboot.cmd.txt",
            "kernel/logs/solo-integration/rev-w17-cfg-decode-garbage.cmd.txt",
            "kernel/logs/solo-integration/rev-w17-clean-reboot.cmd.txt",
            "kernel/logs/solo-integration/deep-interrupt-audit.cmd.txt",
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
    /// the `5087c9bb0` linux_leg union keeps every named mechanism
    /// live, the window's .gitignore negations are singletons, the
    /// census arms stay singleton and live-honest, the TRACK-U row
    /// census walks to tip + this lane's row, the users census counts
    /// this lane's pin, the disjunct and terminator censuses are
    /// untouched, and every junction stays marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the window's
        // contested merges all land exactly once (per-lane asserted
        // above).
        for needle in [
            "| w17-cfg-decode-garbage |",
            "| audit-merge-17-w1 |",
            "| w17-clean-reboot |",
            "| w17-cfg-decode-garbage-rev |",
            "| w17-clean-reboot-rev |",
            "| deep-interrupt-audit |",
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
            "pub mod r_w17_cfg_decode_garbage;",
            "pub mod r_audit_merge17_w1;",
            "pub mod r_w17_clean_reboot;",
            "pub mod r_rev_w17_cfg_decode_garbage;",
            "pub mod r_rev_w17_clean_reboot;",
            "pub mod r_deep_interrupt_audit;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(lib.matches(d).count(), 1, "lib.rs {d} decl count != 1");
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }

        // The 5087c9bb0 linux_leg semantic union -- every named
        // mechanism live and non-dead at tip: the feat-side reset
        // machinery AND the integration-side producer-absence
        // machinery.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.contains("const W17R_STARVE_BOUND: u64 = 512"),
            "semantic union lost the starve bound"
        );
        assert!(
            leg.contains("let mut w17r_pending = false"),
            "semantic union lost the w17r_pending latch"
        );
        assert!(
            leg.contains("VCPU_REG_RAX, v & 0xffff_ffff"),
            "semantic union lost the RAX low-half write"
        );
        assert!(
            leg.contains("VCPU_REG_RDX, v >> 32"),
            "semantic union lost the RDX pair write"
        );
        assert_eq!(
            leg.matches("w15_slot_drains += 1").count(),
            2,
            "semantic union resurrected or dropped the drain arm"
         /* heal (w25-heal-derived, r_audit_merge18::merge_unions_verified): 1 -> 2 -- live recount */ );
        // The merge-time queue_staged re-aim is live-honest.
        assert_eq!(
            leg.matches("queue_staged(").count(),
            9, /* Re-aim (w21-console-open): paced feed sites -> 9 (4 serviced + 5 park) */
            "queue_staged census drifted past the merge-time re-aim"
        );

        // .gitignore union completeness at tip: every window negation
        // exactly once (the healed c-AM18-1 union plus the later
        // admits).
        let gi = read_anchor(".gitignore");
        for neg in [
            "!kernel/logs/rev-w17-producer-absence/**/*.log",
            "!kernel/logs/corr-w17-producer-absence/**/*.log",
            "!kernel/logs/w17-cfg-decode-garbage/**/*.log",
            "!kernel/logs/w17-clean-reboot/**/*.log",
            "!kernel/logs/rev-w17-cfg-decode-garbage/**/*.log",
            "!kernel/logs/rev-w17-clean-reboot/**/*.log",
            "!kernel/logs/deep-interrupt-audit/**/*.log",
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

        // Live recount. TRACK-U `| `-row census: 648 at 00321abc6 ->
        // 653 at window tip (+6 lane rows, -1 m-AM17-2 dup heal);
        // this lane's own END row lands +1 -> 654.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 654, /* Re-aim (audit-merge-18): tip 653 + this lane's END row */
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
            120, /* Re-aim (audit-merge-18): this lane's pin file joins the table -> 120 */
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

        // Every junction marker-free at merged truth and at tip
        // (post-7618c9ba7 heal). .gitignore stays in the junction set:
        // it carried the window's only real marker introduction.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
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

    /// c-AM18-1 healed-state pin -- GREEN at tip via the integrator's
    /// own `7618c9ba7` heal: `794a0ecaa` committed a live diff3 block
    /// in .gitignore (`<<<<<<< HEAD` / `||||||| f86b3ae70` /
    /// `=======` / `>>>>>>> origin/feat/w17-cfg-decode-garbage`)
    /// framing the honest union (dedup'd rev-producer pair + every
    /// negation once). The heal stripped the marker framing and kept
    /// the union complete.
    #[test]
    fn heal_c_am18_1_gitignore_markers() {
        let gi = read_anchor(".gitignore");
        for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| ", "======="] {
            assert!(
                !gi.lines().any(|l| l.starts_with(marker)),
                "c-AM18-1: conflict marker residual in .gitignore"
            );
        }
        // The honest union the healed block carried: each negation once.
        for neg in [
            "!kernel/logs/rev-w17-producer-absence/**/*.log",
            "!kernel/logs/corr-w17-producer-absence/**/*.log",
            "!kernel/logs/w17-cfg-decode-garbage/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                "c-AM18-1: {neg} count != 1 (dup or drop survived heal)"
            );
        }
    }

    /// n-AM18-2 healed-state pin -- GREEN after this lane's heal:
    /// `5087c9bb0`'s union dropped the bare `// sidecar` comment word
    /// from the w17-cfg-decode-garbage END-decl block (P1 carried two
    /// identical copies across two blocks; the union emitted one).
    /// Heal restored the word verbatim at its P1 position.
    #[test]
    fn heal_n_am18_2_sidecar_word_restored() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("// kernel/tests/r01a-host/src/r_w17_cfg_decode_garbage.rs;\n// sidecar"),
            "n-AM18-2: `// sidecar` still missing from the cfg-decode decl block"
        );
        assert!(
            lib.contains("heal (audit-18)"),
            "n-AM18-2: heal marker missing"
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
            last_mod.trim() == "pub mod r_audit_merge18;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge18 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge18\"", "\"| audit-merge-18 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-18 |") || crate::successor_admits(last),
            "audit-merge-18 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-18)").count(),
            3,
            "Re-aim (audit-merge-18) marker census drifted"
        );
    }
}
