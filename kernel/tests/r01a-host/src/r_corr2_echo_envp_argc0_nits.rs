//! Corrective pins closing the rev2/corr-echo-envp-argc0-nits
//! findings m-RCEN-1..3 and n-RCEN-4 on the bare-flood gate leg.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const FIXTURES: &str = "tools/test-verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/corr-echo-envp-argc0-nits.serial.log";
    const SUBJECT_SIDECAR: &str =
        "kernel/logs/solo-integration/corr-echo-envp-argc0-nits.cmd.txt";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/corr2-echo-envp-argc0-nits.cmd.txt";
    const DOCSPEC: &str = "docs/tracku/ECHO-ENVP-ARGC0.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SUCC_TABLE: &str = "kernel/tests/r01a-host/src/r_succ_table_corr.rs";
    const AUDIT2: &str = "kernel/tests/r01a-host/src/r_audit_merge2.rs";

    /// Runs `verify(wire, stage, offset)` on the committed verifier;
    /// true when the wire is rejected.
    fn rejected(wire: &str, stage: &str, offset: usize) -> bool {
        let output = Command::new("python3")
            .arg("-c")
            .arg("import runpy,sys; verify=runpy.run_path(sys.argv[1])['verify']; ok,reason=verify(sys.argv[2].encode(),sys.argv[3],int(sys.argv[4])); print(reason); sys.exit(1 if ok else 0)")
            .arg(repo_root().join(VERIFY))
            .arg(wire)
            .arg(stage)
            .arg(offset.to_string())
            .output()
            .expect("verifier spawn");
        output.status.success()
    }

    /// A canonical wire carrying every leg through bare-flood.
    const SESSION: &str = concat!(
        "[uart] claimed by 17\r\n",
        "veridian> export ECHO_V=lit\r\n",
        "veridian> run echo a b\r\n",
        "spawned echo pid=8 state=live\r\n",
        "wait pid=8 exited code=3\r\n",
        "veridian> run echo\r\n",
        "spawned echo pid=9 state=live\r\n",
        "wait pid=9 exited code=1\r\n",
        "veridian> run echo --envp ECHO_V=lit\r\n",
        "spawned echo pid=10 state=live\r\n",
        "wait pid=10 exited code=30\r\n",
        "veridian> run echo --envp ECHO_V=zzz\r\n",
        "spawned echo pid=11 state=live\r\n",
        "wait pid=11 exited code=31\r\n",
        "veridian> run --bare echo\r\n",
        "spawned echo pid=12 state=live\r\n",
        "wait pid=12 exited code=9\r\n",
        "veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\n",
        "run --bare echo\r\n",
        "spawned echo pid=13 state=live\r\n",
        "wait pid=13 exited code=9\r\n",
        "veridian> ",
    );

    /// The three m- fixes the rev2 review pinned expected-red: `seen`
    //  binds the bare0 pid, the flood ACK is window-bound to the
    //  command's output region, and the flood premise is attested —
    //  plus the n-RCEN-4 doc/census prose repair.
    #[test]
    fn rcen_fixes_are_load_bearing() {
        let verifier = read_anchor(VERIFY);
        for needle in [
            "seen.add(fifth_pid)",
            "if sixth_pid in seen:",
            "envp flood output shows a refusal",
            "flooded bare RUN spawn ACK outside the command window",
            "region_end",
        ] {
            assert!(
                verifier.contains(needle),
                "verifier missing {needle}"
            );
        }
        // Fixtures gained the m-RCEN-2/3 mutants.
        let fixtures = read_anchor(FIXTURES);
        for needle in ["variable table full", "veridian> run --bare echo"] {
            assert!(fixtures.contains(needle), "fixtures missing {needle}");
        }
        // n-RCEN-4: the doc and the census prose are re-aimed.
        let doc = read_anchor(DOCSPEC);
        assert!(doc.contains("| bare-flood"));
        assert!(doc.contains("extends from 3 to 7 legs"));
        assert!(!doc.contains("distinct from the previous leg's PID"));
        let succ = read_anchor(SUCC_TABLE);
        assert!(succ.contains("fn disjunct_census_is_18"));
        assert!(!succ.contains("17 sanctioned"));
        let audit2 = read_anchor(AUDIT2);
        assert!(!audit2.contains("disjunct census drifted from 17"));
    }

    /// The rev2 defect repros must now be rejected: adjacent-leg pid
    /// reuse at the flood leg, an ACK borrowed beyond the bare prompt,
    /// and a refused flood's leftover output.
    #[test]
    fn defect_repros_now_rejected() {
        let adjacent_reuse = SESSION
            .replace("spawned echo pid=13", "spawned echo pid=12")
            .replace("wait pid=13 exited code=9", "wait pid=12 exited code=9");
        assert!(
            rejected(&adjacent_reuse, "bare-flood", 0),
            "flood leg must reject adjacent-leg pid reuse"
        );
        let swapped_ack = SESSION.replace(
            "run --bare echo\r\nspawned echo pid=13 state=live\r\nwait pid=13 exited code=9\r\nveridian> ",
            "run --bare echo\r\nveridian> \r\nveridian> run --bare echo\r\nveridian> spawned echo pid=13 state=live\r\nwait pid=13 exited code=9\r\nveridian> ",
        );
        assert!(
            rejected(&swapped_ack, "bare-flood", 0),
            "flood leg must not borrow a later run's ACK beyond the bare prompt"
        );
        let refused_flood = SESSION.replace(
            "veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\nrun --bare echo\r\n",
            "veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\nexport: variable table full (16 vars)\r\nexport: variable table full (16 vars)\r\nrun --bare echo\r\n",
        );
        assert!(
            rejected(&refused_flood, "bare-flood", 0),
            "flood stage must reject a refused flood premise"
        );
        assert!(!rejected(SESSION, "bare-flood", 0), "canonical wire rejected");
    }

    /// Lane bookkeeping: END ledger row, sidecar fields, lib.rs
    /// admissions, census re-aim, and the committed serial still
    /// re-verifies at the recorded offset and digest.
    #[test]
    fn evidence_and_bookkeeping() {
        let subject_sidecar = read_anchor(SUBJECT_SIDECAR);
        let offset = subject_sidecar
            .lines()
            .find_map(|line| line.strip_prefix("TCG_INJECTION_OFFSET_RAW: "))
            .expect("subject sidecar injection offset")
            .trim();
        let serial_path = repo_root().join(SERIAL);
        let bound = Command::new("python3")
            .arg(repo_root().join(VERIFY))
            .arg(&serial_path)
            .args(["--from-offset", offset])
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
        assert!(row.starts_with("| corr2-echo-envp-argc0-nits |") || successor_admits(row));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr2_echo_envp_argc0_nits\","));
        assert!(lib.contains("\"| corr2-echo-envp-argc0-nits |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_corr2_echo_envp_argc0_nits;" || successor_admits(last_mod));
        assert!(successor_admits("pub mod r_corr2_echo_envp_argc0_nits;"));
        assert!(successor_admits("| corr2-echo-envp-argc0-nits |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr2/echo-envp-argc0-nits-rev2", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 440 /* Re-aim (corr2-echo-envp-argc0-nits): +1 END row */, "TRACK-U row census drifted");
    }
}
