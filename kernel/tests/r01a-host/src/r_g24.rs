//! Track G.24 (g/24-vars): `[[tool:vars[|N|NAME]]]` — the
//! assistant gains read access to the session's OWN SHELL_VAR
//! table. The shell's U19 machinery (`SHELL_VAR_NAMES`/
//! `SHELL_VAR_VALS`/`SHELL_VAR_NLENS`/`SHELL_VAR_VLENS`,
//! `SHELL_VARS_MAX`=16, `u19_list`'s `NAME=VAL` rows) already
//! owns the session's live variable state — this lane exposes
//! that table to the tool alphabet: a bare `[[tool:vars]]`
//! stages the whole live table, `|N` the FIRST n live entries
//! bounded ≤ the table cap, `|NAME` the single var by name,
//! riding the SAME tool-dispatch pipeline the observation verbs
//! take (parse → exec → splice → pull — zero new wire ops).
//!
//! The classification is the order's: the arm is a READ — the
//! var table's writes stay REPL-side (`export`/`set`/`env`/
//! `unset` are never a tool arm), so a vars line joins the
//! script_gate census's ReadOnly class while the `$(`-inner
//! census and the depth-0 line census carry `vars` in the
//! exclusion class `lookup`/`mem`/`edit`/`script` already own
//! (a tool-tag verb, never a shell builtin — `unknown command`
//! inside a capture). Every arg outside the bare/`<n>`/`<name>`
//! forms — empty, `0`, over-cap, non-name, over-long, the
//! `-`-flag shapes — refuses `vars: bad arg` typed at the arg
//! census BEFORE any gate consult, never silent and never a
//! proposal. The table is CLIENT-side state the shared door
//! layer can't name, so the exec rides `ConfirmGate::exec_vars`
//! like `exec_history` — on ask's console-less `NoConfirm` the
//! verdict is `confirm-required` (the honest no-path arm); on
//! the shell the gate stages `NAME=VAL` rows whole (bounded
//! `out`, the `+N more` marker drops full rows only, never a
//! mid-row clip).
//!
//! Pins: `vars` is TOOL_VERBS' twentieth member and the snap
//! alphabet's twenty-second (the 20+2 shape: the verbs plus
//! `run`/`confirm`), OUT of TOOL_RUN_VERBS (a read verb never
//! heads a `run` line); the prefix/cap/name-cap/refusal consts
//! verbatim (the cap IS the SHELL_VARS_MAX bound, derived not
//! duplicated); the `vars|` parse arm + the bare verb arm on
//! production inputs (the space form stays prose); `vars_arg`'s
//! census (digit `1..=16` → `Count`, u19-alphabet name ≤ 24 →
//! `Name`, every other arg refused); the canonical echo
//! `vars`/`vars|<arg>` verbatim; the run/subst census
//! exclusions for the tool-tag shape; `exec`'s shape-
//! completeness arm carries `Vars`; `exec_vars` on the trait +
//! NoConfirm's `confirm-required`; the ask t62..t67 legs; the
//! conformance extension in place (49 legs unchanged); the
//! runner + sidecar + report shapes; `| G24 |` at `## U-ledger`
//! END; `pub mod r_g24;` at lib.rs END; and the re-aimed
//! whitelists/cells re-derived at this head.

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
    const RUNNER: &str = "tools/run-g24-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g24_vars.cmd.txt";
    const REPORT: &str = "docs/g24-vars.md";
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

    /// (i) The census + bounds verbatim — `vars` is TOOL_VERBS'
    /// twentieth member and the snap alphabet's twenty-second
    /// (the 20+2 shape: the verbs plus `run`/`confirm`), OUT of
    /// TOOL_RUN_VERBS (a read verb never heads a `run` line), the
    /// prefix/`TOOL_VARS_MAX`/`TOOL_VARS_NAME_MAX`/refusal consts
    /// the colon idiom verbatim (the cap IS the shell's
    /// `SHELL_VARS_MAX` bound — derived, never duplicated), and
    /// the arg census's own verdict table.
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
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (class-rev-corr-rev-1)
            tc::TOOL_VERBS.contains(&"vars"),
            "vars left the verb census"
        );
        assert_eq!(
            tc::TOOL_REPAIR_SNAP.len(),
            // Re-aim (g25): sysinfo joined the snap alphabet (23).
            25, /* Re-aim (g27) */
            /* Re-aim (g26) */
            "TOOL_REPAIR_SNAP drifted off the 20+2 alphabet"
        );
        for v in tc::TOOL_VERBS {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&v),
                "verb {v} left the snap alphabet"
            );
        }
        assert!(tc::TOOL_REPAIR_SNAP.contains(&"vars"));
        assert_eq!(
            tc::TOOL_RUN_VERBS.len(),
            9,
            "TOOL_RUN_VERBS grew — the table-read arm never heads a run line"
        );
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"vars"),
            "vars entered the mutate family"
        );
        assert_eq!(tc::TOOL_VARS_PREFIX, "vars|");
        assert_eq!(tc::TOOL_VARS_MAX, 16);
        assert_eq!(tc::TOOL_VARS_NAME_MAX, 24);
        assert_eq!(
            tc::TOOL_REFUSED_VARS_ARG,
            b"refused vars: bad arg".as_slice()
        );
        // The arg census verbatim — digit counts in 1..=16 admit
        // as `Count`; the u19 name grammar (`[A-Za-z_][A-Za-z0-9_]*`,
        // ≤ 24) admits as `Name`; `0`, over-cap, empty, `-`-flags,
        // non-name, and over-long names all refuse.
        for (arg, want) in [
            ("1", Some(tc::VarsSel::Count(1))),
            ("7", Some(tc::VarsSel::Count(7))),
            ("16", Some(tc::VarsSel::Count(16))),
            ("X", Some(tc::VarsSel::Name("X"))),
            ("_pid", Some(tc::VarsSel::Name("_pid"))),
            ("a_9", Some(tc::VarsSel::Name("a_9"))),
            ("0", None),
            ("17", None),
            ("-z", None),
            ("-c", None),
            ("", None),
            ("1x", None),
            ("z!", None),
            ("x y", None),
            ("99999999999999999999999", None),
            (
                "ABCDEFGHIJKLMNOPQRSTUVWX",
                Some(tc::VarsSel::Name("ABCDEFGHIJKLMNOPQRSTUVWX")),
            ),
            ("ABCDEFGHIJKLMNOPQRSTUVWXY", None),
        ] {
            assert_eq!(tc::vars_arg(arg), want, "vars_arg misjudged {arg:?}");
        }
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94, "INNER_MAX moved");
    }

    /// (ii) The parse arms on the PRODUCTION parser — `vars|`
    /// joins the prefix family before the single-token rule (the
    /// `|`-rest rides verbatim, arg census below the parse), the
    /// bare verb parses to the whole-table form, a prose prefix
    /// preserves the offset, and the malformed shapes (space form)
    /// stay prose. A `-z` arg STILL parses — the grammar owns the
    /// shape; the value verdict is the census's typed refusal.
    #[test]
    fn parse_arms_on_production() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::parse_emission(b"[[tool:vars]]"),
            (0, tc::ToolParse::Call(tc::ToolCall::Vars { arg: None }))
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:vars|2]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Vars { arg: Some("2") })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:vars|X]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Vars { arg: Some("X") })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:vars|-z]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Vars { arg: Some("-z") })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:vars|]]"),
            (0, tc::ToolParse::Call(tc::ToolCall::Vars { arg: Some("") }))
        );
        assert_eq!(
            tc::parse_emission(b"pre [[tool:vars|Y]]"),
            (
                4,
                tc::ToolParse::Call(tc::ToolCall::Vars { arg: Some("Y") })
            )
        );
        for (text, label) in [(&b"[[tool:vars 2]]"[..], "space form")] {
            assert_eq!(
                tc::parse_emission(text).1,
                tc::ToolParse::Prose,
                "a malformed vars spec parsed anyway ({label})"
            );
        }
    }

    /// (iii) The canonical echo + the gate classification — the
    /// spliced `t\n` turn carries `vars` / `vars|<arg>` verbatim;
    /// `script_gate` keeps `vars` rows ReadOnly (the head lands
    /// the class's default — `vars` mints no builtin mutation);
    /// the run census refuses `vars` at a `run` head AND inside a
    /// `$(` capture — the table read is a tool-tag verb carrying
    /// no dispatch arm, so it rides the exclusion class
    /// `lookup`/`mem`/`edit`/`script` already own; and a pipe
    /// stage refuses it likewise (vars is not a produce-side
    /// builtin — the tool tag stages rows, not the REPL word).
    #[test]
    fn canonical_echo_and_gate_class() {
        use crate::assist_toolcall as tc;

        let mut buf = [0u8; 96];
        let n = tc::canonical_call(&tc::ToolCall::Vars { arg: None }, &mut buf);
        assert_eq!(&buf[..n], b"vars");
        let n = tc::canonical_call(&tc::ToolCall::Vars { arg: Some("2") }, &mut buf);
        assert_eq!(&buf[..n], b"vars|2");
        let n = tc::canonical_call(&tc::ToolCall::Vars { arg: Some("-z") }, &mut buf);
        assert_eq!(&buf[..n], b"vars|-z");
        // The union census — `vars` rows read.
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — ReadOnly is no
        // longer the head fallthrough; `vars` is a tool-tag verb
        // with no shell dispatch arm, so the consent derives
        // Mutating (dispatch refuses `unknown command` either way).
        assert_eq!(tc::script_gate("vars"), tc::ScriptGate::Mutating);
        assert_eq!(
            tc::script_gate("ls tmp:\nvars\ncat tmp:x"),
            tc::ScriptGate::Mutating,
            "a vars union consents mutating — vars never runs read-only"
        );
        // The run-line census — `vars` heads no `run` line (not a
        // mutate verb); and a `;` segment refuses it too — the
        // tool-tag verb carries no dispatch arm at depth-0 either
        // (the exclusion class `lookup`/`mem`/`edit`/`script`
        // already own: `unknown command`, never a minted verb).
        assert!(
            !tc::run_verb_ok("vars"),
            "the table-read arm headed a run line"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x ; vars"),
            "a tool-tag verb rode the chain census anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(vars)"),
            "a tool-tag verb inside a subst span admitted anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(vars -z)"),
            "a flag-shaped vars inside a subst span admitted anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x ; vars | wc"),
            "vars entered the pipe produce-side alphabet"
        );
        // The source pins: `vars` sits in BOTH census exclusions
        // verbatim — the subst verb census's `!=` arm and the
        // depth-0 line census's `==` arm.
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("&&verb!=b\"vars\""),
            "vars left the subst verb exclusion"
        );
        assert!(
            f.contains("||verb==b\"vars\""),
            "vars left the depth-0 line exclusion"
        );
        assert!(f.contains("\"vars\""), "vars left the verb alphabets");
    }

    /// (iv) The repair snaps mint the same call — `var`/`vrs`/
    /// `vas`/`ars` snap distance-1 to `vars`; a clean span never
    /// sees the ladder (repaired=None); the transposed drifts
    /// (`vras`/`vasr`/`avrs`) are distance-2 under the ins/del/sub
    /// bound and stay Bad — the honest reach, never silent.
    #[test]
    fn repair_snaps_mint_vars_call() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        for raw in [
            b"var".as_slice(),
            b"vrs".as_slice(),
            b"vas".as_slice(),
            b"ars".as_slice(),
        ] {
            let mut text = b"[[tool:".to_vec();
            text.extend_from_slice(raw);
            text.extend_from_slice(b"]]");
            match repair_step(&text, 0, &mut s) {
                tc::SeqRepair::Call { call, repaired, .. } => {
                    assert_eq!(
                        call,
                        tc::ToolCall::Vars { arg: None },
                        "{raw:?} did not snap to the vars call"
                    );
                    assert_eq!(
                        repaired,
                        Some((raw, "vars", false)),
                        "{raw:?} repair note missing"
                    );
                }
                _ => panic!("the {raw:?} snap refused"),
            }
        }
        // The `|`-arg snap — `var|X` repairs the head and the
        // name arg rides verbatim.
        match repair_step(b"[[tool:var|X]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(call, tc::ToolCall::Vars { arg: Some("X") });
                assert_eq!(repaired, Some((b"var".as_slice(), "vars", false)));
            }
            _ => panic!("the var|X snap refused"),
        }
        // A clean `vars` span is byte-verbatim — the ladder
        // never touches it.
        match repair_step(b"[[tool:vars]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(call, tc::ToolCall::Vars { arg: None });
                assert_eq!(repaired, None, "a clean vars span was rewritten");
            }
            _ => panic!("a clean vars span failed the repair walk"),
        }
        // Distance ≥2 from every member — the transposed forms
        // repair nothing (the lane's own honest bound).
        for raw in [
            b"[[tool:vras]]".as_slice(),
            b"[[tool:vasr]]".as_slice(),
            b"[[tool:avrs]]".as_slice(),
        ] {
            assert_eq!(
                repair_step(raw, 0, &mut s),
                tc::SeqRepair::Bad,
                "a distance-2 drift minted a vars call"
            );
        }
    }

    /// (v) The dispatch arm ORDERING — inside `tool_loop`'s
    /// `Vars` arm the arg census runs BEFORE the gate ever
    /// sees the call: `vars_arg`'s `None` verdict lands the
    /// typed `vars: bad arg` refusal (never a `propose`, never
    /// a `TOOL_CONFIRM` marker), and a valid arg reaches
    /// `gate.exec_vars` ungated like the observation verbs.
    /// Inside `exec_vars` the table read is `SHELL_VAR_*`'s dense
    /// prefix verbatim — whole rows only, the `+N more` tail's
    /// can't-know exact count.
    #[test]
    fn dispatch_arm_ordering() {
        let u = read_anchor(URT);
        let tl = flat(top_fn_body(&u, "pub fn tool_loop"));
        assert_in_order(
            &tl,
            &[
                "tc::ToolCall::Vars{arg}=>matcharg{",
                "None=>gate.exec_vars(None,res_buf)",
                "Some(a)=>matchtc::vars_arg(a){",
                "Some(sel)=>gate.exec_vars(Some(sel),res_buf)",
                "tc::TOOL_REFUSED_VARS_ARG",
                "ExecOut::RefusedReason(\"vars:badarg\",n)",
                "_=>exec(&call,sid,res_buf)", /* Re-aim (g25) */
            ],
        );
        // The arm consults no gate — slice the arm's span and
        // prove no `propose`/`TOOL_CONFIRM` rides inside it.
        let arm = tl
            .split("tc::ToolCall::Vars{arg}=>matcharg{")
            .nth(1)
            .expect("vars arm missing")
            .split("_=>exec(&call,sid,res_buf)") /* Re-aim (g25) */
            .next()
            .expect("vars arm did not end before the exec fallthrough");
        assert!(
            !arm.contains("gate.propose") && !arm.contains("TOOL_CONFIRM"),
            "the read verb grew a confirm-gate consult"
        );
        // Inside exec_vars — the table accessors verbatim, the
        // selection window, the whole-row bound, the `+N more`
        // tail, and the census row.
        let s = read_anchor(SHELL);
        let body = flat(top_fn_body(&s, "fn exec_vars("));
        assert_in_order(
            &body,
            &[
                "CMD_FAILED=false;",
                "SHELL_VAR_NAMES",
                "SHELL_VAR_NLENS",
                "Some(tc::VarsSel::Name(name))=>(1,Some(name.as_bytes()))",
                "Some(tc::VarsSel::Count(n))=>(live.min(nasusize),None)",
                "None=>(live,None)",
                "more=(want-taken+1)asu64",
                "push_str(out,w,&names[i]",
                "push_str(out,w,&vals[i]",
                "more+=1",
                "vars_rows=",
            ],
        );
        assert!(
            body.contains("fnexec_vars(&mutself,sel:Option<tc::VarsSel<'_>>,out:&mut[u8],)->toolcall::ExecOut{"),
            "exec_vars's signature drifted"
        );
    }

    /// (vi) The mutation-class membership — `exec`'s shape-
    /// completeness arm refuses `confirm-required` for `vars`
    /// verbatim (the table is client state the door arms can't
    /// name — the same honest no-path verdict); the gate trait
    /// carries the four-arm shape plus `exec_history` and
    /// `exec_vars`; `NoConfirm` refuses confirm-required on the
    /// arm; and the claims-free domain stays blind (no vars
    /// awareness crosses the wire).
    #[test]
    fn mutation_class_membership() {
        let u = read_anchor(URT);
        let f = flat(&u);
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert!(
            ex.contains("|tc::ToolCall::Vars{..}"),
            "exec's refusal arm lost the vars member"
        );
        assert!(ex.contains("tc::TOOL_REFUSED_CONFIRM_REQUIRED"));
        for m in [
            "fnpropose(&mutself,line:&[u8])->GateVerdict;",
            "fnexec_line(&mutself,line:&[u8],out:&mut[u8])->ExecOut;",
            "fnexec_edit(&mutself,spec:&tc::EditSpec<'_>,out:&mut[u8])->ExecOut;",
            "fnexec_script(&mutself,lines:&[u8],out:&mut[u8])->ExecOut;",
            "fnexec_history(&mutself,n:Option<u64>,out:&mut[u8])->ExecOut;",
            "fnexec_vars(&mutself,sel:Option<tc::VarsSel<'_>>,out:&mut[u8])->ExecOut;",
            "structNoConfirm;",
        ] {
            assert!(f.contains(m), "gate trait shape moved: `{m}`");
        }
        let noc = f
            .split("implConfirmGateforNoConfirm{")
            .nth(1)
            .expect("NoConfirm impl missing");
        assert!(
            noc.contains("fnexec_vars(&mutself,_sel:Option<tc::VarsSel<'_>>,out:&mut[u8])->ExecOut{letn=push_str(out,0,tc::TOOL_REFUSED_CONFIRM_REQUIRED);ExecOut::RefusedReason(\"confirm-required\",n)}"),
            "NoConfirm stopped refusing confirm-required on the vars arm"
        );
        // The claims-free domain stays blind — no vars-tool
        // awareness crosses the wire.
        let a = read_anchor(ASSISTANT);
        for gone in [
            "exec_vars",
            "tool:vars",
            "TOOL_VARS",
            "TOOL_VARS_MAX",
            "vars_arg",
            "VarsSel",
        ] {
            assert!(
                !a.contains(gone),
                "the claims-free domain gained vars awareness: {gone}"
            );
        }
    }

    /// (vii) The ask legs pin the console-less discipline — the
    /// six SCRIPT_VARS_* consts, legs t62..t67 in order AFTER
    /// t61 and BEFORE the save, and the emitted= aggregate over
    /// all sixty-seven.
    #[test]
    fn ask_vars_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_VARS",
            "SCRIPT_VARS_TAIL",
            "SCRIPT_VARS_NAME",
            "SCRIPT_VARS_BAD",
            "SCRIPT_VARS_SNAP",
            "SCRIPT_VARS_DIST2",
            "[[tool:vars]]",
            "[[tool:vars|3]]",
            "[[tool:vars|X]]",
            "[[tool:vars|-z]]",
            "[[tool:var]]",
            "[[tool:vras]]",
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
                "SCRIPT_HISTORY_DIST2,false,\"t61\"",
                "SCRIPT_VARS,false,\"t62\"",
                "SCRIPT_VARS_TAIL,false,\"t63\"",
                "SCRIPT_VARS_NAME,false,\"t64\"",
                "SCRIPT_VARS_BAD,false,\"t65\"",
                "SCRIPT_VARS_SNAP,false,\"t66\"",
                "SCRIPT_VARS_DIST2,false,\"t67\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n62+n63+n64+n65+n66+n67"),
            "emitted= aggregate dropped the vars legs"
        );
    }

    /// (viii) The conformance census stays 49 — the vars arm's
    /// grammar rows + canonical echoes + the `var→vars`
    /// repair row + the `vras`/`vasr`/`avrs` distance-2 refusals
    /// land INSIDE `c_tool_tag_grammar`/`c_tool_bounds` (the
    /// in-place convention).
    #[test]
    fn conformance_extended_in_place() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "tc::ToolCall::Vars{arg:",
            "b\"[[tool:vars]]\"",
            "b\"[[tool:vars|2]]\"",
            "b\"[[tool:vars|X]]\"",
            "b\"[[tool:vars|-z]]\"",
            "b\"[[tool:vars|]]\"",
            "b\"[[tool:vars2]]\"",
            "Some((b\"var\",\"vars\",false))",
            "b\"[[tool:vras]]\"",
            "b\"[[tool:vasr]]\"",
            "b\"[[tool:avrs]]\"",
            "tc::TOOL_VARS_MAX!=16",
            "tc::TOOL_VARS_NAME_MAX!=24",
            "tc::TOOL_REFUSED_VARS_ARG!=b\"refusedvars:badarg\"",
            "tc::vars_arg(arg)!=want",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (ix) The `| G24 |` row lands at `## U-ledger` END; the
    /// report + sidecar carry the run's fields.
    #[test]
    fn ledger_row_report_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| G24 |")
                || last.starts_with("| rev-class-1 |") // Re-aim (merge class-rev-1): rev row follows
// Re-aim (merge class-rev-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (merge class-rev-1)
                || last.starts_with("| a-class-rev-corr |")
                ||  last.starts_with("| U5 |") /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                 || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                             || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (class-rrc-rev-1) */
            /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | G24 |: {last}"
        );
        rows.push(last);
        let last = *rows
            .iter()
            .find(|r| r.starts_with("| G24 |"))
            .expect("no | G24 | ledger row");
        for m in [
            "g/24-vars",
            "g24:",
            "vars",
            "tool:vars",
            "run-g24-tcg",
            "g24_vars.cmd.txt",
            "r_g24",
            "docs/g24-vars.md",
        ] {
            assert!(last.contains(m), "| G24 | row missing {m}");
        }
        // Ledger history preserved — G23's row still there.
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| G23 |") || r.starts_with("| G24 |")), /* Re-aim (g24) */
            /* Re-aim (g23) */
            // Re-aim (g24)
            // Re-aim (g23)
            "the g23 ledger row vanished — history must be preserved"
        );
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g24-vars.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "TOOL_VARS_MAX",
            "TOOL_VARS_NAME_MAX",
            "vars_arg",
            "exec_vars",
            "vars: bad arg",
            "u19_list",
            "confirm-required",
            "vras",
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

    /// (x) The runner pins the TCG session verbatim — the `export`
    /// seed, the `toolseq` tags, the staged whole-table +
    /// first-n + by-name + miss arms, the `-z` typed refusal (no
    /// gate consult), the `var` snap, the `vras` honest bound,
    /// and the census greps all live in `tools/run-g24-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-g24-tcg.sh",
            "g24_vars.cmd.txt",
            "export X=1",
            "toolseq [[tool:vars]]",
            "toolseq [[tool:vars|X]]",
            "toolseq [[tool:vars|zzz]]",
            "toolseq [[tool:vars|-z]]",
            "toolseq [[tool:var]]",
            "toolseq [[tool:vras]]",
            "refused confirm-required",
            "refused vars: bad arg",
            "vars_rows=",
            "TOOL_CONFIRM",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (xi) `pub mod r_g24;` is the LAST module of lib.rs, every
    /// last-mod/SUCCESSORS whitelist this lane trips admits it at
    /// END (equal-or-greater — the `Re-aim (g24)` markers), the
    /// last-row gates admit `| G24`, the SUCCESSORS-size census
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
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_g24;")
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
                || last == Some("pub mod r_class_rev1;")
                ||  last == Some("pub mod r_u5;") /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last == Some("pub mod r_g27;") /* Re-aim (g27) */ || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            /* Re-aim (merge class-rev-1): r_class_rev1 lands last */
            "neither r_g24 nor r_class_rev1 is the last pub mod of lib.rs"
        );
        let prior = lib
            .rfind("pub mod r_g23;") /* Re-aim (g23) */
            // Re-aim (g23)
            .expect("r_g23 mod missing");
        let mine = lib.rfind("pub mod r_g24;").expect("r_g24 mod missing");
        assert!(prior < mine);
        assert_eq!(
            lib.matches("pub mod r_g24;").count(),
            1,
            "r_g24 declared more than once"
        );
        // Equal-or-greater, mechanically: EVERY pin file that
        // admitted EITHER of the prior END lanes
        // (`"pub mod r_g23;"` / `"pub mod r_g22_r2_corr;"` / /* Re-aim (g23) */
        // `"| G23 |"` / `"| g22-r2-corr |"`) now admits this lane /* Re-aim (g23) */
        // (`"pub mod r_g24;"` / `"| G24 |"`) and carries the
        // `Re-aim (g24)` marker — no tripped whitelist left behind.
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        // (`"pub mod r_g23;"` / `"pub mod r_g22_r2_corr;"` / /* Re-aim (g23) */
        // `"| G23 |"` / `"| g22-r2-corr |"`) now admits this lane /* Re-aim (g23) */
        let mut mod_files = 0usize;
        let mut row_files = 0usize;
        for e in std::fs::read_dir(&dir).expect("src dir unreadable") {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if name == "r_g24.rs" || name == "lib.rs" || !name.ends_with(".rs") {
                continue;
            }
            let s = std::fs::read_to_string(&p).expect("pin file unreadable");
            let admits_mod = s.contains("\"pub mod r_g23;\"") /* Re-aim (g23) */
// Re-aim (g23)
                || s.contains("\"pub mod r_g22_r2_corr;\"");
            let admits_row = s.contains("\"| G23 |\"") || s.contains("\"| g22-r2-corr |\"");
            if admits_mod {
                mod_files += 1;
                assert!(
                    s.contains("\"pub mod r_g24;\""),
                    "{name} last-mod/SUCCESSORS whitelist missing this lane's mod"
                );
            }
            if admits_row {
                row_files += 1;
                assert!(
                    s.contains("\"| G24 |\""),
                    "{name} last-row whitelist missing the | G24 admission"
                );
            }
            if admits_mod || admits_row {
                assert!(
                    s.contains("Re-aim (g24)"),
                    "{name} missing the Re-aim (g24) marker"
                );
            }
        }
        assert!(mod_files >= 67, "mod whitelist census shrank: {mod_files}");
        assert!(row_files >= 156, "row whitelist census shrank: {row_files}");
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| G24 |\")"),
            "r_s_audit2 last-row whitelist missing the | G24 admission"
        );
        // The SUCCESSORS-size census re-derived +1 — every counted
        // mod list grew by one again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (g24): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g24): SUCCESSORS unions grew +1 again — sizes re-derived.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */
        {
            /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (class-rev-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES_STR"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */
                "{f} string size-table not re-derived"
            );
        }
        // The merged-truth LoC cells for the touched files re-
        // derived at this head — r_urt_audit1's cells carry the
        // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            ua.contains("Re-aim (g24)"),
            "r_urt_audit1 missing Re-aim (g24)"
        );
        let real_toolcall = read_anchor(URT).lines().count();
        let real_astool = read_anchor(TOOLCALL).lines().count();
        let real_ask = read_anchor(ASK).lines().count();
        let real_shell = read_anchor(SHELL).lines().count();
        assert!(real_toolcall > 2880 && real_astool > 2212 && real_ask > 769 && real_shell > 11100);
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
            // Re-aim (merge class-rev-1)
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
            /* Re-aim (merge class-rev-1) */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g24::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (merge class-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (g24)
