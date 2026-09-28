//! corr/echo-envp-argc0-nits — corrective lane closing the five
//! n-findings of rev/echo-envp-argc0 (PR #9, session
//! devin-4aa6e1e0bf9146f8b6e7f2fd8a8ce222, verdict SOUND — 0c/0M/0m/5n).
//! Per the corrective convention the review's expected-red defect pins
//! must go green at the repaired truth:
//!
//!   n-EAA-1  lane doc `msg words 1..4` packed the RUN name into only 3
//!            of the 4 reserved words -> `1..5`.
//!   n-EAA-2  `run --bare` staged (and budget-refused) the exported
//!            envp table it never ships -> `if !bare` guard.
//!   n-EAA-3  PID distinctness was pairwise-adjacent only -> `seen`
//!            set, one entry per bound leg.
//!   n-EAA-4  census re-aim comments carried LoC deltas onto
//!            row-count cells -> per-cell accurate wording.
//!   n-EAA-5  PR #3 prose attributed wrong-envp delivery to the
//!            negative leg (it fails the positive leg) -> body fixed.
//!
//! Load-bearing testimony on top of the fixes: a `bare-flood` wire
//! stage attests that a flooded export table (9 exported marks > the
//! RUNV budget) still spawns `run --bare echo` to code=9 — the refusal
//! the old staging produced cannot hide in the committed evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const FIXTURES: &str = "tools/test-verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/corr-echo-envp-argc0-nits.serial.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-echo-envp-argc0-nits.cmd.txt";
    const DOCSPEC: &str = "docs/tracku/ECHO-ENVP-ARGC0.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHELL: &str = "shell/src/main.rs";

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
        // verify() ok=True -> exit 1; rejected -> exit 0.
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

    #[test]
    fn n_eaa_fixes_are_load_bearing() {
        // n-EAA-1: the doc now names the full 4-word name range.
        let doc = read_anchor(DOCSPEC);
        assert!(
            !doc.contains("msg words 1..4") && doc.contains("msg words 1..5"),
            "n-EAA-1: RUN name word range still misstates the contract"
        );

        // n-EAA-2: the bare arm skips envp staging entirely.
        let shell = read_anchor(SHELL);
        assert!(
            shell.contains("if !bare"),
            "n-EAA-2: bare arm still stages the envp table it never ships"
        );

        // n-EAA-3: distinctness is setwise — `in seen` on every leg,
        // plus the new bare-flood leg bound into the same set.
        let verifier = read_anchor(VERIFY);
        for needle in [
            "if second_pid in seen:",
            "if third_pid in seen:",
            "if fourth_pid in seen:",
            "if fifth_pid in seen:",
            "if sixth_pid in seen:",
            "\"bare-flood\"",
            "flooded bare RUN spawn ACK absent",
            "flooded bare RUN reused an earlier PID",
            "flooded bare RUN PID-bound code=9 absent",
            "envp flood command not echoed",
        ] {
            assert!(
                verifier.contains(needle),
                "n-EAA-3/bare-flood: verifier missing {needle}"
            );
        }

        // The runner carries the flood + bare leg and gates it at the
        // chain end (default stage is now bare-flood).
        let runner = read_anchor(RUNNER);
        for needle in [
            "echo_stage=\"bare-flood\"",
            "run --bare echo\\n' >&8",
            "export EN_V\\$v=x",
            "--stage bare0",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }

        // Fixtures cover the new stage and the setwise reuse repro.
        let fixtures = read_anchor(FIXTURES);
        for needle in ["\"bare-flood\"", "pid=13", "EN_V$v=x"] {
            assert!(fixtures.contains(needle), "fixtures missing {needle}");
        }
        let out = Command::new("python3")
            .arg(repo_root().join(FIXTURES))
            .output()
            .expect("fixture suite failed to spawn");
        assert!(
            out.status.success(),
            "fixture suite failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// The review's defect probes, re-run at the repaired verifier —
    /// each must now reject.
    #[test]
    fn defect_repros_still_rejected() {
        // n-EAA-3a: bare0 leg reuses the non-adjacent envp-pos pid.
        let reuse_pos = SESSION
            .replace("spawned echo pid=12", "spawned echo pid=10")
            .replace("wait pid=12 exited code=9", "wait pid=10 exited code=9");
        assert!(
            rejected(&reuse_pos, "bare0", 0),
            "verifier still accepts a non-adjacent pid reuse (bare0 leg)"
        );
        // n-EAA-3b: bare-flood leg reuses the non-adjacent args pid.
        let reuse_args = SESSION
            .replace("spawned echo pid=13", "spawned echo pid=8")
            .replace("wait pid=13 exited code=9", "wait pid=8 exited code=9");
        assert!(
            rejected(&reuse_args, "bare-flood", 0),
            "verifier still accepts a non-adjacent pid reuse (flood leg)"
        );
        // n-EAA-2: the old over-conservative staging refused the bare
        // arm under a flooded table — the wire shows a refusal instead
        // of a spawn ACK.
        let refused = SESSION.replace(
            "spawned echo pid=13 state=live\r\nwait pid=13 exited code=9",
            "run: envp exceeds the contract bounds (8 entries, 32 bytes each)",
        );
        assert!(
            rejected(&refused, "bare-flood", 0),
            "a flooded-table refusal of the bare arm still verifies"
        );
        // Sanities: the full chain still passes, and a missing flood
        // command echo is caught.
        assert!(!rejected(SESSION, "bare-flood", 0), "canonical wire rejected");
        let no_flood = SESSION.replace(
            "veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\n",
            "",
        );
        assert!(rejected(&no_flood, "bare-flood", 0), "absent flood echo accepted");
    }

    /// The committed serial re-verifies byte-for-byte at the recorded
    /// offset, and its sha256 matches the sidecar.
    #[test]
    fn committed_serial_evidence_reverifies() {
        let sidecar = read_anchor(SIDECAR);
        let offset = sidecar
            .lines()
            .find_map(|line| line.strip_prefix("TCG_INJECTION_OFFSET_RAW: "))
            .expect("lane sidecar injection offset")
            .trim();
        let serial_path = repo_root().join(SERIAL);
        let bound = Command::new("python3")
            .arg(repo_root().join(VERIFY))
            .arg(&serial_path)
            .args(["--from-offset", offset])
            .output()
            .expect("verifier run");
        assert!(
            bound.status.success(),
            "committed serial failed: {}",
            String::from_utf8_lossy(&bound.stdout)
        );
        // Legacy serials still verify at their own scope on the
        // extended verifier.
        for (legacy, args) in [
            ("kernel/logs/solo-integration/echo-envp-argc0.serial.log", vec!["--stage", "bare0", "--from-offset", "33543"]),
            ("kernel/logs/solo-integration/echo-readback-r1.serial.log", vec!["--stage", "bare", "--from-offset", "34041"]),
        ] {
            let out = Command::new("python3")
                .arg(repo_root().join(VERIFY))
                .arg(repo_root().join(legacy))
                .args(&args)
                .output()
                .expect("legacy verifier run");
            assert!(
                out.status.success(),
                "{legacy} failed: {}",
                String::from_utf8_lossy(&out.stdout)
            );
        }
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
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_echo_envp_argc0_nits\","));
        assert!(lib.contains("\"| corr-echo-envp-argc0-nits |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_echo_envp_argc0_nits;" || successor_admits(last_mod)
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| corr-echo-envp-argc0-nits |") || successor_admits(last_row)
        );
        assert!(successor_admits("pub mod r_corr_echo_envp_argc0_nits;"));
        assert!(successor_admits("| corr-echo-envp-argc0-nits |"));
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 439 /* Re-aim (rev2-corr-echo-envp-argc0-nits): -> 439 — +1 review row */, "TRACK-U row census drifted");

        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BRANCH: corr/echo-envp-argc0-nits",
            "BASE:",
            "SCOPE:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }
}
