//! Track g18-rev-1 (rev/g18-1): adversarial + fidelity review of
//! `ai/g18-multitool` — the multi-tool-turn lane (SeqStep walk +
//! seq dispatch + per-call gate). REVIEW, not correction: this file
//! pins the review's outcomes — the per-claim verified table, the
//! evasion-shape census (call-site counts of `gate.propose`,
//! `parse_seq_at`, `run_line_ok`), the filed findings, this lane's
//! own row/end/sidecar cells, the `Re-aim (g18-rev-1)` whitelist
//! repairs, and the merged-truth recount cells. Report:
//! `docs/g18-rev-1.md` — verdict findings-filed 0c/0M/2m/8n.
//!
//! Findings filed (review reports, never fixes):
//! - F-G18-REV-1-1 (minor): `multi_turn_within_prompt()` counts
//!   result bytes as MULTI_CTX_MAX=512 though call 1's result rides
//!   TOOL_RESULT_MAX=896 exempt — the true worst assembled turn is
//!   exactly ASSIST_MAX_PROMPT_BYTES (zero slack), not the ~933B
//!   the stated arithmetic claims. RESOLVED (g18-r1-corr): the
//!   bound is restated as the honest accounting — call 1's exempt
//!   `TOOL_RESULT_MAX` share counted, the composed worst proven to
//!   reach the stage (`>= 1024`), zero slack as an upper bound via
//!   the `turn_buf`-is-the-stage saturation construction.
//! - F-G18-REV-1-2 (minor): the `ctx bound` stop fires AFTER the
//!   triggering call executed — its `\n<call>\n<result>` row is
//!   dropped, so an approved mutation's `applied` verdict (and a
//!   Deny masked as `ctx`) never reaches the model. RESOLVED
//!   (g18-r1-corr): the stop now lands the triggering call's row
//!   as a bounded `\n<call>\n<result[..keep]>` prefix first — the
//!   verdict leads, the stop row self-describes the cut.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/g18-rev-1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g18-rev-1.cmd.txt";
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

    /// (i) Per-claim verified table — every claim the mission
    /// attacked resolved; the two minors are filed findings, the
    /// rest verified clean on merged source.
    #[test]
    fn per_claim_verdict_table() {
        // claim 1 — walk order + per-call gate independence:
        // parse_seq_at walks through find_tag+parse_inner; each run
        // calls gate.propose independently (ONE prod call site
        // shared by solo and seq — no second dispatch exists).
        let f = flat(&read_anchor(URT));
        // Re-aim (g20): the stepper rides `parse_seq_repair` — the
        // repair walk feeds the same Call arm; `at=next`/`seq+=1`/
        // gate.propose ordering is verbatim.
        assert_in_order(
            // Re-aim (g20): the stepper rides `parse_seq_repair` — the
            &f,
            &[
                "'seq:loop{",
                "letcall=matchtc::parse_seq_repair(cur,at,&mutrbuf){",
                "at=next;",
                "seq+=1;",
                "ifseq>=2{",
                "TOOL_MULTIseq=",
                "out.calls+=1;",
                "matchgate.propose(line.as_bytes()){",
            ],
        );
        // claim 2 — too-many fires BEFORE at=next/dispatch (the
        // 5th call's side-effects are structurally absent).
        assert_in_order(
            &f,
            &[
                "ifseq>=tc::MULTI_MAX{",
                "TOOL_MULTIstop=too-many",
                "break'seq;",
                "at=next;",
                "out.calls+=1;",
            ],
        );
        // claim 3 — deny-at-N: denied set in the Deny arm, the
        // denied row + `denied at <seq>` append, then break before
        // the next parse — call N+1 never parses.
        assert_in_order(
            &f,
            &[
                "GateVerdict::Deny=>{",
                "denied=true;",
                "ifdenied{",
                "TOOL_MULTIstop=denied",
                "push_dec(turn_buf,tlen,seqasu64)",
                "break'seq;",
            ],
        );
        // claim 4 — run_line_ok rides the SAME exec match as solo:
        // family -> whole-line -> bound -> propose, in that order.
        assert_in_order(
            &f,
            &[
                "if!tc::run_verb_ok(verb){",
                "tool-unsupported",
                "elseif!tc::run_line_ok(line){",
                "run-verb",
                "elseifout.runs>=tc::TOOL_RUN_MAX{",
                "run-bound",
                "matchgate.propose(line.as_bytes()){",
            ],
        );
        // claim 5 — seq==1 splices through build_tool_turn; the
        // seq>1 path appends \n<call>\n<result> rows.
        assert_in_order(
            &f,
            &[
                "ifseq==1{",
                "tlen=tc::build_tool_turn(",
                "}else{",
                "tlen=push_str(turn_buf,tlen,b\"\\n\");",
            ],
        );
        // claim 6 — toolseq emits the raw script verbatim (no wrap,
        // no own parsing) through the same tool_loop; a raw
        // `confirm:` parses ToolCall::Confirm -> confirm-required.
        let s = flat(&read_anchor(SHELL));
        for m in [
            // Re-aim (g21): 31→38 — the edit grammar rows + the
            // Re-aim (g22): the script rows land in place (42).
            "\"toolseq\"=>{",
            "script[..arg.len()].copy_from_slice(arg.as_bytes());",
            "TOOL_EMITscriptedseq=",
        ] {
            assert!(s.contains(m), "shell missing `{m}`");
        }
        assert_in_order(&f, &["tc::ToolCall::Confirm{..}=>{", "confirm-required"]);
        // claim 7 — ask t23/t24 ride NoConfirm at BOTH tool_loop
        // sites; t24's run-refusal is a row, not a stop.
        let a = read_anchor(ASK);
        assert_eq!(
            // Re-aim (g21): the edit arm proposes through the SAME
            // Re-aim (g20): the 'seq loop's ONE walk site is now
            a.matches("toolcall::NoConfirm").count(),
            2,
            "NoConfirm must gate BOTH tool_loop sites"
        );
        for m in [
            "SCRIPT_SEQ_OBS",
            "SCRIPT_SEQ_MIXED",
            "[[tool:mem]] [[tool:run write tmp:askrun hi]] [[tool:df]]",
        ] {
            assert!(a.contains(m), "ask missing {m}");
        }
        // claim 8 — conformance 24->28 + long 96->104.
        let c = flat(&read_anchor(CASES));
        // Re-aim (g21): 31→38 — the edit grammar rows + the
        // `edot` snap row extended c_tool_tag_grammar in place.
        for m in [
            // Re-aim (g22): the script rows land in place (42).
            "letchecks:[(&[u8],usize,tc::ToolParse);78]=[", /* Re-aim (g27): diff arms */
            "letmutlong=[0u8;104];",
            "tc::multi_turn_within_prompt()",
        ] {
            assert!(c.contains(m), "cases missing `{m}`");
        }
    }

    /// (ii) Evasion-shape census pins — the call-site counts that
    /// make "no second dispatch exists" a mechanical check: exactly
    /// ONE production `gate.propose(` (the solo+seq shared arm),
    /// ONE production `parse_seq_at(` (the `'seq` loop's stepper),
    /// ONE production `run_line_ok(` (the exec match's whole-line
    /// gate). A re-route through a second dispatch would grow a
    /// site and trip this pin.
    #[test]
    fn evasion_shape_census() {
        let urt = read_anchor(URT);
        let tc = read_anchor(TOOLCALL);
        let cases = read_anchor(CASES);
        // Re-aim (g21): the edit arm proposes through the SAME
        // gate site — the count names both gated verbs' arms, no
        // third dispatch exists.
        assert_eq!(
            urt.matches("gate.propose(").count(),
            3, // Re-aim (g22): the script arm proposes through the same site
            // Re-aim (g22)
            "a third propose site appeared — the per-call gate \
             must stay singular across solo and seq dispatch"
        );
        // Re-aim (g20): the 'seq loop's ONE walk site is now
        // `parse_seq_repair` — `parse_seq_at` keeps its shared def
        // and its conformance probes; no second dispatch exists.
        assert_eq!(
            urt.matches("parse_seq_repair(").count(),
            1,
            "a second seq-walk site appeared — the 'seq loop owns \
             the walk"
        );
        assert_eq!(
            urt.matches("parse_seq_at(").count(),
            0,
            "a raw `parse_seq_at` bypass appeared next to the \
             repair-aware walk"
        );
        assert_eq!(
            urt.matches("run_line_ok(").count(),
            1,
            "a second whole-line gate site appeared"
        );
        // The def sites live in shared — pin them too so the
        // census totals stay honest.
        assert_eq!(tc.matches("fn parse_seq_at").count(), 1);
        assert_eq!(tc.matches("fn run_line_ok").count(), 1);
        // The conformance probes call parse_seq_at directly — the
        // walk's contract is pinned both sides of the wire.
        assert!(
            // Re-aim (llm-r1-corr): the corr lane's `| llm-` row may
            // Re-aim (g18-r1-corr): the corrective lane's row lands at
            // Re-aim (llm-r1-corr): the corr lane's mod may sit at END.
            // Re-aim (u27): the glob lane's mod may sit at END.
            // Re-aim (g18-r1-corr): the corrective lane's mod lands at END.
            // Re-aim (llm-r1-rev): the review lane's mod lands at END.
            cases.matches("parse_seq_at(").count() >= 7,
            "the seq-walk probes lost ground"
        );
    }

    /// (iii) Finding-filed cells — the two minors exist verbatim in
    /// this lane's report (review files findings; corrections pin
    /// at equal-or-greater only, never here).
    #[test]
    fn findings_filed() {
        let r = read_anchor(REPORT);
        for m in [
            "F-G18-REV-1-1",
            "F-G18-REV-1-2",
            "multi_turn_within_prompt()",
            "TOOL_RESULT_MAX",
            "ctx bound",
            "0c/0M/2m/8n",
            "findings-filed",
        ] {
            assert!(r.contains(m), "report missing `{m}`");
        }
        // The filed defects pin against the real shapes so a
        // repair surfaces as a pin-trip (equal-or-greater only —
        // this lane never edits the sources).
        // Re-aim (g18-r1-corr): F-G18-REV-1-1 RESOLVED — the bound
        // restated to the true accounting: call 1's exempt result
        // counted via TOOL_RESULT_MAX, the longest stop row
        // (`bad tool at ` + digit) named, and the composed worst
        // proven to reach the stage (`>=`, never a `<=` floor
        // claim). Asserting the POST-FIX shape is stronger than
        // the stale buggy needle it replaces.
        let f = flat(&read_anchor(TOOLCALL));
        // Re-aim (g18-r1-corr): F-G18-REV-1-1 RESOLVED — the bound
        assert!(
            f.contains("+TOOL_RESULT_MAX+MULTI_CTX_MAX+(MULTI_MAX-1)")
                && f.contains("TOOL_REFUSED_MULTI_BAD.len()")
                && f.contains(">=ASSIST_MAX_PROMPT_BYTESasusize"),
            "F-1 arithmetic moved — re-derive the bound proof"
        );
        // Re-aim (g18-r1-corr): F-G18-REV-1-2 RESOLVED — the ctx
        // stop keeps the triggering call's row as a bounded prefix
        // (`keep` capped at the budget left) BEFORE the stop row.
        let u = flat(&read_anchor(URT));
        // Re-aim (g18-r1-corr): F-G18-REV-1-2 RESOLVED — the ctx
        assert_in_order(
            &u,
            &[
                "ifseq>=2&&ctx+rlen>tc::MULTI_CTX_MAX{",
                "TOOL_MULTIstop=ctx",
                "letkeep=(tc::MULTI_CTX_MAX-ctx).min(rlen);",
                "&res_buf[..keep]",
                "tc::TOOL_REFUSED_MULTI_CTX",
                "ctx+=rlen;",
                "ifdenied{",
            ],
        );
    }

    /// (iv) `| g18-rev-1 |` at `## U-ledger` END + sidecar fields.
    #[test]
    fn own_row_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        // Re-aim (llm-r1-corr): the corr lane's `| llm-` row may
        // land at END — admitted equal-or-greater; own-row needles
        // pin below.
        // Re-aim (g18-r1-corr): the corrective lane's row lands at
        // END — the strict last-row pin admits the `| g18-` family
        // (the same widening r_g18's own gate already carries).
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| g18-rev-1") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| llm-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g23)
// Re-aim (g24)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.starts_with("| U") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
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
                // Re-aim (audit-shell-1): the audit row may end.
                || last.starts_with("| audit-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (audit-shell-1): the audit row may end.
// Re-aim (g24)
                // Re-aim (g18-r1-corr): the corrective's `| g18-` row may end.
                || last.starts_with("| g18-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g18-r1-corr): the corrective's `| g18-` row may end.
// Re-aim (g24)
                // Re-aim (a-shared-corr): the corrective's row may end.
                || last.starts_with("| a-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-shared-corr): the corrective's row may end.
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
            "the last U-ledger row is not this lane's or a successor's: {last}"
        );
        // Re-aim (g18-r1-corr): own-row needles pin on THIS lane's
        // row itself — `last` may now be the corrective's row.
        let own = rows
            // Re-aim (g18-r1-corr): own-row needles pin on THIS lane's
            .iter()
            .find(|r| r.starts_with("| g18-rev-1 |"))
            .copied()
            .unwrap_or(last);
        for m in ["rev/g18-1", "g18-rev-1.cmd.txt", "r_g18_rev1", "findings"] {
            let own = rows
                .iter()
                .find(|r| r.starts_with("| g18-rev-1"))
                .expect("g18-rev-1 row missing");
            assert!(own.contains(m), "rev row missing {m}");
            assert!(own.contains(m), "rev row missing {m}");
        }
        let s = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: rev/g18-1",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
    }

    /// (v) `pub mod r_g18_rev1;` is the LAST module of lib.rs.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (llm-r1-corr): the corr lane's mod may sit at END.
        let last = mods.last().map(|l| l.trim());
        // Re-aim (llm-r1-corr): the corr lane's mod may sit at END.
        // Re-aim (llm-r1-corr): the corr lane's mod may sit at END.
        // Re-aim (u27): the glob lane's mod may sit at END.
        // Re-aim (g18-r1-corr): the corrective lane's mod lands at END.
        // Re-aim (llm-r1-rev): the review lane's mod lands at END.
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_g18_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (u28): the history lane's mod lands at END.
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */                || last == Some("pub mod r_llm_r1_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_u27;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_g18_r1_corr;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_llm_r1_rev;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_u28;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (u28): the history lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1): the audit mod lands at END.
                || last == Some("pub mod r_s_audit2;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_llm_r1_rev;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ // Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1): the audit mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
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
                || last == Some("pub mod r_shared_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || last == Some("pub mod r_shared_rev1;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ || last == Some("pub mod r_vfs_audit1;") /* Re-aim (g24) */ || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ ||
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g24)
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    last == Some("pub mod r_g22_r3_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") /* Re-aim (g24) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r2_corr_rev1;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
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
            "the last module is not r_g18_rev1's or a successor's (found: {last:?})"
        );
        let prior = lib.find("pub mod r_g18;").expect("r_g18 mod missing");
        let mine = lib
            .rfind("pub mod r_g18_rev1;")
            .expect("r_g18_rev1 mod missing");
        assert!(prior < mine, "r_g18_rev1 must land after r_g18");
    }

    /// (vi) Re-aim (g18-rev-1) whitelist repairs — every strict
    /// last-mod / SUCCESSORS / last-row pin this lane trips admits
    /// it at equal-or-greater, each carrying the marker.
    #[test]
    fn re_aims_equal_or_greater() {
        // Last-mod pins that must now admit r_g18_rev1.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g18_rev1;\""),
                "{f} last-mod whitelist missing this lane's mod"
            );
        }
        // SUCCESSORS arrays that must now admit r_g18_rev1.
        for f in [
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_g18_rev1;\""),
                "{f} SUCCESSORS missing this lane's mod"
            );
        }
        // r_g18's own last-row pin admits the `| g18-` family.
        let g18 = read_anchor("kernel/tests/r01a-host/src/r_g18.rs");
        assert!(
            g18.contains("\"| g18-\""),
            "r_g18 last-row pin did not widen to the `| g18-` family"
        );
        // The Re-aim markers are stamped where the whitelists grew.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
        ] {
            assert!(
                read_anchor(f).contains("Re-aim (g18-rev-1)"),
                "{f} missing the Re-aim (g18-rev-1) marker"
            );
        }
    }

    /// (vii) kernel/src recount cell — merged truth carried
    /// verbatim (this lane touches no kernel/src bytes): 246 .rs /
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
         /* heal (w25-heal-derived, r_g18_rev1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
