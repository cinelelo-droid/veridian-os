//! F-MAP-RET-1: drive production mapping and anonymous-map refusal bodies.
//! Host adapters verify finite ordering/ownership, not remote TLB delivery.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;
    use std::sync::OnceLock;

    fn run() -> &'static str {
        static RESULT: OnceLock<String> = OnceLock::new();
        RESULT.get_or_init(|| {
            let root = repo_root();
            let output = Command::new("python3")
                .arg(root.join("kernel/tests/r01a-host/fixtures/drive-map-table-retention.py"))
                .arg(&root)
                .arg(root.join("target/map-table-retention-host"))
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .expect("production-body host driver");
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                output.status.success(),
                "production-body drive failed:\n{text}"
            );
            text
        })
    }

    #[test]
    fn partial_install_and_rollback_reclaim_require_acknowledgment() {
        for case in [
            "anonymous_install_oom_reclaims_data_and_partial_tables",
            "partial_table_oom_with_unproven_invalidation_retains_allocations",
            "acknowledged_rollback_precedes_table_reclaim_with_legacy_data_quarantine",
            "unproven_rollback_retains_data_and_detached_tables",
            "unproven_rollback_preserves_neighbor_and_retains_new_child_table",
        ] {
            assert!(
                run().contains(&format!("::{case} ... ok")),
                "missing {case}"
            );
        }
    }

    #[test]
    fn success_refusal_and_overwrite_preserve_existing_ownership() {
        for case in [
            "successful_map_keeps_data_and_tables",
            "rejected_argument_does_not_allocate_or_invalidate",
            "failed_overwrite_restores_original_leaf_without_freeing_either_data_frame",
        ] {
            assert!(
                run().contains(&format!("::{case} ... ok")),
                "missing {case}"
            );
        }
    }

    #[test]
    fn interface_preserved_and_new_error_uses_existing_fail_closed_classifier() {
        let vmm = read_anchor("kernel/src/mm/vmm.rs");
        let start = vmm.find("    pub fn map_page(").unwrap();
        let end = vmm[start..].find("\n    }").unwrap() + start;
        let map = &vmm[start..end];
        assert!(map.contains("Result<(), &'static str>"));
        assert!(map.contains("map rollback invalidation unproven; table frames retained"));
        let syscall = read_anchor("kernel/src/syscall/mod.rs");
        assert!(syscall
            .contains("err == MAP_ERR_SHOOTDOWN_UNPROVEN || !MAP_ERR_PROVEN_SAFE.contains(&err)"));
        assert!(!syscall.contains("\"map rollback invalidation unproven; table frames retained\""));
    }

    #[test]
    fn records_disclose_retention_and_bound() {
        let doc = read_anchor("docs/tracku/W25_MAP_TABLE_RETENTION.md");
        assert!(doc.contains("F-MAP-RET-1"));
        assert!(doc.contains("Huge/gigantic-page and MMIO"));
        assert!(doc.contains("no recovery queue"));
        let tracker = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            tracker
                .lines()
                .filter(|l| l.starts_with("| w25-map-table-retention |"))
                .count(),
            1
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/w25-map-table-retention.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "never_touched:",
        ] {
            assert!(sidecar.contains(field), "missing sidecar {field}");
        }
    }
}
