//! Wiring witnesses. Production behavior is exercised by host/native runners.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn launcher_reads_the_catalog_without_service_or_device_calls() {
        for name in ["launcher", "ui_focus", "input_lease"] {
            let s = read_anchor(&format!("console/src/{name}.rs"));
            for forbidden in ["services::", "syscalls::", "unsafe", "Vec<", "Box<"] {
                assert!(!s.contains(forbidden), "{name}:{forbidden}");
            }
        }
        let s = read_anchor("console/src/launcher.rs");
        assert!(s.contains("actions::ACTIONS"));
        assert!(s.contains("count <= CAPACITY"));
    }
    #[test]
    fn provider_handoff_has_one_producer_lease_and_preflight_backpressure() {
        let g = read_anchor("console/src/graphics.rs");
        assert!(g.find("crate::lease_input()").unwrap() < g.find("EVENTS.pop_when").unwrap());
        assert!(g.contains("!workspace.terminal_key(event) || crate::terminal_available()"));
        assert!(g.contains("crate::terminal_input(byte)"));
        let s = read_anchor("console/src/main.rs");
        assert!(s.contains("input_lease::acquire(&INPUT_DRAIN)"));
        assert!(read_anchor("console/src/ui_focus.rs").contains("old.wrapping_add(256)"));
    }
    #[test]
    fn native_observer_uses_real_keys_file_service_and_original_vga_pixels() {
        let s = read_anchor("tools/run-u62-tcg.py");
        for marker in [
            "u57.capture",
            "tap('spc','ctrl')",
            "tap('tab','alt')",
            "root=blk: entries=6 status=ready",
            "Keep-ok",
            "launcher-no-results",
            "launcher-recent-dark",
        ] {
            assert!(s.contains(marker));
        }
    }
    #[test]
    fn one_end_row_and_delivery_record_exist() {
        let s = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(s.lines().filter(|l| l.starts_with("| U62 |")).count(), 1);
        assert!(
            s.lines()
                .skip_while(|l| !l.starts_with("| U62 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U62_GLOBAL_LAUNCHER.md"));
        let s = read_anchor("kernel/logs/solo-integration/u62.cmd.txt");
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
