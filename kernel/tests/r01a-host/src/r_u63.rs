//! Wiring witnesses; production model/raster and native workflows have separate gates.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn session_history_and_panels_are_provider_owned_without_service_calls() {
        for name in ["session", "activity", "session_view"] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            for forbidden in ["unsafe", "services::", "syscalls::", "Vec<", "Box<"] {
                assert!(!s.contains(forbidden), "{name}:{forbidden}");
            }
        }
        let s = read_anchor("console/src/workspace.rs");
        assert!(s.find("if accepted {").unwrap() < s.find("self.activity.record(").unwrap());
        assert!(s.contains("self.session.visible.is_none()"));
    }
    #[test]
    fn physical_clicks_forecast_capture_and_panels_use_shared_strip_composition() {
        let s = read_anchor("console/src/ui_focus.rs");
        assert!(s.contains("Event::Click(_, _)"));
        let s = read_anchor("console/src/graphics.rs");
        assert!(s.contains("session_view::paint(workspace"));
        assert!(s.contains("workspace.session.visible != Some(App::Terminal)"));
        let s = read_anchor("console/src/main.rs");
        assert!(!s.contains("else if graphics::application_focused() {\n                                graphics::request_event(desktop_events::Event::Click"));
    }
    #[test]
    fn native_workflow_uses_real_input_storage_and_original_vga_captures() {
        let s = read_anchor("tools/run-u63-tcg.py");
        for marker in [
            "u57.capture",
            "tap('f10')",
            "tap('f11')",
            "click(40,48)",
            "operation=save name=u63-note.txt status=exists",
            "run cat tmp:u63-note.txt",
            "Session-ok",
            "session_type=u.prompt.Session",
        ] {
            assert!(s.contains(marker), "{marker}");
        }
    }
    #[test]
    fn one_end_row_and_reviewable_delivery_record_exist() {
        let s = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(s.lines().filter(|l| l.starts_with("| U63 |")).count(), 1);
        assert!(
            s.lines()
                .skip_while(|l| !l.starts_with("| U63 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U63_DESKTOP_SESSION.md"));
        let s = read_anchor("kernel/logs/solo-integration/u63.cmd.txt");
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
