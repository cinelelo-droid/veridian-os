//! F-STACK-RET-1/2: unrecorded stack data stays allocated after uncertain maps.
//! Drive actual VMM, allocation/map tails and component unwind on host backing.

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
                .arg(root.join("kernel/tests/r01a-host/fixtures/drive-stack-map-retention.py"))
                .arg(&root)
                .arg(root.join("target/stack-map-retention-host"))
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .expect("production stack map driver");
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                output.status.success(),
                "production-body replay failed:\n{text}"
            );
            assert!(
                text.contains("17 passed; 0 failed"),
                "incomplete replay: {text}"
            );
            text
        })
    }

    fn cases(names: &[&str]) {
        for name in names {
            assert!(
                run().contains(&format!("test {name} ... ok")),
                "missing {name}"
            );
        }
    }

    #[test]
    fn auto_stack_retains_unrecorded_data_and_restores_previous_mapping() {
        cases(&[
            "auto_map_timeout_retains_data",
            "auto_timeout_restores_existing_neighbor_and_retains_new_data",
            "auto_partial_oom_timeout_retains_conservatively",
            "auto_legacy_rollback_ack_retains_conservatively",
        ]);
    }

    #[test]
    fn component_unwind_keeps_failed_frame_but_frees_never_attempted_suffix() {
        cases(&[
            "spawn_timeout_at_first_retains_failed_frame",
            "spawn_timeout_at_second_retains_failed_frame",
            "spawn_timeout_at_third_retains_failed_frame",
            "spawn_timeout_at_last_retains_failed_frame",
            "spawn_partial_oom_timeout_skips_only_failed_frame",
            "spawn_legacy_rollback_ack_retains_conservatively",
        ]);
    }

    #[test]
    fn safe_refusals_success_zeroing_and_shared_classifier_are_preserved() {
        cases(&[
            "auto_safe_oom_reclaims_data",
            "auto_allocator_oom_has_no_data_or_flush",
            "auto_success_keeps_mapping_and_zeroes_stack",
            "spawn_safe_oom_frees_entire_unmapped_tail",
            "spawn_allocation_oom_frees_never_mapped_frames",
            "spawn_success_leaves_all_four_frames_owned_by_tree",
            "shared_classifier_matches_anon_and_denies_future_errors",
        ]);
    }

    #[test]
    fn lane_records_name_the_single_dispatch_body_and_retention_limits() {
        let record = read_anchor("docs/tracku/W25_STACK_MAP_RETENTION.md");
        for witness in [
            "F-STACK-RET-1",
            "F-STACK-RET-2",
            "no recovery queue",
            "fresh component",
        ] {
            assert!(record.contains(witness), "missing {witness}");
        }
        let abi = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        let row = abi
            .lines()
            .find(|line| line.starts_with("| w25-stack-map-retention |"))
            .unwrap();
        assert!(row.contains("body SYS_TCB_CONFIGURE"));
        assert!(read_anchor("TRACK-U-NATIVE-USERLAND.md").contains("| w25-stack-map-retention |"));
        let lib = read_anchor("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("pub mod r_corr_w25_stack_map_retention;"));
        assert!(lib.contains("\"r_corr_w25_stack_map_retention\""));
        assert!(lib.contains("\"| w25-stack-map-retention |\""));
        assert!(
            read_anchor("kernel/logs/solo-integration/w25-stack-map-retention.cmd.txt")
                .contains("never_touched:")
        );
    }
}
