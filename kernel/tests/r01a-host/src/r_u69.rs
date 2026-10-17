//! Source integration witnesses; model execution and native pixels are separate gates.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn native_calculator_is_catalog_registered_and_bounded() {
        let actions = read_anchor("console/src/actions.rs");
        assert!(actions.contains("Calculator = 12"));
        assert!(actions.contains("scan_code: 0x58"));
        let s = read_anchor("console/src/calculator.rs");
        for token in [
            "checked_add",
            "checked_div",
            "checked_mul",
            "Buffer<64>",
            "[Option<Entry>; 4]",
            "depth == 8",
        ] {
            assert!(s.contains(token), "{token}");
        }
    }
    #[test]
    fn text_capture_and_transform_models_do_not_own_io() {
        for name in [
            "calculator",
            "text_tools",
            "transcript",
            "file_places",
            "appearance",
        ] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            for token in ["unsafe", "services::", "syscalls::", "Vec<", "Box<"] {
                assert!(!s.contains(token), "{name}:{token}");
            }
        }
        assert!(read_anchor("console/src/transcript.rs").contains("LINES * (COLS + 1) <= 1024"));
        assert!(
            read_anchor("console/src/workspace.rs")
                .contains("desktop.transcript(&mut self.notes.document.text)")
        );
    }
    #[test]
    fn existing_io_worker_revalidates_places_and_shares_one_reader() {
        let g = read_anchor("console/src/graphics.rs");
        assert!(g.contains("Change::ReadAt(place)"));
        assert!(g.contains("workspace.files.open_place(place)"));
        for file in ["file_worker", "document_worker"] {
            let s = read_anchor(&format!("console/src/{file}.rs"));
            assert!(s.contains("crate::file_read::read"));
            assert!(!s.contains("services::read_file("));
        }
        let s = read_anchor("console/src/file_read.rs");
        assert!(s.contains("#[inline(never)]"));
        assert!(s.contains("userland_rt::services::read_file(path, sink)"));
    }
    #[test]
    fn resident_compaction_retains_four_drafts_and_thirty_two_undo_steps() {
        let s = read_anchor("console/src/notebook.rs");
        assert!(s.contains("storage: [Draft; CAPACITY - 1]"));
        assert!(s.contains("mapping: [u8; CAPACITY]"));
        let s = read_anchor("console/src/edit_history.rs");
        assert!(s.contains("pub const DEPTH: usize = 32"));
        assert!(s.contains("pub const DOCUMENTS: usize = 4"));
        assert!(s.contains("u16::try_from(document.text.len)"));
        assert!(read_anchor("console/src/console_log.rs").contains("#[inline(never)]"));
    }
    #[test]
    fn native_observer_covers_five_features_and_original_pixels() {
        let s = read_anchor("tools/run-u69-tcg.py");
        for token in [
            "native_expansion_complete",
            "implementations':5",
            "u57.verify_text",
            "prompt.Session",
            "at most four",
            "calculator-history",
            "notes-logical-tools",
            "terminal-captured-note",
            "file-session-favorites",
            "preferences-accent-green",
        ] {
            assert!(s.contains(token), "{token}");
        }
    }
    #[test]
    fn delivery_has_one_end_row_and_required_record_fields() {
        let s = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(s.lines().filter(|l| l.starts_with("| U69 |")).count(), 1);
        assert!(
            s.lines()
                .skip_while(|l| !l.starts_with("| U69 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U69_DESKTOP_EXPANSION.md"));
        let s = read_anchor("kernel/logs/solo-integration/u69.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "GATES:",
            "DELIVERABLES:",
            "never_touched:",
        ] {
            assert!(s.contains(field));
        }
    }
}
