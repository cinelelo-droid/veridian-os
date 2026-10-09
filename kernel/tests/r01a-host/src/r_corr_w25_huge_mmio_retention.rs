//! F-MAP-RET-2/3: live production-body allocation and invalidation ordering.
//! Host adapters establish bounded control flow, not hardware TLB delivery.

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
                .arg(root.join("kernel/tests/r01a-host/fixtures/drive-huge-mmio-retention.py"))
                .arg(&root)
                .arg(root.join("target/huge-mmio-retention-host"))
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .expect("live production-body host driver");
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
    fn huge_and_gigantic_rollback_require_ack_before_reclaim() {
        for case in [
            "huge_acknowledged_rollback_reclaims_after_retry",
            "gigantic_acknowledged_rollback_reclaims_after_retry",
            "huge_unproven_rollback_retains_detached_tables",
            "gigantic_unproven_rollback_retains_detached_tables",
            "huge_partial_walk_oom_reclaims_only_after_ack",
            "huge_partial_walk_oom_timeout_retains_table",
            "huge_rollback_preserves_neighbor_in_existing_pd",
        ] {
            assert!(
                run().contains(&format!("::{case} ... ok")),
                "missing {case}"
            );
        }
    }

    #[test]
    fn mmio_rollback_covers_failed_walks_and_every_chunk() {
        for case in [
            "mmio_acknowledged_rollback_reclaims_after_complete_range",
            "mmio_unproven_rollback_retains_detached_tables",
            "mmio_partial_walk_oom_includes_failed_attempt_in_invalidation",
            "mmio_partial_walk_oom_timeout_retains_table",
            "mmio_cross_chunk_partial_walk_oom_covers_prefix_and_attempt",
            "mmio_later_ack_cannot_override_earlier_rollback_timeout",
            "mmio_final_rollback_chunk_timeout_retains_all_tables",
            "mmio_leaf_journal_exhaustion_invalidates_published_failed_walk",
            "mmio_split_rollback_ack_restores_huge_leaf_before_reclaim",
            "mmio_split_rollback_timeout_restores_huge_leaf_and_retains_pt",
        ] {
            assert!(
                run().contains(&format!("::{case} ... ok")),
                "missing {case}"
            );
        }
    }

    #[test]
    fn success_refusals_collisions_and_prior_attributes_preserved() {
        for case in [
            "huge_and_gigantic_success_keep_tables",
            "allocation_refusal_before_publish_does_not_invalidate",
            "huge_and_gigantic_collisions_preserve_existing_leaf",
            "mmio_success_installs_uncacheable_nx_aliases",
            "mmio_existing_leaf_rollback_restores_prior_attributes",
            "mmio_empty_overflow_and_unrepresentable_inputs_do_not_publish",
        ] {
            assert!(
                run().contains(&format!("::{case} ... ok")),
                "missing {case}"
            );
        }
        assert!(run().contains("23 passed; 0 failed"));
    }

    #[test]
    fn records_admit_findings_and_limit_evidence() {
        let doc = read_anchor("docs/tracku/W25_HUGE_MMIO_RETENTION.md");
        for field in [
            "F-MAP-RET-2",
            "F-MAP-RET-3",
            "no recovery queue",
            "no hardware TLB claim",
        ] {
            assert!(doc.contains(field), "missing {field}");
        }
        let tracker = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            tracker
                .lines()
                .filter(|l| l.starts_with("| w25-huge-mmio-retention |"))
                .count(),
            1
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/w25-huge-mmio-retention.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "never_touched:",
        ] {
            assert!(sidecar.contains(field), "missing {field}");
        }
    }
}
