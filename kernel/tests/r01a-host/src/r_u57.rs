//! U57 integration witnesses; production queue/mailbox/browser bodies run in check-u57-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn file_reads_use_a_separate_existing_tcb_and_complete_native_snapshots() {
        let main = read_anchor("console/src/main.rs");
        let close = main.rfind("[CONSOLE] close ack").unwrap();
        assert!(main[close..].contains("file_worker::run()"));
        let worker = read_anchor("console/src/file_worker.rs");
        assert!(worker.contains("services::list_files(root.path())"));
        assert!(worker.contains("entry.size()"));
        assert!(worker.contains("entry.executable()"));
        assert!(worker.contains("Snapshot::failed(error.name())"));
        assert!(!worker.contains("tcb_create"));
        let native = read_anchor("userland_rt/src/directory.rs");
        assert!(native.contains("D3_VFS_LS_TAGGED"));
        assert!(native.contains("transport.revoke(ep)"));
    }

    #[test]
    fn input_and_worker_intents_preserve_single_renderer_ownership() {
        let main = read_anchor("console/src/main.rs");
        let focused = main.find("if graphics::application_focused() {").unwrap();
        assert!(main[focused..].contains("continue;"));
        let compact: String = main.split_whitespace().collect();
        // U66: ordered pointer edges become clicks/gestures on the sole provider.
        assert!(compact.contains("desktop_events::Event::Pointer(intent)"));
        assert!(read_anchor("console/src/pointer_capture.rs").contains("Event::Click(intent.x, intent.y)"));
        let graphics = read_anchor("console/src/graphics.rs");
        assert!(graphics.contains("for _ in 0..15"));
        // U79: listing completion stays on the provider; preview bookkeeping
        // now belongs to Workspace, still called only by that same provider.
        let graphics_compact: String = graphics.split_whitespace().collect();
        // U85: the sole provider borrows its resident completion slot, then
        // copies only the active variant into the same completion methods.
        assert!(graphics_compact.contains("match&completion.content"));
        assert!(graphics_compact.contains("workspace.files.complete(completion.token,*snapshot)"));
        assert!(graphics_compact.contains("workspace.preview_complete(completion.token,*data)"));
        let workspace = read_anchor("console/src/workspace.rs");
        let workspace_compact: String = workspace.split_whitespace().collect();
        assert!(workspace_compact.contains("self.files.complete_preview(token,data)"));
        assert!(!workspace.contains("services::list_files"));
        assert!(graphics.contains("desktop.write(&mut Hidden, byte)"));
        assert!(graphics.contains("workspace.paint(&mut strip, desktop.theme())"));
        assert!(!graphics.contains("services::list_files"));
    }

    #[test]
    fn real_native_data_pixels_and_fixed_budget_are_observed() {
        let observer = read_anchor("tools/run-u57-tcg.py");
        for token in [
            "frame.getpixel",
            "actual_browser_glyphs_verified",
            "desktop-note.txt",
            "files-terminal-draft",
            "held_button_no_repeat",
            "files-terminal-final",
        ] {
            assert!(observer.contains(token), "{token}");
        }
        assert!(read_anchor("Cargo.toml").contains("[profile.release.package.console]"));
        let model = read_anchor("console/src/files.rs");
        assert!(model.contains("pub const MAX: usize = 16"));
        assert!(model.contains("token != self.token"));
        assert!(model.contains("const PAGE: usize = 8"));
    }

    #[test]
    fn one_end_record_documents_the_native_file_browser() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|line| line.starts_with("| U57 |"))
                .count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|line| !line.starts_with("| U57 |"))
                .skip(1)
                .all(|line| line.trim().is_empty() || crate::successor_admits(line.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U57_NATIVE_FILES.md"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u57.cmd.txt");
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
            assert!(sidecar.contains(field), "{field}");
        }
    }
}
