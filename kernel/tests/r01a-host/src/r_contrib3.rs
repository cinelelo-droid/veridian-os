//! Lane contrib-3 — the 1.0 release-notes + security-policy half of the
//! contribution experience (doc/structure lane).
//!
//! Pins: `CHANGELOG.md` exists at root with the `r0_14-kernel-1.0`
//! release section carrying the full structure (highlights, supported,
//! gated, refused, known limitations, upgrading/amendment policy); the
//! tag anchor and every doc/tool path the changelog cites resolves
//! on disk; `docs/SECURITY.md` exists with its policy sections (scope,
//! what counts, out of scope, how to report, audit lineage, the
//! `hoplite/parion-f1e092d0` fixed-in-version honesty); the README
//! carries the CHANGELOG link under the status block; `docs/README.md`
//! indexes both new files and the entries resolve; `## Contrib ledger`
//! stays the LAST section of CONTRIBUTING.md with exactly one contrib-3
//! row at END; and the lane sidecar exists with the required fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const CHANGELOG: &str = "CHANGELOG.md";
    const SECURITY: &str = "docs/SECURITY.md";
    const README: &str = "README.md";
    const DOCS_README: &str = "docs/README.md";
    const CONTRIBUTING: &str = "CONTRIBUTING.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/contrib-3.cmd.txt";

    /// CHANGELOG.md exists at the repo root, is non-trivial, and names
    /// the release section for the tag verbatim.
    #[test]
    fn changelog_present_with_release_section() {
        let p = anchor_path(CHANGELOG);
        assert!(p.is_file(), "missing {CHANGELOG}");
        let c = read_anchor(CHANGELOG);
        assert!(c.trim().len() > 1000, "{CHANGELOG} looks stub");
        assert!(
            c.contains("## [r0_14-kernel-1.0] - 2026-09-23"),
            "CHANGELOG missing the r0_14-kernel-1.0 release section"
        );
    }

    /// The release section carries the lane's required structure:
    /// highlights, what works (supported), gated/experimental, refused,
    /// known limitations, and the upgrading/amendment policy.
    #[test]
    fn changelog_structure() {
        let c = read_anchor(CHANGELOG);
        for section in [
            "### Highlights",
            "### What works",
            "### What is gated",
            "### What is refused",
            "### Known limitations",
            "### Upgrading",
        ] {
            assert!(c.contains(section), "CHANGELOG missing `{section}`");
        }
        // The honesty discipline: supported is TCG-under-emulation only,
        // and the tag anchor is named.
        for marker in [
            "supported-under-emulation",
            "under-emulation",
            "r0_14-kernel-1.0",
            "TCG",
        ] {
            assert!(c.contains(marker), "CHANGELOG missing `{marker}`");
        }
    }

    /// Every doc/tool anchor the changelog cites resolves on disk —
    /// the boundary doc, the ABI freeze, the TCB statement, the gate
    /// audit, the release doc, QUICKSTART, the release tool, the
    /// manifest, and the ABI manifest.
    #[test]
    fn changelog_anchors_resolve() {
        let c = read_anchor(CHANGELOG);
        for anchor in [
            "docs/ring0/R0_14_BOUNDARY_1.0.md",
            "docs/ring0/ABI-FREEZE-1.0.md",
            "docs/ring0/R0_14_TCB_STATEMENT.md",
            "docs/ring0/R0_14_GATE_AUDIT.md",
            "docs/ring0/RELEASE-1.0.md",
            "docs/QUICKSTART.md",
            "tools/release.sh",
            "tools/check-abi-freeze.sh",
            "manifest/userland.toml",
            "conformance/abi-freeze-1.0.manifest.txt",
        ] {
            assert!(
                c.contains(anchor),
                "CHANGELOG does not cite anchor {anchor}"
            );
            assert!(
                anchor_path(anchor).is_file(),
                "CHANGELOG anchor does not resolve: {anchor}"
            );
        }
        // The supported/gated/refused lists name the boundary's own
        // three-list contract verbatim.
        for cell in ["S-1", "S-6", "G-1", "G-15", "R-1", "R-6"] {
            assert!(c.contains(cell), "CHANGELOG missing boundary cell {cell}");
        }
    }

    /// docs/SECURITY.md exists and carries the policy's required
    /// sections: scope/threat-model, what counts, out of scope, how to
    /// report (the `[security]` tag path), the docs/audits lineage, and
    /// the hoplite integration-branch fixed-in-version honesty.
    #[test]
    fn security_md_sections() {
        let p = anchor_path(SECURITY);
        assert!(p.is_file(), "missing {SECURITY}");
        let s = read_anchor(SECURITY);
        for marker in [
            "# Security policy",
            "## What counts as a security issue",
            "## Out of scope",
            "## How to report",
            "## Audit lineage and fixes",
            "boundary violation",
            "capability-authority escape",
            "wire totality break",
            "[security]",
            "docs/audits/",
            "docs/ring0/R0_14_BOUNDARY_1.0.md",
            "docs/ring0/THREAT_MODEL.md",
            "hoplite/parion-f1e092d0",
        ] {
            assert!(s.contains(marker), "SECURITY.md missing `{marker}`");
        }
    }

    /// The README carries the release-notes link under the Kernel-1.0
    /// status block, and the status line itself is untouched (tag +
    /// under-emulation bound + boundary link still verbatim).
    #[test]
    fn readme_release_notes_link() {
        let readme = read_anchor(README);
        for marker in [
            "**Kernel 1.0**",
            "`r0_14-kernel-1.0`",
            "under-emulation (TCG) only",
            "[docs/ring0/R0_14_BOUNDARY_1.0.md](docs/ring0/R0_14_BOUNDARY_1.0.md)",
            "[CHANGELOG.md](CHANGELOG.md)",
        ] {
            assert!(readme.contains(marker), "README marker missing: {marker}");
        }
        let status = readme.find("**Kernel 1.0**").expect("status line missing");
        let link = readme
            .find("[CHANGELOG.md](CHANGELOG.md)")
            .expect("CHANGELOG link missing");
        let first_section = readme.find("\n## ").expect("no ## section in README");
        assert!(
            status < link && link < first_section,
            "CHANGELOG link is not under the status block"
        );
    }

    /// docs/README.md indexes both new files — the entries resolve
    /// both as text and on disk (`../CHANGELOG.md` is repo-root
    /// relative; `SECURITY.md` is docs-relative).
    #[test]
    fn docs_readme_new_entries_resolve() {
        let doc = read_anchor(DOCS_README);
        for (entry, on_disk) in [
            ("../CHANGELOG.md", "CHANGELOG.md"),
            ("SECURITY.md", "docs/SECURITY.md"),
        ] {
            assert!(doc.contains(entry), "index entry missing: {entry}");
            assert!(
                anchor_path(on_disk).is_file(),
                "index entry does not resolve: {entry}"
            );
        }
    }

    /// `## Contrib ledger` is still the LAST section of CONTRIBUTING.md,
    /// carries exactly one `contrib-3` row at END (the earlier contrib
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
        let c3_rows = after.lines().filter(|l| l.contains("contrib-3")).count();
        assert_eq!(c3_rows, 1, "expected exactly one contrib-3 row, got {c3_rows}");
        // contrib-3's row was appended at END; successor contrib lanes
        // append after it — every row following contrib-3's belongs to
        // the contrib successor family, and contrib-3's row is verbatim
        // (successor-family convention: re-aimed post-contrib-4, never
        // weakened).
        let rows: Vec<&str> = after.lines().filter(|l| l.starts_with('|')).collect();
        let c3_pos = rows
            .iter()
            .position(|l| l.contains("contrib-3"))
            .expect("contrib-3 row missing");
        let c3_row = rows[c3_pos];
        for next_row in &rows[c3_pos + 1..] {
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
                "an unexpected Contrib-ledger row follows contrib-3: {next_row}"
            );
        }
        for marker in [
            "CHANGELOG.md",
            "docs/SECURITY.md",
            "contrib/c3",
            "r_contrib3",
            "contrib-3.cmd.txt",
        ] {
            assert!(c3_row.contains(marker), "contrib-3 row missing `{marker}`");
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
        assert!(s.contains("contrib-3"), "sidecar does not name the lane");
    }
}
// Re-aim (u34)
// Re-aim (u35)
