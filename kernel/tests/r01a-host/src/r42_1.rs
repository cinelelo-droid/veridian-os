//! Phase 42.1 (p42/1-gate-audit) — the R0.x gate audit structural pins
//! (doc+H): every R0.1..R0.13 milestone row + named sub-row audited
//! (name-diff vs `RING0_ROADMAP` empty), the P42-R1 trichotomy respected,
//! every CLOSED-verbatim row's evidence chain non-empty, the consolidated
//! carry table complete, the in-flight rows recorded at branch state, the
//! 14-invariant cross-check, the sidecar fields, the ledger row at END.
//!
//! BOUND (P42-R1/R3): the pins assert the *documented* verdicts — every
//! audit row carries a verdict token + a resolvable pointer — never that
//! a parked leg executed. The audit records the state it finds; the
//! architect owns the 42-rev disposition.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const AUDIT: &str = "docs/ring0/R0_14_GATE_AUDIT.md";
    const ROADMAP: &str = "docs/ring0/RING0_ROADMAP.md";
    const PLAN: &str = "PLAN-PHASE42.md";
    const INVARIANTS: &str = "docs/ring0/KERNEL_INVARIANTS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r42-1-gate.cmd.txt";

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

    /// Parse a markdown table into data rows: `|`-prefixed lines, split on
    /// `| ` cells; header/separator rows dropped.
    fn table_rows(sec: &str) -> Vec<Vec<String>> {
        sec.lines()
            .map(str::trim)
            .filter(|l| l.starts_with('|'))
            .filter(|l| !l.contains("---"))
            .map(|l| {
                l.trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().to_string())
                    .collect::<Vec<String>>()
            })
            .collect()
    }

    /// The roadmap's R0.x milestone row ids (the Estado e âmbito table's
    /// first column): R0.0..R0.14.
    fn roadmap_milestone_rows() -> Vec<String> {
        let rm = read_anchor(ROADMAP);
        let table = section(&rm, "| Fase |", "## Tracks");
        table_rows(table)
            .into_iter()
            .map(|r| r[0].clone())
            .filter(|id| id.starts_with("R0."))
            .collect()
    }

    /// The audit's milestone verdict-table rows (§3.1).
    fn audit_milestone_rows() -> Vec<Vec<String>> {
        let audit = read_anchor(AUDIT);
        let table = section(&audit, "### 3.1 The milestone rows", "### 3.2");
        table_rows(table)
            .into_iter()
            .filter(|r| r.len() >= 5 && r[0].starts_with("**R0."))
            .collect()
    }

    /// The audit's sub-row verdict-table rows (§3.2).
    fn audit_subrows() -> Vec<Vec<String>> {
        let audit = read_anchor(AUDIT);
        let table = section(&audit, "### 3.2 The named sub-rows", "### 3.3");
        table_rows(table)
            .into_iter()
            .filter(|r| {
                r.len() >= 5
                    && (r[0].starts_with("R0.") || r[0].starts_with("**R0."))
            })
            .collect()
    }

    fn ledger() -> String {
        let plan = read_anchor(PLAN);
        plan.split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("\n## ")
            .next()
            .expect("ledger body empty")
            .to_string()
    }

    const VERDICTS: [&str; 3] = [
            "CLOSED-verbatim",
            "CLOSED-with-named-carry",
            "carried-into-1.x",
        ];

    /// The audit artifact exists and carries its authority block.
    #[test]
    fn audit_doc_present() {
        let audit = read_anchor(AUDIT);
        for s in [
            "PUBLISHED — Phase 42.1",
            "p42/1-gate-audit",
            "P42-R1",
            "DQ-42-1(a)",
            "2b04972b",
            "never silently downgraded",
            "in flight at branch state",
        ] {
            assert!(audit.contains(s), "audit header missing: {s}");
        }
    }

    /// Every R0.x milestone row audited — the name-diff between the
    /// roadmap's R0.1..R0.13 set and the audit's §3.1 rows is empty in
    /// both directions (R0.0 is provenance per DQ-42-1(a); R0.14 is the
    /// phase's own row — named out-of-scope verbatim).
    #[test]
    fn every_r0x_milestone_audited() {
        let roadmap_ids: Vec<String> = roadmap_milestone_rows();
        let audit_ids: Vec<String> = audit_milestone_rows()
            .iter()
            .map(|r| r[0].trim_matches('*').to_string())
            .collect();
        for n in 1..=13u32 {
            let id = format!("R0.{n}");
            assert!(
                roadmap_ids.contains(&id),
                "roadmap lost the {id} row"
            );
            assert!(
                audit_ids.contains(&id),
                "audit missing milestone row {id}"
            );
        }
        // No audited milestone outside the walked set.
        for id in &audit_ids {
            let n: u32 = id
                .trim_start_matches("R0.")
                .parse()
                .expect("audit milestone id malformed");
            assert!(
                (1..=13).contains(&n),
                "audit audits a row outside R0.1..R0.13: {id}"
            );
        }
    }

    /// The named sub-row set is audited — the roadmap's own named
    /// sections each carry a verdict-table row (§3.2).
    #[test]
    fn every_named_subrow_audited() {
        let rows = audit_subrows();
        let ids: Vec<String> = rows
            .iter()
            .map(|r| r[0].trim_matches('*').to_string())
            .collect();
        for id in [
            "R0.1A", "R0.1B", "R0.1B.3", "R0.1B.4", "R0.1C (incl. C.1/C.2)",
            "R0.1D", "R0.1E", "R0.2A", "R0.2A.1", "R0.2B", "R0.2B-T",
            "R0.2B-I.1", "R0.2B-I.2", "R0.2B-I.3A", "R0.2B-I.3A-F.0",
            "R0.2B-I.3A-F.0W", "R0.2B-I.3A-F.0E", "R0.2B-I.3A-F",
            "R0.2B-I.LD", "R0.2B-I.LC", "R0.2B-I.3A-R", "R0.2B-I.3A-R2",
            "R0.2B-I.3B",
        ] {
            assert!(
                ids.iter().any(|i| i == id),
                "audit missing named sub-row {id}"
            );
        }
    }

    /// The trichotomy holds: every verdict cell (milestone rows and
    /// sub-rows alike) is exactly one of the three P42-R1 values — no
    /// fourth state exists.
    #[test]
    fn verdict_trichotomy_respected() {
        for row in audit_milestone_rows()
            .iter()
            .chain(audit_subrows().iter())
        {
            let verdict = &row[3];
            assert!(
                VERDICTS.iter().any(|v| verdict.contains(v)),
                "row {} carries a verdict outside the trichotomy: {verdict}",
                row[0]
            );
        }
    }

    /// Every CLOSED-verbatim row's evidence chain is non-empty — the cell
    /// carries a resolvable pointer (a file path, doc name, sha, or
    /// log/pin series), never bare prose.
    #[test]
    fn closed_verbatim_evidence_nonempty() {
        for row in audit_milestone_rows()
            .iter()
            .chain(audit_subrows().iter())
        {
            if !row[3].contains("CLOSED-verbatim") {
                continue;
            }
            let evidence = &row[2];
            let has_pointer = [
                ".md", ".rs", ".sh", ".ps1", ".txt", ".toml", "logs/",
                "commit", "`", "REVIEW-", "PLAN-PHASE", "tests", "(:",
            ]
            .iter()
            .any(|p| evidence.contains(p));
            assert!(
                has_pointer,
                "CLOSED-verbatim row {} has no resolvable evidence pointer",
                row[0]
            );
        }
    }

    /// The consolidated carry table (§5) is complete — every named carry
    /// the plans record is represented with an owner, machine-checked.
    #[test]
    fn carry_table_complete() {
        let audit = read_anchor(AUDIT);
        let table = section(&audit, "## 5. The consolidated carry table", "## 6.");
        for s in [
            "F-40-1-5",
            "m-38-2",
            "vbridge",
            "r41-k",
            "G-19-1",
            "G-19-2b",
            "A-18-a/c",
            "s5.1-ir",
            "36-K2",
            "XCPU-7",
            "L-IRQ-1",
            "LAST_SWITCHED_OUT",
            "SharedFrame",
            "A-30-1",
            "A-37-1",
            "I.3B",
            "F-39-2-A",
            "F-39-2-B",
            "39.2-corr",
            "G-corr-3",
            "m-G3-5",
            "DQ-RM-6",
            "LDD-bridge oracle",
            "MAX_CDT_NODES",
            "F-22-12",
            "virtio_dma_unmap",
            "38-HW",
            "PI default-profile",
            "owning",
        ] {
            let hit = table.to_lowercase().contains(&s.to_lowercase());
            assert!(hit, "carry table missing named carry: {s}");
        }
    }

    /// The in-flight rows are recorded at branch state — verbatim, never
    /// pre-staged: 39.2-corr + G-corr-3 + 42.3's absent release.sh +
    /// m-38-2's open owner.
    #[test]
    fn in_flight_rows_at_branch_state() {
        let audit = read_anchor(AUDIT);
        let sec = section(&audit, "## 6. In-flight rows", "## 7.");
        for s in [
            "39.2-corr",
            "F-39-2-A",
            "F-39-2-B",
            "G-corr-3",
            "m-G3-5",
            "tools/release.sh",
            "absent",
            "m-38-2",
            "42.x row",
            "never pre-staged",
            "2b04972b",
            "crates/virtio-blk-driver",
        ] {
            assert!(sec.contains(s), "in-flight record missing: {s}");
        }
    }

    /// The 14-invariant cross-check is complete — every KERNEL_INVARIANTS
    /// id lands in the audit's §4 table with pins or a verbatim lacuna.
    #[test]
    fn invariants_crosscheck_complete() {
        let audit = read_anchor(AUDIT);
        let sec = section(&audit, "## 4. The invariants cross-check", "## 5.");
        for id in [
            "CAP-001", "CAP-002", "CAP-003", "IPC-001", "IPC-002",
            "IPC-003", "SCHED-001", "SCHED-002", "MM-001", "MM-002",
            "VIRT-001", "VIRT-002", "DMA-001", "DMA-002",
        ] {
            assert!(sec.contains(id), "invariants table missing {id}");
        }
        // Each row carries its asserting pin series or a verbatim lacuna —
        // the state cell must carry a posture token; the ids themselves
        // resolve in KERNEL_INVARIANTS (the cross-check's subject doc).
        let invariants = read_anchor(INVARIANTS);
        let rows: Vec<Vec<String>> = table_rows(&sec)
            .into_iter()
            .filter(|r| r[0].contains('-'))
            .collect();
        assert_eq!(rows.len(), 14, "invariants cross-check is not 14 rows");
        for row in &rows {
            let id = row[0].trim_matches('*');
            assert!(
                invariants.contains(id),
                "audited invariant {id} absent from KERNEL_INVARIANTS"
            );
            let state = row.last().expect("invariant row empty");
            let marked = [
                "discharged-with-evidence",
                "model-tested",
                "lacuna",
                "fixture-bounded",
                "negative tests absent",
                "bound",
                "verbatim",
                "model-only",
                "hardware",
                "partial",
                "K-carried",
            ]
            .iter()
            .any(|tok| state.to_lowercase().contains(&tok.to_lowercase()));
            assert!(
                marked,
                "invariant {} carries no state token: {state}",
                row[0]
            );
        }
    }

    /// The verdict distribution is recorded verbatim (§3.3).
    #[test]
    fn verdict_distribution_recorded() {
        let audit = read_anchor(AUDIT);
        for s in [
            "CLOSED-verbatim:** 1 milestone (R0.8)",
            "CLOSED-with-named-carry:** 9 milestones",
            "carried-into-1.x:** 3 milestones (R0.3, R0.4, R0.7)",
            "No unnamed deferrals found",
        ] {
            assert!(audit.contains(s), "distribution record missing: {s}");
        }
    }

    /// The sidecar's run-record exists at the convention path and carries
    /// the lane's field set verbatim.
    #[test]
    fn sidecar_fields_present() {
        let path = anchor_path(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for s in [
            "r42-1-gate",
            "p42/1-gate-audit",
            "timestamp=",
            "runner=",
            "base=",
            "branch=",
            "commits=",
            "scope_walked",
            "in_flight_rows_recorded_verbatim",
            "dispositions_table",
            "flags",
            "verdict_distribution",
            "39.2-corr",
            "G-corr-3",
            "tools/release.sh",
            "2b04972b",
        ] {
            assert!(text.contains(s), "sidecar missing `{s}`");
        }
    }

    /// The 42.1 ledger row lands at the ledger's END — only the phase's
    /// later rows (42.2..42.6, 42-rev) may ever follow it, never another
    /// phase's.
    #[test]
    fn ledger_row_42_1_at_end() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 42.1 |") )
            .expect("ledger missing the 42.1 row");
        for s in ["done", "phase42 42.1:", "R0_14_GATE_AUDIT.md"] {
            assert!(row.contains(s), "the 42.1 ledger row missing: {s}");
        }
        let tail_after = ledger.split("| 42.1 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(
                    row_id.trim(),
                    "42.2" | "42.3" | "42.4" | "42.5" | "42.6" | "42-rev"
                        | "42-corr" | "ARCHITECT" | "Architect"
                ) || row_id.starts_with("ARCHITECT"),
                "unexpected ledger row after 42.1's: {row_id}"
            );
        }
    }
}
