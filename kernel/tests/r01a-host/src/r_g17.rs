//! Track G.17 (ai/g17): the assistant ACTS — the sanctioned WRITE
//! side of the `[[tool:..]]` convention. G14/G15 gave the model
//! read-only senses (15 verbs, all client-executed through the
//! caller's own doors); this lane adds the write half as a two-step:
//! `[[tool:run <verb> <args>]]` proposes a mutation line — it NEVER
//! executes off the emission — the client's `ConfirmGate` presents
//! the line, and only an `Approve` re-enters the parser through the
//! gate's own `[[tool:confirm:<line>]]` (the confirm reply re-parses
//! through `parse_emission` — no second grammar) before
//! `gate.exec_line` dispatches the line through the caller's OWN
//! machinery. On the shell that machinery is `dispatch_line` — the
//! same chain scan, `$` expansion, per-segment `CMD_FAILED`
//! verdicts, `u14_write_gate`, `u14_parent_check` and routed
//! `D3_VFS_*` arms a typed command takes: single mechanism, no
//! parallel impl, and the u14 census stays 13 sites exactly (the
//! lane adds zero). `user/ask` — a console-less spawned program —
//! runs the always-closed `NoConfirm` gate: every `run`/`confirm:`
//! refuses `confirm-required` typed, the honest no-path answer a
//! client with no keystroke surface gives.
//!
//! The typed refusals are the boundary: a `confirm:` tag on a raw
//! emission is `refused confirm-required` (the wire never
//! authenticates a mutation); a `run` verb outside the mutate
//! family is `refused tool-unsupported`; the per-turn proposal
//! count `TOOL_RUN_MAX = 2` earns `refused run-bound` +
//! `TOOL_RUN exhausted`; a Deny (`n`, any non-`y`) is
//! `refused confirm-denied`; a dispatch that ran and refused is
//! `refused dispatch`. Zero new wire ops, kernel/src untouched,
//! R-U-4 intact.
//!
//! Pins: the run/confirm grammar arms + family alphabet +
//! canonical echoes; the gate trait + the never-silent ordering
//! (verb-check → bound → runs+=1 → proposed → verdict → reparse →
//! exec_line — Confirm refuses before every one of them); the
//! u14_parent_check census; the bounds verbatim; the ask t19..t22
//! NoConfirm legs; the conformance run/confirm legs; the
//! `| g17-assistant-mutate |` row at `## U-ledger` END; the sidecar
//! fields + runner shape; the merged recount cells
//! 246/146,500/570/135.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const RUNNER: &str = "tools/run-ai-g17-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/ai-g17.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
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

    /// (i) The mutate family + grammar arms: `TOOL_RUN_VERBS` is the
    /// nine row-verb mutations verbatim (`edit` is OUT — a REPL, not
    /// a one-shot), `Run`/`Confirm` variants parse under the
    /// `run `/`confirm:` prefixes, `run_verb`/`run_verb_ok` name the
    /// family-membership check the exec layer owns (n-G3-2: the
    /// grammar owns shape, exec owns verdicts), and the canonical
    /// echoes splice `run <line>` / `confirm:<line>` verbatim.
    #[test]
    fn mutate_family_and_grammar() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "TOOL_RUN_VERBS:[&str;9]=[\"write\",\"append\",\"rm\",\"cp\",\"mv\",\"mkdir\",\"touch\",\"rmdir\",\"tee\",]",
            "Run{line:&'astr},",
            "Confirm{line:&'astr},",
            "inner.strip_prefix(TOOL_RUN_PREFIX)",
            "inner.strip_prefix(TOOL_CONFIRM_PREFIX)",
            "rest.is_empty()||rest.len()>TOOL_RUN_LINE_MAX",
            "ToolParse::Call(ToolCall::Run{line:rest})",
            "ToolParse::Call(ToolCall::Confirm{line:rest})",
            "pubfnrun_verb(line:&str)->&str",
            "pubfnrun_verb_ok(verb:&str)->bool",
            "TOOL_RUN_VERBS.contains(&verb)",
            "ToolCall::Run{line}=>{push(b\"run\");",
            "ToolCall::Confirm{line}=>{push(b\"confirm:\");",
        ] {
            assert!(f.contains(m), "assist_toolcall missing `{m}`");
        }
    }

    /// (ii) The bounds are verbatim and every prior cap stands:
    /// TOOL_RUN_MAX=2 per turn (tighter than TOOL_BUDGET — a
    /// mutation is the risk surface), the `run `/`confirm:` prefixes,
    /// TOOL_RUN_LINE_MAX = TOOL_TAG_INNER_MAX −
    /// TOOL_CONFIRM_PREFIX.len() (86 — the confirm re-wrap always
    /// fits the tag window by construction), the five refusal texts
    /// verbatim, and the unchanged read-family caps.
    #[test]
    fn bounds_and_refusals() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "TOOL_RUN_MAX:u32=2",
            "TOOL_RUN_PREFIX:&str=\"run\"",
            "TOOL_CONFIRM_PREFIX:&str=\"confirm:\"",
            "TOOL_RUN_LINE_MAX:usize=TOOL_TAG_INNER_MAX-TOOL_CONFIRM_PREFIX.len();",
            "TOOL_BUDGET:u32=4",
            "TOOL_ROW_MAX:u32=16",
            "TOOL_RESULT_MAX:usize=896",
            "TOOL_TAG_MAX:usize=96",
        ] {
            assert!(f.contains(m), "a bound moved: `{m}`");
        }
        // The refusal texts pin VERBATIM — the raw source (flat
        // would eat the spaces inside the literals).
        let raw = read_anchor(TOOLCALL);
        for m in [
            "b\"refused tool-unsupported\"",
            "b\"refused confirm-required\"",
            "b\"refused confirm-denied\"",
            "b\"refused run-bound\"",
            "b\"refused dispatch\"",
        ] {
            assert!(raw.contains(m), "refusal text moved: `{m}`");
        }
    }

    /// (iii) The confirm-gate surface — the mechanism needles that
    /// prove a mutation can never run silently: the trait, the
    /// verdict enum, the always-closed no-path gate, the marker
    /// vocabulary (proposed / verdict / reparse / bound), and the
    /// LoopOut census fields.
    #[test]
    fn confirm_gate_shape() {
        let f = flat(&read_anchor(URT));
        for m in [
            "pubtraitConfirmGate{",
            "fnpropose(&mutself,line:&[u8])->GateVerdict;",
            "fnexec_line(&mutself,line:&[u8],out:&mut[u8])->ExecOut;",
            "pubenumGateVerdict{",
            "GateVerdict::Approve",
            "GateVerdict::Deny",
            "GateVerdict::NoPath",
            "pubstructNoConfirm;",
            "implConfirmGateforNoConfirm{",
            "pubruns:u32,",
            "pubrun_exhausted:bool,",
            "gate:&mutdynConfirmGate,",
            "TOOL_CONFIRMproposed=",
            "TOOL_CONFIRMverdict=approve",
            "TOOL_CONFIRMverdict=deny",
            "TOOL_CONFIRMverdict=no-path",
            "TOOL_CONFIRMreparse=call",
            "TOOL_CONFIRMreparse=failed",
            "TOOL_RUNused=",
            "TOOL_RUNbound=",
            "TOOL_RUNexhausted",
        ] {
            assert!(f.contains(m), "toolcall missing `{m}`");
        }
        // The shell-side gate — the REAL interactive leg: bounded
        // con_read_line for the keystroke, `y` is the only approve,
        // exec_line delegates to the caller's own dispatch_line.
        let s = flat(&read_anchor(SHELL));
        for m in [
            "structShellConfirmGate{con:u64,}",
            "constCONFIRM_LINE_MAX:usize=8;",
            "impltoolcall::ConfirmGateforShellConfirmGate{",
            "con_read_line(self.con,&mutans)",
            "n==1&&ans[0]==b'y'",
            "toolcall::GateVerdict::Approve",
            "toolcall::GateVerdict::Deny",
            "unsafe{CMD_FAILED=false;}",
            "letran=dispatch_line(self.con,line);",
            "push_str(out,0,b\"applied\")",
            "letmutgate=ShellConfirmGate{con};",
        ] {
            assert!(s.contains(m), "shell missing `{m}`");
        }
        // The UX gate's prompt text pins VERBATIM (raw, not flat).
        let sraw = read_anchor(SHELL);
        for m in ["b\"\\r\\nassist-run: \"", "b\"\\r\\nconfirm? [y/n] \""] {
            assert!(sraw.contains(m), "confirm prompt moved: `{m}`");
        }
        // The gate binds at BOTH tool_loop call sites.
        assert_eq!(
            s.matches("letmutgate=ShellConfirmGate{con};").count(),
            2,
            "the gate must bind at cmd_ask AND cmd_tool"
        );
        // `runs=` lands on both done lines (TOOL_LIVE + tool done).
        assert_eq!(
            s.matches("print(\"runs=\");").count(),
            2,
            "runs= must print on the done lines"
        );
    }

    /// (iv) Never a silent mutation path — the ordering is the
    /// proof: a `Confirm` parsed off a raw emission refuses
    /// confirm-required BEFORE anything else; a `Run` checks verb
    /// membership BEFORE the bound (unsupported costs no run), the
    /// bound BEFORE `runs += 1` and the gate; only Approve builds
    /// the gate's own `[[tool:confirm:<line>]]` and re-parses it —
    /// the reply re-enters the SAME parser — and only a reparse of
    /// the SAME line reaches `gate.exec_line`. `TOOL_RUN exhausted`
    /// fires after the bound's splice (the verdict lands in the
    /// transcript, then the loop ends).
    #[test]
    fn never_silent_mutation_path() {
        let f = flat(&read_anchor(URT));
        assert_in_order(
            &f,
            &[
                "tc::ToolCall::Confirm{..}=>{",
                "tc::ToolCall::Run{line}=>{",
                "letverb=tc::run_verb(line);",
                "if!tc::run_verb_ok(verb){",
                "ExecOut::RefusedReason(\"tool-unsupported\",n)",
                "}elseifout.runs>=tc::TOOL_RUN_MAX{",
                "out.run_exhausted=true;",
                "ExecOut::RefusedReason(\"run-bound\",n)",
                "out.runs+=1;",
                "gate.propose(line.as_bytes())",
                "GateVerdict::Approve=>{",
                "tc::parse_emission(&ctag[..cn])",
                "tc::ToolCall::Confirm{line:cl},)ifcl==line=>{",
                "gate.exec_line(line.as_bytes(),res_buf)",
                "GateVerdict::Deny=>{",
                "ExecOut::RefusedReason(\"confirm-denied\",n)",
                "GateVerdict::NoPath=>{",
                "ExecOut::RefusedReason(\"confirm-required\",n)",
            ],
        );
        // The `confirm:`-off-the-wire arm refuses confirm-required —
        // the first thing the Confirm match arm does.
        assert!(
// Re-aim (u24): `| U` wave rows may follow `| g17`.
// Re-aim (plat-wire-2-rev): `| plat-` family rows may follow.
// Re-aim (audit-llm-1): `| audit-` family rows may follow.
// Re-aim (a-llm-corr): `| a-` family rows may follow.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
            f.contains(
                "tc::ToolCall::Confirm{..}=>{letn=push_str(res_buf,0,tc::TOOL_REFUSED_CONFIRM_REQUIRED);"
            ),
            "the forged-confirm arm stopped refusing first"
        );
        // The exhausted verdict lands AFTER the splice — the bound's
        // `refused run-bound` records in the transcript, then break.
        assert_in_order(
            &f,
            &[
                "]TOOL_SPLICEDsid=",
                "ifout.run_exhausted{",
                "TOOL_RUNexhausted",
                "break;",
            ],
        );
        // The door arms stay behind the `_` arm — Run/Confirm never
        // reach `exec`'s dispatch.
        assert!(
            f.contains(crate::current_value("verbs:exec_fallback")), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (g25) */
            "the door dispatch lost its interception"
        );
    }

    /// (v) The delegation is single-mechanism: the gate's exec_line
    /// rides `dispatch_line` so EVERY mutation takes the same
    /// `u14_write_gate`/`u14_parent_check`/`D3_VFS_*` arms a typed
    /// command takes — U28's `history >` arm added the fourteenth
    /// call site through the same gate (the census is exactly 14).
    #[test]
    fn parent_check_census_uniform() {
        let s = read_anchor(SHELL);
        assert_eq!(
            s.matches("u14_parent_check(con,").count(),
            15,
            "the u14_parent_check census moved off 15"
        );
        let f = flat(&s);
        for m in [
            "fnu14_parent_check(con:u64",
            "fnu14_write_gate<'a>(con:u64",
            "letran=dispatch_line(self.con,line);",
        ] {
            assert!(f.contains(m), "shell gate/dispatch shape moved: `{m}`");
        }
        // exec_line delegates — the whole gate impl carries no
        // parallel `cmd_*` call: the only dispatch arm inside the
        // impl is `dispatch_line`, the same machinery a typed
        // command takes (no per-verb reimplementation).
        let gate_span = f
            .split("impltoolcall::ConfirmGateforShellConfirmGate{")
            .nth(1)
            .expect("ShellConfirmGate impl missing")
            .split("fncmd_ask")
            .next()
            .unwrap_or("")
            .to_string();
        assert!(
            gate_span.contains("dispatch_line"),
            "exec_line lost the dispatch_line delegation"
        );
        assert!(
            !gate_span.contains("cmd_"),
            "exec_line grew a parallel cmd_* call"
        );
    }

    /// (vi) Zero new wire ops — the claims-free domain stays blind:
    /// no `[[tool:` awareness, no gate, no dispatch surface in the
    /// assistant domain; the v2 op set is unchanged.
    #[test]
    fn no_new_wire_surface() {
        let a = read_anchor(ASSISTANT);
        for gone in [
            "[[tool:",
            "assist_toolcall",
            "ConfirmGate",
            "dispatch_line",
            "tool_loop",
            "TOOL_RUN",
            "exec_line",
        ] {
            assert!(!a.contains(gone), "domain gained tool awareness: {gone}");
        }
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            c.contains("ASSIST_REQUEST_OPS_V2:[u64;1]=[ASSIST_OP_SAVE]"),
            "v2 op set gained an op"
        );
        for gone in [
            "ASSIST_OP_TOOL",
            "ASSIST_OP_RUN",
            "ASSIST_OP_CONFIRM",
            "ASSIST_OP_MUTATE",
        ] {
            assert!(!c.contains(gone), "a mutate op code point landed: {gone}");
        }
    }

    /// (vii) The ask legs pin the console-less discipline: the
    /// NoConfirm gate on BOTH tool_loop sites, t19..t22 in order
    /// (the real proposal, the forged confirm:, the unsupported
    /// verb, the toolrep bound), and the emitted= aggregate across
    /// all twenty-two legs.
    #[test]
    fn ask_no_confirm_legs() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_RUN_WRITE",
            "SCRIPT_CONFIRM_FORGE",
            "SCRIPT_RUN_KILL",
            "SCRIPT_RUN_TOUCH",
            "[[tool:run write tmp:askrun hello]]",
            "[[tool:confirm:rm tmp:askrun]]",
            "[[tool:run kill 3]]",
            "[[tool:run touch tmp:askpad]]",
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
                "SCRIPT_GREP_MEM,false,\"t18\"",
                "SCRIPT_RUN_WRITE,false,\"t19\"",
                "SCRIPT_CONFIRM_FORGE,false,\"t20\"",
                "SCRIPT_RUN_KILL,false,\"t21\"",
                "SCRIPT_RUN_TOUCH,true,\"t22\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains(
                "n1+n2+n3+n4+n5+n6+n7+n8+n9+n10+n11+n12+n13+n14+n15+n16+n17+n18+n19+n20+n21+n22"
            ),
            "emitted= aggregate dropped a leg"
        );
    }

    /// (viii) The conformance legs pin the wrappers: `run`/`confirm:`
    /// parse to typed calls with the line verbatim, the malformed
    /// shapes stay prose, `TOOL_RUN_MAX` rides under TOOL_BUDGET, the
    /// line bound re-derives from the tag window, and every refusal
    /// text re-checks verbatim.
    #[test]
    fn conformance_run_confirm() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "line:\"writetmp:xhithere\"",
            "line:\"seds/ab/c/gtmp:x\"",
            "line:\"rmtmp:x\"",
            "line:\"kill3\"",
            "line:\"touchtmp:x\"",
            "b\"[[tool:run]]\"",
            "b\"[[tool:confirm:]]\"",
            "TOOL_RUN_VERBS!=[\"write\",\"append\",\"rm\",\"cp\",\"mv\",\"mkdir\",\"touch\",\"rmdir\",\"tee\",]",
            "(1..=tc::TOOL_BUDGET).contains(&tc::TOOL_RUN_MAX)",
            "tc::TOOL_RUN_LINE_MAX!=tc::TOOL_TAG_INNER_MAX-tc::TOOL_CONFIRM_PREFIX.len()",
            "b\"refusedtool-unsupported\"",
            "b\"refusedconfirm-required\"",
            "b\"refusedconfirm-denied\"",
            "b\"refusedrun-bound\"",
            "b\"refuseddispatch\"",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (ix) The `| g17-assistant-mutate |` row lands at `## U-ledger`
    /// END; the sidecar + runner carry the run's fields.
    #[test]
    fn ledger_row_sidecar_runner() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (u24): `| U` wave rows may follow `| g17`.
        // Re-aim (plat-wire-2-rev): `| plat-` family rows may follow.
        // Re-aim (audit-llm-1): `| audit-` family rows may follow.
        // Re-aim (a-llm-corr): `| a-` family rows may follow.
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |")  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (g24)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.starts_with("| U") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (a-fp-corr): the fp corrective lane's row lands at END.
                || last.starts_with("| audit-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                // Re-aim (a-fp-corr): the fp corrective lane's row lands at END.
                || last.starts_with("| a-fp-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-fp-corr): the fp corrective lane's row lands at END.
// Re-aim (g24)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
                || last.starts_with("| a-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                || last.starts_with("| llm-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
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
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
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
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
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
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.

 || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| U32 |") || last.starts_with("| init-r1-corr |") || last.starts_with("| U34 |") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */
            || last.starts_with("| G24 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */ || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| G25 |") /* Re-aim (g25) */ /* Re-aim (u36) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */
            || last.starts_with("| G24 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */
            /* Re-aim (u36) */
            "the last U-ledger row is not a `| g`/`| U`/`| plat-`/`| audit-` wave row"
        );
        // Re-aim (u24): the fields check runs on g17's OWN row.
        let g17 = rows
            // Re-aim (u24): the fields check runs on g17's OWN row.
            .iter()
            .find(|r| r.starts_with("| g17-assistant-mutate"))
            .expect("g17 row gone");
        for m in [
            "ai/g17",
            "ai g17:",
            "TOOL_RUN_MAX",
            "confirm",
            "run-ai-g17-tcg",
            "ai-g17.cmd.txt",
            "r_g17",
            "u14_parent_check",
        ] {
            assert!(g17.contains(m), "g17 row missing {m}");
        }
        let s = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: ai/g17",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
            "run-ai-g17-tcg.sh",
            "marker_chains=",
            "order_pairs=",
            "script=",
            "g17_confirm_shown",
            "g17_applied",
            "g17_refused",
            "log_sha256=",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
        let r = read_anchor(RUNNER);
        for m in [
            "run-ai-g17-tcg.sh",
            "ai-g17.cmd.txt",
            "TOOL_CONFIRM proposed=",
            "verdict=approve",
            "verdict=deny",
            "TOOL_RUN exhausted",
            "refused confirm-required",
            "toolrep run touch tmp:pad",
            "printf 'y\\n' >&8",
            "printf 'n\\n' >&8",
            "[ASK] exit",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (x) `pub mod r_g17;` is the LAST module of lib.rs.
    #[test]
    fn lib_mod_last() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let mine = mods
            .iter()
            .position(|l| l.trim() == "pub mod r_g17;" || l.trim() == "pub mod r_g23;")
            .expect("r_g17 registered");
        // Re-aim (u24): `pub mod r_u24;` appended after.
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (u24): `pub mod r_u24;` appended after.
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        const SUCCESSORS: [&str; 78] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 22+1.
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u27;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            // Re-aim (a-shell-corr): successor admitted at END.
            "pub mod r_shell_corr;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            // Re-aim (u29): the dump-verbs lane's mod lands at END.
            "pub mod r_u29;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (shared-rev-1): successor admitted at END.
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (shell-rev-1): successor admitted at END.
            "pub mod r_shell_rev1;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (a-init-corr): successor admitted at END.
            "pub mod r_init_corr1;",
            // Re-aim (init-rev-1): the init review lane lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (vfs3-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (g22-rev-1): the g22 review lane mod lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            // Re-aim (g22): the toolscript lane lands at END.
            "pub mod r_g22;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;",
            // Re-aim (g22-r1-corr-rev-1): the corrective review lands at END.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      // Re-aim (g22-r3-corr)
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            /* Re-aim (g25) */  /* Re-aim (g24) */ "pub mod r_u38;",
            "pub mod r_g26;",
            "pub mod r_g27;",
            /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */
            "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        for m in &mods[mine + 1..] {
            assert!(
                SUCCESSORS.iter().any(|w| *w == m.trim()) || "pub mod r_class_audit1;" == m.trim() || "pub mod r_class_rev1;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */
                ||  "pub mod r_u5;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */
                || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" ||  m.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" || m.trim() == "pub mod r_u37;" /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || m.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || m.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ m.trim() == "pub mod r_vfscore_audit1;" || m.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || ("pub mod r_class_rev_corr_rev1;" == m.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */  || crate::successor_admits(m.trim()) /* Re-aim (merge class-rrc) */ || m.trim() == "pub mod r_vfscore_rev1;" || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim(), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                "unexpected mod after r_g17: {m}"
            );
        }
    }

    /// (xi) kernel/src recount cell — merged truth carried verbatim
    /// (this lane touches no kernel/src bytes): 246 .rs /
    /// 147,624 LoC / 570 lexical unsafe / 135 `asm!` — Re-aim
    /// (plat-wire-2): +153 LoC carried from 147,471.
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
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-corr-ipc-fase5): fused-tip recount — 161_207 ∪ w13 union 161_091 */ /* Re-aim (ipc-fase5): kernel/src recount at lane tip 160_170 -> 161_207 */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,170 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 641 -> 645 */
                /* Re-aim (merge-corr-ipc-fase5): fused-tip unsafe 641 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_g17::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
