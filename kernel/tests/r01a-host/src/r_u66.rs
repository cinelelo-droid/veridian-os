//! Wiring witnesses. Production models, pixels and native inputs have separate gates.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn gestures_and_scroll_geometry_are_bounded_pure_userland_models() {
        for name in ["pointer_events", "pointer_capture", "scrollbar"] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            for forbidden in ["unsafe", "Vec<", "Box<", "services::", "syscalls::"] {
                assert!(!s.contains(forbidden), "{name}:{forbidden}");
            }
        }
        assert!(read_anchor("console/src/pointer_events.rs").contains("checked_add(1)?"));
        assert!(read_anchor("console/src/scrollbar.rs").contains("pub fn press("));
        assert!(
            read_anchor("console/src/pointer_capture.rs")
                .contains("intent.id <= w.pointer_cancelled")
        );
    }
    #[test]
    fn main_orders_motion_before_keyboard_and_provider_owns_capture() {
        let main = read_anchor("console/src/main.rs");
        let flush = main
            .find("flush_pointer_motion();\n            let key")
            .unwrap();
        assert!(flush < main.find("match key {").unwrap());
        assert!(main.contains("flush_pointer_motion();\n    INPUT_DRAIN.store(false"));
        assert!(main.contains("graphics::cancel_pointer(intent.id)"));
        assert!(
            read_anchor("console/src/graphics.rs")
                .contains("workspace.cancel_pointer_through(CANCELLED_POINTER.load")
        );
        assert!(
            read_anchor("console/src/workspace.rs")
                .contains("crate::pointer_capture::handle(self, intent)")
        );
        assert!(
            read_anchor("console/src/repaint.rs").contains("damage.add(crate::scrollbar::NOTES)")
        );
    }
    #[test]
    fn native_observer_uses_button_edges_real_files_and_original_pixels() {
        let s = read_anchor("tools/run-u66-tcg.py");
        let compact: String = s.split_whitespace().collect();
        for marker in ["move(779,420)", "move(780,420)"] {
            assert!(compact.contains(marker));
        }
        for marker in [
            "button(True)",
            "button(False)",
            "u57.capture",
            "u57.verify_text",
            "selected=5",
            "binary.bin bytes=2051",
            "run cat tmp:u66-drag.txt",
            "Pointer-ok",
            "prompt.Session",
        ] {
            assert!(s.contains(marker), "{marker}");
        }
    }
    #[test]
    fn one_end_row_and_delivery_record_exist() {
        let s = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(s.lines().filter(|l| l.starts_with("| U66 |")).count(), 1);
        assert!(
            s.lines()
                .skip_while(|l| !l.starts_with("| U66 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U66_POINTER_WORKBENCH.md"));
        let s = read_anchor("kernel/logs/solo-integration/u66.cmd.txt");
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
            assert!(s.contains(field), "{field}");
        }
    }
}
