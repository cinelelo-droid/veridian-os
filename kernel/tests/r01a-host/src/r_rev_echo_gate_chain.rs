//! Independent review pins for the echo-gate chain crossing —
//! `docs/reviews/REVIEW-ECHO-GATE-CHAIN-1.md`, a hostile cross-lane
//! review of the verifier+runner chain spanning PRs #2/#3/#5 (impl
//! stack `devin/1790601984-echo-verifier` -> `feat/echo-envp-argc0` ->
//! `feat/echo-bounds`, tip `be80d74e`) and #4/#6 (review stack
//! `rev/echo-readback-r1` -> `corr/echo-verifier-nits`, tip
//! `f5d2af51`). Verified-good pins re-derive the stage machine and
//! serial compatibility at source and evidence level; each
//! `defect_n_egc*` pin asserts the FIXED shape of an open finding and
//! stays red until that fix lands on this surface.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const FIXTURES: &str = "tools/test-verify-echo-readback.py";
    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const SERIAL_R1: &str = "kernel/logs/solo-integration/echo-readback-r1.serial.log";
    const SERIAL_ENVP: &str = "kernel/logs/solo-integration/echo-envp-argc0.serial.log";
    const SERIAL_BOUNDS: &str = "kernel/logs/solo-integration/echo-bounds.serial.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-echo-gate-chain.cmd.txt";
    const REPORT: &str = "docs/reviews/REVIEW-ECHO-GATE-CHAIN-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// All `verify-echo-readback.py` invocation lines in the runner —
    /// verify calls only, not the harness presence check at :384.
    fn runner_stage_calls() -> Vec<String> {
        read_anchor(RUNNER)
            .lines()
            .filter(|line| line.contains("python3 tools/verify-echo-readback.py"))
            .map(str::to_string)
            .collect()
    }

    /// m-EGC-1 mechanism: every stage the runner verifies must exist in
    /// the verifier's `--stage` choices, and the single injection offset
    /// must be sampled before the first `export` injection.
    #[test]
    fn runner_stage_machine_coherent_with_verifier() {
        let runner = read_anchor(RUNNER);
        let verifier = read_anchor(VERIFY);
        let choices = [
            "export",
            "args",
            "bare",
            "envp-pos",
            "envp-neg",
            "bare0",
            "argv-bound",
            "envp-missing",
            "envp-over",
            "envp-recover",
        ];
        for stage in choices {
            // The stage must be reachable in the runner's progression and
            // must exist as a verifier choice. Whether the verify call
            // spells it as `--stage X` or binds the default is the
            // defect pin's concern, not this pin's.
            assert!(
                runner.contains(&format!("== \"{stage}\"")),
                "runner stage machine lost {stage}"
            );
            assert!(
                verifier.contains(&format!("\"{stage}\"")),
                "verifier lost stage choice {stage}"
            );
        }
        // One offset, sampled before the first injection, feeds every leg.
        let off_pos = runner
            .find("echo_injection_offset=\"$(wc -c < \"$log_path\"")
            .expect("offset sample absent");
        let inj_pos = runner
            .find("printf 'export ECHO_V=lit\\n' >&8")
            .expect("export injection absent");
        assert!(off_pos < inj_pos, "offset sampled after first injection");
        for line in runner_stage_calls() {
            assert!(
                line.contains("--from-offset"),
                "runner verify call dropped --from-offset: {line}"
            );
        }
        // Verify-before-advance: each `--stage X` line sits ahead of the
        // injection that arms the NEXT stage (textual order in the stage
        // block mirrors the serial order the verifier binds).
        let stage_block = &runner[off_pos..];
        let export_gate = stage_block.find("--stage export").expect("export gate");
        let args_gate = stage_block.find("--stage args").expect("args gate");
        assert!(export_gate < args_gate, "args verified before export");
        assert!(
            stage_block.find("--stage envp-recover").is_none()
                || stage_block.find("--stage bare0").unwrap()
                    < stage_block.find("--stage envp-recover").unwrap(),
            "envp-recover verified before bare0"
        );
    }

    /// Serial compatibility across the chain: all three committed
    /// serials re-verify on THIS surface's verifier at the offsets the
    /// lane sidecars recorded.
    #[test]
    fn committed_serial_triad_reverified() {
        for (serial, stage, offset, want) in [
            (SERIAL_R1, "bare", "34041", "bare pid=10 code=1"),
            (SERIAL_ENVP, "bare0", "33543", "bare-RUN pid=13 code=9"),
            (
                SERIAL_BOUNDS,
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
        // The same calls must FAIL CLOSED on a truncated serial — a
        // prefix cut inside the first leg can never satisfy the chain.
        for serial in [SERIAL_R1, SERIAL_ENVP, SERIAL_BOUNDS] {
            let bytes = read_anchor(serial);
            let cut = &bytes[..bytes.len() / 2];
            let tmp = std::env::temp_dir().join(format!("egc-trunc-{}.log", cut.len()));
            std::fs::write(&tmp, cut).expect("write truncation");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join(VERIFY))
                .arg(&tmp)
                .args(["--stage", "export", "--from-offset", "0"])
                .output()
                .expect("truncated re-verify");
            assert!(
                !output.status.success(),
                "truncated {serial} verified at stage export"
            );
        }
    }

    /// The fixture suite stays green on this surface and covers every
    /// stage the runner reaches.
    #[test]
    fn fixture_suite_green_on_this_surface() {
        let _generator_turn = crate::source_pins::generator_turn();
        let output = Command::new("python3")
            .arg(repo_root().join(FIXTURES))
            .output()
            .expect("fixture suite");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let fixtures = read_anchor(FIXTURES);
        for stage in [
            "bare0",
            "envp-recover",
            "argv-bound",
            "envp-missing",
            "envp-over",
        ] {
            assert!(
                fixtures.contains(&format!("\"{stage}\"")),
                "fixtures lost stage {stage}"
            );
        }
    }

    /// Chain census: all four ledger rows land on this branch's tracker
    /// once the crossing resolves — on this tip three impl rows exist.
    /// Each row names its branch and sidecar.
    #[test]
    fn chain_ledger_rows_and_sidecars() {
        let ledger = read_anchor(TRACKER);
        for (row, sidecar) in [
            ("| echo-readback-r1 |", "echo-readback-r1.cmd.txt"),
            ("| echo-envp-argc0 |", "echo-envp-argc0.cmd.txt"),
            ("| echo-bounds |", "echo-bounds.cmd.txt"),
        ] {
            let line = ledger
                .lines()
                .find(|l| l.starts_with(row))
                .unwrap_or_else(|| panic!("ledger lost {row}"));
            assert!(line.contains(sidecar), "{row} lost its sidecar field");
        }
    }

    /// m-EGC-1 (expected-red): three runner verify calls carry no
    /// `--stage` and bind the mutable argparse default — which drifted
    /// bare -> bare0 -> envp-recover across lanes #2/#3/#5. On this tip
    /// the default equals the newest stage only by naming convention; a
    /// future stage lane that forgets the default — or a cherry-picked
    /// runner without the verifier's choices — silently downgrades the
    /// envp-recover leg and both final verdict calls to the weaker
    /// earlier-stage scope and still exits 0.
    #[test]
    fn defect_n_egc1_runner_binds_mutable_stage_default() {
        let stageless = runner_stage_calls()
            .iter()
            .filter(|line| !line.contains("--stage"))
            .count();
        assert_eq!(
            stageless, 0,
            "{stageless} runner verify calls bind the mutable --stage default"
        );
    }

    /// n-EGC-2 (expected-red): on this stack's tip `from_offset` is
    /// still opt-in on both tool surfaces — `verify(serial, stage)` and
    /// `verify-echo-readback.py <log>` both accept an offsetless call
    /// with pre-fix staleness semantics. The review stack's n-ERR1-1
    /// closure (mandatory on both) does not exist on this surface until
    /// the crossing lands.
    #[test]
    fn defect_n_egc2_offset_optin_on_this_surface() {
        let verifier = read_anchor(VERIFY);
        assert!(
            !verifier.contains("from_offset: int = 0"),
            "verify() still defaults from_offset=0 on this surface"
        );
        assert!(
            verifier.contains("required=True"),
            "--from-offset is not required at the CLI on this surface"
        );
        let _generator_turn = crate::source_pins::generator_turn();
        let refused = Command::new("python3")
            .arg(repo_root().join(VERIFY))
            .arg(repo_root().join(SERIAL_BOUNDS))
            .output()
            .expect("offsetless verifier call");
        assert!(
            !refused.status.success(),
            "offsetless CLI call accepted — staleness semantics reachable"
        );
    }

    /// n-EGC-3 (expected-red): the tool surface this stack publishes
    /// still tolerates offsetless callers, and two committed pin call
    /// sites exercise exactly that toleration (r_echo_bounds verifies
    /// its serial with no flags at all; r_echo_envp_argc0 passes
    /// `--stage` but no `--from-offset`). Under the review stack's
    /// mandatory surface both raise at argparse; the crossing must port
    /// them instead of silently keeping opt-in semantics.
    #[test]
    fn defect_n_egc3_offsetless_tool_surface_callers() {
        for f in ["r_echo_bounds.rs", "r_echo_envp_argc0.rs"] {
            let src = read_anchor(&format!("{SRC}/{f}"));
            let calls = src
                .split("verify-echo-readback.py")
                .skip(1)
                .map(|s| s.split(".output()").next().unwrap_or("").to_string())
                .collect::<Vec<_>>();
            assert!(!calls.is_empty(), "{f} lost its verifier invocation");
            for call in &calls {
                assert!(
                    call.contains("--from-offset"),
                    "{f} invokes the verifier without --from-offset"
                );
            }
        }
        // Same rule at the Python surface: every fixture call must pass
        // the offset positionally — a 2-arg verify() call is the stale
        // shape the mandatory signature rejects with TypeError.
        let fixtures = read_anchor(FIXTURES);
        let two_arg = fixtures
            .lines()
            .filter(|l| l.contains("verifier.verify("))
            .filter(|l| !l.contains(", 0)") && !l.contains(", offset)") && !l.contains("len("))
            .count();
        assert_eq!(two_arg, 0, "{two_arg} fixture calls lack the offset arg");
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_echo_gate_chain\","));
        assert!(lib.contains("\"| rev-echo-gate-chain |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_echo_gate_chain;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| rev-echo-gate-chain |") || successor_admits(last_row));
        assert!(successor_admits("pub mod r_rev_echo_gate_chain;"));
        assert!(successor_admits("| rev-echo-gate-chain |"));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-echo-gate-chain |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"));
        assert!(read_anchor(REPORT).contains("SOUND"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/echo-gate-chain", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev_echo_gate_chain::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
