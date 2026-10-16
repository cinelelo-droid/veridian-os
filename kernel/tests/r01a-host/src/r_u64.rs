//! Wiring witnesses; production models and native behavior have separate gates.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn notebook_and_history_are_bounded_without_service_calls() {
        for name in ["notebook", "edit_history", "notes"] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            for forbidden in ["unsafe", "Vec<", "Box<", "services::", "syscalls::"] {
                assert!(!s.contains(forbidden), "{name}:{forbidden}");
            }
        }
        assert!(
            read_anchor("console/src/edit_history.rs").contains("pub const DOCUMENTS: usize = 4")
        );
        assert!(read_anchor("console/src/document.rs").contains("swap_with_slice"));
    }
    #[test]
    fn completion_ownership_and_tab_input_are_wired_through_provider_models() {
        let s = read_anchor("console/src/notes.rs");
        assert!(s.contains("self.notebook.slots[i].complete(completion)"));
        let s = read_anchor("console/src/workspace.rs");
        assert!(s.contains("completion_notice"));
        assert!(s.contains("Kind::CloseTab"));
        for p in ["keyboard", "desktop_events", "main", "workspace"] {
            assert!(read_anchor(&format!("console/src/{p}.rs")).contains("DocumentNext"));
        }
    }
    #[test]
    fn native_observer_checks_background_save_real_copy_and_original_pixels() {
        let s = read_anchor("tools/run-u64-tcg.py");
        let compact: String = s.split_whitespace().collect();
        assert!(compact.contains("move(779,420)"));
        assert!(compact.contains("move(780,420)"));
        for marker in [
            "u57.capture",
            "u57.verify_text",
            "('ret',True)",
            "tap('tab','ctrl')",
            "run cat tmp:u64-a.txt",
            "close-tab",
            "actual_file_import_bytes",
            "notebook-four-tabs-dark",
        ] {
            assert!(s.contains(marker), "{marker}");
        }
    }
    #[test]
    fn one_end_row_and_delivery_record_exist() {
        let s = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(s.lines().filter(|l| l.starts_with("| U64 |")).count(), 1);
        assert!(
            s.lines()
                .skip_while(|l| !l.starts_with("| U64 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U64_DOCUMENT_WORKBENCH.md"));
        let s = read_anchor("kernel/logs/solo-integration/u64.cmd.txt");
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
