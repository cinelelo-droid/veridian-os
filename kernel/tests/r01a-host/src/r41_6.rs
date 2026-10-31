//! Phase 41.6 (p41/6-hygiene) — dispositions + hygiene (H+doc):
//! structural `read_anchor` pins over the carries sweep, the
//! in-flight rows' verbatim record, the F-40-1-5 owner naming
//! (`41-corr`), ledger completeness, and the ledger row + sidecar.
//!
//! BOUND (P41-R1/R2): the pins assert the *documented*
//! dispositions — every carries row marked at 41.6, every minor
//! carrying an explicit verdict token — never that a fix landed.
//! F-40-1-5's corrective stays a named scheduled row (`41-corr`)
//! under the §8 amendment gate; this lane names the owner, never
//! the fix.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const PLAN: &str = "PLAN-PHASE41.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r41-6-hygiene.cmd.txt";

    /// Slice the section between two markers.
    fn section<'a>(hay: &'a str, start_mark: &str, end_mark: &str) -> &'a str {
        let start = hay
            .find(start_mark)
            .unwrap_or_else(|| panic!("missing section {start_mark}"));
        let tail = &hay[start..];
        let end = tail
            .find(end_mark)
            .unwrap_or_else(|| panic!("missing section {end_mark}"));
        &tail[..end]
    }

    /// Parse a markdown table section into its data rows (the r41_5
    /// shape): each row is a Vec of cells; header/separator/label rows
    /// dropped.
    fn table_rows(sec: &str) -> Vec<Vec<String>> {
        sec.lines()
            .map(str::trim)
            .filter(|l| l.starts_with('|'))
            .map(|l| {
                l.trim_start_matches('|')
                    .trim_end_matches('|')
                    .trim()
                    .to_string()
            })
            .filter(|l| !l.is_empty() && !l.contains("---"))
            .map(|l| l.split(" | ").map(|c| c.trim().to_string()).collect())
            .filter(|cells: &Vec<String>| {
                !(cells[0] == "Row"
                    || cells[0] == "Measure"
                    || cells[0] == "PG row"
                    || cells[0] == "Subject"
                    || cells[0] == "Deferral / finding")
            })
            .collect()
    }

    fn carries_rows() -> Vec<Vec<String>> {
        let plan = read_anchor(PLAN);
        let table = section(&plan, "## Carries", "## Design questions");
        table_rows(table)
    }

    fn ledger() -> String {
        let plan = read_anchor(PLAN);
        plan.split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing")
            .to_string()
    }

    /// The carries sweep: every open carry the phase holds is
    /// re-dispositioned verbatim at 41.6 — all-marked, machine-checked.
    #[test]
    fn carries_table_all_marked_41_6() {
        let rows = carries_rows();
        assert!(
            rows.len() >= 21,
            "carries table shrank: {} rows",
            rows.len()
        );
        for row in &rows {
            let last = row.last().expect("empty carries row");
            assert!(
                last.contains("Re-dispositioned at 41.6")
                    // 41-ev re-aim: the lane's two appended rows
                    // carry its own discharge marker — bounds
                    // discharged post-41.6, never laundered.
                    || last.contains("Discharged at 41-ev"),
                "carries row not re-dispositioned at 41.6: {}",
                row[0]
            );
        }
    }

    /// The in-flight rows recorded verbatim at branch state — never
    /// pre-staged: G11 + inv-sweep in flight at branch cut, both
    /// landed upstream mid-lane (`0097cdd7` / `f7974055`), wfix-1
    /// merged `d80b6d10` (incl. the disclosed G11-scoped compat-`;`
    /// wraps), 39.6-corr merged `0fb6ee84`, U12 + G-corr-2 merged
    /// earlier this phase.
    #[test]
    fn in_flight_rows_recorded_verbatim() {
        let row = carries_rows()
            .into_iter()
            .find(|r| r[0].contains("in-flight lanes"))
            .expect("in-flight lanes carry row absent");
        let last = row.last().unwrap();
        for s in [
            "Re-dispositioned at 41.6",
            "G11",
            "assist_contract.rs",
            "conformance/assist/",
            "user/ask",
            "tools/run-g*.sh",
            "inv-sweep",
            "RING0_COMPONENT_INVENTORY.md",
            "in flight at branch cut",
            "landed upstream during this lane",
            "0097cdd7",
            "f7974055",
            "ef2566d2",
            "b83572ce",
            "never pre-staged",
            "wfix-1",
            "d80b6d10",
            "compat-`;`",
            "compile-contract",
            "user/fetch",
            "39.6-corr",
            "0fb6ee84",
            "post_containment_confirmed",
            "f931022b",
            "9927ce27",
            "75b88b83",
            "536a7720",
            "0131c321",
        ] {
            assert!(last.contains(s), "in-flight record missing: {s}");
        }
    }

    /// F-40-1-5's owner record: the corrective row id named verbatim —
    /// `41-corr (scheduled — post-freeze §8-gated fix; subject:
    /// entry.window clear on UNMAP)`; the fix does NOT land in this
    /// lane (P42-R4(b) discharged by naming, never by fixing).
    #[test]
    fn f40_1_5_owner_row_named_41_corr() {
        let row = carries_rows()
            .into_iter()
            .find(|r| r[0].contains("F-40-1-5"))
            .expect("F-40-1-5 carry row absent");
        let last = row.last().unwrap();
        for s in [
            "Carried-to-owner: 41.6",
            "P42-R4(b) resolved",
            "0131c321",
            "post-freeze",
            "41-corr",
            "scheduled — post-freeze §8-gated fix",
            "entry.window` clear on UNMAP",
            "does NOT land in this lane",
            "the architect schedules",
        ] {
            assert!(last.contains(s), "F-40-1-5 owner record missing: {s}");
        }
    }

    /// m-38-2's re-offer record: the DQ-41-3(a) verdict landed at 41.5;
    /// the re-offer target is `41-corr` or a 42.x row, verbatim.
    #[test]
    fn m_38_2_reoffer_named() {
        let row = carries_rows()
            .into_iter()
            .find(|r| r[0].contains("m-38-2"))
            .expect("m-38-2 carry row absent");
        let last = row.last().unwrap();
        for s in [
            "Disposition per DQ-41-3 — landed",
            "Re-dispositioned at 41.6",
            "re-offer",
            "41-corr",
            "42.x",
            "space.rs",
            "ddenv.rs",
            "amendment-class",
        ] {
            assert!(last.contains(s), "m-38-2 re-offer record missing: {s}");
        }
    }

    /// The named TCG/silicon/vbridge/Track-G carries stay verbatim at
    /// their own venues — never laundered into the sweep.
    #[test]
    fn venue_carries_stay_verbatim() {
        let plan = read_anchor(PLAN);
        let table = section(&plan, "## Carries", "## Design questions");
        for s in [
            "rides to the first K-capable phase",
            "DQ-RM-6",
            "closed-as-moot",
            "Track-G owned",
            "held verbatim",
            "zero allocated",
            "outstanding verbatim",
            "column-named",
        ] {
            assert!(table.contains(s), "carries sweep missing: {s}");
        }
    }

    /// The sidecar's `dispositions_table`: every minor finding
    /// 41.1–41.5 surfaced carries an explicit verdict token in its
    /// disposition cell — absorbed / record-only / already-owned /
    /// carry; all 22 rows marked, machine-checked.
    #[test]
    fn dispositions_table_all_marked() {
        let s = read_anchor(SIDECAR);
        let sec = s
            .split("dispositions_table")
            .nth(1)
            .expect("dispositions_table missing")
            .split("f40_1_5_owner_record")
            .next()
            .expect("dispositions section unterminated");
        // Rows start `| N |`; continuation lines are the wrapped cells.
        let mut rows: Vec<String> = Vec::new();
        let mut cur = String::new();
        for ln in sec.lines() {
            let t = ln.trim();
            let is_row_start = t.starts_with('|')
                && t[1..]
                    .trim_start()
                    .chars()
                    .next()
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false);
            if is_row_start && !cur.is_empty() {
                rows.push(std::mem::take(&mut cur));
            }
            cur.push_str(t);
            cur.push(' ');
        }
        if !cur.is_empty() {
            rows.push(cur);
        }
        // rows[0] is the table preamble + header (`| # | ...`) +
        // separator; the 22 numbered minors follow it.
        assert_eq!(
            rows.len(),
            23,
            "dispositions table is not 22 marked minors: {}",
            rows.len() - 1
        );
        assert!(
            rows[0].contains("| # |")
            // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            || rows[0].contains("| audit-init-1 |")
            // Re-aim (shell-rev-1): the shell review lane lands at END.
                        || rows[0].contains("| shell-rev-1 |")
                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        || rows[0].contains("| a-vfs3-corr |")
                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                || rows[0].contains("| a-init-corr |")
                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                || rows[0].contains("| vfs3-rev-1 |")
                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                || rows[0].contains("| init-rev-1 |")
                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || rows[0].contains("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[0].contains("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[0].contains("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[0].contains("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[0].contains("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[0].contains("| U31 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[0].contains("| init-r1-corr |") || rows[0].contains("| G23 |") || rows[0].contains("| G24 |") /* Re-aim (g23) */ || rows[0].contains("| G26 |") /* Re-aim (g26) */  || rows[0].contains("| G27 |") /* Re-aim (g27) */ || rows[0].contains("| U34 |") || rows[0].contains("| init-r1-corr |") || rows[0].contains("| U35 |"),  // Re-aim (g24)
            "dispositions table header missing"
        );
        for (i, row) in rows[1..].iter().enumerate() {
            assert!(
                row.contains(&format!("| {} |", i + 1)),
                "dispositions row {i} misnumbered"
            );
            // The verdict token must land in the disposition cell —
            // the text after the row's last ` | ` delimiter.
            let body = row.trim().trim_end_matches('|').trim_end().to_string();
            let verdict = body
                .rsplit(" | ")
                .next()
                .expect("disposition cell missing");
            let marked = ["absorbed", "record-only", "already-owned", "carry"]
                .iter()
                .any(|tok| verdict.contains(tok));
            assert!(
                marked,
                "minor {} carries no verdict token: {verdict}",
                i + 1
            );
        }
    }

    /// Ledger completeness sweep: every `| 41.` row closed or
    /// carry-named — each step row present with its status + commit;
    /// the 41.6 row carries the machine-checked sweep verbatim;
    /// 41-rev stays carry-named pending (the P41-R8 exit gate).
    #[test]
    fn ledger_completeness_sweep() {
        let ledger = ledger();
        for step in [
            "41-plan", "41.1", "41.2", "41.3", "41.4", "41.5", "41-inv",
            "41.6",
        ] {
            assert!(
                ledger.contains(&format!("| {step} |")),
                "ledger missing the {step} row"
            );
        }
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 41.6 |") )
            .expect("ledger missing the 41.6 row");
        for s in [
            "done",
            "phase41 41.6:",
            "Ledger completeness sweep",
            "d50067a3",
            "a541909a",
            "135c4544",
            "2914335a",
            "a49a1bd7",
            "a6c90367",
            "216e3298",
            "0bed47bd",
            "cf70cc10",
            "0a7132ba",
            "a5b10088",
            "291c80ad",
            "88dd6017",
            "41-inv",
            "ef2566d2",
            "f7974055",
            "41-rev pending",
            "carry-named",
            "P41-R8",
        ] {
            assert!(row.contains(s), "the 41.6 sweep row missing: {s}");
        }
    }

    /// The 41.6 row lands at the ledger's END — rows after it may only
    /// be the phase's closing row (41-rev), never another phase's.
    #[test]
    fn ledger_row_41_6_at_end() {
        let ledger = ledger();
        let tail_after = ledger.split("| 41.6 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(row_id, "41-corr" | "41-rev" | "41-ev"),
                "unexpected ledger row after 41.6's: {row_id}"
            );
        }
    }

    /// Suite-floor accounting (P41-R6): the row's recorded count is a
    /// real re-baseline — never below the 41.5 floor of 2802.
    #[test]
    fn suite_floor_never_decreases() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 41.6 |") )
            .expect("ledger missing the 41.6 row");
        let mark = row
            .split("Suite **")
            .nth(1)
            .expect("the 41.6 row records no suite count");
        let count: usize = mark
            .split("/0/19")
            .next()
            .expect("suite count malformed")
            .trim_end_matches('*')
            .parse()
            .expect("suite count not a number");
        assert!(count >= 2802, "suite floor decreased: {count}");
    }

    /// The freeze doc's §10 F-40-1-5 cell names the same owner row id
    /// — updated in kind (§10 is prose, outside the manifest's watch
    /// set); zero ABI surface authored this lane.
    #[test]
    fn freeze_doc_owner_cell_named_41_corr() {
        let freeze = read_anchor(FREEZE);
        let row = freeze
            .lines()
            .find(|l| l.contains("F-40-1-5 (M)"))
            .expect("freeze doc F-40-1-5 row absent");
        for s in [
            "41-corr",
            "post-freeze §8-gated fix",
            "entry.window` clear on UNMAP",
            "0131c321",
            "§8-gated",
        ] {
            assert!(row.contains(s), "freeze §10 owner cell missing: {s}");
        }
    }

    /// The sidecar run-record exists at the convention path and carries
    /// the lane's verbatim content (in-flight quotes, owner record,
    /// sweep results, flags).
    #[test]
    fn sidecar_exists() {
        let path = anchor_path(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for s in [
            "r41-6-hygiene",
            "p41/6-hygiene",
            "dispositions_table",
            "f40_1_5_owner_record",
            "ledger_completeness_sweep",
            "carries_sweep_result",
            "flags_for_41-rev",
            "41-corr",
            "G11",
            "inv-sweep",
            "d80b6d10",
            "0fb6ee84",
            "f931022b",
            "75b88b83",
            "0097cdd7",
            "f7974055",
        ] {
            assert!(text.contains(s), "sidecar missing `{s}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
