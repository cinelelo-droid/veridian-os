//! U49 integration witnesses. Production behavior: check-u49-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn staging_has_one_budget_and_explicit_commit_uncertainty() {
        let codec = read_anchor("shell/src/program_launch.rs");
        for needle in [
            "400_000",
            "5_000_000",
            "remaining.min(CALL_US)",
            "last.checked_add(TOTAL_US)",
            "now < last",
            "Effect::Possible",
            "sequence + 1 == total",
            "submit(&words, false)? != total as u64",
        ] {
            assert!(codec.contains(needle), "{needle}");
        }
        assert!(!codec.contains("ipc_call("));
        assert_eq!(codec.matches("transport.call(").count(), 1);
    }

    #[test]
    fn shell_uses_one_native_codec_after_export_and_wire_validation() {
        let shell = read_anchor("shell/src/main.rs");
        let body = shell
            .split("fn cmd_run_mode(")
            .nth(1)
            .unwrap()
            .split("struct ProgramLaunchNative;")
            .next()
            .unwrap();
        let open = body.find("pm_open()").unwrap();
        assert!(body.find("if !u19_val_wire(name.as_bytes())").unwrap() < open);
        assert!(body.find("if !exported[i]").unwrap() < open);
        assert!(body.find("if env_clipped").unwrap() < open);
        assert!(body.contains("program_launch::run("));
        assert!(body.contains("&argv[..argc], &envp[..envc], outer_end"));
        assert!(body.contains("tmp_name.is_some(), bare"));
        assert!(body.contains("Some(deadline.end_us())"));
        let failed = body.split("Err(error) =>").nth(1).unwrap();
        assert!(failed.find("pm_close(ep)").unwrap() < failed.find("launch_failure").unwrap());
        assert!(shell.contains("userland_rt::call_words_deadline(ep, words, timeout_us)"));
        assert!(!body.contains("syscalls::spawn_run"));
    }

    #[test]
    fn launch_diagnostics_do_not_invent_a_pid_or_retry() {
        let adapter = read_anchor("shell/src/process_native.rs");
        let body = adapter
            .split("pub(super) fn launch_failure(")
            .nth(1)
            .unwrap()
            .split("static mut JOB_TABLE")
            .next()
            .unwrap();
        assert!(body.contains("fail();"));
        assert!(body.contains("launch=not-started"));
        assert!(body.contains("launch=possible (pid unconfirmed; no automatic retry)"));
        assert!(!body.contains("record_background("));
        assert!(!body.contains("finish_timeout("));
        assert!(read_anchor("pm/src/tmpfs_exec.rs").contains("sc::SPAWN_ERR_NOT_EXECUTABLE"));
    }

    #[test]
    fn native_observer_requires_status_or_a_bounded_diagnostic_and_prompt() {
        let runner = read_anchor("tools/run-u49-tcg.py");
        assert!(runner.contains("run bye 7"));
        assert!(runner.contains(r"wait pid=\d+ exited code=7\b"));
        assert!(runner.contains("bounded_refusal"));
        assert!(runner.contains("echo u49-prompt-recovered"));
        assert!(runner.contains("image[member + \"_demand\"] > hi - lo"));
        assert!(runner.contains("if child:"));
    }

    #[test]
    fn single_end_record_documents_staging_scope_and_unchanged_wire() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U49 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U49 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/u49.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
        ] {
            assert!(sidecar.contains(field));
        }
        let doc = read_anchor("docs/tracku/U49_BOUNDED_PROGRAM_LAUNCH.md");
        assert!(doc.contains("after HELLO"));
        assert!(doc.contains("No wire or syscall change"));
    }
}
