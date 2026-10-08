//! Lane `rev/tcg-smoke-2` (r_rev_tcg_smoke2_1): hostile review of the
//! merged `feat/tcg-smoke-2` shell-probe phase (squash `eb06d217`,
//! merge `b268b2ed` on `hoplite/parion-f1e092d0`; gate
//! `tools/check-boot-smoke.sh`, doc `docs/tracku/TCG-SMOKE-2.md`, pins
//! `r_tcg_smoke2.rs`). Report of record:
//! `docs/audits/REV-TCG-SMOKE-2-1.md`.
//!
//! Verdict SOUND — `0c/0M/2m/4n`: the composite verdict cannot pass
//! without the probed capabilities actually working — the `ps` live
//! rows print only inside `pm_ps`'s LIST-pull callback, `wait pid=N
//! exited code=7` only from the shell's atomic verdict write after a
//! real RUNV+exit, and `no-such-program` only past the door's typed
//! member-resolve refusal; the committed serial log's sha256 matches
//! the boot-smoke sidecar. Sound pins hold the verified machinery;
//! the defect pins asserted the FIXED shape and failed on the
//! pre-corrective tree — corr/tcg-smoke-2-r1 landed the fixes and
//! re-derived these pins at repaired truth:
//!
//!   m-TS2-1  `PROBE_RUN_SPAWN_MARKER="spawned |bye| pid="` was not
//!            bound to the spawn-ACK write: `spawned ` matched
//!            pre-prompt boot lines, `bye` the injected command's own
//!            echo (`veridian> run bye 7` is the first `bye` on the
//!            wire, serial log:495), and ` pid=` the wait verdict's
//!            own `wait pid=` (:497). CLOSED — the marker now carries
//!            ` state=live` (sole producer: the ACK tail write).
//!   m-TS2-2  the committed serial evidence was pinned by
//!            `is_file()` alone — a stale/empty log passed every host
//!            pin. CLOSED — `r_tcg_smoke2.rs` `read_anchor`s the log
//!            and asserts every probe answer lives in it.
//!   n-TS2-1  CLOSED — the exit verdict is matched on ONE line with
//!            its pid bound to a `spawned bye pid=N state=live` ACK;
//!            a `running`/`lapsed` verdict plus a later
//!            ` exited code=7` can no longer compose.
//!   n-TS2-2  CLOSED — the bogus refusal is a single tail-anchored
//!            line (`run nosuchprobe: no-such-program`); the `: `/refusal
//!            fragments can no longer float across lines.
//!   n-TS2-3  CLOSED — the ps census is bounded: a live row outside
//!            the seed set + `bye` fails loud via `ps_census_extra=`.
//!   n-TS2-4  DEFERRED (documented, TCG-SMOKE-2.md): TCG-timing
//!            residual — the exit leg needs `bye` dead inside
//!            `spawn_wait`'s in-guest `SPAWN_WAIT_POLLS` repoll bound;
//!            a slower host fails loud as `run-exit`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const SHELL: &str = "shell/src/main.rs";
    const BYE: &str = "user/bye/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const REVIEWED_PINS: &str = "kernel/tests/r01a-host/src/r_tcg_smoke2.rs";
    const SERIAL: &str = "kernel/logs/solo-integration/tcg-smoke-2.serial.log";
    const AUDIT: &str = "docs/audits/REV-TCG-SMOKE-2-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-tcg-smoke-2.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The `ps` leg proves the LIST pull: the header and every live
    /// row print only inside `pm_ps` after the door's LIST ACK — the
    /// pm-absent fallback emits a disjoint shape
    /// (`domains by registry probe` + `registered`/`absent`) that can
    /// never satisfy `  pid N live <name>`, and no other wire producer
    /// writes `live ` rows.
    #[test]
    fn sound_ps_rows_prove_list_pull() {
        let shell = read_anchor(SHELL);
        let pm_ps = shell
            .find("fn pm_ps(con: u64) -> bool")
            .expect("pm_ps gone");
        let after = &shell[pm_ps..];
        // Header prints inside pm_ps, before the pull — on the
        // door-serving path only.
        let header = after
            .find("con_line(con, \"processes (pm door LIST):\")")
            .expect("LIST header print gone");
        assert!(
            after[..header].contains("SPAWN_OP_LIST"),
            "header prints without a LIST call on the epoch"
        );
        // Rows are emitted only by the pull callback through
        // pm_row_print — a truncated pull leaves a partial table.
        assert!(
            after.contains("pm_row_print(con, &row_buf)"),
            "rows no longer ride the pull callback"
        );
        // The `live ` state tag has a single producer site.
        assert_eq!(
            shell.matches("b\"live \"").count(),
            1,
            "live-row tag produced at more than one site"
        );
        // The fallback path's shape can never satisfy the row regex.
        assert!(
            shell.contains("\"domains by registry probe (no thread door - R-U-6):\""),
            "fallback header drifted"
        );
        assert!(
            shell.contains("if up { \"registered\" } else { \"absent\" }"),
            "fallback rows must stay `registered`/`absent`, never `live`"
        );
        let script = read_anchor(SCRIPT);
        for needle in [
            "probe_ps_rows_answered()",
            "\"registry\"",
            "\"virtio_blk_driver\"",
            "\"vfs_server\"",
            "\"console\"",
            "\"tmpfs\"",
            "\"shell\"",
            "\"bootcheck\"",
            "  pid [0-9]+ live ${n}[[:space:]]*$",
        ] {
            assert!(script.contains(needle), "script lost {needle:?}");
        }
    }

    /// The run leg's verdict has a single producer and the log cannot
    /// carry stale bytes: the script truncates the serial log before
    /// splicing QEMU's pipe output into it, ` exited code=` exists
    /// only in `pm_wait_report`'s atomic write, and `bye`'s own
    /// `[BYE] exit code=` line is SYS_PRINT (ring-diverted post-claim)
    /// and lacks the `d` regardless.
    #[test]
    fn sound_run_verdict_provenance_fresh_log() {
        let script = read_anchor(SCRIPT);
        let trunc = script.find(": > \"$log_path\"").expect("log truncate gone");
        let splice = script
            .find("\"${serial_base}.out\" >> \"$log_path\"")
            .expect("serial splice gone");
        assert!(
            trunc < splice,
            "serial log must be truncated before the QEMU pipe splice"
        );
        let shell = read_anchor(SHELL);
        // The verdict composes `wait pid=` + ` exited code=` inside
        // pm_wait_report — the only ` exited code=` producer on the
        // wire (single atomic write per verdict).
        let wr = shell
            .find("fn pm_wait_report(")
            .expect("pm_wait_report gone");
        let wr_body = &shell[wr..wr + 2600];
        for needle in ["b\"wait pid=\"", "b\" exited code=\"", "SpawnWait::Exited"] {
            assert!(wr_body.contains(needle), "verdict write lost {needle:?}");
        }
        assert_eq!(
            shell.matches("b\" exited code=\"").count(),
            1,
            "exited-code fragment gained a second producer"
        );
        // bye parses argv[1] into the exit code and calls exit() —
        // ` exited code=7` therefore requires a real RUNV+exit.
        let bye = read_anchor(BYE);
        for needle in ["args.arg(1)", "exit(code)", "[BYE] exit code="] {
            assert!(bye.contains(needle), "bye lost {needle:?}");
        }
    }

    /// `marker_span` is fail-closed against a mid-fragment splice: each
    /// `|`-fragment must appear whole at a non-decreasing line — a
    /// splice inside a write destroys the fragment bytes and the leg
    /// re-injects on the bounded retry cadence until the window lapses.
    #[test]
    fn sound_marker_span_fail_closed_and_retry() {
        let script = read_anchor(SCRIPT);
        for needle in [
            "read -ra frags <<< \"$marker\"",
            "'$1>=p{print $1;exit}'",
            "wire_has_marker() { [[ -n \"$(marker_span \"$1\" 1)\" ]]; }",
            "probe_run_answered()",
            "probe_bogus_answered()",
        ] {
            assert!(
                script.contains(needle),
                "marker_span machinery lost {needle:?}"
            );
        }
        // Every unanswered leg re-injects inside the retry arm —
        // TCG-slow pm registration resolves as the transient
        // `pm: door absent or epoch busy`, never the awaited refusal.
        let arm = script
            .find("probe_next=$(( now_s + probe_retry_s ))\n            probe_retries=")
            .expect("retry arm gone");
        let after = &script[arm..];
        for needle in [
            "\"$PROBE_RUN_CMD\"",
            "\"$PROBE_BOGUS_CMD\"",
            "probe_ps_rows_answered",
        ] {
            assert!(after.contains(needle), "retry arm dropped {needle:?}");
        }
        let shell = read_anchor(SHELL);
        assert!(
            shell.contains("refuse_line(con, \"pm: door absent or epoch busy\")"),
            "transient door-absent refusal drifted"
        );
    }

    /// The typed failure alphabet covers every leg, and `run-exit` is
    /// the elif under `run-spawn` — a wedge that leaves `exited code=7`
    /// unprinted (`running`/`lapsed`/`faulted`/`refused`/silence)
    /// names itself `run-exit`, distinct from a door that never ACK'd.
    #[test]
    fn sound_typed_alphabet_and_completion() {
        let script = read_anchor(SCRIPT);
        for class in [
            "shell_probe_fail=ls",
            "shell_probe_fail=ps",
            "shell_probe_fail=run-spawn",
            "shell_probe_fail=run-exit",
            "shell_probe_fail=bogus-refusal",
        ] {
            assert!(script.contains(class), "missing class {class:?}");
        }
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
        // Completion requires every leg — no partial-pass shape.
        /* Re-aim (tcg-smoke-2-r1): n-TS2-3 conjuncted the bounded
        census into the ps leg of the completion predicate. */
        assert!(
            script.contains("probe_ps_rows_answered && probe_ps_census_bounded")
                && script.contains("probe_run_answered && probe_bogus_answered"),
            "completion predicate dropped a shell-probe leg"
        );
        // The held RX fd serves probes only: every `>&8` write precedes
        // the cleanup close — probing cannot corrupt a later phase.
        let close = script.find("exec 8>&-").expect("fd close gone");
        let last_inject = script.rfind(">&8").expect("no &8 writes");
        assert!(
            last_inject < close,
            "an injection site sits after the fd close"
        );
    }

    /// m-TS2-1 defect pin — CLOSED by corr/tcg-smoke-2-r1: the spawn
    /// marker carries ` state=live`, a fragment only the ACK tail
    /// write produces (sole producer: shell's
    /// `b" pid="…" state=live\r\n"` tail). Before the fix `spawned `
    /// matched boot lines, `bye` the command echo, and ` pid=`
    /// `wait pid=` — a mangled/absent ACK still passed whenever any
    /// `wait pid=` landed.
    /* Re-aim (tcg-smoke-2-r1): defect pin re-derived at merged truth —
    binds the FIXED shape; the ` state=live` fragment must stay. */
    #[test]
    fn defect_spawn_marker_not_bound_to_ack() {
        let script = read_anchor(SCRIPT);
        let m = script
            .find("PROBE_RUN_SPAWN_MARKER=")
            .expect("spawn marker gone");
        let line_end = m + script[m..].find('\n').expect("marker unterminated");
        let line = &script[m..line_end];
        assert!(
            line.contains("state=live"),
            "m-TS2-1 regression: spawn marker borrowable from echo + wait verdict"
        );
    }

    /// m-TS2-2 defect pin — CLOSED by corr/tcg-smoke-2-r1: the lane's
    /// core evidence is now content-pinned — `r_tcg_smoke2.rs`
    /// `read_anchor`s the committed serial log and asserts the probe
    /// answers live in it, not `anchor_path().is_file()` alone.
    /* Re-aim (tcg-smoke-2-r1): defect pin re-derived at merged truth —
    binds the FIXED shape; the read_anchor content pin must stay. */
    #[test]
    fn defect_serial_log_content_pinned() {
        let pins = read_anchor(REVIEWED_PINS);
        assert!(
            pins.lines()
                .any(|l| l.contains("read_anchor(") && l.contains("serial.log")),
            "m-TS2-2 regression: serial log pinned for existence only"
        );
        // The content pin asserts the answers, not just the read —
        // the run leg's verdict + refusal must be among them.
        assert!(
            pins.contains("run nosuchprobe: no-such-program") && pins.contains("exited code=7"),
            "m-TS2-2: content pin does not assert the probe answers"
        );
    }

    /// Nit bindings — re-derived at repaired truth by
    /// corr/tcg-smoke-2-r1: the exit verdict is matched on ONE line
    /// with its pid bound to a `spawned bye pid=N state=live` ACK
    /// (n-TS2-1); the bogus refusal is a single tail-anchored line,
    /// unsatisfiable by the transient `: ` fragment or another run's
    /// refusal tail (n-TS2-2); the ps census is bounded — a live row
    /// outside the seed set + `bye` fails loud (n-TS2-3).
    /// `SPAWN_WAIT_POLLS` stays the in-guest repoll bound a slow `bye`
    /// can outlive into `running`/`lapsed` (n-TS2-4 — deferred,
    /// documented in TCG-SMOKE-2.md).
    #[test]
    fn nits_bound_at_current_truth() {
        let script = read_anchor(SCRIPT);
        /* Re-aim (tcg-smoke-2-r1): nit pins re-derived at merged
        truth — bind the repaired shapes. */
        for needle in [
            "probe_run_exit_answered()",
            "spawned bye pid=[0-9]+ state=live[[:space:]]*$",
            "wait pid=${pid} exited code=7[[:space:]]*$",
            "PROBE_BOGUS_LINE=\"run nosuchprobe: no-such-program\"",
            "probe_ps_census_bounded()",
            "for n in \"${PROBE_PS_ROWS[@]}\" bye; do",
        ] {
            assert!(script.contains(needle), "nit shape drifted: {needle:?}");
        }
        let urt = read_anchor(URT);
        for needle in [
            "SPAWN_WAIT_POLLS",
            "SpawnWait::Running",
            "SpawnWait::Lapsed",
        ] {
            assert!(urt.contains(needle), "userland_rt lost {needle:?}");
        }
        // The committed wire evidence itself (sha256 matches the
        // lane's boot-smoke sidecar: verified this review).
        let serial = read_anchor(SERIAL);
        for needle in [
            "veridian> run bye 7",
            "spawned bye pid=8 state=live",
            "wait pid=8 exited code=7",
            "run nosuchprobe: no-such-program",
            "  pid 7 live bootcheck",
        ] {
            assert!(serial.contains(needle), "serial evidence lost {needle:?}");
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_rev_tcg_smoke2_1;"),
            "MODS missing"
        );
        assert!(successor_admits("| rev-tcg-smoke-2 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_tcg_smoke2_1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_tcg_smoke2_1 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| rev-tcg-smoke-2 |"), "ledger row missing");
        let doc = read_anchor(AUDIT);
        for needle in [
            "SOUND",
            "m-TS2-1",
            "m-TS2-2",
            "n-TS2-3",
            "marker_span",
            "shell_probe_fail",
        ] {
            assert!(
                doc.contains(needle),
                "REV-TCG-SMOKE-2-1.md missing {needle:?}"
            );
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            anchor_path(SERIAL).is_file(),
            "reviewed lane's serial evidence file missing"
        );
    }
}
