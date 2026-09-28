//! Lane `corr/tcg-smoke-2-r1` (r_tcg_smoke2_r1): corrective closing
//! REV-TCG-SMOKE-2-1's two minors (+ three nits) on
//! `tools/check-boot-smoke.sh` — a tools/gate lane, zero kernel or
//! userland production bytes.
//!
//!   m-TS2-1 CLOSED — `PROBE_RUN_SPAWN_MARKER` was
//!            `spawned |bye| pid=`: every fragment borrowable
//!            (`spawned ` from pre-prompt boot lines, `bye` from the
//!            injected command's own echo, ` pid=` from the wait
//!            verdict's `wait pid=`). The marker now ends in
//!            ` state=live` — the sole producer is the spawn-ACK tail
//!            write (`b" pid="…" state=live\r\n"`), so the leg cannot
//!            pass with the ACK line mangled or absent, and
//!            `shell_probe_fail=run-spawn` names that shape.
//!   m-TS2-2 CLOSED — the committed serial evidence was pinned by
//!            `anchor_path().is_file()` alone. `r_tcg_smoke2.rs` now
//!            `read_anchor`s the log and asserts the probe answers
//!            (spawn ACK, exit verdict, typed refusal, all seven
//!            live seed rows) are in it.
//!   n-TS2-1 CLOSED — the exit marker split one atomic con_write into
//!            two fragments and never bound the pid. The leg now
//!            asserts `wait pid=N exited code=7` on ONE line where N
//!            is a pid a `spawned bye pid=N state=live` ACK actually
//!            carried (`probe_run_exit_answered`) — a `running`/
//!            `lapsed` verdict plus a stray ` exited code=7` can no
//!            longer compose a pass cross-line or cross-pid.
//!   n-TS2-2 CLOSED — the bogus marker's `: `/`no-such-program`
//!            fragments could float across lines. The leg is now a
//!            single tail-anchored line
//!            `run nosuchprobe: no-such-program` — the command echo
//!            (`veridian> run nosuchprobe`) and the transient
//!            `pm: door absent or epoch busy` `: ` fragment can never
//!            satisfy it.
//!   n-TS2-3 CLOSED — `probe_ps_rows_answered` was a ≥7 lower bound;
//!            `probe_ps_census_bounded` now fails loud on any live row
//!            outside the seed set + `bye` (a pm self-row or a dead
//!            domain mis-recorded `live`), recorded as
//!            `ps_census_extra=` in the sidecar.
//!   n-TS2-4 DEFERRED (documented in TCG-SMOKE-2.md) — TCG-timing
//!            residual: `bye` must die inside `spawn_wait`'s in-guest
//!            `SPAWN_WAIT_POLLS` bound; a slower host fails loud as
//!            `run-exit`. The fix lives in userland_rt/pm, not the
//!            gate.
//!
//!   Re-aim (tcg-smoke-2-r2): m-TS2R1-1 closed — the r1 serial log is
//!            content-pinned (probe answers asserted) and the r1
//!            sidecar binds log_sha256=; n-TS2R1-1 bound — the
//!            sole-producer census is tree-wide over the
//!            `b" state=live` literal (census:state_live_b_literal);
//!            n-TS2R1-2 bound — the ps census also fails a pid
//!            shared by two distinct live rows.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::{current_value, successor_admits};

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const SHELL: &str = "shell/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const REVIEWED_PINS: &str = "kernel/tests/r01a-host/src/r_tcg_smoke2.rs";
    const REVIEW_PINS: &str = "kernel/tests/r01a-host/src/r_rev_tcg_smoke2_1.rs";
    const DOC: &str = "docs/tracku/TCG-SMOKE-2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcg-smoke-2-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// m-TS2-1 closed: the spawn marker carries the ACK-tail-only
    /// ` state=live` fragment, and that fragment's sole producer in
    /// the shell source is the `b" pid="…" state=live\r\n"` tail
    /// write — no boot line, echo, or wait verdict can supply it.
    #[test]
    fn m_ts2_1_spawn_marker_bound_to_ack_tail() {
        let script = read_anchor(SCRIPT);
        let m = script
            .find("PROBE_RUN_SPAWN_MARKER=")
            .expect("spawn marker gone");
        let eol = m + script[m..].find('\n').expect("marker unterminated");
        assert_eq!(
            &script[m..eol],
            "PROBE_RUN_SPAWN_MARKER=\"spawned |bye| pid=| state=live\"",
            "spawn marker must end in the ACK-tail ` state=live` fragment"
        );
        let shell = read_anchor(SHELL);
        assert_eq!(
            shell.matches("b\" state=live").count(),
            1,
            "the ` state=live` wire fragment gained a second producer — \
             the marker is borrowable again"
        );
        assert!(
            shell.contains("let live = b\" state=live\\r\\n\";"),
            "ACK tail write lost the state=live fragment"
        );
        /* Re-aim (tcg-smoke-2-r2): n-TS2R1-1 — the census guards the
           producer SET, not just the producer site: count the
           `b" state=live` literal over every .rs outside the pin
           harness (kernel/tests carries it only inside doc comments
           and needle strings — never on the wire). A producer landing
           in pm/kernel/init, or assembled under a different literal
           shape anywhere in the tree, now moves this cell. */
        let mut producers = 0usize;
        let mut stack = vec![repo_root()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("tree unreadable") {
                let p = e.expect("dirent").path();
                let s = p.to_string_lossy().replace('\\', "/");
                if p.is_dir() {
                    if !s.contains("/.git")
                        && !s.ends_with("/target")
                        && !s.contains("kernel/tests")
                    {
                        stack.push(p);
                    }
                } else if s.ends_with(".rs") && !s.contains("kernel/tests") {
                    // byte-wise: a non-UTF-8 .rs (kernel/src/test.rs)
                    // can't hide a producer either.
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    producers += bytes
                        .windows(b"b\" state=live".len())
                        .filter(|w| *w == b"b\" state=live")
                        .count();
                }
            }
        }
        assert_eq!(
            producers.to_string(),
            current_value("census:state_live_b_literal"),
            "the ` state=live` wire fragment gained a producer tree-wide — \
             the marker is borrowable again"
        );
    }

    /// m-TS2-2 closed: the reviewed lane's pins read_anchor the
    /// committed serial log and assert the probe answers live in it —
    /// existence-only pinning cannot return.
    #[test]
    fn m_ts2_2_serial_log_content_pinned() {
        let pins = read_anchor(REVIEWED_PINS);
        assert!(
            pins
                .lines()
                .any(|l| l.contains("read_anchor(") && l.contains("serial.log")),
            "r_tcg_smoke2.rs must read_anchor the committed serial log"
        );
        for needle in [
            "\"spawned bye pid=\"",
            "\" state=live\"",
            "\" exited code=7\"",
            "\"run nosuchprobe: no-such-program\"",
        ] {
            assert!(
                pins.contains(needle),
                "r_tcg_smoke2.rs content pin missing {needle:?}"
            );
        }
        // And the reviewed log itself still carries every answer.
        let serial =
            read_anchor("kernel/logs/solo-integration/tcg-smoke-2.serial.log");
        for needle in [
            "spawned bye pid=8 state=live",
            "wait pid=8 exited code=7",
            "run nosuchprobe: no-such-program",
        ] {
            assert!(serial.contains(needle), "serial lost {needle:?}");
        }
    }

    /// n-TS2-1/n-TS2-2/n-TS2-3 closed: the exit verdict is one-line and
    /// pid-bound to a spawned ACK, the bogus refusal is a single
    /// tail-anchored line, and the ps census is bounded above as well
    /// as below.
    #[test]
    fn nits_1_to_3_marker_shapes_repaired() {
        let script = read_anchor(SCRIPT);
        for needle in [
            // n-TS2-1: pid-bound single-line verdict.
            "probe_run_exit_answered()",
            "spawned bye pid=[0-9]+ state=live[[:space:]]*$",
            "wait pid=${pid} exited code=7[[:space:]]*$",
            // n-TS2-2: single-line typed refusal.
            "PROBE_BOGUS_LINE=\"run nosuchprobe: no-such-program\"",
            "probe_bogus_answered() { grep -aqE \"${PROBE_BOGUS_LINE}",
            // n-TS2-3: bounded census (+ the sidecar offender row).
            "probe_ps_census_extra()",
            "probe_ps_census_bounded()",
            "ps_census_extra=",
            "\"${PROBE_PS_ROWS[@]}\" bye",
        ] {
            assert!(script.contains(needle), "repaired shape lost {needle:?}");
        }
        // The completion predicate conjuncts the bounded census.
        assert!(
            script.contains("probe_ps_rows_answered && probe_ps_census_bounded")
                && script.contains("probe_run_answered && probe_bogus_answered"),
            "completion predicate dropped a leg"
        );
        // run-exit stays elif-scoped under run-spawn (typed alphabet).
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
    }

    /// n-TS2-4 deferred honestly: the in-guest `SPAWN_WAIT_POLLS` repoll
    /// bound is unchanged (the fix lives in userland_rt/pm), and the
    /// lane doc records the deferral.
    #[test]
    fn n_ts2_4_deferred_and_documented() {
        let urt = read_anchor(URT);
        for needle in ["SPAWN_WAIT_POLLS", "SpawnWait::Running", "SpawnWait::Lapsed"] {
            assert!(urt.contains(needle), "userland_rt lost {needle:?}");
        }
        let doc = read_anchor(DOC);
        for needle in [
            "n-TS2-4",
            "SPAWN_WAIT_POLLS",
            "run-exit",
        ] {
            assert!(doc.contains(needle), "TCG-SMOKE-2.md missing {needle:?}");
        }
        // The review pins were re-derived to the repaired truth — the
        // defect pins bind the fixed shape now.
        let rev = read_anchor(REVIEW_PINS);
        for needle in [
            "Re-aim (tcg-smoke-2-r1)",
            "state=live",
            "probe_run_exit_answered()",
            "probe_ps_census_bounded()",
        ] {
            assert!(rev.contains(needle), "review pins not re-derived: {needle:?}");
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_tcg_smoke2_r1;"), "MODS missing");
        assert!(successor_admits("| tcg-smoke-2-r1 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_tcg_smoke2_r1;"
                || crate::successor_admits(last_mod.trim()),
            "r_tcg_smoke2_r1 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| tcg-smoke-2-r1 |"), "ledger row missing");
        let doc = read_anchor(DOC);
        for needle in [
            "state=live",
            "ps_census_extra",
            "run nosuchprobe: no-such-program",
            "corr/tcg-smoke-2-r1",
        ] {
            assert!(doc.contains(needle), "TCG-SMOKE-2.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        /* Re-aim (tcg-smoke-2-r2): m-TS2R1-1 closed — the lane's own
           serial evidence is content-pinned like the reviewed log it
           repaired: read_anchor the committed r1 log and assert the
           probe answers live in it (existence-only pinning cannot
           return). The sidecar's `log_sha256=` binding is pinned by
           r_ts2_r2_corr + the re-derived r_rev_ts2_r1 defect pin. */
        let serial =
            read_anchor("kernel/logs/solo-integration/tcg-smoke-2-r1.serial.log");
        for needle in [
            "spawned bye pid=8 state=live",
            "wait pid=8 exited code=7",
            "run nosuchprobe: no-such-program",
        ] {
            assert!(serial.contains(needle), "r1 serial lost {needle:?}");
        }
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
    }
}
