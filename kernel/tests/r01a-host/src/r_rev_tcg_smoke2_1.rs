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
//! defect pins assert the FIXED shape and fail on this tree — a
//! corrective edits the gate/pins, not this file:
//!
//!   m-TS2-1  `PROBE_RUN_SPAWN_MARKER="spawned |bye| pid="` is not
//!            bound to the spawn-ACK write: `spawned ` matches
//!            pre-prompt boot lines, `bye` matches the injected
//!            command's own echo (`veridian> run bye 7` is the first
//!            `bye` on the wire, serial log:495), and ` pid=` matches
//!            the wait verdict's own `wait pid=` (:497). A mangled or
//!            absent `spawned bye pid=N state=live` line still
//!            satisfies the leg whenever a `wait pid=` lands — the
//!            documented "one fragment per con_write ⇒ splice can
//!            never false-positive" claim does not hold here, and
//!            `shell_probe_fail=run-spawn` can never name that shape.
//!            Fix: give the marker a fragment only the ACK tail
//!            produces (` state=live`).
//!   m-TS2-2  the committed serial evidence is pinned by `is_file()`
//!            alone — `r_tcg_smoke2.rs` never reads a byte of
//!            tcg-smoke-2.serial.log, so a stale/empty log passes
//!            every host pin. Fix: `read_anchor` the log and assert
//!            the probe answers live in it.
//!   n-TS2-1  `wait pid=| exited code=7` splits one atomic con_write
//!            into two fragments (no tolerance gained) and never binds
//!            the wait pid to the spawned pid — a `running`/`lapsed`
//!            verdict plus a later ` exited code=7` composes.
//!   n-TS2-2  the bogus marker's `: `/`no-such-program` fragments can
//!            source from other lines (`pm: door absent …` supplies
//!            `: `; another run's `run <name>: no-such-program` the
//!            tail) — a stray refusal can complete the leg, but only
//!            when the run leg already fails independently.
//!   n-TS2-3  `probe_ps_rows_answered` is a ≥7 lower bound, not an
//!            exact census — an extra live row (pm self-row, a dead
//!            domain mis-recorded live, a live `bye` on a retried
//!            pull) passes silently; the row regex anchors the tail
//!            only.
//!   n-TS2-4  TCG-timing residual: the exit leg needs `bye` dead
//!            inside `spawn_wait`'s in-guest `SPAWN_WAIT_POLLS` repoll
//!            bound — a slower host prints `running`/`lapsed` and
//!            fails loud (run-exit); retries spawn a fresh pid rather
//!            than re-poll, so recovery is probabilistic.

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
        let pm_ps = shell.find("fn pm_ps(con: u64) -> bool").expect("pm_ps gone");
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
        let wr = shell.find("fn pm_wait_report(").expect("pm_wait_report gone");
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
            assert!(script.contains(needle), "marker_span machinery lost {needle:?}");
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
        assert!(
            script.contains(
                "probe_ps_rows_answered && probe_run_answered && probe_bogus_answered"
            ),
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

    /// m-TS2-1 defect pin (FAILS until fixed): the spawn marker must
    /// carry a fragment only the ACK tail write produces. On this tree
    /// `spawned ` matches boot lines, `bye` matches the command echo,
    /// and ` pid=` matches `wait pid=` — the leg must pin
    /// ` state=live` (sole producer: the ACK tail write).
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
            "m-TS2-1: spawn marker still borrowable from echo + wait verdict"
        );
    }

    /// m-TS2-2 defect pin (FAILS until fixed): the lane's core evidence
    /// must be content-pinned — `r_tcg_smoke2.rs` must `read_anchor`
    /// the committed serial log, not just `anchor_path().is_file()` it.
    #[test]
    fn defect_serial_log_content_pinned() {
        let pins = read_anchor(REVIEWED_PINS);
        assert!(
            pins
                .lines()
                .any(|l| l.contains("read_anchor(") && l.contains("serial.log")),
            "m-TS2-2: serial log still pinned for existence only"
        );
    }

    /// Nit bindings at current truth: the exit marker splits one
    /// atomic write and never binds pids (n-TS2-1); the bogus marker's
    /// `: ` fragment is satisfiable by the transient absent answer
    /// (n-TS2-2); the ps-row check is a per-row lower bound with a
    /// tail-only anchor (n-TS2-3); `SPAWN_WAIT_POLLS` is the in-guest
    /// repoll bound a slow `bye` can outlive into `running`/`lapsed`
    /// (n-TS2-4). A corrective may re-shape these — re-derive in place.
    #[test]
    fn nits_bound_at_current_truth() {
        let script = read_anchor(SCRIPT);
        for needle in [
            "PROBE_RUN_EXIT_MARKER=\"wait pid=| exited code=7\"",
            "PROBE_BOGUS_MARKER=\"run |nosuchprobe|: |no-such-program\"",
            "for n in \"${PROBE_PS_ROWS[@]}\"; do",
        ] {
            assert!(script.contains(needle), "nit shape drifted: {needle:?}");
        }
        let urt = read_anchor(URT);
        for needle in ["SPAWN_WAIT_POLLS", "SpawnWait::Running", "SpawnWait::Lapsed"] {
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
        assert!(successor_admits("pub mod r_rev_tcg_smoke2_1;"), "MODS missing");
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
            assert!(doc.contains(needle), "REV-TCG-SMOKE-2-1.md missing {needle:?}");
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
