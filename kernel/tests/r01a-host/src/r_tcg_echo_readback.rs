//! Live claimed-COM1 echo readback gate: shell RX, RUNV and PID-bound STATUS.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use std::process::Command;

    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const WRAPPER: &str = "tools/check-echo-readback.sh";
    const VERIFIER: &str = "tools/verify-echo-readback.py"; // --from-offset mandatory on the CLI surface
    const TEST: &str = "tools/test-verify-echo-readback.py"; // fixture runner — no --from-offset surface
    const SIDECAR: &str = "kernel/logs/solo-integration/tcg-echo-readback.cmd.txt";
    const SERIAL: &str = "kernel/logs/solo-integration/tcg-echo-readback.serial.log";

    #[test]
    fn gate_drives_serial_after_console_claim_and_requires_live_readback() {
        let runner = read_anchor(RUNNER);
        let wrapper = read_anchor(WRAPPER);
        assert!(wrapper.contains("check-boot-smoke.sh\" --echo-readback \"$@\""));
        for needle in [
            "-accel tcg",
            "-machine q35",
            "-display none",
            "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on",
            "printf '\\n' >&8",
            "printf 'export ECHO_V=lit\\n' >&8",
            "printf 'run echo a b\\n' >&8",
            "printf 'run echo\\n' >&8",
            "echo_injection_offset=\"$(wc -c < \"$log_path\" | tr -d ' ')\"",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage args --quiet",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage envp-recover --quiet", /* Re-aim (corr-echo-gate-defaults): the runner names its stage explicitly */
            "verdict=\"echo-readback-complete\"",
            "[[ \"$echo_readback\" -eq 0 ]] || fail=1",
        ] {
            assert!(runner.contains(needle), "runner lost {needle}");
        }
        let verifier = read_anchor(VERIFIER);
        for needle in [
            "next_line(rb\"\\[uart\\] claimed by [0-9]+\", 0)",
            "next_line(rb\"veridian> export ECHO_V=lit\", max(claim + 1, first_line))",
            "re.fullmatch(pattern, lines[index])",
            "rb\"spawned echo pid=([0-9]+) state=live\"",
            "rb\"wait pid=\" + first_pid + rb\" exited code=3\"",
            "rb\"wait pid=\" + second_pid + rb\" exited code=1\"",
            "if first_pid == second_pid:",
            "if first_wait >= next_prompt:",
        ] {
            assert!(verifier.contains(needle), "verifier lost {needle}");
        }
    }

    #[test]
    fn verifier_accepts_complete_wire_and_refuses_missing_or_wrong_pid() {
        let _generator_turn = crate::source_pins::generator_turn();
        let result = Command::new("python3")
            .arg(read_anchor_path(TEST))
            .output()
            .expect("python3 test runner");
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }

    fn read_anchor_path(path: &str) -> std::path::PathBuf {
        crate::source_pins::repo_root().join(path)
    }

    #[test]
    fn serial_evidence_and_lane_admits() {
        let serial = read_anchor(SERIAL);
        let sidecar = read_anchor(SIDECAR);
        let _generator_turn = crate::source_pins::generator_turn();
        let verified = Command::new("python3")
            .arg(read_anchor_path(VERIFIER))
            .arg(read_anchor_path(SERIAL))
            .arg("--stage")
            .arg("bare") /* Re-aim (echo-envp-argc0): verifier default stage moved to bare0 — this lane's committed serial carries its own 3-leg chain, re-verified at --stage bare (the lane's scope, not weakened: every claimed marker still bound) */
            .arg("--from-offset")
            .arg("0") // Re-aim (corr-echo-gate-defaults): offset mandatory on the CLI surface
            .output()
            .expect("serial verifier");
        assert!(
            verified.status.success(),
            "committed serial must pass real verifier"
        );
        let digest = Command::new("sha256sum")
            .arg(read_anchor_path(SERIAL))
            .output()
            .expect("sha256sum");
        assert!(digest.status.success());
        let hash = String::from_utf8_lossy(&digest.stdout);
        assert!(sidecar.contains(&format!("SERIAL_SHA256: {}", &hash[..64])));
        for marker in [
            "TIMESTAMP:",
            "BASE: 54e4a3d9",
            "BRANCH: feat/tcg-echo-readback",
            "VERDICT: PASS",
            "GATES:",
        ] {
            assert!(sidecar.contains(marker), "missing {marker}");
        }
        assert!(serial
            .lines()
            .any(|line| line.starts_with("[uart] claimed by ")));
        assert!(!serial.contains("[ECHO] argv"));
        assert!(successor_admits("pub mod r_tcg_echo_readback;"));
        assert!(successor_admits("| tcg-echo-readback |"));
        let last = read_anchor("TRACK-U-NATIVE-USERLAND.md")
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap()
            .to_string();
        assert!(last.starts_with("| tcg-echo-readback |") || successor_admits(&last));
        assert!(read_anchor("TRACK-U-NATIVE-USERLAND.md")
            .lines()
            .any(|line| line.starts_with("| tcg-echo-readback |")));
    }
}
