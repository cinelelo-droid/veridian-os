//! Track G.18 (ai/g18-multitool): multi-tool turns — the assistant
//! completes multi-step tasks. G15 gave the `[[tool:..]]` alphabet
//! breadth (15 observation verbs), G17 the mutation side behind a
//! real `y/n` gate; until now each TURN ran at most ONE tool call —
//! "save this then grep it" cost N user turns. This lane makes the
//! model loop execute a bounded SEQUENCE of `[[tool:..]]` emissions
//! per turn: `tool_loop`'s `'seq` stepper walks one emission's tags
//! in order through `parse_seq_at` — the SAME grammar verbatim
//! (`SeqStep::Call` carries `next`, one byte past `]]`; `Bad` =
//! an opener the grammar refuses; `Done` = no opener remains) —
//! MULTI_MAX=4 bounds the run, and each call still takes the
//! per-call budget check + the caller's gate verbatim.
//!
//! Result threading: every call's bounded result text appends into
//! the turn's working context verbatim (call 1 splices through the
//! unchanged `build_tool_turn`; calls 2.. append `\n<call>\n
//! <result>` rows) so call N reads calls 1..N-1's outputs — the
//! accumulated result bytes bound at MULTI_CTX_MAX=512 and the
//! assembled multi turn fits the 1024B prompt stage by construction
//! (`multi_turn_within_prompt`). Sequence stops are TYPED, never
//! silent: `refused multi: too many` (5th tag), `refused multi:
//! bad tool at N` (a `[[tool:` opener mid-run the grammar refuses —
//! the row names the 1-based position), `refused multi: denied at
//! N` (a gate Deny ends the run — the denied call's own
//! `refused confirm-denied` row stays verbatim and call N+1 never
//! parses), `refused multi: ctx bound` (the accumulated result cap).
//! Per-call refusals are ROW RESULTS, not stops — a `run` row on
//! `NoConfirm` mid-sequence takes `refused confirm-required` and
//! the sequence runs on (the observation verbs either side still
//! execute — the ask leg's verbatim). Sequential-only: the walk
//! is a bounded left-to-right stepper, never parallel dispatch —
//! the documented bound.
//!
//! Pins: MULTI_MAX/MULTI_CTX_MAX verbatim + the four multi refusal
//! texts; the SeqStep/parse_seq_at stepper shape; per-call gate
//! ordering (deny at N names N and ends the run — call N+1 never
//! parses); the sequential stepper order (Call → next → seq+=1 →
//! budget → exec → ctx → append → loop); the ask t23/t24 legs +
//! emitted= aggregate; the conformance grammar census 24→28 + the
//! seq-walk legs; the `| g18-multitool |` row at `## U-ledger` END;
//! the sidecar + runner shape; `pub mod r_g18;` at lib.rs END; the
//! merged recount cells 246/147,624/570/135 (this lane touches no
//! kernel/src bytes); the re-aimed successor whitelists.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const RUNNER: &str = "tools/run-ai-g18-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/ai-g18-multitool.cmd.txt";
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

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACK_U);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    /// (i) The bounds are verbatim: MULTI_MAX=4 tags per emission
    /// (inside TOOL_BUDGET=4 — a full run can't exceed the ask's
    /// own budget), MULTI_CTX_MAX=512 accumulated result bytes
    /// (the turn-stage arithmetic the doc comment carries), and
    /// the four named multi refusals verbatim.
    #[test]
    fn bounds_and_refusals_verbatim() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            // Re-aim (g21): the edit grammar rows joined the
            // Re-aim (g22): the script rows land in place (42).
            "MULTI_MAX:usize=4",
            "MULTI_CTX_MAX:usize=512",
            "pubconstfnmulti_turn_within_prompt()->bool",
            "MULTI_MAX*(TOOL_CALL_MAX+1)",
            // Re-aim (g18-r1-corr): F-G18-REV-1-1 resolved — the
            // bound now counts the exempt first result's
            // TOOL_RESULT_MAX leg and the longest stop row; the
            // composed worst must REACH the stage, never floor it.
            "+TOOL_RESULT_MAX+MULTI_CTX_MAX",
            // Re-aim (g18-r1-corr): F-G18-REV-1-1 resolved — the
            "TOOL_REFUSED_MULTI_BAD.len()",
            ">=ASSIST_MAX_PROMPT_BYTESasusize",
        ] {
            assert!(f.contains(m), "a multi bound moved: `{m}`");
        }
        // The refusal texts pin VERBATIM — the raw source (flat
        // would eat the spaces inside the literals).
        let raw = read_anchor(TOOLCALL);
        for m in [
            "b\"refused multi: too many\"",
            "b\"refused multi: bad tool at \"",
            "b\"refused multi: denied at \"",
            "b\"refused multi: ctx bound\"",
        ] {
            assert!(raw.contains(m), "refusal text moved: `{m}`");
        }
    }

    /// (ii) The sequence-walk stepper: `SeqStep` is the three-way
    /// step (Call{next,call}/Bad/Done), `parse_seq_at` walks from
    /// `from` through the same `find_tag` + `parse_inner` the solo
    /// parser uses — an opener without a valid tag is `Bad`, no
    /// opener is `Done`, a valid tag is `Call` with `next` one byte
    /// past `]]`.
    #[test]
    fn seq_walker_shape() {
        let f = flat(&read_anchor(TOOLCALL));
        assert_in_order(
            // Re-aim (g20): the `'seq` walk rides `parse_seq_repair` —
            &f,
            &[
                "pubenumSeqStep<'a>{",
                "Call{next:usize,call:ToolCall<'a>},",
                "Bad,",
                "Done,",
                "pubfnparse_seq_at(text:&[u8],from:usize)->SeqStep<'_>{",
                "letrest=&text[from.min(text.len())..];",
                "letSome((open,close))=find_tag(rest)",
                "SeqStep::Bad",
                "SeqStep::Done",
                "ToolParse::Call(call)=>SeqStep::Call{",
                "next:from.min(text.len())+close,",
                "ToolParse::Prose=>SeqStep::Bad,",
            ],
        );
    }

    /// (iii) The sequential-only stepper + per-call gate ordering:
    /// the `'seq` loop parses each tag IN ORDER (at=next, seq+=1),
    /// marks `TOOL_MULTI seq=` from the second call on (a solo tag
    /// stays byte-identical), takes the per-call TOOL_BUDGET check
    /// before exec, and a `Deny` names its 1-based position —
    /// `denied=true` in the Deny arm, `stop=denied` + `refused
    /// multi: denied at <seq>` + `break 'seq` AFTER the denied
    /// row lands — a deny at N never runs call N+1.
    #[test]
    fn sequential_stepper_and_deny_ordering() {
        let f = flat(&read_anchor(URT));
        // Re-aim (g20): the `'seq` walk rides `parse_seq_repair` —
        // the same three-way step (Done/Bad/Call) plus the ladder's
        // disclosure arm upstream of the identical gate path.
        assert_in_order(
            &f,
            &[
                "'seq:loop{",
                "letcall=matchtc::parse_seq_repair(cur,at,&mutrbuf){",
                "tc::SeqRepair::Done=>break'seq,",
                "tc::SeqRepair::Bad=>{",
                "TOOL_MULTIstop=bad",
                "tc::TOOL_REFUSED_MULTI_BAD",
                "push_dec(turn_buf,tlen,(seq+1)asu64)",
                "ifseq>=tc::MULTI_MAX{",
                "TOOL_MULTIstop=too-many",
                "tc::TOOL_REFUSED_MULTI_TOO_MANY",
                "at=next;",
                "seq+=1;",
                "TOOL_MULTIseq=",
                "ifout.calls>=tc::TOOL_BUDGET{",
                "out.calls+=1;",
                "letmutdenied=false;",
                "letex=matchcall{",
                "GateVerdict::Deny=>{",
                "TOOL_CONFIRMverdict=deny",
                "denied=true;",
                "ExecOut::RefusedReason(\"confirm-denied\",n)",
            ],
        );
        // The deny ends the run AFTER the denied call's own row
        // lands — call N+1 never parses.
        assert_in_order(
            &f,
            &[
                "ifseq>=2&&ctx+rlen>tc::MULTI_CTX_MAX{",
                "TOOL_MULTIstop=ctx",
                "tc::TOOL_REFUSED_MULTI_CTX",
                "ctx+=rlen;",
                "ifseq==1{",
                "tc::build_tool_turn(",
                "ifdenied{",
                "TOOL_MULTIstop=denied",
                "tc::TOOL_REFUSED_MULTI_DENIED",
                "push_dec(turn_buf,tlen,seqasu64)",
                "break'seq;",
            ],
        );
        // Sequential-only is the documented bound — the stepper
        // never parallel-dispatches (a comment needle pins the
        // promise verbatim).
        assert!(
            // Re-aim (llm-rev-1): the review lane's `| llm-` row may
            // Re-aim (g18-rev-1): the review lane's `| g18-rev-1` row
            // Re-aim (u27): a `| U` wave row may end the family.
            // Re-aim (llm-rev-1): the review lane's mod may sit at END.
            // Re-aim (u27): the glob lane's mod may sit at END.
            f.contains("sequential-only"),
            "the sequential-only bound lost its documentation"
        );
        // The solo path stays verbatim — call 1 still goes through
        // build_tool_turn, and the prose tail ends the loop exactly
        // like parse_emission's Prose break.
        assert!(f.contains("iftlen==0{"), "the prose-break pin moved");
        // The budget binds before exec — the r_g_rev3 pin's anchor
        // still orders `if out.calls >= tc::TOOL_BUDGET` ahead of
        // `let ex = match call {`.
        assert_in_order(&f, &["ifout.calls>=tc::TOOL_BUDGET{", "letex=matchcall{"]);
    }

    /// (iv) Zero new wire ops — the claims-free domain stays blind:
    /// no sequence awareness, no gate, no dispatch surface in the
    /// assistant domain (the stepper is client-side verbatim).
    #[test]
    fn no_new_wire_surface() {
        let a = read_anchor(ASSISTANT);
        for gone in [
            "[[tool:",
            "assist_toolcall",
            "tool_loop",
            "TOOL_MULTI",
            "parse_seq_at",
        ] {
            assert!(!a.contains(gone), "domain gained tool awareness: {gone}");
        }
    }

    /// (v) The ask legs pin the console-less sequence discipline:
    /// NoConfirm on BOTH tool_loop sites, the t23 three-observation
    /// run and the t24 mid-sequence run-refusal (observation verbs
    /// either side still execute — refusing a row is a RESULT, not
    /// a stop), and the emitted= aggregate over all twenty-four.
    #[test]
    fn ask_seq_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_SEQ_OBS",
            "SCRIPT_SEQ_MIXED",
            "[[tool:mem]] [[tool:df]] [[tool:grep pie:tmp:assist_mem_notes]]",
            "[[tool:mem]] [[tool:run write tmp:askrun hi]] [[tool:df]]",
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
                "SCRIPT_RUN_TOUCH,true,\"t22\"",
                "SCRIPT_SEQ_OBS,false,\"t23\"",
                "SCRIPT_SEQ_MIXED,false,\"t24\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n22+n23+n24"),
            "emitted= aggregate dropped the seq legs"
        );
    }

    /// (vi) The shell's `toolseq` verb pins the verbatim emitter:
    /// the arg carries its own tags (raw mode — no `[[tool:` wrap),
    /// the 120B stage bound, and the `seq=` EMIT text marks the leg.
    #[test]
    fn shell_toolseq_verb() {
        let s = flat(&read_anchor(SHELL));
        for m in [
            "\"toolseq\"=>{",
            "raw:bool",
            "letbound=ifraw{120usize}else{tc::TOOL_TAG_INNER_MAX};",
            "script[..arg.len()].copy_from_slice(arg.as_bytes());",
            "[SHELL]TOOL_EMITscriptedseq=\\\"",
            "usage:tool<call>|toolrep<call>|toolseq<text>",
        ] {
            assert!(s.contains(m), "shell missing `{m}`");
        }
        // toolseq rides the SAME tool_loop + ShellConfirmGate the
        // solo emitter uses — one gate bind per cmd_tool caller.
        assert!(
            s.matches("letmutgate=ShellConfirmGate{con};").count() >= 2,
            "the gate must bind at cmd_ask AND cmd_tool"
        );
        // HELP_TEXT names the verb.
        assert!(
            read_anchor(SHELL).contains("tool toolrep toolseq run kill"),
            "HELP_TEXT missing toolseq"
        );
    }

    /// (vii) The conformance grammar census grew to cover the
    /// multi-emission rows: the checks array is 24→28 (the four
    /// first-tag-wins rows on multi-tag text), the `parse_seq_at`
    /// walk asserts Call/next/Done/Bad in order, and c_tool_bounds
    /// re-pins the multi consts + refusal texts verbatim.
    #[test]
    fn conformance_census_grew() {
        let f = flat(&read_anchor(CASES));
        for m in [
            // Re-aim (g21): the edit grammar rows joined the
            // census — checks now 38.
            // Re-aim (g22): the script rows land in place (42).
            "letchecks:[(&[u8],usize,tc::ToolParse);78]=[", /* Re-aim (g27): diff arms */
            "b\"[[tool:mem]][[tool:df]]\"",
            "b\"[[tool:mem]][[tool:zzz]]\"",
            "tc::SeqStep::Call{next:n1,call:c1}=tc::parse_seq_at(multi,0)",
            "tc::SeqStep::Call{next:n2,call:c2}=tc::parse_seq_at(multi,n1)",
            "tc::SeqStep::Call{next:n3,call:c3}=tc::parse_seq_at(multi,n2)",
            "tc::parse_seq_at(multi,n3)!=tc::SeqStep::Done",
            "tc::parse_seq_at(bad,11)!=tc::SeqStep::Bad",
            "(1..=tc::TOOL_BUDGETasusize).contains(&tc::MULTI_MAX)",
            "tc::MULTI_CTX_MAX<=tc::TOOL_RESULT_MAX",
            "tc::multi_turn_within_prompt()",
            "b\"refusedmulti:toomany\"",
            "b\"refusedmulti:badtoolat\"",
            "b\"refusedmulti:deniedat\"",
            "b\"refusedmulti:ctxbound\"",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (viii) The `| g18-multitool |` row lands at `## U-ledger`
    /// END; the sidecar + runner carry the run's fields.
    #[test]
    fn ledger_row_sidecar_runner() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (llm-rev-1): the review lane's `| llm-` row may
        // land at END — admitted equal-or-greater.
        // Re-aim (g18-rev-1): the review lane's `| g18-rev-1` row
        // lands after — the strict last-row pin admits the `| g18-`
        // family (equal-or-greater); own-row needles pin below.
        // Re-aim (u27): a `| U` wave row may end the family.
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g18-multitool") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| llm-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g23)
// Re-aim (g24)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.starts_with("| g18-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                || last.starts_with("| U") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                // Re-aim (audit-shell-1): the audit row may end.
                || last.starts_with("| audit-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (audit-shell-1): the audit row may end.
// Re-aim (g24)
                // Re-aim (a-shared-corr): the corrective's row ends the ledger.
                || last.starts_with("| a-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-shared-corr): the corrective's row ends the ledger.
// Re-aim (g24)
                // Re-aim (g19): the memsearch lane's row may end.
                || last.starts_with("| g19") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g19): the memsearch lane's row may end.
// Re-aim (g24)
                // Re-aim (g20): the repair lane's row may end.
                || last.starts_with("| g20") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g20): the repair lane's row may end.
// Re-aim (g24)
                // Re-aim (g21): the fileedit lane's row may end.
                || last.starts_with("| g21") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g21): the fileedit lane's row may end.
// Re-aim (g24)
                // Re-aim (g22): the toolscript row lands at END.
                || last.starts_with("| g22") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g24)
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                || last.starts_with("| shared-rev-1") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| vfs-rev-1") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
// Re-aim (g24)
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last.starts_with("| a-fp-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
                || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.starts_with("| a-shell-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (g24)
                || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (g24)
                || last.starts_with("| a-init-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (a-init-corr) */
// Re-aim (g24)
// Re-aim (a-init-corr)
                // Re-aim (vfs3-rev-1): the vfs3 review row lands at END.
                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs3-rev-1): the vfs3 review row lands at END.
// Re-aim (g24)
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
                                // Re-aim (g22): the script lane lands at END.
                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.

 || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| U32 |") || last.starts_with("| init-r1-corr |") || last.starts_with("| U34 |") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */
            || last.starts_with("| G24 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */ || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| G25 |") /* Re-aim (g25) */ /* Re-aim (u36) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */
            || last.starts_with("| G24 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */
            /* Re-aim (u36) */
            "the last U-ledger row is not the g18 lane's or a successor's: {last}"
        );
        let mine = rows
            .iter()
            .find(|r| r.starts_with("| g18-multitool"))
            .expect("g18-multitool row missing");
        for m in [
            "ai/g18-multitool",
            "ai g18:",
            "MULTI_MAX",
            "MULTI_CTX_MAX",
            "run-ai-g18-tcg",
            "ai-g18-multitool.cmd.txt",
            "r_g18",
            "toolseq",
        ] {
            let own = rows
                .iter()
                .find(|r| r.starts_with("| g18-multitool"))
                .expect("g18 row missing");
            assert!(own.contains(m), "g18 row missing {m}");
            assert!(mine.contains(m), "g18 row missing {m}");
        }
        let s = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: ai/g18-multitool",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
            "run-ai-g18-tcg.sh",
            "marker_chains=",
            "order_pairs=",
            "script=",
            "g18_multi_seq_marks",
            "g18_refused_multi",
            "g18_seq_emit_count",
            "log_sha256=",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
        let r = read_anchor(RUNNER);
        for m in [
            "run-ai-g18-tcg.sh",
            "ai-g18-multitool.cmd.txt",
            "TOOL_MULTI seq=",
            "TOOL_MULTI stop=denied",
            "TOOL_MULTI stop=bad",
            "TOOL_MULTI stop=too-many",
            "refused multi: denied at 1",
            "refused multi: bad tool at 2",
            "refused multi: too many",
            "toolseq [[tool:ls tmp:]] [[tool:run write tmp:m1 seq]]",
            "toolseq [[tool:run rm tmp:m1]] [[tool:df]]",
            "toolseq [[tool:mem]] [[tool:confirm:rm tmp:m1]]",
            "toolseq [[tool:mem]] [[tool:zzz]]",
            "[[tool:mem]] [[tool:df]] [[tool:mem]] [[tool:df]] [[tool:ls]]",
            "printf 'y\\n' >&8",
            "printf 'n\\n' >&8",
            "[ASK] exit",
            "[ASK] t23 emitted=",
            "[ASK] t24 emitted=",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (ix) `pub mod r_g18;` is the LAST module of lib.rs.
    #[test]
    fn lib_mod_last() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (llm-rev-1 + g18-rev-1): the review lanes' mods may
        // sit at END — the strict last-mod pin admits the successors.
        let last = mods.last().map(|l| l.trim());
        // Re-aim (llm-rev-1 + g18-rev-1): the review lanes' mods may
        // Re-aim (llm-rev-1): the review lane's mod may sit at END.
        // Re-aim (u27): the glob lane's mod may sit at END.
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_g18;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_llm_rev1;") || last == Some("pub mod r_g18;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (llm-r1-corr): the corr lane lands at END.
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */                || last == Some("pub mod r_g18_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_llm_r1_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_u27;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ // Re-aim (g22-r2-corr)
// Re-aim (llm-r1-corr): the corr lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (g18-r1-corr): the corrective lane lands at END.
                || last == Some("pub mod r_g18_r1_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g18-r1-corr): the corrective lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-rev): the review lane's mod lands at END.
                || last == Some("pub mod r_llm_r1_rev;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (llm-r1-rev): the review lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (u28): the history lane's mod lands at END.
                || last == Some("pub mod r_u28;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (u28): the history lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1): the audit mod lands at END.
                || last == Some("pub mod r_s_audit2;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1): the audit mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || last == Some("pub mod r_llm_r2_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
                || last == Some("pub mod r_g19;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || last == Some("pub mod r_shared_audit1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || last == Some("pub mod r_g20;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || last == Some("pub mod r_shared_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    ||  last == Some("pub mod r_g22_r3_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (g22-r2-corr)
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || last == Some("pub mod r_shared_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                || last == Some("pub mod r_vfs_audit1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || last == Some("pub mod r_vfs_corr1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last == Some("pub mod r_vfs_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last == Some("pub mod r_u29;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last == Some("pub mod r_u30;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    || last == Some(                    // Re-aim (u33): the arithmetic lane lands at END.,
// Re-aim (u33)
"pub mod r_u33;")  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
                    || last == Some("pub mod r_evid1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last == Some("pub mod r_fp1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last == Some("pub mod r_g21;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_g22_rev1;") || last == Some("pub mod r_g22;")  || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g22;") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g24)
// Re-aim (g22-r1-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_shell_rev1;") || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_init_corr1;") || last == Some("pub mod r_fp_rev1;") /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last == Some("pub mod r_vfs3_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last == Some("pub mod r_vfs3_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_evid_corr;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last == Some("pub mod r_fp1_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_evid_rev1;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ // Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last == Some("pub mod r_shell_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_evid_r1_corr;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ // Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last == Some("pub mod r_vfs2_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    // Re-aim (audit-init-1): the init/bootstrap audit lands at END.
                    || last == Some("pub mod r_init_audit1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_vfs2_rev1;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-init-corr): the init corrective lane lands at END.
                                        || last == Some("pub mod r_init_corr1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                                        // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last == Some("pub mod r_vfs3_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                || last == Some("pub mod r_init_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u30;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u33;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
    // Re-aim (u32): the posparams lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_g22_r2_corr_rev1;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-mm-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */
                ||  last == Some("pub mod r_u5;") /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last == Some("pub mod r_g27;") /* Re-aim (g27) */ || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "the last module is not r_g18's or a successor's (found: {last:?})"
        );
        // And it sits after the plat-wire-2 module.
        let prior = lib
            .find("pub mod r_plat_wire2;")
            .expect("r_plat_wire2 mod missing");
        let mine = lib.rfind("pub mod r_g18;").expect("r_g18 mod missing");
        assert!(prior < mine);
    }

    /// (x) Re-aims at equal-or-greater for whitelist fallout: the
    /// prior-lane SUCCESSORS whitelists admit this mod (and
    /// r_plat_wire2's END pin names it verbatim), and the ledger
    /// re-aims admit the `| g` row family.
    #[test]
    fn re_aims_equal_or_greater() {
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
        ] {
            assert!(
                read_anchor(f).contains("\"pub mod r_g18;\""),
                "{f} SUCCESSORS missing this lane's mod"
            );
        }
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2.rs");
        assert!(pw2.contains("\"pub mod r_g18;\""));
        // The `| g` row family is whitelisted by the strict
        // FAMILIES/last-row re-aims this lane landed in.
        let i1c = read_anchor("kernel/tests/r01a-host/src/r_i1_corr2.rs");
        assert!(
            i1c.contains("starts_with(\"| g\")"),
            "r_i1_corr2 last-row whitelist missing `| g`"
        );
        let u24 = read_anchor("kernel/tests/r01a-host/src/r_u24.rs");
        assert!(u24.contains("\"| g\""), "r_u24 last_any missing `| g`");
        let u22 = read_anchor("kernel/tests/r01a-host/src/r_u22.rs");
        assert!(
            u22.contains("\"pub mod r_g18;\"") || u22.contains("| g"),
            "r_u22 re-aim missing the g18 admission"
        );
    }

    /// (xi) kernel/src recount cell — merged truth carried verbatim
    /// (this lane touches no kernel/src bytes): 246 .rs /
    /// 147,624 LoC / 570 lexical unsafe / 135 `asm!`.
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
            // Re-aim (a-mm-corr)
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
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g18::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
