//! Track G.15 (ai/g15-toolwave2): the assistant's read-only senses —
//! the G.11 `[[tool:..]]` alphabet grows a second OBSERVATION wave:
//! `df`, `find`, `grep`, `wc`, `head`, `tail`, `stat`, `file`,
//! `mem`. Every verb executes client-side through the caller's own
//! doors inside `userland_rt/src/toolcall.rs` — bind → drain →
//! release, the same armed-length pull discipline (A-G1-1), the
//! same typed-refusal text. Zero new wire ops, zero kernel change,
//! R-AI-4 intact.
//!
//! The honest bounds named by the ruling: `uptime`/`sys` are DROPPED
//! (the spawned callers' pm surface carries no tick/uptime counter —
//! LIST/STATUS/NEXT only — and SPAWN_OP_BUDGET stays fenced by
//! M-U2-3; no honest row exists to print); `du` is DROPPED (subsumed
//! by `df`'s provider totals and `stat`'s single-file row); every
//! mutating verb beyond `write` (`run`, `mkdir`, `rmdir`, `mv`,
//! `cp`, `kill`, `spawn`, write-to-non-mem) stays unparasable by
//! construction — the assistant observes and remembers, it does not
//! act outside its memory namespace.
//!
//! Pins: the grown alphabet + the wave-2 grammar arms (selector,
//! first-colon `grep` split, `find`'s `tmp:`/`blk:` restrict), the
//! exec arms + shared helpers (`read_window`, `ls_drain`,
//! `push_refuse`, `err_code_or_io`, `win_refuse`,
//! `emit_more_unknowable`), the named bounds (TOOL_WIN_MAX =
//! D3_BULK_MAX, TOOL_HEAD_LINES = 10 — every prior bound
//! unchanged), the marker vocabulary (`+N more` / `+? more` /
//! `-N earlier` / `-? earlier` / `no-match` / `no-mem` /
//! `capacity=ro-na`), the ask scripted legs t10..t18, the
//! conformance extensions inside the existing 49 legs, the ledger
//! row at END, and the sidecar fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const URT: &str = "userland_rt/src/toolcall.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";
    const EXPECTED: &str = "conformance/assist/expected/model.txt";
    const RUNNER: &str = "tools/run-g15-tcg.sh";
    const ASSESSMENT: &str = "AI-PILLAR-ASSESSMENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ai-g15.cmd.txt";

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

    /// (i) The alphabet grew — `TOOL_VERBS` is exactly the 15-verb
    /// set (the six G.11/G.12 verbs then the nine observation verbs),
    /// and every wave-2 variant exists on `ToolCall`.
    #[test]
    fn alphabet_wave2() {
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains(
                // Re-aim (g22): script joined the alphabet (18).
                "TOOL_VERBS:[&str;18]=[\"ls\",\"cat\",\"lookup\",\"ps\",\"status\",\"write\",\"df\",\"find\",\"grep\",\"wc\",\"head\",\"tail\",\"stat\",\"file\",\"mem\",\"memsearch\",\"edit\",\"script\"]"
            ),
            "TOOL_VERBS is not the 17-verb set verbatim (Re-aim g21)"
        );
        for m in [
            "Df(NsSel)",
            "Find{sel:NsSel,pat:&'astr}",
            "Grep{pat:&'astr,path:&'astr}",
            "Wc(&'astr)",
            "Head(&'astr)",
            "Tail(&'astr)",
            "Stat(&'astr)",
            "File(&'astr)",
            "Mem,",
        ] {
            assert!(f.contains(m), "ToolCall missing wave-2 variant `{m}`");
        }
        // The parse arms exist with the documented arg grammars.
        for m in [
            "\"df\"=>matcharg{",
            "\"find\"=>matcharg{",
            "\"grep\"=>matcharg.and_then(|a|a.split_once(':'))",
            "\"wc\"=>matcharg{",
            "\"head\"=>matcharg{",
            "\"tail\"=>matcharg{",
            "\"stat\"=>matcharg{",
            "\"file\"=>matcharg{",
            "\"mem\"=>matcharg{",
            "fnfind_ns(arg:&str)",
        ] {
            assert!(f.contains(m), "wave-2 parse arm `{m}` missing");
        }
        // The canonical echoes the splice carries stay normalized.
        for m in [
            "ToolCall::Df(NsSel::Both)=>push(b\"df\")",
            "push(b\"find\")",
            "push(b\"grep\")",
            "push(b\"wc\")",
            "push(b\"head\")",
            "push(b\"tail\")",
            "push(b\"stat\")",
            "push(b\"file\")",
            "ToolCall::Mem=>push(b\"mem\")",
        ] {
            assert!(f.contains(m), "canonical echo `{m}` missing");
        }
    }

    /// (ii) Every new verb is a READ arm executed through the
    /// caller's own doors — the exec functions exist, ride the
    /// shared bind → drain → release machinery (`ls_drain` for the
    /// enumerations, `read_window` for the file window), and the
    /// dispatch match carries all nine arms.
    #[test]
    fn read_arms_on_caller_doors() {
        let f = flat(&read_anchor(URT));
        for m in [
            "fnexec_df(",
            "fnexec_find(",
            "fnexec_grep(",
            "fnexec_wc(",
            "fnexec_head(",
            "fnexec_tail(",
            "fnexec_stat(",
            "fnexec_file(",
            "fnexec_mem(",
            "fnread_window(",
            "fnls_drain(",
            "fnpush_refuse(",
            "fnerr_code_or_io(",
            "fnwin_refuse(",
            "fnemit_more_unknowable(",
            "fnends_mid_line(",
        ] {
            assert!(f.contains(m), "wave-2 machinery `{m}` missing");
        }
        for m in [
            "ToolCall::Df(sel)=>exec_df(*sel,out)",
            "ToolCall::Find{sel,pat}=>exec_find(*sel,pat,out)",
            "ToolCall::Grep{pat,path}=>exec_grep(pat,path,out)",
            "ToolCall::Wc(path)=>exec_wc(path,out)",
            "ToolCall::Head(path)=>exec_head(path,out)",
            "ToolCall::Tail(path)=>exec_tail(path,out)",
            "ToolCall::Stat(path)=>exec_stat(path,out)",
            "ToolCall::File(path)=>exec_file(path,out)",
            "ToolCall::Mem=>exec_mem(out)",
        ] {
            assert!(f.contains(m), "dispatch arm `{m}` missing");
        }
        // The enumeration drain shares A-G1-1's can't-know verdict:
        // row-boundary terminator → Ok(true) (unknowable tail);
        // mid-row sentinel → proven collision Err(0).
        for m in [
            "PullDrain::Ambiguous{got,..}ifgot%d3::D3_VFS_DIRENT_WORDS==0",
            "PullDrain::Ambiguous{..}|PullDrain::Overrun{..}=>Err(0)",
        ] {
            assert!(f.contains(m), "the can't-know/collision split moved");
        }
        // `mem` binds by resolved svc like `mem_collect` — the
        // literal `vfs_bind("tmpfs")` call site stays exec_write's.
        assert!(
            f.contains("letsvc=\"tmpfs\";"),
            "exec_mem lost the resolved-svc bind"
        );
    }

    /// (iii) The bounds stand — `TOOL_BUDGET`/`TOOL_ROW_MAX`/
    /// `TOOL_RESULT_MAX`/`TOOL_TAG_MAX` unchanged; the new named
    /// bounds are `TOOL_WIN_MAX = D3_BULK_MAX` (the bulk pull's own
    /// wire ceiling — no read verb pulls further) and
    /// `TOOL_HEAD_LINES = 10` (the shell's own cap). The marker
    /// vocabulary is verbatim: `+N more` / `+? more` (suppression /
    /// can't-know), `-N earlier` / `-? earlier` (tail's coverage
    /// cut), `no-match` / `no-mem` (empty), `capacity=ro-na`
    /// (vfs has no capacity op on the wire).
    #[test]
    fn bounds_and_markers() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in [
            "TOOL_BUDGET:u32=4",
            "TOOL_ROW_MAX:u32=16",
            "TOOL_RESULT_MAX:usize=896",
            "TOOL_TAG_MAX:usize=96",
            "tool_turn_within_prompt()",
        ] {
            assert!(f.contains(m), "a named bound moved: `{m}`");
        }
        let u = flat(&read_anchor(URT));
        for m in [
            "TOOL_WIN_MAX:usize=d3::D3_BULK_MAX",
            "TOOL_HEAD_LINES:u32=10",
            "b\"+?more\\n\"",
            "b\"-?earlier\\n\"",
            "b\"no-match\\n\"",
            "b\"no-mem\\n\"",
            "b\"capacity=ro-na\\n\"",
            "b\"slots=\"",
        ] {
            assert!(u.contains(m), "bound/marker `{m}` missing");
        }
    }

    /// (iv) Zero new wire ops — the claims-free domain stays blind:
    /// no `[[tool:` awareness and no new D3/ASSIST op. The exec arms
    /// reuse only the caller's already-owned doors (LOOKUP+HELLO bind,
    /// LS/OPEN/SEEK/READ_BULK/STAT pulls, NEXT drains, CLOSE release).
    #[test]
    fn no_new_wire_surface() {
        let a = read_anchor(ASSISTANT);
        for gone in ["[[tool:", "assist_toolcall", "exec_df", "exec_find"] {
            assert!(!a.contains(gone), "domain gained tool awareness: {gone}");
        }
        let f = flat(&read_anchor(URT));
        for m in [
            "d3::D3_VFS_LS",
            "d3::D3_VFS_OPEN",
            "d3::D3_VFS_SEEK_END",
            "d3::D3_VFS_SEEK_SET",
            "d3::D3_VFS_READ_BULK",
            "d3::D3_VFS_STAT",
            "d3::D3_OP_NEXT",
            "d3::D3_OP_DONE",
            "d3::D3_OP_CHUNK",
        ] {
            assert!(f.contains(m), "existing-door op `{m}` missing");
        }
    }

    /// (v) The ask scripted legs prove each verb end-to-end — one
    /// Emit::Once leg per verb (t10..t18) between the G.12 recall
    /// legs and the save, all summed into `emitted=`.
    #[test]
    fn ask_scripted_legs() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_DF",
            "SCRIPT_FIND_MEM",
            "SCRIPT_MEM_CENSUS",
            "SCRIPT_STAT_MEM",
            "SCRIPT_FILE_MEM",
            "SCRIPT_WC_MEM",
            "SCRIPT_HEAD_MEM",
            "SCRIPT_TAIL_MEM",
            "SCRIPT_GREP_MEM",
            "[[tool:df]]",
            "[[tool:find mem]]",
            "[[tool:mem]]",
            "[[tool:stat tmp:assist_mem_notes]]",
            "[[tool:file tmp:assist_mem_notes]]",
            "[[tool:wc tmp:assist_mem_notes]]",
            "[[tool:head tmp:assist_mem_notes]]",
            "[[tool:tail tmp:assist_mem_notes]]",
            "[[tool:grep pie:tmp:assist_mem_notes]]",
        ] {
            assert!(a.contains(m), "ask missing {m}");
        }
        assert_in_order(
            &a,
            &[
                "SCRIPT_MEM_WRITE,false,\"t7\"",
                "SCRIPT_LS_TMP,false,\"t8\"",
                "SCRIPT_MEM_CAT,false,\"t9\"",
                "SCRIPT_DF,false,\"t10\"",
                "SCRIPT_FIND_MEM,false,\"t11\"",
                "SCRIPT_MEM_CENSUS,false,\"t12\"",
                "SCRIPT_STAT_MEM,false,\"t13\"",
                "SCRIPT_FILE_MEM,false,\"t14\"",
                "SCRIPT_WC_MEM,false,\"t15\"",
                "SCRIPT_HEAD_MEM,false,\"t16\"",
                "SCRIPT_TAIL_MEM,false,\"t17\"",
                "SCRIPT_GREP_MEM,false,\"t18\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("n1+n2+n3+n4+n5+n6+n7+n8+n9+n10+n11+n12+n13+n14+n15+n16+n17+n18"),
            "emitted= aggregate dropped a leg"
        );
    }

    /// (vi) The conformance legs extend in place (CASE_COUNT stays
    /// 49 — a check row, not a leg): the grammar checks cover every
    /// wave-2 verb, the hostile list carries the drops and every
    /// malformed shape, and `c_tool_bounds` re-derives the alphabet.
    #[test]
    fn conformance_wave2() {
        let f = flat(&read_anchor(CASES));
        // Re-aim (g21): the fileedit lane's gated verb joined (17).
        assert!(
            f.contains(
                // Re-aim (g22): script joined the c_tool_bounds census (18).
                "TOOL_VERBS!=[\"ls\",\"cat\",\"lookup\",\"ps\",\"status\",\"write\",\"df\",\"find\",\"grep\",\"wc\",\"head\",\"tail\",\"stat\",\"file\",\"mem\",\"memsearch\",\"edit\",\"script\"]"
            ),
            "c_tool_bounds did not re-derive the 17-verb alphabet (Re-aim g21)"
        );
        for m in [
            "b\"[[tool:uptime]]\"",
            "b\"[[tool:sys]]\"",
            "b\"[[tool:dutmp:x]]\"",
            "b\"[[tool:mkdirx]]\"",
            "b\"[[tool:find]]\"",
            "b\"[[tool:grepx]]\"",
            "b\"[[tool:grep:x]]\"",
            "b\"[[tool:grepx:]]\"",
            "b\"[[tool:mem1]]\"",
            "b\"[[tool:dfx]]\"",
        ] {
            assert!(f.contains(m), "hostile prose shape `{m}` missing");
        }
        for m in [
            "tc::ToolCall::Df(tc::NsSel::Both)",
            "sel:tc::NsSel::Tmpfs,pat:\"assist_\"",
            "pat:\"pie\",path:\"tmp:assist_mem_notes\"",
            "tc::ToolCall::Mem",
            "\"findtmp:mem\"",
            "\"greppie:tmp:x\"",
        ] {
            assert!(f.contains(m), "wave-2 check `{m}` missing");
        }
    }

    /// (vii) The recorded drops are named in the grammar doc — the
    /// alphabet's honesty is text-level too.
    #[test]
    fn recorded_drops_in_doc() {
        let f = flat(&read_anchor(TOOLCALL));
        for m in ["notick/uptimecounter", "M-U2-3", "`du`"] {
            assert!(f.contains(m), "the drop for `{m}` is not recorded");
        }
    }

    /// (viii) Evidence: the G-ledger row lands at END and the TCG
    /// sidecar carries the run's fields.
    #[test]
    fn ledger_row_and_sidecar() {
        let ledger = read_anchor(ASSESSMENT)
            .split("## G-ledger")
            .nth(1)
            .expect("## G-ledger missing")
            .to_string();
        // The row is the LAST `| ` row of the ledger.
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        let last = rows.pop().expect("no ledger rows");
        assert!(
            last.starts_with("| G15 ")
                    || last.starts_with("| g")
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                || last.starts_with("| audit-init-1 |")
                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                || last.starts_with("| shell-rev-1 |")
                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                || last.starts_with("| a-vfs3-corr |")
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last.starts_with("| a-init-corr |")
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last.starts_with("| vfs3-rev-1 |")
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |")
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-r1-corr |"),
            "the G15 row is not the ledger's last row"
        );
        for m in [
            "ai/g15-toolwave2",
            "TOOL_VERBS",
            "ai-g15.cmd.txt",
            "uptime",
            "drop",
        ] {
            assert!(last.contains(m), "G15 row missing {m}");
        }
        let s = read_anchor(SIDECAR);
        for m in [
            "RUNNER:",
            "tools/run-g15-tcg.sh",
            "VERDICT",
            "marker_chains=",
            "order_pairs=",
            "script=",
        ] {
            assert!(s.contains(m), "sidecar missing {m}");
        }
        let r = read_anchor(RUNNER);
        for m in [
            "run-g15-tcg.sh",
            "ai-g15.cmd.txt",
            "TOOL_CALL",
            "TOOL_SPLICED",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
        let _ = read_anchor(EXPECTED);
    }
}
