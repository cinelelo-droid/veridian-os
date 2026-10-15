//! Wiring witnesses. Production behavior runs in check-u60-host.py and native TCG.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn document_models_and_paint_do_not_perform_ipc() {
        for name in ["buffer", "document", "notes", "dialogs", "workspace"] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            assert!(!s.contains("services::"));
            assert!(!s.contains("syscalls::"));
        }
        let s = read_anchor("console/src/document_ops.rs");
        for anchor in [
            "Idle",
            "Pending",
            "Running",
            "Complete",
            "Err(Refusal::Busy)",
            "#[inline(never)]",
        ] {
            assert!(s.contains(anchor));
        }
    }
    #[test]
    fn mutations_use_existing_worker_sdk_and_separate_provider_frames() {
        let provider = read_anchor("console/src/provider.rs");
        assert!(
            provider.find("door.reply(reply)").unwrap()
                < provider.find("service.paint(request)").unwrap()
        );
        assert!(provider.contains("is_lapse_word(request)"));
        assert!(read_anchor("console/src/main.rs").contains("syscall_abi::SYS_REPLY"));
        let worker = read_anchor("console/src/document_worker.rs");
        for s in [
            "services::create_file",
            "services::remove_file",
            "cleanup_complete",
            "CHANNEL.publish",
        ] {
            assert!(worker.contains(s));
        }
        assert!(
            read_anchor("console/src/file_worker.rs").contains("crate::document_worker::step()")
        );
        let graphics = read_anchor("console/src/graphics.rs");
        for s in [
            "fn submit_document",
            "fn accept_document",
            "wake_worker |= accept_document(workspace)",
        ] {
            assert!(graphics.contains(s));
        }
    }
    #[test]
    fn native_scenario_checks_storage_and_original_glyph_pixels() {
        let s = read_anchor("tools/run-u60-tcg.py");
        for anchor in [
            "u59.exercise",
            "u57.verify_text",
            "run cat tmp:u60-note.txt",
            "run stat tmp:u60-copy.txt",
            "documents-remove-confirmation",
            "creation=not-created",
            "documents-imported-dark",
        ] {
            assert!(s.contains(anchor));
        }
    }
    #[test]
    fn one_end_row_and_delivery_record_exist() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|s| s.starts_with("| U60 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|s| !s.starts_with("| U60 |"))
                .skip(1)
                .all(|s| s.trim().is_empty() || crate::successor_admits(s.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U60_NATIVE_DOCUMENTS.md"));
        let s = read_anchor("kernel/logs/solo-integration/u60.cmd.txt");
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
