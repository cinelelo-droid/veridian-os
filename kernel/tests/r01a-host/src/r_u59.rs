//! Integration witnesses; production PM/model/raster cases execute in check-u59-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    #[test]
    fn applications_share_typed_routing_and_keep_independent_jobs() {
        let model = read_anchor("console/src/workspace.rs");
        assert!(model.contains("pub struct Workspace"));
        for token in [
            "pub files:",
            "pub monitor:",
            "pub preferences:",
            "pub help:",
            "pub fn handle",
            "pub fn open",
        ] {
            assert!(model.contains(token), "{token}");
        }
        assert!(!model.contains("services::"));
        let jobs = read_anchor("console/src/exchange.rs");
        assert!(jobs.contains("Copy + Send"));
        assert!(jobs.contains("Err(Busy)"));
        assert!(read_anchor("console/src/file_exchange.rs").contains("pub static EXCHANGE"));
        assert!(read_anchor("console/src/monitor.rs").contains("pub static EXCHANGE"));
        assert!(
            read_anchor("console/src/graphics.rs").contains("APPLICATION_FOCUS.compare_exchange")
        );
    }
    #[test]
    fn process_sdk_requires_complete_snapshot_and_cleanup_without_mutation() {
        let sdk = read_anchor("userland_rt/src/process_snapshot.rs");
        for token in [
            "pub const MAX: usize = 20",
            "SPAWN_OP_LIST",
            "SPAWN_OP_NEXT",
            "SPAWN_OP_DONE",
            "SPAWN_OP_CLOSE",
            "transport.revoke(ep)",
            "WireError::Cleanup",
        ] {
            assert!(sdk.contains(token), "{token}");
        }
        for token in ["SPAWN_OP_KILL", "SPAWN_OP_RUN", "SPAWN_OP_ACK_TERMINAL"] {
            assert!(!sdk.contains(token));
        }
        assert!(read_anchor("console/src/file_worker.rs").contains("services::list_processes()"));
    }
    #[test]
    fn real_observer_checks_glyphs_real_exit_status_and_retained_views() {
        let observer = read_anchor("tools/run-u59-tcg.py");
        for token in [
            "u57.capture",
            "workspace-monitor-light",
            "workspace-reader-retained",
            "workspace-about-dark",
            "Workspace-Retained",
            "run bye 23",
            "actual_workspace_glyphs_verified",
            "serial_focus_returns_to_terminal",
            "[1440, 1500]",
        ] {
            assert!(observer.contains(token), "{token}");
        }
        let reserve = read_anchor("tools/check-u59-resources.py");
        for token in [
            "AGENT_MEM_UNTYPED_SLOTS",
            "FRAME_ALLOC_START",
            "AGENT_FRAME_STRIDE",
            "shell.elf",
        ] {
            assert!(reserve.contains(token));
        }
    }
    #[test]
    fn workspace_has_one_end_row_and_a_complete_lane_record() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|line| line.starts_with("| U59 |"))
                .count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|line| !line.starts_with("| U59 |"))
                .skip(1)
                .all(|line| line.trim().is_empty() || crate::successor_admits(line.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U59_DESKTOP_WORKSPACE.md"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u59.cmd.txt");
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
            assert!(sidecar.contains(field));
        }
    }
}
