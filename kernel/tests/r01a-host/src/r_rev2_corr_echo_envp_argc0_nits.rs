//! rev2/corr-echo-envp-argc0-nits — hostile independent review of
//! corrective lane `corr/echo-envp-argc0-nits` (PR #14 @ e0ff3b94,
//! stacked on rev/echo-envp-argc0 @0fb84004).  VERDICT: REVISE —
//! 0c/0M/3m/1n.
//!
//! The lane's five nit fixes land as claimed (doc `msg words 1..5`,
//! `if !bare` guard with correct borrow hoisting, setwise `in seen`
//! probes on legs 2..6, per-cell census relabels, PR #3 body fixed)
//! and the committed serial re-verifies byte-for-byte at the sidecar
//! offset — but the new load-bearing `bare-flood` stage admits three
//! classes of wire the stage exists to exclude, plus bookkeeping
//! drift:
//!
//!   m-RCEN-1  `seen` never gains `fifth_pid` — the flood leg's
//!             distinctness probe cannot see the bare0 leg's pid, so
//!             adjacent-leg recycle (bare0 -> flood, the likeliest
//!             reuse) verifies. The fixture's only flood-reuse mutant
//!             also flips the wait line, so the hole is invisible to
//!             the fixture suite.
//!   m-RCEN-2  the flood spawn ACK is searched unbounded to capture
//!             end (`next_line(.., flood2_cmd + 1)` with no
//!             `ack < next_prompt` window — every other leg bounds
//!             it). A flooded `run --bare` that produced nothing
//!             verifies on a LATER run's `spawned`/`wait` pair.
//!   m-RCEN-3  the flood premise is never wire-attested — refusal
//!             output between the `for` echo and the run echo is
//!             silently skipped (the export leg scans its own window
//!             for `export:`/`usage:` refusals; the flood leg has no
//!             equivalent), so the stage passes on a table that was
//!             never flooded — "9 marks > RUNV budget" is pinned
//!             nowhere on the wire.
//!   n-RCEN-4  documentation + census bookkeeping drift: the lane doc
//!             still claims a 6-leg chain, `--stage` default `bare0`,
//!             "distinct from the previous leg's PID" pairwise
//!             wording, and census `(rows 436, SHELL 17_230)`;
//!             `fn disjunct_census_is_17`, the "17 sanctioned
//!             END-successor disjuncts remain" doc and the
//!             "disjunct census drifted from 17" assert messages are
//!             all stale at the re-aimed 18.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const FIXTURES: &str = "tools/test-verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/corr-echo-envp-argc0-nits.serial.log";
    const SUBJECT_SIDECAR: &str =
        "kernel/logs/solo-integration/corr-echo-envp-argc0-nits.cmd.txt";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/rev2-corr-echo-envp-argc0-nits.cmd.txt";
    const DOCSPEC: &str = "docs/tracku/ECHO-ENVP-ARGC0.md";
    const VERDICT: &str = "docs/tracku/REV2-CORR-ECHO-ENVP-ARGC0-NITS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHELL: &str = "shell/src/main.rs";
    const AUDIT2: &str = "kernel/tests/r01a-host/src/r_audit_merge2.rs";
    const SUCC_TABLE: &str = "kernel/tests/r01a-host/src/r_succ_table_corr.rs";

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

    /// The five nits are closed as claimed — mechanism needles plus the
    /// lane's own defect-repro pins now green.
    #[test]
    fn subject_nit_fixes_hold() {
        // n-EAA-1: the doc now names the full 4-word name range.
        let doc = read_anchor(DOCSPEC);
        assert!(
            !doc.contains("msg words 1..4") && doc.contains("msg words 1..5"),
            "n-EAA-1 regressed: RUN name word range misstates the contract"
        );

        // n-EAA-2: the bare arm skips envp staging entirely — the guard
        // wraps staging AND the env_clipped refusal, and `spawn_run`
        // ships no envp.
        let shell = read_anchor(SHELL);
        for needle in ["if !bare", "spawn_run(ep, name)"] {
            assert!(
                shell.contains(needle),
                "n-EAA-2 regressed: shell missing {needle}"
            );
        }

        // n-EAA-3: `in seen` probes exist on every bound leg (the
        // m-RCEN-1 defect is that `seen` itself is incomplete).
        let verifier = read_anchor(VERIFY);
        for needle in [
            "if second_pid in seen:",
            "if third_pid in seen:",
            "if fourth_pid in seen:",
            "if fifth_pid in seen:",
            "if sixth_pid in seen:",
            "seen.add(second_pid)",
            "seen.add(third_pid)",
            "seen.add(fourth_pid)",
            "\"bare-flood\"",
            "envp flood command not echoed",
            "flooded bare RUN spawn ACK absent",
            "flooded bare RUN reused an earlier PID",
            "flooded bare RUN PID-bound code=9 absent",
        ] {
            assert!(
                verifier.contains(needle),
                "verifier missing {needle}"
            );
        }

        // n-EAA-4 spot-check: census cells now carry per-cell relabels.
        for (file, needle) in [
            (
                "kernel/tests/r01a-host/src/r_echo_envp_argc0.rs",
                "Re-aim (corr-echo-envp-argc0-nits): +1 row",
            ),
            (
                "kernel/tests/r01a-host/src/lib.rs",
                "Re-aim (corr-echo-envp-argc0-nits)",
            ),
        ] {
            assert!(
                read_anchor(file).contains(needle),
                "n-EAA-4 regressed: {file} missing {needle}"
            );
        }

        // Runner plumbing: the flood leg is injected and the chain-end
        // verify runs at the new default stage.
        let runner = read_anchor(RUNNER);
        for needle in [
            "echo_stage=\"bare-flood\"",
            "export EN_V\\$v=x",
            "run --bare echo\\n' >&8",
            "--stage bare0",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }

        // Fixtures cover the new stage.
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

    /// The committed serial re-verifies byte-for-byte at the subject
    /// sidecar's recorded offset, and legacy serials re-verify at their
    /// own scopes on the extended verifier.
    #[test]
    fn committed_serial_evidence_reverifies() {
        let sidecar = read_anchor(SUBJECT_SIDECAR);
        let offset = sidecar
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
            .expect("verifier run");
        assert!(
            bound.status.success(),
            "committed serial failed: {}",
            String::from_utf8_lossy(&bound.stdout)
        );
        for (legacy, args) in [
            (
                "kernel/logs/solo-integration/echo-envp-argc0.serial.log",
                vec!["--stage", "bare0", "--from-offset", "33543"],
            ),
            (
                "kernel/logs/solo-integration/echo-readback-r1.serial.log",
                vec!["--stage", "bare", "--from-offset", "34041"],
            ),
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
            "committed serial digest drifted from subject sidecar"
        );
    }

    /// Every serial re-verification pinned against a legacy capture is
    /// scoped to that capture's stage — the hunt item is clean.
    #[test]
    fn legacy_serial_verifications_are_scoped() {
        for (file, needle) in [
            (
                "kernel/tests/r01a-host/src/r_echo_envp_argc0.rs",
                "\"--stage\", \"bare0\"",
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_echo_envp_argc0.rs",
                "\"--stage\", \"bare0\", \"--from-offset\"",
            ),
            (
                "kernel/tests/r01a-host/src/r_echo_readback_r1.rs",
                ".arg(\"bare\")",
            ),
            (
                "kernel/tests/r01a-host/src/r_post_wavec_corr2_runner.rs",
                ".arg(\"bare\")",
            ),
        ] {
            assert!(
                read_anchor(file).contains(needle),
                "unscoped serial verification survives in {file}"
            );
        }
    }

    // ─── expected-red defect pins (red on the subject head) ───

    /// m-RCEN-1: `seen` is never extended with the bare0 leg's pid
    /// (`seen.add(fifth_pid)` absent), so the flood leg can recycle the
    /// ADJACENT leg's pid — the likeliest reuse — and still verify.
    #[test]
    fn defect_m_rcen_1_flood_leg_reuses_bare0_pid() {
        let verifier = read_anchor(VERIFY);
        assert!(
            verifier.contains("seen.add(fifth_pid)"),
            "m-RCEN-1 fixed: seen now binds the bare0 leg's pid"
        );
        // Wire: the flood leg's child is pid=12 — the bare0 leg's own
        // pid — with a consistent pid-bound wait.
        let adjacent_reuse = SESSION
            .replace("spawned echo pid=13", "spawned echo pid=12")
            .replace("wait pid=13 exited code=9", "wait pid=12 exited code=9");
        assert!(
            rejected(&adjacent_reuse, "bare-flood", 0),
            "m-RCEN-1: bare-flood accepts adjacent-leg pid reuse (pid=12 after bare0 pid=12)"
        );
        assert!(!rejected(SESSION, "bare-flood", 0), "canonical wire rejected");
    }

    /// m-RCEN-2: the flood spawn ACK is located by an unbounded
    /// `next_line(.., flood2_cmd + 1)` — no `ack < next_prompt` window
    /// like every other leg — so a flooded run that produced nothing
    /// passes on a later run's `spawned`/`wait` pair.
    #[test]
    fn defect_m_rcen_2_flood_ack_unbounded() {
        // Wire: the flooded `run --bare echo` echoes and returns to
        // prompt with NO spawn; a later re-run (table since drained)
        // supplies the ACK + wait the stage then claims.
        let swapped_ack = SESSION.replace(
            "run --bare echo\r\nspawned echo pid=13 state=live\r\nwait pid=13 exited code=9\r\nveridian> ",
            "run --bare echo\r\nveridian> \r\nveridian> run --bare echo\r\nveridian> spawned echo pid=13 state=live\r\nwait pid=13 exited code=9\r\nveridian> ",
        );
        assert!(
            rejected(&swapped_ack, "bare-flood", 0),
            "m-RCEN-2: flood stage passes on a different run's ACK beyond the prompt window"
        );
        assert!(!rejected(SESSION, "bare-flood", 0), "canonical wire rejected");
    }

    /// m-RCEN-3: refusal output between the flood `for` echo and the
    /// run echo is skipped silently — the stage verifies on a table
    /// that never flooded, so "9 marks > RUNV budget" is unattested.
    #[test]
    fn defect_m_rcen_3_flood_premise_unattested() {
        // Wire: every `export` in the loop refused; the run leg still
        // echoes + ACKs + waits — on a table that never flooded.
        let refused_flood = SESSION.replace(
            "veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\nrun --bare echo\r\n",
            "veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\nexport: variable table full (16 vars)\r\nexport: variable table full (16 vars)\r\nrun --bare echo\r\n",
        );
        assert!(
            rejected(&refused_flood, "bare-flood", 0),
            "m-RCEN-3: flood stage passes although the export flood was refused"
        );
        assert!(!rejected(SESSION, "bare-flood", 0), "canonical wire rejected");
    }

    /// n-RCEN-4: the lane doc and the census bookkeeping still describe
    /// the pre-bare-flood state.
    #[test]
    fn defect_n_rcen_4_doc_and_census_drift() {
        let doc = read_anchor(DOCSPEC);
        assert!(
            doc.contains("| bare-flood"),
            "n-RCEN-4: doc leg table still lacks the bare-flood row"
        );
        assert!(
            !doc.contains("extends from 3 to 6 legs"),
            "n-RCEN-4: doc still claims a 6-leg staged chain"
        );
        assert!(
            !doc.contains("distinct from the previous leg's PID"),
            "n-RCEN-4: doc still claims pairwise-adjacent pid distinctness"
        );
        assert!(
            !doc.contains("(rows 436, SHELL 17_230"),
            "n-RCEN-4: doc census still anchored at rows 436 / SHELL 17_230"
        );
        // The disjunct census moved 17 -> 18; the function name, its
        // doc and the assert messages are all stale.
        let succ = read_anchor(SUCC_TABLE);
        assert!(
            !succ.contains("fn disjunct_census_is_17")
                && !succ.contains("17 sanctioned"),
            "n-RCEN-4: disjunct census fn name/doc frozen at 17"
        );
        let audit2 = read_anchor(AUDIT2);
        assert!(
            !audit2.contains("disjunct census drifted from 17"),
            "n-RCEN-4: assert messages still anchor the 17 census"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev2_corr_echo_envp_argc0_nits\","));
        assert!(lib.contains("\"| rev2-corr-echo-envp-argc0-nits |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev2_corr_echo_envp_argc0_nits;" || successor_admits(last_mod),
            /* Re-aim (corr2-echo-envp-argc0-nits): END decl advanced */
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev2-corr-echo-envp-argc0-nits |") || successor_admits(last_row)
            /* Re-aim (corr2-echo-envp-argc0-nits): END ledger row advanced */
        );
        assert!(successor_admits("pub mod r_rev2_corr_echo_envp_argc0_nits;"));
        assert!(successor_admits("| rev2-corr-echo-envp-argc0-nits |"));
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 440, "TRACK-U row census drifted");

        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BRANCH: rev2/corr-echo-envp-argc0-nits",
            "BASE:",
            "SCOPE:",
            "VERDICT: REVISE",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let verdict = read_anchor(VERDICT);
        for needle in ["REVISE", "m-RCEN-1", "m-RCEN-2", "m-RCEN-3", "n-RCEN-4"] {
            assert!(verdict.contains(needle), "verdict doc missing {needle}");
        }
    }
}
