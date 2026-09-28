//! Independent review pins for the `echo-envp-argc0` lane
//! (docs/reviews/REVIEW-ECHO-ENVP-ARGC0-1.md, verdict SOUND — 0c/0M/0m/4n).
//! Verified-good pins re-derive the mechanism at source and evidence level;
//! each `defect_n_eaa_*` pin asserts the FIXED shape of an open n-finding
//! and stays red until that fix lands.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VERIFY: &str = "tools/verify-echo-readback.py";
    const RUNNER: &str = "tools/check-boot-smoke.sh";
    const SERIAL: &str = "kernel/logs/solo-integration/echo-envp-argc0.serial.log";
    const LANESIDE: &str = "kernel/logs/solo-integration/echo-envp-argc0.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-echo-envp-argc0.cmd.txt";
    const REPORT: &str = "docs/reviews/REVIEW-ECHO-ENVP-ARGC0-1.md";
    const DOCSPEC: &str = "docs/tracku/ECHO-ENVP-ARGC0.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ECHO: &str = "user/echo/src/main.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const CONTRACT: &str = "shared/src/spawn_contract.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const PROC_TABLE: &str = "pm/src/proc_table.rs";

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

    /// The lane's three new mechanisms are present and load-bearing at
    /// source level: echo's out-of-band envp/argc0 arms, spawn_run's
    /// inline name pack, the shell's --bare split, and pm's RUN arm
    /// feeding a stamped-empty record through spawn_named(..., None).
    #[test]
    fn envp_argc0_mechanism_present() {
        let echo = read_anchor(ECHO);
        for needle in [
            "if args.argc == 0 {",
            "reason=no-argv",
            "if args.arg(1) == Some(\"--envp\") {",
            "args.env(i)",
            "exit(if found == 1 { 30 } else { 31 });",
            "exit(9);",
        ] {
            assert!(echo.contains(needle), "echo lost {needle}");
        }
        let syscalls = read_anchor(SYSCALLS);
        for needle in [
            "pub fn spawn_run(ep: u64, name: &str) -> u64 {",
            "msg.words[0] = sc::SPAWN_OP_RUN;",
            "msg.words[1 + i] = w;",
            "msg.info.length = 8;",
            "sc::SPAWN_ERR_MALFORMED",
        ] {
            assert!(syscalls.contains(needle), "libveridian lost {needle}");
        }
        let shell = read_anchor(SHELL);
        for needle in [
            "let (bare, arg) = match arg.strip_prefix(\"--bare\") {",
            "Some(rest) if rest.is_empty() || rest.starts_with(' ') => (true, rest.trim()),",
            "if bare && (name.is_empty() || !tail.is_empty()) {",
            "run --bare <name> - spawn with no argv/envp through the pm door",
            "libveridian::syscalls::spawn_run(ep, name)",
            "libveridian::syscalls::spawn_runv(ep, name, &argv[..argc], &envp[..envc])",
        ] {
            assert!(shell.contains(needle), "shell lost {needle}");
        }
        let door = read_anchor(PM_DOOR);
        for needle in [
            "fn op_run(words: &[u64; 8], pool: &mut SpawnPool) -> u64 {",
            "spawn_named(&name[..name_len], name_len, None, pool)",
            "sc::SPAWN_OP_RUN | sc::SPAWN_OP_KILL | sc::SPAWN_OP_BUDGET",
        ] {
            assert!(door.contains(needle), "pm door lost {needle}");
        }
        let contract = read_anchor(CONTRACT);
        for needle in [
            "pub const SPAWN_OP_RUN: u64 = 0x71;",
            "pub const SPAWN_ARGV_MAX: usize = 8;",
            "pub const SPAWN_ENVP_MAX: usize = 8;",
        ] {
            assert!(contract.contains(needle), "contract lost {needle}");
        }
        // RUN is the door's liveness sweep and rides no epoch_ver gate:
        // it is a v1 request op; the v3-request set stays {RUNV, ARG}.
        assert!(
            contract.contains(
                "pub const SPAWN_REQUEST_OPS_V3: [u64; 2] = [SPAWN_OP_RUNV, SPAWN_OP_ARG];"
            ),
            "v3 request set drifted — RUN must stay a v1 op"
        );
        assert!(
            door.contains("sc::SPAWN_OP_RUN => {")
                && door.contains("if epoch_ver < 3 {")
                && door.contains("sc::SPAWN_ERR_UNSUPPORTED_VERSION,"),
            "door lost the RUN arm or the epoch_ver < 3 gate"
        );
        // pm pids are monotone — the source that makes pairwise-adjacent
        // distinctness deployment-safe.
        let table = read_anchor(PROC_TABLE);
        assert!(
            table.contains("next_pid") && table.contains("+= 1"),
            "pm pid allocation lost its monotone increment"
        );
        // The argc=0 record is stamped by the shared DdenvArgs ctor.
        let ddenv = read_anchor(DDENV);
        for needle in ["pub const fn new() -> Self {", "argc: 0", "envc: 0"] {
            assert!(ddenv.contains(needle), "ddenv lost {needle}");
        }
    }

    /// The verifier's three new legs bind cmd echo -> spawned ACK inside
    /// the pre-prompt window -> pid-bound wait with the leg-unique code,
    /// in order, with setwise PID distinctness (Re-aim
    /// (corr-echo-envp-argc0-nits): pairwise -> `in seen`); stage early
    /// returns keep the runner's incremental injection working.
    #[test]
    fn verifier_legs_and_stages_present() {
        let verifier = read_anchor(VERIFY);
        for needle in [
            "rb\"veridian> run echo --envp ECHO_V=lit\"",
            "rb\"wait pid=\" + third_pid + rb\" exited code=30\"",
            "if third_pid in seen:", // Re-aim (corr-echo-envp-argc0-nits): setwise
            "rb\"veridian> run echo --envp ECHO_V=zzz\"",
            "rb\"wait pid=\" + fourth_pid + rb\" exited code=31\"",
            "if fourth_pid in seen:", // Re-aim (corr-echo-envp-argc0-nits): setwise
            "rb\"veridian> run --bare echo\"",
            "rb\"wait pid=\" + fifth_pid + rb\" exited code=9\"",
            "if fifth_pid in seen:", // Re-aim (corr-echo-envp-argc0-nits): setwise
            "\"bare RUN reused an earlier PID\"", // Re-aim (corr-echo-envp-argc0-nits): setwise wording
            "if stage == \"envp-pos\":",
            "if stage == \"envp-neg\":",
            "choices=(\"export\", \"args\", \"bare\", \"envp-pos\", \"envp-neg\", \"bare0\", \"bare-flood\"),", // Re-aim (corr-echo-envp-argc0-nits): +bare-flood
            "default=\"bare-flood\"", // Re-aim (corr-echo-envp-argc0-nits): chain end
        ] {
            assert!(verifier.contains(needle), "verifier lost {needle}");
        }
        let runner = read_anchor(RUNNER);
        for needle in [
            "echo_stage=\"envp-pos\"",
            "printf 'run echo --envp ECHO_V=lit\\n' >&8",
            "echo_stage=\"envp-neg\"",
            "printf 'run echo --envp ECHO_V=zzz\\n' >&8",
            "echo_stage=\"bare0\"",
            "printf 'run --bare echo\\n' >&8",
            "echo_stage=\"bare-flood\"", // Re-aim (corr-echo-envp-argc0-nits): flood leg
            "verify-echo-readback.py \"$log_path\" --from-offset \"$echo_injection_offset\" --stage bare --quiet",
            "echo_gate=pid-bound-3-1-30-31-9",
        ] {
            assert!(runner.contains(&needle), "runner lost {needle}");
        }
    }

    /// Adversarial probes on the committed verifier: aliases, missing
    /// markers, swapped codes, and window violations on the new legs
    /// must stay rejected.
    #[test]
    fn new_leg_adversarial_shapes_rejected() {
        // code=300/90 are not aliases for 30/9 — the wait needle is
        // a fullmatch, not a prefix.
        let alias30 = SESSION.replace(
            "wait pid=10 exited code=30",
            "wait pid=10 exited code=300",
        );
        assert!(rejected(&alias30, "bare0", 0), "code=300 alias admitted");
        let alias9 = SESSION.replace(
            "wait pid=12 exited code=9",
            "wait pid=12 exited code=90",
        );
        assert!(rejected(&alias9, "bare0", 0), "code=90 alias admitted");
        // A content-mismatched envp delivery (child exits 31 on the pos
        // leg) fails the POSITIVE leg — the neg leg can't launder it.
        let wrongenvp = SESSION.replace(
            "wait pid=10 exited code=30",
            "wait pid=10 exited code=31",
        );
        assert!(rejected(&wrongenvp, "bare0", 0), "31 on positive leg admitted");
        let wrongenvp2 = SESSION.replace(
            "wait pid=11 exited code=31",
            "wait pid=11 exited code=30",
        );
        assert!(rejected(&wrongenvp2, "bare0", 0), "30 on negative leg admitted");
        // argc-band codes don't stand in for the out-of-band 9.
        let inband = SESSION.replace(
            "wait pid=12 exited code=9",
            "wait pid=12 exited code=8",
        );
        assert!(rejected(&inband, "bare0", 0), "in-band code admitted for bare0");
        // The bare0 ACK must land inside the pre-prompt window.
        let late = SESSION.replace(
            "wait pid=11 exited code=31\r\nveridian> run --bare echo",
            "wait pid=11 exited code=31\r\nveridian> run --bare echo\r\nveridian> ",
        );
        assert!(rejected(&late, "bare0", 0), "bare0 ACK after prompt admitted");
        // A duplicated bare0 command echo collapses the ACK window.
        let dupe = SESSION.replace(
            "spawned echo pid=12",
            "veridian> run --bare echo\r\nspawned echo pid=12",
        );
        assert!(rejected(&dupe, "bare0", 0), "duplicate cmd echo admitted");
        // Adjacent-pid reuse is still rejected on each new leg.
        let adj = SESSION.replace("spawned echo pid=12", "spawned echo pid=11");
        assert!(rejected(&adj, "bare0", 0), "adjacent pid reuse admitted");
        // Stage-scoped early returns: envp-pos stops before envp-neg.
        let pos_only = SESSION
            .replace(
                "veridian> run echo --envp ECHO_V=zzz\r\nspawned echo pid=11 state=live\r\nwait pid=11 exited code=31\r\nveridian> run --bare echo\r\nspawned echo pid=12 state=live\r\nwait pid=12 exited code=9\r\n",
                "",
            );
        assert!(!rejected(&pos_only, "envp-pos", 0), "envp-pos stage overreached");
        assert!(rejected(&pos_only, "bare0", 0), "bare0 passed without legs");
    }

    /// The committed serial is the raw capture and re-verifies at the
    /// offset recorded in the lane sidecar; the fixtures stay green.
    #[test]
    fn committed_serial_evidence_reverifies() {
        let sidecar = read_anchor(LANESIDE);
        let offset = sidecar
            .lines()
            .find_map(|line| line.strip_prefix("TCG_INJECTION_OFFSET_RAW: "))
            .expect("lane sidecar injection offset")
            .trim();
        let serial_path = repo_root().join(SERIAL);
        // Re-aim (corr-echo-envp-argc0-nits): the verifier's default
        // stage moved bare0 -> bare-flood; the lane's serial is scoped
        // at bare0 like the other legacy serials at bare.
        for args in [
            vec!["--stage", "bare0", "--from-offset", offset],
        ] {
            let bound = Command::new("python3")
                .arg(repo_root().join(VERIFY))
                .arg(&serial_path)
                .args(&args)
                .output()
                .expect("verifier run");
            assert!(
                bound.status.success(),
                "committed serial failed {args:?}: {}",
                String::from_utf8_lossy(&bound.stdout)
            );
        }
        // Legacy serials still verify at their own recorded offsets on
        // the extended verifier (default moved to bare0, so scope them).
        for (legacy, off) in [
            ("kernel/logs/solo-integration/echo-readback-r1.serial.log", "34041"),
            ("kernel/logs/solo-integration/tcg-echo-readback.serial.log", "0"),
            ("kernel/logs/track-u-elf-args/logs/post-wavec-corr2-echo.serial.log", "0"),
        ] {
            let out = Command::new("python3")
                .arg(repo_root().join(VERIFY))
                .arg(repo_root().join(legacy))
                .args(["--stage", "bare", "--from-offset", off])
                .output()
                .expect("legacy verifier run");
            assert!(
                out.status.success(),
                "{legacy} failed at --stage bare: {}",
                String::from_utf8_lossy(&out.stdout)
            );
        }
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

    /// n-EAA-1 (expected-red): the lane doc packs the RUN name into "msg
    /// words 1..4" — under its own `0..=8` range convention that is a
    /// 3-word field; the code packs `msg.words[1..5]` (indices 1-4, the
    /// contract's `name_w0..w3`). Fix: write `1..5` (or `1..=4`).
    #[test]
    fn defect_n_eaa_1_run_name_word_range_off_by_one() {
        let doc = read_anchor(DOCSPEC);
        assert!(
            !doc.contains("msg words 1..4"),
            "lane doc still packs RUN name into 'msg words 1..4' (words[1..5] actual)"
        );
    }

    /// n-EAA-2 (expected-red): `run --bare` still stages the exported
    /// SHELL_VAR table through the RUNV envp budget — a >8-entry or
    /// oversized export table refuses a bare spawn that ships no envp
    /// at all (`run: envp exceeds the contract bounds`). Honest typed
    /// refusal, deployment-unreachable (the gate exports one var); fix
    /// is to skip envp staging on the bare arm (e.g. an `if !bare`
    /// guard around the staging block).
    #[test]
    fn defect_n_eaa_2_bare_run_stages_unsent_envp() {
        let shell = read_anchor(SHELL);
        assert!(
            shell.contains("if !bare"),
            "run --bare still stages and budget-checks the envp table it never ships"
        );
    }

    /// n-EAA-3 (expected-red): PID distinctness is pairwise-adjacent
    /// only — a leg reusing a NON-adjacent leg's pid satisfies the
    /// check (probed: bare0 accepts envp-pos's pid today), yet the doc
    /// claims "a stale or recycled child cannot satisfy a stage".
    /// Deployment-unreachable under pm's monotone next_pid, and the
    /// leg-unique wait codes prevent aliasing anyway; fix is setwise
    /// distinctness or scoping the prose.
    #[test]
    fn defect_n_eaa_3_pid_distinctness_pairwise_only() {
        // bare0 leg reuses envp-pos's pid=10 (not the adjacent fourth
        // leg's pid=11) and keeps the wait consistent — passes today,
        // must fail once distinctness is checked against every prior leg.
        let reuse = SESSION
            .replace("spawned echo pid=12", "spawned echo pid=10")
            .replace("wait pid=12 exited code=9", "wait pid=10 exited code=9");
        assert!(
            rejected(&reuse, "bare0", 0),
            "verifier still accepts a non-adjacent pid reuse"
        );
    }

    /// n-EAA-4 (expected-red): census re-aim comments carry LoC deltas
    /// ("+18 shell `run --bare` + +32 echo `--envp`/argc0 arms") pasted
    /// onto TRACK-U row-count cells (whose actual delta was +1 row) and
    /// onto the libveridian census cell (actual +33). Fix is per-cell
    /// accurate re-aim wording on those cells.
    #[test]
    fn defect_n_eaa_4_census_reaim_comments_mislabeled() {
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
            "kernel/tests/r01a-host/src/r_audit_merge13.rs",
            "kernel/tests/r01a-host/src/r_audit_merge14.rs",
            "kernel/tests/r01a-host/src/r_echo_readback_r1.rs",
            "kernel/tests/r01a-host/src/r_rev_probe_death_siblings.rs",
            "kernel/tests/r01a-host/src/r_rev_registry_2_r1.rs",
            "kernel/tests/r01a-host/src/r_rev_tcg_echo_readback_1.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r3.rs",
            "kernel/tests/r01a-host/src/r_rev_user_elf_args.rs",
            "kernel/tests/r01a-host/src/r_rev_vfs_reap.rs",
        ] {
            let src = read_anchor(f);
            for line in src.lines() {
                if line.contains("rows,") {
                    assert!(
                        !line.contains("+18 shell"),
                        "{f} row-count assert still carries the LoC-delta re-aim comment"
                    );
                }
            }
        }
        let lib = read_anchor(LIB);
        for line in lib.lines() {
            if line.contains("1732") {
                assert!(
                    !line.contains("+18 shell"),
                    "libveridian census cell carries a +18/+32 comment; actual delta was +33"
                );
            }
        }
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_echo_envp_argc0\","));
        assert!(lib.contains("\"| rev-echo-envp-argc0 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_rev_echo_envp_argc0;" || successor_admits(last_mod));
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(last_row.starts_with("| rev-echo-envp-argc0 |") || successor_admits(last_row));
        assert!(successor_admits("pub mod r_rev_echo_envp_argc0;"));
        assert!(successor_admits("| rev-echo-envp-argc0 |"));
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-echo-envp-argc0 |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"));
        assert!(read_anchor(REPORT).contains("SOUND"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/echo-envp-argc0", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 439 /* Re-aim (rev2-corr-echo-envp-argc0-nits): -> 439. */ /* Re-aim (corr-echo-envp-argc0-nits): -> 438. */, "TRACK-U row census drifted");
    }
}
