//! ELF page lifetime follows the existing fail-closed mapping classifier.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;
    use std::sync::OnceLock;

    fn replay() -> &'static str {
        static RESULT: OnceLock<String> = OnceLock::new();
        RESULT.get_or_init(|| {
            let root = repo_root();
            let mut evidence = String::new();
            for component in [false, true] {
                let out = root.join(if component {
                    "target/elf-map-retention-component-host"
                } else {
                    "target/elf-map-retention-host"
                });
                let mut command = Command::new("python3");
                command
                    .arg(root.join("kernel/tests/r01a-host/fixtures/drive-elf-map-retention.py"))
                    .arg(&root)
                    .arg(out)
                    .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02");
                if component {
                    command.arg("--component");
                }
                let result = command.output().expect("complete ELF replay");
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&result.stdout),
                    String::from_utf8_lossy(&result.stderr)
                );
                assert!(result.status.success(), "ELF replay failed:\n{text}");
                let expected = if component {
                    "60 passed; 0 failed"
                } else {
                    "59 passed; 0 failed"
                };
                assert!(text.contains(expected), "incomplete replay: {text}");
                evidence.push_str(&text);
            }
            evidence
        })
    }

    fn cases(names: &[&str]) {
        for name in names {
            assert!(
                replay().contains(&format!("test {name} ... ok")),
                "missing {name}"
            );
        }
    }

    #[test]
    fn uncertain_installs_retain_unrecorded_data() {
        cases(&[
            "elf_install_timeout_retains_data_and_tables",
            "elf_partial_walk_timeout_retains_data",
            "elf_rollback_ack_retains_data_conservatively",
            "elf_prior_leaf_restore_keeps_old_and_retains_attempt",
            "elf_second_page_timeout_preserves_first_and_retains_second",
        ]);
    }

    #[test]
    fn safe_refunds_and_refused_refunds_remain_explicit() {
        cases(&[
            "elf_safe_walk_oom_ack_reclaims_data",
            "elf_allocator_oom_has_no_published_page",
            "elf_safe_free_refusal_retains_and_reports",
            "elf_second_page_allocator_oom_preserves_first",
        ]);
    }

    #[test]
    fn complete_loader_preserves_bytes_remaps_and_parser_refusals() {
        cases(&[
            "elf_success_copies_file_and_zeroes_slack",
            "elf_overlap_remap_timeout_keeps_existing_frame",
            "elf_existing_permission_upgrade_reuses_frame",
            "elf_malformed_inputs_allocate_nothing",
            "elf_component_stack_band_refuses_before_allocation",
        ]);
    }

    #[test]
    fn classifier_precedes_refund_and_success_record() {
        let elf = read_anchor("kernel/src/loader/elf.rs");
        let start = elf
            .find("if let Err(map_err) = vspace.map_page(vaddr, frame, seg_flags)")
            .expect("classified failure");
        let end = start
            + elf[start..]
                .find("loaded_pages[loaded_pages_count]")
                .unwrap();
        let body = &elf[start..end];
        assert!(
            body.find("map_page_error_allows_frame_reclaim(map_err)")
                .unwrap()
                < body.find("free(frame, 0)").unwrap()
        );
        assert!(body.contains("return None;"));
        assert!(body.contains("ELF segment rollback free refused"));
        assert!(!body.contains("unsafe"));
        assert!(!body.contains("let _ ="));
    }

    #[test]
    fn records_name_the_fault_and_evidence_limits() {
        let report = read_anchor("docs/tracku/W25_ELF_MAP_RETENTION.md");
        for needle in [
            "F-ELF-RET-1",
            "F-ELF-RET-2",
            "53 passed / 6 failed",
            "manifest unchanged",
            "no hardware",
            "fresh VSpace",
        ] {
            assert!(report.contains(needle), "missing {needle}");
        }
        assert!(read_anchor("TRACK-U-NATIVE-USERLAND.md").contains("| w25-elf-map-retention |"));
        assert!(
            read_anchor("kernel/logs/solo-integration/w25-elf-map-retention.cmd.txt")
                .contains("never_touched:")
        );
    }
}
