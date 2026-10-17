//! Integration witnesses; production behavior, pixels and native replay are separate gates.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn four_models_remain_bounded_and_without_io() {
        for name in [
            "terminal_search",
            "text_navigation",
            "file_inspect",
            "accessibility",
        ] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            for forbidden in ["unsafe", "Vec<", "Box<", "services::", "syscalls::"] {
                assert!(!s.contains(forbidden), "{name}:{forbidden}");
            }
        }
        assert!(read_anchor("console/src/file_inspect.rs").contains("FILE_MAX"));
        assert!(read_anchor("console/src/text_navigation.rs").contains("MAX - doc.text.len"));
    }
    #[test]
    fn focus_and_existing_worker_bindings_preserve_ownership() {
        let g = read_anchor("console/src/graphics.rs");
        assert!(g.contains("route_inputs(workspace,desktop)"));
        let body = g
            .split("unsafe fn route_inputs(")
            .nth(1)
            .unwrap()
            .split("unsafe fn accept_monitor")
            .next()
            .unwrap();
        assert!(!body.contains("raw mut DESKTOP"));
        // U71 adds Ctrl+E to the same prospective Terminal overlay ownership.
        // Require both shortcuts; neither may fall through to shell input.
        assert!(read_anchor("console/src/ui_focus.rs").contains("Event::Key(5 | 6) if old & 255"));
        assert!(read_anchor("console/src/file_worker.rs").contains("scanner.append(bytes)"));
        assert!(g.contains("Content::Inspection(report)"));
    }
    #[test]
    fn native_replay_checks_all_four_real_features_and_original_pixels() {
        let s = read_anchor("tools/run-u68-tcg.py");
        for marker in [
            "move(779,420)",
            "move(780,420)",
            "u57.verify_text",
            "query=seq status=ready",
            "kept-ok",
            "notes-logical-line-tools",
            "runtime.elf",
            "cksum",
            "contrast=1 caret=1",
            "strong_caret_pixels",
            "Four-features-ok",
            "prompt.Session",
        ] {
            assert!(s.contains(marker), "{marker}");
        }
    }
    #[test]
    fn one_end_row_and_reviewable_delivery() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U68 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U68 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U68_DESKTOP_TOOLKIT.md"));
        let s = read_anchor("kernel/logs/solo-integration/u68.cmd.txt");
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
