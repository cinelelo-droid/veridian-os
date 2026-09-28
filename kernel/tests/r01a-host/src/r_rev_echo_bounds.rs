//! Independent review pins for the echo-bounds extension of the claimed-COM1 gate.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/echo-bounds.serial.log";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/echo-bounds.cmd.txt";
    const REPORT: &str = "docs/reviews/REVIEW-ECHO-BOUNDS-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-echo-bounds.cmd.txt";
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
            .arg("import runpy,sys; verify=runpy.run_path(sys.argv[1])['verify']; ok,reason=verify(sys.argv[2].encode(),sys.argv[3]); print(reason); sys.exit(1 if ok else 0)")
            .arg(path)
            .arg(wire)
            .arg(stage)
            .output()
            .expect("python3 verifier fixture");
        assert!(
            output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.status.success()
    }

    #[test]
    fn defect_echo_bounds_over_glued_ack_smuggle() {
        // m-EB1-1: the double-injected leg glues the belated prompt onto the
        // second command's first output line; a clipped spawn whose ACK leads
        // the output pair is invisible to the bare over_ack pattern.
        let wire = SESSION.replace(
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
            "veridian> spawned echo pid=16 state=live\r\nrun: envp exceeds the contract bounds (8 entries, 32 bytes each)",
        );
        assert!(
            rejected(&wire, "envp-recover"),
            "glued ACK in the envp-over window must fail as a smuggled clip"
        );
    }

    #[test]
    fn defect_echo_bounds_over_refusal_window_bound() {
        // n-EB1-2: over_refuse is not window-bound; a refusal landing after
        // an intermediate prompt still satisfies the envp-over leg.
        let wire = SESSION.replace(
            "veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
            "veridian> \r\nrun: envp exceeds the contract bounds (8 entries, 32 bytes each)",
        );
        assert!(
            rejected(&wire, "envp-recover"),
            "a refusal after the command window must not satisfy envp-over"
        );
    }

    #[test]
    fn defect_echo_bounds_sidecar_gate_tail() {
        // n-EB1-3: sibling sidecars record the verbatim host-suite tail; the
        // lane sidecar defers to the lane PR gates instead.
        let sidecar = read_anchor(LANE_SIDECAR);
        let gates = sidecar
            .lines()
            .find(|line| line.starts_with("GATES:"))
            .expect("sidecar GATES line");
        assert!(
            gates.contains("passed"),
            "sidecar must record the verbatim host-suite counts"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let serial = read_anchor(SERIAL).replace("\r\n", "\n");
        assert!(serial.contains("run: argv exceeds the contract bounds (8 entries, 32 bytes each)"));
        assert!(serial.contains("veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)"));
        assert!(serial.contains("spawned echo pid=14 state=live\nwait pid=14 exited code=32"));
        assert!(serial.contains("veridian> spawned echo pid=15 state=live\nwait pid=15 exited code=1"));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_echo_bounds\","));
        assert!(lib.contains("\"| rev-echo-bounds |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_echo_bounds;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| rev-echo-bounds |") || successor_admits(last_row));
        assert!(successor_admits("pub mod r_rev_echo_bounds;"));
        assert!(successor_admits("| rev-echo-bounds |"));
        assert!(read_anchor(REPORT).contains("REVISE"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/echo-bounds", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 440 /* Re-aim (rev2-corr-echo-bounds-m-eb1): +1 END row */, "TRACK-U row census drifted"); // Re-aim (corr-echo-bounds-m-eb1): -> 439.
    }
}
