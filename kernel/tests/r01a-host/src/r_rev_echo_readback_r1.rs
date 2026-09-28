//! Independent review pins for the `echo-readback-r1` corrective lane
//! (docs/reviews/REVIEW-ECHO-READBACK-R1-1.md, verdict SOUND — 0c/0M/0m/3n).
//! Verified-good pins re-derive the mechanism at source and evidence level;
//! each `defect_n_err1_*` pin asserts the FIXED shape of an open n-finding
//! and stays red until that fix lands.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const SERIAL: &str = "kernel/logs/solo-integration/echo-readback-r1.serial.log";
    const LANESIDE: &str = "kernel/logs/solo-integration/echo-readback-r1.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-echo-readback-r1.cmd.txt";
    const REPORT: &str = "docs/reviews/REVIEW-ECHO-READBACK-R1-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHELL: &str = "shell/src/main.rs";

    const SESSION: &str = concat!(
        "[uart] claimed by 17\r\n",
        "veridian> export ECHO_V=lit\r\n",
        "veridian> run echo a b\r\n",
        "spawned echo pid=8 state=live\r\n",
        "wait pid=8 exited code=3\r\n",
        "veridian> run echo\r\n",
        "spawned echo pid=9 state=live\r\n",
        "wait pid=9 exited code=1\r\n",
    );

    /// Runs `verify(wire, stage, offset)` on the committed verifier; true
    /// when the wire is rejected at that offset.
    fn rejected(wire: &str, stage: &str, offset: usize) -> bool {
        let path = repo_root().join(VERIFY);
        let output = Command::new("python3")
            .arg("-c")
            .arg("import runpy,sys; verify=runpy.run_path(sys.argv[1])['verify']; ok,reason=verify(sys.argv[2].encode(),sys.argv[3],int(sys.argv[4])); print(reason); sys.exit(1 if ok else 0)")
            .arg(path)
            .arg(wire)
            .arg(stage)
            .arg(offset.to_string())
            .output()
            .expect("python3 verifier probe");
        assert!(
            output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.status.success()
    }

    /// M-TER1-1 / m-TER1-2 re-derivation: the post-fix mechanism lines and
    /// the runner's offset plumbing are present and load-bearing.
    #[test]
    fn corrective_mechanism_present() {
        let verifier = read_anchor(VERIFY);
        for needle in [
            "if from_offset < 0 or from_offset > len(serial):",
            "first_line = serial[:from_offset].count(b\"\\n\")",
            "next_line(rb\"\\[uart\\] claimed by [0-9]+\", claim + 1)",
            "\"multiple COM1 claims in captured serial\"",
            "next_line(rb\"veridian> export ECHO_V=lit\", max(claim + 1, first_line))",
            "later_export, _ = next_line(rb\"veridian> export ECHO_V=lit\", export + 1)",
            "\"export command echo is not unique to the current injection\"",
            "line.startswith((b\"export:\", b\"usage: export\"))",
            "\"export refused by shell\"",
            "rb\"wait pid=\" + first_pid + rb\" exited code=3\"",
            "if first_pid == second_pid:",
            "rb\"wait pid=\" + second_pid + rb\" exited code=1\"",
        ] {
            assert!(verifier.contains(needle), "verifier lost {needle}");
        }
        let runner = read_anchor(RUNNER);
        for needle in [
            "echo_injection_offset=\"$(wc -c < \"$log_path\" | tr -d ' ')\"",
            "printf 'export ECHO_V=lit\\n' >&8",
            "\"$log_path\" --from-offset \"$echo_injection_offset\" --stage export --quiet",
            "\"$log_path\" --from-offset \"$echo_injection_offset\" --stage args --quiet",
            "\"$log_path\" --from-offset \"$echo_injection_offset\" --quiet",
            ": > \"$log_path\"",
        ] {
            assert!(runner.contains(needle), "runner lost {needle}");
        }
        // The runner injects export exactly once: probe retries only ever
        // re-send ls/ps/run bye 7/run nosuchprobe.
        let export_injections = runner.matches("export ECHO_V=lit\\n' >&8").count();
        assert_eq!(export_injections, 1, "export injected more than once");
    }

    /// The shell refusal alphabet is fully covered by the verifier's two
    /// column-0 prefixes: every `u19_assign`/`cmd_export` refusal emits
    /// `export: <class>` or `usage: export <name=val>`.
    #[test]
    fn refusal_alphabet_fully_covered() {
        let shell = read_anchor(SHELL);
        for needle in [
            "u19_assign(con, \"export\"",
            "malformed name",
            "name exceeds the 24-byte bound",
            "value exceeds the 64-byte bound",
            "bad byte",
            "variable table full (16 vars)",
            "usage: export <name=val>",
        ] {
            assert!(shell.contains(needle), "shell lost refusal class {needle}");
        }
        let verifier = read_anchor(VERIFY);
        assert!(verifier.contains("line.startswith((b\"export:\", b\"usage: export\"))"));
    }

    /// Adversarial probes on the committed verifier: stale/multisession
    /// shapes that must stay rejected.
    #[test]
    fn stale_and_multisession_shapes_rejected() {
        // m-TER1-2: completed session + unanswered later injection.
        let wire = format!("{SESSION}veridian> export ECHO_V=lit\r\n");
        assert!(
            rejected(&wire, "bare", 0),
            "old session answered new export"
        );
        // M-TER1-1: refused export then valid runs.
        let refused = SESSION.replace(
            "veridian> run echo a b",
            "export: variable table full (16 vars)\r\nveridian> run echo a b",
        );
        assert!(rejected(&refused, "bare", 0), "refused export still passed");
        // Uniqueness alone: a second clean export echo (no refusal) fails.
        let reecho = SESSION.replace(
            "veridian> run echo a b",
            "veridian> export ECHO_V=lit\r\nveridian> run echo a b",
        );
        assert!(rejected(&reecho, "bare", 0), "second echo admitted");
        // Two claims anywhere in the capture fail closed.
        let two_claims = format!("{SESSION}[uart] claimed by 4\r\n");
        assert!(rejected(&two_claims, "bare", 0), "second claim admitted");
        // Two complete sessions at offset 0: the second export echo is a
        // post-bound occurrence -> rejected.
        let s2 = SESSION
            .replace("pid=8", "pid=18")
            .replace("pid=9", "pid=19")
            .replace("[uart] claimed by 17\r\n", "");
        let multi = format!("{SESSION}{s2}");
        assert!(rejected(&multi, "bare", 0), "second session echo admitted");
        // Out-of-order wait (pid8's wait after pid9's spawn) fails.
        let reordered = SESSION.replace("wait pid=8 exited code=3\r\n", "");
        let reordered = reordered.replace(
            "spawned echo pid=9",
            "wait pid=8 exited code=3\r\nspawned echo pid=9",
        );
        assert!(
            rejected(&reordered, "bare", 0),
            "out-of-order wait admitted"
        );
        // An unanswered injection at EOF fails even though a complete
        // prior session exists in-capture.
        assert!(
            rejected(SESSION, "bare", SESSION.len()),
            "EOF offset passed on stale bytes"
        );
    }

    /// The committed serial is the raw capture and re-verifies at the
    /// offset recorded in the lane sidecar.
    #[test]
    fn committed_serial_evidence_reverifies() {
        let sidecar = read_anchor(LANESIDE);
        let offset = sidecar
            .lines()
            .find_map(|line| line.strip_prefix("TCG_INJECTION_OFFSET_RAW: "))
            .expect("lane sidecar injection offset")
            .trim();
        let serial_path = repo_root().join(SERIAL);
        let bound = Command::new("python3")
            .arg(repo_root().join(VERIFY))
            .arg(&serial_path)
            .arg("--from-offset")
            .arg(offset)
            .output()
            .expect("offset-bound verifier");
        assert!(
            bound.status.success(),
            "committed serial must pass at the recorded offset: {}",
            String::from_utf8_lossy(&bound.stdout)
        );
        // Raw bytes: mixed endings survive (no CRLF normalization).
        let raw = std::fs::read(&serial_path).expect("serial unreadable");
        assert!(raw.windows(2).any(|w| w == b"\r\n"), "serial is CRLF-free");
        let digest = Command::new("sha256sum")
            .arg(&serial_path)
            .output()
            .expect("serial digest");
        let hash = String::from_utf8_lossy(&digest.stdout);
        assert!(
            sidecar.contains(&format!("TCG_SERIAL_SHA256: {}", &hash[..64])),
            "committed serial digest drifted from sidecar"
        );
        let text = String::from_utf8_lossy(&raw);
        assert_eq!(text.matches("[uart] claimed by").count(), 1);
        // The fixture suite is green on this verifier.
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

    /// n-ERR1-1 (expected-red): `verify(serial, stage)` still accepts
    /// `from_offset: int = 0` — the pre-fix staleness semantics remain
    /// reachable on any call that omits the flag. The deployed runner
    /// always passes it; the fix is to make the offset mandatory.
    #[test]
    fn defect_n_err1_1_offset_default_keeps_stale_semantics() {
        let verifier = read_anchor(VERIFY);
        assert!(
            !verifier.contains("from_offset: int = 0"),
            "verify() still defaults from_offset=0 (offset opt-in, not mandatory)"
        );
    }

    /// n-ERR1-2 (expected-red): an offset landing mid-line binds the
    /// straddled line — a stale `veridian> export ECHO_V=lit` containing
    /// the offset would be bound as current. Unreachable in deployment
    /// (single injection + single-claim + append order); the fix is to
    /// disclose the in-progress-line binding in the verifier.
    #[test]
    fn defect_n_err1_2_midline_straddle_undisclosed() {
        let verifier = read_anchor(VERIFY);
        assert!(
            verifier.contains("straddle"),
            "verifier does not disclose that a mid-line offset binds the in-progress line"
        );
    }

    /// n-ERR1-3 (expected-red): the lane prose claims a second
    /// `veridian> export ECHO_V=lit` is rejected "anywhere in the
    /// capture" — `later_export` scans only the post-bound region; the
    /// scope wording overstates the mechanism.
    #[test]
    fn defect_n_err1_3_uniqueness_scope_overstated() {
        let ledger = read_anchor(TRACKER);
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| echo-readback-r1 |"))
            .expect("lane row");
        assert!(
            !own_row.contains("anywhere in the capture"),
            "lane row still claims second-echo rejection 'anywhere in the capture'"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_echo_readback_r1\","));
        assert!(lib.contains("\"| rev-echo-readback-r1 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_echo_readback_r1;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| rev-echo-readback-r1 |") || successor_admits(last_row));
        assert!(successor_admits("pub mod r_rev_echo_readback_r1;"));
        assert!(successor_admits("| rev-echo-readback-r1 |"));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-echo-readback-r1 |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"));
        assert!(read_anchor(REPORT).contains("SOUND"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/echo-readback-r1", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 439, /* Re-aim (rev2-corr-bookkeeping-nits): +1 END row */ "TRACK-U row census drifted"); // Re-aim (corr-bookkeeping-nits): -> 438. // Re-aim (rev2-corr-bookkeeping-nits): -> 439.
    }
}
