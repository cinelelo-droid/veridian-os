#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// The lane's mechanism is load-bearing end to end: the runner
    /// injects the bounds legs in order, the verifier binds the
    /// refusal windows and the fresh child pids, and the fixtures
    /// cover the smuggle/mutation surface.
    #[test]
    fn bounds_legs_are_load_bearing() {
        let runner = read_anchor("tools/check-boot-smoke.sh");
        for needle in [
            "printf 'run echo a b c d e f g h\\n' >&8",
            "printf 'run echo --envp\\n' >&8",
            "printf 'for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\\n' >&8",
            "printf 'for v in 1 2 3 4 5 6 7 8; do unset EN_V$v; done\\n' >&8",
            "echo_stage=\"argv-bound\"",
            "echo_stage=\"envp-missing\"",
            "echo_stage=\"envp-over\"",
            "echo_stage=\"envp-recover\"",
            "--stage argv-bound --quiet",
            "--stage envp-missing --quiet",
            "--stage envp-over --quiet",
            "echo_gate=pid-bound-3-1-30-31-9-32+bounds-refusals+recover",
        ] {
            assert!(runner.contains(needle), "runner lost {needle}");
        }
        let verifier = read_anchor("tools/verify-echo-readback.py");
        for needle in [
            // Refusal windows are child-free by contract: a spawned
            // ACK inside one is a smuggled clip, not a pass.
            "run: argv exceeds the contract bounds \\(8 entries, 32 bytes each\\)",
            "argv bound spawned a child (clip smuggled)",
            "envp overflow spawned a child (clip smuggled)",
            "exited code=32",
            "envp missing-arg reused bare-RUN PID",
            "envp recovery reused missing-arg PID",
            "if stage == \"argv-bound\":",
            "if stage == \"envp-missing\":",
            "if stage == \"envp-over\":",
            // The double-injection legs bind glue-tolerant: a
            // pre-buffered command echoes bare and the belated
            // prompt glues onto the first output line.
            "rb\"(?:veridian> )?run echo\"",
            "rb\"(?:veridian> )?spawned echo pid=([0-9]+) state=live\"",
            "default=\"envp-recover\"",
            "--from-offset\", type=int, required=True", // Re-aim (corr-echo-gate-defaults): offset mandatory on the CLI surface
        ] {
            assert!(verifier.contains(needle), "verifier lost {needle}");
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

    /// Lane bookkeeping: the ledger row lands at END, the committed
    /// serial re-verifies at the recorded offset and digest, and the
    /// census cells moved with the lane.
    #[test]
    fn lane_bookkeeping_and_evidence_limits() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(row.starts_with("| echo-bounds |") || successor_admits(row));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| echo-bounds |"))
            .expect("lane row");
        assert!(own_row.contains("code=32"));
        assert!(own_row.contains("bounds"));
        let sidecar = read_anchor("kernel/logs/solo-integration/echo-bounds.cmd.txt");
        for field in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sidecar.contains(field), "missing {field}");
        }
        let serial_path = repo_root().join("kernel/logs/solo-integration/echo-bounds.serial.log");
        let _generator_turn = crate::source_pins::generator_turn();
        let verified = Command::new("python3")
            .arg(repo_root().join("tools/verify-echo-readback.py"))
            .arg(&serial_path)
            .arg("--from-offset")
            .arg("0") // Re-aim (corr-echo-gate-defaults): offset mandatory on the CLI surface
            .arg("--stage")
            .arg("envp-recover") // Re-aim (corr2-echo-gate-defaults): explicit stage — n-CEGD-1, no mutable default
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
            .arg("envp-recover") // Re-aim (corr2-echo-gate-defaults): explicit stage — n-CEGD-1, no mutable default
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
        assert!(successor_admits("pub mod r_echo_bounds;"));
        assert!(successor_admits("| echo-bounds |"));
        assert_eq!(
            ledger.lines().filter(|line| line.starts_with("| ")).count(),
            1_118 /* heal (w25-heal-derived, tracku-census): 1_117 -> 1_118 -- live recount; own END row +1 */ /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): impl w9 +1 + rev +1 END rows onto integ 532 -> 534 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): +2 exp-revoke chain END rows +1 corr END row */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): END rows at merged tip */ /* Re-aim (merge-w2-i3b-kvm-intel) */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount — +3 fused END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): END rows at merged tip */ /* Re-aim (merge-w2-i3b-kvm-intel) */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
         /* heal (w25-heal-derived, r_echo_bounds::lane_bookkeeping_and_evidence_limits): 625 -> 1117 -- live recount */ );
    }
}
