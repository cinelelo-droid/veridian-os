//! F-STACK-ZERO-1/2: recycled stack contents are cleared before user PTEs.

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
                .arg(root.join("kernel/tests/r01a-host/fixtures/drive-stack-zero-publication.py"))
                .arg(&root)
                .arg(root.join("target/stack-zero-publication-host"))
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .expect("stack byte-publication driver");
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(output.status.success(), "live-body replay failed:\n{text}");
            assert!(
                text.contains("22 passed; 0 failed"),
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
    fn all_stack_bytes_are_zero_before_publication() {
        cases(&[
            "auto_stack_is_zero_at_first_leaf_publication",
            "all_component_stack_pages_are_zero_before_publication_and_on_success",
            "private_allocator_clears_the_whole_page_before_return",
        ]);
    }

    #[test]
    fn failed_conversion_never_returns_or_maps_uncleared_data() {
        cases(&[
            "address_conversion_refusal_returns_no_page_and_never_maps",
            "component_conversion_refusal_retains_unpublished_page_and_never_maps",
        ]);
    }

    #[test]
    fn lifetime_failure_controls_survive_prepublication_zeroing() {
        cases(&[
            "auto_map_timeout_retains_data",
            "auto_safe_oom_reclaims_data",
            "auto_timeout_restores_existing_neighbor_and_retains_new_data",
            "spawn_timeout_at_first_retains_failed_frame",
            "spawn_timeout_at_last_retains_failed_frame",
            "spawn_safe_oom_frees_entire_unmapped_tail",
            "shared_classifier_matches_anon_and_denies_future_errors",
        ]);
    }

    #[test]
    fn allocator_and_record_keep_the_user_mapping_boundary_explicit() {
        let pmm = read_anchor("kernel/src/mm/pmm.rs");
        let begin = pmm.find("pub(crate) fn allocate_zeroed_page(").unwrap();
        let body = &pmm[begin..pmm[begin..].find("\n    }").unwrap() + begin];
        assert!(body.find("write_bytes").unwrap() < body.find("Some(phys)").unwrap());
        assert!(!body.contains("PMM.lock()"), "allocator self-lock cycle");
        let refusal = &body[..body.find("// SAFETY:").unwrap()];
        assert!(
            !refusal.contains("self.free("),
            "unproven direct-map free-list write"
        );
        assert!(
            refusal.contains("zeroed page retained"),
            "missing retention diagnostic"
        );
        let record = read_anchor("docs/tracku/W25_STACK_ZERO_PUBLICATION.md");
        for name in [
            "F-STACK-ZERO-1",
            "F-STACK-ZERO-2",
            "no hardware",
            "automatic stack top",
        ] {
            assert!(record.contains(name), "missing {name}");
        }
        assert!(read_anchor("docs/ring0/ABI-FREEZE-1.0.md")
            .lines()
            .any(|l| l.starts_with("| w25-stack-zero-publication |")
                && l.contains("body SYS_TCB_CONFIGURE")));
        assert!(
            read_anchor("TRACK-U-NATIVE-USERLAND.md").contains("| w25-stack-zero-publication |")
        );
        assert!(
            read_anchor("kernel/logs/solo-integration/w25-stack-zero-publication.cmd.txt")
                .contains("never_touched:")
        );
    }
}
