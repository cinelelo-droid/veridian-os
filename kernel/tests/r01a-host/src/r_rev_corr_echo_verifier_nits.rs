//! Independent review pins for the `corr-echo-verifier-nits` corrective lane
//! (docs/reviews/REVIEW-CORR-ECHO-VERIFIER-NITS-1.md, verdict SOUND —
//! 0c/0M/0m/4n). Verified-good pins re-derive the mechanism at source and
//! evidence level; each `defect_n_cvn1_*` pin asserts the FIXED shape of an
//! open n-finding and stays red until that fix lands.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const FIXTURES: &str = "tools/test-verify-echo-readback.py";
    const SERIAL: &str = "kernel/logs/solo-integration/echo-readback-r1.serial.log";
    const LANESIDE: &str = "kernel/logs/solo-integration/echo-readback-r1.cmd.txt";
    const CORRSIDE: &str = "kernel/logs/solo-integration/corr-echo-verifier-nits.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-echo-verifier-nits.cmd.txt";
    const REPORT: &str = "docs/reviews/REVIEW-CORR-ECHO-VERIFIER-NITS-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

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
    fn rejected(wire: &str, stage: &str, offset: i64) -> bool {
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
        output.status.success()
    }

    /// n-ERR1-1/2/3 re-derivation: the mandatory offset, the straddle
    /// disclosure, and the scoped ledger prose are present and
    /// load-bearing. The runner needed no change — it already passed
    /// `--from-offset` at every call site.
    #[test]
    fn corrective_mechanism_present() {
        let verifier = read_anchor(VERIFY);
        for needle in [
            "def verify(serial: bytes, stage: str, from_offset: int)",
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
            "\"--from-offset\", type=int, required=True",
            "from_offset may straddle mid-line",
            "stale `export` echo that",
        ] {
            assert!(verifier.contains(needle), "verifier lost {needle}");
        }
        assert!(
            !verifier.contains("from_offset: int ="),
            "verify() signature regained an offset default"
        );
        assert!(
            !verifier.contains("default=0"),
            "argparse regained an offset default"
        );
        let runner = read_anchor(RUNNER);
        for needle in [
            "echo_injection_offset=\"$(wc -c < \"$log_path\" | tr -d ' ')\"",
            "printf 'export ECHO_V=lit\\n' >&8",
            "\"$log_path\" --from-offset \"$echo_injection_offset\" --stage export --quiet",
            "\"$log_path\" --from-offset \"$echo_injection_offset\" --stage args --quiet",
            "\"$log_path\" --from-offset \"$echo_injection_offset\" --quiet",
        ] {
            assert!(runner.contains(needle), "runner lost {needle}");
        }
        let export_injections = runner.matches("export ECHO_V=lit\\n' >&8").count();
        assert_eq!(export_injections, 1, "export injected more than once");
        // n-ERR1-3 scoped prose on the lane row.
        let ledger = read_anchor(TRACKER);
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| echo-readback-r1 |"))
            .expect("lane row");
        assert!(own_row.contains("anywhere after the bound echo"));
        assert!(!own_row.contains("anywhere in the capture"));
    }

    /// Both offset surfaces fail closed; every caller passes an offset.
    /// An offsetless CLI call dies at argparse; a two-arg `verify()`
    /// raises TypeError. Out-of-bounds offsets reject rather than
    /// silently scanning the whole capture (n-ERR1-1 closed).
    #[test]
    fn offset_surfaces_fail_closed() {
        // CLI without --from-offset: argparse exits nonzero.
        let serial_path = repo_root().join(SERIAL);
        let bare = Command::new("python3")
            .arg(repo_root().join(VERIFY))
            .arg(&serial_path)
            .output()
            .expect("offsetless verifier");
        assert!(!bare.status.success(), "offsetless CLI call passed");
        // Two-arg verify() raises TypeError (nonzero exit).
        let two_arg = Command::new("python3")
            .arg("-c")
            .arg("import runpy,sys; verify=runpy.run_path(sys.argv[1])['verify']; verify(b'x','bare')")
            .arg(repo_root().join(VERIFY))
            .output()
            .expect("two-arg probe");
        assert!(!two_arg.status.success(), "two-arg verify() did not raise");
        assert!(
            String::from_utf8_lossy(&two_arg.stderr).contains("TypeError"),
            "two-arg failure was not TypeError"
        );
        // Negative and beyond-EOF offsets fail closed.
        assert!(rejected(SESSION, "bare", -1), "negative offset admitted");
        assert!(
            rejected(SESSION, "bare", SESSION.len() as i64 + 1),
            "beyond-EOF offset admitted"
        );
        assert!(
            rejected(SESSION, "bare", SESSION.len() as i64),
            "EOF offset passed on stale bytes"
        );
        // Straddle semantics as disclosed: an offset inside a stale
        // `export` echo binds that in-progress line — PASS when the
        // remainder of the session completes behind it, the exact
        // binding the verifier comment declares.
        const REST: &str = concat!(
            "veridian> run echo a b\r\n",
            "spawned echo pid=8 state=live\r\n",
            "wait pid=8 exited code=3\r\n",
            "veridian> run echo\r\n",
            "spawned echo pid=9 state=live\r\n",
            "wait pid=9 exited code=1\r\n",
        );
        let stale = format!("[uart] claimed by 17\r\nveridian> export ECHO_V=lit\r\n{REST}");
        let mid = "[uart] claimed by 17\r\n".len() + "veridian> export E".len();
        let probe = Command::new("python3")
            .arg("-c")
            .arg("import runpy,sys; verify=runpy.run_path(sys.argv[1])['verify']; ok,reason=verify(sys.argv[2].encode(),sys.argv[3],int(sys.argv[4])); print(reason); sys.exit(0 if ok else 1)")
            .arg(repo_root().join(VERIFY))
            .arg(&stale)
            .arg("bare")
            .arg(mid.to_string())
            .output()
            .expect("straddle probe");
        assert!(
            probe.status.success(),
            "mid-line straddle no longer binds the in-progress line: {}",
            String::from_utf8_lossy(&probe.stdout)
        );
        // No surviving offsetless caller: the fixture suite is green on
        // the mandatory-offset verifier (a stale two-arg call would
        // ERROR the suite outright).
        let fixtures = Command::new("python3")
            .arg(repo_root().join(FIXTURES))
            .output()
            .expect("verifier fixtures");
        assert!(
            fixtures.status.success(),
            "{}",
            String::from_utf8_lossy(&fixtures.stderr)
        );
    }

    /// The committed serial is the raw capture, re-verifies at the
    /// sidecar offset, and the offset lands mid-line inside the forming
    /// `veridian> ` prompt — the straddle binding the disclosure
    /// documents is the one the deployed run actually relies on.
    #[test]
    fn committed_serial_evidence_reverifies() {
        let sidecar = read_anchor(LANESIDE);
        let offset: usize = sidecar
            .lines()
            .find_map(|line| line.strip_prefix("TCG_INJECTION_OFFSET_RAW: "))
            .expect("lane sidecar injection offset")
            .trim()
            .parse()
            .expect("injection offset not an integer");
        let raw = std::fs::read(repo_root().join(SERIAL)).expect("serial unreadable");
        assert!(raw.len() > offset, "offset beyond serial EOF");
        // Independently re-derived: the first post-offset byte is the 'e'
        // of `export` and the ten bytes before it are the forming
        // `veridian> ` prompt — the recorded offset straddles that line.
        assert_eq!(&raw[offset - 10..offset], b"veridian> ");
        assert!(raw[offset..].starts_with(b"export ECHO_V=lit"));
        let bound = Command::new("python3")
            .arg(repo_root().join(VERIFY))
            .arg(repo_root().join(SERIAL))
            .arg("--from-offset")
            .arg(offset.to_string())
            .output()
            .expect("offset-bound verifier");
        assert!(
            bound.status.success(),
            "committed serial must pass at the recorded offset: {}",
            String::from_utf8_lossy(&bound.stdout)
        );
        assert!(raw.windows(2).any(|w| w == b"\r\n"), "serial is CRLF-free");
        let digest = Command::new("sha256sum")
            .arg(repo_root().join(SERIAL))
            .output()
            .expect("serial digest");
        let hash = String::from_utf8_lossy(&digest.stdout);
        assert!(
            sidecar.contains(&format!("TCG_SERIAL_SHA256: {}", &hash[..64])),
            "committed serial digest drifted from sidecar"
        );
        let text = String::from_utf8_lossy(&raw);
        assert_eq!(text.matches("[uart] claimed by").count(), 1);
    }

    /// n-CVN1-1 (expected-red): the signature break propagates to the
    /// open feat stack — `feat/echo-bounds` (PR #5) still carries
    /// `from_offset: int = 0` / `default=0` and ~10 two-arg fixture
    /// calls, `feat/echo-envp-argc0` (PR #3) the same signature with
    /// two-arg callers; whoever lands second must re-aim those calls
    /// (loud TypeError, mechanical — never silent). The constraint is
    /// undisclosed in the corr row and sidecar. The fix is to disclose
    /// the merge-order blast radius naming an affected lane.
    #[test]
    fn defect_n_cvn1_1_merge_order_blast_radius_undisclosed() {
        let corr_sidecar = read_anchor(CORRSIDE);
        let ledger = read_anchor(TRACKER);
        let corr_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-echo-verifier-nits |"))
            .expect("corr row");
        let disclosed = corr_sidecar.contains("echo-bounds")
            || corr_sidecar.contains("envp-argc0")
            || corr_row.contains("echo-bounds")
            || corr_row.contains("envp-argc0");
        assert!(
            disclosed,
            "merge-order constraint on feat/echo-bounds and feat/echo-envp-argc0 undisclosed"
        );
    }

    /// n-CVN1-2 (expected-red): the corr sidecar declares
    /// `TIMESTAMP: 2026-09-28T15:50:00Z` inside commit f5d2af51 whose
    /// commit time is 2026-09-28T15:45:00Z — a run-record written five
    /// minutes into its own future. Every neighbouring sidecar records
    /// TIMESTAMP < commit. The fix is the real run time.
    #[test]
    fn defect_n_cvn1_2_sidecar_timestamp_postdates_commit() {
        let corr_sidecar = read_anchor(CORRSIDE);
        assert!(
            !corr_sidecar.contains("TIMESTAMP: 2026-09-28T15:50:00Z"),
            "sidecar TIMESTAMP 15:50:00Z postdates its own commit f5d2af51 (15:45:00Z)"
        );
    }

    /// n-CVN1-3 (expected-red): the corr sidecar's BASE records
    /// `a8618c91e92258d8e09a2d49ad3bb1dc11d4f5c7`, which does not resolve
    /// in the repo; the lane's real parent is
    /// `a8618c919c840ad2cbc6e455c42ea439d5bc9026` (same a8618c91 prefix,
    /// divergent tail — likely a pre-push session-local SHA). The fix is
    /// the resolvable base commit.
    #[test]
    fn defect_n_cvn1_3_sidecar_base_unresolvable() {
        let corr_sidecar = read_anchor(CORRSIDE);
        assert!(
            corr_sidecar.contains("a8618c919c840ad2cbc6e455c42ea439d5bc9026"),
            "sidecar BASE does not record the lane's real parent commit"
        );
    }

    /// n-CVN1-4 (expected-red): the "anywhere in the capture" overclaim
    /// persists verbatim in the r1 lane's own sidecar
    /// (`echo-readback-r1.cmd.txt`); n-ERR1-3 scoped the ledger row only,
    /// and the review called out ledger/doc prose. The fix rewrites the
    /// sidecar claim to the post-bound region.
    #[test]
    fn defect_n_cvn1_4_stale_capture_claim_in_r1_sidecar() {
        let lane_sidecar = read_anchor(LANESIDE);
        assert!(
            !lane_sidecar.contains("anywhere in the capture"),
            "r1 sidecar still claims second-echo rejection 'anywhere in the capture'"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_corr_echo_verifier_nits\","));
        assert!(lib.contains("\"| rev-corr-echo-verifier-nits |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_corr_echo_verifier_nits;"
                || successor_admits(last_mod)
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-corr-echo-verifier-nits |")
                || successor_admits(last_row)
        );
        assert!(successor_admits("pub mod r_rev_corr_echo_verifier_nits;"));
        assert!(successor_admits("| rev-corr-echo-verifier-nits |"));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-corr-echo-verifier-nits |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"));
        assert!(read_anchor(REPORT).contains("SOUND"));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE: a8618c919c840ad2cbc6e455c42ea439d5bc9026",
            "BRANCH: rev/corr-echo-verifier-nits",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows, 438,
            /* Re-aim (rev-corr-echo-verifier-nits): +1 END row */
            "TRACK-U row census drifted"
        );
    }
}
