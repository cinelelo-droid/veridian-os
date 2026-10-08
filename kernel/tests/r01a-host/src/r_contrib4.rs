//! Lane contrib-4 — the final contribution-experience polish (doc/
//! GitHub-surface lane).
//!
//! Pins: `docs/GOVERNANCE.md` exists and names the pipeline stages in
//! order (audit → corrective → review) with the required sections; the
//! `.github/ISSUE_TEMPLATE/` stack carries `finding.yml` +
//! `improvement.yml` alongside contrib-2's forms with the required
//! fields; `PULL_REQUEST_TEMPLATE.md` carries the lane checklist
//! (suite/freeze/sidecar/ledger/discipline); `docs/audits/README.md`
//! indexes every `AUDIT-REPORT-*` on disk with the findings-filed vs
//! clean tally matching; `docs/README.md` indexes the new files;
//! `## Contrib ledger` stays the LAST section of CONTRIBUTING.md with
//! exactly one contrib-4 row at END; and the lane sidecar exists with
//! the required fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const GOVERNANCE: &str = "docs/GOVERNANCE.md";
    const FINDING: &str = ".github/ISSUE_TEMPLATE/finding.yml";
    const IMPROVEMENT: &str = ".github/ISSUE_TEMPLATE/improvement.yml";
    const BUG_REPORT: &str = ".github/ISSUE_TEMPLATE/bug_report.yml";
    const FEATURE: &str = ".github/ISSUE_TEMPLATE/feature_request.yml";
    const PR_TEMPLATE: &str = ".github/PULL_REQUEST_TEMPLATE.md";
    const AUDITS_README: &str = "docs/audits/README.md";
    const DOCS_README: &str = "docs/README.md";
    const CONTRIBUTING: &str = "CONTRIBUTING.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/contrib-4.cmd.txt";

    /// docs/GOVERNANCE.md exists, is non-trivial, and names the pipeline
    /// stages verbatim and in order — audit, then corrective, then
    /// review.
    #[test]
    fn governance_pipeline_stages_in_order() {
        let p = anchor_path(GOVERNANCE);
        assert!(p.is_file(), "missing {GOVERNANCE}");
        let g = read_anchor(GOVERNANCE);
        assert!(g.trim().len() > 3000, "{GOVERNANCE} looks stub");
        assert!(
            g.contains("audit → corrective → review"),
            "GOVERNANCE missing the `audit → corrective → review` spine"
        );
        let audit = g.find("Audit lane").expect("Audit lane stage missing");
        let corr = g
            .find("Corrective lane")
            .expect("Corrective lane stage missing");
        let review = g.find("Review lane").expect("Review lane stage missing");
        assert!(
            audit < corr && corr < review,
            "pipeline stages out of order"
        );
    }

    /// GOVERNANCE.md carries the required sections: the three lane-kind
    /// disciplines, the defect-evidence pin lifecycle, the merge
    /// convention, the §8 amendment-class gate, the report-don't-fix
    /// contribution rule, and the honest solo-author bound.
    #[test]
    fn governance_sections() {
        let g = read_anchor(GOVERNANCE);
        for marker in [
            "### 1. Audit lane — reports, never fixes",
            "### 2. Corrective lane — fixes what a report filed",
            "### 3. Review lane — re-verifies, never fixes",
            "read-only",
            "## The defect-evidence pin lifecycle",
            "re-aim",
            "## The merge convention",
            "## The amendment gate",
            "additive-only until ABI 2.0",
            "docs/ring0/decisions/",
            "tools/check-abi-freeze.sh",
            ".github/workflows/abi-freeze.yml",
            "findings-filed",
            "report the finding; don't fix your own finding",
            "## What this document does not claim",
        ] {
            assert!(g.contains(marker), "GOVERNANCE missing `{marker}`");
        }
    }

    /// The issue-template stack: contrib-2's forms kept, plus
    /// `finding.yml` (surface/anchor/reproducer/impact/severity — all
    /// required) and `improvement.yml` (surface/rationale +
    /// directions-compliance checklist citing R-/P- rules).
    #[test]
    fn issue_templates_required_fields() {
        for t in [FINDING, IMPROVEMENT, BUG_REPORT, FEATURE] {
            assert!(anchor_path(t).is_file(), "missing template {t}");
        }
        let f = read_anchor(FINDING);
        for field in [
            "id: surface",
            "id: anchor",
            "id: reproducer",
            "id: impact",
            "id: severity",
        ] {
            assert!(f.contains(field), "finding.yml missing `{field}`");
        }
        // Every field above is required — count required: true marks.
        let required = f.matches("required: true").count();
        assert!(
            required >= 5,
            "finding.yml required-field count drifted: {required}"
        );
        let i = read_anchor(IMPROVEMENT);
        for marker in [
            "id: surface",
            "id: rationale",
            "id: rules_touched",
            "id: directions_compliance",
            "R-1..R-6",
            "P42-R1..R7",
            "amendment-class",
        ] {
            assert!(i.contains(marker), "improvement.yml missing `{marker}`");
        }
        // The classic bug report keeps its verbatim TCG repro leg.
        let b = read_anchor(BUG_REPORT);
        assert!(
            b.contains("TCG leg verbatim"),
            "bug_report.yml lost the TCG repro leg"
        );
    }

    /// The PR template keeps contrib-2's four section heads and now
    /// carries the lane checklist: suite gate, freeze gate, sidecar,
    /// ledger row at END, lane discipline — as real checkboxes.
    #[test]
    fn pr_template_lane_checklist() {
        let pr = read_anchor(PR_TEMPLATE);
        for head in [
            "## Summary",
            "## Evidence",
            "## Boundary check",
            "## Carries",
            "## Lane checklist",
        ] {
            assert!(pr.contains(head), "PR template missing `{head}`");
        }
        for item in [
            "Suite gate",
            "Freeze gate",
            "Sidecar",
            "Ledger row",
            "Lane discipline",
            "tools/check-abi-freeze.sh",
            "kernel/logs/solo-integration/",
        ] {
            assert!(pr.contains(item), "PR checklist missing `{item}`");
        }
        let boxes = pr.matches("- [ ]").count();
        assert!(boxes >= 5, "expected ≥5 checkboxes, got {boxes}");
    }

    /// docs/audits/README.md indexes every `AUDIT-REPORT-*.md` on disk —
    /// each report filename appears in the index, and the machine-
    /// checkable tally (`findings-filed` N · `clean` 0) matches the
    /// on-disk count.
    #[test]
    fn audits_index_tally_matches_reports() {
        let audits_dir = anchor_path("docs/audits");
        let mut reports: Vec<String> = std::fs::read_dir(&audits_dir)
            .expect("docs/audits unreadable")
            .filter_map(|e| {
                let name = e.ok()?.file_name().to_str()?.to_string();
                (name.starts_with("AUDIT-REPORT-") && name.ends_with(".md")).then_some(name)
            })
            .collect();
        reports.sort();
        assert!(
            reports.len() >= 8,
            "expected ≥8 AUDIT-REPORT-* files, found {}",
            reports.len()
        );
        let idx = read_anchor(AUDITS_README);
        for r in &reports {
            assert!(idx.contains(r), "audits index missing report {r}");
        }
        let tally = idx
            .split("`findings-filed` ")
            .nth(1)
            .and_then(|s| s.split_whitespace().next())
            .and_then(|n| n.parse::<usize>().ok())
            .expect("`findings-filed` tally missing from index");
        assert_eq!(
            tally,
            reports.len(),
            "findings-filed tally drifted from reports on disk"
        );
        assert!(idx.contains("`clean` 0"), "index lost the `clean` 0 tally");
        // Every table row carries a date + severity-alphabet count.
        for marker in ["2026-09-2", "c/", "M/", "m/", "n"] {
            assert!(idx.contains(marker), "index row shape drifted: {marker}");
        }
    }

    /// docs/README.md indexes the lane's new files — the entries
    /// resolve both as text and on disk.
    #[test]
    fn docs_readme_new_entries_resolve() {
        let doc = read_anchor(DOCS_README);
        for (entry, on_disk) in [
            ("GOVERNANCE.md", "docs/GOVERNANCE.md"),
            ("audits/README.md", "docs/audits/README.md"),
            ("finding.yml", ".github/ISSUE_TEMPLATE/finding.yml"),
            ("improvement.yml", ".github/ISSUE_TEMPLATE/improvement.yml"),
        ] {
            assert!(doc.contains(entry), "index entry missing: {entry}");
            assert!(
                anchor_path(on_disk).is_file(),
                "index entry does not resolve: {entry}"
            );
        }
    }

    /// `## Contrib ledger` is still the LAST section of CONTRIBUTING.md,
    /// carries exactly one `contrib-4` row at END (the earlier contrib
    /// rows untouched), and the row names the deliverables.
    #[test]
    fn contrib_ledger_row_at_end() {
        let doc = read_anchor(CONTRIBUTING);
        let after = doc
            .split("## Contrib ledger")
            .nth(1)
            .expect("## Contrib ledger missing");
        assert!(
            !after.contains("\n## "),
            "a section follows the ledger — it must be at END"
        );
        let c4_rows = after.lines().filter(|l| l.contains("contrib-4")).count();
        assert_eq!(
            c4_rows, 1,
            "expected exactly one contrib-4 row, got {c4_rows}"
        );
        let rows: Vec<&str> = after.lines().filter(|l| l.starts_with('|')).collect();
        let last_row = rows.last().expect("no ledger rows");
        assert!(
            last_row.contains("contrib-4")
                || last_row.starts_with("| a-init-corr |") || last_row.starts_with("| G23 |") || last_row.starts_with("| G24 |") /* Re-aim (g24) */ || last_row.starts_with("| G26 |") /* Re-aim (g26) */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ ||  last_row.starts_with("| g22-r2-corr |") || last_row.starts_with("| G24 |") /* Re-aim (g24) */ || last_row.starts_with("| G26 |") /* Re-aim (g26) */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ || last_row.starts_with("| U36 |") /* Re-aim (g23) */ /* Re-aim (a-init-corr) */  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    // Re-aim (u30): the case lane lands at END.
                || last_row.starts_with("| G24 |")  /* Re-aim (g24) */ || last_row.starts_with("| G26 |") /* Re-aim (g26) */ || last_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                || last_row.starts_with("| U30 |") || last_row.starts_with("| G23") || last_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (a-init-corr) */ || last_row.starts_with("| G26 |") /* Re-aim (g26) */ || last_row.starts_with("| G27 |") /* Re-aim (g27) */
                || crate::successor_admits(last_row), /* Re-aim (wave4-corr-rev1): admit the END row via successor_admits ROWS */
            "last ledger row is not contrib-4's: {last_row}"
        );
        for marker in [
            "GOVERNANCE.md",
            "finding.yml",
            "improvement.yml",
            "audits/README.md",
            "contrib/stack-4",
            "r_contrib4",
            "contrib-4.cmd.txt",
        ] {
            assert!(
                last_row.contains(marker),
                "contrib-4 row missing `{marker}`"
            );
        }
    }

    /// The lane sidecar exists with the required fields.
    #[test]
    fn sidecar_fields() {
        let p = anchor_path(SIDECAR);
        assert!(p.is_file(), "missing sidecar {SIDECAR}");
        let s = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE",
        ] {
            assert!(s.contains(field), "sidecar field missing: {field}");
        }
        assert!(s.contains("contrib-4"), "sidecar does not name the lane");
    }
}
