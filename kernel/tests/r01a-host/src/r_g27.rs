//! Track G.27 (g/27-diff): `[[tool:diff|<a-scope>|<b-scope>]]` —
//! a read-only line-diff of two tmpfs files, the `search`/`edit`
//! loop's verification close: the model writes or edits a file,
//! then diffs it against the expected side mid-turn (the loop was
//! open — `search` could recall content but nothing verified a
//! write landed as intended). The matcher is the shell
//! `cmd_diff`'s bounded greedy resync verbatim — equal-line
//! advance, else the smallest `(di+dj) ≤ 2*DIFF_SYNC_MAX`
//! equal-rows pair resyncs, stalemate drains both remainders as
//! the closing hunk. The shell's arm is console-coupled
//! (SORT_LINES/SORT_LENS statics + the u17 epoch arms), so NO
//! shared callable fn exists — the same bounded semantics are
//! re-implemented inside `exec_diff` (the work order's documented
//! choice: one algorithm, one bounded shape, named at
//! `TOOL_DIFF_PREFIX`), riding the SAME tool-dispatch pipeline
//! the observation verbs take (parse → exec → splice → pull —
//! zero new wire ops).
//!
//! The classification is the order's: the arm is a READ — the
//! exec rides `exec()`'s own fallthrough like `search`/`grep`
//! (a door verb: real tmpfs window reads on BOTH the console-less
//! `NoConfirm` ask path AND the shell's `ShellConfirmGate` —
//! never a proposal, never behind the gate). `tool_loop` carries
//! no `Diff` arm by construction — the observation class's own
//! posture. A `diff` line joins the script_gate census's
//! ReadOnly class (an unlisted head mints no builtin mutation)
//! while the `$(`-inner census and the depth-0 line census carry
//! `diff` in the exclusion class `lookup`/`mem`/`edit`/`script`/
//! `vars`/`search` already own (a tool-tag verb, never a shell
//! builtin — the shell's `cmd_diff` arm is console-coupled, so
//! `run diff`/`$(diff …)`/`a | diff` all refuse `run: verb not
//! allowed`). Scopes are `tmp:<name>` ONLY — the `edit` R-U-4
//! boundary verbatim: a scope outside `tmp:` refuses `ns` typed
//! at the scope census BEFORE any probe; an empty scope field
//! (or `tmp:` carrying no name) refuses `bad-scope` — the scope
//! census's own verdict. A missing file is the search miss
//! convention verbatim (`refused absent` / `refused code=<n>`).
//! Rows print `- <line>`/`+ <line>` for one-side-only lines and
//! `= <line>` for matched context — whole rows only under the
//! recall arm's own budgets (`SEARCH_RESULT_MAX`=384 bytes,
//! `TOOL_ROW_MAX`=16 rows, `SEARCH_LINE_MAX`=48 per rendered
//! line); suppressed rows count `+N more`, an unprobed tail (a
//! file past its `TOOL_WIN_MAX` leading window, or a line table
//! past `DIFF_LINES_MAX`) is `+? more` can't-know; `no diff` is
//! the explicit proven-equal empty read — minted ONLY when both
//! windows staged whole and zero hunks fired, never a refusal.
//!
//! Pins: `diff` is TOOL_VERBS' twenty-third member and the snap
//! alphabet's twenty-fifth (the 23+2 shape: the verbs plus
//! `run`/`confirm`), OUT of TOOL_RUN_VERBS (a read verb never
//! heads a `run` line); the prefix/lines-bound/sync-bound/
//! none-text/bad-scope consts verbatim; the `diff|` parse arm
//! (two `|` fields — empty fields parse so the scope census owns
//! the `bad-scope` verdict; a missing second `|` is prose — the
//! grammar owns shape only); the canonical echo `diff|<a>|<b>`
//! verbatim; the run/subst census exclusions for the tool-tag
//! shape; `exec`'s dispatch arm + `exec_diff`/`stage_lines`/
//! `diff_row`/`diff_line` door-side (no ConfirmGate member — the
//! gate never sees it); the ask t84..t92 legs (REAL exec on
//! NoConfirm — the planted `assist_mem_notes`/`assist_mem_x`
//! fixtures answer); the conformance extension in place (49 legs
//! unchanged); the runner + sidecar + report shapes; `| G27 |` at
//! `## U-ledger` END; `pub mod r_g27;` at lib.rs END; and the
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
    const RUNNER: &str = "tools/run-g27-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/g27_diff.cmd.txt";
    const REPORT: &str = "docs/g27-diff.md";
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

    /// (i) The census + bounds verbatim — `diff` is TOOL_VERBS'
    /// twenty-third member and the snap alphabet's twenty-fifth
    /// (the 23+2 shape: the verbs plus `run`/`confirm`), OUT of
    /// TOOL_RUN_VERBS (a read verb never heads a `run` line), the
    /// prefix/lines-bound/sync-bound/none-text/bad-scope consts
    /// verbatim (the line-table and resync bounds ARE cmd_diff's
    /// `DIFF_MAX_LINES`/`DIFF_SYNC_MAX` — derived, never
    /// duplicated; the result/row/render bounds ARE the recall
    /// arm's own — shared, not restated), and the refusal texts
    /// are the house idioms (`refused ns` — the R-U-4 boundary
    /// the `edit` arm already owns; `refused bad-scope` — the
    /// scope census's own empty-field verdict).
    #[test]
    fn census_and_bounds_verbatim() {
        use crate::assist_toolcall as tc;

        assert_eq!(tc::TOOL_VERBS.len(), 23, "TOOL_VERBS drifted");
        assert!(
            tc::TOOL_VERBS.contains(&"diff"),
            "diff left the verb census"
        );
        assert_eq!(
            tc::TOOL_REPAIR_SNAP.len(),
            25,
            "TOOL_REPAIR_SNAP drifted off the 23+2 alphabet"
        );
        for v in tc::TOOL_VERBS {
            assert!(
                tc::TOOL_REPAIR_SNAP.contains(&v),
                "verb {v} left the snap alphabet"
            );
        }
        assert!(tc::TOOL_REPAIR_SNAP.contains(&"diff"));
        assert_eq!(
            tc::TOOL_RUN_VERBS.len(),
            9,
            "TOOL_RUN_VERBS grew — the verify read never heads a run line"
        );
        assert!(
            !tc::TOOL_RUN_VERBS.contains(&"diff"),
            "diff entered the mutate family"
        );
        assert_eq!(tc::TOOL_DIFF_PREFIX, "diff|");
        assert_eq!(tc::DIFF_LINES_MAX, 256);
        assert_eq!(tc::DIFF_SYNC_MAX, 16);
        assert_eq!(tc::TOOL_DIFF_NONE, b"no diff\n".as_slice());
        assert_eq!(tc::TOOL_REFUSED_NS, b"refused ns".as_slice());
        assert_eq!(tc::TOOL_REFUSED_BAD_SCOPE, b"refused bad-scope".as_slice());
        // The tag-window arithmetic — `diff|` + `tmp:` + a maximal
        // 32B dirent name + `|` + `tmp:` + a maximal 32B name fits
        // the inner bound by construction.
        assert!(
            tc::TOOL_DIFF_PREFIX.len() + 4 + 32 + 1 + 4 + 32 <= tc::TOOL_TAG_INNER_MAX,
            "a maximal diff tag can exceed the tag window"
        );
        // The row/byte budgets are the recall arm's verbatim — the
        // result bound sits inside the splice's own bound and the
        // render width never outgrows the write text bound.
        assert!(
            tc::SEARCH_RESULT_MAX <= tc::TOOL_RESULT_MAX,
            "the diff result bound outgrew the splice's own bound"
        );
        assert!(tc::SEARCH_LINE_MAX <= tc::TOOL_WRITE_TEXT_MAX);
        assert!(
            tc::TOOL_DIFF_NONE.len() <= tc::SEARCH_RESULT_MAX,
            "the empty row can't land inside the bound"
        );
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 94, "INNER_MAX moved");
    }

    /// (ii) The parse arm on the PRODUCTION parser — `diff|` joins
    /// the prefix family before the single-token rule (the FIRST
    /// `|` splits the a-side from the b-side verbatim — the grammar
    /// owns the shape only): a non-`tmp:` scope parses (the scope
    /// census's `refused ns` lands at exec), EMPTY scope FIELDS
    /// parse (the census's `refused bad-scope` verdict is exec's
    /// own — n-G3-2), a prose prefix preserves the offset, and the
    /// malformed shapes — the bare verb, the space form, a
    /// one-field spec (no second `|`) — all stay prose.
    #[test]
    fn parse_arms_on_production() {
        use crate::assist_toolcall as tc;

        assert_eq!(
            tc::parse_emission(b"[[tool:diff|tmp:a|tmp:b]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Diff {
                    a: "tmp:a",
                    b: "tmp:b",
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:diff|tmp:|tmp:x]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Diff {
                    a: "tmp:",
                    b: "tmp:x",
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:diff||tmp:x]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Diff { a: "", b: "tmp:x" })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:diff|tmp:a|]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Diff { a: "tmp:a", b: "" })
            )
        );
        assert_eq!(
            tc::parse_emission(b"[[tool:diff|blk:x|tmp:y]]"),
            (
                0,
                tc::ToolParse::Call(tc::ToolCall::Diff {
                    a: "blk:x",
                    b: "tmp:y",
                })
            )
        );
        assert_eq!(
            tc::parse_emission(b"pre [[tool:diff|tmp:a|tmp:b]]"),
            (
                4,
                tc::ToolParse::Call(tc::ToolCall::Diff {
                    a: "tmp:a",
                    b: "tmp:b",
                })
            )
        );
        for (text, label) in [
            (&b"[[tool:diff]]"[..], "bare verb"),
            (&b"[[tool:diff tmp:a tmp:b]]"[..], "space form"),
            (&b"[[tool:diff|tmp:a]]"[..], "one-field spec"),
        ] {
            assert_eq!(
                tc::parse_emission(text).1,
                tc::ToolParse::Prose,
                "a malformed diff spec parsed anyway ({label})"
            );
        }
    }

    /// (iii) The canonical echo + the gate classification — the
    /// spliced `t\n` turn carries `diff|<a>|<b>` verbatim;
    /// `script_gate` keeps a `diff` row ReadOnly (an unlisted head
    /// mints no builtin mutation); the run census refuses `diff`
    /// at a `run` head AND inside a `$(` capture AND at a `|`
    /// stage — the verify read is a tool-tag verb carrying no
    /// dispatchable arm (the shell's `cmd_diff` is console-coupled,
    /// so `run`'s dispatch could only ever type `unknown command`
    /// inside a confirmed line), riding the exclusion class
    /// `lookup`/`mem`/`edit`/`script`/`vars`/`search`/`memsearch`
    /// already own.
    #[test]
    fn canonical_echo_and_gate_class() {
        use crate::assist_toolcall as tc;

        let mut buf = [0u8; 96];
        let n = tc::canonical_call(
            &tc::ToolCall::Diff {
                a: "tmp:a",
                b: "tmp:b",
            },
            &mut buf,
        );
        assert_eq!(&buf[..n], b"diff|tmp:a|tmp:b");
        // The union census — `diff` rows read.
        assert_eq!(
            tc::script_gate("diff tmp:a tmp:b"),
            tc::ScriptGate::ReadOnly
        );
        assert_eq!(
            tc::script_gate("ls tmp:\ndiff tmp:a tmp:b\ncat tmp:x"),
            tc::ScriptGate::ReadOnly,
            "a read-only diff union drifted"
        );
        // The run-line census — `diff` heads no `run` line (not a
        // mutate verb); and a `;` segment refuses it too — the
        // tool-tag verb carries no dispatch arm at depth-0 either
        // (the exclusion class `lookup`/`mem`/`edit`/`script`/
        // `vars`/`search`/`memsearch` already own: `unknown
        // command`, never a minted verb).
        assert!(
            !tc::run_verb_ok("diff"),
            "the verify read headed a run line"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x ; diff tmp:a tmp:b"),
            "a tool-tag verb rode the chain census anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x $(diff tmp:a tmp:b)"),
            "a tool-tag verb inside a subst span admitted anyway"
        );
        assert!(
            !tc::run_line_ok("touch tmp:x ; diff tmp:a tmp:b | wc"),
            "diff entered the pipe produce-side alphabet"
        );
        // The source pins: `diff` sits in BOTH census exclusions
        // verbatim — the subst verb census's `!=` arm and the
        // depth-0 line census's `==` arm.
        let f = flat(&read_anchor(TOOLCALL));
        assert!(
            f.contains("&&verb!=b\"diff\""),
            "diff left the subst verb exclusion"
        );
        assert!(
            f.contains("||verb==b\"diff\""),
            "diff left the depth-0 line exclusion"
        );
        assert!(f.contains("\"diff\""), "diff left the verb alphabets");
    }

    /// (iv) The repair snaps mint the same call — `diif`/`difff`
    /// snap distance-1 to `diff`; a clean span never sees the
    /// ladder (repaired=None); `dif`/`dff` are dist-1 too but TIE
    /// with `df` — the ladder's veto mints NOTHING (the `xs`
    /// posture verbatim); the transposed drifts (`dfif`/`idff`/
    /// `fdif`/`ddif`) are distance-2 under the ins/del/sub bound
    /// and stay Bad — the honest reach, never silent.
    #[test]
    fn repair_snaps_mint_diff_call() {
        use crate::assist_toolcall as tc;

        let mut s = [0u8; 96];
        for raw in [b"diif".as_slice(), b"difff".as_slice()] {
            let mut text = b"[[tool:".to_vec();
            text.extend_from_slice(raw);
            text.extend_from_slice(b"|tmp:a|tmp:b]]");
            match repair_step(&text, 0, &mut s) {
                tc::SeqRepair::Call { call, repaired, .. } => {
                    assert_eq!(
                        call,
                        tc::ToolCall::Diff {
                            a: "tmp:a",
                            b: "tmp:b"
                        },
                        "{raw:?} did not snap to the diff call"
                    );
                    assert_eq!(
                        repaired,
                        Some((raw, "diff", false)),
                        "{raw:?} repair note missing"
                    );
                }
                _ => panic!("the {raw:?} snap refused"),
            }
        }
        // A clean `diff` span is byte-verbatim — the ladder
        // never touches it.
        match repair_step(b"[[tool:diff|tmp:a|tmp:b]]", 0, &mut s) {
            tc::SeqRepair::Call { call, repaired, .. } => {
                assert_eq!(
                    call,
                    tc::ToolCall::Diff {
                        a: "tmp:a",
                        b: "tmp:b"
                    }
                );
                assert_eq!(repaired, None, "a clean diff span was rewritten");
            }
            _ => panic!("a clean diff span failed the repair walk"),
        }
        // The `df`-tie veto — `dif`/`dff` sit at distance-1 from
        // BOTH `df` and `diff`: the ladder refuses, never picks
        // (the `xs` posture verbatim — ambiguity mints nothing).
        for raw in [
            b"[[tool:dif|tmp:a|tmp:b]]".as_slice(),
            b"[[tool:dff|tmp:a|tmp:b]]".as_slice(),
        ] {
            assert_eq!(
                repair_step(raw, 0, &mut s),
                tc::SeqRepair::Bad,
                "a df/diff tie minted a call anyway"
            );
        }
        // Distance ≥2 from every member — the transposed forms
        // repair nothing (the lane's own honest bound).
        for raw in [
            b"[[tool:dfif]]".as_slice(),
            b"[[tool:idff]]".as_slice(),
            b"[[tool:fdif]]".as_slice(),
            b"[[tool:ddif]]".as_slice(),
        ] {
            assert_eq!(
                repair_step(raw, 0, &mut s),
                tc::SeqRepair::Bad,
                "a distance-2 drift minted a diff call"
            );
        }
    }

    /// (v) The dispatch arm ORDERING — `tool_loop` carries NO
    /// `Diff` arm by construction (the verify read rides `exec()`'s
    /// fallthrough verbatim like `search`/`grep` — UNGATED on BOTH
    /// postures, never a `propose`, never a `TOOL_CONFIRM`
    /// marker); inside `exec` the `Diff` arm lands BEFORE the
    /// `confirm-required` catch-all; and inside `exec_diff` the
    /// scope census runs FIRST (empty field / `tmp:`-no-name →
    /// `bad-scope` typed, non-`tmp:` → `ns` — BEFORE any probe),
    /// then the two `read_window` pulls (the search miss
    /// convention's refusals verbatim), the line staging
    /// (`stage_lines` — a cut window drops its partial tail),
    /// the bounded resync (`DIFF_LINES_MAX`/`DIFF_SYNC_MAX`
    /// verbatim — smallest `(di+dj)` pair, stalemate drains), the
    /// suppression tails (`+N more` counted, `+? more`
    /// can't-know), and the `no diff` proven-equal row — never a
    /// mid-row clip, never minted on a can't-know tail.
    #[test]
    fn dispatch_arm_ordering() {
        let u = read_anchor(URT);
        let tl = flat(top_fn_body(&u, "pub fn tool_loop"));
        // The door posture verbatim — no `Diff` arm in
        // `tool_loop`: the verb can never grow a gate consult
        // without tripping this pin.
        assert!(
            !tl.contains("tc::ToolCall::Diff"),
            "diff grew a tool_loop arm — the verify read rides exec ungated"
        );
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert_in_order(
            &ex,
            &[
                "tc::ToolCall::MemSearch{pat}=>exec_memsearch(pat,out)",
                "tc::ToolCall::Search{scope,pat}=>exec_search(scope,pat,out)",
                "tc::ToolCall::Diff{a,b}=>exec_diff(a,b,out)",
                "|tc::ToolCall::Vars{..}",
                "tc::TOOL_REFUSED_CONFIRM_REQUIRED",
            ],
        );
        // `diff` is NOT a member of the refusal arm — the door
        // dispatch is a real exec, never `confirm-required`.
        assert!(
            !ex.contains("|tc::ToolCall::Diff{..}"),
            "diff entered the confirm-required refusal arm"
        );
        // Inside exec_diff — the scope census FIRST (bad-scope /
        // refused ns before ANY probe), then the two window pulls,
        // the line staging, the bounded resync, the honest tails,
        // and the `no diff` proven-equal row.
        let body = flat(top_fn_body(&u, "fn exec_diff("));
        assert_in_order(
            &body,
            &[
                "s.is_empty()",
                "tc::TOOL_REFUSED_BAD_SCOPE",
                "RefusedReason(\"bad-scope\",n)",
                "!s.starts_with(\"tmp:\")",
                "tc::TOOL_REFUSED_NS",
                "RefusedReason(\"ns\",n)",
                "letbound=out.len().min(tc::SEARCH_RESULT_MAX);",
                "read_window(a,false,&mutwa)",
                "read_window(b,false,&mutwb)",
                "aw.more_file||bw.more_file",
                "unknowable=true",
                "stage_lines(",
                "2*tc::DIFF_SYNC_MAX",
                "di<=tc::DIFF_SYNC_MAX",
                "tc::TOOL_DIFF_NONE",
                "emit_more_unknowable",
                "emit_more_rows",
                "emit_more_unknowable",
            ],
        );
        // The row emitter is the budget-shape verbatim —
        // `diff_row` refuses the stage at the row bound or the
        // byte bound; the caller counts the suppressed row into
        // `more`.
        let dr = flat(top_fn_body(&u, "fn diff_row("));
        assert_in_order(
            &dr,
            &["line.len().min(tc::SEARCH_LINE_MAX)", "*n+want>bound"],
        );
        // The line splitter drops a cut window's partial tail —
        // unprobed content is never a diff row.
        let st = flat(top_fn_body(&u, "fn stage_lines("));
        assert!(st.contains("start<win.len()&&!cut"));
        // No gate consult rides the arm — the verify read never
        // proposes.
        assert!(
            !body.contains("propose") && !body.contains("TOOL_CONFIRM"),
            "the read verb grew a confirm-gate consult"
        );
    }

    /// (vi) The mutation-class membership — `exec`'s refusal arm
    /// keeps the `confirm-required` members verbatim WITHOUT a
    /// `Diff` member (the verify is a real door exec); the gate
    /// trait carries NO `exec_diff` member (the tmpfs read is
    /// door-side state — the shared layer names it directly, like
    /// `search`/`grep`); `NoConfirm` is untouched; and the
    /// claims-free domain stays blind (no diff awareness crosses
    /// the wire).
    #[test]
    fn mutation_class_membership() {
        let u = read_anchor(URT);
        let f = flat(&u);
        let ex = flat(top_fn_body(&u, "pub fn exec("));
        assert!(ex.contains("tc::TOOL_REFUSED_CONFIRM_REQUIRED"));
        assert!(
            !ex.contains("|tc::ToolCall::Diff{..}"),
            "the door exec dropped into the refusal arm"
        );
        // The door-side free fns exist verbatim.
        for m in [
            "fnstage_lines(win:&[u8],cut:bool,off:&mut[u16;tc::DIFF_LINES_MAX]",
            "fndiff_row(out:&mut[u8]",
            "fndiff_line<'w>(win:&'w[u8]",
            "fnexec_diff(a:&str,b:&str,out:&mut[u8])->ExecOut{",
        ] {
            assert!(f.contains(m), "exec layer shape moved: `{m}`");
        }
        // The gate trait stays four-arm + history + vars — NO
        // `exec_diff` (the verify is door-side, never a gate arm).
        assert!(
            !f.contains("fnexec_diff(&mutself"),
            "exec_diff entered the gate trait"
        );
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
        // The claims-free domain stays blind — no diff-tool
        // awareness crosses the wire.
        let a = read_anchor(ASSISTANT);
        for gone in [
            "exec_diff",
            "tool:diff",
            "TOOL_DIFF",
            "DIFF_LINES",
            "DIFF_SYNC",
            "Diff {",
        ] {
            assert!(
                !a.contains(gone),
                "the claims-free domain gained diff awareness: {gone}"
            );
        }
    }

    /// (vii) The ask legs pin the door discipline — the nine
    /// SCRIPT_DIFF_* consts, legs t84..t92 in order AFTER t83 and
    /// BEFORE the save, and the emitted= aggregate over all
    /// ninety-two. On NoConfirm the verify EXECUTES — the planted
    /// `assist_mem_notes`/`assist_mem_x` fixtures answer real rows.
    #[test]
    fn ask_diff_legs_verbatim() {
        let a = read_anchor(ASK);
        for m in [
            "SCRIPT_DIFF_FILE",
            "SCRIPT_DIFF_EQUAL",
            "SCRIPT_DIFF_MISS",
            "SCRIPT_DIFF_NS",
            "SCRIPT_DIFF_SCOPE",
            "SCRIPT_DIFF_SNAP",
            "SCRIPT_DIFF_DIST2",
            "SCRIPT_DIFF_CHAIN",
            "SCRIPT_DIFF_SUBST",
            "[[tool:diff|tmp:assist_mem_notes|tmp:assist_mem_x]]",
            "[[tool:diff|tmp:assist_mem_x|tmp:assist_mem_x]]",
            "[[tool:diff|tmp:assist_mem_notes|tmp:assist_mem_absent]]",
            "[[tool:diff|blk:x|tmp:assist_mem_x]]",
            "[[tool:diff|tmp:|tmp:assist_mem_x]]",
            "[[tool:diif|tmp:assist_mem_x|tmp:assist_mem_x]]",
            "[[tool:dfif|tmp:assist_mem_x|tmp:assist_mem_x]]",
            "[[tool:run touch tmp:askpad ; diff tmp:assist_mem_x tmp:assist_mem_x]]",
            "[[tool:run touch tmp:askpad $(diff tmp:assist_mem_x tmp:assist_mem_x)]]",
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
                "SCRIPT_SEARCH_SUBST,false,\"t83\"",
                "SCRIPT_DIFF_FILE,false,\"t84\"",
                "SCRIPT_DIFF_EQUAL,false,\"t85\"",
                "SCRIPT_DIFF_MISS,false,\"t86\"",
                "SCRIPT_DIFF_NS,false,\"t87\"",
                "SCRIPT_DIFF_SCOPE,false,\"t88\"",
                "SCRIPT_DIFF_SNAP,false,\"t89\"",
                "SCRIPT_DIFF_DIST2,false,\"t90\"",
                "SCRIPT_DIFF_CHAIN,false,\"t91\"",
                "SCRIPT_DIFF_SUBST,false,\"t92\"",
                "ASSIST_OP_SAVE",
            ],
        );
        let f = flat(&a);
        assert!(
            f.contains("+n80+n81+n82+n83+n84+n85+n86+n87+n88+n89+n90+n91+n92"),
            "emitted= aggregate dropped the diff legs"
        );
    }

    /// (viii) The conformance census stays 49 — the diff arm's
    /// grammar rows + canonical echo + the `diif→diff` repair row
    /// + the `dif`/`dff` tie-veto and `dfif`/`idff`/`fdif`/`ddif`
    /// distance-2 refusals land INSIDE `c_tool_tag_grammar`/
    /// `c_tool_bounds` (the in-place convention).
    #[test]
    fn conformance_extended_in_place() {
        let f = flat(&read_anchor(CASES));
        for m in [
            "CASE_COUNT:usize=49",
            "c_tool_tag_grammar",
            "tc::ToolCall::Diff{",
            "b\"[[tool:diff|tmp:a|tmp:b]]\"",
            "b\"[[tool:diff|tmp:|tmp:x]]\"",
            "b\"[[tool:diff||tmp:x]]\"",
            "b\"[[tool:diff|blk:x|tmp:y]]\"",
            "b\"[[tool:diff]]\"",
            "b\"[[tool:difftmp:atmp:b]]\"",
            "b\"[[tool:diff|tmp:a]]\"",
            "Some((b\"diif\",\"diff\",false))",
            "b\"[[tool:dif|tmp:a|tmp:b]]\"",
            "b\"[[tool:dff|tmp:a|tmp:b]]\"",
            "b\"[[tool:dfif|tmp:a|tmp:b]]\"",
            "b\"[[tool:idff|tmp:a|tmp:b]]\"",
            "b\"[[tool:fdif|tmp:a|tmp:b]]\"",
            "diff|tmp:a|tmp:b",
            "tc::TOOL_DIFF_PREFIX!=\"diff|\"",
            "tc::DIFF_LINES_MAX!=256",
            "tc::DIFF_SYNC_MAX!=16",
            "tc::TOOL_DIFF_NONE!=b\"nodiff\\n\"",
            "tc::TOOL_REFUSED_BAD_SCOPE!=b\"refusedbad-scope\"",
            "Re-aim(g27)",
        ] {
            assert!(f.contains(m), "cases missing `{m}`");
        }
    }

    /// (ix) The `| G27 |` row lands at `## U-ledger` END; the
    /// report + sidecar carry the run's fields.
    #[test]
    fn ledger_row_report_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| G27 |") || crate::successor_admits(last),
            "the last U-ledger row is not | G27 |: {last}"
        );
        rows.push(last);
        let last = *rows
            .iter()
            .find(|r| r.starts_with("| G27 |"))
            .expect("no | G27 | ledger row");
        for m in [
            "g/27-diff",
            "g27:",
            "diff",
            "tool:diff",
            "run-g27-tcg",
            "g27_diff.cmd.txt",
            "r_g27",
            "docs/g27-diff.md",
        ] {
            assert!(last.contains(m), "| G27 | row missing {m}");
        }
        // Ledger history preserved — G26's row still there.
        assert!(
            rows.iter().any(|r| r.starts_with("| G26 |")),
            "the g26 ledger row vanished — history must be preserved"
        );
        // The report exists with the sanctioned sections.
        assert!(anchor_path(REPORT).exists(), "docs/g27-diff.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "DIFF_LINES_MAX",
            "DIFF_SYNC_MAX",
            "SEARCH_RESULT_MAX",
            "TOOL_ROW_MAX",
            "SEARCH_LINE_MAX",
            "TOOL_WIN_MAX",
            "exec_diff",
            "stage_lines",
            "diff_row",
            "refused ns",
            "bad-scope",
            "no diff",
            "+? more",
            "dfif",
            "diif",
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

    /// (x) The runner pins the TCG session verbatim — the
    /// `echo`/`>` fixtures, the `toolseq` tags, the hit + equal +
    /// missing-file + ns + bad-scope arms, the `diif` snap, the
    /// `dfif` honest bound, and the census greps all live in
    /// `tools/run-g27-tcg.sh`.
    #[test]
    fn runner_session_verbatim() {
        let r = read_anchor(RUNNER);
        for m in [
            "run-g27-tcg.sh",
            "g27_diff.cmd.txt",
            "echo beep likes pie > tmp:g27a",
            "echo apples and oranges > tmp:g27b",
            "toolseq '[[tool:diff|tmp:g27a|tmp:g27b]]'",
            "toolseq '[[tool:diff|tmp:g27a|tmp:g27a]]'",
            "toolseq '[[tool:diff|tmp:g27a|tmp:g27missing]]'",
            "toolseq '[[tool:diff|blk:x|tmp:g27a]]'",
            "toolseq '[[tool:diff|tmp:|tmp:g27a]]'",
            "toolseq '[[tool:diif|tmp:g27a|tmp:g27a]]'",
            "toolseq '[[tool:dfif|tmp:g27a|tmp:g27a]]'",
            "refused ns",
            "refused bad-scope",
            "no diff",
            "- beep likes pie",
            "+ apples and oranges",
            "TOOL_CONFIRM",
        ] {
            assert!(r.contains(m), "runner missing {m}");
        }
    }

    /// (xi) `pub mod r_g27;` is the LAST module of lib.rs, every
    /// last-mod/SUCCESSORS whitelist this lane trips admits it at
    /// END (equal-or-greater — the `Re-aim (g27)` markers), the
    /// last-row gates admit `| G27`, the SUCCESSORS-size census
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
            last == Some("pub mod r_g27;") || crate::successor_admits(last.unwrap_or("")),
            "neither r_g27 nor a prior END mod is the last pub mod of lib.rs"
        );
        let prior = lib.rfind("pub mod r_g26;").expect("r_g26 mod missing");
        let mine = lib.rfind("pub mod r_g27;").expect("r_g27 mod missing");
        assert!(prior < mine);
        assert_eq!(
            lib.matches("pub mod r_g27;").count(),
            1,
            "r_g27 declared more than once"
        );
        // Equal-or-greater, mechanically: EVERY pin file that
        // admitted EITHER of the prior END lanes
        // (`"pub mod r_vfscore_rev1;"` / `"pub mod r_g26;"` /
        // `"| vfscore-rev-1 |"` / `"| G26 |"`) now admits this lane
        // (`"pub mod r_g27;"` / `"| G27 |"`) and carries the
        // `Re-aim (g27)` marker — no tripped whitelist left behind.
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut mod_files = 0usize;
        let mut row_files = 0usize;
        for e in std::fs::read_dir(&dir).expect("src dir unreadable") {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if name == "r_g27.rs" || name == "lib.rs" || !name.ends_with(".rs") {
                continue;
            }
            let s = std::fs::read_to_string(&p).expect("pin file unreadable");
            let admits_mod =
                s.contains("\"pub mod r_vfscore_rev1;\"") || s.contains("\"pub mod r_g26;\"");
            let admits_row = s.contains("\"| vfscore-rev-1 |\"") || s.contains("\"| G26 |\"");
            if admits_mod {
                mod_files += 1;
                assert!(
                    s.contains("\"pub mod r_g27;\""),
                    "{name} last-mod/SUCCESSORS whitelist missing this lane's mod"
                );
            }
            if admits_row {
                row_files += 1;
                assert!(
                    s.contains("\"| G27 |\""),
                    "{name} last-row whitelist missing the | G27 admission"
                );
            }
            if admits_mod || admits_row {
                assert!(
                    s.contains("Re-aim (g27)"),
                    "{name} missing the Re-aim (g27) marker"
                );
            }
        }
        assert!(mod_files >= 91, "mod whitelist census shrank: {mod_files}");
        assert!(row_files >= 180, "row whitelist census shrank: {row_files}");
        let sa2 = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        assert!(
            sa2.contains("contains(\"| G27 |\")") || sa2.contains("\"| G27 |\""),
            "r_s_audit2 last-row whitelist missing the | G27 admission"
        );
        // The SUCCESSORS-size census is the merged-truth table —
        // the post-class-rrc unions are frozen (the fn + literal
        // admits carry new lanes), so the nine counted sizes are
        // re-derived at this head VERBATIM.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (g27): sizes re-derived at merged tip (frozen unions).
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge g27): re-derived at merged tip */
        {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table drifted off merged truth"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (merge g27) */
            "r_llm_corr1 size table drifted off merged truth"
        );
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (merge g27) */
                /* Re-aim (succ-table): mechanism check */
                "{f} string size-table drifted off merged truth"
            );
        }
        // The merged-truth LoC cells for the touched files re-
        // derived at this head — r_urt_audit1's cells carry the
        // real `wc -l` counts + the marker.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            ua.contains("Re-aim (g27)"),
            "r_urt_audit1 missing Re-aim (g27)"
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
    /// 148,753 LoC / 574 lexical unsafe / 138 `asm!`.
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
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (g27): recount at this head — zero kernel/src drift */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth"
         /* heal (w25-heal-derived, r_g27::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (g27)
