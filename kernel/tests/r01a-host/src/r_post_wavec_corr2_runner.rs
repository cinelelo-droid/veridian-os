//! Current Track U wire gate and the retired corr2 evidence boundary.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    #[test]
    fn retired_reclaim_runner_fails_closed_before_boot() {
        let runner = read_anchor("tools/run-u-corr2-tcg.sh");
        let result = Command::new("bash")
            .arg(repo_root().join("tools/run-u-corr2-tcg.sh"))
            .arg("--run-root")
            .arg("/nonexistent/corr2-must-not-create")
            .output()
            .expect("retired runner");
        assert_eq!(result.status.code(), Some(2));
        let err = String::from_utf8_lossy(&result.stderr);
        assert!(err.contains("retired: pm/D3 dead-holder reclaim"));
        assert!(err.contains("tools/check-echo-readback.sh"));
        assert!(!runner.contains("qemu-system-x86_64"));
        assert!(!runner.contains("printf 'run "));
        for dead_event in [
            "\"[SPAWN] pm epoch reclaimed dead-tid\"",
            "\"[VFS] d3 session reaped\"",
            "\"[TMPFS] d3 session reaped\"",
        ] {
            assert!(!runner.contains(dead_event));
        }
    }

    #[test]
    fn replacement_gate_requires_wire_trigger_and_pid_bound_readback() {
        let runner = read_anchor("tools/check-boot-smoke.sh");
        let wrapper = read_anchor("tools/check-echo-readback.sh");
        let verifier = read_anchor("tools/verify-echo-readback.py");
        assert!(wrapper.contains("check-boot-smoke.sh\" --echo-readback \"$@\""));
        assert!(runner.contains("wire_has \"U3WIRE\""));
        assert!(runner.contains("printf '\\n' >&8"));
        assert!(!runner.contains("wire_has \"[CONSOLE] irq4 armed\""));
        assert!(verifier.contains("--from-offset\", type=int, required=True")); // Re-aim (corr-echo-gate-defaults): offset mandatory on the CLI surface
        for sent in [
            "printf 'run echo a b\\n' >&8",
            "printf 'run echo\\n' >&8",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage envp-recover --quiet", /* Re-aim (corr-echo-gate-defaults): the runner names its stage explicitly */
        ] {
            assert!(runner.contains(sent), "missing active send/check {sent}");
        }
        assert!(verifier.contains("rb\"wait pid=\" + first_pid + rb\" exited code=3\""));
        assert!(verifier.contains("rb\"wait pid=\" + second_pid + rb\" exited code=1\""));
        assert!(verifier.contains("if first_pid == second_pid:"));
        let _generator_turn = crate::source_pins::generator_turn();
        let fixtures = Command::new("python3")
            .arg(repo_root().join("tools/test-verify-echo-readback.py"))
            // The fixture runner is not the verifier CLI — it takes no
            // --from-offset flag; every verifier invocation carries it.
            .output()
            .expect("verifier fixtures");
        assert!(
            fixtures.status.success(),
            "{}",
            String::from_utf8_lossy(&fixtures.stderr)
        );
        assert!(read_anchor("manifest/userland.toml").contains("elf = \"user-echo.elf\""));
        assert!(successor_admits("| post-wavec-corr2-runner |"));
        assert!(successor_admits("pub mod r_post_wavec_corr2_runner;"));
    }

    #[test]
    fn committed_tcg_evidence_is_pid_bound_and_records_the_gap() {
        let serial = "kernel/logs/track-u-elf-args/logs/post-wavec-corr2-echo.serial.log";
        let sidecar =
            read_anchor("kernel/logs/track-u-elf-args/logs/post-wavec-corr2-runner.cmd.txt");
        let _generator_turn = crate::source_pins::generator_turn();
        let verifier = Command::new("python3")
            .arg(repo_root().join("tools/verify-echo-readback.py"))
            .arg(repo_root().join(serial))
            .arg("--stage")
            .arg("bare") /* Re-aim (echo-envp-argc0): verifier default stage moved to bare0 — this lane's committed serial carries its own 3-leg chain, re-verified at --stage bare (the lane's scope, not weakened: every claimed marker still bound) */
            .arg("--from-offset")
            .arg("0") // Re-aim (corr-echo-gate-defaults): offset mandatory on the CLI surface
            .output()
            .expect("serial verifier");
        assert!(
            verifier.status.success(),
            "{}",
            String::from_utf8_lossy(&verifier.stdout)
        );
        let digest = Command::new("sha256sum")
            .arg(repo_root().join(serial))
            .output()
            .expect("serial digest");
        assert!(digest.status.success());
        let hash = String::from_utf8_lossy(&digest.stdout);
        assert!(sidecar.contains(&format!("tcg_serial_sha256={}", &hash[..64])));
        assert!(sidecar.contains("tcg_result=PASS"));
        assert!(sidecar.contains("gap=the prescribed old corr2 reclaim/sweep chain cannot pass"));
        let tracker = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let row = tracker
            .lines()
            .find(|line| line.starts_with("| post-wavec-corr2-runner |"))
            .expect("corrective row");
        assert!(!row.contains("||"));
    }
}
