//! Private stack cleanup preserves replacement leaves and requires an ACK.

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
                .arg(root.join("kernel/tests/r01a-host/fixtures/drive-stack-unmap-identity.py"))
                .arg(&root)
                .arg(root.join("target/stack-unmap-identity-host"))
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .expect("stack identity replay");
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(output.status.success(), "live-body replay failed:\n{text}");
            assert!(
                text.contains("46 passed; 0 failed"),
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
    fn replacement_leaf_survives_both_cleanup_consumers() {
        cases(&[
            "stack_unmap_configure_preserves_replacement",
            "stack_unmap_delete_preserves_replacement",
            "stack_unmap_configure_replacement_timeout_retains",
            "stack_unmap_delete_replacement_timeout_retains",
        ]);
    }

    #[test]
    fn absence_requires_a_fresh_ack_before_reuse() {
        cases(&[
            "stack_unmap_configure_absence_after_timeout_retains",
            "stack_unmap_delete_absence_after_timeout_retains",
            "stack_unmap_configure_absent_retry_ack_reclaims",
            "stack_unmap_delete_absent_retry_ack_reclaims",
        ]);
    }

    #[test]
    fn matching_lifecycle_geometry_and_refund_controls() {
        cases(&[
            "stack_unmap_configure_ack_then_free",
            "stack_unmap_delete_ack_then_free",
            "stack_unmap_configure_destroyed_skips_walk",
            "stack_unmap_delete_destroyed_skips_walk",
            "stack_unmap_configure_unregistered_skips_walk",
            "stack_unmap_delete_unregistered_skips_walk",
            "stack_unmap_configure_zero_root_raw_free",
            "stack_unmap_delete_zero_root_raw_free",
            "stack_unmap_configure_zero_va_raw_free",
            "stack_unmap_delete_zero_va_raw_free",
            "stack_unmap_configure_refused_free_retains",
            "stack_unmap_delete_refused_free_retains",
            "stack_unmap_unaligned_va_refuses_without_mutation",
            "stack_unmap_unaligned_frame_refuses_without_mutation",
        ]);
    }

    #[test]
    fn identity_and_ack_share_the_existing_edit_hold() {
        let vmm = read_anchor("kernel/src/mm/vmm.rs");
        let start = vmm.find("pub(crate) fn unmap_stack_page_expect(").unwrap();
        let end = start + vmm[start..].find("\n    }").unwrap();
        let body = &vmm[start..end];
        assert!(
            body.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap()
                < body.find("self.translate(virt)").unwrap()
        );
        assert!(
            body.find("flush_vspace_invalidations_batched").unwrap()
                < body.find("Ok(outcome)").unwrap()
        );
        assert!(!body.contains("unsafe"));
        let helpers = read_anchor("kernel/src/syscall/helpers.rs");
        assert!(helpers.contains("unmap_stack_page_expect(VirtAddr::new(stack_va), stack_phys)"));
        let scheduler = read_anchor("kernel/src/sched/scheduler.rs");
        let tail = scheduler
            .find(
                "if let Some((vspace_root, vspace_gen, stack_phys, stack_va)) = provisioned_stack",
            )
            .unwrap();
        let erase = scheduler[..tail].rfind("*thread = None;").unwrap();
        let drop_threads = scheduler[erase..tail].find("drop(thread);").unwrap();
        let drop_queue = scheduler[erase..tail].find("drop(q);").unwrap();
        assert!(drop_threads < drop_queue);
        assert!(scheduler[tail..]
            .contains("unmap_stack_page_expect(VirtAddr::new(stack_va), stack_phys)"));
    }

    #[test]
    fn records_and_admissions_preserve_the_evidence_boundary() {
        let report = read_anchor("docs/tracku/W25_STACK_UNMAP_IDENTITY.md");
        for needle in [
            "F-STACK-UNMAP-1",
            "F-STACK-UNMAP-2",
            "absence is not an ACK",
            "2addd454",
            "no hardware",
            "36 passed / 8 failed",
            "manifest unchanged",
        ] {
            assert!(report.contains(needle), "missing {needle}");
        }
        assert!(read_anchor("TRACK-U-NATIVE-USERLAND.md").contains("| w25-stack-unmap-identity |"));
        assert!(
            read_anchor("kernel/logs/solo-integration/w25-stack-unmap-identity.cmd.txt")
                .contains("never_touched:")
        );
    }
}
