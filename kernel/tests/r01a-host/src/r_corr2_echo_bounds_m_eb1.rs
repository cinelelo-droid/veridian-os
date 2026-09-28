//! Corrective pins closing the rev2/corr-echo-bounds-m-eb1 findings
//! m-REV2-EB1-1 and n-REV2-EB1-2 on the claimed-COM1 echo gate.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const FIXTURES: &str = "tools/test-verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/echo-bounds.serial.log";
    const REVIEW_SIDECAR: &str =
        "kernel/logs/solo-integration/rev2-corr-echo-bounds-m-eb1.cmd.txt";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/corr2-echo-bounds-m-eb1.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SESSION: &str = concat!(
        "[uart] claimed by 17\r\n",
        "veridian> export ECHO_V=lit\r\n",
        "veridian> run echo a b\r\n",
        "spawned echo pid=9 state=live\r\n",
        "wait pid=9 exited code=3\r\n",
        "veridian> run echo\r\n",
        "spawned echo pid=10 state=live\r\n",
        "wait pid=10 exited code=1\r\n",
        "veridian> run echo --envp ECHO_V=lit\r\n",
        "spawned echo pid=11 state=live\r\n",
        "wait pid=11 exited code=30\r\n",
        "veridian> run echo --envp ECHO_V=zzz\r\n",
        "spawned echo pid=12 state=live\r\n",
        "wait pid=12 exited code=31\r\n",
        "veridian> run --bare echo\r\n",
        "spawned echo pid=13 state=live\r\n",
        "wait pid=13 exited code=9\r\n",
        "veridian> run echo a b c d e f g h\r\n",
        "run: argv exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
        "veridian> run echo --envp\r\n",
        "spawned echo pid=14 state=live\r\n",
        "wait pid=14 exited code=32\r\n",
        "veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\n",
        "run echo\r\n",
        "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
        "veridian> for v in 1 2 3 4 5 6 7 8; do unset EN_V$v; done\r\n",
        "run echo\r\n",
        "veridian> spawned echo pid=15 state=live\r\n",
        "wait pid=15 exited code=1\r\n",
    );

    fn rejected(wire: &str, stage: &str) -> bool {
        let path = crate::source_pins::repo_root().join(VERIFY);
        let output = Command::new("python3")
            .arg("-c")
            .arg("import runpy,sys; verify=runpy.run_path(sys.argv[1])['verify']; ok,reason=verify(sys.argv[2].encode(),sys.argv[3],int(sys.argv[4])); print(reason); sys.exit(1 if ok else 0)")
            .arg(path)
            .arg(wire)
            .arg(stage)
            .arg("0")
            .output()
            .expect("python3 verifier fixture");
        assert!(
            output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.status.success()
    }

    /// The two fixes the rev2 review pinned expected-red: the envp-over
    /// child-free probe bounds by the next injected echo (the unset
    /// loop), not by the belated prompt, and per-leg pid freshness is
    /// setwise — every leg's pid must be fresh against ALL earlier
    /// legs, not only the adjacent one.
    #[test]
    fn rev2_fixes_are_load_bearing() {
        let verifier = read_anchor(VERIFY);
        // m-REV2-EB1-1: rec_for is bound BEFORE the child-free probe
        // and terminates the scan — an ACK anywhere in the command's
        // output region trips it.
        assert!(
            verifier.contains("over_ack < rec_for"),
            "child-free probe must bound by the next injected echo"
        );
        // n-REV2-EB1-2: setwise freshness on every leg.
        for needle in [
            "seen = {first_pid}",
            "if second_pid in seen:",
            "if third_pid in seen:",
            "if fourth_pid in seen:",
            "if fifth_pid in seen:",
            "if sixth_pid in seen:",
            "if seventh_pid in seen:",
        ] {
            assert!(
                verifier.contains(needle),
                "setwise pid freshness missing: {needle}"
            );
        }
        // Fixtures gained mutations for both escape orderings and the
        // non-adjacent replay.
        let fixtures = read_anchor(FIXTURES);
        assert!(fixtures.contains("test_envp_over_child_free_region_runs_to_next_injection"));
        assert!(fixtures.contains("test_pid_freshness_is_setwise_across_legs"));
    }

    /// The rev2 defect repros must now be rejected by the verifier
    /// itself: a bare ACK after the glued refusal, a prompt-glued ACK,
    /// and a non-adjacent pid replay at envp-recover.
    #[test]
    fn defect_repros_now_rejected() {
        let post_prompt_child = SESSION.replace(
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\nspawned echo pid=16 state=live\r\nwait pid=16 exited code=30",
        );
        for stage in ["envp-over", "envp-recover"] {
            assert!(
                rejected(&post_prompt_child, stage),
                "bare ACK after glued refusal must fail at {stage}"
            );
        }
        let prompt_bearing_ack = SESSION.replace(
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
            "run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\nveridian> spawned echo pid=16 state=live\r\nwait pid=16 exited code=30",
        );
        for stage in ["envp-over", "envp-recover"] {
            assert!(
                rejected(&prompt_bearing_ack, stage),
                "glued ACK carrying next_prompt must fail at {stage}"
            );
        }
        let replayed_pid = SESSION.replace(
            "veridian> spawned echo pid=15 state=live\r\nwait pid=15 exited code=1",
            "veridian> spawned echo pid=9 state=live\r\nwait pid=9 exited code=1",
        );
        assert!(
            rejected(&replayed_pid, "envp-recover"),
            "recovery must reject an ACK replaying an earlier leg's pid"
        );
        // The honest wire still verifies end to end.
        assert!(!rejected(SESSION, "envp-recover"), "honest session must pass");
    }

    /// Lane bookkeeping: END ledger row, sidecar fields, lib.rs
    /// admissions, census re-aim, the review sidecar intact, and the
    /// committed serial still re-verifies at the recorded offset.
    #[test]
    fn evidence_and_bookkeeping() {
        let bound = Command::new("python3")
            .arg(repo_root().join(VERIFY))
            .arg(repo_root().join(SERIAL))
            .arg("--from-offset")
            .arg("33116")
            .output()
            .expect("offset-bound verifier call");
        assert!(
            bound.status.success(),
            "{}",
            String::from_utf8_lossy(&bound.stdout)
        );
        let review_sidecar = read_anchor(REVIEW_SIDECAR);
        for needle in ["BASE:", "BRANCH: rev2/corr-echo-bounds-m-eb1", "GATES:"] {
            assert!(review_sidecar.contains(needle), "missing review sidecar field {needle}");
        }
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(row.starts_with("| corr2-echo-bounds-m-eb1 |") || successor_admits(row));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr2_echo_bounds_m_eb1\","));
        assert!(lib.contains("\"| corr2-echo-bounds-m-eb1 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_corr2_echo_bounds_m_eb1;" || successor_admits(last_mod));
        assert!(successor_admits("pub mod r_corr2_echo_bounds_m_eb1;"));
        assert!(successor_admits("| corr2-echo-bounds-m-eb1 |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr2/echo-bounds-m-eb1-rev2", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 441 /* Re-aim (corr2-echo-bounds-m-eb1): +1 END row */, "TRACK-U row census drifted");
    }
}
