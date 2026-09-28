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
            "export = later_export",
            "line.startswith((b\"export:\", b\"usage: export\"))",
            "return False, \"export refused by shell\"",
        ] {
            assert!(verifier.contains(needle), "verifier lost {needle}");
        }
        for needle in [
            "echo_injection_offset=\"$(wc -c < \"$log_path\" | tr -d ' ')\"",
            "echo \"echo_injection_offset=$echo_injection_offset\" >> \"$cmd_side\"",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage export --quiet",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage args --quiet",
            "python3 tools/verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --quiet",
        ] {
            assert!(runner.contains(needle), "runner lost {needle}");
        }
        let fixtures = Command::new("python3")
            .arg(repo_root().join("tools/test-verify-echo-readback.py"))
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
            .output()
            .expect("committed serial verifier");
        assert!(
            verified.status.success(),
            "{}",
            String::from_utf8_lossy(&verified.stdout)
        );
        let digest = Command::new("sha256sum")
            .arg(&serial_path)
            .output()
            .expect("serial digest");
        assert!(digest.status.success());
        let hash = String::from_utf8_lossy(&digest.stdout);
        assert!(sidecar.contains(&format!("TCG_SERIAL_SHA256: {}", &hash[..64])));
        assert!(sidecar.contains("TCG_INJECTION_OFFSET_RAW: 33511"));
        assert!(successor_admits("pub mod r_echo_readback_r1;"));
        assert!(successor_admits("| echo-readback-r1 |"));
        assert_eq!(
            ledger.lines().filter(|line| line.starts_with("| ")).count(),
            435
        );
    }
}
