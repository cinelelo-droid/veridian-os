//! Independent re-review pins for `corr/echo-gate-defaults` @6376c221
//! (PR #12, stacked on `rev/echo-gate-chain`) — a hostile second pass
//! over the corrective lane's claimed closures of the chain review's
//! findings. Verified-good pins re-derive the m-EGC-1 runner fix, the
//! n-EGC-2 mandatory-offset surfaces and the n-EGC-3 caller binding at
//! source and serial level, and audit that the m-EGC-2 crossing
//! deferral is honestly disclosed (union shape held, no side picked).
//! `defect_n_cegd1_impl_pins_bind_mutable_stage_default` asserts the
//! FIXED shape of the one residual finding and stays red on this head
//! until a corrective lands.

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
    const SIDECAR: &str = "kernel/logs/solo-integration/rev2-corr-echo-gate-defaults.cmd.txt";
    const SUBJECT_PIN: &str = "kernel/tests/r01a-host/src/r_corr_echo_gate_defaults.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV2-CORR-ECHO-GATE-DEFAULTS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";

    /// Success-asserting `verify-echo-readback.py` subprocess calls in a
    /// pin file: each `.arg(` line naming the script — literal path, or
    /// the VERIFY/VERIFIER const the file binds to it — through
    /// `.output()`. Refusal probes (post-call assert is
    /// `!status.success()`) are excluded: a flagless call there is the
    /// intentional fail-closed probe, not a readback assertion.
    fn verifier_cli_calls(src: &str) -> Vec<String> {
        let mut calls = Vec::new();
        for (pos, _) in src.match_indices(".arg(") {
            let eol = src[pos..].find('\n').map(|e| pos + e).unwrap_or(src.len());
            let argline = &src[pos..eol];
            if !(argline.contains("tools/verify-echo-readback.py")
                || argline.contains("VERIFIER")
                || argline.contains("VERIFY"))
            {
                continue;
            }
            let end = src[pos..]
                .find(".output()")
                .map(|e| pos + e + ".output()".len())
                .unwrap_or(src.len());
            let after = &src[end..(end + 400).min(src.len())];
            let refusal = after
                .find("status.success()")
                .and_then(|sp| {
                    after[..sp]
                        .rfind("assert!")
                        .map(|a| after[a + 7..sp].to_string())
                })
                .map(|t| {
                    t.trim_start_matches(|c: char| c == '(' || c.is_whitespace())
                        .starts_with('!')
                })
                .unwrap_or(false);
            if !refusal {
                calls.push(src[pos..end].to_string());
            }
        }
        calls
    }

    /// m-EGC-1 closure re-derived on the runner surface: every
    /// `python3 tools/verify-echo-readback.py` invocation names
    /// `--stage` AND `--from-offset` explicitly, the offset is still
    /// sampled once before the first injection, and no stage name
    /// drifted between the runner's machine and the verifier's
    /// choices.
    #[test]
    fn runner_verify_calls_explicit_stage_and_offset() {
        let runner = read_anchor(RUNNER);
        let calls: Vec<&str> = runner
            .lines()
            .filter(|line| line.contains("python3 tools/verify-echo-readback.py"))
            .collect();
        assert_eq!(calls.len(), 12, "runner verify call census drifted");
        for line in &calls {
            assert!(
                line.contains("--stage"),
                "runner verify call lost --stage: {line}"
            );
            assert!(
                line.contains("--from-offset"),
                "runner verify call lost --from-offset: {line}"
            );
        }
        assert_eq!(
            calls
                .iter()
                .filter(|line| line.contains("--stage envp-recover"))
                .count(),
            3,
            "envp-recover claim/final legs drifted"
        );
        let verifier = read_anchor(VERIFY);
        for stage in [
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
        ] {
            assert!(
                runner.contains(&format!("--stage {stage}")),
                "runner lost --stage {stage}"
            );
            assert!(
                verifier.contains(&format!("\"{stage}\"")),
                "verifier lost choice {stage}"
            );
        }
        let off_pos = runner
            .find("echo_injection_offset=\"$(wc -c < \"$log_path\"")
            .expect("offset sample absent");
        let inj_pos = runner
            .find("printf 'export ECHO_V=lit\\n' >&8")
            .expect("export injection absent");
        assert!(off_pos < inj_pos, "offset sampled after first injection");
    }

    /// n-EGC-2 closure re-derived on both tool surfaces: the signature
    /// takes `from_offset` required-positional, argparse requires
    /// `--from-offset`, the mid-line straddle binding is disclosed in
    /// the body, and both offsetless call shapes fail closed live —
    /// CLI at argparse, 2-arg `verify()` at TypeError.
    #[test]
    fn mandatory_offset_surface_fails_closed() {
        let verifier = read_anchor(VERIFY);
        for needle in [
            "def verify(serial: bytes, stage: str, from_offset: int)",
            "\"--from-offset\", type=int, required=True",
            "first_line = serial[:from_offset].count(b\"\\n\")",
        ] {
            assert!(verifier.contains(needle), "verifier lost {needle}");
        }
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
    }

    /// Evidence re-verified at byte level: all three committed serials
    /// pass this surface's verifier at the sidecar-recorded offsets,
    /// each serial's sha256 is bound in its lane sidecar, and a
    /// truncated prefix must reject rather than pass on a stale chain.
    #[test]
    fn committed_serials_reverified_at_recorded_offsets() {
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
            assert!(stdout.contains(want), "{serial} verdict lost {want}");
            let digest = Command::new("sha256sum")
                .arg(repo_root().join(serial))
                .output()
                .expect("serial digest");
            assert!(digest.status.success());
            let hash = String::from_utf8_lossy(&digest.stdout);
            let sidecar = read_anchor(&format!(
                "kernel/logs/solo-integration/{}.cmd.txt",
                serial
                    .rsplit('/')
                    .next()
                    .unwrap()
                    .trim_end_matches(".serial.log")
            ));
            assert!(
                sidecar.contains(&hash[..64]),
                "{serial} sha256 not bound in its lane sidecar"
            );
        }
        for serial in [SERIAL_R1, SERIAL_ENVP, SERIAL_BOUNDS] {
            let bytes = read_anchor(serial);
            let cut = &bytes[..bytes.len() / 2];
            let tmp = std::env::temp_dir().join(format!("cegd-trunc-{}.log", cut.len()));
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

    /// n-EGC-3 at the Python surface: the fixture suite stays green and
    /// every `verifier.verify(` call carries the offset argument under
    /// the mandatory signature.
    #[test]
    fn fixture_suite_green_and_fully_offset_bound() {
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
        let offsetless = fixtures
            .lines()
            .filter(|l| l.contains("verifier.verify("))
            .filter(|l| !l.contains(", 0)") && !l.contains(", offset)") && !l.contains("len("))
            .count();
        assert_eq!(
            offsetless, 0,
            "{offsetless} fixture calls lack the offset arg"
        );
    }

    /// m-EGC-2 deferral audited for honesty: the lane discloses itself
    /// as pre-convergence, the verifier holds the review-prescribed
    /// union shape on its own (`required=True` + all ten stage choices
    /// + `envp-recover` default), the review-stack tip is not an
    /// ancestor of this head, and the ledger keeps the impl-side prose
    /// (a theirs-pick would have swapped "anywhere in the capture" for
    /// the review stack's rewrite). The row must not claim m-EGC-2.
    #[test]
    fn crossing_deferral_honest_no_side_picked() {
        let subject = read_anchor(SUBJECT_PIN);
        assert!(
            subject.contains("pre-convergence"),
            "subject pin dropped the pre-convergence disclosure"
        );
        let verifier = read_anchor(VERIFY);
        for needle in [
            "\"--from-offset\", type=int, required=True",
            "default=\"envp-recover\"",
        ] {
            assert!(verifier.contains(needle), "union shape lost {needle}");
        }
        for stage in [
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
        ] {
            assert!(
                verifier.contains(&format!("\"{stage}\"")),
                "union shape lost choice {stage}"
            );
        }
        let merged = Command::new("git")
            .args([
                "-C",
                &repo_root().to_string_lossy(),
                "merge-base",
                "--is-ancestor",
                "f5d2af51f0d30fddfcbd24d0ac19a3be08172a41",
                "HEAD",
            ])
            .output()
            .expect("merge-base probe");
        assert!(
            !merged.status.success(),
            "review-stack tip merged — the deferral claim is false"
        );
        let ledger = read_anchor(TRACKER);
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| echo-readback-r1 |"))
            .expect("echo-readback-r1 row");
        assert!(
            impl_row.contains("anywhere in the capture"),
            "impl-side row prose replaced pre-convergence — a side was picked"
        );
        assert!(
            !impl_row.contains("anywhere after the bound echo"),
            "review-side row prose present — a theirs-pick was smuggled"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-echo-gate-defaults |"))
            .expect("subject row");
        assert!(
            own_row.contains("pre-convergence"),
            "subject ledger row dropped the pre-convergence disclosure"
        );
        assert!(
            !own_row.contains("m-EGC-2"),
            "subject row claims m-EGC-2 — deferred findings stay unclaimed"
        );
    }

    /// n-CEGD-1 (expected-red): the corrective made the offset
    /// mandatory everywhere but re-audited the pin surface for
    /// `--from-offset` only — two success-asserting verifier calls in
    /// `r_echo_bounds.rs` still carry no `--stage` and therefore bind
    /// the mutable `envp-recover` default (the m-EGC-1 hazard class on
    /// the pin surface: a future default drift silently weakens the
    /// bounds serial's asserted scope while the call still exits 0).
    /// Fixed shape: every such call names its stage.
    #[test]
    fn defect_n_cegd1_impl_pins_bind_mutable_stage_default() {
        for f in [
            "r_echo_bounds.rs",
            "r_echo_envp_argc0.rs",
            "r_echo_readback_r1.rs",
            "r_post_wavec_corr2_runner.rs",
            "r_tcg_echo_readback.rs",
            "r_corr_echo_gate_defaults.rs",
            "r_rev_echo_gate_chain.rs",
        ] {
            let src = read_anchor(&format!("{SRC}/{f}"));
            let calls = verifier_cli_calls(&src);
            for call in &calls {
                assert!(
                    call.contains("--stage"),
                    "{f} asserts a verifier pass while binding the mutable --stage default"
                );
            }
        }
        let src = read_anchor(&format!("{SRC}/r_echo_bounds.rs"));
        assert!(
            verifier_cli_calls(&src).len() >= 2,
            "r_echo_bounds verifier calls no longer enumerable — audit went vacuous"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev2_corr_echo_gate_defaults\","));
        assert!(lib.contains("\"| rev2-corr-echo-gate-defaults |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev2_corr_echo_gate_defaults;" || successor_admits(last_mod)
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev2-corr-echo-gate-defaults |") || successor_admits(last_row)
        );
        assert!(successor_admits("pub mod r_rev2_corr_echo_gate_defaults;"));
        assert!(successor_admits("| rev2-corr-echo-gate-defaults |"));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev2-corr-echo-gate-defaults |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"));
        assert!(read_anchor(REVIEW_DOC).contains("SOUND"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev2/corr-echo-gate-defaults", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev2_corr_echo_gate_defaults::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
