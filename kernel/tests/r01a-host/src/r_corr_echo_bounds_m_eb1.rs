//! Corrective pins closing the rev/echo-bounds findings m-EB1-1,
//! n-EB1-2 and n-EB1-3 on the claimed-COM1 echo gate.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/echo-bounds.serial.log";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/echo-bounds.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-echo-bounds-m-eb1.cmd.txt";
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

    /// The three fixes the rev/echo-bounds review pinned expected-red:
    /// the envp-over child-free probe tolerates the glued prompt, the
    /// typed refusal is bound to the command's own window, and the lane
    /// sidecar records the verbatim host-suite tail.
    #[test]
    fn eb1_fixes_are_load_bearing() {
        let verifier = read_anchor(VERIFY);
        // m-EB1-1: the child-free probe searches the glued ACK form,
        // same glue tolerance as the recovery leg's ACK/wait.
        assert!(
            verifier.contains("(?:veridian> )?spawned echo pid=[0-9]+ state=live"),
            "over_ack must match a prompt-glued spawned ACK"
        );
        // n-EB1-2: the window edge is computed from the command echo,
        // not from the refusal — a post-window refusal is stale.
        assert!(
            verifier.contains("over_refuse > next_prompt"),
            "over refusal must be bound to the command window"
        );
        // n-EB1-3: the lane sidecar records the verbatim counts.
        let sidecar = read_anchor(LANE_SIDECAR);
        let gates = sidecar
            .lines()
            .find(|line| line.starts_with("GATES:"))
            .expect("sidecar GATES line");
        assert!(gates.contains("6843 passed"));
        assert!(!gates.contains("host suite pending"));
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

    /// The review's defect repros must now be rejected by the verifier
    /// itself: a glued ACK in the over window is a smuggled clip, and a
    /// refusal landing past the window edge does not satisfy the leg.
    #[test]
    fn defect_repros_now_rejected() {
        let glued_ack = SESSION.replace(
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
            "veridian> spawned echo pid=16 state=live\r\nrun: envp exceeds the contract bounds (8 entries, 32 bytes each)",
        );
        assert!(
            rejected(&glued_ack, "envp-recover"),
            "glued ACK in the envp-over window must fail as a smuggled clip"
        );
        let late_refuse = SESSION.replace(
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
            "veridian> \r\nrun: envp exceeds the contract bounds (8 entries, 32 bytes each)",
        );
        assert!(
            rejected(&late_refuse, "envp-recover"),
            "a refusal after the command window must not satisfy envp-over"
        );
        // The honest wire still verifies end to end.
        assert!(!rejected(SESSION, "envp-recover"), "honest session must pass");
    }

    /// Lane bookkeeping: END ledger row, sidecar fields, lib.rs
    /// admissions, census re-aim, and the committed serial still
    /// re-verifies at the recorded offset.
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
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(row.starts_with("| corr-echo-bounds-m-eb1 |") || successor_admits(row));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_echo_bounds_m_eb1\","));
        assert!(lib.contains("\"| corr-echo-bounds-m-eb1 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_corr_echo_bounds_m_eb1;" || successor_admits(last_mod));
        assert!(successor_admits("pub mod r_corr_echo_bounds_m_eb1;"));
        assert!(successor_admits("| corr-echo-bounds-m-eb1 |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/echo-bounds-m-eb1", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 440 /* Re-aim (rev2-corr-echo-bounds-m-eb1): +1 END row */, "TRACK-U row census drifted");
    }
}
