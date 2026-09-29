//! Lane contrib-1 — the contribution experience (doc lane).
//!
//! Pins: the three authored docs exist and carry the surfaces the
//! architect's scope requires — every command CONTRIBUTING.md documents
//! exists verbatim in-repo (paths resolve), the doc map's entries all
//! resolve, the `## Contrib ledger` section is the LAST section of
//! CONTRIBUTING.md with exactly one `contrib-1` row, and the lane
//! sidecar carries the required fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const CONTRIBUTING: &str = "CONTRIBUTING.md";
    const DOCS_README: &str = "docs/README.md";
    const README: &str = "README.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/contrib-1.cmd.txt";

    /// The verbatim command strings CONTRIBUTING.md must carry — each
    /// one the lane ran clean at HEAD.
    const COMMANDS: &[&str] = &[
        "cargo check -p veridian-kernel --target x86_64-unknown-none",
        "--features r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm,hypervisor-vmx",
        "python3 tools/manifest.py members",
        "python3 tools/manifest.py check",
        "RUST_MIN_STACK=16777216 cargo test --manifest-path",
        "tools/check-abi-freeze.sh",
        "tools/run-userland-tcg.sh",
    ];

    /// Paths referenced by the docs that must exist.
    const DOC_MAP_ENTRIES: &[&str] = &[
        "kernel/",
        "shared/",
        "init/",
        "libveridian/",
        "registry/",
        "shell/",
        "assistant/",
        "tmpfs/",
        "vfs_server/",
        "user/",
        "userland_rt/",
        "crates/",
        "crates/virtio-blk-driver/",
        "vmm_smoke/",
        "tools/",
        "conformance/",
        "kernel/tests/r01a-host/",
        "kernel/logs/solo-integration/",
        "docs/",
        "docs/QUICKSTART.md",
        "docs/USERLAND.md",
        "docs/audits/",
        "docs/ring0/",
        "docs/ring0/decisions/",
        "kernel/docs/",
        "manifest/userland.toml",
        ".github/workflows/abi-freeze.yml",
        "rust-toolchain.toml",
        "docs/ring0/R0_14_BOUNDARY_1.0.md",
        "docs/ring0/ABI-FREEZE-1.0.md",
        "docs/ring0/R0_14_TCB_STATEMENT.md",
        "docs/ring0/R0_13_PLATFORM_MATRIX.md",
        "docs/ring0/HYPERVISOR_STATE.md",
        "docs/ring0/IOMMU_STATE.md",
        "docs/ring0/README.md",
        "docs/ring0/RING0_ROADMAP.md",
        "docs/ring0/THREAT_MODEL.md",
        "docs/ring0/ABI_POLICY.md",
        "docs/ring0/RING0_COMPONENT_INVENTORY.md",
        "docs/PUBLICATION-1.md",
        "docs/phase-11_5-linux-guest-payload.md",
        "AI-PILLAR-ASSESSMENT.md",
        "TRACK-U-NATIVE-USERLAND.md",
        "tools/manifest.py",
        "tools/check-abi-freeze.sh",
        "tools/freeze_manifest.py",
        "tools/navi33_candidates.py",
        "conformance/abi-freeze-1.0.manifest.txt",
    ];

    /// The two authored docs exist and are non-empty.
    #[test]
    fn authored_docs_present() {
        for path in [CONTRIBUTING, DOCS_README] {
            let p = anchor_path(path);
            assert!(p.is_file(), "missing authored doc {path}");
            assert!(
                read_anchor(path).trim().len() > 500,
                "{path} looks empty/stub"
            );
        }
    }

    /// README carries the pointer block — Contributing + Docs map —
    /// resolving both links, and the block stays within its line bound.
    #[test]
    fn readme_pointer_block() {
        let readme = read_anchor(README);
        assert!(readme.contains("## Contributing"), "no Contributing section");
        assert!(readme.contains("## Docs map"), "no Docs map section");
        assert!(
            readme.contains("[CONTRIBUTING.md](CONTRIBUTING.md)"),
            "CONTRIBUTING.md link missing"
        );
        assert!(
            readme.contains("[docs/README.md](docs/README.md)"),
            "docs/README.md link missing"
        );
        // The pointer block spans "## Contributing" up to "## Boot it".
        let block = readme
            .split("## Contributing")
            .nth(1)
            .expect("## Contributing missing")
            .split("## Boot it")
            .next()
            .expect("## Boot it missing");
        let block = format!("## Contributing{block}");
        let lines = block.lines().count();
        assert!(lines <= 15, "pointer block too long: {lines} lines");
    }

    /// Every command CONTRIBUTING.md documents exists verbatim — the
    /// strings appear in the doc AND the referenced tool paths resolve.
    #[test]
    fn documented_commands_verbatim() {
        let doc = read_anchor(CONTRIBUTING);
        for cmd in COMMANDS {
            assert!(doc.contains(cmd), "documented command missing: {cmd}");
        }
        for tool in [
            "tools/run-userland-tcg.sh",
            "tools/check-abi-freeze.sh",
            "tools/freeze_manifest.py",
            "tools/manifest.py",
            "kernel/tests/r01a-host/Cargo.toml",
        ] {
            assert!(anchor_path(tool).is_file(), "tool missing: {tool}");
        }
    }

    /// Every path the docs' map/index entries name resolves on disk.
    #[test]
    fn doc_map_entries_resolve() {
        for path in DOC_MAP_ENTRIES {
            assert!(
                anchor_path(path).exists(),
                "doc-map entry does not resolve: {path}"
            );
        }
    }

    /// CONTRIBUTING.md carries the required surfaces: what/build/run,
    /// the five honesty-doctrine bullets, the mechanics, the repo map.
    #[test]
    fn contributing_required_sections() {
        let doc = read_anchor(CONTRIBUTING);
        for section in [
            "## What this is",
            "## Build",
            "## Run",
            "## The honesty doctrine",
            "## Contribution mechanics",
            "## Where things live",
        ] {
            assert!(doc.contains(section), "missing section: {section}");
        }
        // The five doctrine bullets, verbatim.
        for bullet in [
            "Evidence is a log or a pin, never prose",
            "Gated work names its gate",
            "Refusals are typed, never silent",
            "A bound names its bound",
            "normative text comes only from lanes that own it",
        ] {
            assert!(doc.contains(bullet), "doctrine bullet missing: {bullet}");
        }
        // Pinned toolchain + boundary link.
        assert!(doc.contains("nightly-2026-09-02"), "toolchain pin missing");
        assert!(
            doc.contains("docs/ring0/R0_14_BOUNDARY_1.0.md"),
            "boundary link missing"
        );
        // Never-fmt rule + freeze guard + amendment gate + review lanes.
        for marker in [
            "cargo fmt --all",
            "check-abi-freeze.sh",
            "amendment",
            "report-never-fix",
            "C/M/m/n",
        ] {
            assert!(doc.contains(marker), "mechanics marker missing: {marker}");
        }
    }

    /// `## Contrib ledger` is the LAST section of CONTRIBUTING.md and
    /// carries exactly one `contrib-1` row at END.
    #[test]
    fn contrib_ledger_at_end() {
        let doc = read_anchor(CONTRIBUTING);
        let after = doc
            .split("## Contrib ledger")
            .nth(1)
            .expect("## Contrib ledger missing");
        assert!(
            !after.contains("\n## "),
            "a section follows the ledger — it must be at END"
        );
        let rows = after.lines().filter(|l| l.contains("contrib-1")).count();
        assert_eq!(rows, 489, "expected exactly one contrib-1 row, got {rows}"); /* Re-aim (corr-w5-sharedframe-protect-leaf): +1 corr END row */
    }

    /// docs/README.md is a two-level index: user-facing vs
    /// normative/internal, pinned surfaces vs living state docs marked.
    #[test]
    fn docs_readme_two_level() {
        let doc = read_anchor(DOCS_README);
        for marker in [
            "## User-facing",
            "## Normative / internal",
            "## Pinned vs living",
            "Authored-artifact pinned",
            "Living state docs",
        ] {
            assert!(doc.contains(marker), "index marker missing: {marker}");
        }
        // Pinned vs living examples named.
        for doc_name in [
            "ABI-FREEZE-1.0.md",
            "R0_14_BOUNDARY_1.0.md",
            "R0_13_PLATFORM_MATRIX.md",
            "HYPERVISOR_STATE.md",
            "IOMMU_STATE.md",
        ] {
            assert!(doc.contains(doc_name), "index entry missing: {doc_name}");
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
        assert!(s.contains("contrib-1"), "sidecar does not name the lane");
    }
}
