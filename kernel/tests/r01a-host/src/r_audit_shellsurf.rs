//! r_audit_shellsurf — lane audit/shell-surface (audit-shell-surface):
//! hostile, mechanism-level audit of `shell/src/main.rs` as a unit
//! (post-envp/post-ps tree, 17,007 lines at audit; 17,212 after the
//! corr/shell-surface-r1 repairs) on base `acf08f03`.
//! Report of record: `docs/audits/AUDIT-SHELL-SURFACE.md`;
//! corrective of record: `docs/corr/SHELL-SURFACE-R1.md`.
//!
//! Verdict REVISE — `0c/2M/3m/7n`:
//!
//!   F-SS-1 (M)  `u28_expand`'s `!n` fold is unchecked
//!               (`n = n * 10 + digit`, main.rs:14668) — release
//!               wraps mod 2^64 into `u28_entry`, so e.g.
//!               `!18446744073709551618` dispatches history entry 2:
//!               a stored command the operator never asked for runs.
//!   F-SS-2 (M)  `PIPE_*` statics are not reentrant — a nested
//!               `dispatch_line` reached inside an armed mid-pipe
//!               stage (`xargs` composing `eval`/`time`/`source`,
//!               or an ERR trap inside `source`-in-`xargs`) resets
//!               PIPE_CAP/PIPE_OUT/PIPE_IN_* mid-pipeline (7370–7376):
//!               outer capture lost, downstream stages read inner
//!               leftovers, inner last-stage output leaks to wire.
//!   F-SS-3 (m)  `con_write`'s PIPE_CAP-first order (119 vs 142)
//!               means a `$(…)` expanded while an outer stage's
//!               PIPE_CAP is armed splices EMPTY and the inner
//!               output lands in the outer PIPE_OUT.
//!   F-SS-4 (m)  interactive `con_read_line` consumers are reachable
//!               under capture — `cmd_edit`'s sub-REPL (13253) and
//!               ShellConfirmGate::propose (12327) prompt blind into
//!               SUBST_OUT/PIPE_OUT while the console read blocks;
//!               `read` carries the gate (9051), edit/ask/tool don't.
//!   F-SS-5 (m)  a quoted `$(` skips the scan-time grammar check
//!               (quote arm 6233–6246 precedes the `$(` close check
//!               at 6264): the refusal only fires at expansion, after
//!               earlier segments already dispatched — the "a
//!               half-parsed line never runs" contract fails.
//!   F-SS-6..12 (n)  lossy `u19_var_restore` edges (latent under the
//!               RO census), single-NEXT stat drain, `push_*_lim`'s
//!               n>len panic precondition, `elif`'s stray-class miss
//!               + dead keyword arms, `exec_history`/`exec_vars`
//!               `rows -= 1` underflow→OOB (latent at
//!               TOOL_RESULT_MAX=896), `$( )` state mutations +
//!               trap-text-in-splice unannounced, dispatch_line's
//!               silent `lens[n] < LINE_CAP` drop + stale U36
//!               getopts-class doc.
//!
//! The defect pins asserted the FIXED shape and failed on the
//! audited tree — corr/shell-surface-r1 landed the repairs and
//! re-derived these pins at repaired truth (all 5 findings closed
//! by mechanism; the 7 n-notes closed or dispositioned).
//! Presence pins hold the verified invariants. `| audit-shell-surface |`
//! is a TRACK-U row; `kernel/logs/solo-integration/audit-shell-surface.cmd.txt`
//! carries the verbatim gate tails.
//!
//! This file's `fn` bodies carry the \n    fn  terminator pattern —
//! the r_evid1 census member. Re-aims this lane performs (marked
//! `Re-aim (audit-shell-surface)`): r_evid1 terminator census 57 -> 58,
//! r_audit_merge9 terminator needle + live recount 57 -> 58,
//! r_audit_merge10 terminator needle + live recount 57 -> 58 +
//! TRACK-U row census 468 -> 403.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const SRC: &str = "shell/src/main.rs";
    const REPORT: &str = "docs/audits/AUDIT-SHELL-SURFACE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-shell-surface.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// F-SS-1 — CLOSED by corr/shell-surface-r1: the `!n` spec fold
    /// is checked (`checked_mul`/`checked_add`), so an over-long
    /// digits spec refuses `history: no such entry` instead of
    /// wrap-dispatching a stored command.
    /* Re-aim (shell-surface-r1-corr): defect pin re-derived at
    repaired truth — the unchecked fold must stay gone. */
    #[test]
    fn f_ss_1_bang_fold_checked() {
        let s = read_anchor(SRC);
        assert!(
            !s.contains("n = n * 10 + (b - b'0') as usize"),
            "F-SS-1 regression: u28_expand !n fold wraps unchecked"
        );
        assert!(
            s.contains("checked_mul(10)") && s.contains("checked_add((b - b'0') as usize)"),
            "F-SS-1: !n fold lost its checked shape"
        );
    }

    /// F-SS-2 — CLOSED by corr/shell-surface-r1: a nested
    /// `dispatch_line` that reaches the pipeline executor while an
    /// outer stage's PIPE_* statics are armed refuses `pipe:
    /// nested` typed at the `u23_run_segment` reset — no reset runs
    /// against live capture state.
    /* Re-aim (shell-surface-r1-corr): defect pin re-derived at
    repaired truth — the `pipe: nested` refusal must stay. */
    #[test]
    fn f_ss_2_pipe_nested_guarded() {
        let s = read_anchor(SRC);
        assert!(
            s.contains("pipe: nested"),
            "F-SS-2 regression: nested-dispatch guard gone from the PIPE_* reset"
        );
    }

    /// F-SS-3 — CLOSED by corr/shell-surface-r1: a `$(` expansion
    /// while an outer PIPE_CAP/PIPE_IN_ACTIVE is armed refuses
    /// `subst: nested` (U19ExpandErr::SubstNested) — the inner
    /// dispatch can no longer write the outer stage's PIPE_OUT
    /// while the splice goes empty.
    /* Re-aim (shell-surface-r1-corr): defect pin re-derived at
    repaired truth — the `subst: nested` refusal must stay. */
    #[test]
    fn f_ss_3_subst_under_pipe_guarded() {
        let s = read_anchor(SRC);
        assert!(
            s.contains("subst: nested") && s.contains("SubstNested"),
            "F-SS-3 regression: guard gone from $( ) under an armed PIPE_CAP"
        );
    }

    /// F-SS-4 — CLOSED by corr/shell-surface-r1: the interactive
    /// `con_read_line` consumers carry `read`'s own capture gate —
    /// `cmd_edit` refuses `edit: no-stdin` before its sub-REPL arms
    /// and `propose` denies with `confirm: no-stdin` evidence under
    /// PIPE_CAP/SUBST_CAP/SCRIPT_CAP.
    /* Re-aim (shell-surface-r1-corr): defect pin re-derived at
    repaired truth — both gates must stay. */
    #[test]
    fn f_ss_4_interactive_under_capture_gated() {
        let s = read_anchor(SRC);
        let edit = s
            .split("fn cmd_edit")
            .nth(1)
            .expect("cmd_edit missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(
            edit.contains("SUBST_CAP") && edit.contains("no-stdin"),
            "F-SS-4 regression: cmd_edit's sub-REPL lost its capture gate"
        );
        let propose = s
            .split("fn propose")
            .nth(1)
            .expect("propose missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(
            propose.contains("SUBST_CAP") && propose.contains("no-stdin"),
            "F-SS-4 regression: confirm prompt reads blind under SUBST_CAP"
        );
    }

    /// F-SS-5 — CLOSED by corr/shell-surface-r1: a quoted `$(` is
    /// grammar-judged at scan time like an unquoted one — the quote
    /// arm of `dispatch_line`'s scan carries the `u25_subst_close`
    /// check, so `subst: unclosed`/`too deep` refuse the whole line
    /// before any segment dispatches.
    /* Re-aim (shell-surface-r1-corr): defect pin re-derived at
    repaired truth — the scan-time quote-arm check must stay. */
    #[test]
    fn f_ss_5_quoted_subst_judged_at_scan() {
        let s = read_anchor(SRC);
        // `if quote != 0 {` also opens inside u25_subst_close — anchor
        // inside dispatch_line's own scan to hit the quote arm.
        let dl = s
            .split("fn dispatch_line")
            .nth(1)
            .expect("dispatch_line missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        let quote_arm = dl
            .split("if quote != 0 {")
            .nth(1)
            .expect("quote arm missing")
            .split("if b == b'\\'' || b == b'\"'")
            .next()
            .unwrap_or("");
        assert!(
            quote_arm.contains("b'$'") || quote_arm.contains("u25_subst_close"),
            "F-SS-5 regression: quote arm skips the $( grammar check"
        );
    }

    /// Presence pins — the verified invariants. These PASS on the
    /// audited tree; they pin the mechanisms the audit relied on.
    #[test]
    fn presence_capture_doors_bounded() {
        let s = read_anchor(SRC);
        // con_write's three capture doors, in order PIPE > SUBST >
        // SCRIPT (SCRIPT tees, never returns early), each bounded by
        // its own MAX + OFLOW flag, then chunked CONSOLE_CHUNK_BYTES.
        let cw = s
            .split("fn con_write")
            .nth(1)
            .expect("con_write missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        let pipe_at = cw.find("PIPE_CAP").expect("PIPE_CAP arm gone");
        let subst_at = cw.find("SUBST_CAP").expect("SUBST_CAP arm gone");
        let script_at = cw.find("SCRIPT_CAP").expect("SCRIPT_CAP arm gone");
        assert!(pipe_at < subst_at && subst_at < script_at);
        assert!(cw.contains("PIPE_OFLOW = true"));
        assert!(cw.contains("SUBST_OFLOW = true"));
        assert!(cw.contains("SCRIPT_OFLOW = true"));
        assert!(cw.contains("CONSOLE_CHUNK_BYTES"));
        // The buffer bounds themselves.
        for needle in [
            "const LINE_CAP: usize = 128",
            "const PIPE_MAX: usize = 4096",
            "const SUBST_MAX_OUT: usize = 4096",
            "const SCRIPT_OUT_MAX: usize = 768",
            "const HISTORY_MAX: usize = 32",
            "const SHELL_VARS_MAX: usize = 16",
            "const EVAL_DEPTH_MAX: usize = 4",
            "const SOURCE_DEPTH_MAX: usize = 2",
            "const TRAP_MAX: usize = 3",
        ] {
            assert!(s.contains(needle), "bound constant missing: {needle}");
        }
    }

    /// Presence — every observed epoch/door path releases; the
    /// var table keeps its dense prefix; `run` is the sole SPAWN leg.
    #[test]
    fn presence_epochs_and_var_table() {
        let s = read_anchor(SRC);
        // u17_release = vfs_bye + cnode_revoke.
        let rel = s
            .split("fn u17_release")
            .nth(1)
            .expect("u17_release missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(rel.contains("vfs_bye(ep, fd)"));
        assert!(rel.contains("cnode_revoke(ep)"));
        // Dense-prefix var table: unset shift-compacts and clears the
        // tail slot incl. the export mark.
        let unset = s
            .split("fn u19_unset")
            .nth(1)
            .expect("u19_unset missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(unset.contains("nlens[SHELL_VARS_MAX - 1] = 0"));
        assert!(unset.contains("exp[SHELL_VARS_MAX - 1] = false"));
        // Mint clears EXPORTED; u19_store is the only write path.
        let store = s
            .split("fn u19_store")
            .nth(1)
            .expect("u19_store missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(store.contains("exp[i] = false"));
        // for-var parse bounds name ≤24 / word ≤64 / ≤32 words so the
        // raw u19_store path can't panic.
        let fp = s
            .split("fn u23_for_parse")
            .nth(1)
            .expect("u23_for_parse missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(fp.contains("nm.len() > SHELL_VAR_NAME_MAX"));
        assert!(fp.contains("p - s > SHELL_VAR_VAL_MAX"));
        assert!(fp.contains("*nw >= FOR_MAX_WORDS"));
        // cmd_run is the sole SPAWN door leg.
        assert!(
            s.matches("D3_PM_OP_SPAWN").count() <= 2,
            "spawn op referenced outside cmd_run's leg"
        );
    }

    /// Presence — reentry + gate posture the audit verified:
    /// SUBST_CAP self-guard, SCRIPT_RO stage + assign gates, the
    /// `read` capture gate, xargs re-entering `dispatch` (never
    /// `dispatch_line`), SOURCE_DEPTH balance, the census before
    /// dispatch.
    #[test]
    fn presence_reentry_and_gates() {
        let s = read_anchor(SRC);
        // $( reentry guard.
        assert!(s.contains("if unsafe { SUBST_CAP }"));
        // RO dispatch gates: assign-head + stage census.
        assert!(s.contains("if unsafe { SCRIPT_CAP && SCRIPT_RO }"));
        assert!(s.contains("tc::script_ro_stage_ok"));
        // cmd_read's capture-context gate (the precedent F-SS-4 lacks).
        assert!(s.contains("if unsafe { PIPE_CAP || SUBST_CAP || SCRIPT_CAP }"));
        // xargs composes through dispatch — a `;` in staged rows can
        // never mint a chain.
        let xa = s
            .split("fn cmd_xargs")
            .nth(1)
            .expect("cmd_xargs missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(xa.contains("dispatch(con, &joined[..jlen])"));
        assert!(
            !xa.contains("dispatch_line(con"),
            "xargs re-entered the line runner"
        );
        // SOURCE_DEPTH inc/dec balanced in u26_run_file.
        let rf = s
            .split("fn u26_run_file")
            .nth(1)
            .expect("u26_run_file missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(rf.contains("SOURCE_DEPTH += 1"));
        assert!(rf.contains("SOURCE_DEPTH -= 1"));
        // The parse census runs before any segment dispatch.
        let dl = s
            .split("fn dispatch_line")
            .nth(1)
            .expect("dispatch_line missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        let census_at = dl.find("u23_census").expect("census call gone");
        let loop_at = dl.find("for i in 0..=n").expect("segment loop gone");
        assert!(census_at < loop_at, "census no longer precedes dispatch");
    }

    /// Presence — the audited surface's own shape: 17,007 lines and
    /// the report's verdict string.
    #[test]
    fn audited_surface_census() {
        let root = repo_root();
        let text = std::fs::read_to_string(root.join(SRC)).expect("shell unreadable");
        /* Re-aim (shell-surface-r1-corr): the five closures + n-note
        repairs grew the surface to 17,212 lines. */
        assert_eq!(
            text.lines().count(),
            17462 /* Re-aim (lane8): 17230 -> 17462 */, /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */
            "shell/src/main.rs LoC drifted"
        );
        let r = read_anchor(REPORT);
        assert!(r.contains("0c/2M/3m/7n"), "report verdict string missing");
        for fid in [
            "F-SS-1", "F-SS-2", "F-SS-3", "F-SS-4", "F-SS-5", "F-SS-6", "F-SS-7", "F-SS-8",
            "F-SS-9", "F-SS-10", "F-SS-11", "F-SS-12",
        ] {
            assert!(r.contains(fid), "report missing {fid}");
        }
    }

    /// Lane bookkeeping: END decl (or a successor), MODS + ROWS
    /// admits, ledger END row, sidecar five fields.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_shellsurf;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_shellsurf must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_shellsurf\"", "\"| audit-shell-surface |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-shell-surface |") || crate::successor_admits(last),
            "audit-shell-surface must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }

    /// `Re-aim (audit-shell-surface)` marker census — lib.rs ×3
    /// (MODS insert, ROWS insert, END-decl block) + r_evid1 ×1 +
    /// r_audit_merge10 ×1 (one comment block covering its three
    /// counters — the marker strings below are what the re-aim
    /// documented).
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-shell-surface)").count(),
            3,
            "Re-aim (audit-shell-surface) marker census in lib.rs drifted"
        );
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert!(
            ev.matches("Re-aim (audit-shell-surface)").count() >= 1,
            "r_evid1 terminator re-aim marker missing"
        );
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert!(
            am10.matches("Re-aim (audit-shell-surface)").count() >= 1,
            "r_audit_merge10 re-aim marker missing"
        );
    }
}
