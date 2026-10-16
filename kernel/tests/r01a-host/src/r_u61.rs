//! Wiring and delivery witnesses. Production behavior executes in the host/native runners.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn editor_models_do_not_cross_service_or_device_boundaries() {
        for name in ["edit_history", "text_search", "document", "notes"] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            for forbidden in ["services::", "syscalls::", "unsafe", "Vec<", "Box<"] {
                assert!(!s.contains(forbidden), "{name}: {forbidden}");
            }
        }
    }
    #[test]
    fn delivered_shift_selection_and_native_storage_proof_are_wired() {
        for path in [
            "console/src/main.rs",
            "console/src/keyboard.rs",
            "console/src/desktop_events.rs",
            "console/src/workspace.rs",
        ] {
            let s = read_anchor(path);
            assert!(s.contains("SelectEdit"));
            assert!(s.contains("SelectNavigate"));
        }
        let s = read_anchor("tools/run-u61-tcg.py");
        for anchor in [
            "exercise_reply_boundary",
            "u57.verify_text",
            "run cat tmp:u61-edit.txt",
            "raw_literal(draft)",
            "editor-search-light",
            "saved_revision_restored_clean",
        ] {
            assert!(s.contains(anchor));
        }
    }
    #[test]
    fn one_end_row_and_reviewable_delivery_exist() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|s| s.starts_with("| U61 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|s| !s.starts_with("| U61 |"))
                .skip(1)
                .all(|s| s.trim().is_empty() || crate::successor_admits(s.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U61_EDITOR_WORKBENCH.md"));
        let s = read_anchor("kernel/logs/solo-integration/u61.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "GATES:",
            "never_touched:",
        ] {
            assert!(s.contains(field));
        }
    }
}
