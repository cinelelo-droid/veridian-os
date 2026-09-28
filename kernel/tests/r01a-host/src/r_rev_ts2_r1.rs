//! Lane `rev/tcg-smoke-2-r1` (r_rev_ts2_r1): hostile review of the
//! merged `corr/tcg-smoke-2-r1` corrective (squash `7d127ee7`, merge
//! `41e2c168` on `hoplite/parion-f1e092d0`; gate
//! `tools/check-boot-smoke.sh`, pins `r_tcg_smoke2_r1.rs`, re-derived
//! review pins `r_rev_tcg_smoke2_1.rs`, wire evidence
//! `kernel/logs/solo-integration/tcg-smoke-2-r1.serial.log`). Report
//! of record: `docs/audits/REV-TCG-SMOKE-2-R1.md`.
//!
//! Verdict SOUND — `0c/0M/1m/2n`: ` state=live` is produced only by
//! the spawn-ACK tail write (`shell/src/main.rs` `b" state=live\r\n"`
//! under `SPAWN_OP_ACK`), the exit verdict is one-line pid-bound to an
//! ACK'd pid, the ps census fails on foreign live-row names, and the
//! re-derived defect pins fail on the `58868683` pre-fix tree
//! (verified this lane). The minor re-opens m-TS2-2's evidence class
//! on the corrective's own serial log:
//!
//!   m-TS2R1-1 (defect pin, FAILS until fixed) — the lane's own
//!            `tcg-smoke-2-r1.serial.log` is pinned by
//!            `anchor_path().is_file()` alone and the sidecar binds no
//!            `log_sha256=` — a stale/empty/forged r1 log passes every
//!            host pin, the exact class closed for the reviewed log.
//!   n-TS2R1-1  the sole-producer census counts `b" state=live`
//!            literals in `shell/src/main.rs` only — a producer in
//!            another file or a differently-shaped literal evades it.
//!   n-TS2R1-2  `probe_ps_census_extra` bounds live rows by NAME — a
//!            live row under an extra/duplicate pid carrying a seeded
//!            name (`  pid 99 live registry`) passes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const SHELL: &str = "shell/src/main.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_tcg_smoke2_r1.rs";
    const REVIEW_PINS: &str = "kernel/tests/r01a-host/src/r_rev_tcg_smoke2_1.rs";
    const SERIAL: &str = "kernel/logs/solo-integration/tcg-smoke-2-r1.serial.log";
    const AUDIT: &str = "docs/audits/REV-TCG-SMOKE-2-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-tcg-smoke-2-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// m-TS2-1 closure holds at mechanism level: ` state=live` has a
    /// single wire producer — the `b" pid="…" state=live\r\n"` tail
    /// assembled inside `cmd_run`'s `SPAWN_OP_ACK` arm — and the
    /// committed r1 log carries it exactly once, on the bye ACK line
    /// (no boot line, echo, or verdict can supply it).
    #[test]
    fn sound_state_live_single_ack_producer() {
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.matches("b\" state=live").count(),
            1,
            "state=live gained a second producer site"
        );
        let run = shell.find("fn cmd_run(").expect("cmd_run gone");
        let live = shell
            .find("let live = b\" state=live\\r\\n\";")
            .expect("ACK tail write lost the state=live fragment");
        let wait = shell
            .find("pm_wait_report(con, ep, payload)")
            .expect("wait report call gone");
        assert!(
            run < live && live < wait,
            "state=live write must sit inside cmd_run's ACK arm"
        );
        let script = read_anchor(SCRIPT);
        let m = script
            .find("PROBE_RUN_SPAWN_MARKER=")
            .expect("spawn marker gone");
        let eol = m + script[m..].find('\n').expect("marker unterminated");
        assert_eq!(
            &script[m..eol],
            "PROBE_RUN_SPAWN_MARKER=\"spawned |bye| pid=| state=live\"",
            "spawn marker lost the ACK-tail fragment"
        );
        // The committed wire evidence: one occurrence, the ACK line.
        let serial = read_anchor(SERIAL);
        assert_eq!(
            serial.matches("state=live").count(),
            1,
            "r1 serial carries state=live outside the bye ACK"
        );
        assert!(
            serial
                .lines()
                .any(|l| l.trim_end() == "spawned bye pid=8 state=live"),
            "r1 serial lost the anchored ACK line"
        );
    }

    /// n-TS2-1 closure holds: the exit verdict is matched on ONE
    /// anchored line with the pid bound to a `spawned bye pid=N
    /// state=live` ACK — `[0-9]+` is width-free, the
    /// space-terminated `${pid}` cannot prefix-collide, and the leg
    /// conjuncts spawn marker AND pid-bound verdict.
    #[test]
    fn sound_exit_verdict_pid_bound_one_line() {
        let script = read_anchor(SCRIPT);
        for needle in [
            "probe_run_exit_answered()",
            "spawned bye pid=[0-9]+ state=live[[:space:]]*$",
            "wait pid=${pid} exited code=7[[:space:]]*$",
            "wire_has_marker \"$PROBE_RUN_SPAWN_MARKER\" && probe_run_exit_answered",
        ] {
            assert!(script.contains(needle), "exit leg lost {needle:?}");
        }
        // run-exit stays the elif under run-spawn.
        let spawn_fail = script
            .find("shell_probe_fail=run-spawn")
            .expect("run-spawn class gone");
        let exit_fail = script
            .find("shell_probe_fail=run-exit")
            .expect("run-exit class gone");
        assert!(
            spawn_fail < exit_fail && script[spawn_fail..exit_fail].contains("elif"),
            "run-exit must remain the elif under run-spawn"
        );
        // The only `wait pid=` producer stays pm_wait_report's atomic
        // write — one site, ACK-arm only.
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.matches("b\"wait pid=\"").count(),
            1,
            "wait verdict gained a second producer"
        );
    }

    /// n-TS2-2 + n-TS2-3 closures hold: the bogus refusal is a single
    /// tail-anchored line and the ps census is bounded by name set with
    /// a `ps_census_extra=` sidecar offender row, conjuncted into both
    /// the completion predicate and the `ps` failure class.
    #[test]
    fn sound_bogus_line_and_bounded_census() {
        let script = read_anchor(SCRIPT);
        for needle in [
            "PROBE_BOGUS_LINE=\"run nosuchprobe: no-such-program\"",
            "probe_bogus_answered() { grep -aqE \"${PROBE_BOGUS_LINE}",
            "probe_ps_census_extra()",
            "probe_ps_census_bounded()",
            "  pid [0-9]+ live [^[:space:]]+",
            "for n in \"${PROBE_PS_ROWS[@]}\" bye; do",
            "ps_census_extra=",
            "probe_ps_rows_answered && probe_ps_census_bounded",
            "probe_run_answered && probe_bogus_answered",
        ] {
            assert!(script.contains(needle), "script lost {needle:?}");
        }
        // All seven seed rows live in the committed r1 evidence.
        let serial = read_anchor(SERIAL);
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
                "r1 serial lost the live row for {row}"
            );
        }
        for needle in [
            "wait pid=8 exited code=7",
            "run nosuchprobe: no-such-program",
        ] {
            assert!(serial.contains(needle), "r1 serial lost {needle:?}");
        }
    }

    /// The re-derivation is non-vacuous: the pre-fix marker shapes are
    /// gone from the script (the re-derived defect pins bind the FIXED
    /// shape — verified FAIL on the `58868683` worktree this lane) and
    /// the review pins carry their `Re-aim (tcg-smoke-2-r1)` marks.
    #[test]
    fn sound_rederivation_nonvacuous() {
        let script = read_anchor(SCRIPT);
        for gone in [
            "PROBE_RUN_SPAWN_MARKER=\"spawned |bye| pid=\"",
            "PROBE_RUN_EXIT_MARKER=",
            "PROBE_BOGUS_MARKER=",
        ] {
            assert!(
                !script.contains(gone),
                "pre-fix marker shape still present: {gone:?}"
            );
        }
        let rev = read_anchor(REVIEW_PINS);
        for needle in [
            "Re-aim (tcg-smoke-2-r1)",
            "defect_spawn_marker_not_bound_to_ack",
            "defect_serial_log_content_pinned",
        ] {
            assert!(rev.contains(needle), "review pins lost {needle:?}");
        }
        // Log freshness machinery still intact: truncate before splice.
        let trunc = script.find(": > \"$log_path\"").expect("log truncate gone");
        let splice = script
            .find("\"${serial_base}.out\" >> \"$log_path\"")
            .expect("serial splice gone");
        assert!(trunc < splice, "serial log must truncate before splice");
    }

    /// m-TS2R1-1 defect pin (FAILS until fixed): the lane's own serial
    /// evidence must be content-pinned like the reviewed log it
    /// repaired — `read_anchor` the r1 log asserting the probe answers,
    /// and bind `log_sha256=` in the sidecar.
    #[test]
    fn defect_r1_serial_evidence_unpinned() {
        let pins = read_anchor(CORR_PINS);
        assert!(
            pins
                .lines()
                .any(|l| l.contains("read_anchor(") && l.contains("tcg-smoke-2-r1")),
            "m-TS2R1-1: r1 serial log still pinned for existence only"
        );
        assert!(
            pins.contains("wait pid=") && pins.contains("no-such-program"),
            "m-TS2R1-1: r1 serial content pin must assert the probe answers"
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/tcg-smoke-2-r1.cmd.txt");
        assert!(
            sidecar.contains("log_sha256="),
            "m-TS2R1-1: r1 sidecar binds no log sha256"
        );
    }

    /// Nit bindings at current truth: the sole-producer census is
    /// scoped to the `b" state=live` literal in SHELL only (n-TS2R1-1),
    /// and the census bound compares row NAMES against seeds ∪ `bye`,
    /// not pid sets (n-TS2R1-2). A corrective may re-shape these —
    /// re-derive in place.
    #[test]
    fn nits_bound_at_current_truth() {
        let corr = read_anchor(CORR_PINS);
        for needle in [
            "shell.matches(\"b\\\" state=live\").count()",
            "anchor_path(SERIAL).is_file()",
        ] {
            assert!(corr.contains(needle), "corr pins lost {needle:?}");
        }
        let script = read_anchor(SCRIPT);
        for needle in [
            "[[ \"$name\" == \"$n\" ]]",
            "| awk '{print $4}' | sort -u",
        ] {
            assert!(script.contains(needle), "census bound shape drifted: {needle:?}");
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_rev_ts2_r1;"), "MODS missing");
        assert!(successor_admits("| rev-tcg-smoke-2-r1 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_ts2_r1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_ts2_r1 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| rev-tcg-smoke-2-r1 |"), "ledger row missing");
        let doc = read_anchor(AUDIT);
        for needle in [
            "SOUND",
            "m-TS2R1-1",
            "n-TS2R1-1",
            "n-TS2R1-2",
            "41e2c168",
            "58868683",
        ] {
            assert!(doc.contains(needle), "REV-TCG-SMOKE-2-R1.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            anchor_path(SERIAL).is_file(),
            "reviewed lane's r1 serial evidence file missing"
        );
    }
}
