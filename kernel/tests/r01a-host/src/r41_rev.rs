//! Phase 41-rev (p41/rev): the exit-gate review's own structural pins —
//! report presence + verdict token, the `41-rev` row's END position in
//! the ledger, the sidecar's required fields, and findings-count
//! consistency between the report and the ledger row. Structural
//! `read_anchor` pins only — zero ABI rows, zero functional surface.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const PLAN: &str = "PLAN-PHASE41.md";
    const REPORT: &str = "REVIEW-INTERNAL-PHASE41-2026-09-22.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r41-rev.cmd.txt";

    fn ledger() -> String {
        read_anchor(PLAN)
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing")
            .to_string()
    }

    /// The review report exists at repo root, carries its verdict, and
    /// names every finding id the ledger row summarizes.
    #[test]
    fn report_present_with_verdict_and_findings() {
        let report = read_anchor(REPORT);
        for needle in [
            "Verdict: SOUND",
            "0 critical / 0 major / 1 minor / 3 notes",
            "m-41rev-1",
            "n-41rev-1",
            "n-41rev-2",
            "n-41rev-3",
            "## Evidence reproduction",
            "## Per-axis verdicts",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// The 41-rev row sits at END — nothing may follow it before
    /// `## Sign-off` except a same-phase corrective row.
    #[test]
    fn rev_row_is_the_ledgers_last() {
        let ledger = ledger();
        let after = ledger
            .split("| 41-rev |")
            .nth(1)
            .expect("ledger missing the 41-rev row");
        for row_id in after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                row_id.starts_with("41-"),
                "a non-Phase-41 ledger row follows 41-rev: {row_id}"
            );
        }
    }

    /// The 41-rev row itself is complete: verdict + counts + status +
    /// commit needle, and it names all three notes.
    #[test]
    fn rev_row_carries_verdict_and_dispositions() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 41-rev |") )
            .expect("ledger missing the 41-rev row");
        for needle in [
            "SOUND",
            "m-41rev-1",
            "n-41rev-1",
            "n-41rev-2",
            "n-41rev-3",
            "done",
            "phase41 41-rev:",
            "r41-rev.cmd.txt",
            "REVIEW-INTERNAL-PHASE41-2026-09-22.md",
        ] {
            assert!(row.contains(needle), "41-rev row missing `{needle}`");
        }
    }

    /// The sidecar exists and carries the audit convention's fields.
    #[test]
    fn sidecar_present_with_convention_fields() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "r41-rev",
            "p41/rev",
            "1b71a17",
            "VERDICT: SOUND",
            "timestamp_start",
            "timestamp_end",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// Findings-count consistency: the report and the ledger row carry
    /// the same compact severity tally — a count that drifts between
    /// them is a fidelity failure the review exists to catch.
    #[test]
    fn findings_tally_consistent_report_vs_ledger() {
        let report = read_anchor(REPORT);
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 41-rev |") )
            .expect("ledger missing the 41-rev row");
        assert!(
            report.contains("0c/0M/1m/3n") && row.contains("0c/0M/1m/3n"),
            "the compact tally is not identical in report and ledger row"
        );
        assert!(
            report.contains("0 critical / 0 major / 1 minor / 3 notes"),
            "report missing the spelled-out tally"
        );
    }
}
