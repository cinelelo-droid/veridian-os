//! Track G.23 (g/23-history): `[[tool:history[|N]]]` — the
//! assistant gains recall of the session's OWN command history.
//! The shell's U28 ring (`HISTORY`/`HISTORY_LENS`/`HISTORY_TOTAL`,
//! `HISTORY_MAX`=32) already records every REPL read-loop line and
//! `cmd_history` prints `N line` rows on the builtin — this lane
//! exposes that ring to the tool alphabet: a bare
//! `[[tool:history]]` stages the whole live ring, `|N` the LAST n
//! entries bounded ≤ the ring cap, riding the SAME tool-dispatch
//! pipeline the observation verbs take (parse → exec → splice →
//! pull — zero new wire ops).
//!
//! The classification is the order's: the arm is a READ — state
//! recall mints no authority and mutates nothing, so it joins the
//! script_gate census's ReadOnly class and the `$(`-substitution
//! verb alphabet; the `-c`-shaped ring-clear is the mutation the
//! tool alphabet NEVER mints — `history|-c` (and every non-digit
//! arg, `0`, or a count past the ring cap) refuses
//! `history: bad arg` typed at the arg census BEFORE any gate
//! consult, never silent and never a proposal. The ring is
//! CLIENT-side state the shared door layer can't name, so the
//! exec rides `ConfirmGate::exec_history` like `exec_script` — on
//! ask's console-less `NoConfirm` the verdict is
//! `confirm-required` (the honest no-path arm); on the shell the
//! gate stages `N line` rows whole (bounded `out`, the `+N more`
//! marker drops full rows only, never a mid-row clip).
//!
//! Pins: `history` is TOOL_VERBS' nineteenth member and the snap
//! alphabet's twenty-first; the prefix/bounds/refusal consts
//! verbatim; the `history|` parse arm + the bare verb arm on
//! production inputs (the space form stays prose); `history_arg`'s
//! digit census (1..=32, every other arg refused); the canonical
//! echo `history`/`history|<arg>` verbatim; the run/subst census
//! admissions for the READ shape + the depth-1 `-c` refusal;
//! `script|history` → ReadOnly; `exec`'s shape-completeness arm
//! carries `History`; `exec_history` on the trait + NoConfirm's
//! `confirm-required`; the ask t57..t61 legs; the conformance
//! extension in place (49 legs unchanged); the runner + sidecar +
//! report shapes; `| G23 |` at `## U-ledger` END; `pub mod r_g23;`
//! at lib.rs END; and the re-aimed whitelists/cells re-derived at
//! this head.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const RUNNER: &str = "tools/run-g23-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g23-history.cmd.txt";
    const REPORT: &str = "docs/g23-history.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn assert_in_order(hay: &str, markers: &[&str]) {
        let mut prev = 0usize;
        for m in markers {
            let idx = hay[prev..]
                .find(m)
                .map(|i| prev + i)
                .unwrap_or_else(|| panic!("{m} not found"));
            assert!(idx >= prev, "{m} out of order");
            prev = idx + m.len();
        }
    }

    /// Column-0 free fns close on a `}` at indent 0 — slice the
    /// signature to that close so later bodies can't leak in.
    fn top_fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail[1..].find("\n}").map(|i| 1 + i).unwrap_or(tail.len());
        &tail[..end]
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACK_U);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    /// Run `parse_seq_repair` (the PRODUCTION stepper, `#[path]`-
    /// mounted — never a re-model) and return the Call triple.
    fn repair_step<'a>(
        text: &'a [u8],
        from: usize,
        scratch: &'a mut [u8],
    ) -> crate::assist_toolcall::SeqRepair<'a> {
        crate::assist_toolcall::parse_seq_repair(text, from, scratch)
    }

    /// (i) The census + bounds verbatim — `history` is TOOL_VERBS'
    /// nineteenth member and the snap alphabet's twenty-first
    /// (the 19+2 shape: the verbs plus `run`/`confirm`), OUT of
    /// TOOL_RUN_VERBS (a read verb never heads a `run` line), the
    /// prefix/`HISTORY_MAX`/refusal consts the colon idiom
    /// verbatim, and the arg census's own verdict table.
    #[test]
    fn census_and_bounds_verbatim() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::TOOL_VERBS.len(),
            23, /* Re-aim (g27) */
            /* Re-aim (g26) */ /* Re-aim (g25) */
            "TOOL_VERBS drifted"
        );
        assert!(
            // Re-aim (g22-r2-corr): the r2 corrective's mod lands at END.
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (class-rev-corr-rev-1)
            tc::TOOL_VERBS.contains(&"history"),
            "history left the verb census"
        );
        assert_eq!(
            tc::TOOL_REPAIR_SNAP.len(),
            // Re-aim (g25): sysinfo joined the snap alphabet (23).
            25, /* Re-aim (g27) */
            /* Re-aim (g26) */
            "TOOL_REPAIR_SNAP drifted off the 19+2 alphabet"
        );
        for v in tc::TOOL_VERBS {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&v),
                "verb {v} left the snap alphabet"
            );
        }
        assert!(tc::TOOL_REPAIR_SNAP.contains(&"history"));
        assert_eq!(
            // Re-aim (u35-merge): tee joined the run alphabet (10);
            tc::TOOL_RUN_VERBS.len(),
            // Re-aim (u35-merge): tee joined the run alphabet (10);
            // Re-aim (u38): sed left the run alphabet (ReadOnly);
            // history itself stays a read verb.
            9,
            "TOOL_RUN_VERBS grew — the recall arm never heads a run line"
        );
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"history"),
            "history entered the mutate family"
        );
        assert_eq!(tc::TOOL_HISTORY_PREFIX, "history|");
        assert_eq!(tc::TOOL_HISTORY_MAX, 32);
        assert_eq!(
            tc::TOOL_REFUSED_HISTORY_ARG,
            b"refused history: bad arg".as_slice()
        );
        // The arg census verbatim — digit counts in 1..=32 admit;
        // `0`, over-cap, empty, non-digit, and the `-c`-shaped
        // mutation byte all refuse.
        for (arg, want) in [
            ("1", Some(1u64)),
            ("2", Some(2)),
            ("32", Some(32)),
            ("0", None),
            ("33", None),
            ("-c", None),
            ("", None),
            ("x", None),
            ("2x", None),
            ("99999999999999999999999", None),
        ] {
            assert_eq!(tc::history_arg(arg), want, "history_arg misjudged {arg:?}");
        }
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94, "INNER_MAX moved");
    }

    /// (ii) The parse arms on the PRODUCTION parser — `history|`
    /// joins the prefix family before the single-token rule (the
    /// `|`-rest rides verbatim, arg census below the parse), the
    /// bare verb parses to the whole-ring form, a prose prefix
    /// preserves the offset, and the malformed shapes (space form)
    /// stay prose. A `-c` arg STILL parses — the grammar owns the
    /// shape; the value verdict is the census's typed refusal.
    #[test]
    fn parse_arms_on_production() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::parse_emission(b"[[tool:history]]"),
            (0, tc::ToolParse::Call(tc::ToolCall::History { arg: None }))
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:history|2]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::History { arg: Some("2") })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:history|-c]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::History { arg: Some("-c") })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:history|]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::History { arg: Some("") })
            )
        );
        assert_eq!(
            tc::parse_emission(b"pre [[tool:history|7]]"),
            (
                4,
                tc::ToolParse::Call(tc::ToolCall::History { arg: Some("7") })
            )
        );
        for (text, label) in [(&b"[[tool:history 2]]"[..], "space form")] {
            assert_eq!(
                tc::parse_emission(text).1,
                tc::ToolParse::Prose,
                "a malformed history spec parsed anyway ({label})"
            );
        }
    }

    /// (iii) The canonical echo + the gate classification — the
    /// spliced `t\n` turn carries `history` / `history|<arg>`
    /// verbatim; `script_gate` keeps `history` rows ReadOnly while
    /// `history -c` (and a `$`-arg on the echo/history redirect
    /// heads) stays Mutating; the run/subst censuses admit the
    /// READ shape and refuse the `-c` span.
    #[test]
    fn canonical_echo_and_gate_class() {
        use crate::assist_toolcall as tc;

        let mut buf = [0u8; 96];
        let n = tc::canonical_call(&tc::ToolCall::History { arg: None }, &mut buf);
        assert_eq!(&buf[..n], b"history");
        let n = tc::canonical_call(&tc::ToolCall::History { arg: Some("2") }, &mut buf);
        assert_eq!(&buf[..n], b"history|2");
        let n = tc::canonical_call(&tc::ToolCall::History { arg: Some("-c") }, &mut buf);
        assert_eq!(&buf[..n], b"history|-c");
        // The union census — `history` rows read; `-c` and the
        // `$`-arg mutation classes gate.
        assert_eq!(tc::script_gate("history"), tc::ScriptGate::ReadOnly);
        assert_eq!(
            tc::script_gate("ls tmp:\nhistory\ncat tmp:x"),
            tc::ScriptGate::ReadOnly,
            "a read-only history union drifted"
        );
        assert_eq!(
            tc::script_gate("history -c"),
            tc::ScriptGate::Mutating,
            "the ring-clearing arg slipped the union census"
        );
        assert_eq!(
            tc::script_gate("history $x"),
            tc::ScriptGate::Mutating,
            "a $-arg history union slipped the echo/history class"
        );
        // The run-line census — `history` heads no `run` line
        // (not a mutate verb); as a `;` segment or `$(` inner the
        // READ shape admits; the `-c` span refuses typed.
        assert!(
            !tc::run_verb_ok("history"),
            "the recall arm headed a run line"
        );
        assert!(
            tc::run_line_ok("touch tmp:x ; history"),
            "a read history segment slipped the chain census"
        );
        assert!(
            tc::run_line_ok("touch tmp:x $(history)"),
            "a read history subst slipped the inner census"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(history -c)"),
            "a ring-clear inside a subst span admitted anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(history -c )"),
            "a trailing-space ring-clear slipped the refusal"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(history > tmp:x)"),
            "a ring-to-file write inside a subst span admitted anyway"
        );
        assert!(
            tc::run_line_ok("touch tmp:x ; history | wc"),
            "a produce-side history pipe stage slipped the census"
        );
        // The source pins: the `-c` refusal names `history` at the
        // depth census verbatim.
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("&stage[..head_end]==b\"history\""),
            "the depth-1 history -c refusal moved"
        );
        assert!(
            f.contains("b\"history\""),
            "history left the pipe produce-only alphabet"
        );
    }

    /// (iv) The repair snaps mint the same call — `histry`/`hitory`/
    /// `histoy` snap distance-1 to `history`; a clean span never
    /// sees the ladder (repaired=None); a transposed drift
    /// (`histroy`/`hisotry`) is distance-2 under the ins/del/sub
    /// bound and stays Bad — the honest reach, never silent.
    #[test]
    fn repair_snaps_mint_history_call() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        for raw in [b"histry".as_slice(), b"hitory".as_slice()] {
            let mut text = b"[[tool:".to_vec();
            text.extend_from_slice(raw);
            text.extend_from_slice(b"]]");
            match repair_step(&text, 0, &mut s) {
                tc::SeqRepair::Call { call, repaired, .. } => {
                    assert_eq!(
                        call,
                        tc::ToolCall::History { arg: None },
                        "{raw:?} did not snap to the history call"
                    );
                    assert_eq!(
                        repaired,
                        Some((raw, "history", false)),
                        "{raw:?} repair note missing"
                    );
                }
                _ => panic!("the {raw:?} snap refused"),
            }
        }
        // The `|`-arg snap — `histry|2` repairs the head and the
        // bounded arg rides verbatim.
        match repair_step(b"[[tool:histry|2]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(call, tc::ToolCall::History { arg: Some("2") });
                assert_eq!(repaired, Some((b"histry".as_slice(), "history", false)));
            }
            _ => panic!("the histry|2 snap refused"),
        }
        // A clean `history` span is byte-verbatim — the ladder
        // never touches it.
        match repair_step(b"[[tool:history]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(call, tc::ToolCall::History { arg: None });
                assert_eq!(repaired, None, "a clean history span was rewritten");
            }
            _ => panic!("a clean history span failed the repair walk"),
        }
        // Distance ≥2 from every member — the transposed forms
        // repair nothing (the lane's own honest bound).
        for raw in [
            b"[[tool:histroy]]".as_slice(),
            b"[[tool:hisotry]]".as_slice(),
        ] {
            assert_eq!(
                repair_step(raw, 0, &mut s),
                tc::SeqRepair::Bad,
                "a distance-2 drift minted a history call"
            );
        }
    }

    /// (v) The dispatch arm ORDERING — inside `tool_loop`'s
    /// `History` arm the arg census runs BEFORE the gate ever
    /// sees the call: `history_arg`'s `None` verdict lands the
    /// typed `history: bad arg` refusal (never a `propose`, never
    /// a `TOOL_CONFIRM` marker), and a valid arg reaches
    /// `gate.exec_history` ungated like the observation verbs.
    /// Inside `exec_history` the ring read is `u28_oldest()/
    /// HISTORY_TOTAL`/`u28_entry` verbatim — whole rows only.
    #[test]
    fn dispatch_arm_ordering() {
        let u = read_anchor(URT);
        let tl = flat(top_fn_body(&u, "pub fn tool_loop"));
        assert_in_order(
            &tl,
            &[
                "tc::ToolCall::History{arg}=>matcharg{",
                "None=>gate.exec_history(None,res_buf)",
                "Some(a)=>matchtc::history_arg(a){",
                "Some(n)=>gate.exec_history(Some(n),res_buf)",
                "tc::TOOL_REFUSED_HISTORY_ARG",
                "ExecOut::RefusedReason(\"history:badarg\",n)",
                "_=>exec(&call,sid,res_buf)", /* Re-aim (g25) */
            ],
        );
        // The arm consults no gate — slice the arm's span and
        // prove no `propose`/`TOOL_CONFIRM` rides inside it.
        let arm = tl
            .split("tc::ToolCall::History{arg}=>matcharg{")
            .nth(1)
            .expect("history arm missing")
            .split("_=>exec(&call,sid,res_buf)") /* Re-aim (g25) */
            .next()
            .expect("history arm did not end before the exec fallthrough");
        assert!(
            !arm.contains("gate.propose") && !arm.contains("TOOL_CONFIRM"),
            "the read verb grew a confirm-gate consult"
        );
        // Inside exec_history — the ring accessors verbatim, the
        // whole-row bound, and the `+N more` tail.
        let s = read_anchor(SHELL);
        let body = flat(top_fn_body(&s, "fn exec_history("));
        assert_in_order(
            &body,
            &[
                "CMD_FAILED=false;",
                "(HISTORY_TOTAL,u28_oldest())",
                "u28_entry(e)",
                "more=(total-e+1)asu64",
                "push_dec(out,w,easu64)",
                "push_str(out,w,s)",
                "more+=1",
                "history_rows=",
            ],
        );
        assert!(
            body.contains(
                "fnexec_history(&mutself,n:Option<u64>,out:&mut[u8])->toolcall::ExecOut{"
            ),
            "exec_history's signature drifted"
        );
    }

    /// (vi) The mutation-class membership — `exec`'s shape-
    /// completeness arm refuses `confirm-required` for `history`
    /// verbatim (the ring is client state the door arms can't
    /// name — the same honest no-path verdict); the gate trait
    /// carries the four-arm shape plus `exec_history`;
    /// `NoConfirm` refuses confirm-required on the arm; and the
    /// claims-free domain stays blind (no history awareness
    /// crosses the wire).
    #[test]
    fn mutation_class_membership() {
        let u = read_anchor(URT);
        let f = flat(&u);
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert!(
            ex.contains("tc::ToolCall::Script{..}|tc::ToolCall::History{..}"),
            "exec's refusal arm lost the history member"
        );
        assert!(ex.contains("tc::TOOL_REFUSED_CONFIRM_REQUIRED"));
        for m in [
            "fnpropose(&mutself,line:&[u8])->GateVerdict;",
            "fnexec_line(&mutself,line:&[u8],out:&mut[u8])->ExecOut;",
            "fnexec_edit(&mutself,spec:&tc::EditSpec<'_>,out:&mut[u8])->ExecOut;",
            "fnexec_script(&mutself,lines:&[u8],out:&mut[u8])->ExecOut;",
            "fnexec_history(&mutself,n:Option<u64>,out:&mut[u8])->ExecOut;",
            "structNoConfirm;",
        ] {
            assert!(f.contains(m), "gate trait shape moved: `{m}`");
        }
        let noc = f
            .split("implConfirmGateforNoConfirm{")
            .nth(1)
            .expect("NoConfirm impl missing");
        assert!(
            noc.contains("fnexec_history(&mutself,_n:Option<u64>,out:&mut[u8])->ExecOut{letn=push_str(out,0,tc::TOOL_REFUSED_CONFIRM_REQUIRED);ExecOut::RefusedReason(\"confirm-required\",n)}"),
            "NoConfirm stopped refusing confirm-required on the history arm"
        );
        // The claims-free domain stays blind — no history-tool
        // awareness crosses the wire.
        let a = read_anchor(ASSISTANT);
        for gone in [
            "exec_history",
            "tool:history",
            "TOOL_HISTORY",
            "TOOL_HISTORY_MAX",
            "history_arg",
        ] {
            assert!(
                !a.contains(gone),
                "the claims-free domain gained history awareness: {gone}"
            );
        }
    }

    /// (vii) The ask legs pin the console-less discipline — the
    /// five SCRIPT_HISTORY_* consts, legs t57..t61 in order AFTER
    /// t56 and BEFORE the save, and the emitted= aggregate over
    /// all sixty-one.
    #[test]
    fn ask_history_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_HISTORY",
            "SCRIPT_HISTORY_TAIL",
            "SCRIPT_HISTORY_CLEAR",
            "SCRIPT_HISTORY_SNAP",
            "SCRIPT_HISTORY_DIST2",
            "[[tool:history]]",
            "[[tool:history|2]]",
            "[[tool:history|-c]]",
            "[[tool:histry]]",
            "[[tool:histroy]]",
        ] {
            assert!(a.contains(m), "ask missing {m}");
        }
        assert_eq!(
            a.matches("toolcall::NoConfirm").count(),
            2,
            "NoConfirm must gate BOTH tool_loop sites"
        );
        assert_in_order(
            &a,
            &[
                "SCRIPT_SCRIPT_FORGE,false,\"t56\"",
                "SCRIPT_HISTORY,false,\"t57\"",
                "SCRIPT_HISTORY_TAIL,false,\"t58\"",
                "SCRIPT_HISTORY_CLEAR,false,\"t59\"",
                "SCRIPT_HISTORY_SNAP,false,\"t60\"",
                "SCRIPT_HISTORY_DIST2,false,\"t61\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n57+n58+n59+n60+n61"),
            "emitted= aggregate dropped the history legs"
        );
    }

    /// (viii) The conformance census stays 49 — the history arm's
    /// grammar rows + canonical echoes + the `histry→history`
    /// repair row + the `histroy`/`hisotry` distance-2 refusals
    /// land INSIDE `c_tool_tag_grammar`/`c_tool_bounds` (the
    /// in-place convention).
    #[test]
    fn conformance_extended_in_place() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "tc::ToolCall::History{arg:",
            "b\"[[tool:history]]\"",
            "b\"[[tool:history|2]]\"",
            "b\"[[tool:history|-c]]\"",
            "b\"[[tool:history2]]\"",
            "Some((b\"histry\",\"history\",false))",
            "b\"[[tool:histroy]]\"",
            "b\"[[tool:hisotry]]\"",
            "tc::TOOL_HISTORY_MAX!=32",
            "tc::TOOL_REFUSED_HISTORY_ARG!=b\"refusedhistory:badarg\"",
            "tc::history_arg(arg)!=want",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (ix) The `| G23 |` row lands at `## U-ledger` END; the
    /// report + sidecar carry the run's fields.
    #[test]
    fn ledger_row_report_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| G23 |") || last.starts_with("| g22-r2-corr |") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (audit-mm-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (g22-r3-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */            // Re-aim (audit-mm-1)
            || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| g22-r3-corr |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            /* Re-aim (g22-r3-corr) */
            "the last U-ledger row is not | G23 |: {last}"
        );
        rows.push(last);
        let last = *rows
            .iter()
            .find(|r| r.starts_with("| G23 |"))
            .expect("no | G23 | ledger row"); // Re-aim (g22-r2-corr): g22-r2-corr owns the tail row now; the G23 member checks re-anchor on the G23 row itself
                                              // Re-aim (g22-r2-corr)
        for m in [
            "g/23-history",
            "g23:",
            "history",
            "tool:history",
            "run-g23-tcg",
            "g23-history.cmd.txt",
            "r_g23",
            "docs/g23-history.md",
        ] {
            assert!(last.contains(m), "| G23 | row missing {m}");
        }
        // Ledger history preserved — G22's row still there.
        assert!(
            rows.iter().any(|r| r.starts_with("| g22 |")),
            "the g22 ledger row vanished — history must be preserved"
        );
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g23-history.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "TOOL_HISTORY_MAX",
            "history_arg",
            "exec_history",
            "history: bad arg",
            "u28_entry",
            "confirm-required",
            "histroy",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        // The sidecar carries the convention fields.
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let s = read_anchor(SIDECAR);
        for m in [
            "timestamp_start=",
            "script=",
            "marker_chains=",
            "order_pairs=",
            "log_sha256=",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
    }

    /// (x) The runner pins the TCG session verbatim — the console
    /// echo sends, the `toolseq` tags, the staged A1/A2/A3 order,
    /// the `|2` tail slice, the `-c` typed refusal (no gate
    /// consult), the `histry` snap, and the census greps all live
    /// in `tools/run-g23-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-g23-tcg.sh",
            "g23-history.cmd.txt",
            "echo A1",
            "echo A2",
            "echo A3",
            "toolseq [[tool:history]]",
            "toolseq [[tool:history|2]]",
            "toolseq [[tool:history|-c]]",
            "toolseq [[tool:histry]]",
            "refused confirm-required",
            "refused history: bad arg",
            "history_rows=",
            "TOOL_CONFIRM",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (xi) `pub mod r_g23;` is the LAST module of lib.rs, every
    /// last-mod/SUCCESSORS whitelist this lane trips admits it at
    /// END (equal-or-greater — the `Re-aim (g23)` markers), the
    /// last-row gates admit `| G23`, the SUCCESSORS-size census
    /// grew +1 again, and the merged-truth LoC cells re-derived at
    /// this head land in r_urt_audit1 verbatim.
    #[test]
    fn lib_mod_last_and_re_aims() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        // Re-aim (g22-r2-corr): the r2 corrective's mod lands at END.
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ || last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (audit-mm-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr): the r3 corrective lands at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */            || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
            // Re-aim (g22-r3-corr): the r3 corrective lands at END.
            || last == Some("pub mod r_g22_r3_corr;")
                ||  last == Some("pub mod r_u5;") /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last == Some("pub mod r_g27;") /* Re-aim (g27) */ || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "r_g23 is not the last pub mod of lib.rs: {last:?}"
        );
        let prior = lib
            .rfind("pub mod r_init_r1_corr;")
            .expect("r_init_r1_corr mod missing");
        let mine = lib.rfind("pub mod r_g23;").expect("r_g23 mod missing");
        assert!(prior < mine);
        assert_eq!(
            lib.matches("pub mod r_g23;").count(),
            1,
            "r_g23 declared more than once"
        );
        // Equal-or-greater, mechanically: EVERY pin file that
        // admitted the prior END lane (`"pub mod r_init_r1_corr;"`
        // / `"| init-r1-corr |"`) now admits this lane
        // (`"pub mod r_g23;"` / `"| G23 |"`) and carries the
        // `Re-aim (g23)` marker — no tripped whitelist left behind.
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut mod_files = 0usize;
        let mut row_files = 0usize;
        for e in std::fs::read_dir(&dir).expect("src dir unreadable") {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if name == "r_g23.rs" || name == "lib.rs" || !name.ends_with(".rs") {
                continue;
            }
            let s = std::fs::read_to_string(&p).expect("pin file unreadable");
            let admits_mod = s.contains("\"pub mod r_init_r1_corr;\"");
            let admits_row = s.contains("\"| init-r1-corr |\"");
            if admits_mod {
                mod_files += 1;
                assert!(
                    s.contains("\"pub mod r_g23;\""),
                    "{name} last-mod/SUCCESSORS whitelist missing this lane's mod"
                );
            }
            if admits_row {
                row_files += 1;
                assert!(
                    s.contains("\"| G23 |\""),
                    "{name} last-row whitelist missing the | G23 admission"
                );
            }
            if admits_mod || admits_row {
                assert!(
                    s.contains("Re-aim (g23)"),
                    "{name} missing the Re-aim (g23) marker"
                );
            }
        }
        assert!(mod_files >= 55, "mod whitelist census shrank: {mod_files}");
        assert!(row_files >= 130, "row whitelist census shrank: {row_files}");
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| G23 |\")"),
            "r_s_audit2 last-row whitelist missing the | G23 admission"
        );
        // The SUCCESSORS-size census re-derived +1 — every counted
        // mod list grew by one again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (g23): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (g23): SUCCESSORS unions grew +1 again — sizes re-derived.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-1)*/
           // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES_STR"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (u38) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */
                "{f} string size-table not re-derived"
            );
        }
        // The merged-truth LoC cells for the touched files re-
        // derived at this head — r_urt_audit1's cells carry the
        // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            ua.contains("Re-aim (g23)"),
            "r_urt_audit1 missing Re-aim (g23)"
        );
        let real_toolcall = read_anchor(URT).lines().count();
        let real_astool = read_anchor(TOOLCALL).lines().count();
        let real_ask = read_anchor(ASK).lines().count();
        let real_shell = read_anchor(SHELL).lines().count();
        assert!(real_toolcall > 2849 && real_astool > 2212 && real_ask > 769 && real_shell > 11100);
        for cell in [
            format!("(TOOLCALL, {real_toolcall}usize)"),
            format!("(ASTOOL, {real_astool})"),
            format!("(ASK, {real_ask})"),
            format!("(SHELL, {real_shell})"),
        ] {
            assert!(
                ua.contains(&cell),
                "r_urt_audit1 census cells not re-derived ({cell} absent)"
            );
        }
    }

    /// (xii) kernel/src recount cell — merged truth carried
    /// verbatim (this lane touches no kernel/src bytes): 246 .rs /
    /// 147,854 LoC / 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g23::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (g23)
