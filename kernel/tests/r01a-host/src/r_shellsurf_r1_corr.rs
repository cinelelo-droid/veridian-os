//! r_shellsurf_r1_corr — lane corr/shell-surface-r1: closes every
//! finding of `docs/audits/AUDIT-SHELL-SURFACE.md` (lane
//! audit/shell-surface, verdict 0c/2M/3m/7n). The audit's defect pins
//! were authored to fail on the unfixed tree; this file pins the
//! REPAIRED shapes so a regression re-opens the failure instead of
//! silently reverting to the defect.
//!
//!   * F-SS-1 (M): `u28_expand`'s `!n` fold is checked
//!     (`checked_mul`/`checked_add`) — an over-long digits spec
//!     refuses `history: no such entry`; no wrap-dispatch of a stored
//!     command survives.
//!   * F-SS-2 (M): the PIPE_* statics hold ONE pipeline — a nested
//!     `dispatch_line` that reaches `u23_run_segment`'s pipeline
//!     executor while an outer stage is armed refuses `pipe: nested`
//!     typed, ahead of the PIPE_* reset; nested non-pipeline segments
//!     still compose into the outer capture (the honest model:
//!     refusal over save/restore, since the shell's capture doors are
//!     single-buffer).
//!   * F-SS-3 (m): a `$(` expansion while an outer pipeline's
//!     PIPE_CAP/PIPE_IN_ACTIVE is armed refuses `subst: nested`
//!     (U19ExpandErr::SubstNested → `u25_err(con, b"nested")`) — the
//!     inner dispatch can never write the outer stage's PIPE_OUT
//!     while the splice goes empty.
//!   * F-SS-4 (m): the interactive `con_read_line` consumers carry
//!     `read`'s capture gate verbatim — `cmd_edit` refuses
//!     `edit: no-stdin` before its sub-REPL arms and
//!     ShellConfirmGate::propose denies with `confirm: no-stdin`
//!     evidence under PIPE_CAP/SUBST_CAP/SCRIPT_CAP.
//!   * F-SS-5 (m): a quoted `$(` is grammar-judged at scan time — the
//!     quote arm of `dispatch_line`'s connector scan runs
//!     `u25_subst_close` so `subst: unclosed`/`too deep` refuse the
//!     whole line before any segment dispatches.
//!   * F-SS-6..12 (n): `u19_var_restore` journals a dropped restore
//!     instead of swallowing the store failure; the fs_stat drains
//!     pull one NEXT per staged word (no fixed-count clip);
//!     `push_str_lim`/`push_dec_lim` clamp an over-cursor call
//!     instead of panicking; `elif` joins `u23_delim` (+ the dispatch
//!     stray arm) so a stray `elif` refuses `elif: stray`;
//!     `exec_history`/`exec_vars` `rows -= 1` floors at 0 (no
//!     `starts` OOB); `$( )` live-state mutations are documented in
//!     the U25 header (same-shell rule named); `dispatch_line`'s
//!     over-LINE_CAP drop arms `line_over` and refuses
//!     `line: too long`; the U36 getopts-class comment reads Mutating
//!     (matching `script_head_class`).
//!
//!   * `| shell-surface-r1-corr |` is the END ledger row and
//!     `kernel/logs/solo-integration/shell-surface-r1-corr.cmd.txt`
//!     holds the verbatim gate tails. Corrective doc:
//!     `docs/corr/SHELL-SURFACE-R1.md`.
//!
//! Re-aim (shell-surface-r1-corr): this file deliberately avoids the
//! central-table accessor names — it reads anchors and successor
//! admits only, so it does not join the table-user census.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const SRC: &str = "shell/src/main.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/shell-surface-r1-corr.cmd.txt";
    const DOC: &str = "docs/corr/SHELL-SURFACE-R1.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_audit_shellsurf.rs";

    /// F-SS-1 repaired: the `!n` digit fold is checked end to end —
    /// `checked_mul(10)` + `checked_add(digit)` inside `u28_expand`,
    /// and the raw `n * 10 + digit` fold is gone from the module.
    #[test]
    fn f_ss_1_bang_fold_is_checked() {
        let s = read_anchor(SRC);
        let body = s
            .split("fn u28_expand")
            .nth(1)
            .expect("u28_expand missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(
            body.contains("checked_mul(10)")
                && body.contains("checked_add((b - b'0') as usize)"),
            "F-SS-1: !n fold is not checked"
        );
        assert!(
            !s.contains("n = n * 10 + (b - b'0') as usize"),
            "F-SS-1: the wrapping fold survived"
        );
    }

    /// F-SS-2 repaired: `u23_run_segment` refuses `pipe: nested`
    /// when PIPE_CAP/PIPE_IN_ACTIVE is already armed, before the
    /// PIPE_* reset runs — the refusal sits between the census
    /// checks and the reset inside the function.
    #[test]
    fn f_ss_2_pipe_reset_guarded() {
        let s = read_anchor(SRC);
        let body = s
            .split("fn u23_run_segment")
            .nth(1)
            .expect("u23_run_segment missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        let guard = body.find("pipe: nested").expect("nested guard missing");
        let reset = body
            .find("PIPE_CAP = false;")
            .expect("PIPE_CAP reset missing");
        assert!(
            guard < reset,
            "F-SS-2: `pipe: nested` must precede the PIPE_* reset"
        );
        assert!(
            body.contains("PIPE_CAP || PIPE_IN_ACTIVE"),
            "F-SS-2: guard does not cover both armed flags"
        );
    }

    /// F-SS-3 repaired: `u19_expand`'s `$(` arm refuses
    /// SubstNested when the pipe statics are armed — the check runs
    /// after the SUBST_CAP self-guard and before the capture arms.
    #[test]
    fn f_ss_3_subst_refuses_under_armed_pipe() {
        let s = read_anchor(SRC);
        assert!(s.contains("SubstNested"), "SubstNested variant missing");
        let body = s
            .split("fn u19_expand")
            .nth(1)
            .expect("u19_expand missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        let toodeep = body
            .find("return Err(U19ExpandErr::SubstTooDeep);")
            .expect("SubstTooDeep arm missing");
        let nested = body
            .find("return Err(U19ExpandErr::SubstNested);")
            .expect("SubstNested arm missing");
        let arm = body
            .find("SUBST_CAP = true;")
            .expect("SUBST_CAP arm missing");
        assert!(
            toodeep < nested && nested < arm,
            "F-SS-3: SubstNested must sit between the self-guard and the arm"
        );
        assert!(
            body.contains("PIPE_CAP || PIPE_IN_ACTIVE"),
            "F-SS-3: the subst gate does not read the pipe statics"
        );
        // The Err arm prints the typed `subst: nested` refusal.
        assert!(
            s.matches("u25_err(con, b\"nested\")").count() >= 3,
            "subst: nested not wired through every expand-site"
        );
    }

    /// F-SS-4 repaired: `cmd_edit` and the confirm `propose` gate on
    /// PIPE_CAP || SUBST_CAP || SCRIPT_CAP with a `no-stdin` typed
    /// refusal — `read`'s own posture.
    #[test]
    fn f_ss_4_interactive_verbs_gated() {
        let s = read_anchor(SRC);
        for (sig, gate) in [
            ("fn cmd_edit", "edit: no-stdin"),
            ("fn propose", "confirm: no-stdin"),
        ] {
            let body = s
                .split(sig)
                .nth(1)
                .unwrap_or_else(|| panic!("{sig} missing"))
                .split("\nfn ")
                .next()
                .unwrap_or("");
            assert!(
                body.contains("PIPE_CAP || SUBST_CAP || SCRIPT_CAP"),
                "{sig}: capture gate missing"
            );
            assert!(
                body.contains(gate),
                "{sig}: `{gate}` refusal missing"
            );
        }
    }

    /// F-SS-5 repaired: `dispatch_line`'s quote arm runs
    /// `u25_subst_close` on a quoted `$(` — grammar judgment at scan
    /// time, before the segment loop.
    #[test]
    fn f_ss_5_quoted_subst_judged_at_scan() {
        let s = read_anchor(SRC);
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
            quote_arm.contains("u25_subst_close"),
            "F-SS-5: quote arm does not judge $(");
        assert!(
            quote_arm.contains("U25Close::TooDeep")
                && quote_arm.contains("U25Close::Unclosed"),
            "F-SS-5: quote arm drops a grammar verdict"
        );
    }

    /// The seven n-notes at repaired truth.
    #[test]
    fn n_notes_at_repaired_truth() {
        let s = read_anchor(SRC);
        // F-SS-6 — var restore journals a dropped store.
        let rst = s
            .split("fn u19_var_restore")
            .nth(1)
            .expect("u19_var_restore missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(
            rst.contains("if !u19_store(name, &buf[..len])"),
            "F-SS-6: restore still swallows the store verdict"
        );
        // F-SS-7 — the stat drains pull until a non-Data word, no
        // fixed NEXT count.
        for sig in ["fn fs_stat_typed", "fn fs_stat_pair"] {
            let body = s
                .split(sig)
                .nth(1)
                .unwrap_or_else(|| panic!("{sig} missing"))
                .split("\nfn ")
                .next()
                .unwrap_or("");
            assert!(
                body.contains("PullWord::Sentinel | PullWord::Lapsed => break"),
                "{sig}: drain still fixed-count"
            );
        }
        // F-SS-8 — push_str_lim clamps instead of slicing OOB.
        let psl = s
            .split("fn push_str_lim")
            .nth(1)
            .expect("push_str_lim missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(
            psl.contains("let n = n.min(buf.len());"),
            "F-SS-8: push_str_lim still assumes n <= buf.len()"
        );
        // F-SS-9 — `elif` is a delimiter + a stray arm member.
        let d = s
            .split("fn u23_delim")
            .nth(1)
            .expect("u23_delim missing")
            .split("\nfn ")
            .next()
            .unwrap_or("");
        assert!(
            d.contains("h == b\"elif\""),
            "F-SS-9: elif missing from u23_delim"
        );
        // F-SS-10 — the `+N more` trades floor at zero rows.
        assert_eq!(
            s.matches("if rows == 0 {").count(),
            2,
            "F-SS-10: exec_history/exec_vars rows floor missing"
        );
        // F-SS-12a — a dropped scan byte arms the whole-line refusal.
        assert!(
            s.contains("line_over")
                && s.contains("refuse_line(con, \": too long\")"),
            "F-SS-12: LINE_CAP drop still silent"
        );
        // F-SS-12b — the U36 getopts class comment names Mutating.
        assert!(
            s.contains("Class: Mutating — it IS the var-table sanction"),
            "F-SS-12: getopts class comment still stale"
        );
    }

    /// F-SS-11 disposition: the same-shell live-state rule is written
    /// into the U25 header (named, not hidden) — the pin binds the
    /// documentation so the divergence can't silently return.
    #[test]
    fn f_ss_11_subst_live_state_documented() {
        let s = read_anchor(SRC);
        assert!(
            s.contains("Live-state rule") && s.contains("not a subshell"),
            "F-SS-11: the $( ) live-state rule is undocumented"
        );
    }

    /// The audit lane's defect pins were re-derived at repaired truth
    /// — each carries the CLOSED wording and this lane's Re-aim
    /// marker, and every verdict counts the same.
    #[test]
    fn audit_pins_rederived() {
        let ap = read_anchor(AUDIT_PINS);
        assert!(
            ap.contains("Re-aim (shell-surface-r1-corr)"),
            "audit pin file missing this lane's re-aim marker"
        );
        for fid in [
            "F-SS-1 — CLOSED", "F-SS-2 — CLOSED", "F-SS-3 — CLOSED",
            "F-SS-4 — CLOSED", "F-SS-5 — CLOSED",
        ] {
            assert!(ap.contains(fid), "audit pin {fid} not re-derived");
        }
        assert!(
            !ap.contains("FAIL on this tree"),
            "audit header still claims the defect pins fail"
        );
    }

    /// Lane bookkeeping: END decl (or a successor), MODS + ROWS
    /// admits, ledger END row, sidecar five fields, corrective doc.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_shellsurf_r1_corr;"
                || crate::successor_admits(last_mod.trim()),
            "r_shellsurf_r1_corr must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_shellsurf_r1_corr\"", "\"| shell-surface-r1-corr |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| shell-surface-r1-corr |")
                || crate::successor_admits(last),
            "shell-surface-r1-corr must be the ledger END row"
        );
        let doc = read_anchor(DOC);
        for id in [
            "F-SS-1", "F-SS-2", "F-SS-3", "F-SS-4", "F-SS-5",
            "F-SS-6", "F-SS-7", "F-SS-8", "F-SS-9", "F-SS-10",
            "F-SS-11", "F-SS-12",
        ] {
            assert!(doc.contains(id), "corrective doc missing {id}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            repo_root()
                .join("kernel/tests/r01a-host/src/r_shellsurf_r1_corr.rs")
                .exists(),
            "pin file not at the mounted path"
        );
    }
}
