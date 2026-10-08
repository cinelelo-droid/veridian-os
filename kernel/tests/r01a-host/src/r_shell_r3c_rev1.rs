//! r_shell_r3c_rev1 — shell-r3c-rev-1 lane pins (rev/shell-r3c):
//! post-review truth for the adversarial REVIEW of corrective
//! `a-shell-r3-corr` @ `987a233f` (claim: docs/a-shell-r3-corr.md,
//! source findings: docs/shell-r3-rev-1.md). Verdict:
//! findings-filed 0c/1M/0m/0n.
//!
//! R-SHELL-R3C-REV-1-1 (major): the corrective's fail-closed `$`
//! skipped-assign guard covers ONE of three skip legs —
//! `script_row_class`'s stage-loop skip (assist_toolcall.rs:2580)
//! never inspects skipped words for `$`, and the xargs arm's
//! `inner_head.is_empty()` early return (:2729) fires BEFORE the
//! skipped-prefix `$` check (:2736). `x=$(echo a rm tmp:v)` / `x=$v`
//! / `x=$v echo` / `xargs X=$v` / `xargs X=$(echo a rm tmp:v)` all
//! class ReadOnly while `u19_expand`'s verbatim splice re-heads the
//! line post-census — dispatch's assign loop (:10924) installs the
//! var and runs the minted verb (`rm tmp:v`) under an UNGATED
//! exec (ReadOnly → exec_script at toolcall.rs:2833). Same
//! authority-mint class as R-SHELL-R3-REV-1-1(a), one row, no pipe.
//!
//! Pins assert CURRENT truth — the defect shapes are pinned at their
//! ReadOnly verdicts so the corrective that closes them re-aims
//! these arms, never vacuously.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const RUNTIME: &str = "userland_rt/src/toolcall.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/shell-r3c-rev-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-r3c-rev-1.cmd.txt";
    const R_R3REV1: &str = "kernel/tests/r01a-host/src/r_shell_r3_rev1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn fn_body(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("fn body unterminated");
        rest[..end].to_string()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[ledger_start..].to_string()
    }

    /// (i) Report shape: verdict `findings-filed`, tally 0c/1M/0m/0n,
    /// the finding ID, the mechanism tokens, the closure record.
    #[test]
    fn report_present_with_verdict_and_findings() {
        assert!(
            anchor_path(REPORT).exists(),
            "docs/shell-r3c-rev-1.md missing"
        );
        let r = read_anchor(REPORT);
        for n in [
            "shell-r3c-rev-1",
            "findings-filed",
            "0c/1M/0m/0n",
            "R-SHELL-R3C-REV-1-1",
            "inner_head.is_empty()",
            "run_assign_shape",
            "checked_add",
            "si > 0",
            "closure",
            "a-shell-r3-corr",
            "987a233f",
            "135c3d1d",
        ] {
            assert!(r.contains(n), "report missing {n}");
        }
    }

    /// (ii) R-SHELL-R3C-REV-1-1 — CLOSED by a-shell-r3c-corr: every
    /// defect shape pins at Mutating now (the `$` check was hoisted
    /// above all three skip legs), and the mechanism needles assert
    /// the NEW ordering — fail-closed before any early return.
    // Re-aim (a-shell-r3c-corr): finding pin flipped to closure pin.
    #[test]
    fn f1_skipped_assign_dollar_rehead() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let tcf = flat(&tc_src);
        let sh = read_anchor(SHELL);
        let rt = read_anchor(RUNTIME);

        // ── Defect shapes — Mutating after the corrective: every
        // one mints a Mutating verb post-expansion and the hoisted
        // `$` check now fails closed on the skipped word itself.
        // Re-aim (a-shell-r3c-corr): ReadOnly → Mutating.
        for s in [
            "x=$(echo a rm tmp:v)", // subst RHS re-heads to `rm`
            "x=$v",                 // var RHS re-heads
            "x=${v}",
            "x=1 y=$(echo a rm tmp:v)", // later assign carries $
            "x=$v echo",                // census sees echo; runs `rm echo`
            "xargs X=$v",               // xargs arm, assign-only tail
            "xargs X=${v}",
            "xargs X=1 Y=$v",
            "xargs X=$(echo a rm tmp:v)",
            // the hole inside every construct/connector rest region:
            "if ls; then x=$(echo a rm tmp:v); fi",
            "ls && x=$(echo a rm tmp:v)",
            "while ls; do x=$(echo a rm tmp:v); done",
            "case x in a) x=$(echo a rm tmp:v);; esac",
            // the sweep's third leg — `)`-arm metadata carrying `$`:
            "case x in a$v) rm tmp:v;; esac",
            "case x in a$(echo )) ls;; esac",
            // and a benign-capture `$(` assign: the hoist can't see
            // inside the subst, so it fails closed on the marker.
            "x=$(echo a)",
            "x=$((1+2))",
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "R-SHELL-R3C-REV-1-1 defect shape {s} reopened — the hoisted $ check drifted"
            );
        }

        // ── Covered legs — the check fires where it was placed;
        // these MUST hold before and after any fix.
        for s in [
            "xargs X=$v echo", // skipped-$ + a following verb
            "xargs X=$v rm tmp:x",
            "x=$v rm tmp:x", // as-written verb is seen
            "x=$(echo a) rm tmp:v",
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "covered leg {s} drifted"
            );
        }
        // Honest non-$ legs stay ReadOnly (var-table sanction,
        // inner-verb recursion, literal skipped assigns).
        for s in ["xargs X=1", "xargs X=1 echo ok", "x=1"] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::ReadOnly,
                "honest shape {s} over-gated"
            );
        }

        // ── Mechanism needles, census side: the stage-loop skip now
        // consults `$` on the skipped word BEFORE either exit, the
        // `)`-arm metadata skips do the same, and the xargs arm's
        // `$` check precedes the empty-head return (closure order).
        assert!(
            tcf.contains("ifrun_assign_shape(&rest[..head_end]){"),
            "stage-loop assign skip drifted"
        );
        assert!(
            tc_src.contains("if rest[..head_end].contains(&b'$')"),
            "skipped-assign `$` check missing at the stage-loop skip"
        );
        assert!(
            tc_src.contains("None => break ScriptClass::ReadOnly"),
            "assign-only ReadOnly exhaust drifted"
        );
        let xr = fn_body(&tc_src, "if head == b\"xargs\"");
        let empty = xr
            .find("if inner_head.is_empty()")
            .expect("xargs empty-inner-head early return gone");
        let dollar = xr
            .find(".contains(&b'$')")
            .expect("xargs skipped-prefix `$` check gone");
        assert!(
            dollar < empty,
            "xargs arm ordering regressed — the `$` check must precede the empty return"
        );

        // ── Mechanism needles, dispatch side: expansion splices
        // derived bytes into the segment verbatim; dispatch's assign
        // loop installs then re-heads to the next word as the verb;
        // cmd_xargs re-enters `dispatch` on the post-expansion arg.
        let e = fn_body(&sh, "fn u19_expand(");
        assert!(
            e.contains("dispatch_line(con,"),
            "u19_expand `$(` re-entry drifted"
        );
        let d = fn_body(&sh, "fn dispatch(con: u64, line: &[u8]) -> bool {");
        for n in [
            "u19_assign_shape(&line[..head_end])",
            "u19_assign(con, \"assign\", n, v)",
            "line = &line[head_end + p..]",
        ] {
            assert!(d.contains(n), "dispatch assign-loop needle {n} drifted");
        }
        let x = fn_body(&sh, "fn cmd_xargs(");
        assert!(
            x.contains("dispatch(con, &joined[..jlen])"),
            "cmd_xargs re-entry drifted"
        );
        // The ungated leg: ReadOnly → exec_script, no proposal.
        // Re-aim (a-shell-r3cc-corr): the RO leg now rides
        // `exec_script_ro` (SCRIPT_RO-armed) — the pin requires the
        // stronger armed entry; the confirmed Mutating leg keeps
        // `exec_script` verbatim.
        let rtl = rt.replace(|c| c == ' ' || c == '\t' || c == '\n', "");
        assert!(
            rt.contains("tc::ScriptGate::ReadOnly => {")
                && rtl.contains("gate.exec_script_ro(lines.as_bytes(),res_buf"),
            "ungated ReadOnly exec path drifted"
        );

        // ── Run-side immunity: assigns/xargs in no run alphabet.
        for s in [
            "x=$(echo a rm tmp:v)",
            "x=$v echo",
            "xargs X=$v",
            "xargs X=$(echo a rm tmp:v)",
        ] {
            assert!(
                !tc::run_line_ok(s),
                "run-side admitted {s} — alphabet drift"
            );
        }
    }

    /// (iii) Closures that HOLD — consume seat, census, u32_pos:
    /// the corrective's verified legs stay pinned so a regression
    /// trips here.
    #[test]
    fn consume_seat_census_and_u32pos_hold() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);

        // consume seat: si > 0 plumbing + fail-closed shapes.
        assert!(
            tc_src.contains("for (si, stage) in seg.split(|&b| b == 0x01).enumerate()")
                && tc_src.contains("script_stage_class(head, &rest[head_end..], si > 0)"),
            "consume-seat plumbing drifted"
        );
        for s in [
            "cat tmp:f | xargs echo",
            "cat tmp:f | xargs history",
            "cat tmp:f | xargs trap",
            "cat tmp:f | xargs X=1",
            "cat tmp:f | xargs xargs rm",
            "xargs X=1 rm tmp:v", // F-1-1a closure holds
            "xargs X=1 eval rm tmp:v",
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "consume-seat/assign-skip closure {s} reopened"
            );
        }

        // re-entry census — re-derived 8/4/4 (def + calls).
        assert!(
            sh.matches("dispatch_line(").count() == 8 || sh.matches("dispatch_line(").count() == 9, /* Re-aim (merge u40): +1 pipeline re-entry */
            "dispatch_line census drifted"
        );
        assert_eq!(
            sh.matches("dispatch(").count(),
            4,
            "dispatch census drifted"
        );
        assert_eq!(
            sh.matches("u36_trap_deliver(").count(),
            4,
            "trap-deliver census drifted"
        );
        assert_eq!(tc_src.matches("dispatch_line(").count(), 0);
        assert_eq!(tc_src.matches("dispatch(").count(), 0);

        // u32_pos checked_add + the absent raw add; siblings clean.
        let p = fn_body(&sh, "fn u32_pos(");
        assert!(
            p.contains("let idx = match base.checked_add(k - 1) {"),
            "u32_pos checked index arithmetic drifted"
        );
        assert!(
            !p.contains("let idx = base + k - 1;"),
            "u32_pos raw wrapping add is back"
        );
        assert!(p.contains("if idx >= argc"), "u32_pos bound drifted");
        assert!(p.contains("if k == 0"), "u32_pos k==0 pre-guard drifted");
        let g = fn_body(&sh, "fn u32_pos_index(");
        assert!(
            g.contains("saturating_mul(10).saturating_add"),
            "u32_pos_index saturating fold drifted"
        );
        let j = fn_body(&sh, "fn u32_pos_joined(");
        assert!(
            j.contains("if base >= argc"),
            "u32_pos_joined base guard drifted"
        );
    }

    /// (iv) Re-aims: every "last mod"/"last row" pin this lane trips
    /// admits the successor with `// Re-aim (shell-r3c-rev-1)` — the
    /// old constraint stays, the successor disjoins.
    #[test]
    fn reaims_admit_successor() {
        // The prior own-artifacts pin file must admit this lane's
        // mod/row (its assert widened, never weakened).
        let prev = read_anchor(R_R3REV1);
        assert!(
            prev.contains("r_shell_r3c_rev1"),
            "r_shell_r3_rev1 last-mod pin not re-aimed to r_shell_r3c_rev1"
        );
        assert!(
            prev.contains("shell-r3c-rev-1"),
            "r_shell_r3_rev1 last-row pin not re-aimed to shell-r3c-rev-1"
        );
        assert!(
            prev.contains("Re-aim (shell-r3c-rev-1)"),
            "re-aim marker missing on r_shell_r3_rev1"
        );
        // Marker census across the tree — every tripped pin carries one.
        let mut hits = 0usize;
        let root = repo_root().join("kernel/tests/r01a-host/src");
        for e in std::fs::read_dir(&root).expect("r01a-host/src unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                hits += std::fs::read_to_string(&p)
                    .expect("rs unreadable")
                    .matches("Re-aim (shell-r3c-rev-1)")
                    .count();
            }
        }
        assert!(
            hits >= 2,
            "re-aim marker census {hits} — expected the last-mod + last-row sites"
        );
    }

    /// (v) Own artifacts: `pub mod r_shell_r3c_rev1;` declared exactly
    /// once at lib.rs END (after r_shell_r3_rev1); `| shell-r3c-rev-1 |`
    /// is the last U-ledger row with the lane cells; report + sidecar
    /// exist; the corrective's artifacts still exist.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_shell_r3c_rev1;").count(),
            1,
            "r_shell_r3c_rev1 must be declared exactly once"
        );
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_shell_r3c_rev1;")
                || mods.last().map(|l| l.trim()) == Some("pub mod r_shell_r3cc_rev1;") /* Re-aim (shell-r3cc-rev-1) */ || /* Re-aim (shell-ro-gate-rev-1) */ mods.last().map(|l| l.trim()) == Some("pub mod r_shell_ro_gate_rev1;") || mods.last().is_some_and(|l| crate::successor_admits(l.trim())), /* Re-aim (merge u40) */
            "own mod is not lib.rs's last"
        );
        assert!(
            lib.rfind("pub mod r_shell_r3_rev1;")
                .expect("r_shell_r3_rev1 mod missing")
                < lib
                    .rfind("pub mod r_shell_r3c_rev1;")
                    .expect("own mod missing"),
            "r_shell_r3c_rev1 must land AFTER r_shell_r3_rev1"
        );

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (a-shell-r3c-corr): the corrective appended its own
        // row — own row resolved by prefix, the last row is the
        // corrective's; field-check whichever successor tails own.
        let own_row = if last.starts_with("| shell-r3c-rev-1 |") {
            last
        } else {
            assert!(
                last.starts_with("| a-shell-r3c-corr |")
                || last.starts_with("| shell-r3cc-rev-1 |") /* Re-aim (shell-r3cc-rev-1) */
                || last.starts_with("| a-shell-r3cc-corr |") /* Re-aim (a-shell-r3cc-corr) */ || /* Re-aim (shell-ro-gate-rev-1) */ last.starts_with("| shell-ro-gate-rev-1 |") || /* Re-aim (a-shell-ro-gate-corr) */ last.starts_with("| a-shell-ro-gate-corr |") || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */,
                "the last U-ledger row is neither | shell-r3c-rev-1 | nor | a-shell-r3c-corr |: {last}"
            );
            // Re-aim (shell-r3cc-rev-1): the r3cc review lane's row is
            // admitted by the assert above but carries its own fields.
            if last.starts_with("| a-shell-r3c-corr |") {
                for m in [
                    "corr/shell-r3c",
                    "corr shell-r3c",
                    "docs/a-shell-r3c-corr.md",
                    "shell-r3c-corr.cmd.txt",
                    "closures-confirmed",
                ] {
                    assert!(last.contains(m), "| a-shell-r3c-corr | row missing {m}");
                }
            }
            // Re-aim (a-shell-r3cc-corr): the r3cc corrective's row
            // carries its own cell set.
            if last.starts_with("| a-shell-r3cc-corr |") {
                for m in [
                    "corr/shell-r3cc",
                    "corr shell-r3cc",
                    "docs/a-shell-r3cc-corr.md",
                    "a-shell-r3cc-corr.cmd.txt",
                    "closures-confirmed",
                    "R-SHELL-R3CC-REV-1-1",
                ] {
                    assert!(last.contains(m), "| a-shell-r3cc-corr | row missing {m}");
                }
            }
            *rows
                .iter()
                .rev()
                .find(|x| x.starts_with("| shell-r3c-rev-1 |"))
                .expect("a successor row no longer tails shell-r3c-rev-1's")
        };
        for m in [
            "rev/shell-r3c",
            "rev shell-r3c",
            "docs/shell-r3c-rev-1.md",
            "r_shell_r3c_rev1",
            "shell-r3c-rev-1.cmd.txt",
            "findings-filed",
            "R-SHELL-R3C-REV-1-1",
        ] {
            assert!(own_row.contains(m), "| shell-r3c-rev-1 | row missing {m}");
        }
        for r in [
            "| shell-r3-rev-1 |",
            "| a-shell-r3-corr |",
            "| g22-r3-corr |",
        ] {
            assert!(rows.iter().any(|x| x.starts_with(r)), "{r} ledger row lost");
        }

        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: rev/shell-r3c",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
        // The corrective's artifacts stay.
        assert!(
            repo_root().join("docs/a-shell-r3-corr.md").exists(),
            "a-shell-r3-corr report missing"
        );
        assert!(
            repo_root()
                .join("kernel/logs/solo-integration/a-shell-r3-corr.cmd.txt")
                .exists(),
            "a-shell-r3-corr sidecar missing"
        );
    }

    /// (vi) Production drift bounded: the review lane touched no
    /// production bytes — the cells are the corrective's own counts;
    /// any drift trips the pin.
    #[test]
    fn production_zero_drift() {
        for (f, lines) in [
            (
                SHELL,
                17_230usize, /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): +71 — run wait readback + verdict */ /* Re-aim (merge spawn-runv): +18 RUNV merged */
            ), /* Re-aim (tmpfs-exec): +128 — chmod verb + fs_attr + ATTR run gate */
            /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (a-class2-corr): 16_616 -> 16_621 — SHELL_VARS_MAX pin */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge u40): +957 */ /* Re-aim (merge shell-r3) */
            /* Re-aim (a-shell-r3cc-corr): SCRIPT_RO gate + exec_script_ro */ /* Re-aim (a-shell-ro-gate-corr): +51 for-var restore */ /*  Re-aim (spawn-runv): +18 run→RUNV  */
            (TOOLCALL, 3_660usize), /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge g27): +100 diff verb */ /* Re-aim (merge u40): +6 */ /* Re-aim (merge shell-r3) */
                                    /* Re-aim (a-shell-r3cc-corr): RO table + `)`-consume + Mutating installs */
            (RUNTIME, 3_966usize), /* Re-aim (userland-rt-r1): +18 — F-AURT-2 masked decode + FAULTED census */ /* Re-aim (merge shellverbs-1): union — class2 +5 SHELL/+5 RUNTIME, shellverbs +19 SHELL/+17 TOOLCALL */ /* Re-aim (a-class2-corr): 3_943 -> 3_948 — TOOL_WIN_MAX tie */ /* Re-aim (merge g27): +264 exec_diff */ /* Re-aim (merge shell-r3) */ /* Re-aim (a-shell-r3cc-corr): exec_script_ro leg */
        ] {
            let src = read_anchor(f);
            assert_eq!(
                src.matches('\n').count(),
                lines,
                "{f} LoC drifted past the a-shell-r3-corr delta"
            );
        }
    }
}
