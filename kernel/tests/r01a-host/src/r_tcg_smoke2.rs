//! Lane `feat/tcg-smoke-2` (r_tcg_smoke2): the TCG boot-smoke gate's
//! shell-probe phase.
//!
//! `tools/check-boot-smoke.sh` (feat/tcg-gate + corr/tcg-gate-r1..r2)
//! already proved bring-up over the serial wire — the init spine, the
//! UART-direct `U3WIRE`/`veridian> ` markers, and the injected `ls`/`ps`
//! answers. What it never exercised was the *interactive* shell end to
//! end: the pm door's RUNV leg (member resolve -> pool-band acquire ->
//! spawn -> ARG transport -> STATUS readback -> kernel-carried exit
//! code) and the door's typed refusal path. The pm-registration wedge
//! class (untyped-rights ceiling) would have been caught by exactly
//! this probe. This lane adds the shell-probe phase on the same
//! injection path, inside the same bounded probe window:
//!
//!   * `ps` — beyond the `processes (pm door LIST):` header, every
//!     delegation-pack seed row must print live: one
//!     `  pid N live <name>` line per boot domain (registry,
//!     virtio_blk_driver, vfs_server, console, tmpfs, shell,
//!     bootcheck — init's `record_proc` census with `.elf` stripped;
//!     pm itself has no row, it is the door owner);
//!   * `run bye 7` — must print `spawned bye pid=N state=live` then
//!     `wait pid=N exited code=7` (the ARG-pushed exit code decoded
//!     back through the door's STATUS readback). `bye` is the probe
//!     because it calls `exit(code)`; `hello` parks live and could
//!     only ever report `running`;
//!   * `run nosuchprobe` — must print the typed refusal
//!     `run nosuchprobe: no-such-program`; a hung or generically-
//!     malformed door is a wedge, not a pass.
//!
//! Failures are typed: a lapsed probe window emits one
//! `shell_probe_fail=<step>` sidecar row per unanswered leg (ls / ps /
//! run-spawn / run-exit / bogus-refusal) beside the existing
//! `probe_answers_unmatched`/`rx_silent` classes, so a wedged RUN path
//! reads `run-spawn`/`run-exit` rather than a generic blob. Answers
//! are fragment-encoded (one `|`-fragment per con_write) so an
//! interleaved write can never false-positive, and every leg
//! re-injects on the m-TG-1 retry cadence inside `probe_window_s` —
//! TCG-slow pm registration resolves as the transient
//! `pm: door absent or epoch busy`, never as the awaited refusal.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const DOC: &str = "docs/tracku/TCG-SMOKE-2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcg-smoke-2.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const SHELL: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/spawn_contract.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const TABLE: &str = "pm/src/proc_table.rs";
    const LOADER: &str = "init/src/loader.rs";
    const BYE: &str = "user/bye/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";

    /// Every probe verb, answer marker, and row name the script greps
    /// exists verbatim in the script AND binds to the source string
    /// that produces it — the two cannot silently drift.
    #[test]
    fn probe_alphabet_match_source_strings() {
        let script = read_anchor(SCRIPT);
        // Probe commands and the ps-row census.
        for needle in [
            "PROBE_PS_ROWS=(",
            "\"registry\"",
            "\"virtio_blk_driver\"",
            "\"vfs_server\"",
            "\"console\"",
            "\"tmpfs\"",
            "\"shell\"",
            "\"bootcheck\"",
            "PROBE_RUN_CMD=\"run bye 7\"",
            "PROBE_BOGUS_CMD=\"run nosuchprobe\"",
            // Re-aim (tcg-smoke-2-r1): m-TS2-1 binds the spawn marker
            // to the ACK tail's sole-producer ` state=live` fragment;
            // n-TS2-1/n-TS2-2 re-shape the exit/bogus legs into
            // single-line predicates.
            "PROBE_RUN_SPAWN_MARKER=\"spawned |bye| pid=| state=live\"",
            "probe_run_exit_answered()",
            "PROBE_BOGUS_LINE=\"run nosuchprobe: no-such-program\"",
        ] {
            assert!(script.contains(needle), "script missing {needle:?}");
        }
        // Answer fragments are real shell writes.
        let shell = read_anchor(SHELL);
        for needle in [
            "con_write(con, b\"spawned \")",
            "b\" pid=\"",
            "b\" state=live\\r\\n\"",
            "b\"wait pid=\"",
            "b\" exited code=\"",
            "pm_err_tag(con, payload)",
            "b\"no-such-program\"",
            "processes (pm door LIST):",
            "b\"live \"",
            "con_write(con, b\"run \")",
        ] {
            assert!(shell.contains(needle), "shell lost {needle:?}");
        }
        // The row census names are init's recorded spawn names with
        // `.elf` stripped — pin the strip rule and each elf source.
        let table = read_anchor(TABLE);
        assert!(
            table.contains("strip_suffix(\".elf\")"),
            "proc_table lost the .elf strip — row names would carry the suffix"
        );
        let loader = read_anchor(LOADER);
        for elf in [
            "\"virtio_blk_driver.elf\"",
            "\"vfs_server.elf\"",
            "\"console.elf\"",
            "\"tmpfs.elf\"",
            "\"shell.elf\"",
            "\"bootcheck.elf\"",
        ] {
            assert!(
                loader.contains(elf),
                "loader lost {elf} — ps row census drifted"
            );
        }
        // `run bye 7` semantics: bye parses argv[1] into the exit code
        // and calls `exit(code)` — the wire verdict is a real decode,
        // not a parked `running`.
        let bye = read_anchor(BYE);
        for needle in ["args.arg(1)", "exit(code)", "[BYE] exit code="] {
            assert!(bye.contains(needle), "bye lost {needle:?}");
        }
        // The door's typed refusal the bogus leg awaits is the
        // contract's own code, served on RUNV's member-resolve miss.
        let contract = read_anchor(CONTRACT);
        for needle in [
            "SPAWN_OP_RUNV",
            "SPAWN_ERR_NO_SUCH_PROGRAM",
            "SPAWN_STATE_LIVE",
        ] {
            assert!(contract.contains(needle), "contract lost {needle:?}");
        }
        let door = read_anchor(DOOR);
        assert!(
            door.contains("SPAWN_ERR_NO_SUCH_PROGRAM"),
            "door lost the no-such-program refusal"
        );
        // spawn_wait's bounded STATUS repoll is what turns the child's
        // terminal record into the `wait pid=N exited code=7` verdict.
        let urt = read_anchor(URT);
        for needle in ["pub fn spawn_wait", "SPAWN_WAIT_POLLS", "SpawnWait::Exited"] {
            assert!(urt.contains(needle), "userland_rt lost {needle:?}");
        }
    }

    /// The phase is bounded by its own budget inside --timeout: probes
    /// inject once (the m-TG-1 latch), re-ask on the retry cadence,
    /// and the completion predicate requires every leg — ls headers,
    /// ps header, ps rows, spawn+exit verdicts, and the typed refusal.
    #[test]
    fn probe_phase_bounded_and_complete() {
        let script = read_anchor(SCRIPT);
        for needle in [
            "probe_window_s=\"${TCG_SMOKE_PROBE_TIMEOUT:-300}\"",
            "probe_retry_s=\"${TCG_SMOKE_PROBE_RETRY:-30}\"",
            "probe_deadline=$(( now_s + probe_window_s ))",
            "printf '%s\\n' \"$PROBE_RUN_CMD\" >&8",
            "printf '%s\\n' \"$PROBE_BOGUS_CMD\" >&8",
            "probes_injected=ls,ps,$PROBE_RUN_CMD,$PROBE_BOGUS_CMD",
            "verdict=\"probes-unanswered\"",
            "probe_ps_rows_answered()",
            "probe_run_answered()",
            "probe_bogus_answered()",
        ] {
            assert!(script.contains(needle), "script missing {needle:?}");
        }
        // Completion requires ALL legs — no partial-pass shape.
        // Re-aim (tcg-smoke-2-r1): n-TS2-3 added the bounded census to
        // the ps leg; the predicate now conjuncts it.
        assert!(
            script.contains("probe_ps_rows_answered && probe_ps_census_bounded")
                && script.contains("probe_run_answered && probe_bogus_answered"),
            "completion predicate dropped a shell-probe leg"
        );
        // No fixed sleeps stand in for evidence: the run legs ride the
        // retry cadence inside probe_deadline, never a blind wait.
        let retry_arm = script
            .find("probe_next=$(( now_s + probe_retry_s ))")
            .expect("retry cadence gone");
        let after = &script[retry_arm..];
        assert!(
            after.contains("\"$PROBE_RUN_CMD\"") && after.contains("\"$PROBE_BOGUS_CMD\""),
            "run legs missing from the retry arm — a slow door would read as a wedge"
        );
        // The ps-row grep is anchored to a full live row — a `dead`
        // domain's `exit`/`fault` row or a truncated pull can never
        // satisfy it.
        assert!(
            script.contains("  pid [0-9]+ live ${n}[[:space:]]*$"),
            "ps row predicate lost the anchored live-row shape"
        );
    }

    /// Failure classes are typed and loud: a lapsed probe window names
    /// each unanswered leg as `shell_probe_fail=<step>` in the sidecar,
    /// with `run-exit` scoped to spawned-but-never-exited (distinct
    /// from `run-spawn`). None of the probe answers may collide with a
    /// FORBIDDEN pattern — a passing run must not trip the scan.
    #[test]
    fn typed_failure_alphabet() {
        let script = read_anchor(SCRIPT);
        for needle in [
            "shell_probe_fail=ls",
            "shell_probe_fail=ps",
            "shell_probe_fail=run-spawn",
            "shell_probe_fail=run-exit",
            "shell_probe_fail=bogus-refusal",
        ] {
            assert!(script.contains(needle), "script missing class {needle:?}");
        }
        // run-exit is the elif under run-spawn's failure — it only
        // fires when the spawn ACK landed but the verdict never did.
        let spawn_fail = script
            .find("shell_probe_fail=run-spawn")
            .expect("run-spawn class gone");
        let exit_fail = script
            .find("shell_probe_fail=run-exit")
            .expect("run-exit class gone");
        assert!(
            spawn_fail < exit_fail && script[spawn_fail..exit_fail].contains("elif"),
            "run-exit must be the elif under run-spawn — distinct classes"
        );
        // Forbidden-clean answers: no expected probe output carries a
        // FORBIDDEN_PATTERNS member (the bogus refusal's
        // `no-such-program`, the `exited code=7` verdict, the live
        // rows). Casing is deliberate: FAIL is uppercase-only.
        let fp = script.find("FORBIDDEN_PATTERNS=(").expect("patterns gone");
        let fend = fp + script[fp..].find("\n)").expect("patterns unterminated");
        let block = &script[fp..fend];
        for answer in [
            "no-such-program",
            "exited code=7",
            "state=live",
            "pid N live",
            "spawned bye",
        ] {
            for line in block.lines().filter_map(|l| {
                let t = l.trim();
                t.strip_prefix('"').and_then(|s| s.split('"').next()).filter(|_| t.ends_with('"'))
            }) {
                assert!(
                    !answer.contains(line),
                    "forbidden pattern {line:?} would trip on probe answer {answer:?}"
                );
            }
        }
    }

    /// The probe phase rides the existing claimed-mode injection path —
    /// no new QEMU plumbing, no second serial backend, and the run legs
    /// are inside the `probes_sent` latch (injected exactly once up
    /// front, then only via the bounded retry cadence).
    #[test]
    fn probe_rides_existing_rx_plumbing() {
        let script = read_anchor(SCRIPT);
        // The probe rides the held RX fd (&8) opened at the -chardev
        // pipe backend — no new serial plumbing, no monitor channel.
        for needle in ["exec 8<>\"${serial_base}.in\"", "-chardev \"pipe,id=com1"] {
            assert!(script.contains(needle), "serial plumbing lost {needle:?}");
        }
        // Every injected command targets the held RX fd (&8).
        for needle in [
            "printf 'ls\\n' >&8",
            "printf 'ps\\n' >&8",
            "printf '%s\\n' \"$PROBE_RUN_CMD\" >&8",
            "printf '%s\\n' \"$PROBE_BOGUS_CMD\" >&8",
        ] {
            assert!(script.contains(needle), "injection lost {needle:?}");
        }
        // Injection happens inside the claimed-mode latch arm.
        let latch = script
            .find("if [[ \"$all_seen\" -eq 1 && \"$probes_sent\" -eq 0 ]]")
            .expect("probe latch gone");
        let arm = &script[latch..];
        assert!(
            arm.contains("printf '%s\\n' \"$PROBE_RUN_CMD\""),
            "run probe not inside the first-injection latch"
        );
        // The latch is still single-shot.
        assert_eq!(
            script.matches("probes_sent=1").count(),
            1,
            "probes_sent latched more than once"
        );
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_tcg_smoke2;"), "MODS missing");
        assert!(successor_admits("| tcg-smoke-2 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_tcg_smoke2;"
                || crate::successor_admits(last_mod.trim()),
            "r_tcg_smoke2 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| tcg-smoke-2 |"), "ledger row missing");
        let doc = read_anchor(DOC);
        for needle in [
            "shell-probe",
            "run bye 7",
            "no-such-program",
            "shell_probe_fail",
            "TCG",
        ] {
            assert!(doc.contains(needle), "TCG-SMOKE-2.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        // The live serial evidence rides the lane (force-added past
        // the *.log gitignore, per evidence-runs convention) — and it
        // is content-pinned, not just existence-pinned. Re-aim
        // (tcg-smoke-2-r1): m-TS2-2 closed — the log must carry every
        // probe answer the lane asserts (a stale/empty/truncated log
        // can no longer pass).
        let serial = read_anchor("kernel/logs/solo-integration/tcg-smoke-2.serial.log");
        for needle in [
            "spawned bye pid=",
            " state=live",
            " exited code=7",
            "run nosuchprobe: no-such-program",
        ] {
            assert!(
                serial.contains(needle),
                "serial evidence lost {needle:?}"
            );
        }
        // All seven live seed rows, in the pm-door LIST shape.
        for row in [
            "registry",
            "virtio_blk_driver",
            "vfs_server",
            "console",
            "tmpfs",
            "shell",
            "bootcheck",
        ] {
            let suffix = format!(" live {row}");
            assert!(
                serial
                    .lines()
                    .any(|l| l.trim_end().starts_with("  pid ") && l.trim_end().ends_with(&suffix)),
                "serial evidence lost the live row for {row}"
            );
        }
    }
}
