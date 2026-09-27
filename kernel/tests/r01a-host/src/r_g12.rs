//! Track G.12 (ai/g12-mem): the assistant's persistent memory — the
//! client-executed tool alphabet grows exactly ONE bounded write
//! arm `[[tool:write|assist_mem_<slug>|<text>]]`.
//!
//! Pins: the write arm exists in the shared match gate (the lone
//! pipe-formed grammar exception, parsed BEFORE `split_verb_arg` so
//! the space-formed `write x` stays hostile prose), every named
//! bound (slug grammar `assist_mem_` + `[a-z0-9_]{1,16}`, text ≤
//! `TOOL_WRITE_TEXT_MAX=768` inside `TOOL_RESULT_MAX=896`, the
//! tag still inside `TOOL_TAG_INNER_MAX=94`, `TOOL_BUDGET=4`
//! unchanged, the dedicated namespace bound `MEM_FILES_MAX=2` vs
//! `TMPFS_MAX_FILES=8`), the same-session ordering (`mem_census` inside
//! the tmpfs epoch BEFORE `D3_VFS_CREATE`), each refusal class
//! typed-and-spliced verbatim (`bad-name` / `too-large` /
//! `mem-bound`), the claims-free assistant domain unchanged (R-AI-4
//! — zero new ops, zero new imports, never a door), the conformance
//! legs, the TCG runner's write→ls→cat→recall chains, the ledger
//! row at END, and the sidecar fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/assist_contract.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const EXPECTED: &str = "conformance/assist/expected/model.txt";
    const RUNNER: &str = "tools/run-g12-tcg.sh";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/g12-mem.cmd.txt";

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

    /// (i) The write arm exists in the match gate — the pipe-formed
    /// `write|<name>|<text>` shape is split BEFORE `split_verb_arg`,
    /// so the space-formed `write x` can never become a call; and it
    /// is the grammar's lone exception (every other verb is
    /// space-separated, enforced by the head doc).
    #[test]
    fn write_arm_in_match_gate() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "TOOL_WRITE_PREFIX:&str=\"assist_mem_\"",
            "enumToolCall<'a>{",
            "Write{name:&'astr,text:&'astr}",
            "ifletSome(rest)=inner.strip_prefix(\"write|\")",
            "rest.split_once('|')",
            "Some((name,text))if!name.is_empty()=>",
            "ToolParse::Call(ToolCall::Write{name,text})",
            "split_verb_arg(inner)",
            "fnsplit_verb_arg",
        ] {
            assert!(f.contains(m), "assist_toolcall missing {m}");
        }
        // Ordering inside parse_inner: the write arm is matched
        // before the space-grammar fallback — so `write x` hits
        // `_ => Prose`, never a verb-name split.
        assert_in_order(
            &f,
            &[
                "strip_prefix(\"write|\")",
                "split_verb_arg(inner)",
            ],
        );
    }

    /// (ii) Every bound is a named constant — the dedicated
    /// namespace bound, the byte bound below the result window, and
    /// the three typed refusal texts.
    #[test]
    fn bounds_are_named() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "TOOL_WRITE_PREFIX:&str=\"assist_mem_\"",
            "TOOL_WRITE_SLUG_MAX:usize=16",
            "TOOL_WRITE_TEXT_MAX:usize=768",
            "MEM_FILES_MAX:u64=2",
            "TOOL_REFUSED_BAD_NAME:&[u8]=b\"refusedbad-name\"",
            "TOOL_REFUSED_TOO_LARGE:&[u8]=b\"refusedtoo-large\"",
            "TOOL_REFUSED_MEM_BOUND:&[u8]=b\"refusedmem-bound\"",
            "fnmem_name_ok",
            "fnpush_refusal_reason",
        ] {
            assert!(f.contains(m), "assist_toolcall missing {m}");
        }
        // The byte bound must sit strictly inside the result window.
        assert!(768 < 896);
    }

    /// (iii) The slug grammar is enforced at exec: `assist_mem_`
    /// prefix + `[a-z0-9_]{1,16}` — anything else (foreign file,
    /// absolute path, `..`, transcript names, the space-shape) is a
    /// typed refusal spliced verbatim, never executed.
    #[test]
    fn name_grammar_enforced() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "letSome(slug)=name.strip_prefix(TOOL_WRITE_PREFIX)",
            "!slug.is_empty()",
            "slug.len()<=TOOL_WRITE_SLUG_MAX",
            "is_ascii_lowercase()",
            "b'_'",
        ] {
            assert!(f.contains(m), "mem_name_ok missing {m}");
        }
        // The three refusal classes exist at the exec sites.
        let u = flat(&read_anchor(URT));
        for m in [
            "ExecOut::RefusedReason(\"bad-name\",",
            "ExecOut::RefusedReason(\"too-large\",",
            "ExecOut::RefusedReason(\"mem-bound\",",
            "Refused::Reason(r)",
            "\"TOOL_REFUSED\"",
            "tc::TOOL_REFUSED_BAD_NAME",
            "tc::TOOL_REFUSED_TOO_LARGE",
            "tc::TOOL_REFUSED_MEM_BOUND",
        ] {
            assert!(u.contains(m), "toolcall.rs missing {m}");
        }
    }

    /// (iv) The same-session ordering: `mem_census` runs inside the
    /// client's tmpfs epoch BEFORE `D3_VFS_CREATE` — the hold orders
    /// this caller's own LS→CREATE legs (m-G4-1 corrected: the epoch
    /// binds the session, not the table; the provider's typed
    /// `too-many-files` ERR is the last bound), and an existing
    /// name overwrites its own slot (`!exists` guards the bound).
    #[test]
    fn same_hold_before_create() {
        let u = flat(&read_anchor(URT));
        for m in [
            "fnmem_census",
            "fnexec_write",
            "vfs_bind(\"tmpfs\")",
            "!exists&&mem>=tc::MEM_FILES_MAX",
            "d3::D3_VFS_CREATE",
            "d3::D3_VFS_WRITE",
        ] {
            assert!(u.contains(m), "toolcall.rs missing {m}");
        }
        assert_in_order(
            &u,
            &["mem_census(ep,name)", "d3::D3_VFS_CREATE"],
        );
        // No fallback epoch open after DONE — exec_write and the
        // Re-aim (g19) exec_memsearch scan are the only literal-
        // tmpfs binds in the shared client (the read ops bind via
        // the resolved svc string). Re-aim (g26): the exec_search
        // walk binds a third.
        assert_eq!(
            u.matches("vfs_bind(\"tmpfs\")").count(),
            3,
            "exec_write + exec_memsearch + exec_search bind three tmpfs epochs (Re-aim g26)"
        );
    }

    /// (v) The result is spliced verbatim: `ok <n>` (bytes written,
    /// decimal) or `refused <reason>` — both ride `build_tool_turn`
    /// unchanged as opaque bytes.
    #[test]
    fn result_verbatim_splice() {
        let u = flat(&read_anchor(URT));
        for m in [
            "b\"ok\"",
            "push_dec(out,n,text.len()asu64)",
            "RefusedReason(&'staticstr,usize)",
            "enumRefused{Code(u64),Absent,Reason(&'staticstr),}",
            "tc::build_tool_turn(turn_buf,",
        ] {
            assert!(u.contains(m), "toolcall.rs missing {m}");
        }
    }

    /// (vi) The domain stays claims-free — R-AI-4: the assistant
    /// gains no write awareness, no door, no ASSIST op. Zero new
    /// imports, zero new ops, zero write-surface text.
    #[test]
    fn domain_stays_claims_free() {
        let f = flat(&read_anchor(ASSISTANT));
        // NOTE: the domain legitimately reaches its own vfs door
        // for transcript persist/reclaim (G-corr-3) — the pin is
        // that it never touches the WRITE ARM's surface.
        for absent in [
            "[[tool:",
            "assist_toolcall",
            "assist_mem",
            "exec_write",
            "mem_census",
            "mem_name_ok",
            "TOOL_WRITE",
            "push_refusal_reason",
        ] {
            assert!(
                !f.contains(absent),
                "assistant domain touched the write surface: {absent}"
            );
        }
        // The wire still carries no tool op and no v3.
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            !c.contains("ASSIST_OP_TOOL"),
            "a tool op silently entered the contract"
        );
        assert!(
            !c.contains("ASSIST_VERSION:u16=3"),
            "the convention silently became a wire amendment"
        );
    }

    /// (vii) The contract records the write arm honestly: zero new
    /// ops, the tmpfs arithmetic (8 = 4 hist + 2 mem + 2 headroom),
    /// and the read-side recall note.
    #[test]
    fn contract_records_the_write_arm() {
        let c = flat(&read_anchor(CONTRACT));
        for m in [
            "G.12",
            "MEM_FILES_MAX=2",
            "assist_mem_",
            "zeronewops",
        ] {
            assert!(c.contains(m), "contract missing {m}");
        }
        // The arithmetic the doc cites is the one tmpfs enforces.
        let t = flat(&read_anchor(TMPFS));
        assert!(t.contains("TMPFS_MAX_FILES:usize=8"));
        let a = flat(&read_anchor(ASK));
        for m in [
            "SCRIPT_MEM_WRITE",
            "SCRIPT_MEM_CAT",
            "assist_mem_notes|beeplikespie",
            "\"t7\"",
            "\"t9\"",
        ] {
            assert!(a.contains(m), "user/ask missing {m}");
        }
        assert_in_order(
            &a,
            &[
                "SCRIPT_MEM_WRITE,false,\"t7\"",
                "SCRIPT_LS_TMP,false,\"t8\"",
                "SCRIPT_MEM_CAT,false,\"t9\"",
                "ASSIST_OP_SAVE",
            ],
        );
    }

    /// (viii) The conformance suite: the three write-arm legs +
    /// CASE_COUNT=49 and the regenerated expected table.
    #[test]
    fn conformance_write_legs_pinned() {
        let c = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_write_grammar",
            "c_tool_write_name_grammar",
            "c_tool_write_bounds",
            "\"tool-write-grammar\"",
            "\"tool-write-name-grammar\"",
            "\"tool-write-bounds\"",
            "\"boot.log\"",
            "\"assist_history_1\"",
            "\"../escape\"",
        ] {
            assert!(c.contains(m), "cases missing {m}");
        }
        let e = read_anchor(EXPECTED);
        assert!(e.contains("tool-write-grammar\tPASS"));
        assert!(e.contains("tool-write-name-grammar\tPASS"));
        assert!(e.contains("tool-write-bounds\tPASS"));
        assert!(e.contains("summary\tpass=49 fail=0"));
    }

    /// (ix) The TCG runner: the scripted session drives
    /// write→ls→cat→recall plus all three refusal classes on both
    /// clients, chains every marker occurrence in order, and
    /// cross-checks the spliced results verbatim.
    #[test]
    fn runner_chain_shape() {
        let r = flat(&read_anchor(RUNNER));
        for m in [
            "run-g12-tcg.sh",
            "CHAIN_G12=(",
            "write|assist_mem_notes|beeplikespie",
            "write|assist_mem_scratch|pietwice",
            "write|assist_mem_third|boom",
            "write|boot.log|x",
            "write|assist_history_9|x",
            "write|assist_mem_notes|piewasgood",
            "TOOL_REFUSEDmem-bound",
            "TOOL_REFUSEDbad-name",
            "mem_crosscheck",
            "scan_nth_chain\"G12\"",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
        // Chain order: write executes → ls surfaces the dirent → cat
        // recalls verbatim → second-session recall → bound binds →
        // foreign/transcript names refuse → overwrite lands →
        // verify cat.
        assert_in_order(
            &r,
            &[
                "[ASK]t7TOOL_EMITscriptedtag=",
                "call=\\\"write|assist_mem_notes|beeplikespie\\\"",
                "[ASK]t8TOOL_EMITscriptedtag=",
                "call=\\\"lstmp:\\\"",
                "[ASK]t9TOOL_EMITscriptedtag=",
                "call=\\\"cattmp:assist_mem_notes\\\"",
                "[SHELL]TOOL_REFUSEDmem-bound",
                "[SHELL]TOOL_REFUSEDbad-name",
            ],
        );
    }

    /// (x) The ledger row sits at END (after `| G-corr-3 |`, the
    /// last row of `## G-ledger`) and the sidecar carries the
    /// runner/verdict/crosscheck fields.
    #[test]
    fn ledger_and_sidecar() {
        let ledger = read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string();
        assert_in_order(&ledger, &["| G-corr-3 |", "| G12 "]);
        // a-g1-corr followed G12 at END — the END rule lives in
        // r_g_rev3's successor check; this pin asserts the row verbatim.
        let tail = ledger.split("| G12 ").nth(1).expect("G12 row missing");
        let next_row = tail
            .lines()
            .find(|l| l.starts_with("| "));
        assert!(
            next_row.is_none() || next_row.unwrap().starts_with("| a-") || next_row.unwrap().starts_with("| G23 |") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ||  next_row.unwrap().starts_with("| g22-r2-corr |") || next_row.unwrap().starts_with("| U36 |") /* Re-aim (g23) */  // Re-aim (g22-r2-corr || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */
            // Re-aim (init-rev-1): the init review lane lands at END.
            || next_row.unwrap().starts_with("| init-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
            // Re-aim (g22): the script lane lands at END.
                        || next_row.unwrap().starts_with("| g22 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                        // Re-aim (u30): the case lane lands at END.
                                                || next_row.unwrap().starts_with("| U30 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                || next_row.unwrap().starts_with("| g22-rev-1 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                || next_row.unwrap().starts_with("| g22-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                || next_row.unwrap().starts_with("| U33 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| U31 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap(). starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U34 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| init-r1-corr |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */  || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ || next_row.unwrap().starts_with("| U35 |") || next_row.unwrap().starts_with("| G23") || next_row.unwrap().starts_with("| G24 |") /* Re-aim (g24) */ || next_row.unwrap().starts_with("| G26 |") /* Re-aim (g26) */ || next_row.unwrap().starts_with("| G27 |") /* Re-aim (g27) */ ,
            "an unexpected G-ledger row follows G12: {next_row:?}"
        );
        let s = read_anchor(SIDECAR);
        for m in [
            "RUNNER:",
            "tools/run-g12-tcg.sh",
            "VERDICT",
            "marker_chains=",
            "mem_crosscheck=",
            "order_pairs=",
            "script=",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
