//! Track G.11 (ai/g11-tooluse): client-executed tool-use v1 — the
//! assistant grounds answers in real system state via a `[[tool:..]]`
//! convention between the model's emitted text and the calling
//! client. The claims-free assistant domain (R-AI-4) never gains a
//! door; every tool call executes through the CALLER's own
//! vfs/registry/pm doors on ordinary D3 paths, and the tool turn
//! rides the wire as an ordinary `t\n`-prefixed u-record — zero new
//! ASSIST ops.
//!
//! Pins: the tag grammar's closed verb alphabet and named bounds, the
//! malformed/hostile → prose rule, the refusal-into-transcript text
//! (`refused code=<n>` / `refused absent`, never fabricated success),
//! the `t\n` turn's within-stage construction bound, the zero-op wire
//! decision recorded on the contract, the shared client machinery in
//! userland_rt, the shell `tool`/`toolrep`/`ask` wiring, the spawned
//! `user/ask` legs, the conformance suite's six new legs plus the
//! DropToolTurns mutation, and the TCG runner's occurrence-pinned
//! chain + cross-check.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const SHARED_LIB: &str = "shared/src/lib.rs";
    const SHELL: &str = "shell/src/main.rs";
    const USER_ASK: &str = "user/ask/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const MODEL: &str = "conformance/assist/src/model.rs";
    const TESTS: &str = "conformance/assist/src/tests.rs";
    const EXPECTED: &str = "conformance/assist/expected/model.txt";
    const RUNNER: &str = "tools/run-g11-tcg.sh";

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

    /// (i) The convention module: the tag grammar is a closed
    /// alphabet over the permitted verbs (read arms plus G.12's one
    /// bounded write arm), every bound is a
    /// named constant, and the refusal text is typed — the module doc
    /// records that it is NOT a wire amendment and why no v3 exists.
    #[test]
    fn convention_module_shape() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "TOOL_TAG_OPEN:&[u8]=b\"[[tool:\"",
            "TOOL_TAG_CLOSE:&[u8]=b\"]]\"",
            "TOOL_TAG_MAX:usize=96",
            "TOOL_BUDGET:u32=4",
            "TOOL_RESULT_MAX:usize=896",
            "TOOL_CALL_MAX:usize=TOOL_TAG_MAX",
            "TOOL_TURN_PREFIX:&[u8]=b\"t\\n\"",
            "TOOL_ROW_MAX:u32=16",
            // Re-aim (g21): the fileedit lane's gated verb joined.
            // Re-aim (g22): script joined the alphabet (18).
            "TOOL_VERBS:[&str;23]=[\"ls\",\"cat\",\"lookup\",\"ps\",\"status\",\"write\",\"df\",\"find\",\"grep\",\"wc\",\"head\",\"tail\",\"stat\",\"file\",\"mem\",\"memsearch\",\"edit\",\"script\",\"history\",\"vars\",\"sysinfo\",\"search\",\"diff\"]", // Re-aim (g25)  // Re-aim (g27): diff joined (23)
            "TOOL_REFUSED_PREFIX:&[u8]=b\"refusedcode=\"",
            "TOOL_REFUSED_ABSENT:&[u8]=b\"refusedabsent\"",
            "enumNsSel{Both,Tmpfs,Vfs,}",
            "enumToolCall<'a>{",
            "Ls(NsSel)",
            "Cat(&'astr)",
            "Lookup(&'astr)",
            "Status(u64)",
            "enumToolParse<'a>{Call(ToolCall<'a>),Prose,}",
            "fnsplit_verb_arg",
            "fnfind_tag",
            "fnparse_inner",
            "fnparse_emission",
            "fncanonical_call",
            "fnbuild_tool_turn",
            "fnpush_refusal_code",
            "fnpush_refusal_absent",
            "fnresolve_ns",
            "tool_turn_within_prompt",
        ] {
            assert!(f.contains(m), "assist_toolcall missing {m}");
        }
        // The doc records the wire decision: zero-op (the u-role
        // carries the `t\n` splice verbatim on every negotiated
        // epoch), no v3 amendment exists.
        assert!(f.contains("zeronewops"), "zero-op rationale not recorded");
        assert!(
            f.contains("awireamendment"),
            "the module must declare it is not a wire amendment"
        );
    }

    /// (ii) The closed alphabet enforces the ruling: permitted verbs
    /// are exactly ls/cat/lookup/ps/status plus G.12's bounded
    /// `write|` arm (pipe-formed only); space-formed write and unknown
    /// verbs are refused by construction (never parse); a malformed
    /// or over-long span and a hostile tag ahead of a valid one are
    /// all plain prose — never an error path that wedges the session.
    #[test]
    fn grammar_refusal_by_construction() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "\"ls\"=>matcharg{",
            "Some(\"tmp:\")|Some(\"tmpfs\")|Some(\"tmp\")",
            "Some(\"blk:\")|Some(\"blk\")|Some(\"vfs\")",
            "\"cat\"=>matcharg{",
            "\"lookup\"=>matcharg{",
            "\"ps\"=>matcharg{None=>",
            "\"status\"=>matcharg.and_then(parse_u64)",
        ] {
            assert!(f.contains(m), "parse_inner missing verb arm {m}");
        }
        // Every non-matching inner text falls to Prose — no verb arm
        // outside TOOL_VERBS can ever exist.
        assert!(f.contains("_=>ToolParse::Prose"), "alphabet not closed");
        // Argument discipline: empty/spacy args and unparseable pids
        // are prose; the arg carry into ToolCall is by reference only.
        assert!(f.contains("arg.is_empty()||arg.contains('')"));
        assert!(f.contains("parse_u64"));
        // The tag span bound is enforced inside find_tag: the close
        // must land within TOOL_TAG_MAX of the open.
        assert!(f.contains("TOOL_TAG_MAX"), "tag bound missing");
        // The stage-bound proof is a const: the spliced t\n turn can
        // never exceed the wire's prompt stage.
        assert!(
            f.contains("ASSIST_MAX_PROMPT_BYTESasusize"),
            "within-stage const proof missing"
        );
    }

    /// (iii) The contract records the zero-op decision: v2 stays the
    /// window's max and the op/err alphabets are untouched — the tool
    /// turn is an ordinary u-record on the existing PROMPT path.
    #[test]
    fn contract_records_zero_op() {
        let f = flat(&read_anchor(CONTRACT));
        for m in [
            "ASSIST_VERSION:u16=2",
            "ASSIST_VERSION_MIN:u16=1",
            "ASSIST_VERSION_MAX:u16=2",
            "ASSIST_OP_SAVE:u64=0x5e",
            "ASSIST_ERR_OVERSIZE:u32=7",
            // The G.11 doc section — the recorded ruling.
            "G.11",
            "zero",
        ] {
            assert!(f.contains(m), "contract missing {m}");
        }
        // No v3 was minted: no op numbered past 0x5e, no version>2.
        assert!(!f.contains("ASSIST_VERSION:u16=3"), "a v3 amendment leaked");
        assert!(
            !f.contains("ASSIST_OP_TOOL"),
            "the op alphabet grew — the wire stayed at v2"
        );
    }

    /// (iv) The shared client machinery in userland_rt: one
    /// `assist_turn` (prompt + armed pull + capture) and one
    /// `tool_loop` (per-round parse → canonical echo → exec →
    /// refusal-or-result → `t\n` splice → grounded pull) drive both
    /// clients; Emit::{Model,Once,Every} is the emitter alphabet —
    /// the scripted emitter is a client-side test double sharing the
    /// identical path.
    #[test]
    fn client_machinery_shape() {
        let f = flat(&read_anchor(URT));
        for m in [
            "pubfnassist_turn",
            "pubfntool_loop",
            "pubenumEmit<'a>{Model,Once(&'a[u8]),Every(&'a[u8]),}",
            // Re-aim (ai-g17): LoopOut gained runs + run_exhausted.
            "pubstructLoopOut{pubpulled:u64,pubcalls:u32,pubexhausted:bool,pubruns:u32,pubrun_exhausted:bool,}",
            // G.17 — the confirm-gate surface + the always-closed
            // no-path gate (a console-less client can never
            // authenticate a mutation).
            "pubtraitConfirmGate{",
            "fnpropose(&mutself,line:&[u8])->GateVerdict;",
            "fnexec_line(&mutself,line:&[u8],out:&mut[u8])->ExecOut;",
            "pubenumGateVerdict{",
            "GateVerdict::Approve",
            "GateVerdict::Deny",
            "GateVerdict::NoPath",
            "pubstructNoConfirm;",
            "out.calls>=tc::TOOL_BUDGET",
            "TOOL_BUDGETused=",
            "TOOL_BUDGETexhausted",
            "TOOL_CALLcall=",
            "TOOL_EXECbytes=",
            "TOOL_REFUSED",
            "TOOL_RESULTbytes=",
            "TOOL_SPLICEDsid=",
            "build_tool_turn",
            "parse_emission",
            "canonical_call",
        ] {
            assert!(f.contains(m), "toolcall missing {m}");
        }
        // The executors reach the caller's own doors — vfs LS/OPEN/
        // READ_BULK/CLOSE, registry LOOKUP, pm LIST/STATUS — and every
        // failure becomes typed refusal text in the result.
        for m in [
            "fnvfs_bind",
            "fnexec_cat",
            "fnexec_ls",
            "fnexec_lookup",
            "fnpm_bind",
            "fnexec_ps",
            "fnexec_status",
            "D3_VFS_LS",
            "D3_VFS_OPEN",
            "D3_VFS_READ_BULK",
            "D3_VFS_CLOSE",
            "lookup_service(REG,",
            "SPAWN_OP_LIST",
            "SPAWN_OP_STATUS",
            "push_refusal_code",
            "push_refusal_absent",
        ] {
            assert!(f.contains(m), "toolcall missing executor {m}");
        }
        // The module is registered under the no-unsafe crate.
        let lib = flat(&read_anchor(URT_LIB));
        assert!(lib.contains("pubmodtoolcall;"), "toolcall not exported");
    }

    /// (v) shell/ask + user/ask wiring: both drive the shared loop;
    /// the shell gains `tool`/`toolrep` scripted-emitter verbs and
    /// the persistent conversation sid is shared across ask/tool; the
    /// spawned program runs six legs (t1,t2 conversation; t3,t4,t5
    /// scripted; t6 live) ending in one SAVE + CLOSE.
    #[test]
    fn client_wiring_shape() {
        let f = flat(&read_anchor(SHELL));
        for m in [
            "\"tool\"=>cmd_tool(con,",
            // Re-aim (ai-g18): cmd_tool gains the raw flag —
            // toolseq emits its arg verbatim (own tags inside).
            "cmd_tool(con,arg.and_then(|r|core::str::from_utf8(r).ok()),true,false)",
            "fncmd_tool",
            "TOOL_EMITscriptedtag=",
            "Emit::Every(&script[..slen])",
            "Emit::Once(&script[..slen])",
            "TOOL_LIVEtag=",
            "fnask_bind",
            "fnask_save",
            "staticmutASK_SID:u32=0;",
        ] {
            assert!(f.contains(m), "shell missing {m}");
        }
        // The shared machinery drives the shell's ask path.
        assert!(f.contains("toolcall::assist_turn(ep,sid,"));
        assert!(f.contains("toolcall::tool_loop("));

        let a = flat(&read_anchor(USER_ASK));
        for m in [
            "ASK_T6:&[u8]",
            "[[tool:lstmp:]]",
            "SCRIPT_LS_TMP",
            "SCRIPT_CAT_MISS",
            "fnask_turn",
            "fntool_leg",
            "TOOL_EMITscriptedtag=",
            "Emit::Every(script)",
            "Emit::Once(script)",
            "Emit::Model",
            "TOOL_LIVEtag=",
            "ASSIST_OP_SAVE",
            "ASSIST_OP_CLOSE",
            "[ASK]emitted=",
        ] {
            assert!(a.contains(m), "user/ask missing {m}");
        }
        // The leg order at the call sites: conversation → scripted
        // machinery → refusal → budget → live — then one SAVE +
        // CLOSE + the aggregate emitted= marker.
        assert_in_order(
            &a,
            &[
                "ASK_T1,\"t1\"",
                "ASK_T2,\"t2\"",
                "SCRIPT_LS_TMP,false,\"t3\"",
                "SCRIPT_CAT_MISS,false,\"t4\"",
                "SCRIPT_LS_TMP,true,\"t5\"",
                "ASK_T6,\"t6\"",
                "ASSIST_OP_SAVE,sid",
                "ASSIST_OP_CLOSE,sid",
                "[ASK]closed",
                "[ASK]emitted=",
            ],
        );
    }

    /// (vi) The domain stays claims-free — the assistant never gains
    /// a tool-execution path, a door bind, or a `[[tool:` awareness:
    /// its only tool-adjacent text is the `t\n` transcript-prefix it
    /// already carries as an ordinary u-record.
    #[test]
    fn domain_stays_claims_free() {
        let f = flat(&read_anchor(ASSISTANT));
        assert!(
            !f.contains("[[tool:"),
            "the domain grew tool awareness — the convention is client-side only"
        );
        assert!(
            !f.contains("assist_toolcall"),
            "the domain must not link the tool-call module"
        );
        assert!(
            !f.contains("exec_cat") && !f.contains("D3_VFS_LS"),
            "the domain must never reach a vfs door"
        );
    }

    /// (vii) The conformance suite: six new legs (grammar, hostile
    /// prose, bounds, refusal shape, inert wire, per-sid persist),
    /// CASE_COUNT=49 since G.14 appended its six inject legs,
    /// the DropToolTurns mutation, its self-check, and
    /// the regenerated expected table.
    #[test]
    fn conformance_legs_pinned() {
        let c = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "c_tool_tag_hostile_prose",
            "c_tool_bounds",
            "c_tool_refusal_shape",
            "c_tool_tag_inert_wire",
            "c_tool_turn_persists",
            "\"tool-tag-grammar\"",
            "\"tool-turn-persists\"",
            "t\\nlstmp:\\nassist_history_",
        ] {
            assert!(c.contains(m), "cases missing {m}");
        }
        let m = flat(&read_anchor(MODEL));
        assert!(m.contains("DropToolTurns"), "mutation missing");
        assert!(m.contains("persist_hist"), "persist filter missing");
        let t = flat(&read_anchor(TESTS));
        assert!(
            t.contains("drop_tool_turns_fails_persist_leg"),
            "mutation self-check missing"
        );
        let e = read_anchor(EXPECTED);
        assert!(e.contains("tool-tag-grammar\tPASS"));
        assert!(e.contains("tool-turn-persists\tPASS"));
        assert!(e.contains("summary\tpass=49 fail=0"));
    }

    /// (viii) The TCG runner: the scripted session drives machinery +
    /// refusal + budget + live legs on both clients, chains every
    /// marker occurrence in order, and cross-checks the tool result
    /// against the shell's own `ls tmp:` output.
    #[test]
    fn runner_chain_shape() {
        let r = flat(&read_anchor(RUNNER));
        for m in [
            "run-g11-tcg.sh",
            "CHAIN_G11=(",
            "TOOL_EMITscriptedtag=",
            "TOOL_CALLcall=",
            "TOOL_EXECbytes=",
            "TOOL_RESULTbytes=",
            "TOOL_SPLICEDsid=",
            "TOOL_REFUSEDcode=",
            "TOOL_BUDGETused=",
            "TOOL_BUDGETexhausted",
            "TOOL_LIVEtag=",
            "tooldonecalls=",
            "'toollstmp:\\n'",
            "'toolcattmp:nosuchfile\\n'",
            "'toolreplstmp:\\n'",
            "tool_crosscheck",
            "tool_crosscheck_file=",
            "assist_history_[0-9]+",
            "wait_nth_marker",
            "scan_nth_chain\"G11\"",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
        // The chain pins the machinery order: emit → call → exec →
        // result → splice — then the live verdict and the budget end.
        assert_in_order(
            &r,
            &[
                "[ASK]t3TOOL_EMITscriptedtag=",
                "[ASK]TOOL_CALLcall=",
                "[ASK]TOOL_EXECbytes=",
                "[ASK]TOOL_RESULTbytes=",
                "[ASK]TOOL_SPLICEDsid=",
                "[ASK]TOOL_BUDGETexhausted",
                "[ASK]t6TOOL_LIVEtag=",
                "[SHELL]TOOL_CALLcall=",
                "[SHELL]TOOL_REFUSEDcode=",
                "[SHELL]TOOL_BUDGETexhausted",
                "[SHELL]TOOL_LIVEtag=",
            ],
        );
    }
}
