#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    #[test]
    fn current_injection_and_export_refusal_are_load_bearing() {
        let verifier = read_anchor("tools/verify-echo-readback.py");
        let runner = read_anchor("tools/check-boot-smoke.sh");
        for needle in [
            "if from_offset < 0 or from_offset > len(serial):",
            "first_line = serial[:from_offset].count(b\"\\n\")",
            "later_export, _ = next_line(rb\"veridian> export ECHO_V=lit\", export + 1)",
            "return False, \"export command echo is not unique to the current injection\"",
            "line.startswith((b\"export:\", b\"usage: export\"))",
            "return False, \"export refused by shell\"",
            "--from-offset\", type=int, required=True", // Re-aim (corr-echo-gate-defaults): offset mandatory on the CLI surface
        ] {
            assert!(verifier.contains(needle), "verifier lost {needle}");
        }
        assert!(
            !verifier.contains("export = later_export"),
            "last-occurrence export binding returned"
        );
        for needle in [
            "echo_injection_offset=\"$(wc -c < \"$log_path\" | tr -d ' ')\"",
            "echo \"echo_injection_offset=$echo_injection_offset\" >> \"$cmd_side\"",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage export --quiet",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage args --quiet",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage envp-recover --quiet", /* Re-aim (corr-echo-gate-defaults): the runner names its stage explicitly */
        ] {
            assert!(runner.contains(needle), "runner lost {needle}");
        }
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
    }

    #[test]
    fn lane_bookkeeping_and_evidence_limits() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(row.starts_with("| echo-readback-r1 |") || successor_admits(row));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| echo-readback-r1 |"))
            .expect("corrective row");
        assert!(own_row.contains("envp content is not wire-attested"));
        let sidecar = read_anchor("kernel/logs/solo-integration/echo-readback-r1.cmd.txt");
        for field in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sidecar.contains(field), "missing {field}");
        }
        let serial_path =
            repo_root().join("kernel/logs/solo-integration/echo-readback-r1.serial.log");
        let verified = Command::new("python3")
            .arg(repo_root().join("tools/verify-echo-readback.py"))
            .arg(&serial_path)
            .arg("--stage")
            .arg("bare") /* Re-aim (echo-envp-argc0): verifier default stage moved to bare0 — this lane's committed serial carries its own 3-leg chain, re-verified at --stage bare (the lane's scope, not weakened: every claimed marker still bound) */
            .arg("--from-offset")
            .arg("0") // Re-aim (corr-echo-gate-defaults): offset mandatory on the CLI surface
            .output()
            .expect("committed serial verifier");
        assert!(
            verified.status.success(),
            "{}",
            String::from_utf8_lossy(&verified.stdout)
        );
        let offset = sidecar
            .lines()
            .find_map(|line| line.strip_prefix("TCG_INJECTION_OFFSET_RAW: "))
            .expect("sidecar injection offset")
            .trim();
        let bound = Command::new("python3")
            .arg(repo_root().join("tools/verify-echo-readback.py"))
            .arg(&serial_path)
            .arg("--from-offset")
            .arg(offset)
            .arg("--stage")
            .arg("bare")
            .output()
            .expect("offset-bound serial verifier");
        assert!(
            bound.status.success(),
            "committed serial must pass at the recorded injection offset: {}",
            String::from_utf8_lossy(&bound.stdout)
        );
        let digest = Command::new("sha256sum")
            .arg(&serial_path)
            .output()
            .expect("serial digest");
        assert!(digest.status.success());
        let hash = String::from_utf8_lossy(&digest.stdout);
        assert!(sidecar.contains(&format!("TCG_SERIAL_SHA256: {}", &hash[..64])));
        assert!(successor_admits("pub mod r_echo_readback_r1;"));
        assert!(successor_admits("| echo-readback-r1 |"));
        assert_eq!(
            ledger.lines().filter(|line| line.starts_with("| ")).count(),
            496 /* Re-aim (w6-dma-bind-perms): +1 END row */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 END rows (w5-protect-leaf f/r/c) */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 END rows (uc-iomem f/r/c) */ /* Re-aim (merge-w5-sharedframe-nested): +3 END rows */ /* Re-aim (merge-w4-vcpu-sregs-live-write): +3 END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +3 1gib END rows */ /* Re-aim (merge-w4-scheduler-mutex-leak): +3 ledger rows */ /* Re-aim (merge-w3-linux-guest-r2): +3 ledger rows */ /* Re-aim (merge-w2-i3b-kvm-intel) */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
        );
    }
}
