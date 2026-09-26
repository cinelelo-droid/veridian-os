//! r_shell_r3cc_rev1 — shell-r3cc-rev-1 lane pins (rev/shell-r3cc):
//! post-review truth for the adversarial REVIEW of corrective
//! `a-shell-r3c-corr` @ `a81b6014` (claim: docs/a-shell-r3c-corr.md,
//! priors docs/shell-r3c-rev-1.md / docs/a-shell-r3-corr.md /
//! docs/shell-r3-rev-1.md). Verdict: findings-filed 0c/1M/0m/0n.
//!
//! R-SHELL-R3CC-REV-1-1 (major): the `)`-arm's
//! `rest.iter().position(|&b| b == b')')` (assist_toolcall.rs:2636)
//! hunts `)` through the whole remaining stage text — including
//! inside the `case` WORD, where `)` is an ordinary word byte at
//! dispatch (u30_parse_case reads WORD space-delimited :6346-6349).
//! `case a)b in *) rm tmp:v;; esac` splits mid-word: the census
//! re-heads on the word's suffix `b` → ReadOnly, and ` in *) rm
//! tmp:v` is never visited — while `u30_parse_case` reads WORD
//! `a)b`, `u30_arm_head` closes `*)`, `u27_match(b"*", b"a)b")`
//! matches, and `u23_run_list` runs ` rm tmp:v` under an UNGATED
//! `exec_script` (toolcall.rs:2833 ReadOnly leg). Every Mutating
//! verb, `history -c`, trap arms, `eval`/`source`/`xargs` mints and
//! assigns-with-effects are reachable in the hidden list. Third
//! consecutive C2/C3 census-incomplete admit (xargs re-head →
//! skipped-assign `$` → `)`-word): the census keeps a parallel
//! grammar of dispatch's tokenizer; closure (a) mirrors
//! u30_parse_case's word/in grammar or fails closed on a mid-word
//! `)`, closure (b) is the structural fix — a SCRIPT_RO flag on the
//! ungated leg refusing script_head_class==Mutating heads at
//! dispatch.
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
    const REPORT: &str = "docs/shell-r3cc-rev-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-r3cc-rev-1.cmd.txt";
    const R_R3CREV1: &str = "kernel/tests/r01a-host/src/r_shell_r3c_rev1.rs";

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
            "docs/shell-r3cc-rev-1.md missing"
        );
        let r = read_anchor(REPORT);
        for n in [
            "shell-r3cc-rev-1",
            "findings-filed",
            "0c/1M/0m/0n",
            "R-SHELL-R3CC-REV-1-1",
            "position(|&b| b == b')')",
            "u30_parse_case",
            "u30_arm_head",
            "u27_match",
            "u23_run_list",
            "SCRIPT_RO",
            "closure",
            "a-shell-r3c-corr",
            "a81b6014",
            "fa44a392",
        ] {
            assert!(r.contains(n), "report missing {n}");
        }
    }

    /// (ii) R-SHELL-R3CC-REV-1-1 — the `)`-in-WORD desync: defect
    /// shapes pin at TODAY's ReadOnly verdicts (the corrective's
    /// re-aim flips them), controls hold, mechanism needles pin the
    /// naive hunt and the ungated exec leg.
    #[test]
    fn f1_paren_inside_case_word_desync() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);
        let rt = read_anchor(RUNTIME);

        // ── Defect shapes — ReadOnly today: each carries a `)` INSIDE
        // the `case` WORD, so the census re-heads mid-word and the
        // ` in PAT) CMD` tail is never visited while dispatch runs
        // the arm list (u30_parse_case → u30_arm_head → u27_match →
        // u23_run_list → dispatch). Re-aim flips every row to
        // Mutating when the corrective lands.
        for s in [
            "case a)b in a*) rm tmp:v;; esac",
            "case a)b in *) rm tmp:v;; esac",
            "case a)b in a??) rm tmp:v;; esac",
            "case 'a)b' in *) rm tmp:v;; esac",
            "case a)b)c in a*b*c*) rm tmp:v;; esac",
            "case ()x in *) rm tmp:v;; esac",
            "case )a in *) rm tmp:v;; esac",
            // hidden-list reach — every verb family mints
            "case a)b in *) history -c;; esac",
            "case a)b in *) trap ls EXIT;; esac",
            "case a)b in *) eval rm tmp:v;; esac",
            "case a)b in *) xargs rm tmp:v;; esac",
            "case a)b in *) source tmp:v;; esac",
            "case a)b in *) write tmp:v;; esac",
            "case a)b in *) kill x;; esac",
            "case a)b in *) run rm tmp:v;; esac",
            "case a)b in *) x=1 rm tmp:v;; esac",
            "case a)b in a*) eval 'rm tmp:v';; esac",
            // rides a connector too
            "ls && case a)b in *) rm tmp:v;; esac",
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::ReadOnly,
                "R-SHELL-R3CC-REV-1-1 defect shape {s} already closed — re-aim this arm"
            );
        }

        // ── Mutating controls — the `)`-leg works when `)` is at
        // ARM position (or a second command sits in its own
        // segment); these must hold before and after any fix.
        for s in [
            "case ab in a*) rm tmp:v;; esac",       // no `)` in WORD
            "case a)b; in *) rm tmp:v;; esac",      // `in` next seg → caught
            "case a)b in *) rm tmp:v; rm tmp:w;; esac",
            "case a)b in *) rm tmp:v;; esac && rm tmp:w",
            "case x in a) rm tmp:v;; esac",          // plain arm over-gate
            "case a in a)b) rm tmp:v;; esac",        // pat `a`, list `b) rm`
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "control shape {s} over-gated"
            );
        }

        // ── Consistent ReadOnly — nothing dispatches a Mutating verb
        // (no match / malformed / items / read-only verb).
        for s in [
            "case a)b in a) rm tmp:v;; esac",        // pat `a` ≠ `a)b`
            "case a)b in *) ;; esac",                // empty list
            "case a)b in missing *) rm tmp:v;; esac",// missing-in refuse
            "case a)b in *) ls;; esac",              // ls runs — ReadOnly
            "for f in a)b *) rm tmp:v; do ls; done", // items, not commands
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::ReadOnly,
                "consistent shape {s} drifted"
            );
        }

        // ── Mechanism needles, census side: the `)`-leg fires for
        // `case`/`in`/`)`-carrying heads and hunts `)` in `rest`
        // — which still contains the head and never word-bounds.
        for n in [
            "head == b\"case\" || head == b\"in\" || head.contains(&b')')",
            "rest.iter().position(|&b| b == b')')",
        ] {
            assert!(tc_src.contains(n), "`)`-arm needle {n} drifted");
        }
        // The r3c `$`-checks inside the leg stay present (the hole
        // is positional, not `$`-positional).
        assert!(
            tc_src.contains("if rest[..p].contains(&b'$')"),
            "skipped-span `$` check gone"
        );

        // ── Mechanism needles, dispatch side: the WORD read is
        // space-delimited (`)` is data there), the arm's `)` is the
        // pattern close, the list runs through u23_run_list →
        // u23_run_segment → dispatch; `u30_reserved` admits
        // `)`-words (it lists keywords only).
        let pc = fn_body(&sh, "fn u30_parse_case(");
        for n in ["hseg[s] != b' '", "&hseg[i0..s] == b\"in\""] {
            assert!(pc.contains(n), "u30_parse_case needle {n} drifted");
        }
        let ah = fn_body(&sh, "fn u30_arm_head(");
        assert!(
            ah.contains("if b == b')' {") && ah.contains("u27_class_end(seg, p)"),
            "u30_arm_head `)`-close / class-skip drifted"
        );
        let rl = fn_body(&sh, "fn u23_run_list(");
        assert!(
            rl.contains("u23_run_segment(con, seg)"),
            "u23_run_list run needle drifted"
        );
        let rv = fn_body(&sh, "fn u30_reserved(");
        assert!(
            !rv.contains("')'"),
            "u30_reserved grew a `)`-word refusal — dispatch model changed"
        );

        // ── The ungated leg: ReadOnly → exec_script, no proposal;
        // dispatch re-gates Interactive under SCRIPT_CAP but has NO
        // Mutating re-gate — the structural hole class this finding
        // recommends closing with a SCRIPT_RO flag.
        assert!(
            rt.contains("tc::ScriptGate::ReadOnly => {")
                && rt.contains("gate.exec_script(lines.as_bytes(), res_buf)"),
            "ungated ReadOnly exec path drifted"
        );
        let d = fn_body(&sh, "fn dispatch(con: u64, line: &[u8]) -> bool {");
        assert!(
            d.contains("tc::ScriptClass::Interactive"),
            "dispatch's SCRIPT_CAP Interactive re-gate drifted"
        );

        // ── Run-side immunity: `case` is in no run alphabet.
        for s in [
            "case a)b in *) rm tmp:v;; esac",
            "case a)b in a*) rm tmp:v;; esac",
        ] {
            assert!(
                !tc::run_line_ok(s),
                "run-side admitted {s} — alphabet drift"
            );
        }
    }

    /// (iii) r3c closures hold: all three `$` hoists intact at
    /// review HEAD, plus consume-seat and the re-entry census.
    #[test]
    fn r3c_closures_and_census_hold() {
        use crate::assist_toolcall as tc;
        let tc_src = read_anchor(TOOLCALL);
        let sh = read_anchor(SHELL);

        // Every pinned Mutating shape of the r3c fix stays Mutating.
        for s in [
            "x=$(echo a rm tmp:v)",
            "x=$v",
            "x=${v}",
            "x=1 y=$(echo a rm tmp:v)",
            "x=$v echo",
            "xargs X=$v",
            "xargs X=$(echo a rm tmp:v)",
            "case x in a$v) rm tmp:v;; esac",
            "case x in a$(echo )) ls;; esac",
        ] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "r3c closure {s} reopened"
            );
        }
        for s in ["x=1", "xargs X=1", "xargs X=1 echo ok"] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::ReadOnly,
                "honest shape {s} over-gated"
            );
        }
        // Consume seat: si > 0 plumbing + fail-closed shapes.
        assert!(
            tc_src.contains("script_stage_class(head, &rest[head_end..], si > 0)"),
            "consume-seat plumbing drifted"
        );
        for s in ["cat tmp:f | xargs echo", "cat tmp:f | xargs history"] {
            assert_eq!(
                tc::script_gate(s),
                tc::ScriptGate::Mutating,
                "consume-seat {s} reopened"
            );
        }
        // re-entry census — re-derived 8/4/4 (def + calls).
        assert_eq!(sh.matches("dispatch_line(").count(), 8, "dispatch_line census drifted");
        assert_eq!(sh.matches("dispatch(").count(), 4, "dispatch census drifted");
        assert_eq!(sh.matches("u36_trap_deliver(").count(), 4, "trap-deliver census drifted");
        assert_eq!(tc_src.matches("dispatch_line(").count(), 0);
        assert_eq!(tc_src.matches("dispatch(").count(), 0);
        // The dispatch-side assign loop still splices post-expansion.
        let d = fn_body(&sh, "fn dispatch(con: u64, line: &[u8]) -> bool {");
        for n in [
            "u19_assign_shape(&line[..head_end])",
            "line = &line[head_end + p..]",
        ] {
            assert!(d.contains(n), "dispatch assign-loop needle {n} drifted");
        }
    }

    /// (iv) Re-aims: every "last mod"/"last row" pin this lane trips
    /// admits the successor with `// Re-aim (shell-r3cc-rev-1)` — the
    /// old constraint stays, the successor disjoins.
    #[test]
    fn reaims_admit_successor() {
        // The prior own-artifacts pin file must admit this lane's
        // mod/row (its assert widened, never weakened).
        let prev = read_anchor(R_R3CREV1);
        assert!(
            prev.contains("r_shell_r3cc_rev1"),
            "r_shell_r3c_rev1 last-mod pin not re-aimed to r_shell_r3cc_rev1"
        );
        assert!(
            prev.contains("shell-r3cc-rev-1"),
            "r_shell_r3c_rev1 last-row pin not re-aimed to shell-r3cc-rev-1"
        );
        assert!(
            prev.contains("Re-aim (shell-r3cc-rev-1)"),
            "re-aim marker missing on r_shell_r3c_rev1"
        );
        // Marker census across the tree — every tripped pin carries one.
        let mut hits = 0usize;
        let root = repo_root().join("kernel/tests/r01a-host/src");
        for e in std::fs::read_dir(&root).expect("r01a-host/src unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                hits += std::fs::read_to_string(&p)
                    .expect("rs unreadable")
                    .matches("Re-aim (shell-r3cc-rev-1)")
                    .count();
            }
        }
        assert!(
            hits >= 2,
            "re-aim marker census {hits} — expected the last-mod + last-row sites"
        );
    }

    /// (v) Own artifacts: `pub mod r_shell_r3cc_rev1;` declared
    /// exactly once at lib.rs END (after r_shell_r3c_rev1);
    /// `| shell-r3cc-rev-1 |` is the last U-ledger row with the lane
    /// cells; report + sidecar exist; the corrective's artifacts
    /// still exist.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_shell_r3cc_rev1;").count(),
            1,
            "r_shell_r3cc_rev1 must be declared exactly once"
        );
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        assert_eq!(
            mods.last().map(|l| l.trim()),
            Some("pub mod r_shell_r3cc_rev1;"),
            "own mod is not lib.rs's last"
        );
        assert!(
            lib.rfind("pub mod r_shell_r3c_rev1;").expect("r_shell_r3c_rev1 mod missing")
                < lib.rfind("pub mod r_shell_r3cc_rev1;").expect("own mod missing"),
            "r_shell_r3cc_rev1 must land AFTER r_shell_r3c_rev1"
        );

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| shell-r3cc-rev-1 |"),
            "the last U-ledger row is not | shell-r3cc-rev-1 |: {last}"
        );
        for m in [
            "rev/shell-r3cc",
            "rev shell-r3cc",
            "docs/shell-r3cc-rev-1.md",
            "r_shell_r3cc_rev1",
            "shell-r3cc-rev-1.cmd.txt",
            "findings-filed",
            "R-SHELL-R3CC-REV-1-1",
        ] {
            assert!(last.contains(m), "| shell-r3cc-rev-1 | row missing {m}");
        }
        for r in [
            "| shell-r3c-rev-1 |",
            "| a-shell-r3c-corr |",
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
            "BRANCH: rev/shell-r3cc",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
        // The corrective's + prior review's artifacts stay.
        for f in [
            "docs/a-shell-r3c-corr.md",
            "docs/shell-r3c-rev-1.md",
            "docs/a-shell-r3-corr.md",
            "docs/shell-r3-rev-1.md",
            "kernel/logs/solo-integration/shell-r3c-corr.cmd.txt",
            "kernel/logs/solo-integration/shell-r3c-rev-1.cmd.txt",
            "kernel/logs/solo-integration/a-shell-r3-corr.cmd.txt",
            "kernel/logs/solo-integration/shell-r3-rev-1.cmd.txt",
        ] {
            assert!(repo_root().join(f).exists(), "{f} missing");
        }
    }

    /// (vi) Production drift bounded: the review lane touched no
    /// production bytes — the cells are the corrective's own counts;
    /// any drift trips the pin.
    #[test]
    fn production_zero_drift() {
        for (f, lines) in [
            (SHELL, 14_224usize),
            (TOOLCALL, 3_156usize),
            (RUNTIME, 3_122usize),
        ] {
            let src = read_anchor(f);
            assert_eq!(
                src.matches('\n').count(),
                lines,
                "{f} LoC drifted past the a-shell-r3c-corr delta"
            );
        }
    }
}
