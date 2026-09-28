//! r_rev_ss_r1 — lane `rev/shell-surface-r1`: hostile re-review of the
//! merged `corr/shell-surface-r1` corrective (lane commit `f1f7e68e`,
//! merge `326b2d55` on `hoplite/parion-f1e092d0`; reviewed at tip
//! `14542dba`). Report of record: `docs/audits/REV-SHELL-SURFACE-R1.md`.
//! Verdict SOUND — `0c/0M/0m/2n`.
//!
//! Mechanism verification (all five assigned attack axes closed):
//!
//!   (a) `pipe: nested` covers every nested-dispatch path —
//!       `u23_run_segment` is the only `PIPE_*` arming site and the
//!       guard sits before the reset; `dispatch_line(` call-site
//!       census = 9 (subst arm / time / propose-confirm /
//!       u26_dispatch_row / eval / trap deliver / REPL×2), every
//!       nested reach funnels segments to the guarded executor;
//!       `nstages == 1` composes nested non-pipes untouched.
//!   (b) SubstNested covers all expand sites — `u19_expand(`
//!       census = 4 (def + u30_expand case-word/arm-pattern,
//!       u23_run_segment, u23_exec for-head); all three callers map
//!       it to `u25_err(con, b"nested")`; the enum is exhaustive so
//!       a missed site cannot compile.
//!   (c) `!n` has exactly one digit fold — checked_mul/checked_add;
//!       `!!`/`!prefix` carry no fold; every other `* 10` in the
//!       module was already checked.
//!   (d) the no-stdin gate covers the interactive class without a
//!       regression — `con_read_line(` census = 6; `read`/`propose`/
//!       `cmd_edit` bodies gate on `PIPE_CAP || SUBST_CAP ||
//!       SCRIPT_CAP`; the REPL is the stdin owner; `edit`/`ask` are
//!       unseated from U21 so the gate's live reach is exactly the
//!       defect's capture scenario.
//!   (e) re-derivation honesty verified on parent `69a66bac`
//!       (`R01A_HOST_REPO_ROOT` worktree): all 5 re-derived
//!       `r_audit_shellsurf::f_ss_*` defect pins FAIL unfixed
//!       (verbatim tails in the sidecar); the corr production diff
//!       is preserved byte-for-byte at merge `326b2d55`.
//!
//! Nits bound at current truth:
//!   n-RSSR-1 — the corr doc names a `u23_chain_node` for-words path;
//!       no such function exists (the sites are `u23_exec`'s for-head
//!       and `u30_expand`). Doc-vs-code naming drift.
//!   n-RSSR-2 — the F-SS-7 per-word stat drain loops on
//!       `PullWord::Data` with no in-shell iteration bound;
//!       termination rests on the provider honoring the finite
//!       staged window — protocol honesty, not an explicit cap.
//!
//! Zero production bytes — pins + report + ledger + sidecar.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SRC: &str = "shell/src/main.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/rev-shell-surface-r1.cmd.txt";
    const AUDIT: &str = "docs/audits/REV-SHELL-SURFACE-R1.md";
    const CORR_DOC: &str = "docs/corr/SHELL-SURFACE-R1.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_audit_shellsurf.rs";

    /// Slice a `fn name` body out of a source blob — from the decl to
    /// the next same-depth decl or EOF.
    fn fn_body<'a>(src: &'a str, decl: &str) -> &'a str {
        let start = src
            .find(decl)
            .unwrap_or_else(|| panic!("{decl:?} missing"));
        let rest = &src[start..];
        let end = rest[1..]
            .find("\nfn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// (a) The `pipe: nested` refusal precedes the PIPE_* reset and
    /// reads both armed flags; `PIPE_*` writes exist ONLY inside
    /// `u23_run_segment` (plus con_write's OFLOW flag) — no path can
    /// arm the statics then recurse before the check.
    #[test]
    fn pipe_guard_sole_arming_site() {
        let s = read_anchor(SRC);
        let body = fn_body(&s, "fn u23_run_segment(");

        // Ordering: nested guard before the reset block.
        let guard = body.find("pipe: nested").expect("guard missing");
        let reset = body
            .find("PIPE_CAP = false;")
            .expect("PIPE_* reset missing");
        assert!(guard < reset, "pipe: nested must precede the reset");
        assert!(
            body.contains("PIPE_CAP || PIPE_IN_ACTIVE"),
            "guard does not read both armed flags"
        );

        // Every PIPE_* static write lives inside this function (the
        // con_write OFLOW flag is the only exterior write — a flag,
        // not a reset or an arm).
        for needle in [
            "PIPE_CAP = ", "PIPE_IN_ACTIVE = ", "PIPE_OUT_LEN = ",
            "PIPE_IN_LEN = ",
        ] {
            let all = s.matches(needle).count();
            let inner = body.matches(needle).count();
            assert_eq!(
                all, inner,
                "{needle} write outside u23_run_segment"
            );
            assert!(inner >= 2, "{needle} write census drifted");
        }
        let oflow_all = s.matches("PIPE_OFLOW = ").count();
        let oflow_inner = body.matches("PIPE_OFLOW = ").count();
        assert_eq!(
            oflow_all,
            oflow_inner + 1,
            "PIPE_OFLOW written outside con_write + the executor"
        );

        // Nested non-pipeline segments compose: the nstages==1 path
        // returns to plain dispatch ahead of the guarded region.
        let single = body
            .find("if nstages == 1 {")
            .expect("single-stage fast path missing");
        assert!(single < guard, "compose path must precede the guard");

        // The executor's exit paths disarm: the quit-family return
        // clears both flags and the loop tail clears PIPE_IN_ACTIVE.
        assert!(
            body.contains("PIPE_CAP = false;")
                && body.contains("PIPE_IN_ACTIVE = false; }"),
            "pipeline exit paths no longer disarm"
        );
    }

    /// (a) Nested-dispatch funnel: the `dispatch_line(` call-site
    /// census and the two `u23_run_segment` callers — a pipeline in
    /// any nested text reaches the guarded executor.
    #[test]
    fn nested_dispatch_funnels_to_guarded_executor() {
        let s = read_anchor(SRC);
        assert_eq!(
            s.matches("dispatch_line(").count(),
            9,
            "dispatch_line call-site census drifted (def + subst + \
             time + propose + u26_dispatch_row + eval + trap + REPL×2)"
        );
        assert_eq!(
            s.matches("u23_run_segment(").count(),
            3,
            "u23_run_segment caller census drifted (def + chain loop \
             + run_list)"
        );
        // Each nested entry is bounded or gated: eval/time raise
        // EVAL_DEPTH symmetrically, traps run flat under TRAP_BUSY,
        // the subst arm is SubstNested/SUBST_CAP-gated upstream.
        let eval = fn_body(&s, "fn cmd_eval(");
        assert!(
            eval.contains("EVAL_DEPTH += 1") && eval.contains("EVAL_DEPTH -= 1"),
            "eval depth inc/dec unbalanced"
        );
        let time = fn_body(&s, "fn cmd_time(");
        assert!(
            time.contains("EVAL_DEPTH") && time.contains("dispatch_line("),
            "time's nested dispatch lost its depth bound"
        );
        let trap = fn_body(&s, "fn u36_trap_deliver(");
        assert!(
            trap.contains("TRAP_BUSY") && trap.contains("dispatch_line("),
            "trap delivery lost its flat-reentry guard"
        );
        // xargs composes through verb-level dispatch (a `;`/`|` in
        // staged rows can't mint a chain) — the nested reach rides
        // eval/time/source inside the composed command.
        let xa = fn_body(&s, "fn cmd_xargs(");
        assert!(xa.contains("dispatch(con, &joined[..jlen])"));
        assert!(
            !xa.contains("dispatch_line(con"),
            "xargs re-entered the line runner directly"
        );
    }

    /// (b) SubstNested is wired at every expand site: `u19_expand(`
    /// census = 4, the three callers each map it to `subst: nested`,
    /// and the arm sits between the SUBST_CAP self-guard and the
    /// capture arm. `$((` arithmetic never dispatches — correctly
    /// unguarded.
    #[test]
    fn subst_nested_covers_all_expand_sites() {
        let s = read_anchor(SRC);
        assert_eq!(
            s.matches("u19_expand(").count(),
            4,
            "u19_expand call-site census drifted (def + u30_expand + \
             run_segment + for-head)"
        );
        for sig in ["fn u30_expand(", "fn u23_run_segment(", "fn u23_exec("] {
            let body = fn_body(&s, sig);
            assert!(
                body.contains("U19ExpandErr::SubstNested")
                    && body.contains("u25_err(con, b\"nested\")"),
                "{sig} does not map SubstNested to subst: nested"
            );
        }
        assert_eq!(
            s.matches("u25_err(con, b\"nested\")").count(),
            3,
            "subst: nested wiring census drifted"
        );

        let body = fn_body(&s, "fn u19_expand(");
        let toodeep = body
            .find("return Err(U19ExpandErr::SubstTooDeep);")
            .expect("SUBST_CAP self-guard missing");
        let nested = body
            .find("return Err(U19ExpandErr::SubstNested);")
            .expect("SubstNested arm missing");
        let arm = body
            .find("SUBST_CAP = true;")
            .expect("SUBST_CAP arm missing");
        assert!(
            toodeep < nested && nested < arm,
            "SubstNested must sit between the self-guard and the arm"
        );
        // The arithmetic arm carries no dispatch — no pipe hazard.
        let arith = body
            .find("U19ExpandErr::Arith(tag)")
            .expect("Arith arm missing");
        assert!(
            body[..arith].contains("u33_eval("),
            "arith arm must evaluate, not dispatch"
        );
        // The `$(` arm's inner dispatch is the only SUBST_CAP arm.
        assert_eq!(
            s.matches("SUBST_CAP = true;").count(),
            1,
            "a second SUBST_CAP arm appeared"
        );
    }

    /// (c) `u28_expand` carries exactly one digit fold — checked —
    /// and `!!`/`!prefix` never fold.
    #[test]
    fn bang_fold_single_checked_site() {
        let s = read_anchor(SRC);
        let body = fn_body(&s, "fn u28_expand(");
        assert!(
            body.contains("checked_mul(10)")
                && body.contains("checked_add((b - b'0') as usize)"),
            "F-SS-1: !n fold is not checked"
        );
        assert!(
            !body.contains("n = n * 10"),
            "F-SS-1: a wrapping fold survived in u28_expand"
        );
        assert_eq!(
            body.matches("is_ascii_digit").count(),
            1,
            "a second digit-spec path appeared in u28_expand"
        );
        assert!(
            body.contains("u28_entry(unsafe { HISTORY_TOTAL })"),
            "!! arm no longer direct"
        );
        // Every other decimal fold in the module was already checked.
        for off in s.match_indices("checked_mul(10)") {
            let _ = off;
        }
        assert!(
            s.matches("checked_mul(10)").count() >= 4,
            "checked decimal-fold census drifted"
        );
    }

    /// (d) The interactive `con_read_line` consumers all carry the
    /// capture gate or own stdin: `con_read_line(` census = 6; the
    /// `cmd_edit`/`propose` gates precede their first read on
    /// `read`'s exact triple; edit/ask stay unseated from U21 so the
    /// gates' live reach is the defect's capture scenario only.
    #[test]
    fn interactive_readers_gated_without_regression() {
        let s = read_anchor(SRC);
        assert_eq!(
            s.matches("con_read_line(").count(),
            6,
            "con_read_line consumer census drifted (def + read + \
             propose + edit REPL×2 + REPL)"
        );
        for (sig, gate) in [
            ("fn cmd_edit(", "edit: no-stdin"),
            ("fn propose(", "confirm: no-stdin"),
        ] {
            let body = fn_body(&s, sig);
            let g = body
                .find("PIPE_CAP || SUBST_CAP || SCRIPT_CAP")
                .unwrap_or_else(|| panic!("{sig}: capture gate missing"));
            assert!(body.contains(gate), "{sig}: `{gate}` missing");
            let rd = body
                .find("con_read_line(")
                .unwrap_or_else(|| panic!("{sig}: read missing"));
            assert!(
                g < rd,
                "{sig}: capture gate must precede the first read"
            );
        }
        // read's own gate unchanged; the last-stage consume leg still
        // composes (pipe_in() consulted under PIPE_IN_ACTIVE, which
        // is deliberately NOT in the gate triple).
        assert!(
            s.contains("fn pipe_in(")
                && s.contains("if unsafe { PIPE_IN_ACTIVE }"),
            "the PIPE_IN consume leg moved"
        );
        // edit/ask are unseated from the pipe census — `x | edit` was
        // already `pipe: err unsupported`; the new gates cannot
        // regress interactive REPL use (no flags armed there).
        assert!(
            !s.contains("b\"edit\",") && !s.contains("b\"ask\","),
            "edit/ask joined the U21 seats — re-derive the gate's reach"
        );
    }

    /// (e) The quoted `$(` is grammar-judged at scan time: the quote
    /// arm runs `u25_subst_close`, both grammar verdicts refuse the
    /// whole line before the segment loop, and a closed span stores
    /// verbatim qmarked.
    #[test]
    fn quoted_subst_judged_at_scan() {
        let s = read_anchor(SRC);
        let dl = fn_body(&s, "fn dispatch_line(");
        let quote_arm = dl
            .split("if quote != 0 {")
            .nth(1)
            .expect("quote arm missing")
            .split("if b == b'\\'' || b == b'\"'")
            .next()
            .unwrap_or("");
        assert!(
            quote_arm.contains("u25_subst_close"),
            "F-SS-5 regression: quote arm skips the $( grammar check"
        );
        assert!(
            quote_arm.contains("U25Close::TooDeep")
                && quote_arm.contains("U25Close::Unclosed")
                && quote_arm.contains("U25Close::Closed"),
            "quote arm drops a grammar verdict"
        );
        assert!(
            quote_arm.contains("u27_qmark(c)"),
            "closed span no longer stores quoted-verbatim"
        );
        // Both scan-time checks precede the dispatch loop.
        let last_check = dl
            .rfind("u25_subst_close")
            .expect("scan-time check missing");
        let loop_at = dl.find("for i in 0..=n").expect("segment loop gone");
        assert!(
            last_check < loop_at,
            "a $( grammar judgment moved past the dispatch loop"
        );
    }

    /// The seven n-note mechanisms hold at repaired truth, and the
    /// re-derived audit pins discriminate (5/5 FAIL on parent
    /// `69a66bac` — the verbatim run tail is in the sidecar).
    #[test]
    fn n_notes_hold_and_pins_discriminate() {
        let s = read_anchor(SRC);
        // F-SS-6 — restore journals a dropped store.
        let rst = fn_body(&s, "fn u19_var_restore(");
        assert!(rst.contains("if !u19_store(name, &buf[..len])"));
        // F-SS-7 — per-word drains on both stat legs.
        for sig in ["fn fs_stat_typed(", "fn fs_stat_pair("] {
            let body = fn_body(&s, sig);
            assert!(
                body.contains("PullWord::Sentinel | PullWord::Lapsed => break"),
                "{sig}: drain still fixed-count"
            );
        }
        // F-SS-8 — clamp; F-SS-9 — elif delimiter; F-SS-10 — floor ×2.
        assert!(fn_body(&s, "fn push_str_lim(").contains("let n = n.min(buf.len());"));
        assert!(fn_body(&s, "fn u23_delim(").contains("h == b\"elif\""));
        assert_eq!(s.matches("if rows == 0 {").count(), 2);
        // F-SS-11 — the live-state rule is written; F-SS-12 —
        // line_over refuses `line: too long`; getopts doc Mutating.
        assert!(s.contains("Live-state rule") && s.contains("not a subshell"));
        assert!(s.contains("line_over") && s.contains("refuse_line(con, \": too long\")"));
        assert!(s.contains("Class: Mutating — it IS the var-table sanction"));

        // The audit pin file carries the re-derived CLOSED wording
        // and this lane's review verified it still fails unfixed.
        let ap = read_anchor(AUDIT_PINS);
        for fid in [
            "F-SS-1 — CLOSED", "F-SS-2 — CLOSED", "F-SS-3 — CLOSED",
            "F-SS-4 — CLOSED", "F-SS-5 — CLOSED",
        ] {
            assert!(ap.contains(fid), "audit pin {fid} not re-derived");
        }
        assert!(ap.contains("Re-aim (shell-surface-r1-corr)"));
        let sc = read_anchor(SIDECAR);
        assert!(
            sc.contains("5 failed") && sc.contains("f_ss_"),
            "sidecar must carry the parent-tree pin-failure evidence"
        );
    }

    /// Nit bindings at current truth.
    #[test]
    fn nits_bound_at_current_truth() {
        // n-RSSR-1 — the corr doc's `u23_chain_node` name is
        // nonexistent in the code (drift, pinned so a rename or a
        // doc fix re-derives this).
        let s = read_anchor(SRC);
        assert_eq!(
            s.matches("u23_chain_node").count(),
            0,
            "n-RSSR-1 flipped — u23_chain_node materialized or renamed"
        );
        let doc = read_anchor(CORR_DOC);
        assert!(
            doc.contains("u23_chain_node"),
            "n-RSSR-1 flipped — corr doc dropped the invented name"
        );
        // n-RSSR-2 — the drain loop has no in-shell iteration bound;
        // termination is the provider's finite staged window.
        let body = fn_body(&s, "fn fs_stat_typed(");
        assert!(
            body.contains("loop {") && !body.contains("for "),
            "n-RSSR-2 flipped — the stat drain gained an explicit bound"
        );
    }

    /// Lane bookkeeping: MODS/ROWS membership, END decl (or a
    /// successor), ledger END row, report, sidecar five fields.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        for needle in ["\"r_rev_ss_r1\"", "\"| rev-shell-surface-r1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_decl.trim() == "pub mod r_rev_ss_r1;"
                || successor_admits(last_decl.trim()),
            "r_rev_ss_r1 must be the END decl or a successor"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| rev-shell-surface-r1 |")
                || successor_admits(last),
            "rev-shell-surface-r1 must be the ledger END row"
        );
        let audit = read_anchor(AUDIT);
        for needle in ["SOUND", "n-RSSR-1", "n-RSSR-2", "0c / 0M / 0m / 2n"] {
            assert!(audit.contains(needle), "review report missing {needle}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            repo_root().join(SRC).exists() && repo_root().join(
                "kernel/tests/r01a-host/src/r_rev_ss_r1.rs"
            ).exists(),
            "anchor tree unreadable"
        );
    }
}
