//! U65 wiring witnesses; production pixel equivalence is exercised separately.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn bounded_scheduler_and_exact_presentation_state_stay_in_userland() {
        for module in ["damage", "repaint"] {
            let s = read_anchor(&format!("console/src/{module}.rs"));
            for forbidden in ["unsafe", "Vec<", "Box<", "syscalls::", "services::"] {
                assert!(!s.contains(forbidden), "{module}:{forbidden}");
            }
        }
        let s = read_anchor("console/src/damage.rs");
        for marker in [
            "pub const LINES: usize = 24",
            "self.next + offset",
            "self.pending |= 1 << band",
            "saturating_add(area.width)",
        ] {
            assert!(s.contains(marker), "{marker}");
        }
        assert!(read_anchor("console/src/repaint.rs").contains("crate::notebook::CAPACITY"));
    }
    #[test]
    fn provider_wires_damage_after_effects_and_wakes_workers_when_idle() {
        let s = read_anchor("console/src/graphics.rs");
        assert!(s.contains("before.invalidate(workspace"));
        assert!(s.contains("crate::damage::Clip"));
        assert!(!s.contains("COMPOSED_ROWS"));
        let compose = s
            .split("pub fn compose_step()")
            .nth(1)
            .unwrap()
            .split("pub fn write(")
            .next()
            .unwrap();
        // U67's resident terminal exists before device activation. Only the
        // disabled-device guard may return, before any input can request I/O.
        let guard = "if !ENABLED { return; }";
        let (disabled, active) = compose.split_once(guard).unwrap();
        assert!(!disabled.contains("route_inputs"));
        assert!(!active.contains("return;"));
        assert!(compose.find("if wake_worker").unwrap() > compose.find("damage.finish()").unwrap());
        assert!(s.contains("[RENDER] strips="));
    }
    #[test]
    fn native_runner_observes_work_and_original_framebuffer_glyphs() {
        let s = read_anchor("tools/run-u65-tcg.py");
        let compact: String = s.split_whitespace().collect();
        for marker in ["move(779,420)", "move(780,420)"] {
            assert!(compact.contains(marker));
        }
        for marker in [
            "u57.capture",
            "u57.verify_text",
            "'cursor'",
            "'noop'",
            "'full'",
            "clipped_scene_pixels",
            "run cat tmp:u65-fast.txt",
            "prompt.Session",
        ] {
            assert!(s.contains(marker), "{marker}");
        }
    }
    #[test]
    fn one_end_row_and_reproducible_delivery_record_exist() {
        let s = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(s.lines().filter(|l| l.starts_with("| U65 |")).count(), 1);
        assert!(
            s.lines()
                .skip_while(|l| !l.starts_with("| U65 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U65_INCREMENTAL_COMPOSITOR.md"));
        let s = read_anchor("kernel/logs/solo-integration/u65.cmd.txt");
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
