//! U55 extension integration witnesses; actual rendering is exercised by check-u55-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn appearance_and_geometry_are_separate_from_terminal_state() {
        let model = read_anchor("console/src/desktop.rs");
        assert!(model.contains("components::scene("));
        assert!(model.contains("self.theme = *theme"));
        assert!(!model.contains("0xfdfdff"));
        assert!(!model.contains("0x303443"));
        assert!(read_anchor("console/src/theme.rs").contains("pub const THEMES"));
        assert!(read_anchor("console/src/layout.rs").contains("pub const NATIVE"));
        assert!(!read_anchor("console/src/canvas.rs").contains("0xfdfdff"));
    }

    #[test]
    fn input_intent_does_not_render_from_irq_or_publish_a_theme_packet() {
        let source = read_anchor("console/src/main.rs");
        assert!(source.contains("actions::Effect::CycleTheme =>"));
        let local = source.find("graphics::request_next_theme();").unwrap();
        // U57 re-aim: UI intents and shell packets occupy distinct match arms.
        assert!(
            source[local..]
                .find("actions::Effect::Input(_) =>")
                .unwrap()
                < source[local..].find("rx_push_batch(bytes)").unwrap()
        );
        let graphics = read_anchor("console/src/graphics.rs");
        assert!(graphics.contains("THEME_REQUESTED.try_update"));
        assert!(graphics.contains(
            "desktop.set_accessible(theme::at_generation(requested),workspace.preferences.access)"
        ));
        // U65: damage can narrow a strip without widening the provider's budget.
        assert!(read_anchor("console/src/damage.rs").contains("pub const LINES: usize = 24"));
        assert!(graphics.contains("crate::damage::Clip"));
    }

    #[test]
    fn one_catalog_and_native_pixel_observer_cover_extensions() {
        let source = read_anchor("console/src/actions.rs");
        assert!(source.contains("assert!(valid_catalog(ACTIONS))"));
        assert!(read_anchor("console/src/keyboard.rs").contains("actions::by_scan_code(code)"));
        // U80: visible order is configurable; IDs still resolve through the one action catalogue.
        assert!(read_anchor("console/src/components.rs").contains("desktop_style::dock_actions(theme)"));
        let style = read_anchor("console/src/desktop_style.rs");
        assert!(style.contains("actions::by_id(*id)"));
        assert!(style.contains("a.dock.is_some()"));
        let observer = read_anchor("tools/run-u55-tcg.py");
        for token in [
            "qmp.tap(\"f5\")",
            "desktop-dark-partial",
            "Theme-Retained",
            "u54.capture(",
            "expect_echo",
        ] {
            assert!(observer.contains(token), "{token}");
        }
    }

    #[test]
    fn one_end_record_documents_how_to_extend_the_desktop() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|line| line.starts_with("| U55 |"))
                .count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|line| !line.starts_with("| U55 |"))
                .skip(1)
                .all(|line| line.trim().is_empty() || crate::successor_admits(line.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U55_DESKTOP_EXTENSIONS.md"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u55.cmd.txt");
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
