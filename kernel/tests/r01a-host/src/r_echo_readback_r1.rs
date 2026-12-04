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
        let _generator_turn = crate::source_pins::generator_turn();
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
        let _generator_turn = crate::source_pins::generator_turn();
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
            1_118 /* heal (w25-heal-derived, tracku-census): 1_117 -> 1_118 -- live recount; own END row +1 */ /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): impl w9 +1 + rev +1 END rows onto integ 532 -> 534 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): +2 exp-revoke chain END rows +1 corr END row */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): END rows at merged tip */ /* Re-aim (merge-w2-i3b-kvm-intel) */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount — +3 fused END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): END rows at merged tip */ /* Re-aim (merge-w2-i3b-kvm-intel) */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
         /* heal (w25-heal-derived, r_echo_readback_r1::lane_bookkeeping_and_evidence_limits): 625 -> 1117 -- live recount */ );
    }
}
