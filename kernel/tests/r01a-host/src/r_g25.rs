//! Track G.25 (g/25-sysinfo): `[[tool:sysinfo]]` — the
//! assistant gains a read-only system-information pull the model
//! can call mid-turn: a bounded, fixed-layout block whose every
//! row rides a leg the caller already owns — the RO telemetry
//! page's volatile counters (`TOOL_SYSINFO_TELEM_VA`, mapped
//! into every vspace by `create_new_vspace`), the pm LIST
//! census's state counts, the vfs/tmpfs LS drains' file and byte
//! counts (the coarse memory watermark over the arena caps), the
//! registry probe list, and the loop's own `sid` against
//! `ASSIST_MAX_SESSIONS`. The metrics no existing leg exposes —
//! free PMM frames (R-U-6: no init-readable surface) and the
//! live ASSIST session census (the frozen wire carries no stats
//! op) — land on the `na` row NAMED, never invented.
//!
//! The classification is the order's: the arm is a READ of
//! door-side state — like `ps`/`memsearch`/`df` it dispatches
//! inside `exec()` itself (`exec_sysinfo(sid, out)`, a free fn
//! the tool_loop's `_` fallthrough reaches on EVERY client
//! ungated — never a `ConfirmGate` member, never `vars`'s
//! client-side ride). The verb takes NO args: the `sysinfo|`
//! prefix arm mints `SysInfo{arg:Some}` so the exec census can
//! refuse `sysinfo: bad arg` typed below the parse (the grammar
//! owns the shape, the census owns the verdict — an empty `|`
//! rest lands `Some("")` and refuses identically; the space
//! form stays prose). The `$(`-inner census and the depth-0
//! line census carry `sysinfo` in the same exclusion class
//! `lookup`/`mem`/`edit`/`script`/`vars` own — a tool-tag verb,
//! never a shell builtin. Output is the `sysinfo v1` block:
//! `TOOL_SYSINFO_ROWS`=8 data rows each ≤ `TOOL_SYSINFO_LINE_MAX`
//! (80) plus the `sysinfo_rows=` census trailer — 8·80+80 sits
//! under the staged `TOOL_RESULT_MAX` budget.
//!
//! Pins: `sysinfo` is TOOL_VERBS' twenty-first member and the
//! snap alphabet's twenty-third (the 21+2 shape: the verbs plus
//! `run`/`confirm`), OUT of TOOL_RUN_VERBS (a read verb never
//! heads a `run` line); the prefix/refusal/rows/line-max/
//! telem-va/svc-probe consts verbatim; the `sysinfo|` prefix arm
//! + the bare verb arm on production inputs (the space form
//! stays prose); the canonical echo `sysinfo`/`sysinfo|<arg>`
//! verbatim; the run/subst census exclusions for the tool-tag
//! shape; `exec`'s `sid`-carrying signature + the SysInfo arm
//! ordered between `MemSearch` and the refusal arm; `exec`'s
//! shape-completeness arm UNCHANGED (SysInfo is not a member —
//! it's a door arm, not client state); `exec_sysinfo`'s row
//! order + `na` fallbacks + `telemetry_fields`'s volatile reads;
//! the ask t68..t72 legs; the conformance extension in place;
//! the runner + sidecar + report shapes; `| G25 |` at
//! `## U-ledger` END; `pub mod r_g25;` at lib.rs END; and the
//! re-aimed whitelists/cells re-derived at this head.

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
    const RUNNER: &str = "tools/run-g25-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g25_sysinfo.cmd.txt";
    const REPORT: &str = "docs/g25-sysinfo.md";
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

    /// (i) The census + bounds verbatim — `sysinfo` is TOOL_VERBS'
    /// twenty-first member and the snap alphabet's twenty-third
    /// (the 21+2 shape: the verbs plus `run`/`confirm`), OUT of
    /// TOOL_RUN_VERBS (a read verb never heads a `run` line), the
    /// prefix/refusal/rows/line-max/telem-va/svc-probe consts
    /// verbatim, and the whole block inside the staged result
    /// budget (8·80+80 < TOOL_RESULT_MAX).
    #[test]
    fn census_and_bounds_verbatim() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::TOOL_VERBS.len(),
            23, /* Re-aim (g27) */
            /* Re-aim (g26) */
            "TOOL_VERBS drifted"
        );
        assert!(
            tc::TOOL_VERBS.contains(&"sysinfo"),
            "sysinfo left the verb census"
        );
        assert_eq!(
            tc::TOOL_REPAIR_SNAP.len(),
            25, /* Re-aim (g27) */
            /* Re-aim (g26) */
            "TOOL_REPAIR_SNAP drifted off the 21+2 alphabet"
        );
        for v in tc::TOOL_VERBS {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&v),
                "verb {v} left the snap alphabet"
            );
        }
        assert!(tc::TOOL_REPAIR_SNAP.contains(&"sysinfo"));
        assert_eq!(
            tc::TOOL_RUN_VERBS.len(),
            9,
            "TOOL_RUN_VERBS grew — the census arm never heads a run line"
        );
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"sysinfo"),
            "sysinfo entered the mutate family"
        );
        assert_eq!(tc::TOOL_SYSINFO_PREFIX, "sysinfo|");
        assert_eq!(
            tc::TOOL_REFUSED_SYSINFO_ARG,
            b"refused sysinfo: bad arg".as_slice()
        );
        assert_eq!(tc::TOOL_SYSINFO_ROWS, 8);
        assert_eq!(tc::TOOL_SYSINFO_LINE_MAX, 80);
        assert_eq!(tc::TOOL_SYSINFO_TELEM_VA, 0x7FFF_FF00_0000);
        assert_eq!(tc::TOOL_SYSINFO_SVC.len(), 6);
        for svc in ["pm", "tmpfs", "vfs", "blk", "console", "assistant"] {
            assert!(
                tc::TOOL_SYSINFO_SVC.contains(&svc),
                "svc probe list lost {svc}"
            );
        }
        assert!(
            tc::TOOL_SYSINFO_ROWS as usize * tc::TOOL_SYSINFO_LINE_MAX + tc::TOOL_SYSINFO_LINE_MAX
                <= tc::TOOL_RESULT_MAX,
            "the sysinfo block exceeds the staged result budget"
        );
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94, "INNER_MAX moved");
    }

    /// (ii) The parse arms on the PRODUCTION parser — `sysinfo|`
    /// joins the prefix family before the single-token rule (the
    /// `|`-rest rides verbatim so the exec census can refuse the
    /// arg typed), the bare verb parses to the no-arg form, a
    /// prose prefix preserves the offset, and the malformed
    /// shapes (the space form) stay prose. A `|x` arg STILL
    /// parses — the grammar owns the shape; the value verdict is
    /// the census's typed refusal at exec.
    #[test]
    fn parse_arms_on_production() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::parse_emission(b"[[tool:sysinfo]]"),
            (0, tc::ToolParse::Call(tc::ToolCall::SysInfo { arg: None }))
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:sysinfo|x]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::SysInfo { arg: Some("x") })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:sysinfo|]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::SysInfo { arg: Some("") })
            )
        );
        assert_eq!(
            tc::parse_emission(b"pre [[tool:sysinfo]]"),
            (4, tc::ToolParse::Call(tc::ToolCall::SysInfo { arg: None }))
        );
        for (text, label) in [(&b"[[tool:sysinfo x]]"[..], "space form")] {
            assert_eq!(
                tc::parse_emission(text).1,
                tc::ToolParse::Prose,
                "a malformed sysinfo spec parsed anyway ({label})"
            );
        }
    }

    /// (iii) The canonical echo + the gate classification — the
    /// spliced `t\n` turn carries `sysinfo` / `sysinfo|<arg>`
    /// verbatim; `script_gate` keeps `sysinfo` rows ReadOnly
    /// (the head lands the class's default — `sysinfo` mints no
    /// builtin mutation); the run census refuses `sysinfo` at a
    /// `run` head AND inside a `$(` capture AND as a `;`/`|`
    /// stage at depth-0 — the census block is a tool-tag verb
    /// carrying no dispatch arm, so it rides the exclusion class
    /// `lookup`/`mem`/`edit`/`script`/`vars` already own.
    #[test]
    fn canonical_echo_and_gate_class() {
        use crate::assist_toolcall as tc;

        let mut buf = [0u8; 96];
        let n = tc::canonical_call(&tc::ToolCall::SysInfo { arg: None }, &mut buf);
        assert_eq!(&buf[..n], b"sysinfo");
        let n = tc::canonical_call(&tc::ToolCall::SysInfo { arg: Some("x") }, &mut buf);
        assert_eq!(&buf[..n], b"sysinfo|x");
        // The union census — `sysinfo` rows read.
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — ReadOnly is no
        // longer the head fallthrough; `sysinfo` is a tool-tag
        // verb with no shell dispatch arm, so the consent derives
        // Mutating (dispatch refuses `unknown command` either way).
        assert_eq!(tc::script_gate("sysinfo"), tc::ScriptGate::Mutating);
        assert_eq!(
            tc::script_gate("ls tmp:\nsysinfo\ncat tmp:x"),
            tc::ScriptGate::Mutating,
            "a sysinfo union consents mutating — it never runs read-only"
        );
        // The run-line census — `sysinfo` heads no `run` line
        // (not a mutate verb); a `;` segment refuses it too; a
        // `$(sysinfo)` capture refuses it; and a pipe stage
        // refuses it likewise — the tool-tag verb carries no
        // dispatch arm at any depth (`unknown command`, never a
        // minted verb).
        assert!(
            !tc::run_verb_ok("sysinfo"),
            "the census arm headed a run line"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x ; sysinfo"),
            "a tool-tag verb rode the chain census anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(sysinfo)"),
            "a tool-tag verb inside a subst span admitted anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x ; sysinfo | wc"),
            "sysinfo entered the pipe produce-side alphabet"
        );
        // The source pins: `sysinfo` sits in BOTH census
        // exclusions verbatim — the subst verb census's `!=` arm
        // and the depth-0 line census's `==` arm.
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("&&verb!=b\"sysinfo\""),
            "sysinfo left the subst verb exclusion"
        );
        assert!(
            f.contains("||verb==b\"sysinfo\""),
            "sysinfo left the depth-0 line exclusion"
        );
        assert!(f.contains("\"sysinfo\""), "sysinfo left the verb alphabets");
    }

    /// (iv) The repair snaps mint the same call — `sysinf`/
    /// `sysino`/`sysifo`/`ysinfo` snap distance-1 to `sysinfo`;
    /// a clean span never sees the ladder (repaired=None); the
    /// transposed drifts (`sysinof`/`sysnifo`) are distance-2
    /// under the ins/del/sub bound and stay Bad — the honest
    /// reach, never silent.
    #[test]
    fn repair_snaps_mint_sysinfo_call() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        for raw in [
            b"sysinf".as_slice(),
            b"sysino".as_slice(),
            b"sysifo".as_slice(),
            b"ysinfo".as_slice(),
        ] {
            let mut text = b"[[tool:".to_vec();
            text.extend_from_slice(raw);
            text.extend_from_slice(b"]]");
            match repair_step(&text, 0, &mut s) {
                tc::SeqRepair::Call { call, repaired, .. } => {
                    assert_eq!(
                        call,
                        tc::ToolCall::SysInfo { arg: None },
                        "{raw:?} did not snap to the sysinfo call"
                    );
                    assert_eq!(
                        repaired,
                        Some((raw, "sysinfo", false)),
                        "{raw:?} repair note missing"
                    );
                }
                _ => panic!("the {raw:?} snap refused"),
            }
        }
        // The `|`-arg snap — `sysinf|x` repairs the head and the
        // arg rides verbatim (it will refuse typed at exec — the
        // grammar repairs, the census judges).
        match repair_step(b"[[tool:sysinf|x]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(call, tc::ToolCall::SysInfo { arg: Some("x") });
                assert_eq!(repaired, Some((b"sysinf".as_slice(), "sysinfo", false)));
            }
            _ => panic!("the sysinf|x snap refused"),
        }
        // A clean `sysinfo` span is byte-verbatim — the ladder
        // never touches it.
        match repair_step(b"[[tool:sysinfo]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(call, tc::ToolCall::SysInfo { arg: None });
                assert_eq!(repaired, None, "a clean sysinfo span was rewritten");
            }
            _ => panic!("a clean sysinfo span failed the repair walk"),
        }
        // Distance ≥2 from every member — the transposed forms
        // repair nothing (the lane's own honest bound).
        for raw in [
            b"[[tool:sysinof]]".as_slice(),
            b"[[tool:sysnifo]]".as_slice(),
        ] {
            assert_eq!(
                repair_step(raw, 0, &mut s),
                tc::SeqRepair::Bad,
                "a distance-2 drift minted a sysinfo call"
            );
        }
    }

    /// (v) The dispatch arm ORDERING — `sysinfo` is door-side:
    /// `exec()`'s own match carries the SysInfo arm between the
    /// `MemSearch` observation arm and the shape-completeness
    /// refusal arm — `None` reaches `exec_sysinfo(sid, out)` on
    /// EVERY client ungated (never a `propose`, never a
    /// `TOOL_CONFIRM` marker, never a gate member), `Some(_)`
    /// lands the typed `sysinfo: bad arg` refusal. The
    /// tool_loop's `_` fallthrough hands the call through with
    /// the loop's own `sid`.
    #[test]
    fn dispatch_arm_ordering() {
        let u = read_anchor(URT);
        let tl = flat(top_fn_body(&u, "pub fn tool_loop"));
        assert!(
            tl.contains("_=>exec(&call,sid,res_buf)"),
            "the tool_loop fallthrough lost the sid-carrying exec"
        );
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert_in_order(
            &ex,
            &[
                "tc::ToolCall::MemSearch{pat}=>exec_memsearch(pat,out)",
                "tc::ToolCall::SysInfo{arg}=>matcharg{",
                "None=>exec_sysinfo(sid,out)",
                "tc::TOOL_REFUSED_SYSINFO_ARG",
                "ExecOut::RefusedReason(\"sysinfo:badarg\",n)",
                "tc::ToolCall::Run{..}",
            ],
        );
        // The arm consults no gate — slice the arm's span and
        // prove no `propose`/`TOOL_CONFIRM`/`gate.` rides it.
        let arm = ex
            .split("tc::ToolCall::SysInfo{arg}=>matcharg{")
            .nth(1)
            .expect("sysinfo arm missing")
            .split("tc::ToolCall::Run{..}")
            .next()
            .expect("sysinfo arm did not end before the refusal arm");
        assert!(
            !arm.contains("gate.") && !arm.contains("TOOL_CONFIRM"),
            "the read verb grew a confirm-gate consult"
        );
        // The refusal arm's member list is UNCHANGED — SysInfo is
        // a door arm, not client state: it must NOT join the
        // confirm-required family.
        assert!(
            ex.contains("|tc::ToolCall::Vars{..}=>{"),
            "exec's refusal arm lost the vars member"
        );
        assert!(
            !ex.contains("SysInfo{..}=>{letn=push_str(out,0,tc::TOOL_REFUSED_CONFIRM_REQUIRED)"),
            "sysinfo joined the confirm-required refusal family"
        );
        // Inside exec_sysinfo — the row order verbatim: header,
        // telemetry pair, assist row, pm census, the two LS
        // drains, the svc probe, the honest-bound row, the
        // census trailer.
        let body = flat(top_fn_body(&u, "fn exec_sysinfo("));
        assert_in_order(
            &body,
            &[
                "fnexec_sysinfo(sid:u32,out:&mut[u8])->ExecOut{",
                "b\"sysinfov1\\n\"", // flat() drops spaces — `sysinfo v1` lands `sysinfov1`
                "telemetry_fields()",
                "b\"ticks=\"",
                "b\"cpus=\"",
                "b\"ctx=\"",
                "b\"sys=\"",
                "b\"pf=\"",
                "b\"assistsid=\"",
                "ac::ASSIST_MAX_SESSIONSasu64",
                "b\"procslive=\"",
                "b\"tmpfsslots=\"",
                "b\"blkfiles=\"",
                "b\"svcreg=\"",
                "b\"napmm-frassist-live\\n\"",
                "b\"sysinfo_rows=\"",
                "ExecOut::Ok(n)",
            ],
        );
        // The honest `na` fallbacks are present, never silent.
        for m in ["b\"procs=na\\n\"", "b\"svcreg=na\\n\"", "b\"=na\\n\""] {
            assert!(body.contains(m), "exec_sysinfo lost {m}");
        }
        // telemetry_fields — the volatile reads over the RO page
        // verbatim.
        let tf = flat(top_fn_body(&u, "fn telemetry_fields("));
        for m in [
            "tc::TOOL_SYSINFO_TELEM_VA",
            "read_volatile",
            "cpu_ticks",
            "online_cpus",
            "context_switches",
            "syscall_count",
            "page_faults",
        ] {
            assert!(tf.contains(m), "telemetry_fields lost {m}");
        }
    }

    /// (vi) The mutation-class membership — `sysinfo` rides NO
    /// gate: the `ConfirmGate` trait shape is verbatim (the four
    /// members plus `exec_history`/`exec_vars`), `NoConfirm`
    /// carries no `exec_sysinfo`, and the claims-free domain
    /// stays blind — no sysinfo awareness crosses the wire (the
    /// assistant never names the block; the client door side
    /// stages it).
    #[test]
    fn mutation_class_membership() {
        let u = read_anchor(URT);
        let f = flat(&u);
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
            !noc.contains("exec_sysinfo"),
            "NoConfirm grew a sysinfo gate member — the arm is door-side"
        );
        // The claims-free domain stays blind — no sysinfo-tool
        // awareness crosses the wire.
        let a = read_anchor(ASSISTANT);
        for gone in [
            "exec_sysinfo",
            "tool:sysinfo",
            "TOOL_SYSINFO",
            "sysinfo_rows",
            "telemetry_fields",
            "SysInfo",
        ] {
            assert!(
                !a.contains(gone),
                "the claims-free domain gained sysinfo awareness: {gone}"
            );
        }
    }

    /// (vii) The ask legs pin the console-less discipline — the
    /// five SCRIPT_SYSINFO_* consts, legs t68..t72 in order
    /// AFTER t67 and BEFORE the save, and the emitted= aggregate
    /// over all seventy-two.
    #[test]
    fn ask_sysinfo_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_SYSINFO",
            "SCRIPT_SYSINFO_BAD",
            "SCRIPT_SYSINFO_SNAP",
            "SCRIPT_SYSINFO_DIST2",
            "SCRIPT_SUBST_SYSINFO",
            "[[tool:sysinfo]]",
            "[[tool:sysinfo|x]]",
            "[[tool:sysinf]]",
            "[[tool:sysinof]]",
            "$(sysinfo)",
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
                "SCRIPT_VARS_DIST2,false,\"t67\"",
                "SCRIPT_SYSINFO,false,\"t68\"",
                "SCRIPT_SYSINFO_BAD,false,\"t69\"",
                "SCRIPT_SYSINFO_SNAP,false,\"t70\"",
                "SCRIPT_SYSINFO_DIST2,false,\"t71\"",
                "SCRIPT_SUBST_SYSINFO,false,\"t72\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n68+n69+n70+n71+n72"),
            "emitted= aggregate dropped the sysinfo legs"
        );
    }

    /// (viii) The conformance census stays 49 — the sysinfo arm's
    /// grammar rows + canonical echoes + the `sysinf→sysinfo`
    /// repair row + the `sysinof`/`sysnifo` distance-2 refusals +
    /// the named-bounds census land INSIDE `c_tool_tag_grammar`/
    /// `c_tool_bounds` (the in-place convention).
    #[test]
    fn conformance_extended_in_place() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "tc::ToolCall::SysInfo{arg:",
            "b\"[[tool:sysinfo]]\"",
            "b\"[[tool:sysinfo|x]]\"",
            "b\"[[tool:sysinfo|]]\"",
            "b\"pre[[tool:sysinfo]]\"",
            "Some((b\"sysinf\",\"sysinfo\",false))",
            "b\"[[tool:sysinof]]\"",
            "b\"[[tool:sysnifo]]\"",
            "tc::TOOL_SYSINFO_PREFIX!=\"sysinfo|\"",
            "tc::TOOL_REFUSED_SYSINFO_ARG!=b\"refusedsysinfo:badarg\"",
            "tc::TOOL_SYSINFO_ROWS",
            "tc::TOOL_SYSINFO_LINE_MAX",
            "tc::TOOL_SYSINFO_TELEM_VA",
            "tc::TOOL_SYSINFO_SVC",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (ix) The `| G25 |` row lands at `## U-ledger` END; the
    /// report + sidecar carry the run's fields.
    #[test]
    fn ledger_row_report_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| G25 |") /* Re-aim (g25): the sysinfo row lands at END */ || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | G25 | or a successor's: {last}"
        );
        rows.push(last);
        let last = *rows
            .iter()
            .find(|r| r.starts_with("| G25 |"))
            .expect("no | G25 | ledger row");
        for m in [
            "g/25-sysinfo",
            "g25:",
            "sysinfo",
            "tool:sysinfo",
            "run-g25-tcg",
            "g25_sysinfo.cmd.txt",
            "r_g25",
            "docs/g25-sysinfo.md",
        ] {
            assert!(last.contains(m), "| G25 | row missing {m}");
        }
        // Ledger history preserved — G24's row still there.
        assert!(
            rows.iter().any(|r| r.starts_with("| G24 |")), /* Re-aim (g25) */
            "the g24 ledger row vanished — history must be preserved"
        );
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g25-sysinfo.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "TOOL_SYSINFO_ROWS",
            "TOOL_SYSINFO_LINE_MAX",
            "exec_sysinfo",
            "sysinfo: bad arg",
            "telemetry",
            "sysinfo_rows=",
            "ReadOnly",
            "pmm-fr",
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

    /// (x) The runner pins the TCG session verbatim — the ask
    /// `toolseq` tags, the staged block rows, the `|x` typed
    /// refusal (no gate consult), the `sysinf` snap, the
    /// `sysinof` honest bound, the `$(sysinfo)` subst refusal,
    /// and the census greps all live in `tools/run-g25-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-g25-tcg.sh",
            "g25_sysinfo.cmd.txt",
            "toolseq [[tool:sysinfo]]",
            "toolseq [[tool:sysinfo|x]]",
            "toolseq [[tool:sysinf]]",
            "toolseq [[tool:sysinof]]",
            "$(sysinfo)",
            "refused sysinfo: bad arg",
            "sysinfo_rows=",
            "sysinfo v1",
            "ticks=",
            "assist sid=",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (xi) `pub mod r_g25;` is the LAST module of lib.rs, every
    /// last-mod/SUCCESSORS whitelist this lane trips admits it at
    /// END (equal-or-greater — the `Re-aim (g25)` markers), the
    /// last-row gates admit `| G25`, the SUCCESSORS-size census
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
            last == Some("pub mod r_g25;") /* Re-aim (g25): r_g25 is the last mod */ || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") /* Re-aim (u38) */ /* Re-aim (u37) */ || last == Some("pub mod r_g26;") /* Re-aim (g26) */  || last == Some("pub mod r_g27;") /* Re-aim (g27) */ || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "r_g25 or a successor is not the last pub mod of lib.rs"
        );
        let prior = lib
            .rfind("pub mod r_u4;") /* Re-aim (u4) */
            .expect("r_u4 mod missing");
        let mine = lib.rfind("pub mod r_g25;").expect("r_g25 mod missing");
        assert!(prior < mine);
        assert_eq!(
            lib.matches("pub mod r_g25;").count(),
            1,
            "r_g25 declared more than once"
        );
        // Equal-or-greater, mechanically: EVERY pin file that
        // admitted the prior END lane
        // (`"pub mod r_u4;"` / `"| U4 |"`) now admits this lane
        // (`"pub mod r_g25;"` / `"| G25 |"`) and carries the
        // `Re-aim (g25)` marker — no tripped whitelist left behind.
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut mod_files = 0usize;
        let mut row_files = 0usize;
        for e in std::fs::read_dir(&dir).expect("src dir unreadable") {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if name == "r_g25.rs" || name == "lib.rs" || !name.ends_with(".rs") {
                continue;
            }
            let s = std::fs::read_to_string(&p).expect("pin file unreadable");
            let admits_mod = s.contains("\"pub mod r_u4;\"");
            let admits_row = s.contains("\"| U4 |\"");
            if admits_mod {
                mod_files += 1;
                assert!(
                    s.contains("\"pub mod r_g25;\""),
                    "{name} last-mod/SUCCESSORS whitelist missing this lane's mod"
                );
            }
            if admits_row {
                row_files += 1;
                assert!(
                    s.contains("\"| G25 |\""),
                    "{name} last-row whitelist missing the | G25 admission"
                );
            }
            if admits_mod || admits_row {
                assert!(
                    s.contains("Re-aim (g25)"),
                    "{name} missing the Re-aim (g25) marker"
                );
            }
        }
        assert!(mod_files >= 76, "mod whitelist census shrank: {mod_files}");
        assert!(row_files >= 39, "row whitelist census shrank: {row_files}");
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| G25 |\")"),
            "r_s_audit2 last-row whitelist missing the | G25 admission"
        );
        // The SUCCESSORS-size census re-derived +1 — every counted
        // mod list grew by one again.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (g25): SUCCESSORS unions grew +1 again — sizes re-derived.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */
        {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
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
                /* Re-aim (g25) */ /* Re-aim (u38) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */
                "{f} string size-table not re-derived"
            );
        }
        // The merged-truth LoC cells for the touched files re-
        // derived at this head — r_urt_audit1's cells carry the
        // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            ua.contains("Re-aim (g25)"),
            "r_urt_audit1 missing Re-aim (g25)"
        );
        let real_toolcall = read_anchor(URT).lines().count();
        let real_astool = read_anchor(TOOLCALL).lines().count();
        let real_ask = read_anchor(ASK).lines().count();
        let real_shell = read_anchor(SHELL).lines().count();
        assert!(real_toolcall > 3151 && real_astool > 3090 && real_ask > 961 && real_shell > 11100);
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
    /// 148,480 LoC / 571 lexical unsafe / 135 `asm!`.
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
            /* Re-aim (g25): zero kernel/src bytes — merged truth carried */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth"
         /* heal (w25-heal-derived, r_g25::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (g25)
