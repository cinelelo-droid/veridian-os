//! r_audit_merge17_w1 -- lane audit-merge-17 (wave1 line,
//! `audit/merge-17`): the first-parent merge-fidelity audit over
//! `810017c1d..00321abc6` -- the integrator window since
//! audit-merge-16-w1: 6 merges + 1 heal commit. The `-w1` suffix
//! disambiguates this lane's artifacts from any parion-line
//! audit-merge-17 artifacts (doc/pin/sidecar/ledger row); sibling
//! census re-aims bind the `Re-aim (audit-merge-16)` /
//! `Re-aim (merge corr-w17-producer-absence)` marker families, this
//! lane's own admits bind `Re-aim (audit-merge-17-w1)` and its heals
//! bind `heal (audit-17)`.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     decls / MODS/ROWS admits / .gitignore negations at any of the
//!     6 merges (label-set subtraction vs both parents on every
//!     contested file); resolve-to-one-side only the legit
//!     P2-contains-P1 class at `fb0e66dda` (3 files); END decls and
//!     END rows append chronologically; the `712de5d9f` starvation
//!     union verified both directions at tip (deliverability gate,
//!     halt-swallow keyed `last_exit_hlt`, disjoint tail/staged-park
//!     defer channels, pend-preservation, demote admits in both arms
//!     AND the door pre-pass). TRACK-U `| `-rows walk 641 -> 648 across
//!     the window (+6 lane rows +1 duplicate key), healed to 647
//!     in-lane, 648 with this lane's row.
//!   * Verdict 1c/0M/1m/5n -- c-AM17-1: `fb0e66dda` committed a live
//!     diff3 block in .gitignore (5 marker lines + dup negation pair;
//!     healed in-lane, union kept once). m-AM17-2: `712de5d9f`'s union
//!     kept both `w16-pf-delivery` row copies -- P1's corr-updated
//!     "Four" text and P2's stale "Three" text (healed in-lane: stale
//!     copy deleted). n-AM17-3: one surplus blank line in lib.rs at
//!     `f86b3ae70`. n-AM17-4: screened marker classes (1,705
//!     carrier-log serial-data lines, ABI-FREEZE pinned marker, fuzz
//!     corpus binaries). n-AM17-5: every documented in-merge Re-aim
//!     re-derived honest (4 census re-aims at `cd4ebf7d7`, the v>>32
//!     pair-shape re-aim at `fb0e66dda`, the window-check heal at
//!     `00321abc6`). n-AM17-6: integrator-owned census drift at
//!     `712de5d9f` (unsafe tuple 588->590 / 691->693) carried as
//!     expected-red. n-AM17-7: fb0e66dda's P2-resolve class verified
//!     legitimate (corr branch already contained the union).
//!   * `| audit-merge-17-w1 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-17-w1.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-17-W1.md`.
//!   * NOTE -- the serial suite is buildable throughout the window
//!     (no E0428-class breakage); own pins authored green.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-17-w1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-17-W1.md";

    /// The audit's own result table -- every window id (6 merges, the
    /// window bounds, the heal commit), the findings, and the verdict
    /// bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent order)
            "32c9bcca",
            "cd4ebf7d",
            "712de5d9",
            "f86b3ae7",
            "dc5cc486",
            "fb0e66dd",
            // window bounds + the heal commit
            "810017c3d",
            "00321abc6",
            // findings
            "c-AM17-1",
            "m-AM17-2",
            "n-AM17-3",
            "n-AM17-4",
            "n-AM17-5",
            "n-AM17-6",
            "n-AM17-7",
            // verdict
            "1c/0M/1m/5n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-17-W1.md missing {needle}");
        }
        // 6 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 6, "first-parent census-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("corr-w16-pf-delivery", "r_corr_w16_pf_delivery"),
            ("audit-merge-16-w1", "r_audit_merge16_w1"),
            ("w17-inject-starvation", "r_w17_inject_starvation"),
            ("w17-inject-starvation-rev", "r_rev_w17_inject_starvation"),
            ("w17-producer-absence-rev", "r_rev_w17_producer_absence"),
            ("corr-w17-producer-absence", "r_corr_w17_producer_absence"),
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
            "kernel/logs/solo-integration/corr-w16-pf-delivery.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-16-w1.cmd.txt",
            "kernel/logs/solo-integration/w17-inject-starvation.cmd.txt",
            "kernel/logs/solo-integration/rev-w17-inject-starvation.cmd.txt",
            "kernel/logs/solo-integration/rev-w17-producer-absence.cmd.txt",
            "kernel/logs/solo-integration/corr-w17-producer-absence.cmd.txt",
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
    /// fused END rows/decls land exactly once each, the `712de5d9f`
    /// starvation union keeps every named mechanism live, the census
    /// arms stay singleton and live-honest, the TRACK-U row census
    /// walks to healed truth + this lane's row, the users census
    /// counts this lane's pin, the disjunct and terminator censuses
    /// are untouched, and every junction stays marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the window's
        // contested merges all land exactly once (per-lane asserted
        // above).
        for needle in [
            "| corr-w16-pf-delivery |",
            "| audit-merge-16-w1 |",
            "| w17-inject-starvation |",
            "| w17-inject-starvation-rev |",
            "| w17-producer-absence-rev |",
            "| corr-w17-producer-absence |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        for needle in [
            "pub mod r_corr_w16_pf_delivery;",
            "pub mod r_audit_merge16_w1;",
            "pub mod r_w17_inject_starvation;",
            "pub mod r_rev_w17_inject_starvation;",
            "pub mod r_rev_w17_producer_absence;",
            "pub mod r_corr_w17_producer_absence;",
        ] {
            assert_eq!(
                lib.matches(needle).count(),
                1,
                "lib.rs {needle} decl count != 1"
            );
        }

        // The 712de5d9f starvation union -- every named mechanism live
        // and non-dead at tip: staged-park machinery + the age bound,
        // the demote admits at both inject arms and the door pre-pass,
        // the fail-closed deliverability gate, and the census prints.
        let vm = read_anchor("kernel/src/vm.rs");
        assert!(
            vm.contains("pub staged_inject_age: u32"),
            "semantic union lost staged_inject_age"
        );
        assert!(
            vm.contains("pub last_exit_hlt: bool"),
            "semantic union lost the last_exit_hlt latch"
        );
        assert!(
            vm.contains("pub fn inject_pending_demotable(&self, vector: u8) -> bool"),
            "semantic union lost the pending-demotable admit"
        );
        assert!(
            vm.contains("pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool"),
            "semantic union lost the staged-demotable admit"
        );
        assert!(
            vm.contains("VmmError::InjectOccupied"),
            "semantic union lost the InjectOccupied refusal"
        );
        let run = read_anchor("kernel/src/arch/x86_64/vmxrun.rs");
        assert!(
            run.contains("const W17_STAGED_INJECT_MAX_PARK: u32 = 32"),
            "semantic union lost the park bound"
        );
        assert!(
            run.contains("intst & 0b0111 == 0 && regs.rflags & 0x200 != 0"),
            "semantic union lost the deliverability gate"
        );
        assert!(
            run.contains("staged.or(pending)"),
            "semantic union lost the pend-preserving consume"
        );
        assert!(
            run.contains("vmwrite_field(0x4824, guest_intst & !0x7)" /* heal (w25-heal-derived, needle): !0xf -> !0x7 -- union narrowed the intst mask */),
            "semantic union lost the halt-swallow intst clear"
        );
        assert!(
            run.contains("unwrap_or(u64::MAX)"),
            "semantic union lost the fail-closed intst reads"
        );
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(
            space.contains("vm::VmObject::inject_demotable(&**vcpu_ptr, vector)"),
            "semantic union lost the door pre-pass demote admit"
        );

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

        // Live recount. TRACK-U `| `-row census: 641 at 810017c3d ->
        // 648 at window tip (+6 lane rows +1 duplicate key); this
        // lane's m-AM17-2 heal nets -1 and its own row lands +1;
        // the wave1/integration merge into this branch adds the
        // w17-cfg-decode-garbage END row -> 649.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            649, /* Re-aim (audit-merge-17-w1): healed 647 + this lane's END row + the cfg-decode row riding the base merge */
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
            119, /* Re-aim (audit-merge-17-w1): this lane's pin file joins the table -> 119 */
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
        // (post-heal). .gitignore joins the junction set this window:
        // it carried the only real marker introduction.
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

    /// c-AM17-1 healed-state pin -- GREEN after this lane's heal:
    /// `fb0e66dda` committed a live diff3 block in .gitignore
    /// (`<<<<<<< HEAD` / `||||||| merged common ancestors` / nested
    /// `>>>>>>>>> Temporary merge branch 2` / `=======` /
    /// `>>>>>>> origin/corr-w17-producer-absence`) wrapping one
    /// duplicated rev-negation pair. Heal kept the honest union once.
    #[test]
    fn heal_c_am17_1_gitignore_markers() {
        let gi = read_anchor(".gitignore");
        for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| ", "======="] {
            assert!(
                !gi.lines().any(|l| l.starts_with(marker)),
                "c-AM17-1: conflict marker residual in .gitignore"
            );
        }
        for neg in [
            "!kernel/logs/rev-w17-producer-absence/**/*.log",
            "!kernel/logs/corr-w17-producer-absence/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                "c-AM17-1: {neg} count != 1 (dup or drop survived heal)"
            );
        }
        assert!(
            gi.contains("# heal (audit-17)"),
            "c-AM17-1: heal marker missing"
        );
    }

    /// m-AM17-2 healed-state pin -- GREEN after this lane's heal:
    /// `712de5d9f`'s union emitted the `w16-pf-delivery` ledger row
    /// twice -- P1's corr-updated "Four `reason=0x80000021`" text and
    /// P2's stale "Three" copy. Heal deleted the stale second copy;
    /// the kept copy is the corr-updated text so first-occurrence
    /// pins stay truthful.
    #[test]
    fn heal_m_am17_2_dup_row_deduped() {
        let track = read_anchor(TRACKER);
        let rows: Vec<&str> = track
            .lines()
            .filter(|l| l.starts_with("| w16-pf-delivery |"))
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "m-AM17-2: w16-pf-delivery row census {} != 1 (duplicate-key union surplus survived)",
            rows.len()
        );
        assert!(
            rows[0].contains("Four `reason=0x80000021`"),
            "m-AM17-2: kept row carries the stale bounce census"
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
            last_mod.trim() == "pub mod r_audit_merge17_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge17_w1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge17_w1\"", "\"| audit-merge-17-w1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-17-w1 |") || crate::successor_admits(last),
            "audit-merge-17-w1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-17-w1)").count(),
            3,
            "Re-aim (audit-merge-17-w1) marker census drifted"
        );
    }
}
