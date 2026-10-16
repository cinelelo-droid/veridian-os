//! U54 integration witnesses; actual rendering/input bodies are exercised by check-u54-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn guest_fonts_have_licensed_bounded_committed_masks() {
        let source = read_anchor("console/src/fonts.rs");
        assert!(source.contains("include_bytes!"));
        assert!(source.contains("offset.checked_add(width.checked_mul(height)?)?"));
        assert!(
            read_anchor("console/assets/FONT-LICENSE.txt").contains("Permission is hereby granted")
        );
        assert!(read_anchor("console/assets/fonts.json").contains("input_sha256"));
        let generator = read_anchor("tools/build-u54-fonts.py");
        assert!(generator.contains("assert len(result) < 16384"));
    }

    #[test]
    fn progressive_composition_stays_with_the_serving_provider() {
        let graphics = read_anchor("console/src/graphics.rs");
        // U65: progressive and partial composition use the same bounded scheduler.
        assert!(read_anchor("console/src/damage.rs").contains("pub const LINES: usize = 24"));
        assert!(graphics.contains("crate::damage::Clip"));
        // U63: toolbar geometry follows the visible session frame.
        assert!(graphics.contains("crate::components::toolbar(&mut strip"));
        assert!(graphics.contains("workspace.session.layout()"));
        assert!(graphics.contains("desktop.readiness(&mut strip, READY)"));
        let console = read_anchor("console/src/main.rs");
        // U60: optional composition follows the standalone reply, on this provider.
        assert!(console.contains("provider::step(&mut door, &mut service"));
        assert!(console.contains("graphics::compose_step();"));
        let cycle = read_anchor("console/src/provider.rs");
        assert!(
            cycle.find("service.serve(request, out)").unwrap()
                < cycle.find("door.reply(reply)").unwrap()
        );
        assert!(
            cycle.find("door.reply(reply)").unwrap()
                < cycle.find("service.paint(request)").unwrap()
        );
        assert!(read_anchor("console/src/canvas.rs").contains("pixels.bounds()"));
    }

    #[test]
    fn dock_actions_and_observation_use_actual_input_and_native_pixels() {
        let keys = read_anchor("console/src/keyboard.rs");
        // U55 re-aim: decoding and packets now share the action catalog.
        assert!(keys.contains("actions::by_scan_code(code)"));
        assert!(keys.contains("actions::input(number)"));
        // U57: returning to the terminal preserves the draft; Ctrl+L clears explicitly.
        assert!(read_anchor("console/src/actions.rs").contains("effect: Effect::Terminal"));
        let observer = read_anchor("tools/run-u54-tcg.py");
        for token in [
            "frame.getpixel",
            "terminal-mono",
            "ui-sans",
            "qmp.tap(\"f4\")",
            "desktop composed strips=25",
        ] {
            assert!(observer.contains(token), "{token}");
        }
    }

    #[test]
    fn one_end_record_links_the_design_and_validation() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|line| line.starts_with("| U54 |"))
                .count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|line| !line.starts_with("| U54 |"))
                .skip(1)
                .all(|line| line.trim().is_empty() || crate::successor_admits(line.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U54_DESKTOP_DESIGN.md"));
        let record = read_anchor("kernel/logs/solo-integration/u54.cmd.txt");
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
            assert!(record.contains(field), "{field}");
        }
    }
}
