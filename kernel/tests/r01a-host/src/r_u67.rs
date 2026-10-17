//! Integration witnesses; behavioral and native evidence are separate gates.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn three_bounded_models_do_not_perform_io() {
        for name in ["scrollback", "text_replace", "file_copy"] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            for forbidden in ["unsafe", "Vec<", "Box<", "services::", "syscalls::"] {
                assert!(!s.contains(forbidden), "{name}:{forbidden}");
            }
        }
        assert!(read_anchor("console/src/scrollback.rs").contains("CAPACITY: usize = 64"));
        assert!(read_anchor("console/src/file_copy.rs").contains("MAX: usize = 4096"));
    }
    #[test]
    fn effects_stay_on_existing_worker_and_completions_are_stamped() {
        let worker = read_anchor("console/src/document_worker.rs");
        assert!(worker.contains("crate::file_copy::copy"));
        assert!(worker.contains("Creation::Possible"));
        assert!(read_anchor("console/src/document_ops.rs").contains("bytes == source.size"));
        let graphics = read_anchor("console/src/graphics.rs");
        assert!(graphics.contains("Command::TerminalScroll"));
        assert!(graphics.contains("static mut DESKTOP: Option<Desktop> = Some(Desktop::new())"));
        assert!(!graphics.contains("let desktop = Desktop::new()"));
    }
    #[test]
    fn native_workflow_checks_complete_binary_and_original_pixels() {
        let s = read_anchor("tools/run-u67-tcg.py");
        for marker in [
            "move(779, 420)",
            "move(780, 420)",
            "u57.verify_text",
            "seq 1 35",
            "offset=12",
            "replaced=3",
            "2051",
            "status=exists",
            "run cksum tmp:u67-copy.bin",
            "prompt.Session",
        ] {
            assert!(s.contains(marker), "{marker}");
        }
    }
    #[test]
    fn one_end_row_and_documented_delivery() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U67 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U67 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U67_NATIVE_PRODUCTIVITY.md"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u67.cmd.txt");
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
            assert!(sidecar.contains(field));
        }
    }
}
