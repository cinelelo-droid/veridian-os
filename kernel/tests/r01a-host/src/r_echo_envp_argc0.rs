#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// The lane's mechanism is load-bearing end to end: the child
    /// carries the out-of-band exit codes, the shell carries the
    /// bare-RUN surface, libveridian carries the SPAWN_OP_RUN client,
    /// the runner injects all three new legs in order, and the
    /// verifier binds each stage to a distinct live PID.
    #[test]
    fn envp_and_argc0_arms_are_load_bearing() {
        let echo = read_anchor("user/echo/src/main.rs");
        for needle in [
            "if args.argc == 0 {",
            "print(\"[ECHO] FAIL reason=no-argv\\n\");",
            "exit(9);",
            "if args.arg(1) == Some(\"--envp\") {",
            "let Some(want) = args.arg(2) else {",
            "print(\"[ECHO] FAIL reason=envp-scan-no-entry\\n\");",
            "exit(32);",
            "while let Some(e) = args.env(i) {",
            "if e == want {",
            "exit(if found == 1 { 30 } else { 31 });",
        ] {
            assert!(echo.contains(needle), "user/echo lost {needle}");
        }
        let lib = read_anchor("libveridian/src/syscalls.rs");
        for needle in [
            "pub fn spawn_run(ep: u64, name: &str) -> u64 {",
            "msg.words[0] = sc::SPAWN_OP_RUN;",
        ] {
            assert!(lib.contains(needle), "syscalls.rs lost {needle}");
        }
        let shell = read_anchor("shell/src/main.rs");
        for needle in [
            "let (bare, arg) = match arg.strip_prefix(\"--bare\") {",
            "if bare && (name.is_empty() || !tail.is_empty()) {",
            "usage: run --bare <name>", // Re-aim (orch4-help): was `run --bare <name> - spawn ...`
            "libveridian::syscalls::spawn_run(ep, name)",
            "libveridian::syscalls::spawn_runv(ep, name, &argv[..argc], &envp[..envc])",
        ] {
            assert!(shell.contains(needle), "shell lost {needle}");
        }
        let runner = read_anchor("tools/check-boot-smoke.sh");
        for needle in [
            "printf 'run echo --envp ECHO_V=lit\\n' >&8",
            "printf 'run echo --envp ECHO_V=zzz\\n' >&8",
            "printf 'run --bare echo\\n' >&8",
            "--stage bare --quiet",
            "--stage envp-pos --quiet",
            "--stage envp-neg --quiet",
            "echo_stage=\"envp-pos\"",
            "echo_stage=\"envp-neg\"",
            "echo_stage=\"bare0\"",
            "echo_gate=pid-bound-3-1-30-31-9",
        ] {
            assert!(runner.contains(needle), "runner lost {needle}");
        }
        let verifier = read_anchor("tools/verify-echo-readback.py");
        for needle in [
            "next_line(rb\"veridian> run echo --envp ECHO_V=lit\", bare_wait + 1)",
            "next_line(rb\"veridian> run echo --envp ECHO_V=zzz\", envp_wait + 1)",
            "next_line(rb\"veridian> run --bare echo\", neg_wait + 1)",
            "exited code=30",
            "exited code=31",
            "exited code=9",
            "envp positive reused bare PID",
            "envp negative reused positive PID",
            "bare RUN reused envp-negative PID",
            "if stage == \"envp-pos\":",
            "if stage == \"envp-neg\":",
            "\"argv-bound\", \"envp-missing\", \"envp-over\", \"envp-recover\",", // Re-aim (echo-bounds): stage chain extended
            "default=\"envp-recover\"", // Re-aim (echo-bounds): chain end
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
        assert!(row.starts_with("| echo-envp-argc0 |") || successor_admits(row));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| echo-envp-argc0 |"))
            .expect("lane row");
        assert!(own_row.contains("code=30"));
        assert!(own_row.contains("code=9"));
        let sidecar = read_anchor("kernel/logs/solo-integration/echo-envp-argc0.cmd.txt");
        for field in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sidecar.contains(field), "missing {field}");
        }
        let serial_path =
            repo_root().join("kernel/logs/solo-integration/echo-envp-argc0.serial.log");
        let _generator_turn = crate::source_pins::generator_turn();
        let verified = Command::new("python3")
            .arg(repo_root().join("tools/verify-echo-readback.py"))
            .arg(&serial_path)
            .arg("--stage")
            .arg("bare0") // Re-aim (echo-bounds): default moved to envp-recover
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
            .arg("--stage")
            .arg("bare0") // Re-aim (echo-bounds): default moved to envp-recover
            .arg("--from-offset")
            .arg(offset)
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
        assert!(successor_admits("pub mod r_echo_envp_argc0;"));
        assert!(successor_admits("| echo-envp-argc0 |"));
        assert_eq!(
            ledger.lines().filter(|line| line.starts_with("| ")).count(),
            1_118 /* heal (w25-heal-derived, tracku-census): 1_117 -> 1_118 -- live recount; own END row +1 */ /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): impl w9 +1 + rev +1 END rows onto integ 532 -> 534 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): +2 exp-revoke chain END rows +1 corr END row */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): END rows at merged tip */ /* Re-aim (merge-w2-i3b-kvm-intel) */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount — +3 fused END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): END rows at merged tip */ /* Re-aim (merge-w2-i3b-kvm-intel) */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
         /* heal (w25-heal-derived, r_echo_envp_argc0::lane_bookkeeping_and_evidence_limits): 625 -> 1117 -- live recount */ );
    }
}
