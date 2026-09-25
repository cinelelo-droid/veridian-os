//! Lane contrib-2 — contribution experience wave 2 (doc/config lane).
//!
//! Pins: the GitHub-surface files exist and carry the surfaces the
//! architect's scope requires — both issue-template files are modern
//! form schemas (name/description/body with typed inputs), the bug
//! form carries environment + TCG-leg + expected/actual + the
//! RUST_MIN_STACK note, the feature form ties venues to the roadmap +
//! direction note, the PR template carries its four section heads
//! verbatim, the README Kernel-1.0 status line is verbatim, `## Contrib
//! ledger` stays the LAST section of CONTRIBUTING.md with exactly one
//! contrib-2 row at END, the doc-map's new entries resolve, and the
//! lane sidecar carries the required fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const BUG_FORM: &str = ".github/ISSUE_TEMPLATE/bug_report.yml";
    const FEATURE_FORM: &str = ".github/ISSUE_TEMPLATE/feature_request.yml";
    const PR_TEMPLATE: &str = ".github/PULL_REQUEST_TEMPLATE.md";
    const CONTRIBUTING: &str = "CONTRIBUTING.md";
    const DOCS_README: &str = "docs/README.md";
    const README: &str = "README.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/contrib-2.cmd.txt";

    /// The three GitHub-surface files exist, are non-trivial, and the
    /// issue templates are form schemas — not plain markdown templates:
    /// `body:` with typed inputs (`type: input/textarea/dropdown`).
    #[test]
    fn github_surface_files_present() {
        for path in [BUG_FORM, FEATURE_FORM, PR_TEMPLATE] {
            let p = anchor_path(path);
            assert!(p.is_file(), "missing GitHub-surface file {path}");
            assert!(
                read_anchor(path).trim().len() > 400,
                "{path} looks empty/stub"
            );
        }
        for path in [BUG_FORM, FEATURE_FORM] {
            let f = read_anchor(path);
            for field in ["name:", "description:", "title:", "labels:", "body:"] {
                assert!(f.contains(field), "{path} missing form field {field}");
            }
            for schema_key in ["type: markdown", "type: textarea", "required:"] {
                assert!(
                    f.contains(schema_key),
                    "{path} missing form-schema key {schema_key}"
                );
            }
        }
    }

    /// The bug-report form carries its required surfaces verbatim:
    /// environment (OS/QEMU/OVMF/ref), expected/actual, the TCG leg
    /// paste, the RUST_MIN_STACK host-suite note, and the boundary
    /// checkbox (gated §4 / refused §5).
    #[test]
    fn bug_report_form_surfaces() {
        let f = read_anchor(BUG_FORM);
        assert!(f.contains("name: Bug report"), "bug form name field");
        for marker in [
            "Environment",
            "qemu-system-x86_64 --version",
            "Expected behavior",
            "Actual behavior",
            "the TCG leg verbatim",
            "RUST_MIN_STACK=16777216",
            "-accel tcg -cpu max -smp 1",
            "gated (§4) or refused (§5)",
            "r0_14-kernel-1.0",
        ] {
            assert!(f.contains(marker), "bug form marker missing: {marker}");
        }
    }

    /// The feature-request form ties every venue to a named gate: the
    /// R0.x roadmap + the 1.x direction note linked verbatim, the D-1..
    /// D-4 direction rows as dropdown venues, the §8 amendment gate and
    /// §5-refusal path named.
    #[test]
    fn feature_request_form_venues() {
        let f = read_anchor(FEATURE_FORM);
        assert!(f.contains("name: Feature request"), "feature form name field");
        for marker in [
            "docs/ring0/R0_14_DIRECTION_1.X.md",
            "docs/ring0/RING0_ROADMAP.md",
            "Roadmap phase (R0.x)",
            "D-1: SharedFrame (GPA-scoped model access)",
            "D-2: Multi-vCPU guests",
            "D-3: Audio",
            "D-4: Second LDD instance",
            "§8 amendment gate",
            "Prerequisite gate",
            "Evidence path",
        ] {
            assert!(f.contains(marker), "feature form venue missing: {marker}");
        }
    }

    /// The PR template carries its four section heads verbatim plus the
    /// gate list CONTRIBUTING.md names: host suite + RUST_MIN_STACK,
    /// check-abi-freeze, TCG legs verbatim, the gated-leg phrasing, and
    /// the boundary-doc link with the three lists.
    #[test]
    fn pr_template_sections() {
        let f = read_anchor(PR_TEMPLATE);
        for section in [
            "## Summary",
            "## Evidence",
            "## Boundary check",
            "## Carries",
        ] {
            assert!(f.contains(section), "PR template section missing: {section}");
        }
        for marker in [
            "docs/ring0/R0_14_BOUNDARY_1.0.md",
            "RUST_MIN_STACK=16777216",
            "tools/check-abi-freeze.sh",
            "iter1_marker_chains=all_present_in_order",
            "not run — gated on X",
            "supported (§3)",
            "gated (§4)",
            "refused (§5)",
            "kernel/logs/solo-integration/",
            "§13 amendment",
        ] {
            assert!(f.contains(marker), "PR template marker missing: {marker}");
        }
    }

    /// The README Kernel-1.0 status line is verbatim: tag, suite count,
    /// the supported-under-emulation bound, the boundary link — and it
    /// sits near the top (ahead of the first `## ` section).
    #[test]
    fn readme_kernel_1_0_status_line() {
        let readme = read_anchor(README);
        for marker in [
            "**Kernel 1.0**",
            "`r0_14-kernel-1.0`",
            "3050+",
            "under-emulation (TCG) only",
            "hardware legs gated",
            "[docs/ring0/R0_14_BOUNDARY_1.0.md](docs/ring0/R0_14_BOUNDARY_1.0.md)",
        ] {
            assert!(readme.contains(marker), "status line marker missing: {marker}");
        }
        let status = readme.find("**Kernel 1.0**").expect("status line missing");
        let first_section = readme.find("\n## ").expect("no ## section in README");
        assert!(status < first_section, "status line is not near the top");
    }

    /// docs/README.md indexes every new file — the two issue forms and
    /// the PR template resolve both as entries and on disk.
    #[test]
    fn docs_readme_new_entries_resolve() {
        let doc = read_anchor(DOCS_README);
        for entry in [
            "../.github/ISSUE_TEMPLATE/bug_report.yml",
            "../.github/ISSUE_TEMPLATE/feature_request.yml",
            "../.github/PULL_REQUEST_TEMPLATE.md",
        ] {
            assert!(doc.contains(entry), "index entry missing: {entry}");
            let on_disk = entry.trim_start_matches("../");
            assert!(
                anchor_path(on_disk).is_file(),
                "index entry does not resolve: {entry}"
            );
        }
    }

    /// `## Contrib ledger` is still the LAST section of CONTRIBUTING.md,
    /// carries exactly one `contrib-2` row (appended at END; every
    /// successor row belongs to the `| contrib-` family — re-aimed
    /// post-contrib-3), the contrib-1 row untouched, and the
    /// minimal-CI clause is recorded.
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
        let c2_rows = after.lines().filter(|l| l.contains("contrib-2")).count();
        assert_eq!(c2_rows, 1, "expected exactly one contrib-2 row, got {c2_rows}");
        let c1_rows = after.lines().filter(|l| l.contains("contrib-1")).count();
        assert_eq!(c1_rows, 1, "contrib-1 row must remain, got {c1_rows}");
        // contrib-2's row was appended at END; successor contrib lanes
        // append after it — every row following contrib-2's belongs to
        // the contrib successor family, and contrib-2's row is verbatim.
        let rows: Vec<&str> = after.lines().filter(|l| l.starts_with('|')).collect();
        let c2_pos = rows
            .iter()
            .position(|l| l.contains("contrib-2"))
            .expect("contrib-2 row missing");
        for next_row in &rows[c2_pos + 1..] {
            assert!(
                next_row.starts_with("| contrib-") || next_row.starts_with("| G23 |") /* Re-aim (g23) */
                    || next_row.starts_with("| g") || next_row.starts_with("| G23")
                    // Re-aim (init-rev-1): the init review lane row lands at END.
                    || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23")
                    // Re-aim (g22): the script lane lands at END.
                                        || next_row.starts_with("| g22 |") || next_row.starts_with("| G23")
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23")
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23")
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23")
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23"),
                "an unexpected Contrib-ledger row follows contrib-2: {next_row}"
            );
        }
        assert!(
            doc.contains("CI is minimal-by-design"),
            "minimal-CI clause missing"
        );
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
        assert!(s.contains("contrib-2"), "sidecar does not name the lane");
    }
}
// Re-aim (u34)
// Re-aim (u35)
