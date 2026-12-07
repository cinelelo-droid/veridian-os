//! Corrective pins closing the rev/echo-gate-chain findings m-EGC-1
//! (runner binds the mutable --stage default), n-EGC-2 (offset still
//! opt-in on this surface) and n-EGC-3 (offsetless tool-surface
//! callers) — pre-convergence, so the crossing lands as a semantic
//! union instead of a silent ours/theirs pick.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const FIXTURES: &str = "tools/test-verify-echo-readback.py";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-echo-gate-defaults.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// m-EGC-1 + n-EGC-2/3 mechanism fixes are load-bearing: no runner
    /// verify call binds the mutable stage default, the offset is
    /// mandatory on both tool surfaces, and no in-tree caller invokes
    /// the verifier without one.
    #[test]
    fn egc_fixes_are_load_bearing() {
        let runner = read_anchor(RUNNER);
        let stageless = runner
            .lines()
            .filter(|line| line.contains("python3 tools/verify-echo-readback.py"))
            .filter(|line| !line.contains("--stage"))
            .count();
        assert_eq!(
            stageless, 0,
            "{stageless} runner verify calls bind the default"
        );
        // The three calls that bound the default now name envp-recover.
        let recover_explicit = runner
            .lines()
            .filter(|line| {
                line.contains("python3 tools/verify-echo-readback.py")
                    && line.contains("--stage envp-recover")
            })
            .count();
        assert_eq!(recover_explicit, 3);
        let verifier = read_anchor(VERIFY);
        assert!(!verifier.contains("from_offset: int = 0"));
        assert!(!verifier.contains("from_offset: int ="));
        assert!(verifier.contains("--from-offset\", type=int, required=True"));
        assert!(
            verifier.contains("from_offset may straddle mid-line"),
            "straddle binding must be disclosed next to first_line"
        );
        // No subprocess invocation of the verifier lacks --from-offset.
        for f in [
            "r_echo_bounds.rs",
            "r_echo_envp_argc0.rs",
            "r_echo_readback_r1.rs",
            "r_post_wavec_corr2_runner.rs",
            "r_tcg_echo_readback.rs",
        ] {
            let src = read_anchor(&format!("{SRC}/{f}"));
            let calls = src
                .split("verify-echo-readback.py")
                .skip(1)
                .map(|s| s.split(".output()").next().unwrap_or("").to_string())
                .collect::<Vec<_>>();
            for call in &calls {
                assert!(
                    call.contains("--from-offset"),
                    "{f} invokes the verifier without --from-offset"
                );
            }
        }
        // The fixture suite is green under the mandatory signature.
        let _generator_turn = crate::source_pins::generator_turn();
        let fixtures = Command::new("python3")
            .arg(repo_root().join(FIXTURES))
            .output()
            .expect("verifier fixtures");
        assert!(
            fixtures.status.success(),
            "{}",
            String::from_utf8_lossy(&fixtures.stderr)
        );
    }

    /// Surface behavior re-derived: an offsetless CLI call fails closed
    /// at argparse, an offsetless verify() call raises TypeError, and
    /// the committed serial triad still re-verifies at its recorded
    /// offsets.
    #[test]
    fn mandatory_surface_and_serial_triad() {
        let serial = repo_root().join("kernel/logs/solo-integration/echo-bounds.serial.log");
        let _generator_turn = crate::source_pins::generator_turn();
        let refused = Command::new("python3")
            .arg(repo_root().join(VERIFY))
            .arg(&serial)
            .output()
            .expect("offsetless verifier call");
        assert!(!refused.status.success(), "offsetless CLI call accepted");
        let _generator_turn = crate::source_pins::generator_turn();
        let two_arg = Command::new("python3")
            .arg("-c")
            .arg("import runpy,sys; verify=runpy.run_path(sys.argv[1])['verify']; verify(b'', 'export')")
            .arg(repo_root().join(VERIFY))
            .output()
            .expect("two-arg verify() call");
        assert!(
            !two_arg.status.success(),
            "two-arg verify() accepted — offset default survives"
        );
        for (serial, stage, offset, want) in [
            (
                "kernel/logs/solo-integration/echo-readback-r1.serial.log",
                "bare",
                "34041",
                "bare pid=10 code=1",
            ),
            (
                "kernel/logs/solo-integration/echo-envp-argc0.serial.log",
                "bare0",
                "33543",
                "bare-RUN pid=13 code=9",
            ),
            (
                "kernel/logs/solo-integration/echo-bounds.serial.log",
                "envp-recover",
                "33116",
                "recovery pid=15 code=1",
            ),
        ] {
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join(VERIFY))
                .arg(repo_root().join(serial))
                .args(["--stage", stage, "--from-offset"])
                .arg(offset)
                .output()
                .expect("serial re-verify");
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success(), "{serial}: {stdout}");
            assert!(stdout.contains(want), "{serial} verdict line lost {want}");
        }
    }

    /// Lane bookkeeping: END ledger row, sidecar fields, lib.rs
    /// admissions, census re-aim.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(row.starts_with("| corr-echo-gate-defaults |") || successor_admits(row));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_echo_gate_defaults\","));
        assert!(lib.contains("\"| corr-echo-gate-defaults |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_corr_echo_gate_defaults;" || successor_admits(last_mod));
        assert!(successor_admits("pub mod r_corr_echo_gate_defaults;"));
        assert!(successor_admits("| corr-echo-gate-defaults |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/echo-gate-defaults", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_corr_echo_gate_defaults::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
