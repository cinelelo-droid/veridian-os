//! Hostile re-review pins for the corr/echo-bounds-m-eb1 corrective
//! (stacked on rev/echo-bounds, head 15e756ec). Verdict REVISE —
//! 0c/0M/1m/1n. The envp-over child-free probe still bounds the ACK
//! scan by the belated prompt instead of the command's output region
//! (m-EB1-1 class persists on the two orderings the fixture never
//! exercised), and the per-leg pid-freshness binds are adjacent-only.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/echo-bounds.serial.log";
    const SUBJECT_SIDECAR: &str =
        "kernel/logs/solo-integration/corr-echo-bounds-m-eb1.cmd.txt";
    const REPORT: &str = "docs/tracku/REV2-CORR-ECHO-BOUNDS-M-EB1.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/rev2-corr-echo-bounds-m-eb1.cmd.txt";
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

    /// m-REV2-EB1-1: the m-EB1-1 fix tolerates the glued prefix on the
    /// ACK pattern but keeps `over_ack < next_prompt` as the child-free
    /// probe — the belated prompt marks the command's FIRST output
    /// line, not the end of its output region. A smuggled child whose
    /// ACK lands at or after the glued line still escapes on both
    /// remaining orderings: a bare `spawned echo` following the glued
    /// refusal (the wire-consistent clip shape — refusal printed, child
    /// spawned anyway), and a glued `veridian> spawned echo` preceded
    /// by the bare refusal (the ACK itself carries next_prompt). Both
    /// pass `--stage envp-over` AND the default envp-recover stage, so
    /// the runner's staged gate is just as blind as the final verdict.
    #[test]
    fn defect_rev2_eb1_over_post_prompt_child_escape() {
        let post_prompt_child = SESSION.replace(
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\nspawned echo pid=16 state=live\r\nwait pid=16 exited code=30",
        );
        assert!(
            rejected(&post_prompt_child, "envp-over"),
            "a bare ACK after the glued refusal is a clip+spawn — envp-over must fail"
        );
        assert!(
            rejected(&post_prompt_child, "envp-recover"),
            "a bare ACK after the glued refusal is a clip+spawn — envp-recover must fail"
        );
        let prompt_bearing_ack = SESSION.replace(
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
            "run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\nveridian> spawned echo pid=16 state=live\r\nwait pid=16 exited code=30",
        );
        assert!(
            rejected(&prompt_bearing_ack, "envp-over"),
            "a glued ACK carrying next_prompt is still a clip+spawn — envp-over must fail"
        );
        assert!(
            rejected(&prompt_bearing_ack, "envp-recover"),
            "a glued ACK carrying next_prompt is still a clip+spawn — envp-recover must fail"
        );
        // The honest wire still verifies end to end.
        assert!(!rejected(SESSION, "envp-recover"), "honest session must pass");
    }

    /// n-REV2-EB1-2: the per-leg pid-freshness binds compare each new
    /// pid against the immediately preceding leg only
    /// (`seventh_pid == sixth_pid` etc.), so a recovery ACK replaying
    /// any earlier leg's pid — a stale-transcript splice two or more
    /// legs back — satisfies the full default stage. The leg's claim
    /// is a fresh pid, not a pid merely different from its neighbour's.
    #[test]
    fn defect_rev2_eb1_nonadjacent_pid_replay() {
        let replayed_pid = SESSION.replace(
            "veridian> spawned echo pid=15 state=live\r\nwait pid=15 exited code=1",
            "veridian> spawned echo pid=9 state=live\r\nwait pid=9 exited code=1",
        );
        assert!(
            rejected(&replayed_pid, "envp-recover"),
            "recovery must reject an ACK replaying an earlier leg's pid"
        );
        assert!(!rejected(SESSION, "envp-recover"), "honest session must pass");
    }

    /// Lane bookkeeping: END ledger row, sidecar fields, lib.rs
    /// admissions, census re-aim, the subject sidecar still carrying
    /// the verbatim tail, and the committed serial still re-verifying
    /// at the recorded offset.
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
        let subject_sidecar = read_anchor(SUBJECT_SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/echo-bounds-m-eb1", "GATES:"] {
            assert!(subject_sidecar.contains(needle), "missing subject sidecar field {needle}");
        }
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            row.starts_with("| rev2-corr-echo-bounds-m-eb1 |") || successor_admits(row)
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev2_corr_echo_bounds_m_eb1\","));
        assert!(lib.contains("\"| rev2-corr-echo-bounds-m-eb1 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev2_corr_echo_bounds_m_eb1;"
                || successor_admits(last_mod)
        );
        assert!(successor_admits("pub mod r_rev2_corr_echo_bounds_m_eb1;"));
        assert!(successor_admits("| rev2-corr-echo-bounds-m-eb1 |"));
        assert!(read_anchor(REPORT).contains("REVISE"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev2/corr-echo-bounds-m-eb1", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            440 /* Re-aim (rev2-corr-echo-bounds-m-eb1): +1 END row */,
            "TRACK-U row census drifted"
        );
    }
}
