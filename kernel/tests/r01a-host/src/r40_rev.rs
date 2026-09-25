//! Phase 40-rev (p40/rev): the exit-gate review's own structural pins —
//! report presence + verdict token, the `40-rev` row's END position in
//! the ledger, the sidecar's required fields, and findings-count
//! consistency between the report and the ledger row. Structural
//! `read_anchor` pins only — zero ABI rows, zero functional surface.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const PLAN: &str = "PLAN-PHASE40.md";
    const REPORT: &str = "REVIEW-INTERNAL-PHASE40-2026-09-22.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r40-rev.cmd.txt";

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
            "0 critical / 0 major / 2 minor / 2 notes",
            "m-40rev-1",
            "m-40rev-2",
            "n-40rev-1",
            "n-40rev-2",
            "## Evidence reproduction",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// The 40-rev row sits at END modulo Phase-40 closing rows — only a
    /// `40-*` corrective row may follow it before `## Sign-off` (the
    /// 40-rev-corr discharge lane lands there; never another phase's).
    #[test]
    fn rev_row_is_the_ledgers_last() {
        let ledger = ledger();
        let after = ledger
            .split("| 40-rev |")
            .nth(1)
            .expect("ledger missing the 40-rev row");
        for row_id in after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                row_id.starts_with("40-"),
                "a non-Phase-40 ledger row follows 40-rev: {row_id}"
            );
        }
    }

    /// The 40-rev row itself is complete: verdict + counts + status +
    /// commit needle, and it names both minors and both notes.
    #[test]
    fn rev_row_carries_verdict_and_dispositions() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 40-rev |") )
            .expect("ledger missing the 40-rev row");
        for needle in [
            "SOUND",
            "m-40rev-1",
            "m-40rev-2",
            "n-40rev-1",
            "n-40rev-2",
            "done",
            "phase40 rev:",
            "r40-rev.cmd.txt",
            "REVIEW-INTERNAL-PHASE40-2026-09-22.md",
        ] {
            assert!(row.contains(needle), "40-rev row missing `{needle}`");
        }
    }

    /// The sidecar exists and carries the audit convention's fields.
    #[test]
    fn sidecar_present_with_convention_fields() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: p40/rev",
            "VERDICT: SOUND",
            "9477093b",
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
            .find(|l| l.starts_with("| 40-rev |") )
            .expect("ledger missing the 40-rev row");
        assert!(
            report.contains("0c/0M/2m/2n") && row.contains("0c/0M/2m/2n"),
            "the compact tally is not identical in report and ledger row"
        );
        assert!(
            report.contains("0 critical / 0 major / 2 minor / 2 notes"),
            "report missing the spelled-out tally"
        );
    }
}
