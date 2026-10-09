//! r_audit_capspace -- lane w25-audit-capspace
//! (lane/w25-audit-capspace): the exhaustive hostile audit of the
//! capability-core surface pinned at wave1/integration tip
//! `4acb0718e20672b964463d0233716eebbb403807` (the lane's merge base --
//! the audited SHA is the pinned base itself; the window above it is
//! records-only).
//!
//!   * Scope: `kernel/src/cap/*` -- capability.rs, cdt.rs, cnode.rs,
//!     untyped.rs, mod.rs, transfer_policy.rs, ipc_test.rs, and the
//!     17,189-line space.rs (registries, mint/copy/move, retype, revoke
//!     + destroy + reclaim, drain protocol, sharedframe + dma-domain
//!     doors, IPC deposit legs, signal legs) -- 8 files, 19,119 lines.
//!   * Verdicts: 2 CONFIRMED (F-CS-1 CDT alloc_node spurious-failure
//!     arm on a retired free-list node; F-CS-2 latent mint-before-
//!     insert / remove-before-insert ordering notes), 1 SUSPECT
//!     (F-CS-3 dma_ref_count saturation asymmetry), the rest honest
//!     negatives (table rows in the doc).
//!   * Findings F-CS-1..3 in `docs/tracku/reviews/w25-capspace.md`;
//!     self-audit re-checked 20 random verdicts -- 0 downgrades.
//!   * `| w25-audit-capspace |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/w25-audit-capspace.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const REPORT: &str = "docs/tracku/reviews/w25-capspace.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-audit-capspace.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const BASE: &str = "4acb0718e20672b964463d0233716eebbb403807";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "9be855266fce8de4958340edb7be9e3e383a7f66";

    /// The enumerated audit file set (8 files) -- the census recounts
    /// run over exactly this list, so the doc's totals are re-derivable
    /// and the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/cap/capability.rs",
        "kernel/src/cap/cdt.rs",
        "kernel/src/cap/cnode.rs",
        "kernel/src/cap/ipc_test.rs",
        "kernel/src/cap/mod.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/cap/transfer_policy.rs",
        "kernel/src/cap/untyped.rs",
    ];

    fn scope_text() -> String {
        let root = repo_root();
        let mut text = String::new();
        for f in SCOPE {
            let bytes = std::fs::read(root.join(f)).expect("scope file");
            text.push_str(&String::from_utf8_lossy(&bytes));
            text.push('\n');
        }
        text
    }

    /// The report exists at the recorded path, names the pinned audited
    /// SHA, and carries the coverage + lexical tables.
    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let r = read_anchor(REPORT);
        for needle in [
            "w25-capspace",
            "4acb0718e20672b964463d0233716eebbb403807",
            "## Scope",
            "| set | files | lines |",
            "| total | 8 | **19119** |",
            "19119",
            "## Lexical totals",
        ] {
            assert!(r.contains(needle), "w25-capspace.md missing {needle}");
        }
    }

    /// Recount the lexical classes over the enumerated 8-file set and
    /// assert the doc's claimed totals equal the live recount.
    #[test]
    fn lexical_recount_matches_doc() {
        let text = scope_text();
        let mut lines = 0usize;
        for f in SCOPE {
            lines += std::fs::read_to_string(repo_root().join(f))
                .expect("scope file")
                .lines()
                .count();
        }
        assert_eq!(lines, 19_119, "scope line total drifted");
        for (needle, n) in [
            ("unsafe {", 27usize),
            ("unwrap()", 10),
            (".expect(", 11),
            ("panic!", 0),
            ("unreachable!", 3),
            ("checked_add", 20),
            ("checked_sub", 1),
            ("checked_mul", 2),
            ("wrapping_", 2),
            ("saturating_", 7),
            (" as u32", 11),
            (" as u16", 24),
            (" as u64", 54),
            (" as usize", 76),
            (" as u8", 22),
            ("mark_deleted", 3),
            ("is_valid_at", 30),
            ("mark_orphan_work", 34),
            ("CDT.lock", 38),
            ("without_interrupts", 7),
            ("heapless", 120),
            ("spin::Mutex", 6),
            ("compare_exchange", 5),
            ("unblock_thread", 4),
            (".push(", 65),
            (".pop(", 5),
            ("generation", 391),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                n,
                "lexical recount of `{needle}` drifted from the doc's claimed total"
            );
        }
        let r = read_anchor(REPORT);
        for needle in [
            "`unsafe {` 27",
            "`checked_add` 20",
            "`is_valid_at` 30",
            "`mark_orphan_work` 34",
            "`CDT.lock` 38",
            "19119",
        ] {
            assert!(r.contains(needle), "w25-capspace.md missing {needle}");
        }
    }

    /// Every finding row F-CS-1..3 is present with its severity.
    #[test]
    fn findings_rows_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "| F-CS-1 | n (P3) |",
            "| F-CS-2 | n |",
            "| F-CS-3 | n |",
            "CONFIRMED (mechanism read; practically unreachable)",
            "CONFIRMED (latent)",
            "SUSPECT (mechanism verified; reachability requires",
            "| id | severity | claim | evidence | verdict |",
        ] {
            assert!(r.contains(needle), "w25-capspace.md missing {needle}");
        }
    }

    /// The self-audit section exists, samples 20 verdicts, and records
    /// zero downgrades; the honest-negatives table is present.
    #[test]
    fn self_audit_section() {
        let r = read_anchor(REPORT);
        for needle in [
            "## Self-audit (20 random verdicts",
            "No claim downgraded",
            "## Checked-and-clean surfaces (honest negatives",
            "signal_reclaim_thread",
            "honest negative",
        ] {
            assert!(r.contains(needle), "w25-capspace.md missing {needle}");
        }
    }

    /// Defect-state pins: assert the audited (defective) state so a
    /// corrective leg's heal flips them and the integrator re-aims.
    ///
    /// F-CS-1: `cdt::alloc_node` pops the free node and advances
    /// `free_head` BEFORE the `NODE_GEN_RETIRED` check, which then
    /// returns `None` outright (one spurious failure; the queued nodes
    /// behind it are skipped). The pin asserts that exact ordering and
    /// the unconditional `None` arm: a heal walks the free list to the
    /// next node and the ordering needle disappears.
    ///
    /// F-CS-2: `insert_cap_slot` mints the CDT root edge
    /// (`ensure_root_cdt_node(&mut cap)?`) before `cnode.insert(slot,
    /// cap)`; `move_cap_between_slots` removes the source slot before
    /// `dest_cnode.insert`. The pin asserts both latent orderings.
    ///
    /// F-CS-3: `frame.dma_ref_count` saturates via
    /// `checked_add(1).unwrap_or(u32::MAX)` while the decrement is
    /// `saturating_sub(1)` -- the pin asserts the asymmetric pair.
    #[test]
    fn defect_state_pins() {
        let cdt =
            std::fs::read_to_string(repo_root().join("kernel/src/cap/cdt.rs")).expect("cdt.rs");
        let alloc = &cdt[cdt.find("fn alloc_node").expect("alloc_node")..];
        let advance = alloc
            .find("self.free_head = self.nodes[idx].next_sibling")
            .expect("free-head advance");
        let retired = alloc.find("NODE_GEN_RETIRED").expect("retired check");
        assert!(
            advance < retired,
            "F-CS-1 healed: alloc_node checks the retired generation before consuming the free node -- re-aim this pin"
        );
        let space =
            std::fs::read_to_string(repo_root().join("kernel/src/cap/space.rs")).expect("space.rs");
        let ics = &space[space.find("fn insert_cap_slot").expect("insert_cap_slot")..];
        let mint_pos = ics
            .find("Self::ensure_root_cdt_node(&mut cap)?")
            .expect("root-edge mint");
        let ins_pos = ics.find("cnode.insert(slot, cap)?").expect("cnode insert");
        assert!(
            mint_pos < ins_pos,
            "F-CS-2(a) healed: insert_cap_slot no longer mints the edge before insert -- re-aim this pin"
        );
        let mv = &space[space
            .find("fn move_cap_between_slots")
            .expect("move_cap_between_slots")..];
        let rm_pos = mv.find("cn.remove(source_slot)").expect("source remove");
        let dins_pos = mv
            .find("dest_cnode.insert(dest_slot, cap)?")
            .expect("dest insert");
        assert!(
            rm_pos < dins_pos,
            "F-CS-2(b) healed: move_cap_between_slots no longer removes before insert -- re-aim this pin"
        );
        assert!(
            space.contains(
                "frame.dma_ref_count = frame.dma_ref_count.checked_add(1).unwrap_or(u32::MAX);"
            ),
            "F-CS-3 healed: dma_ref_count no longer saturates at u32::MAX -- re-aim this pin"
        );
        assert!(
            space.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);"),
            "F-CS-3: saturating_sub decrement site drifted"
        );
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (doc + tracker +
    /// pin + lib.rs + sidecar + .gitignore).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [
            "docs/tracku/reviews/w25-capspace.md",
            "TRACK-U-NATIVE-USERLAND.md",
            "kernel/tests/r01a-host/src/r_audit_capspace.rs",
            "kernel/tests/r01a-host/src/lib.rs",
            SIDECAR,
            ".gitignore",
        ];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with("kernel/logs/w25-audit-capspace/"),
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + sidecar.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| w25-audit-capspace |"),
            "TRACK-U missing | w25-audit-capspace | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_capspace\""),
            "lib.rs MODS missing r_audit_capspace"
        );
        assert!(
            lib.contains("| w25-audit-capspace |"),
            "lib.rs ROWS missing | w25-audit-capspace |"
        );
        assert!(
            lib.contains("pub mod r_audit_capspace;"),
            "lib.rs missing END decl pub mod r_audit_capspace;"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("w25-audit-capspace"),
            "sidecar missing lane marker"
        );
    }
}
